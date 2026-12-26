package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.update.MacInstall
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class UnattendedTest {
    private val log = """
        Thu 12/04/2026 19:00:01.12 installing 1.2.18 over 1.2.17
        Thu 12/04/2026 19:00:40.50 alive 1.2.18
        started 1.2.18 at 1000
    """.trimIndent()

    @Test
    fun theLogSaysWhatTheLastUpdateCameTo() {
        assertEquals(Unattended.STARTED, Unattended.last(log)!!.word)
        assertEquals(1000L, Unattended.startedAt(log, "1.2.18"))
        assertNull(Unattended.startedAt(log, "1.2.17"))
        assertFalse(Unattended.firstStart(log, "1.2.18"), "it said started already")
        assertTrue(Unattended.firstStart(log.lines().take(2).joinToString("\n"), "1.2.18"))
        val back = log + "\n2026-12-04 20:00:00 rolled back 1.2.19 to 1.2.18: it did not say it was alive within 120 s"
        assertEquals(Unattended.Outcome(Unattended.ROLLED_BACK, "1.2.19", back.lines().last()), Unattended.last(back))
        assertNull(Unattended.last(""))
    }

    @Test
    fun threeCrashesWithinTheHourRollItBack() {
        val h = Unattended.CRASH_WINDOW_MS
        val two = listOf(1100L to "1.2.18", 1200L to "1.2.18")
        assertFalse(Unattended.crashRollback(1000, "1.2.18", two))
        assertTrue(Unattended.crashRollback(1000, "1.2.18", two + (1300L to "1.2.18")))
        assertFalse(Unattended.crashRollback(1000, "1.2.18", two + (1000 + h + 1 to "1.2.18")), "after the hour")
        assertFalse(Unattended.crashRollback(1000, "1.2.18", two + (1300L to "1.2.17")), "another version's")
        assertFalse(Unattended.crashRollback(null, "1.2.18", two + (1300L to "1.2.18")), "not installed by an update")
    }

    @Test
    fun keptInstallersAreNamedByVersion() {
        assertEquals("neue-master-tool-1.2.17.msi", Unattended.keptName("1.2.17", "msi"))
        assertEquals("1.2.17", Unattended.keptVersion("neue-master-tool-1.2.17.msi"))
        assertEquals("1.2.17", Unattended.keptVersion("neue-master-tool-1.2.17-arm64.dmg"))
        assertNull(Unattended.keptVersion("neue-update.cmd"))
    }

    @Test
    fun theWindowsScriptChecksAndGoesBack() {
        val s = Unattended.windows("C:\\U\\new 100%.msi", "C:\\U\\old.msi", "C:\\Program Files\\Neue Master Tool\\Neue Master Tool.exe",
            "C:\\D\\operator\\alive.json", "1.2.18", "1.2.17", "C:\\D\\operator\\update.log", 42, "C:\\D\\operator\\quit")
        assertTrue("set \"NEW=C:\\U\\new 100%%.msi\"" in s, "a % is never expanded")
        assertTrue("PID eq 42" in s, "waits for the old build to end")
        assertTrue("msiexec /i \"%NEW%\" /passive" in s)
        assertTrue("for /L %%i in (1,1,24)" in s, "120 s in steps of 5")
        assertTrue("findstr /C:\"\\\"1.2.18\\\"\" <\"%ALIVE%\"" in s, "the version in quotes, so 1.2.1 never matches 1.2.18")
        assertTrue("taskkill /IM \"Neue Master Tool.exe\" /F" in s)
        val un = s.indexOf("msiexec /x \"%NEW%\""); val re = s.indexOf("msiexec /i \"%KEPT%\"")
        assertTrue(un in 0 until re, "the new one is uninstalled before the kept one goes back (an MSI refuses a downgrade)")
        assertTrue("rolled back 1.2.18 to 1.2.17" in s && "alive 1.2.18" in s && "installing 1.2.18 over 1.2.17" in s)
        // Read back as the app reads the log.
        assertEquals(Unattended.ROLLED_BACK, Unattended.last("x rolled back 1.2.18 to 1.2.17: it did not say")!!.word)
        val none = Unattended.windows("n.msi", null, "N.exe", "a", "1.2.18", "1.2.17", "l", 1, "q")
        assertTrue("no installer of 1.2.17 was kept" in none)
    }

    /**
     * 2026-12-07, kai's PC: 1.2.18's script put 1.2.18 back ten seconds after installing 1.2.19. It runs with no console
     * and its input redirected, where `timeout` ends at once, so the 120 s check waited no time at all.
     */
    @Test
    fun noWindowsScriptWaitsWithTimeout() {
        val scripts = listOf(
            Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 1, "q"),
            Unattended.windowsRollback("n.msi", "o.msi", "N.exe", "1.2.19", "1.2.18", "l", 1, "why", "q"),
            Unattended.windowsRestart("N.exe", 1, "l", "q"),
            Unattended.windowsManual("n.msi", "N.exe", 1, "l", "q"),
        )
        scripts.forEach { assertTrue("timeout" !in it, "timeout ends at once without a console: wait with ping") }
        // Nothing else that reads the console either: the app starts these with none (Java's CREATE_NO_WINDOW).
        scripts.flatMap { it.lines() }.map { it.trim().lowercase() }.forEach { line ->
            assertTrue(line != "pause" && !line.startsWith("choice") && "set /p" !in line && " con" !in line, "reads the console: $line")
        }
        val s = scripts[0]
        assertTrue("ping -n 6 127.0.0.1 >nul" in s, "each of the 24 steps waits five seconds")
        assertTrue("ping -n 2 127.0.0.1 >nul\r\nset /a WAITED+=1\r\ngoto wait".replace("\r\n", "\n") in s.replace("\r\n", "\n"), "and the wait for the old build is a second a turn")
        val installed = s.indexOf("installed 1.2.19, starting it")
        assertTrue(installed in s.indexOf("msiexec /i \"%NEW%\"") until s.indexOf("for /L"), "the log says the installer ended well")
        // The new line is not an outcome: a reader still sees "installing" as the last word until the check ends.
        assertEquals(Unattended.INSTALLING, Unattended.last("d t installing 1.2.19 over 1.2.18\nd t installed 1.2.19, starting it")!!.word)
    }

    @Test
    fun theMacScriptChecksTooAndThePlainOneIsUnchanged() {
        val plain = MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l")
        assertFalse("ALIVE" in plain)
        val s = MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l",
            MacInstall.Check("/D/operator/alive.json", "1.2.18", "1.2.17", "/D/operator/update.log"))
        assertTrue("grep -q '\"1.2.18\"' \"\$ALIVE\"" in s, s)
        assertTrue("while [ \$i -lt 120 ]" in s)
        assertTrue("mv \"\$APP.old\" \"\$APP\"" in s.substringAfter("pkill"), "the old bundle goes back")
        assertTrue("rm -rf \"\$APP.old\"" in s.substringAfter("grep -q"), "kept until the new one says it is alive")
        assertFalse("then rm -rf \"\$APP.old\"; else" in s, "never deleted at the swap")
    }

    @Test
    fun keepRunningIsPerUserAndQuiet() {
        val v = Unattended.windowsKeeper("C:\\P\\Neue Master Tool\\Neue Master Tool.exe", "C:\\D\\operator\\quit")
        // A person's quit is respected: the check ends before anything is started while the quit file exists, unless it is a
        // script's hold older than its limit.
        assertTrue(v.indexOf("q = \"C:\\D\\operator\\quit\"") in 0 until v.indexOf("If fso.FileExists(q) Then"), v)
        assertTrue(v.indexOf("Then WScript.Quit") in v.indexOf("If fso.FileExists(q) Then") until v.indexOf(".Run "), v)
        assertTrue("Name='Neue Master Tool.exe'" in v)
        assertTrue("Run \"\"\"C:\\P\\Neue Master Tool\\Neue Master Tool.exe\"\"\", 1, False" in v, v)
        val t = Unattended.windowsTask("C:\\D\\operator\\keep running.vbs", "2026-12-04T19:00:00")
        assertTrue("<Interval>PT10M</Interval>" in t && "LeastPrivilege" in t && "IgnoreNew" in t)
        assertTrue("//B &quot;C:\\D\\operator\\keep running.vbs&quot;" in t)
        val m = Unattended.macAgent("/Applications/Neue Master Tool.app", "/D/operator/quit")
        assertTrue("if [ -e '/D/operator/quit' ]; then" in m && m.indexOf("|| exit 0; fi") in 0 until m.indexOf("pgrep"), m)
        assertTrue("<key>RunAtLoad</key><true/>" in m && "<integer>600</integer>" in m)
        assertTrue("open -g '/Applications/Neue Master Tool.app'" in m)
    }

    @Test
    fun aCrashAtStartTwiceRunningIsALoop() {
        val s = Unattended.AT_START_MS
        // Two runs, each dead within seconds of starting: the report window, not a note that never draws.
        assertTrue(Unattended.crashLoop(listOf(1_000L to 4_000L, 100_000L to 103_000L), previous = 100_000L))
        // One of them lived a while: an ordinary crash.
        assertFalse(Unattended.crashLoop(listOf(1_000L to 1_000 + s + 1, 100_000L to 103_000L), previous = 100_000L))
        // One run's two entries are one run.
        assertFalse(Unattended.crashLoop(listOf(100_000L to 101_000L, 100_000L to 102_000L), previous = 100_000L))
        assertFalse(Unattended.crashLoop(listOf(100_000L to 101_000L), previous = 100_000L))
        // Only the newest two runs count.
        assertTrue(Unattended.crashLoop(listOf(1L to 9_999_999L, 200_000L to 201_000L, 300_000L to 301_000L), previous = 300_000L))
    }

    @Test
    fun aLoopEscapedByContinueIsOver() {
        val crashed = listOf(1_000L to 4_000L, 100_000L to 103_000L)
        // The person pressed Continue and the run after lived (it is the previous run now, and it never crashed):
        // the journal still ends with two crashes at start, but the loop is over and the report does not come back.
        assertFalse(Unattended.crashLoop(crashed, previous = 500_000L))
        // Nothing known of the run before (no log): never the report.
        assertFalse(Unattended.crashLoop(crashed, previous = null))
    }

    @Test
    fun aSchemaChangeIsReadOffTheNotes() {
        assertEquals("- The card database moves to schema 4: five new columns of release data.",
            Unattended.schemaChange("Hello\n- The card database moves to schema 4: five new columns of release data.\n"))
        listOf("- No SQLite schema change (still 4); no deck-file payload change.", "- No preference, schema or deck-file change.",
            "The schema and the deck file are unchanged.", "- Nothing stored changes: no new preference, file or payload key; SQLite schema still 4.",
            "- Preferences, the schema and the deck file are unchanged.").forEach { assertNull(Unattended.schemaChange(it), it) }
        val notes = mapOf("1.2.17" to "No schema change.", "1.2.18" to "The database moves to schema 5.", "1.2.19" to "x", "1.2.20" to "Schema 6, a migration.")
        assertEquals(listOf("1.2.18"), Unattended.schemaChanges(notes, "1.2.17", "1.2.19").map { it.first })
        assertEquals(emptyList(), Unattended.schemaChanges(notes, "1.2.18", "1.2.19"))
    }

    /**
     * The review of R9 (2026-12): kai's own Update installed while the app was still closing, and the build it started could
     * find `neue.lock` held and leave. Its script waits for the old process first, as the operator's do, and only then
     * installs and starts the new build.
     */
    @Test
    fun kaisOwnUpdateWaitsForTheAppToCloseBeforeItInstalls() {
        val s = Unattended.windowsManual("C:\\Users\\kai\\Temp\\neue 100%.msi", "C:\\Program Files\\Neue Master Tool\\Neue Master Tool.exe", 4242,
            "C:\\D\\operator\\update.log", "C:\\D\\operator\\quit")
        val wait = s.indexOf("tasklist /FI \"PID eq 4242\" /FI \"IMAGENAME eq Neue Master Tool.exe\" /NH | findstr /R /C:\" 4242 \" >nul || goto gone")
        val install = s.indexOf("start \"\" /wait msiexec /i \"%NEW%\" /passive /norestart")
        val start = s.indexOf("start \"\" \"%EXE%\"")
        assertTrue(wait in 0 until install && install < start, s)
        assertTrue("set \"NEW=C:\\Users\\kai\\Temp\\neue 100%%.msi\"" in s, "a percent sign is never expanded")
        // A launcher that is not known (a development run) is not started; the install still waits.
        val noExe = Unattended.windowsManual("n.msi", null, 7, "l", "q")
        assertTrue("%EXE%" !in noExe && "PID eq 7" in noExe)
    }

    /**
     * The coordinator's (a), 2026-12-08: Keep Neue running fired while msiexec ran, started the old build, and the 120 s check
     * rolled a good update back. Every script holds the keeper off through the quit file ([Unattended.HOLD]) from before it
     * waits to its end, on every way out — written again before a rollback, since the new build deleted it as it started —
     * and never writes over or takes away the person's own quit.
     */
    @Test
    fun everyScriptHoldsTheKeeperOffAndLetsGoAtItsEnd() {
        val hold = "if not exist \"%QUIT%\" (>\"%QUIT%\" echo update)"
        val release = "findstr /X /C:\"update\" <\"%QUIT%\" >nul 2>&1 && del /q \"%QUIT%\""
        val scripts = mapOf(
            "update" to Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 7, "C:\\D\\operator\\quit"),
            "rollback" to Unattended.windowsRollback("n.msi", "o.msi", "N.exe", "1.2.19", "1.2.18", "l", 7, "why", "C:\\D\\operator\\quit"),
            "restart" to Unattended.windowsRestart("N.exe", 7, "l", "C:\\D\\operator\\quit"),
            "kai's own" to Unattended.windowsManual("n.msi", "N.exe", 7, "l", "C:\\D\\operator\\quit"),
        )
        scripts.forEach { (name, s) ->
            assertTrue("set \"QUIT=C:\\D\\operator\\quit\"" in s, name)
            assertTrue(s.indexOf(hold) in 0 until s.indexOf(":wait"), "$name holds before it waits")
            assertTrue(s.lastIndexOf(release) > s.lastIndexOf("start \"\" \"%EXE%\""), "$name lets go after its last start")
            assertTrue(s.lastIndexOf(release) < s.lastIndexOf("endlocal"), name)
            assertTrue("del /q \"%QUIT%\"" !in s.replace(release, ""), "$name never deletes the person's own quit")
        }
        // The update: every way out passes :end, and the rollback holds again before it ends the new build.
        val u = scripts.getValue("update")
        assertEquals(1, Regex("(?m)^:end\\s*$").findAll(u).count())
        assertTrue(u.lastIndexOf(release) > u.indexOf(":end"), "let go at :end")
        assertTrue(Regex("goto (ok|end)").findAll(u).count() >= 3, "the failed install, the missing kept build and the rollback all go to :end")
        assertTrue(u.lastIndexOf(hold) in u.indexOf("for /L") until u.indexOf("taskkill /IM"), "held again before the rollback")
        // The Mac and the restarts on a Mac or Linux: held after the log is opened, let go by a trap on every exit.
        val mac = MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l",
            MacInstall.Check("/D/operator/alive.json", "1.2.18", "1.2.17", "/D/operator/update.log"), quit = "/D/operator/quit")
        val plain = MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l", quit = "/D/operator/quit")
        val restart = Unattended.shRestart(listOf("open", "/Applications/Neue Master Tool.app"), 7, "/D/operator/quit")
        listOf(mac, plain, restart).forEach { s ->
            assertTrue("QUIT='/D/operator/quit'" in s, s)
            assertTrue(s.indexOf("[ -e \"\$QUIT\" ] || printf '%s\\n' update >\"\$QUIT\"") in 0 until s.indexOf("while kill -0"), s)
            assertTrue("trap '[ \"\$(head -n 1 \"\$QUIT\" 2>/dev/null)\" = update ] && rm -f \"\$QUIT\"' EXIT" in s, s)
        }
        assertTrue(mac.lastIndexOf("|| printf '%s\\n' update") in mac.indexOf("done") until mac.indexOf("pkill"), "held again before the Mac's rollback")
        // Without a quit file, the Mac's scripts are as they were.
        assertFalse("QUIT" in MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l"))
    }

    /** A script killed half-way leaves its hold: the keeper passes it by after [Unattended.HOLD_MINUTES]; a person's quit never. */
    @Test
    fun aStaleHoldNeverKeepsTheKeeperOffForGood() {
        val v = Unattended.windowsKeeper("C:\\P\\Neue Master Tool\\Neue Master Tool.exe", "C:\\D\\operator\\quit")
        assertTrue("If Not (word = \"update\" And DateDiff(\"n\", f.DateLastModified, Now) > 30) Then WScript.Quit" in v, v)
        assertTrue("word = Trim(t.ReadLine)" in v && "f.Size > 0 And f.Size < 64" in v, v)
        assertTrue("On Error Resume Next" !in v, "an error never falls through to starting the app")
        // The plist carries the check XML-escaped; read as launchd hands it to sh.
        val m = Unattended.macAgent("/Applications/Neue Master Tool.app", "/D/operator/quit")
            .replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        assertTrue("[ \"\$(head -n 1 '/D/operator/quit')\" = update ] && [ -n \"\$(find '/D/operator/quit' -mmin +30)\" ]; } || { ago=" in m, m)
        assertEquals(30, Unattended.HOLD_MINUTES)
        assertEquals("update", Unattended.HOLD)
    }

    /**
     * The coordinator's ceiling, 2026-12-08: a hung old process never holds an update, a rollback, a restart or kai's own
     * Update back for ever. A minute of waiting, then it is ended by force, said in the update log, and the script carries on.
     */
    @Test
    fun theWaitForTheOldProcessHasACeiling() {
        listOf(
            Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 4242, "q"),
            Unattended.windowsRollback("n.msi", "o.msi", "N.exe", "1.2.19", "1.2.18", "l", 4242, "why", "q"),
            Unattended.windowsRestart("N.exe", 4242, "l", "q"),
            Unattended.windowsManual("n.msi", "N.exe", 4242, "l", "q"),
        ).forEach { s ->
            val wait = s.indexOf(":wait"); val force = s.indexOf(":force"); val gone = s.indexOf(":gone")
            assertTrue("set /a WAITED=0" in s && "if %WAITED% GEQ 60 goto force" in s, s)
            assertTrue(wait in 0 until force && force < gone, s)
            assertTrue(s.indexOf(">>\"%LOG%\" echo %DATE% %TIME% waited 60 s for the old process 4242 to end: ended it by force") in force until gone, s)
            // By its id and its program's name together (G12): an id given again to another program is never ended.
            assertTrue(s.indexOf("taskkill /F /FI \"PID eq 4242\" /FI \"IMAGENAME eq N.exe\"") in force until gone, s)
            assertTrue(s.indexOf("tasklist /FI \"PID eq 4242\" /FI \"IMAGENAME eq N.exe\" /NH | findstr /R /C:\" 4242 \" >nul || goto gone") in wait until force, s)
            assertTrue(s.indexOf("msiexec").let { it < 0 || it > gone } && s.indexOf("start \"\" \"%EXE%\"") > gone, "it carries on after the wait")
            assertTrue("set \"LOG=l\"" in s, "the line has a log to go to")
        }
        // The line is no outcome: the log's last word stays what the update came to.
        assertNull(Unattended.last("d t " + Unattended.forcedLine(4242)))
        assertEquals(Unattended.INSTALLING, Unattended.last("d t installing 1.2.19 over 1.2.18\nd t " + Unattended.forcedLine(4242))!!.word)
    }

    /** The review of G2, F: when the operator served before the update, the new build must open it too, in a longer window. */
    @Test
    fun theCheckAsksForTheServerWhenItServedBefore() {
        val plain = Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 1, "q")
        val served = Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 1, "q", server = true)
        assertTrue("for /L %%i in (1,1,24)" in plain && "serverAt" !in plain, "the version alone, 120 s, as before")
        assertTrue("for /L %%i in (1,1,36)" in served, "180 s for a slow start")
        assertTrue("findstr /C:\"\\\"1.2.19\\\"\" <\"%ALIVE%\" >nul 2>&1 && findstr /R /C:\"\\\"serverAt\\\":[1-9]\" <\"%ALIVE%\" >nul 2>&1 && goto ok" in served, served)
        assertTrue("rolled back 1.2.19 to 1.2.18: its server did not open within 180 s" in served)
        val mac = MacInstall.script("/tmp/n.dmg", "/Applications/Neue Master Tool.app", 7, "/tmp/l",
            MacInstall.Check("/D/operator/alive.json", "1.2.19", "1.2.18", "/D/operator/update.log", Unattended.aliveSeconds(true), server = true))
        assertTrue("grep -q '\"1.2.19\"' \"\$ALIVE\" 2>/dev/null && grep -q '\"serverAt\":[1-9]' \"\$ALIVE\" 2>/dev/null; then" in mac, mac)
        assertTrue("while [ \$i -lt 180 ]" in mac)
        // Decided from the stamp written before the update: the operator on and its server open.
        val open = OperatorAlive("1.2.18", 1, 47617, 5)
        assertTrue(Unattended.needsServer(true, open))
        assertFalse(Unattended.needsServer(true, open.copy(serverAt = 0)), "on, but its server never opened here: the version alone")
        assertFalse(Unattended.needsServer(false, open))
        assertFalse(Unattended.needsServer(true, null))
        assertEquals("{\"version\":\"1.2.19\",\"at\":1,\"port\":47617,\"serverAt\":0}", OperatorAlive.encode(OperatorAlive("1.2.19", 1, 47617)), "a stamp before the server opens says 0")
    }

    /**
     * B730: a person's folder may hold an accent, another script or the shell's own letters. The scripts say what they are written
     * in before the first path, hand no program a file's name it may not know, and are written as the shell and the script host read.
     */
    @Test
    fun aFolderInAnyLettersIsReadAsItIsWritten() {
        listOf("C:\\Users\\Zo\u00eb & M\u00fcller\\Neue", "C:\\Users\\\u65e5\u672c \u592a\u90ce\\Neue", "C:\\Users\\\ud83c\udccf\\Neue").forEach { dir ->
            val scripts = listOf(
                Unattended.windows("$dir\\n.msi", "$dir\\o.msi", "$dir\\N.exe", "$dir\\alive.json", "1.2.19", "1.2.18", "$dir\\l", 7, "$dir\\quit", server = true),
                Unattended.windowsRollback("$dir\\n.msi", "$dir\\o.msi", "$dir\\N.exe", "1.2.19", "1.2.18", "$dir\\l", 7, "why", "$dir\\quit"),
                Unattended.windowsRestart("$dir\\N.exe", 7, "$dir\\l", "$dir\\quit"),
                Unattended.windowsManual("$dir\\n.msi", "$dir\\N.exe", 7, "$dir\\l", "$dir\\quit"),
            )
            scripts.forEach { s ->
                val lines = s.lines()
                assertEquals(listOf("@echo off", "cd /d \"%SystemRoot%\"", "chcp 65001 >nul", "setlocal"), lines.take(4))
                lines.forEachIndexed { i, line -> if (dir in line) assertTrue(i > 3 && line.startsWith("set \""), line) }
                lines.filter { "findstr" in it && "%" in it }.forEach { assertTrue(Regex("""<"%(QUIT|ALIVE)%"""").containsMatchIn(it) && Regex("""[^<]"%(QUIT|ALIVE)%" >nul""").find(it) == null, it) }
                val bytes = Unattended.cmdFile(s)
                assertEquals("@echo off\r\n", bytes.copyOf(11).decodeToString(), "no mark before the first line")
                assertEquals(s.replace("\n", "\r\n"), bytes.decodeToString())
                assertTrue(bytes.contentEquals(Unattended.cmdFile(bytes.decodeToString())), "its lines are ended once")
            }
            val keeper = Unattended.windowsKeeper("$dir\\N.exe", "$dir\\quit")
            val wide = Unattended.vbsFile(keeper)
            assertEquals(listOf(0xFF, 0xFE), wide.take(2).map { it.toInt() and 0xFF })
            assertEquals(keeper, wide.drop(2).chunked(2).map { (lo, hi) -> ((hi.toInt() and 0xFF shl 8) or (lo.toInt() and 0xFF)).toChar() }.joinToString(""))
        }
    }

    /** B730, the review: by its name where the shell can stand in its folder, by its whole path on a server, where it cannot. */
    @Test
    fun aScriptIsBegunWhereTheShellFindsIt() {
        assertEquals(listOf("cmd", "/d", "/c", ".\\neue-update.cmd") to "C:\\Users\\Tom & Ann\\updates\\", Unattended.windowsBegins("C:\\Users\\Tom & Ann\\updates\\neue-update.cmd"))
        val roaming = "\\\\server\\people\\Ann\\updates\\neue-update.cmd"
        assertEquals(listOf("cmd", "/d", "/c", roaming) to null, Unattended.windowsBegins(roaming))
    }

    /** An update that a shutdown cut off while it waited left nothing in the log: its first line comes before the wait, and is no outcome. */
    @Test
    fun anUpdateSaysThatItWaitsBeforeItDoes() {
        val waits = "waiting for 1.2.18 to close, then 1.2.19 goes in"
        val windows = Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 7, "q")
        assertTrue(windows.indexOf(waits) in windows.indexOf("set \"LOG=") until windows.indexOf(":wait"), windows)
        val mac = MacInstall.script("/tmp/n.dmg", "/A/N.app", 7, "/tmp/l", MacInstall.Check("/D/a", "1.2.19", "1.2.18", "/D/update.log"), quit = "/D/quit")
        assertTrue(mac.indexOf(waits) in mac.indexOf("say() {") until mac.indexOf("while kill -0"), mac)
        assertEquals("alive", Unattended.last("x installing 1.2.17 over 1.2.16\nx alive 1.2.17\n12/25 $waits\n")?.word)
        assertFalse(Unattended.firstStart("12/25 $waits\n", "1.2.19"))
    }
}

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
            "C:\\D\\operator\\alive.json", "1.2.18", "1.2.17", "C:\\D\\operator\\update.log", 42)
        assertTrue("set \"NEW=C:\\U\\new 100%%.msi\"" in s, "a % is never expanded")
        assertTrue("PID eq 42" in s, "waits for the old build to end")
        assertTrue("msiexec /i \"%NEW%\" /passive" in s)
        assertTrue("for /L %%i in (1,1,24)" in s, "120 s in steps of 5")
        assertTrue("findstr /C:\"\\\"1.2.18\\\"\" \"%ALIVE%\"" in s, "the version in quotes, so 1.2.1 never matches 1.2.18")
        assertTrue("taskkill /IM \"Neue Master Tool.exe\" /F" in s)
        val un = s.indexOf("msiexec /x \"%NEW%\""); val re = s.indexOf("msiexec /i \"%KEPT%\"")
        assertTrue(un in 0 until re, "the new one is uninstalled before the kept one goes back (an MSI refuses a downgrade)")
        assertTrue("rolled back 1.2.18 to 1.2.17" in s && "alive 1.2.18" in s && "installing 1.2.18 over 1.2.17" in s)
        // Read back as the app reads the log.
        assertEquals(Unattended.ROLLED_BACK, Unattended.last("x rolled back 1.2.18 to 1.2.17: it did not say")!!.word)
        val none = Unattended.windows("n.msi", null, "N.exe", "a", "1.2.18", "1.2.17", "l", 1)
        assertTrue("no installer of 1.2.17 was kept" in none)
    }

    /**
     * 2026-12-07, kai's PC: 1.2.18's script put 1.2.18 back ten seconds after installing 1.2.19. It runs with no console
     * and its input redirected, where `timeout` ends at once, so the 120 s check waited no time at all.
     */
    @Test
    fun noWindowsScriptWaitsWithTimeout() {
        val scripts = listOf(
            Unattended.windows("n.msi", "o.msi", "N.exe", "a", "1.2.19", "1.2.18", "l", 1),
            Unattended.windowsRollback("n.msi", "o.msi", "N.exe", "1.2.19", "1.2.18", "l", 1, "why"),
            Unattended.windowsRestart("N.exe", 1),
            Unattended.windowsManual("n.msi", "N.exe", 1),
        )
        scripts.forEach { assertTrue("timeout" !in it, "timeout ends at once without a console: wait with ping") }
        // Nothing else that reads the console either: the app starts these with none (Java's CREATE_NO_WINDOW).
        scripts.flatMap { it.lines() }.map { it.trim().lowercase() }.forEach { line ->
            assertTrue(line != "pause" && !line.startsWith("choice") && "set /p" !in line && " con" !in line, "reads the console: $line")
        }
        val s = scripts[0]
        assertTrue("ping -n 6 127.0.0.1 >nul" in s, "each of the 24 steps waits five seconds")
        assertTrue("ping -n 2 127.0.0.1 >nul & goto wait" in s, "and the wait for the old build is a second a turn")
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
        // A person's quit is respected: the check ends before anything is started while the quit file exists.
        assertTrue(v.indexOf("FileExists(\"C:\\D\\operator\\quit\") Then WScript.Quit") in 0 until v.indexOf(".Run "), v)
        assertTrue("Name='Neue Master Tool.exe'" in v)
        assertTrue("Run \"\"\"C:\\P\\Neue Master Tool\\Neue Master Tool.exe\"\"\", 1, False" in v, v)
        val t = Unattended.windowsTask("C:\\D\\operator\\keep running.vbs", "2026-12-04T19:00:00")
        assertTrue("<Interval>PT10M</Interval>" in t && "LeastPrivilege" in t && "IgnoreNew" in t)
        assertTrue("//B &quot;C:\\D\\operator\\keep running.vbs&quot;" in t)
        val m = Unattended.macAgent("/Applications/Neue Master Tool.app", "/D/operator/quit")
        assertTrue("[ -e '/D/operator/quit' ] || pgrep" in m, m)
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
        val s = Unattended.windowsManual("C:\\Users\\kai\\Temp\\neue 100%.msi", "C:\\Program Files\\Neue Master Tool\\Neue Master Tool.exe", 4242)
        val wait = s.indexOf("tasklist /FI \"PID eq 4242\" /NH | find \"4242\" >nul && (ping -n 2 127.0.0.1 >nul & goto wait)")
        val install = s.indexOf("start \"\" /wait msiexec /i \"%NEW%\" /passive /norestart")
        val start = s.indexOf("start \"\" \"%EXE%\"")
        assertTrue(wait in 0 until install && install < start, s)
        assertTrue("set \"NEW=C:\\Users\\kai\\Temp\\neue 100%%.msi\"" in s, "a percent sign is never expanded")
        // A launcher that is not known (a development run) is not started; the install still waits.
        val noExe = Unattended.windowsManual("n.msi", null, 7)
        assertTrue("%EXE%" !in noExe && "PID eq 7" in noExe)
    }
}

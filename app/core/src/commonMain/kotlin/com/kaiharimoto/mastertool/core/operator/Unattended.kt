package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.update.AppVersion
import com.kaiharimoto.mastertool.core.update.MacInstall

/**
 * Updates with a way back (Phase K, K.2b, `K.md` §3½): the scripts that install a new build once this one has quit, give it
 * [ALIVE_SECONDS] to write `operator/alive.json` with its own version, and otherwise put the kept build back; the update log
 * they and the app write; the crash rule that rolls an update back; and Keep Neue running's per-user registrations.
 * Pure text, so each script is tested here and run only on kai's machines.
 */
object Unattended {
    /** How long a new build has to say it is alive. */
    const val ALIVE_SECONDS = 120

    /**
     * How long it has when the operator was serving before the update (the review of G2, F): long enough for a slow start,
     * and it must say its server opened (`serverAt` in `alive.json`), so an update that breaks the operator is put back
     * rather than leaving Claude locked out with nobody at the desk.
     */
    const val SERVER_SECONDS = 180

    /** The check's window: [SERVER_SECONDS] when the server must open, else [ALIVE_SECONDS]. */
    fun aliveSeconds(server: Boolean): Int = if (server) SERVER_SECONDS else ALIVE_SECONDS

    /** Whether the check asks for the server too: the operator on and its server open before the update ([OperatorAlive]). */
    fun needsServer(operatorOn: Boolean, before: OperatorAlive?): Boolean = operatorOn && (before?.serverAt ?: 0L) > 0L
    private const val STEP = 5

    /** Crashes of a new build within [CRASH_WINDOW_MS] of its first start that roll it back. */
    const val CRASHES_TO_ROLL_BACK = 3
    const val CRASH_WINDOW_MS = 60 * 60 * 1000L

    /** `<data>/updates/`: each installed build's installer, so the one before can be put back. */
    const val UPDATES = "updates"
    /** `<data>/operator/update.log`: what each update came to, in words. */
    const val LOG = "update.log"
    /** How many installers [UPDATES] keeps (the one running and the one before). */
    const val KEEP = 3

    // ---- the update log: the scripts write words, the app reads the last outcome ----
    const val INSTALLING = "installing"
    const val ALIVE = "alive"

    /** The installer ended well and the new build is being started: a line between "installing" and the outcome. */
    const val INSTALLED = "installed"
    const val ROLLED_BACK = "rolled back"
    const val FAILED = "failed"
    const val STARTED = "started"

    /** One outcome of an update, read back from the log. */
    data class Outcome(val word: String, val version: String, val line: String)

    /** The last outcome in [log] (installing, alive, rolled back, failed, started), or null. */
    fun last(log: String?): Outcome? = log.orEmpty().lines().asReversed().firstNotNullOfOrNull { outcome(it) }

    /** Every outcome line of [log], oldest first. */
    fun outcomes(log: String?): List<Outcome> = log.orEmpty().lines().mapNotNull { outcome(it) }

    private fun outcome(line: String): Outcome? {
        val words = listOf(ROLLED_BACK, INSTALLING, ALIVE, FAILED, STARTED)
        val at = words.firstNotNullOfOrNull { w -> Regex("""(^|\s)${Regex.escape(w)} (\S+)""").find(line)?.let { w to it } } ?: return null
        return Outcome(at.first, at.second.groupValues[2], line.trim())
    }

    /**
     * The line the new build writes at its first start after an update: `started <version> at <ms>`, read by [startedAt].
     * Written once, when the log's last word is [INSTALLING] or [ALIVE] for this very version.
     */
    fun startedLine(version: String, at: Long): String = "$STARTED $version at $at"

    /** Whether [version] has just been installed and has not said [STARTED] yet. */
    fun firstStart(log: String?, version: String): Boolean {
        val mine = outcomes(log).lastOrNull { it.version == version } ?: return false
        return mine.word == INSTALLING || mine.word == ALIVE
    }

    /** When [version] first started after its update, from the log; null when it was not installed by an update. */
    fun startedAt(log: String?, version: String): Long? =
        log.orEmpty().lines().lastOrNull { it.trim().startsWith("$STARTED $version at ") }?.substringAfterLast(" at ")?.trim()?.toLongOrNull()

    /**
     * Three crashes of [version] within an hour of its first start after an update roll it back (`K.md` §3½), as the
     * 120-second check does. [crashes] are each crash's time and version; only a version an update installed is ever
     * rolled back, and only while a kept installer of the one before exists (the caller's to check).
     */
    fun crashRollback(startedAt: Long?, version: String, crashes: List<Pair<Long, String>>): Boolean {
        val from = startedAt ?: return false
        val mine = crashes.count { (at, v) -> v == version && at >= from && at - from <= CRASH_WINDOW_MS }
        return mine >= CRASHES_TO_ROLL_BACK
    }

    /** The installer name kept in [UPDATES] for [version]. */
    fun keptName(version: String, extension: String): String = "neue-master-tool-$version.$extension"

    /** The version a kept installer is for, from its name; null for anything else. */
    fun keptVersion(name: String): String? =
        Regex("""^neue-master-tool-(\d+\.\d+\.\d+)(-[a-z0-9]+)?\.(msi|dmg|deb)$""").find(name)?.groupValues?.get(1)

    // ---- Windows ----

    /**
     * A wait of [seconds] in a Windows script. Never `timeout`: the script runs with no console and its input
     * redirected, where `timeout` ends at once with an error. 1.2.18's check waited no time at all and put the old
     * build back ten seconds after installing 1.2.19 (2026-12-07). `ping` waits about a second between echoes.
     */
    private fun pause(seconds: Int) = "ping -n ${seconds + 1} 127.0.0.1 >nul"

    /**
     * A Windows script's first lines (B730). `chcp 65001`: the paths after it are read as the UTF-8 they are written in
     * ([cmdFile]) and not by the computer's old code page, by which a folder with an accent or in another script is another
     * folder. And the system's own folder to stand in, so a program these scripts name is not looked for beside them.
     */
    private val WINDOWS_HEAD = listOf("@echo off", "cd /d \"%SystemRoot%\"", "chcp 65001 >nul", "setlocal")

    /**
     * How the script at [path] is begun (B730): the words, and the folder it is begun in, none for the app's own. By its name in its
     * own folder, since a folder's name may hold what the shell reads as its own ("Tom & Ann") and `/c` takes the quotes off a path
     * that does. On a server (`\\server\…`, a roaming profile) by its whole path: the shell cannot stand there, goes to Windows' own
     * folder instead and would not find it. `/d`: nothing the computer has set to run in every shell runs first, and moves it.
     */
    fun windowsBegins(path: String): Pair<List<String>, String?> {
        val at = path.lastIndexOf('\\')
        return if (at < 0 || path.startsWith("\\\\")) listOf("cmd", "/d", "/c", path) to null
        else listOf("cmd", "/d", "/c", ".\\" + path.substring(at + 1)) to path.substring(0, at + 1)
    }

    /** [script] as Windows' shell reads it: UTF-8, no mark before it, its lines ended as that shell looks for a label. */
    fun cmdFile(script: String): ByteArray = script.replace("\r\n", "\n").replace("\n", "\r\n").encodeToByteArray()

    /** [script] as Windows' script host reads any letter: UTF-16 with its mark. UTF-8 it reads by the old code page (B730). */
    fun vbsFile(script: String): ByteArray {
        val out = ByteArray(2 + script.length * 2)
        out[0] = 0xFF.toByte()
        out[1] = 0xFE.toByte()
        script.forEachIndexed { i, c ->
            out[2 + i * 2] = c.code.toByte()
            out[3 + i * 2] = (c.code shr 8).toByte()
        }
        return out
    }

    /** A value inside a `set "NAME=value"` line: `%` doubled so cmd never expands it. */
    private fun cmdValue(v: String) = v.replace("%", "%%").replace("\"", "")

    /**
     * The word an update, a rollback or a restart writes in the quit file ([QUIT]) while it runs, so Keep Neue running
     * starts nothing in the middle of an install (the coordinator's (a), 2026-12-08: the keeper's old build, started while
     * msiexec ran, wrote `alive.json` with the old version and the check rolled a good update back). A person's quit (its
     * time) is never written over nor taken away by a script; the hold is let go at the script's end, and any start of the
     * app deletes the file ([QUIT]). A hold older than [HOLD_MINUTES] is stale — a script killed half-way — and the keeper
     * passes it by, so it can never keep the app off for good.
     */
    const val HOLD = MacInstall.HOLD
    const val HOLD_MINUTES = 30

    /** A quit written this long before a Mac started, or less, is taken for its shutdown's and not for the person's (B1116). */
    const val SHUTDOWN_MINUTES = 5

    /** The longest a script waits for the old process before it ends it by force (the coordinator's ceiling, 2026-12-08). */
    const val WAIT_CEILING = 60

    /** The update log's line for a forced end: no outcome word ([outcome] passes it by). */
    fun forcedLine(pid: Long): String = "waited $WAIT_CEILING s for the old process $pid to end: ended it by force"

    /** The program's file name of [exe], as the system's task list names it. */
    private fun imageOf(exe: String) = exe.substringAfterLast('\\').substringAfterLast('/')

    /** Holds the keeper off, unless the person's own quit is there already. */
    private fun holdLine() = "if not exist \"%QUIT%\" (>\"%QUIT%\" echo $HOLD)"

    /**
     * Lets the hold go: only the script's own word, never the person's quit. `findstr` is handed the file open (`<`), here and
     * for `alive.json`: given its name, it finds none whose letters the computer's old code page has not (B730).
     */
    private fun releaseLine() = "findstr /X /C:\"$HOLD\" <\"%QUIT%\" >nul 2>&1 && del /q \"%QUIT%\""

    /**
     * Waits for [pid] to end, a second a turn, at most [WAIT_CEILING] turns; then ends it by force, says so in `%LOG%`, and
     * carries on, so a hung old process can never hold an update back for ever.
     */
    private fun waitLines(pid: Long, image: String?) = listOf(
        "set /a WAITED=0",
        ":wait",
        // The old process by its id and its program's name together (the review of G2, G12): an id the system gave again to
        // another program is never waited on, or ended.
        // Found by its id in what is left of the list: `tasklist` cuts a name at 25 letters, and a longer one was never waited on.
        "tasklist /FI \"PID eq $pid\"${image?.let { " /FI \"IMAGENAME eq ${cmdValue(it)}\"" }.orEmpty()} /NH | findstr /R /C:\" $pid \" >nul || goto gone",
        "if %WAITED% GEQ $WAIT_CEILING goto force",
        pause(1),
        "set /a WAITED+=1",
        "goto wait",
        ":force",
        ">>\"%LOG%\" echo %DATE% %TIME% ${forcedLine(pid)}",
        image?.let { "taskkill /F /FI \"PID eq $pid\" /FI \"IMAGENAME eq ${cmdValue(it)}\" >nul 2>&1" } ?: "taskkill /PID $pid /F >nul 2>&1",
        pause(1),
        ":gone",
    )

    /**
     * The update on Windows: waits for this process ([pid]) to end, installs [newMsi] in place (the MSI is per-user, so no
     * administrator), starts [exe], and waits [ALIVE_SECONDS] for `alive.json` to name [version]. If it never does, the new
     * build is ended, uninstalled, [keptMsi] (the build it replaced, [from]) installed again and started. Every outcome is a
     * line of [log].
     */
    fun windows(
        newMsi: String, keptMsi: String?, exe: String, alive: String, version: String, from: String, log: String, pid: Long, quit: String,
        server: Boolean = false,
    ): String = buildString {
        val image = exe.substringAfterLast('\\').substringAfterLast('/')
        val seconds = aliveSeconds(server)
        // Alive is the version — and, when the server must open, its stamp too (`"serverAt":` above zero).
        val said = "findstr /C:\"\\\"$version\\\"\" <\"%ALIVE%\" >nul 2>&1" + if (server) " && findstr /R /C:\"\\\"serverAt\\\":[1-9]\" <\"%ALIVE%\" >nul 2>&1" else ""
        val late = if (server) "its server did not open within $seconds s" else "it did not say it was alive within $seconds s"
        WINDOWS_HEAD.forEach { appendLine(it) }
        appendLine("set \"NEW=${cmdValue(newMsi)}\"")
        appendLine("set \"KEPT=${cmdValue(keptMsi.orEmpty())}\"")
        appendLine("set \"EXE=${cmdValue(exe)}\"")
        appendLine("set \"ALIVE=${cmdValue(alive)}\"")
        appendLine("set \"LOG=${cmdValue(log)}\"")
        appendLine("set \"QUIT=${cmdValue(quit)}\"")
        appendLine(holdLine())
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% ${MacInstall.waitingLine(version, from)}")
        waitLines(pid, image).forEach { appendLine(it) }
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% $INSTALLING $version over $from")
        appendLine("del /q \"%ALIVE%\" 2>nul")
        appendLine("start \"\" /wait msiexec /i \"%NEW%\" /passive /norestart")
        appendLine("if errorlevel 1 (")
        appendLine("  >>\"%LOG%\" echo %DATE% %TIME% $FAILED $version: the installer ended with code %ERRORLEVEL%, so $from stays")
        appendLine("  start \"\" \"%EXE%\"")
        appendLine("  goto end")
        appendLine(")")
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% $INSTALLED $version, starting it")
        appendLine("start \"\" \"%EXE%\"")
        appendLine("for /L %%i in (1,1,${seconds / STEP}) do (")
        appendLine("  ${pause(STEP)}")
        appendLine("  $said && goto ok")
        appendLine(")")
        // The new build deleted the hold as it started: held again before it is ended and the kept one goes back.
        appendLine(holdLine())
        appendLine("taskkill /IM \"$image\" /F >nul 2>&1")
        appendLine("if \"%KEPT%\"==\"\" (")
        appendLine("  >>\"%LOG%\" echo %DATE% %TIME% $FAILED $version: $late, and no installer of $from was kept to put back")
        appendLine("  goto end")
        appendLine(")")
        appendLine("start \"\" /wait msiexec /x \"%NEW%\" /passive /norestart")
        appendLine("start \"\" /wait msiexec /i \"%KEPT%\" /passive /norestart")
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% $ROLLED_BACK $version to $from: $late")
        appendLine("start \"\" \"%EXE%\"")
        appendLine("goto end")
        appendLine(":ok")
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% $ALIVE $version")
        appendLine(":end")
        appendLine(releaseLine())
        appendLine("endlocal")
    }

    /**
     * A build put back on Windows after [CRASHES_TO_ROLL_BACK] crashes: waits for [pid], uninstalls [newMsi] ([version]),
     * installs [keptMsi] ([to]) and starts it.
     */
    fun windowsRollback(newMsi: String, keptMsi: String, exe: String, version: String, to: String, log: String, pid: Long, why: String, quit: String): String = buildString {
        WINDOWS_HEAD.forEach { appendLine(it) }
        appendLine("set \"NEW=${cmdValue(newMsi)}\"")
        appendLine("set \"KEPT=${cmdValue(keptMsi)}\"")
        appendLine("set \"EXE=${cmdValue(exe)}\"")
        appendLine("set \"LOG=${cmdValue(log)}\"")
        appendLine("set \"QUIT=${cmdValue(quit)}\"")
        appendLine(holdLine())
        waitLines(pid, imageOf(exe)).forEach { appendLine(it) }
        appendLine("start \"\" /wait msiexec /x \"%NEW%\" /passive /norestart")
        appendLine("start \"\" /wait msiexec /i \"%KEPT%\" /passive /norestart")
        appendLine(">>\"%LOG%\" echo %DATE% %TIME% $ROLLED_BACK $version to $to: ${cmdValue(why).replace("&", "and").replace("|", "/").replace(">", "").replace("<", "")}")
        appendLine("start \"\" \"%EXE%\"")
        appendLine(releaseLine())
        appendLine("endlocal")
    }

    /**
     * kai's own Update on Windows (the bar's Install, not the operator's): waits for this process ([pid]) to end, installs
     * [msi] in place, then starts [exe] when the launcher is known. The wait is the review of R9's (2026-12): before it, the
     * installer ran while the app was still closing, and the build it started could find `neue.lock` held and leave, so kai
     * pressed Update and was left with no app. The new start waits for the lock too (`InstanceLock.WAIT_MS`).
     */
    fun windowsManual(msi: String, exe: String?, pid: Long, log: String, quit: String): String = buildString {
        WINDOWS_HEAD.forEach { appendLine(it) }
        appendLine("set \"NEW=${cmdValue(msi)}\"")
        appendLine("set \"LOG=${cmdValue(log)}\"")
        appendLine("set \"QUIT=${cmdValue(quit)}\"")
        appendLine(holdLine())
        waitLines(pid, exe?.let(::imageOf)).forEach { appendLine(it) }
        appendLine("start \"\" /wait msiexec /i \"%NEW%\" /passive /norestart")
        if (exe != null) {
            appendLine("set \"EXE=${cmdValue(exe)}\"")
            appendLine("start \"\" \"%EXE%\"")
        }
        appendLine(releaseLine())
        appendLine("endlocal")
    }

    /** A restart on Windows: waits for [pid] (at most [WAIT_CEILING] s, said in [log]), then starts [exe]; the keeper held meanwhile. */
    fun windowsRestart(exe: String, pid: Long, log: String, quit: String): String = buildString {
        WINDOWS_HEAD.forEach { appendLine(it) }
        appendLine("set \"EXE=${cmdValue(exe)}\"")
        appendLine("set \"LOG=${cmdValue(log)}\"")
        appendLine("set \"QUIT=${cmdValue(quit)}\"")
        appendLine(holdLine())
        waitLines(pid, imageOf(exe)).forEach { appendLine(it) }
        appendLine("start \"\" \"%EXE%\"")
        appendLine(releaseLine())
        appendLine("endlocal")
    }

    // ---- Mac and Linux ----

    private fun q(v: String) = MacInstall.quote(v)

    /**
     * A restart on a Mac or Linux: waits for [pid], then runs [command] (`open <bundle>`, or the launcher again); the keeper
     * held meanwhile through [quit] ([HOLD]), let go on every way out.
     */
    fun shRestart(command: List<String>, pid: Long, quit: String): String = buildString {
        appendLine("#!/bin/sh")
        append(MacInstall.holdSh(quit))
        appendLine("while kill -0 $pid 2>/dev/null; do sleep 0.2; done")
        appendLine(command.joinToString(" ") { q(it) } + " >/dev/null 2>&1 &")
    }

    // ---- Keep Neue running ----

    /** The scheduled task's name on Windows, and the LaunchAgent's label on a Mac. */
    const val TASK = "Neue Master Tool keep running"
    const val AGENT = "info.kaiharimoto.neue.keeprunning"
    const val MINUTES = 10

    /** VBScript string literal of [v]. */
    private fun vbs(v: String) = "\"" + v.replace("\"", "\"\"") + "\""

    /**
     * The keep-running check on Windows, run hidden by `wscript`: starts [exe] when no process of its name runs. The same
     * file is the scheduled task's action (every [MINUTES]) and the Startup folder's entry (at sign-in).
     */
    fun windowsKeeper(exe: String, quit: String): String {
        val image = exe.substringAfterLast('\\').substringAfterLast('/')
        return listOf(
            "' Neue Master Tool: keep it running (Settings > Claude at your desk). Turning the switch off removes this file.",
            "' A quit by the person leaves the quit file: nothing is started until the app is opened again.",
            "' An update, a rollback or a restart holds it with the word \"$HOLD\" while it runs; that hold older than $HOLD_MINUTES minutes is stale.",
            "Set fso = CreateObject(\"Scripting.FileSystemObject\")",
            "q = ${vbs(quit)}",
            "If fso.FileExists(q) Then",
            "  word = \"\"",
            "  Set f = fso.GetFile(q)",
            "  If f.Size > 0 And f.Size < 64 Then",
            "    Set t = fso.OpenTextFile(q, 1)",
            "    word = Trim(t.ReadLine)",
            "    t.Close",
            "  End If",
            "  If Not (word = \"$HOLD\" And DateDiff(\"n\", f.DateLastModified, Now) > $HOLD_MINUTES) Then WScript.Quit",
            "End If",
            "Set procs = GetObject(\"winmgmts:\").ExecQuery(\"select ProcessId from Win32_Process where Name=${"'" + image.replace("'", "''") + "'"}\")",
            "If procs.Count = 0 Then CreateObject(\"WScript.Shell\").Run ${vbs("\"" + exe + "\"")}, 1, False",
        ).joinToString("\r\n") + "\r\n"
    }

    private fun xml(v: String) = v.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;")

    /**
     * The scheduled task, as Task Scheduler's XML (registered with `schtasks /Create /XML`, per user, no administrator):
     * every [MINUTES] minutes from [startIso], indefinitely, `wscript //B` on [keeper]; never twice at once; runs on battery.
     */
    fun windowsTask(keeper: String, startIso: String): String = """
        |<?xml version="1.0" encoding="UTF-16"?>
        |<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
        |  <RegistrationInfo><Description>${xml("Starts Neue Master Tool again if it is not running. Settings > Claude at your desk > Keep Neue running.")}</Description></RegistrationInfo>
        |  <Triggers>
        |    <TimeTrigger>
        |      <StartBoundary>$startIso</StartBoundary>
        |      <Enabled>true</Enabled>
        |      <Repetition><Interval>PT${MINUTES}M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition>
        |    </TimeTrigger>
        |  </Triggers>
        |  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
        |  <Settings>
        |    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
        |    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
        |    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
        |    <StartWhenAvailable>true</StartWhenAvailable>
        |    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>
        |    <Enabled>true</Enabled>
        |  </Settings>
        |  <Actions Context="Author">
        |    <Exec><Command>wscript.exe</Command><Arguments>${xml("//B \"$keeper\"")}</Arguments></Exec>
        |  </Actions>
        |</Task>
        |""".trimMargin()

    /** The Mac's LaunchAgent: at sign-in and every [MINUTES] minutes, opens [bundle] in the background unless it runs. */
    fun macAgent(bundle: String, quit: String): String {
        // A person's quit holds for good; a script's hold ([HOLD]) only while younger than [HOLD_MINUTES].
        // And one written just before the Mac last started is the shutdown's own: it ends the app as ⌘Q does (B1116).
        val d = '$'
        val stale = "[ \"$d(head -n 1 ${q(quit)})\" = $HOLD ] && [ -n \"$d(find ${q(quit)} -mmin +$HOLD_MINUTES)\" ]"
        val down = "ago=$d(($d(sysctl -n kern.boottime | sed 's/^{ sec = \\([0-9]*\\).*/\\1/') - $d(stat -f %m ${q(quit)}))) && [ \"${d}ago\" -ge 0 ] && [ \"${d}ago\" -lt ${SHUTDOWN_MINUTES * 60} ]"
        val held = "if [ -e ${q(quit)} ]; then { $stale; } || { $down; } || exit 0; fi"
        val check = "$held; pgrep -f ${q("$bundle/Contents/MacOS/")} >/dev/null || open -g ${q(bundle)}"
        return """
            |<?xml version="1.0" encoding="UTF-8"?>
            |<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            |<plist version="1.0">
            |<dict>
            |  <key>Label</key><string>$AGENT</string>
            |  <key>ProgramArguments</key>
            |  <array><string>/bin/sh</string><string>-c</string><string>${xml(check)}</string></array>
            |  <key>RunAtLoad</key><true/>
            |  <key>StartInterval</key><integer>${MINUTES * 60}</integer>
            |</dict>
            |</plist>
            |""".trimMargin()
    }

    /**
     * `<data>/operator/quit`: the person quit (the window's close, the menu's Quit, ⌘Q — never a crash), its time written in
     * it; or an update, a rollback or a restart is running, [HOLD] written in it ([HOLD_MINUTES] at most). Keep Neue running
     * starts nothing while it exists, and any start deletes it.
     */
    const val QUIT = "quit"

    // ---- C: a crash at start, again and again ----

    /** A crash this soon after its run started counts as a crash at start. */
    const val AT_START_MS = 20_000L

    /**
     * The last two runs each crashed within [AT_START_MS] of starting: the app cannot open its window, so the next start
     * shows the theme-free report (which stays open, so Keep Neue running stops starting it) instead of the note that would
     * never draw. [runs] are each journal entry's (run started, crashed) times, any order; one run's several entries count once.
     * [previous] is when the run just before this launch started (its log's "started" line): the newest crashed run must be
     * that one, or a loop that was escaped by Continue would bring the report back at every launch after.
     */
    fun crashLoop(runs: List<Pair<Long, Long>>, previous: Long?): Boolean {
        if (previous == null) return false
        val last = runs.groupBy { it.first }.map { (start, es) -> start to es.minOf { it.second } }.sortedByDescending { it.first }.take(2)
        return last.size == 2 && last.first().first == previous &&
            last.all { (start, crashed) -> crashed >= start && crashed - start <= AT_START_MS }
    }

    // ---- F: a rollback across a schema change ----

    private val unchanged = Regex("""(?i)\b(no|not|unchanged|still|same|as (it|they) w(as|ere)|nothing)\b""")

    /**
     * The line of [notes] that says the database's schema changed, or null. The release notes say so in words ("The card
     * database moves to schema 4"), and say no change just as often ("No SQLite schema change (still 4)"): a line naming the
     * schema or a migration with no word of no-change is a change.
     */
    fun schemaChange(notes: String): String? = notes.lines().map { it.trim() }.firstOrNull { line ->
        Regex("""(?i)\bschema\b|\bmigrat""").containsMatchIn(line) && !unchanged.containsMatchIn(line)
    }

    /** Every release after [from] up to [to] whose notes say its schema changed: (version, the line). */
    fun schemaChanges(notes: Map<String, String>, from: String, to: String): List<Pair<String, String>> =
        notes.filterKeys { v -> AppVersion.isNewer(from, v) && !AppVersion.isNewer(to, v) }
            .mapNotNull { (v, n) -> schemaChange(n)?.let { v to it } }
            .sortedBy { AppVersion.parse(it.first) }

    /** What runs now, in words, for desk_update and desk_restart to wait on or refuse with. */
    fun busyWords(busy: List<String>): String =
        "Running now: " + busy.joinToString("; ") + ". Wait for it (wait_minutes), or pass force: true — crews resume after a restart."
}

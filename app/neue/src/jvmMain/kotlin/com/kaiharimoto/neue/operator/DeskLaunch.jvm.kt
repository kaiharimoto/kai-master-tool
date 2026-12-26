package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.MacInstall
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.LastResort
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.SecondStart
import java.io.File
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.system.exitProcess
import java.awt.EventQueue

/**
 * The desk's launching (K.2b): core's scripts written beside the installers in `<data>/updates/`, started detached, and this
 * process quit a moment later so the operator's answer reaches Claude first.
 */
actual object DeskLaunch {
    private val command: String? get() = ProcessHandle.current().info().command().orElse(null)

    /** Windows' installed launcher: an `.exe` that is not a JDK's java. */
    private val windowsExe: String?
        get() = command?.takeIf { Platform.os == DesktopOs.WINDOWS && it.endsWith(".exe", true) && !File(it).name.startsWith("java", true) }

    /** A Mac's bundle this user may write: what the swap replaces. */
    private val macBundle: String?
        get() = command?.takeIf { Platform.os == DesktopOs.MAC }?.let(MacInstall::bundleOf)
            ?.takeIf { File(it).canWrite() && File(it).parentFile?.canWrite() == true }

    actual val canInstall: Boolean get() = windowsExe != null || macBundle != null

    actual val launcher: String?
        get() = windowsExe ?: macBundle ?: command?.takeIf { Platform.os == DesktopOs.LINUX }

    actual val canKeepRunning: Boolean get() = windowsExe != null || (Platform.os == DesktopOs.MAC && command?.let(MacInstall::bundleOf) != null)

    actual val extension: String get() = Platform.os.extension

    private val pid: Long get() = ProcessHandle.current().pid()

    private fun updates(): File = File(Platform.dataDir, Unattended.UPDATES).apply { mkdirs() }

    /**
     * The app's own close (REDTEAM R8), set by `main` once the application runs: the window's close path, which flushes what
     * waits to be saved (`NeueEffects`' dispose), without a person's quit — so Keep Neue running still sees the hand-off as
     * one to come back from.
     */
    @Volatile var closeApp: (() -> Unit)? = null

    /** What waits to be saved, written and waited for a moment (`NeueHolders.closing`): set while there is a window to close. */
    @Volatile var beforeExit: (() -> Unit)? = null

    /** What is kept as the app ends in a crash (`copyAtCrash`): set with [beforeExit]. It neither throws nor waits long. */
    @Volatile var atCrash: (() -> Unit)? = null

    /** The process ended at once, with nothing of the app's own close: kai's Update, once its script is started. What waits is kept first (B702). */
    fun leave(): Nothing {
        LastResort.begin()
        SecondStart.stop()
        runCatching { beforeExit?.invoke() }.onFailure { DiagnosticLog.event("closing: ${DiagnosticLog.fault(it)}") }
        exitProcess(0)
    }

    /** [script] ready to be begun on Windows ([Unattended.windowsBegins]). */
    fun windowsScript(script: File): ProcessBuilder {
        val (words, folder) = Unattended.windowsBegins(script.absolutePath)
        return ProcessBuilder(words).directory(folder?.let(::File))
    }

    /** What waits for this process to go: one, whoever asked (Claude, the memory guard, a person's own Update). */
    internal val handOver = OneHandOver()

    /**
     * Starts [script] detached and closes this process a moment later, through the app's own close ([closeApp]) so nothing
     * waiting to be saved is lost; if that has not ended the process [CLOSE_GRACE_MS] later, it is ended.
     */
    private fun handOff(script: File, why: String): Result<Unit> = runCatching {
        val pb = when (Platform.os) {
            DesktopOs.WINDOWS -> windowsScript(script)
            else -> {
                script.setExecutable(true)
                ProcessBuilder("/usr/bin/nohup", "/bin/sh", script.absolutePath)
            }
        }
        handOver.begin { pb.redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start() }
        DiagnosticLog.event("closing for $why")
        Background.thread("closing for $why") {
            Thread.sleep(QUIT_AFTER_MS)
            val close = closeApp
            if (close != null) {
                EventQueue.invokeLater { runCatching { close() } }
                Thread.sleep(CLOSE_GRACE_MS)
                // Only when the app's own close was asked and its grace ran out (the review of G2, G11).
                DiagnosticLog.event("closing for $why: the app's close did not end the process; ending it")
            } else {
                DiagnosticLog.event("closing for $why: no window to close through; ending the process")
            }
            exitProcess(0)
        }
        Unit
    }

    actual fun install(installer: File, kept: File?, version: String, from: String, alive: File, log: File, server: Boolean): Result<Unit> {
        log.parentFile?.mkdirs()
        windowsExe?.let { exe ->
            val script = File(updates(), "neue-update.cmd")
            script.writeBytes(Unattended.cmdFile(Unattended.windows(installer.absolutePath, kept?.absolutePath, exe, alive.absolutePath, version, from, log.absolutePath, pid, quitPath(), server)))
            return handOff(script, "the update to $version")
        }
        macBundle?.let { bundle ->
            val script = File(updates(), "neue-update.sh")
            script.writeText(MacInstall.script(installer.absolutePath, bundle, pid, File(updates(), "neue-update.out").absolutePath,
                MacInstall.Check(alive.absolutePath, version, from, log.absolutePath, Unattended.aliveSeconds(server), server), quit = quitPath()))
            return handOff(script, "the update to $version")
        }
        return Result.failure(IllegalStateException("This build cannot install over itself (a development run, or a bundle this user cannot write)"))
    }

    actual fun rollback(installer: File, kept: File, version: String, to: String, log: File, why: String): Result<Unit> {
        log.parentFile?.mkdirs()
        windowsExe?.let { exe ->
            val script = File(updates(), "neue-rollback.cmd")
            script.writeBytes(Unattended.cmdFile(Unattended.windowsRollback(installer.absolutePath, kept.absolutePath, exe, version, to, log.absolutePath, pid, why, quitPath())))
            return handOff(script, "putting $to back")
        }
        macBundle?.let { bundle ->
            // The kept image swapped in as an update is (no check: the build it brings back already ran here).
            log.appendText("${Unattended.ROLLED_BACK} $version to $to: $why\n")
            val script = File(updates(), "neue-rollback.sh")
            script.writeText(MacInstall.script(kept.absolutePath, bundle, pid, File(updates(), "neue-update.out").absolutePath, quit = quitPath()))
            return handOff(script, "putting $to back")
        }
        return Result.failure(IllegalStateException("This build cannot put another in its place"))
    }

    actual fun restart(): Result<Unit> {
        val script: File = when {
            windowsExe != null -> File(updates(), "neue-restart.cmd").apply { writeBytes(Unattended.cmdFile(Unattended.windowsRestart(windowsExe!!, pid, updateLog().absolutePath, quitPath()))) }
            macBundle != null || (Platform.os == DesktopOs.MAC && command?.let(MacInstall::bundleOf) != null) ->
                File(updates(), "neue-restart.sh").apply { writeText(Unattended.shRestart(listOf("open", command!!.let(MacInstall::bundleOf)!!), pid, quitPath())) }
            Platform.os == DesktopOs.LINUX && command != null -> {
                val args = ProcessHandle.current().info().arguments().orElse(emptyArray()).toList()
                File(updates(), "neue-restart.sh").apply { writeText(Unattended.shRestart(listOf(command!!) + args, pid, quitPath())) }
            }
            else -> return Result.failure(IllegalStateException("This run cannot start itself again"))
        }
        return handOff(script, "a restart")
    }

    actual fun keepRunning(on: Boolean): Result<Unit> = runCatching {
        when (Platform.os) {
            DesktopOs.WINDOWS -> windowsKeep(on)
            DesktopOs.MAC -> macKeep(on)
            else -> error("Keep Neue running is for Windows and the Mac")
        }
    }

    private fun quitFile(): File = File(File(Platform.dataDir, "operator"), Unattended.QUIT)

    /** The quit file's path for a script to hold (`Unattended.HOLD`), its folder made so the script can write there. */
    fun quitPath(): String = quitFile().apply { parentFile?.mkdirs() }.absolutePath

    /** `<data>/operator/update.log`, where a script says what it did (a forced end of the old process among it). */
    fun updateLog(): File = File(File(Platform.dataDir, "operator"), Unattended.LOG).apply { parentFile?.mkdirs() }

    actual fun quitting() {
        runCatching { quitFile().apply { parentFile.mkdirs() }.writeText(System.currentTimeMillis().toString()) }
    }

    actual fun started() {
        runCatching { quitFile().delete() }
    }

    private fun keeperFiles(): List<File> = when (Platform.os) {
        DesktopOs.WINDOWS -> listOf(File(Platform.dataDir, "operator/keep-running.vbs"), File(startupFolder(), "${Unattended.TASK}.vbs"))
        DesktopOs.MAC -> listOf(File(System.getProperty("user.home"), "Library/LaunchAgents/${Unattended.AGENT}.plist"))
        else -> emptyList()
    }

    actual fun keepRunningLeft(): Boolean = keeperFiles().any { it.isFile }

    private fun run(vararg cmd: String, mayFail: Boolean = false): String {
        val p = ProcessBuilder(*cmd).redirectErrorStream(true).start()
        val out = p.inputStream.bufferedReader().readText()
        if (!p.waitFor(30, TimeUnit.SECONDS)) { p.destroyForcibly(); error("${cmd.first()} did not answer") }
        if (p.exitValue() != 0 && !mayFail) error("${cmd.first()} said: ${out.trim().take(300)}")
        return out
    }

    private fun startupFolder(): File =
        File(System.getenv("APPDATA").orEmpty(), "Microsoft\\Windows\\Start Menu\\Programs\\Startup")

    private fun windowsKeep(on: Boolean) {
        val dir = File(Platform.dataDir, "operator").apply { mkdirs() }
        val keeper = File(dir, "keep-running.vbs")
        val task = File(dir, "keep-running.xml")
        val startup = File(startupFolder(), "${Unattended.TASK}.vbs")
        if (!on) {
            run("schtasks", "/Delete", "/TN", Unattended.TASK, "/F", mayFail = true)
            startup.delete(); keeper.delete(); task.delete()
            return
        }
        val exe = windowsExe ?: error("Not an installed build")
        val text = Unattended.vbsFile(Unattended.windowsKeeper(exe, quitFile().absolutePath))
        keeper.writeBytes(text)
        task.writeBytes(Unattended.vbsFile(Unattended.windowsTask(keeper.absolutePath, LocalDateTime.now().withNano(0).format(DateTimeFormatter.ISO_LOCAL_DATE_TIME))))
        run("schtasks", "/Create", "/TN", Unattended.TASK, "/XML", task.absolutePath, "/F")
        // At sign-in: the Startup folder runs the same check (a scheduled task at log-on needs an administrator).
        startup.parentFile?.mkdirs()
        startup.writeBytes(text)
    }

    private fun macKeep(on: Boolean) {
        val agents = File(System.getProperty("user.home"), "Library/LaunchAgents").apply { mkdirs() }
        val plist = File(agents, "${Unattended.AGENT}.plist")
        val uid = run("id", "-u").trim()
        run("launchctl", "bootout", "gui/$uid/${Unattended.AGENT}", mayFail = true)
        if (!on) { plist.delete(); return }
        val bundle = command?.let(MacInstall::bundleOf) ?: error("Not an installed build")
        plist.writeText(Unattended.macAgent(bundle, quitFile().absolutePath))
        run("launchctl", "bootstrap", "gui/$uid", plist.absolutePath)
    }

    private const val QUIT_AFTER_MS = 1_500L
    private const val CLOSE_GRACE_MS = 15_000L
}

/**
 * One script at a time waits for this process to go. It goes on for some seconds after the first is begun, and a second begun
 * meanwhile would wait for the same process: a restart's would start the old build in the middle of the installer's work, and the
 * check would find that one alive and put a good update back.
 */
internal class OneHandOver {
    private val taken = AtomicBoolean(false)

    /** [starts] the script, unless another waits already; one that could not be started leaves the way free. */
    fun begin(starts: () -> Unit) {
        check(taken.compareAndSet(false, true)) { "An update or a restart is already under way." }
        try {
            starts()
        } catch (e: Throwable) {
            taken.set(false)
            throw e
        }
    }
}

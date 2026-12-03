package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.update.DesktopOs
import java.io.File

/**
 * Keeping the desk awake while a campaign runs (`X.md` §11), by a child process that holds the request and dies with the
 * app: Windows, a PowerShell holding `SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED)` (the build has no JNA);
 * macOS, `caffeinate -i -w <our pid>`; Linux, `systemd-inhibit --what=idle:sleep`, and where there is none, said.
 */
actual object KeepAwake {
    @Volatile private var child: Process? = null

    actual val held: Boolean get() = child?.isAlive == true

    actual fun hold(): String? = synchronized(this) {
        if (held) return null
        val pid = ProcessHandle.current().pid()
        val args = when (Platform.os) {
            DesktopOs.WINDOWS -> WinScripts.powershell(WinScripts.keepAwake(pid))
            DesktopOs.MAC -> listOf("caffeinate", "-i", "-w", pid.toString())
            DesktopOs.LINUX -> listOf("systemd-inhibit", "--what=idle:sleep", "--who=Neue Master Tool", "--why=A Heavy Swarm campaign is running", "--mode=block", "tail", "--pid=$pid", "-f", "/dev/null")
            else -> return "This system has no way to stay awake that the app knows."
        }
        return try {
            if (Platform.os == DesktopOs.WINDOWS) {
                // The script says HELD once Windows took the request: until then nothing is held, whatever was started.
                val p = ProcessBuilder(args).redirectErrorStream(true).start()
                val said = java.util.concurrent.CountDownLatch(1)
                Background.thread("keep awake") {
                    runCatching { p.inputStream.bufferedReader().useLines { lines -> lines.forEach { if (it.trim() == WinScripts.HELD) said.countDown() } } }
                }
                if (!said.await(20, java.util.concurrent.TimeUnit.SECONDS) || !p.isAlive) {
                    p.destroy()
                    return "Windows did not take the request to stay awake: it may sleep while the campaign runs."
                }
                child = p
                return null
            }
            val p = ProcessBuilder(args).redirectErrorStream(true).redirectOutput(ProcessBuilder.Redirect.DISCARD).start()
            child = p
            Background.thread("keep awake") { runCatching { p.waitFor() } }
            null
        } catch (t: Throwable) {
            if (Platform.os == DesktopOs.LINUX) "systemd-inhibit is not on this computer: it may sleep while the campaign runs." else "It could not be held: ${t.message}"
        }
    }

    actual fun release() = synchronized(this) {
        child?.destroy()
        child = null
    }
}

/** Starting at login (`X.md` §11): the Run key on Windows, a LaunchAgent on macOS, an autostart file on Linux. */
actual object LoginStart {
    private const val NAME = "NeueMasterTool"

    actual fun set(on: Boolean): String? = runCatching {
        val exe = ProcessHandle.current().info().command().orElse(null) ?: return "The app's own program could not be found."
        val home = File(System.getProperty("user.home") ?: return "No home folder.")
        when (Platform.os) {
            DesktopOs.WINDOWS -> {
                // Through PowerShell's encoded command, so the path's spaces and quotes reach the registry as written.
                val p = ProcessBuilder(WinScripts.powershell(WinScripts.runKey(NAME, exe, on))).redirectErrorStream(true).start()
                val out = p.inputStream.bufferedReader().readText()
                if (p.waitFor() != 0 || WinScripts.DONE !in out) "Windows did not take the start entry." else null
            }
            DesktopOs.MAC -> {
                val f = File(home, "Library/LaunchAgents/com.kaiharimoto.neue.login.plist")
                if (on) {
                    f.parentFile.mkdirs()
                    f.writeText(
                        """<?xml version="1.0" encoding="UTF-8"?>
                        |<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
                        |<plist version="1.0"><dict>
                        |<key>Label</key><string>com.kaiharimoto.neue.login</string>
                        |<key>ProgramArguments</key><array><string>${xml(exe)}</string></array>
                        |<key>RunAtLoad</key><true/>
                        |</dict></plist>
                        |""".trimMargin(),
                    )
                } else {
                    f.delete()
                }
                null
            }
            DesktopOs.LINUX -> {
                val f = File(System.getenv("XDG_CONFIG_HOME")?.let(::File) ?: File(home, ".config"), "autostart/neue-master-tool.desktop")
                if (on) {
                    f.parentFile.mkdirs()
                    f.writeText("[Desktop Entry]\nType=Application\nName=Neue Master Tool\nExec=\"$exe\"\nX-GNOME-Autostart-enabled=true\n")
                } else {
                    f.delete()
                }
                null
            }
            else -> "This system's start at login is not one the app knows."
        }
    }.getOrElse { "It could not be set: ${it.message}" }

    private fun xml(s: String) = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
}

/**
 * The PowerShell scripts Heavy Swarm runs on Windows (the X.2 review), sent as `-EncodedCommand` (UTF-16LE, base64) so no
 * quoting rule of the command line can change them; each says a word when it has done its work. Pure, so tested.
 */
internal object WinScripts {
    const val HELD = "HELD"
    const val DONE = "DONE"
    const val RUN_KEY = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"

    fun powershell(script: String): List<String> =
        listOf("powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encode(script))

    fun encode(script: String): String = java.util.Base64.getEncoder().encodeToString(script.toByteArray(Charsets.UTF_16LE))

    /** [s] as a single-quoted PowerShell string: its quotes doubled, nothing else read. */
    fun quote(s: String): String = "'" + s.replace("'", "''") + "'"

    /** Holds the system awake (`ES_CONTINUOUS | ES_SYSTEM_REQUIRED`) while the process [pid] lives, saying HELD once it does. */
    fun keepAwake(pid: Long): String =
        "Add-Type -Name P -Namespace W -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint SetThreadExecutionState(uint e);'; " +
            "if ([W.P]::SetThreadExecutionState([uint32]2147483649) -eq 0) { exit 1 }; Write-Output '$HELD'; [Console]::Out.Flush(); " +
            "while (Get-Process -Id $pid -ErrorAction SilentlyContinue) { Start-Sleep 30 }"

    /** The Run entry [name] set to the quoted [exe] (on), or taken out; says DONE when it has. */
    fun runKey(name: String, exe: String, on: Boolean): String =
        if (on) "Set-ItemProperty -Path ${quote(RUN_KEY)} -Name ${quote(name)} -Value ${quote("\"" + exe + "\"")} -ErrorAction Stop; Write-Output '$DONE'"
        else "Remove-ItemProperty -Path ${quote(RUN_KEY)} -Name ${quote(name)} -ErrorAction SilentlyContinue; Write-Output '$DONE'"
}

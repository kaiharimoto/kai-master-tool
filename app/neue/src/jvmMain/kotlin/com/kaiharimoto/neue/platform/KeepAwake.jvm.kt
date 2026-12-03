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
            DesktopOs.WINDOWS -> listOf(
                "powershell", "-NoProfile", "-NonInteractive", "-Command",
                "Add-Type -Name P -Namespace W -MemberDefinition '[DllImport(\"kernel32.dll\")] public static extern uint SetThreadExecutionState(uint e);';" +
                    " [W.P]::SetThreadExecutionState([uint32]2147483649) | Out-Null; while (Get-Process -Id $pid -ErrorAction SilentlyContinue) { Start-Sleep 30 }",
            )
            DesktopOs.MAC -> listOf("caffeinate", "-i", "-w", pid.toString())
            DesktopOs.LINUX -> listOf("systemd-inhibit", "--what=idle:sleep", "--who=Neue Master Tool", "--why=A Heavy Swarm campaign is running", "--mode=block", "tail", "--pid=$pid", "-f", "/dev/null")
            else -> return "This system has no way to stay awake that the app knows."
        }
        return try {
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
                val key = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"
                val args = if (on) listOf("reg", "add", key, "/v", NAME, "/t", "REG_SZ", "/d", "\"$exe\"", "/f") else listOf("reg", "delete", key, "/v", NAME, "/f")
                val code = ProcessBuilder(args).redirectErrorStream(true).redirectOutput(ProcessBuilder.Redirect.DISCARD).start().waitFor()
                if (code != 0 && on) "Windows did not take the start entry." else null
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

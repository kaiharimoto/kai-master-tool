package com.kaiharimoto.mastertool.core.operator

import java.io.File
import java.lang.reflect.Method
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * The Windows scripts as this build writes them, put in `build/windows-scripts/` for build-app.yml's job "Windows
 * scripts", which runs each one on a real Windows machine with no console, against stand-ins, and reads what it did
 * (`tools/harness/WinScripts.java`; IMPROVEMENTS #36). Every other test reads these scripts as text; 1.2.19's update
 * waited no time because `timeout` needs a console, and text cannot show that.
 *
 * Paths are `@DIR@\…`, the program's name `@IMAGE@` and the process to wait for [PID], replaced by the runner with each
 * scenario's own. The scripts are called by their parameter count, not their signature: the update scripts gain parameters
 * (the quit file, 2026-12-08) and this test must not be the thing that stops them; a count it does not know fails here.
 */
class WindowsScriptsExportTest {
    private val dir = File("build/windows-scripts")

    private fun calls(name: String): List<Method> = Unattended::class.java.methods.filter { it.name == name }

    private fun call(name: String, vararg byCount: Pair<Int, Array<Any?>>): String? {
        val ms = calls(name)
        if (ms.isEmpty()) return null
        val m = ms.firstOrNull { c -> byCount.any { it.first == c.parameterCount } }
            ?: fail("Unattended.$name takes ${ms.map { it.parameterCount }} parameters; WindowsScriptsExportTest knows ${byCount.map { it.first }}")
        return m.invoke(Unattended, *byCount.first { it.first == m.parameterCount }.second) as String
    }

    private fun constant(name: String): Any? =
        runCatching { Unattended::class.java.getDeclaredField(name).apply { isAccessible = true }.get(null) }.getOrNull()
            ?: runCatching { Unattended::class.java.getMethod("get" + name.replaceFirstChar { it.uppercase() }).invoke(Unattended) }.getOrNull()

    @Test
    fun theScriptsAreWrittenForTheWindowsRunner() {
        dir.deleteRecursively()
        dir.mkdirs()
        val written = linkedMapOf<String, String>()
        call(
            "windows",
            8 to arrayOf<Any?>(NEW, KEPT, EXE, ALIVE, VERSION, FROM, LOG, PID),
            9 to arrayOf<Any?>(NEW, KEPT, EXE, ALIVE, VERSION, FROM, LOG, PID, QUIT),
            // The tenth is whether the check asks for the server too (Unattended.needsServer); off, as a desk with the operator off.
            10 to arrayOf<Any?>(NEW, KEPT, EXE, ALIVE, VERSION, FROM, LOG, PID, QUIT, false),
        )?.let { written["update.cmd"] = it }
        // The same as an update asked for through the operator, whose server was open: the new build's has to open too.
        call("windows", 10 to arrayOf<Any?>(NEW, KEPT, EXE, ALIVE, VERSION, FROM, LOG, PID, QUIT, true))?.let { written["update-served.cmd"] = it }
        call(
            "windowsRollback",
            8 to arrayOf<Any?>(NEW, KEPT, EXE, VERSION, FROM, LOG, PID, "three crashes within the hour"),
            9 to arrayOf<Any?>(NEW, KEPT, EXE, VERSION, FROM, LOG, PID, "three crashes within the hour", QUIT),
        )?.let { written["rollback.cmd"] = it }
        call("windowsRestart", 2 to arrayOf<Any?>(EXE, PID), 4 to arrayOf<Any?>(EXE, PID, LOG, QUIT))?.let { written["restart.cmd"] = it }
        call("windowsManual", 5 to arrayOf<Any?>(NEW, EXE, PID, LOG, QUIT))?.let { written["manual.cmd"] = it }
        call("windowsKeeper", 2 to arrayOf<Any?>(EXE, QUIT))?.let { written["keeper.vbs"] = it }
        assertTrue("update.cmd" in written && "keeper.vbs" in written, "the update and the keeper are always written: $written")
        written.forEach { (file, text) ->
            // The runner replaces these; a script that lost one would be run against the wrong files.
            assertTrue(DIR in text, "$file names no @DIR@ path")
            // As the app writes them (DeskLaunch), so what runs there is what runs on a person's computer.
            dir.resolve(file).writeBytes(if (file.endsWith(".vbs")) Unattended.vbsFile(text) else Unattended.cmdFile(text))
        }
        val hold = constant("HOLD") as? String
        val props = buildString {
            appendLine("# Written by WindowsScriptsExportTest: what this build's scripts are, for tools/harness/WinScripts.java")
            appendLine("scripts=${written.keys.joinToString(",")}")
            appendLine("pid=$PID")
            appendLine("version=$VERSION")
            appendLine("from=$FROM")
            appendLine("aliveSeconds=${constant("ALIVE_SECONDS")}")
            constant("WAIT_CEILING")?.let { appendLine("waitCeiling=$it") }
            hold?.let { appendLine("hold=$it") }
            constant("HOLD_MINUTES")?.let { appendLine("holdMinutes=$it") }
            appendLine("words=${listOf("INSTALLING", "INSTALLED", "ALIVE", "ROLLED_BACK", "FAILED").joinToString(",") { "$it:${constant(it)}" }}")
        }
        dir.resolve("scripts.properties").writeText(props)
    }

    private companion object {
        const val DIR = "@DIR@"
        const val NEW = "$DIR\\new.msi"
        const val KEPT = "$DIR\\kept.msi"
        // The program's name is a placeholder too: the scripts wait on the old process by its pid and this name together, and
        // end the new build by it, so the runner gives each scenario's stand-in program its own (run 47983668939: with
        // neue.cmd here, no stand-in ever had the scripts' image, and no wait waited).
        const val EXE = "$DIR\\@IMAGE@.exe"
        const val ALIVE = "$DIR\\alive.json"
        const val LOG = "$DIR\\update.log"
        const val QUIT = "$DIR\\quit"
        const val VERSION = "9.9.9"
        const val FROM = "9.9.8"
        const val PID = 987654321L
    }
}

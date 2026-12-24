package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.SightNode
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The operator's laws (Phase K, `K.md` §2): its tools are not Ai's, Ai's code never reaches it, its switches are the
 * person's and this device's, nothing but Settings' own controls changes them, and keys never leave.
 */
class OperatorLawTest {
    private fun sources(root: String) = File(root).walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()

    @Test
    fun itsToolsAreNotAis() {
        val ai = AiTools.all.map { it.name }.toSet()
        assertTrue(OperatorTools.names.none { it in ai }, "an operator tool is one of Ai's")
        assertTrue(OperatorTools.operate.none { it.name in ai }, "an operator tool is one of Ai's")
        assertTrue(OperatorTools.all.all { it.readOnly && !it.destructive }, "the read side only reads")
        assertTrue(OperatorTools.operate.all { it.destructive && !it.readOnly }, "every operate tool says it changes things")
    }

    @Test
    fun onlyTheOperatorMakesAnOperatorRun() {
        // K.2 (`K.md` §2 law 3): Ai's harness answers "as the person" only inside an OperatorRun, and only neue/operator makes one.
        val make = Regex("""\bOperatorRun\(""")
        val roots = listOf("src/sharedMain/kotlin", "src/jvmMain/kotlin", "src/androidMain/kotlin", "../core/src/commonMain/kotlin",
            "../table/src", "../builder/src")
        val all = roots.flatMap { sources(it) }
        assertTrue(all.size > 500, "read ${all.size} files: looking in the wrong place")
        val makers = all.filter { f -> f.readLines().any { make.containsMatchIn(it) && "class OperatorRun" !in it } }
            .filter { "/neue/operator/" !in it.invariantSeparatorsPath }
        assertTrue(makers.isEmpty(), "an OperatorRun is made outside neue/operator: ${makers.map { it.name }}")
    }

    @Test
    fun aisCodeNeverReachesTheOperator() {
        val ai = listOf("src/sharedMain", "src/jvmMain", "src/androidMain").flatMap { sources("$it/kotlin/com/kaiharimoto/neue/ai") }
        assertTrue(ai.size > 20, "read ${ai.size} files of neue/ai: looking in the wrong place")
        // AiHost may read the run's element ([OperatorRun]) to answer as the person; nothing in neue/ai names the operator's code.
        val found = ai.filter { f -> f.readLines().any { "neue.operator" in it || "OperatorTools" in it || Regex("""\bOperatorRun\(""").containsMatchIn(it) } }
        assertTrue(found.isEmpty(), "neue/ai names the operator: ${found.map { it.name }}")
    }

    @Test
    fun itsSwitchesAreThisDevicesAndThePersons() {
        assertTrue("operator" in SyncedPrefs.DEVICE)
        assertFalse("operator" in SyncedPrefs.SYNCED)
        assertTrue("operator" in AiSettings.INTERNAL)
        assertTrue("operator" in InboundPath.DEVICE_FOLDERS)
        assertTrue(InboundPath.safe("operator/log.jsonl") == null, "a sync or restore never brings the log")
    }

    @Test
    fun noActionPaletteOrCommandTurnsItOn() {
        assertTrue(DeskAction.entries.none { "OPERATOR" in it.name || "CLAUDE" in it.name }, "a key or run_action names the operator")
        val shortcuts = File("../core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/input/DeskShortcuts.kt").readText()
        assertFalse(Regex("""(?i)operator|claude at your desk""").containsMatchIn(shortcuts), "the keyboard's table names the operator")
        // Only the operator's own package changes its switches: no `copy(operator = …)` anywhere else.
        val writes = Regex("""copy\(\s*operator\s*=""")
        val outside = listOf("src/sharedMain", "src/jvmMain", "src/androidMain").flatMap { sources("$it/kotlin") }
            .filter { "/operator/" !in it.invariantSeparatorsPath && writes.containsMatchIn(it.readText()) }
        assertTrue(outside.isEmpty(), "the operator's switches are changed outside neue/operator: ${outside.map { it.name }}")
        // And inside it, only through OperatorCenter.update, which only Settings' section and the bar's Disconnect call.
        val callers = listOf("src/sharedMain", "src/jvmMain").flatMap { sources("$it/kotlin") }
            .filter { f -> Regex("""\b(operator|op)\.update\s*\{""").containsMatchIn(f.readText()) }.map { it.name }.toSet()
        assertTrue(callers.all { it in setOf("OperatorSettings.kt") }, "the switches are changed from $callers")
        // The palette, the menu bar and the slash commands never name it.
        val palette = listOf("src/sharedMain/kotlin/com/kaiharimoto/neue/NeuePalette.kt", "src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiState.kt")
        palette.map(::File).filter { it.isFile }.forEach { f -> assertFalse(Regex("""(?i)\bh\.operator\b|OperatorCenter""").containsMatchIn(f.readText()), "${f.name} reaches the operator") }
    }

    @Test
    fun refusedPathsAreRefused() {
        val desk = FakeDesk()
        val host = OperatorHost(desk)
        listOf(
            "..", "../x", "ai/../../etc", "/etc/passwd", "C:/Windows/win.ini", "secrets", "secrets/credentials.json", "secrets/x",
            "browser", "browser/Default/Cookies", "cli-run/mcp-1.json", "ai/credentials.json", "ai/out", "ai/keys/credentials.json", "ai/keys",
        ).forEach { p -> assertFailsWith<Exception>(p) { host.resolve(p) } }
        // Ordinary files read.
        listOf("logs/neue.log", "ai/crews/c1/log-1000.jsonl", "").forEach { host.resolve(it) }
    }

    @Test
    fun noAnswerCarriesAPlantedSecret() = runBlocking {
        val desk = FakeDesk()
        val host = OperatorHost(desk)
        fun ask(name: String, vararg args: Pair<String, Any>) = runBlocking {
            host.call(Part.ToolUse("t", name, JsonObject(args.associate { (k, v) -> k to (if (v is Number) JsonPrimitive(v) else JsonPrimitive(v.toString())) })))
        }
        val answers = listOf(
            ask(OperatorTools.STATUS),
            ask(OperatorTools.FILES, "depth" to 4),
            ask(OperatorTools.FILES, "path" to "secrets"),
            ask(OperatorTools.FILES, "path" to "ai", "depth" to 4),
            ask(OperatorTools.READ, "path" to "ai/notes.md"),
            ask(OperatorTools.READ, "path" to "secrets/credentials.json"),
            ask(OperatorTools.READ, "path" to "ai/credentials.json"),
            ask(OperatorTools.READ, "path" to "ai/keys/credentials.json"),
            ask(OperatorTools.READ, "path" to "browser/Default/Cookies"),
            ask(OperatorTools.READ, "path" to "cli-run/mcp-1.json"),
            ask(OperatorTools.LOG),
            ask(OperatorTools.RUNS),
            ask(OperatorTools.RUNS, "id" to "c1"),
            ask(OperatorTools.RUNS, "id" to "camp1"),
            ask(OperatorTools.PREFS),
        )
        answers.forEach { a ->
            assertFalse(FakeDesk.SECRET in a.content, "${a.name} carried the planted secret: ${a.content.take(300)}")
            assertFalse(desk.token!! in a.content, "${a.name} carried the token")
        }
        // The leaked copy is withheld in place, the rest of the file read.
        assertTrue("written by mistake" in answers[4].content && OperatorHost.WITHHELD in answers[4].content)
        // The refused folder is named, never opened.
        assertTrue("[refused" in answers[1].content && "credentials.json" !in answers[1].content.substringAfter("secrets/").substringBefore("\n"))
        Unit
    }

    /** What of a kept value may turn up: a part of one that is a document, and one that a cut goes through. */
    @Test
    fun aPartOfAKeptValueIsWithheldToo() {
        val token = "madeup-" + ('a'..'z').joinToString("") + "-0123456789"
        // One as short as this is looked for whole.
        val short = "kept-k9x2q7w4z1b"
        val desk = object : OperatorDesk by FakeDesk() {
            override fun secrets() = listOf("""{"refresh":"$token","account":"someone"}""", short)
            override suspend fun tree() = Result.success(SightNode("button", "n".repeat(110) + " " + short, "d".repeat(113) + short))
        }
        val host = OperatorHost(desk)
        fun ask(name: String, vararg args: Pair<String, JsonPrimitive>) = runBlocking { host.call(Part.ToolUse("t", name, JsonObject(args.toMap()))).content }
        // Any eight of its characters in a row.
        fun clean(words: String) = assertTrue((token.windowed(8) + short.windowed(8)).none { it in words }, words.take(400))
        java.io.File(desk.data, "ai/notes.md").writeText("Sent $token by mistake.\n" + "A line of words.\n".repeat(40_000) + "And again: $token\nend")
        val read = ask(OperatorTools.READ, "path" to JsonPrimitive("ai/notes.md"))
        assertTrue("by mistake" in read, read.take(200)); clean(read)
        val end = ask(OperatorTools.READ, "path" to JsonPrimitive("ai/notes.md"), "tail" to JsonPrimitive(2))
        assertTrue("And again" in end && "end" in end, end); clean(end)
        assertTrue("nnn" in ask(OperatorTools.TREE)); clean(ask(OperatorTools.TREE))
        // As an address writes it, and as JSON does.
        java.io.File(desk.data, "ai/notes.md").writeText("a=${short.replace("-", "%2D")} b=${short.replace("k", "\\u006b")} end")
        ask(OperatorTools.READ, "path" to JsonPrimitive("ai/notes.md")).let { assertTrue("end" in it, it); assertFalse("k9x2q7w4" in it || "9x2q7w4z1b" in it, it) }
        // The end of a file of one line, begun inside a key.
        for (last in listOf("", "\n")) {
            java.io.File(desk.data, "ai/notes.md").writeText(short + "x".repeat(4 * 1024 * 1024 - 9 - last.length) + last)
            ask(OperatorTools.READ, "path" to JsonPrimitive("ai/notes.md"), "tail" to JsonPrimitive(5)).let {
                assertTrue("xxxx" in it, it.take(300)); assertFalse(short.takeLast(9) in it, it.take(300))
            }
        }
        // A crew's words are cut at 80 to 600 characters: the key lies over each of them.
        for (cut in listOf(80, 120, 140, 160, 200, 300, 600)) for (key in listOf(token, short)) {
            val words = "x".repeat(cut - 13) + " " + key
            val entries = listOf(
                CrewEntry(1, 1_000, "t1", kind = CrewEntry.SPAWNED, text = words, role = "worker", parent = "root", steps = 40),
                CrewEntry(2, 1_100, "t1", kind = CrewEntry.STARTED),
                CrewEntry(3, 1_200, "t1", kind = CrewEntry.PROGRESS, text = words),
                CrewEntry(4, 1_300, "t1", kind = CrewEntry.REPORT, text = words),
                CrewEntry(5, 1_400, "t1", kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = words),
            )
            java.io.File(desk.data, "ai/crews/c1/log-1000.jsonl").writeText(entries.joinToString("\n") { CrewLog.line(it) } + "\n")
            clean(ask(OperatorTools.RUNS))
            clean(ask(OperatorTools.RUNS, "id" to JsonPrimitive("c1")).also { assertTrue("brief: xxx" in it, it) })
            clean(ask(OperatorTools.RUNS, "id" to JsonPrimitive("c1"), "brief" to JsonPrimitive(true)))
            clean(ask(OperatorTools.STATUS))
            clean(ask(OperatorTools.DIGEST))
        }
    }

    /**
     * AUTONOMY §4.4: the paired measures read no model's words (a run's failure, a crash's headline or log, an answer's text or
     * reason, a note), and the hours they are read against are written by the app's own minute line alone.
     */
    @Test
    fun theMeasuresReadOnlyWhatTheAppsCodeWrote() {
        // Its code, not its imports: a package is named `…ai.trace`, a field is not read so.
        val measures = File("../core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/operator/PairedMeasures.kt").readLines()
            .filterNot { it.startsWith("import ") || it.startsWith("package ") }.joinToString("\n")
        listOf(".failure", ".headline", ".why", ".note", ".answer", ".trace", ".log", ".running", ".words").forEach {
            assertFalse(Regex(Regex.escape(it) + """\b""").containsMatchIn(measures), "PairedMeasures reads $it")
        }
        val writers = (listOf("src/sharedMain", "src/jvmMain", "src/androidMain").flatMap { sources("$it/kotlin") } +
            sources("../core/src/commonMain/kotlin"))
            .filter { "RunHours.write(" in it.readText() }.map { it.name }.toSet()
        assertEquals(setOf("RunHoursKeeper.kt"), writers, "who writes the hours")
    }
}

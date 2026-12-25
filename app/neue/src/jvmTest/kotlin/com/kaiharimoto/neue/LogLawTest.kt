package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The app's log is what people send with a report, so what is written there names nothing a person named: no deck, web, event,
 * course or card, nobody at a table, no phone (B1040). An id says which one it was. This reads each call that writes to it.
 */
class LogLawTest {
    private val roots = listOf("src/sharedMain/kotlin", "src/jvmMain/kotlin", "src/androidMain/kotlin", "../table/src", "../builder/src", "../core/src/commonMain", "../androidApp/src/main").map(::File)
    private val writes = Regex("""DiagnosticLog\.(event|note)\(|RemoteDevices\.logLine\(|\blog\("""")
    private val named = Regex("""\b(\w*([dD]eck|[wW]eb|[eE]vent|[cC]ourse|[sS]eminar|[dD]evice|[pP]hone|[pP]layer|[pP]eer|[gG]uest|[sS]eat|[mM]ember|[rR]oom|[cC]ard|[pP]resentation|[wW]orld|[rR]equest|[eE]ntry|[bB]uilder|[oO]pponent|[cC]ampaign|[sS]tored|[sS]kill)|it|c|d|p|s)[?!]*\.(name|title|nick|deckName)\b|\b(deckName|peer|title|hostname)\b|[$](name|who|nick)\b""")

    /** Where the name is a file's of the app's own: the effects library's lists; and a JVM option's. */
    private val own = setOf("Effects.kt", "RestGiveBack.kt")

    /** The words of the call that opens at [at] in [text], up to the bracket that closes it. */
    private fun call(text: String, at: Int): String {
        var open = 0
        for (i in at until text.length) when (text[i]) {
            '(' -> open++
            ')' -> if (--open == 0) return text.substring(at, i)
        }
        return text.substring(at)
    }

    /** What is said of a kind (`state.name`) or put into one that takes names out is no name. */
    private fun breaches(text: String): List<String> =
        writes.findAll(text).map { call(text, it.range.first) }
            .filter { named.containsMatchIn(it.replace(Regex("""\b(state|kind|tier|verdict)\.name\b|unnamed\([^)]*\)"""), "")) }.toList()

    @Test
    fun theLogNamesNothingAPersonNamed() {
        val files = roots.flatMap { it.walkTopDown() }.filter { it.isFile && it.extension == "kt" && "Test/" !in it.path }
        assertTrue(files.sumOf { writes.findAll(it.readText()).count() } > 100, "read the calls")
        assertEquals(emptyList(), files.filter { it.name !in own }.flatMap { f -> breaches(f.readText()).map { "${f.name}: ${it.take(200)}" } })
    }

    @Test
    fun aNameIsSeen() {
        assertEquals(1, breaches("""DiagnosticLog.event("training on ${'$'}{deck.name.ifBlank { id }} by ${'$'}by")""").size)
        assertEquals(1, breaches("""log("Remote: ${'$'}{request!!.name.take(40)}: paired")""").size)
        for (name in listOf("mine.entry.name", "h.builder.name", "guest.nick")) assertEquals(1, breaches("DiagnosticLog.event(\"on ${'$'}{$name}\")").size, name)
        assertEquals(1, breaches("DiagnosticLog.event(\"on ${'$'}name\")").size)
        assertEquals(0, breaches("""DiagnosticLog.event("study ended: ${'$'}{it.state.name.lowercase()}")""").size)
    }
}

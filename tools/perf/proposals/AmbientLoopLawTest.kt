package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A loop that sleeps and wakes by itself is ambient until it says otherwise (docs/PERFORMANCE.md §1–§2): Neue 1.2.18 drew
 * 33 frames a second all night through loops that never rested. Every `while`, `do`, `for` or `repeat` in shipped code whose
 * body suspends in `delay(` or `withFrameNanos`/`withFrameMillis` either waits on `Ambient.awaitAwake()` in that body, or is
 * marked on its own line or the line above with `// not ambient: <why>` — work that is paced (a download, a retry), content
 * someone asked for (a presentation's clock, a recording), or a wait that asks for nothing at rest.
 *
 * Read from the sources, as the other law tests read them: a new loop decides which it is.
 */
class AmbientLoopLawTest {
    private val roots = listOf(
        File("src/sharedMain/kotlin"), File("src/jvmMain/kotlin"), File("src/androidMain/kotlin"),
        File("../table/src/commonMain/kotlin"), File("../table/src/androidMain/kotlin"), File("../table/src/wasmJsMain/kotlin"),
    )

    private val loop = Regex("""\b(while\s*\(|do\s*\{|for\s*\(|repeat\s*\()""")
    private val sleeps = Regex("""\bdelay\(|\bwithFrameNanos\b|\bwithFrameMillis\b""")
    private val marker = "not ambient:"

    /** A loop that sleeps: where it starts, and whether its body waits on Ambient or is marked. */
    private class Found(val file: File, val line: Int, val text: String, val awaits: Boolean, val marked: Boolean)

    private fun code(line: String): String {
        val noStrings = line.replace(Regex(""""(?:\\.|[^"\\])*""""), "\"\"").replace(Regex("""'(?:\\.|[^'\\])'"""), "' '")
        val c = noStrings.indexOf("//")
        return if (c < 0) noStrings else noStrings.substring(0, c)
    }

    private fun loops(file: File): List<Found> {
        val lines = file.readLines()
        // The file's code, strings and comments blanked, one line per line, so an offset gives a line.
        val text = lines.joinToString("\n") { code(it) }
        val lineAt = IntArray(text.length + 1)
        var n = 0
        for (k in text.indices) { lineAt[k] = n; if (text[k] == '\n') n++ }
        lineAt[text.length] = n
        fun close(from: Int, openCh: Char, closeCh: Char): Int {
            var d = 0
            for (k in from until text.length) {
                if (text[k] == openCh) d++ else if (text[k] == closeCh && --d == 0) return k
            }
            return -1
        }
        val out = ArrayList<Found>()
        for (m in loop.findAll(text)) {
            // The body's brace: straight after `do`, else after the condition's or the count's parentheses.
            val bodyOpen = if (m.value.startsWith("do")) m.range.last else {
                val paren = text.indexOf('(', m.range.first)
                val shut = close(paren, '(', ')').takeIf { it >= 0 } ?: continue
                var k = shut + 1
                while (k < text.length && text[k].isWhitespace()) k++
                if (k >= text.length || text[k] != '{') continue
                k
            }
            val bodyClose = close(bodyOpen, '{', '}').takeIf { it >= 0 } ?: continue
            val body = text.substring(bodyOpen, bodyClose)
            if (!sleeps.containsMatchIn(body)) continue
            val at = lineAt[m.range.first]
            out += Found(file, at + 1, lines[at].trim(), "Ambient.awaitAwake()" in body, marker in lines[at] || marker in lines.getOrNull(at - 1).orEmpty())
        }
        return out
    }

    private fun all(): List<Found> = roots.flatMap { r -> r.walkTopDown().filter { it.isFile && it.extension == "kt" }.flatMap { loops(it) }.toList() }

    @Test
    fun itFindsTheLoopsItShould() {
        val found = all()
        // The breathing square (kit/Parts.kt) waits on Ambient; zen's float is a frame loop of its own.
        assertTrue(found.any { it.file.name == "Parts.kt" && it.awaits }, "the breathing square's loop is read")
        assertTrue(found.size > 20, "read ${found.size} sleeping loops")
    }

    @Test
    fun everySleepingLoopRestsOrSaysWhyNot() {
        val bad = all().filter { !it.awaits && !it.marked }
        if (bad.isNotEmpty()) {
            fail(
                bad.joinToString("\n", prefix = "\nA loop that sleeps waits on Ambient.awaitAwake(), or says `// not ambient: <why>` above it:\n") {
                    "${it.file.path}:${it.line} · ${it.text}"
                },
            )
        }
    }
}

package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A loop that sleeps and wakes by itself is ambient until it says otherwise (docs/PERFORMANCE.md §1–§2): Neue 1.2.18 drew
 * 33 frames a second all night through loops that never rested. Every `while`, `do`, `for` or `repeat` in shipped code whose
 * body suspends in `delay(` or `withFrameNanos`/`withFrameMillis` either waits on Ambient in that body
 * (`Ambient.awaitAwake()`, `Ambient.restUntilAwake()`, or Material's `GroundRest.awaitMoving`, which waits on Ambient's `awake`),
 * or is marked on the line above (or its own) with
 * `// not ambient: <why>` — work that is paced (a download, a retry), content someone asked for (a presentation's clock, a
 * recording), motion that ends by itself (dice landing, a glide), or a wait that asks for nothing at rest. The why is
 * specific: what it is and why it stops or asks nothing.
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
    // GroundRest.awaitMoving waits on Ambient.awake itself, with Material's yields (MATERIAL.md §6) beside it.
    private val rests = listOf("Ambient.awaitAwake()", "Ambient.restUntilAwake()", "GroundRest.awaitMoving")

    /** A loop that sleeps: where it starts, and whether its body waits on Ambient or is marked. */
    private class Found(val file: File, val line: Int, val text: String, val awaits: Boolean, val why: String?) {
        val marked: Boolean get() = why != null
    }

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
            // The body: its braces, straight after `do`, else after the condition's or the count's parentheses; or, without
            // braces, the one statement that follows (`while (true) withFrameNanos { tick() }`, the takeover's loop, which the
            // law did not read until 2026-12-08): to the end of its line, or of a lambda opened on it.
            val body = if (m.value.startsWith("do")) {
                val shut = close(m.range.last, '{', '}').takeIf { it >= 0 } ?: continue
                text.substring(m.range.last, shut)
            } else {
                val paren = text.indexOf('(', m.range.first)
                val shut = close(paren, '(', ')').takeIf { it >= 0 } ?: continue
                var k = shut + 1
                while (k < text.length && text[k] == ' ') k++
                if (k >= text.length) continue
                if (text[k] == '{') {
                    val end = close(k, '{', '}').takeIf { it >= 0 } ?: continue
                    text.substring(k, end)
                } else if (text[k] == '\n') {
                    continue
                } else {
                    var end = text.indexOf('\n', k).let { if (it < 0) text.length else it }
                    val lambda = text.indexOf('{', k)
                    if (lambda in k until end) end = maxOf(end, close(lambda, '{', '}').takeIf { it >= 0 } ?: end)
                    text.substring(k, end)
                }
            }
            if (!sleeps.containsMatchIn(body)) continue
            val at = lineAt[m.range.first]
            val why = listOfNotNull(lines.getOrNull(at - 1), lines[at]).firstOrNull { marker in it }?.substringAfter(marker)?.trim()
            out += Found(file, at + 1, lines[at].trim(), rests.any { it in body }, why)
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
        // The four ambient loops of docs/PERFORMANCE.md §2.2 rest on Ambient.
        for (name in listOf("ChessyAmieLayer.kt", "GiftDrawer.kt", "DeskAvatar.kt")) {
            assertTrue(found.any { it.file.name == name && it.awaits }, "$name's ambient loop is read as resting")
        }
    }

    @Test
    fun aLoopWithoutBracesIsRead() {
        // The takeover's loop as 1.2.20 had it (TakeoverLayer.kt): it asked for every vsync while Ai's question waited.
        val f = kotlin.io.path.createTempFile("Takeover", ".kt").toFile()
        f.writeText(
            """
            fun TakeoverLayer() {
                LaunchedEffect(run) {
                    keyboard?.hide()
                    while (true) withFrameNanos { tk.tick() }
                }
                for (i in 0 until 3) delay(10)
                while (waiting) withFrameNanos {
                    tick()
                }
                while (ready) step()
            }
            """.trimIndent(),
        )
        val found = loops(f)
        f.delete()
        assertEquals(listOf(4, 6, 7), found.map { it.line }, "the brace-less loops that sleep, and not the one that does not")
        assertTrue(found.none { it.awaits || it.marked })
    }

    @Test
    fun aReasonSaysWhy() {
        // "not ambient: ok" says nothing: what the loop is and why it stops, in a few words at least.
        val thin = all().filter { it.why != null && (it.why.length < 24 || it.why.split(' ').size < 5) }
        if (thin.isNotEmpty()) fail(thin.joinToString("\n", prefix = "\nA `// not ambient:` reason says what the loop is and why it asks for nothing at rest:\n") { "${it.file.path}:${it.line} · ${it.why}" })
    }

    @Test
    fun everySleepingLoopRestsOrSaysWhyNot() {
        val bad = all().filter { !it.awaits && !it.marked }
        if (bad.isNotEmpty()) {
            fail(
                bad.joinToString("\n", prefix = "\nA loop that sleeps waits on Ambient (awaitAwake, restUntilAwake), or says `// not ambient: <why>` above it:\n") {
                    "${it.file.path}:${it.line} · ${it.text}"
                },
            )
        }
    }
}

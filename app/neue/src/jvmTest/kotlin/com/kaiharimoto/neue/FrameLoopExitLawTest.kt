package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A frame loop must be able to end without a draw (the coordinator's rule after 1.2.20, `docs/PERFORMANCE.md` §2.2b). The
 * family cursor's clock ran `while (motion.animating …) withFrameNanos { … }`, and `animating` was cleared only in `settle`,
 * which only `frame` and `caption` called, which only the cursor's Canvas called. With the pointer out of the window the Canvas
 * drew nothing, so the loop asked for every vsync until the pointer came back (234 frames a second at 240 Hz in
 * `CursorRestTest`; about 235 on kai's PC).
 *
 * The rule, read from the sources: a `while (…)` loop whose body waits on `withFrameNanos`/`withFrameMillis` is refused when a
 * name in its condition is written in the same file only from draw scopes: inside `Canvas(…) { }`, `drawWithContent { }`,
 * `drawBehind { }`, `drawWithCache { }`, `onDrawBehind { }`, `onDrawWithContent { }`, a `DrawScope.`/`ContentDrawScope.`
 * function, or a function every call of which (in that file) is in one of those, followed as far as it goes.
 *
 * **What it cannot catch**, and the behaviour tests (`CursorRestTest`, `AmbientLoopsTest`, the studio's rest shots) must:
 * - a name written in another file (a holder's state, `NeueDrag.held` for one): it judges one file at a time;
 * - a condition that waits on a pointer event or a callback that may never come (a release after a cancelled gesture:
 *   `CarryCancelTest`), or on a call rather than a name (`while (moving())`);
 * - writes through a setter, a delegate, reflection or a collection's methods (`list.clear()`);
 * - `do … while`, `for` and `repeat` loops, and loops that never end by design (`while (true)`, read by the loop law);
 * - a draw scope it does not know by name (a custom `DrawScope` receiver through a type alias, a layer's `record { }`);
 * - two functions of one name called unqualified in one file (it takes every such call for the function's own), which
 *   makes it miss rather than refuse.
 */
class FrameLoopExitLawTest {
    private val roots = listOf(
        File("src/sharedMain/kotlin"), File("src/jvmMain/kotlin"), File("src/androidMain/kotlin"),
        File("../table/src/commonMain/kotlin"), File("../table/src/androidMain/kotlin"), File("../table/src/wasmJsMain/kotlin"),
    )

    /** A frame loop refused: where, and the name only a draw writes. */
    data class Stranded(val where: String, val name: String)

    @Test
    fun noFrameLoopWaitsOnADraw() {
        val found = roots.flatMap { r -> r.walkTopDown().filter { it.isFile && it.extension == "kt" }.toList() }
            .flatMap { f -> stranded(f.readText()).map { it.copy(where = "${f.path}:${it.where}") } }
        assertTrue(found.isEmpty(), "frame loops whose exit only a draw writes:\n" + found.joinToString("\n") { "  ${it.where}: ${it.name}" })
    }

    /** 1.2.20's cursor, as it was: the rule refuses it. */
    @Test
    fun itRefusesTheCursorOf1220() {
        val found = stranded(CURSOR_1_2_20)
        assertEquals(listOf("animating"), found.map { it.name }, "the rule did not refuse 1.2.20's cursor: $found")
    }

    /** The cursor as it is now (the loop settles itself): the rule lets it be. */
    @Test
    fun itLetsALoopThatSettlesItselfBe() {
        assertTrue(stranded(CURSOR_FIXED).isEmpty(), "the rule refused a loop that settles itself")
    }

    // ---- the reading ----------------------------------------------------------------------------------------------------

    private fun code(line: String): String {
        val noStrings = line.replace(Regex(""""(?:\\.|[^"\\])*""""), "\"\"").replace(Regex("""'(?:\\.|[^'\\])'"""), "' '")
        val c = noStrings.indexOf("//")
        return if (c < 0) noStrings else noStrings.substring(0, c)
    }

    private class Block(val open: Int, val close: Int, val opener: String)

    fun stranded(source: String): List<Stranded> {
        val lines = source.lines()
        val text = lines.joinToString("\n") { code(it) }
        val lineAt = IntArray(text.length + 1)
        run { var n = 0; for (k in text.indices) { lineAt[k] = n; if (text[k] == '\n') n++ }; lineAt[text.length] = n }
        // Every brace block, with the text that opens it (back to the start of its statement).
        val blocks = ArrayList<Block>()
        val stack = ArrayDeque<Int>()
        for (k in text.indices) {
            when (text[k]) {
                '{' -> stack.addLast(k)
                '}' -> if (stack.isNotEmpty()) {
                    val o = stack.removeLast()
                    var s = o - 1
                    var depth = 0
                    // the opener: back over balanced parentheses to a statement's start (`;`, `{`, `}` or a blank line)
                    while (s >= 0) {
                        val ch = text[s]
                        if (ch == ')') depth++ else if (ch == '(') depth--
                        if (depth == 0 && (ch == ';' || ch == '{' || ch == '}')) break
                        s--
                    }
                    blocks += Block(o, k, text.substring(s + 1, o).trim())
                }
            }
        }
        fun enclosing(at: Int) = blocks.filter { it.open < at && at < it.close }.sortedByDescending { it.open }
        val drawOpener = Regex("""(^|[^\w])(Canvas\s*\(.*\)|drawWithContent|drawBehind|drawWithCache|onDrawBehind|onDrawWithContent)\s*$""", RegexOption.DOT_MATCHES_ALL)
        val drawFun = Regex("""fun\s+(Content)?DrawScope\.""")
        val funDecl = Regex("""fun\s+(?:<[^>]*>\s*)?(?:[\w.]+\.)?(\w+)\s*\(""")
        fun isDraw(b: Block) = drawOpener.containsMatchIn(b.opener) || drawFun.containsMatchIn(b.opener)
        fun funName(b: Block): String? = funDecl.find(b.opener)?.groupValues?.get(1)
        // The object or class a function is declared in, by name, if any.
        val owner = Regex("""(?:object|class)\s+(\w+)""")
        fun ownerOf(at: Int): String? = enclosing(at).firstNotNullOfOrNull { b -> owner.find(b.opener)?.groupValues?.get(1) }
        // Every call of a function by name, outside its own declaration; a call qualified by another object's or class's name
        // (`CropCaption.caption(…)` is not the cursor's own `caption`) is another function.
        fun calls(name: String, declaredIn: String?): List<Int> = Regex("""\b${Regex.escape(name)}\s*\(""").findAll(text)
            .map { it.range.first }
            .filter { at -> !Regex("""fun\s+(?:<[^>]*>\s*)?(?:[\w.]+\.)?$""").containsMatchIn(text.substring(maxOf(0, at - 60), at)) }
            .filter { at ->
                val qualifier = Regex("""([A-Z]\w*)\.\s*$""").find(text.substring(maxOf(0, at - 60), at))?.groupValues?.get(1)
                qualifier == null || qualifier == declaredIn
            }
            .toList()

        fun drawOnly(at: Int, seen: MutableSet<String>): Boolean {
            for (b in enclosing(at)) {
                if (isDraw(b)) return true
                val name = funName(b) ?: continue
                // the innermost named function: draw-only when every call of it is
                if (!seen.add(name)) return false
                val sites = calls(name, ownerOf(b.open))
                return sites.isNotEmpty() && sites.all { drawOnly(it, seen.toMutableSet()) }
            }
            return false
        }

        val out = ArrayList<Stranded>()
        val loop = Regex("""\bwhile\s*\(""")
        val frames = Regex("""\bwithFrameNanos\b|\bwithFrameMillis\b""")
        val keywords = setOf("null", "true", "false", "it", "this", "is", "in", "as", "and", "or", "not")
        for (m in loop.findAll(text)) {
            val paren = text.indexOf('(', m.range.first)
            var d = 0
            var shut = -1
            for (k in paren until text.length) { if (text[k] == '(') d++ else if (text[k] == ')' && --d == 0) { shut = k; break } }
            if (shut < 0) continue
            var b = shut + 1
            while (b < text.length && text[b].isWhitespace()) b++
            if (b >= text.length || text[b] != '{') continue
            val body = blocks.firstOrNull { it.open == b } ?: continue
            if (!frames.containsMatchIn(text.substring(body.open, body.close))) continue
            val cond = text.substring(paren + 1, shut)
            val names = Regex("""\b[A-Za-z_]\w*\b""").findAll(cond).map { it.value }.filter { it !in keywords && it.first().isLowerCase() }.toSet()
            for (name in names) {
                val writes = Regex("""(?<![\w.]val\s|var\s)\b${Regex.escape(name)}\s*(=(?!=)|\+=|-=|\+\+|--)""").findAll(text)
                    .map { it.range.first }.filter { at -> !Regex("""\b(va[lr])\s+$""").containsMatchIn(text.substring(maxOf(0, at - 12), at)) }.toList()
                if (writes.isEmpty()) continue
                if (writes.all { drawOnly(it, mutableSetOf()) }) out += Stranded("${lineAt[m.range.first] + 1}", name)
            }
        }
        return out
    }

    private companion object {
        val CURSOR_1_2_20 = """
            fun CursorLayer(cursor: FamilyCursor) {
                val motion = remember { CursorMotion() }
                var now by remember { mutableLongStateOf(0L) }
                LaunchedEffect(cursor) {
                    snapshotFlow { motion.animating || cursor.busy != null }.collect { running ->
                        while (running && (motion.animating || cursor.busy != null)) {
                            withFrameNanos { now = it / 1_000_000 }
                        }
                    }
                }
                Canvas(modifier.fillMaxSize()) {
                    now
                    val at = cursor.position ?: return@Canvas
                    val box = motion.frame(key, live, clock)
                    val arm = motion.caption(words, clock)
                }
            }
            // another object's function of the same name, called outside any draw: not the cursor's own (the first reading
            // of the law took it for one, and missed 1.2.20's real file)
            fun debugResolve(): String? = CropCaption.caption(mode, null, busy)?.text
            private class CursorMotion {
                var animating by mutableStateOf(false)
                    private set
                fun frame(newKey: String, live: CursorBox, now: Long): CursorBox {
                    settle(now)
                    return live
                }
                fun caption(words: CursorCaption?, now: Long): Float {
                    settle(now)
                    return 1f
                }
                private fun settle(now: Long) {
                    val moving = now - snapAt < 200
                    if (moving != animating) animating = moving
                }
            }
        """.trimIndent()

        val CURSOR_FIXED = CURSOR_1_2_20
            .replace("withFrameNanos { now = it / 1_000_000 }", "withFrameNanos { now = it / 1_000_000 }\n            motion.settleNow()")
            .replace("private fun settle(now: Long) {", "fun settleNow() = settle(0L)\n    private fun settle(now: Long) {")
    }
}

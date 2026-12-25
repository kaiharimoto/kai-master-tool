package com.kaiharimoto.mastertool.core.ai.code

/**
 * The app's own mutation rewriter (W.4b; `W.md` §5.3, gate 3 and §12.10), with no library: small, wrong changes to a
 * package's `main`, each of which its tests should catch. "Half killed" means of these kinds:
 * - [COMPARISON]: `<`↔`>=`, `>`↔`<=`, `==`↔`!=`, `===`↔`!==`;
 * - [BOUND]: an integer literal moved by one;
 * - [LOGIC]: `&&`↔`||`;
 * - [CONSTANT]: a numeric constant replaced by 0 (or 1 when it was 0);
 * - [BRANCH]: an `if` body emptied;
 * - [RETURN]: a returned value replaced by `null`.
 * Text inside strings and comments is never touched, nor a name that only holds `if` or `return` (`my_if`). A change that leaves the
 * code as it was (an `if` body already empty, `return null` returning null) is no mutant: no test could catch it (B32). Mutants are spread over the kinds, in the code's order.
 */
object Mutants {
    const val COMPARISON = "comparison"
    const val BOUND = "bound"
    const val LOGIC = "logic"
    const val CONSTANT = "constant"
    const val BRANCH = "branch"
    const val RETURN = "return"

    data class Mutant(val kind: String, val at: Int, val code: String, val words: String)

    /** Which characters of [src] are code (not inside a string, a template or a comment). */
    private fun codeMask(src: String): BooleanArray {
        val m = BooleanArray(src.length) { true }
        var i = 0
        while (i < src.length) {
            val c = src[i]
            when {
                c == '/' && i + 1 < src.length && src[i + 1] == '/' -> { while (i < src.length && src[i] != '\n') { m[i] = false; i++ } }
                c == '/' && i + 1 < src.length && src[i + 1] == '*' -> {
                    val end = src.indexOf("*/", i + 2).let { if (it < 0) src.length else it + 2 }
                    for (k in i until end) m[k] = false
                    i = end
                }
                c == '"' || c == '\'' || c == '`' -> {
                    m[i] = false
                    i++
                    while (i < src.length && src[i] != c) { if (src[i] == '\\') { m[i] = false; i++ }; if (i < src.length) m[i] = false; i++ }
                    if (i < src.length) m[i] = false
                    i++
                }
                else -> i++
            }
        }
        return m
    }

    private val FLIP = listOf("===" to "!==", "!==" to "===", "<=" to ">", ">=" to "<", "==" to "!=", "!=" to "==", "<" to ">=", ">" to "<=")

    fun all(src: String): List<Mutant> {
        val m = codeMask(src)
        fun code(at: Int, len: Int) = (at until at + len).all { it < m.size && m[it] }
        val byKind = LinkedHashMap<String, MutableList<Mutant>>()
        fun add(kind: String, at: Int, len: Int, with: String, words: String) {
            byKind.getOrPut(kind) { ArrayList() } += Mutant(kind, at, src.substring(0, at) + with + src.substring(at + len), words)
        }
        /** Whether the [word] at [at] stands alone, and is no part of a name. */
        fun alone(word: String, at: Int): Boolean =
            src.startsWith(word, at) && code(at, word.length) && (at == 0 || !named(src[at - 1])) && at + word.length < src.length && !named(src[at + word.length])
        var i = 0
        while (i < src.length) {
            if (!m[i]) { i++; continue }
            val rest = src.substring(i)
            // A comparison (not part of =>, <<, >>, an assignment, or an arrow).
            val op = FLIP.firstOrNull { (o, _) -> rest.startsWith(o) && code(i, o.length) }
            if (op != null && !(op.first == "<" && rest.startsWith("<<")) && !(op.first == ">" && (rest.startsWith(">>") || (i > 0 && src[i - 1] == '='))) &&
                !(i > 0 && (src[i - 1] == '<' || src[i - 1] == '>' || src[i - 1] == '!' || src[i - 1] == '='))
            ) {
                add(COMPARISON, i, op.first.length, op.second, "${op.first} → ${op.second}")
                i += op.first.length
                continue
            }
            if ((rest.startsWith("&&") || rest.startsWith("||")) && code(i, 2)) {
                val to = if (rest.startsWith("&&")) "||" else "&&"
                add(LOGIC, i, 2, to, "${rest.take(2)} → $to")
                i += 2
                continue
            }
            if (src[i].isDigit() && (i == 0 || !(src[i - 1].isLetterOrDigit() || src[i - 1] == '_' || src[i - 1] == '.'))) {
                var j = i
                while (j < src.length && (src[j].isDigit() || src[j] == '.')) j++
                val lit = src.substring(i, j)
                if (j >= src.length || !(src[j].isLetter() || src[j] == '_')) {
                    lit.toLongOrNull()?.let { n -> add(BOUND, i, lit.length, (n + 1).toString(), "$lit → ${n + 1}") }
                    val zero = lit.toDoubleOrNull() == 0.0
                    add(CONSTANT, i, lit.length, if (zero) "1" else "0", "$lit → ${if (zero) "1" else "0"}")
                }
                i = j
                continue
            }
            if (alone("return", i)) {
                val end = src.indexOf(';', i).takeIf { it > i } ?: src.indexOf('\n', i).takeIf { it > i }
                val given = end?.let { src.substring(i + 6, it).trim() }.orEmpty()
                if (end != null && given.isNotEmpty() && given != "null") add(RETURN, i, end - i, "return null", "return … → return null")
                i += 6
                continue
            }
            if (alone("if", i)) {
                val open = src.indexOf('{', i)
                val close = if (open > 0) matching(src, m, open) else -1
                val does = (open + 1 until close).any { m[it] && !src[it].isWhitespace() }
                if (open > 0 && does && src.substring(i + 2, open).trim().startsWith("(")) add(BRANCH, open + 1, close - open - 1, "", "an if body emptied")
            }
            i++
        }
        // Spread over the kinds: one of each in turn, in the code's order within each.
        val queues = byKind.values.map { it.toMutableList() }
        val out = ArrayList<Mutant>()
        while (queues.any { it.isNotEmpty() }) queues.forEach { if (it.isNotEmpty()) out += it.removeAt(0) }
        return out
    }

    fun pick(src: String, most: Int): List<Mutant> = all(src).take(most)

    private fun named(c: Char): Boolean = c.isLetterOrDigit() || c == '_' || c == '$'

    private fun matching(src: String, m: BooleanArray, open: Int): Int {
        var depth = 0
        for (k in open until src.length) {
            if (!m[k]) continue
            if (src[k] == '{') depth++
            if (src[k] == '}') { depth--; if (depth == 0) return k }
        }
        return -1
    }
}

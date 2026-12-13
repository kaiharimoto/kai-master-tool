package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * The book's apparatus worked out from its order (2026-12, docs/guide/TEXTBOOK.md §3.9): figures, tables, equations and
 * notes numbered by chapter as they stand, so a reference survives any reordering; `[[#ref]]` and `[[^ref]]` in words read
 * as "Figure 4.2" and a note's number; and a defined term's first use in each chapter set in Medium, frame A's one emphasis.
 * Nothing of it is stored: it is read off the book each time it is drawn.
 */
class BookRefs(val book: GuideBook, namedChapters: Boolean = false) {
    /** What a `[[#ref]]` reads as: "Figure 4.2", "Table 4.1", "(4.3)", "Chapter 4". */
    val labels: Map<String, String>

    /** A caption block's id to its number's words ("Figure 4.2"). */
    val captions: Map<String, String>

    /** A formula block's id to its number ("(4.1)"), when it has a ref. */
    val equations: Map<String, String>

    /** A note's ref and its block's id to its number in its chapter. */
    val notes: Map<String, Int>

    /** The terms the book defines, in order. */
    val terms: List<Block.Term>

    /** A ref's id to the id of what it goes to: the captioned block, the formula, the chapter, the section's notes. */
    val anchors: Map<String, String>

    /** A text block's id to its words with the defined terms' first uses in its chapter set in Medium. */
    private val firstUses: Map<String, String>

    init {
        val labels = HashMap<String, String>()
        val captions = HashMap<String, String>()
        val equations = HashMap<String, String>()
        val notes = HashMap<String, Int>()
        val terms = mutableListOf<Block.Term>()
        val anchors = HashMap<String, String>()
        // An equation is numbered only when the words refer to it (the orchestrator, 2026-12-08): what `[[#…]]` names anywhere.
        val referenced = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.flatMap { b ->
            REFERENCED.findAll(GuideBook.json.encodeToString(Block.serializer(), b)).map { m -> m.groupValues[1].ifBlank { m.groupValues[2] }.trim() }.toList()
        }.toSet()
        book.chapters.forEachIndexed { ci, c ->
            val n = ci + 1
            if (c.id.isNotBlank()) {
                labels[c.id] = c.title.takeIf { namedChapters && it.isNotBlank() } ?: "Chapter $n"
                anchors[c.id] = c.id
            }
            var figures = 0
            var tables = 0
            var eqs = 0
            var noteN = 0
            c.sections.forEach { s ->
                // A full section ID stays stable when the author renames or reorders the topic.
                if (s.id.isNotBlank() && s.title.isNotBlank() && s.id !in labels) {
                    labels[s.id] = s.title
                    anchors[s.id] = s.id
                }
                s.blocks.forEachIndexed { bi, b ->
                    when (b) {
                        is Block.Caption -> {
                            val before = s.blocks.getOrNull(bi - 1)
                            val words = if (before != null && isTable(before)) "Table $n.${++tables}" else "Figure $n.${++figures}"
                            captions[b.id] = words
                            if (b.ref.isNotBlank()) {
                                labels[b.ref] = words
                                anchors[b.ref] = before?.id?.takeIf { it.isNotBlank() } ?: b.id
                            }
                        }
                        is Block.Formula -> if (b.ref.isNotBlank() && b.ref in referenced) {
                            val words = "($n.${++eqs})"
                            equations[b.id] = words
                            labels[b.ref] = words
                            anchors[b.ref] = b.id
                        }
                        is Block.Note -> {
                            noteN++
                            notes[b.id] = noteN
                            if (b.ref.isNotBlank()) {
                                notes[b.ref] = noteN
                                // Where a section's notes stand: the flow's notes item, named by the section's first note.
                                anchors["^${b.ref}"] = "${s.blocks.filterIsInstance<Block.Note>().first().id}/notes"
                            }
                        }
                        is Block.Term -> terms += b
                        else -> Unit
                    }
                }
            }
        }
        this.labels = labels
        this.captions = captions
        this.equations = equations
        this.notes = notes
        this.terms = terms
        this.anchors = anchors
        this.firstUses = firstUses(book, terms)
    }

    /** [text] with its references read: `[[#ref]]` as the label, `[[^ref]]` as the note's number set small after the word. */
    fun resolve(text: String): String {
        if ("[[#" !in text && "[[^" !in text) return text
        return REF.replace(text) { m ->
            val key = m.groupValues[2].trim()
            when (m.groupValues[1]) {
                "#" -> labels[key] ?: "the figure named “$key”"
                else -> notes[key]?.let { superscript(it) } ?: ""
            }
        }
    }

    /** `[[#ref]]` or `[[^ref]]` (as [name], with its sign) as its words and the id it goes to; null for a name that is not one. */
    fun link(name: String): Pair<String, String>? = when {
        // A defined term's first use: its words as written, going to its entry in the glossary.
        name.startsWith(TERM) -> name.removePrefix(TERM).split('|', limit = 2).let { (slug, words) -> words to glossaryId(slug) }
        name.startsWith("#") -> name.drop(1).trim().let { k -> labels[k]?.let { it to (anchors[k] ?: "") } }
        name.startsWith("^") -> name.drop(1).trim().let { k -> notes[k]?.let { superscript(it) to (anchors["^$k"] ?: "") } }
        else -> null
    }

    /** A text block's words with the first uses marked, else as written. */
    fun text(b: Block.Text): String = firstUses[b.id] ?: b.text

    /** Whether the book defines anything, has notes, or numbers anything: whether a glossary is drawn at the back. */
    val hasGlossary: Boolean get() = terms.isNotEmpty()

    companion object {
        private val REF = Regex("""\[\[([#^])([^\]]+)]]""")

        /** What a `[[#ref]]` names, as written into any block's JSON (a stepper's `equation` too, read as `"equation":"…"`). */
        private val REFERENCED = Regex("""\[\[#([^\]|]+)]]|"equation":"([^"]+)"""")

        /** A block a caption after it calls a table: a table, a matrix, a table worked out from the deck. */
        fun isTable(b: Block): Boolean = b is Block.Table || b is Block.Matrix || b is Block.Lookup

        /** How a first use is written for the pen (never stored): `[[#=slug|words]]`. */
        const val TERM = "#="

        /** A defined term's entry in the glossary, by the term's slug: what its first uses link to. */
        fun glossaryId(slug: String): String = "${BookFlow.GLOSSARY}/$slug"

        private val SUPER = "⁰¹²³⁴⁵⁶⁷⁸⁹"

        /** The superscript figures a note's number is set in. */
        val SUPERSCRIPTS: Set<Char> = SUPER.toSet()

        /** [n] in superscript figures: a note's mark after a word. */
        fun superscript(n: Int): String = n.toString().map { SUPER[it - '0'] }.joinToString("")

        /** The names [t] is found by: its term and its other forms, longest first so "hand traps" wins over "hand". */
        fun names(t: Block.Term): List<String> = (listOf(t.term) + t.also).filter { it.isNotBlank() }.sortedByDescending { it.length }

        /**
         * Each text block's words with each defined term's first use in its chapter set in Medium (`**…**`): words outside a
         * `[[name]]` or `**…**` already, the term whole (a letter on neither side), in the order the book is read.
         */
        private fun firstUses(book: GuideBook, terms: List<Block.Term>): Map<String, String> {
            if (terms.isEmpty()) return emptyMap()
            val out = HashMap<String, String>()
            book.chapters.forEach { c ->
                val seen = HashSet<String>()
                c.sections.forEach { s ->
                    s.blocks.forEach { b ->
                        if (b !is Block.Text) return@forEach
                        var text = b.text
                        terms.forEach { t ->
                            if (t.term.lowercase() in seen) return@forEach
                            val at = names(t).firstNotNullOfOrNull { name -> findWord(text, name)?.let { it to name.length } } ?: return@forEach
                            // In Medium, and a link to its entry in the glossary: `**[[#=slug|words]]**`, read by [link].
                            val words = text.substring(at.first, at.first + at.second)
                            text = text.substring(0, at.first) + "**[[$TERM${GuideBook.slug(t.term)}|$words]]**" + text.substring(at.first + at.second)
                            seen += t.term.lowercase()
                        }
                        if (text != b.text) out[b.id] = text
                    }
                }
            }
            return out
        }

        /** Where [name] stands in [text] as a whole word, outside `[[…]]` and `**…**`; null when it does not. */
        private fun findWord(text: String, name: String): Int? {
            var from = 0
            while (true) {
                val i = text.indexOf(name, from, ignoreCase = true)
                if (i < 0) return null
                val before = text.getOrNull(i - 1)
                val after = text.getOrNull(i + name.length)
                val whole = (before == null || !before.isLetterOrDigit()) && (after == null || !after.isLetterOrDigit())
                if (whole && !inside(text, i, "[[", "]]") && !inside(text, i, "**", "**")) return i
                from = i + 1
            }
        }

        /** Whether [at] falls between an [open] and its [close]. */
        private fun inside(text: String, at: Int, open: String, close: String): Boolean {
            if (open == close) {
                var count = 0
                var k = text.indexOf(open)
                while (k in 0 until at) { count++; k = text.indexOf(open, k + open.length) }
                return count % 2 == 1
            }
            val o = text.lastIndexOf(open, at)
            if (o < 0) return false
            val c = text.indexOf(close, o)
            return c < 0 || c >= at
        }
    }
}

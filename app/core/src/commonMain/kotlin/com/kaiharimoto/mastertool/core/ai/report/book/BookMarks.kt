package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * A small mark beside every card, deck and term named in the guide's words (FORMAT.md §6a, §7): a card its thumbnail, a
 * deck its cover's thumbnail twice as a little stack, a term its glossary symbol. Nothing is stored for it: a name written
 * `[[Name]]` is looked up when it is drawn, card first, then deck, then term ([BookMarks.resolve]); a name that is none of
 * them is just words.
 */
sealed interface BookMark {
    /** The name as written: what follows the mark. */
    val name: String

    /** A card: [card] its name as the pool prints it; [frame] its frame (YGOPRODeck's `frameType`), whose colour its bands are. */
    data class Card(override val name: String, val card: String, val frame: String? = null) : BookMark

    /** A deck: [cover] the card whose art stands for it, drawn twice as a stack so it never reads as a card. */
    data class Deck(override val name: String, val cover: String, val frame: String? = null) : BookMark

    /** A term of the [BookGlossary]. */
    data class Term(override val name: String, val term: BookGlossary.Term) : BookMark
}

/**
 * Who a name in the words is: [card] gives a card's printed name for a name the pool knows, [deck] a deck's cover card
 * for a deck's name (a matchup, a web's deck), [frame] a card's frame for its thumbnail's colours. Terms come from
 * [BookGlossary]. In that order: a card named like a term is a card.
 */
class BookMarks(
    private val card: (String) -> String? = { null },
    private val deck: (String) -> String? = { null },
    private val terms: Boolean = true,
    private val frame: (String) -> String? = { null },
    /** What a card is, for a table worked out from the deck (TEXTBOOK.md §3.5): its frame, Level or Rank, and stats. */
    private val stats: (String) -> CardStats? = { null },
    /** A reference's words and where it goes, for `[[#ref]]` and `[[^note]]` (TEXTBOOK.md §3.9): set by the flow, never stored. */
    private val refs: (String) -> Pair<String, String>? = { null },
) {
    /** These marks reading references through [refs]. */
    fun withRefs(refs: (String) -> Pair<String, String>?): BookMarks = BookMarks(card, deck, terms, frame, stats, refs)

    /** What `[[name]]` reads as when [name] is a reference (`#…`, `^…`), and the id it goes to; null when it is not one. */
    fun ref(name: String): Pair<String, String>? = if (name.startsWith("#") || name.startsWith("^")) refs(name) else null

    /** [cardName]'s frame, Level or Rank and stats, when the pool knows the card. */
    fun statsOf(cardName: String): CardStats? = stats(cardName)

    /** Whether terms are marked at all: a pen with [NONE] sets words as they are written. */
    val marksTerms: Boolean get() = terms

    /** [text] as body words (§7): the glossary's phases and actions marked where they are written with its capitals. */
    fun body(text: String): String = if (terms) BookGlossary.marked(text) else text

    fun resolve(name: String): BookMark? {
        val n = name.trim()
        if (n.isEmpty()) return null
        card(n)?.let { return BookMark.Card(n, it, frame(it)) }
        deck(n)?.let { return BookMark.Deck(n, it, frame(it)) }
        if (terms) BookGlossary.find(n)?.let { return BookMark.Term(n, it) }
        return null
    }

    /** A card's frame, when the pool knows it: what its thumbnail's bands are coloured by. */
    fun frameOf(cardName: String): String? = frame(cardName)

    /** A head that names a matchup, with its deck marked: "vs Maliss" as "vs [[Maliss]]" when Maliss is a deck. */
    fun titled(title: String): String {
        if ("[[" in title) return title
        val t = title.trim()
        if (resolve(t) is BookMark.Deck) return "[[$t]]"
        val m = VERSUS.find(t) ?: return title
        val name = m.groupValues[2].trim()
        return if (resolve(name) is BookMark.Deck) "${m.groupValues[1]} [[$name]]" else title
    }

    /** The deck a head names, as [titled] finds it. */
    fun deckIn(title: String): BookMark.Deck? {
        val t = title.trim()
        (resolve(t) as? BookMark.Deck)?.let { return it }
        val m = VERSUS.find(t) ?: return null
        return resolve(m.groupValues[2].trim()) as? BookMark.Deck
    }

    companion object {
        private val VERSUS = Regex("""^(vs\.?|versus|against)\s+(.+)$""", RegexOption.IGNORE_CASE)

        /** Terms only: a book drawn with no pool and no decks to look names up in. */
        val TERMS = BookMarks()

        /** No marks at all: words as they were. */
        val NONE = BookMarks(terms = false)

        /** A thumbnail: 12 × 17.5 on a 24 line, 3 below the baseline (§6a). */
        const val THUMB_W = 12f
        const val THUMB_H = 17.5f
        const val THUMB_DROP = 3f

        /** A deck's stack: 16 × 19 (round one's approved mark). */
        const val STACK_W = 16f
        const val STACK_H = 19f

        /** A term's symbol: its square, centred on the capitals. */
        const val SYMBOL = 12f

        /** The room after a mark, before its name. */
        const val GAP = 4f

        /** A thumbnail's bands: 0.20 of its width above the art, 0.26 below (§6a). */
        const val BAND_TOP = 0.20f
        const val BAND_BOTTOM = 0.26f

        /** How wide a mark is. */
        fun width(m: BookMark): Float = when (m) {
            is BookMark.Card -> THUMB_W
            is BookMark.Deck -> STACK_W
            is BookMark.Term -> SYMBOL
        }

        fun gap(): Float = GAP

        /** How tall it stands. */
        fun tall(m: BookMark): Float = when (m) {
            is BookMark.Card -> THUMB_H
            is BookMark.Deck -> STACK_H
            is BookMark.Term -> SYMBOL
        }

        /** Its top, set on a line whose baseline is [baseline] and whose capitals are [cap] tall. */
        fun top(m: BookMark, baseline: Float, cap: Float): Float = when (m) {
            is BookMark.Card -> baseline + THUMB_DROP - THUMB_H
            is BookMark.Deck -> baseline + THUMB_DROP - STACK_H
            is BookMark.Term -> baseline - cap / 2 - SYMBOL / 2
        }

        /** [m] drawn at [x] on the line whose baseline is [baseline]. */
        fun draw(ink: Ink, m: BookMark, x: Float, baseline: Float, cap: Float) {
            val top = top(m, baseline, cap)
            ink.group("mark") {
                when (m) {
                    is BookMark.Card -> {
                        thumb(ink, m.card, m.frame, x, top)
                        ink.tag("card:${m.card}", x, top, THUMB_W, THUMB_H)
                    }
                    is BookMark.Deck -> {
                        // Its cover's thumbnail twice: the one behind up and to the right, the one in front over it.
                        thumb(ink, m.cover, m.frame, x + (STACK_W - THUMB_W), top)
                        thumb(ink, m.cover, m.frame, x, top + (STACK_H - THUMB_H))
                        ink.tag("deck:${m.name}", x, top, STACK_W, STACK_H)
                    }
                    is BookMark.Term -> m.term.draw(ink, x, top, SYMBOL)
                }
            }
        }

        /**
         * Our thumbnail (§6a): the card's square art between a band in its frame's colour above (0.20 of its width) and a
         * deeper one below (0.26), nothing at the sides. A Pendulum's wider art is scaled to the width and centred where the
         * square would be, its monster's colour above and the Spell's below.
         */
        fun thumb(ink: Ink, card: String, frame: String?, x: Float, top: Float, w: Float = THUMB_W) {
            val h = w * Pen.CARD
            val (above, below) = BookColors.bands(frame)
            val bandTop = w * BAND_TOP
            val bandBottom = w * BAND_BOTTOM
            val art = h - bandTop - bandBottom
            ink.fillRgb(x, top, w, bandTop, above)
            ink.fillRgb(x, top + h - bandBottom, w, bandBottom, below)
            if (BookColors.pendulum(frame)) {
                // The wider art across the full width, centred where the square is: the bands' colours meet behind it.
                val ph = w * 0.74f
                ink.fillRgb(x, top + bandTop, w, art / 2, above)
                ink.fillRgb(x, top + bandTop + art / 2, w, art - art / 2, below)
                ink.artwork(card, x, top + bandTop + (art - ph) / 2, w, ph)
            } else {
                ink.artwork(card, x, top + bandTop, w, art)
            }
        }

        /** [m] alone as a [Drawing], set on a body line: what a test, or a painter, draws by itself. */
        fun drawing(m: BookMark, cap: Float = 11.52f): Drawing {
            val rec = RecordingInk()
            val base = -top(m, 0f, cap)
            draw(rec, m, 0f, base, cap)
            return rec.drawing(width(m), tall(m))
        }
    }
}

/** A card frame's colours, as a thumbnail's bands show them (§6a): the frame's own, the band below a shade deeper. */
object BookColors {
    private val FRAMES = mapOf(
        "normal" to 0xC9A15F,
        "effect" to 0xBC7A52,
        "ritual" to 0x6E8EC8,
        "fusion" to 0x9C7FB5,
        "synchro" to 0xC8C8C8,
        "xyz" to 0x2E2E2E,
        "link" to 0x2D62A6,
        "token" to 0x9A9A9A,
        "spell" to 0x2FA393,
        "trap" to 0xB4528A,
        "skill" to 0x4A7FC0,
    )

    /** What a frame not known is drawn as: a monster's effect frame. */
    private const val UNKNOWN = 0xBC7A52

    /** Whether [frame] is a Pendulum's: two colours, the monster's above and the Spell's below. */
    fun pendulum(frame: String?): Boolean = frame?.contains("pendulum", ignoreCase = true) == true

    /** The colour above a thumbnail's art and the deeper one below. */
    fun bands(frame: String?): Pair<Int, Int> {
        val f = frame?.lowercase().orEmpty()
        if (pendulum(f)) {
            val monster = FRAMES[f.substringBefore("_pendulum")] ?: UNKNOWN
            return monster to deeper(FRAMES.getValue("spell"))
        }
        val c = FRAMES[f] ?: UNKNOWN
        return c to deeper(c)
    }

    /** [rgb] a shade deeper: each channel at 80 %. */
    fun deeper(rgb: Int): Int {
        fun ch(shift: Int) = (((rgb shr shift) and 0xFF) * 0.8f).toInt().coerceIn(0, 255)
        return (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
    }
}

/**
 * kai's rule for how often (FORMAT.md §7): a card's thumbnail and a deck's on every mention, a term's symbol on its first
 * mention in a paragraph only. One of these a paragraph; [keep] gives back the mark to draw, or null for a term already marked.
 */
class FirstMention {
    private val seen = HashSet<String>()

    fun keep(m: BookMark?): BookMark? = if (m is BookMark.Term && !seen.add(m.term.id)) null else m
}

/** One piece of a line of marked words: words at [x] (in Medium where [medium]), or a mark at [x] before its name. */
sealed interface MarkedRun {
    val x: Float

    /** Words; [link] the id a reference among them goes to (TEXTBOOK.md §3.9), drawn as a tag over them. */
    data class Words(override val x: Float, val text: String, val medium: Boolean = false, val link: String? = null) : MarkedRun
    data class Mark(override val x: Float, val mark: BookMark) : MarkedRun
}

/** A line of marked words, laid out: its runs from its left edge. */
data class MarkedLine(val runs: List<MarkedRun>) {
    /** Its words, the marks left out: what it says. */
    val text: String get() = runs.filterIsInstance<MarkedRun.Words>().joinToString(" ") { it.text }
}

/**
 * Words with `[[names]]` and `**emphasis**` laid out in lines no wider than a width: each resolved name with its mark before
 * it, bound to the name's first word so a mark never ends a line apart from it; `**…**` in Medium, the guide's only emphasis
 * (§3). The one layout every painter sets.
 */
object MarkedWords {
    private val NAME = Regex("""\[\[([^\]]+)]]""")

    /** A word, whether it is Medium, and the mark set before it when it is the first word of a resolved name. */
    private class Token(val word: String, val medium: Boolean, val mark: BookMark?, val link: String? = null)

    /** The words of [text] in order, with their marks (terms on first mention) and Medium for `**…**`. */
    private fun tokens(text: String, marks: BookMarks): List<Token> {
        val out = mutableListOf<Token>()
        val terms = FirstMention()
        var medium = false
        fun plain(s: String) {
            // `**` toggles Medium, wherever it falls.
            s.split("**").forEachIndexed { i, part ->
                if (i > 0) medium = !medium
                part.split(' ').filter { it.isNotEmpty() }.forEach { out += Token(it, medium, null) }
            }
        }
        var at = 0
        NAME.findAll(text).forEach { m ->
            plain(text.substring(at, m.range.first))
            val name = m.groupValues[1]
            // A reference reads as its words ("Figure 4.2", a note's ¹), each a link to where it goes.
            val ref = marks.ref(name.trim())
            if (ref != null) {
                ref.first.split(' ').filter { it.isNotEmpty() }.forEach { w -> out += Token(w, medium, null, ref.second) }
                at = m.range.last + 1
                return@forEach
            }
            val mark = terms.keep(if (marks === BookMarks.NONE) null else marks.resolve(name))
            name.split(' ').filter { it.isNotEmpty() }.forEachIndexed { i, w -> out += Token(w, medium, if (i == 0) mark else null) }
            at = m.range.last + 1
        }
        plain(text.substring(at))
        // Punctuation written straight after a name ("[[Arianna]],") belongs to the name's last word, never a line alone.
        val glued = mutableListOf<Token>()
        out.forEach { t ->
            val w = t.word
            // A note's number (superscript figures) sticks to the word before it too, and the whole word links to the note.
            val superscript = w.all { it in BookRefs.SUPERSCRIPTS }
            val sticks = t.mark == null && glued.isNotEmpty() && (w.first() in ",.;:!?)’'\"" && w.length <= 2 || superscript)
            if (sticks) glued[glued.lastIndex] = Token(glued.last().word + w, glued.last().medium, glued.last().mark, glued.last().link ?: t.link)
            else glued += Token(w, t.medium, t.mark, t.link)
        }
        return glued
    }

    /** The words of [text] with their marks: for a test of what a paragraph marks. */
    fun words(text: String, marks: BookMarks): List<Pair<String, BookMark?>> = tokens(text, marks).map { it.word to it.mark }

    /**
     * [text] (one paragraph) in lines no wider than [width], set in [face] (Medium words in [medium]) at [size]. A mark is
     * measured with the word after it, so the two always share a line.
     */
    fun lines(text: String, marks: BookMarks, face: Face, medium: Face, size: Float, width: Float, tracking: Float = 0f): List<MarkedLine> {
        val toks = tokens(text, marks)
        fun faceOf(t: Token) = if (t.medium) medium else face
        val space = face.width(" ", size, tracking)
        fun wide(t: Token) = faceOf(t).width(t.word, size, tracking) + (t.mark?.let { BookMarks.width(it) + BookMarks.GAP } ?: 0f)
        val lines = mutableListOf<List<Token>>()
        var cur = mutableListOf<Token>()
        var used = 0f
        toks.forEach { t ->
            val w = wide(t)
            val need = if (cur.isEmpty()) w else used + space + w
            if (cur.isNotEmpty() && need > width) {
                lines += cur
                cur = mutableListOf(t)
                used = w
            } else {
                cur += t
                used = need
            }
        }
        if (cur.isNotEmpty()) lines += cur
        return lines.map { line ->
            val runs = mutableListOf<MarkedRun>()
            var x = 0f
            val words = StringBuilder()
            var wordsX = 0f
            var wordsMedium = false
            var wordsLink: String? = null
            fun flush() {
                if (words.isNotEmpty()) runs += MarkedRun.Words(wordsX, words.toString(), wordsMedium, wordsLink)
                words.clear()
            }
            line.forEachIndexed { i, t ->
                if (i > 0) x += space
                if (t.mark != null || t.medium != wordsMedium || t.link != wordsLink) flush()
                if (t.mark != null) {
                    runs += MarkedRun.Mark(x, t.mark)
                    x += BookMarks.width(t.mark) + BookMarks.GAP
                }
                if (words.isEmpty()) {
                    wordsX = x
                    wordsMedium = t.medium
                    wordsLink = t.link
                } else words.append(' ')
                words.append(t.word)
                x += faceOf(t).width(t.word, size, tracking)
            }
            flush()
            MarkedLine(runs)
        }
    }

    /** Whether [text] needs this layout: it names something or emphasises something. */
    fun named(text: String): Boolean = "[[" in text || "**" in text
}

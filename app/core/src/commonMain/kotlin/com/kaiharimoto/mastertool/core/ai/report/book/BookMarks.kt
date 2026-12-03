package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK12
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.PAPER

/**
 * A small mark beside every card, deck and term named in the guide's words (2026-12, `docs/guide/FORMAT.md` §3): a card
 * its thumbnail, a deck its cover art as a little stack, a term its glossary symbol. Nothing is stored for it: a name
 * written `[[Name]]` — the markup the guide already has — is looked up when it is drawn, card first, then deck, then
 * term ([BookMarks.resolve]); a name that is none of them is just words.
 */
sealed interface BookMark {
    /** The name as written: what follows the mark. */
    val name: String

    /** A card: [card] its name as the pool prints it, whose chosen art the mark is. */
    data class Card(override val name: String, val card: String) : BookMark

    /** A deck: [cover] the card whose art stands for it, drawn twice as a stack so it never reads as a card. */
    data class Deck(override val name: String, val cover: String) : BookMark

    /** A term of the [BookGlossary]. */
    data class Term(override val name: String, val term: BookGlossary.Term) : BookMark
}

/**
 * Who a name in the words is: [card] gives a card's printed name for a name the pool knows, [deck] a deck's cover card
 * for a deck's name (a matchup, a web's deck). Terms come from [BookGlossary]. In that order: a card named like a term is
 * a card.
 */
class BookMarks(
    private val card: (String) -> String? = { null },
    private val deck: (String) -> String? = { null },
    private val terms: Boolean = true,
) {
    fun resolve(name: String): BookMark? {
        val n = name.trim()
        if (n.isEmpty()) return null
        card(n)?.let { return BookMark.Card(n, it) }
        deck(n)?.let { return BookMark.Deck(n, it) }
        if (terms) BookGlossary.find(n)?.let { return BookMark.Term(n, it) }
        return null
    }

    companion object {
        /** Terms only: a book drawn with no pool and no decks to look names up in. */
        val TERMS = BookMarks()

        /** No marks at all: words as they were. */
        val NONE = BookMarks(terms = false)

        /** A mark's height for words at [size]: a capital and its descenders (17 on body's 16, `FORMAT.md` §3). */
        fun height(size: Float): Float = size * 17f / 16f

        /** How wide a mark of height [h] is: a card's width at that height; a deck's stack and a term a little more. */
        fun width(m: BookMark, h: Float): Float = when (m) {
            is BookMark.Card -> h / CARD
            is BookMark.Deck -> (h - stackStep(h)) / CARD + stackStep(h)
            is BookMark.Term -> h * 0.8f
        }

        /** The room after a mark, before its name. */
        fun gap(h: Float): Float = h * 0.25f

        private fun stackStep(h: Float) = maxOf(2f, h * 0.15f)

        /** [m] drawn with its top left at ([x], [top]), [h] tall: card art, a deck's cover twice, or a term's symbol in ink. */
        fun draw(ink: Ink, m: BookMark, x: Float, top: Float, h: Float) {
            when (m) {
                is BookMark.Card -> {
                    val w = h / CARD
                    ink.card(m.card, x, top, w, h)
                    ink.strokeRect(x, top, w, h, INK12, 0.5f)
                    ink.tag("card:${m.card}", x, top, w, h)
                }
                is BookMark.Deck -> {
                    // The stack: the cover behind, up and to the right, then the cover in front on a paper edge; both
                    // card-shaped, a step smaller than a card's mark so the two together stand as tall as one.
                    val d = stackStep(h)
                    val ch = h - d
                    val cw = ch / CARD
                    ink.card(m.cover, x + d, top, cw, ch)
                    ink.strokeRect(x + d, top, cw, ch, INK, 0.5f)
                    ink.fillRect(x - 0.75f, top + d - 0.75f, cw + 1.5f, ch + 1.5f, PAPER)
                    ink.card(m.cover, x, top + d, cw, ch)
                    ink.strokeRect(x, top + d, cw, ch, INK, 0.5f)
                    ink.tag("deck:${m.name}", x, top, cw + d, h)
                }
                is BookMark.Term -> {
                    val s = h * 0.8f
                    m.term.draw(ink, x, top + (h - s) / 2, s)
                }
            }
        }

        /** [m] alone as a [Drawing], [h] tall: what the app's words set in their line, and the HTML writes as SVG. */
        fun drawing(m: BookMark, h: Float): Drawing {
            val rec = RecordingInk()
            draw(rec, m, 0f, 0f, h)
            return rec.drawing(width(m, h), h)
        }
    }
}

/** One piece of a line of marked words: words at [x], or a mark at [x] before its name. */
sealed interface MarkedRun {
    val x: Float

    data class Words(override val x: Float, val text: String) : MarkedRun
    data class Mark(override val x: Float, val mark: BookMark) : MarkedRun
}

/** A line of marked words, laid out: its runs from its left edge. */
data class MarkedLine(val runs: List<MarkedRun>)

/**
 * Words with `[[names]]` laid out in lines no wider than a width, each resolved name with its mark before it — the one
 * layout the PDF, the drawings and the slides set, so a line breaks in the same place in each.
 */
object MarkedWords {
    private val NAME = Regex("""\[\[([^\]]+)]]""")

    /** A word, and the mark set before it when it is the first word of a resolved name. */
    private class Token(val word: String, val mark: BookMark?)

    fun tokens(text: String, marks: BookMarks): List<Pair<String, BookMark?>> = buildList<Pair<String, BookMark?>> {
        var at = 0
        fun plain(s: String) = s.replace("**", "").split(' ').filter { it.isNotEmpty() }.forEach { add(it to null) }
        NAME.findAll(text).forEach { m ->
            plain(text.substring(at, m.range.first))
            val name = m.groupValues[1]
            val mark = marks.resolve(name)
            name.split(' ').filter { it.isNotEmpty() }.forEachIndexed { i, w -> add(w to if (i == 0) mark else null) }
            at = m.range.last + 1
        }
        plain(text.substring(at))
    }.let { toks ->
        // Punctuation written straight after a name ("[[Arianna]],") belongs to the name's last word, never a line alone.
        val out = mutableListOf<Pair<String, BookMark?>>()
        toks.forEach { (w, m) ->
            val glued = m == null && out.isNotEmpty() && w.first() in ",.;:!?)’'\"" && w.length <= 2
            if (glued) out[out.lastIndex] = out.last().first + w to out.last().second else out += w to m
        }
        out
    }

    /** [text] (one paragraph) in lines no wider than [width], set in [face] at [size]; marks [h] tall. */
    fun lines(text: String, marks: BookMarks, face: Face, size: Float, width: Float, tracking: Float = 0f): List<MarkedLine> {
        val h = BookMarks.height(size)
        val space = face.width(" ", size, tracking)
        val toks = tokens(text, marks).map { (w, m) -> Token(w, m) }
        fun wide(t: Token) = face.width(t.word, size, tracking) + (t.mark?.let { BookMarks.width(it, h) + BookMarks.gap(h) } ?: 0f)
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
            fun flush() {
                if (words.isNotEmpty()) runs += MarkedRun.Words(wordsX, words.toString())
                words.clear()
            }
            line.forEachIndexed { i, t ->
                if (i > 0) {
                    if (t.mark == null && words.isNotEmpty()) words.append(' ')
                    x += space
                }
                if (t.mark != null) {
                    flush()
                    runs += MarkedRun.Mark(x, t.mark)
                    x += BookMarks.width(t.mark, h) + BookMarks.gap(h)
                }
                if (words.isEmpty()) wordsX = x
                words.append(t.word)
                x += face.width(t.word, size, tracking)
            }
            flush()
            MarkedLine(runs)
        }
    }

    /** Whether [text] names anything in `[[…]]`: words without names are set the plain way, as they always were. */
    fun named(text: String): Boolean = "[[" in text
}

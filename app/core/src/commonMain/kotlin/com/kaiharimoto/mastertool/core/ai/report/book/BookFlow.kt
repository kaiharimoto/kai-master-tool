package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two

/**
 * The guide laid out on the grid once (frame A, FORMAT.md §8, §9): every chapter, section and block as [Item]s of whole-line
 * [Piece]s, each a [Drawing] whose origin is column 1's left edge and a line's top. The PDF cuts them into pages, the HTML
 * and the reader stack them in the scroll, and the slides set the same layout in a six-column grid inside their ten — so
 * every painter draws the same words, at the same three sizes, from the same left edges.
 *
 * Nothing is drawn to organise a page (§5): words, the three kinds of card picture (§6), the term symbols (§7) and the
 * engine graph's edges. Space is whole lines: one between items, two before the other player's turn, a section on the
 * next field.
 */
class BookFlow(
    val faces: Faces,
    val book: GuideBook,
    val facts: GuideFacts,
    val kind: CardKind,
    val copies: (String) -> Int,
    val marks: BookMarks = BookMarks.NONE,
    val grid: BookGrid = BookGrid.PHONE,
    /** The slides: a lesson's or matchup's art stands beside the words (columns 7–10), drawn by the slide, not here (§9). */
    val aside: Boolean = false,
    /**
     * The Extra Deck and the Side Deck by name, every copy, when the deck is known as the book is drawn: the deck list shows
     * them after the roles (§9, kai, 4 Dec). Never stored in the book.
     */
    val extra: List<String>? = null,
    val side: List<String>? = null,
    /** The main deck by name, every copy, when known: what a lookup over the main deck (Small World) is worked out from. */
    val main: List<String>? = null,
) {
    /** A piece of a page: [drawing] from column 1's left edge and a line's top, [lines] whole lines tall. */
    class Piece(val drawing: Drawing, val lines: Int)

    /**
     * How far an item stands from the one before it: whole lines, to the next field, or on the line before the next field
     * ([KICKER]: a label standing above the field it names, as "The field" does on a chapter's opener).
     */
    enum class Gap { NONE, LINE, TWO, FIELD, KICKER }

    /**
     * An item: pieces kept on one page when they fit one (a page may break between them only when it must), [gap] before it,
     * the [block] it draws (for the person's marks and the reader's controls) and its [id] (a block's).
     */
    class Item(val pieces: List<Piece>, val gap: Gap = Gap.LINE, val block: Block? = null, val id: String = "") {
        val lines: Int get() = pieces.sumOf { it.lines }
    }

    /** A section: its [items], the first being its title and opening; [title] repeated as a label when it runs on. */
    class Section(val id: String, val title: String, val items: List<Item>)

    /** A chapter: its [number] (from 1), its opener's items, its sections. */
    class Chapter(val id: String, val number: Int, val title: String, val opener: List<Item>, val sections: List<Section>)

    /** The apparatus read off the book as it is drawn (TEXTBOOK.md §3.9): numbers, references, first uses. */
    val refs = BookRefs(book)

    // The pen reads references as links: "Figure 4.2" where `[[#ref]]` is written, a tag over it to where it goes.
    val pen = Pen(faces, RecordingInk(), book.title, grid).also { it.marks = marks.withRefs(refs::link) }

    /** Body words as drawn: the glossary's symbols marked; references stay `[[#…]]`, which the pen reads as links. */
    private fun prose(text: String): String = marks.body(text)
    private val T = grid.type
    private val L = BookGrid.LINE

    /** Column [n]'s left edge in a block's drawing, and the width from column [from] to column [to]. */
    private fun c(n: Int) = grid.col(n)
    private fun w(from: Int, to: Int = grid.columns) = grid.span(to - from + 1)

    /** The page's width between the margins: every drawing's width. */
    val width: Float get() = grid.span(grid.columns)

    /** A drawing of [lines] whole lines (or as many as [draw] took), its words and cards set by [draw]. */
    private fun piece(draw: Pen.() -> Float): Piece {
        val d = pen.record(width, draw)
        val lines = grid.linesOf(d.height)
        return Piece(Drawing(d.width, lines * L, d.ops), lines)
    }

    // ---- the book -------------------------------------------------------------------------------------------------

    /** Every kept chapter (the caller filters: [GuideBook.forExport] for an export, all of them in the reader). */
    fun chapters(): List<Chapter> = book.chapters.mapIndexed { ci, c -> chapter(ci, c) }

    fun chapter(ci: Int, c: GuideBook.Chapter): Chapter {
        val opener = mutableListOf<Item>()
        // Its number at 24/32 in column 1, its title from column 2 on line 1; its summary from line 3 (§8).
        opener += Item(listOf(piece {
            val big = T.big
            set(two(ci + 1), c(1), 0f, w(1, 1), big)
            var h = set(c.title, c(2), 0f, w(2), big)
            // Each one line under what stands above it, however many lines that took (a title may wrap).
            if (c.summary.isNotBlank()) h = (h + L).let { at -> at + set(c.summary, c(2), at, w(2), T.body) }
            if (!c.written) h = (h + L).let { at -> at + set("Not written yet.", c(2), at, w(2), T.body) }
            h
        }), Gap.NONE, id = c.id)
        // The chapter's abstract, when it opens the chapter: on the opener under the summary (TEXTBOOK.md §3.9).
        openerAbstract(c)?.let { a -> opener += Item(listOf(abstractPiece(a)), Gap.LINE, a, a.id) }
        val field = field(c)
        if (field.isNotEmpty()) opener += field
        var lessons = 0
        val sections = c.sections.mapIndexed { si, s ->
            val ordinal = if (s.blocks.firstOrNull() is Block.Lesson) ++lessons else 0
            section(ci, si, c, s, ordinal)
        }
        return Chapter(c.id, ci + 1, c.title, opener, sections)
    }

    /** "The field": a chapter's matchups listed on its opener (§8, `03-chapter`), each its deck's art, name, side counts and plan. */
    private fun field(c: GuideBook.Chapter): List<Item> {
        val sides = c.sections.flatMap { it.blocks }.filterIsInstance<Block.Ledger>().map { it.side }
        if (sides.isEmpty()) return emptyList()
        val head = Item(listOf(piece {
            label("The field", c(1), 0f, w(1, 3))
            right("Side", width, 0f, T.label)
            L
        }), Gap.KICKER)
        val step = grid.fieldLines + 1
        val rows = sides.map { side ->
            Item(listOf(piece {
                val art = matchupArt(side)
                if (art != null) square(art, c(1), 0f, w(1, 2))
                val x = if (art != null) c(3) else c(2)
                val counts = "+${side.sideIn.size} \u2212${side.sideOut.size}"
                // The name may wrap: the plan stands under its last line, never over it.
                val name = set(side.matchup, x, 0f, width - x - faces.medium.width(counts, T.body.size) - grid.gutter, T.body, faces.medium)
                right(counts, width, 0f, T.body)
                val words = if (side.plan.isNotBlank()) set(prose(side.plan), x, name, width - x, T.body) else 0f
                // A row keeps the field's rhythm (§2): it ends where the next field begins, a line at least under its words.
                val need = maxOf(if (art != null) grid.linesOf(w(1, 2)) else 0, grid.linesOf(name + words) + 1, step)
                ((need + step - 1) / step * step) * L
            }), Gap.NONE)
        }
        return listOf(head) + rows
    }

    /** The section being laid out's title and words: a line's head leaves out what they already say. */
    private var said: Set<String> = emptySet()

    fun section(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, ordinal: Int = 0): Section {
        val items = mutableListOf<Item>()
        val first = s.blocks.firstOrNull { it !is Block.Unknown }
        val ownHead = first is Block.Lesson || first is Block.Ledger || (first is Block.Line && same(first.line.name, s.title))
        if (!ownHead) items += Item(listOf(piece { set(s.title, c(2), 0f, w(2), T.big) }), Gap.FIELD, id = s.id)
        // What the section says already, a line under it need not say again: its title, its words.
        said = setOf(s.title.trim()) + s.blocks.filterIsInstance<Block.Text>().map { it.text.trim() }
        val drawnOnOpener = if (si == 0) openerAbstract(c) else null
        s.blocks.forEachIndexed { bi, b ->
            if (b === drawnOnOpener) return@forEachIndexed
            val its = block(b, s.title, if (b === first) ordinal else 0)
            its.forEachIndexed { k, item ->
                // A section starts on a field; its first item is its head when it has no title of its own.
                items += if (bi == 0 && k == 0 && ownHead) Item(item.pieces, Gap.FIELD, item.block, item.id.ifBlank { s.id }) else item
            }
        }
        said = emptySet()
        // Its notes gathered at its end, numbered in the chapter's order (TEXTBOOK.md §3.9).
        val notes = s.blocks.filterIsInstance<Block.Note>()
        if (notes.isNotEmpty()) items += notesItem(notes)
        return Section(s.id, s.title, items)
    }

    // ---- the front page (§8, `01-cover`) ---------------------------------------------------------------------------

    /** The cover's top: the deck's art two columns at column 1; "A guide to the deck", the title and the big idea at column 3. */
    fun coverTop(cover: String?): Piece = piece {
        val x = if (cover != null) c(3) else c(1)
        if (cover != null) square(cover, c(1), 0f, w(1, 2))
        var y = label("A guide to the deck", x, 0f, width - x)
        y += set(book.title, x, y, width - x, T.big)
        if (book.bigIdea.isNotBlank()) y = maxOf(y + L, 3 * L).let { at -> at + set(book.bigIdea, x, at, width - x, T.body) }
        maxOf(y, if (cover != null) w(1, 2) else 0f)
    }

    /** The chance to open a starter going first, when the deck has a starters role: the cover's one figure. */
    val starterOdds: Double?
        get() {
            val role = facts.roles.firstOrNull { it.name.contains("starter", ignoreCase = true) } ?: return null
            if (facts.deckSize <= 0 || role.count <= 0) return null
            return GuideFacts.odds(role.count, facts.deckSize, 5)
        }

    /** The cover's figure at 24/32 in columns 1–2, its words beside it at column 3 and its proof's word under them. */
    fun coverFigure(): Piece? {
        val p = starterOdds ?: return null
        return piece {
            set(GuideFacts.percent(p), c(1), 0f, w(1, 2), T.big)
            val h = set("of hands start, going first.", c(3), 0f, w(3), T.body)
            h + label("Computed", c(3), h, w(3))
        }
    }

    /** The contents: a line a chapter — its number (Medium) in column 1, its title in columns 2–5, its page right in column 6. */
    /**
     * The contents: each chapter's number, its whole title (wrapped, never cut — "Why it is good, and where it is" was, on
     * 2026-12-08) and its page on its first line, the whole entry a link; then the back matter. As tall as it takes: the
     * PDF and the slides measure it ([Piece.lines]).
     */
    fun contents(chapters: List<GuideBook.Chapter>, back: List<Back> = emptyList(), page: (GuideBook.Chapter) -> String): Piece = piece {
        var y = 0f
        chapters.forEachIndexed { i, ch ->
            set(two(book.chapters.indexOf(ch).let { if (it < 0) i else it } + 1), c(1), y, w(1, 1), T.body, faces.medium)
            val h = maxOf(L, set(ch.title, c(2), y, w(2, 5), T.body))
            right(page(ch), width, y, T.body)
            ink.tag("chapter:${ch.id}", 0f, y, width, h)
            y += h
        }
        // The back matter (TEXTBOOK.md §3.9): no number, its title and its page, a link like a chapter's.
        back.forEach { b ->
            val h = maxOf(L, set(b.title, c(2), y, w(2, 5), T.body))
            right(b.page, width, y, T.body)
            ink.tag("chapter:${b.id}", 0f, y, width, h)
            y += h
        }
        y
    }

    /**
     * [chapters] cut into runs whose contents each take at most [room] lines, in order — at least one chapter a run — and
     * whether the back matter fits after the last: for a contents that runs over pages or slides.
     */
    fun contentsParts(chapters: List<GuideBook.Chapter>, back: List<Back>, room: Int): Pair<List<List<GuideBook.Chapter>>, Boolean> {
        val parts = mutableListOf<List<GuideBook.Chapter>>()
        var rest = chapters
        while (rest.isNotEmpty()) {
            var n = rest.size
            while (n > 1 && contents(rest.take(n)) { "" }.lines > room) n--
            parts += rest.take(n)
            rest = rest.drop(n)
        }
        val backFits = parts.isNotEmpty() && back.isNotEmpty() && contents(parts.last(), back) { "" }.lines <= room
        return parts to backFits
    }

    /** A line of the contents after the chapters: the glossary. */
    data class Back(val id: String, val title: String, val page: String)

    /** The back matter the contents list, by [page] of its id: the glossary when the book has one. */
    fun back(page: (String) -> String): List<Back> = if (refs.hasGlossary) listOf(Back(GLOSSARY, "Glossary", page(GLOSSARY))) else emptyList()

    /** The cover's head: the subtitle as one label from column 1; a part after " · " from column 4, as kai's cover sets it. */
    fun coverHead(): Piece = piece {
        val parts = book.subtitle.split(" · ", limit = 2)
        // As tall as its longer part, when one wraps.
        val h = if (parts.size == 2) maxOf(label(parts[0], c(1), 0f, w(1, 3)), label(parts[1], c(4), 0f, w(4)))
            else label(book.subtitle, c(1), 0f, width)
        maxOf(h, L)
    }

    /** A page's running head: the chapter's number in column 1, its name in columns 2–5, the folio right in column 6. */
    fun runningHead(number: Int?, name: String, folio: String): Piece = piece {
        if (number != null) label(two(number), c(1), 0f, w(1, 1))
        // Cut where it still reads whole (the orchestrator, 2026-12-08: "Simultaneous Equation Cannons, from" was not).
        if (name.isNotBlank()) set(whole(name) { lineCount(it, w(2, 5), T.label) <= 1 }, c(2), 0f, w(2, 5), T.label, max = 1)
        if (folio.isNotBlank()) right(folio, width, 0f, T.label)
        L
    }

    /** A label alone, from column [col]: "Highlighted", "Your note", "Arianna, one card, continued". */
    fun labelPiece(text: String, col: Int = 2): Piece = piece { label(text, c(col), 0f, width - c(col)) }

    /** Words at 16/24 from column 2: the person's note. */
    fun wordsPiece(text: String, col: Int = 2, body: Boolean = false): Piece = piece { set(if (body) prose(text) else text, c(col), 0f, width - c(col), T.body) }

    // ---- the blocks ------------------------------------------------------------------------------------------------

    /** [b]'s items under the section titled [head]; [ordinal] a lesson's number in its chapter. */
    fun block(b: Block, head: String = "", ordinal: Int = 0): List<Item> = when (b) {
        is Block.Unknown -> emptyList()
        is Block.Text -> text(b)
        is Block.Lesson -> lesson(b, ordinal)
        is Block.Odds -> listOf(odds(b))
        is Block.Line -> line(b)
        is Block.Lanes -> listOf(lineHead(b.line, b)) + steps(b.line, b)
        is Block.Board -> listOf(board(b.up, b.down, emptySet(), null, b, b.caption))
        is Block.Ledger -> matchup(b, head)
        is Block.Hands -> hands(b)
        is Block.Checklist -> listOf(checklist(b))
        is Block.Table -> listOf(table(b))
        is Block.CardNotes -> b.cards.mapIndexed { i, rc -> roleCard(rc, b, i == 0) }
        is Block.Callout -> listOf(callout(b))
        is Block.Cells -> cells(b)
        is Block.Engine -> if (b.edges.isEmpty()) emptyList() else engine(b)
        is Block.Chart -> chart(b)
        is Block.Formula -> listOf(formula(b))
        is Block.Worked -> worked(b)
        is Block.Matrix -> matrix(b)
        is Block.Lookup -> lookup(b)
        is Block.Stepper -> stepper(b)
        is Block.Claim -> claim(b)
        is Block.Choice -> choice(b)
        is Block.Abstract -> listOf(Item(listOf(abstractPiece(b)), block = b, id = b.id))
        is Block.Objectives -> listOf(objectives(b))
        is Block.Term -> listOf(term(b))
        is Block.Caption -> listOf(caption(b))
        is Block.Note -> emptyList()
    }

    // ---- the argument and the apparatus (TEXTBOOK.md §3.7–§3.9) ---------------------------------------------------------

    /** A chapter's abstract when it is the first thing the chapter holds: drawn on its opener. */
    fun openerAbstract(c: GuideBook.Chapter): Block.Abstract? = c.sections.firstOrNull()?.blocks?.firstOrNull() as? Block.Abstract

    /** "In this chapter" as a label at column 2, the abstract's words under it. */
    private fun abstractPiece(a: Block.Abstract): Piece = piece { label("In this chapter", c(2), 0f, w(2)) + set(prose(a.text), c(2), L, w(2), T.body) }

    /** A claim argued (§3.7): its kind as a label, the claim at 24/32, then How, Evidence and What follows, each over its words. */
    private fun claim(b: Block.Claim): List<Item> {
        val kindWord = when (b.kind.lowercase()) { "thesis" -> "Thesis"; "weakness" -> "Weakness"; else -> "Strength" }
        val out = mutableListOf(Item(listOf(piece { label(kindWord, c(2), 0f, w(2)) + set(Pen.clean(refs.resolve(b.claim)), c(2), L, w(2), T.big) }), block = b, id = b.id))
        listOf("How" to b.mechanism, "Evidence" to b.evidence, "What follows" to b.consequence).filter { it.second.isNotBlank() }.forEach { (word, text) ->
            out += Item(listOf(piece { label(word, c(2), 0f, w(2)) + set(prose(text), c(2), L, w(2), T.body) }))
        }
        return out
    }

    /**
     * The theory of a card (§3.8): its art two columns at column 1, its name in Medium at column 3 with its copies right; then
     * Why it is here, Why three, what one copy fewer or more changes (the app's numbers), and what was considered.
     */
    private fun choice(b: Block.Choice): List<Item> {
        val n = if (b.copies > 0) b.copies else copies(b.card)
        val out = mutableListOf(Item(listOf(piece {
            square(b.card, c(1), 0f, w(1, 2))
            val count = if (n > 0) "×$n" else ""
            val cw = if (count.isEmpty()) 0f else faces.regular.width(count, T.body.size) + grid.gutter
            val y = set(b.card, c(3), 0f, width - c(3) - cw, T.body, faces.medium)
            if (count.isNotEmpty()) right(count, width, 0f, T.body)
            maxOf(y, w(1, 2))
        }), block = b, id = b.id))
        if (b.why.isNotBlank()) out += Item(listOf(piece { label("Why it is here", c(2), 0f, w(2)) + set(prose(b.why), c(2), L, w(2), T.body) }))
        if (b.count.isNotBlank()) out += Item(listOf(piece { label("Why ${numberWord(n)}", c(2), 0f, w(2)) + set(prose(b.count), c(2), L, w(2), T.body) }))
        if (n > 0 && facts.deckSize > 0) {
            val five = GuideFacts.sensitivity(n, facts.deckSize, 5).filter { it.first in 1..limitOf(b.card) }
            val words = "At least one in five cards: " + five.joinToString("; ") { (k, c) -> "with $k, ${GuideFacts.percent(c.p)}" } + "."
            out += Item(listOf(piece {
                var y = label("One copy fewer or more", c(2), 0f, w(2))
                y += set(words, c(2), y, w(2), T.body)
                y + label("Computed", c(2), y, w(2))
            }))
        }
        if (b.instead.isNotEmpty()) out += Item(listOf(piece {
            label("Considered", c(2), 0f, w(2)) + set(b.instead.joinToString(", ") { "[[$it]]" }, c(2), L, w(2), T.body)
        }))
        return out
    }

    /**
     * "You should now be able to" (or its title), each item numbered in column 1 as the checklist's (Done once the reader
     * ticks it, [ticks]), its words at column 2.
     */
    fun objectives(b: Block.Objectives, ticks: Set<Int> = emptySet()): Item = Item(listOf(piece {
        var y = label(b.title.ifBlank { "You should now be able to" }, c(2), 0f, w(2))
        b.items.forEachIndexed { i, item ->
            if (i in ticks) label("Done", c(1), y, w(1, 1)) else set((i + 1).toString(), c(1), y, w(1, 1), T.body, faces.medium)
            val h = set(prose(item), c(2), y, w(2), T.body)
            ink.tag("check:$i", 0f, y, width, h)
            y += h + if (i < b.items.lastIndex) L else 0f
        }
        y
    }), block = b, id = b.id)

    /** A term defined where the book first needs it: "Term" as a label, the term in Medium, its definition under it. */
    private fun term(b: Block.Term): Item = Item(listOf(piece {
        var y = label("Term", c(2), 0f, w(2))
        y += set(b.term, c(2), y, w(2), T.body, faces.medium)
        y + set(prose(b.definition), c(2), y, w(2), T.body)
    }), block = b, id = b.id)

    /** The caption under the block before it: its number ("Figure 4.2") as a label at column 2, its words under it. */
    private fun caption(b: Block.Caption): Item = Item(listOf(piece {
        val number = refs.captions[b.id].orEmpty()
        var y = if (number.isNotBlank()) label(number, c(2), 0f, w(2)) else 0f
        y + set(prose(b.text), c(2), y, w(2), T.body)
    }), block = b, id = b.id)

    /** A section's notes at its end (§3.9): "Notes" as a label, each its number in column 1, its words, its source under them. */
    private fun notesItem(notes: List<Block.Note>): Item = Item(listOf(piece {
        var y = label("Notes", c(2), 0f, w(2))
        notes.forEachIndexed { i, n ->
            set((refs.notes[n.id] ?: (i + 1)).toString(), c(1), y, w(1, 1), T.body, faces.medium)
            y += set(prose(n.text), c(2), y, w(2), T.body)
            if (n.source.isNotBlank()) y += label(n.source, c(2), y, w(2))
            if (i < notes.lastIndex) y += L
        }
        y
    }), Gap.LINE, id = notes.first().id.let { "$it/notes" })

    /**
     * The glossary at the back (§3.9), a view never stored, when the book defines a term: "Glossary" at 24/32, then every term the book defines and every
     * one of the glossary's symbols its words use, in the alphabet's order, each in Medium (a symbol before its name) with
     * its definition under it.
     */
    fun glossary(): List<Item> {
        // Only a book that defines terms of its own has one: a book written before the textbook prints as it did.
        if (!refs.hasGlossary) return emptyList()
        // Each entry: its sort key, its name as drawn, its definition, and its id (a defined term's is what its first uses link to).
        val own = refs.terms.map { listOf(it.term, it.term, prose(it.definition), BookRefs.glossaryId(GuideBook.slug(it.term))) }
        val used = usedSymbols().filter { t -> own.none { it[0].equals(t.name, ignoreCase = true) } }
            .mapNotNull { t -> BookGlossary.definitions[t.id]?.let { d -> listOf(t.name, "[[${t.name}]]", d, "") } }
        val all = (own + used).sortedBy { it[0].lowercase() }
        if (all.isEmpty()) return emptyList()
        val head = Item(listOf(piece { set("Glossary", c(2), 0f, w(2), T.big) }), Gap.NONE, id = GLOSSARY)
        return listOf(head) + all.map { (_, name, definition, id) ->
            Item(listOf(piece { set(name, c(2), 0f, w(2), T.body, faces.medium).let { it + set(definition, c(2), it, w(2), T.body) } }), id = id)
        }
    }

    /** The glossary's terms the book's words use, by its own marking of them. */
    private fun usedSymbols(): List<BookGlossary.Term> {
        val words = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Text>().joinToString("\n") { BookGlossary.marked(it.text) }
        return BookGlossary.terms.filter { t -> t.names.any { n -> "[[${n}]]".lowercase() in words.lowercase() } }
    }

    /** The copies of [card] a deck may run: three, or the list in force's limit when the painter knows it. */
    fun limitOf(card: String): Int = (marks.statsOf(card)?.limit ?: MAX_COPIES).coerceIn(0, MAX_COPIES)

    /** A number of copies in words: "three". */
    private fun numberWord(n: Int): String = listOf("none", "one", "two", "three", "four", "five", "six").getOrElse(n) { n.toString() }

    // ---- the textbook's blocks (TEXTBOOK.md) --------------------------------------------------------------------------

    /**
     * How many cards a role or a list of cards is, and what to call them in a sentence: a role by its name in lower case
     * ("starters"; "going second cards" for a name that is not a plural), cards by their names as printed.
     */
    fun countOf(role: String, cards: List<String>): Named =
        if (role.isNotBlank()) {
            val n = facts.roles.firstOrNull { it.name.equals(role, ignoreCase = true) }?.count ?: 0
            val low = role.trim().lowercase()
            if (low.endsWith("s")) Named(n, low, GuideFacts.singular(low), "of the $low") else Named(n, "$low cards", "$low card", "of the $low cards")
        } else {
            val names = cards.distinct()
            Named(names.sumOf { copies(it) }, names.joinToString(" and "), names.joinToString(" or "), names.joinToString(" or "))
        }

    /** A count of cards and its words: [many] ("starters", "Mulcharmy Fuwalos"), [one] ("starter") and [of] ("of the starters"). */
    data class Named(val count: Int, val many: String, val one: String, val of: String)

    /** A chart (§3.1): drawn by [BookCharts] from the deck's numbers or the writer's; nothing when it has nothing to draw. */
    private fun chart(b: Block.Chart): List<Item> {
        val named = countOf(b.role, b.cards)
        // A card runs at most three copies, or fewer when the list in force limits it: a chart of named cards stops there.
        // Only a role, labelled as a group, may chart four and more.
        val most = if (b.role.isNotBlank()) facts.deckSize else b.cards.distinct().sumOf { limitOf(it) }
        val m = BookCharts.model(b, facts.deckSize, named.count, named.of, most) ?: return emptyList()
        return listOf(Item(listOf(piece { BookCharts.draw(this, m, 0f, width) }), block = b, id = b.id))
    }

    /** A formula (§3.2) from column 2, its words under it; one too wide for the page, or that does not read, in words. */
    private fun formula(b: Block.Formula): Item = Item(listOf(piece {
        // Numbered "(4.1)" right in column 6 on the formula's first row, when it has a ref; the formula keeps clear of it.
        val number = refs.equations[b.id]
        val room = if (number == null) w(2) else w(2) - faces.regular.width(number, T.body.size) - grid.gutter
        if (number != null) runCatching { BookMath.rows(this, b.math, room)?.firstOrNull() }.getOrNull()?.let { (row, _) ->
            right(number, width, kotlin.math.ceil(row.up / 8f - 1e-3f) * 8f - 8f, T.body)
        }
        var y = math(b.math, c(2), 0f, room)
        if (b.words.isNotBlank()) y += set(prose(b.words), c(2), y, w(2), T.body)
        y
    }), block = b, id = b.id)

    /** [text] set as a formula from [x] in [room]; in words when it cannot be (an older book, a hand-made file). */
    private fun Pen.math(text: String, x: Float, top: Float, room: Float): Float =
        runCatching { BookMath.set(this, text, x, top, room) }.getOrNull() ?: set(BookMath.plain(text), x, top, room, T.body)

    /**
     * A worked example (§3.3): "Worked example" (or its title) as a label, each step its number in column 1 and its working
     * from column 2 with its words under it, then the result on the next field in the cover's figure form — not a box.
     */
    private fun worked(b: Block.Worked): List<Item> {
        val (steps, result, computed) = if (b.compute.isNotBlank()) {
            val a = countOf(b.role, b.cards)
            val o = countOf(b.other, b.otherCards)
            val w = GuideFacts.worked(b.compute, a.many, a.count, facts.deckSize, b.hand, b.k, o.count, o.many, a.one) ?: return emptyList()
            Triple(w.steps.map { it.math to it.words }, w.value to w.words, true)
        } else {
            if (b.steps.isEmpty()) return emptyList()
            Triple(b.steps.map { it.math to it.words }, b.result?.let { it.value to it.words }, false)
        }
        val pieces = steps.mapIndexed { i, (math, words) ->
            piece {
                var y = if (i > 0) L else 0f
                if (i == 0) y += label(b.title.ifBlank { "Worked example" }, c(2), 0f, w(2))
                val top = y
                set((i + 1).toString(), c(1), top, w(1, 1), T.body, faces.medium)
                if (math.isNotBlank()) y += math(math, c(2), y, w(2))
                if (words.isNotBlank()) y += set(prose(words), c(2), y, w(2), T.body)
                maxOf(y, top + L)
            }
        }
        val out = mutableListOf(Item(pieces, block = b, id = b.id))
        if (result != null) out += Item(listOf(piece {
            set(result.first, c(1), 0f, w(1, 2), T.big)
            val h = set(prose(result.second), c(3), 0f, w(3), T.body)
            if (computed) h + label("Computed", c(3), h, w(3)) else h
        }), Gap.FIELD, b, "${b.id}/result")
        return out
    }

    /**
     * A matrix (§3.4): its title and its columns' label as labels, then a table whose first column is the rows' heads in
     * Medium and whose header is the columns' heads — the table's own layout, stacking a row at a time when too wide.
     */
    private fun matrix(b: Block.Matrix): List<Item> {
        if (b.cols.heads.isEmpty() || b.cells.isEmpty()) return emptyList()
        val t = Block.Table(listOf(b.rows.label) + b.cols.heads, b.cells.mapIndexed { r, row -> listOf(b.rows.heads.getOrElse(r) { "" }) + row }, b.id)
        val heads = listOf(b.title, b.cols.label).filter { it.isNotBlank() }
        val head = if (heads.isEmpty()) emptyList() else listOf(piece { heads.fold(0f) { y, h -> y + label(h, c(2), y, w(2)) } })
        return listOf(Item(head + table(t).pieces, block = b, id = b.id))
    }

    /** The table [b] works out from the deck as it is drawn, or null without the Extra Deck or the cards' stats. */
    fun lookupTable(b: Block.Lookup): Lookups.Table? = extra?.let { Lookups.of(b.of, it, marks::statsOf, b.from, b.to) }

    /**
     * A table worked out from the deck (§3.5): its title and its columns' label, the columns' heads over the cells, each
     * row its head in column 1 (Medium) and a cell a column — the cell's words, its label under them; then how to read it,
     * and the cards behind each head. Without the deck, one line saying so.
     */
    private fun lookup(b: Block.Lookup): List<Item> {
        if (b.of == Lookups.SMALL_WORLD) return smallWorld(b)
        val t = lookupTable(b) ?: return listOf(Item(listOf(piece {
            var y = if (b.title.isNotBlank()) label(b.title, c(2), 0f, w(2)) else 0f
            // Without the deck, how to see it; with a deck whose Extra Deck has no pair, that, in words (never "open the deck").
            val words = if (extra == null) "Worked out from the deck's Extra Deck: open the guide with its deck to see it."
            else "This Extra Deck has no Fusion Monster to banish beside two Xyz Monsters of one Rank: [[${Lookups.CARD_NAME}]] cannot resolve from it."
            y += set(prose(words), c(2), y, w(2), T.body)
            y
        }), block = b, id = b.id))
        val per = grid.columns - 1
        val out = mutableListOf<Item>()
        t.colHeads.indices.chunked(per).forEachIndexed { part, cols ->
            val pieces = mutableListOf<Piece>()
            pieces += piece {
                var y = 0f
                if (part == 0 && b.title.isNotBlank()) y += label(b.title, c(2), y, w(2))
                y += label(t.colsLabel, c(2), y, w(2))
                // What the small figure under a cell means, once, above the table (the orchestrator, 2026-12-08).
                if (part == 0 && t.under.isNotBlank()) y += set(t.under, c(2), y, w(2), T.body) + L
                label(t.rowsLabel, c(1), y, w(1, 1))
                cols.forEachIndexed { k, j -> label(t.colHeads[j], c(2 + k), y, w(2 + k, 2 + k)) }
                y + L
            }
            // A piece a few rows, so a page breaks between rows and never inside one.
            t.rowHeads.indices.chunked(LOOKUP_ROWS).forEach { rows ->
                pieces += piece {
                    var top = 0f
                    rows.forEach { r ->
                        set(t.rowHeads[r], c(1), top, w(1, 1), T.body, faces.medium)
                        // A total the Extra Deck cannot make says so in words (the orchestrator, 2026-12-08).
                        if (t.cells[r].all { it.main.isBlank() }) set(t.none, c(2), top, w(2), T.body)
                        // A row with a label under a cell takes two lines; one with nothing in it, one.
                        val under = cols.any { j -> t.cells[r][j].under.isNotBlank() }
                        cols.forEachIndexed { m, j ->
                            val cell = t.cells[r][j]
                            if (cell.main.isNotBlank()) set(cell.main, c(2 + m), top, w(2 + m, 2 + m), T.body)
                            if (cell.under.isNotBlank()) label(cell.under, c(2 + m), top + L, w(2 + m, 2 + m))
                        }
                        top += if (under) 2 * L else L
                    }
                    top
                }
            }
            out += Item(pieces, if (part == 0) Gap.LINE else Gap.TWO, b, if (part == 0) b.id else "${b.id}/part/${part + 1}")
        }
        if (t.note.isNotBlank()) out += Item(listOf(piece { label("How to read it", c(2), 0f, w(2)) + set(t.note, c(2), L, w(2), T.body) }))
        t.key.forEach { k -> out += Item(listOf(counted(k.head, k.cards.sumOf { it.second }, k.cards))) }
        return out
    }

    /**
     * Small World's routes (§3.5), worked out from the main deck as it is drawn: for each card to find, "To find" over it,
     * then each card you can reveal and the Deck's card it goes through, a line each, the cards marked; at most eight a
     * card, the rest counted. Without the deck, one line saying so.
     */
    private fun smallWorld(b: Block.Lookup): List<Item> {
        val deck = main
        if (deck == null || b.cards.isEmpty()) return listOf(Item(listOf(piece {
            var y = if (b.title.isNotBlank()) label(b.title, c(2), 0f, w(2)) else 0f
            y += set("Worked out from the main deck: open the guide with its deck to see it.", c(2), y, w(2), T.body)
            y
        }), block = b, id = b.id))
        val paths = Lookups.smallWorld(deck, marks::statsOf, b.cards)
        return paths.targets.mapIndexed { i, (target, routes) ->
            Item(listOf(piece {
                var y = 0f
                if (i == 0 && b.title.isNotBlank()) y += label(b.title, c(2), y, w(2))
                y += label("To find", c(2), y, w(2))
                y += set("[[$target]]", c(2), y, w(2), T.body, faces.medium)
                if (routes.isEmpty()) y += set("No card of this deck reaches it.", c(2), y, w(2), T.body)
                routes.take(SMALL_WORLD_ROUTES).forEach { r -> y += set("Reveal [[${r.reveal}]], through [[${r.bridge}]].", c(2), y, w(2), T.body) }
                if (routes.size > SMALL_WORLD_ROUTES) y += label("and ${routes.size - SMALL_WORLD_ROUTES} more ways", c(2), y, w(2))
                y
            }), Gap.LINE, b, if (i == 0) b.id else "${b.id}/${i + 1}")
        }
    }

    /** A stepper's frames: the app's, walked from its position through its lookup's method, or the writer's. */
    fun stepperFrames(b: Block.Stepper): List<Block.Stepper.Frame> {
        if (b.of.isBlank()) return b.frames
        val pos = b.position ?: return emptyList()
        val ed = extra ?: return emptyList()
        return when (b.of) {
            Lookups.CANNONS -> Lookups.cannonsFrames(Lookups.Cannons.of(ed, marks::statsOf), pos, b.target, marks::statsOf, b.equation).orEmpty()
            else -> emptyList()
        }
    }

    /**
     * A stepper (§3.6): each frame an item — "Step 2 of 6" as a label, its words, its working, the cards it shows apart and,
     * when the board changed, the board: their side over yours, each row a field named in column 1, a hand its count. Frame
     * 1 has the block's id, the rest `<id>/frame/<n>`, so a note on a frame keeps to it.
     */
    private fun stepper(b: Block.Stepper): List<Item> {
        val frames = stepperFrames(b)
        if (frames.isEmpty()) {
            // With the deck known, a board whose total the Extra Deck cannot make says so; without it, how to see it.
            val pos = b.position
            val words = if (b.of == Lookups.CANNONS && extra != null && pos != null) {
                val n = pos.you.hand + pos.you.field + pos.them.hand + pos.them.field
                "This board counts $n cards in both hands and on the field, and this Extra Deck has no pair that makes $n: " +
                    "[[${Lookups.CARD_NAME}]] cannot resolve here."
            } else "Walked through from the deck's Extra Deck: open the guide with its deck to see it."
            return listOf(Item(listOf(piece {
                var y = if (b.title.isNotBlank()) label(b.title, c(2), 0f, w(2)) else 0f
                y += set(words, c(2), y, w(2), T.body)
                y
            }), block = b, id = b.id))
        }
        return frames.mapIndexed { i, f ->
            Item(frame(b, i, frames.size, f), if (i == 0) Gap.LINE else Gap.TWO, b, frameId(b, i))
        }
    }

    /** The id of [b]'s frame [i] (from 0): the block's own for the first. */
    fun frameId(b: Block.Stepper, i: Int): String = if (i == 0) b.id else "${b.id}/frame/${i + 1}"

    /** One frame's pieces: its words and working, then its cards, then its board. */
    fun frame(b: Block.Stepper, i: Int, of: Int, f: Block.Stepper.Frame): List<Piece> {
        val out = mutableListOf<Piece>()
        out += piece {
            var y = 0f
            if (i == 0 && b.title.isNotBlank()) y += label(b.title, c(2), y, w(2))
            y += label("Step ${i + 1} of $of", c(2), y, w(2))
            if (f.words.isNotBlank()) y += set(prose(f.words), c(2), y, w(2), T.body)
            f.math.split('\n').filter { it.isNotBlank() }.forEach { m -> y += math(m, c(2), y, w(2)) }
            y
        }
        if (f.cards.isNotEmpty()) out += piece {
            val zone = grid.column
            val lines = grid.linesOf(zone * CARD)
            var y = L
            f.cards.take(grid.columns - 1).forEachIndexed { j, card ->
                printed(card, c(2 + j), y, zone)
                if (card in f.lit) label("New", c(2 + j), y + lines * L, zone)
            }
            y += lines * L + if (f.lit.any { it in f.cards }) L else 0f
            y
        }
        if (f.you != null || f.them != null) out += sides(f.you ?: Block.Stepper.Side(), f.them ?: Block.Stepper.Side(), f.lit.toSet())
        return out
    }

    /**
     * Both sides of a duel's board (§3.6), their side over yours, each a piece so a page or a slide may break between them:
     * their hand, their spells and traps, their monsters; then your monsters, your spells and traps, your hand.
     */
    private fun sides(you: Block.Stepper.Side, them: Block.Stepper.Side, lit: Set<String>): List<Piece> {
        fun side(rows: List<Pair<String, List<String>>>, hand: Pair<String, Int>, handFirst: Boolean): Piece = piece {
            val zone = grid.column
            val cardLines = grid.linesOf(zone * CARD)
            var y = L
            fun hand() {
                label(hand.first, c(1), y, w(1, 1))
                set(if (hand.second == 1) "1 card" else "${hand.second} cards", c(2), y, w(2), T.body)
                y += maxOf(L, setHeight(hand.first, w(1, 1), T.label))
            }
            if (handFirst) hand()
            rows.forEachIndexed { k, (name, cards) ->
                if (handFirst || k > 0) y += L
                label(name, c(1), y, zone)
                if (cards.isEmpty()) {
                    y += maxOf(L, setHeight(name, zone, T.label))
                    return@forEachIndexed
                }
                var lines = cardLines
                cards.take(5).forEachIndexed { j, card ->
                    val x = c(2 + ORDER[j])
                    printed(card, x, y, zone)
                    if (card in lit) {
                        label("New", x, y + cardLines * L, zone)
                        lines = cardLines + 1
                    }
                }
                y += lines * L
            }
            if (!handFirst) {
                y += L
                hand()
            }
            y
        }
        return listOf(
            side(listOf("Their spells & traps" to them.spells, "Their monsters" to them.monsters), "Their hand" to them.hand, handFirst = true),
            side(listOf("Your monsters" to you.monsters, "Your spells & traps" to you.spells), "Your hand" to you.hand, handFirst = false),
        )
    }

    /** Words: a label at column 2 above them, then each paragraph at 16/24 from column 2 (a few lines a piece). */
    private fun text(t: Block.Text): List<Item> {
        if (t.text.isBlank()) return emptyList()
        val lines = pen.layout(prose(refs.text(t)), w(2), T.body)
        val chunks = lines.chunked(CHUNK)
        val pieces = chunks.mapIndexed { k, chunk ->
            piece {
                var y = 0f
                if (k == 0 && t.label.isNotBlank()) y += label(t.label, c(2), 0f, w(2))
                chunk.forEachIndexed { i, l -> line(l, c(2), y + i * L, T.body) }
                y + chunk.size * L
            }
        }
        return listOf(Item(pieces, block = t, id = t.id))
    }

    /** A lesson (§8, `02-lesson`): its ordinal and maxim at 24/32; on the next field its card's art beside its label and number. */
    private fun lesson(l: Block.Lesson, ordinal: Int): List<Item> {
        val head = Item(listOf(piece {
            if (ordinal > 0) set(ordinal.toString(), c(1), 0f, w(1, 1), T.big)
            set(l.maxim, c(2), 0f, w(2), T.big)
        }), block = l, id = l.id)
        if (l.card.isBlank() && l.number.isBlank()) return listOf(head)
        val drawn = l.card.isNotBlank() && !aside
        val figure = Item(listOf(piece {
            val x = if (drawn) c(3) else c(2)
            if (drawn) square(l.card, c(1), 0f, w(1, 2))
            var y = 0f
            if (l.label.isNotBlank()) y += label(l.label, x, 0f, width - x)
            if (l.number.isNotBlank()) y += set(l.number, x, y, width - x, T.big)
            maxOf(y, if (drawn) w(1, 2) else 0f)
        }), Gap.FIELD)
        return listOf(head, figure)
    }

    /** Odds (§8): the title as a label; each row its label and its cards' thumbnails, its percentage right; "Computed" under. */
    private fun odds(o: Block.Odds): Item {
        if (o.rows.size == 1) return oddsFigure(o)
        fun count(row: Block.Odds.Row): Int =
            if (row.role.isNotBlank()) facts.roles.firstOrNull { it.name.equals(row.role, ignoreCase = true) }?.count ?: 0
            else row.cards.distinct().sumOf { copies(it) }
        return Item(listOf(piece {
            var y = 0f
            if (o.title.isNotBlank()) y += label(o.title, c(2), 0f, w(2))
            o.rows.forEach { row ->
                val pct = GuideFacts.percent(GuideFacts.odds(count(row), facts.deckSize, o.hand))
                val room = width - c(2) - faces.regular.width(pct, T.body.size) - grid.gutter
                // The row's words, then each of its cards' thumbnails, a mark with no name after it.
                val text = row.label
                val lines = layout(text, room, T.body)
                lines.forEachIndexed { i, l -> line(l, c(2), y + i * L, T.body) }
                var x = c(2) + faces.regular.width(lines.lastOrNull()?.text.orEmpty(), T.body.size) + BookMarks.GAP
                val lastY = y + (lines.size - 1).coerceAtLeast(0) * L
                // A row given by role shows the role's cards, as the lesson board's second row does.
                val shown = row.cards.ifEmpty { book.roles.firstOrNull { it.name.equals(row.role, ignoreCase = true) }?.cards?.map { it.card }.orEmpty() }
                shown.distinct().forEach { card ->
                    marks.resolve(card)?.takeIf { it is BookMark.Card }?.let { m ->
                        if (x + BookMarks.width(m) <= c(2) + room) {
                            BookMarks.draw(ink, m, x, baseline(lastY, T.body), faces.regular.capHeight(T.body.size))
                            x += BookMarks.width(m) + BookMarks.GAP
                        }
                    }
                }
                right(pct, width, y, T.body)
                y += maxOf(1, lines.size) * L
            }
            right("Computed", width, y, T.label)
            y + L
        }), block = o, id = o.id)
    }

    /** A line (§8, `04-line`, `05-board`): its name and note, each step an item, then the board it ends on. */
    private fun line(b: Block.Line): List<Item> {
        val l = b.line
        val out = mutableListOf(lineHead(l, b))
        out += steps(l, b)
        if (hasBoard(b)) out += lineBoard(b, l.steps.lastIndex)
        return out
    }

    /** Whether [b] ends on a board: it has steps, and frames asked for or an end board written. */
    fun hasBoard(b: Block.Line): Boolean = b.line.steps.isNotEmpty() && (b.frames || b.line.endBoard.isNotEmpty() || b.line.endSet.isNotEmpty())

    /** The board after [step] of [b] (from 0): "After step N", New under the card that step put there. The last is the end board. */
    fun lineBoard(b: Block.Line, step: Int): Item {
        val states = frameStates(b.line, kind)
        val at = step.coerceIn(0, states.lastIndex)
        val f = states[at]
        val d = board(f.up, f.down, newAfter(b.line.steps[at], f), "After step ${at + 1}", b, "")
        return Item(d.pieces, d.gap, b, "${b.id}/board")
    }

    /** One row of odds (§9): the cover's figure — 24/32 in columns 1–2, the row's words at column 3, its proof's word under them. */
    private fun oddsFigure(o: Block.Odds): Item {
        val row = o.rows.single()
        val n = if (row.role.isNotBlank()) facts.roles.firstOrNull { it.name.equals(row.role, ignoreCase = true) }?.count ?: 0
            else row.cards.distinct().sumOf { copies(it) }
        return Item(listOf(piece {
            var y = 0f
            if (o.title.isNotBlank()) y += label(o.title, c(3), 0f, w(3))
            set(GuideFacts.percent(GuideFacts.odds(n, facts.deckSize, o.hand)), c(1), y, w(1, 2), T.big)
            val h = set(row.label, c(3), y, w(3), T.body)
            y + h + label("Computed", c(3), y + h, w(3))
        }), block = o, id = o.id)
    }

    /** A line's name at 24/32 from column 2, its note at 16/24 from line 3. */
    private fun lineHead(l: ReaderGuide.Line, b: Block): Item {
        val name = l.name.takeIf { it.isNotBlank() && said.none { t -> same(t, it) } }
        val note = l.note.takeIf { it.isNotBlank() && it.trim() !in said }
        return Item(listOf(piece {
            var h = if (name != null) set(name, c(2), 0f, w(2), T.big) else 0f
            // The note one line under the name's last line: a name that wraps pushes it down (kai's formatting error, 4 Dec).
            if (note != null) h = (if (h > 0f) h + L else 0f).let { at -> at + set(prose(note), c(2), at, w(2), T.body) }
            h
        }), if (name == null && note == null) Gap.NONE else Gap.LINE, block = b, id = b.id)
    }

    /** A line's steps: each its number at 24/32, its phase as a label, the step at 16/24; two lines before their turn. */
    fun steps(l: ReaderGuide.Line, b: Block?): List<Item> {
        var theirsBefore = false
        return l.steps.mapIndexed { i, s ->
            val theirs = s.phase.startsWith("Their", ignoreCase = true)
            val gap = if (i > 0 && theirs && !theirsBefore) Gap.TWO else Gap.LINE
            theirsBefore = theirs
            Item(listOf(step(i, s, w(2))), gap, b, if (b != null) "${b.id}/step/${i + 1}" else "")
        }
    }

    /** One step at [x] in [width]: its number in column 1, its phase over its words. */
    fun step(i: Int, s: ReaderGuide.Step, room: Float, x: Float = c(2), number: Float = c(1)): Piece = piece {
        set((i + 1).toString(), number, 0f, w(1, 1), T.big)
        var y = 0f
        if (s.phase.isNotBlank()) y += label(s.phase, x, 0f, room)
        y += set(stepWords(s), x, y, room, T.body)
        ink.tag("step:$i", 0f, 0f, width, y)
        s.stoppedBy.takeIf { it.isNotEmpty() }?.let { stoppers ->
            val names = stoppers.joinToString(" or ") { "[[$it]]" }
            y += set("**If $names:** ${prose(s.ifStopped)}".trim(), x, y, room, T.body)
        }
        y
    }

    /** A step's words: the card in Medium with its thumbnail, then the action. */
    fun stepWords(s: ReaderGuide.Step): String = prose(s.action).let { a -> if (s.card.isBlank()) a else "**[[${s.card}]].** $a" }

    /**
     * What a board after [step] marks New (the one rule for every painter, the coordinator, 2026-12-04): the cards the step
     * changed that it names — its own card, or a `[[card]]` in its words.
     */
    fun newAfter(step: ReaderGuide.Step, f: FrameState): Set<String> {
        val named = setOf(step.card) + Regex("""\[\[([^\]]+)]]""").findAll(step.action).map { it.groupValues[1].trim() }
        return f.changed.filter { c -> named.any { it.equals(c, ignoreCase = true) } }.toSet()
    }

    /**
     * A board (§8): "After step N" at 24/32, then each row a field named in column 1 — Monsters, Spells & Traps — its printed
     * cards in the zones on columns 2–6 from the centre outward, a set card faded into the back, and New under the card the
     * last step put there.
     */
    fun board(up: List<String>, down: List<String>, new: Set<String>, title: String?, b: Block?, caption: String): Item =
        Item(listOf(piece {
            var y = 0f
            if (title != null) y += set(title, c(2), 0f, w(2), T.big) + L
            val zone = grid.column
            val cardLines = grid.linesOf(zone * CARD)
            listOf("Monsters" to up, "Spells & Traps" to down).forEachIndexed { k, (name, cards) ->
                if (k == 1) y += L
                val top = y
                label(name, c(1), top, zone)
                var lines = cardLines
                cards.take(5).forEachIndexed { j, card ->
                    val x = c(2 + ORDER[j])
                    printed(card, x, top, zone, set = k == 1)
                    if (card in new) {
                        label("New", x, top + cardLines * L, zone)
                        lines = cardLines + 1
                    }
                }
                y = top + lines * L
            }
            if (caption.isNotBlank()) y += L + set(caption, c(1), y + L, width, T.body)
            y
        }), Gap.FIELD, b, b?.id.orEmpty())

    /**
     * A matchup (§8, `06-matchup`, kai's pick of 4 Dec, the decklist): their deck's art two columns at column 1, "vs", their
     * name at 24/32 and their choke beside it; Plan over the plan; In and Out as decklists, a card a line with its signed
     * count in column 1; Why over the why. A side with no cards is left out.
     */
    private fun matchup(b: Block.Ledger, @Suppress("UNUSED_PARAMETER") head: String): List<Item> {
        val side = b.side
        val art = matchupArt(side)?.takeIf { !aside }
        val x = if (art != null) c(3) else c(2)
        val out = mutableListOf<Item>()
        out += Item(listOf(piece {
            if (art != null) square(art, c(1), 0f, w(1, 2))
            label("vs", x, 0f, width - x)
            var y = L + set(side.matchup, x, L, width - x, T.big)
            if (side.theirChoke.isNotBlank()) {
                y = maxOf(y + L, 3 * L)
                y += label("Their choke", x, y, width - x)
                y += set("[[${side.theirChoke}]]", x, y, width - x, T.body)
            }
            maxOf(y, if (art != null) w(1, 2) else 0f)
        }), block = b, id = b.id)
        if (side.plan.isNotBlank()) out += Item(listOf(piece { label("Plan", c(2), 0f, w(2)) + set(prose(side.plan), c(2), L, w(2), T.body) }))
        listOf(Triple("In", side.sideIn, "+"), Triple("Out", side.sideOut, "\u2212")).forEach { (word, cards, sign) ->
            if (cards.isNotEmpty()) out += Item(listOf(counted(word, cards.size, GuideFacts.counted(cards), sign)))
        }
        if (side.why.isNotBlank()) out += Item(listOf(piece { label("Why", c(2), 0f, w(2)) + set(prose(side.why), c(2), L, w(2), T.body) }))
        return out
    }

    /** The picture a matchup is shown with: its deck's cover, else their key card, else none. */
    fun matchupArt(side: ReaderGuide.Side): String? =
        marks.deckIn(side.matchup)?.cover ?: side.theirChoke.takeIf { it.isNotBlank() }

    /** Hands: each its verdict as a label in column 1, its printed cards on columns 2–6, its words under. */
    private fun hands(b: Block.Hands): List<Item> {
        if (b.hands.isEmpty()) {
            return facts.hands.mapIndexed { i, hand ->
                val words = when (hand.verdict) {
                    GuideFacts.Verdict.STARTS -> "Starts with [[${hand.starter.orEmpty()}]]."
                    GuideFacts.Verdict.SECOND -> "No starter: it plays going second."
                    GuideFacts.Verdict.BRICK -> "No ${facts.roles.firstOrNull()?.name?.lowercase() ?: "starter"}. ${GuideFacts.percent(facts.brick)} of hands."
                }
                Item(listOf(handPiece(hand.verdict.label, hand.cards, words, null)), if (i == 0) Gap.LINE else Gap.LINE, b, if (i == 0) b.id else "")
            }
        }
        return b.hands.mapIndexed { i, h -> Item(listOf(puzzle(h, true)), Gap.LINE, b, if (i == 0) b.id else "") }
    }

    /** A hand written out as a puzzle: its cards, "What do you do with it?", and its verdict and answer once [answer]. */
    fun puzzle(h: Block.Hands.Hand, answer: Boolean): Piece =
        handPiece(h.verdict.ifBlank { "Hand" }, h.cards, if (answer) h.answer else "", if (answer) null else "What do you do with it?")

    /**
     * A hand (§9): its verdict, or the puzzle's question, as a label at column 2 above the cards; the printed cards on columns
     * 2–6 from the next line, five a row, a sixth on the next field; the verdict's words or the answer at column 2 under them.
     */
    private fun handPiece(name: String, cards: List<String>, words: String, ask: String?): Piece = piece {
        var y = label(ask ?: name.replaceFirstChar { it.uppercase() }, c(2), 0f, w(2))
        val zone = grid.column
        val rowLines = grid.linesOf(zone * CARD)
        cards.chunked(5).forEachIndexed { r, row ->
            if (r > 0) y = y + L
            row.forEachIndexed { j, card -> printed(card, c(2 + j), y, zone) }
            y += rowLines * L
        }
        if (words.isNotBlank()) y += set(prose(words), c(2), y, w(2), T.body)
        y
    }

    /** A checklist: each item numbered in column 1 (Done in place of the number once ticked), its words at column 2. */
    fun checklist(b: Block.Checklist, ticks: Set<Int> = emptySet()): Item = Item(listOf(piece {
        var y = 0f
        if (b.title.isNotBlank()) y += label(b.title, c(2), 0f, w(2))
        b.items.forEachIndexed { i, item ->
            if (i in ticks) label("Done", c(1), y, w(1, 1)) else set((i + 1).toString(), c(1), y, w(1, 1), T.body, faces.medium)
            val h = set(prose(item), c(2), y, w(2), T.body)
            ink.tag("check:$i", 0f, y, width, h)
            y += h + if (i < b.items.lastIndex) L else 0f
        }
        y
    }), block = b, id = b.id)

    /**
     * A table (§9): its header as labels, rows on lines of 24, its columns on the grid's, numbers right-aligned; no rules.
     * A row too wide for the columns stacks: its first cell, then the rest under it.
     */
    private fun table(t: Block.Table): Item {
        val cols = maxOf(t.header.size, t.rows.maxOfOrNull { it.size } ?: 0)
        if (cols == 0) return Item(emptyList(), block = t, id = t.id)
        val natural = (0 until cols).map { k -> (listOf(t.header.getOrElse(k) { "" }) + t.rows.map { it.getOrElse(k) { "" } }).maxOf { faces.regular.width(Pen.clean(it), T.body.size) } }
        val spans = spans(natural)
        // A piece a row, so a page breaks between rows: the header with the first.
        val pieces = if (spans == null) {
            // Stacked: the first cell, then "Header: value" for the rest, a line between rows — words at column 2 (§4, §9).
            t.rows.mapIndexed { r, row ->
                piece {
                    var y = if (r > 0) L else 0f
                    y += set(row.firstOrNull().orEmpty(), c(2), y, w(2), T.body, faces.medium)
                    val rest = (1 until cols).mapNotNull { k -> row.getOrNull(k)?.takeIf { it.isNotBlank() }?.let { v -> t.header.getOrNull(k)?.takeIf { it.isNotBlank() }?.let { "$it: $v" } ?: v } }
                    if (rest.isNotEmpty()) y += set(rest.joinToString(" · "), c(2), y, w(2), T.body)
                    y
                }
            }
        } else {
            val starts = spans.runningFold(1) { a, n -> a + n }.dropLast(1)
            fun cellW(k: Int) = w(starts[k], starts[k] + spans[k] - 1)
            val numeric = (0 until cols).map { k -> t.rows.isNotEmpty() && t.rows.all { NUMBER.matches(it.getOrElse(k) { "" }.trim()) || it.getOrElse(k) { "" }.isBlank() } }
            fun Pen.row(row: List<String>, y: Float): Float = (0 until cols).maxOf { k ->
                val v = row.getOrElse(k) { "" }
                if (numeric[k]) { right(v, c(starts[k]) + cellW(k), y, T.body); L } else set(v, c(starts[k]), y, cellW(k), T.body, if (k == 0) faces.medium else faces.regular)
            }.coerceAtLeast(L)
            t.rows.mapIndexed { r, row ->
                piece {
                    var y = 0f
                    if (r == 0) y += (0 until cols).maxOf { k ->
                        val head = t.header.getOrElse(k) { "" }
                        if (numeric[k]) { right(head, c(starts[k]) + cellW(k), 0f, T.label); L } else label(head, c(starts[k]), 0f, cellW(k))
                    }
                    y + row(row, y)
                }
            }
        }
        return Item(pieces, block = t, id = t.id)
    }

    /** How many grid columns each of a table's columns takes, by what it holds; null when they cannot all fit. */
    private fun spans(natural: List<Float>): List<Int>? {
        val n = natural.size
        if (n > grid.columns) return null
        val need = natural.map { nw -> (1..grid.columns).first { k -> w(1, k) >= nw || k == grid.columns } }
        if (need.sum() <= grid.columns) {
            // Room over: the first column, the words', takes it.
            val extra = grid.columns - need.sum()
            return need.mapIndexed { i, s -> if (i == 0) s + extra else s }
        }
        // Too wide as they are: each gets its share, at least one; a column that cannot hold its longest word stacks the table.
        val share = need.map { maxOf(1, it * grid.columns / need.sum()) }.toMutableList()
        while (share.sum() > grid.columns) { val i = share.indexOf(share.max()); share[i]-- }
        while (share.sum() < grid.columns) share[0]++
        return if (share.withIndex().all { (i, s) -> w(1, s) >= natural[i] * 0.55f }) share else null
    }

    /** A role card (museum label): its art two columns at column 1, its name in Medium at column 3 with its copies, its note. */
    private fun roleCard(rc: ReaderGuide.RoleCard, b: Block, first: Boolean): Item = Item(listOf(piece {
        square(rc.card, c(1), 0f, w(1, 2))
        val copies = if (rc.copies > 0) "×${rc.copies}" else ""
        val cw = if (copies.isEmpty()) 0f else faces.regular.width(copies, T.body.size) + grid.gutter
        var y = set(rc.card, c(3), 0f, width - c(3) - cw, T.body, faces.medium)
        if (copies.isNotEmpty()) right(copies, width, 0f, T.body)
        y += set(prose(rc.note), c(3), y, width - c(3), T.body)
        maxOf(y, w(1, 2))
    }), block = b, id = if (first) b.id else "")

    /** A callout: its kind as a label over its words; its card's art two columns at column 1 when it has one. */
    private fun callout(b: Block.Callout): Item = Item(listOf(piece {
        val kindWord = when (b.kind.lowercase()) {
            "misplay" -> "Common misplay"
            "ruling" -> "Ruling"
            "choke" -> "Choke point"
            "note" -> "Note"
            "warn" -> "Not ready"
            else -> "Tip"
        }
        val x = if (b.card.isNotBlank()) c(3) else c(2)
        if (b.card.isNotBlank()) square(b.card, c(1), 0f, w(1, 2))
        var y = label(kindWord, x, 0f, width - x)
        if (b.card.isNotBlank()) y += set(b.card, x, y, width - x, T.body, faces.medium)
        y += set(prose(b.text), x, y, width - x, T.body)
        maxOf(y, if (b.card.isNotBlank()) w(1, 2) else 0f)
    }), block = b, id = b.id)

    /**
     * The deck as the app's screenshot shows it (§9, kai, 4 Dec: "as it should be in screenshots in app", on "our grid system
     * layout"): each role a label at column 1 with its total right in the last column, then every copy as a printed card,
     * side by side across every column, copies of a card together in the role's order; then the Extra Deck and the Side
     * Deck when the deck is known. A piece a row of cards, so a page breaks between rows.
     */
    private fun cells(b: Block.Cells): List<Item> {
        val lists = book.roles.map { role ->
            role.name to role.cards.flatMap { rc -> List(copies(rc.card).takeIf { it > 0 } ?: maxOf(1, rc.copies)) { rc.card } }
        } + listOfNotNull(
            extra?.takeIf { it.isNotEmpty() }?.let { "Extra Deck" to together(it) },
            side?.takeIf { it.isNotEmpty() }?.let { "Side Deck" to together(it) },
        )
        return lists.filter { it.second.isNotEmpty() }.mapIndexed { i, (name, cards) ->
            Item(deckRows(name, cards), Gap.LINE, b, if (i == 0) b.id else "")
        }
    }

    /** [cards] with every copy of a card beside its first, in the order the cards first appear. */
    private fun together(cards: List<String>): List<String> {
        val n = LinkedHashMap<String, Int>()
        cards.forEach { n[it] = (n[it] ?: 0) + 1 }
        return n.flatMap { (card, k) -> List(k) { card } }
    }

    /** A list of cards as rows of printed cards a column wide, [name] over them at column 1 with their count right. */
    fun deckRows(name: String, cards: List<String>): List<Piece> =
        cards.chunked(grid.columns).mapIndexed { r, row ->
            piece {
                var y = 0f
                if (r == 0) {
                    val total = cards.size.toString()
                    y += label(name, c(1), 0f, width - faces.medium.width(total, T.label.size) - grid.gutter)
                    right(total, width, 0f, T.label)
                }
                row.forEachIndexed { j, card -> printed(card, c(1 + j), y, grid.column) }
                y + grid.column * CARD
            }
        }

    /**
     * A count of copies down a list (§9, the contents' form): a label at column 2 naming the list with its [total] right in
     * column 6, then one card a line — its copies in column 1 in Medium, its thumbnail and name at column 2.
     */
    fun counted(name: String, total: Int?, cards: List<Pair<String, Int>>, sign: String = ""): Piece = piece {
        var y = 0f
        if (name.isNotBlank()) {
            y += label(name, c(2), 0f, w(2, 5))
            if (total != null) right("$sign$total", width, 0f, T.label)
        }
        cards.forEach { (card, n) ->
            set("$sign$n", c(1), y, w(1, 1), T.body, faces.medium)
            y += set("[[$card]]", c(2), y, w(2), T.body)
        }
        y
    }

    /**
     * How the cards find each other: each card its art a column wide with its short name under it, rows down the page, an
     * arrow from a card to each card it finds — the graph's edges are its content (§5). What each arrow does is said in
     * words under the graph, a sentence an arrow ("Arianna adds Big Welcome Labrynth."), so the graph needs no labels.
     */
    private fun engine(b: Block.Engine): List<Item> {
        val layout = EngineLayout.of(b.edges)
        val rows = layout.rows.flatMap { it.chunked(grid.columns) }
        val side = grid.column
        val cardLines = grid.linesOf(side)
        // Each name in the room under its card and the gutter after it — the last column's stops at the page's edge.
        val names = HashMap<String, List<String>>()
        rows.forEach { row ->
            val offset = (grid.columns - row.size) / 2
            row.forEachIndexed { i, name -> names[name] = nameLines(pen.short(name), if (offset + i + 1 == grid.columns) side else side + grid.gutter) }
        }
        // A row: the card, every line of its names under it (16 apart), then a line the arrows cross.
        fun rowLines(row: List<String>): Int = cardLines + grid.linesOf(pen.heightOf(row.maxOf { names.getValue(it).size }, T.label)) + 1
        // Rows a piece: as many as a page holds under a "continued" label, so a graph is never clipped (the slides' 23 lines).
        val room = grid.lines - 2
        val pieces = mutableListOf<List<List<String>>>()
        var cur = mutableListOf<List<String>>()
        var used = 0
        rows.forEach { row ->
            val h = rowLines(row)
            if (cur.isNotEmpty() && used + h - 1 > room) {
                pieces += cur
                cur = mutableListOf()
                used = 0
            }
            cur += row
            used += h
        }
        if (cur.isNotEmpty()) pieces += cur
        val graphs = pieces.map { part ->
            piece {
                val at = HashMap<String, Pair<Float, Float>>()
                var top = 0f
                part.forEach { row ->
                    val offset = (grid.columns - row.size) / 2
                    row.forEachIndexed { i, name -> at[name] = c(1 + offset + i) to top }
                    top += rowLines(row) * L
                }
                ink.group("edges") {
                    b.edges.forEach { e ->
                        val (fx, fy) = at[e.from] ?: return@forEach
                        val (tx, ty) = at[e.to] ?: return@forEach
                        if (ty <= fy) return@forEach
                        val x1 = fx + side / 2
                        val n = names.getValue(e.from).size
                        val y1 = fy + cardLines * L + T.label.size + (n - 1) * T.label.wrapLead + 8f
                        val x2 = tx + side / 2
                        val y2 = ty - 2f
                        val bend = (y2 - y1) / 2
                        ink.stroke(ink.shape { moveTo(x1, y1); curveTo(x1, y1 + bend, x2, y2 - bend, x2, y2) }, Pen.INK, 1f)
                        // The arrow's head: a small closed triangle on the card it finds.
                        ink.fill(ink.shape { moveTo(x2, y2); lineTo(x2 - 3f, y2 - 6f); lineTo(x2 + 3f, y2 - 6f); close() }, Pen.INK)
                    }
                }
                at.forEach { (name, pos) ->
                    square(name, pos.first, pos.second, side)
                    names.getValue(name).forEachIndexed { k, t ->
                        ink.text(faces.medium, T.label.size, pos.first, baseline(pos.second + cardLines * L + k * T.label.wrapLead, T.label), t, Pen.INK)
                    }
                }
                top - L
            }
        }
        val said = b.edges.filter { it.verb.isNotBlank() }.joinToString(" ") { e -> "[[${e.from}]] ${e.verb} [[${e.to}]]." }
        if (said.isBlank()) return listOf(Item(graphs, block = b, id = b.id))
        val lines = pen.layout(said, w(2), T.body)
        val words = lines.chunked(CHUNK).map { chunk -> piece { chunk.forEachIndexed { i, l -> line(l, c(2), i * L, T.body) }; chunk.size * L } }
        return listOf(Item(graphs, block = b, id = b.id), Item(words))
    }

    /**
     * A card's name under its picture in [room] (§2: never shrink, never clip): broken between words, and a word wider than
     * the room broken with a hyphen — every line kept, the row as tall as its names.
     */
    private fun nameLines(name: String, room: Float): List<String> {
        val f = faces.medium
        val size = T.label.size
        val fits: (String) -> Boolean = { f.width(it, size) <= room }
        val lines = mutableListOf<String>()
        var line = ""
        name.split(' ').filter { it.isNotEmpty() }.forEach { word ->
            val trial = if (line.isEmpty()) word else "$line $word"
            if (fits(trial)) { line = trial; return@forEach }
            if (line.isNotEmpty()) lines += line
            var rest = word
            while (!fits(rest)) {
                val cut = hyphenAt(rest, fits) ?: break
                lines += rest.substring(0, cut) + "-"
                rest = rest.substring(cut)
            }
            line = rest
        }
        if (line.isNotEmpty()) lines += line
        return lines
    }

    companion object {
        /** Words a running head never ends on: a cut there leaves a phrase hanging. */
        private val DANGLING = setOf(
            "a", "an", "the", "and", "or", "but", "nor", "of", "from", "to", "in", "on", "at", "by", "for", "with", "into", "onto",
            "as", "if", "than", "that", "which", "who", "where", "when", "while", "its", "their", "your", "is", "are", "be", "it",
        )

        /**
         * [name] as a running head that [fits] one line and still reads whole: all of it if it fits; else the part before its
         * first comma, colon or dash when that fits ("Simultaneous Equation Cannons, from zero" → "Simultaneous Equation
         * Cannons"); else as many whole words as fit, less any word a phrase cannot end on and any trailing punctuation.
         */
        fun whole(name: String, fits: (String) -> Boolean): String {
            val text = name.trim()
            if (fits(text)) return text
            val clause = Regex("""^(.+?)\s*(,|:|;| — | – | - |\()""").find(text)?.groupValues?.get(1)?.trim()
            if (!clause.isNullOrBlank() && fits(clause)) return trimmed(clause)
            val words = text.split(Regex("""\s+"""))
            var n = words.size
            while (n > 1 && !fits(words.take(n).joinToString(" "))) n--
            return trimmed(words.take(n).joinToString(" "))
        }

        private fun trimmed(phrase: String): String {
            val words = phrase.trimEnd(',', ';', ':', '—', '–', '-', ' ').split(' ').toMutableList()
            while (words.size > 1 && words.last().lowercase().trim(',', ';', ':', '.') in DANGLING) words.removeAt(words.lastIndex)
            return words.joinToString(" ").trimEnd(',', ';', ':', '—', '–', '-', ' ')
        }

        /** Lines of words a piece holds at most: a page may break between pieces. */
        const val CHUNK = 6

        /** The glossary's id: where the contents and a link land. */
        const val GLOSSARY = "glossary"

        /** The copies of one card a deck may run. */
        const val MAX_COPIES = 3

        /** Small World's ways to one card, shown at most. */
        const val SMALL_WORLD_ROUTES = 8

        /** A lookup's rows a piece: a page breaks between rows, four at a time. */
        const val LOOKUP_ROWS = 4

        /**
         * Where to break [word] so its first part and a hyphen fit: the longest cut leaving three letters each side between a
         * vowel and a consonant or between two consonants ("Chandra-glier", "Destruc-tive", "Simulta-neous"), else the longest
         * leaving three, else any that fits; null when not even one letter does.
         */
        fun hyphenAt(word: String, fits: (String) -> Boolean): Int? {
            val cuts = (word.length - 1 downTo 1).filter { fits(word.substring(0, it) + "-") }
            fun vowel(c: Char) = c.lowercaseChar() in "aeiouy"
            val roomy = cuts.filter { it >= 3 && word.length - it >= 3 }
            return roomy.firstOrNull { k -> word[k - 1].isLetter() && word[k].isLetter() && !vowel(word[k]) }
                ?: roomy.firstOrNull() ?: cuts.firstOrNull { it >= 2 && word.length - it >= 2 } ?: cuts.firstOrNull()
        }

        /** The zones a board fills from the centre outward (§8, `05-board`): centre, left, right, then the outer two. */
        val ORDER = listOf(2, 1, 3, 0, 4)

        /** A table cell that is a number: right-aligned. */
        val NUMBER = Regex("""[+−\-]?[\d.,]+\s?%?(\s?[→–-]\s?[\d.,]+\s?%?)?""")

        /** A title run on to the next page: "Arianna, one card, continued" — its own full stop dropped. */
        fun continued(title: String): String = Pen.clean(title).trimEnd().trimEnd('.', ':', ';', '!', '?').trimEnd() + ", continued"

        /** Two titles the same, case, spaces and punctuation aside. */
        fun same(a: String, b: String): Boolean {
            fun k(t: String) = t.lowercase().filter { it.isLetterOrDigit() }
            return k(a) == k(b)
        }

        /** A flow of [book] for [grid]: its facts from [deck] (the main deck by name) or its roles. */
        fun of(
            faces: Faces, book: GuideBook, deck: List<String>? = null, kind: CardKind? = null, marks: BookMarks = BookMarks.NONE,
            grid: BookGrid = BookGrid.PHONE, aside: Boolean = false, extra: List<String>? = null, side: List<String>? = null,
        ): BookFlow {
            val facts = GuideFacts.of(book.roles, deck)
            val counts: (String) -> Int = if (deck != null) {
                val byName = deck.groupingBy { it.lowercase() }.eachCount()
                ({ byName[it.lowercase()] ?: 0 })
            } else {
                val byName = book.roles.flatMap { it.cards }.associate { it.card.lowercase() to it.copies.coerceAtLeast(1) }
                ({ byName[it.lowercase()] ?: 0 })
            }
            val guessed = guessKind(book)
            return BookFlow(faces, book, facts, { name -> kind?.invoke(name) ?: guessed(name) }, counts, marks, grid, aside, extra, side, deck)
        }
    }
}

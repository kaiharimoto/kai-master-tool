package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import com.kaiharimoto.mastertool.core.pdf.PdfDocument
import com.kaiharimoto.mastertool.core.pdf.PdfFont
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.PdfPage
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.ydk.Zlib

/**
 * A book as a PDF for a phone (frame A, `docs/guide/FORMAT.md` §2, §8): 400 × 866 pages on [BookGrid.PHONE] — six columns
 * of 52, 29 lines of 24 from y 72 — so a page shared is the page kai reads on his phone, 1 pt to 1 px.
 *
 * The front page sets the deck's art, its name and big idea, the cover's figure on line 11 and the contents ending on line
 * 28, each chapter a link. A chapter opens a page of its own (its number, title, summary and the field); its sections run on
 * after it from a new page, each on the next field. The pages are cut from [BookFlow]'s items: an item stays on one page
 * when it fits one; a section whose head and first item do not fit starts the next page, and one that runs on says so on
 * line 1. Laid out twice: once to learn where each chapter lands, once to write the contents with those pages.
 */
object BookPdf {
    val GRID = BookGrid.PHONE
    val W = GRID.width
    val H = GRID.height
    val MARGIN = GRID.margin
    val CW = GRID.content
    private const val L = BookGrid.LINE

    fun render(
        book: GuideBook,
        type: BookType,
        art: (String) -> PdfImage?,
        zlib: Zlib?,
        updated: String = "",
        deck: List<String>? = null,
        kind: CardKind? = null,
        hero: (String) -> PdfImage? = art,
        notes: BookNotes = BookNotes(),
        /** Who the names in the words are; by default a card is a name with a picture, and terms are the glossary's. */
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        /** kai's card back (`card_back.png`), what a set card fades into; without it, a dark card. */
        back: PdfImage? = null,
        /** Which chapters a shared PDF carries: kept ones only — never a planned one, a draft or a progress view. */
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
        /** The Extra and Side Decks by name, every copy, when known: the deck list shows them (never stored in the book). */
        extra: List<String>? = null,
        side: List<String>? = null,
    ): ByteArray {
        val shown = GuideBook.forExport(book, kept)
        val flow = BookFlow.of(Faces.of(type), shown, deck, kind, marks, GRID, extra = extra, side = side)
        val first = Paper(type, art, hero, null, shown.title, back)
        Layout(first, shown, flow, updated, null, notes).run()
        val second = Paper(type, art, hero, zlib, shown.title, back)
        Layout(second, shown, flow, updated, first.landed, notes).run()
        return second.finish()
    }

    /** A book set in an older pair of fonts (tests): [BookType.of]. */
    fun render(
        book: GuideBook, fonts: GuideFonts, art: (String) -> PdfImage?, zlib: Zlib?, updated: String = "", deck: List<String>? = null,
        kind: CardKind? = null, hero: (String) -> PdfImage? = art, notes: BookNotes = BookNotes(),
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }), back: PdfImage? = null,
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
    ): ByteArray = render(book, BookType.of(fonts), art, zlib, updated, deck, kind, hero, notes, marks, back, kept)

    /** Where each section landed, laid out as [render] lays it: its id to the page of its head and of its first item. */
    internal fun sections(book: GuideBook, type: BookType, art: (String) -> PdfImage?): Map<String, Pair<Int, Int>> {
        val shown = book.copy(chapters = book.chapters.filter { it.written })
        val paper = Paper(type, art, art, null, shown.title)
        Layout(paper, shown, BookFlow.of(Faces.of(type), shown, grid = GRID), "", null, BookNotes()).run()
        return shown.chapters.flatMap { it.sections }.mapNotNull { s ->
            val head = paper.landed[s.id]?.first ?: return@mapNotNull null
            s.id to (head to (paper.firstAt[s.id] ?: head))
        }.toMap()
    }

    /** Every page as drawn, for the tests: what each page recorded, its pieces placed where the PDF places them. */
    internal fun recorded(
        book: GuideBook, type: BookType, notes: BookNotes = BookNotes(), marks: BookMarks = BookMarks.NONE, extra: List<String>? = null,
        deck: List<String>? = null,
    ): List<Drawing> {
        val shown = GuideBook.forExport(book, GuideBook::kept)
        val flow = BookFlow.of(Faces.of(type), shown, deck, null, marks, GRID, extra = extra)
        val paper = Paper(type, { null }, { null }, null, shown.title, recording = true)
        Layout(paper, shown, flow, "1 October 2026", null, notes).run()
        return paper.recordings()
    }

    /** The card the cover sets large: the book's deck cover is not known here, so the engine's first hub, a lesson's card, a role's. */
    fun hero(book: GuideBook): String? =
        book.chapters.asSequence().flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Engine>().firstOrNull()
            ?.let { e -> EngineLayout.of(e.edges).let { l -> l.rows.flatten().firstOrNull { it in l.hubs } } }
            ?: book.chapters.asSequence().flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Lesson>().firstOrNull()?.card?.takeIf { it.isNotBlank() }
            ?: book.roles.firstOrNull()?.cards?.firstOrNull()?.card

    /** The PDF being written, page by page, and where each chapter and section began. */
    private class Paper(
        type: BookType, art: (String) -> PdfImage?, hero: (String) -> PdfImage?, zlib: Zlib?, title: String,
        private val back: PdfImage? = null, val recording: Boolean = false,
    ) {
        val pdf = PdfDocument(zlib, title = "$title · a guide", author = "Neue Master Tool")

        /** The book's one family, each file embedded once; the fallback embedded only when a page needs it (§10). */
        val fontsBy: Map<Weight, PdfFont> = pdf.font(type.regular).let { regular ->
            val medium = pdf.font(type.medium)
            mapOf(Weight.REGULAR to regular, Weight.MEDIUM to medium, Weight.BOLD to medium, Weight.MONO to regular)
        }
        private val fallbacks = HashMap<TrueTypeKey, PdfFont>()
        private val fallbackOf: (Weight) -> PdfFont? = { w ->
            val metrics = if (w == Weight.REGULAR || w == Weight.MONO) type.fallbackRegular else type.fallbackMedium
            metrics?.let { m -> fallbacks.getOrPut(TrueTypeKey(m)) { pdf.font(m) } }
        }
        private val artFn = art
        private val heroFn = hero

        /** A page: its PDF page, its recording (tests), and its head: the chapter's number and name, or none. */
        class Sheet(val page: PdfPage, val rec: RecordingInk, val number: Int?, val name: String, val folio: Boolean, val cover: Boolean)

        val sheets = mutableListOf<Sheet>()
        val sheet: Sheet get() = sheets.last()

        /** The first free line on the page, from 1. */
        var line = 1

        /** Chapter and section ids to the page (1-based) and the top they begin at. */
        val landed = LinkedHashMap<String, Pair<Int, Float>>()

        /** A section's id to the page its first item began on. */
        val firstAt = LinkedHashMap<String, Int>()
        val links = mutableListOf<Triple<PdfPage, FloatArray, String>>()

        fun ink(page: PdfPage): Ink = PdfInk(page, fontsBy, artFn, heroFn, cardBack = back, fallback = fallbackOf)

        fun page(number: Int?, name: String, folio: Boolean = true, cover: Boolean = false) {
            sheets += Sheet(pdf.page(W, H), RecordingInk(), number, name, folio, cover)
            line = 1
        }

        /** Lines left on the page from [from]. */
        fun left(from: Int = line): Int = GRID.lines - from + 1

        /** [p] with its top on line [at]: painted on the page (and recorded for the tests). */
        fun place(p: BookFlow.Piece, at: Int, faces: Faces) {
            val top = GRID.lineY(at)
            p.drawing.paint(ink(sheet.page), faces.byWeight, MARGIN, top)
            if (recording) p.drawing.paint(sheet.rec, faces.byWeight, MARGIN, top)
            // The links a piece asks for: a contents line goes to its chapter.
            p.drawing.tags().filter { it.tag.startsWith("chapter:") }.forEach { t ->
                links += Triple(sheet.page, floatArrayOf(MARGIN + t.x, top + t.top, t.w, t.h), t.tag.removePrefix("chapter:"))
            }
            // A reference in the words ("Figure 4.2", a note's number) goes to the page its block landed on (TEXTBOOK.md §3.9).
            p.drawing.tags().filter { it.tag.startsWith("link:") }.forEach { t ->
                links += Triple(sheet.page, floatArrayOf(MARGIN + t.x, top + t.top, t.w, t.h), t.tag.removePrefix("link:"))
            }
        }

        fun land(id: String, at: Int = line) {
            landed[id] = sheets.size to GRID.lineY(at)
        }

        fun finish(): ByteArray {
            links.forEach { (from, r, id) -> landed[id]?.let { (pageNo, top) -> from.link(r[0], r[1], r[2], r[3], sheets[pageNo - 1].page, top) } }
            return pdf.write()
        }

        fun recordings(): List<Drawing> = sheets.map { it.rec.drawing(W, H) }
    }

    /** A font's identity, by reference: the same file embedded once. */
    private class TrueTypeKey(val font: Any) {
        override fun equals(other: Any?) = other is TrueTypeKey && other.font === font
        override fun hashCode() = font.hashCode()
    }

    private class Layout(
        val paper: Paper, val book: GuideBook, val flow: BookFlow, val updated: String,
        val pages: Map<String, Pair<Int, Float>>?, val notes: BookNotes,
    ) {
        val faces get() = flow.faces

        fun pageOf(id: String): String = pages?.get(id)?.first?.toString() ?: "0"

        fun run() {
            cover()
            book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
            glossary()
            sources()
            heads()
            bookmarks()
        }

        /** The running heads, now the pages are counted: the cover's subtitle, a chapter's opener its folio alone. */
        private fun heads() {
            paper.sheets.forEachIndexed { i, s ->
                val piece = if (s.cover) flow.coverHead() else flow.runningHead(s.number, s.name, (i + 1).toString())
                val ink = paper.ink(s.page)
                piece.drawing.paint(ink, faces.byWeight, MARGIN, GRID.headLine)
                if (paper.recording) piece.drawing.paint(s.rec, faces.byWeight, MARGIN, GRID.headLine)
            }
        }

        private fun bookmarks() {
            if (pages == null) return
            paper.pdf.bookmarks += book.chapters.mapNotNull { c ->
                val (p, top) = paper.landed[c.id] ?: return@mapNotNull null
                PdfDocument.Bookmark(
                    c.title, paper.sheets[p - 1].page, top,
                    c.sections.mapNotNull { s -> paper.landed[s.id]?.let { (sp, st) -> PdfDocument.Bookmark(s.title, paper.sheets[sp - 1].page, st) } },
                )
            }
        }

        /** The front page (`01-cover`): the art, name and big idea on line 1, the figure on line 11, the contents ending on 28. */
        private fun cover() {
            paper.page(null, "", folio = false, cover = true)
            val top = flow.coverTop(hero(book))
            paper.place(top, 1, faces)
            var free = 1 + top.lines
            flow.coverFigure()?.let { f ->
                val at = maxOf(11, GRID.nextField(free + 1))
                paper.place(f, at, faces)
                free = at + f.lines
            }
            val chapters = book.chapters
            if (chapters.isEmpty()) return
            val back = flow.back(::pageOf)
            val fits = GRID.lines - free
            // Measured, since a long title wraps: the whole contents at the cover's foot when it fits.
            val whole = flow.contents(chapters, back) { pageOf(it.id) }
            if (whole.lines <= fits) {
                paper.place(whole, GRID.lines - whole.lines, faces)
            } else {
                // More than fit: a page of their own after the cover, as many pages as they take; the back matter on the last.
                val (parts, backFits) = flow.contentsParts(chapters, back, GRID.lines)
                parts.forEachIndexed { k, part ->
                    paper.page(null, "Contents")
                    paper.place(flow.contents(part, if (k == parts.lastIndex && backFits) back else emptyList()) { pageOf(it.id) }, 1, faces)
                }
            }
        }

        /** A chapter: its opener on a page of its own, then its sections from a new page, each on the next field. */
        private fun chapter(ci: Int, c: GuideBook.Chapter) {
            val ch = flow.chapter(ci, c)
            paper.page(null, "")
            paper.land(c.id)
            ch.opener.forEach { put(it, null) }
            if (ch.sections.isEmpty()) return
            paper.page(ci + 1, c.title)
            ch.sections.forEach { s -> section(ci, s) }
        }

        /** A section: on the next field; its head and first item together, else the next page; run on with its title as a label. */
        private fun section(ci: Int, s: BookFlow.Section) {
            val items = s.items.flatMap { marked(it) }
            if (items.isEmpty()) return
            val head = items.first()
            val with = items.getOrNull(1)
            // The first item goes whole to the next page when it does not fit here but fits a page ([put]): then the head
            // must go with all of it, or it stands alone at the foot of a page (2026-12, the textbook's long figures).
            val opening = with?.let { if (it.lines <= GRID.lines - 2) it.lines else it.pieces.first().lines } ?: 0
            val need = head.lines + (with?.let { gapLines(it.gap, 1 + head.lines) + opening } ?: 0)
            val at = target(head.gap)
            if (at + need - 1 > GRID.lines && paper.line > 1) newPage(ci, null)
            paper.land(s.id, target(head.gap))
            var first = true
            items.forEach { item ->
                put(item, s.title, ci)
                if (first) {
                    paper.firstAt[s.id] = paper.sheets.size
                    first = false
                }
            }
        }

        /** An item and the person's marks on its block: "Highlighted" above it, "Your note" and their words under it. */
        private fun marked(item: BookFlow.Item): List<BookFlow.Item> {
            val mark = item.id.takeIf { it.isNotBlank() && item.block?.id == it }?.let { notes.of(it) } ?: return listOf(item)
            val out = mutableListOf<BookFlow.Item>()
            if (mark.highlight) {
                out += BookFlow.Item(listOf(flow.labelPiece("Highlighted")), item.gap)
                out += BookFlow.Item(item.pieces, BookFlow.Gap.NONE, item.block, item.id)
            } else out += item
            mark.note?.takeIf { it.isNotBlank() }?.let { n ->
                out += BookFlow.Item(listOf(flow.labelPiece("Your note"), flow.wordsPiece(n, body = true)), BookFlow.Gap.LINE)
            }
            return out
        }

        /** The line an item with [gap] would start on, on this page. */
        private fun target(gap: BookFlow.Gap): Int {
            val f = paper.line
            if (f == 1) return 1
            return when (gap) {
                BookFlow.Gap.NONE -> f
                BookFlow.Gap.LINE -> f + 1
                BookFlow.Gap.TWO -> f + 2
                BookFlow.Gap.FIELD -> GRID.nextField(f + 1)
                BookFlow.Gap.KICKER -> GRID.nextField(f + 2) - 1
            }
        }

        /** How many lines [gap] puts before an item whose page's first free line is [f]. */
        private fun gapLines(gap: BookFlow.Gap, f: Int): Int = when (gap) {
            BookFlow.Gap.NONE -> 0
            BookFlow.Gap.LINE -> 1
            BookFlow.Gap.TWO -> 2
            BookFlow.Gap.FIELD -> GRID.nextField(f + 1) - f
            BookFlow.Gap.KICKER -> GRID.nextField(f + 2) - 1 - f
        }

        /**
         * An item where it fits: whole on this page, else whole on the next; one longer than a page breaks between its
         * pieces. A section that runs on says so on line 1 ([title]), its item from line 3.
         */
        private fun put(item: BookFlow.Item, title: String?, ci: Int = -1) {
            if (item.pieces.isEmpty()) return
            var at = target(item.gap)
            if (at + item.lines - 1 > GRID.lines && paper.line > 1 && item.lines <= GRID.lines - 2) {
                newPage(ci, title)
                at = paper.line
            }
            item.pieces.forEachIndexed { k, p ->
                if (k > 0) at = paper.line
                if (at + p.lines - 1 > GRID.lines && at > 3) {
                    newPage(ci, title)
                    at = paper.line
                }
                // Where a block begins, for a reference that goes to it; a chapter's or section's own landing stays.
                if (k == 0 && item.id.isNotBlank() && item.id !in paper.landed) paper.land(item.id, at)
                paper.place(p, at, faces)
                paper.line = at + p.lines
            }
        }

        /** The next page of chapter [ci]; when a section runs on, its title as a label on line 1 and the words from line 3. */
        private fun newPage(ci: Int, title: String?) {
            val number = if (ci >= 0) ci + 1 else null
            paper.page(number, if (ci >= 0) book.chapters[ci].title else "")
            if (title != null) {
                paper.place(flow.labelPiece(BookFlow.continued(title), 2), 1, faces)
                paper.line = 3
            }
        }

        /** The glossary at the back (TEXTBOOK.md §3.9), from a page of its own; its running head names it. */
        private fun glossary() {
            val items = flow.glossary()
            if (items.isEmpty()) return
            paper.page(null, "Glossary")
            paper.land(BookFlow.GLOSSARY)
            items.forEach { put(it, "Glossary") }
        }

        /** The sources, on a page of their own: each at 16/24 from column 2, the day it was updated as a label. With none, that day stands alone under the last page's words (B167). */
        private fun sources() {
            if (book.sources.isEmpty() && updated.isBlank()) return
            if (book.sources.isEmpty()) {
                if (book.chapters.isEmpty()) paper.page(null, "")
                put(BookFlow.Item(listOf(flow.labelPiece("Updated $updated")), BookFlow.Gap.TWO), null)
                return
            }
            paper.page(null, "Sources")
            put(BookFlow.Item(listOf(flow.labelPiece("Sources")), BookFlow.Gap.NONE), null)
            book.sources.forEach { put(BookFlow.Item(listOf(flow.wordsPiece(it)), BookFlow.Gap.NONE), null) }
            if (updated.isNotBlank()) put(BookFlow.Item(listOf(flow.labelPiece("Updated $updated")), BookFlow.Gap.LINE), null)
        }
    }
}

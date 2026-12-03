package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK12
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK45
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK70
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import com.kaiharimoto.mastertool.core.pdf.PdfDocument
import com.kaiharimoto.mastertool.core.pdf.PdfFont
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.PdfPage
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.ydk.Zlib

/**
 * A book as a PDF for a phone (1.0.67; on the grid since 2026-12, `docs/guide/FORMAT.md`): the phone's scroll cut into
 * 400 × 866 pt pages — [BookGrid.PHONE], six columns, an 8-point unit, body 16/24 — so a page shared is the page kai
 * reads on his phone, 1 pt to 1 px.
 *
 * The cover is the one kai chose from the second exploration — the deck's hub as a picture, its name, the big idea — and
 * the **table of contents** under it, every chapter and section with its page, each a link. A chapter opens a page with
 * its sections listed; its sections run on after it, each with a numbered kicker and a head (or a lesson's maxim), then
 * its blocks: words, and the pictures [BookArt] lays out at the column's width, a line's board after each play two
 * across under it. Every left edge is a column's: heads, words and labels on column 1, a contents' titles on column 2.
 * The PDF's bookmarks are the contents again, so a phone's viewer lists them. Laid out twice: once to learn where each
 * section lands, once to write the contents with those pages.
 */
object BookPdf {
    val GRID = BookGrid.PHONE
    val W = GRID.width
    val H = GRID.height
    val MARGIN = GRID.margin
    val CW = GRID.content
    private val TOP = GRID.marginTop
    /** The last line a page's words may end on: the bottom margin, on the unit. */
    private val BOTTOM = GRID.snap(H - GRID.marginBottom) - GRID.unit

    /** A page's room for blocks, under the running head. */
    private val PAGE = BOTTOM - GRID.marginTop

    /**
     * The tallest one drawing may be on a page: its room less a section's kicker, a head of two lines and a gap — so a head
     * and the picture under it always fit one fresh page together (the review, 2026-12).
     */
    internal val MAX_DRAWING = PAGE - (GRID.type.micro.lead + 2 * GRID.type.head.lead + GRID.unit)
    private val U = GRID.unit
    private val T = GRID.type

    fun render(
        book: GuideBook,
        fonts: GuideFonts,
        art: (String) -> PdfImage?,
        zlib: Zlib?,
        updated: String = "",
        deck: List<String>? = null,
        kind: CardKind? = null,
        hero: (String) -> PdfImage? = art,
        notes: BookNotes = BookNotes(),
        /** Who the names in the words are; by default a card is a name with a picture, and terms are the glossary's. */
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        /** kai's card back (`card_back.png`), what a set card wears at half opacity; without it, a dark card. */
        back: PdfImage? = null,
        /** Which chapters a shared PDF carries (2026-12): kept ones only — never a planned one, a draft or a progress view. */
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
    ): ByteArray {
        val book = GuideBook.forExport(book, kept)
        val bookArt = BookArt.of(Faces.of(fonts), book, deck, kind, marks, maxHeight = MAX_DRAWING)
        // First to learn where each section lands, then for real.
        val first = Paper(fonts, art, hero, null, book.title, back).also { it.pen.marks = marks }
        Layout(first, book, bookArt, updated, null, notes).run()
        val second = Paper(fonts, art, hero, zlib, book.title, back).also { it.pen.marks = marks }
        Layout(second, book, bookArt, updated, first.landed, notes).run()
        return second.finish()
    }

    /**
     * Where each section landed, laid out as [render] lays it: its id to the page of its head and the page its first block
     * began on (2026-12). For the test that a head never ends a page.
     */
    internal fun sections(book: GuideBook, fonts: GuideFonts, art: (String) -> PdfImage?): Map<String, Pair<Int, Int>> {
        val shown = book.copy(chapters = book.chapters.filter { it.written })
        val paper = Paper(fonts, art, art, null, shown.title)
        Layout(paper, shown, BookArt.of(Faces.of(fonts), shown, maxHeight = MAX_DRAWING), "", null, BookNotes()).run()
        return shown.chapters.flatMap { it.sections }.mapNotNull { s ->
            val head = paper.landed[s.id]?.first ?: return@mapNotNull null
            s.id to (head to (paper.firstAt[s.id] ?: head))
        }.toMap()
    }

    /** The card the cover sets large: the engine's first hub, else the first lesson's card, else the first role's. */
    fun hero(book: GuideBook): String? =
        book.chapters.asSequence().flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Engine>().firstOrNull()
            ?.let { e -> EngineLayout.of(e.edges).let { l -> l.rows.flatten().firstOrNull { it in l.hubs } } }
            ?: book.chapters.asSequence().flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Lesson>().firstOrNull()?.card?.takeIf { it.isNotBlank() }
            ?: book.roles.firstOrNull()?.cards?.firstOrNull()?.card

    /** The PDF being written, page by page, and where each chapter and section began. */
    private class Paper(fonts: GuideFonts, art: (String) -> PdfImage?, hero: (String) -> PdfImage?, zlib: Zlib?, title: String, private val back: PdfImage? = null) {
        val pdf = PdfDocument(zlib, title = "$title · a guide", author = "Neue Master Tool")
        /** The book's one family, each file embedded once: figures and a missing medium are faces it already has. */
        val type = BookType.of(fonts)
        val fontsBy: Map<Weight, PdfFont> = pdf.font(type.regular).let { regular ->
            val bold = pdf.font(type.bold)
            val medium = if (type.medium === type.bold) bold else pdf.font(type.medium)
            mapOf(Weight.REGULAR to regular, Weight.MEDIUM to medium, Weight.BOLD to bold, Weight.MONO to regular)
        }
        val faces = Faces.of(fonts)
        private val artFn = art
        private val heroFn = hero
        val pen = Pen(faces, RecordingInk(), title, GRID)

        class Screen(val page: PdfPage, val head: String, val running: Boolean)

        val screens = mutableListOf<Screen>()
        lateinit var page: PdfPage
        var y = 0f
        var head = ""

        /** Chapter and section ids to the page (1-based) and the place they begin. */
        val landed = LinkedHashMap<String, Pair<Int, Float>>()

        /** A section's id to the page its first block began on: a head never ends a page, so it is the head's page. */
        val firstAt = LinkedHashMap<String, Int>()
        val links = mutableListOf<Triple<PdfPage, FloatArray, String>>()

        fun screen(head: String = this.head, running: Boolean = true) {
            this.head = head
            page = pdf.page(W, H)
            pen.ink = PdfInk(page, fontsBy, artFn, heroFn, cardBack = back)
            screens += Screen(page, head, running)
            y = if (running) TOP else 0f
        }

        /** Room for [h] more on this page, else the next; true when a page was turned. */
        fun room(h: Float): Boolean {
            if (y + h <= BOTTOM) return false
            screen()
            return true
        }

        /** Down to the grid's next line. */
        fun snap() {
            y = GRID.snap(y)
        }

        fun land(id: String) {
            landed[id] = screens.size to y
        }

        fun finish(): ByteArray {
            val n = screens.size
            val faces = faces
            screens.forEachIndexed { i, s ->
                val ink = PdfInk(s.page, fontsBy, artFn, heroFn, cardBack = back)
                val p = Pen(faces, ink, "", GRID)
                // The running head: the chapter on the left, the folio on the right, a hairline under them.
                if (s.running) {
                    p.microLine(s.head, MARGIN, 2 * U, INK45)
                    p.right(faces.mono, T.micro.size, W - MARGIN, GRID.baseline(2 * U, T.micro), "${two(i + 1)} / ${two(n)}", INK45)
                    ink.line(MARGIN, 5 * U, W - MARGIN, 5 * U, INK12, 0.5f)
                }
                p.microLine("Made with Neue Master Tool", MARGIN, H - 4 * U, INK45)
            }
            // Links and bookmarks now every page exists.
            links.forEach { (from, r, id) -> landed[id]?.let { (pageNo, top) -> from.link(r[0], r[1], r[2], r[3], screens[pageNo - 1].page, top) } }
            return pdf.write()
        }
    }

    private class Layout(val paper: Paper, val book: GuideBook, val art: BookArt, val updated: String, val pages: Map<String, Pair<Int, Float>>?, val notes: BookNotes) {
        val pen get() = paper.pen
        val faces get() = paper.faces

        /** Column 2: where a contents' titles begin, after their numbers. */
        val col2 = GRID.x(2)

        /** From column 2 to the end of column 5: the folio has column 6. */
        val titleW = GRID.span(4)

        fun pageOf(id: String): String = pages?.get(id)?.first?.let(::two) ?: "00"

        /** The section being laid out's title: a ledger under a head that names its matchup does not name it again. */
        var sectionTitle = ""

        /** [b]'s drawings at the column's width, under the section's head. */
        fun pics(b: Block): List<Drawing> = art.drawings(b, CW, sectionTitle)

        fun run() {
            cover()
            book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
            sources()
            bookmarks()
        }

        private fun bookmarks() {
            if (pages == null) return
            paper.pdf.bookmarks += book.chapters.mapNotNull { c ->
                val (p, top) = paper.landed[c.id] ?: return@mapNotNull null
                PdfDocument.Bookmark(
                    c.title, paper.screens[p - 1].page, top,
                    c.sections.mapNotNull { s -> paper.landed[s.id]?.let { (sp, st) -> PdfDocument.Bookmark(s.title, paper.screens[sp - 1].page, st) } },
                )
            }
        }

        /** The cover: the hub's art, the name, the big idea, and the contents with their pages. */
        private fun cover() {
            paper.screen("Contents", running = false)
            val hub = hero(book)
            val heroH = if (hub != null) 41 * U else 0f
            if (hub != null) {
                pen.ink.artwork(hub, 0f, 0f, W, heroH)
                pen.ink.fillRect(0f, heroH, W, 4f, INK)
            }
            var y = heroH + 3 * U
            pen.microLine("A deck guide", MARGIN, y, INK45)
            y += T.micro.lead
            val display = if (pen.wrap(book.title, faces.bold, T.display.size, CW, -T.display.size * 0.025f).size <= 2) T.display else T.chapter
            y += pen.set(book.title, MARGIN, y, CW, display, faces.bold, tracking = -display.size * 0.025f) + U
            if (book.subtitle.isNotBlank()) y += pen.set(book.subtitle, MARGIN, y, CW, T.caption, faces.mono, INK45) + U
            if (book.bigIdea.isNotBlank()) y += pen.set(book.bigIdea, MARGIN, y, CW, T.head, faces.medium) + 2 * U
            paper.y = GRID.snap(y)
            contents()
        }

        /** The table of contents: chapters numbered, their sections under them, each with its page and a link. */
        private fun contents() {
            paper.page.line(MARGIN, paper.y, W - MARGIN, paper.y, INK, 1f)
            paper.y += U
            pen.microLine("Contents", MARGIN, paper.y, INK45)
            paper.y += T.micro.lead + U
            book.chapters.forEachIndexed { ci, c ->
                val titleH = pen.setHeight(c.title, titleW, T.head, faces.medium)
                paper.room(titleH)
                val top = paper.y
                pen.ink.text(faces.mono, T.caption.size, MARGIN, GRID.baseline(top, T.head), two(ci + 1), INK)
                pen.set(c.title, col2, top, titleW, T.head, faces.medium, if (c.written) INK else INK45)
                pen.right(faces.mono, T.caption.size, W - MARGIN, GRID.baseline(top, T.head), if (c.written) "p. ${pageOf(c.id)}" else "planned", INK45)
                paper.links += Triple(paper.page, floatArrayOf(MARGIN, top, CW, titleH), c.id)
                paper.y += titleH
                c.sections.forEach { s ->
                    val title = pen.marks.titled(s.title)
                    val h = pen.setHeight(title, titleW, T.caption)
                    paper.room(h)
                    val st = paper.y
                    pen.set(title, col2, st, titleW, T.caption, gray = INK70)
                    pen.right(faces.mono, T.caption.size, W - MARGIN, GRID.baseline(st, T.caption), pageOf(s.id), INK45)
                    paper.links += Triple(paper.page, floatArrayOf(MARGIN, st, CW, h), s.id)
                    paper.y += h
                }
                paper.y += U
            }
        }

        /** A chapter's opening: a page of its own, its number large, its title, what it holds, its sections; then they run on. */
        private fun chapter(ci: Int, c: GuideBook.Chapter) {
            paper.screen(c.title)
            paper.land(c.id)
            var y = paper.y + 2 * U
            pen.microLine("Chapter", MARGIN, y, INK45)
            y += T.micro.lead
            pen.ink.text(faces.mono, T.display.size, MARGIN - 2f, GRID.baseline(y, T.display), two(ci + 1), INK, tracking = -T.display.size * 0.035f)
            y += T.display.lead + U
            y += pen.set(c.title, MARGIN, y, CW, T.chapter, faces.bold, tracking = -T.chapter.size * 0.02f) + U
            if (c.summary.isNotBlank()) y += pen.set(c.summary, MARGIN, y, CW, T.head, faces.medium, INK70) + 2 * U
            paper.y = GRID.snap(y)
            if (!c.written) {
                pen.set("Not written yet. Ai writes it in its next writing session.", MARGIN, paper.y, CW, T.body, gray = INK45)
                return
            }
            paper.page.line(MARGIN, paper.y, W - MARGIN, paper.y, INK, 1f)
            paper.y += U
            c.sections.forEachIndexed { si, s ->
                val title = pen.marks.titled(s.title)
                val h = pen.setHeight(title, titleW, T.caption)
                paper.room(h)
                val st = paper.y
                pen.ink.text(faces.mono, T.caption.size, MARGIN, GRID.baseline(st, T.caption), "${two(ci + 1)}.${si + 1}", INK45)
                pen.set(title, col2, st, titleW, T.caption)
                pen.right(faces.mono, T.caption.size, W - MARGIN, GRID.baseline(st, T.caption), pageOf(s.id), INK45)
                paper.links += Triple(paper.page, floatArrayOf(MARGIN, st, CW, h), s.id)
                paper.y += h
            }
            paper.y += 2 * U
            c.sections.forEachIndexed { si, s -> section(ci, si, c, s) }
        }

        /** A section, run on after the last: its kicker, its head (or its lesson's maxim), then its blocks. */
        private fun section(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section) {
            sectionTitle = s.title
            val headed = s.blocks.firstOrNull() !is Block.Lesson
            // A head that names a matchup carries its deck's stack (FORMAT.md §3).
            val headText = pen.marks.titled(s.title)
            val headH = if (headed) pen.setHeight(headText, CW, T.head, faces.bold) + U else 0f
            // A head is never the last thing on a page: it keeps with what its first block needs before it draws — the
            // whole picture when it moves whole, its first drawing when it cannot, three lines of words.
            val first = s.blocks.firstOrNull { it !is Block.Unknown }
            val keep = first?.let { b -> need(b).let { if (T.micro.lead + headH + it > PAGE) firstPiece(b) else it } } ?: 0f
            // The rule over a section that runs on is part of what must fit with it.
            val ruleH = if (paper.y > TOP) 2 * U else 0f
            if (!paper.room(ruleH + T.micro.lead + headH + keep) && paper.y > TOP) {
                paper.page.line(MARGIN, paper.y, W - MARGIN, paper.y, INK, 1f)
                paper.y += 2 * U
            }
            paper.land(s.id)
            pen.ink.text(faces.mono, T.micro.size, MARGIN, GRID.baseline(paper.y, T.micro), "${two(ci + 1)}.${si + 1}", INK)
            pen.microLine("— ${c.title}", col2, paper.y, INK45)
            paper.y += T.micro.lead
            if (headed) paper.y += pen.set(headText, MARGIN, paper.y, CW, T.head, faces.bold, tracking = -0.2f) + U
            var pending: String? = s.id
            s.blocks.forEach { b ->
                // The person's marks (H.6): a highlighted block barred in the margin beside it, on the page it ends on;
                // their note boxed under it.
                val mark = notes.of(b.id)
                // Before it draws, the room it needs: what a section's head kept for its first block.
                if (b !is Block.Unknown) paper.room(if (b === first) keep else need(b))
                pending?.let { id -> if (b !is Block.Unknown) { paper.firstAt[id] = paper.screens.size; pending = null } }
                val startPage = paper.page
                val startY = paper.y
                block(b)
                if (mark?.highlight == true) {
                    val top = if (paper.page === startPage) startY else TOP
                    paper.page.fillRect(MARGIN - 10f, top, 3f, (paper.y - top - 2 * U).coerceAtLeast(U), INK)
                }
                mark?.note?.takeIf { it.isNotBlank() }?.let { note(it) }
            }
            paper.y += 2 * U
        }

        /** The person's note, boxed: "Your note", then their words. */
        private fun note(text: String) {
            val w = CW - 2 * U
            val h = pen.setHeight(text, w, T.body)
            paper.room(h + T.micro.lead + 2 * U)
            val top = paper.y
            pen.microLine("Your note", MARGIN + U, top + U, INK45)
            pen.set(text, MARGIN + U, top + U + T.micro.lead, w, T.body)
            paper.page.strokeRect(MARGIN, top, CW, h + T.micro.lead + 2 * U, INK, 1f)
            paper.y += h + T.micro.lead + 4 * U
        }

        private fun block(b: Block) {
            when (b) {
                is Block.Text -> text(b)
                is Block.Unknown -> Unit
                is Block.Line -> {
                    pics(b).forEach { place(it, 0f) }
                    if (b.frames && b.line.steps.isNotEmpty()) frames(b)
                    else if (b.line.endBoard.isNotEmpty() || b.line.endSet.isNotEmpty()) endBoard(b)
                    paper.y += U
                }
                else -> {
                    pics(b).forEach { place(it, U) }
                    paper.y += U
                }
            }
        }

        /**
         * The room [b] asks for before it draws (2026-12): a picture block that fits a page moves to the next one whole
         * rather than break; one longer than a page, its first drawing; words, three lines (they break between any two).
         */
        private fun need(b: Block): Float = when (b) {
            is Block.Unknown -> 0f
            is Block.Text -> minOf(height(b), 3 * T.body.lead + if (b.label.isNotBlank()) T.micro.lead else 0f)
            else -> height(b).let { if (it <= PAGE) it else firstPiece(b) }
        }

        /** What [b] draws first: its first drawing, or its first lines of words. */
        private fun firstPiece(b: Block): Float = when (b) {
            is Block.Text -> minOf(height(b), T.body.lead + if (b.label.isNotBlank()) T.micro.lead else 0f)
            is Block.Unknown -> 0f
            else -> pics(b).firstOrNull()?.height?.let { minOf(it, PAGE) } ?: 0f
        }

        /** The whole height [b] takes on a page, as [block] will lay it out. */
        private fun height(b: Block): Float = when (b) {
            is Block.Unknown -> 0f
            is Block.Text -> {
                val paras = b.text.split('\n').filter { it.isNotBlank() }
                (if (b.label.isNotBlank()) T.micro.lead else 0f) + paras.fold(0f) { h, p ->
                    val lines = if (pen.marked(p)) pen.markedLines(p, faces.regular, T.body, CW).size else pen.wrap(p, faces.regular, T.body.size, CW).size
                    h + lines * T.body.lead + U
                } + U
            }
            is Block.Line -> {
                var h = pics(b).fold(0f) { a, d -> a + GRID.snap(d.height) }
                if (b.frames && b.line.steps.isNotEmpty()) {
                    h += 3 * U + T.micro.lead + art.frames(b.line, GRID.span(3)).chunked(2).fold(0f) { a, pair -> a + GRID.snap(pair.maxOf { it.drawing.height }) + 2 * U }
                }
                h + U
            }
            else -> pics(b).fold(0f) { a, d -> a + GRID.snap(d.height) + U } + U
        }

        /** A drawing where the page has room for it, else at the top of the next; it takes whole units. */
        private fun place(d: Drawing, gap: Float) {
            paper.room(d.height)
            d.paint(pen.ink, faces.byWeight, MARGIN, paper.y)
            paper.y = GRID.snap(paper.y + d.height) + gap
        }

        /** Words, broken across pages where they must, at the body's 16/24; a label in micro caps over them. */
        private fun text(t: Block.Text) {
            if (t.text.isBlank()) return
            var first = true
            t.text.split('\n').filter { it.isNotBlank() }.forEach { para ->
                // A line at a time, so a page can break between any two; a named card, deck or term with its mark.
                val draws: List<(Float) -> Unit> = if (pen.marked(para)) {
                    pen.markedLines(para, faces.regular, T.body, CW).map { l -> { top: Float -> pen.line(l, MARGIN, top, T.body) } }
                } else {
                    pen.wrap(para, faces.regular, T.body.size, CW).map { l -> { top: Float -> pen.ink.text(faces.regular, T.body.size, MARGIN, GRID.baseline(top, T.body), l, INK) } }
                }
                draws.forEach { draw ->
                    val label = first && t.label.isNotBlank()
                    paper.room(T.body.lead + if (label) T.micro.lead else 0f)
                    if (label) {
                        pen.microLine(t.label, MARGIN, paper.y, INK)
                        paper.y += T.micro.lead
                    }
                    first = false
                    draw(paper.y)
                    paper.y += T.body.lead
                }
                paper.y += U
            }
            paper.y += U
        }

        /** A line's board after each play, two across on three columns each, what changed framed. */
        private fun frames(b: Block.Line) {
            val fw = GRID.span(3)
            val frames = art.frames(b.line, fw)
            paper.room(3 * U + (frames.firstOrNull()?.drawing?.height ?: 0f))
            paper.page.fillRect(MARGIN, paper.y, CW, 2f, INK)
            paper.y += U
            pen.microLine("The board after each play", MARGIN, paper.y, INK)
            paper.y += T.micro.lead + U
            frames.chunked(2).forEach { pair ->
                val h = pair.maxOf { it.drawing.height }
                paper.room(h)
                pair.forEachIndexed { k, f -> f.drawing.paint(pen.ink, faces.byWeight, GRID.x(1 + 3 * k), paper.y) }
                paper.y = GRID.snap(paper.y + h) + 2 * U
            }
        }

        private fun endBoard(b: Block.Line) {
            val d = art.drawings(Block.Board(b.line.endBoard, b.line.endSet, "Ends on: " + (b.line.endBoard + b.line.endSet.map { "$it (set)" }).joinToString(", ")), CW).first()
            paper.room(d.height + T.micro.lead)
            pen.microLine("Ends on", MARGIN, paper.y, INK)
            paper.y += T.micro.lead
            place(d, U)
        }

        private fun sources() {
            if (book.sources.isEmpty() && updated.isBlank()) return
            paper.screen("Sources")
            pen.microLine("Sources", MARGIN, paper.y, INK45)
            paper.y += T.micro.lead + U
            book.sources.forEach {
                paper.room(pen.setHeight(it, CW, T.caption))
                paper.y += pen.set(it, MARGIN, paper.y, CW, T.caption, gray = INK70) + U
            }
            if (updated.isNotBlank()) pen.set("Updated $updated", MARGIN, paper.y + U, CW, T.caption, faces.mono, INK45)
        }
    }
}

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
 * A book as desktop slides (2026-12, kai: "an export as desktop slides, a presentation-style format"; `docs/guide/FORMAT.md`
 * §2): a 16 : 9 PDF of 1280 × 720 pt pages on [BookGrid.SLIDES] — twelve columns, body 24/32 — one idea a slide.
 *
 * The cover (the hub's art, the name, the big idea), the contents (each chapter a link to its opener), then each kept
 * chapter: an opener with its number, title, what it holds and its sections, and one slide a block — words in the reading
 * columns, a lesson's maxim and its card, a picture laid out at the slide's columns, a line as a film strip of up to five
 * boards a slide. A block too long for one slide runs on to the next under the same head. Every slide but the cover has a
 * running head and its folio, `03 / 18`; the PDF's bookmarks are the chapters. Kept chapters only — what [kept] passes,
 * by default those written — and never the person's own notes: slides are shown to other people.
 */
object BookSlides {
    val GRID = BookGrid.SLIDES
    val W = GRID.width
    val H = GRID.height
    private val M = GRID.margin
    private val U = GRID.unit
    private val T = GRID.type
    private val CW = GRID.content

    /** Where a slide's content begins and must end: under the running head, above the bottom margin. */
    private val TOP = GRID.marginTop + T.micro.lead + 2 * U
    private val BOTTOM = H - GRID.marginBottom

    /** The reading columns: words read best on eight of the twelve. */
    private val READ = GRID.span(8)

    /** Up to five boards a slide in a line's film strip. */
    const val STRIP = 5

    fun render(
        book: GuideBook,
        fonts: GuideFonts,
        art: (String) -> PdfImage?,
        zlib: Zlib?,
        updated: String = "",
        deck: List<String>? = null,
        kind: CardKind? = null,
        hero: (String) -> PdfImage? = art,
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
        /** kai's card back: what a set card wears at half opacity, one picture in the file. */
        back: PdfImage? = null,
    ): ByteArray {
        val shown = GuideBook.forExport(book) { kept(it) && it.written }
        val bookArt = BookArt.of(Faces.of(fonts), shown, deck, kind, marks, GRID, maxHeight = BOTTOM - TOP - T.micro.lead - T.head.lead - 2 * U)
        val first = Deck(fonts, art, hero, null, shown.title, marks, back)
        Layout(first, shown, bookArt, updated, null).run()
        val second = Deck(fonts, art, hero, zlib, shown.title, marks, back)
        Layout(second, shown, bookArt, updated, first.landed).run()
        return second.finish()
    }

    /** The slides being written, and where each chapter's opener landed. */
    private class Deck(fonts: GuideFonts, art: (String) -> PdfImage?, hero: (String) -> PdfImage?, zlib: Zlib?, title: String, marks: BookMarks, private val back: PdfImage?) {
        val pdf = PdfDocument(zlib, title = "$title · slides", author = "Neue Master Tool")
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
        val pen = Pen(faces, RecordingInk(), title, GRID).also { it.marks = marks }

        class Slide(val page: PdfPage, val head: String, val running: Boolean)

        val slides = mutableListOf<Slide>()
        lateinit var page: PdfPage
        var y = 0f
        val landed = LinkedHashMap<String, Int>()
        val links = mutableListOf<Triple<PdfPage, FloatArray, String>>()

        fun slide(head: String, running: Boolean = true) {
            page = pdf.page(W, H)
            pen.ink = PdfInk(page, fontsBy, artFn, heroFn, cardBack = back)
            slides += Slide(page, head, running)
            y = TOP
        }

        fun room(h: Float) = y + h <= BOTTOM

        fun finish(): ByteArray {
            val n = slides.size
            slides.forEachIndexed { i, s ->
                if (!s.running) return@forEachIndexed
                val ink = PdfInk(s.page, fontsBy, artFn, heroFn, cardBack = back)
                val p = Pen(faces, ink, "", GRID)
                p.microLine(s.head, M, GRID.marginTop - U, INK45)
                p.right(faces.mono, T.micro.size, W - M, GRID.baseline(GRID.marginTop - U, T.micro), "${two(i + 1)} / ${two(n)}", INK45)
                ink.line(M, GRID.marginTop + T.micro.lead, W - M, GRID.marginTop + T.micro.lead, INK12, 0.5f)
            }
            links.forEach { (from, r, id) -> landed[id]?.let { at -> from.link(r[0], r[1], r[2], r[3], slides[at - 1].page, 0f) } }
            return pdf.write()
        }
    }

    private class Layout(val deck: Deck, val book: GuideBook, val art: BookArt, val updated: String, val pages: Map<String, Int>?) {
        val pen get() = deck.pen
        val faces get() = deck.faces

        fun pageOf(id: String) = pages?.get(id)?.let(::two) ?: "00"

        fun run() {
            cover()
            contents()
            book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
            sources()
            if (pages != null) {
                deck.pdf.bookmarks += book.chapters.mapNotNull { c -> deck.landed[c.id]?.let { PdfDocument.Bookmark(c.title, deck.slides[it - 1].page, 0f) } }
            }
        }

        /** The cover: the hub's art filling the right half, the name, the line under it and the big idea on the left. */
        private fun cover() {
            deck.slide("", running = false)
            BookPdf.hero(book)?.let { hub -> pen.ink.artwork(hub, W / 2, 0f, W / 2, H) }
            val w = GRID.span(6) - GRID.gutter
            var y = GRID.marginTop + 4 * U
            pen.microLine("A deck guide", M, y, INK45)
            y += T.micro.lead + U
            val display = if (pen.wrap(book.title, faces.bold, T.display.size, w).size <= 3) T.display else T.chapter
            y += pen.set(book.title, M, y, w, display, faces.bold, tracking = -display.size * 0.025f) + 2 * U
            if (book.subtitle.isNotBlank()) y += pen.set(book.subtitle, M, y, w, T.caption, faces.mono, INK45) + 2 * U
            if (book.bigIdea.isNotBlank()) pen.set(book.bigIdea, M, y, w, T.head, faces.medium, max = 6)
        }

        /** The contents: each chapter its number, title and the slide it opens on, a link; two columns when there are many. */
        private fun contents() {
            if (book.chapters.isEmpty()) return
            fun title() {
                deck.slide("Contents")
                pen.set("Contents", M, deck.y, CW, T.chapter, faces.bold)
                deck.y += T.chapter.lead + 2 * U
            }
            title()
            val top = deck.y
            val perColumn = ((BOTTOM - top) / (T.body.lead + U)).toInt().coerceAtLeast(1)
            val colW = GRID.span(6)
            book.chapters.forEachIndexed { ci, c ->
                val k = ci / perColumn
                // Two columns a slide; a third column is a new slide.
                if (k > 0 && ci % perColumn == 0 && k % 2 == 0) title()
                val x = GRID.x(1 + 6 * (k % 2))
                val y = top + (ci % perColumn) * (T.body.lead + U)
                pen.ink.text(faces.mono, T.body.size, x, GRID.baseline(y, T.body), two(ci + 1), INK)
                val tx = x + GRID.column + GRID.gutter
                val folio = pageOf(c.id)
                val fw = faces.mono.width(folio, T.caption.size) + GRID.gutter
                pen.ink.text(faces.medium, T.body.size, tx, GRID.baseline(y, T.body), pen.fit(c.title, faces.medium, T.body.size, colW - (tx - x) - fw - GRID.gutter), INK)
                pen.right(faces.mono, T.caption.size, x + colW - GRID.gutter, GRID.baseline(y, T.body), folio, INK45)
                deck.links += Triple(deck.page, floatArrayOf(x, y, colW, T.body.lead), c.id)
            }
        }

        /** A chapter's opener, then a slide a block of each of its sections. */
        private fun chapter(ci: Int, c: GuideBook.Chapter) {
            deck.slide(c.title)
            deck.landed[c.id] = deck.slides.size
            val w = READ
            var y = deck.y + 2 * U
            pen.microLine("Chapter", M, y, INK45)
            y += T.micro.lead
            pen.ink.text(faces.mono, T.display.size, M - 3f, GRID.baseline(y, T.display), two(ci + 1), INK, tracking = -T.display.size * 0.035f)
            y += T.display.lead + 2 * U
            y += pen.set(c.title, M, y, w, T.chapter, faces.bold, tracking = -T.chapter.size * 0.02f) + 2 * U
            if (c.summary.isNotBlank()) pen.set(c.summary, M, y, w, T.head, faces.medium, INK70, max = 4)
            // Its sections down the last four columns.
            val sx = GRID.x(9)
            val sw = GRID.span(4)
            var sy = TOP + 2 * U
            c.sections.forEachIndexed { si, s ->
                val title = pen.marks.titled(s.title)
                val nw = faces.mono.width("00.0", T.caption.size) + GRID.gutter
                val h = pen.setHeight(title, sw - nw, T.caption)
                if (sy + h > BOTTOM) return@forEachIndexed
                pen.ink.text(faces.mono, T.caption.size, sx, GRID.baseline(sy, T.caption), "${two(ci + 1)}.${si + 1}", INK45)
                pen.set(title, sx + nw, sy, sw - nw, T.caption)
                sy += h + U
            }
            c.sections.forEachIndexed { si, s -> s.blocks.forEach { b -> block(ci, si, c, s, b) } }
        }

        /**
         * A slide's head: the section's number and title (a matchup's with its deck's stack), the chapter beside them in micro
         * caps. Without [titled] the number line alone — a lesson whose maxim is the section's title says it once.
         */
        private fun head(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, more: Boolean, titled: Boolean = true) {
            deck.slide(c.title)
            pen.ink.text(faces.mono, T.micro.size, M, GRID.baseline(deck.y, T.micro), "${two(ci + 1)}.${si + 1}", INK)
            pen.microLine(if (more) "— continued" else "— ${c.title}", GRID.x(2), deck.y, INK45)
            deck.y += T.micro.lead
            if (titled) deck.y += pen.set(pen.marks.titled(s.title), M, deck.y, READ, T.head, faces.bold, max = 2) + 2 * U else deck.y += U
        }

        /** Two words the same, case, spaces and punctuation aside. */
        private fun same(a: String, b: String): Boolean {
            fun k(t: String) = t.lowercase().filter { it.isLetterOrDigit() }
            return k(a) == k(b)
        }

        /** Card art large on columns 9–12, as tall as the slide holds from [top]: the card, its [label] over it. */
        private fun aside(name: String, label: String, top: Float, maxW: Float = GRID.span(4)): Float {
            val x = GRID.x(9)
            pen.microLine(label, x, top, INK45)
            val y = top + T.micro.lead
            val w = minOf(maxW, (BOTTOM - y) / Pen.CARD)
            if (w < GRID.column) return 0f
            pen.card(name, x, y, w, line = 1f)
            return T.micro.lead + w * Pen.CARD
        }

        /** A lesson: its maxim on the reading columns, its number under it, its card at full size on columns 9–12. */
        private fun lesson(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, b: Block.Lesson) {
            head(ci, si, c, s, false, titled = !same(b.maxim, s.title))
            val top = deck.y
            art.drawings(b.copy(card = ""), READ).forEach { d ->
                pen.ink.clip(M, deck.y, READ, BOTTOM - deck.y) { d.paint(pen.ink, faces.byWeight, M, deck.y) }
                deck.y = GRID.snap(deck.y + d.height) + 2 * U
            }
            if (b.card.isNotBlank()) aside(b.card, "The card", top)
        }

        /** A matchup: its siding on the reading columns, its deck's art and their key card large on columns 9–12. */
        private fun matchup(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, b: Block.Ledger) {
            head(ci, si, c, s, false)
            val top = deck.y
            art.drawings(b, READ, s.title, keyCard = false).forEach { d ->
                pen.ink.clip(M, deck.y, READ, BOTTOM - deck.y) { d.paint(pen.ink, faces.byWeight, M, deck.y) }
                deck.y = GRID.snap(deck.y + d.height) + 2 * U
            }
            val cover = (pen.marks.resolve(b.side.matchup) as? BookMark.Deck)?.cover
            val key = b.side.theirChoke.takeIf { it.isNotBlank() }
            when {
                cover != null && key != null -> {
                    // Side by side: their deck and their key card, two columns each.
                    aside(cover, "Their deck", top, GRID.span(2))
                    val x = GRID.x(11)
                    pen.microLine("Their key card", x, top, INK45)
                    val w = minOf(GRID.span(2), (BOTTOM - top - T.micro.lead) / Pen.CARD)
                    pen.card(key, x, top + T.micro.lead, w, line = 1f)
                }
                cover != null -> aside(cover, "Their deck", top)
                key != null -> aside(key, "Their key card", top)
            }
        }

        private fun block(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, b: Block) {
            when (b) {
                is Block.Unknown -> Unit
                is Block.Text -> if (b.text.isNotBlank()) text(ci, si, c, s, b)
                is Block.Lesson -> lesson(ci, si, c, s, b)
                is Block.Ledger -> matchup(ci, si, c, s, b)
                is Block.Line -> if (b.frames && b.line.steps.isNotEmpty()) strip(ci, si, c, s, b) else pictures(ci, si, c, s, READ) { art.drawings(b, it) }
                is Block.Table -> pictures(ci, si, c, s, CW) { art.drawings(b, it) }
                else -> pictures(ci, si, c, s, READ) { art.drawings(b, it) }
            }
        }

        /** Words on the reading columns at 24/32, running on to another slide under the same head when they must. */
        private fun text(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, t: Block.Text) {
            head(ci, si, c, s, false)
            if (t.label.isNotBlank()) {
                pen.microLine(t.label, M, deck.y, INK)
                deck.y += T.micro.lead
            }
            t.text.split('\n').filter { it.isNotBlank() }.forEach { para ->
                val lines: List<(Float) -> Unit> = if (pen.marked(para)) {
                    pen.markedLines(para, faces.regular, T.body, READ).map { l -> { top: Float -> pen.line(l, M, top, T.body) } }
                } else {
                    pen.wrap(para, faces.regular, T.body.size, READ).map { l -> { top: Float -> pen.ink.text(faces.regular, T.body.size, M, GRID.baseline(top, T.body), l, INK) } }
                }
                lines.forEach { draw ->
                    if (!deck.room(T.body.lead)) head(ci, si, c, s, true)
                    draw(deck.y)
                    deck.y += T.body.lead
                }
                deck.y += U
            }
        }

        /**
         * A block's pictures under the head, as many as a slide holds, the rest on the next. Laid out at [width], or — when
         * one is taller than a slide holds — again a column narrower at a time, down to four columns; past that it is cut.
         */
        private fun pictures(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, width: Float, layout: (Float) -> List<Drawing>) {
            val room = BOTTOM - TOP - T.micro.lead - T.head.lead - 2 * U
            var w = width
            var drawings = layout(w)
            while (drawings.any { it.height > room } && w - (GRID.column + GRID.gutter) >= GRID.span(4) - 0.5f) {
                w -= GRID.column + GRID.gutter
                drawings = layout(w)
            }
            if (drawings.isEmpty()) return
            head(ci, si, c, s, false)
            drawings.forEach { d ->
                if (!deck.room(d.height) && deck.y > TOP + T.micro.lead + T.head.lead + 2 * U) head(ci, si, c, s, true)
                pen.ink.clip(M, deck.y, CW, BOTTOM - deck.y) { d.paint(pen.ink, faces.byWeight, M, deck.y) }
                deck.y = GRID.snap(deck.y + d.height) + 2 * U
            }
        }

        /**
         * A line as a film strip (kai, from the mockups): up to [STRIP] boards a slide, two columns each on columns 3–12, each
         * with its step's number, card and words; under each board, in a second row, what can stop that step — its cards
         * at a board card's size (about 34 pt) and their names. Columns 1–2 name the rows.
         */
        private fun strip(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section, b: Block.Line) {
            val fw = GRID.span(2)
            val frames = art.frames(b.line, fw)
            frames.chunked(STRIP).forEachIndexed { k, row ->
                head(ci, si, c, s, k > 0)
                pen.ink.fillRect(M, deck.y, CW, 2f, INK)
                deck.y += 2 * U
                val top = deck.y
                pen.microLine("Each play", M, top, INK)
                val boardsH = row.maxOf { it.drawing.height }
                row.forEachIndexed { i, f ->
                    val x = GRID.x(3 + 2 * i)
                    pen.ink.clip(x, top, fw, BOTTOM - top) { f.drawing.paint(pen.ink, faces.byWeight, x, top) }
                }
                // The second row: each step's stops under its own board.
                val stopsTop = GRID.snap(top + boardsH) + 2 * U
                val stops = row.map { f -> b.line.steps.getOrNull(f.step)?.stoppedBy.orEmpty() }
                if (stops.any { it.isNotEmpty() } && stopsTop + T.micro.lead < BOTTOM) {
                    pen.ink.line(GRID.x(3), stopsTop - U, W - M, stopsTop - U, INK12, 0.5f)
                    pen.microLine("Stopped by", M, stopsTop, INK)
                    row.forEachIndexed { i, _ ->
                        val x = GRID.x(3 + 2 * i)
                        val cards = stops[i]
                        if (cards.isEmpty()) {
                            pen.microLine("Nothing", x, stopsTop, INK45)
                            return@forEachIndexed
                        }
                        val tile = (fw - 4 * 3f) / 5
                        cards.take(5).forEachIndexed { j, name -> pen.card(name, x + j * (tile + 3f), stopsTop, tile) }
                        val namesTop = stopsTop + tile * Pen.CARD + U
                        if (namesTop < BOTTOM) pen.set(cards.joinToString(" · ") { pen.short(it) }, x, namesTop, fw, T.caption, faces.bold, max = 2)
                    }
                }
            }
        }

        private fun sources() {
            if (book.sources.isEmpty() && updated.isBlank()) return
            deck.slide("Sources")
            pen.set("Sources", M, deck.y, CW, T.chapter, faces.bold)
            deck.y += T.chapter.lead + 2 * U
            book.sources.forEach { src ->
                val h = pen.setHeight(src, READ, T.caption)
                if (!deck.room(h)) deck.slide("Sources")
                deck.y += pen.set(src, M, deck.y, READ, T.caption, gray = INK70) + U
            }
            if (updated.isNotBlank() && deck.room(T.caption.lead)) pen.set("Updated $updated", M, deck.y + U, READ, T.caption, faces.mono, INK45)
        }
    }
}

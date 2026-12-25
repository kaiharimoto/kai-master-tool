package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import com.kaiharimoto.mastertool.core.pdf.PdfDocument
import com.kaiharimoto.mastertool.core.pdf.PdfFont
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.PdfPage
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.ydk.Zlib

/**
 * A book as desktop slides (frame A, `docs/guide/FORMAT.md` §2, §8 `07-slide`, §9): 1280 × 720 pages on [BookGrid.SLIDES] —
 * ten columns of 104, 23 lines of 24 from y 96 — the same three sizes as the phone.
 *
 * A line is a strip of up to five steps a slide, each two columns: its number, its phase, its board, its words. Everything
 * else is [BookFlow]'s layout set in columns 1–6 on the slides' own columns and lines, a lesson's or matchup's art in
 * columns 7–10 beside it. Each section starts a slide; one that runs on says so on line 1. The head on each slide is the
 * chapter's number, its name and the deck's name; the folio stands on its own line at the foot, `14 / 31`. Kept chapters
 * only, and never the person's own notes: slides are shown to other people.
 */
object BookSlides {
    val GRID = BookGrid.SLIDES
    val W = GRID.width
    val H = GRID.height
    private val M = GRID.margin
    private const val L = BookGrid.LINE

    /** Columns 1–6 of the slide as a grid of their own: where [BookFlow] sets everything that is not a line. */
    val WORDS = GRID.copy(name = "slides-words", columns = 6)

    /** Up to five steps a slide in a line's strip. */
    const val STRIP = 5

    /** The art beside a lesson or a matchup: four columns, from column 7. */
    private val ASIDE = GRID.span(4)

    fun render(
        book: GuideBook,
        type: BookType,
        art: (String) -> PdfImage?,
        zlib: Zlib?,
        updated: String = "",
        deck: List<String>? = null,
        kind: CardKind? = null,
        hero: (String) -> PdfImage? = art,
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
        /** kai's card back: what a set card fades into, one picture in the file. */
        back: PdfImage? = null,
        /** The Extra and Side Decks by name, every copy, when known: the deck list shows them. */
        extra: List<String>? = null,
        side: List<String>? = null,
    ): ByteArray {
        val shown = GuideBook.forExport(book) { kept(it) && it.written }
        val faces = Faces.of(type)
        val flow = BookFlow.of(faces, shown, deck, kind, marks, WORDS, aside = true, extra = extra, side = side)
        val first = Deck(type, art, hero, null, shown.title, back)
        Layout(first, shown, flow, updated, null).run()
        val second = Deck(type, art, hero, zlib, shown.title, back)
        Layout(second, shown, flow, updated, first.landed).run()
        return second.finish()
    }

    /** A book set in an older pair of fonts (tests): [BookType.of]. */
    fun render(
        book: GuideBook, fonts: GuideFonts, art: (String) -> PdfImage?, zlib: Zlib?, updated: String = "", deck: List<String>? = null,
        kind: CardKind? = null, hero: (String) -> PdfImage? = art, marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept, back: PdfImage? = null,
    ): ByteArray = render(book, BookType.of(fonts), art, zlib, updated, deck, kind, hero, marks, kept, back)

    /** Every slide as drawn, for the tests. */
    internal fun recorded(book: GuideBook, type: BookType, marks: BookMarks = BookMarks.NONE, extra: List<String>? = null, deck: List<String>? = null): List<Drawing> {
        val shown = GuideBook.forExport(book) { GuideBook.kept(it) && it.written }
        val flow = BookFlow.of(Faces.of(type), shown, deck, null, marks, WORDS, aside = true, extra = extra)
        val deck = Deck(type, { null }, { null }, null, shown.title, recording = true)
        Layout(deck, shown, flow, "1 October 2026", null).run()
        return deck.slides.map { it.rec.drawing(W, H) }
    }

    /** The slides being written, and where each chapter's opener landed. */
    private class Deck(
        type: BookType, art: (String) -> PdfImage?, hero: (String) -> PdfImage?, zlib: Zlib?, val title: String,
        private val back: PdfImage? = null, val recording: Boolean = false,
    ) {
        val pdf = PdfDocument(zlib, title = "$title · slides", author = "Neue Master Tool")
        val fontsBy: Map<Weight, PdfFont> = pdf.font(type.regular).let { regular ->
            val medium = pdf.font(type.medium)
            mapOf(Weight.REGULAR to regular, Weight.MEDIUM to medium, Weight.BOLD to medium, Weight.MONO to regular)
        }
        private val fallbacks = HashMap<Weight, PdfFont>()
        private val fallbackOf: (Weight) -> PdfFont? = { w ->
            val regular = w == Weight.REGULAR || w == Weight.MONO
            val metrics = if (regular) type.fallbackRegular else type.fallbackMedium
            metrics?.let { m -> fallbacks.getOrPut(if (regular) Weight.REGULAR else Weight.MEDIUM) { pdf.font(m) } }
        }
        private val artFn = art
        private val heroFn = hero

        class Slide(val page: PdfPage, val rec: RecordingInk, val number: Int?, val name: String, val cover: Boolean)

        val slides = mutableListOf<Slide>()
        val slide: Slide get() = slides.last()

        /** The first free line, from 1. */
        var line = 1
        val landed = LinkedHashMap<String, Int>()
        val links = mutableListOf<Triple<PdfPage, FloatArray, String>>()

        fun ink(page: PdfPage): Ink = PdfInk(page, fontsBy, artFn, heroFn, cardBack = back, fallback = fallbackOf)

        fun slide(number: Int?, name: String, cover: Boolean = false) {
            slides += Slide(pdf.page(W, H), RecordingInk(), number, name, cover)
            line = 1
        }

        /** [d] with its origin at ([x], [top]) on the slide. */
        fun paint(d: Drawing, x: Float, top: Float, faces: Faces) {
            d.paint(ink(slide.page), faces.byWeight, x, top)
            if (recording) d.paint(slide.rec, faces.byWeight, x, top)
            d.tags().filter { it.tag.startsWith("chapter:") }.forEach { t ->
                links += Triple(slide.page, floatArrayOf(x + t.x, top + t.top, t.w, t.h), t.tag.removePrefix("chapter:"))
            }
        }

        fun finish(): ByteArray {
            links.forEach { (from, r, id) -> landed[id]?.let { at -> from.link(r[0], r[1], r[2], r[3], slides[at - 1].page, 0f) } }
            return pdf.write()
        }
    }

    private class Layout(val deck: Deck, val book: GuideBook, val flow: BookFlow, val updated: String, val pages: Map<String, Int>?) {
        val faces get() = flow.faces

        /** A pen on the whole slide's grid: the heads and a line's strip. */
        val pen = Pen(faces, RecordingInk(), book.title, GRID).also { it.marks = flow.marks }
        val T = GRID.type

        fun pageOf(id: String) = pages?.get(id)?.toString() ?: "0"

        fun run() {
            cover()
            contents()
            book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
            sources()
            heads()
        }

        /** The head on each slide (§2): the chapter's number, its name, the deck's name right; the folio at y 672. */
        private fun heads() {
            val n = deck.slides.size
            deck.slides.forEachIndexed { i, s ->
                val head = pen.record(GRID.content) {
                    if (s.cover) {
                        label(book.subtitle, 0f, 0f, GRID.content)
                    } else {
                        if (s.number != null) label(two(s.number), 0f, 0f, GRID.column)
                        if (s.name.isNotBlank()) set(s.name, GRID.col(2), 0f, GRID.span(7), T.label, max = 1)
                        right(book.title, GRID.content, 0f, T.label)
                    }
                    L
                }
                val ink = deck.ink(s.page)
                head.paint(ink, faces.byWeight, M, GRID.headLine)
                if (deck.recording) head.paint(s.rec, faces.byWeight, M, GRID.headLine)
                if (!s.cover) {
                    val folio = pen.record(GRID.content) { right("${i + 1} / $n", GRID.content, 0f, T.label); L }
                    folio.paint(ink, faces.byWeight, M, GRID.folioLine ?: (H - 48f))
                    if (deck.recording) folio.paint(s.rec, faces.byWeight, M, GRID.folioLine ?: (H - 48f))
                }
            }
        }

        /** The cover: the name and big idea in columns 1–6 on line 1, the figure on line 9; the hub's art in columns 7–10. */
        private fun cover() {
            deck.slide(null, "", cover = true)
            BookPdf.hero(book)?.let { hub -> aside(hub) }
            put(BookFlow.Item(listOf(flow.coverTop(null)), BookFlow.Gap.NONE), null)
            flow.coverFigure()?.let { f -> place(f, maxOf(GRID.nextField(deck.line + 1), 9)) }
        }

        /** The contents on a slide of their own: a chapter a line, its slide right, each a link. */
        private fun contents() {
            val chapters = book.chapters
            if (chapters.isEmpty()) return
            flow.contentsParts(chapters, emptyList(), GRID.lines - 2).first.forEach { part ->
                deck.slide(null, "Contents")
                place(flow.labelPiece("Contents", 1), 1)
                place(flow.contents(part) { pageOf(it.id) }, 3)
            }
        }

        private fun chapter(ci: Int, c: GuideBook.Chapter) {
            val ch = flow.chapter(ci, c)
            deck.slide(ci + 1, c.title)
            deck.landed[c.id] = deck.slides.size
            ch.opener.forEach { put(it, null, ci) }
            c.sections.forEachIndexed { si, s -> section(ci, si, c, s) }
        }

        /** A section from a new slide: a line as its strip, everything else [BookFlow]'s items in columns 1–6. */
        private fun section(ci: Int, si: Int, c: GuideBook.Chapter, s: GuideBook.Section) {
            val items = flow.section(ci, si, c, s).items
            deck.slide(ci + 1, c.title)
            val stripped = HashSet<Block>()
            // A line's strip says its name and note itself: the section's title and words that repeat them are left out.
            val lines = s.blocks.filterIsInstance<Block.Line>().map { it.line }
            val notes = lines.map { it.note.trim() }.filter { it.isNotEmpty() }.toSet()
            val titled = lines.any { BookFlow.same(it.name, s.title) }
            items.forEach { item ->
                val b = item.block
                if (titled && b == null && item.id == s.id) return@forEach
                if (b is Block.Text && b.text.trim() in notes) return@forEach
                if (b is Block.Line) {
                    if (b !in stripped) {
                        stripped += b
                        strip(ci, c, s, b)
                    }
                    return@forEach
                }
                // A lesson or a matchup: its art beside the words, on the slide where its head is.
                if (b != null && item.id == b.id) asideFor(b)?.let { aside(it) }
                put(item, s.title, ci)
            }
        }

        private fun asideFor(b: Block): String? = when (b) {
            is Block.Lesson -> b.card.takeIf { it.isNotBlank() }
            is Block.Ledger -> flow.matchupArt(b.side)
            else -> null
        }

        /** A card's square art in columns 7–10 from line 1. */
        private fun aside(name: String) {
            val d = pen.record(ASIDE) { square(name, 0f, 0f, ASIDE); ASIDE }
            deck.paint(d, GRID.x(7), GRID.lineY(1), faces)
        }

        private fun place(p: BookFlow.Piece, at: Int) {
            deck.paint(p.drawing, M, GRID.lineY(at), faces)
            deck.line = at + p.lines
        }

        private fun target(gap: BookFlow.Gap): Int {
            val f = deck.line
            if (f == 1) return 1
            return when (gap) {
                BookFlow.Gap.NONE -> f
                BookFlow.Gap.LINE -> f + 1
                BookFlow.Gap.TWO -> f + 2
                BookFlow.Gap.FIELD -> GRID.nextField(f + 1)
                BookFlow.Gap.KICKER -> GRID.nextField(f + 2) - 1
            }
        }

        /** An item where it fits, else on the next slide under the section's title as a label ([title]). */
        private fun put(item: BookFlow.Item, title: String?, ci: Int = -1) {
            var at = target(item.gap)
            if (at + item.lines - 1 > GRID.lines && deck.line > 1 && item.lines <= GRID.lines - 2) {
                next(ci, title)
                at = deck.line
            }
            item.pieces.forEachIndexed { k, p ->
                if (k > 0) at = deck.line
                if (at + p.lines - 1 > GRID.lines && at > 3) {
                    next(ci, title)
                    at = deck.line
                }
                place(p, at)
            }
        }

        private fun next(ci: Int, title: String?) {
            deck.slide(if (ci >= 0) ci + 1 else null, if (ci >= 0) book.chapters[ci].title else "")
            if (title != null) {
                place(flow.labelPiece(BookFlow.continued(title), 1), 1)
                deck.line = 3
            }
        }

        /**
         * A line as its strip (§8, `07-slide`): the name in columns 1–4 and the note in 5–8 on line 1; up to five steps a
         * slide, each two columns — its number on line 6, its phase on line 8, its board on lines 9–15, its words on 17–23.
         */
        private fun strip(ci: Int, c: GuideBook.Chapter, s: GuideBook.Section, b: Block.Line) {
            val line = b.line
            if (line.steps.isEmpty()) return
            val frames = frameStates(line, flow.kind)
            line.steps.indices.chunked(STRIP).forEachIndexed { part, steps ->
                if (part > 0 || deck.line > 1) deck.slide(ci + 1, c.title)
                val head = pen.record(GRID.content) {
                    set(if (part == 0) line.name else BookFlow.continued(line.name), 0f, 0f, GRID.span(4), T.big, max = 2)
                    if (line.note.isNotBlank() && part == 0) set(line.note, GRID.col(5), 0f, GRID.span(4), T.body, max = 4)
                    4 * L
                }
                deck.paint(head, M, GRID.lineY(1), faces)
                steps.forEachIndexed { k, i ->
                    val step = line.steps[i]
                    val x = GRID.x(1 + 2 * k)
                    val w = GRID.span(2)
                    val d = pen.record(w) {
                        set((i + 1).toString(), 0f, 0f, w, T.big)
                        if (step.phase.isNotBlank()) label(step.phase, 0f, 2 * L, w)
                        board(frames[i], flow.newAfter(step, frames[i]), w, 3 * L)
                        var y = 11 * L
                        y += set(flow.stepWords(step), 0f, y, w, T.body, max = 7)
                        step.stoppedBy.takeIf { it.isNotEmpty() }?.let { st ->
                            val left = 7 - ((y - 11 * L) / L).toInt()
                            if (left > 0) set("**If ${st.joinToString(" or ") { "[[$it]]" }}:** ${step.ifStopped}".trim(), 0f, y, w, T.body, max = left)
                        }
                        18 * L
                    }
                    deck.paint(d, x, GRID.lineY(6), faces)
                }
                deck.line = GRID.lines + 1
            }
        }

        /** A step's small board in [w]: five zones, 4 between; monsters on its first line, spells and traps a line below them. */
        private fun Pen.board(f: FrameState, new: Set<String>, w: Float, top: Float) {
            val gap = 4f
            val zone = (w - 4 * gap) / 5
            val cardH = zone * CARD
            val stTop = top + (grid.linesOf(cardH) + 0) * L
            listOf(f.up to top, f.down to stTop).forEachIndexed { k, (cards, y) ->
                cards.take(5).forEachIndexed { j, card ->
                    val zx = BookFlow.ORDER[j] * (zone + gap)
                    printed(card, zx, y, zone, set = k == 1)
                    if (card in new) label("New", zx, y + grid.linesOf(cardH) * L, w - zx)
                }
            }
        }

        private fun sources() {
            if (book.sources.isEmpty() && updated.isBlank()) return
            // With none, the day it was updated stands alone under the last slide's words (B167).
            if (book.sources.isEmpty()) {
                if (book.chapters.isEmpty()) deck.slide(null, "")
                put(BookFlow.Item(listOf(flow.labelPiece("Updated $updated", 1)), BookFlow.Gap.TWO), null)
                return
            }
            deck.slide(null, "Sources")
            place(flow.labelPiece("Sources", 1), 1)
            book.sources.forEach { put(BookFlow.Item(listOf(flow.wordsPiece(it, 1)), BookFlow.Gap.NONE), "Sources") }
            if (updated.isNotBlank()) put(BookFlow.Item(listOf(flow.labelPiece("Updated $updated", 1)), BookFlow.Gap.LINE), "Sources")
        }
    }
}

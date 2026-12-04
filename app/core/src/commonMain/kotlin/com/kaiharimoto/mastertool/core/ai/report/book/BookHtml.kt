package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.math.roundToInt

/**
 * A book as one HTML page (Phase H, H.6; frame A since 2026-12, `docs/guide/FORMAT.md` §2): the phone's grid without a page
 * end — the 352 column with 24 margins, centred in a wider window, the chapter's head sticking to the top. Every piece is
 * [BookFlow]'s [Drawing], written out as SVG ([SvgInk]) — the very words and cards the PDF and the app draw, set in the
 * book's family, which the page carries — spaced by the same whole lines. One file, each picture once, offline.
 *
 * At a desk the contents stand in a rail to the column's left, set like the cover's contents. Every chapter, section and
 * block has its id.
 */
object BookHtml {
    val G = BookGrid.PHONE

    /** The width every piece is laid out to, in CSS pixels: the phone's six columns, drawn at their own size everywhere. */
    val COLUMN = G.content

    /**
     * [book] as HTML. [fonts] are the book's family (regular and medium), embedded so the words set as they were measured;
     * [fallback] the faces for what the family lacks (§10), embedded only when the page needs one. [art] a card's art by
     * name as a `data:` address or a link, [hero] the cover's larger one.
     */
    @OptIn(ExperimentalEncodingApi::class)
    fun render(
        book: GuideBook,
        fonts: Map<Weight, ByteArray>,
        faces: Faces,
        art: (String) -> String?,
        updated: String = "",
        deck: List<String>? = null,
        kind: CardKind? = null,
        hero: (String) -> String? = art,
        notes: BookNotes = BookNotes(),
        /** Who the names in the words are; by default a card is a name with a picture, and terms are the glossary's. */
        marks: BookMarks = BookMarks(card = { n -> n.takeIf { art(it) != null } }),
        /** kai's card back as a `data:` address: a set card fades into it, in the page once. */
        back: String? = null,
        /** Which chapters the page carries: an export's kept ones ([GuideBook.kept]), as the PDF and the slides. */
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
        fallback: Map<Weight, ByteArray> = emptyMap(),
    ): String {
        @Suppress("NAME_SHADOWING") val book = GuideBook.forExport(book, kept)
        val flow = BookFlow.of(faces, book, deck, kind, marks, G)
        val svg = SvgInk.Writer(faces, art, hero, back)
        val body = StringBuilder()
        Scroll(body, flow, svg, notes).run {
            // The desk's rail: the contents, sticking beside the column (hidden on a phone, where the cover has them).
            body.append("<nav class=\"rail\" aria-label=\"Contents\">")
            piece(flow.contents(book.chapters) { "" }, links = true)
            body.append("</nav><main>")
            cover()
            book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
            if (book.sources.isNotEmpty() || updated.isNotBlank()) {
                body.append("<footer>")
                line = 1
                item(BookFlow.Item(listOf(flow.labelPiece("Sources")), BookFlow.Gap.NONE))
                book.sources.forEach { item(BookFlow.Item(listOf(flow.wordsPiece(it)), BookFlow.Gap.NONE)) }
                if (updated.isNotBlank()) item(BookFlow.Item(listOf(flow.labelPiece("Updated $updated")), BookFlow.Gap.LINE))
                body.append("</footer>")
            }
            body.append("</main>")
        }
        return buildString {
            append("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">")
            append("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">")
            append("<meta name=\"generator\" content=\"Neue Master Tool\">")
            append("<title>").append(esc(book.title)).append(" · a guide</title><style>")
            // The book's one family, Regular and Medium; a figures' face handed in (an older caller's monospace) is left out.
            fonts.filterKeys { it == Weight.REGULAR || it == Weight.MEDIUM }.forEach { (w, bytes) -> face(SvgInk.FAMILY, w, bytes) }
            if (svg.fellBack) fallback.filterKeys { it == Weight.REGULAR || it == Weight.MEDIUM }.forEach { (w, bytes) -> face(SvgInk.FALLBACK, w, bytes) }
            append(STYLE).append("</style></head><body><div class=\"page\">")
            append(body)
            append("</div>")
            append("<script>").append(SCRIPT).append("</script>")
            // Every card's picture, once: the drawings use it where they show the card.
            append(svg.library())
            append("</body></html>")
        }
    }

    @OptIn(ExperimentalEncodingApi::class)
    private fun StringBuilder.face(family: String, w: Weight, bytes: ByteArray) {
        append("@font-face{font-family:").append(family).append(";font-weight:").append(SvgInk.weight(w))
            .append(";src:url(data:font/ttf;base64,").append(Base64.encode(bytes)).append(") format(\"truetype\")}")
    }

    /** The scroll being written: each item's pieces as figures, spaced by whole lines from the section's start. */
    private class Scroll(val out: StringBuilder, val flow: BookFlow, val svg: SvgInk.Writer, val notes: BookNotes) {
        /** The first free line since the section began, from 1: where the next field is. */
        var line = 1

        fun piece(p: BookFlow.Piece, before: Int = 0, links: Boolean = false, id: String? = null) {
            out.append("<figure")
            if (id != null) out.append(" id=\"").append(attr(id)).append('"')
            if (before > 0) out.append(" style=\"margin-top:").append(before * 24).append("px\"")
            out.append('>')
            if (links) {
                // A contents line is a link to its chapter: the drawing under transparent anchors on its lines.
                out.append("<div class=\"links\">")
                p.drawing.tags().filter { it.tag.startsWith("chapter:") }.forEach { t ->
                    out.append("<a href=\"#").append(attr(t.tag.removePrefix("chapter:"))).append("\" style=\"top:").append(SvgInk.n(t.top))
                        .append("px;height:").append(SvgInk.n(t.h)).append("px\" aria-label=\"").append(attr(chapterTitle(t.tag))).append("\"></a>")
                }
                out.append(svg.svg(p.drawing)).append("</div>")
            } else out.append(svg.svg(p.drawing))
            out.append("</figure>")
        }

        private fun chapterTitle(tag: String): String = flow.book.chapters.firstOrNull { "chapter:${it.id}" == tag }?.title.orEmpty()

        fun gap(g: BookFlow.Gap): Int {
            if (line == 1) return 0
            return when (g) {
                BookFlow.Gap.NONE -> 0
                BookFlow.Gap.LINE -> 1
                BookFlow.Gap.TWO -> 2
                BookFlow.Gap.FIELD -> G.nextField(line + 1) - line
                BookFlow.Gap.KICKER -> G.nextField(line + 2) - 1 - line
            }
        }

        fun item(i: BookFlow.Item) {
            val before = gap(i.gap)
            i.pieces.forEachIndexed { k, p ->
                piece(p, if (k == 0) before else 0, id = if (k == 0 && i.id.isNotBlank()) i.id else null)
                line += (if (k == 0) before else 0) + p.lines
            }
        }

        fun cover() {
            line = 1
            out.append("<header class=\"cover\">")
            piece(flow.coverHead())
            val top = flow.coverTop(BookPdf.hero(flow.book))
            piece(top, 1)
            line = 1 + top.lines
            flow.coverFigure()?.let { f ->
                val at = maxOf(11, G.nextField(line + 1))
                piece(f, at - line)
                line = at + f.lines
            }
            if (flow.book.chapters.isNotEmpty()) {
                out.append("<nav class=\"contents\" aria-label=\"Contents\">")
                piece(flow.contents(flow.book.chapters) { "" }, 2, links = true)
                out.append("</nav>")
            }
            out.append("</header>")
        }

        fun chapter(ci: Int, c: GuideBook.Chapter) {
            val ch = flow.chapter(ci, c)
            out.append("<section class=\"chapter\" id=\"").append(attr(c.id)).append("\">")
            line = 1
            out.append("<div class=\"opener\">")
            ch.opener.forEach { item(it) }
            out.append("</div>")
            // The head sticking to the top while the chapter is read: its number and name, shown only once the opener has
            // gone under it (§8: an opener's own head is its folio), so the two never stand together.
            out.append("<div class=\"head\"><div class=\"bar\">").append(svg.svg(flow.runningHead(ci + 1, c.title, "").drawing)).append("</div></div>")
            ch.sections.forEach { s ->
                out.append("<article id=\"").append(attr(s.id)).append("\" style=\"margin-top:").append(3 * 24).append("px\">")
                line = 1
                s.items.forEach { i -> marked(i).forEach { item(it) } }
                out.append("</article>")
            }
            out.append("</section>")
        }

        /** The person's marks on an item's block (H.6): "Highlighted" above it, "Your note" and their words under it. */
        private fun marked(item: BookFlow.Item): List<BookFlow.Item> {
            val mark = item.id.takeIf { it.isNotBlank() && item.block?.id == it }?.let { notes.of(it) } ?: return listOf(item)
            val out = mutableListOf<BookFlow.Item>()
            if (mark.highlight) {
                out += BookFlow.Item(listOf(flow.labelPiece("Highlighted")), item.gap)
                out += BookFlow.Item(item.pieces, BookFlow.Gap.NONE, item.block, item.id)
            } else out += item
            mark.note?.takeIf { it.isNotBlank() }?.let { n -> out += BookFlow.Item(listOf(flow.labelPiece("Your note"), flow.wordsPiece(n, body = true)), BookFlow.Gap.LINE) }
            return out
        }
    }

    /** Shows a chapter's head once its opener has scrolled above the window's top edge, and hides it again above. */
    private const val SCRIPT = "document.querySelectorAll('.chapter').forEach(function(c){var o=c.querySelector('.opener'),h=c.querySelector('.head');" +
        "if(!o||!h||!window.IntersectionObserver)return;new IntersectionObserver(function(e){var r=e[0];h.classList.toggle('on',!r.isIntersecting&&r.boundingClientRect.top<0)}).observe(o)})"

    internal fun esc(s: String): String = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    internal fun attr(s: String): String = esc(s).replace("\"", "&quot;")

    private fun px(v: Float) = "${SvgInk.n(v)}px"

    /**
     * The page: paper and ink, the phone's column centred; at a desk (from 1024 px) the contents in a rail to its left.
     * Nothing is drawn but the pieces: no rules, borders or tints (§5).
     */
    private val STYLE = """
        :root{color-scheme:light}
        *{box-sizing:border-box}
        body{margin:0;background:#fff;color:#000;font-family:${SvgInk.FAMILY},${SvgInk.FALLBACK},sans-serif}
        .page{max-width:${px(COLUMN + 2 * G.margin)};margin:0 auto;padding:0 ${px(G.margin)} ${px(6 * BookGrid.LINE)}}
        main{min-width:0}
        figure{margin:0}
        figure svg{display:block;overflow:visible}
        .rail{display:none}
        .links{position:relative}
        .links a{position:absolute;left:0;right:0;display:block}
        .cover{padding-top:${px(G.headLine)}}
        .chapter{margin-top:${px(4 * BookGrid.LINE)}}
        .head{position:sticky;top:0;height:0;z-index:1}
        .head .bar{position:absolute;left:-${px(G.margin)};right:-${px(G.margin)};top:0;background:#fff;padding:${px(G.headLine)} ${px(G.margin)} ${px(BookGrid.LINE)};visibility:hidden}
        .head.on .bar{visibility:visible}
        article,figure[id]{scroll-margin-top:${px(3 * BookGrid.LINE)}}
        footer{margin-top:${px(4 * BookGrid.LINE)}}
        @media (min-width:1024px){
        .page{display:grid;grid-template-columns:${px(COLUMN)} ${px(COLUMN)};column-gap:${px(4 * BookGrid.LINE)};max-width:${px(2 * COLUMN + 4 * BookGrid.LINE + 2 * G.margin)}}
        .rail{display:block;position:sticky;top:0;align-self:start;max-height:100vh;overflow:auto;padding-top:${px(G.top)}}
        .contents{display:none}
        }
    """.trimIndent().replace("\n", "")
}

/** A [Drawing] written out as SVG (H.6): the same marks the app and the PDF paint, for a browser. */
object SvgInk {
    /** The book's one family (§10), and the fallback the browser takes a character from when the family lacks it. */
    const val FAMILY = "BookSans"
    const val FALLBACK = "BookFallback"

    fun family(@Suppress("UNUSED_PARAMETER") w: Weight): String = FAMILY

    /** Regular 400, Medium 500: the bold slot is Medium, and nothing in the guide is set at 700. */
    fun weight(w: Weight): Int = when (w) {
        Weight.REGULAR, Weight.MONO -> 400
        Weight.MEDIUM, Weight.BOLD -> 500
    }

    /** A grey level, 0 ink to 1 paper, as a colour. */
    fun gray(g: Float): String {
        val v = (g.coerceIn(0f, 1f) * 255).roundToInt()
        val h = v.toString(16).padStart(2, '0')
        return "#$h$h$h"
    }

    /**
     * Writes drawings for one document: [faces] measure a missing card's name as the PDF does and say which characters the
     * family lacks, [art] and [hero] give each card's picture by name; clip paths are numbered across the whole document.
     */
    class Writer(private val faces: Faces, private val art: (String) -> String?, private val hero: (String) -> String? = art, private val back: String? = null) {
        private var clips = 0

        /** Whether any words written needed the fallback family: only then does the page carry it. */
        var fellBack = false
            private set

        /** Each picture's address to its id in [library]: a card drawn forty times is one picture in the file (2026-12). */
        private val pictures = LinkedHashMap<String, String>()

        /**
         * The pictures the drawings used, each once, as one hidden SVG of unit-square images the drawings `use`, scaled to
         * their boxes. Empty when none was drawn. Put it once in the page, after the drawings.
         */
        fun library(): String = if (pictures.isEmpty()) "" else buildString {
            append("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\"><defs>")
            pictures.forEach { (href, id) ->
                append("<image id=\"").append(id).append("\" href=\"").append(BookHtml.attr(href)).append("\" width=\"1\" height=\"1\" preserveAspectRatio=\"none\"/>")
            }
            append("</defs></svg>")
        }

        fun svg(d: Drawing, cls: String? = null): String = buildString {
            append("<svg xmlns=\"http://www.w3.org/2000/svg\"")
            if (cls != null) append(" class=\"").append(cls).append('"')
            append(" viewBox=\"0 0 ").append(n(d.width)).append(' ').append(n(d.height))
                .append("\" width=\"").append(n(d.width)).append("\" height=\"").append(n(d.height)).append("\">")
            ops(d.ops)
            append("</svg>")
        }

        private fun StringBuilder.ops(list: List<Drawing.Op>) {
            list.forEach { o ->
                when (o) {
                    is Drawing.FillRect -> append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w))
                        .append("\" height=\"").append(n(o.h)).append("\" fill=\"").append(gray(o.gray)).append("\"/>")
                    is Drawing.StrokeRect -> append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w))
                        .append("\" height=\"").append(n(o.h)).append("\" fill=\"none\"").append(stroke(o.gray, o.line, o.dash, false)).append("/>")
                    is Drawing.Line -> append("<line x1=\"").append(n(o.x1)).append("\" y1=\"").append(n(o.top1)).append("\" x2=\"").append(n(o.x2))
                        .append("\" y2=\"").append(n(o.top2)).append('"').append(stroke(o.gray, o.width, o.dash, false)).append("/>")
                    is Drawing.Fill -> append("<path d=\"").append(path(o.shape)).append("\" fill=\"").append(gray(o.gray)).append("\"/>")
                    is Drawing.Stroke -> append("<path d=\"").append(path(o.shape)).append("\" fill=\"none\"").append(stroke(o.gray, o.width, o.dash, o.round)).append("/>")
                    is Drawing.Text -> text(o.weight, o.size, o.x, o.baseline, o.text, o.gray, o.tracking)
                    is Drawing.Card -> card(o)
                    is Drawing.Artwork -> artwork(o)
                    is Drawing.Back -> if (back != null) image(back, o.x, o.top, o.w, o.h) else append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top))
                        .append("\" width=\"").append(n(o.w)).append("\" height=\"").append(n(o.h)).append("\" fill=\"").append(gray(0.2f)).append("\"/>")
                    is Drawing.Clip -> {
                        val id = "c${++clips}"
                        append("<clipPath id=\"").append(id).append("\"><rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top))
                            .append("\" width=\"").append(n(o.w)).append("\" height=\"").append(n(o.h)).append("\"/></clipPath><g clip-path=\"url(#").append(id).append(")\">")
                        ops(o.ops)
                        append("</g>")
                    }
                    is Drawing.Faded -> {
                        append("<g opacity=\"").append(n(o.alpha)).append("\">")
                        ops(o.ops)
                        append("</g>")
                    }
                    is Drawing.FillRgb -> append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w))
                        .append("\" height=\"").append(n(o.h)).append("\" fill=\"#").append((o.rgb and 0xFFFFFF).toString(16).padStart(6, '0')).append("\"/>")
                    is Drawing.Group -> {
                        append("<g class=\"").append(o.kind).append("\">")
                        ops(o.ops)
                        append("</g>")
                    }
                    is Drawing.Tag -> Unit
                }
            }
        }

        private fun StringBuilder.text(w: Weight, size: Float, x: Float, baseline: Float, text: String, g: Float, tracking: Float) {
            val face = faces.byWeight.getValue(w)
            if (!fellBack && face.runs(text).any { it.second !== face.metrics }) fellBack = true
            append("<text x=\"").append(n(x)).append("\" y=\"").append(n(baseline)).append("\" font-family=\"").append(family(w)).append(", ").append(FALLBACK)
                .append("\" font-weight=\"").append(weight(w)).append("\" font-size=\"").append(n(size)).append('"')
            if (tracking != 0f) append(" letter-spacing=\"").append(n(tracking)).append('"')
            append(" fill=\"").append(gray(g)).append("\" xml:space=\"preserve\">").append(BookHtml.esc(text)).append("</text>")
        }

        /** A card's picture filling its box; with none, a pale box with its name, as the PDF draws it. */
        private fun StringBuilder.card(o: Drawing.Card) {
            val picture = art(o.name)
            if (picture != null) {
                image(picture, o.x, o.top, o.w, o.h)
                return
            }
            append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w)).append("\" height=\"").append(n(o.h))
                .append("\" fill=\"").append(gray(0.95f)).append("\"/>")
            Pen.placeholder(o.name, { s -> faces.medium.width(s, Pen.PLACEHOLDER) }, o.w, o.h).forEachIndexed { i, l ->
                text(Weight.MEDIUM, Pen.PLACEHOLDER, o.x + 3, o.top + 13 + i * 16, l, 0f, 0f)
            }
        }

        /** A card's art alone, cropped to cover its box, as the PDF crops it. */
        private fun StringBuilder.artwork(o: Drawing.Artwork) {
            val picture = hero(o.name) ?: art(o.name)
            if (picture == null) {
                append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w)).append("\" height=\"").append(n(o.h))
                    .append("\" fill=\"").append(gray(0.95f)).append("\"/>")
                return
            }
            val box = Pen.coverArt(o.x, o.top, o.w, o.h)
            val id = "c${++clips}"
            append("<clipPath id=\"").append(id).append("\"><rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w))
                .append("\" height=\"").append(n(o.h)).append("\"/></clipPath><g clip-path=\"url(#").append(id).append(")\">")
            image(picture, box[0], box[1], box[2], box[3])
            append("</g>")
        }

        /** A picture in its box: a use of its one copy in [library], moved and scaled there. */
        private fun StringBuilder.image(href: String, x: Float, top: Float, w: Float, h: Float) {
            val id = pictures.getOrPut(href) { "p${pictures.size + 1}" }
            append("<use href=\"#").append(id).append("\" transform=\"translate(").append(n(x)).append(' ').append(n(top))
                .append(") scale(").append(n(w)).append(' ').append(n(h)).append(")\"/>")
        }

        private fun stroke(g: Float, width: Float, dash: Float?, round: Boolean): String = buildString {
            append(" stroke=\"").append(gray(g)).append("\" stroke-width=\"").append(n(width)).append('"')
            if (dash != null) append(" stroke-dasharray=\"").append(n(dash)).append(' ').append(n(dash)).append('"')
            if (round) append(" stroke-linecap=\"round\" stroke-linejoin=\"round\"")
        }

        private fun path(s: Shape): String = s.segs.joinToString(" ") { g ->
            when (g) {
                is Shape.Move -> "M${n(g.x)} ${n(g.y)}"
                is Shape.To -> "L${n(g.x)} ${n(g.y)}"
                is Shape.Curve -> "C${n(g.x1)} ${n(g.y1)} ${n(g.x2)} ${n(g.y2)} ${n(g.x)} ${n(g.y)}"
                Shape.Close -> "Z"
            }
        }
    }

    /** A number short: two places at most, no trailing zeros, never an exponent. */
    fun n(x: Float): String {
        val r = (x * 100).roundToInt()
        val neg = r < 0
        val a = if (neg) -r else r
        val whole = a / 100
        val frac = a % 100
        val tail = when {
            frac == 0 -> ""
            frac % 10 == 0 -> "." + (frac / 10)
            else -> "." + frac.toString().padStart(2, '0')
        }
        return (if (neg && a != 0) "-" else "") + whole + tail
    }
}

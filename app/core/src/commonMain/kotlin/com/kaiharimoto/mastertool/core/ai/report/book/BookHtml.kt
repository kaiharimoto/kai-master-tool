package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.math.roundToInt

/**
 * A book as one HTML page (Phase H, H.6; on the grid since 2026-12, `docs/guide/FORMAT.md`): the cover, the contents with a
 * link to every chapter and section, then each chapter and section in order, words as text a browser sets and searches,
 * pictures as the very [Drawing]s the app and the PDF paint, written out as SVG ([SvgInk]). One file — the fonts and the
 * card art inside it, each picture once — that opens in any browser, offline.
 *
 * On a phone it is [BookGrid.PHONE]'s column: body 16/24, a chapter's bar sticking to the top while it is read, pictures at
 * the six columns' width they were laid out for, never scaled down. At a desk the contents stand in a rail on columns 1–3 of
 * twelve, sticking as the page scrolls, and the reading column beside them. Every chapter, section and block has its id.
 */
object BookHtml {
    /** The width pictures are laid out to, in CSS pixels: the phone's six columns, drawn at their own size everywhere. */
    val COLUMN = BookGrid.PHONE.content

    /** A line's frames, two across: three of the phone's columns each. */
    val FRAME = BookGrid.PHONE.span(3)

    /**
     * The desk's reading column (six of twelve): at a desk a picture is laid out again at this width, so it fills the column
     * the words fill (the review, 2026-12). Only the vectors are doubled; every card's art stays one picture.
     */
    val DESK = BookGrid.DESK.span(6)

    /** A line's frames at a desk, two across the desk's column. */
    val DESK_FRAME = (DESK - BookGrid.DESK.gutter) / 2

    /**
     * [book] as HTML. [fonts] are the app's own (embedded, so the pictures' measured text sets as it was measured); [art] a
     * card's art by name as a `data:` address or a link, [hero] the cover's larger one.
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
        /** kai's card back as a `data:` address: a set card wears it at half opacity, in the page once. */
        back: String? = null,
        /** Which chapters the page carries: an export's kept ones ([GuideBook.kept]), as the PDF and the slides. */
        kept: (GuideBook.Chapter) -> Boolean = GuideBook::kept,
    ): String = buildString {
        @Suppress("NAME_SHADOWING") val book = GuideBook.forExport(book, kept)
        val bookArt = BookArt.of(faces, book, deck, kind, marks)
        val svg = SvgInk.Writer(faces.mono, art, hero, back)
        val words = Words(marks, svg)
        append("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">")
        append("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">")
        append("<meta name=\"generator\" content=\"Neue Master Tool\">")
        append("<title>").append(esc(book.title)).append(" · a guide</title><style>")
        // The book's one family: a figures' face handed in (an older caller's monospace) is left out, never embedded.
        fonts.filterKeys { it != Weight.MONO }.forEach { (w, bytes) ->
            append("@font-face{font-family:").append(SvgInk.family(w)).append(";font-weight:").append(SvgInk.weight(w))
                .append(";src:url(data:font/ttf;base64,").append(Base64.encode(bytes)).append(") format(\"truetype\")}")
        }
        append(STYLE).append("</style></head><body><div class=\"page\">")

        // The desk's rail: the contents again, sticking beside the column (hidden on a phone, where the cover has them).
        append("<nav class=\"rail\" aria-label=\"Contents\"><p class=\"micro\">").append(caps(book.title)).append("</p>")
        contents(book, words)
        append("</nav><main>")

        // The cover: the hub's art, the name, the big idea; then the contents, every chapter and section a link.
        BookPdf.hero(book)?.let { name -> (hero(name) ?: art(name))?.let { append("<img class=\"hero\" alt=\"").append(attr(name)).append("\" src=\"").append(attr(it)).append("\">") } }
        append("<p class=\"micro\">A deck guide</p><h1>").append(esc(book.title)).append("</h1>")
        if (book.subtitle.isNotBlank()) append("<p class=\"sub\">").append(esc(book.subtitle)).append("</p>")
        if (book.bigIdea.isNotBlank()) append("<p class=\"big\">").append(esc(book.bigIdea)).append("</p>")
        append("<nav class=\"contents\"><p class=\"micro\">Contents</p>")
        contents(book, words)
        append("</nav>")

        book.chapters.forEachIndexed { ci, c ->
            append("<section class=\"chapter\" id=\"").append(attr(c.id)).append("\">")
            // The phone's sticky bar: which chapter this is, while it is read.
            append("<div class=\"bar\"><span class=\"n\">").append(two(ci + 1)).append("</span>").append(esc(c.title)).append("</div>")
            append("<p class=\"micro\">Chapter</p><p class=\"cn\">").append(two(ci + 1)).append("</p>")
            append("<h2>").append(esc(c.title)).append("</h2>")
            if (c.summary.isNotBlank()) append("<p class=\"summary\">").append(esc(c.summary)).append("</p>")
            if (!c.written) {
                append("<p class=\"planned\">Not written yet. Ai writes it in its next writing session.</p></section>")
                return@forEachIndexed
            }
            c.sections.forEachIndexed { si, s ->
                append("<article id=\"").append(attr(s.id)).append("\"><p class=\"kicker\"><span>").append(two(ci + 1)).append('.').append(si + 1)
                    .append("</span> — ").append(caps(c.title)).append("</p>")
                // A head that names a matchup carries its deck's stack (FORMAT.md §3).
                if (s.blocks.firstOrNull() !is Block.Lesson) append("<h3>").append(words.html(marks.titled(s.title))).append("</h3>")
                s.blocks.forEach { b ->
                    if (b is Block.Unknown) return@forEach
                    // Every block a place (its id), and the person's marks (H.6): a highlighted block barred, their note boxed under it.
                    val mark = notes.of(b.id)
                    append("<div class=\"").append(if (mark?.highlight == true) "b hl" else "b").append('"')
                    if (b.id.isNotBlank()) append(" id=\"").append(attr(b.id)).append('"')
                    append('>')
                    block(b, bookArt, svg, words, s.title)
                    append("</div>")
                    mark?.note?.takeIf { it.isNotBlank() }?.let { append("<aside class=\"note\"><p class=\"micro\">Your note</p><p>").append(esc(it)).append("</p></aside>") }
                }
                append("</article>")
            }
            append("</section>")
        }
        if (book.sources.isNotEmpty() || updated.isNotBlank()) {
            append("<footer><p class=\"micro\">Sources</p>")
            book.sources.forEach { append("<p class=\"source\">").append(esc(it)).append("</p>") }
            if (updated.isNotBlank()) append("<p class=\"sub\">Updated ").append(esc(updated)).append("</p>")
            append("</footer>")
        }
        append("<p class=\"made\">Made with Neue Master Tool</p></main></div>")
        // Every card's picture, once: the drawings use it where they show the card.
        append(svg.library())
        append("</body></html>")
    }

    /** The contents as a list: chapters numbered, each a link, their sections under them. */
    private fun StringBuilder.contents(book: GuideBook, words: Words) {
        append("<ol>")
        book.chapters.forEachIndexed { ci, c ->
            append("<li><a href=\"#").append(attr(c.id)).append("\"><span class=\"n\">").append(two(ci + 1)).append("</span>").append(esc(c.title)).append("</a>")
            if (!c.written) append(" <span class=\"planned\">planned</span>")
            if (c.sections.isNotEmpty()) {
                append("<ol>")
                c.sections.forEach { s -> append("<li><a href=\"#").append(attr(s.id)).append("\">").append(words.titled(s.title)).append("</a></li>") }
                append("</ol>")
            }
            append("</li>")
        }
        append("</ol>")
    }

    private fun StringBuilder.block(b: Block, art: BookArt, svg: SvgInk.Writer, words: Words, head: String) {
        when (b) {
            is Block.Text -> {
                if (b.text.isBlank()) return
                append("<div class=\"text\">")
                if (b.label.isNotBlank()) append("<p class=\"label\">").append(caps(b.label)).append("</p>")
                b.text.split('\n').filter { it.isNotBlank() }.forEach { append("<p>").append(words.html(it)).append("</p>") }
                append("</div>")
            }
            is Block.Unknown -> Unit
            is Block.Line -> {
                both { w, cls -> art.drawings(b, w).forEach { append(svg.figure(it, cls)) } }
                if (b.frames && b.line.steps.isNotEmpty()) {
                    append("<p class=\"micro rule\">The board after each play</p>")
                    append("<div class=\"frames ph\">")
                    art.frames(b.line, FRAME).forEach { append(svg.figure(it.drawing)) }
                    append("</div><div class=\"frames dk\">")
                    art.frames(b.line, DESK_FRAME).forEach { append(svg.figure(it.drawing)) }
                    append("</div>")
                } else if (b.line.endBoard.isNotEmpty() || b.line.endSet.isNotEmpty()) {
                    val end = Block.Board(b.line.endBoard, b.line.endSet, "Ends on: " + (b.line.endBoard + b.line.endSet.map { "$it (set)" }).joinToString(", "))
                    append("<p class=\"micro\">Ends on</p>")
                    both { w, cls -> art.drawings(end, w).forEach { append(svg.figure(it, cls)) } }
                }
            }
            else -> both { w, cls -> art.drawings(b, w, head).forEach { append(svg.figure(it, cls)) } }
        }
    }

    /**
     * Words as HTML (2026-12): `**bold**` strong, and each `[[name]]` its name with its mark before it — a card's art or a
     * deck's stack used from the page's one copy of each picture, a term's symbol in ink — set on the line's capitals.
     */
    internal class Words(private val marks: BookMarks, private val svg: SvgInk.Writer) {
        private val name = Regex("""\[\[([^\]]+)]]""")
        private val bold = Regex("""\*\*(.+?)\*\*""")
        private val h = BookMarks.height(G.type.body.size)

        /** A head or a contents row: a matchup's deck marked, else the words escaped. */
        fun titled(title: String): String = marks.titled(title).let { if ("[[" in it) html(it) else esc(title) }

        fun html(text: String): String = buildString {
            var at = 0
            val terms = FirstMention()
            fun plain(t: String) = append(bold.replace(esc(t)) { "<strong>${it.groupValues[1]}</strong>" }.replace("**", ""))
            name.findAll(text).forEach { m ->
                plain(text.substring(at, m.range.first))
                val n = m.groupValues[1]
                val mark = terms.keep(marks.resolve(n))
                if (mark != null) append("<span class=\"named\">").append(svg.mark(BookMarks.drawing(mark, h))).append(esc(n)).append("</span>")
                else append(esc(n))
                at = m.range.last + 1
            }
            plain(text.substring(at))
        }
    }

    /** A picture laid out twice: at the phone's column (class `ph`) and the desk's (`dk`); the page shows the one that fits. */
    private inline fun both(draw: (Float, String) -> Unit) {
        draw(COLUMN, "ph")
        draw(DESK, "dk")
    }

    /** Words set in micro caps by the page's style, escaped — but Ai's name kept as it is written, never in capitals. */
    private fun caps(s: String): String = esc(s).replace(Regex("""\bAi\b"""), "<span class=\"ai\">Ai</span>")

    internal fun esc(s: String): String = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    internal fun attr(s: String): String = esc(s).replace("\"", "&quot;")

    private val G = BookGrid.PHONE
    private val D = BookGrid.DESK
    private fun px(v: Float) = "${SvgInk.n(v)}px"
    private fun type(t: BookGrid.Type) = "font-size:${px(t.size)};line-height:${px(t.lead)}"

    /**
     * The book's look: Master UI's paper and ink, the app's own faces, on the grid — the phone's column, and at a desk
     * ([D]'s twelve columns from 1024 px) the rail on columns 1–3 and the reading column on 4–9.
     */
    private val STYLE = """
        :root{color-scheme:light}
        *{box-sizing:border-box}
        body{margin:0;background:#fff;color:#111;font-family:${SvgInk.family(Weight.REGULAR)},system-ui,sans-serif;${type(G.type.body)}}
        .page{max-width:${px(COLUMN + 2 * G.margin)};margin:0 auto;padding:0 ${px(G.margin)} ${px(6 * G.unit)}}
        main{min-width:0}
        .rail{display:none}
        p{margin:0 0 ${px(G.unit)}}
        .hero{display:block;width:calc(100% + ${px(2 * G.margin)});margin:0 -${px(G.margin)};height:${px(41 * G.unit)};object-fit:cover;border-bottom:4px solid #111}
        h1{font-weight:700;${type(G.type.display)};letter-spacing:-0.025em;margin:${px(G.unit)} 0 ${px(2 * G.unit)}}
        h2{font-weight:700;${type(G.type.chapter)};letter-spacing:-0.02em;margin:${px(G.unit)} 0 ${px(2 * G.unit)}}
        h3{font-weight:700;${type(G.type.head)};margin:0 0 ${px(2 * G.unit)}}
        .micro{font-family:${SvgInk.family(Weight.REGULAR)},sans-serif;${type(G.type.micro)};letter-spacing:0.08em;text-transform:uppercase;color:#737373;margin:${px(3 * G.unit)} 0 ${px(G.unit)}}
        .sub{font-family:${SvgInk.family(Weight.MONO)},sans-serif;font-variant-numeric:tabular-nums;${type(G.type.caption)};color:#737373}
        .big{font-weight:500;${type(G.type.head)}}
        nav ol{list-style:none;padding:0;margin:0}
        nav a{color:inherit;text-decoration:none}
        nav a:hover{text-decoration:underline}
        .contents{border-top:1px solid #111;margin-top:${px(3 * G.unit)}}
        .contents>ol>li{margin:${px(G.unit)} 0;font-weight:500;${type(G.type.head)}}
        .contents ol ol li{font-weight:400;${type(G.type.caption)};color:#444;margin:0 0 0 ${px(G.column + G.gutter)}}
        .n{display:inline-block;width:${px(G.column + G.gutter)};font-family:${SvgInk.family(Weight.MONO)},sans-serif;font-variant-numeric:tabular-nums;font-weight:400}
        .planned{color:#737373;${type(G.type.caption)}}
        .chapter{border-top:4px solid #111;margin-top:${px(8 * G.unit)}}
        .bar{position:sticky;top:0;z-index:1;background:#fff;border-bottom:1px solid #ddd;font-weight:500;${type(G.type.caption)};padding:${px(G.unit)} 0;margin:0 0 ${px(2 * G.unit)};white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
        .cn{font-family:${SvgInk.family(Weight.MONO)},sans-serif;font-variant-numeric:tabular-nums;${type(G.type.display)};letter-spacing:-0.035em;margin:0}
        .summary{font-weight:500;${type(G.type.head)};color:#444}
        article{border-top:1px solid #ddd;margin-top:${px(4 * G.unit)};padding-top:${px(G.unit)}}
        .kicker{font-family:${SvgInk.family(Weight.REGULAR)},sans-serif;${type(G.type.micro)};letter-spacing:0.08em;text-transform:uppercase;color:#737373;margin:0 0 ${px(G.unit)}}
        .kicker span{font-family:${SvgInk.family(Weight.MONO)},sans-serif;font-variant-numeric:tabular-nums;color:#111}
        .b{margin:${px(2 * G.unit)} 0;scroll-margin-top:${px(6 * G.unit)}}
        .text p{margin:0 0 ${px(G.unit)}}
        .label{${type(G.type.micro)};letter-spacing:0.08em;text-transform:uppercase}
        .named{white-space:nowrap}
        .ai{text-transform:none}
        .mk{display:inline-block;vertical-align:-0.2em;margin-right:0.25em}
        figure{margin:${px(G.unit)} 0}
        figure svg{display:block;max-width:100%;height:auto}
        .frames{display:grid;grid-template-columns:repeat(2,${px(FRAME)});gap:${px(2 * G.unit)} ${px(G.gutter)}}
        .frames figure{margin:0}
        .rule{border-top:2px solid #111;padding-top:${px(G.unit)}}
        footer{border-top:1px solid #ddd;margin-top:${px(6 * G.unit)}}
        .source{${type(G.type.caption)};color:#444}
        .made{${type(G.type.micro)};color:#737373;margin-top:${px(4 * G.unit)}}
        .hl{border-left:3px solid #111;padding-left:${px(G.margin - 3)};margin-left:-${px(G.margin)}}
        .note{border:1px solid #111;padding:0 ${px(G.unit)} ${px(G.unit)};margin:${px(G.unit)} 0 ${px(2 * G.unit)}}
        .note .micro{margin-top:${px(G.unit)}}
        @media (max-width:${px(COLUMN + 2 * G.margin - 1)}){.frames{grid-template-columns:1fr 1fr}}
        .dk{display:none}
        @media (min-width:1024px){
        .page{display:grid;grid-template-columns:repeat(12,minmax(0,1fr));column-gap:${px(D.gutter)};max-width:${px(D.width)};padding:0 ${px(D.margin)} ${px(6 * D.unit)}}
        .rail{display:block;grid-column:1/4;position:sticky;top:0;align-self:start;max-height:100vh;overflow:auto;padding:${px(4 * D.unit)} 0}
        .rail>ol>li{margin:${px(D.unit)} 0;font-weight:500;${type(D.type.caption)}}
        .rail ol ol li{font-weight:400;${type(D.type.caption)};color:#444;margin-left:${px(4 * D.unit)}}
        .rail .n{width:${px(4 * D.unit)}}
        main{grid-column:4/10}
        .ph{display:none}
        figure.dk{display:block}
        .frames.dk{display:grid;grid-template-columns:repeat(2,${px(DESK_FRAME)});gap:${px(2 * D.unit)} ${px(D.gutter)}}
        .bar{display:none}
        .hero{width:100%;margin:0}
        .hl{margin-left:-${px(D.gutter)};padding-left:${px(D.gutter - 3)}}
        }
    """.trimIndent().replace("\n", "")
}

/** A [Drawing] written out as SVG (H.6): the same marks the app and the PDF paint, for a browser. */
object SvgInk {
    /** The book's one family for every face (2026-12): figures are its own, tabular where the font has them. */
    fun family(@Suppress("UNUSED_PARAMETER") w: Weight): String = "BookSans"

    fun weight(w: Weight): Int = when (w) {
        Weight.REGULAR, Weight.MONO -> 400
        Weight.MEDIUM -> 500
        Weight.BOLD -> 700
    }

    /** A grey level, 0 ink to 1 paper, as a colour. */
    fun gray(g: Float): String {
        val v = (g.coerceIn(0f, 1f) * 255).roundToInt()
        val h = v.toString(16).padStart(2, '0')
        return "#$h$h$h"
    }

    /**
     * Writes drawings for one document: [mono] measures a missing card's name as the PDF does, [art] and [hero] give each
     * card's picture by name; clip paths are numbered across the whole document so they never collide.
     */
    class Writer(private val mono: Face, private val art: (String) -> String?, private val hero: (String) -> String? = art, private val back: String? = null) {
        private var clips = 0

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

        /** [d] as an SVG in a figure, drawn at its own width; [cls] says which layout it is for (`ph`, `dk`). */
        fun figure(d: Drawing, cls: String? = null): String = (if (cls == null) "<figure>" else "<figure class=\"$cls\">") + svg(d) + "</figure>"

        /** A mark beside a name in the words ([BookMarks.drawing]): an SVG set in the line. */
        fun mark(d: Drawing): String = svg(d, "mk")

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
                    is Drawing.Tag -> Unit
                }
            }
        }

        private fun StringBuilder.text(w: Weight, size: Float, x: Float, baseline: Float, text: String, g: Float, tracking: Float) {
            append("<text x=\"").append(n(x)).append("\" y=\"").append(n(baseline)).append("\" font-family=\"").append(family(w))
                .append("\" font-weight=\"").append(weight(w)).append("\" font-size=\"").append(n(size)).append('"')
            if (tracking != 0f) append(" letter-spacing=\"").append(n(tracking)).append('"')
            if (w == Weight.MONO) append(" style=\"font-variant-numeric:tabular-nums\"")
            append(" fill=\"").append(gray(g)).append("\" xml:space=\"preserve\">").append(BookHtml.esc(text)).append("</text>")
        }

        /** A card's art filling its box; with none, a quiet box with its name, as the PDF draws it. */
        private fun StringBuilder.card(o: Drawing.Card) {
            val picture = art(o.name)
            if (picture != null) {
                image(picture, o.x, o.top, o.w, o.h)
                return
            }
            append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w)).append("\" height=\"").append(n(o.h))
                .append("\" fill=\"").append(gray(0.95f)).append("\"/>")
            Pen.placeholder(o.name, { s -> mono.width(s, Pen.PLACEHOLDER) }, o.w, o.h).forEachIndexed { i, l ->
                text(Weight.MONO, Pen.PLACEHOLDER, o.x + 3, o.top + 13 + i * 13, l, 0.55f, 0f)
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

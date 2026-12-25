package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi
import kotlin.math.roundToInt

/**
 * A book as one HTML page (Phase H, H.6; frame A since 2026-12, `docs/guide/FORMAT.md` §2): the guide's scroll, laid out
 * twice — on the phone's grid ([BookGrid.PHONE], the 352 column) and on the desk's ([BookGrid.DESK], the slides' six word
 * columns, 704) — and the window shows one (kai, 4 Dec: "the layout should accommodate both"). Every piece is [BookFlow]'s
 * [Drawing], written out as SVG ([SvgInk]) — the very words and cards the PDF and the app draw, set in the book's family,
 * which the page carries — spaced by the same whole lines. One file, each picture once whichever layout draws it, offline.
 *
 * Under 400 px the phone's page scales as one unit, so nothing scrolls sideways and a link stays on its words. The sticky
 * head's chapter name opens the contents over the page; from 1232 px the contents stand in a rail in the slides' columns
 * 1–3, the current chapter's sections under it. Without a script the page still reads, the contents on the cover. The
 * phone's ids are the book's; the desk's carry [DESK_ID].
 */
object BookHtml {
    val G = BookGrid.PHONE

    /** The width every phone piece is laid out to, in CSS pixels at 400 px and wider: the phone's six columns. */
    val COLUMN = G.content

    /** The desk's: its six columns of 104. */
    val DESK_COLUMN = BookGrid.DESK.content

    /** The window width from which the desk's layout shows, and from which the rail stands beside it. */
    const val DESK_FROM = 800
    const val RAIL_FROM = 1232

    /**
     * The window width from which the wide desk shows (kai's board B, 2026-12-08): the rail ([WIDE_RAIL] and [WIDE_GAP]) and
     * the wide desk's ten columns, the margin beside the words — centred, so 1920 leaves board B's 208 either side.
     */
    const val WIDE_FROM = 1600
    const val WIDE_RAIL = 256
    const val WIDE_GAP = 64

    /** What a wide desk layout's id starts with. */
    const val WIDE_ID = "w-"

    /** One layout of the page: its class, its grid and its scroll, the prefix its ids carry, and whether a rail stands beside it. */
    private class Lay(val name: String, val grid: BookGrid, val scroll: BookFlow.Scroll, val pre: String, val rail: Boolean)

    private val LAYS = listOf(
        Lay("phone", BookGrid.PHONE, BookFlow.Scroll.PHONE, "", rail = false),
        Lay("desk", BookGrid.DESK, BookFlow.Scroll.DESK, DESK_ID, rail = true),
        Lay("wide", BookGrid.DESK, BookFlow.Scroll.WIDE, WIDE_ID, rail = true),
    )

    /**
     * The word in the sticky head's folio and over the contents (kai, 4 Dec: "no way to jump between sections on mobile"):
     * the head is the button that opens them, and says so.
     */
    const val CONTENTS = "Contents"

    /** What a desk layout's id starts with, the phone's being the book's own. */
    const val DESK_ID = "d-"

    /**
     * [book] as HTML. [fonts] are the book's family (regular and medium), embedded so the words set as they were measured;
     * [fallback] the faces for what the family lacks (§10), embedded only when the page needs one. [art] a card's art by
     * name as a `data:` address or a link, [hero] the cover's larger one. [extra] and [side] the Extra and Side Decks by name,
     * every copy, when the deck is known: the deck list shows them.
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
        extra: List<String>? = null,
        side: List<String>? = null,
        links: GuideCardLinks? = null,
        cardCss: String = "",
        cardJs: String = "",
    ): String {
        @Suppress("NAME_SHADOWING") val book = GuideBook.forExport(book, kept)
        val svg = SvgInk.Writer(faces, art, hero, back, links)
        val body = StringBuilder()
        LAYS.forEach { lay ->
            val grid = lay.grid
            val pre = lay.pre
            val flow = BookFlow.of(faces, book, deck, kind, marks, grid, extra = extra, side = side, scroll = lay.scroll)
            val toc = "toc-${lay.name}"
            body.append("<div class=\"lay ").append(lay.name).append("\">")
            body.append("<div class=\"page\">")
            if (lay.rail) body.append("<nav class=\"rail\" aria-label=\"Contents\">").append(list(book, pre)).append("</nav>")
            body.append("<main>")
            Scroll(body, flow, svg, notes, grid, pre, toc, phone = lay.name == "phone").run {
                cover()
                book.chapters.forEachIndexed { ci, c -> chapter(ci, c) }
                // The glossary at the back (TEXTBOOK.md §3.9), where the contents' last line goes.
                flow.glossary().takeIf { it.isNotEmpty() }?.let { items ->
                    body.append("<section class=\"back\" id=\"").append(attr(pre + BookFlow.GLOSSARY)).append("\">")
                    line = 1
                    items.forEach { item(it) }
                    body.append("</section>")
                }
                if (book.sources.isNotEmpty() || updated.isNotBlank()) {
                    body.append("<footer>")
                    line = 1
                    // A guide with none has the day it was updated here alone (B167).
                    if (book.sources.isNotEmpty()) item(BookFlow.Item(listOf(flow.labelPiece("Sources")), BookFlow.Gap.NONE))
                    book.sources.forEach { item(BookFlow.Item(listOf(flow.wordsPiece(it)), BookFlow.Gap.NONE)) }
                    if (updated.isNotBlank()) item(BookFlow.Item(listOf(flow.labelPiece("Updated $updated")), BookFlow.Gap.LINE))
                    body.append("</footer>")
                }
                body.append(GuideMethodologyHtml.section(book, pre))
            }
            body.append("</main></div>")
            // The contents over the page, opened from the head's chapter name: chapters and their sections, a tap to jump.
            if (book.chapters.isNotEmpty()) {
                body.append("<div class=\"toc\" id=\"").append(toc).append("\" role=\"dialog\" aria-label=\"Contents\" hidden><div class=\"page\">")
                // Its label and a word to close it, on one line (a tap anywhere off a link closes it too, and Esc).
                body.append("<p class=\"lab\"><span>").append(CONTENTS).append("</span><button type=\"button\" class=\"x\">Close</button></p>")
                    .append(list(book, pre)).append("</div></div>")
            }
            body.append("</div>")
        }
        return buildString {
            append("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">")
            append("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">")
            append("<meta name=\"generator\" content=\"Neue Master Tool\">")
            append("<title>").append(esc(book.title)).append(" · a guide</title><style>")
            // The book's one family, Regular and Medium; a figures' face handed in (an older caller's monospace) is left out.
            fonts.filterKeys { it == Weight.REGULAR || it == Weight.MEDIUM }.forEach { (w, bytes) -> face(SvgInk.FAMILY, w, bytes) }
            if (svg.fellBack) fallback.filterKeys { it == Weight.REGULAR || it == Weight.MEDIUM }.forEach { (w, bytes) -> face(SvgInk.FALLBACK, w, bytes) }
            append(STYLE).append(cardCss).append("</style></head><body>")
            append(body)
            append("<script>").append(SCRIPT).append("</script>")
            // Every card's picture, once: the drawings of both layouts use it where they show the card.
            append(svg.library())
            if (links != null) append("<script>").append(cardJs).append("</script>")
            append("</body></html>")
        }
    }

    @OptIn(ExperimentalEncodingApi::class)
    private fun StringBuilder.face(family: String, w: Weight, bytes: ByteArray) {
        append("@font-face{font-family:").append(family).append(";font-weight:").append(SvgInk.weight(w))
            .append(";src:url(data:font/ttf;base64,").append(Base64.encode(bytes)).append(") format(\"truetype\")}")
    }

    /**
     * The contents as words a reader can jump from (§2: set like the cover's contents, at these sizes, no rule): each chapter
     * its number in Medium in column 1 and its title at column 2, its sections under it at column 2. In the rail only the
     * current chapter's sections show once the script runs, and the current chapter and section are set in Medium.
     */
    private fun list(book: GuideBook, pre: String): String = buildString {
        append("<ol class=\"lst\">")
        book.chapters.forEachIndexed { i, c ->
            append("<li>")
            if (c.part.isNotBlank() && c.part != book.chapters.getOrNull(i - 1)?.part) {
                append("<div class=\"guide-part\">").append(esc(c.part)).append("</div>")
            }
            append("<a href=\"#").append(attr(pre + c.id)).append("\"><span class=\"n\">").append(two(i + 1)).append("</span><span class=\"t\">")
                .append(esc(Pen.clean(c.title))).append("</span></a>")
            if (c.sections.isNotEmpty()) {
                append("<ol>")
                c.sections.forEach { s -> append("<li><a href=\"#").append(attr(pre + s.id)).append("\">").append(esc(Pen.clean(s.title))).append("</a></li>") }
                append("</ol>")
            }
            append("</li>")
        }
        append("</ol>")
        append(GuideMethodologyHtml.link(book, pre))
    }

    /** The scroll being written on [grid]: each item's pieces as figures, spaced by whole lines from the section's start. */
    private class Scroll(
        val out: StringBuilder, val flow: BookFlow, val svg: SvgInk.Writer, val notes: BookNotes,
        val grid: BookGrid, val pre: String, val toc: String, val phone: Boolean,
    ) {
        /** The first free line since the section began, from 1: where the next field is. */
        var line = 1

        fun piece(p: BookFlow.Piece, before: Int = 0, links: Boolean = false, id: String? = null, wide: Boolean = false) {
            out.append("<figure")
            if (wide) out.append(" class=\"w\"")
            if (id != null) out.append(" id=\"").append(attr(pre + id)).append('"')
            if (before > 0) out.append(" style=\"--b:").append(before).append('"')
            out.append('>')
            val refs = p.drawing.tags().filter { it.tag.startsWith("link:") }
            if (!links && refs.isNotEmpty()) {
                // A reference in the words is a link to where it goes, laid over its words by share of the drawing (§3.9).
                out.append("<div class=\"links\">")
                refs.forEach { t ->
                    out.append("<a href=\"#").append(attr(pre + t.tag.removePrefix("link:"))).append("\" style=\"top:").append(pct(t.top, p.drawing.height))
                        .append(";height:").append(pct(t.h, p.drawing.height)).append(";left:").append(pct(t.x, p.drawing.width))
                        .append(";width:").append(pct(t.w, p.drawing.width)).append(";right:auto\"></a>")
                }
                out.append(svg.svg(p.drawing)).append("</div>")
            } else if (links) {
                // A contents line is a link to its chapter: the drawing under transparent anchors on its lines, placed by
                // share of the drawing's height so they stay on their words however the drawing is scaled.
                out.append("<div class=\"links\">")
                p.drawing.tags().filter { it.tag.startsWith("chapter:") }.forEach { t ->
                    out.append("<a href=\"#").append(attr(pre + t.tag.removePrefix("chapter:"))).append("\" style=\"top:").append(pct(t.top, p.drawing.height))
                        .append(";height:").append(pct(t.h, p.drawing.height)).append("\" aria-label=\"").append(attr(chapterTitle(t.tag))).append("\"></a>")
                }
                out.append(svg.svg(p.drawing, interactive = false)).append("</div>")
            } else out.append(svg.svg(p.drawing))
            out.append("</figure>")
        }

        private fun pct(v: Float, of: Float): String = if (of <= 0f) "0" else SvgInk.n(v / of * 100f) + "%"

        private fun chapterTitle(tag: String): String = flow.book.chapters.firstOrNull { "chapter:${it.id}" == tag }?.title.orEmpty()

        fun item(i: BookFlow.Item) {
            val before = flow.gapLines(i.gap, line)
            val side = i.side
            if (side == null) {
                i.pieces.forEachIndexed { k, p ->
                    piece(p, if (k == 0) before else 0, id = if (k == 0 && i.id.isNotBlank()) i.id else null, wide = i.wide)
                    line += (if (k == 0) before else 0) + p.lines
                }
                return
            }
            // The wide desk's margin (board B): the item and what stands beside it, one row, its top on the item's first line.
            out.append("<div class=\"r\"")
            if (before > 0) out.append(" style=\"--b:").append(before).append('"')
            out.append("><div class=\"m\">")
            i.pieces.forEachIndexed { k, p -> piece(p, id = if (k == 0 && i.id.isNotBlank()) i.id else null, wide = i.wide) }
            out.append("</div><aside>")
            side.pieces.forEachIndexed { k, p -> piece(p, id = if (k == 0 && side.id.isNotBlank()) side.id else null) }
            out.append("</aside></div>")
            line += before + maxOf(i.lines, side.lines)
        }

        fun cover() {
            line = 1
            out.append("<header class=\"cover\">")
            piece(flow.coverHead())
            val top = flow.coverTop(BookPdf.hero(flow.book))
            piece(top, 1)
            line = 1 + top.lines
            flow.coverFigure()?.let { f ->
                // The phone's figure on line 11 (§8). On the desk a line under the art: its square is a third of a line taller
                // than a field of nine, and the next field left ten empty lines under it.
                val at = if (phone) maxOf(11, grid.nextField(line + 1)) else line + 1
                piece(f, at - line)
                line = at + f.lines
            }
            if (flow.book.chapters.isNotEmpty()) {
                out.append("<nav class=\"contents\" aria-label=\"Contents\">")
                piece(flow.contents(flow.book.chapters, flow.back { "" }) { "" }, 2, links = true)
                out.append(GuideMethodologyHtml.link(flow.book, pre))
                out.append("</nav>")
            }
            out.append("</header>")
        }

        fun chapter(ci: Int, c: GuideBook.Chapter) {
            val ch = flow.chapter(ci, c)
            out.append("<section class=\"chapter\" id=\"").append(attr(pre + c.id)).append('"')
            if (svg.indexed) out.append(" data-title=\"").append(attr(Pen.clean(c.title))).append('"')
            out.append('>')
            line = 1
            out.append("<div class=\"opener\">")
            ch.opener.forEach { item(it) }
            out.append("</div>")
            // The head sticking to the top while the chapter is read: its number and name, shown only once the opener has
            // gone under it (§8: an opener's own head is its folio), so the two never stand together. The name is a
            // button that opens the contents over the page.
            out.append("<div class=\"head\"><div class=\"bar\"><button type=\"button\" class=\"tocb\" aria-expanded=\"false\" aria-controls=\"")
                .append(toc).append("\" aria-label=\"").append(attr("${two(ci + 1)} ${Pen.clean(c.title)}: contents")).append("\">")
                .append(svg.svg(flow.runningHead(ci + 1, c.title, CONTENTS).drawing, interactive = false)).append("</button></div></div>")
            ch.sections.forEach { s ->
                out.append("<article id=\"").append(attr(pre + s.id)).append('"')
                if (svg.indexed) c.sections.firstOrNull { it.id == s.id }?.let {
                    out.append(" data-title=\"").append(attr(Pen.clean(it.title))).append('"')
                }
                out.append('>')
                line = 1
                s.items.forEach { i -> marked(i).forEach { item(it) } }
                out.append("</article>")
            }
            out.append("</section>")
        }

        /** The person's marks on an item's block (H.6): "Highlighted" above it, "Your note" and their words under it. */
        private fun marked(given: BookFlow.Item): List<BookFlow.Item> {
            val item = given.side?.let { s -> given.beside(sideMarked(s)) } ?: given
            val mark = item.id.takeIf { it.isNotBlank() && item.block?.id == it }?.let { notes.of(it) } ?: return listOf(item)
            val out = mutableListOf<BookFlow.Item>()
            if (mark.highlight) {
                out += BookFlow.Item(listOf(flow.labelPiece("Highlighted")), item.gap)
                out += BookFlow.Item(item.pieces, BookFlow.Gap.NONE, item.block, item.id, item.wide, item.side)
            } else out += item
            mark.note?.takeIf { it.isNotBlank() }?.let { n -> out += BookFlow.Item(listOf(flow.labelPiece("Your note"), flow.wordsPiece(n, body = true)), BookFlow.Gap.LINE) }
            return out
        }

        /** A margin piece with the person's marks on its block, in the margin's own columns: Highlighted over it, their note under. */
        private fun sideMarked(s: BookFlow.Item): BookFlow.Item {
            val m = flow.margin ?: return s
            val mark = s.block?.id?.takeIf { it == s.id }?.let { notes.of(it) } ?: return s
            val note = mark.note?.takeIf { it.isNotBlank() }
            val pieces = (if (mark.highlight) listOf(m.labelPiece("Highlighted", 1)) else emptyList()) + s.pieces +
                (if (note != null) listOf(m.labelPiece("Your note", 1), m.wordsPiece(note, 1, body = true)) else emptyList())
            return BookFlow.Item(pieces, s.gap, s.block, s.id)
        }
    }

    /**
     * The page's script, small: a chapter's head shows once its opener has scrolled above the window's top edge; its name
     * opens the contents over the page (a tap on a line jumps and closes, Esc or a tap off a line closes); the desk's rail
     * marks the chapter and section being read; and an address made in one layout finds its place in the other.
     */
    private val SCRIPT = "(function(){var D=document,R=D.documentElement;R.classList.add('js');" +
        // A head is on while its opener is above the window's top: read on every scroll, since a jump from the contents
        // past an opener never crosses it (an IntersectionObserver left the head hidden after a jump, 4 Dec). It goes as its
        // chapter's last line leaves the window: a jump puts the next opener under where it stands, and it would name the
        // chapter before over it (B166).
        "var chs=[].slice.call(D.querySelectorAll('.chapter')).map(function(c){return[c.querySelector('.opener'),c.querySelector('.head'),c]}).filter(function(p){return p[0]&&p[1]});" +
        "function heads(){chs.forEach(function(p){p[1].classList.toggle('on',p[0].getBoundingClientRect().bottom<=0&&p[2].getBoundingClientRect().bottom>0)})}" +
        "var open=null,from=null;function shut(back){if(!open)return;open.hidden=true;D.body.style.overflow='';" +
        "D.querySelectorAll('.tocb').forEach(function(b){b.setAttribute('aria-expanded','false')});if(back&&from)from.focus({preventScroll:true});open=null}" +
        "D.querySelectorAll('.tocb').forEach(function(b){b.addEventListener('click',function(){if(open){shut(true);return}" +
        "var t=D.getElementById(b.getAttribute('aria-controls'));if(!t)return;t.hidden=false;open=t;from=b;D.body.style.overflow='hidden';" +
        "b.setAttribute('aria-expanded','true');var a=t.querySelector('a');if(a)a.focus({preventScroll:true})})});" +
        "D.querySelectorAll('.toc').forEach(function(t){t.addEventListener('click',function(e){shut(!e.target.closest('a'))})});" +
        "D.addEventListener('keydown',function(e){if(e.key==='Escape')shut(true)});" +
        "function shown(el){return el&&el.offsetParent!==null}" +
        // Each layout's rail with the chapters and sections it marks: the one shown tracks the reading.
        "var rails=[].slice.call(D.querySelectorAll('.rail')).map(function(r){var l=r.closest('.lay');return[r,[].slice.call(l.querySelectorAll('.chapter,article'))]}),last=null;" +
        "function track(){var p=rails.filter(function(q){return shown(q[0])})[0];if(!p)return;var rail=p[0],cur=null;p[1].forEach(function(m){if(m.getBoundingClientRect().top<120)cur=m});" +
        "if(cur===last)return;last=cur;rail.querySelectorAll('.cur').forEach(function(x){x.classList.remove('cur')});if(!cur)return;" +
        "var ch=cur.closest('.chapter');[ch,cur].forEach(function(m){var a=m&&rail.querySelector('a[href=\"#'+m.id+'\"]');if(a){a.classList.add('cur');if(m===ch)a.parentNode.classList.add('cur')}})}" +
        "var ticking=false;addEventListener('scroll',function(){if(!ticking){ticking=true;requestAnimationFrame(function(){ticking=false;heads();track()})}},{passive:true});addEventListener('resize',function(){heads();track()});heads();track();" +
        "function find(){var h=decodeURIComponent(location.hash.slice(1));if(!h)return;var el=D.getElementById(h);if(shown(el))return;" +
        "var b=h.indexOf('${DESK_ID}')===0?h.slice(${DESK_ID.length}):h.indexOf('${WIDE_ID}')===0?h.slice(${WIDE_ID.length}):h;" +
        "['','${DESK_ID}','${WIDE_ID}'].some(function(x){var o=D.getElementById(x+b);if(shown(o)){o.scrollIntoView();return true}return false})}" +
        "addEventListener('hashchange',find);addEventListener('load',find)})()"

    internal fun esc(s: String): String = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

    internal fun attr(s: String): String = esc(s).replace("\"", "&quot;")

    private fun n(v: Float) = SvgInk.n(v)

    /** [v] points of [grid] as CSS: scaled by the layout's unit, a pixel wherever the page is wide enough. */
    private fun u(v: Float) = "calc(${n(v)}*var(--u))"

    /**
     * A layout's rules, its lengths in [grid]'s points, under the class [name]: a chapter four lines under the last, a
     * section two (kai's board B, 2026-12-08).
     */
    private fun layout(grid: BookGrid, name: String = grid.name): String {
        val l = BookGrid.LINE
        val m = grid.margin
        return """
            .$name .page{width:${u(grid.width)};max-width:100%;margin:0 auto;padding:0 ${u(m)} ${u(6 * l)}}
            .$name figure{margin:calc(var(--b,0)*${n(l)}*var(--u)) 0 0}
            .$name .cover{padding-top:${u(grid.headLine)}}
            .$name .chapter{margin-top:${u(4 * l)}}
            .$name article{margin-top:${u(2 * l)}}
            .$name .head .bar{left:${u(-m)};right:${u(-m)};padding:${u(grid.headLine)} ${u(m)} ${u(l)}}
            .$name .chapter,.$name article,.$name figure[id]{scroll-margin-top:${u(3 * l)}}
            .$name footer{margin-top:${u(4 * l)}}
            .$name .lst{--c:${u(grid.column + grid.gutter)}}
            .$name .toc .page{padding-top:${u(grid.headLine)}}
        """.trimIndent()
    }

    /**
     * The page: paper and ink. Under [DESK_FROM] the phone's layout, its unit a pixel down to 400 px and shrinking with the
     * window below; from there the desk's, and from [RAIL_FROM] the desk's with the contents in a rail in the slides' columns
     * 1–3 and the flow in 5–10. Nothing is drawn but the pieces and words: no rules, borders or tints (§5).
     */
    private val STYLE = run {
        val l = BookGrid.LINE
        val s = BookGrid.SLIDES
        val rail = s.span(3)
        // The wide desk (board B): its ten columns, the rail and its gap beside them.
        val w = BookGrid.WIDE
        val main = w.content
        """
        :root{color-scheme:light;${BookVisuals.Palette.ROLES.joinToString(";") { "--v-$it:${BookVisuals.Palette.hex(BookVisuals.Palette.light(it))}" }}}
        *{box-sizing:border-box}
        [hidden]{display:none!important}
        body{margin:0;background:#fff;color:#000;font-family:${SvgInk.FAMILY},${SvgInk.FALLBACK},sans-serif}
        .phone{--u:min(1px,calc(100vw / ${n(G.width)}))}
        .desk{--u:1px;display:none}
        .wide{--u:1px;display:none}
        main{min-width:0}
        figure svg,.tocb svg{display:block;width:100%;height:auto;overflow:visible}
        svg text{text-rendering:geometricPrecision}
        .links{position:relative}
        .links a{position:absolute;left:0;right:0;display:block}
        .rail{display:none}
        .head{position:sticky;top:0;height:0;z-index:1}
        .head .bar{position:absolute;top:0;background:#fff;visibility:hidden}
        .head.on .bar{visibility:visible}
        .tocb{display:block;width:100%;margin:0;padding:0;border:0;background:none;color:inherit;font:inherit;text-align:left;cursor:pointer}
        .toc{position:fixed;inset:0;z-index:2;background:#fff;overflow:auto;overscroll-behavior:contain}
        .lst,.lst ol{list-style:none;margin:0;padding:0}
        .guide-part{font-size:.9em;font-weight:500;opacity:.76;padding:.9em 0 .6em}
        .lst,.rail .lst{font-size:${u(16f)};line-height:${u(l)}}
        .lst>li+li{margin-top:${u(l)}}
        .lst a{display:block;color:#000;text-decoration:none}
        .lst>li>a{display:grid;grid-template-columns:var(--c) 1fr}
        .lst ol a{padding-left:var(--c)}
        .lst .n,.lst a.cur,.lst li.cur>a .t{font-weight:500}
        .lab{display:flex;justify-content:space-between;margin:0 0 ${u(l)};font-size:${u(12f)};line-height:${u(l)};font-weight:500}
        .lab .x{margin:0;padding:0;border:0;background:none;color:inherit;font:inherit;line-height:inherit;cursor:pointer}
        a:focus-visible,.tocb:focus-visible,.lab .x:focus-visible{outline:2px solid #000;outline-offset:2px}
        ${layout(BookGrid.PHONE)}
        ${layout(BookGrid.DESK)}
        ${layout(BookGrid.DESK, "wide")}
        @media (min-width:${DESK_FROM}px){.phone{display:none}.desk{display:block}}
        @media (min-width:${RAIL_FROM}px){
        .desk>.page{display:grid;grid-template-columns:${n(rail)}px ${n(DESK_COLUMN)}px;column-gap:${n(s.col(5) - rail)}px;width:${n(s.width)}px;padding:0 ${n(s.margin)}px ${n(6 * l)}px}
        .rail{display:block;position:sticky;top:0;align-self:start;max-height:100vh;overflow:auto;padding:${n(BookGrid.DESK.top)}px 0 ${n(2 * l)}px}
        .desk .rail .lst{--c:${n(s.column + s.gutter)}px}
        .js .rail .lst>li:not(.cur) ol{display:none}
        .desk .contents{display:none}
        }
        @media (min-width:${WIDE_FROM}px){
        .desk{display:none}.wide{display:block}
        .wide>.page{display:grid;grid-template-columns:${WIDE_RAIL}px ${n(main)}px;column-gap:${WIDE_GAP}px;width:${WIDE_FROM}px;max-width:none;padding:0 ${n(w.margin)}px ${n(6 * l)}px}
        .wide .rail{display:block;position:sticky;top:0;align-self:start;max-height:100vh;overflow:auto;padding:${n(BookGrid.DESK.top)}px 0 ${n(2 * l)}px}
        .wide .rail .lst{--c:${n(2 * l - 8)}px}
        .js .wide .rail .lst>li:not(.cur) ol{display:none}
        .wide .contents{display:none}
        .wide main figure,.wide .tocb svg{width:${n(DESK_COLUMN)}px}
        .wide main figure.w{width:${n(main)}px}
        .wide .r{display:grid;grid-template-columns:${n(DESK_COLUMN)}px ${n(BookGrid.MARGIN.content)}px;column-gap:${n(w.gutter)}px;align-items:start;margin-top:calc(var(--b,0)*${n(l)}px)}
        .wide .r figure{margin-top:0}
        .wide .r aside figure{width:${n(BookGrid.MARGIN.content)}px}
        }
        """.trimIndent().replace("\n", "")
    }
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

    /** One offline picture per address, whether a fixed drawing or a reflowing paragraph uses it. */
    internal class Pictures {
        fun id(href: String) = pictures.getOrPut(href) { "p${pictures.size + 1}" }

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
    }

    /**
     * Writes drawings for one document: [faces] measure a missing card's name as the PDF does and say which characters the
     * family lacks, [art] and [hero] give each card's picture by name; clip paths are numbered across the whole document.
     */
    class Writer(private val faces: Faces, private val art: (String) -> String?, private val hero: (String) -> String? = art,
                 private val back: String? = null, private val links: GuideCardLinks? = null) {
        private var clips = 0

        /** Whether any words written needed the fallback family: only then does the page carry it. */
        var fellBack = false
            private set

        private val pictures = Pictures()

        val indexed get() = links != null
        private var active: GuideCardLinks? = null
        fun library(): String = links?.catalog { name -> art(name)?.let { pictures.id(it) }.orEmpty() }.orEmpty() + pictures.library()

        fun svg(d: Drawing, cls: String? = null, interactive: Boolean = true): String = buildString {
            active = if (interactive) links else null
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
                    is Drawing.Card -> if (active == null) card(o) else append(active!!.wrap(o.name, buildString { card(o) }, "g"))
                    is Drawing.Artwork -> if (active == null) artwork(o) else append(active!!.wrap(o.name, buildString { artwork(o) }, "g"))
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
                    // A visual's role as a custom property of the page (its light step the fallback): a dark page sets them anew.
                    is Drawing.Paint -> append("<rect x=\"").append(n(o.x)).append("\" y=\"").append(n(o.top)).append("\" width=\"").append(n(o.w))
                        .append("\" height=\"").append(n(o.h)).append("\" fill=\"var(--v-").append(o.role).append(",")
                        .append(BookVisuals.Palette.hex(BookVisuals.Palette.light(o.role))).append(")\"/>")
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
            append(" fill=\"").append(gray(g)).append("\" xml:space=\"preserve\">")
                .append(active?.words(text, svg = true) ?: BookHtml.esc(text)).append("</text>")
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
            val id = pictures.id(href)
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

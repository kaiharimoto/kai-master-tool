package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.CardKind
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardLinks
import com.kaiharimoto.mastertool.core.ai.report.book.GuideDeckFit
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import com.kaiharimoto.mastertool.core.ai.report.book.SvgInk
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.layout.GroupBands
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuideFlow.EXTRA
import com.kaiharimoto.mastertool.core.parity.ParityGuideFlow.MAIN
import com.kaiharimoto.mastertool.core.parity.ParityGuideFlow.SIDE
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.3: what a guide is exported as. `guide-export`: the phone's PDF, the slides and the one-file HTML page, each file whole
 * by its size and its digest, with what is on each page (or the page's own text, for one short enough) to say where two
 * differ. The PDFs are written with no zlib, so every stream is plain; they hold no date. `guide-reading`: the guide as
 * words that reflow, whole. Made-up books, made-up pictures of a few bytes, made-up cards.
 */
internal object ParityGuideExport {
    fun lanes(): List<ParityLane> = listOf(export(), reading())

    // ---- what a guide is exported with -------------------------------------------------------------------------------------

    private val PICTURED = listOf("Alpha Wisp", "Bravo Wisp", "Echo Gem", "Golf Myth", "Lima Rank")

    /** Two bytes' difference a card, so one card's picture is never another's. */
    private val images: Map<String, PdfImage> by lazy { PICTURED.withIndex().associate { (i, n) -> n to PdfImage(1, 1, byteArrayOf(1, 2, i.toByte())) } }
    private val large: Map<String, PdfImage> by lazy { mapOf("Alpha Wisp" to PdfImage.jpeg(3, 3, "a larger one".encodeToByteArray())) }
    private val cardBack: PdfImage by lazy { PdfImage(1, 1, byteArrayOf(9, 9, 9)) }

    private fun href(name: String): String? = PICTURED.indexOf(name).takeIf { it >= 0 }?.let { "data:image/png;base64,AAA$it" }
    private fun hero(name: String): String? = if (name == "Alpha Wisp") "data:image/jpeg;base64,BBB\"&" else null
    private const val BACK = "data:image/webp;base64,CCCC"

    /** The made-up cards as the pool holds them, each with some of what a card may have. */
    private val CARDS: List<Card> by lazy {
        STATS.entries.withIndex().map { (i, e) ->
            val (name, s) = e
            Card(
                CardId(900000001 + i), name, "${s.frame} card", s.frame, "What $name does: <it> & \"more\".", s.race.takeIf { i % 5 != 4 }, Attribute.entries.firstOrNull { it.name == s.attribute } ?: Attribute.UNKNOWN,
                s.atk.takeIf { i != 3 } ?: if (i == 3) -1 else null, s.def, s.level, if (s.frame == "link") 2 else null, if (s.frame == "link") listOf("Top", "Bottom") else emptyList(), if ("pendulum" in s.frame) 4 else null,
            )
        }
    }

    private fun cardsJson(): JsonArray = buildJsonArray {
        CARDS.forEach { c ->
            add(buildJsonObject {
                put("id", c.id.value); put("name", c.name); put("type", c.type); put("frame", c.frameType); put("text", c.description); put("race", c.race); put("attr", c.attribute.name); put("atk", c.atk); put("def", c.def); put("level", c.level)
                put("link", c.linkValue); put("arrows", strs(c.linkMarkers)); put("scale", c.pendulumScale)
            })
        }
    }

    private fun links(book: GuideBook) = GuideCardLinks(book, listOf("Kilo Fused")) { n -> CARDS.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) } }

    private val kind: CardKind = { STATS[it]?.let { s -> when (s.frame) { "spell" -> 'S'; "trap" -> 'T'; else -> 'M' } } }

    private const val NOTES = """{"version":1,"marks":[{"block":"w/1","highlight":true,"note":"Read [[Alpha Wisp]] twice."},{"block":"w/7","highlight":true},{"block":"w/10","highlight":true,"note":"In the margin."},{"block":"w/6","note":"Only a note, in the Main Phase."},{"block":"p/8","highlight":true,"note":" "},{"block":"p/18","got":[0],"missed":[1]},{"block":"p/19","got":[1]},{"block":"p/20","ticks":[1]},{"block":"s/7","ticks":[0],"note":"Done."},{"block":"s/40/frame/2","highlight":true,"note":"This frame."},{"block":"s/20","note":"Half."}]}"""

    /** A book with every page a guide may end with: sources, a method, parts, a subtitle and an idea. */
    private fun dressed(book: String) = book.replaceFirst("\"chapters\"", "\"subtitle\":\"A person \\u00b7 Top 8\",\"bigIdea\":\"Set and pass, then win.\",\"sources\":[\"Made-up games\",\"A made-up judge, by letter, on a line long enough to wrap\"],\"methodology\":\"Written by hand.\\nhttps://example.com/how\\r\\n <b>Not</b> a link: http://example.com\",\"keyTagline\":{\"template\":\"custom\",\"text\":\"Games won.\",\"value\":\"3 of 4\"},\"chapters\"")

    /** More chapters than a contents page holds, some of a part, one a view and one not written. */
    private val MANY = """{"title":"Made-up deck <&>","subtitle":"One line","roles":[{"name":"Starters","cards":[{"card":"Echo Gem"}]}],"chapters":[{"id":"swarm-progress","title":"A view","sections":[{"title":"S"}]},{"id":"swarm-a","title":"A swarm of herons","sections":[{"title":"S"}]},{"id":"later","title":"Not written"},${(1..34).joinToString(",") { """{"id":"c$it","title":"${if (it % 5 == 0) "A chapter whose title is long enough to take a second line" else "Chapter $it"}","part":"${if (it < 9) "One" else if (it < 12) "" else if (it < 20) "One" else "Two"}","sections":[{"id":"c$it/a","title":"Section $it","blocks":[{"type":"text","id":"${if (it == 3) "c1" else "c$it/a/1"}","text":"Words of $it."}]}]}""" }}]}"""

    /** Blocks taller than a page and sections that only just do not fit. */
    private val TALL = """{"title":"Tall","chapters":[{"id":"t","title":"Tall","sections":[${(1..7).joinToString(",") { n -> """{"id":"t/$n","title":"Section $n","blocks":[{"type":"text","id":"t/$n/1","text":"${"Some words to fill the page with, a line and a little more. ".repeat(n * 5).trim()}"},{"type":"callout","id":"t/$n/2","card":"Alpha Wisp","text":"Hold it."}]}""" }},{"id":"t/8","title":"","blocks":[{"type":"later","id":"t/8/1"}]},{"id":"t/9","title":"  ","blocks":[{"type":"caption","id":"t/9/1","text":" "},{"type":"checklist","id":"t/9/2","items":[${(1..20).joinToString(",") { "\"Item $it\"" }}]}]},{"id":"t/10","title":"Method","blocks":[{"type":"note","id":"guide-methodology","text":"n"}]}]}]}"""

    private val STRIPS = """{"title":"Strips","chapters":[{"id":"x","title":"Strips","sections":[{"id":"x/a","title":"The line","blocks":[{"type":"text","id":"x/1","text":"Its note."},{"type":"line","id":"x/2","line":{"name":"The LINE","note":" Its note. ","steps":[${(1..7).joinToString(",") { """{"card":"${if (it % 2 == 0) "Echo Gem" else "Alpha Wisp"}","action":"adds [[Bravo Wisp]], and says so at a length that fills the column and then some more","phase":"Phase $it","stoppedBy":${if (it % 3 == 0) "[\"Delta Ox\",\"Hotel Shade\"]" else "[]"},"ifStopped":"Pass, and set what is left."}""" }}],"endBoard":["India Fused"],"endSet":["Echo Gem"]}},{"type":"line","id":"x/3","line":{"name":"Another","note":"Kept","steps":[{"card":"Alpha Wisp","action":"${"does this and that ".repeat(12).trim()}","stoppedBy":["Delta Ox"]}]}},{"type":"text","id":"x/4","text":"After."},{"type":"line","id":"x/5","line":{"name":"None","steps":[]}}]},{"id":"x/b","title":"Kept title","blocks":[{"type":"line","id":"x/6","line":{"name":"A name of its own","steps":[{"card":"","action":"Pass."}]}}]}]}]}"""

    private fun input(op: String, book: String, more: Map<String, JsonElement> = emptyMap()) = buildJsonObject {
        put("op", op); put("fonts", ParityGuideInk.fonts()); put("stats", ParityGuide.statsJson()); put("main", strs(MAIN)); put("extra", strs(EXTRA)); put("side", strs(SIDE)); put("book", book); more.forEach { (k, v) -> put(k, v) }
    }

    private fun digest(bytes: ByteArray): JsonObject = buildJsonObject { put("bytes", bytes.size); put("sha256", ParityJson.sha256(bytes)) }

    // ---- guide-export ------------------------------------------------------------------------------------------------------

    /** What stands on a page: its words, its cards and its places to touch, each by where it is. */
    private fun page(d: Drawing): JsonArray = buildJsonArray {
        d.flat().forEach { o ->
            when (o) {
                is Drawing.Text -> add(ParityGuide.said("${o.x} ${o.baseline} ${o.size} ${o.text}"))
                is Drawing.Card -> add(ParityGuide.said("${o.x} ${o.top} ${o.w} card ${o.name}")); is Drawing.Artwork -> add(ParityGuide.said("${o.x} ${o.top} ${o.w} art ${o.name}"))
                is Drawing.Tag -> add(ParityGuide.said("${o.x} ${o.top} ${o.w} ${o.h} ${o.tag}")); else -> Unit
            }
        }
    }

    private fun pages(all: List<Drawing>) = buildJsonArray { all.forEach { add(page(it)) } }

    private fun export(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val books = listOf("words" to dressed(ParityGuideFlow.WORDS), "play" to dressed(ParityGuideFlow.PLAY), "tables" to ParityGuideFlow.TABLES, "study" to dressed(ParityGuideFlow.STUDY), "many" to MANY, "tall" to TALL, "strips" to STRIPS, "nothing" to """{"title":"Nothing yet"}""", "a glyph no font has" to """{"title":"\u00bd and \u00bd \u4e00","bigIdea":"\u00b9 and \u30fb","chapters":[{"id":"a","title":"A","sections":[{"id":"a/1","title":"\u00bd **b\u00bd** \u00bd","blocks":[]}]}]}""")
        val notes = BookNotes.read(NOTES)
        val marks = ParityGuideInk.marks("all")
        val printed = mapOf(true to "1 October", false to " ")
        fun drawn(book: GuideBook, source: String, pictured: Boolean, op: String): ParityCase {
            val given = mapOf("notes" to JsonPrimitive(NOTES), "updated" to JsonPrimitive(printed[pictured]), "pictured" to JsonPrimitive(pictured))
            val art: (String) -> PdfImage? = { if (pictured) images[it] else null }
            val larger: (String) -> PdfImage? = { if (pictured) large[it] else null }
            val back = if (pictured) cardBack else null
            return ParityCase("", input(op, source, given), buildJsonObject {
                if (op == "pdf") {
                    put("file", digest(BookPdf.render(book, ParityGuideInk.type, art, null, printed.getValue(pictured), MAIN, kind, larger, notes, marks, back, extra = EXTRA, side = SIDE)))
                    if (pictured) put("pages", pages(BookPdf.recorded(book, ParityGuideInk.type, notes, marks, EXTRA, MAIN)))
                    put("hero", ParityGuide.opt(BookPdf.hero(book)))
                } else {
                    put("file", digest(BookSlides.render(book, ParityGuideInk.type, art, null, printed.getValue(pictured), MAIN, kind, larger, marks, back = back, extra = EXTRA, side = SIDE)))
                    if (pictured) put("pages", pages(BookSlides.recorded(book, ParityGuideInk.type, marks, EXTRA, MAIN)))
                }
            })
        }
        fun written(book: GuideBook, source: String, linked: Boolean, whole: Boolean): ParityCase {
            val fonts = mapOf(Weight.REGULAR to byteArrayOf(1, 2, 3, 4), Weight.MEDIUM to byteArrayOf(5), Weight.MONO to byteArrayOf(6))
            val html = BookHtml.render(
                book, fonts, ParityGuideInk.faces, { if (linked) href(it) else null }, if (linked) "1 October" else "", MAIN, kind, { if (linked) hero(it) else null }, notes, marks, BACK.takeIf { linked },
                fallback = mapOf(Weight.REGULAR to byteArrayOf(7, 8), Weight.MEDIUM to byteArrayOf(9)), extra = EXTRA, side = SIDE, links = if (linked) links(book) else null, cardCss = ".card{}", cardJs = "go()",
            )
            return ParityCase("", input("html", source, mapOf("notes" to JsonPrimitive(NOTES), "linked" to JsonPrimitive(linked), "whole" to JsonPrimitive(whole)) + if (linked) mapOf("cards" to cardsJson()) else emptyMap()), buildJsonObject {
                put("page", digest(html.encodeToByteArray()))
                if (whole) put("text", buildJsonArray { html.split("<figure").forEach { add(ParityGuide.said(it)) } })
            })
        }
        fun add(name: String, case: ParityCase) { cases += ParityCase(name, case.input, case.expect) }
        for ((name, source) in books) {
            val book = GuideBook.read(source)!!
            for (pictured in listOf(true, false)) {
                if (!pictured && name !in listOf("play", "words")) continue
                val suffix = if (pictured) "" else ", no pictures"
                add("$name as a PDF$suffix", drawn(book, source, pictured, "pdf"))
                add("$name as slides$suffix", drawn(book, source, pictured, "slides"))
            }
            for (linked in listOf(false, true)) add("$name as a page${if (linked) ", its cards linked" else ""}", written(book, source, linked, name in listOf("nothing", "a glyph no font has") || name == "words" && linked))
        }
        cases += ParityGuideFlow.shaken("guides printed", "shaken, a PDF") { i, source -> drawn(GuideBook.read(source)!!, source, i % 4 > 0, "pdf") }
        cases += ParityGuideFlow.shaken("guides as slides", "shaken, slides") { i, source -> drawn(GuideBook.read(source)!!, source, i % 4 > 0, "slides") }
        cases += ParityGuideFlow.shaken("guides as a page", "shaken, a page") { i, source -> written(GuideBook.read(source)!!, source, i % 4 > 0, true) }
        val numbers = listOf(0f, -0f, 0.004f, 0.005f, -0.005f, -0.006f, 1f, 1.5f, -1.25f, 0.1f, 12.345f, 100000.5f, 9.999f, 3e8f, -3e8f, 0.07f)
        cases += ParityCase("numbers and greys", buildJsonObject { put("op", "numbers"); put("xs", buildJsonArray { numbers.forEach { add(ParityFonts.bits(it)) } }) }, buildJsonObject {
            put("n", strs(numbers.map { SvgInk.n(it) })); put("gray", strs(numbers.map { SvgInk.gray(it) } + listOf(0.5f, 0.2f, 0.95f, 0.35f).map { SvgInk.gray(it) }))
        })
        return ParityLane("guide-export", "com.kaiharimoto.mastertool.core.ai.report.book.BookPdf, BookSlides, BookHtml, SvgInk, PdfInk, GuideCardLinks, GuideMethodologyHtml", cases)
    }

    // ---- guide-reading -----------------------------------------------------------------------------------------------------

    private val PROSE = """{"title":"Prose","methodology":"By hand.","cardAliases":{"wisp":"Alpha Wisp"},"archetypes":{"Shade":"They hide <here> & there."},"chapters":[{"id":"guide-methodology","title":"Set [[Alpha Wisp]] **up**","summary":"*Soft* and **hard**.","part":"One","sections":[{"id":"a/a","title":"Set it","blocks":[
        {"type":"text","id":"r/1","text":"**Their plan:** Set it, then Set again. A wisp and a Shade.\nSecond *line*.\n\n- One\n- Two [[#gone]]\n1. First\n12. Second\n\n**Yours:**\nReset, Sets, Set.","links":[{"label":"A <video>","url":"https://youtu.be/x?a=1&b=2"},{"label":"Plain","url":"https://example.com/"},{"label":"Not","url":"http://example.com/"}]},
        {"type":"text","id":"r/2","label":"A label","text":"**No cue:** here [[Nobody]] <b> [[Golf Myth]]","imageAsset":"plate.JPG","imageAlt":"A \"plate\"","representativeCard":"Alpha Wisp"},{"type":"text","id":"r/3","text":"  \n ","imageAsset":"plate two.webp","representativeCard":" Bravo Wisp "},{"type":"text","id":"r/4","text":"x","representativeCard":"Nobody"},
        {"type":"text","id":"r/4b","text":"Set [[Alpha Wisp]], then Set *it*, and Set."},{"type":"callout","id":"r/5","kind":" ","text":"Bare."},{"type":"callout","id":"r/6","kind":"","card":"Alpha Wisp","text":"With its card."}]},
        {"id":"a/b","title":"Beside","blocks":[{"type":"note","id":"r/7","ref":"n","text":"First, though it is a note, of [[Papa Link]], [[Lima Rank]] and [[Kilo Fused]]."},{"type":"callout","id":"r/8","text":"In the margin."},{"type":"text","id":"r/9","text":"Words[[^n]] and [[#fig]]."},{"type":"callout","id":"r/10","text":"Not this one."}]},
        {"id":"a/c","title":"Compared","blocks":[{"type":"table","id":"r/11","header":["A","B"],"rows":[["1","2"]],"comparison":true},{"type":"table","id":"r/12","header":["A","B"],"rows":[["1","2","3"]],"comparison":true},{"type":"cards","id":"r/13","comparison":true,"cards":[{"card":"Alpha Wisp","copies":2},{"card":"Echo Gem","note":"n"}]},{"type":"cards","id":"r/14","comparison":true,"cards":[{"card":"Alpha Wisp"}]},{"type":"table","id":"r/15","header":["Copies","Hand","Chance"],"rows":[["1","5","12%"],["12","-6","x"]],"mobileCards":{"1":["Alpha Wisp"]}},{"type":"table","id":"r/16","header":["Copies","Hand","Chance"],"rows":[["1","5.0","12%"]]},{"type":"table","id":"r/16b","header":["Copies","Hand","Chance"],"rows":[["1000","5","12%"]]},{"type":"table","id":"r/16c","header":["A seventeen-char k","Hand","Chance"],"rows":[["1","5","12%"]]},{"type":"table","id":"r/17","header":[],"rows":[]}]}]},
        {"id":"b","title":"Two","part":"One","sections":[]},{"id":"c","title":"Three","part":"Two","sections":[{"title":"No ids","blocks":[{"type":"text","text":"x"},{"type":"chart","kind":"copies","cards":["Alpha Wisp","alpha wisp"]},{"type":"worked","compute":"at-least-one","cards":["Alpha Wisp"],"hand":99},{"type":"lookup","of":"small-world","cards":["Nobody"]}]}]}]}"""

    /** The books of these lanes whose blocks a shaken guide may take. */
    val OTHERS: List<String> get() = listOf(PROSE, STRIPS)

    private val GROUPS = DeckGroups(
        listOf(DeckGroup("s", "Starters", 0, 1), DeckGroup("h", "Hand <traps>", 3, 0), DeckGroup("e", "Ex", 9, 2), DeckGroup("o", "One", 1, 3)),
        linkedMapOf<CardId, String>().apply { listOf("Alpha Wisp" to "s", "Bravo Wisp" to "s", "Hotel Shade" to "h", "Delta Ox" to "h", "India Fused" to "e", "Lima Rank" to "e", "Mike Rank" to "gone", "Charlie Imp" to "o").forEach { (n, g) -> put(CardId(IDS.getValue(n)), g) } },
        listOf(CardId(IDS.getValue("Bravo Wisp")), CardId(IDS.getValue("Alpha Wisp"))),
    )
    private val IDS: Map<String, Int> get() = (MAIN + EXTRA + SIDE).distinct().withIndex().associate { (i, n) -> n to 900000001 + i }
    /** Colours in pairs, each the darkest that takes black lettering and the one just darker, on every side of the sum. */
    private val EDGES = listOf(0x00d900, 0x00da00, 0xffa900, 0xffaa00, 0x00cbff, 0x00ccff, 0xff95ff, 0xff96ff, 0x8cce1e, 0x8ccf1e, 0x3ccfc8, 0x3cd0c8, 0xbcbbbc, 0xbcbcbc)

    private val PALETTE = mapOf(0 to 0xd04040, 1 to 0xf0f0a0, 3 to 0x204080)

    private fun fit(which: String): GuideDeckFit? = when (which) {
        "none" -> null
        "shown", "another deck shown" -> {
            val codes = MAIN.map { IDS.getValue(it) }
            val cells = codes.map { GROUPS.assignments[CardId(it)] }
            GuideDeckFit(GROUPS, IDS, PALETTE, GroupBands.layout(codes, cells, GROUPS.ordered().map { it.id }, 500f to 900f), if (which == "shown") codes else codes.drop(1))
        }
        "a card unknown" -> GuideDeckFit(GROUPS, IDS - "Echo Gem", PALETTE)
        "a group a card" -> MAIN.distinct().let { names ->
            val groups = names.mapIndexed { i, n -> DeckGroup("g$i", if (i % 3 == 0) n else n.take(2 + i % 4), i, i) }
            GuideDeckFit(DeckGroups(groups, names.withIndex().associateTo(LinkedHashMap()) { (i, n) -> CardId(IDS.getValue(n)) to "g$i" }), IDS, EDGES.withIndex().associate { (i, c) -> i to c })
        }
        "no groups" -> GuideDeckFit(GROUPS.copy(groups = emptyList(), assignments = emptyMap()), IDS, PALETTE)
        else -> GuideDeckFit(GROUPS, IDS, PALETTE)
    }

    private fun reading(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val notes = BookNotes.read(NOTES)
        fun read(source: String, full: Boolean, fit: String, deck: Boolean): ParityCase {
            val book = GuideBook.read(source)!!
            val given = buildMap<String, JsonElement> { put("notes", JsonPrimitive(NOTES)); put("full", JsonPrimitive(full)); put("fit", JsonPrimitive(fit)); put("deck", JsonPrimitive(deck)); if (full) put("cards", cardsJson()) }
            val html = GuideReadingHtml.render(
                book, MAIN.takeIf { deck }, notes, { if (full) href(it) ?: if (it == "Hotel Shade") "https://example.com/x.png" else if (it == "Delta Ox") "data:image/png;base64," else null else null }, EXTRA.takeIf { deck }, ParityGuideInk.marks(if (full) "all" else "none"),
                SIDE.takeIf { deck }, kind.takeIf { full }, BACK.takeIf { full }, if (full) links(book) else null, { n -> if (n.startsWith("plate")) n.encodeToByteArray() else null }, fit(fit),
            )
            return ParityCase("", input("reading", source, given), buildJsonArray { html.split("<div class=\"cg-block\"", "<span class=\"cg-fit-cell\"").forEach { add(ParityGuide.said(it)) } })
        }
        fun add(name: String, source: String, full: Boolean, fit: String = "none", deck: Boolean = true) { cases += read(source, full, fit, deck).let { ParityCase(name, it.input, it.expect) } }
        add("prose", PROSE, true)
        add("prose, nobody known", PROSE, false)
        for ((name, book) in listOf("words" to ParityGuideFlow.WORDS, "play" to ParityGuideFlow.PLAY, "tables" to ParityGuideFlow.TABLES, "study" to ParityGuideFlow.STUDY)) {
            add(name, dressed(book), true, fit = if (name == "tables") "fitted" else "none")
            add("$name, no deck and nobody known", book, false, deck = false)
        }
        val overview = ParityGuide.one(listOf("""{"type":"cells","id":"o/1","overview":true}"""))
        for (which in listOf("fitted", "shown", "another deck shown", "a card unknown", "no groups", "a group a card")) add("the deck, $which", overview, true, which)
        add("every kind", ParityGuide.one(ParityGuide.BLOCKS), true)
        // The facts deal every copy, and are worked out only where a block asks for one.
        val countless = """{"title":"One","roles":[{"name":"Starters","cards":[{"card":"Delta Ox","copies":2147483647}]}],"chapters":[{"id":"c1","title":"Open","sections":[{"id":"s1","title":"First","blocks":[{"type":"text","id":"t1","text":"Set and pass."}]}]}]}"""
        add("more copies than can be dealt", countless, false, deck = false)
        // A home's own words, read as the guide sets a line, with no picture.
        val lines = listOf("One [[Alpha Wisp]] is a **whole [[Bravo Wisp]]** turn.", "*Set* one < two & [[alpha wisp|the Wisp]]", "See [[#a/a]], [[#nowhere]] and [[^t1]].", "[[Nobody]] and Alpha Wisp", "Set and pass. ** left *open", "")
        for ((name, full) in listOf("a cover's lines" to true, "a cover's lines, nobody known" to false)) {
            val book = GuideBook.read(PROSE)!!
            val given = buildMap<String, JsonElement> { put("notes", JsonPrimitive(NOTES)); put("full", JsonPrimitive(full)); put("fit", JsonPrimitive("none")); put("lines", buildJsonArray { lines.forEach { add(JsonPrimitive(it)) } }); if (full) put("cards", cardsJson()) }
            val index = if (full) links(book) else null
            cases += ParityCase(name, input("reading", PROSE, given), buildJsonArray { lines.forEach { add(JsonPrimitive(GuideReadingHtml.line(book, it, ParityGuideInk.marks(if (full) "all" else "none"), index))) } })
        }
        cases += ParityGuideFlow.shaken("guides read", "shaken") { i, source -> read(source, i % 4 > 0, if (i % 3 == 0) "fitted" else "none", i % 5 > 0) }
        return ParityLane("guide-reading", "com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml, GuideCardArt, GuideCardLinks, GuideDeckFit, GuideMethodologyHtml", cases)
    }
}

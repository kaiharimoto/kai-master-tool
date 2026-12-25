package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookCharts
import com.kaiharimoto.mastertool.core.ai.report.book.BookColors
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookMath
import com.kaiharimoto.mastertool.core.ai.report.book.BookType
import com.kaiharimoto.mastertool.core.ai.report.book.BookVisuals
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.EngineLayout
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.ai.report.book.MarkedWords
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.ai.report.book.RecordingInk
import com.kaiharimoto.mastertool.core.ai.report.book.Shape
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.ai.report.book.frameStates
import com.kaiharimoto.mastertool.core.ai.report.book.guessKind
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import com.kaiharimoto.mastertool.core.parity.ParityFonts.bits
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.3: what a guide's pictures are drawn with. `guide-ink`: the faces, the grid, words set on it with the marks beside what
 * they name, the glossary's symbols, a line's field and the engine's rows. `guide-drawings`: the charts, the formulas and the
 * designer's visual. A picture is its recorded `Drawing`, every op a line of text, its numbers as Kotlin writes a float. All
 * measured with the app's own fonts; the one real card a visual's words name is held by a digest (`ParityGuide.said`).
 */
internal object ParityGuideInk {
    fun lanes(): List<ParityLane> = listOf(ink(), drawings())

    // ---- what the drawing lanes share --------------------------------------------------------------------------------------

    val FACES = listOf("guide_instrumentsans_regular", "guide_instrumentsans_medium", "inter_regular", "inter_medium")
    val type: BookType by lazy { BookType(ParityFonts.of(FACES[0]), ParityFonts.of(FACES[1]), fallbackRegular = ParityFonts.of(FACES[2]), fallbackMedium = ParityFonts.of(FACES[3])) }
    val faces: Faces by lazy { Faces.of(type) }
    fun fonts(): JsonObject = ParityFonts.hashes(FACES)

    val DECKS = linkedMapOf("Made-up Aggro" to "Golf Myth", "Control" to "Echo Gem", "Alpha" to "Nobody")
    private fun known(name: String): String? = STATS.keys.firstOrNull { guideNameKey(it) == guideNameKey(name) }

    /** Who a name is: the made-up cards, then the made-up decks, then the terms; or the terms alone; or nobody. */
    fun marks(which: String): BookMarks = when (which) {
        "none" -> BookMarks.NONE
        "terms" -> BookMarks.TERMS
        else -> BookMarks(::known, { DECKS[it] }, terms = which != "no terms", frame = { STATS[it]?.frame }, stats = { STATS[it] })
    }

    fun shape(s: Shape): String = s.segs.joinToString(" ") { g ->
        when (g) {
            is Shape.Move -> "M ${g.x} ${g.y}"; is Shape.To -> "L ${g.x} ${g.y}"; is Shape.Curve -> "C ${g.x1} ${g.y1} ${g.x2} ${g.y2} ${g.x} ${g.y}"; Shape.Close -> "Z"
        }
    }

    /** Every op of [ops] on a line, one inside another a step in. */
    fun lines(ops: List<Drawing.Op>, step: String, out: MutableList<String>) {
        for (o in ops) {
            val inner = when (o) { is Drawing.Group -> o.ops; is Drawing.Clip -> o.ops; is Drawing.Faded -> o.ops; else -> emptyList() }
            out += step + when (o) {
                is Drawing.FillRect -> "rect ${o.x} ${o.top} ${o.w} ${o.h} ${o.gray}"; is Drawing.StrokeRect -> "box ${o.x} ${o.top} ${o.w} ${o.h} ${o.gray} ${o.line} ${o.dash ?: "-"}"
                is Drawing.Line -> "line ${o.x1} ${o.top1} ${o.x2} ${o.top2} ${o.gray} ${o.width} ${o.dash ?: "-"}"; is Drawing.Fill -> "fill ${o.gray} ${shape(o.shape)}"
                is Drawing.Stroke -> "stroke ${o.gray} ${o.width} ${o.dash ?: "-"} ${o.round} ${shape(o.shape)}"; is Drawing.Text -> "text ${o.weight.name} ${o.size} ${o.x} ${o.baseline} ${o.gray} ${o.tracking} ${o.text}"
                is Drawing.Card -> "card ${o.x} ${o.top} ${o.w} ${o.h} ${o.name}"; is Drawing.Artwork -> "art ${o.x} ${o.top} ${o.w} ${o.h} ${o.name}"; is Drawing.Back -> "back ${o.x} ${o.top} ${o.w} ${o.h}"
                is Drawing.FillRgb -> "rgb ${o.x} ${o.top} ${o.w} ${o.h} ${o.rgb}"; is Drawing.Paint -> "paint ${o.x} ${o.top} ${o.w} ${o.h} ${o.role}"; is Drawing.Tag -> "tag ${o.x} ${o.top} ${o.w} ${o.h} ${o.tag}"
                is Drawing.Group -> "group ${o.kind}"; is Drawing.Clip -> "clip ${o.x} ${o.top} ${o.w} ${o.h}"; is Drawing.Faded -> "faded ${o.alpha}"
            }
            lines(inner, "$step  ", out)
        }
    }

    fun drawing(d: Drawing): JsonElement = buildJsonArray {
        add(JsonPrimitive("${d.width} ${d.height}"))
        val out = ArrayList<String>()
        lines(d.ops, "", out)
        out.forEach { add(ParityGuide.said(it)) }
    }

    fun pen(grid: BookGrid = BookGrid.PHONE, which: String = "all", deck: String = "Wisp") = Pen(faces, RecordingInk(), deck, grid).also { it.marks = marks(which) }

    val GRIDS = listOf(BookGrid.PHONE, BookGrid.SLIDES, BookGrid.DESK, BookGrid.WIDE, BookGrid.MARGIN)

    private fun case(cases: MutableList<ParityCase>, name: String, op: String, input: Map<String, JsonElement>, expect: JsonElement) {
        cases += ParityCase(name, buildJsonObject { put("op", op); put("fonts", fonts()); put("stats", ParityGuide.statsJson()); input.forEach { (k, v) -> put(k, v) } }, expect)
    }

    // ---- guide-ink ---------------------------------------------------------------------------------------------------------

    private val TEXTS = listOf(
        "", " ", "One line.", "Open [[Alpha Wisp]], then [[Made-up Aggro]] and [[starter]] and [[starter]] again.", "**Bold** words and **more [[Bravo Wisp]] bold** after.", "[[Alpha Wisp]], [[Alpha Wisp]]. ([[Alpha Wisp]])", "[[Nobody here]] is words; [[control]] too, [[Control]] a deck.",
        "First paragraph is long enough to wrap onto a second line of the phone's column.\n\n  \nSecond [[Golf Myth]].", "\u2605 \u2264 5 \u30fb \u4e00 \u00bd", "A word far too longforthiscolumnofthephonetoholdinoneline", "an odd ** star", "([[Alpha Wisp]].) then", "They say \"yes please\" and 'no'", "[[#fig]] and [[^n]], [[#gone]]", "x \u00b9 \u00b9\u00b2 y", "[[ Alpha Wisp ]] [[alpha wisp]] [[]] [[x", "Set it in [[Main Phase]], then [[Main Phase 1]]",
    )
    private val refs: (String) -> Pair<String, String>? = { mapOf("#fig" to ("Figure 1.1" to "a/1"), "^n" to ("\u00b9" to "notes"))[it] }

    private fun mark(m: BookMark?): JsonElement = when (m) {
        null -> JsonNull; is BookMark.Card -> strs(listOf("card", m.name, m.card, m.frame ?: "-")); is BookMark.Deck -> strs(listOf("deck", m.name, m.cover, m.frame ?: "-")); is BookMark.Term -> strs(listOf("term", m.name, m.term.id))
    }

    private fun ink(): ParityLane {
        val cases = ArrayList<ParityCase>()
        case(cases, "the grids", "grids", emptyMap(), buildJsonArray {
            GRIDS.forEach { g ->
                add(buildJsonObject {
                    put("name", g.name); put("numbers", buildJsonArray { listOf(g.width, g.height, g.column, g.gutter, g.margin, g.top, g.headLine, g.folioLine ?: -1f, g.line, g.content).forEach { add(bits(it)) } }); put("counts", buildJsonArray { listOf(g.columns, g.lines, g.fieldLines).forEach { add(JsonPrimitive(it)) } })
                    put("types", buildJsonArray { g.type.all.forEach { (n, t) -> add(strs(listOf(n, "${t.size} ${t.lead} ${t.wrapLead} ${t.weight.name}"))) } })
                    put("spans", buildJsonArray { (0..11).forEach { n -> add(bits(g.span(n))); add(bits(g.x(n))); add(bits(g.lineY(n))); add(JsonPrimitive(g.nextField(n))) } })
                    put("lines", buildJsonArray { listOf(-5f, 0f, 0.01f, 0.03f, 24f, 24.02f, 24.03f, 100f).forEach { add(JsonPrimitive(g.linesOf(it))) } })
                })
            }
            add(bits(BookGrid.cardHeight(52f)))
        })
        val sized = listOf(12f, 16f, 24f)
        val spoken = TEXTS + listOf("\u2605\u2605a\u2605", "\u4e00", "\ud83c\udccf x", "1,234.5%")
        case(cases, "the faces", "faces", mapOf("texts" to strs(spoken)), buildJsonArray {
            Weight.entries.forEach { w ->
                val f = faces.byWeight.getValue(w)
                add(buildJsonObject {
                    put("weight", w.name); put("caps", buildJsonArray { sized.forEach { add(bits(f.capHeight(it))) } })
                    put("texts", buildJsonArray { spoken.forEach { t -> add(buildJsonObject { put("runs", buildJsonArray { f.runs(t).forEach { (r, font) -> add(JsonPrimitive((if (font === f.metrics) "" else "~") + r)) } }); put("widths", buildJsonArray { sized.forEach { add(bits(f.width(t, it))) }; add(bits(f.width(t, 24f, -0.24f))) }) }) } })
                })
            }
        })
        for (g in GRIDS.take(3)) for (which in listOf("all", "terms", "none")) {
            val p = pen(g, which)
            if (which == "all") p.marks = p.marks.withRefs(refs)
            val types = g.type.all.map { it.second }
            val width = g.span(5)
            case(cases, "words set on the ${g.name}, $which", "set", mapOf("grid" to JsonPrimitive(g.name), "marks" to JsonPrimitive(which), "texts" to strs(TEXTS)), buildJsonArray {
                TEXTS.forEach { t ->
                    add(buildJsonObject {
                        put("heights", buildJsonArray { types.forEach { k -> add(bits(p.setHeight(t, width, k))); add(JsonPrimitive(p.lineCount(t, width, k))) }; add(bits(p.setHeight(t, 60f, types[1], max = 2))) })
                        put("drawn", drawing(p.record(width) { var y = set(t, 8f, 24f, width, types[1]); y += set(t, 0f, y, width, types[0], gray = 0.5f); y += set(t, 0f, y, 120f, types[2], face = medium, max = 2); right(t, width, y, types[0]); y += label(t, 1f, y, 90f); y }))
                        put("words", buildJsonArray { MarkedWords.words(t, p.marks).forEach { (w, m) -> add(buildJsonArray { add(JsonPrimitive(w)); add(mark(m)) }) } })
                    })
                }
            })
        }
        val pen = pen()
        val names = listOf("Alpha Wisp", "Lady of the Wisp", "Wisp", "Big WISP Wisp", "Alpha the Wisp", " of x", "Keep of the Long Road", "")
        case(cases, "the pen's words", "pen", mapOf("names" to strs(names), "texts" to strs(TEXTS)), buildJsonObject {
            put("short", strs(names.map { pen.short(it) })); put("fit", strs(TEXTS.map { pen.fit(it, pen.regular, 16f, 100f) } + pen.fit("abc", pen.regular, 16f, 1f)))
            put("wrap", buildJsonArray { TEXTS.forEach { add(strs(pen.wrap(it, pen.medium, 12f, 80f, 0.5f))) }; add(strs(pen.wrap("abc", pen.medium, 12f, 1f))) })
            put("placeholder", buildJsonArray { (names + TEXTS).forEach { n -> listOf(52f to 76f, 90f to 36f).forEach { (w, h) -> add(strs(Pen.placeholder(n, { t -> pen.medium.width(t, Pen.PLACEHOLDER) }, w, h))) } } })
            put("fade", buildJsonArray { listOf(0f, 0.4f, 0.41f, 0.5f, 0.75f, 1f).forEach { add(bits(Pen.fade(it))) } }); put("two", strs(listOf(0, 7, 12, 123, -1).map { Pen.two(it) }))
            put("cover", buildJsonArray { listOf(listOf(0f, 0f, 52f, 52f), listOf(3f, 5f, 100f, 40f), listOf(0f, 0f, 10f, 90f)).forEach { (x, y, w, h) -> Pen.coverArt(x, y, w, h).forEach { add(bits(it)) } } })
            put("cards", drawing(pen.record(100f) { printed("Alpha Wisp", 1f, 2f, 52f); printed("Bravo Wisp", 60f, 2f, 40f, set = true); square("Nobody", 0f, 90f, 30f); 7f }))
        })
        val named = listOf("Alpha Wisp", " alpha wisp ", "Made-up Aggro", "made-up aggro", "Alpha", "Set", "GY", "nobody", "", "Golf Myth", "Kilo Fused", "Lima Rank", "Echo Gem", "Quebec Token")
        val heads = listOf("vs Made-up Aggro", "VS. Control", "Against  Alpha", "versus nobody", " Control ", "Control and more", "vs [[Control]]", "vs", "vs Alpha Wisp", "")
        for (which in listOf("all", "no terms", "terms", "none")) {
            val m = marks(which)
            case(cases, "who the names are, $which", "marks", mapOf("marks" to JsonPrimitive(which), "names" to strs(named), "heads" to strs(heads)), buildJsonObject {
                put("resolved", buildJsonArray { named.forEach { add(mark(m.resolve(it))) } }); put("titled", strs(heads.map { m.titled(it) })); put("deckIn", buildJsonArray { heads.forEach { add(mark(m.deckIn(it))) } }); put("body", m.body("Set it in the Main Phase.")); put("terms", m.marksTerms)
                put("known", buildJsonArray { named.forEach { add(opt(m.frameOf(it))); add(JsonPrimitive(m.statsOf(it) != null)) } })
                put("drawn", buildJsonArray { named.forEach { n -> m.resolve(n)?.let { add(drawing(BookMarks.drawing(it))) } } })
            })
        }
        case(cases, "every term's symbol", "symbols", emptyMap(), buildJsonArray {
            BookGlossary.terms.forEach { t -> listOf(8f, 12f, 40f).forEach { s -> val r = RecordingInk(); t.draw(r, 1.5f, 2.5f, s); add(drawing(r.drawing(s, s))) } }
            listOf('M', 'B', 'E').forEach { c -> val r = RecordingInk(); BookGlossary.drawPhase(r, c, 0f, 0f, 20f, theirs = true); add(drawing(r.drawing(20f, 20f))) }
        })
        val frames = listOf(null, "", "normal", "Effect", "xyz", "spell", "effect_pendulum", "Fusion_Pendulum", "pendulum", "skill", "other")
        case(cases, "a frame's colours", "colours", mapOf("frames" to buildJsonArray { frames.forEach { add(opt(it)) } }), buildJsonArray { frames.forEach { f -> val (a, b) = BookColors.bands(f); add(buildJsonArray { add(JsonPrimitive(a)); add(JsonPrimitive(b)); add(JsonPrimitive(BookColors.pendulum(f))) }) } })
        val base = pen.record(50f) {
            ink.fillRect(1f, 2f, 3f, 4f, 0.5f); ink.strokeRect(1f, 2f, 3f, 4f, dash = 2f); ink.line(0f, 0f, 1f, 1f, dash = 3f); ink.fill(ink.shape { circle(5f, 5f, 2f) }, 0.1f); ink.stroke(ink.shape { polygon(listOf(0f to 0f, 1f to 2f, 3f to 4f)) }, round = true)
            ink.text(regular, 16f, 1f, 2f, "a\u30fbb"); ink.text(regular, 16f, 1f, 2f, ""); ink.card("Alpha Wisp", 1f, 1f, 2f, 3f); ink.artwork("Alpha Wisp", 1f, 1f, 2f, 3f); ink.back(1f, 1f, 2f, 3f); ink.fillRgb(1f, 1f, 2f, 3f, 255); ink.paint(1f, 1f, 2f, 3f, "xyz")
            ink.group("figure") { ink.clip(1f, 2f, 3f, 4f) { ink.faded(0.5f) { ink.card("Bravo Wisp", 9f, 9f, 9f, 9f); ink.tag("card:x", 1f, 2f, 3f, 4f) } } }
            50f
        }
        case(cases, "a drawing moved", "moved", emptyMap(), buildJsonObject {
            put("drawn", drawing(base)); val r = RecordingInk(); base.paint(r, faces.byWeight, 10f, 20.5f); put("moved", drawing(r.drawing(1f, 1f)))
            put("cards", strs(base.cards().map { "${it.name} ${it.x}" })); put("tags", strs(base.tags().map { "${it.tag} ${it.x}" })); put("flat", base.flat().size)
        })
        kinds(cases)
        engine(cases)
        return ParityLane("guide-ink", "com.kaiharimoto.mastertool.core.ai.report.book.Ink, Drawing, Face, Pen, BookGrid, BookMarks, MarkedWords, BookColors, BookGlossary, BookKinds, EngineLayout", cases)
    }

    private fun kinds(cases: MutableList<ParityCase>) {
        val lines = listOf(
            """{"name":"L","steps":[]}""", """{"name":"L","steps":[{"card":"Alpha Wisp","action":"a"},{"card":"Echo Gem","action":"a"},{"card":"Echo Gem","action":"a"},{"card":"Alpha Wisp","action":"a"},{"card":" ","action":"a"},{"card":"Foxtrot Snare","action":"a"},{"card":"Nobody","action":"a"}]}""",
            """{"name":"L","steps":[{"card":"Alpha Wisp","action":"a"},{"card":"Foxtrot Snare","action":"a"},{"card":"Bravo Wisp","action":"a"}],"endBoard":["India Fused","Alpha Wisp"],"endSet":["Echo Gem"]}""", """{"name":"L","steps":[{"card":"Foxtrot Snare","action":"a"},{"card":"Foxtrot Snare","action":"a"}],"endSet":["Foxtrot Snare","Foxtrot Snare"]}""",
        )
        val kind: (String) -> Char? = { n -> when (STATS[n]?.frame) { "spell" -> 'S'; "trap" -> 'T'; null -> null; else -> 'M' } }
        case(cases, "the field after each step", "frames", mapOf("lines" to strs(lines)), buildJsonArray {
            lines.forEach { l -> add(buildJsonArray { frameStates(GuideBook.json.decodeFromString(ReaderGuide.Line.serializer(), l), kind).forEach { f -> add(buildJsonArray { listOf(f.up, f.down, f.active, f.changed.toList()).forEach { add(strs(it)) } }) } }) }
        })
        val text = ParityGuide.one(listOf("""{"type":"line","line":{"name":"L","steps":[],"endSet":["Bravo Wisp"]}}""", """{"type":"lanes","line":{"name":"L","steps":[],"endSet":["Golf Myth"]}}"""), """"roles":[{"name":"HAND TRAPS","cards":[{"card":"Hotel Shade"}]},{"name":"Rest","cards":[{"card":"Alpha Wisp"}]}],""")
        val names = listOf("Alpha Wisp", "Bravo Wisp", "Golf Myth", "Hotel Shade", "A Welcome Mat", "nobody")
        case(cases, "a card's kind guessed", "guess", mapOf("book" to JsonPrimitive(text), "names" to strs(names)), strs(names.map { guessKind(GuideBook.read(text)!!)(it).toString() }))
    }

    private fun engine(cases: MutableList<ParityCase>) {
        fun e(s: String) = s.split(' ').filter { it.isNotEmpty() }.map { val (a, b) = it.split('>'); ReaderGuide.Edge(a, b, "v") }
        // A loop beside a card that starts a chain is walked once, as every card is (B76).
        val webs = listOf("", "a>b", "a>b b>c a>c", "a>b b>a", "a>a >b b>", "a>z b>m a>n", "a>b b>g a>d e>g", "d>e a>c b>e", "d>e b>g b>c a>d", "a>x b>y a>k b>k b>z y>w z>w", "a>b a>b", "a>c b>c c>d c>e d>f e>f", "a>x b>y c>z a>z", "a>b b>c c>d d>b d>e", "s>a s>b s>c a>t c>t b>u t>v u>v", "x>a a>b b>c c>a x>y", "a>d b>c a>c b>d", "r>c r>b r>a a>p b>q c>r2 p>e q>e r2>e", "a>m b>m m>x m>y x>z y>z z>k", "p>q p>r q>s r>s s>t q>t", "a>b b>c c>a x>y", "x>y y>z a>b b>a b>c", "a>b b>a c>d d>e e>c x>y", "s>t p>q q>r r>q r>p q>v v>p")
        case(cases, "the engine's rows", "engine", mapOf("webs" to strs(webs)), buildJsonArray {
            webs.forEach { w -> val l = EngineLayout.of(e(w)); add(buildJsonObject { put("rows", buildJsonArray { l.rows.forEach { add(strs(it)) } }); put("edges", strs(l.edges.map { "${it.from}>${it.to}" })); put("hubs", strs(l.hubs)); put("rowOf", buildJsonArray { listOf("a", "c", "nobody").forEach { add(JsonPrimitive(l.rowOf(it))) } }) }) }
        })
    }

    // ---- guide-drawings ------------------------------------------------------------------------------------------------------

    private val CHARTS = listOf(
        """{"type":"chart"}""", """{"type":"chart","from":1,"to":9,"title":"Mine"}""", """{"type":"chart","from":9,"to":2}""", """{"type":"chart","kind":"distribution"}""", """{"type":"chart","kind":"hand"}""", """{"type":"chart","kind":"hand","from":0,"to":99}""", """{"type":"chart","kind":"pie"}""", """{"type":"chart","kind":"bars"}""", """{"type":"chart","kind":"line"}""",
        """{"type":"chart","kind":"bars","title":"B","source":"Logged","bars":[{"label":"Aggro","value":62.5,"low":55,"high":69.5},{"label":"A label long enough to wrap in its two columns","value":0},{"label":"c","value":140,"low":-5,"high":101},{"label":"d","value":0.4,"low":3}]}""",
        """{"type":"chart","kind":"bars","unit":"share","source":" ","bars":[${(1..13).joinToString(",") { """{"label":"b$it","value":0.$it}""" }}]}""",
        """{"type":"chart","kind":"line","title":"L","x":"Copies","source":"Logged","series":[{"name":"One","points":[[1,12.5],[2,23.6],[3.5,40],[3,30]]},{"name":"","points":[[1,50],[4,60]]},{"name":"none","points":[]},{"name":"half","points":[[2]]},{"name":"Three","points":[[1,5],[1,7]]},{"name":"past","points":[[9,9]]}]}""",
        """{"type":"chart","kind":"line","unit":" share ","series":[{"name":"dot","points":[[2,0.5]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"many","points":[${(1..14).joinToString(",") { "[$it.25,$it]" }}]}]}""",
        """{"type":"chart","kind":"line","series":[{"name":"uneven 0","points":[[5,5],[10,10],[16,16],[17,17],[24,24],[26,26],[29,29],[31,31],[47,47],[48,48],[51,51],[64,64]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"uneven 1","points":[[2,2],[3,3],[11,11],[24,24],[29,29],[49,49],[51,51],[58,58],[62,62],[63,63],[73,73],[82,82]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"uneven 2","points":[[8,8],[12,12],[14,14],[33,33],[34,34],[48,48],[49,49],[52,52],[60,60],[66,66],[84,84],[89,89]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"uneven 3","points":[[7,7],[11,11],[13,13],[30,30],[43,43],[48,48],[63,63],[66,66],[79,79],[83,83],[84,84],[88,88]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"uneven 4","points":[[4,4],[8,8],[18,18],[24,24],[26,26],[56,56],[58,58],[62,62],[69,69],[74,74],[77,77],[89,89]]}]}""", """{"type":"chart","kind":"line","series":[{"name":"uneven 5","points":[[12,12],[17,17],[20,20],[36,36],[40,40],[45,45],[54,54],[68,68],[71,71],[76,76],[88,88],[89,89]]}]}""",
    )

    private val MATHS = listOf(
        "x", "", "P = 1 - frac(binom(26, 5), binom(40, 5))", "frac(98,280, 658,008) = 14.9%", "sum(j = 1, 3, frac(binom(12, j) * binom(28, 5 - j), binom(40, 5)))", "sub(x, i) + sub(frac(a, b), n)", "((a), b)", "binom(frac(1, 2), sum(1, 2, x))", "P(at least one) = 1 - frac(28, 40) * frac(27, 39) * frac(26, 38) * frac(25, 37) * frac(24, 36) = 0.8506 ~= 85%",
        "a very long run of words with no sign in it at all that will not fit on any phone", "one plus two + three plus four + five plus six + seven plus eight + nine plus ten + eleven", "frac(1, 2) = frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2) + frac(1, 2)", " = start with a sign and go on for long enough to break + then + again", "frac(1", "a + b = frac(1, 2) and six and seven and eight = frac(3, 4) and ten and eleven", "binom(123456, 5) * binom(123456, 5) * binom(40, 5) = 123,456,789,012", "frac(a long numerator that is far too wide to stand, b)",
    )

    private fun drawings(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val asked = listOf(listOf(40, 12, 40), listOf(40, 3, 3), listOf(0, 3, 3), listOf(40, 0, 3), listOf(5, 2, 60))
        for ((i, text) in CHARTS.withIndex()) {
            val b = GuideBook.json.decodeFromString(Block.serializer(), text) as Block.Chart
            val models = asked.map { (d, c, m) -> BookCharts.model(b, d, c, if (d == 5) " " else "starters", m) }
            case(cases, "chart $i", "chart", mapOf("block" to JsonPrimitive(text), "asked" to buildJsonArray { asked.forEach { a -> add(JsonArray(a.map { JsonPrimitive(it) })) } }), buildJsonArray {
                // A written chart is the same whatever the deck is: drawn once.
                val shown = if (b.kind in Block.Chart.COMPUTED) models else models.take(1)
                shown.forEach { m -> if (m == null) add(JsonNull) else add(buildJsonArray { listOf(BookGrid.PHONE, BookGrid.DESK).forEach { g -> add(drawing(pen(g).record(g.span(6)) { BookCharts.draw(this, m, 24f, g.span(6)) })) } }) }
            })
        }
        val shares = listOf(0.0, 0.005, 0.015, 0.025, 0.5, 1.0, 1.4)
        case(cases, "whole percentages", "wholes", mapOf("shares" to buildJsonArray { shares.forEach { add(ParityJson.double(it)) } }), strs(shares.map { BookCharts.whole(it) }))
        for ((i, text) in MATHS.withIndex()) case(cases, "formula $i", "math", mapOf("math" to JsonPrimitive(text)), buildJsonArray {
            for (g in listOf(BookGrid.PHONE, BookGrid.DESK)) add(try {
                val p = pen(g)
                buildJsonObject {
                    val box = BookMath.box(p, BookMath.parse(text)); put("box", buildJsonArray { listOf(box.w, box.up, box.down).forEach { add(bits(it)) } }); put("fits", BookMath.fitsPhone(p, text))
                    put("rows", BookMath.rows(p, text, g.span(5))?.let { rs -> buildJsonArray { rs.forEach { (b, x) -> add(bits(b.w)); add(bits(x)) } } } ?: JsonNull)
                    var h: Float? = null
                    val d = p.record(g.span(5)) { h = BookMath.set(this, text, 4f, 24f, g.span(5)); 1f }
                    put("height", h?.let { bits(it) } ?: JsonNull); put("drawn", drawing(d))
                }
            } catch (e: BookMath.Fault) { buildJsonObject { put("at", e.at) } })
        })
        val extras = listOf(listOf("Lima Rank", "Mike Rank", "India Fused", "Kilo Fused", "November Rank", "November Rank", "Juliet Fused"), listOf("Lima Rank", "Lima Rank", "India Fused"), listOf("Lima Rank"), listOf("Lima Rank", "Lima Rank"), listOf("Oscar Rank", "Oscar Rank", "Kilo Fused"))
        val chosen = listOf(emptyList(), listOf(9, 13, 9, 0, 14, 1), listOf(9))
        for ((i, extra) in extras.withIndex()) for ((j, ts) in chosen.withIndex()) for (width in listOf(352f, 704f)) {
            val c = Lookups.Cannons.of(extra) { STATS[it] }
            val parts = BookVisuals.cannons(c, ts, width)
            case(cases, "the visual $i $j ${width.toInt()}", "visual", mapOf("extra" to strs(extra), "chosen" to JsonArray(ts.map { JsonPrimitive(it) }), "width" to JsonPrimitive(width.toInt())), buildJsonArray {
                parts.forEach { part -> add(drawing(pen(if (BookVisuals.phone(width)) BookGrid.PHONE else BookGrid.SLIDES).record(width, part))) }
            })
        }
        case(cases, "the palette", "palette", emptyMap(), buildJsonArray { (BookVisuals.Palette.ROLES + "nobody").forEach { r -> add(strs(listOf(r, BookVisuals.Palette.hex(BookVisuals.Palette.light(r)), BookVisuals.Palette.hex(BookVisuals.Palette.dark(r))))) } })
        return ParityLane("guide-drawings", "com.kaiharimoto.mastertool.core.ai.report.book.BookCharts, BookMath, BookVisuals", cases)
    }
}

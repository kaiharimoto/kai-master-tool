package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.Chart
import com.kaiharimoto.mastertool.core.present.ChartInk
import com.kaiharimoto.mastertool.core.present.ChartInks
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Ease
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.Geometry
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Placeholders
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.PresentIds
import com.kaiharimoto.mastertool.core.present.PresentPrefs
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.PriorCannons
import com.kaiharimoto.mastertool.core.present.ProfileOrigin
import com.kaiharimoto.mastertool.core.present.ProfileSource
import com.kaiharimoto.mastertool.core.present.Run
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SlideColor
import com.kaiharimoto.mastertool.core.present.SlideFonts
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.SnapGroup
import com.kaiharimoto.mastertool.core.present.Stroke
import com.kaiharimoto.mastertool.core.present.Theme
import com.kaiharimoto.mastertool.core.present.ThemeOverride
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.Transition
import com.kaiharimoto.mastertool.core.present.edit.SlideClip
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R7.7a, Present (core/present): what a presentation is, how it is read, and what it is drawn with.
 *
 * present-codec: every property of every stored class given each kind of value; whole files, those older builds wrote
 * (OldDataTest's, their names made up) and broken ones read slide by slide; an element's place made sane and moved between
 * canvas and stage; the merge Ai's patches go through; slides and elements copied as text.
 * present-themes: the themes, a colour's text, contrast, and a chart's inks. present-layouts: the model's own words,
 * the layouts a slide starts from, ids, placeholders and easing.
 *
 * A float goes in and comes out as Float.toString()'s text, a presentation as the compact JSON the app's own configuration
 * writes. Every deck, name and number is made up.
 */
internal object ParityPresent {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("present-codec", "com.kaiharimoto.mastertool.core.present: PresentCodec, Geometry; edit.SlideClip", codec()),
        ParityLane("present-themes", "com.kaiharimoto.mastertool.core.present: Theme, Themes, SlideFonts, SlideColor, ChartInks", themes()),
        ParityLane("present-layouts", "com.kaiharimoto.mastertool.core.present: the model's names and lookups, PresentIds, SlideLayouts, Ease, Placeholders", layouts()),
    )

    // ---- what Present's lanes share -----------------------------------------------------------------------------------

    fun doc(p: Presentation): String = PresentCodec.json.encodeToString(Presentation.serializer(), p)

    fun doc(s: Slide): String = PresentCodec.json.encodeToString(Slide.serializer(), s)

    fun doc(e: Element): String = PresentCodec.json.encodeToString(Element.serializer(), e)

    fun text(b: Box?): String = b?.let { listOf(it.x, it.y, it.w, it.h).joinToString(",") } ?: "-"

    fun strings(xs: Iterable<String?>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    fun ask(op: String, more: JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject { put("op", op); more() }

    /** What [block] answered, or the exception it threw, a serializer's by the one name: its subclasses are the library's own. */
    fun answered(block: () -> JsonElement): JsonObject = try {
        val value = block()
        buildJsonObject { put("ok", value) }
    } catch (e: SerializationException) {
        buildJsonObject { put("throws", "SerializationException") }
    } catch (e: Exception) {
        buildJsonObject { put("throws", e::class.simpleName ?: "Exception") }
    }

    /** A double that comes through `pow`, held within the tolerance the runner declares. */
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }

    fun drawn(random: SplitMix, low: Int, high: Int, per: Int): Float = random.between(low * per, high * per).toFloat() / per

    /** A deck of made-up cards: two groups, some cards in neither, three copies of most. */
    val deck = DeckSnapshot(
        deckId = "d1", name = "Lantern Parade",
        main = (1..6).flatMap { n -> List(3) { 900000000 + n } } + listOf(900000007, 900000008, 900000008),
        extra = (21..25).map { 900000000 + it } + 900000021,
        side = listOf(900000031, 900000032, 900000032),
        groups = listOf(SnapGroup("g2", "Bridges", 3, 1), SnapGroup("g1", "Openers", 1, 0), SnapGroup("g3", "Nobody", 5, 2)),
        assignments = mapOf(900000001 to "g1", 900000002 to "g1", 900000004 to "g2", 900000005 to "gone", 900000021 to "g2", 900000006 to "g2"),
        fitted = listOf(900000002, 900000001), takenAt = 7L,
    )

    // ---- present-codec ------------------------------------------------------------------------------------------------

    /** Each stored class: a file round it, with <> where its JSON goes, what it cannot do without, and its other properties. */
    private class Shape(val name: String, val file: String, val needs: List<Pair<String, String>>, val has: List<String>)

    private val shapes = run {
        val slide = """{"id":"p","name":"n","slides":[{"id":"s","elements":[<>]}]}"""
        fun inElement(key: String) = slide.replace("<>", """{"id":"e","type":"SHAPE","""" + key + """":<>}""")
        val q = "\"q\""
        listOf(
            Shape("Presentation", "<>", listOf("id" to q, "name" to q), listOf("createdAt", "updatedAt", "style", "deck", "theme", "themeOverride", "webcam", "slides", "creator", "version", "cardMedia", "profile", "later")),
            Shape("DeckSnapshot", """{"id":"p","name":"n","deck":<>}""", emptyList(), listOf("deckId", "name", "main", "extra", "side", "groups", "assignments", "fitted", "arrangement", "arts", "palette", "takenAt")),
            Shape("SnapGroup", """{"id":"p","name":"n","deck":{"groups":[<>]}}""", listOf("id" to q, "name" to q), listOf("color", "order")),
            Shape("ThemeOverride", """{"id":"p","name":"n","themeOverride":<>}""", emptyList(), listOf("colors", "headingFont", "bodyFont", "dim", "flat")),
            Shape("WebcamZone", """{"id":"p","name":"n","webcam":<>}""", emptyList(), listOf("enabled", "preset", "size", "box", "shape", "border", "borderWidth", "mirror", "fill", "device")),
            Shape("Box", """{"id":"p","name":"n","webcam":{"box":<>}}""", listOf("x" to "1", "y" to "2", "w" to "3.5", "h" to "4"), listOf("later")),
            Shape("Slide", """{"id":"p","name":"n","slides":[<>]}""", listOf("id" to q), listOf("title", "layout", "background", "elements", "deck", "transition", "notes", "durationMs", "camera", "hidden", "module", "section", "cameraBox", "source")),
            Shape("ProfileOrigin", """{"id":"p","name":"n","profile":<>}""", listOf("listStamp" to q), listOf("chapterStamps", "guideTitle", "expectedCoverage", "later")),
            Shape("ProfileSource", """{"id":"p","name":"n","slides":[{"id":"s","source":<>}]}""", emptyList(), listOf("chapters", "topic", "credit", "zone", "focus", "copies", "total", "target", "kind", "chapterStamps", "prior", "factsStamp", "later")),
            Shape("PriorCannons", """{"id":"p","name":"n","slides":[{"id":"s","source":{"prior":<>}}]}""", listOf("total" to "1", "target" to "2"), listOf("later")),
            Shape("DeckFocus", """{"id":"p","name":"n","slides":[{"id":"s","deck":<>}]}""", emptyList(), listOf("groups", "cards", "copies", "all", "sections", "title", "note", "notePlace")),
            Shape("Transition", """{"id":"p","name":"n","slides":[{"id":"s","transition":<>}]}""", emptyList(), listOf("kind", "durationMs", "direction")),
            Shape("ModuleRef", """{"id":"p","name":"n","slides":[{"id":"s","module":<>}]}""", listOf("type" to q), listOf("params", "generatedAt")),
            Shape(
                "Element", slide, listOf("id" to q, "type" to q),
                listOf(
                    "x", "y", "w", "h", "rotation", "opacity", "anchor", "locked", "group", "name", "paras", "role", "fit", "vAlign", "padding", "shape", "corner", "fill", "stroke", "shadow", "media", "crop",
                    "imageFit", "cards", "cardLayout", "cardLabels", "focus", "table", "chart", "stat", "qr", "animations", "morphKey", "edited", "link", "guide",
                ),
            ),
            Shape("Para", inElement("paras").replace("<>", "[<>]"), emptyList(), listOf("runs", "align", "list", "indent", "lineHeight", "after")),
            Shape("Run", inElement("paras").replace("<>", """[{"runs":[<>]}]"""), listOf("text" to q), listOf("style")),
            Shape("RunStyle", inElement("paras").replace("<>", """[{"runs":[{"text":"q","style":<>}]}]"""), emptyList(), listOf("font", "size", "weight", "italic", "underline", "strike", "color", "highlight", "tracking", "caps")),
            Shape("Fill", inElement("fill"), emptyList(), listOf("kind", "color", "stops", "angle", "media", "scrim")),
            Shape("Stroke", inElement("stroke"), emptyList(), listOf("color", "width", "dash")),
            Shape("Shadow", inElement("shadow"), emptyList(), listOf("color", "blur", "dx", "dy")),
            Shape("Chart", inElement("chart"), emptyList(), listOf("kind", "labels", "series", "max", "percent", "groups")),
            Shape("ChartSeries", inElement("chart").replace("<>", """{"series":[<>]}"""), emptyList(), listOf("name", "values", "color")),
            Shape("Stat", inElement("stat"), emptyList(), listOf("value", "label", "sub")),
            Shape("Anim", inElement("animations").replace("<>", "[<>]"), listOf("id" to q), listOf("kind", "effect", "trigger", "durationMs", "delayMs", "order")),
        )
    }

    /** One of each kind of value a property may be given, and the defaults among them. */
    private val values = listOf(
        "null", "\"\"", "\"word\"", "word", "7", "-0.0", "2.5", "\"3\"", "1e3", "1e99", "NaN", "true", "TRUE", "\"false\"", "[]", "[1,2]", "[\"a\",null]", "[[\"a\"],[\"b\",\"c\"]]", "[7.5]", "{}",
        """{"900000001":"g"}""", """{"900000001":900000002}""", """{"q":"r"}""", "0", "1", "1.2", "4", "\"SPOTLIGHT\"", "\"CENTER\"", "\"NONE\"", "\"COLUMN\"", "\"@accent\"",
    )

    private fun reread(text: String?): JsonElement = PresentCodec.decode(text)?.let { JsonPrimitive(doc(it)) } ?: JsonNull

    private fun full(): Presentation {
        val focus = DeckFocus(listOf("g1"), listOf(900000004), listOf("M:900000007#0"), false, listOf("M"), "The openers", "Any two of these", DeckFocus.NOTE_SIDE)
        return Presentation(
            "p1", "Lantern Parade profile", 11L, 12L, Presentation.STYLE_BUILD_UP, deck.copy(arts = mapOf(900000001 to 900000101), palette = 2, arrangement = "SEPARATE"), Themes.NEON,
            ThemeOverride(mapOf("accent" to "#123456", "later" to "#FFF"), SlideFonts.MARKER, SlideFonts.MONO, 0.4f, true),
            WebcamZone(true, WebcamZone.CUSTOM, WebcamZone.SIZE_L, Box(1f, 2.5f, 300f, 200f), WebcamZone.SHAPE_PILL, null, 3f, false, WebcamZone.FILL_CHROMA, "A camera"),
            listOf(
                Slide("s1", "Openers", SlideLayouts.DECK, deck = focus, transition = Transition(Transition.PUSH, 700, Transition.UP), notes = "Line one\nLine \"two\"", durationMs = 9000L, section = "Deck"),
                SlideLayouts.slide(SlideLayouts.END_CARD, DuelRandom.forEntry(1, 1)).copy(hidden = true, camera = Slide.CAMERA_HIDDEN, background = Fill(Fill.LINEAR, "@bg", listOf("#000", "#FFF"), 45f, "a.png", 0.5f)),
            ),
            "Rill", 2,
        )
    }

    /** One made from a guide: what it rests on, on the whole of it and on each slide, and the prints it carries. */
    private fun profiled() = full().let { p ->
        val source = ProfileSource(listOf("c1", "c2"), "s1", "Brook", "M", 900000001, 3, 12, 8, "card", mapOf("c1" to "x1", "c2" to "x2"), PriorCannons(12, 8), "f1")
        p.copy(cardMedia = mapOf(900000001 to "one.png", 900000101 to "two.png"), profile = ProfileOrigin("l1", mapOf("c1" to "x1"), "How to lead", true), slides = p.slides.map { it.copy(source = source) })
    }

    /** Files older builds wrote (OldDataTest's, by the release that wrote them), their names made up. */
    private val older = listOf(
        "1.0.70" to """{"id":"pabc","name":"Parade profile","style":"BUILD_UP","theme":"arena",
            "deck":{"deckId":"d1","name":"Parade","main":[1,1,2],"groups":[{"id":"g","name":"Engine"}],"assignments":{"1":"g"}},
            "webcam":{"enabled":true,"preset":"RIGHT_COLUMN"},
            "slides":[{"id":"s1","layout":"DECK","deck":{"groups":["g"],"note":"Open these"}},
            {"id":"s2","elements":[{"id":"e","type":"TEXT","x":0.1,"y":0.1,"w":0.8,"h":0.2,"anchor":"STAGE",
              "paras":[{"runs":[{"text":"Hi","style":{"weight":700,"color":"@accent"}}]}],
              "animations":[{"id":"a","effect":"RISE"}]}],"notes":"Say hello"}]}""",
        "1.0.72, a box 800 stages wide" to """{"id":"pbad","name":"Profile","theme":"paper","slides":[{"id":"s1","elements":[
            {"id":"e","type":"TEXT","x":100,"y":200,"w":800,"h":300,"anchor":"STAGE","paras":[{"runs":[{"text":"Hi"}]}]}]}]}""",
        "1.0.71, modules without their links" to """{"id":"pmod","name":"Profile","theme":"paper","slides":[
            {"id":"s1","title":"Siding vs Marsh Choir","module":{"type":"SIDING","params":{"input":"{\"matchups\":[{\"name\":\"Marsh Choir\",\"first\":{\"out\":[1],\"into\":[9]}}]}"},"generatedAt":1},
             "elements":[{"id":"s1-title","type":"TEXT","anchor":"STAGE","paras":[{"runs":[{"text":"vs Marsh Choir"}]}]}]},
            {"id":"s2","elements":[{"id":"s2-donut","type":"CHART","anchor":"STAGE","chart":{"kind":"DONUT","labels":["A (12)"],"series":[{"name":"Cards","values":[12]}]}}]},
            {"id":"s3","layout":"END_CARD","elements":[{"id":"e1","type":"SHAPE","shape":"ROUNDED","stroke":{"color":"@line","width":3,"dash":"DASHED"},
              "paras":[{"runs":[{"text":"Next video"}]}]},{"id":"e2","type":"TEXT","paras":[{"runs":[{"text":"Thanks for watching"}]}]}]}]}""",
        "1.0.70, a camera element" to """{"id":"pcam","name":"Profile","theme":"paper","webcam":{"enabled":true},
            "slides":[{"id":"s1","layout":"CAMERA_BIG","transition":{"kind":"MORPH"},"elements":[
              {"id":"c","type":"CAMERA","x":96,"y":140,"w":1100,"h":800},
              {"id":"t","type":"TEXT","x":1260,"y":200,"w":560,"h":200,"paras":[{"runs":[{"text":"Hi, I'm\u2026"}]}]}]}]}""",
    )

    /** Files that do not read whole. */
    private val broken: List<Pair<String, String?>> = run {
        fun p(slides: String, more: String = "") = """{"id":"p","name":"Kept"$more,"slides":[$slides]}"""
        val good = """{"id":"e","type":"TEXT","x":5}"""
        listOf(
            "nothing" to null, "empty" to "", "blank" to " \n\t\u3000", "not JSON" to "{", "a list" to "[]", "a word" to "word", "an empty object" to "{}",
            "no name" to """{"id":"p","slides":[]}""", "no id" to """{"name":"n","slides":[{"id":"s"}]}""", "an id that is null" to """{"id":null,"name":"n"}""",
            "an id that is a list" to """{"id":[1],"name":"n"}""", "a name that is a list" to """{"id":"p","name":[],"slides":[{"id":"s"}]}""", "a number for an id" to """{"id":7,"name":8}""",
            "a bad theme and good slides" to p("""{"id":"s","title":"t"}""", ""","theme":[],"creator":"Rill""""),
            "one bad element" to p("""{"id":"s","title":"t","elements":[$good,{"id":"bad"},{"id":"f","type":"CARD","cards":["x"]},$good]}"""),
            "a bad element and a bad camera" to p("""{"id":"s","camera":[],"elements":[$good,7]},{"id":"s2","notes":"n","elements":[7]}"""),
            "an element past a float" to p("""{"id":"s","elements":[{"id":"e","type":"TEXT","x":1e40},$good]}"""),
            "a source with a key of a later build" to p("""{"id":"s","source":{"zone":"M","focus":900000001,"later":{"a":1},"prior":{"total":1,"target":2,"when":3}}}""", ""","profile":{"listStamp":"l","later":[1]},"cardMedia":{"900000001":"a.png"}"""),
            "a source that is no source" to p("""{"id":"s","title":"kept","source":7,"elements":[$good]},{"id":"t","title":"kept too","source":{"prior":{"total":1}}},{"id":"u","source":{"zone":"S"}}"""), "an origin with no stamp" to p("""{"id":"s","title":"t"}""", ""","profile":{"guideTitle":"g"}"""), "prints by no number" to p("""{"id":"s","title":"t"}""", ""","cardMedia":{"one":"a.png"}"""),
            "slides that are no slides" to p("""7,null,[],{},{"id":"s"},{"title":"no id"}"""), "slides that are an object" to """{"id":"p","name":"n","slides":{"id":"s"}}""",
            "elements that are an object" to p("""{"id":"s","elements":{"id":"e"}},{"id":"t"}"""), "slides that are null" to """{"id":"p","name":"n","slides":null}""",
            "a key given twice, the first bad" to """{"id":"p","name":"n","theme":[],"theme":"ink","slides":[{"id":"s","title":[],"title":"t","elements":[{"id":"e","type":7,"type":"TEXT"}]}]}""",
            "more after it" to """{"id":"p","name":"n"} x""", "a comma too many" to """{"id":"p","name":"n",}""", "keys with no quotes" to """{id:p,name:n,slides:[{id:s,elements:[{id:e,type:TEXT,x:4}]}]}""",
            "numbers written oddly, slide by slide" to p(listOf("\" 5 \"", "05", "1e1", "5.0", "\"0x1\"", "+5", "5f", "\"5d\"", "true").joinToString(",") { v -> """{"id":"s","durationMs":$v,"elements":[7,{"id":"e","type":"TEXT","cards":[$v]},{"id":"e","type":"TEXT","x":$v},{"id":"e","type":"TEXT","locked":$v}]}""" }),
            "a deck's numbers written oddly, slide by slide" to """{"id":"p","name":"n","createdAt":" 5 ","version":"\t6\n","deck":{"main":[" 7 ","8"],"assignments":{"10":"h"},"palette":" 3"},"slides":[{"id":[]}]}""",
            "a deck's key with spaces round it" to """{"id":"p","name":"n","deck":{"assignments":{" 9 ":"g"}},"slides":[{"id":[]}]}""",
            "a deck's numbers written oddly, read whole" to """{"id":"p","name":"n","deck":{"main":["8"],"assignments":{"10":"h"},"palette":" 3"},"slides":[]}""",
            "words with no quotes, slide by slide" to p("""{"id":s,"title":true,"notes":null,"elements":[7,{"id":5,"type":TEXT,"name":null,"group":null,"qr":nothing}]}"""),
            "two cameras, the last on the stage" to p("""{"id":"s","elements":[{"id":"a","type":"CAMERA","x":1,"y":2,"w":300,"h":300},$good,{"id":"b","type":"CAMERA","x":0.1,"y":0.2,"w":0.5,"h":0.05,"anchor":"STAGE"}]}"""),
        )
    }

    /** The codec writing every property, which a file leaves out at its default: so each default is one a case holds. */
    val EVERY = Json(PresentCodec.json) { encodeDefaults = true; explicitNulls = true }

    private fun codec(): List<ParityCase> = buildList {
        for (s in shapes) {
            val file = s.file.replace("<>", "{${s.needs.joinToString { "\"${it.first}\":${it.second}" }}}")
            add(ParityCase("${s.name}, every default", ask("defaults") { put("file", file) }, JsonPrimitive(EVERY.encodeToString(Presentation.serializer(), PresentCodec.decode(file)!!))))
        }
        for (s in shapes) for (key in s.needs.map { it.first } + s.has) {
            val rest = s.needs.filter { it.first != key }.joinToString("") { ",\"${it.first}\":${it.second}" }
            val file = s.file.replace("<>", "{\"$key\":<>$rest}")
            val without = s.file.replace("<>", "{${rest.removePrefix(",")}}")
            add(ParityCase("${s.name}.$key", ask("property") { put("file", file); put("without", without); put("values", strings(values)) }, buildJsonObject {
                put("without", reread(without))
                put("read", buildJsonArray { values.forEach { add(reread(file.replace("<>", it))) } })
            }))
        }
        val whole = listOf("a full one" to doc(full()), "made from a guide" to doc(profiled()), "with nothing" to doc(Presentation("p", "n"))) + older.map { "from ${it.first}" to it.second }
        for ((name, text) in whole + broken + ParityStir.documents("presentations", (whole + broken).mapNotNull { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) add(ParityCase(name, ask("decode") { put("text", text) }, buildJsonObject {
            put("read", reread(text))
            put("pretty", PresentCodec.decode(text)?.let { JsonPrimitive(PresentCodec.encode(it)) } ?: JsonNull)
        }))
        val nan = Element("e", Element.TEXT, x = 0.1f, paras = listOf(Para(listOf(Run("w", RunStyle(size = 9f))))))
        for (size in listOf("9.0", "NaN", "Infinity")) {
            val e = nan.copy(paras = listOf(Para(listOf(Run("w", RunStyle(size = size.toFloat()))))))
            add(ParityCase("words sized $size, written", ask("write") { put("size", size) }, buildJsonObject {
                put("element", answered { JsonPrimitive(PresentCodec.element(e).toString()) })
                put("file", answered { JsonPrimitive(PresentCodec.encode(Presentation("p", "n", slides = listOf(Slide("s", elements = listOf(e)))))) })
                put("elements", answered { JsonPrimitive(SlideClip.elements(listOf(e))) })
                put("slides", answered { JsonPrimitive(SlideClip.slides(listOf(Slide("s", elements = listOf(e))))) })
            }))
        }
        val objects = listOf("{}", """{"a":1,"b":{"c":1,"d":[1]},"e":"x"}""", """{"b":{"d":2,"f":{"g":1}},"a":null,"h":[]}""", """{"b":7}""", """{"b":null,"e":{"i":1}}""", """{"e":{"i":{"j":2}},"b":{"c":{}}}""")
        for (base in objects) add(ParityCase("$base with others put over it", ask("merge") { put("base", base); put("patches", strings(objects)) }, strings(objects.map {
            PresentCodec.merge(Json.parseToJsonElement(base).jsonObject, Json.parseToJsonElement(it).jsonObject).toString()
        })))
        val listed = listOf(nan, nan.copy(id = "f", anchor = Element.ANCHOR_STAGE, w = 500f))
        val clips = listOf(
            null, "", "word", SlideClip.ELEMENTS, SlideClip.SLIDES, SlideClip.ELEMENTS + "[]", SlideClip.SLIDES + "[]", " " + SlideClip.ELEMENTS + "[]", SlideClip.elements(listed),
            SlideClip.slides(listOf(Slide("s", elements = listed), Slide("t"))), SlideClip.ELEMENTS + """[{"id":"e","type":"TEXT"},{"id":"bad"}]""", SlideClip.SLIDES + """[{"id":"s","elements":[7]}]""",
            SlideClip.ELEMENTS + """[{"id":"c","type":"CAMERA","w":-5}]""", SlideClip.ELEMENTS + SlideClip.elements(listed),
        )
        val pasted = clips.filterNotNull().filter { SlideClip.readElements(it) != null || SlideClip.readSlides(it) != null }
        val shaken = ParityStir.documents("pastes", pasted.map { it.removePrefix(SlideClip.ELEMENTS).removePrefix(SlideClip.SLIDES) })
        (clips + shaken.map { SlideClip.ELEMENTS + it } + shaken.map { SlideClip.SLIDES + it }).forEachIndexed { i, text ->
            add(ParityCase("a paste, ${i + 1}", ask("paste") { put("text", text) }, buildJsonObject {
                put("elements", SlideClip.readElements(text)?.let { es -> strings(es.map(::doc)) } ?: JsonNull)
                put("slides", SlideClip.readSlides(text)?.let { ss -> strings(ss.map(::doc)) } ?: JsonNull)
            }))
        }
        // An element's place, given numbers made to break it.
        val odd = listOf(
            "NaN", "Infinity", "-Infinity", "0.0", "-0.0", "1.0", "-1.0", "3.9999998", "4.0", "4.0000005", "-4.0", "-4.0000005", "5.5", "400.0", "-3840.0", "-3840.0002", "5760.0", "5760.0005", "7680.0", "7681.0",
            "-2160.0", "-2161.0", "3240.0", "3241.0", "4320.0", "4321.0", "3.4028235E38", "-3.4028235E38", "1.4E-45",
        )
        val plain = listOf("0.25", "0.5", "0.75", "0.3", "10.0")
        val random = SplitMix(20_261_222)
        for (anchor in listOf(Element.ANCHOR_CANVAS, Element.ANCHOR_STAGE, "LATER")) {
            val rows = (0..4).flatMap { at -> odd.map { v -> plain.toMutableList().also { it[at] = v } } } + List(60) { List(5) { odd[random.below(odd.size)] } }
            add(ParityCase("places made sane on $anchor", ask("sane") { put("anchor", anchor); put("rows", strings(rows.map { it.joinToString(",") })) }, strings(rows.map { row ->
                val v = row.map { it.toFloat() }
                val e = Geometry.sane(Element("e", Element.TEXT, v[0], v[1], v[2], v[3], v[4], anchor = anchor))
                listOf(e.anchor, e.x, e.y, e.w, e.h, e.rotation).joinToString(",")
            })))
        }
        val stages = listOf(Box(48f, 48f, 1824f, 984f), Box(100.5f, 0f, 700f, 333.3f), Box(5f, 5f, 0f, 100f), Box(5f, 5f, 100f, 0f), Box(5f, 5f, -10f, 20f))
        val places = List(8) { List(4) { random.between(-300, 900).toFloat() / 256f } }.map { (x, y, w, h) -> Box(x, y, w, h) } + Box(120f, 80f, 640f, 360f)
        for (anchor in listOf(Element.ANCHOR_CANVAS, Element.ANCHOR_STAGE)) for (stage in stages) {
            add(ParityCase("places on $anchor of ${text(stage)}", ask("place") { put("anchor", anchor); put("stage", text(stage)); put("boxes", strings(places.map(::text))) }, strings(places.map { b ->
                val e = Element("e", Element.TEXT, b.x, b.y, b.w, b.h, anchor = anchor)
                val moved = Geometry.place(e, Box(200f, 90f, 333f, 77f), stage)
                val flat = Geometry.toCanvas(e, stage)
                "${text(Geometry.box(e, stage))} | ${moved.anchor} ${moved.x},${moved.y},${moved.w},${moved.h} | ${flat.anchor} ${flat.x},${flat.y},${flat.w},${flat.h}"
            })))
        }
        val both = Presentation("p", "n", slides = listOf(Slide("s", elements = listed), Slide("t", elements = listOf(nan.copy(y = Float.NaN)))))
        add(ParityCase("a presentation's places made sane", ask("saneAll"), JsonPrimitive(doc(Geometry.sane(both)))))
    }

    // ---- present-themes -----------------------------------------------------------------------------------------------

    private val themeConstants = listOf(
        Theme.HIGHLIGHT_GLOW, Theme.HIGHLIGHT_OUTLINE, Theme.HIGHLIGHT_LIFT, Theme.TOKENS.joinToString(), Themes.NEUE, Themes.NEUE_INK, Themes.PAPER, Themes.INK, Themes.ARENA, Themes.NEON, Themes.DUEL, Themes.CLEAN,
        Themes.MASTER, Themes.MASTER_DARK, SlideFonts.INSTRUMENT, SlideFonts.INTER, SlideFonts.MONO, SlideFonts.BEBAS, SlideFonts.OSWALD, SlideFonts.PLAYFAIR, SlideFonts.MARKER, SlideFonts.all.joinToString(),
        ChartInks.MIN_CONTRAST.toString(), ChartInks.MIN_DISTANCE.toString(), ChartInks.MIN_ON_BACKGROUND.toString(),
    )

    private fun line(t: Theme): String = listOf(t.id, t.name, t.colors.entries.joinToString(";"), t.headingFont, t.bodyFont, t.backgroundTo, t.dim, t.highlight, t.capsTitles, t.flat).joinToString("|")

    private fun line(inks: List<ChartInk>): String = inks.joinToString(",") { "${it.argb}${if (it.hatched) "h" else ""}" }

    private fun themes(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(themeConstants)))
        add(ParityCase("every theme", ask("all"), strings(Themes.all.map(::line))))
        val names = Themes.all.map { it.id } + Themes.all.map { it.name } + listOf(
            "NEUE UI", "neue_paper", "Neue Light", "neue dark", "neue-ui-dark", "Neue_Ink", "neue-", "MASTER", " master ui ", "Master_UI", "masterui", "master-light", "Master UI Light", "master dark", "MASTERUI-DARK", "Arena\u00a0", "ARENA", "neon ", "duels", "", "clean-", "\u0130NK", "Clean Up",
        )
        add(ParityCase("themes by name", ask("named") { put("names", strings(names)) }, buildJsonObject {
            put("named", strings(names.map { Themes.named(it)?.id }))
            put("of", strings(names.map { Themes.of(it).id }))
        }))
        val words = Theme.TOKENS + SlideFonts.all + listOf("", "later", "transparent", "Inter")
        add(ParityCase("words for tokens and faces", ask("words") { put("words", strings(words)) }, buildJsonObject {
            put("tokens", strings(words.map(Theme::tokenName)))
            put("faces", strings(words.map(SlideFonts::name)))
            put("neon", strings(words.map(Themes.of(Themes.NEON)::color)))
            put("no text", strings(words.map(Themes.of(Themes.NEON).copy(colors = mapOf("bg" to "#1"))::color)))
        }))
        val overs = listOf(
            null, ThemeOverride(), ThemeOverride(mapOf("accent" to "#010203", "later" to "#FFF")), ThemeOverride(headingFont = SlideFonts.MARKER), ThemeOverride(bodyFont = "gone"),
            ThemeOverride(dim = 0f, flat = true), ThemeOverride(flat = false),
        )
        for (theme in listOf(Themes.INK, "gone")) for ((i, over) in overs.withIndex()) {
            val p = Presentation("p", "n", theme = theme, themeOverride = over)
            add(ParityCase("$theme changed, ${i + 1}", ask("over") { put("doc", doc(p)) }, buildJsonObject { put("theme", line(Themes.of(p))); put("inks", line(ChartInks.of(Themes.of(p)))) }))
        }
        val colours = listOf(
            null, "", " ", "#123", "123", "#abc", "#12345", "#123456", "123456", "#80123456", "80123456", "#1234567", "#123456789", "@accent", " @accent ", "@later", "@", "@transparent", "@none", "@ accent", "#GGG", "#ggg123",
            "-1234567", "+1234567", "#-1234567", "-12", "#+12345", "\uff11\uff12\uff13\uff14\uff15\uff16", "\u0661\u0662\u0663", "##123", "# 123", "\u00a0#123456\u00a0", "#FFFFFFFF", "#00000000", "\ud83d\ude001", "\uff21\uff42\uff23",
        )
        add(ParityCase("colours read", ask("argb") { put("colours", strings(colours)) }, strings(colours.map { SlideColor.argb(it, Themes.of(Themes.DUEL))?.toString() })))
        add(ParityCase("a token of a theme whose colour is no colour", ask("badTheme"), strings(listOf("@bg", "@later").map { SlideColor.argb(it, Themes.of(Themes.DUEL).copy(colors = mapOf("bg" to "red")))?.toString() })))
        val random = SplitMix(20_261_223)
        val pairs = listOf(0xFF000000 to 0xFFFFFFFF, 0xFFFFFFFF to 0xFF000000, 0L to 0L, 0x80FFFFFF to 0xFF0A0A0A, 0xFF0B0B0B to 0xFF0A0A0A) + List(60) { (random.next() and 0xFFFFFFFF) to (random.next() and 0xFFFFFFFF) }
        val steps = listOf(-1f, 0f, 0.3f, 0.42f, 0.5f, 0.66f, 1f, 2f, Float.NaN)
        pairs.chunked(13).forEachIndexed { i, some ->
            add(ParityCase("two colours, ${i + 1}", ask("pairs") { put("pairs", buildJsonArray { some.forEach { (a, b) -> add(buildJsonArray { add(a); add(b) }) } }); put("steps", strings(steps.map { it.toString() })) }, buildJsonArray {
                for ((a, b) in some) add(buildJsonObject {
                    put("hex", SlideColor.toHex(a))
                    put("luminance", near(SlideColor.luminance(a)))
                    put("contrast", near(SlideColor.contrast(a, b)))
                    put("faded", steps.joinToString(",") { SlideColor.faded(a, it).toString() })
                    put("distance", ParityJson.double(ChartInks.distance(a, b)))
                    put("mix", steps.filter { !it.isNaN() }.joinToString(",") { ChartInks.mix(a, b, it).toString() })
                    put("visible", ChartInks.visible(a, b))
                    put("apart", ChartInks.apart(ChartInk(a), ChartInk(b)))
                    put("hatched", ChartInks.apart(ChartInk(a), ChartInk(a, true)))
                })
            }))
        }
        add(ParityCase("every theme's inks", ask("inks"), strings(Themes.all.map { line(ChartInks.of(it)) })))
        // Themes recoloured at random, near enough to one another that some inks cannot be told apart.
        val near = List(80) {
            val base = random.next() and 0xFFFFFF
            fun colour(reach: Int): String = SlideColor.toHex(0xFF000000 or listOf(16, 8, 0).fold(0L) { v, s -> v or ((((base shr s) and 0xFF).toInt() + random.between(-reach, reach)).coerceIn(0, 255).toLong() shl s) })
            val reach = listOf(20, 60, 120, 255)[it % 4]
            Presentation("p", "n", theme = if (it % 5 == 0) Themes.PAPER else Themes.CLEAN, themeOverride = ThemeOverride(listOf("bg", "text", "accent", "accent2", "accent3", "accent4").associateWith { colour(reach) }))
        }
        add(ParityCase("themes recoloured, their inks", ask("recoloured") { put("docs", strings(near.map(::doc))) }, strings(near.map { line(ChartInks.of(Themes.of(it))) })))
        val inks = ChartInks.of(Themes.of(Themes.ARENA))
        val places = listOf(-9, -1, 0, 1, 7, 8, 17, Int.MIN_VALUE, Int.MAX_VALUE)
        add(ParityCase("inks round again", ask("at") { put("places", ints(places)) }, buildJsonObject {
            put("ink", line(places.map { ChartInks.at(inks, it) }))
            put("none", answered { JsonPrimitive(ChartInks.at(emptyList(), 1).toString()) })
        }))
        // Seven colours for the groups: two alike, one the background's own.
        val markers = listOf(0xF5B82E, 0x3FA7FF, 0xF5B82F, 0x0E1A2B, 0x4CD6A0, 0x80FF5A5F, 0x222222)
        for ((i, groups) in listOf(null, emptyList(), listOf(0, 1, 4), listOf(0, 0, 2, 1), listOf(3, 6, 0, 1), listOf(5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5), listOf(1, 1), listOf(4, 0, 1, 5, 0, 3, 2, 6, 4)).withIndex()) {
            add(ParityCase("inks for groups, ${i + 1}", ask("groups") { put("groups", groups?.let(::ints) ?: JsonNull); put("markers", buildJsonArray { markers.forEach { add(it) } }) }, buildJsonArray {
                for (n in listOf(0, 3, 12)) add(line(ChartInks.forGroups(n, groups, { markers[it] }, inks, 0xFF0E1A2B)))
                add(answered { JsonPrimitive(line(ChartInks.forGroups(2, groups, { markers[it] }, emptyList(), 0xFF0E1A2B))) })
            }))
        }
    }

    // ---- present-layouts ----------------------------------------------------------------------------------------------

    private val layoutConstants = listOf(
        Presentation.STYLE_SPOTLIGHT, Presentation.STYLE_SLIDES, Presentation.STYLE_BUILD_UP, Presentation.STYLES.joinToString(), Presentation.WIDTH.toString(), Presentation.HEIGHT.toString(),
        DeckSnapshot.SECTION_MAIN, DeckSnapshot.SECTION_EXTRA, DeckSnapshot.SECTION_SIDE, DeckFocus.NOTE_AUTO, DeckFocus.NOTE_SIDE, DeckFocus.NOTE_BOTTOM, DeckFocus.NOTE_NONE, Slide.CAMERA_DEFAULT,
        Slide.CAMERA_HIDDEN, Slide.CAMERA_CUSTOM, Element.TEXT, Element.SHAPE, Element.IMAGE, Element.CARD, Element.CARDS, Element.DECK, Element.CAMERA, Element.TABLE, Element.CHART, Element.STAT,
        Element.QR, Element.TYPES.joinToString(), Element.ANCHOR_CANVAS, Element.ANCHOR_STAGE, Element.ROLE_TITLE, Element.ROLE_SUBTITLE, Element.ROLE_BODY, Element.ROLE_CAPTION, Element.ROLE_NONE,
        Element.FIT_SHRINK, Element.FIT_NONE, Element.FIT_COVER, Element.FIT_CONTAIN, Element.V_TOP, Element.V_MIDDLE, Element.V_BOTTOM, Element.SHAPE_RECT, Element.SHAPE_ROUNDED,
        Element.SHAPE_ELLIPSE, Element.SHAPE_TRIANGLE, Element.SHAPE_DIAMOND, Element.SHAPE_STAR, Element.SHAPE_CHEVRON, Element.SHAPE_ARROW, Element.SHAPE_LINE, Element.SHAPE_ARROW_LINE,
        Element.SHAPE_CALLOUT, Element.SHAPES.joinToString(), Element.CARDS_ROW, Element.CARDS_FAN, Element.CARDS_GRID, Para.ALIGN_LEFT, Para.ALIGN_CENTER, Para.ALIGN_RIGHT, Para.LIST_NONE,
        Para.LIST_BULLET, Para.LIST_NUMBER, Fill.SOLID, Fill.LINEAR, Fill.RADIAL, Stroke.DASH_SOLID, Stroke.DASH_DASHED, Stroke.DASH_DOTTED, Chart.BAR, Chart.COLUMN, Chart.PIE, Chart.DONUT,
        Chart.LINE, Anim.ENTRANCE, Anim.EMPHASIS, Anim.EXIT, Anim.FADE, Anim.RISE, Anim.DROP, Anim.ZOOM, Anim.WIPE, Anim.FLY_LEFT, Anim.FLY_RIGHT, Anim.TYPE, Anim.PULSE, Anim.GROW, Anim.SPIN,
        Anim.GLOW, Anim.ENTRANCE_EFFECTS.joinToString(), Anim.EMPHASIS_EFFECTS.joinToString(), Anim.EXIT_EFFECTS.joinToString(), Anim.ON_CLICK, Anim.WITH_PREVIOUS, Anim.AFTER_PREVIOUS,
        Transition.NONE, Transition.FADE, Transition.PUSH, Transition.COVER, Transition.ZOOM, Transition.MORPH, Transition.KINDS.joinToString(), Transition.OFFERED.joinToString(), Transition.LEFT,
        Transition.RIGHT, Transition.UP, Transition.DOWN, WebcamZone.TOP_LEFT, WebcamZone.TOP_RIGHT, WebcamZone.BOTTOM_LEFT, WebcamZone.BOTTOM_RIGHT, WebcamZone.LEFT_COLUMN, WebcamZone.RIGHT_COLUMN,
        WebcamZone.CUSTOM, WebcamZone.PRESETS.joinToString(), WebcamZone.SIZE_S, WebcamZone.SIZE_M, WebcamZone.SIZE_L, WebcamZone.SHAPE_RECT, WebcamZone.SHAPE_ROUNDED, WebcamZone.SHAPE_CIRCLE,
        WebcamZone.SHAPE_PILL, WebcamZone.SHAPES.joinToString(), WebcamZone.FILL_NONE, WebcamZone.FILL_THEME, WebcamZone.FILL_CHROMA, WebcamZone.CHROMA, SlideLayouts.BLANK, SlideLayouts.TITLE,
        SlideLayouts.TITLE_BODY, SlideLayouts.TWO_COLUMN, SlideLayouts.SECTION, SlideLayouts.BIG_NUMBER, SlideLayouts.CARD_FOCUS, SlideLayouts.CARDS_ROW, SlideLayouts.IMAGE_FULL, SlideLayouts.QUOTE,
        SlideLayouts.CAMERA_BIG, SlideLayouts.END_CARD, SlideLayouts.DECK, SlideLayouts.all.joinToString(), Ease.LINEAR, Ease.OUT, Ease.IN, Ease.IN_OUT, Placeholders.BLANK,
    )

    private fun layouts(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(layoutConstants)))
        val words = Presentation.STYLES + SlideLayouts.all + Element.TYPES + Element.SHAPES + Anim.ENTRANCE_EFFECTS + Anim.EMPHASIS_EFFECTS + Transition.KINDS + WebcamZone.PRESETS + WebcamZone.SHAPES +
            listOf(Anim.ON_CLICK, Anim.WITH_PREVIOUS, Anim.AFTER_PREVIOUS, "", "later", "title")
        add(ParityCase("words", ask("words") { put("words", strings(words)) }, buildJsonObject {
            put("style", strings(words.map(Presentation::styleName)))
            put("styleLine", strings(words.map(Presentation::styleLine)))
            put("layout", strings(words.map(SlideLayouts::name)))
            put("type", strings(words.map(Element::typeName)))
            put("shape", strings(words.map(Element::shapeName)))
            put("effect", strings(words.map(Anim::effectName)))
            put("trigger", strings(words.map(Anim::triggerName)))
            put("transition", strings(words.map(Transition::kindName)))
            put("preset", strings(words.map(WebcamZone::presetName)))
            put("zone", strings(words.map(WebcamZone::shapeName)))
        }))
        for (layout in SlideLayouts.all + "LATER") add(ParityCase("a slide of $layout", ask("slide") { put("layout", layout); put("seed", 5) }, strings(DuelRandom.forEntry(5, 0).let { r -> listOf(doc(SlideLayouts.slide(layout, r)), PresentIds.next("x", r)) })))
        add(ParityCase("ids", ask("ids"), strings(DuelRandom.forEntry(6, 0).let { r -> List(20) { PresentIds.next(if (it % 2 == 0) "s" else "", r) } })))
        val times = listOf(Float.NaN, -1f, -0f, 0f, 1f, 1.5f) + List(33) { it / 32f } + listOf(0.49999997f, 0.333f, 0.777f)
        for (curve in listOf(Ease.LINEAR, Ease.OUT, Ease.IN, Ease.IN_OUT, "LATER")) add(ParityCase("eased $curve", ask("ease") { put("curve", curve); put("times", strings(times.map { it.toString() })) }, strings(times.map { Ease.apply(curve, it).toString() })))
        val held = listOf(
            Element("e", Element.STAT, stat = Placeholders.stat), Element("e", Element.STAT, stat = Placeholders.stat.copy(label = "x", sub = "")), Element("e", Element.STAT), Element("e", Element.STAT, stat = Placeholders.stat.copy(value = "-")),
            Element("e", Element.TABLE, table = Placeholders.table), Element("e", Element.TABLE), Element("e", Element.TABLE, table = Placeholders.table.dropLast(1)), Element("e", Element.CHART, chart = Placeholders.chart),
            Element("e", Element.CHART, chart = Placeholders.chart.copy(max = 99f)), Element("e", Element.CHART), Element("e", Element.CHART, chart = Chart()), Element("e", Element.TEXT, stat = Placeholders.stat),
        )
        add(ParityCase("placeholders", ask("placeholders") { put("elements", strings(held.map(::doc))) }, buildJsonArray { held.forEach { add(Placeholders.untouched(it)) } }))
        fun words(vararg lines: String) = lines.map { l -> Para(l.split("|").map { Run(it) }) }
        val dashed = Stroke("@line", 3f, Stroke.DASH_DASHED)
        val said = listOf(
            Element("e", Element.SHAPE, stroke = dashed, paras = words("Next video")), Element("e", Element.SHAPE, stroke = dashed, paras = words(" Sub|scribe\u00a0")), Element("e", Element.SHAPE, stroke = Stroke(), paras = words("Subscribe")),
            Element("e", Element.TEXT, stroke = dashed, paras = words("Subscribe")), Element("e", Element.SHAPE, paras = words("Subscribe")), Element("e", Element.SHAPE, stroke = dashed, paras = words("Next", "video")),
            Element("e", Element.TEXT, guide = true), Element("e", Element.TEXT, paras = words("one|two", "", "three")), Element("e", Element.TEXT), Element("e", Element.SHAPE, stroke = dashed, paras = words("subscribe")),
        )
        add(ParityCase("an element's words", ask("said") { put("elements", strings(said.map(::doc))) }, buildJsonArray { said.forEach { add(buildJsonArray { add(it.plainText); add(it.isGuide) }) } }))
        val p = Presentation("p", "n", deck = deck, slides = listOf(Slide("a"), Slide("b", deck = DeckFocus()), Slide("c", deck = DeckFocus(), hidden = true), Slide("b", title = "again", elements = said.take(2).mapIndexed { i, e -> e.copy(id = "e$i") })))
        val ids = listOf("a", "b", "c", "gone", "", "e0", "e1")
        add(ParityCase("lookups", ask("lookups") { put("doc", doc(p)); put("ids", strings(ids)) }, buildJsonObject {
            put("slide", strings(ids.map { p.slide(it)?.let(::doc) }))
            put("index", ints(ids.map(p::indexOf)))
            put("deckSlides", strings(p.deckSlides.map { it.id }))
            put("isDeck", buildJsonArray { p.slides.forEach { add(it.isDeck) } })
            put("element", strings(ids.map { p.slides[3].element(it)?.id }))
        }))
        val ties = deck.copy(groups = listOf(SnapGroup("b", "B", 1, 1), SnapGroup("a", "A", 2, 1), SnapGroup("\ue000", "Z", 3, 1), SnapGroup("\ud83d\ude00", "Y", 4, 1), SnapGroup("a", "Twice", 5, 0), SnapGroup("c", "C", 6, -1)))
        val cards = deck.distinct + 900000099
        for ((name, d) in listOf("the deck" to deck, "groups that tie" to ties, "no deck" to DeckSnapshot(), "a side deck alone" to DeckSnapshot(side = listOf(3, 3))))
            add(ParityCase("a snapshot, $name", ask("snapshot") { put("doc", doc(Presentation("p", "n", deck = d))); put("cards", ints(cards)); put("ids", strings(ids)) }, buildJsonObject {
                put("isEmpty", d.isEmpty)
                put("groupOf", strings(cards.map(d::groupOf)))
                put("group", strings(ids.map { d.group(it)?.name }))
                put("ordered", strings(d.ordered().map { it.name }))
                put("distinct", ints(d.distinct))
                put("sections", buildJsonArray { listOf("M", "E", "S", "m", "").forEach { add(ints(d.section(it))) } })
            }))
        val focuses = listOf(DeckFocus(), DeckFocus(all = true), DeckFocus(groups = listOf("g")), DeckFocus(cards = listOf(1)), DeckFocus(copies = listOf("M:1#0")), DeckFocus(title = "t", note = "n", sections = listOf("M")))
        add(ParityCase("a focus on nothing", ask("focus") { put("docs", strings(focuses.map { doc(Slide("s", deck = it)) })) }, buildJsonArray { focuses.forEach { add(it.isEmpty) } }))
        add(ParityCase("the theme a new one starts in", ask("start"), strings(listOf(PresentPrefs(), PresentPrefs(theme = "neon", themeChosen = true)).flatMap { listOf(it.startTheme(false), it.startTheme(true)) })))
        add(ParityCase("made with nothing said", ask("defaults"), strings(listOf(
            doc(Slide("s", background = Fill.solid("#123"), elements = listOf(Element("e", "TEXT", paras = listOf(Para.of("w"), Para.of("x", RunStyle(caps = true), Para.ALIGN_RIGHT)))))), Element("e", "TEXT").lineOf(), "${Placeholders.stat}",
        ))))
    }

    private fun Element.lineOf(): String = "$x,$y,$w,$h"
}

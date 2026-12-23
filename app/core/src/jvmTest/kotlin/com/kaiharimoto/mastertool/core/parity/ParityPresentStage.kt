package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.parity.ParityPresent.ask
import com.kaiharimoto.mastertool.core.parity.ParityPresent.doc
import com.kaiharimoto.mastertool.core.parity.ParityPresent.ints
import com.kaiharimoto.mastertool.core.parity.ParityPresent.strings
import com.kaiharimoto.mastertool.core.parity.ParityPresent.text
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileSource
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SnapGroup
import com.kaiharimoto.mastertool.core.present.ThemeOverride
import com.kaiharimoto.mastertool.core.present.play.Builds
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.mastertool.core.present.play.ElementState
import com.kaiharimoto.mastertool.core.present.play.Morph
import com.kaiharimoto.mastertool.core.present.play.StageTween
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.DeckStage
import com.kaiharimoto.mastertool.core.present.stage.SlideCamera
import com.kaiharimoto.mastertool.core.present.stage.StageFrame
import com.kaiharimoto.mastertool.core.present.stage.WebcamLayout
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.7a, Present's stage and show.
 *
 * present-stage: a box's arithmetic; the camera's zone in every preset, size and shape and the room it leaves; the camera
 * on one slide; and a deck's frames, told three ways, step by step, on stages of many shapes.
 * present-show: a slide's builds in steps and every element at many moments of the clock; the show moved through; the
 * deck's glide between frames; and Morph.
 *
 * A frame is written as a line a card, so a card that moved is one line.
 */
internal object ParityPresentStage {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("present-stage", "com.kaiharimoto.mastertool.core.present.stage: Box, WebcamZone, WebcamLayout, SlideCamera, DeckStage", stage()),
        ParityLane("present-show", "com.kaiharimoto.mastertool.core.present.play: Builds, ElementState, CompiledShow, StageTween, Morph", show()),
    )

    fun lines(f: StageFrame?): JsonArray = strings(
        if (f == null) listOf(null) else f.cards.map { c -> listOf(c.key, c.id, text(c.box), c.alpha, c.emphasis, c.group, c.outer, c.badge).joinToString(" ") } +
            f.labels.map { l -> listOf("label", l.group, l.text, l.color, text(l.box), l.alpha).joinToString(" ") } +
            listOfNotNull(f.note?.let { "note ${it.title}|${it.text}|${text(it.box)}" }) +
            "colours ${f.colors.entries.joinToString(";")}",
    )

    // ---- present-stage ------------------------------------------------------------------------------------------------

    private val constants = listOf(
        WebcamLayout.SAFE.toString(), WebcamLayout.GAP.toString(), SlideCamera.MIN.toString(), DeckStage.CARD_ASPECT.toString(), DeckStage.GAP_SHARE.toString(), DeckStage.LABEL_SHARE.toString(),
        DeckStage.SIDE_LANE.toString(), DeckStage.BOTTOM_LANE.toString(), DeckStage.ONE_CARD.toString(),
    )

    private val stages = listOf(Box(48f, 48f, 1824f, 984f), Box(48f, 48f, 1200f, 984f), Box(48f, 48f, 1824f, 500f), Box(700.5f, 100.25f, 400f, 900f))

    /** Decks of made-up cards, by the shape of their sections. */
    private val decks: List<Pair<String, DeckSnapshot>> = run {
        fun ids(from: Int, n: Int, copies: Int = 3) = List(n) { 900000000 + from + it / copies }
        val groups = listOf(SnapGroup("a", "Openers", 0, 0), SnapGroup("b", "Bridges", 1, 1), SnapGroup("c", "Closers, a name longer than its cards", 2, 2))
        val by = (0..13).associate { (900000000 + it) to listOf("a", "a", "a", "b", "b", "c", "b", "a", "c", "none")[it % 10] } + mapOf(900000101 to "b", 900000201 to "c")
        val whole = DeckSnapshot(name = "Whole", main = ids(0, 40), extra = ids(100, 15, 1), side = ids(200, 15, 2), groups = groups, assignments = by, fitted = listOf(900000002, 900000001))
        listOf(
            "forty, Fitted" to whole, "forty, Separate" to whole.copy(arrangement = "SEPARATE"), "forty, as is" to whole.copy(arrangement = "AS_IS"), "forty, no groups" to whole.copy(groups = emptyList()),
            "sixty, no extra" to whole.copy(main = ids(0, 60), extra = emptyList(), side = ids(200, 3)), "the main deck alone" to whole.copy(extra = emptyList(), side = emptyList(), arrangement = "LATER"),
            "the extra deck alone" to whole.copy(main = emptyList(), side = emptyList()), "extra and side" to whole.copy(main = emptyList(), extra = ids(100, 4, 1)), "the side deck alone" to whole.copy(main = emptyList(), extra = emptyList(), side = ids(200, 17)),
            "three cards" to whole.copy(main = ids(0, 3, 1), extra = ids(100, 1), side = emptyList()), "one card" to DeckSnapshot(main = listOf(900000001)), "nothing" to DeckSnapshot(),
        )
    }

    private val steps = listOf(
        DeckFocus(all = true, title = "The deck"), DeckFocus(groups = listOf("a"), title = " Openers ", note = "Any two\nof these "), DeckFocus(cards = listOf(900000004, 900000101, 900000201), note = "The bridge"),
        DeckFocus(copies = listOf("M:900000005#1", "M:900000005#2", "S:900000200#0"), notePlace = DeckFocus.NOTE_SIDE, title = "Two copies"), DeckFocus(all = true, sections = listOf("M"), notePlace = DeckFocus.NOTE_BOTTOM, note = "Main"),
        DeckFocus(groups = listOf("b", "gone"), cards = listOf(1), notePlace = DeckFocus.NOTE_NONE, note = "unseen"), DeckFocus(), DeckFocus(cards = listOf(900000001), title = "One"), DeckFocus(cards = listOf(900000101), sections = listOf("E")), DeckFocus(title = "Nobody", note = "None of these"),
    )

    private fun stage(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(constants)))
        val odd = listOf(Box(0f, 0f, 10f, 20f), Box(5f, 5f, 10f, 5f), Box(10f, 0f, 5f, 5f), Box(-3.5f, 2f, 0f, 4f), Box(1f, 1f, -4f, -2f), Box(4f, 6f, 2.2f, 3.3f), Box(100f, 100f, 1f, 1f), Box(0f, 20f, 10f, 1f), Box(-0f, 0f, 0.1f, 1e10f))
        val aspects = listOf(-1f, 0f, 0.5f, 1f, 1.7777778f, 30f)
        for (a in odd) add(ParityCase("a box, ${text(a)}", ask("box") { put("box", text(a)); put("others", strings(odd.map(::text))); put("aspects", strings(aspects.map { it.toString() })) }, buildJsonObject {
            put("sides", listOf(a.right, a.bottom, a.cx, a.cy, a.area).joinToString(","))
            put("inset", strings(listOf(0f, 1f, 4f, -2f).map { text(a.inset(it)) }))
            put("contains", odd.joinToString("") { b -> listOf(b.x to b.y, b.right to b.bottom, b.cx to b.cy).joinToString("") { (x, y) -> if (a.contains(x, y)) "1" else "0" } })
            put("intersects", odd.joinToString("") { if (a.intersects(it)) "1" else "0" })
            put("intersection", strings(odd.map { text(a.intersection(it)) }))
            put("union", strings(odd.map { text(a.union(it)) }))
            put("fitted", strings(aspects.map { text(a.fitted(it)) }))
            put("lerp", strings(listOf(0f, 0.3f, 1f, 1.5f).map { text(a.lerp(odd[5], it)) }))
        }))
        add(ParityCase("round boxes", ask("around") { put("boxes", strings(odd.map(::text))) }, strings((0..odd.size).map { text(Box.around(odd.take(it))) })))
        val zones = buildList {
            for (preset in WebcamZone.PRESETS + "LATER") for (size in listOf("S", "M", "L", "XL")) add(WebcamZone(true, preset, size))
            for (shape in WebcamZone.SHAPES + "LATER") add(WebcamZone(true, WebcamZone.BOTTOM_LEFT, "", shape = shape))
            add(WebcamZone()); add(WebcamZone(true, WebcamZone.CUSTOM, box = Box(100f, 200f, 640f, 360f))); add(WebcamZone(true, WebcamZone.CUSTOM, box = Box(-50f, 5000f, 10f, 5000f)))
            add(WebcamZone(true, WebcamZone.CUSTOM, box = Box(1900f, 0f, 3000f, 119f), shape = WebcamZone.SHAPE_CIRCLE)); add(WebcamZone(true, WebcamZone.TOP_LEFT, box = Box(700f, 300f, 500f, 480f)))
        }
        val cameras = listOf("DEFAULT", "HIDDEN", "CUSTOM", "TOP_LEFT", "LEFT_COLUMN", "LATER", "")
        for (z in zones) {
            val slide = Slide("s")
            add(ParityCase("the camera, ${z.preset} ${z.size} ${z.shape} ${text(z.box)} ${z.enabled}", ask("zone") { put("doc", doc(Presentation("p", "n", webcam = z, slides = listOf(slide)))); put("cameras", strings(cameras)) }, buildJsonArray {
                for (camera in cameras) {
                    val p = Presentation("p", "n", webcam = z)
                    val own = SlideCamera.zone(p, slide.copy(camera = camera, cameraBox = Box(300f, 0f, 400f, 1080f)))
                    val zone = WebcamLayout.zone(z, camera)
                    add(buildJsonObject {
                        put("zone", text(zone)); put("own", text(own))
                        put("bands", strings(WebcamLayout.bands(zone).map(::text)))
                        put("stages", strings(listOf(null, -1f, 0f, 0.4f, 1.4f, 3f, 9f, Float.NaN).map { text(WebcamLayout.stage(zone, it)) }))
                        put("stageOf", text(WebcamLayout.stageOf(p, camera, 1.4f)))
                    })
                }
            }))
        }
        val areas = listOf(Box(0f, 0f, 100f, 100f), Box(0f, 0f, 300f, 300f), Box(500f, 500f, 400f, 300f))
        val held = listOf(Box(50f, 50f, 10f, 10f), Box(120f, 120f, 60f, 60f), Box(600f, 600f, 100f, 100f), Box(100f, 0f, 1f, 300f), Box(900f, 500f, 10f, 10f), Box(500f, 700f, 400f, 100f))
        add(ParityCase("bands of other areas", ask("bands") { put("areas", strings(areas.map(::text))); put("zones", strings(held.map(::text))) }, strings(areas.flatMap { a ->
            held.map { z -> WebcamLayout.bands(z, a).joinToString(" ", transform = ::text) + " > " + text(WebcamLayout.stage(z, null, a)) + " > " + text(WebcamLayout.stage(z, 1f, a)) }
        })))
        val moved = held + odd + Box(Float.NaN, 0f, 200f, 200f) + Box(5000f, 5000f, 5000f, 5000f)
        add(ParityCase("a camera dragged", ask("camera") { put("boxes", strings(moved.map(::text))) }, buildJsonObject {
            put("clamp", strings(moved.map { text(SlideCamera.clamp(it)) }))
            put("moved", doc(SlideCamera.moved(Slide("s", camera = "HIDDEN"), moved[1])))
            put("big", text(SlideCamera.BIG))
        }))
        val cam = Element("c", Element.CAMERA, 96f, 140f, 1100f, 800f)
        val folds = listOf(listOf(cam), listOf(cam, Element("t", Element.TEXT), cam.copy(id = "d", x = 0f)), listOf(cam.copy(anchor = Element.ANCHOR_STAGE, x = 0.5f, y = 0.5f, w = 0.25f, h = 0.5f)), listOf(Element("t", Element.TEXT)), emptyList())
        val p = Presentation("p", "n", slides = folds.mapIndexed { i, es -> Slide("s$i", elements = es) })
        add(ParityCase("camera elements folded", ask("fold") { put("doc", doc(p)) }, JsonPrimitive(doc(SlideCamera.fold(p)))))
        addAll(drawnStages())
        val keys = listOf("M:900000001#0", "E:5#2", "7", ":8", "9#1", "M:x#0", "", "a:b:3#1", "M:4", "M:2147483648#0", "M:\u0665#1")
        add(ParityCase("keys", ask("keys") { put("keys", strings(keys)) }, buildJsonObject {
            put("ids", strings(keys.map { DeckStage.idOf(it)?.toString() }))
            put("key", DeckStage.key("M", 900000001, 2))
        }))
        for ((name, deck) in decks) {
            val doc = doc(Presentation("p", "n", deck = deck))
            val docs = strings(steps.map { doc(Slide("s", deck = it)) })
            add(ParityCase("$name, its copies", ask("copies") { put("doc", doc); put("steps", docs) }, buildJsonObject {
                put("copies", strings(DeckStage.copies(deck).map { "${it.key} ${it.id} ${it.section}" }))
                put("focused", strings(steps.map { DeckStage.focused(deck, it).joinToString(",") }))
                put("revealed", strings((-1..steps.size).map { DeckStage.revealed(deck, steps, it).joinToString(",") }))
            }))
            // Every step in every style on one stage; then one step of each on the others.
            fun tell(style: String, step: Int, stage: Box, overview: Boolean, dim: Float) {
                add(ParityCase("$name, $style step $step on ${text(stage)}${if (overview) ", the overview" else ""}", ask("frame") {
                    put("doc", doc); put("steps", docs); put("style", style); put("step", step); put("stage", text(stage)); put("overview", overview); put("dim", dim.toString())
                }, lines(DeckStage.frame(deck, steps, style, step, stage, overview, dim))))
            }
            val full = name.startsWith("forty, Fitted")
            for (style in Presentation.STYLES) {
                for (step in if (full) steps.indices.toList() + steps.size else listOf(0, 2)) tell(style, step, stages[0], false, 0.28f)
                tell(style, if (full) 3 else 1, stages[1 + Presentation.STYLES.indexOf(style)], full, 0.2f)
            }
            if (!full) continue
            for (style in Presentation.STYLES + "LATER") tell(style, 2, stages[0], true, 0.24f)
            val some = DeckStage.revealed(deck, steps, 2)
            val areas2 = listOf(stages[3], Box(0f, 0f, 300f, 2000f), Box(0f, 0f, 3000f, 200f), Box(0f, 0f, 0f, 10f), Box(0f, 0f, 10f, -1f))
            for ((i, area) in areas2.withIndex()) add(ParityCase("the whole deck on area ${i + 1}", ask("whole") { put("doc", doc); put("area", text(area)); put("only", strings(some)); put("sections", strings(listOf("E", "S"))) }, buildJsonObject {
                put("whole", lines(DeckStage.whole(deck, area)))
                put("only", lines(DeckStage.whole(deck, area, only = some.toSet())))
                put("sections", lines(DeckStage.whole(deck, area, sections = listOf("E", "S"))))
            }))
        }
    }

    /** Decks and stages drawn from a seed: which layout a deck takes turns on hairs that chosen stages miss. */
    private fun drawnStages(): List<ParityCase> = List(24) { n ->
        val random = SplitMix(20_261_230L + n)
        val groups = List(random.below(5)) { SnapGroup("g$it", "Group $it", it, random.below(3)) }
        fun some(from: Int, most: Int) = List(random.below(most + 1)) { 900000000 + from + random.below(1 + most / 2) }.let { if (n % 2 == 0) it.sorted() else it }
        val deck = DeckSnapshot(
            main = some(0, listOf(60, 12)[n % 2]), extra = if (n % 3 == 0) emptyList() else some(100, 15), side = if (n % 4 == 0) emptyList() else some(200, 15), groups = groups,
            assignments = if (groups.isEmpty()) emptyMap() else (0..30).associate { 900000000 + it to "g${random.below(6)}" }, arrangement = listOf("FITTED", "SEPARATE", "AS_IS")[n % 3],
        )
        val areas = List(40) { Box(random.below(200) * 1f, random.below(200) * 1f, 60f + random.below(1900), 60f + random.below(1100)) }
        val focus = listOf(DeckFocus(cards = deck.main.take(1)), DeckFocus(groups = listOf("g0", "g1"), title = "Two", note = "A note"))
        fun brief(f: StageFrame) = listOf(f.cards.size, text(f.cards.firstOrNull()?.box), text(f.cards.lastOrNull()?.box), f.cards.sumOf { it.outer }, f.labels.joinToString(";") { it.group + text(it.box) }).joinToString(" ")
        ParityCase("drawn decks on drawn stages, ${n + 1}", ask("drawn") { put("doc", doc(Presentation("p", "n", deck = deck))); put("steps", strings(focus.map { doc(Slide("s", deck = it)) })); put("areas", strings(areas.map(::text))) }, buildJsonObject {
            put("whole", strings(areas.map { brief(DeckStage.whole(deck, it)) }))
            for (style in Presentation.STYLES) put(style, strings(areas.take(12).mapIndexed { i, a -> brief(DeckStage.frame(deck, focus, style, i % 2, a, false, 0.3f)) }))
        })
    }

    // ---- present-show -------------------------------------------------------------------------------------------------

    private fun line(s: ElementState): String = listOf(s.alpha, s.dx, s.dy, s.scale, s.rotation, s.clip, s.reveal, s.glow).joinToString(",") + if (s.visible) "" else " hidden"

    private fun line(c: Cursor?): String? = c?.let { "${it.slide}:${it.step}" }

    private val showConstants = listOf(
        Builds.RISE.toString(), Builds.FLY.toString(),
    )

    /** Slides whose builds are every kind, effect and trigger, some at once and some of no length. */
    private val built: List<Pair<String, Slide>> = run {
        fun anim(id: String, kind: String, effect: String, trigger: String, d: Int = 450, delay: Int = 0, order: Int = 0) = Anim(id, kind, effect, trigger, d, delay, order)
        fun el(id: String, vararg a: Anim) = Element(id, Element.TEXT, animations = a.toList())
        val click = Anim.ON_CLICK
        val with = Anim.WITH_PREVIOUS
        val after = Anim.AFTER_PREVIOUS
        val each = (Anim.ENTRANCE_EFFECTS + "LATER").mapIndexed { i, e -> el("in$i", anim("a$i", Anim.ENTRANCE, e, if (i % 3 == 0) click else with, 300 + i * 50, i * 20, i)) } +
            (Anim.EMPHASIS_EFFECTS + "LATER").mapIndexed { i, e -> el("em$i", anim("b$i", if (i == 4) "LATER" else Anim.EMPHASIS, e, if (i == 0) click else after, 200, 50, 20 + i)) } +
            (Anim.EXIT_EFFECTS + Anim.TYPE).mapIndexed { i, e -> el("out$i", anim("c$i", Anim.EXIT, e, if (i % 4 == 0) click else with, 400, 0, 40 + i)) }
        val random = DuelRandom.forEntry(9, 9)
        val drawn = List(10) { n ->
            Slide("r$n", elements = List(3) { e ->
                el("e$e", *Array(1 + random.nextInt(4)) { a ->
                    val kind = listOf(Anim.ENTRANCE, Anim.EMPHASIS, Anim.EXIT, Anim.EMPHASIS)[random.nextInt(4)]
                    val effect = (if (kind == Anim.EMPHASIS) Anim.EMPHASIS_EFFECTS else Anim.ENTRANCE_EFFECTS).let { it[random.nextInt(it.size)] }
                    anim("a$e$a", kind, effect, listOf(click, with, after)[random.nextInt(3)], random.nextInt(-1, 5) * 100, random.nextInt(-2, 4) * 60, random.nextInt(5))
                })
            })
        }
        listOf(
            "every effect" to Slide("s", elements = each),
            "grown, then more" to Slide("s", elements = listOf(el("e", anim("a", Anim.ENTRANCE, Anim.ZOOM, with), anim("b", Anim.EMPHASIS, Anim.GROW, click, order = 1), anim("c", Anim.EMPHASIS, Anim.PULSE, click, order = 2), anim("d", Anim.EMPHASIS, Anim.GROW, with, 100, 900, 3), anim("x", Anim.EXIT, Anim.ZOOM, click, order = 4)))),
            "ties by id" to Slide("s", elements = listOf(el("e", anim("\ud83d\ude00", Anim.ENTRANCE, Anim.FADE, click)), el("f", anim("\ue000", Anim.ENTRANCE, Anim.RISE, click)), el("g", anim("a", Anim.EXIT, Anim.FADE, with)))),
            "after those that overlap" to Slide("s", elements = listOf(el("e", anim("a", Anim.ENTRANCE, Anim.FADE, click, 900), anim("b", Anim.EMPHASIS, Anim.GLOW, with, 100, 10, 1), anim("c", Anim.EXIT, Anim.DROP, after, 100, 10, 2), anim("d", Anim.ENTRANCE, Anim.RISE, with, 100, -500, 3)))),
            "past an Int" to Slide("s", elements = listOf(el("e", anim("a", Anim.ENTRANCE, Anim.FADE, click, Int.MAX_VALUE, 10), anim("b", Anim.EXIT, Anim.FADE, after, 5, 5, 1)))),
            "no builds" to Slide("s", elements = listOf(el("e"))),
        ) + drawn.mapIndexed { i, s -> "drawn ${i + 1}" to s }
    }

    private fun show(): List<ParityCase> = buildList {
        add(ParityCase("constants", ask("constants"), strings(showConstants)))
        val times = listOf(-1L, 0L, 1L, 17L, 60L, 100L, 149L, 150L, 200L, 225L, 251L, 300L, 333L, 401L, 449L, 450L, 700L, 1200L, 5000L, Long.MAX_VALUE)
        for ((name, slide) in built) {
            val builds = Builds.compile(slide)
            add(ParityCase("builds, $name", ask("builds") { put("slide", doc(slide)); put("times", buildJsonArray { times.forEach { add(it) } }) }, buildJsonObject {
                put("steps", strings(builds.steps.map { s -> s.joinToString(" ") { "${it.element}/${it.anim.id}@${it.startMs}-${it.endMs}" } }))
                put("count", builds.count)
                put("lengths", ints((-1..builds.count).map(builds::length)))
                put("states", buildJsonArray {
                    for (e in slide.elements + Element("gone", Element.TEXT)) add(strings((-1..builds.count).flatMap { step -> times.map { line(Builds.state(builds, e, step, it)) } }.distinct()))
                })
                put("at", strings((0 until builds.count).flatMap { step -> times.map { t -> slide.elements.sumOf { e -> Builds.state(builds, e, step, t).alpha.toDouble() }.toFloat().toString() } }))
            }))
        }
        val shares = List(33) { it / 32f } + listOf(0.01f, 0.333f, 0.999f, 1.2f)
        for (effect in Anim.ENTRANCE_EFFECTS + Anim.EMPHASIS_EFFECTS + "LATER") add(ParityCase("the effect $effect", ask("effect") { put("effect", effect); put("shares", strings(shares.map { it.toString() })) }, buildJsonObject {
            put("enter", strings(shares.map { line(Builds.enter(effect, it)) }))
            put("emphasis", strings(shares.map { line(Builds.emphasis(effect, it)) }))
        }))
        val (_, deck) = decks[0]
        val clicks = built[1].second.elements
        fun of(style: String, zone: WebcamZone, slides: List<Slide>) = Presentation("p", "n", style = style, deck = deck, slides = slides, webcam = zone, themeOverride = ThemeOverride(dim = 0.4f))
        val slides = listOf(
            Slide("s0", hidden = true, elements = clicks), Slide("s1"), Slide("s2", deck = steps[1]), Slide("s3", deck = steps[2], hidden = true), Slide("s4", elements = clicks),
            Slide("s5", deck = steps[3], elements = clicks), Slide("s6", deck = steps[4], camera = "LEFT_COLUMN"), Slide("s7", camera = "CUSTOM", cameraBox = Box(700f, 300f, 500f, 480f), deck = steps[2]), Slide("s8", hidden = true),
        )
        val shows = Presentation.STYLES.map { it to of(it, WebcamZone(true, WebcamZone.BOTTOM_RIGHT, "S"), slides) } +
            ("no deck" to of("SPOTLIGHT", WebcamZone(), slides).copy(deck = null)) + ("nothing shown" to of("SLIDES", WebcamZone(), slides.filter { it.hidden })) + ("no slides" to of("SLIDES", WebcamZone(), emptyList()))
        // A profile's slide about a card in one pile is where that copy of it leads, in that pile alone.
        val twice = deck.copy(side = listOf(deck.main[0], deck.side.firstOrNull() ?: 900000300))
        fun about(id: String, zone: String, focus: Int?, held: List<Int> = listOfNotNull(focus), hidden: Boolean = false, section: String? = null) =
            Slide(id, notes = "$id\n---\nthen", hidden = hidden, section = section, source = ProfileSource(zone = zone, focus = focus), elements = listOf(Element("t$id", Element.TEXT), Element("e$id", Element.CARD, cards = held, animations = listOf(Anim("a$id")))))
        val profiled = listOf(
            Slide("p0", deck = DeckFocus(cards = listOf(deck.main[0], deck.main.last()))), about("p1", "S", deck.main[0], hidden = true, section = "Hidden"), about("p2", "S", deck.main[0], held = emptyList(), section = " "), about("p3", "S", deck.main[0], section = "Side"), about("p4", "M", deck.main[0], section = ""),
            about("p5", "M", null, held = listOf(deck.main.last())), about("p6", "E", deck.main[0], section = "Extra"), Slide("p7", notes = " ", deck = DeckFocus(note = "One\n---\nTwo\n---\nThree")), about("p8", "M", deck.main[0]),
        )
        for ((name, p) in shows + ("made from a guide" to of("SLIDES", WebcamZone(), profiled).copy(deck = twice))) {
            val show = CompiledShow(p)
            val all = -1..p.slides.size
            add(ParityCase("a show, $name", ask("show") { put("doc", doc(p)); put("keys", strings(DeckStage.copies(p.deck ?: deck).map { it.key } + "M:1#0")) }, buildJsonObject {
                put("zones", strings(all.map { text(show.zone(it)) })); put("stages", strings(all.map { text(show.stage(it)) }))
                put("steps", ints(all.map(show::deckStepOf)))
                put("first", line(show.first)); put("last", line(show.last)); put("clicks", show.clicks)
                put("next", strings(all.flatMap { s -> (0..5).map { line(show.next(Cursor(s, it))) } })); put("previous", strings((all.toList() + 40).flatMap { s -> (0..5).map { line(show.previous(Cursor(s, it))) } }))
                put("at", strings(all.flatMap { listOf(line(show.at(it)), line(show.at(it, true))) }))
                put("sections", ints(show.sectionStarts)); put("cues", strings(show.cues.map { c -> "${c.count} ${c.split} ${c.at(1)} ${c.warning}" }))
                put("slideFor", strings((DeckStage.copies(p.deck ?: deck).map { it.key } + "M:1#0").map { show.slideFor(it)?.toString() }))
                put("states", strings(all.map { line(show.state(Cursor(it, 1), clicks[0], 120)) }))
            }))
            for (i in all) for (overview in listOf(false, true)) {
                if (name != "SPOTLIGHT" && (overview != (i == 2) || i !in listOf(2, 5, 7))) continue
                add(ParityCase("a show, $name, the deck on slide $i${if (overview) ", the overview" else ""}", ask("deck") { put("doc", doc(p)); put("slide", i); put("overview", overview) }, lines(show.deckFrame(i, overview))))
            }
        }
        // The deck's glide: from step to step in each style, and between frames that share little.
        val glides = Presentation.STYLES.flatMap { style -> listOf(1 to 2, 2 to 3, 3 to 0).map { (a, b) -> Triple(style, a, b) } } + listOf(Triple("SLIDES", -1, 1), Triple("SLIDES", 1, -1), Triple("SLIDES", -1, -1))
        fun glide(name: String, deck: DeckSnapshot, style: String, a: Int, b: Int, moments: List<Float>) {
            fun frame(step: Int) = if (step < 0) null else DeckStage.frame(deck, listOf(DeckFocus(all = true, note = "All"), DeckFocus(groups = listOf("a"), note = "Some"), DeckFocus(cards = listOf(900000001, 900000201)), DeckFocus(cards = listOf(900000100))), style, step, stages[0])
            add(ParityCase("the glide, $name", ask("glide") { put("doc", doc(Presentation("p", "n", deck = deck))); put("style", style); put("from", a); put("to", b); put("moments", strings(moments.map { it.toString() })) }, buildJsonArray {
                moments.forEach { add(lines(StageTween.between(frame(a), frame(b), it))) }
            }))
        }
        val small = decks.first { it.first == "three cards" }.second.copy(side = listOf(900000201))
        for ((style, a, b) in glides) glide("$style $a to $b", small, style, a, b, listOf(-0.5f, 0f, 0.1f, 0.49f, 0.5f, 0.777f, 0.9999f, 1f, 1.5f))
        // Cards whose neighbours come and go change the sides they show, and one that is lifted leaves.
        val mixed = small.copy(main = listOf(900000001, 900000003, 900000002, 900000004, 900000001, 900000005), arrangement = "AS_IS")
        for (style in Presentation.STYLES) for ((a, b) in listOf(0 to 1, 1 to 0, 2 to 1, 3 to 2)) glide("neighbours, $style $a to $b", mixed, style, a, b, listOf(0.3f, 0.49f, 0.5f, 0.8f))
        val home = Box(48f, 48f, 1824f, 984f)
        fun t(id: String, words: String, role: String = Element.ROLE_NONE, x: Float = 0f, key: String? = null, type: String = Element.TEXT, w: Float = 400f) =
            Element(id, type, x, x / 2f, w, 200f, paras = if (words.isEmpty()) emptyList() else listOf(Para.of(words)), role = role, morphKey = key)
        val sized = listOf(200f to 100f, 0f to 100f, 200f to 0f, 0f to 0f)
        val shapes = sized.flatMap { a -> sized.map { b -> Morph.Partner("a", "b", Box(0f, 0f, a.first, a.second), Box(50f, 60f, b.first, b.second)) } }
        add(ParityCase("morph between boxes of no size", ask("travel") { put("from", strings(shapes.map { text(it.fromBox) })); put("to", strings(shapes.map { text(it.toBox) })) }, strings(shapes.map { line(Morph.travel(it, 0.25f)) })))
        val morphs = listOf(
            "by key before id" to (listOf(t("a", "one", key = "k"), t("b", "two", x = 100f)) to listOf(t("b", "new", key = "k", x = 500f), t("a", "two", x = 700f, w = 0f))),
            "by id, of one kind" to (listOf(t("a", "x"), t("b", "x", type = Element.SHAPE)) to listOf(t("a", "y", type = Element.SHAPE, x = 9f), t("b", "x", type = Element.SHAPE, w = 100f))),
            "by words" to (listOf(t("a", "same"), t("b", "same", x = 10f), t("c", " "), t("d", "")) to listOf(t("e", "same"), t("f", "same"), t("g", "same"), t("h", " "), t("i", ""))),
            "a title for a title" to (listOf(t("a", "Old", Element.ROLE_TITLE), t("b", "z", Element.ROLE_TITLE, type = Element.SHAPE)) to listOf(t("c", "New", Element.ROLE_TITLE, 40f), t("d", "Also", Element.ROLE_TITLE))),
            "one id twice" to (listOf(t("a", "p"), t("q", "r")) to listOf(t("a", "p"), t("a", "r"))),
            "on the stage" to (listOf(t("a", "p").copy(anchor = Element.ANCHOR_STAGE, x = 0.5f, w = 0.5f, h = 0.5f)) to listOf(t("a", "p", x = 33f))),
            "nothing" to (emptyList<Element>() to listOf(t("a", "p"))),
        )
        for ((name, both) in morphs) {
            val pairs = Morph.pairs(Slide("l", elements = both.first), home, Slide("a", elements = both.second), Box(100f, 20f, 900f, 700f))
            add(ParityCase("morph $name", ask("morph") { put("leaving", doc(Slide("l", elements = both.first))); put("arriving", doc(Slide("a", elements = both.second))) }, strings(pairs.map { p ->
                "${p.from} ${p.to} ${text(p.fromBox)} ${text(p.toBox)} " + listOf(-1f, 0f, 0.3f, 1f, 2f).joinToString(" ") { line(Morph.travel(p, it)) }
            })))
        }
    }
}

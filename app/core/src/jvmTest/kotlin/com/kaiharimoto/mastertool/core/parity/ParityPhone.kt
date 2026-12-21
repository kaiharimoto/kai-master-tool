package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.layout.ArtFrame
import com.kaiharimoto.mastertool.core.layout.DeckFit
import com.kaiharimoto.mastertool.core.layout.DockMetrics
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
import com.kaiharimoto.mastertool.core.layout.PhoneDeck
import com.kaiharimoto.mastertool.core.layout.PoolDock
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.layout.SectionFit
import com.kaiharimoto.mastertool.core.motion.DeskLean
import com.kaiharimoto.mastertool.core.motion.LeanPose
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.mastertool.core.motion.TiltFilter
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R5.3, a phone: its pool's dock and its deck's sizes (`core/layout/PoolDock.kt`, `PhoneDeck.kt`), which R5.1 ported with no
 * lane, and what the Duel Companion's card face turns by and is foiled round (`core/motion/DeviceTilt.kt`, `DeskLean.kt`'s
 * `LeanPose`, `core/layout/ArtFrame.kt`).
 *
 * A float goes in and comes out as `Float.toString()`'s text, as `ParityLayout` writes them; a sweep's answers are one line.
 */
internal object ParityPhone {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("pool-dock", "com.kaiharimoto.mastertool.core.layout.PoolDock (height, nearest, whileTyping, afterTyping, deckHeight), DockMetrics, PoolStop", poolDock()),
        ParityLane("phone-deck", "com.kaiharimoto.mastertool.core.layout: PhoneCardSize (columns, poolColumns, pinch), PhoneDeck (gapRoom, sectionTop, reflow, dock)", phoneDeck()),
        ParityLane("device-tilt", "com.kaiharimoto.mastertool.core.motion.TiltFilter (feed, reset), Tilt", deviceTilt()),
        ParityLane("lean-pose", "com.kaiharimoto.mastertool.core.motion.LeanPose (plus, times, light), DeskLean.MAX_DEGREES", leanPose()),
        ParityLane("art-frame", "com.kaiharimoto.mastertool.core.layout.ArtFrame (of, width, height, LINK_CORNER, LINK_EDGE_HALF)", artFrame()),
    )

    private fun floats(xs: List<Float>): JsonArray = buildJsonArray { xs.forEach { add(it.toString()) } }

    private fun ints(xs: List<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun line(xs: List<Any?>, by: String = ","): String = xs.joinToString(by) { it?.toString() ?: "-" }

    private fun up(f: Float): Float = Math.nextUp(f)

    private fun down(f: Float): Float = Math.nextDown(f)

    // ---- pool-dock ------------------------------------------------------------------------------------------------

    private fun metrics(m: DockMetrics): JsonObject = buildJsonObject {
        put("window", m.windowHeight.toString()); put("chrome", m.chrome.toString()); put("minDeck", m.minDeck.toString())
        put("deck", m.deck?.let { JsonPrimitive(it.toString()) } ?: JsonNull); put("halfResults", m.halfResults.toString())
    }

    private fun poolDock(): List<ParityCase> = buildList {
        add(ParityCase("the stops", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("stops", line(PoolStop.entries.map { it.name }))
            put("half", PoolDock.HALF_FRACTION.toString())
            put("whileTyping", PoolDock.whileTyping().name)
            put("afterTyping", line(PoolStop.entries.map { PoolDock.afterTyping(it).name }))
            val plain = DockMetrics(1f, 2f, 3f)
            put("defaults", line(listOf(plain.deck, plain.halfResults)))
        }))
        val phone = DockMetrics(windowHeight = 736f, chrome = 120f, minDeck = 180f)
        val windows = listOf(
            "a phone" to phone,
            "a short window" to phone.copy(windowHeight = 300f),
            "a tiny window" to phone.copy(windowHeight = 140f),
            "shorter than its furniture" to phone.copy(windowHeight = 100f),
            "no window" to phone.copy(windowHeight = 0f),
            "less than no window" to phone.copy(windowHeight = -50f),
            "furniture of nothing" to phone.copy(chrome = 0f),
            "furniture less than nothing" to phone.copy(chrome = -20f),
            "a deck of its own height" to phone.copy(deck = 330f),
            "a deck taller than the window" to phone.copy(deck = 900f),
            "a deck of no height" to phone.copy(deck = 0f),
            "a deck that leaves less than half" to phone.copy(deck = 500f),
            "a short phone, its half no taller than its furniture" to DockMetrics(500f, 174f, 200f, 330f),
            "the same with a row of results" to DockMetrics(500f, 174f, 200f, 330f, 120f),
            "the same with results less than nothing" to DockMetrics(500f, 174f, 200f, 330f, -120f),
            "a row of results the deck's least height refuses" to DockMetrics(500f, 174f, 300f, 330f, 120f),
            "a row of results in a window with no room" to DockMetrics(250f, 174f, 200f, 330f, 120f),
            "a row of results under half" to phone.copy(halfResults = 120f),
            "results less than nothing" to phone.copy(halfResults = -80f),
            "results taller than the window" to phone.copy(halfResults = 5_000f, minDeck = 0f),
            "a least deck of nothing" to phone.copy(minDeck = 0f, deck = 40f),
            "a least deck past the window" to phone.copy(minDeck = 2_000f),
            "an odd height" to DockMetrics(701.3f, 47.7f, 131.1f, null, 33.4f),
            "the overview of an upright phone" to PhoneDeck.dock(780f, 96f, 74f, true),
            "a window that is no number" to phone.copy(windowHeight = Float.NaN),
            "a deck that is no number" to phone.copy(deck = Float.NaN),
        )
        for ((name, m) in windows) {
            // Every stop's own height, a pixel's fraction either side of halfway to the next, and far past both ends.
            val stops = PoolStop.entries.map { PoolDock.height(it, m) }
            val between = stops.zipWithNext { a, b -> (a + b) / 2f }
            val heights = (stops + between + between.map(::up) + between.map(::down) + listOf(-1_000f, 0f, 130f, 300f, 420f, 700f, 5_000f, Float.NaN))
            add(ParityCase(name, buildJsonObject { put("op", "dock"); put("metrics", metrics(m)); put("heights", floats(heights)) }, buildJsonObject {
                put("height", line(stops))
                put("deckHeight", line(PoolStop.entries.map { PoolDock.deckHeight(it, m) }))
                put("nearest", line(heights.map { PoolDock.nearest(it, m).name }))
            }))
        }
        // Drawn from a seed: windows, furniture and decks of any size, a third with a deck of their own.
        val random = SplitMix(20_261_221)
        repeat(24) { i ->
            val m = DockMetrics(
                windowHeight = random.below(1_400) + random.below(4) / 4f,
                chrome = random.below(220) + random.below(8) / 8f,
                minDeck = random.below(500).toFloat(),
                deck = if (i % 3 == 0) random.below(900) / 2f else null,
                halfResults = random.below(260).toFloat(),
            )
            val heights = List(6) { random.between(-50, 1_500).toFloat() }
            add(ParityCase("drawn $i", buildJsonObject { put("op", "dock"); put("metrics", metrics(m)); put("heights", floats(heights)) }, buildJsonObject {
                put("height", line(PoolStop.entries.map { PoolDock.height(it, m) }))
                put("deckHeight", line(PoolStop.entries.map { PoolDock.deckHeight(it, m) }))
                put("nearest", line(heights.map { PoolDock.nearest(it, m).name }))
            }))
        }
    }

    // ---- phone-deck -----------------------------------------------------------------------------------------------

    private fun fit(f: DeckFit): JsonObject = buildJsonObject {
        put("sections", buildJsonArray { f.sections.forEach { s -> add(buildJsonArray { add(s.columns); add(s.rows); add(s.cardHeight.toString()); add(s.paneHeight.toString()) }) } })
    }

    /** A deck of [counts] cards a section, [columns] across, each card [card] high, its pane as tall as its rows and a gap. */
    private fun stacked(counts: List<Int>, columns: Int, card: Float, gap: Float = 10.4f): DeckFit {
        val sections = counts.map { n ->
            val rows = if (n == 0) 0 else (n + columns - 1) / columns
            SectionFit(columns = columns, rows = rows, cardWidth = card * 0.686f, cardHeight = card, gridHeight = rows * card, paneHeight = rows * card + gap)
        }
        return DeckFit(contentWidth = 380f, sections = sections, totalHeight = sections.sumOf { it.paneHeight.toDouble() }.toFloat(), fits = true)
    }

    private fun phoneDeck(): List<ParityCase> = buildList {
        add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("ints", ints(listOf(PhoneDeck.MARGIN_DP, PhoneDeck.ROW_DP, PhoneDeck.BASELINE)))
            put("sizes", line(PhoneCardSize.entries.map { it.name }))
            put("labels", line(PhoneCardSize.entries.map { it.label }))
        }))
        // Every width a size gains a card at, a hair either side; the phones' own; and what is no width.
        val edges = listOf(56f, 72f, 104f).flatMap { step -> (1..13).map { it * step } }.distinct().sorted()
        val widths = edges.flatMap { listOf(down(it), it) } + listOf(-10f, 0f, down(0f), 1f, 288f, 328f, 343f, 358f, 380f, 398f, 448f, 2_000f, Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY)
        for (size in PhoneCardSize.entries) {
            add(ParityCase("columns ${size.name}", buildJsonObject { put("op", "columns"); put("size", size.name); put("widths", floats(widths)) }, buildJsonObject {
                put("columns", line(widths.map { size.columns(it) }))
            }))
            val requested = listOf(-3, 0, 1, 2, 4, 5, 6, 7, 10, 15)
            val some = listOf(288f, 328f, 343f, 380f, 448f, 640f, 60f, 0f)
            add(ParityCase("pool columns ${size.name}", buildJsonObject { put("op", "poolColumns"); put("size", size.name); put("widths", floats(some)); put("requested", ints(requested)) }, buildJsonObject {
                put("columns", line(some.map { w -> line(requested.map { size.poolColumns(w, it) }) }, " "))
            }))
            val ratios = listOf(0f, 0.5f, down(0.84f), 0.84f, up(0.84f), 0.95f, 1f, 1.05f, down(1.18f), 1.18f, up(1.18f), 1.7f, 9f, -1f, Float.NaN, Float.POSITIVE_INFINITY)
            add(ParityCase("pinch ${size.name}", buildJsonObject { put("op", "pinch"); put("size", size.name); put("ratios", floats(ratios)) }, buildJsonObject {
                put("sizes", line(ratios.map { size.pinch(it).name }))
            }))
        }
        val rooms = listOf(Triple(380f, 5, 48f), Triple(380f, 10, 48f), Triple(328f, 4, 72f), Triple(328f, 6, 48f), Triple(100f, 1, 76f), Triple(100f, 1, 75f), Triple(100f, 1, 74f), Triple(0f, 4, 48f), Triple(300f, 0, 48f), Triple(301.5f, 4, 56.3f))
        add(ParityCase("the room for gaps", buildJsonObject { put("op", "gapRoom"); put("rooms", buildJsonArray { rooms.forEach { (w, c, t) -> add(buildJsonArray { add(w.toString()); add(c); add(t.toString()) }) } }) }, buildJsonObject {
            put("room", line(rooms.map { (w, c, t) -> PhoneDeck.gapRoom(w, c, t) }))
        }))
        // A deck's sections at two sizes: every row's top kept across the change, in each section and past the last.
        val decks = listOf(
            "a whole deck" to listOf(40, 15, 15), "a long deck" to listOf(60, 15, 15), "a part of a deck" to listOf(23, 4, 0),
            "an empty side" to listOf(40, 15, 0), "nothing" to listOf(0, 0, 0), "a main deck alone" to listOf(41),
        )
        val sizes = listOf(5 to 104.5f, 4 to 132.25f, 7 to 74.1f, 3 to 176f, 10 to 51.5f)
        for ((name, counts) in decks) for ((i, before) in sizes.withIndex()) {
            val after = sizes[(i + 2) % sizes.size]
            val from = stacked(counts, before.first, before.second)
            val to = stacked(counts, after.first, after.second)
            val tops = listOf(-20, 0, 1, 104, 105, 106, 300, 531, 700, 836, 837, 1_000, 1_200, 1_600, 2_400, 9_999) + (1..counts.size).map { PhoneDeck.sectionTop(from, it) }
            add(ParityCase("$name, ${before.first} across to ${after.first}", buildJsonObject {
                put("op", "reflow"); put("before", fit(from)); put("after", fit(to)); put("past", counts.size + 1); put("tops", ints(tops))
            }, buildJsonObject {
                put("sections", line((0..counts.size + 1).map { PhoneDeck.sectionTop(from, it) }))
                put("tops", line(tops.map { PhoneDeck.reflow(from, to, it) }))
            }))
        }
        // The odd shapes a layout passes through: another count of sections, cards of no height, no columns.
        val plain = stacked(listOf(40, 15, 15), 5, 104.5f)
        val odd = listOf(
            "fewer sections after" to (plain to stacked(listOf(40, 15), 4, 132f)),
            "cards of no height before" to (stacked(listOf(40, 15, 15), 5, 0f) to plain),
            "no columns after" to (plain to plain.copy(sections = plain.sections.map { it.copy(columns = 0) })),
            "no columns before" to (plain.copy(sections = plain.sections.map { it.copy(columns = 0) }) to plain),
            "no rows before" to (plain.copy(sections = plain.sections.map { it.copy(rows = 0) }) to plain),
            "no sections" to (plain.copy(sections = emptyList()) to plain.copy(sections = emptyList())),
        )
        for ((name, pair) in odd) {
            val tops = listOf(-1, 0, 5, 60, 400, 900, 1_300)
            add(ParityCase(name, buildJsonObject { put("op", "reflow"); put("before", fit(pair.first)); put("after", fit(pair.second)); put("past", 4); put("tops", ints(tops)) }, buildJsonObject {
                put("sections", line((0..4).map { PhoneDeck.sectionTop(pair.first, it) }))
                put("tops", line(tops.map { PhoneDeck.reflow(pair.first, pair.second, it) }))
            }))
        }
        val docks = listOf(500f to 96f, 610f to 96f, 400f to 128f, 730.5f to 128.25f, 0f to 0f)
        val cards = listOf(74f, 105f, 119.9f, 120f, 150f, 176f, 176.1f, 300f, 0f)
        for (overview in listOf(false, true)) {
            add(ParityCase("the dock's furniture overview=$overview", buildJsonObject {
                put("op", "dockOf"); put("overview", overview); put("windows", buildJsonArray { docks.forEach { (w, h) -> add(floats(listOf(w, h))) } }); put("cards", floats(cards))
            }, buildJsonObject {
                put("metrics", line(docks.flatMap { (w, h) -> cards.map { c -> PhoneDeck.dock(w, h, c, overview).let { line(listOf(it.windowHeight, it.chrome, it.minDeck, it.deck, it.halfResults)) } } }, " "))
            }))
        }
    }

    // ---- device-tilt ----------------------------------------------------------------------------------------------

    /** One reading: gravity in the device's axes, the display's quarter turns, and the seconds since the last. */
    private class Reading(val x: Float, val y: Float, val z: Float, val turns: Int, val dt: Float)

    private fun tiltCase(name: String, readings: List<Reading?>, max: Float = 22f, rest: Float = 2.5f, smooth: Float = 0.06f, defaults: Boolean = true): ParityCase {
        val filter = if (defaults) TiltFilter() else TiltFilter(max, rest, smooth)
        // A null is a reset, which answers nothing.
        val answers = readings.map { r ->
            if (r == null) { filter.reset(); null } else filter.feed(r.x, r.y, r.z, r.turns, r.dt).let { "${it.x}:${it.y}" }
        }
        return ParityCase(name, buildJsonObject {
            put("op", "feed")
            put("filter", if (defaults) JsonNull else floats(listOf(max, rest, smooth)))
            put("readings", buildJsonArray {
                readings.forEach { r -> add(r?.let { line(listOf(it.x, it.y, it.z, it.turns, it.dt)) } ?: "reset") }
            })
        }, buildJsonObject { put("tilts", line(answers, " ")) })
    }

    private fun deviceTilt(): List<ParityCase> = buildList {
        add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            val f = TiltFilter()
            put("defaults", line(listOf(f.maxDegrees, f.restSeconds, f.smoothSeconds)))
            put("level", line(listOf(Tilt.LEVEL.x, Tilt.LEVEL.y)))
        }))
        val flat = Reading(0f, 0f, 9.81f, 0, 0.02f)
        val upright = Reading(0f, 9.81f, 0f, 0, 0.02f)
        fun held(r: Reading, times: Int, dt: Float = r.dt) = List(times) { Reading(r.x, r.y, r.z, r.turns, dt) }
        fun roll(degrees: Float, turns: Int = 0): Reading { val a = Math.toRadians(degrees.toDouble()).toFloat(); return Reading(-9.81f * sin(a), 0f, 9.81f * cos(a), turns, 0.02f) }
        fun pitch(degrees: Float, turns: Int = 0): Reading { val a = Math.toRadians(degrees.toDouble()).toFloat(); return Reading(0f, 9.81f * sin(a), 9.81f * cos(a), turns, 0.02f) }
        add(tiltCase("lying flat stays level", held(flat, 6)))
        add(tiltCase("stood upright stays level", held(upright, 6)))
        for (turns in -5..6) add(tiltCase("tipped right with the display turned $turns", listOf(Reading(0f, 0f, 9.81f, turns, 0f)) + held(roll(12f, turns), 5)))
        for (turns in 0..3) add(tiltCase("tipped up with the display turned $turns", listOf(Reading(0f, 0f, 9.81f, turns, 0f)) + held(pitch(-9f, turns), 5)))
        add(tiltCase("tipped past the most in one go", listOf(flat) + held(roll(80f), 8) + held(roll(-80f), 8)))
        add(tiltCase("tipped up past the most", listOf(flat) + held(pitch(70f), 8) + held(pitch(-70f), 4)))
        add(tiltCase("the rest follows the hand", listOf(flat) + held(roll(15f), 20, 0.25f)))
        add(tiltCase("a long time between readings counts half a second", listOf(flat, Reading(3f, 1f, 9f, 0, 4f), Reading(3f, 1f, 9f, 0, 0.5f), Reading(3f, 1f, 9f, 0, up(0.5f)))))
        add(tiltCase("time that does not pass or goes back", listOf(flat, Reading(3f, 1f, 9f, 0, 0f), Reading(3f, 1f, 9f, 0, -1f), Reading(3f, 1f, 9f, 0, 0.02f))))
        add(tiltCase("reset takes the rest from the next reading", listOf(flat) + held(roll(14f), 4) + null + held(roll(14f), 2) + held(flat, 4)))
        add(tiltCase("no gravity at all", listOf(Reading(0f, 0f, 0f, 0, 0.02f), Reading(0f, 0f, 0f, 1, 0.02f), Reading(-0f, 0f, -0f, 2, 0.02f), roll(5f))))
        add(tiltCase("face down", held(Reading(0f, 0f, -9.81f, 0, 0.02f), 2) + held(Reading(2f, -1f, -9.6f, 0, 0.02f), 4)))
        val other = listOf(flat) + held(roll(8f), 4) + held(pitch(8f), 4)
        add(tiltCase("a rest that follows at once", other, 22f, 0f, 0.06f, false))
        add(tiltCase("a light with no lag", other, 22f, 2.5f, 0f, false))
        add(tiltCase("a lag less than none", other, 22f, 2.5f, -1f, false))
        add(tiltCase("a narrow turn is the whole range", other, 5f, 2.5f, 0.06f, false))
        add(tiltCase("no range at all", other, 0f, 2.5f, 0.06f, false))
        add(tiltCase("a range the wrong way round", other, -22f, 1f, 0.1f, false))
        // A hand, drawn from a seed: gravity wandering, the display turning now and then, sensors' own uneven times.
        val random = SplitMix(1_221)
        repeat(12) { i ->
            var a = random.between(-60, 60) / 100f
            var b = random.between(-60, 60) / 100f
            var turns = random.below(4)
            val readings = List(24) { n ->
                a += random.between(-9, 9) / 100f
                b += random.between(-9, 9) / 100f
                if (random.below(12) == 0) turns = random.below(4)
                if (n == 15 && i % 3 == 0) null
                else Reading(9.81f * sin(a), 9.81f * sin(b), 9.81f * cos(a) * cos(b), turns, if (n == 0) 0f else random.between(8, 40) / 1_000f)
            }
            add(tiltCase("a hand $i", readings))
        }
    }

    // ---- lean-pose ------------------------------------------------------------------------------------------------

    private fun pose(p: LeanPose): String = line(listOf(p.rotationX, p.rotationY, p.lift, p.dx, p.dy, p.spin))

    private fun leanPose(): List<ParityCase> = buildList {
        add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("maxDegrees", DeskLean.MAX_DEGREES.toString())
            put("rest", pose(LeanPose.REST))
        }))
        val poses = listOf(
            LeanPose.REST, LeanPose(rotationX = 4f), LeanPose(rotationY = -4f), LeanPose(8f, -8f), LeanPose(-9f, 9f), LeanPose(9.1f, -20f, 0.03f), LeanPose(-0.3f, 0.1f, 0.07f, 0.02f, -0.04f, 3f),
            LeanPose(-0f, -0f), LeanPose(Float.NaN, 2f), LeanPose(1e-7f, -1e-7f, 1e-7f, 1e-7f, 1e-7f, 1e-7f),
        )
        for ((i, p) in poses.withIndex()) {
            val other = poses[(i + 3) % poses.size]
            val most = listOf(9f, 22f, 1f, 0f, -9f)
            val amounts = listOf(0f, 0.25f, 1f, -1f, 3f)
            add(ParityCase("pose $i", buildJsonObject {
                put("op", "pose"); put("pose", pose(p)); put("other", pose(other)); put("most", floats(most)); put("amounts", floats(amounts))
            }, buildJsonObject {
                put("plus", pose(p + other))
                put("times", line(amounts.map { pose(p.times(it)) }, " "))
                put("light", line(most.map { m -> p.light(m).let { "${it.first}:${it.second}" } }, " "))
            }))
        }
    }

    // ---- art-frame ------------------------------------------------------------------------------------------------

    private fun frame(f: ArtFrame): String = line(listOf(f.left, f.top, f.right, f.bottom, f.bevel, f.interrupted, f.width, f.height))

    private fun artFrame(): List<ParityCase> = buildList {
        add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("sockets", line(listOf(ArtFrame.LINK_CORNER, ArtFrame.LINK_EDGE_HALF)))
            put("standard", frame(ArtFrame.STANDARD)); put("pendulum", frame(ArtFrame.PENDULUM)); put("link", frame(ArtFrame.LINK))
        }))
        val types = listOf(
            "normal", "effect", "ritual", "fusion", "synchro", "xyz", "link", "normal_pendulum", "effect_pendulum", "ritual_pendulum", "fusion_pendulum", "synchro_pendulum",
            "xyz_pendulum", "spell", "trap", "token", "skill", "", " ", "Link", "LINK", "links", " link", "Skill", "SKILL", "skills", "PENDULUM", "Effect_Pendulum", "\u212ailL", "lin\u212a", "s\u212aill", "pendulum skill",
        )
        for (type in types) add(ParityCase("frame type \"$type\"", buildJsonObject { put("op", "of"); put("type", type) }, buildJsonObject {
            put("frame", ArtFrame.of(type)?.let { JsonPrimitive(frame(it)) } ?: JsonNull)
        }))
    }
}

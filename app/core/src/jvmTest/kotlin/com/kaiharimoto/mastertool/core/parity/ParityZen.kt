package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.layout.ArtFrame
import com.kaiharimoto.mastertool.core.layout.GroupPieces
import com.kaiharimoto.mastertool.core.layout.NameInk
import com.kaiharimoto.mastertool.core.layout.Showcase
import com.kaiharimoto.mastertool.core.model.Hsb
import com.kaiharimoto.mastertool.core.motion.LeanPose
import com.kaiharimoto.mastertool.core.motion.ZenArrangement
import com.kaiharimoto.mastertool.core.motion.ZenClock
import com.kaiharimoto.mastertool.core.motion.ZenCorner
import com.kaiharimoto.mastertool.core.motion.ZenFloat
import com.kaiharimoto.mastertool.core.motion.ZenGestures
import com.kaiharimoto.mastertool.core.motion.ZenHome
import com.kaiharimoto.mastertool.core.motion.ZenLabels
import com.kaiharimoto.mastertool.core.motion.ZenMembership
import com.kaiharimoto.mastertool.core.motion.ZenPick
import com.kaiharimoto.mastertool.core.motion.ZenShadow
import com.kaiharimoto.mastertool.core.motion.ZenSnap
import com.kaiharimoto.mastertool.core.motion.ZenStage
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.11, the builder at rest and a card's foil: where a render's printed name is and which of its pixels are letters
 * (`core/layout/NameInk.kt`), a card shown full screen (`Showcase.kt`), and zen (`core/motion/Zen.kt`, `ZenLabels.kt`): its
 * phases, its float, and the cards picked up, put down, snapped and picked out.
 *
 * A float goes in and comes out as `Float.toString()`'s text; one that passed through `sin` as its hundred-thousandths,
 * since the last digit of a sine is each machine's own.
 */
internal object ParityZen {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("name-ink", "com.kaiharimoto.mastertool.core.layout.NameInk (lightText, mask, erode, the bar)", nameInk()),
        ParityLane("showcase", "com.kaiharimoto.mastertool.core.layout.Showcase (card, art)", showcase()),
        ParityLane("zen", "com.kaiharimoto.mastertool.core.motion: the idle phases, ZenStage, ZenFloat, ZenShadow, ZenCorner, ZenGestures, ZenPick (combine, toggle)", zen()),
        ParityLane("zen-cards", "com.kaiharimoto.mastertool.core.motion: ZenArrangement, ZenSnap, ZenPick (rectOf, at, within)", zenCards()),
        ParityLane("zen-labels", "com.kaiharimoto.mastertool.core.motion.ZenLabels (edge, tab)", zenLabels()),
        ParityLane("hsb", "com.kaiharimoto.mastertool.core.model.Hsb (fromRgb, toRgb), which zen's light turns a group's hue by", hsb()),
    )

    private fun floats(xs: List<Float>): JsonArray = buildJsonArray { xs.forEach { add(it.toString()) } }

    private fun ints(xs: Collection<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun line(vararg xs: Any?): String = xs.joinToString(",") { it?.toString() ?: "-" }

    private fun up(f: Float): Float = Math.nextUp(f)

    private fun down(f: Float): Float = Math.nextDown(f)

    private fun MutableList<ParityCase>.ask(name: String, op: String, input: JsonObject, expected: JsonObject) {
        add(ParityCase(name, buildJsonObject { put("op", op); input.forEach { (k, v) -> put(k, v) } }, expected))
    }

    // ---- name-ink -------------------------------------------------------------------------------------------------

    private fun nameInk(): List<ParityCase> = buildList {
        ask("the bar", "bar", buildJsonObject { }, buildJsonObject { put("bar", line(NameInk.LEFT, NameInk.RIGHT, NameInk.TOP, NameInk.BOTTOM)) })
        val frames = listOf(
            "normal", "effect", "fusion", "ritual", "synchro", "xyz", "XYZ", "link", "spell", "trap", "token", "skill", "Skill", "skills", "effect_pendulum", "xyz_pendulum", "", "blinking", "\u0130xyz", "xy", "lin", "spel", "tra", "skil",
        )
        ask("the frames", "light", buildJsonObject { put("frames", buildJsonArray { frames.forEach { add(it) } }) }, buildJsonObject {
            put("light", buildJsonArray { frames.forEach { add(NameInk.lightText(it)) } })
        })
        fun bar(name: String, width: Int, height: Int, light: Boolean, radii: List<Int> = listOf(0, 1), pixel: (Int, Int) -> Int) {
            val pixels = IntArray(width * height) { pixel(it % width, it / width) }
            val mask = NameInk.mask(pixels, width, height, light)
            ask(name, "mask", buildJsonObject {
                put("width", width); put("height", height); put("light", light); put("radii", ints(radii))
                put("pixels", pixels.joinToString("") { it.toUInt().toString(16).padStart(8, '0') })
            }, buildJsonObject {
                put("mask", mask.joinToString(","))
                put("eroded", buildJsonArray { radii.forEach { r -> add(NameInk.erode(mask, width, height, r).joinToString(",")) } })
            })
        }
        fun grey(v: Int): Int = (0xFF shl 24) or (v shl 16) or (v shl 8) or v
        // Two letters with soft edges, on a pale bar and on a dark one.
        val glyph = listOf("..........", ".#+..+##+.", ".##..#..#.", ".#+..+##+.", "..........", "..........")
        fun glyphs(paper: Int, ink: Int): (Int, Int) -> Int = { x, y ->
            when (glyph[y][x]) {
                '#' -> grey(ink)
                '+' -> grey((paper + ink) / 2)
                else -> grey(paper)
            }
        }
        bar("black letters on a pale bar", 10, 6, false, listOf(0, 1, 2)) { x, y -> glyphs(210, 20)(x, y) }
        bar("white letters on a dark bar", 10, 6, true, listOf(0, 1, 2)) { x, y -> glyphs(30, 240)(x, y) }
        bar("black letters read as white", 10, 6, true) { x, y -> glyphs(210, 20)(x, y) }
        bar("nothing printed", 8, 3, false) { _, _ -> grey(128) }
        // Forty of 255 apart is a letter; thirty-nine is not.
        for (d in listOf(39, 40, 41)) {
            bar("ink $d darker", 8, 4, false) { x, _ -> grey(if (x == 3) 200 - d else 200) }
            bar("ink $d lighter", 8, 4, true) { x, _ -> grey(if (x == 3) 100 + d else 100) }
        }
        // Every step from paper to ink, so that the curve between them is asked everywhere.
        bar("a ramp", 64, 2, false, listOf(0, 3)) { x, y -> grey(if (y == 0) 255 else 255 - x * 4) }
        bar("a ramp the other way", 64, 2, true, listOf(0, 3)) { x, y -> grey(if (y == 0) 0 else x * 4) }
        // Colours: each counts by how light it looks, and what is over them does not.
        val colours = listOf(0xFFFF0000, 0xFF00FF00, 0xFF0000FF, 0x00FFFFFF, 0xFF000000, 0x80808080, 0xFFFFFFFF, 0xFF123456)
        bar("colours", 8, 4, false) { x, y -> colours[(x + y * 3) % 8].toInt() }
        bar("colours, light", 8, 4, true) { x, y -> colours[(x + y * 3) % 8].toInt() }
        // The ink is a share of the pixels: one of thirty-four is the 3rd hundredth, and of a hundred it is not.
        for (n in listOf(1, 2, 33, 34, 66, 67, 100)) {
            bar("one dark pixel of $n", n, 1, false) { x, _ -> grey(if (x == n / 2) 0 else 255) }
            bar("one light pixel of $n", n, 1, true) { x, _ -> grey(if (x == n / 2) 255 else 0) }
        }
        val r = SplitMix(711)
        repeat(6) { i -> bar("noise $i", 9, 5, i % 2 == 0, listOf(1, 4, 20)) { _, _ -> (0xFF shl 24) or r.below(0x1000000) } }
        bar("no pixels", 0, 0, false) { _, _ -> 0 }
        // Letters thick enough that something of them is left once they are drawn in, their edges soft and at the bar's own.
        fun thick(x: Int, y: Int): Int = when {
            x in 3..11 && y in 2..8 -> if (x == 3 || y == 8) 110 else 20
            x in 16..19 && y < 5 -> 60 - x
            x >= 22 && y >= 9 -> 25
            x <= 2 && y >= 10 -> 22
            else -> 210
        }
        bar("thick letters", 24, 12, false, listOf(0, 1, 2, 3)) { x, y -> grey(thick(x, y)) }
        bar("thick letters, light", 24, 12, true, listOf(1, 2)) { x, y -> grey(255 - thick(x, y)) }
        bar("a column of ink", 1, 14, false) { _, y -> grey(if (y in 3..7) 20 else 210) }
        // Many colours between paper and ink, so that each channel's share is told to its last digit.
        val many = SplitMix(712)
        bar("many colours", 48, 16, false, listOf(1)) { x, y -> if ((x * 7 + y) % 5 < 3) grey(230) else (0xFF shl 24) or many.below(0x1000000) }
        for ((w, h) in listOf(3 to 2, 2 to 2, 0 to 0)) {
            val five = IntArray(5) { grey(it * 50) }
            ask("five pixels for $w by $h", "mask", buildJsonObject {
                put("width", w); put("height", h); put("light", false); put("radii", ints(listOf(0))); put("pixels", five.joinToString("") { it.toUInt().toString(16).padStart(8, '0') })
            }, ParityJson.outcome { buildJsonObject { put("mask", NameInk.mask(five, w, h, false).joinToString(",")) } })
        }
    }

    // ---- showcase -------------------------------------------------------------------------------------------------

    private fun placed(p: Showcase.Placement): String = line(p.width, p.height, p.left, p.top)

    private fun showcase(): List<ParityCase> = buildList {
        ask("the shares", "constants", buildJsonObject { }, buildJsonObject { put("shares", line(Showcase.CARD_FILL, Showcase.PARALLAX)) })
        val screens = listOf(1080f to 2400f, 2400f to 1080f, 1920f to 1080f, 700f to 1000f, 1000f to 1000f, 0f to 500f, 500f to 0f, -100f to 300f)
        val aspects = listOf(813f / 1185f, 1f, 59f / 86f)
        for ((w, h) in screens) ask("the whole card on $w by $h", "card", buildJsonObject {
            put("screen", floats(listOf(w, h))); put("aspects", floats(aspects))
        }, buildJsonObject { put("placed", buildJsonArray { aspects.forEach { add(placed(Showcase.card(w, h, it))) } }) })
        val tilts = listOf(0f to 0f, 1f to -1f, 0.3f to 0.7f, -4f to 9f, up(1f) to down(-1f), -0f to 0f)
        for (frame in listOf("effect", "effect_pendulum", "link")) for ((w, h) in screens) ask("the art of $frame on $w by $h", "art", buildJsonObject {
            put("frame", frame); put("screen", floats(listOf(w, h))); put("aspect", aspects[0].toString())
            put("tilts", buildJsonArray { tilts.forEach { add(floats(listOf(it.first, it.second))) } })
        }, buildJsonObject {
            val of = ArtFrame.of(frame)!!
            put("placed", buildJsonArray { tilts.forEach { (x, y) -> add(placed(Showcase.art(of, w, h, aspects[0], x, y))) } })
        })
        val thin = ArtFrame(0.4f, 0.3f, 0.405f, 0.302f, 0f)
        ask("a window with nothing in it", "thin", buildJsonObject { put("edges", floats(listOf(thin.left, thin.top, thin.right, thin.bottom))) },
            buildJsonObject { put("placed", placed(Showcase.art(thin, 800f, 600f, 0.7f, 0.5f, 0.5f))) })
    }

    // ---- zen ------------------------------------------------------------------------------------------------------

    /** A float that a sine is in, in hundred-thousandths. */
    private fun near(x: Float): Long = Math.round(x.toDouble() * 100_000.0)

    private fun pose(p: LeanPose): String = line(near(p.rotationX), near(p.rotationY), near(p.lift), near(p.dx), near(p.dy), near(p.spin))

    private fun zen(): List<ParityCase> = buildList {
        val idle = listOf(-5L, 0L, 1L, 2_999L, 3_000L, 3_001L, 9_999L, 10_000L, 10_001L, Long.MAX_VALUE, Long.MIN_VALUE)
        ask("the phases", "idle", buildJsonObject { put("ms", buildJsonArray { idle.forEach { add(it.toString()) } }) }, buildJsonObject {
            put("marks", line(ZenClock.QUIET_MS, ZenClock.DEEP_MS))
            put("phases", buildJsonArray { idle.forEach { add(line(ZenClock.phase(it), ZenClock.untilNext(it))) } })
        })
        val decks = listOf(
            listOf(100f, 60f, 900f, 700f, 1920f, 1080f), listOf(300f, 80f, 500f, 200f, 1920f, 1080f), listOf(0f, 0f, 4000f, 3000f, 1280f, 720f), listOf(10f, 20f, 100f, 100f, 2560f, 1440f),
            listOf(0f, 0f, 0f, 10f, 100f, 100f), listOf(5f, 5f, 10f, 0f, 100f, 100f), listOf(0f, 0f, 10f, -1f, 100f, 100f), listOf(0f, 0f, 10f, 10f, 0f, 100f), listOf(0f, 0f, 10f, 10f, 100f, 0f), listOf(-50f, -20f, 640f, 1200f, 720f, 1600f),
        )
        for ((i, d) in decks.withIndex()) {
            val points = listOf(0f to 0f, 100f to 60f, 555.5f to 410.25f)
            val stages = listOf(ZenStage.of(d[0], d[1], d[2], d[3], d[4], d[5]), ZenStage.of(d[0], d[1], d[2], d[3], d[4], d[5], 0.9f, 0.5f))
            ask("a deck brought to the middle, $i", "stage", buildJsonObject {
                put("deck", floats(d)); put("points", buildJsonArray { points.forEach { add(floats(listOf(it.first, it.second))) } })
            }, buildJsonObject {
                put("stages", buildJsonArray { stages.forEach { add(line(it.scale, it.dx, it.dy)) } })
                put("points", buildJsonArray {
                    for (amount in listOf(0f, 0.25f, 1f)) for ((x, y) in points) { val (px, py) = stages[0].apply(x, y, 550f, 400f, amount); add(line(px, py)) }
                })
            })
        }
        ask("the float's measures", "measures", buildJsonObject { }, buildJsonObject {
            put("measures", line(ZenFloat.DRIFT, ZenFloat.SPIN, ZenFloat.LEAN, ZenFloat.SCALE_LEAN, ZenFloat.SCALE_PERIOD, ZenFloat.SCALE_STEP, ZenPick.BOX_SLOP, ZenSnap.RADIUS, ZenShadow.REST_LIFT, ZenCorner.WIDTH, ZenCorner.HEIGHT))
            put("none", line(ZenStage.NONE.scale, ZenStage.NONE.dx, ZenStage.NONE.dy))
            put("keys", line(ZenArrangement.key(0, 0), ZenArrangement.key(0, 999), ZenArrangement.key(2, 14)))
        })
        for (seconds in listOf(0f, 0.7f, 3.25f, 17.5f, 123.4f, 3600f)) {
            val cards = listOf(0, 1, 2, 7, 39, 59, 1_000, 2_014, -3, Int.MAX_VALUE)
            ask("the float at $seconds", "float", buildJsonObject { put("seconds", seconds.toString()); put("cards", ints(cards)) }, buildJsonObject {
                put("alone", buildJsonArray { cards.forEach { add(pose(ZenFloat.pose(it, seconds))) } })
                put("groups", buildJsonArray { cards.forEach { add(pose(ZenFloat.group(it, seconds))) } })
                put("scales", buildJsonArray { cards.forEach { add(pose(ZenFloat.scales(it % 10, it / 10, seconds))) } })
                put("inBlock", buildJsonArray { cards.forEach { add(pose(ZenFloat.inBlock(it % 7, it % 10, it % 4, seconds))) } })
            })
        }
        val lifts = listOf(-1f, -0.0125f, -0.0124f, 0f, 0.02f, 0.032f, 0.1f, 0.15625f, 0.157f, 1f)
        ask("shadows", "shadow", buildJsonObject { put("lifts", floats(lifts)) }, buildJsonObject {
            put("shadows", buildJsonArray { lifts.forEach { l -> ZenShadow.of(l).let { add(line(it.dx, it.dy, it.blur, it.alpha)) } } })
        })
        val at = listOf(1480f to 900f, down(1480f) to 900f, 1500f to down(900f), 1920f to 1080f, up(1920f) to 1080f, 1920f to up(1080f), 1300f to 1000f, 0f to 0f, 0f to 50f, 50f to 0f, -10f to 50f)
        for ((w, h, row) in listOf(Triple(1920f, 1080f, 0f), Triple(1920f, 1080f, 700f), Triple(1920f, 1080f, 100f), Triple(0f, 1080f, 0f), Triple(1920f, 0f, 0f), Triple(0f, 100f, 0f), Triple(100f, 0f, 0f))) {
            ask("the corner of $w by $h with $row of buttons", "corner", buildJsonObject {
                put("window", floats(listOf(w, h))); put("row", row.toString()); put("at", buildJsonArray { at.forEach { add(floats(listOf(it.first, it.second))) } })
            }, buildJsonObject { put("in", buildJsonArray { at.forEach { add(ZenCorner.reaches(it.first, it.second, w, h, row)) } }) })
        }
        val picked = listOf(emptyList(), listOf(3), listOf(3, 9), listOf(9, 3, 4))
        for (s in picked) for (key in listOf(3, 5)) for (shift in listOf(false, true)) {
            val was = s.toSet()
            val block = setOf(5, 3, 8)
            ask("$s picked out, $key pressed${if (shift) " with Shift" else ""}", "press", buildJsonObject {
                put("selection", ints(s)); put("key", key); put("shift", shift); put("block", ints(block))
            }, buildJsonObject {
                put("click", ints(ZenGestures.click(was, key, shift))); put("doubleClick", ints(ZenGestures.doubleClick(was, block, shift)))
                put("carried", ints(ZenGestures.carried(was, key, shift))); put("while", ints(ZenGestures.selectionWhileCarrying(was, key, shift)))
                put("table", ints(ZenGestures.tableClick(was, shift))); put("toggle", ints(ZenPick.toggle(was, key))); put("combine", ints(ZenPick.combine(was, block, shift)))
            })
        }
    }

    // ---- zen-cards ------------------------------------------------------------------------------------------------

    private fun of(m: ZenMembership): String = "${m.group}:${m.col}:${m.row}"

    private fun all(ms: Map<Int, ZenMembership>): String = ms.entries.joinToString(" ") { "${it.key}=${of(it.value)}" }

    private fun said(r: ZenSnap.Result): String = when (r) {
        ZenSnap.Result.Home -> "home"
        ZenSnap.Result.Free -> "free"
        is ZenSnap.Result.Beside -> "beside ${r.target} ${r.dx} ${r.dy} ${of(r.membership)}"
    }

    private fun said(r: ZenSnap.GroupResult): String = when (r) {
        ZenSnap.GroupResult.Home -> "home"
        is ZenSnap.GroupResult.Free -> "free ${all(r.memberships)}"
        is ZenSnap.GroupResult.Beside -> "beside ${r.target} ${r.dx} ${r.dy} ${all(r.memberships)}"
    }

    /** What is done to the table, one after another. */
    private sealed interface Hand {
        data class Move(val keys: List<Int>, val dx: Float, val dy: Float) : Hand
        data class Drop(val keys: List<Int>, val anchor: Int) : Hand
        data class One(val key: Int) : Hand
        data object Reset : Hand
    }

    /** A main deck in rows of [columns] and a few cards of an Extra Deck under it, in blocks of whole columns. */
    private fun table(cards: Int, columns: Int, extra: Int, w: Float = 100f, h: Float = 146f): Map<Int, ZenHome> = LinkedHashMap<Int, ZenHome>().apply {
        for (i in 0 until cards) {
            val col = i % columns
            put(ZenArrangement.key(0, i), ZenHome(col * w + 40f, i / columns * h + 30f, w, h, ZenMembership(col / 3, col % 3, i / columns)))
        }
        for (i in 0 until extra) put(ZenArrangement.key(1, i), ZenHome(i * 80f + 40f, 900f, 80f, 116.8f, ZenMembership(50, i, 0)))
    }

    private fun play(name: String, homes: Map<Int, ZenHome>, hands: List<Hand>, into: MutableList<ParityCase>, still: Boolean = false) {
        val a = ZenArrangement()
        // Where the deck is not scaled, its cards' edges are whole pixels, and are asked for exactly.
        val stage = if (still) ZenStage.NONE else ZenStage.of(40f, 30f, 900f, 980f, 1920f, 1080f)
        val probes = if (still) {
            listOf(40f to 30f, down(40f) to 30f, 40f to down(30f), 140f to 30f, down(140f) to 176f, 640f to 30f, down(640f) to 30f, 40f to 322f, 40f to down(322f))
        } else {
            listOf(960f to 540f, 700f to 300f, 520f to 200f, 1200f to 800f, 5f to 5f, 830f to 415f)
        }
        val boxes = if (still) {
            listOf(listOf(0f, 0f, 40f, 800f), listOf(640f, 0f, 700f, 800f), listOf(0f, 0f, 800f, 30f), listOf(0f, 322f, 800f, 500f), listOf(down(640f), 0f, 700f, 800f), listOf(0f, down(322f), 800f, 500f), listOf(140f, 176f, 240f, 322f))
        } else {
            listOf(listOf(600f, 200f, 900f, 420f), listOf(1300f, 900f, 1000f, 500f), listOf(700f, 300f, 700f, 300f), listOf(0f, 0f, 1920f, 1080f))
        }
        val told = hands.map { hand ->
            val said = when (hand) {
                is Hand.Move -> { if (hand.keys.size == 1) a.move(hand.keys[0], hand.dx, hand.dy) else a.moveAll(hand.keys, hand.dx, hand.dy); "" }
                is Hand.Drop -> said(a.dropAll(hand.keys, hand.anchor, homes))
                is Hand.One -> said(a.drop(hand.key, homes))
                Hand.Reset -> { a.reset(); "" }
            }
            val keys = homes.keys.filter { a.isMoved(it) || a.layerOf(it) != 0 || a.membershipOf(it, homes.getValue(it).membership) != homes.getValue(it).membership }
            buildJsonObject {
                put("said", said); put("version", a.version); put("empty", a.isEmpty)
                put("cards", keys.joinToString(" ") { k -> val (x, y) = a.offsetOf(k); "$k@$x,$y^${a.layerOf(k)}${if (a.isMoved(k)) "" else "-"}${of(a.membershipOf(k, homes.getValue(k).membership))}" })
                put("at", line(*probes.map { (x, y) -> ZenPick.at(x, y, homes, a, stage, 490f, 520f) }.toTypedArray()))
                put("within", buildJsonArray { boxes.forEach { b -> add(ZenPick.within(b[0], b[1], b[2], b[3], homes, a, stage, 490f, 520f).joinToString(",")) } })
                put("blocks", buildJsonArray { (homes.keys.take(1) + homes.keys.drop(4).take(1) + 777).forEach { add(a.blockOf(it, homes).joinToString(",")) } })
                put("rect", (keys.take(2) + 777).joinToString(" ") { k -> ZenPick.rectOf(k, homes, a, stage, 490f, 520f)?.joinToString(",") ?: "-" })
            }
        }
        into.add(ParityCase(name, buildJsonObject {
            put("homes", buildJsonArray { homes.forEach { (k, h) -> add(buildJsonObject { put("key", k); put("at", floats(listOf(h.x, h.y, h.width, h.height))); put("block", ints(listOf(h.membership.group, h.membership.col, h.membership.row))) }) } })
            put("hands", buildJsonArray {
                hands.forEach { hand ->
                    add(buildJsonObject {
                        when (hand) {
                            is Hand.Move -> { put("move", ints(hand.keys)); put("by", floats(listOf(hand.dx, hand.dy))) }
                            is Hand.Drop -> { put("drop", ints(hand.keys)); put("anchor", hand.anchor) }
                            is Hand.One -> put("one", hand.key)
                            Hand.Reset -> put("reset", true)
                        }
                    })
                }
            })
            put("stage", line(stage.scale, stage.dx, stage.dy))
            put("probes", buildJsonArray { probes.forEach { add(floats(listOf(it.first, it.second))) } })
            put("boxes", buildJsonArray { boxes.forEach { add(floats(it)) } })
        }, buildJsonObject { put("told", JsonArray(told)) }))
    }

    private fun zenCards(): List<ParityCase> = buildList {
        val six = table(12, 6, 3)
        fun one(name: String, vararg hands: Hand) = play(name, six, hands.toList(), this)
        one("nothing done", Hand.Reset, Hand.One(4), Hand.One(777), Hand.Drop(emptyList(), 3), Hand.Drop(emptyList(), 777), Hand.Drop(listOf(777, 778), 777))
        one("a card nudged and let go goes home", Hand.Move(listOf(3), 20f, -10f), Hand.One(3))
        one("at the reach of its slot it stays out", Hand.Move(listOf(3), down(35f), 0f), Hand.One(3), Hand.Move(listOf(3), 35f, 0f), Hand.One(3))
        one("flush right of the row's last", Hand.Move(listOf(0), 612f, 5f), Hand.One(0), Hand.Move(listOf(0), 3f, 0f), Hand.One(0))
        one("under the last row", Hand.Move(listOf(1), 10f, 300f), Hand.One(1), Hand.Move(listOf(2), 0f, 290f), Hand.One(2))
        one("over the first row and left of it", Hand.Move(listOf(8), 5f, -290f), Hand.One(8), Hand.Move(listOf(7), -210f, 0f), Hand.One(7))
        one("a slot another card fills is none", Hand.Move(listOf(0), 105f, 5f), Hand.One(0))
        one("far from all of them", Hand.Move(listOf(5), 900f, 500f), Hand.One(5), Hand.Move(listOf(4), 1000f, 505f), Hand.One(4), Hand.Move(listOf(5), 0f, 400f), Hand.One(5))
        one("a smaller card beside a larger", Hand.Move(listOf(1_000), 610f, -860f), Hand.One(1_000), Hand.Move(listOf(1_001), -90f, -860f), Hand.One(1_001), Hand.Move(listOf(1_002), 0f, -575f), Hand.One(1_002))
        one("a larger beside a smaller", Hand.Move(listOf(11), -260f, 730f), Hand.One(11), Hand.Move(listOf(10), -500f, 740f), Hand.Drop(listOf(10), 10))
        one("the pile", Hand.Move(listOf(3), 200f, 60f), Hand.Move(listOf(9), 210f, -80f), Hand.Move(listOf(9, 3, 1), 5f, 5f), Hand.Move(listOf(1, 3, 9), 5f, 5f), Hand.Reset, Hand.Reset)
        one("cards let go together near home", Hand.Move(listOf(2, 3, 9), 12f, 12f), Hand.Drop(listOf(2, 3, 9), 3))
        one("one of them not near its own", Hand.Move(listOf(2), 30f, 0f), Hand.Move(listOf(2, 3), 12f, 12f), Hand.Drop(listOf(2, 3), 3))
        one("two carried to the end of a row", Hand.Move(listOf(0, 1), 607f, -4f), Hand.Drop(listOf(0, 1), 0), Hand.Move(listOf(6), 800f, 3f), Hand.One(6))
        one("two that would lie on another", Hand.Move(listOf(0, 7), 300f, 296f), Hand.Drop(listOf(0, 7), 7), Hand.Move(listOf(0, 7), 105f, 5f), Hand.Drop(listOf(0, 7), 7))
        one("gathered from three blocks and set down alone", Hand.Move(listOf(0), 900f, 420f), Hand.Move(listOf(4), 620f, 415f), Hand.Move(listOf(1_002), 940f, 180f), Hand.Drop(listOf(0, 4, 1_002), 4), Hand.Move(listOf(0, 4, 1_002), 50f, 30f), Hand.Drop(listOf(1_002, 0, 4), 777))
        one("one twice, and one nobody knows", Hand.Move(listOf(2, 2), 400f, 500f), Hand.Drop(listOf(2, 2), 2), Hand.Move(listOf(3, 777), 400f, 505f), Hand.Drop(listOf(3, 777), 777), Hand.Drop(listOf(777), 777))
        one("beside another, and then home again", Hand.Move(listOf(0), 612f, 5f), Hand.One(0), Hand.Move(listOf(0), -590f, 4f), Hand.One(0))
        one("two beside another, and then home again", Hand.Move(listOf(0, 1), 607f, -4f), Hand.Drop(listOf(0, 1), 0), Hand.Move(listOf(0, 1), -590f, 4f), Hand.Drop(listOf(0, 1), 0))
        one("beside another, and all put back", Hand.Move(listOf(0), 612f, 5f), Hand.One(0), Hand.Move(listOf(2, 3), 900f, 500f), Hand.Drop(listOf(2, 3), 3), Hand.Reset)
        one("two at the reach of their slots stay out", Hand.Move(listOf(2, 3), down(35f), 0f), Hand.Drop(listOf(2, 3), 3), Hand.Move(listOf(8, 9), 35f, 0f), Hand.Drop(listOf(8, 9), 9))
        play("the edges to the pixel", six, listOf(Hand.Reset, Hand.Move(listOf(5), 0f, 300f), Hand.One(5)), this, still = true)
        // A slot half covered by another card is still one, and one covered by any more is not.
        fun loose(vararg at: Pair<Float, Float>): Map<Int, ZenHome> = LinkedHashMap<Int, ZenHome>().apply {
            at.forEachIndexed { i, (x, y) -> put(i, ZenHome(x, y, 100f, 146f, ZenMembership(i, 0, 0))) }
        }
        for (over in listOf(0f, 1f, 49f)) {
            play("a slot covered by half and $over across", loose(0f to 0f, 150f - over to 0f, 1000f to 1000f), listOf(Hand.Move(listOf(2), -897f, -998f), Hand.One(2)), this)
            play("a slot covered by half and $over down", loose(0f to 0f, 0f to 219f - over, 1000f to 1000f), listOf(Hand.Move(listOf(2), -998f, -851f), Hand.One(2)), this)
            play("the second of two over half and $over across", loose(0f to 0f, 300f - over to 0f, 1000f to 1000f, 1150f to 1000f), listOf(Hand.Move(listOf(2, 3), -897f, -1000f), Hand.Drop(listOf(2, 3), 2)), this)
            play("the second of two over half and $over down", loose(0f to 0f, 100f to 273f - over, 1000f to 1000f, 1000f to 1200f), listOf(Hand.Move(listOf(2, 3), -897f, -1000f), Hand.Drop(listOf(2, 3), 2)), this)
        }
        val ties = table(4, 4, 0)
        play("two slots as near", ties, listOf(Hand.Move(listOf(0), 0f, 160f), Hand.One(0), Hand.Move(listOf(1), 50f, 146f), Hand.One(1), Hand.Move(listOf(3), -50f, 146f), Hand.One(3)), this)
        play("two slots as near, the map the other way", LinkedHashMap<Int, ZenHome>().apply { ties.entries.reversed().forEach { put(it.key, it.value) } }, listOf(Hand.Move(listOf(1), 50f, 146f), Hand.One(1), Hand.Move(listOf(3), -50f, 146f), Hand.One(3)), this)
        val r = SplitMix(1_104)
        repeat(24) { round ->
            val homes = table(8 + r.below(20), 4 + r.below(6), r.below(6), 40f + r.below(80), 60f + r.below(120))
            val keys = homes.keys.toList()
            val hands = buildList {
                repeat(10) {
                    val n = 1 + r.below(4)
                    val picked = List(n) { keys[r.below(keys.size)] }.distinct()
                    // Aimed at another card's edge, a little off, half the time.
                    val from = homes.getValue(picked[0])
                    val to = homes.getValue(keys[r.below(keys.size)])
                    val side = r.below(4)
                    val dx = if (r.below(2) == 0) to.x - from.x + (if (side == 0) to.width else if (side == 1) -from.width else 0f) + r.below(41) - 20f else r.below(1_200) - 600f
                    val dy = if (r.below(2) == 0) to.y - from.y + (if (side == 2) to.height else if (side == 3) -from.height else 0f) + r.below(41) - 20f else r.below(1_000) - 300f
                    add(Hand.Move(picked, dx, dy))
                    add(if (picked.size == 1) Hand.One(picked[0]) else Hand.Drop(picked, picked[r.below(picked.size)]))
                }
            }
            play("a garden kept by nobody, $round", homes, hands, this)
        }
    }

    // ---- zen-labels -----------------------------------------------------------------------------------------------

    private fun zenLabels(): List<ParityCase> = buildList {
        val decks = listOf("aaabbb" to 6, "aaabbbaaabbb" to 6, "aab.aabb.bbbaacc" to 4, "a" to 1, "" to 3, "aaaa.aaaa" to 5)
        for ((deck, columns) in decks) {
            val keys = deck.map { if (it == '.') null else it.toString() }
            val layout = GroupPieces.of(keys, columns)
            val gone = listOf(emptyList(), listOf(0), listOf(0, 1, 2), listOf(1), keys.indices.toList())
            ask("$deck in $columns", "edge", buildJsonObject {
                put("deck", deck); put("columns", columns); put("gone", buildJsonArray { gone.forEach { add(ints(it)) } }); put("needs", floats(listOf(1f, 1.5f, 3f)))
            }, buildJsonObject {
                put("edges", buildJsonArray {
                    for (g in gone) for (key in listOf("a", "b", "c")) for (need in listOf(1f, 1.5f, 3f)) add(ZenLabels.edge(layout, keys, key, need) { it in g }?.let { "${it.first}:${it.cells}" } ?: "-")
                })
            })
        }
        for (row in listOf(0, 1, 4, -1)) for (first in listOf(true, false)) {
            val sizes = listOf(listOf(20f, 44f, 26f, 14f), listOf(14f, 13.9f, 26f, 14f), listOf(down(14f), 14f, 26f, 14f), listOf(90f, 90f, 26f, 14f), listOf(90f, 90f, 10f, 14f), listOf(0f, 0f, 0f, 0f))
            ask("row $row ${if (first) "of the first section" else "of another"}", "tab", buildJsonObject {
                put("row", row); put("first", first); put("sizes", buildJsonArray { sizes.forEach { add(floats(it)) } })
            }, buildJsonObject { put("tabs", line(*sizes.map { ZenLabels.tab(row, first, it[0], it[1], it[2], it[3]) }.toTypedArray())) })
        }
    }

    // ---- hsb ------------------------------------------------------------------------------------------------------

    private fun hsb(): List<ParityCase> = buildList {
        // A colour taken up: a grey keeps the hue it is given.
        val taken = listOf(0xFF1F4E79L, 0x801F4E79L, 0xFF000000L, 0xFFFFFFFFL, 0xFF808080L, 0xFFFF0000L, 0L)
        for (hue in listOf(0f, 0.25f, 0.999f)) ask("taken up at $hue", "of", buildJsonObject { put("hue", hue.toString()); put("argb", buildJsonArray { taken.forEach { add(JsonPrimitive(it)) } }) }, buildJsonObject {
            put("hsb", buildJsonArray { taken.forEach { add(line(*Hsb.of(it, hue).toTypedArray())) } })
        })
        // The primaries and the greys, two channels alike in every order, and a sweep.
        val steps = listOf(0, 1, 77, 128, 254, 255)
        for (r in steps) ask("red $r", "from", buildJsonObject { put("rgb", ints(steps.flatMap { g -> steps.flatMap { b -> listOf(r, g, b) } })) }, buildJsonObject {
            put("hsb", buildJsonArray { for (g in steps) for (b in steps) add(line(*Hsb.fromRgb(r, g, b).toTypedArray())) })
        })
        // Any number is a hue, and a grey has none.
        val hues = listOf(0f, down(1f), 1f, -0.25f, 0.1f, 1 / 6f, 0.25f, 0.5f, down(0.5f), 0.7f, 5 / 6f, 0.95f, 7.3f, -3.6f, 1e9f, Float.NaN)
        for (hue in hues) {
            val of = listOf(0f to 0f, 0f to 0.5f, 0f to 1f, 1f to 1f, 0.5f to 0.8f, 0.698f to 1f, 1f to 0.01f, 0.003f to 0.999f)
            ask("hue $hue", "to", buildJsonObject { put("hue", hue.toString()); put("of", floats(of.flatMap { listOf(it.first, it.second) })) }, buildJsonObject {
                put("rgb", ints(of.map { (s, v) -> Hsb.toRgb(hue, s, v) and 0xffffff }))
            })
        }
    }
}

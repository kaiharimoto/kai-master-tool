package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.avatar.AiSignals
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarFrame
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarGeometry
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarLayout
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarPlay
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarRig
import com.kaiharimoto.mastertool.core.ai.avatar.BodyPose
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.avatar.EyeGlyph
import com.kaiharimoto.mastertool.core.ai.avatar.EyePose
import com.kaiharimoto.mastertool.core.ai.avatar.EyeShape
import com.kaiharimoto.mastertool.core.ai.avatar.MarkList
import com.kaiharimoto.mastertool.core.ai.avatar.MarkShape
import com.kaiharimoto.mastertool.core.ai.avatar.MoodTracker
import com.kaiharimoto.mastertool.core.ai.avatar.Pose
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyEars
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.math.nextDown
import kotlin.math.nextUp

/*
 * R7.8a, Ai's face: its drawing as traced, its twenty faces, the rig that moves them and which of them it wears.
 *
 * A float is written as Kotlin writes one, which reads back as the same. One that passed through `sin` or its kind went
 * through the double's and was cut back to a float, so the last place a system may differ in is gone from it. A long run
 * is held by a digest of the whole state after each step, and by the state itself now and then.
 */
internal object ParityFace {
    /** The lanes with a random group, for `ParityStir`. */
    fun stirred(): List<ParityLane> = listOf(
        ParityLane("avatar-mood", "com.kaiharimoto.mastertool.core.ai.avatar: MoodTracker, AvatarPlay", moods()),
    )

    fun lanes(): List<ParityLane> = listOf(
        ParityLane("traced-art", "com.kaiharimoto.mastertool.core.ai: avatar.AvatarGeometry, chessy.ChessyEars", traced()),
        ParityLane("avatar-faces", "com.kaiharimoto.mastertool.core.ai.avatar: Expression, EyeShape, MarkShape, AvatarLayout", faces()),
        ParityLane("avatar-rig", "com.kaiharimoto.mastertool.core.ai.avatar.AvatarRig", rigs()),
    ) + stirred()

    /**
     * Long runs of steps in little room: the steps one text, `;` between them, a step of time its length alone, and `*n`
     * for the same one again; what each step answered under one digest for ten in a row, and written out where [whole] says.
     */
    internal fun script(todo: List<List<String>>): JsonPrimitive {
        val said = ArrayList<Pair<String, Int>>()
        for (w in todo) {
            val one = if (w[0] == "step") w.drop(1).joinToString(" ") else w.joinToString(" ")
            if (said.lastOrNull()?.first == one) said[said.lastIndex] = one to said.last().second + 1 else said += one to 1
        }
        return JsonPrimitive(said.joinToString(";") { (one, n) -> if (n == 1) one else "$one*$n" })
    }
    internal fun byTens(seen: List<String>): JsonArray = words(seen.chunked(10).map { sha(it.joinToString("\n")) })

    internal fun many(xs: FloatArray): String = xs.joinToString(" ")
    /** Floats by their bits, which is quicker to write by the hundred: for a digest. */
    internal fun bits(xs: FloatArray): String = xs.joinToString(" ") { "${it.toBits()}" }
    internal fun many(vararg xs: Any?): String = xs.joinToString(" ")
    internal fun said(vararg xs: Pair<String, Any?>): JsonObject = JsonObject(xs.associate { (k, v) -> k to if (v is JsonElement) v else JsonPrimitive("$v") })

    // ---- traced-art ---------------------------------------------------------------------------------------------------

    private fun traced(): List<ParityCase> = listOf(
        case("head", "head", expect = AvatarGeometry.run {
            said(
                "WIDTH" to WIDTH, "HEIGHT" to HEIGHT, "PIVOT_X" to PIVOT_X, "PIVOT_Y" to PIVOT_Y, "RING_X" to RING_X, "RING_Y" to RING_Y, "RING_TILT" to RING_TILT, "RING_DEPTH" to RING_DEPTH,
                "body" to many(body),
                "veins" to JsonArray(veins.map { said("name" to it.name, "path" to many(it.path), "width" to it.width, "closed" to JsonPrimitive(it.closed)) }),
                "cheeks" to words(cheeks.map { many(it.cx, it.cy, it.rx, it.ry, it.tilt) }),
                "eyeL" to eyeL.run { many(cx, cy, rx, ry, tilt, n) }, "eyeR" to eyeR.run { many(cx, cy, rx, ry, tilt, n) },
            )
        }),
        case("ears", "ears", expect = ChessyEars.run { said("HEIGHT" to HEIGHT, "LEFT" to many(LEFT), "RIGHT" to many(RIGHT)) }),
    )

    // ---- avatar-faces -------------------------------------------------------------------------------------------------

    private fun eye(e: EyePose) = e.run { many(rx, ry, n, tilt, lidTop, slant, tcurve, lidBot, curve, dx, dy, glyph) }
    internal fun body(b: BodyPose) = b.run { many(bx, by, rot, sx, sy, vein, comet, zzz, spark, dots, excl, quest, note, sweat, anger, blush, tears, bubble, starpop, hearts) }
    private fun pose(p: Pose) = "${eye(p.l)}|${eye(p.r)}|${body(p.b)}|${p.noGaze}"

    /** Every limit a face's loop has, in its own time, and how long the loop is. */
    private val limits = mapOf(
        Expression.LISTENING to (listOf(.3f * 1.9f) to 1.9f), Expression.THINKING to (listOf(1.6f) to 3.2f),
        Expression.READING to (listOf(.84f * 1.3f, 1.3f, 2.6f, 3.9f, 5.2f) to 1.3f), Expression.SPEAKING to (listOf(.8f * 3.8f, .19f, .38f) to 3.8f),
        Expression.FOUND to (listOf(1.6f) to 2.8f), Expression.DONE to (listOf(.5f, 1.85f) to 2.2f), Expression.WAITING to (listOf(1.5f, 1.7f, 1.8f, 2f) to 2.4f),
        Expression.OOPS to (listOf<Float>() to 3f), Expression.SURPRISED to (listOf<Float>() to 3f), Expression.WINK to (listOf(.2f, .28f, .34f, 1.1f, 1.35f, 1.5f) to 2.8f),
        Expression.WAKING to (listOf(1.1f, 1.9f, 2.05f, 2.2f, 2.35f, 2.55f, 3.3f) to 5.2f), Expression.LOVE to (listOf(.18f * .9f) to .9f),
    )

    /** Moments of a loop: a grid with no round numbers in it, and both sides of every limit, in the first turn and a later one. */
    internal fun moments(at: List<Float>, turn: Float): List<Float> = buildList {
        for (i in 0..60) add(i * .1171f)
        for (x in at + turn) for (k in listOf(0f, turn, 7 * turn)) { val y = x + k; add(y); add(y.nextDown()); add(y.nextUp()); add(y + .013f); add(y - .013f) }
        add(1234.567f)
    }.distinct()

    private fun number(r: SplitMix, from: Float, to: Float): Float = from + (to - from) * r.below(10_001) / 10_000f

    private fun faces(): List<ParityCase> = buildList {
        val ids = Expression.entries.map { it.id } + listOf("", "Idle", "nothing")
        add(case("the faces", "faces", "ids" to words(ids), expect = said(
            "faces" to words(Expression.entries.map { "$it|${it.id}|${it.title}|${it.kaomoji}|${it.blinks}|${it.gazes}|${it.lean}" }),
            "byId" to words(ids.map { Expression.byId(it) }),
        )))
        for (e in Expression.entries) {
            val (at, turn) = limits[e] ?: (emptyList<Float>() to 4.2f)
            val times = moments(at, turn)
            val p = Pose()
            add(case("${e.id}, by the moment", "poses", "face" to JsonPrimitive(e.name), "at" to words(times), expect = said(
                "still" to pose(p.also { e.pose(null, it) }),
                "poses" to words(times.mapIndexed { i, t -> e.pose(t, p); if (i % 25 == 7) pose(p) else sha(pose(p)) }),
            )))
        }
        val r = SplitMix(78_100)
        val asked = List(260) { i ->
            val glyph = if (i % 5 == 4) EyeGlyph.entries[r.below(4)].name else "-"
            listOf(
                number(r, 0f, 24f), number(r, -1f, 25f), if (r.below(3) > 0) 2f else number(r, .2f, 4f), number(r, -20f, 20f), if (r.below(3) == 0) 0f else number(r, 0f, 1f),
                if (r.below(2) == 0) 0f else number(r, -1f, 1f), if (r.below(3) > 0) 0f else number(r, -1f, 1f), if (r.below(3) == 0) 0f else number(r, 0f, 1f), if (r.below(2) == 0) 0f else number(r, -1f, 1f),
                number(r, -8f, 8f), number(r, -8f, 8f), glyph, if (r.below(2) == 0) "L" else "R", listOf(1f, 1.1f, .4f, 0f)[r.below(4)],
            )
        }
        val out = FloatArray(2 * EyeShape.POINTS)
        val placed = EyeShape.Placed()
        add(case("an eye's outline", "target", "eyes" to steps(asked), expect = words(asked.mapIndexed { i, w ->
            EyeShape.target(eyeOf(w), if (w[12] == "L") AvatarGeometry.eyeL else AvatarGeometry.eyeR, w[13] as Float, out, placed)
            val at = placed.run { many(cx, cy, tilt, open) }
            "$at " + if (i % 40 == 3) many(out) else sha(many(out))
        })))
        val eased = asked.zipWithNext().take(60).mapIndexed { i, (a, b) -> a.take(12) + b.take(12) + listOf(0f, 1f, .3f, .07f)[i % 4] }
        add(case("a pose on its way to another", "ease", "eyes" to steps(eased), expect = words(eased.map { w -> eye(eyeOf(w).also { it.ease(eyeOf(w.drop(12)), w[24] as Float) }) })))
        add(case("the glyphs", "glyphs", expect = words(EyeGlyph.entries.map { many(EyeShape.glyphs.getValue(it)) })))
        val shapes = listOf(
            listOf("0.0", "0.0", "1.0", "0.0", "1.0", "1.0", "0.0", "1.0"), listOf("0.0", "0.0", "0.0", "1.0", "1.0", "1.0", "1.0", "0.0"), listOf("1.0", "-1.0", "1.0", "0.25", "-1.0", "0.0"), listOf("1.0", "0.5", "1.0000000001", "-0.25", "-3.0", "0.0"),
            listOf("1.0", "0.0", "1.0", "0.0", "0.0", "2.0", "-1.0", "0.0"), listOf("0.0", "0.0", "2.0", "0.0"),
        ) + List(12) { List(2 * (3 + r.below(9))) { "${(r.below(4001) - 2000) / 700.0}" } }
        add(case("a closed line as an eye's points", "resample", "shapes" to steps(shapes), expect = words(shapes.map { w -> many(EyeShape.resample(w.map { it.toDouble() }.chunked(2) { (x, y) -> x to y })) })))
        add(case("the marks", "marks", expect = words(MarkShape.entries.map { m -> "$m ${m.ink} " + m.parts.joinToString(";") { "${it.d}~${it.stroke}" } })))
        add(case("where everything stands", "layout", expect = AvatarLayout.run {
            fun p(x: Pair<Float, Float>) = many(x.first, x.second)
            said(
                "full" to full.run { many(x, y, size) }, "glyph" to glyph.run { many(x, y, size) }, "COMET_X" to COMET_X, "COMET_Y" to COMET_Y, "COMET_RX" to COMET_RX, "COMET_RY" to COMET_RY, "COMET_ROT" to COMET_ROT,
                "COMET_PERIOD" to COMET_PERIOD, "sparks" to words(sparks.map { many(it) }), "dots" to words(dots.map(::p)), "MARK_X" to MARK_X, "MARK_Y" to MARK_Y, "NOTE_X" to NOTE_X, "NOTE_Y" to NOTE_Y, "SWEAT_X" to SWEAT_X,
                "SWEAT_Y" to SWEAT_Y, "blushL" to p(blushL), "blushR" to p(blushR), "STAR_FROM_X" to STAR_FROM_X, "STAR_FROM_Y" to STAR_FROM_Y, "STAR_TO_X" to STAR_TO_X, "STAR_TO_Y" to STAR_TO_Y, "hearts" to words(hearts.map(::p)), "mouth" to p(mouth),
            )
        }))
    }

    private fun eyeOf(w: List<Any>): EyePose = EyePose().apply {
        fun f(i: Int) = w[i] as Float
        rx = f(0); ry = f(1); n = f(2); tilt = f(3); lidTop = f(4); slant = f(5); tcurve = f(6); lidBot = f(7); curve = f(8); dx = f(9); dy = f(10)
        glyph = (w[11] as String).takeIf { it != "-" }?.let { EyeGlyph.valueOf(it) }
    }

    // ---- avatar-rig ---------------------------------------------------------------------------------------------------

    internal fun marks(m: MarkList) = (0 until m.size).joinToString(";") { m[it].run { many(shape, x, y, rot, scale, alpha) } }

    private fun rigs(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", "u" to words(listOf(0f, .1f, .34375f, .35f, .5f, 1f, 1.1f, 1.2f, 3f)), expect = AvatarRig.run {
            said(
                "K" to K, "TAU_EYE" to TAU_EYE, "TAU_MOVE" to TAU_MOVE, "TAU_FADE" to TAU_FADE, "BLINK_DURATION" to BLINK_DURATION, "BLINK_MIN" to BLINK_MIN, "BLINK_MAX" to BLINK_MAX, "BLINK_DOUBLE" to BLINK_DOUBLE, "BLINK_SQUASH" to BLINK_SQUASH,
                "GAZE_X" to GAZE_X, "GAZE_Y" to GAZE_Y, "GAZE_LEAN" to GAZE_LEAN, "GAZE_SHIFT" to GAZE_SHIFT, "GAZE_STALE" to GAZE_STALE, "GAZE_DRIFT_MIN" to GAZE_DRIFT_MIN, "GAZE_DRIFT_MAX" to GAZE_DRIFT_MAX, "GLYPH_EYES" to GLYPH_EYES,
                "FACE_SETTLE" to FACE_SETTLE, "TURN_SETTLE" to TURN_SETTLE, "BLINK_LEAD" to BLINK_LEAD, "GLYPH_BELOW_DP" to GLYPH_BELOW_DP, "CALM" to words(CALM),
                "borders" to words(listOf(0f, .1f, .34375f, .35f, .5f, 1f, 1.1f, 1.2f, 3f).map { u -> borders(u).run { many(first, second, third) } }),
            )
        }))
        for (run in 1..32) {
            val r = SplitMix(78_200L + run)
            val glyph = run % 5 == 0
            val still = run % 8 == 0
            // A brisk run, a calm one with long steps, and one that wears each face a while.
            val long = run % 3 == 0
            var px = "NaN"
            var py = "NaN"
            val first = Expression.entries[(run - 1) % 20]
            val todo = buildList {
                if (run % 4 != 1) add(listOf("show", first.name))
                repeat(330) {
                    when (r.below(if (long) 160 else 60)) {
                        0 -> add(listOf("show", (if (r.below(4) == 0) first else Expression.entries[r.below(20)]).name))
                        1, 2 -> { px = "${number(r, -400f, 400f)}"; py = "${number(r, -300f, 300f)}" }
                        3 -> { px = "NaN"; py = "NaN" }
                        4 -> if (run % 8 == 7) add(listOf("still", "${r.below(3) == 0}"))
                    }
                    val dt = if (long) listOf(.05f, .0655f, .05f, .033f)[r.below(4)] else listOf(.0166667f, .0166667f, .008f, .033f, .0166667f, .02f, if (r.below(6) == 0) 0f else .0166667f, if (r.below(9) == 0) -1f else .3f)[r.below(8)]
                    add(listOf("step", "$dt", px, py, listOf("48.0", "1.0", "300.5")[run % 3]))
                }
            }
            add(rigRun("run $run", glyph, still, if (run == 1) 7 else run * 7_919 - 100_000, todo))
        }
        // a pointer left alone until it is stale, then moved straight across, and straight up
        val moves = listOf(listOf("120.0", "40.0"), listOf("120.0", "-90.0"), listOf("-60.0", "-90.0"), listOf("-60.0", "-90.0"))
        add(rigRun("a pointer moved one way at a time", false, false, 41, moves.flatMap { (x, y) -> List(75) { listOf("step", "0.05", x, y, "48.0") } }))
        // it leaves, and is back on the very same spot when that is stale: nothing moved, so nothing is looked at
        add(rigRun("a pointer back where it was", false, false, 42, List(10) { listOf("step", "0.05", "120.0", "40.0", "48.0") } + List(70) { listOf("step", "0.05", "NaN", "NaN", "48.0") } + List(40) { listOf("step", "0.05", "120.0", "40.0", "48.0") }))
    }

    private fun rigRun(name: String, glyph: Boolean, still: Boolean, seed: Int, todo: List<List<String>>): ParityCase {
        val rig = AvatarRig(glyph, seed, still)
        fun whole(f: AvatarFrame) = f.run { "${many(bx, by, rot, sx, sy, strokeL, strokeR, veins)}|${marks(behind)}|${marks(fx)}|${marks(front)}|${marks(top)}" }
        val seen = todo.mapIndexed { i, w ->
            when (w[0]) {
                "show" -> { rig.show(Expression.valueOf(w[1])); "${rig.expression} ${rig.worn}" }
                "still" -> { rig.still = w[1] == "true"; "${rig.still}" }
                else -> {
                    val f = rig.step(w[1].toFloat(), w[2].toFloat(), w[3].toFloat(), w[4].toFloat())
                    val said = "${rig.lively} ${rig.blinkNear()} ${rig.blinkShut} ${rig.worn} ${rig.clock} "
                    said + if (i % 45 == 20) whole(f) else sha(whole(f) + bits(f.eyeL) + bits(f.eyeR))
                }
            }
        }
        return case(name, "run", "rig" to words(listOf(glyph, seed, still)), "steps" to steps(todo), expect = said("seen" to words(seen), "eyes" to many(rig.frame.eyeL) + " " + many(rig.frame.eyeR)))
    }

    // ---- avatar-mood --------------------------------------------------------------------------------------------------

    private val thanks = listOf("thanks!", "Thank you so much", "THX", "ty", "party", "ty.", "x_ty", "cheers, mate", "arigatou", "ARIGATO", "arigatouu", "thank  you", "thank u", "\u3042\u308a\u304c\u3068\u3046", "no", "", "than\u212as", "the \u017fhanks", "\u00e9thx", "thx\u00e9", "ty_", "7ty", "\u3042\u308a\u304c")
    private val problems = listOf("The limit was reached", "quota", "HTTP 429", "HTTP 4290", "Too many requests", "too  many requests", "No credit left", "Usage", "u\u017fage", "LIM\u0130T", "the network is down", "", "limi t", "quot", "HTTP 42", "too many request", "credi", "usag", "a quota", "too many requests at once", "credits", "usages")
    private fun one(r: AvatarPlay.Reaction?) = r?.run { "$face|$seconds|$line" }

    private fun signals(w: List<String>): AiSignals {
        val on = w[1].map { it == 'x' }
        return AiSignals(on[0], on[1], w[2].takeIf { it != "-" }, on[2], w[3].takeIf { it != "-" }, on[3], on[4], on[5], on[6], on[7])
    }

    private fun moods(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = said(
            "mood" to MoodTracker.run { many(FOUND, DONE, SAD, SHY, PROBLEM, WAKING, SLEEP_AFTER, MAX_EXPRESS) }, "reading" to words(MoodTracker.reading), "finding" to words(MoodTracker.finding), "expressible" to words(MoodTracker.expressible),
            "play" to AvatarPlay.run { many(POKES, POKE_WINDOW, HOLD, HOLD_LONGER, STROKE_GAP, PET_TURNS, PET_TRAVEL, PET_EVERY, DWELL) }, "taps" to words(AvatarPlay.TAPS.map(::one)),
        )))
        val said = thanks + problems + ParityStir.texts("avatar-said", thanks + problems, listOf("ty", "thx", "thanks", "thank you", "limit", "429", "usage", "\u3042\u308a\u304c\u3068", "_", "\u00e9", "\u212a"))
        for ((i, group) in said.chunked(40).withIndex()) {
            add(case("what words mean ${i + 1}", "words", "said" to words(group), expect = words(group.map { "${MoodTracker.isThanks(it)} ${MoodTracker.isLimit(it)}" })))
        }
        val tools = listOf("-", "-", "card_info", "mcp__neue__rulings", "mcp__neue__mcp__neue__rulings", "edit_deck", "search_cards", "xmcp__neue__get_deck", "session_search")
        for (run in 1..24) {
            val r = SplitMix(78_300L + run)
            var now = 0.0
            var input = 0.0
            // What is under way holds for a while, as it does.
            var signals = "........"
            var tool = "-"
            var problem = "-"
            val quiet = run % 3 == 0
            val todo = List(140) {
                now += listOf(.1, .4, 1.3, 7.5, 0.0, if (quiet) 60.0 else 2.5, 30.0, 4.2)[r.below(8)]
                if (r.below(if (quiet) 30 else 5) == 0) input = now - listOf(0.0, 0.0, 1.0, 59.9)[r.below(4)]
                if (r.below(3) == 0) {
                    signals = String(CharArray(8) { if (r.below(if (quiet) 40 else 5) == 0) 'x' else '.' })
                    tool = tools[r.below(tools.size)]
                    problem = if (r.below(4) == 0) problems[r.below(problems.size)].ifEmpty { "-" } else "-"
                }
                when (r.below(14)) {
                    0 -> listOf("moment", Expression.entries[r.below(20)].name, "${r.below(50) / 10.0}", "$now")
                    1 -> listOf("express", Expression.entries[r.below(20)].name, "${r.below(120) / 10.0 - 1.0}", "$now")
                    2 -> listOf(listOf("found", "done", "stopped", "thanked")[r.below(4)], "$now")
                    else -> listOf("at", signals, tool, problem, "$now", "$input")
                }
            }
            add(moodRun("a while of it, run $run", todo))
        }
        // at the very moment: asleep at a minute, not woken by the touch it fell asleep at, and a moment's last instant
        add(moodRun("at the very moment", listOf(
            listOf("at", "........", "-", "-", "59.9", "0.0"), listOf("at", "........", "-", "-", "60.0", "0.0"), listOf("at", "........", "-", "-", "61.0", "60.0"), listOf("at", "........", "-", "-", "62.0", "60.5"),
            listOf("at", "........", "-", "-", "66.1", "66.0"), listOf("at", "........", "-", "-", "66.25", "66.0"), listOf("moment", "DONE", "2.0", "70.0"), listOf("at", "........", "-", "-", "72.0", "70.0"),
            listOf("express", "LOVE", "2.0", "72.0"), listOf("at", "........", "-", "-", "73.5", "70.0"), listOf("at", "........", "-", "-", "74.0", "70.0"),
            // what is over stays over, though the time told goes back; and a face is worn a second at the least
            listOf("at", "........", "-", "-", "73.0", "70.0"), listOf("moment", "DONE", "2.0", "75.0"), listOf("at", "........", "-", "-", "77.5", "70.0"), listOf("at", "........", "-", "-", "76.0", "70.0"),
            listOf("express", "WINK", "0.2", "80.0"), listOf("at", "........", "-", "-", "80.9", "79.0"), listOf("at", "........", "-", "-", "81.05", "79.0"),
        )))
        for (run in 1..16) {
            val r = SplitMix(78_400L + run)
            var now = 0.0
            var way = 1f
            val todo = List(150) {
                now += if (run % 2 == 0) listOf(.05, .1, .2, .3, .1, .15, .59, .61)[r.below(8)] else listOf(.2, .3, .4, .55, 2.2, 6.0, .44, 1.2)[r.below(8)]
                when (r.below(if (run % 2 == 0) 30 else 12)) {
                    0, 1, 2, 3 -> listOf("tap", "$now", "${r.below(9) == 0}")
                    4 -> listOf("double", "$now")
                    5 -> listOf("hold", "${r.below(2) == 0}")
                    6 -> listOf("dwell", listOf("3.99", "4.0", "5.5")[r.below(3)])
                    else -> { if (r.below(3) == 0) way = -way; listOf("stroke", "${if (r.below(8) == 0) 0f else way * (5 + r.below(30))}", "$now", "${r.below(6) == 0}") }
                }
            }
            add(playRun("a hand on it, run $run", todo))
        }
        // the fifth poke at the window's edge and past it, a tap as its temper ends, and stroking on and on
        fun taps(vararg at: String) = at.map { listOf("tap", it, "false") }
        add(playRun("at the very moment of a poke", taps("0.0", "0.5", "1.0", "1.5", "2.2", "8.2", "9.0")))
        add(playRun("a poke too late", taps("0.0", "0.5", "1.0", "1.5", "2.25", "2.3")))
        add(playRun("annoyed to the last", taps("0.0", "0.0", "0.0", "0.0", "0.0", "6.0", "20.0", "20.0", "20.0", "20.0", "20.0", "25.9")))
        // a tap that wakes it and a double tap both let the taps before them go
        add(playRun("taps let go", listOf(listOf("tap", "0.0", "false"), listOf("tap", "0.1", "false"), listOf("tap", "0.2", "true")) + taps("0.3", "0.4", "0.5", "0.6") + listOf(listOf("double", "0.7")) + taps("0.8", "0.9", "1.0", "1.1", "1.2")))
        // enough turns at just far enough, again just as soon as it may, and the way it went counted from nothing after an answer
        fun strokes(dx: String, vararg at: String) = at.mapIndexed { i, t -> listOf("stroke", if (i % 2 == 0) dx else "-$dx", t, "false") }
        add(playRun("just far enough", strokes("15.0", "0.0", "0.0", "0.0", "0.0") + strokes("20.0", "0.5", "0.75", "1.0", "1.2", "1.8", "2.4") + strokes("5.0", "2.5", "2.6", "2.7", "2.8", "2.9", "3.0", "3.1", "3.2", "3.5", "3.7", "3.9", "4.1")))
        add(playRun("a stroke at the gap's edge", strokes("40.0", "0.0", "0.1", "0.2", "0.8", "0.9", "1.0")))
        add(playRun("stroked on and on", List(60) { listOf("stroke", if (it % 2 == 0) "25.0" else "-25.0", "${it / 4.0}", "false") }))
    }

    private fun moodRun(name: String, todo: List<List<String>>): ParityCase {
        val t = MoodTracker()
        return case(name, "moods", "steps" to steps(todo), expect = words(todo.map { w ->
                val face = when (w[0]) {
                    "moment" -> t.moment(Expression.valueOf(w[1]), w[2].toDouble(), w[3].toDouble())
                    "express" -> t.express(Expression.valueOf(w[1]), w[2].toDouble(), w[3].toDouble())
                    "found" -> t.found(w[1].toDouble())
                    "done" -> t.done(w[1].toDouble())
                    "stopped" -> t.stopped(w[1].toDouble())
                    "thanked" -> t.thanked(w[1].toDouble())
                    else -> t.at(signals(w), w[4].toDouble(), w[5].toDouble())
                }
                "${if (face is Expression) face else "-"} ${t.sleeping}"
            }))
    }

    private fun playRun(name: String, todo: List<List<String>>): ParityCase {
        val p = AvatarPlay()
        return case(name, "play", "steps" to steps(todo), expect = words(todo.map { w ->
                one(when (w[0]) {
                    "tap" -> p.tap(w[1].toDouble(), w[2] == "true")
                    "double" -> p.doubleTap(w[1].toDouble())
                    "hold" -> p.hold(w[1] == "true")
                    "dwell" -> p.dwell(w[1].toDouble())
                    else -> p.stroke(w[1].toFloat(), w[2].toDouble(), w[3] == "true")
                })
            }))
    }
}

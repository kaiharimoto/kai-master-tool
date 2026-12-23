package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.dice.DiceRuns
import com.kaiharimoto.mastertool.core.duel.dice.DiceSim
import com.kaiharimoto.mastertool.core.duel.dice.DiceStage
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.dice.DieFaces
import com.kaiharimoto.mastertool.core.duel.dice.DieStart
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.dice.TossRuns
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.layout.ClearOf
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Slot
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * The dice and the coin (R7.3d): how a throw plays out, what is written on a die's faces, where they stand on the drawn
 * table and what a hand's throw is. Every number is a double as its bits, so the frames are the same frames to the last
 * place; a float (the table's own numbers) is written as Kotlin writes it. An answer is words with spaces between.
 */
internal object ParityDuelDice {
    fun lanes(): List<ParityLane> = listOf(dice(), faces(), stage(), toss(), clear())

    // ---- the words both sides read ----------------------------------------------------------------------------------

    private fun hex(v: Double): String = java.lang.Long.toHexString(v.toBits())
    private fun hexes(vararg v: Double): String = v.joinToString(" ") { hex(it) }
    private fun p(v: V3): String = hexes(v.x, v.y, v.z)
    private fun q(v: Quat): String = hexes(v.w, v.x, v.y, v.z)
    private fun start(d: DieStart): String = "${p(d.p)} ${q(d.q)} ${p(d.v)} ${p(d.w)}"
    private fun pose(d: DiceSim.Pose): String = "${p(d.p)} ${q(d.q)}"
    private fun poses(d: List<DiceSim.Pose>): String = d.joinToString(" ") { pose(it) }
    private fun list(l: List<String>) = JsonArray(l.map { JsonPrimitive(it) })
    private fun one(name: String, op: String, asked: List<String>, answer: (Int) -> String): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); put("asked", list(asked)) }, list(asked.indices.map(answer)))

    // ---- made of ----------------------------------------------------------------------------------------------------

    private fun SplitMix.part(most: Int): Double = between(-most * 1000, most * 1000) / 1000.0
    private fun SplitMix.turn(): Quat = Quat(part(1), part(1), part(1), part(1)).normalized()
    private fun SplitMix.speed(most: Int): V3 = V3(part(most), part(most), 0.0)
    private fun SplitMix.at(): V3 = V3(between(-2000, 22000) / 1000.0, between(-14000, 9000) / 1000.0)
    private fun SplitMix.reach(): Double = listOf(DiceSim.INNER, DiceSim.ACROSS, 0.0, 7.25, 40.0)[below(5)]

    private val square = Quat()
    private val leaning = Quat(0.9, 0.1, -0.3, 0.2).normalized()
    private val onEdge = Quat(0.9238795325112867, 0.3826834323650898, 0.0, 0.0)
    private val onCorner = Quat(0.8804762392171493, 0.2797909702096107, 0.3647051996310009, 0.11591690255262387)
    private val over = Quat(0.0, 1.0, 0.0, 0.0)

    // ---- duel-dice --------------------------------------------------------------------------------------------------

    /** A run in words: how many frames, whether it settled, what came up, how long; some of its frames, and moments between them. */
    private fun run(r: DiceSim.Run): String {
        val some = r.frames.indices.filter { it % 31 == 7 || it == 1 || it >= r.frames.size - 3 }
        val between = listOf(-1.0, 0.0, 0.004, 0.1, 0.35, 0.77, r.duration - 0.05, r.duration, 9.0)
        return "${r.frames.size} ${r.settled} ${r.up.joinToString(",")} ${hex(r.duration)};" +
            some.joinToString(";") { "$it ${hex(r.frames[it].t)} ${poses(r.frames[it].dice)}" } + ";" + poses(r.rest) + ";" +
            between.joinToString(";") { poses(r.at(it)) }
    }

    private fun throwWords(t: DiceThrow): String = if (t.dice.isEmpty()) "-" else t.dice.joinToString(" ") { start(it) }
    private fun shapeWords(s: DiceSim.Shape, d: DieStart, reach: Double): String = "$s ${hex(reach)} ${start(d)}"

    private fun throws(name: String, all: List<DiceThrow>): ParityCase =
        one(name, "throws", all.map(::throwWords)) { run(DiceSim.run(all[it])) }

    private class Alone(val shape: DiceSim.Shape, val start: DieStart, val reach: Double)

    private fun alone(name: String, all: List<Alone>): ParityCase =
        one(name, "alone", all.map { shapeWords(it.shape, it.start, it.reach) }) { i -> run(DiceSim.run(all[i].shape, all[i].start, all[i].reach)) }

    /** Two poses laid flat as dice and as coins, what they stand on, and how they overlap. */
    private fun flat(name: String, all: List<Pair<DiceSim.Pose, DiceSim.Pose>>): ParityCase =
        one(name, "flat", all.map { poses(it.toList()) }) { i ->
            val (a, b) = all[i]
            val laid = DiceSim.Shape.entries.joinToString(";") { s -> "${pose(DiceSim.flatten(s, a))} ${DiceSim.upOf(s, a.q)}" }
            val (da, db) = DiceSim.flatten(DiceSim.Shape.DIE, a) to DiceSim.flatten(DiceSim.Shape.DIE, b)
            val (c, u, v) = DiceSim.footprint(da)
            val o = DiceSim.overlap(da, db)
            "$laid;${p(c)} ${p(u)} ${p(v)};${if (o == null) "-" else "${hex(o.first)} ${p(o.second)}"}"
        }

    /** The turn from one direction to another, a turn on a turn, a step of spin. */
    private fun turns(name: String, all: List<Triple<V3, V3, Quat>>): ParityCase =
        one(name, "turns", all.map { (a, b, t) -> "${p(a)} ${p(b)} ${q(t)}" }) { i ->
            val (a, b, t) = all[i]
            val c = Quat.between(a.normalized(), b.normalized())
            "${q(c)} ${q(c * t)} ${p(t.rotate(a))} ${q(t.integrate(b, DiceSim.DT))} ${hex(a.length)} ${hex(a dot b)} ${p(a cross b)} ${p(a.normalized())}"
        }

    private fun thrown(r: SplitMix) = DiceThrow.fromDrag(r.at(), listOf(r.turn(), r.turn()), r.speed(30), r.part(9))

    private fun lone(r: SplitMix): Alone {
        val reach = r.reach()
        return if (r.below(2) == 0) Alone(DiceSim.Shape.DIE, Toss.die(r.at(), r.turn(), r.speed(30), r.part(9), reach).start, reach)
        else Alone(DiceSim.Shape.COIN, Toss.coin(r.at(), r.turn(), r.speed(30), r.part(9), reach).start, reach)
    }

    private fun lying(r: SplitMix) = DiceSim.Pose(V3(r.between(0, 3000) / 1000.0, r.between(0, 3000) / 1000.0, r.between(0, 2000) / 1000.0), r.turn())

    private fun dice(): ParityLane {
        val held = listOf(square, leaning)
        fun drag(x: Double, y: Double, vx: Double, vy: Double, wobble: Double = 0.0, turned: List<Quat> = held) =
            DiceThrow.fromDrag(V3(x, y), turned, V3(vx, vy), wobble)
        val still = DieStart(V3(5.0, 4.0, 0.5), square, V3(), V3())
        val hard = listOf(
            drag(10.0, 6.8, 0.0, -14.0), drag(10.0, 6.8, 3.0, -41.9, 2.5), drag(1.0, 1.0, -40.0, -40.0, -6.0), drag(19.5, 7.5, 40.0, 38.0, 8.0, listOf(onEdge, onCorner)),
            drag(10.0, 4.0, 0.0, 0.0, 0.0, listOf(square, square)), drag(3.0, 7.0, 22.0, -9.0, 1.0, listOf(over, leaning)),
        )
        val awkward = listOf(
            // One on the other, one inside the other, in a corner together, and balanced on an edge.
            DiceThrow(listOf(still, still.copy(p = V3(5.0, 4.0, 1.5)))), DiceThrow(listOf(still, still.copy(p = V3(5.3, 4.2, 0.6), q = leaning))),
            DiceThrow(listOf(still.copy(p = V3(0.5, -4.0, 0.5), v = V3(-9.0, -9.0)), still.copy(p = V3(0.6, -3.4, 0.5), q = leaning, v = V3(-20.0, -20.0)))),
            DiceThrow(listOf(still.copy(p = V3(19.6, 7.6, 2.0), v = V3(30.0, 12.0), w = V3(1.0, 2.0, 30.0)), still.copy(p = V3(19.4, 7.4, 3.2), v = V3(30.0, 30.0)))),
            DiceThrow(listOf(DieStart(V3(5.0, 4.0, 0.70710678118), onEdge), DieStart(V3(9.0, 4.0, 0.9), onCorner))),
            // Not usable: too few, none, no number, no end.
            DiceThrow(listOf(still)), DiceThrow(), DiceThrow(listOf(still, still.copy(p = V3(Double.NaN)))), DiceThrow(listOf(still.copy(w = V3(0.0, Double.POSITIVE_INFINITY)), still)),
            DiceThrow(listOf(still, still.copy(q = Quat(0.0, 0.0, 0.0, 0.0)))),
        )
        val lone = listOf(
            Alone(DiceSim.Shape.DIE, Toss.die(V3(9.0, 6.0), leaning, V3(4.0, -30.0), 3.0).start, DiceSim.ACROSS),
            Alone(DiceSim.Shape.DIE, Toss.die(V3(9.0, 6.0), leaning, V3(4.0, -30.0), 3.0).start, DiceSim.INNER),
            Alone(DiceSim.Shape.COIN, Toss.coin(V3(9.0, 6.0), square, V3(-3.0, -20.0), 2.0).start, DiceSim.ACROSS),
            Alone(DiceSim.Shape.COIN, Toss.coin(V3(19.9, 7.9), over, V3(40.0, 40.0), -7.0).start, DiceSim.INNER),
            Alone(DiceSim.Shape.COIN, DieStart(V3(4.0, 4.0, 0.75), Quat(0.7071067811865476, 0.7071067811865476, 0.0, 0.0), V3(2.0, 0.0), V3(0.0, 3.0)), DiceSim.INNER),
            Alone(DiceSim.Shape.COIN, still, 1.0), Alone(DiceSim.Shape.DIE, still, Double.NaN), Alone(DiceSim.Shape.DIE, still.copy(p = V3(5.0, -30.0, 0.5)), 99.0),
            Alone(DiceSim.Shape.COIN, still.copy(v = V3(Double.NEGATIVE_INFINITY)), DiceSim.ACROSS), Alone(DiceSim.Shape.DIE, still.copy(q = Quat(Double.NaN)), DiceSim.ACROSS),
            Alone(DiceSim.Shape.DIE, still.copy(v = V3(1e200, 0.0, 0.0)), DiceSim.INNER),
        )
        fun at(x: Double, y: Double, turned: Quat = square) = DiceSim.Pose(V3(x, y, 0.7), turned)
        val laid = listOf(
            at(1.0, 1.0) to at(1.4, 1.1), at(1.0, 1.0) to at(2.0, 1.0), at(1.0, 1.0) to at(1.99, 1.0), at(2.0, 1.0, leaning) to at(1.2, 1.3), at(1.0, 1.0, onEdge) to at(1.0, 1.0, onCorner),
            at(1.0, 1.0, over) to at(1.0, 1.8, leaning), at(3.0, 3.0) to at(3.0, 3.0), at(1.0, 1.0) to at(5.0, 5.0),
        )
        val ways = listOf(
            Triple(V3.UP, V3.UP, leaning), Triple(V3.UP, V3(0.0, 0.0, -1.0), leaning), Triple(V3(1.0, 0.0, 0.0), V3(-1.0, 0.0, 0.0), over), Triple(V3(0.0, 2.0, 0.0), V3(0.0, -3.0, 0.0), onEdge),
            Triple(V3(), V3(1.0, 2.0, 3.0), square), Triple(V3(0.3, -0.4, 5.0), V3(9.0, 0.0, -2.0), onCorner),
        )
        return ParityLane(
            "duel-dice",
            "DiceSim.run (a throw; one shape on its own), Run.at, rest and duration, upOf, flatten, footprint, overlap; V3 and Quat",
            listOf(
                throws("throws let go by a hand", hard), throws("dice that begin where they should not", awkward), alone("one die or one coin", lone),
                flat("dice laid flat", laid), turns("turns", ways),
            ) + ParityStir.made("duel-dice", 4) { i, r ->
                listOf(
                    throws("random throws $i", List(2) { thrown(r) }), alone("random dice and coins $i", List(3) { lone(r) }), flat("random dice laid flat $i", List(12) { lying(r) to lying(r) }),
                    turns("random turns $i", List(12) { Triple(V3(r.part(3), r.part(3), r.part(3)), V3(r.part(9), r.part(9), r.part(9)), r.turn()) }),
                )
            },
        )
    }

    // ---- duel-die-faces ---------------------------------------------------------------------------------------------

    private fun label(l: List<Int>) = l.joinToString("")

    private fun ups(name: String, all: List<Quat>): ParityCase = one(name, "up", all.map(::q)) { "${DieFaces.upFace(all[it])} ${hex(DieFaces.tilt(all[it]))}" }

    private fun faces(): ParityLane {
        val seen = listOf(emptySet(), setOf(DieFaces.PZ), setOf(DieFaces.PZ, DieFaces.NY, DieFaces.PX), setOf(DieFaces.NX, DieFaces.PY, DieFaces.NZ))
        val shown = listOf(DieFaces.STANDARD, listOf(1, 6, 2, 5, 3, 4), listOf(4, 3, 6, 1, 2, 5))
        val asked = (0..5).flatMap { up -> (0..7).flatMap { value -> seen.indices.flatMap { s -> shown.indices.flatMap { l -> listOf(-5, 0, 3, 6).map { listOf(up, value, s, l, it) } } } } }
        return ParityLane(
            "duel-die-faces",
            "DieFaces: NORMALS, opposite, STANDARD, PROPER, upFace, tilt, proper, relabel, axes, corners, pips, pipAt and its constants",
            listOf(
                ParityCase("a die's faces", buildJsonObject { put("op", "faces") }, buildJsonObject {
                    put("standard", label(DieFaces.STANDARD))
                    put("proper", DieFaces.PROPER.joinToString(" ") { label(it) })
                    put("constants", with(DieFaces) { "$PX $NX $PY $NY $PZ $NZ ${hexes(PIP_OFFSET, PIP_RADIUS)}" })
                    put("faces", list((0..5).map { f -> (listOf(DieFaces.NORMALS[f]) + DieFaces.axes(f).toList() + DieFaces.corners(f)).joinToString(" ", "${DieFaces.opposite(f)} ") { p(it) } }))
                    put("pips", list((0..7).map { n -> DieFaces.pips(n).joinToString(" ") { (u, v) -> "${hexes(u, v)} ${p(DieFaces.pipAt((n + 3) % 6, u, v))}" } }))
                }),
                ParityCase("which labels are a die's", buildJsonObject { put("op", "proper"); put("labels", list(listOf("253416", "253461", "123456", "164352", "621534", "111111"))) },
                    list(listOf("253416", "253461", "123456", "164352", "621534", "111111").map { l -> "${DieFaces.proper(l.map { it - '0' })}" })),
                ParityCase(
                    "a number written on the face left on top",
                    buildJsonObject { put("op", "relabel"); put("seen", list(seen.map { it.joinToString("") })); put("shown", list(shown.map(::label))); put("asked", list(asked.map { it.joinToString(" ") })) },
                    JsonPrimitive(asked.joinToString(" ") { (up, value, s, l, variety) -> runCatching { label(DieFaces.relabel(up, value, shown[l], seen[s], variety)) }.getOrDefault("throws") }),
                ),
                ups("which face is up", listOf(square, over, leaning, onEdge, onCorner, Quat(0.7071067811865476, 0.0, 0.7071067811865476, 0.0), Quat(0.5, 0.5, 0.5, 0.5), Quat(0.5, -0.5, 0.5, 0.5))),
            ) + ParityStir.made("duel-die-faces", 4) { i, r -> listOf(ups("random turns $i", List(20) { r.turn() })) },
        )
    }

    // ---- duel-dice-stage --------------------------------------------------------------------------------------------

    private class Window(val w: Float, val h: Float, val two: Boolean = true, val form: FormFactor = FormFactor.DESK, val bottom: Int = 0, val rails: Boolean = true) {
        val words get() = "$w $h $two $form $bottom $rails"
    }

    private fun rect(s: Slot) = "${s.left} ${s.top} ${s.width} ${s.height}"
    private fun seen(s: DiceStage.Seen) = "${s.x} ${s.y} ${s.k}"

    /** One seat's side of a laid table: its arena and its home, what a press there is on, and points taken there and back. */
    private fun side(stage: DiceStage, w: Window, seat: Int): String {
        val a = stage.arena(seat)
        val h = stage.home(seat)
        val points = listOf(V3(0.0, 0.0), V3(20.0, 8.0, 0.5), V3(7.5, 3.25, DiceThrow.HELD), V3(10.0, -4.5, 0.06), V3(3.0, -12.3, 4.0), V3(16.0, -0.001))
        val presses = if (h == null) emptyList() else listOf(0f, 0.7f, 0.75f, 0.76f, 0.79f, 0.9f, 0.94f, 0.96f, 1.2f).flatMap { k ->
            listOf(h.die.first + h.size * k to h.die.second, h.die.first - h.size * 0.5f to h.die.second - h.size * k, h.coin.first + h.size * k to h.coin.second, h.coin.first - h.size * k * 0.7f to h.coin.second + h.size * k * 0.7f)
        }
        return listOf(
            if (a == null) "-" else "${a.left} ${a.top} ${a.scale} ${a.turned} ${a.rest.joinToString(" ") { p(it) }}",
            if (h == null) "-" else "${h.die.first} ${h.die.second} ${h.coin.first} ${h.coin.second} ${h.size} ${h.coinRadius} ${rect(h.target(false))} ${rect(h.target(true))}",
            presses.joinToString("") { (x, y) -> "${(if (h!!.onDie(x, y)) 1 else 0) + (if (h.onCoin(x, y)) 2 else 0) + (if (h.over(false, x, y)) 4 else 0) + (if (h.over(true, x, y)) 8 else 0)}".padStart(2, '0') },
            points.joinToString(" ") { v ->
                listOf(DiceSim.INNER, DiceSim.ACROSS, 0.25).joinToString(" ") { reach -> "${hex(stage.shown(seat, v, reach).y)} ${hex(stage.unshown(seat, v, reach).y)}" } + " " +
                    stage.toTable(seat, v).let { t -> "${p(t)} ${seen(stage.project(t))} ${stage.faces(t, V3(0.0, 1.0, 0.0))} ${stage.faces(t, V3(0.0, -1.0, 0.2))} ${stage.faces(t, V3(1.0, 0.0, 0.0))}" }
            },
            p(stage.dirToTable(seat, V3(0.25, -0.5, 0.75))),
            listOf(0f to 0f, w.w * 0.4f to w.h * 0.7f, w.w to w.h).joinToString(" ") { (x, y) -> "${p(stage.under(seat, x, y, DiceThrow.HELD))} ${p(stage.velocity(seat, x - 300f, 120f - y, DiceThrow.HELD))}" },
        ).joinToString(";")
    }

    private fun staged(w: Window): String {
        val stage = DiceStage(DuelLayouter.solve(w.w, w.h, w.two, w.form, w.bottom, w.rails))
        return p(stage.eye) + ";" + (0..2).joinToString(";") { side(stage, w, it) } + ";" + seen(stage.project(V3(100.0, 50.0, w.h * 1.6)))
    }

    private fun windows(name: String, all: List<Window>): ParityCase = one(name, "stage", all.map { it.words }) { staged(all[it]) }

    private fun stage(): ParityLane = ParityLane(
        "duel-dice-stage",
        "DiceStage: arena, home, Home onDie, onCoin, target, over and coinRadius, shown, unshown, toTable, dirToTable, under, velocity, project, faces, eye",
        listOf(
            windows("a desktop's windows", listOf(Window(1920f, 1080f), Window(1920f, 1080f, two = false), Window(1600f, 940f, bottom = 1), Window(1280f, 720f), Window(1024f, 640f), Window(2560f, 1440f, bottom = 1), Window(3840f, 1000f), Window(1500f, 420f), Window(900f, 1400f), Window(1366f, 768f, rails = false))),
            windows("a tablet's windows", listOf(Window(1280f, 800f, form = FormFactor.TABLET), Window(800f, 1280f, form = FormFactor.TABLET, bottom = 1))),
            windows("a phone's windows", listOf(
                Window(411f, 830f, form = FormFactor.PHONE), Window(411f, 830f, two = false, form = FormFactor.PHONE),
                Window(360f, 640f, form = FormFactor.PHONE, bottom = 1), Window(850f, 380f, form = FormFactor.PHONE), Window(850f, 380f, two = false, form = FormFactor.PHONE, bottom = 1),
            )),
        ) + ParityStir.made("duel-dice-stage", 4) { i, r ->
            listOf(windows("random windows $i", List(6) { Window(r.between(300, 2600) + r.below(8) / 8f, r.between(300, 1500) + r.below(8) / 8f, r.below(3) > 0, FormFactor.entries[r.below(3)], r.below(2), r.below(5) > 0) }))
        },
    )

    // ---- duel-toss --------------------------------------------------------------------------------------------------

    private class Let(val at: V3, val held: List<Quat>, val v: V3, val wobble: Double, val reach: Double) {
        val words get() = "${p(at)} ${held.joinToString(" ") { q(it) }} ${p(v)} ${hexes(wobble, reach)}"
    }

    private fun tossed(t: Toss) = "${start(t.start)} ${t.reach?.let(::hex)} ${hex(t.far)} ${t.fromCorner} ${t.valid}"

    private fun lets(name: String, all: List<Let>): ParityCase = one(name, "let", all.map { it.words }) { i ->
        with(all[i]) { "${throwWords(DiceThrow.fromDrag(at, held, v, wobble))};${tossed(Toss.die(at, held[0], v, wobble, reach))};${tossed(Toss.coin(at, held[1], v, wobble, reach))}" }
    }

    private fun let(r: SplitMix) = Let(r.at(), listOf(r.turn(), r.turn()), r.speed(60), r.part(12), r.reach())

    /** Throws asked again and again, by their number: how many had been played out by then, and which earlier ask gave the same run. */
    private fun kept(name: String, asked: List<Int>): ParityCase {
        val throws = List(9) { i -> DiceThrow.fromDrag(V3(10.0, 6.0), listOf(square, leaning), V3(i - 4.0, -9.0), i / 2.0) }
        val tosses = List(9) { i -> Toss.die(V3(10.0, 6.0), leaning, V3(i - 4.0, -9.0), i / 2.0) }
        DiceRuns.clear()
        val before = DiceRuns.simulated
        val first = asked.map { DiceRuns.of(throws[it]) to DiceRuns.simulated - before }
        // Nothing clears [TossRuns], and it keeps what the case before this one asked: six throws nothing asks for push that out.
        repeat(6) { i -> TossRuns.of(DiceSim.Shape.DIE, Toss.die(V3(10.0, 6.0), square, V3(i - 4.0, -30.0), 0.0)) }
        val second = asked.map { TossRuns.of(DiceSim.Shape.entries[it % 2], tosses[it]) }
        return ParityCase(
            name,
            buildJsonObject { put("op", "kept"); put("throws", list(throws.map(::throwWords))); put("tosses", list(tosses.map { start(it.start) })); put("asked", asked.joinToString(" ")) },
            buildJsonObject {
                put("dice", first.joinToString(" ") { (run, made) -> "${first.indexOfFirst { it.first === run }}/$made/${run.frames.size}" })
                put("tosses", second.joinToString(" ") { run -> "${second.indexOfFirst { it === run }}/${run.frames.size}" })
            },
        )
    }

    private fun toss(): ParityLane {
        val both = listOf(square, leaning)
        val reaches = listOf<Double?>(null, 0.0, 4.5, 7.123456, 12.3, 99.0, Double.NaN, Double.POSITIVE_INFINITY)
        return ParityLane(
            "duel-toss",
            "DiceThrow.fromDrag; Toss.die, coin, rounded, far, valid, fromCorner; DiceSim.reachFor; DiceRuns and TossRuns, which throws they keep",
            listOf(
                lets("let go by a hand", listOf(
                    Let(V3(10.0, 6.0), both, V3(3.0, -20.0), 2.0, DiceSim.ACROSS), Let(V3(10.0, 6.0), both, V3(0.0, 0.0), 0.0, DiceSim.INNER), Let(V3(0.0, 0.0), both, V3(-60.0, 3.0), -5.0, DiceSim.ACROSS),
                    Let(V3(25.0, 12.0), both, V3(300.0, 400.0), 8.0, DiceSim.ACROSS), Let(V3(0.2, -13.0), both, V3(0.0, 30.0), 1.0, DiceSim.ACROSS), Let(V3(0.2, -13.0), both, V3(0.0, 30.0), 1.0, DiceSim.INNER),
                    Let(V3(19.5, 4.0), listOf(onEdge, over), V3(0.0, -9.0), 0.5, 7.0), Let(V3(4.0, 7.9), listOf(onCorner, onEdge), V3(1e-7, 0.0), 3.0, Double.NaN), Let(V3(4.0, 7.9), both, V3(12.0, 0.0), 3.0, 50.0),
                )),
                one("where the far wall stands", "reach", reaches.map { it?.let(::hex) ?: "-" }) { i -> tossed(Toss(DieStart(Toss.CORNER, leaning, V3(1.23456, 2.0), V3()), reaches[i])) + " " + tossed(Toss(DieStart(V3(1.2, 6.8)), reaches[i]).rounded()) },
                ParityCase("a table's far wall", buildJsonObject { put("op", "walls") }, JsonPrimitive(
                    with(DiceSim) { hexes(reachFor(true), reachFor(false), ARENA_W, ARENA_D, INNER, ACROSS, DT, FRAME_DT, MAX_TIME, COIN_R, COIN_H, DiceThrow.HELD, DiceThrow.SPREAD) + " $FRAME_EVERY" } + " ${p(Toss.CORNER)} ${p(V3.UP)} ${q(Quat.IDENTITY)} ${DiceRuns.KEEP}",
                )),
                kept("throws asked again", listOf(0, 1, 0, 1, 2, 3, 0, 4, 0, 1, 5, 6, 7, 8, 2, 2, 3, 0, 1)),
            ) + ParityStir.made("duel-toss", 4) { i, r -> listOf(lets("random throws $i", List(10) { let(r) }), kept("random asks $i", List(24) { r.below(9) })) },
        )
    }

    // ---- clear-of ---------------------------------------------------------------------------------------------------

    private class Wanted(val want: Slot, val avoid: List<Slot>, val within: Slot, val gap: Float = 8f, val step: Float = 8f) {
        val words get() = (listOf(want, within) + avoid).joinToString(" ") { rect(it) } + " $gap $step"
    }

    private fun placed(name: String, all: List<Wanted>): ParityCase = one(name, "clear", all.map { it.words }) { i ->
        with(all[i]) { rect(ClearOf.place(want, avoid, within, gap, step)) + " " + avoid.joinToString("") { if (ClearOf.overlaps(want, it)) "1" else "0" } }
    }

    private fun clear(): ParityLane {
        val table = Slot(4f, 4f, 900f, 600f)
        val panel = Slot(300f, 240f, 300f, 120f)
        fun box(l: Int, t: Int, w: Int = 40, h: Int = 40) = Slot(l.toFloat(), t.toFloat(), w.toFloat(), h.toFloat())
        return ParityLane(
            "clear-of",
            "ClearOf.place and overlaps",
            listOf(
                placed("a panel among dice", listOf(
                    Wanted(panel, emptyList(), table), Wanted(panel, listOf(box(100, 100)), table), Wanted(panel, listOf(box(320, 340)), table), Wanted(panel, listOf(box(320, 210)), table),
                    Wanted(panel, listOf(box(320, 340), box(320, 210)), table), Wanted(panel, listOf(box(592, 240)), table), Wanted(panel, listOf(box(600, 240)), table), Wanted(panel, listOf(box(608, 240)), table),
                )),
                placed("a panel and what fills a side of the table", listOf(
                    Wanted(panel, listOf(box(260, 0, 40, 600)), table), Wanted(panel, listOf(box(440, 0, 20, 700)), table), Wanted(panel, listOf(box(0, 0, 900, 600)), table), Wanted(panel, listOf(box(0, 290, 900, 20)), table),
                    Wanted(panel, listOf(box(440, 290, 20, 20)), Slot(290f, 236f, 320f, 130f)), Wanted(Slot(-50f, 240f, 300f, 120f), listOf(box(0, 250)), table),
                )),
                placed("another gap and step, and no table", listOf(
                    Wanted(panel, listOf(box(320, 340)), table, gap = 0f), Wanted(panel, listOf(box(320, 340)), table, gap = 20.5f, step = 3f), Wanted(panel, listOf(box(320, 340)), Slot(4f, 4f, 0f, 0f)),
                )),
            ) + ParityStir.made("clear-of", 4) { i, r ->
                fun any(most: Int) = r.between(0, most * 8) / 8f
                listOf(placed("random windows $i", List(12) {
                    Wanted(Slot(any(700), any(500), 40f + any(300), 40f + any(150)), List(1 + r.below(5)) { Slot(any(880), any(580), 1f + any(90), 1f + any(90)) }, table, any(16), 2f + any(14))
                }))
            },
        )
    }
}

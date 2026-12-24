package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.chessy.AmieParticle
import com.kaiharimoto.mastertool.core.ai.chessy.AmieParticles
import com.kaiharimoto.mastertool.core.ai.chessy.AmieReaction
import com.kaiharimoto.mastertool.core.ai.chessy.AmieZone
import com.kaiharimoto.mastertool.core.ai.chessy.AmieZones
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyAmie
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyFit
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.Chest
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftBody
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftCatalog
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftCollection
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftItem
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftKind
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftMeshes
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftModel
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftPlay
import com.kaiharimoto.mastertool.core.ai.chessy.toys.Catnip
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ChessyPlay
import com.kaiharimoto.mastertool.core.ai.chessy.toys.Flakes
import com.kaiharimoto.mastertool.core.ai.chessy.toys.PetRoom
import com.kaiharimoto.mastertool.core.ai.chessy.toys.PetToys
import com.kaiharimoto.mastertool.core.ai.chessy.toys.PlayState
import com.kaiharimoto.mastertool.core.ai.chessy.toys.TOY_LIGHT
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ToyEvent
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ToyHit
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ToyKind
import com.kaiharimoto.mastertool.core.ai.chessy.toys.WindupMouse
import com.kaiharimoto.mastertool.core.ai.chessy.toys.Yarn
import com.kaiharimoto.mastertool.core.ai.chessy.toys.toyShade
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.parity.ParityChessy.around
import com.kaiharimoto.mastertool.core.parity.ParityChessy.held
import com.kaiharimoto.mastertool.core.parity.ParityChessy.number
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.parity.ParityFace.bits
import com.kaiharimoto.mastertool.core.parity.ParityFace.many
import com.kaiharimoto.mastertool.core.parity.ParityFace.byTens
import com.kaiharimoto.mastertool.core.parity.ParityFace.said
import com.kaiharimoto.mastertool.core.parity.ParityFace.script
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R7.8a, petting Chessy: what she says to a hand, her toys as bodies, her play among them, and her gifts.
 *
 * What a float and a digest stand for is `ParityFace`'s. A turn (a `Quat`), a spin and a solid's corner are doubles worked
 * out through `sin`, `cos` and `exp`: each is written `near`, and the runner says how near. What is decided along a run
 * (bitten, caught, landed, in the chest) is exact. No case stands where the last place of a double decides: a bite, a
 * landing and a catch compare floats, and the solids' faces are turned by numbers a hundredth and more from nothing.
 */
internal object ParityPetting {
    /** The lanes with a random group, for `ParityStir`. */
    fun stirred(): List<ParityLane> = listOf(
        ParityLane("chessy-gifts", "com.kaiharimoto.mastertool.core.ai.chessy.gifts: GiftCatalog, GiftCollection, GiftMeshes", gifts()),
    )

    fun lanes(): List<ParityLane> = listOf(
        ParityLane("chessy-amie", "com.kaiharimoto.mastertool.core.ai.chessy: ChessyFit, AmieZones, ChessyAmie, AmieParticles", amie()),
        ParityLane("chessy-toys", "com.kaiharimoto.mastertool.core.ai.chessy.toys: ToyKind, PetRoom, toyShade, Flakes, Yarn, WindupMouse, Catnip", toys()),
        ParityLane("chessy-room", "com.kaiharimoto.mastertool.core.ai.chessy: toys.PetToys, toys.ChessyPlay, gifts.GiftPlay, gifts.GiftBody, gifts.Chest", rooms()),
    ) + stirred()

    internal fun near(x: Double): JsonObject = JsonObject(mapOf("near" to JsonPrimitive(java.lang.Long.toHexString(x.toBits()).padStart(16, '0'))))
    private fun near(xs: List<Double>) = JsonArray(xs.map(::near))
    private fun turn(q: Quat, w: V3) = near(listOf(q.w, q.x, q.y, q.z, w.x, w.y, w.z))

    // ---- chessy-amie --------------------------------------------------------------------------------------------------

    private fun one(r: AmieReaction?) = r?.run { "$mood|${held(line)}|$seconds|$hearts|$sparkles|$ear|$ring" }

    private val gift = listOf("heart", "photo", "cupcake", "note:petting", "note:forever", "note:nothing", "card:900000001", "card:900000002")
    private fun giftOf(id: String): GiftItem = GiftCatalog(listOf(GiftCatalog.cardItem(900000001, "Pale {words} Conjurer", "Effect Monster", "Spellcaster"), GiftCatalog.cardItem(900000002, "Chessy's Pale Twin", "Normal Monster", null, 1))).byId(id)
        ?: GiftItem(id, GiftKind.NOTE, "A blank note", "", "", words = "Plain words")

    private fun amie(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = said(
            "amie" to ChessyAmie.run { many(POKES, POKE_WINDOW, HOLD, STROKE_GAP, TURNS, TRAVEL, ANSWER_EVERY, FOND, LONELY, SLEEPY, NIP_HIGH, NIP_BEAT, NIP_NAP, NIP_AGAIN, GIFT_AGAIN, GIFT_AFTER, PLAY_WARM, PLAY_EVERY, ADMIRE_WARM, ADMIRE_AGAIN) },
            "fit" to ChessyFit.run { many(many(HEAD), SHEET_W, SHEET_H, HEAD_BELOW_DP) }, "particles" to many(AmieParticle.LIFE, AmieParticles.MAX),
            "lines" to words(ChessyAmie.LINES.map { (k, v) -> "$k ${v.size} " + held(v.joinToString("\n")) }),
        )))
        val r = SplitMix(79_200)
        val fits = List(40) { listOf(number(r, 20f, 900f), number(r, 20f, 900f), if (it % 2 == 0) 1 else 0, number(r, 0f, 900f), number(r, 0f, 900f)) }
        add(case("how she is fitted", "fit", "asked" to steps(fits), expect = words(fits.map { (w, h, head, x, y) -> ChessyFit.run { "${many(of(w as Float, h as Float, head == 1))} ${toSheet(w, h, head == 1, x as Float, y as Float).run { many(first, second) }}" } })))
        // every edge of every zone, and a grid
        val xs = around(40f, 60f, 250f, 290f, 489f, 500f, 520f, 560f, 740f, 760f, 770f, 980f, 1010f, 1250f, 1280f)
        val ys = around(80f, 300f, 640f, 820f, 830f, 1010f, 1240f, 1336f, 1615f)
        val edges = xs.flatMap { x -> listOf(200f, 400f, 700f, 825f, 900f, 1100f, 1300f, 1500f).map { listOf(x, it) } } + ys.flatMap { y -> listOf(50f, 100f, 300f, 505f, 630f, 750f, 900f, 1100f, 1270f).map { listOf(it, y) } }
        val slope = (0..50).flatMap { i -> val x = 60f + i * 10; listOf(760f - (x - 60f) * .55f).flatMap { y -> listOf(listOf(x, y - .5f), listOf(x, y), listOf(x, y + .5f), listOf(1310f - x, y - .5f), listOf(1310f - x, y), listOf(1310f - x, y + .5f)) } }
        for ((i, points) in (edges + slope + List(300) { listOf(number(r, 0f, 1320f), number(r, 0f, 1740f)) }).chunked(350).withIndex()) {
            add(case("where a hand lands ${i + 1}", "zones", "at" to steps(points), expect = JsonPrimitive(points.joinToString(" ") { (x, y) -> "${AmieZones.at(x, y).ordinal}" })))
        }
        for (run in 1..40) add(amieRun(run))
        // catnip again the moment it may be; a gift not due from a sulk, however fond, until she is made up with
        add(amieRun("catnip the moment it may be", 5, listOf(listOf("nip", "0.0"), listOf("nip", "39.5"), listOf("nip", "40.0"), listOf("nip", "80.5"))))
        // every touch is one: she is not lonely six seconds after any of them, twenty seconds in; and what makes up with her does
        val doing = listOf(listOf("greet"), listOf("hold", "HEAD"), listOf("make"), listOf("gave", gift[2]), listOf("admired", gift[1], "true"), listOf("admired", gift[1], "false"), listOf("snuggled"), listOf("stored"), listOf("nip"), listOf("toy", "YARN", "BIT"), listOf("toy", "MOUSE", "CAUGHT"), listOf("toy", "YARN", "NEAR"), listOf("stroke", "CHIN", "3.0", "1.0"), listOf("tap", "BELL"))
        for ((i, what) in doing.withIndex()) {
            add(amieRun("touched, then left, ${i + 1}", 20 + i, listOf(listOf("greet", "0.0"), what + "20.0", listOf("idle", "26.0"), listOf("idle", "31.0"))))
            add(amieRun("made up with, ${i + 1}", 40 + i, List(5) { listOf("tap", "HEAD", "${20.0 + it * .25}") } + listOf(what + "30.0", listOf("tap", "HEAD", "50.0"), listOf("stroke", "HEAD", "50.0", "0.0", "60.0"), listOf("stroke", "HEAD", "-50.0", "0.0", "60.1"), listOf("stroke", "HEAD", "50.0", "0.0", "60.2"))))
        }
        add(amieRun("played with, then left", 60, listOf(listOf("greet", "0.0"), listOf("played", "20.0", "0.1"), listOf("idle", "26.0"), listOf("played", "26.0", "0.1"), listOf("played", "26.8", "0.1"), listOf("played", "27.5", "0.1"))))
        fun strokes(vararg w: String) = w.map { it.split(" ").let { (x, y, t) -> listOf("stroke", "HEAD", x, y, t) } }
        // just far enough and just soon enough, across as much as down, a hand that stops, and the way it went counted from nothing after an answer
        add(amieRun("strokes to the edge", 61, strokes("20.0 0.0 0.0", "-20.0 0.0 0.0", "30.0 0.0 0.0", "10.0 0.0 0.1", "-10.0 0.0 0.2", "10.0 0.0 0.3", "-10.0 0.0 0.4", "10.0 0.0 0.9", "-40.0 0.0 1.5", "30.0 0.0 1.6", "-30.0 0.0 1.7", "30.0 0.0 1.8") + List(9) { listOf("stroke", "HEAD", if (it % 2 == 0) "5.0" else "-5.0", "0.0", "${2.3 + it * .5}") }))
        add(amieRun("strokes across and down", 62, strokes("40.0 -40.0 5.0", "40.0 40.0 5.1", "-40.0 40.0 5.2", "-40.0 -40.0 5.3") + strokes("40.0 0.0 9.0", "0.0 0.0 9.1", "40.0 0.0 9.2", "0.0 0.0 9.3", "40.0 0.0 9.4", "-40.0 0.0 9.5", "0.0 0.0 9.6", "-40.0 0.0 9.7", "40.0 0.0 9.8")))
        add(amieRun("strokes that wait before they turn", 67, strokes("40.0 0.0 5.0", "0.0 0.0 5.1", "-40.0 0.0 5.2", "0.0 0.0 5.3", "40.0 0.0 5.4", "0.0 0.0 5.5", "-40.0 0.0 5.6", "0.0 0.0 5.7", "40.0 0.0 5.8")))
        add(amieRun("a stroke at the gap's edge", 63, strokes("40.0 0.0 0.0", "-40.0 0.0 0.6", "40.0 0.0 1.2", "-40.0 0.0 1.8")))
        for (by in listOf("0.42", "0.41999996", "0.42000002")) add(amieRun("fond of it at $by", 64, listOf(listOf("played", "1.0", by)) + strokes("40.0 0.0 3.0", "-40.0 0.0 3.1", "40.0 0.0 3.2")))
        // after her nap a toy waits its turn; a card shown in the middle of catnip; and each wait to its last moment
        add(amieRun("waits to the last", 65, listOf(listOf("nip", "0.0"), listOf("admired", gift[0], "false", "5.0"), listOf("idle", "10.5"), listOf("toy", "YARN", "NEAR", "11.0"), listOf("toy", "YARN", "NEAR", "12.9"), listOf("toy", "MOUSE", "MISSED", "15.3"),
            listOf("admired", gift[1], "false", "20.0"), listOf("admired", gift[1], "false", "30.0"), listOf("snuggled", "36.4"), listOf("snuggled", "42.9"), listOf("snuggled", "49.4"), listOf("rested", "0.005"), listOf("rested", "0.0"), listOf("idle", "58.4"), listOf("stored", "56.0"), listOf("idle", "80.5"), listOf("toy", "YARN", "NEAR", "81.0"), listOf("toy", "YARN", "NEAR", "90.0"), listOf("hold", "HEAD", "100.0"), listOf("stored", "106.5"), listOf("stored", "113.1"))))
        add(amieRun("a gift again", 66, List(12) { listOf("played", "${it * 1.0}", "0.1") } + listOf(listOf("make", "20.0")) + List(12) { listOf("played", "${30.0 + it}", "0.1") } + listOf(listOf("due", "109.5"), listOf("due", "110.0"), listOf("due", "110.5"))))
        add(amieRun("fond and sulking", 6, List(20) { listOf("played", "${it * 1.0}", "0.1") } + listOf(listOf("due", "20.0")) + List(5) { listOf("tap", "HEAD", "${20.0 + it * .25}") } +
            List(4) { listOf("played", "${22.0 + it}", "0.1") } + listOf(listOf("due", "26.0"), listOf("hold", "HEAD", "27.0"), listOf("due", "27.0"))))
        for (run in 1..8) {
            val q = SplitMix(79_400L + run)
            val todo = List(90) { if (q.below(9) == 0) listOf("burst", "${number(q, 0f, 500f)}", "${number(q, 0f, 500f)}", "${q.below(if (run == 3) 40 else 6)}", "${q.below(12)}", "${number(q, 6f, 30f)}") else listOf("step", listOf("0.0166667", "0.033", "0.2", "0.05", "0.0", "-1.0")[q.below(if (run % 2 == 0) 6 else 4)]) }
            val p = AmieParticles(run * 11)
            fun all() = p.live.joinToString(";") { it.run { many(x, y, heart, vx, vy, size, phase, age, life, alpha) } }
            add(case("hearts and sparkles, run $run", "particles", "seed" to JsonPrimitive("${run * 11}"), "steps" to steps(todo), expect = words(todo.mapIndexed { i, w ->
                if (w[0] == "burst") p.burst(w[1].toFloat(), w[2].toFloat(), w[3].toInt(), w[4].toInt(), w[5].toFloat())
                val any = if (w[0] == "step") p.step(w[1].toFloat()) else true
                "$any ${p.live.size} " + if (i == 40) all() else sha(all())
            })))
        }
    }

    private fun amieRun(run: Int): ParityCase {
        val r = SplitMix(79_300L + run)
        var now = 0.0
        var way = 1f
        var zone = AmieZone.HEAD
        val todo = buildList {
            add(listOf("greet", "0.0"))
            // the same few things in a row, as a person does them: each spell does one of these mostly
            repeat(14) {
                val spell = (run + r.below(4)) % 9
                if (r.below(2) == 0) zone = AmieZone.entries[r.below(9)]
                repeat(12 + r.below(12)) {
                    now += when (spell) {
                        0 -> listOf(.1, .2, .5, 2.1)[r.below(4)]
                        1, 2 -> listOf(.05, .1, .15, .61)[r.below(if (r.below(9) == 0) 4 else 3)]
                        3 -> listOf(1.0, 3.0, 9.0, 15.0, 2.5)[r.below(5)]
                        4 -> listOf(.5, 1.0, 2.5, 1.25)[r.below(4)]
                        else -> listOf(.3, .8, 1.6, 2.4, .79)[r.below(5)]
                    }
                    if (r.below(3) == 0) way = -way
                    add(when (spell) {
                        0 -> listOf("tap", (if (r.below(3) == 0) AmieZone.entries[r.below(9)] else zone).name, "$now")
                        1, 2 -> if (r.below(3) > 0) listOf("stroke", zone.name, "${way * (8 + r.below(30))}", "${r.below(9) - 4}.0", "$now") else listOf("stroke", zone.name, "${r.below(9) - 4}.0", "${way * (8 + r.below(30))}", "$now")
                        3 -> listOf("idle", "$now")
                        4 -> if (r.below(6) == 0) listOf("nip", "$now") else listOf("idle", "$now")
                        5 -> listOf("toy", listOf("-", "YARN", "FEATHER", "MOUSE", "CATNIP")[r.below(5)], ToyHit.entries[r.below(12)].name, "$now")
                        6 -> listOf("admired", gift[r.below(gift.size)], "${r.below(2) == 0}", "$now")
                        7 -> when (r.below(6)) { 0 -> listOf("make", "$now"); 1 -> listOf("gave", gift[r.below(gift.size)], "$now"); 2, 3 -> listOf("played", "$now", listOf("0.03", "0.3")[r.below(2)]); else -> listOf("due", "$now") }
                        else -> when (r.below(6)) { 0 -> listOf("hold", zone.name, "$now"); 1 -> listOf("rested", listOf("0.0", "-3.0", "5.5", "60.0")[r.below(4)]); 2, 3 -> listOf("snuggled", "$now"); 4 -> listOf("bye"); else -> listOf("stored", "$now") }
                    })
                }
            }
        }
        return amieRun("a hand on her, run $run", if (run == 1) 7 else run * 31_337, todo)
    }

    private fun amieRun(name: String, seed: Int, todo: List<List<String>>): ParityCase {
        val a = ChessyAmie(seed)
        var at = 0.0
        return case(name, "run", "seed" to JsonPrimitive("$seed"), "steps" to steps(todo), expect = words(todo.map { w ->
            if (w.last().toDoubleOrNull() != null && w[0] != "rested" && w[0] != "played") at = w.last().toDouble()
            if (w[0] == "played") at = w[1].toDouble()
            val said = when (w[0]) {
                "greet" -> one(a.greet(at))
                "bye" -> one(a.bye())
                "tap" -> one(a.tap(AmieZone.valueOf(w[1]), at))
                "stroke" -> one(a.stroke(AmieZone.valueOf(w[1]), w[2].toFloat(), w[3].toFloat(), at))
                "hold" -> one(a.hold(AmieZone.valueOf(w[1]), at))
                "idle" -> one(a.idle(at))
                "nip" -> one(a.nip(at))
                "toy" -> one(a.toy(w[1].takeIf { it != "-" }?.let { ToyKind.valueOf(it) }, ToyHit.valueOf(w[2]), at))
                "admired" -> one(a.admired(giftOf(w[1]), at, w[2] == "true"))
                "make" -> one(a.makeGift(at))
                "gave" -> one(a.gave(giftOf(w[1]), at))
                "played" -> "${a.played(at, w[2].toFloat())}"
                "due" -> "${a.giftDue(at)}"
                "snuggled" -> one(a.snuggled(at))
                "stored" -> one(a.stored(at))
                else -> { a.rested(w[1].toDouble()); "-" }
            }
            "$said ${a.fondness} ${a.high(at)} ${a.wobble(at)} ${a.nipRefill(at)}"
        }))
    }

    // ---- chessy-toys --------------------------------------------------------------------------------------------------

    private fun laid(f: Flakes) = (0 until f.count).joinToString(";") { i -> "${bits(floatArrayOf(f.x[i], f.y[i], f.vx[i], f.vy[i], f.turn[i], f.age[i], f.alpha(i)))} ${f.down[i]}" }
    private fun roomOf(w: List<String>): PetRoom = PetRoom().apply {
        val v = w.map { it.toFloat() }
        left = v[0]; right = v[1]; top = v[2]; floor = v[3]; headRise = v[4]; headR = v[5]; mouthRise = v[6]; halfW = v[7]; reach = v[8]; herX = v[9]; unit = v[10]
    }

    /** Rooms: a window's, a phone's held upright, a dense one's, and one hardly wider than she is. */
    private val rooms = listOf(
        listOf(0f, 1000f, 0f, 800f, 400f, 200f, 240f, 300f, 120f, 500f, 1f), listOf(12f, 1068f, 90f, 1500f, 560f, 300f, 330f, 380f, 170f, 500f, 2.625f), listOf(-50f, 2400f, 0f, 1300f, 500f, 260f, 300f, 340f, 150f, 900f, 1.5f), listOf(0f, 640f, 0f, 700f, 380f, 190f, 220f, 310f, 110f, 320f, 1f),
    ).map { w -> w.map { "$it" } }

    private fun toys(): List<ParityCase> = buildList {
        val lit = listOf(-1.0, .1, .1000001, .45, .4500001, .8, .8000001, 1.0, .3, .6)
        add(case("its numbers", "constants", "lit" to words(lit), expect = said(
            "yarn" to Yarn.run { many(GRAVITY, ROLL_DRAG, THROW_CAP) }, "mouse" to WindupMouse.run { many(RUN, WIND) }, "catnip" to Catnip.run { many(POUR, SPILL, TIP_AFTER, FLOW, PER_BAG, REFILL, MAX_FLAKES, MOUTH) }, "flakes" to Flakes.run { many(LIFE, FADE, FALL) },
            "sizes" to PetToys.run { many(YARN_R, MOUSE_L, WAND_L, NIP_S) }, "her" to ChessyPlay.run { many(HOLD, STALK_FOR, POUNCE_UP, CROUCH, STRIKE, RECOVER, JUMP, ROLL_MIN, ROLL_FOR, ROLL_AGAIN, CATCH) },
            "gifts" to GiftPlay.run { many(MAX_OUT, MAKE, FADE, LID_LIFE, BOX_SIZE, GiftBody.SETTLE) }, "kinds" to words(ToyKind.entries.map { "$it|${it.title}|${it.short}|${it.verb}|${it.hint}" }), "shade" to words(lit.map { toyShade(it) }), "light" to near(TOY_LIGHT.run { listOf(x, y, z) }),
            "rests" to JsonArray((GiftKind.entries.map { GiftBody.restOf(it) } + GiftBody.BOX_REST + GiftBody.CHEST_REST + GiftBody.pose(33.0, -71.0, 140.0)).map { turn(it, V3.ZERO) }),
        )))
        add(case("a room as it is made", "room", expect = PetRoom().run { JsonPrimitive(many(left, right, top, floor, headRise, headR, mouthRise, halfW, reach, herX, herHop, headX, headY, mouthX, mouthY, unit, middle)) }))
        for (run in 1..16) {
            val r = SplitMix(79_500L + run)
            val room = rooms[run % 4]
            val most = if (run % 3 == 0) 12 else 60
            var seconds = 0
            val todo = List(150) {
                when (r.below(12)) {
                    0, 1, 2 -> listOf("add", "${number(r, room[0].toFloat() - 20f, room[1].toFloat() + 20f)}", "${number(r, 0f, room[3].toFloat() - 60f)}", "${number(r, -400f, 400f)}", "${number(r, -400f, 300f)}", "${1 + r.below(7)}")
                    3 -> listOf("kick", "${number(r, room[0].toFloat(), room[1].toFloat())}", "${number(r, 20f, 500f)}", "${number(r, -900f, 900f)}")
                    4 -> { seconds++; listOf("step", if (run % 2 == 0) "1.7" else "0.4", "3") }
                    else -> listOf("step", "0.0083333", "${1 + r.below(12)}")
                }
            }
            val random = DuelRandom.forEntry(run.toLong(), 0)
            val f = Flakes(most)
            val own = roomOf(room)
            add(case("flakes, run $run", "flakes", "room" to words(room), "most" to JsonPrimitive("$most"), "seed" to JsonPrimitive("$run"), "steps" to steps(todo), expect = words(todo.mapIndexed { i, w ->
                fun v(k: Int) = w[k].toFloat()
                when (w[0]) {
                    "add" -> repeat(w[5].toInt()) { k -> f.add(v(1) + k, v(2), v(3), v(4), random) }
                    "kick" -> f.kick(v(1), v(2), v(3), own, random)
                    else -> repeat(w[2].toInt()) { f.step(v(1), own, random) }
                }
                "${f.falling} ${f.lying} ${f.patch(own)?.run { "$first $second" }} " + if (i == 70) laid(f) else sha(laid(f))
            })))
        }
        // Each toy moved by a hand and no more: what a throw, a bite and a catch make of it.
        val thrown = SplitMix(79_600).let { r -> List(60) { i -> listOf("${listOf(1, 0, 2)[i % 3]}", "${number(r, -9000f, 9000f)}", "${number(r, -9000f, 9000f)}") } } + listOf(listOf("0", "0.0", "0.0"), listOf("1", "0.0", "0.0"), listOf("1", "40.0", "0.0"), listOf("1", "400.0", "0.0"), listOf("1", "-400.1", "0.0"), listOf("0", "4200.0", "0.0"), listOf("1", "2520.0", "0.0"))
        add(case("let go of", "thrown", "asked" to steps(thrown), "room" to words(rooms[1]), expect = JsonArray(thrown.mapIndexed { i, (what, x, y) ->
            val room = roomOf(rooms[1])
            val random = DuelRandom.forEntry(i.toLong(), 0)
            when (what) {
                "0" -> Yarn(50f).run { held = true; release(x.toFloat(), y.toFloat(), room, random); val first = many(vx, vy, held, moving, onFloor(room)); val was = turn(q, w); kick(x.toFloat() / 9, y.toFloat() / 9, random); said("is" to first, "turn" to was, "bitten" to turn(q, w), "at" to anchor().run { near(listOf(this.x, this.y, z)) }) }
                "1" -> WindupMouse(120f).run { held = true; release(x.toFloat(), y.toFloat(), room); val first = many(vx, vy, facing, moving, height); val was = turn(upright(), w); bounce(room, random); said("is" to first, "turn" to was, "bitten" to many(vx, vy), "at" to turn(q, w)) }
                else -> GiftBody(null, GiftMeshes.of(GiftKind.entries[i % 5]), 130f, GiftBody.restOf(GiftKind.entries[i % 5])).run { held = true; place(300f, 400f); release(x.toFloat(), y.toFloat(), room, random); said("is" to many(vx, vy, lowest(), highest(), halfWidth(), moving, onFloor(room), hit(300f, 400f), hit(300f + halfWidth() * 1.1f, 400f), hit(300f, 400f + lowest() + 9f), hit(300f, 400f + highest() - 9f), hit(300f, 400f + highest() - 11f)), "turn" to turn(q, w)) }
            }
        })))
        val bag = List(12) { i -> listOf("${i * 9}", listOf("1.0", "0.5", "0.05", "0.0", "0.2")[i % 5], "${number(SplitMix(i.toLong()), 0f, 900f)}") }
        add(case("a pinch from the bag", "sprinkle", "asked" to steps(bag), "room" to words(rooms[0]), expect = words(bag.mapIndexed { i, (n, fill, x) ->
            val c = Catnip(80f)
            val own = roomOf(rooms[0])
            c.fill = fill.toFloat(); c.x = x.toFloat(); c.y = 300f
            "${c.sprinkle(x.toFloat(), 200f, n.toInt(), own, DuelRandom.forEntry(i.toLong(), 0))} ${c.fill} ${laid(c.flakes)} ${c.angle} ${c.mouthX} ${c.mouthY} ${c.over(own)} ${c.moving} ${c.patch(own)}"
        })))
        val chests = SplitMix(79_650).let { r -> List(60) { listOf("${number(r, 600f, 1000f)}", "${number(r, 400f, 860f)}") } } + listOf(listOf("738.0", "700.0"), listOf("738.1", "700.0"), listOf("800.0", "480.0"), listOf("800.0", "480.1"), listOf("800.0", "820.0"), listOf("800.0", "819.9"))
        add(case("over the chest", "chest", "asked" to steps(chests), "room" to words(rooms[0]), expect = Chest().run {
            val own = roomOf(rooms[0])
            val none = over(0f, 800f, own)
            x = 800f; w = 100f; h = 200f
            words(listOf(none) + chests.map { (a, b) -> over(a.toFloat(), b.toFloat(), own) })
        }))
    }

    // ---- chessy-room --------------------------------------------------------------------------------------------------

    private fun events(xs: List<ToyEvent>) = xs.joinToString(",") { it.run { "$kind/$hit/$x/$y/$strength" } }
    private fun gone(b: GiftBody?) = b?.run { many(item?.id, size, x, y, vx, vy, held, age, moving) }

    /** All of it; each flake only when [whole]. */
    private fun state(t: PetToys, whole: Boolean): String = t.run {
        listOf(
            yarn.run { many(x, y, vx, vy, held, out, moving, onFloor(room), bits(strand.x), bits(strand.y)) }, mouse.run { many(x, y, vx, vy, facing, held, out, wound, key, hop, moving, bits(tail.x), bits(tail.y)) },
            wand.run { many(hx, hy, held, endX, endY, speed, tip(room), bits(string.x), bits(string.y)) }, catnip.run { many(x, y, held, angle, fill, mouthX, mouthY, over(room), moving, if (whole) laid(flakes) else flakes.count) },
            gifts.run { many(out.joinToString("+") { "${gone(it)}" }, gone(box), gone(lid), gone(opened), making, made(), moving, chest.drawer, chest.moving) },
            her.run { many(x, hop, lean, sx, sy, mouthOpen, spin, sink, state, target, goal, rubbing, moving) }, many(room.herX, room.herHop, focus(), moving),
        ).joinToString("|")
    }

    private fun turns(t: PetToys): JsonArray = JsonArray((listOf(turn(t.yarn.q, t.yarn.w), turn(t.mouse.q, t.mouse.w)) + (t.gifts.out + listOfNotNull(t.gifts.box, t.gifts.lid, t.gifts.opened)).map { turn(it.q, it.w) }))

    private fun rooms(): List<ParityCase> = (1..45).map(::roomRun) + byHand()

    /** What a visit of its own seldom comes to: a hand held still as she rolls, a fourth gift while the first is held, and one gift before another. */
    private fun byHand(): List<ParityCase> {
        fun still(n: Int) = List(n) { listOf("step", "0.0166667") }
        val chest = listOf(listOf("chest", "910.0", "120.0", "140.0"))
        val rolled = chest + listOf(listOf("pinch", "500.0", "60")) + still(150) + listOf(listOf("snuggle", "700.0", "300.0")) + still(60) + listOf(listOf("snuggle", "300.0", "300.0")) + still(120)
        val held = chest + listOf(listOf("out", gift[0]), listOf("hand", "300.0", "300.0")) + still(5) + listOf(1, 2, 3).flatMap { k -> listOf(listOf("out", gift[k]), listOf("hand", "${400 + k * 9}.0", "400.0")) + still(20) + listOf(listOf("drop", "0.0", "0.0")) + still(20) }
        val over = chest + listOf(listOf("out", gift[1]), listOf("hand", "500.0", "400.0"), listOf("out", gift[0]), listOf("hand", "506.0", "400.0"), listOf("press", "503.0", "400.0"), listOf("drop", "0.0", "0.0"), listOf("press", "503.0", "400.0")) + still(30)
        val small = buildList {
            // a roll broken off at one moment and another, to either side
            for (at in listOf("620.0", "380.0")) for (k in listOf(80, 95, 110, 125, 140, 160, 180, 205)) add("a roll from $at let be at $k" to listOf(listOf("pinch", at, "60")) + still(k) + listOf(listOf("touched")) + still(100))
            // catnip has her for long, and a hand on her in the middle of it
            for (k in listOf(33, 70, 101)) add("silly for long, $k" to listOf(listOf("silly", "3.0")) + still(260) + listOf(listOf("touched")) + still(k) + listOf(listOf("silly", "0.0")) + still(90))
            // the mouse taken from her, gone still, or catnip come over her, as she stalks and leaps
            for (k in 1..11) {
                val before = listOf(listOf("take", "mouse", "760.0", "700.0"), listOf("drop", "0.0", "0.0"), listOf("wind", if (k % 4 == 3) "0.5" else "4.5")) + still(k * 9)
                add("a mouse, then ${k * 9}" to before + (if (k % 2 == 0) listOf(listOf("take", "mouse", if (k % 4 == 0) "500.0" else "560.0", if (k % 4 == 0) "380.0" else "775.0")) else listOf(listOf("silly", "0.5"))) + still(70) + listOf(listOf("silly", "0.0"), listOf("drop", "0.0", "0.0")) + still(60))
            }
            // the ball under her, beside her, just out of reach, and taken up or let fall over her as she goes for it
            for (x in listOf("500.0", "501.5", "498.5", "560.0", "640.0", "690.0")) add("a ball at $x" to listOf(listOf("take", "yarn", x, "756.0"), listOf("drop", "0.0", "0.0")) + still(70))
            for (k in 1..10) for (high in listOf("756.0", "480.0")) add("a ball up to $high at ${k * 3}" to listOf(listOf("take", "yarn", "590.0", "756.0"), listOf("drop", "0.0", "0.0")) + still(k * 3) + listOf(listOf("take", "yarn", "${520 + k * 14}.0", high)) + (if (k % 3 == 0) emptyList() else listOf(listOf("drop", "0.0", "0.0"))) + still(40))
            for (k in listOf(14, 16, 17, 18)) for (x in listOf("620.0", "655.0", "690.0", "720.0")) for (y in listOf("756.0", "330.0")) add("a ball at $x and $y as she bites, $k" to listOf(listOf("take", "yarn", "590.0", "756.0"), listOf("drop", "0.0", "0.0")) + still(k) + listOf(listOf("take", "yarn", x, y), listOf("drop", "0.0", "0.0")) + still(14))
            for (k in listOf(48, 52, 56, 60, 64, 68, 72, 76, 80, 84)) add("the mouse held down as she lands, $k" to listOf(listOf("take", "mouse", "760.0", "700.0"), listOf("drop", "0.0", "0.0"), listOf("wind", "4.5")) + still(k) + listOf(listOf("take", "mouse", "640.0", "775.0")) + still(50))
            // the feather at her mouth for long, on either side, and hung at every height
            for (x in listOf("411.0", "589.0", "440.0")) add("a feather at her mouth from $x" to listOf(listOf("take", "feather", x, "627.0")) + still(560))
            for (y in 300..660 step 40) add("a feather held at $y" to listOf(listOf("take", "feather", "430.0", "$y.0")) + still(100))
            // a ball that stops, and one that still rolls slowly when the mouse has come to rest
            add("a ball that stops" to listOf(listOf("take", "yarn", "955.0", "756.0"), listOf("drop", "-5.0", "0.0")) + still(50))
            add("a slow ball and a mouse" to listOf(listOf("snuggle", "500.0", "300.0"), listOf("take", "yarn", "950.0", "756.0"), listOf("drop", "-55.0", "0.0"), listOf("take", "mouse", "100.0", "770.0"), listOf("drop", "0.0", "0.0")) + still(150))
            // the whole bag poured, and no time passing at all with something in the hand
            add("a bag poured out" to listOf(listOf("take", "catnip", "420.0", "300.0"), listOf("step", "0.0"), listOf("hand", "430.0", "300.0"), listOf("step", "0.0")) + still(200) + listOf(listOf("drop", "0.0", "0.0")) + still(60))
            add("flakes by the wall" to listOf(listOf("pinch", "990.0", "40"), listOf("pinch", "20.0", "20")) + still(150))
            // gifts nobody holds as they come, one caught again as it flies, the box touched, and hands all round one
            add("gifts thrown" to listOf(0, 1, 2, 3, 4).flatMap { listOf(listOf("throw", gift[it])) + still(25) } + still(60))
            add("a gift caught again" to listOf(listOf("out", gift[1]), listOf("hand", "300.0", "300.0"), listOf("step", "0.0"), listOf("hand", "340.0", "300.0")) + still(3) + listOf(listOf("step", "0.0")) + listOf(listOf("drop", "600.0", "-300.0")) + still(4) + (0..6).map { listOf("press", "${330 + it * 12}.0", "${270 + it * 8}.0") } + listOf(listOf("hand", "500.0", "300.0")) + still(12))
            // a toy put away at its slot as she sits, sets off, walks, stalks, is in the air and bites
            fun mouse(wound: String, x: String = "760.0") = listOf(listOf("take", "mouse", x, "775.0"), listOf("drop", "0.0", "0.0"), listOf("wind", wound))
            fun ball(x: String) = listOf(listOf("take", "yarn", x, "756.0"), listOf("drop", "0.0", "0.0"))
            for (k in listOf(0, 1, 4, 12, 30, 45, 50, 55, 60, 65, 70, 75, 80, 85)) add("a mouse put away at $k" to mouse("4.5") + still(k) + listOf(listOf("away", "mouse")) + still(70))
            for (k in listOf(0, 1, 3, 8, 14, 16, 17, 18, 22)) add("a ball put away at $k" to ball("690.0") + still(k) + listOf(listOf("away", "yarn")) + still(50))
            for (k in listOf(14, 16, 17, 18, 19, 20)) add("a ball put away as she bites, $k" to ball("590.0") + still(k) + listOf(listOf("away", "yarn")) + still(30))
            for (wound in listOf("0.1", "0.3", "0.6")) add("a mouse that runs down as she walks, $wound" to mouse(wound, "60.0") + still(80))
            for (k in listOf(2, 5, 9)) add("a mouse far off put away at $k" to mouse("4.5", "60.0") + still(k) + listOf(listOf("away", "mouse")) + still(70))
            for (k in listOf(48, 54, 60, 66, 72, 78, 84)) add("a mouse run down and put away under her, $k" to mouse("0.05") + still(k) + listOf(listOf("away", "mouse")) + still(110))
            // the drawer comes out for a gift over it, and goes back for one taken off it
            add("a gift over the chest" to listOf(listOf("out", gift[0]), listOf("hand", "500.0", "400.0")) + still(20) + listOf(listOf("hand", "905.0", "740.0")) + still(40) + listOf(listOf("hand", "500.0", "400.0")) + still(80))
            // what alone keeps the frames coming
            add("three flakes alone" to listOf(listOf("pinch", "120.0", "3")) + List(260) { listOf("step", "0.1") })
            add("a gift alone as it settles" to listOf(listOf("throw", gift[2])) + List(60) { listOf("step", "0.05") } + listOf(listOf("spin", "gift", "0.5"), listOf("step", "0.0"), listOf("spin", "gift", "0.02"), listOf("step", "0.0")))
            add("toys that only turn" to ball("200.0") + listOf(listOf("spin", "yarn", "0.6"), listOf("step", "0.0"), listOf("spin", "yarn", "0.01"), listOf("step", "0.0"), listOf("away", "yarn")) + mouse("0.0", "800.0") + listOf(listOf("spin", "mouse", "0.6"), listOf("step", "0.0"), listOf("spin", "mouse", "0.01"), listOf("step", "0.0")))
            add("four gifts at once" to List(4) { listOf("throw", gift[it]) } + still(30))
            add("a box touched" to listOf(listOf("make", "500.0")) + still(100) + listOf(listOf("press", "500.0", "740.0"), listOf("press", "500.0", "300.0"), listOf("open", gift[0])) + still(90))
            add("hands round a gift" to listOf(listOf("out", gift[1]), listOf("hand", "500.0", "400.0"), listOf("drop", "0.0", "0.0")) + listOf(0 to 0, 90 to 0, -90 to 0, 0 to 90, 0 to -90, 200 to 0, 200 to 200, 0 to 200, 0 to -200).map { (x, y) -> listOf("press", "${500 + x}.0", "${400 + y}.0") } + still(5))
        }.mapIndexed { i, (name, todo) -> visit(name, rooms[0], 100 + i, "1.0", chest + todo) }
        // in a wide room, the feather swept off as she comes for it
        val bitten = listOf("780.0", "1020.0").mapIndexed { i, x -> visit("a feather bitten in a dense room from $x", rooms[2], 60 + i, "1.0", listOf(listOf("take", "feather", x, "1000.0")) + still(400)) }
        val swept = visit("a feather swept off", rooms[2], 14, "1.0", listOf(listOf("take", "feather", "1900.0", "1000.0")) + still(5) + listOf(listOf("hand", "2390.0", "900.0")) + still(120))
        // a denser room: what is so many of its units, and not so many pixels
        val dense = listOf(
            "silly in a dense room" to chest + listOf(listOf("silly", "3.0")) + still(260), "a ball that stops in a dense room" to listOf(listOf("take", "yarn", "2330.0", "1234.0"), listOf("drop", "-4.0", "0.0")) + still(30),
            "a ball at 1177 in a dense room" to listOf(listOf("take", "yarn", "1177.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(60), "a ball at 1184 in a dense room" to listOf(listOf("take", "yarn", "1184.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(60), "a ball at 1185 in a dense room" to listOf(listOf("take", "yarn", "1185.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(60), "a ball at 1186 in a dense room" to listOf(listOf("take", "yarn", "1186.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(60), "a ball just past the wall in a dense room" to listOf(listOf("take", "yarn", "2215.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(160),
            "a ball just past the wall, a hair later" to listOf(listOf("take", "yarn", "2215.0", "1234.0"), listOf("drop", "0.0", "0.0")) + still(20) + listOf(listOf("step", "0.0005")) + still(140),
            "a slow ball in a dense room" to listOf(listOf("snuggle", "1175.0", "300.0"), listOf("take", "yarn", "2200.0", "1234.0"), listOf("drop", "-75.0", "0.0"), listOf("take", "mouse", "100.0", "1260.0"), listOf("drop", "0.0", "0.0")) + still(100),
        ).mapIndexed { i, (name, todo) -> visit(name, rooms[2], 40 + i, "1.0", todo) }
        return small + dense + bitten + swept + listOf(visit("a hand as she rolls", rooms[0], 11, "1.0", rolled), visit("a fourth gift", rooms[0], 12, "1.0", held), visit("one gift before another", rooms[0], 13, "1.0", over))
    }

    /** A visit of ten seconds and more: a spell with each toy, a hand that moves as one does, frames as they come. */
    private fun roomRun(run: Int): ParityCase {
        val r = SplitMix(79_700L + run)
        val room = rooms[run % 4]
        val left = room[0].toFloat()
        val right = room[1].toFloat()
        val floor = room[3].toFloat()
        val unit = room[10].toFloat()
        val scale = if (run % 4 == 1) ".8" else "1.0"
        var hx = number(r, left, right)
        var hy = number(r, floor * .3f, floor * .9f)
        var tx = hx
        var ty = hy
        val theme = run % 9
        val todo = buildList {
            add(listOf("chest", "${right - 90f * unit}", "${120f * unit}", "${140f * unit}"))
            repeat(9) { part ->
                val low = if (r.below(2) == 0) .95f else .55f
                val takes = when (theme) {
                    0 -> listOf("yarn"); 1 -> listOf("mouse"); 2 -> listOf("feather"); 3 -> listOf("catnip"); 4 -> listOf("gift"); 5 -> listOf("snuggle"); 6 -> listOf("mouse", "yarn"); 7 -> listOf("gift", "catnip", "feather")
                    else -> listOf("yarn", "mouse", "feather", "catnip", "gift", "snuggle", "silly")
                }
                val toy = takes[r.below(takes.size)]
                hx = number(r, left, right); hy = number(r, floor * .2f, floor * low); tx = hx; ty = hy
                when (toy) {
                    "yarn", "mouse", "feather", "catnip" -> add(listOf("take", toy, "$hx", "$hy"))
                    "gift" -> when (r.below(4)) { 0 -> add(listOf("make", "$hx")); 1 -> add(listOf("open", gift[r.below(gift.size)])); 2 -> add(listOf("out", gift[r.below(gift.size)])); else -> add(listOf("press", "$hx", "$hy")) }
                    "snuggle" -> add(listOf("snuggle", "$hx", "$hy"))
                    else -> add(listOf("silly", "0.8"))
                }
                if (r.below(9) == 0) add(listOf("touched"))
                val hold = if (toy == "catnip") 60 else 8 + r.below(26)
                repeat(hold) { k ->
                    if (k % 9 == 0 && toy != "snuggle") { tx = number(r, left, right); ty = number(r, floor * .15f, floor * low) }
                    hx += (tx - hx) * .18f; hy += (ty - hy) * .18f
                    if (toy != "silly") add(listOf("hand", "$hx", "$hy"))
                    add(listOf("step", listOf("0.0166667", "0.0166667", "0.033")[r.below(3)]))
                }
                when (toy) {
                    "snuggle" -> if (r.below(3) > 0) add(listOf("unsnuggle"))
                    "silly" -> add(listOf("silly", "0.0"))
                    "gift" -> {
                        if (r.below(4) == 0) add(listOf("hand", "${right - 90f * unit}", "${floor - 100f * unit}"))
                        add(listOf("drop", "${number(r, -2600f, 2600f)}", "${number(r, -2600f, 900f)}"))
                    }
                    else -> add(listOf("drop", "${number(r, -2600f, 2600f) * if (r.below(3) == 0) .1f else 1f}", "${number(r, -2600f, 900f) * if (r.below(3) == 0) .1f else 1f}"))
                }
                if (toy == "mouse" || r.below(9) == 0) add(listOf("wind", listOf("4.5", "2.0")[r.below(2)]))
                if (part == 4 && theme == 3) add(listOf("pinch", "$hx", "24"))
                repeat(30 + r.below(60)) { add(listOf("step", listOf("0.0166667", "0.0166667", "0.033", "0.05", "0.0083", if (r.below(20) == 0) "0.4" else "0.0166667", if (r.below(20) == 0) "0.0" else "0.0166667")[r.below(7)])) }
            }
        }
        return visit("a visit, run $run", room, if (run == 1) 3 else run * 97, scale, todo)
    }

    private fun visit(name: String, room: List<String>, seed: Int, scale: String, todo: List<List<String>>): ParityCase {
        val t = PetToys(roomOf(room), seed)
        t.scale(scale.toFloat())
        val extra = ArrayList<ToyEvent>()
        var inHand: Any? = null
        val nears = ArrayList<JsonArray>()
        val whole = ArrayList<String>()
        val seen = todo.mapIndexed { i, w ->
            fun v(k: Int) = w[k].toFloat()
            extra.clear()
            var said = ""
            when (w[0]) {
                "chest" -> t.gifts.chest.run { x = v(1); this.w = v(2); h = v(3) }
                "take" -> { val x = v(2); val y = v(3); inHand = when (w[1]) {
                    "yarn" -> t.yarn.also { it.out = true; it.place(x, y); it.held = true }
                    "mouse" -> t.mouse.also { it.out = true; it.place(x, y); it.held = true }
                    "feather" -> t.wand.also { it.take(x, y, t.room) }
                    else -> t.catnip.also { it.x = x; it.y = y; it.held = true }
                } }
                "press" -> { val g = t.gifts.at(v(1), v(2)); said = "${gone(g)}"; if (g != null && g in t.gifts.out) { g.held = true; inHand = g } }
                "make" -> t.gifts.make(v(1), t.room)
                "open" -> { val g = t.gifts.open(giftOf(w[1]), t.room, t.random(), extra); said = "${g != null}" }
                "out" -> { val g = t.gifts.takeOut(giftOf(w[1]), t.room, t.random(), extra); if (g in t.gifts.out) { g.held = true; inHand = g } }
                "throw" -> t.gifts.takeOut(giftOf(w[1]), t.room, t.random(), extra)
                "hand" -> when (val h = inHand) {
                    t.yarn -> { t.yarn.x = v(1); t.yarn.y = v(2) }
                    t.mouse -> { t.mouse.x = v(1); t.mouse.y = v(2) }
                    t.wand -> { t.wand.hx = v(1); t.wand.hy = v(2) }
                    t.catnip -> { t.catnip.x = v(1); t.catnip.y = v(2) }
                    is GiftBody -> { h.x = v(1); h.y = v(2) }
                    else -> t.her.snuggle(v(1), v(2))
                }
                "drop" -> {
                    when (val h = inHand) {
                        t.yarn -> t.yarn.release(v(1), v(2), t.room, t.random())
                        t.mouse -> t.mouse.release(v(1), v(2), t.room)
                        t.wand -> t.wand.held = false
                        t.catnip -> t.catnip.held = false
                        is GiftBody -> if (h in t.gifts.out) said = "${t.gifts.release(h, v(1), v(2), t.room, t.random(), extra)}"
                    }
                    inHand = null
                }
                "wind" -> t.mouse.run { out = true; wind(v(1)) }
                "pinch" -> said = "${t.catnip.sprinkle(v(1), t.room.floor - 100f, w[2].toInt(), t.room, t.random())}"
                "snuggle" -> { inHand = null; t.her.snuggle(v(1), v(2)) }
                "unsnuggle" -> t.her.unsnuggle()
                "silly" -> t.her.silly = v(1)
                "touched" -> t.her.touched()
                // back in the toy box by its own slot; and turning on the spot, going nowhere
                "away" -> if (w[1] == "yarn") t.yarn.out = false else t.mouse.out = false
                "spin" -> { val by = V3(0.0, 0.0, w[2].toDouble()); when (w[1]) {
                    "yarn" -> t.yarn.run { vx = 0f; vy = 0f; this.w = by }
                    "mouse" -> t.mouse.run { vx = 0f; vy = 0f; this.w = by }
                    else -> t.gifts.out.forEach { it.vx = 0f; it.vy = 0f; it.w = by }
                } }
                else -> { val heard = t.step(v(1)); said = events(heard) }
            }
            if (i % 150 == 149 || i == todo.lastIndex) nears += turns(t)
            val now = state(t, i % 10 == 0 || i == todo.lastIndex)
            if (i % 520 == 100) whole += now
            "$said ${events(extra)} ${t.her.state} $now"
        }
        return case(name, "run", "room" to words(room), "seed" to JsonPrimitive("$seed"), "scale" to JsonPrimitive(scale), "steps" to script(todo), expect = said("seen" to byTens(seen), "whole" to words(whole), "turns" to JsonArray(nears), "states" to words(PlayState.entries)))
    }

    // ---- chessy-gifts -------------------------------------------------------------------------------------------------

    private fun item(i: GiftItem) = i.run { "$id|$kind|$weight|$passcode|$tier|${held(many(name, description, give, words))}" }
    private fun card(id: Int, name: String, archetype: String?, race: String? = "Cyberse", type: String = "Link Effect Monster") = Card(CardId(id), name, type, "link", "", race = race, archetype = archetype)

    private fun gifts(): List<ParityCase> = buildList {
        add(case("its numbers", "constants", expect = GiftCatalog.run {
            said("UNOWNED" to UNOWNED, "none of nothing" to GiftCollection.Progress(0, 0, emptyMap(), 0).share, "TIER_WEIGHT" to words(TIER_WEIGHT), "TIER_NAME" to words(TIER_NAME), "kinds" to words(GiftKind.entries.map { "$it|${it.title}|${KIND_WEIGHT[it]}|${GiftMeshes.size(it)}" }), "all" to words(GiftCatalog().all.map(::item)), "byId" to words((gift + "").map { GiftCatalog().byId(it)?.id }))
        }))
        // cards by archetype, by name, twice, with a kind that says its race already; a part of a name is asked by its place in the port's own list
        val pool = listOf(
            listOf("900000001", "Pale Conjurer", "maliss", "Cyberse", "Link Effect Monster"), listOf("900000002", "Maliss of the Tests", "-", " ", "Normal Trap"), listOf("900000003", "Ember Fox Duet", "Ember", "Beast", "Effect Monster"), listOf("900000004", "Pale Conjurer", "Maliss", "Cyberse", "Effect Monster"),
            listOf("900000005", "Aged Conjurer", "MALISS", "Continuous", "Continuous Trap"), listOf("900000006", "maliss in small letters", "-", "-", "Spell"), listOf("900000007", "\u00c9mbre Maliss", "Mali\u017f\u017f", "-", "Spell"), listOf("900000008", "Zed", "Maliss ", "-", "Spell"), listOf("900000009", "Malis in Bloom", "-", "-", "Spell"), listOf("900000010", "Maliss Left Blank", "-", " ", "Trap"), listOf("900000011", "Maliss of Nothing", "-", "", "Trap"),
        )
        fun poolOf(xs: List<List<String>>) = xs.map { (id, name, arch, race, type) -> card(id.toInt(), name, arch.takeIf { it != "-" }, race.takeIf { it != "-" }, type) }
        add(case("cards from a pool", "cards", "pool" to steps(pool), expect = said("cards" to words(GiftCatalog.cards(poolOf(pool)).map(::item)), "all" to words(GiftCatalog(GiftCatalog.cards(poolOf(pool))).all.map { it.id }))))
        val parts = listOf("Chessy Cat", "Dormouse", "White Rabbit", "March Hare", "White Binder", "Red Ransom", "Hearts Crypter", "Underground", "<C>", "nothing", "Chessy Cap")
        val asked = parts.indices.flatMap { p -> (0..3).map { listOf("$p", "$it") } }
        add(case("what she says of a card", "line", "asked" to steps(asked), expect = words(asked.map { (p, k) -> held(GiftCatalog.cardLine("A pale ${parts[p.toInt()]} of tests", k.toInt())) + " " + GiftCatalog.cardItem(1, "A pale ${parts[p.toInt()]}", "Spell", null, k.toInt()).weight })))
        for (run in 1..6) {
            val own = if (run % 2 == 0) emptyList() else GiftCatalog.cards(poolOf(pool))
            val catalog = GiftCatalog(own)
            val random = DuelRandom.forEntry(run.toLong(), 0)
            var kept = GiftCollection()
            val rolls = 160
            add(case("what comes, run $run", "roll", "pool" to steps(if (run % 2 == 0) emptyList() else pool), "seed" to JsonPrimitive("$run"), "rolls" to JsonPrimitive("$rolls"), expect = words((1..rolls).map {
                val g = catalog.roll(random, kept::owned)
                kept = kept.record(g.id)
                val p = kept.progress(catalog)
                "${g.id} ${kept.times(g.id)} ${p.have} ${p.of} ${p.received} ${p.share} ${p.perKind.values}"
            } + "${kept.counts}")))
        }
        // what is stored: read as Kotlin reads the settings it is a part of, made safe, added to, and written again
        val stored = listOf(
            "{}", """{"chessyGifts":{}}""", """{"chessyGifts":{"heart":2,"note:petting":1,"card:900000001":3}}""", """{"chessyGifts":{"heart":0,"":4," ":1,"\u00a0":2,"photo":-1,"cupcake":2147483647}}""", """{"chessyGifts":{"heart":1,"heart":5,"photo":"2"}}""", """{"chessyGifts":{"heart":1.5}}""", """{"chessyGifts":null}""", """{"chessyGifts":[1]}""",
        )
        val empty = GiftCatalog()
        val lenient = Json { ignoreUnknownKeys = true }
        (stored + ParityStir.documents("chessy-gifts", stored.drop(2))).forEachIndexed { i, text ->
            add(case("a kept collection ${i + 1}", "kept", "text" to JsonPrimitive(text), expect = try {
                val raw = lenient.decodeFromString(AiPrefs.serializer(), text).chessyGifts
                val c = GiftCollection(GiftCollection.sanitised(raw))
                val more = c.record("heart").record("later")
                said("safe" to "${c.counts}", "more" to "${more.counts}", "owned" to words(listOf("heart", "", "photo", "none").map { "${c.owned(it)} ${c.times(it)}" }), "progress" to c.progress(empty).run { "$have $of $perKind $received $share" }, "written" to Json.encodeToString(AiPrefs.serializer(), AiPrefs(chessyGifts = more.counts)))
            } catch (e: SerializationException) { JsonPrimitive("threw") } catch (e: IllegalArgumentException) { JsonPrimitive("threw") }))
        }
        val models: List<Pair<String, GiftModel>> = GiftKind.entries.map { it.name to GiftMeshes.of(it) } + listOf("BOX" to GiftMeshes.box, "CHEST" to GiftMeshes.chest)
        for ((name, m) in models) {
            fun p(v: V3) = listOf(v.x, v.y, v.z)
            m.parts.forEachIndexed { i, part ->
                add(case("the solid ${name.lowercase()}, part ${i + 1}", "solid", "solid" to JsonPrimitive(name), "part" to JsonPrimitive("$i"), expect = said(
                    "points" to near(part.v.flatMap(::p)), "faces" to words(part.faces.map { "${it.idx.toList()} ${it.mat} ${it.tex}" }), "corners" to near(part.corners.flatMap(::p)), "volume" to near(GiftMeshes.volume(part)),
                    "normals" to near(part.faces.flatMapIndexed { k, f -> if (k % 7 == 0 || part.faces.size < 30) p(part.normal(f)) + p(part.centroid(f)) else emptyList() }), "all" to near(m.corners.flatMap(::p)),
                )))
            }
        }
        add(case("a heart's outline", "outline", "n" to words(listOf(28, 12, 5)), expect = JsonArray(listOf(28, 12, 5).map { n -> near(GiftMeshes.heartOutline(n).flatMap { listOf(it.first, it.second) }) })))
    }
}

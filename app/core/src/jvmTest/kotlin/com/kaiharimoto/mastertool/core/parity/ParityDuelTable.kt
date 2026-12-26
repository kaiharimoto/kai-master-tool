package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DeckPart
import com.kaiharimoto.mastertool.core.duel.DropSpot
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelDrop
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.replay.Past
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.layout.CardFrame
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.layout.DuelFrames
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.DuelSpot
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.Ask
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.atTable
import com.kaiharimoto.mastertool.core.parity.ParityTables.uid
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/*
 * The duel's table as it stands on the screen (R7.3c): where everything sits, where each card is drawn, what the arrow
 * keys walk and what letting a carried card go would do. A line asked is words with spaces between, and so is an answer;
 * a float is written as Kotlin writes it.
 */
internal object ParityDuelTable {
    fun lanes(): List<ParityLane> = listOf(layout(), frames(), focus(), drop(), past())

    private val T = ParityTables

    // ---- the words both sides read ----------------------------------------------------------------------------------

    private fun rect(s: Slot?): String = if (s == null) "-" else "${s.left} ${s.top} ${s.width} ${s.height}"

    private fun spotWord(s: DuelSpot?): String = when (s) {
        null -> "-"
        is DuelSpot.Zone -> ParityDuel.placeWord(s.zone)
        is DuelSpot.Pile -> "pile ${s.seat} ${s.kind}"
        is DuelSpot.Hand -> "hand ${s.seat}"
        DuelSpot.Chain -> "chain"
    }

    /** A window: its size, both sides or one, what it runs on, the seat at the bottom, the rails wanted. */
    private data class Window(val w: Float, val h: Float, val two: Boolean = true, val form: FormFactor = FormFactor.DESK, val bottom: Int = 0, val rails: Boolean = true, val column: Boolean = false) {
        val words get() = "$w $h $two $form $bottom $rails" + if (column) " true" else ""
        fun solve(): DuelLayout = DuelLayouter.solve(w, h, two, form, bottom, rails, column)
    }

    private fun words(v: JsonElement): List<String> = v.jsonPrimitive.content.split(" ")

    private fun windowOf(p: List<String>) = Window(p[0].toFloat(), p[1].toFloat(), p[2].toBoolean(), FormFactor.valueOf(p[3]), p[4].toInt(), p[5].toBoolean(), p.getOrNull(6).toBoolean())

    // ---- duel-layout --------------------------------------------------------------------------------------------------

    /** Where a pointer is put on a layout: the middle and an edge of every spot, the lanes beside, and a sweep of the window. */
    private fun points(l: DuelLayout): List<Pair<Float, Float>> =
        l.spots.values.flatMap { s -> listOf(s.centerX to s.centerY, s.left to s.top, s.right + l.gap * 0.4f to s.centerY, s.right + l.gap * 0.5f to s.bottom + l.gap * 0.5f, s.centerX to s.top - l.gap * 0.45f) } +
            (0..6).flatMap { x -> (0..6).map { y -> l.width * x / 6f to l.height * y / 6f } }

    private fun solved(w: Window): JsonObject {
        val l = w.solve()
        return buildJsonObject {
            put("card", "${l.width} ${l.height} ${l.card} ${l.cardHeight} ${l.gap} ${l.farScale} ${l.handCard} ${l.farHandCard}")
            put("flags", "${l.logInInspector} ${l.drawers} ${l.farHandFolded} ${l.bottom} ${l.twoSided} ${l.fits} ${l.phasesCompact} ${l.near} ${l.far} ${l.cardFor(0)} ${l.cardFor(1)}")
            put("rects", listOf(l.score[0], l.score[1], l.turn, l.phases, l.field, l.inspector, l.log).joinToString(";") { rect(it) })
            put("spots", l.spots.entries.joinToString(";") { "${spotWord(it.key)} ${rect(it.value)}" })
            put("phases", l.phaseBoxes().joinToString(";") { "${it.kind} ${it.phase} ${rect(it.slot)}" })
            put("asked", listOf(l.zone(T.zone(1, ZoneKind.EMZ, 1)), l.zone(T.zone(1, ZoneKind.MONSTER, 2)), l.zone(T.zone(0, ZoneKind.SPELL, 5)), l.pile(0, PileKind.HAND), l.pile(1, PileKind.HAND), l.pile(1, PileKind.GY), l[DuelSpot.Chain]).joinToString(";") { rect(it) })
            put("at", points(l).joinToString(";") { (x, y) -> spotWord(l.spotAt(x, y)) })
            put("words", (l.spots.values + listOfNotNull(l.score[0], l.score[1])).joinToString(";") { s ->
                val held = Slot(s.centerX - l.card * 0.25f, s.centerY - l.cardHeight * 0.75f, l.card, l.cardHeight)
                rect(l.dropWords(s, 90f, 19f, held, s.centerX, s.centerY)) + " " + rect(l.dropWords(s, 90f, 19f, null, 0f, 0f))
            })
            put("over", listOf(l.overTable(300f), l.overTable(Float.MAX_VALUE), l.overTable(120f, 30f)).joinToString(";", "${l.logPlace};") { (left, wide) -> "$left $wide" })
        }
    }

    private fun windows(name: String, list: List<Window>) = ParityCase(
        name,
        buildJsonObject { put("op", "windows"); put("windows", T.words(list.map { it.words })) },
        JsonArray(list.map(::solved)),
    )

    /** A card's size where the rows, and where the columns, are just short of it, at it and past it. */
    private fun near(at: Float) = listOf(at - 40f, at - 1f, at - 0.05f, at, at + 0.05f, at + 1f, at + 90f)

    private fun layout(): ParityLane {
        val desk = listOf(Window(1920f, 1080f), Window(1920f, 1080f, two = false), Window(1600f, 940f, bottom = 1), Window(1280f, 720f), Window(1024f, 640f), Window(2560f, 1440f), Window(3840f, 2100f), Window(3840f, 1000f, rails = false), Window(1920.5f, 1032.25f))
        val short = listOf(560f, 540f, 520f, 500f, 480f, 460f, 440f, 420f, 400f, 380f, 330f, 260f, 90f).flatMap { listOf(Window(1500f, it), Window(1500f, it, two = false, bottom = 1)) }
        val narrow = listOf(1400f, 1320f, 1250f, 1180f, 1100f, 1010f, 919f, 912f, 905f, 900f, 700f, 540f, 400f, 320f, 120f).flatMap { listOf(Window(it, 800f), Window(it, 700f, two = false)) }
        val tablets = listOf(Window(1280f, 800f, form = FormFactor.TABLET), Window(800f, 1280f, form = FormFactor.TABLET), Window(1280f, 740f, two = false, form = FormFactor.TABLET, bottom = 1), Window(1920f, 1200f, form = FormFactor.TABLET))
        val phones = listOf(Window(411f, 830f, form = FormFactor.PHONE), Window(411f, 830f, two = false, form = FormFactor.PHONE), Window(360f, 640f, form = FormFactor.PHONE), Window(850f, 380f, form = FormFactor.PHONE), Window(850f, 380f, two = false, form = FormFactor.PHONE), Window(914f, 411f, form = FormFactor.PHONE, bottom = 1), Window(915f, 1200f, form = FormFactor.PHONE), Window(850f, 320f, form = FormFactor.PHONE), Window(640f, 290f, form = FormFactor.PHONE, bottom = 1))
        val columns = listOf(584f to 360f, 568f to 320f, 684f to 360f, 740f to 360f, 858f to 384f, 360f to 640f, 411f to 830f, 360f to 360f)
            .flatMap { (w, h) -> listOf(true, false).flatMap { two -> listOf(Window(w, h, two, FormFactor.PHONE, column = true), Window(w, h, two, FormFactor.PHONE, bottom = 1, rails = false, column = true)) } }
        val edges = near(1688f).map { Window(it, 1080f) } + near(1416f).map { Window(it, 1080f) } + near(1230.4f).map { Window(1700f, it, two = false) } + near(560f).map { Window(1700f, it) }
        val sizes = listOf(0f, 20f, 34f, 40f, 60f, 95.5f, 100f, 132f, 139.9f, 140.1f, 150f, 260f)
        return ParityLane(
            "duel-layout",
            "DuelLayouter.solve, gapFor, scoreFor, scoreHeightFor, turnHeightFor, capFor and its constants; DuelLayout get, zone, pile, cardFor, spotAt, phasesCompact, phaseBoxes, logPlace, overTable, dropWords; Slot contains, inflated, centerY",
            listOf(
                ParityCase(
                    "the bands a card's width makes",
                    buildJsonObject { put("op", "bands"); put("cards", T.words(sizes.map { "$it" })) },
                    buildJsonObject {
                        put("bands", T.words(sizes.map { "${DuelLayouter.gapFor(it)} ${DuelLayouter.scoreFor(it)} ${DuelLayouter.scoreHeightFor(it)} ${DuelLayouter.turnHeightFor(it)}" }))
                        put("caps", FormFactor.entries.joinToString(" ") { "$it ${DuelLayouter.capFor(it)}" })
                        put("constants", with(DuelLayouter) { listOf(CARD_RATIO, MIN_CARD, CAP_DESK, CAP_TABLET, CAP_PHONE, INSPECTOR_MIN, INSPECTOR_MAX, LOG_MIN, LOG_MAX, FAR_SHRUNK, PHASE_MIN, PHASE_SPACING, PHASES_FULL, HAND_SCALE, HAND_CUT, DROP_WORDS, FINGER) }.joinToString(" "))
                    },
                ),
                windows("a desktop's windows", desk), windows("windows growing short", short), windows("windows growing narrow", narrow),
                windows("tablets", tablets), windows("phones", phones), windows("a column asked for", columns), windows("either side of a rail and of the cap", edges),
            ) + ParityStir.made("duel-layout", 4) { i, r -> listOf(windows("random windows $i", List(6) { window(r) })) },
        )
    }

    private fun window(r: SplitMix): Window {
        val form = FormFactor.entries[r.below(FormFactor.entries.size)]
        fun side(low: Int, high: Int) = r.between(low, high) + r.below(8) / 8f
        return Window(if (r.below(3) == 0) side(300, 900) else side(900, 2600), if (r.below(3) == 0) side(300, 700) else side(600, 1500), r.below(3) > 0, form, r.below(2), r.below(5) > 0)
    }

    // ---- duel-frames --------------------------------------------------------------------------------------------------

    private fun pileOf(word: String): Pair<Int, PileKind>? = if (word == "-") null else word.substringBefore('/').toInt() to PileKind.valueOf(word.substringAfter('/'))

    private fun seats(word: String): Set<Int> = if (word == "-") emptySet() else word.split(",").map { it.toInt() }.toSet()

    private fun intOr(word: String): Int? = if (word == "-") null else word.toInt()

    /** What a table is drawn through: the seats looking, the open pile, facing, its first row, the notation's seat, the card in hand. */
    private data class Look(val viewers: String = "0", val strip: String = "-", val facing: Boolean = false, val row: Int = 0, val viewer: String = "-", val riffle: String = "-") {
        val words get() = "$viewers $strip $facing $row $viewer $riffle"
    }

    private fun framed(f: CardFrame) = "${f.uid} ${f.x} ${f.y} ${f.w} ${f.h} ${f.rotation} ${f.look} ${f.z} ${if (f.shown) 1 else 0} ${if (f.inStrip) 1 else 0}"

    private fun drawn(s: DuelState, l: DuelLayout, p: List<String>, secret: Long): List<CardFrame> =
        DuelFrames.of(s, l, seats(p[0]), pileOf(p[1]), p[2].toBoolean(), p[3].toInt(), secret, intOr(p[4]), intOr(p[5]))

    private fun framesAsked(secret: Long, seat: Int, lines: List<String>) = Ask("frames", seat, lines.map { JsonPrimitive(it) }) { s, line ->
        val p = words(line)
        val l = windowOf(p).solve()
        val f = drawn(s, l, p.drop(6), secret)
        val hand = s.seats[seat].hand
        val shown = f.filter { it.shown }
        val over = shown.flatMap { listOf(it.centerX to it.centerY, it.x + it.w * 0.1f to it.y + it.h * 0.1f, it.centerX + it.h * 0.49f to it.centerY, it.x to it.y) } + (0..5).flatMap { x -> (0..5).map { y -> l.width * x / 5f to l.height * y / 5f } }
        buildJsonObject {
            put("cards", f.joinToString(";") { framed(it) })
            put("hit", over.joinToString(" ") { (x, y) -> DuelFrames.hit(f, x, y)?.uid?.toString() ?: "-" })
            put("index", (0..20).joinToString(" ") { "${DuelFrames.handIndex(f, hand, l.width * it / 20f)}" })
        }
    }

    private fun loose(): ParityCase {
        val counts = listOf(0, 1, 2, 5, 6, 9, 15, 23, 41, 60)
        val list = listOf(Window(1920f, 1080f), Window(1280f, 640f), Window(411f, 830f, form = FormFactor.PHONE), Window(850f, 380f, form = FormFactor.PHONE), Window(1000f, 200f))
        val band = Slot(10f, 20f, 600f, 150f)
        val held = counts.flatMap { n -> listOf("$n - false", "$n 0 false", "$n ${n / 2} false", "$n ${n / 2} true", "$n ${maxOf(0, n - 1)} true") }
        return ParityCase(
            "an open pile, a fan and a hand held",
            buildJsonObject { put("op", "loose"); put("counts", T.ints(counts)); put("windows", T.words(list.map { it.words })); put("band", rect(band)); put("held", T.words(held)) },
            buildJsonObject {
                put("strips", JsonArray(list.map { w ->
                    val l = w.solve()
                    T.words(counts.map { n ->
                        val g = DuelFrames.stripGrid(n, l)
                        "${g.card} ${g.perRow} ${g.rows} ${g.visibleRows} ${g.rowStep} ${g.scrolls};${rect(g.area)};${rect(DuelFrames.stripBand(l, n))};${g.cells.joinToString(";") { rect(it) }}"
                    })
                }))
                put("fans", T.words(counts.flatMap { n -> listOf(40f, 96f, 104f).map { w -> DuelFrames.fan(n, band, w).joinToString(";") { rect(it) } } }))
                put("held", T.words(held.map { h -> h.split(" ").let { (n, at, top) -> DuelFrames.held(n.toInt(), band, 90f, intOr(at), top.toBoolean()).joinToString(";") { (s, z) -> "${rect(s)} $z" } } }))
                put("constants", with(DuelFrames) { listOf(Z_MATERIAL, Z_FIELD, Z_PILE, Z_PILE_HIDDEN, Z_CHAIN, Z_HAND, Z_STRIP, STRIP_MIN, STRIP_SHOWN, STRIP_HEAD, OVERLAP, PART) }.joinToString(" "))
            },
        )
    }

    private val deskW = Window(1700f, 960f)
    private val low = Window(1500f, 440f)

    private fun frames(): ParityLane {
        // Five materials under a monster lying in Defense Position: three of them peek out, and none lies with it.
        val stacked = T.bare.plus(
            "a monster in Defense Position with five under it", DuelAction.Move(uid(0, 0), T.zone(0, ZoneKind.MONSTER, 1), CardPosition.FACE_UP_DEF),
            *(1..5).map { DuelAction.Move(uid(0, it), Place.Under(uid(0, 0))) }.toTypedArray(),
        )
        val whole = ParityTables.Table("a Deck of sixty laid open", T.header().seats[0].main.let { some -> T.header(main = List(60) { some[it % some.size] }) }, emptyList())
        fun at(t: ParityTables.Table, seat: Int, vararg looks: Pair<Window, Look>) = atTable(t.name, t, listOf(framesAsked(t.secret, seat, looks.map { (w, l) -> "${w.words} ${l.words}" })))
        return ParityLane(
            "duel-frames",
            "DuelFrames.of, stripGrid, stripBand, fan, held, handIndex, hit and its constants; CardFrame.contains",
            listOf(loose()) + listOf(
                at(T.main, 0, deskW to Look(), deskW to Look("0,1", viewer = "0"), deskW to Look(facing = true, riffle = "${uid(0, 1)}"), deskW.copy(bottom = 1) to Look("1", facing = true, viewer = "1")),
                at(T.leak, 1, deskW to Look(viewer = "0"), deskW to Look("1"), deskW to Look("-"), deskW to Look("0", "0/DECK"), deskW to Look("1", "0/BANISHED"), deskW to Look("0", "0/BANISHED"), deskW to Look("0,1", "1/EXTRA")),
                at(T.crowd, 0, deskW to Look(facing = true), deskW to Look("0", "0/GY", facing = true, riffle = "4"), low to Look(), low to Look("0,1", "0/DECK", row = 1, viewer = "0"), deskW.copy(two = false) to Look(riffle = "9999")),
                at(T.crowd.with("crowded, on a short window", 3L), 1, low to Look("1", "0/DECK", row = 9), low.copy(h = 300f) to Look("0", "0/DECK", row = -3)),
                at(T.crowd.with("crowded, a long pile on a small screen", 5L), 0, Window(420f, 300f, form = FormFactor.PHONE) to Look("0", "0/DECK", row = 9), Window(420f, 300f, form = FormFactor.PHONE) to Look("0", "0/DECK", row = 2)),
                at(stacked, 0, deskW to Look("0"), deskW.copy(bottom = 1) to Look("0,1", facing = true)),
                at(T.solo, 0, deskW.copy(two = false) to Look("0,1"), deskW.copy(two = false, bottom = 1) to Look("0,1", viewer = "1"), Window(411f, 830f, false, FormFactor.PHONE) to Look("0,1", "0/EXTRA")),
                at(T.opening, 0, deskW to Look("0,1", viewer = "0"), deskW to Look("0")),
                at(T.full, 0, deskW to Look("0"), deskW to Look("0", "0/EXTRA")),
                at(T.workedChain, 0, deskW to Look("0", viewer = "0"), deskW to Look("1", viewer = "1", riffle = "${uid(1, 0)}")),
                at(T.emptied, 0, deskW to Look("0", "0/DECK"), deskW to Look("0", "1/HAND")),
                // Sixty cards in seven rows, scrolled past two of them: the second row's do not wait where they stood.
                at(whole, 0, Window(850f, 380f, form = FormFactor.PHONE) to Look("0", "0/DECK", row = 2), Window(1000f, 200f) to Look("0", "0/DECK", row = 9)),
            ) + ParityStir.made("duel-frames", 3) { i, r ->
                val t = wandering(r, "random table $i")
                val cards = t.state.cards.keys.toList()
                listOf(at(t, r.below(2), *Array(3) { window(r) to look(r, cards) }))
            },
        )
    }

    private fun look(r: SplitMix, cards: List<Int>): Look {
        fun <X> pick(list: List<X>) = list[r.below(list.size)]
        return Look(
            pick(listOf("0", "1", "0,1", "-")), if (r.below(2) == 0) "-" else "${r.below(2)}/${pick(PileKind.entries)}", r.below(2) == 0,
            pick(listOf(0, 0, 1, 2, 5)), pick(listOf("-", "0", "1")), if (r.below(2) == 0) "-" else "${pick(cards)}",
        )
    }

    /** A table like none written: one of the tables with moves nobody would make on it, the refused ones left out. */
    fun wandering(r: SplitMix, name: String): ParityTables.Table {
        fun <X> pick(list: List<X>) = list[r.below(list.size)]
        val from = pick(listOf(T.main, T.leak, T.crowd, T.worked, T.workedChain, T.hands, T.battle, T.leakTheirs, T.solo, T.full, T.bare))
        var s = from.state
        val more = ArrayList<DuelAction>()
        repeat(4 + r.below(20)) {
            val u = pick(s.cards.keys.toList())
            val to = when (r.below(5)) {
                0, 1 -> pick(ZoneKind.entries).let { k -> T.zone(r.below(2), k, if (k == ZoneKind.FIELD) 0 else if (k == ZoneKind.EMZ) r.below(2) else r.below(5)) }
                2, 3 -> Place.Pile(r.below(2), pick(PileKind.entries), pick(listOf(null, 0, -1, 1)))
                else -> Place.Under(pick(s.cards.keys.toList()))
            }
            val a = if (r.below(12) == 0) DuelAction.ChainAdd(r.below(2), u) else DuelAction.Move(u, to, pick(CardPosition.entries), pick(listOf(null, "set", "place")), over = r.below(6) == 0)
            val made = runCatching { DuelRules.apply(s, a, null) }.getOrNull() as? Outcome.Ok ?: return@repeat
            s = made.state
            more += a
        }
        return ParityTables.Table(name, from.header, from.setup + more, r.next())
    }

    // ---- duel-focus ---------------------------------------------------------------------------------------------------

    private fun slotWord(s: DuelFocus.Slot?): String = when (s) {
        null -> "-"
        is DuelFocus.Slot.Zone -> "zone/${s.place.seat}/${s.place.kind}/${s.place.index}"
        is DuelFocus.Slot.Pile -> "pile/${s.seat}/${s.kind}"
        is DuelFocus.Slot.HandCard -> "hand/${s.seat}/${s.index}"
        is DuelFocus.Slot.PileCard -> "open/${s.seat}/${s.kind}/${s.index}"
        is DuelFocus.Slot.Link -> "link/${s.index}"
    }

    private fun slotOf(word: String): DuelFocus.Slot? {
        val p = word.split("/")
        return when (p[0]) {
            "-" -> null
            "zone" -> DuelFocus.Slot.Zone(T.zone(p[1].toInt(), ZoneKind.valueOf(p[2]), p[3].toInt()))
            "pile" -> DuelFocus.Slot.Pile(p[1].toInt(), PileKind.valueOf(p[2]))
            "hand" -> DuelFocus.Slot.HandCard(p[1].toInt(), p[2].toInt())
            "open" -> DuelFocus.Slot.PileCard(p[1].toInt(), PileKind.valueOf(p[2]), p[3].toInt())
            else -> DuelFocus.Slot.Link(p[1].toInt())
        }
    }

    /** A shape in words: both sides, the far hand, the far side's scale, the cards of an open pile's row. */
    private fun shapeOf(p: List<String>) = DuelFocus.Shape(p[0].toBoolean(), p[1].toBoolean(), p[2].toFloat(), p[3].toInt())

    private fun everySlot(s: DuelState): List<DuelFocus.Slot?> = buildList {
        add(null)
        for (seat in 0..1) {
            for (k in listOf(ZoneKind.MONSTER, ZoneKind.SPELL)) for (i in 0..4) add(DuelFocus.zone(seat, k, i))
            add(DuelFocus.zone(seat, ZoneKind.FIELD))
            for (k in PileKind.entries) if (k != PileKind.HAND) {
                add(DuelFocus.Slot.Pile(seat, k))
                for (i in listOf(-2, 0, 1, 3, 4, 7, 40)) add(DuelFocus.Slot.PileCard(seat, k, i))
            }
            for (i in listOf(-1) + s.seats[seat].hand.indices + 9) add(DuelFocus.Slot.HandCard(seat, i))
        }
        add(DuelFocus.zone(1, ZoneKind.EMZ, 0)); add(DuelFocus.zone(1, ZoneKind.EMZ, 1)); add(DuelFocus.zone(0, ZoneKind.MONSTER, 7))
        for (i in listOf(-1) + s.chain.indices + 12) add(DuelFocus.Slot.Link(i))
    }

    /** The grid, and from every slot: a step each way, its row's ends, what it settles to, its card and its coordinate. */
    private fun walked(t: ParityTables.Table, viewer: Int, shapes: List<String>, eyes: String) = Ask("walk", viewer, shapes.map { JsonPrimitive("$it $eyes") }) { s, line ->
        val p = words(line)
        val shape = shapeOf(p)
        val sees = DuelFocus.Eyes(seats(p[4]), t.secret, intOr(p[5]))
        fun said(f: () -> String): String = runCatching(f).getOrElse { "throws" }
        buildJsonObject {
            put("rows", DuelFocus.rows(s, viewer, shape).joinToString(";") { row -> row.joinToString(" ") { "${slotWord(it.slot)}@${it.column}" } })
            put("cells", DuelFocus.cells(s, viewer, shape).joinToString(" ") { "${it.row}" })
            put("home", slotWord(DuelFocus.home(s, viewer)))
            put("from", T.words(everySlot(s).map { f ->
                val steps = DuelFocus.Dir.entries.joinToString(" ") { d -> said { slotWord(DuelFocus.step(f, d, s, viewer, shape)) } }
                val ends = said { slotWord(DuelFocus.rowStart(f, s, viewer, shape)) } + " " + said { slotWord(DuelFocus.rowEnd(f, s, viewer, shape)) }
                if (f == null) "- $steps $ends" else "${slotWord(f)} $steps $ends ${said { slotWord(DuelFocus.settle(f, s, viewer, shape)) }} ${said { "${DuelFocus.uidAt(s, f, sees)}" }} ${DuelFocus.label(f, viewer)}"
            }))
        }
    }

    /** Where every card stands, with a pile open or none, and where the focus goes when it was on it. */
    private fun followed(t: ParityTables.Table, viewer: Int, lines: List<String>) = Ask("follow", viewer, lines.map { JsonPrimitive(it) }) { s, line ->
        val p = words(line)
        val shape = shapeOf(p)
        val sees = DuelFocus.Eyes(seats(p[4]), t.secret, intOr(p[5]))
        val strip = pileOf(p[6])
        val at = slotOf(p[7])
        T.words((s.cards.keys + 9_999).map { u -> "$u ${slotWord(DuelFocus.slotOf(s, u, strip, sees))} ${slotWord(DuelFocus.follow(at, u, s, viewer, shape, strip, sees))}" } + "none ${slotWord(DuelFocus.follow(at, null, s, viewer, shape, strip, sees))}")
    }

    private fun hands(t: ParityTables.Table) = Ask("hands", 0, listOf("- -", "0 -", "1 -", "0,1 -", "- 0", "- 1", "0,1 1").map { JsonPrimitive(it) }) { s, line ->
        val p = words(line)
        T.words((0..1).map { seat -> DuelFocus.Eyes(seats(p[0]), t.secret, intOr(p[1])).hand(s, seat).joinToString(" ") })
    }

    private fun focus(): ParityLane {
        val whole = "true true 1.0 4"
        val folded = "true false 0.75 3"
        val near = "false true 1.0 1"
        fun every(t: ParityTables.Table) = atTable(
            t.name, t,
            listOf(
                walked(t, 0, listOf(whole, folded, near, "true true 0.75 0"), "- -"), walked(t, 1, listOf(whole), "1 -"), walked(t, 0, listOf(whole), "0,1 0"), hands(t),
                followed(t, 0, listOf("$whole 0 0 - zone/0/MONSTER/0", "$folded 0 - 0/GY hand/0/9", "$whole - - 1/DECK open/1/DECK/60")), followed(t, 1, listOf("$whole 1 1 - -", "$near 1 - - hand/1/2")),
            ),
        )
        return ParityLane(
            "duel-focus",
            "DuelFocus rows, cells, home, step, rowStart, rowEnd, settle, uidAt, slotOf, follow, label, pileWord, zone; Eyes.hand; Shape.of",
            listOf(
                ParityCase(
                    "a pile's word, and a layout's shape",
                    buildJsonObject { put("op", "shape"); put("windows", T.words(listOf(deskW, low, deskW.copy(two = false)).map { it.words })) },
                    buildJsonObject {
                        put("piles", T.words(PileKind.entries.map { DuelFocus.pileWord(it) }))
                        put("shapes", T.words(listOf(deskW, low, deskW.copy(two = false)).flatMap { w -> listOf(0, 6).map { n -> DuelFocus.Shape.of(w.solve(), n).let { "${it.twoSided} ${it.farHand} ${it.farScale} ${it.stripPerRow}" } } }))
                    },
                ),
            ) + listOf(T.main, T.leak, T.chain, T.crowd, T.solo, T.emptied, T.workedChain, T.opening).map(::every) + ParityStir.made("duel-focus", 5) { i, r -> listOf(every(wandering(r, "random table $i"))) },
        )
    }

    // ---- duel-drop ----------------------------------------------------------------------------------------------------

    private fun dropWord(d: DropSpot?): String = when (d) {
        null -> "-"
        is DropSpot.Zone -> "zone/${d.zone.seat}/${d.zone.kind}/${d.zone.index}"
        is DropSpot.Pile -> "pile/${d.seat}/${d.kind}/${d.part ?: "-"}"
        is DropSpot.Hand -> "hand/${d.seat}/${d.index}"
        DropSpot.Chain -> "chain"
        is DropSpot.Score -> "score/${d.seat}"
    }

    private fun dropOf(word: String): DropSpot? {
        val p = word.split("/")
        return when (p[0]) {
            "-" -> null
            "zone" -> DropSpot.Zone(T.zone(p[1].toInt(), ZoneKind.valueOf(p[2]), p[3].toInt()))
            "pile" -> DropSpot.Pile(p[1].toInt(), PileKind.valueOf(p[2]), if (p[3] == "-") null else DeckPart.valueOf(p[3]))
            "hand" -> DropSpot.Hand(p[1].toInt(), p[2].toInt())
            "chain" -> DropSpot.Chain
            else -> DropSpot.Score(p[1].toInt())
        }
    }

    /** Every spot a card can be over, and what is held with it. */
    private fun lines(s: DuelState): List<String> {
        val zones = (0..1).flatMap { seat -> listOf(0, 1, 2, 4).flatMap { i -> listOf(T.zone(seat, ZoneKind.MONSTER, i), T.zone(seat, ZoneKind.SPELL, i)) } + T.zone(seat, ZoneKind.FIELD) } + T.zone(0, ZoneKind.EMZ, 0) + T.zone(0, ZoneKind.EMZ, 1)
        val plain = listOf(null, DropSpot.Chain, DropSpot.Score(0), DropSpot.Score(1)) + zones.map { DropSpot.Zone(it) } +
            listOf(PileKind.GY, PileKind.BANISHED, PileKind.EXTRA, PileKind.HAND, PileKind.DECK).map { DropSpot.Pile(0, it) } + DropSpot.Pile(1, PileKind.GY) + DeckPart.entries.map { DropSpot.Pile(1, PileKind.DECK, it) } +
            (0..1).flatMap { seat -> listOf(0, 1, 2, s.seats[seat].hand.size).distinct().map { DropSpot.Hand(seat, it) } }
        val held = listOf(DropSpot.Zone(T.zone(0, ZoneKind.MONSTER, 3)), DropSpot.Zone(T.zone(0, ZoneKind.MONSTER, 0)), DropSpot.Zone(T.zone(0, ZoneKind.SPELL, 3)), DropSpot.Pile(0, PileKind.DECK), DropSpot.Pile(0, PileKind.BANISHED), DropSpot.Pile(0, PileKind.GY))
        return plain.map { "${dropWord(it)} false false -" } + held.map { "${dropWord(it)} true false -" } + "pile/0/DECK/- false true -" + "pile/0/DECK/- true true -" + "chain false false 0" + "chain false false 1" +
            listOf(DropSpot.Chain, DropSpot.Zone(T.zone(0, ZoneKind.SPELL, 0)), DropSpot.Zone(T.zone(1, ZoneKind.SPELL, 2)), DropSpot.Zone(T.zone(0, ZoneKind.MONSTER, 0)), DropSpot.Zone(T.zone(0, ZoneKind.MONSTER, 3)), DropSpot.Pile(0, PileKind.EXTRA), DropSpot.Pile(0, PileKind.DECK), DropSpot.Hand(0, 0)).map { "${dropWord(it)} false false - unseen" }
    }

    private fun dropped(cards: List<Int>, lines: List<String>) = Ask("drop", 0, cards.map { JsonPrimitive(it) }, buildJsonObject { put("over", T.words(lines)) }) { s, line ->
        ParityDuelText.packed(lines.map { asked ->
            val p = asked.split(" ")
            T.or {
                val i = DuelDrop.intent(s, line.jsonPrimitive.content.toInt(), dropOf(p[0]), T.catalog, p[1].toBoolean(), p[2].toBoolean(), intOr(p[3]), unseen = p.size > 4)
                if (i.none) JsonPrimitive(i.label) else buildJsonObject { put("says", i.label); put("do", T.actions(i.actions)) }
            }
        })
    }

    /** What marks a card for a drop: what it is, where it lies, whose it is, whether it attacks. One like one before is not asked again. */
    private fun sign(s: DuelState, u: Int): String {
        val c = s.cards.getValue(u)
        val i = T.pool[c.code]
        val at = when (val p = s.placeOf(u)) {
            is Place.Zone -> "${p.kind}"
            is Place.Pile -> "${p.kind} ${p.at == 0} ${p.seat == c.owner}"
            is Place.Under -> "under"
            else -> "gone"
        }
        return "${DuelVerbs.kindOf(c, T.catalog)} ${i?.pendulum} $at ${c.owner} ${c.controller == c.owner} ${c.pos} ${c.extraDeck} ${DuelVerbs.canAttack(s, c.controller, u)} ${c.under.isEmpty()}"
    }

    private fun drop(): ParityLane {
        val seen = HashSet<String>()
        fun some(t: ParityTables.Table, all: Boolean = false) = t.state.cards.keys.filter { seen.add(sign(t.state, it)) || all && it % 5 == 0 }
        val stolen = T.battle.plus(
            "a monster taken, and its owner's zones",
            DuelAction.Move(uid(1, 5), T.zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK), DuelAction.Move(uid(1, 6), T.zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF, "set"),
            DuelAction.Move(uid(0, 0), T.zone(0, ZoneKind.MONSTER, 1), CardPosition.FACE_DOWN_DEF, "set"),
        )
        val tables = listOf(T.hands, T.main, T.battle, stolen, T.crowd, T.leakBattle, T.worked, T.workedBattle, T.solo.plus("one player, in the Battle Phase", DuelAction.Phase(DuelPhase.BATTLE)), T.bare, T.stranger)
        val part = listOf(-1f, 0f, 33f, 33.4f, 66f, 66.7f, 99f)
        return ParityLane(
            "duel-drop",
            "DuelDrop.intent, zoneWords, NONE; DeckPart.at, label",
            listOf(
                ParityCase(
                    "a Deck's thirds, and a zone in words",
                    buildJsonObject { put("op", "parts"); put("at", T.words(part.map { "$it" })) },
                    buildJsonObject {
                        put("parts", T.words(part.flatMap { y -> listOf(DeckPart.at(y, 100f).label, DeckPart.at(y, 0f).label) }))
                        put("zones", T.words(ZoneKind.entries.map { DuelDrop.zoneWords(T.zone(1, it, 1)) }))
                        put("none", DuelDrop.NONE.none)
                    },
                ),
            ) + tables.map { t -> atTable(t.name, t, listOf(dropped(some(t) + if (t === T.hands) listOf(9_999) else emptyList(), lines(t.state)))) } +
                ParityStir.made("duel-drop", 4) { i, r -> wandering(r, "random table $i").let { t -> listOf(atTable(t.name, t, listOf(dropped(List(4) { t.state.cards.keys.toList()[r.below(t.state.cards.size)] }.distinct(), lines(t.state))))) } },
        )
    }

    // ---- duel-past ----------------------------------------------------------------------------------------------------

    private val hand0 = Place.Pile(0, PileKind.HAND)

    /** A duel two people have played for three turns: groups of several moves, draws, a pick, a shuffle, a token and a lock. */
    private fun gone(solo: Boolean = false): DuelGame {
        var g = DuelGame.start(T.header(solo = solo, hand = 5), at = 10L)
        fun go(seat: Int, vararg a: DuelAction, by: Provenance = Provenance(eyes = "all")) {
            val r = g.act(a.toList(), seat, at = 1_000L + g.cursor, by = by)
            check(r.problem == null) { "${r.problem}" }
            g = r.game
        }
        val mine = g.state.seats[0].hand
        go(0, DuelAction.Phase(DuelPhase.MAIN1))
        go(0, DuelAction.Move(mine[0], T.zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, "summon"), DuelAction.Draw(0, 2), DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER, 3)))
        go(0, DuelAction.Lock(0, "Fixtures only"), by = Provenance(by = Provenance.AI, aiSeat = 0, aiKnows = "self"))
        go(0, DuelAction.Shuffle(0))
        go(0, DuelAction.EndTurn)
        if (solo) return g
        go(1, DuelAction.Draw(1))
        go(1, DuelAction.Pick(0, Place.Pile(0, PileKind.GY), hand0), DuelAction.Chat(1, "Yours"))
        go(1, DuelAction.Pick(1, Place.Pile(1, PileKind.GY), Place.Pile(1, PileKind.HAND)))
        go(1, DuelAction.EndTurn)
        go(0, DuelAction.Draw(0))
        go(0, DuelAction.Pick(0, Place.Pile(0, PileKind.DECK, 0), among = g.state.seats[0].hand.take(3), n = 2))
        return g
    }

    /** What is put into a phase gone by, and what of it changes what came after. */
    private fun put(g: DuelGame): List<Pair<Int?, List<DuelAction>>> {
        val mine = g.stateAt(4).seats[0].hand
        val deck = g.stateAt(4).seats[0].deck
        val theirs = g.stateAt(4).seats[1].deck
        val held = g.stateAt(4).seats[1].hand
        return listOf(
            0 to listOf(DuelAction.Chat(0, "Wait")),
            0 to listOf(DuelAction.Move(mine.last(), T.zone(0, ZoneKind.SPELL, 1), CardPosition.FACE_DOWN_ATK, "set")),
            0 to listOf(DuelAction.Draw(0)),
            0 to listOf(DuelAction.Shuffle(0), DuelAction.Coin(0), DuelAction.Dice(1)),
            1 to listOf(DuelAction.Move(theirs.firstOrNull() ?: 9_997, Place.Pile(1, PileKind.GY))),
            0 to listOf(DuelAction.Move(deck.last(), hand0), DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER, 0)), DuelAction.Lock(0, "No more")),
            0 to listOf(DuelAction.Move(9_999, hand0)),
            1 to listOf(DuelAction.Move(held.lastOrNull() ?: 9_998, Place.Pile(1, PileKind.BANISHED))),
            null to listOf(DuelAction.Pick(0, Place.Pile(0, PileKind.BANISHED), hand0), DuelAction.Move(mine[1], Place.Pile(0, PileKind.GY))),
            0 to emptyList(),
        )
    }

    private fun pastCase(name: String, g: DuelGame, at: List<Int>, list: List<Pair<Int?, List<DuelAction>>>, by: Provenance?): ParityCase {
        val r = DuelRecord(g.header, g.entries, g.cursor)
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "past"); put("record", DuelCodec.encode(r)); put("at", T.ints(at))
                put("by", by?.let { DuelCodec.json.encodeToString(Provenance.serializer(), it) })
                put("put", JsonArray(list.map { (seat, a) -> buildJsonObject { put("seat", seat); put("actions", T.words(a.map { DuelCodec.json.encodeToString(DuelAction.serializer(), it) })) } }))
            },
            JsonArray(at.flatMap { k ->
                list.map { (seat, a) ->
                    val stamped = Past.stamp(g.header, g.played, k, a)
                    buildJsonObject {
                        put("stamped", T.actions(stamped))
                        put("redeals", T.or { JsonPrimitive(Past.redeals(g.header, g.played, k, stamped, seat)) })
                        // The log from the seam on: what was put in, and how what follows is numbered.
                        put("after", T.or {
                            val made = Replays.insert(r, k, stamped, seat, 77L, by)
                            JsonArray(listOf(JsonPrimitive("${made.cursor}")) + made.entries.drop(maxOf(0, k - 1)).map { ParityDuel.out(DuelCodec.json.parseToJsonElement(DuelCodec.json.encodeToString(DuelEntry.serializer(), it))) })
                        })
                    }
                }
            }),
        )
    }

    private fun past(): ParityLane {
        val g = gone()
        val alone = gone(solo = true)
        val dealt = DuelGame.start(T.header(solo = true, hand = 5), at = 10L)
        val tooMany = dealt.entries.last().copy(seat = 0, action = DuelAction.Draw(0, dealt.state.seats[0].deck.size + 1))
        val short = dealt.copy(entries = dealt.entries + tooMany, cursor = dealt.cursor + 1)
        return ParityLane(
            "duel-past",
            "Past.stamp, redeals; Replays.insert",
            listOf(
                pastCase("a move put in at every place of three turns", g, listOf(-1, 0, 3, 4, 5, 6, 7, 8, 9, g.entries.size - 1, g.entries.size, 99), put(g).take(3), Provenance(eyes = "seat")),
                pastCase("every move put in between two gestures, and inside one", g, listOf(4, 5, 8), put(g), Provenance(by = Provenance.AI, aiSeat = 1, aiKnows = "full")),
                pastCase("one player's", alone, listOf(4, 6), put(alone), null),
                // A draw of a card more than the Deck held changed nothing, so nothing was dealt by it, whatever it would deal now.
                pastCase("a draw the Deck was a card short of", short, listOf(dealt.cursor), listOf(0 to listOf(DuelAction.Move(dealt.state.seats[0].hand[0], Place.Pile(0, PileKind.DECK)))), null),
            ) + ParityStir.made("duel-past", 5) { i, r ->
                val from = wandering(r, "random table $i")
                val u = from.state.cards.keys.toList()
                val some = List(4) {
                    val seat = r.below(2)
                    seat to List(1 + r.below(3)) {
                        when (r.below(6)) {
                            0 -> DuelAction.Draw(r.below(2), r.below(3))
                            1 -> DuelAction.Shuffle(r.below(2), PileKind.entries[r.below(PileKind.entries.size)])
                            2 -> DuelAction.Pick(r.below(2), Place.Pile(r.below(2), PileKind.entries[r.below(PileKind.entries.size)]), Place.Pile(r.below(2), PileKind.HAND), n = 1 + r.below(2))
                            3 -> DuelAction.Token(r.below(2), T.zone(r.below(2), ZoneKind.MONSTER, r.below(5)))
                            else -> DuelAction.Move(u[r.below(u.size)], Place.Pile(r.below(2), PileKind.entries[r.below(PileKind.entries.size)]))
                        }
                    }
                }
                listOf(pastCase("random moves put in $i", g, List(3) { r.below(g.entries.size + 1) }, some, null))
            },
        )
    }
}

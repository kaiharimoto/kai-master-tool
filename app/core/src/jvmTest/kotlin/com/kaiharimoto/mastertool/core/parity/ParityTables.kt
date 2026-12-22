package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Lock
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * The tables the duel's words are asked on (R7.3a): a made-up pool whose names trip a first-word grammar, tables laid
 * from it by the duel's own actions, and one laid to leak. A case holds a table as its header and those actions.
 */
internal object ParityTables {
    /** A case of thousands of answers, each small part of it written as one value (`ParityEffects.packed`). */
    fun light(lanes: List<ParityLane>): List<ParityLane> = lanes.map { l ->
        ParityLane(l.name, l.kotlin, l.cases.map { ParityCase(it.name, it.input, ParityEffects.packed(it.expect), it.note) })
    }

    // ---- the pool -------------------------------------------------------------------------------------------------

    const val WYRM = 900_000_301
    const val MAGE = 900_000_302
    const val FLUFF = 900_000_303
    const val PLUMS = 900_000_304
    const val FENS = 900_000_305
    const val BLOOM = 900_000_306
    const val SNARE = 900_000_307
    const val ENGINE = 900_000_308
    const val FENNEL = 900_000_309
    const val MARROW = 900_000_310
    const val LANTERN = 900_000_311
    const val VESPER = 900_000_312
    const val CARTER = 900_000_313
    const val BLADES = 900_000_314
    const val DROLLOP = 900_000_315
    const val CAVERN = 900_000_316
    const val ANGLER = 900_000_317
    const val SQUARE = 900_000_318
    const val EMBLEM = 900_000_319
    const val RIDDLE = 900_000_320
    const val ENEMY = 900_000_321
    const val SCALE = 900_000_322
    const val HERALD = 900_000_323
    const val RUNNER = 900_000_324
    const val QUICK = 900_000_325
    const val DOTTED = 900_000_326
    const val HARNESS = 900_000_327
    const val WYRM_ART = 900_000_328
    const val GATE = 900_000_329
    const val ATTACKS = 900_000_330
    const val MILLS = 900_000_331
    const val LINKS = 900_000_332
    const val CHANCE = 900_000_333
    const val CUT = 900_000_334
    const val LOCKS = 900_000_335
    const val WOOL = 900_000_336
    const val TWICE = 900_000_337
    const val WREN = 900_000_338
    const val WREN_ALONE = 900_000_339
    const val PLAIN = 900_000_340
    const val VANE = 900_000_346
    const val UNKNOWN = 900_000_399

    val pool: Map<Int, DuelCardInfo> = mapOf(
        WYRM to DuelCardInfo("Blue-Iced White Wyrm", CardKind.MONSTER, atk = 3000, def = 2500),
        WYRM_ART to DuelCardInfo("Blue-Iced White Wyrm", CardKind.MONSTER, atk = 3000, def = 2500),
        MAGE to DuelCardInfo("Dusk Mage", CardKind.MONSTER, atk = 2500, def = 2100),
        FLUFF to DuelCardInfo("Fluffbit", CardKind.MONSTER, atk = 300, def = 200),
        PLUMS to DuelCardInfo("Pot of Plums", CardKind.SPELL, sub = "Normal"),
        FENS to DuelCardInfo("Mirror Fens", CardKind.TRAP, sub = "Normal"),
        BLOOM to DuelCardInfo("Ashen Bloom & Merry Thaw", CardKind.MONSTER, atk = 0, def = 1800, handCost = PileKind.GY),
        SNARE to DuelCardInfo("Snare-Eyed Ashen", CardKind.MONSTER, atk = 800, def = 1000),
        ENGINE to DuelCardInfo("Divine Engine AA-ZED - Far Thunder", CardKind.EXTRA_MONSTER, atk = 3000, def = 3000),
        FENNEL to DuelCardInfo("Battle Fennel", CardKind.MONSTER, atk = 0, def = 0),
        MARROW to DuelCardInfo("Draw Marrow", CardKind.SPELL, sub = "Normal"),
        LANTERN to DuelCardInfo("Dice Lantern", CardKind.MONSTER, atk = 200, def = 300),
        VESPER to DuelCardInfo("Effect Vesper", CardKind.MONSTER, atk = 0, def = 0, handCost = PileKind.GY),
        CARTER to DuelCardInfo("Token Carter", CardKind.MONSTER, atk = 2500, def = 0),
        BLADES to DuelCardInfo("Blades of Baffling Light", CardKind.SPELL, sub = "Normal"),
        DROLLOP to DuelCardInfo("Drollop & Lockwood", CardKind.MONSTER, atk = 0, def = 0, handCost = PileKind.BANISHED),
        CAVERN to DuelCardInfo("Gateway to Cavern", CardKind.FIELD_SPELL, sub = "Field"),
        ANGLER to DuelCardInfo("Chaos Angler", CardKind.EXTRA_MONSTER, link = true, atk = 3500),
        SQUARE to DuelCardInfo("Back to Square Nine", CardKind.SPELL, sub = "Normal"),
        EMBLEM to DuelCardInfo("Emblem Four", CardKind.SPELL, sub = "Continuous"),
        RIDDLE to DuelCardInfo("Endgame Riddle", CardKind.FIELD_SPELL, sub = "Field"),
        ENEMY to DuelCardInfo("Enemy Comptroller", CardKind.SPELL, sub = "Quick-Play"),
        SCALE to DuelCardInfo("Scale Piper", CardKind.MONSTER, pendulum = true, atk = 1200, def = 1300),
        HERALD to DuelCardInfo("Ashened Herald", CardKind.MONSTER, atk = 1500, def = null),
        RUNNER to DuelCardInfo("M3 Runner With 7 Laps", CardKind.MONSTER, atk = 1000, def = 1000),
        QUICK to DuelCardInfo("Counterfeit Quicksand", CardKind.TRAP, sub = "Counter"),
        DOTTED to DuelCardInfo("\u0130v\u00e9 Lamplight", CardKind.MONSTER, atk = 700, def = 700),
        HARNESS to DuelCardInfo("Harness of Wool", CardKind.SPELL, sub = "Equip"),
        GATE to DuelCardInfo("Pendant Gate", CardKind.EXTRA_MONSTER, pendulum = true, atk = 2200, def = 2300),
        // Names whose words the line reads as its own, and six that begin alike.
        ATTACKS to DuelCardInfo("Attack of Marrows", CardKind.MONSTER, atk = 2500, def = 1000),
        MILLS to DuelCardInfo("Mill Vesper", CardKind.MONSTER, atk = 100, def = 100),
        LINKS to DuelCardInfo("Link Fennel", CardKind.MONSTER, atk = 200, def = 200),
        CHANCE to DuelCardInfo("Random Plum", CardKind.SPELL, sub = "Normal"),
        CUT to DuelCardInfo("Shortcut Snare", CardKind.TRAP, sub = "Normal"),
        LOCKS to DuelCardInfo("Lock and Marrow", CardKind.SPELL, sub = "Normal"),
        WOOL to DuelCardInfo("Wool Set", CardKind.MONSTER, atk = 1500, def = 1500),
        TWICE to DuelCardInfo("Fen That Attacks Twice", CardKind.MONSTER, atk = 2500, def = 0),
        WREN to DuelCardInfo("Wren On Oars", CardKind.MONSTER, atk = 400, def = 400),
        WREN_ALONE to DuelCardInfo("Wren", CardKind.EXTRA_MONSTER, atk = 600, def = 400),
        VANE to DuelCardInfo("Effect Vane", CardKind.EXTRA_MONSTER, atk = 700, def = 400),
    ) + listOf("Moth", "Newt", "Olm", "Pike", "Quill", "Rook").mapIndexed { i, w -> PLAIN + i to DuelCardInfo("Plain $w", CardKind.MONSTER, atk = 10 * i, def = 0) }

    val catalog = DuelCatalog { pool[it] }

    fun catalogJson(of: Map<Int, DuelCardInfo> = pool): JsonObject = buildJsonObject {
        for ((code, info) in of) put(code.toString(), buildJsonObject {
            put("name", info.name); put("kind", info.kind.name)
            info.atk?.let { put("atk", it) }; info.def?.let { put("def", it) }
            info.sub?.let { put("sub", it) }
            if (info.link) put("link", true)
            if (info.pendulum) put("pendulum", true)
            info.handCost?.let { put("handCost", it.name) }
            info.level?.let { put("level", it) }; info.linkRating?.let { put("linkRating", it) }; info.scale?.let { put("scale", it) }
            if (info.xyz) put("xyz", true)
            info.attribute?.let { put("attribute", it) }; info.race?.let { put("race", it) }; info.typeLine?.let { put("typeLine", it) }
        })
    }

    // ---- a table --------------------------------------------------------------------------------------------------

    /** A table: the header it is dealt from and the actions made on it, by whoever made them. */
    class Table(val name: String, val header: DuelHeader, val setup: List<DuelAction>, val secret: Long = 0L) {
        val state: DuelState = setup.fold(DuelSetup.initial(header)) { s, a ->
            when (val r = DuelRules.apply(s, a, null)) {
                is Outcome.Ok -> r.state
                is Outcome.Refused -> error("$name: $a: ${r.reason}")
            }
        }

        fun plus(name: String, vararg more: DuelAction): Table = Table(name, header, setup + more, secret)

        fun with(name: String, secret: Long): Table = Table(name, header, setup, secret)

        /**
         * The same table with the cards [seat] cannot see dealt the other way about: each of them another of them, a Deck's
         * among that seat's own Deck and an Extra Deck's among its own, so every decklist stays as it was. What a seat is
         * told must not move between the two.
         */
        fun twin(seat: Int): Table {
            val hidden = state.cards.keys.filter { !DuelSight.sees(state, it, seat) && !state.cards.getValue(it).token }
            val next = hidden.groupBy { (it - 1) / DuelState.SEAT_UIDS to ((it - 1) % DuelState.SEAT_UIDS >= EXTRA) }.values
                .flatMap { some -> some.zip(some.map { state.cards.getValue(it).code }.reversed()) }.toMap()
            val seats = header.seats.mapIndexed { i, st ->
                val first = 1 + i * DuelState.SEAT_UIDS
                val all = (st.main + st.extra).mapIndexed { n, code -> next[first + n] ?: code }
                st.copy(main = all.take(st.main.size), extra = all.drop(st.main.size))
            }
            return Table("$name, dealt otherwise", header.copy(seats = seats), setup, secret)
        }

        fun json(into: kotlinx.serialization.json.JsonObjectBuilder) {
            into.put("header", DuelCodec.json.encodeToString(DuelHeader.serializer(), header))
            into.put("setup", buildJsonArray { setup.forEach { add(DuelCodec.json.encodeToString(DuelAction.serializer(), it)) } })
            into.put("secret", secret)
        }
    }

    private val NORTH = listOf(WYRM, WYRM, PLUMS, FENS, BLOOM, WYRM, WYRM_ART, SNARE, DROLLOP, FENNEL, MARROW, CAVERN, SCALE, SQUARE, EMBLEM, RUNNER)
    private val SOUTH = listOf(FLUFF, FLUFF, MAGE, BLOOM, FENS, MAGE, VESPER, LANTERN, ENEMY, HERALD, CARTER, RIDDLE, QUICK, DOTTED, BLADES, HARNESS)
    private val NORTH_EXTRA = listOf(ENGINE, ANGLER, GATE)
    private val SOUTH_EXTRA = listOf(ENGINE, GATE)

    /** Where the Extra Deck's cards begin among a seat's. */
    const val EXTRA = 16

    fun uid(seat: Int, n: Int) = 1 + n + seat * DuelState.SEAT_UIDS

    fun header(
        solo: Boolean = false, north: String = "North", south: String = "South", opening: Boolean = false, hand: Int = 0,
        main: List<Int> = NORTH, theirs: List<Int> = SOUTH, extra: List<Int> = NORTH_EXTRA,
    ) = DuelHeader(
        id = "made-up", seed = 11L,
        seats = listOf(SeatSetup(north, main = main, extra = extra), SeatSetup(south, main = theirs, extra = SOUTH_EXTRA)),
        solo = solo, openingRoll = opening, handSize = hand,
    )

    private fun hand(uid: Int, seat: Int = 0) = DuelAction.Move(uid, Place.Pile(seat, PileKind.HAND), how = "place")
    fun zone(seat: Int, kind: ZoneKind, index: Int = 0) = Place.Zone(seat, kind, index)
    private val ATK = CardPosition.FACE_UP_ATK
    private val DEF = CardPosition.FACE_UP_DEF
    private val SET = CardPosition.FACE_DOWN_ATK
    private val SET_DEF = CardPosition.FACE_DOWN_DEF

    /** Nothing shuffled, no hands: every card still in its Deck. */
    val bare = Table("bare", header(), emptyList())

    /**
     * North holds two Wyrms, Plums, Bloom and Fennel, with a Wyrm in M1 on a material and a counter, Fens set in S1, the
     * Engine in E1 and Drollop in the GY; South a Mage in M1, Fens set in S1, a Fluffbit in its GY and four in hand.
     */
    val main = Table(
        "main", header(),
        listOf(
            DuelAction.Draw(0, 5), DuelAction.Draw(1, 5),
            DuelAction.Move(uid(0, 9), Place.Pile(0, PileKind.HAND)),
            DuelAction.Move(uid(0, 5), zone(0, ZoneKind.MONSTER, 0), ATK, "normal"),
            DuelAction.Move(uid(0, 7), Place.Under(uid(0, 5)), how = "attach"),
            DuelAction.Counter(uid(0, 5), 1),
            DuelAction.Move(uid(0, 3), zone(0, ZoneKind.SPELL, 0), SET, "set"),
            DuelAction.Move(uid(0, EXTRA), zone(0, ZoneKind.EMZ, 0), ATK, "special"),
            DuelAction.Move(uid(0, 8), Place.Pile(0, PileKind.GY), how = "send"),
            DuelAction.Move(uid(1, 5), zone(1, ZoneKind.MONSTER, 0), ATK, "normal"),
            DuelAction.Move(uid(1, 4), zone(1, ZoneKind.SPELL, 0), SET, "set"),
            DuelAction.Move(uid(1, 7), Place.Pile(1, PileKind.GY), how = "send"),
            DuelAction.Phase(DuelPhase.MAIN1),
        ),
    )

    val battle = main.plus("battle", DuelAction.Phase(DuelPhase.BATTLE))

    /**
     * Laid to leak. What each seat may not see stands beside a copy it may: set cards of each kind on both sides, a set
     * monster of each seat's, a card banished face-down, a hand card revealed and then hidden again, materials under a set
     * card's neighbour, a Deck whose top each has looked at, a hand in an order the veil shuffles, and two cards of one name
     * where only one is seen.
     */
    val leak = Table(
        "laid to leak", header(),
        listOf(
            DuelAction.Draw(0, 4), DuelAction.Draw(1, 7),
            // Seat 1 sets three: a Trap, a monster, and one it showed first.
            DuelAction.Move(uid(1, 4), zone(1, ZoneKind.SPELL, 0), SET, "set"),
            DuelAction.Move(uid(1, 0), zone(1, ZoneKind.MONSTER, 1), SET_DEF, "set"),
            DuelAction.Move(uid(1, 8), zone(1, ZoneKind.SPELL, 3), SET, "set"),
            DuelAction.Reveal(1, listOf(uid(1, 8))),
            // Seat 0 sets a monster and a Spell, and the Spell is on the table twice over: once face-up.
            DuelAction.Move(uid(0, 0), zone(0, ZoneKind.MONSTER, 2), SET_DEF, "set"),
            DuelAction.Move(uid(0, 2), zone(0, ZoneKind.SPELL, 2), SET, "set"),
            DuelAction.Move(uid(0, 5), zone(0, ZoneKind.MONSTER, 0), ATK, "normal"),
            // Banished face-down from each side, and one face-up.
            DuelAction.Move(uid(1, 3), Place.Pile(1, PileKind.BANISHED), SET, "banish"),
            DuelAction.Move(uid(0, 3), Place.Pile(0, PileKind.BANISHED), SET, "banish"),
            DuelAction.Move(uid(0, 8), Place.Pile(0, PileKind.BANISHED), ATK, "banish"),
            // A hand card shown, and it is the owner's alone again; the Deck's top looked at by one seat, then by both.
            DuelAction.Reveal(1, listOf(uid(1, 2))),
            DuelAction.Reveal(0, listOf(uid(0, 6)), 0),
            DuelAction.Reveal(1, listOf(uid(1, 7))),
            DuelAction.Move(uid(0, 9), Place.Under(uid(0, 5)), how = "attach"),
            DuelAction.Move(uid(1, 5), zone(1, ZoneKind.MONSTER, 0), DEF, "special"),
            DuelAction.Move(uid(1, 10), zone(1, ZoneKind.FIELD, 0), SET, "set"),
            DuelAction.Move(uid(1, EXTRA), Place.Pile(1, PileKind.EXTRA), ATK, "return"),
            DuelAction.Phase(DuelPhase.MAIN1),
        ),
        secret = 77L,
    )

    val leakBattle = leak.plus("laid to leak, in the Battle Phase", DuelAction.Phase(DuelPhase.BATTLE))

    /** The leaking table in South's turn. */
    val leakTheirs = leak.plus("laid to leak, the other seat's turn", DuelAction.EndTurn, DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Phase(DuelPhase.BATTLE))

    /** Every kind of card on one side: copies in three places, tokens, a Link, scales, Equips, a Field Spell, materials. */
    val crowd = Table(
        "crowded", header(north = "Marcus", south = "Tess"),
        listOf(
            DuelAction.Draw(0, 3),
            DuelAction.Move(uid(0, 5), zone(0, ZoneKind.MONSTER, 0), ATK, "special"),
            DuelAction.Move(uid(0, 6), zone(0, ZoneKind.MONSTER, 2), DEF, "special"),
            DuelAction.Token(0, zone(0, ZoneKind.MONSTER, 1), DEF, 0, "Sheep", 0, 500, null),
            DuelAction.Token(0, zone(0, ZoneKind.MONSTER, 3), ATK, 0, "Token", null, null, null),
            DuelAction.Move(uid(0, EXTRA + 1), zone(0, ZoneKind.EMZ, 1), ATK, "special"),
            DuelAction.Move(uid(0, 7), Place.Under(uid(0, EXTRA + 1)), how = "attach"),
            DuelAction.Move(uid(0, 9), Place.Under(uid(0, EXTRA + 1)), how = "attach"),
            DuelAction.Move(uid(0, 12), zone(0, ZoneKind.SPELL, 0), ATK, "activate"),
            DuelAction.Move(uid(0, 11), zone(0, ZoneKind.FIELD, 0), ATK, "activate"),
            DuelAction.Move(uid(0, 14), zone(0, ZoneKind.SPELL, 4), ATK, "activate"),
            DuelAction.Move(uid(0, 3), zone(0, ZoneKind.SPELL, 1), SET, "set"),
            DuelAction.Move(uid(0, 8), Place.Pile(0, PileKind.GY), how = "send"),
            DuelAction.Move(uid(0, 4), Place.Pile(0, PileKind.GY), how = "send"),
            DuelAction.Move(uid(0, 10), Place.Pile(0, PileKind.BANISHED), ATK, "banish"),
            DuelAction.Move(uid(0, EXTRA + 2), Place.Pile(0, PileKind.EXTRA), ATK, "return"),
            DuelAction.Move(uid(1, 5), zone(1, ZoneKind.MONSTER, 4), ATK, "normal"),
            DuelAction.Move(uid(1, 2), zone(1, ZoneKind.MONSTER, 0), ATK, "special"),
            DuelAction.Move(uid(1, 9), zone(1, ZoneKind.MONSTER, 1), DEF, "special"),
            DuelAction.Move(uid(1, 10), zone(1, ZoneKind.MONSTER, 2), ATK, "special"),
            DuelAction.Move(uid(1, 13), Place.Pile(1, PileKind.HAND)),
            DuelAction.Counter(uid(0, 14), 3, "Lap"),
            DuelAction.Counter(uid(0, 5), 2),
            DuelAction.Lock(0, "Made-up monsters only", Lock.UNTIL_CHAIN),
            DuelAction.Lock(1, "1 Trap a turn"),
            DuelAction.Lp(1, delta = -2500),
            DuelAction.Lp(0, set = 4100),
            DuelAction.Phase(DuelPhase.MAIN1),
            DuelAction.Phase(DuelPhase.BATTLE),
        ),
        secret = -5L,
    )

    /** A chain of three: North's Normal Spell, South's hand trap, North's flipped Trap, with a bare link on top of one more. */
    val chain = main.plus(
        "a chain",
        DuelAction.Move(uid(0, 2), zone(0, ZoneKind.SPELL, 3), ATK, "activate"),
        DuelAction.ChainAdd(0, uid(0, 2)),
        DuelAction.Move(uid(1, 3), Place.Pile(1, PileKind.GY), how = "activate"),
        DuelAction.ChainAdd(1, uid(1, 3), "from the hand"),
        DuelAction.Position(uid(0, 3), ATK),
        DuelAction.ChainAdd(0, uid(0, 3), targets = listOf(uid(1, 5))),
    )

    /** One link that names no card, by South, over nothing. */
    val bareLink = main.plus("a bare link", DuelAction.ChainAdd(1, null, "a made-up effect"))

    val proposal = main.plus("South asks to move on", DuelAction.Propose(1, DuelPhase.BATTLE))
    val proposalEnd = main.plus("South asks to end the turn", DuelAction.Propose(1, null, end = true))

    val solo = Table(
        "one player", header(solo = true, north = "Player", south = "Player"),
        listOf(DuelAction.Draw(0, 5), DuelAction.Move(uid(0, 7), zone(0, ZoneKind.MONSTER, 1), ATK, "normal"), DuelAction.Move(uid(1, 5), zone(1, ZoneKind.MONSTER, 0), ATK), DuelAction.Phase(DuelPhase.MAIN1)),
    )

    /** Every zone of North's taken. */
    val full = Table(
        "every zone taken", header(north = "You", south = "Opponent"),
        listOf(DuelAction.Draw(0, 1)) +
            (0..4).map { DuelAction.Token(0, zone(0, ZoneKind.MONSTER, it), ATK, 0, "Sheep", 100 * it, 0, null) } +
            (0..1).map { DuelAction.Token(0, zone(0, ZoneKind.EMZ, it), ATK, 0, "Goat", 100, 100, null) } +
            listOf(2, 3, 10, 13, 14).mapIndexed { i, n -> DuelAction.Move(uid(0, n), zone(0, ZoneKind.SPELL, i), if (i % 2 == 0) SET else ATK, "set") } +
            DuelAction.Move(uid(0, 11), zone(0, ZoneKind.FIELD, 0), SET, "set") +
            DuelAction.Phase(DuelPhase.MAIN1),
    )

    /** The dice still to be thrown for who goes first. */
    val opening = Table("before the roll", header(opening = true, hand = 5), emptyList())
    val rolled = opening.plus("South chooses", DuelAction.OpeningRoll(0, listOf(2, 5)))

    /** Cards nobody's pool knows, a card under one's own, and a hand of one. */
    val stranger = Table(
        "a card no pool holds", header(main = listOf(UNKNOWN, WYRM, UNKNOWN) + NORTH.drop(3)),
        listOf(DuelAction.Draw(0, 1), DuelAction.Move(uid(0, 2), zone(0, ZoneKind.MONSTER, 0), ATK), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Phase(DuelPhase.MAIN2)),
    )

    val over = main.plus("a duel conceded", DuelAction.Concede(1))

    /** Every kind of card in both hands, and nothing on the field: what each kind does from the hand. */
    val hands = Table(
        "every kind in hand", header(),
        (listOf(0, 2, 3, 4, 8, 11, 12, 14).map { DuelAction.Move(uid(0, it), Place.Pile(0, PileKind.HAND), how = "place") }) +
            (listOf(0, 6, 8, 9, 11, 12, 15).map { DuelAction.Move(uid(1, it), Place.Pile(1, PileKind.HAND), how = "place") }) +
            DuelAction.Phase(DuelPhase.MAIN1),
    )

    /** The same hands with one Pendulum Zone taken, then both. */
    val scaled = hands.plus("a Pendulum Zone taken", DuelAction.Move(uid(0, 10), zone(0, ZoneKind.SPELL, 0), ATK, "place"))
    val scales = scaled.plus("both Pendulum Zones taken", DuelAction.Move(uid(0, 13), zone(0, ZoneKind.SPELL, 4), SET, "set"))

    /**
     * Traps and Spells of every kind face-up in their zones, on no chain: a Normal Trap has done its work, a Continuous
     * one has not. A Trap stands in a Monster Zone, a monster in a Spell & Trap Zone, and South holds the turn's Trap of
     * North's.
     */
    val worked = hands.plus(
        "Traps face-up, on no chain",
        DuelAction.Move(uid(0, 3), zone(0, ZoneKind.SPELL, 1), ATK, "activate"),
        DuelAction.Move(uid(0, 2), zone(0, ZoneKind.SPELL, 2), ATK, "activate"),
        DuelAction.Move(uid(0, 14), zone(0, ZoneKind.SPELL, 3), ATK, "activate"),
        DuelAction.Move(uid(0, 11), zone(0, ZoneKind.FIELD, 0), ATK, "activate"),
        DuelAction.Move(uid(0, 12), zone(0, ZoneKind.SPELL, 0), ATK, "pendulum"),
        DuelAction.Move(uid(0, 0), zone(0, ZoneKind.SPELL, 4), ATK, "place"),
        DuelAction.Move(uid(0, EXTRA + 2), zone(0, ZoneKind.MONSTER, 4), ATK, "special"),
        DuelAction.Move(uid(0, 5), zone(0, ZoneKind.MONSTER, 1), SET_DEF, "set"),
        DuelAction.Move(uid(0, EXTRA + 1), zone(0, ZoneKind.EMZ, 0), SET_DEF, "set"),
        DuelAction.Move(uid(1, 12), zone(1, ZoneKind.SPELL, 0), ATK, "activate"),
        DuelAction.Move(uid(1, 8), zone(1, ZoneKind.SPELL, 1), ATK, "activate"),
        DuelAction.Move(uid(1, 15), zone(1, ZoneKind.SPELL, 2), SET, "set"),
        DuelAction.Move(uid(1, 4), zone(1, ZoneKind.MONSTER, 2), ATK, "place"),
        DuelAction.Move(uid(1, 11), zone(1, ZoneKind.FIELD, 0), SET, "set"),
        DuelAction.Counter(uid(0, 12), 2, "Scale"),
        DuelAction.Counter(uid(0, 12), 1, "Lap"),
        DuelAction.Target(0, null, listOf(uid(1, 12), uid(0, 3))),
        DuelAction.Target(1, null, listOf(uid(0, 2))),
        DuelAction.Target(0, uid(0, 3), listOf(uid(1, 8))),
    )

    /** The same Trap on the chain, with a Continuous Spell, a Field Spell, a card face-down again and a monster under it. */
    val workedChain = worked.plus(
        "a chain of every kind",
        DuelAction.ChainAdd(0, uid(0, 14)), DuelAction.ChainAdd(1, uid(1, 8)), DuelAction.ChainAdd(0, uid(0, 11)),
        DuelAction.ChainAdd(0, uid(0, 3)), DuelAction.ChainAdd(1, uid(1, 12)), DuelAction.ChainAdd(1, uid(1, 4)),
        DuelAction.ChainAdd(0, uid(0, EXTRA + 2)), DuelAction.ChainAdd(1, uid(1, 6)), DuelAction.ChainAdd(0, uid(0, 2)),
        DuelAction.Negate(1, 4), DuelAction.Position(uid(1, 8), SET),
    )

    /** The Battle Phase over those: a Trap, a set monster and one in Attack Position. */
    val workedBattle = worked.plus("a Battle Phase of every kind", DuelAction.Phase(DuelPhase.BATTLE))

    /** Names the line's own words begin, end and stand in: the line's guard for each is a card named so in reach. */
    val wordy = Table(
        "names that are words", header(main = listOf(ATTACKS, MILLS, LINKS, CHANCE, CUT, LOCKS, WOOL, TWICE, WREN, VESPER) + (0..5).map { PLAIN + it }, extra = listOf(WREN_ALONE, VANE, CARTER)),
        ((1..5) + listOf(8, 9) + (10..15)).map { hand(uid(0, it)) } + listOf(
            DuelAction.Move(uid(0, 0), zone(0, ZoneKind.MONSTER, 0), ATK, "normal"), DuelAction.Move(uid(0, 6), zone(0, ZoneKind.MONSTER, 1), ATK, "special"), DuelAction.Move(uid(0, 7), zone(0, ZoneKind.MONSTER, 2), ATK, "special"),
            DuelAction.Move(uid(1, 5), zone(1, ZoneKind.MONSTER, 0), ATK, "normal"), DuelAction.Move(uid(1, 4), zone(1, ZoneKind.SPELL, 0), SET, "set"),
            DuelAction.Phase(DuelPhase.MAIN1),
        ),
    )
    val wordyBattle = wordy.plus("names that are words, in the Battle Phase", DuelAction.Move(uid(0, 15), Place.Pile(0, PileKind.GY), how = "send"), DuelAction.Phase(DuelPhase.BATTLE))

    /** The End Phase, a Deck run out, and a roll won with its choice still to make. */
    val standby = main.plus("the Standby Phase", DuelAction.EndTurn, DuelAction.Phase(DuelPhase.STANDBY))
    val ended = main.plus("the End Phase", DuelAction.Phase(DuelPhase.END))
    val emptied = Table("a Deck run out", header(main = listOf(WYRM, PLUMS, FENS)), listOf(DuelAction.Draw(0, 3), DuelAction.Move(uid(0, 0), zone(0, ZoneKind.MONSTER, 0), ATK, "normal"), DuelAction.Phase(DuelPhase.MAIN1)))
    val chosen = opening.plus("North chooses", DuelAction.OpeningRoll(0, listOf(6, 5)), DuelAction.OpeningRoll(1, listOf(1, 2)))
    val tied = opening.plus("a tie to throw again", DuelAction.OpeningRoll(0, listOf(3, 4)), DuelAction.OpeningRoll(1, listOf(5, 2)))
    val tiedAgain = tied.plus("a tie, one die thrown again", DuelAction.OpeningRoll(0, listOf(3, 4)))

    /** What a table seldom holds: links with a blank note, counters of no kind and of two, a set token, two cards face-up in an Extra Deck. */
    val odd = main.plus(
        "blank words", DuelAction.Counter(uid(0, 5), 2, " "), DuelAction.Counter(uid(0, 5), 3, "Lap"), DuelAction.Token(1, zone(1, ZoneKind.MONSTER, 4), SET_DEF, 0, "Sheep"), DuelAction.Counter(uid(0, EXTRA), 1, "Lap"), DuelAction.Move(uid(1, EXTRA), Place.Pile(1, PileKind.EXTRA), ATK, "return"), DuelAction.Move(uid(1, EXTRA + 1), Place.Pile(1, PileKind.EXTRA), ATK, "return"),
        DuelAction.ChainAdd(1, null, " "), DuelAction.ChainAdd(0, null, ""), DuelAction.ChainAdd(0, uid(0, 3), " "),
    )

    // ---- how an answer is written -----------------------------------------------------------------------------------

    fun words(list: Collection<String>): JsonArray = JsonArray(list.map { JsonPrimitive(it) })

    fun ints(list: Collection<Int>): JsonArray = JsonArray(list.map { JsonPrimitive(it) })

    fun actions(list: List<DuelAction>): JsonArray = JsonArray(list.map { ParityDuel.out(ParityDuel.actionJson(it)) })

    /** What [block] answered, or that it threw. */
    inline fun or(block: () -> JsonElement): JsonElement = try {
        block()
    } catch (e: Exception) {
        buildJsonObject { put("throws", true) }
    } catch (e: StackOverflowError) {
        buildJsonObject { put("throws", true) }
    }
}

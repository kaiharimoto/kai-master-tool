package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelFolds
import com.kaiharimoto.mastertool.core.duel.DuelFork
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelIds
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.duel.DuelReach
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSeats
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelTally
import com.kaiharimoto.mastertool.core.duel.DuelTimeline
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.SeatState
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.TurnStart
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.dice.DieStart
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.nameOf
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R4.1's log and sight (docs/perf/RUST-PLAN.md): the duel as a fold over its log, with undo, redo and chance
 * stamped on commit (`duel-log`), and what each seat sees and may do (`duel-view`). Made-up decks and names only.
 */
internal object ParityDuelLog {
    fun lanes(): List<ParityLane> = listOf(log(), view())

    private val json = DuelCodec.json

    private fun el(text: String): JsonElement = Json.parseToJsonElement(text)

    private fun recordText(g: DuelGame): String = DuelCodec.encode(g.record())

    private fun stateText(s: DuelState): String = json.encodeToString(DuelState.serializer(), s)

    private fun actionText(a: DuelAction): String = json.encodeToString(DuelAction.serializer(), a)

    private fun sha(text: String): String = ParityJson.sha256(text.encodeToByteArray())

    /** The made-up pool the battle and the tally read: name, kind, ATK and DEF by passcode. */
    private val pool: Map<Int, DuelCardInfo> = buildMap {
        for (n in 1..12) {
            val kind = when (n % 5) { 0 -> CardKind.SPELL; 4 -> CardKind.TRAP; else -> CardKind.MONSTER }
            put(900_000_000 + n, DuelCardInfo("Made-up $n", kind, atk = if (n == 6) null else n * 300 % 2100, def = n * 400 % 1700))
        }
        for (n in 20..23) put(900_000_000 + n, DuelCardInfo("Made-up $n", CardKind.EXTRA_MONSTER, atk = 2500, def = if (n == 21) null else 2000))
    }

    private val catalog = DuelCatalog { pool[it] }

    private val catalogJson: JsonObject = buildJsonObject {
        for ((code, info) in pool) put(code.toString(), buildJsonObject {
            put("name", info.name); put("kind", info.kind.name)
            info.atk?.let { put("atk", it) }; info.def?.let { put("def", it) }
        })
    }

    private fun header(seed: Long, solo: Boolean = false, opening: Boolean = false, hand: Int = 5, names: Pair<String, String> = "North" to "South") = DuelHeader(
        id = "made-up", seed = seed,
        seats = listOf(
            SeatSetup(names.first, (1..12).map { 900_000_000 + it }, listOf(900_000_020, 900_000_021)),
            SeatSetup(names.second, (12 downTo 1).map { 900_000_000 + it }, listOf(900_000_022, 900_000_023)),
        ),
        solo = solo, openingRoll = opening, handSize = hand,
    )

    private fun provenanceJson(p: Provenance?): JsonElement =
        p?.let { el(json.encodeToString(Provenance.serializer(), it)) } ?: JsonNull

    /** One step of a game: what it is, for the runner to make the same. */
    private sealed interface Op {
        data class Act(val actions: List<DuelAction>, val seat: Int?, val at: Long = 0L, val join: Boolean = false, val by: Provenance? = null, val fx: List<FxTag?> = emptyList()) : Op
        data object Undo : Op
        data object Redo : Op
        data object UndoMove : Op
        data object RedoMove : Op
        data object Reopen : Op
    }

    private fun opJson(op: Op): JsonElement = when (op) {
        is Op.Act -> buildJsonObject {
            put("op", "act")
            put("actions", buildJsonArray { op.actions.forEach { add(actionText(it)) } })
            put("seat", op.seat?.let { JsonPrimitive(it) } ?: JsonNull)
            put("at", op.at); put("join", op.join)
            put("by", provenanceJson(op.by))
            put("fx", buildJsonArray { op.fx.forEach { f -> add(f?.let { el(json.encodeToString(FxTag.serializer(), it)) } ?: JsonNull) } })
        }
        Op.Undo -> JsonPrimitive("undo")
        Op.Redo -> JsonPrimitive("redo")
        Op.UndoMove -> JsonPrimitive("undoMove")
        Op.RedoMove -> JsonPrimitive("redoMove")
        Op.Reopen -> JsonPrimitive("reopen")
    }

    /** What a game answers after a step: where it stands, what it can do, and what the table and the log came to. */
    private fun gameAnswer(g: DuelGame, problem: String?): JsonObject = buildJsonObject {
        put("cursor", g.cursor); put("floor", g.floor)
        put("can", buildJsonArray { add(g.canUndo); add(g.canRedo); add(g.canUndoMove); add(g.begun()); add(g.begun(g.cursor - 1)) })
        put("problem", problem?.let { JsonPrimitive(it) } ?: JsonNull)
        put("state", sha(stateText(g.state)))
        put("record", sha(recordText(g)))
        put("next", runCatching { TurnStart.next(g) }.fold({ a -> a?.let { JsonPrimitive(actionText(it)) } ?: JsonNull }, { JsonPrimitive("throws") }))
        put("drew", TurnStart.drewThisTurn(g))
        put("pending", DuelBattle.pending(g, catalog)?.let { battleJson(g.state, it) } ?: JsonNull)
        put("owed", DuelBattle.owed(g, catalog)?.let { battleJson(g.state, it) } ?: JsonNull)
        put("arrow", DuelBattle.arrow(g)?.let { JsonPrimitive("${it.seat} ${it.attacker} ${it.target}") } ?: JsonNull)
        put("tally", buildJsonArray { for (viewer in listOf(null, 0, 1)) add(DuelTally.of(g, catalog, viewer).words(g.state).joinToString("\n")) })
    }

    private fun battleJson(s: DuelState, o: com.kaiharimoto.mastertool.core.duel.BattleOutcome): JsonObject = buildJsonObject {
        put("damaged", o.damaged?.let { JsonPrimitive(it) } ?: JsonNull)
        put("damage", o.damage)
        put("destroyed", buildJsonArray { o.destroyed.forEach { add(it) } })
        put("nothing", o.nothing)
        put("actions", buildJsonArray { DuelBattle.actions(s, o).forEach { add(actionText(it)) } })
        put("words", buildJsonArray { DuelBattle.words(s, o, catalog).forEach { add(it) } })
    }

    private fun gameCase(name: String, h: DuelHeader, ops: List<Op>, at: Long = 0L): ParityCase {
        var g = DuelGame.start(h, at)
        // Another duel stands first: nothing goes on from it.
        val stood = mutableListOf(DuelGame.start(h.copy(id = "another"), at), g)
        val answers = buildJsonArray {
            add(gameAnswer(g, null))
            for (op in ops) {
                var problem: String? = null
                // Where Kotlin throws, the case says so and stops.
                g = try {
                    when (op) {
                        is Op.Act -> g.act(op.actions, op.seat, op.at, op.join, op.by, op.fx).also { problem = it.problem }.game
                        Op.Undo -> g.undo()
                        Op.Redo -> g.redo()
                        Op.UndoMove -> g.undoMove()
                        Op.RedoMove -> g.redoMove()
                        Op.Reopen -> DuelGame.of(DuelCodec.decode(recordText(g))!!)
                    }
                } catch (e: Exception) {
                    add(buildJsonObject { put("throws", true) })
                    break
                }
                add(gameAnswer(g, problem))
                stood += g
            }
        }
        val asked = stood.take(40)
        return ParityCase(
            name,
            buildJsonObject { put("game", json.encodeToString(DuelHeader.serializer(), h)); put("at", at); put("ops", buildJsonArray { ops.forEach { add(opJson(it)) } }); put("catalog", catalogJson) },
            buildJsonObject {
                put("answers", answers)
                put("record", sha(recordText(g)))
                put("goesOnFrom", buildJsonArray { for (now in asked) add(asked.joinToString("") { was -> if (now.goesOnFrom(was)) "1" else "0" }) })
                put("timeline", buildJsonArray { for (n in listOf(0, 3, g.entries.size / 2, g.entries.size)) add(buildJsonObject { val (s, r) = DuelTimeline(g.header, g.entries).at(n); put("state", sha(stateText(s))); put("refused", buildJsonArray { r.forEach { add(it) } }) }) })
                put("afterOpening", (0..g.entries.size).joinToString(",") { k -> TurnStart.afterOpening(g.entries, k).toString() })
            },
        )
    }

    private val toss = Toss(DieStart(V3(6.25, 6.0, 1.6), Quat(0.7071, 0.0, -0.7071, 0.0), V3(2.0, -40.0, 3.0), V3(68.0, 3.4, -1.0)), 12.3)
    private val ai = Provenance(Provenance.AI, aiSeat = 1, aiKnows = "auto", eyes = "seat", view = "ffffffffffffffff", peeks = 9)

    private fun log(): ParityLane = ParityLane(
        "duel-log",
        "DuelGame start, act, undo, redo, undoMove, redoMove, of, record, stateAt; DuelSetup; DuelTimeline; DuelIds; Provenance.seal, viewHash; DuelRandom forEntry, forRoll, rolls, stamp; kotlin.random.Random; TurnStart; DuelBattle; DuelTally; DuelFolds",
        buildList {
            addAll(randomCases())
            addAll(gameCases())
            addAll(idCases())
            addAll(oldCases())
            addAll(foldCases())
        },
    )

    private fun randomCases(): List<ParityCase> = buildList {
        for (seed in listOf(0L, 1L, -1L, 42L, 1L shl 32, Long.MIN_VALUE, Long.MAX_VALUE)) for (i in listOf(0, 1, 7, -3, Int.MAX_VALUE)) {
            val r = DuelRandom.forEntry(seed, i)
            val ints = buildJsonArray { repeat(3) { add(r.nextInt()) } }
            val bounded = buildJsonArray { for (n in listOf(1, 2, 3, 6, 7, 16, 100, 1 shl 30, Int.MAX_VALUE)) add(r.nextInt(n)) }
            val ranged = buildJsonArray { repeat(3) { add(r.nextInt(1, 7)) }; add(r.nextInt(-5, 5)); add(r.nextInt(Int.MIN_VALUE, Int.MAX_VALUE)) }
            val longs = buildJsonArray { repeat(3) { add(r.nextLong()) } }
            val bools = buildJsonArray { repeat(3) { add(r.nextBoolean()) } }
            val doubles = buildJsonArray { repeat(3) { add(ParityJson.double(r.nextDouble())) } }
            val shuffled = buildJsonArray { (0 until 9).toList().shuffled(r).forEach { add(it) } }
            add(
                ParityCase(
                    "random $seed $i", buildJsonObject { put("op", "random"); put("seed", seed); put("i", i) },
                    buildJsonObject { put("ints", ints); put("bounded", bounded); put("ranged", ranged); put("longs", longs); put("booleans", bools); put("doubles", doubles); put("shuffled", shuffled); put("forRoll", DuelRandom.forRoll(seed, i).nextInt()) },
                ),
            )
        }
        val samples = listOf(
            DuelAction.Shuffle(0), DuelAction.Coin(1), DuelAction.Dice(0), DuelAction.Pick(0, Place.Pile(0, PileKind.GY), n = 2),
            DuelAction.OpeningRoll(1), DuelAction.Coin(0, toss = toss), DuelAction.Dice(1, 3, toss), DuelAction.Dice(1, toss = toss.copy(reach = 2.0)),
            DuelAction.Dice(0, toss = toss.copy(reach = 99.123456)),
            DuelAction.OpeningRoll(0, toss = DiceThrow(listOf(toss.start, toss.start.copy(v = V3(1.234567, -9.87654321, 3.0))))),
            DuelAction.OpeningRoll(0, toss = DiceThrow(listOf(toss.start))), DuelAction.Draw(0), DuelAction.Chat(0, "x"),
        )
        for (seed in listOf(0L, 3L, -9L, 77L)) samples.forEachIndexed { k, a ->
            val stamped = DuelRandom.stamp(a, DuelRandom.forRoll(seed, k))
            add(
                ParityCase(
                    "stamp $k by $seed", buildJsonObject { put("op", "stamp"); put("seed", seed); put("n", k); put("action", actionText(a)) },
                    buildJsonObject { put("rolls", DuelRandom.rolls(a)); put("stamped", ParityDuel.out(el(actionText(stamped)))) },
                ),
            )
        }
    }

    private fun gameCases(): List<ParityCase> = buildList {
        val h = header(5L)
        add(gameCase("a game's moves, undone and redone", h, listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0, at = 9L),
            Op.Act(listOf(DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 2), how = "normal")), 0),
            Op.Act(listOf(DuelAction.Chat(0, "hello")), 0),
            Op.Act(listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1)), DuelAction.Move(100_000, Place.Under(100_001))), 0),
            Op.Act(listOf(DuelAction.Lock(0, "Made-up only"), DuelAction.Lock(0, "Made-up too", "duel"), DuelAction.Unlock(1)), 0),
            Op.Act(listOf(DuelAction.Shuffle(0), DuelAction.Coin(0), DuelAction.Dice(0), DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.DECK), n = 2)), 0),
            Op.Act(listOf(DuelAction.Ping(1, uid = 1)), 1),
            Op.Undo, Op.Undo, Op.Redo, Op.UndoMove, Op.UndoMove, Op.RedoMove, Op.RedoMove, Op.RedoMove, Op.Reopen,
            Op.Undo, Op.Undo, Op.Undo, Op.Undo, Op.Undo, Op.Undo, Op.Undo, Op.Undo, Op.Redo, Op.Redo,
            Op.Act(listOf(DuelAction.Shuffle(0)), 0),
            Op.Act(listOf(DuelAction.Draw(0, 20)), 0),
            Op.Act(listOf(DuelAction.Draw(0, 1), DuelAction.Draw(0, 20)), 0),
            Op.Act(emptyList(), 0),
            Op.Act(listOf(DuelAction.Note("a made-up note")), null, join = true),
            Op.Act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), 0, join = true),
            Op.UndoMove, Op.RedoMove,
        )))
        add(gameCase("talk after a move", h, listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0),
            Op.Act(listOf(DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0))), 0),
            Op.Act(listOf(DuelAction.Chat(0, "a")), 0), Op.Act(listOf(DuelAction.Thinking(1)), 1), Op.Act(listOf(DuelAction.Chat(1, "b"), DuelAction.Note("c")), 1),
            Op.UndoMove, Op.UndoMove, Op.UndoMove, Op.RedoMove, Op.Redo, Op.Redo, Op.Redo, Op.UndoMove,
        )))
        add(gameCase("only talk", h, listOf(Op.Act(listOf(DuelAction.Chat(0, "a")), 0), Op.UndoMove, Op.Undo, Op.Undo, Op.RedoMove)))
        // Who moved, sealed: the person's, Ai's with a fingerprint of what it saw, and the table's.
        add(gameCase("who moved", h, listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0, by = Provenance(eyes = "all", view = "kept?", peeks = 3)),
            Op.Act(listOf(DuelAction.Move(1001, Place.Zone(1, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK)), 1, by = ai),
            Op.Act(listOf(DuelAction.Note("peek")), 1, by = ai.copy(peek = true)),
            Op.Act(listOf(DuelAction.Reveal(1, listOf(1002))), 1, by = ai.copy(aiKnows = "full")),
            Op.Act(listOf(DuelAction.Chat(1, "x")), 1, by = ai.copy(aiKnows = "opponent")),
            Op.Act(listOf(DuelAction.Chat(1, "y")), 1, by = ai.copy(aiKnows = null)),
            Op.Act(listOf(DuelAction.Chat(1, "z")), 1, by = ai.copy(aiSeat = null)),
            Op.Act(listOf(DuelAction.Chat(1, "w")), 1, by = ai.copy(engine = "search-v0", via = "operator", net = true)),
            Op.Act(listOf(DuelAction.Draw(0)), null, by = Provenance(Provenance.TABLE)),
            Op.Act(listOf(DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Note("fx")), 0, fx = listOf(FxTag(0, FxTag.RULE, FxTag.RULE, script = "0123456789ab"), null, FxTag(9, "e1", "cost"))),
        )))
        // A whole turn, with the battle's suggestion, the tally and turns that draw for themselves.
        val bp = listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0),
            Op.Act(listOf(DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0), how = "normal")), 0),
            Op.Act(listOf(DuelAction.Move(2, Place.Zone(0, ZoneKind.MONSTER, 1))), 0),
            Op.Act(listOf(DuelAction.Move(1002, Place.Zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "special")), 1),
            Op.Act(listOf(DuelAction.Move(1003, Place.Zone(1, ZoneKind.MONSTER, 1), CardPosition.FACE_UP_DEF)), 1),
            Op.Act(listOf(DuelAction.Move(1004, Place.Zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF, "set")), 1),
            Op.Act(listOf(DuelAction.Move(13, Place.Zone(0, ZoneKind.EMZ, 0), how = "link")), 0),
            Op.Act(listOf(DuelAction.ChainAdd(0, 3, "x"), DuelAction.ChainAdd(1, 1005), DuelAction.ChainAdd(0, null, "a made-up effect"), DuelAction.ChainAdd(1, null, " "), DuelAction.ChainAdd(0, 3)), 0),
            Op.Act(listOf(DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.ChainResolve), 0),
            Op.Act(listOf(DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 4), atk = 0, def = 0, name = "Made-up Token")), 1),
            Op.Act(listOf(DuelAction.Lock(0, "Made-up Monsters only", "chain")), 0),
            Op.Act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), 0),
            Op.Act(listOf(DuelAction.Attack(0, 1, 1002)), 0),
            Op.Act(listOf(DuelAction.Answer(1, false)), 1),
            Op.Act(listOf(DuelAction.Chat(1, "hm")), 1),
            Op.Act(listOf(DuelAction.Attack(0, 2, 1003)), 0),
            Op.Act(listOf(DuelAction.Attack(0, 13, 1004)), 0),
            Op.Act(listOf(DuelAction.Attack(0, 13, 100_000)), 0),
            Op.Act(listOf(DuelAction.Attack(0, 1)), 0),
            Op.Act(listOf(DuelAction.Answer(1, true)), 1),
            Op.Act(listOf(DuelAction.Attack(0, 2)), 0),
            Op.Act(listOf(DuelAction.Lp(1, -900)), 0),
            Op.Act(listOf(DuelAction.EndTurn), 0),
            Op.Act(listOf(DuelAction.Draw(1)), null),
            Op.Act(listOf(DuelAction.Phase(DuelPhase.STANDBY), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Chat(1, "go")), 1),
            Op.Act(listOf(DuelAction.EndTurn), 1),
            Op.Act(listOf(DuelAction.Propose(1, end = true)), 1),
            Op.Act(listOf(DuelAction.Decline(0)), 0),
            Op.Act(listOf(DuelAction.Lp(0, set = 0)), 1),
        )
        add(gameCase("a turn of battle", h, bp))
        add(gameCase("battles of nothing", h, listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0),
            Op.Act(listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, atk = 0, def = 0, name = "Made-up Token")), 0),
            Op.Act(listOf(DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, atk = 0, def = 0)), 1),
            Op.Act(listOf(DuelAction.Move(5, Place.Zone(0, ZoneKind.MONSTER, 1))), 0),
            Op.Act(listOf(DuelAction.Lock(0, "a"), DuelAction.Lock(0, "b"), DuelAction.Unlock(2)), 0),
            Op.Act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), 0),
            Op.Act(listOf(DuelAction.Attack(0, 100_000, 100_001)), 0),
            Op.Act(listOf(DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_DEF, atk = 0, def = 0)), 1),
            Op.Act(listOf(DuelAction.Attack(0, 100_000, 100_002)), 0),
            Op.Act(listOf(DuelAction.Lock(0, "c")), 0),
        )))
        // Every card of a seat put in a Monster Zone, face-down and face-up, out of the hand and out of the Deck, by each word.
        for (pos in listOf(CardPosition.FACE_DOWN_DEF, CardPosition.FACE_UP_ATK, null)) add(gameCase("cards put in a Monster Zone, $pos", header(9L, hand = 0), (1..14).flatMap { u ->
            listOf(null, "set", "special", "place").flatMap { how ->
                listOf(true, false).map { hand ->
                    Op.Act(listOfNotNull(DuelAction.Move(u, Place.Pile(0, PileKind.HAND)).takeIf { hand }, DuelAction.Move(u, Place.Zone(0, ZoneKind.MONSTER, 0), pos, how), DuelAction.Move(u, Place.Pile(0, PileKind.GY))), 0)
                }
            }
        }))
        add(gameCase("a turn of battle alone", header(6L, solo = true), bp.filter { it !is Op.Act || it.seat != 1 }))
        add(gameCase("a turn of battle, the hands of two", header(7L, hand = 2, names = "You" to "Opponent"), bp))
        // The opening roll, stamped.
        add(gameCase("the opening roll", header(8L, opening = true), listOf(
            Op.Act(listOf(DuelAction.Phase(DuelPhase.MAIN1)), 0),
            Op.Act(listOf(DuelAction.OpeningRoll(0)), 0), Op.Act(listOf(DuelAction.OpeningRoll(1, toss = DiceThrow(listOf(toss.start, toss.start)))), 1),
            Op.Act(listOf(DuelAction.OpeningRoll(0)), 0), Op.Act(listOf(DuelAction.OpeningRoll(1)), 1),
            Op.Act(listOf(DuelAction.OpeningRoll(0)), 0), Op.Act(listOf(DuelAction.OpeningRoll(1)), 1),
            Op.Act(listOf(DuelAction.GoFirst(0, first = false)), 0), Op.Act(listOf(DuelAction.GoFirst(1, first = false)), 1),
            Op.Undo, Op.Redo, Op.Reopen,
        )))
        for (seed in listOf(11L, 12L, 13L, 14L)) {
            val opening = seed == 13L
            add(gameCase("a game rolled from $seed", header(seed, opening = opening), List(14) { Op.Act(listOf(DuelAction.OpeningRoll(it % 2)), it % 2) } + Op.Reopen))
        }
        // Seeded walks as a game: every action through act, undo and redo along the way.
        for (seed in 1L..10L) {
            val start = DuelGame.start(header(100 + seed, solo = seed % 4 == 0L, opening = seed % 3 == 0L))
            val steps = ParityDuel.walk(start.state, seed, 30)
            val ops = steps.mapIndexed { k, (a, by) ->
                when (k % 9) {
                    4 -> Op.Undo
                    7 -> Op.UndoMove
                    8 -> Op.RedoMove
                    else -> Op.Act(listOf(a), by, at = k.toLong(), join = k % 5 == 0)
                }
            }
            add(gameCase("a walked game $seed", header(100 + seed, solo = seed % 4 == 0L, opening = seed % 3 == 0L), ops + Op.Reopen))
        }
        // Long ones by a stir: several actions to a gesture, and gone back and forward at random.
        addAll(ParityStir.made("duel-log-walk", 4) { i, r ->
            val h = header(20_000L + i, solo = i % 44 == 0, opening = i % 12 == 0, hand = i / 4 % 7)
            val steps = ArrayDeque(ParityDuel.walk(DuelGame.start(h).state, 20_000L + i, 160))
            val ops = ArrayList<Op>()
            while (steps.isNotEmpty()) {
                when (r.below(12)) {
                    0 -> repeat(1 + r.below(3)) { ops += Op.Undo }
                    1 -> repeat(1 + r.below(3)) { ops += Op.Redo }
                    2 -> repeat(1 + r.below(2)) { ops += Op.UndoMove }
                    3 -> ops += Op.RedoMove
                    4 -> if (r.below(4) == 0) ops += Op.Reopen
                    else -> {
                        val some = List(minOf(steps.size, if (r.below(4) == 0) 1 + r.below(4) else 1)) { steps.removeFirst() }
                        ops += Op.Act(some.map { it.first }, some.first().second, at = ops.size.toLong(), join = r.below(8) == 0, by = when (r.below(4)) { 0 -> ai; 1 -> Provenance(eyes = "all"); else -> null })
                    }
                }
            }
            listOf(gameCase("a long game by a stir $i", h, ops + Op.Reopen))
        })
    }

    private fun idCases(): List<ParityCase> = buildList {
        val h = header(21L)
        val g = DuelGame.start(h).act(listOf(DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0), uid = 100_007), DuelAction.Lock(0, "x", id = 4)), 0).game
        val groups = listOf(
            listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1)), DuelAction.Move(100_000, Place.Pile(0, PileKind.GY)), DuelAction.Attack(0, 100_000, 100_000), DuelAction.Lock(0, "y"), DuelAction.Unlock(1), DuelAction.Unlock(5)),
            listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1)), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 2)), DuelAction.Move(1, Place.Under(100_001)), DuelAction.ChainAdd(0, 100_001, targets = listOf(100_000, 100_001)), DuelAction.Target(0, 100_001, listOf(100_000)), DuelAction.Reveal(0, listOf(100_000)), DuelAction.Ping(0, uid = 100_000, place = Place.Under(100_001)), DuelAction.Keep(100_000), DuelAction.Counter(100_000, 1), DuelAction.Position(100_000, CardPosition.FACE_UP_DEF)),
            listOf(DuelAction.Draw(0), DuelAction.Chat(0, "x")),
            listOf(DuelAction.Lock(0, "a"), DuelAction.Lock(0, "b"), DuelAction.Unlock(5), DuelAction.Unlock(6), DuelAction.Token(0, Place.Zone(0, ZoneKind.FIELD, 0))),
        )
        groups.forEachIndexed { k, actions ->
            val next = DuelIds.next(g.state, g.played)
            add(
                ParityCase(
                    "stamped ids $k", buildJsonObject { put("op", "ids"); put("game", recordText(g)); put("actions", buildJsonArray { actions.forEach { add(actionText(it)) } }) },
                    buildJsonObject {
                        put("next", buildJsonArray { add(next.uid); add(next.lock) })
                        put("stamped", buildJsonArray { DuelIds.stamp(g.state, actions, next).forEach { add(ParityDuel.out(el(actionText(it)))) } })
                        put("remapped", buildJsonArray { actions.forEach { add(ParityDuel.out(el(actionText(DuelIds.remap(it, mapOf(100_000 to 7, 100_001 to 8), mapOf(1 to 9)))))) } })
                    },
                ),
            )
        }
        // Settling a log from before ids were stamped: every token and lock written in as the fold gave it.
        val old = DuelCodec.decode(oldLog)!!
        for (at in listOf(-1, 0, 2, 4, 9)) {
            val settled = DuelIds.settle(old.header, old.entries, at)
            add(
                ParityCase(
                    "settled at $at", buildJsonObject { put("op", "settle"); put("record", oldLog); put("at", at) },
                    buildJsonObject {
                        put("entries", buildJsonArray { settled.entries.forEach { add(ParityDuel.out(el(json.encodeToString(DuelEntry.serializer(), it)))) } })
                        put("before", sha(stateText(settled.before))); put("end", sha(stateText(settled.end)))
                    },
                ),
            )
        }
    }

    private const val oldLog = """{"header":{"id":"d4","seed":9,"seats":[{"name":"North","main":[900000001,900000002,900000003,900000004,900000005,900000006]},{"name":"South","main":[900000007,900000008]}]},"entries":[{"i":0,"group":0,"action":{"t":"draw","seat":0,"n":5}},{"i":1,"seat":0,"group":1,"action":{"t":"phase","phase":"MAIN1"}},{"i":2,"seat":0,"group":2,"action":{"t":"lock","seat":0,"text":"Made-up only","until":"duel"}},{"i":3,"seat":0,"group":3,"action":{"t":"token","seat":0,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":0},"name":"Made-up"}},{"i":4,"seat":0,"group":4,"action":{"t":"pos","uid":100000,"pos":"FACE_UP_ATK"}},{"i":5,"seat":0,"group":5,"action":{"t":"unlock","id":1}},{"i":6,"seat":0,"group":6,"action":{"t":"lock","seat":0,"text":" "}},{"i":7,"seat":0,"group":7,"action":{"t":"token","seat":0,"to":{"t":"zone","seat":0,"kind":"MONSTER","index":0}}}],"cursor":8}"""

    /** Duels that begin where another left off: at a table the rules made, and at ones they never would, each changed in one thing. */
    private fun unsound(): Map<String, String> {
        val h = header(77)
        val s = ParityDuel.walk(DuelGame.start(h).state, 9L, 40).fold(DuelGame.start(h).state) { t, (a, by) -> (runCatching { DuelRules.apply(t, a, by) }.getOrNull() as? Outcome.Ok)?.state ?: t }
        val (a, b) = s.seats[0].deck.take(2)
        fun DuelState.card(uid: Int, f: (CardInst) -> CardInst) = copy(cards = cards.toMap() + (uid to f(cards.getValue(uid))))
        fun DuelState.seat(i: Int, f: (SeatState) -> SeatState) = copy(seats = seats.mapIndexed { k, x -> if (k == i) f(x) else x })
        val made = s.seat(0) { it.copy(deck = it.deck - a - b, monsters = listOf(a, null, null, null, null)) }
        val lock = com.kaiharimoto.mastertool.core.duel.Lock(5, 0, "x")
        val tables = mapOf(
            "the rules made" to s, "with a material" to made.card(a) { it.copy(under = listOf(b)) }, "whose material has one" to made.seat(1) { it.copy(deck = it.deck.drop(1)) }.card(a) { it.copy(under = listOf(b)) }.card(b) { it.copy(under = listOf(s.seats[1].deck[0])) },
            "with a card its own material" to made.card(a) { it.copy(under = listOf(a)) }, "with materials in a ring" to made.card(a) { it.copy(under = listOf(b)) }.card(b) { it.copy(under = listOf(a)) }.seat(0) { it.copy(monsters = List(5) { null }) },
            "with an owner of no seat" to s.card(a) { it.copy(owner = 2) }, "with an owner below none" to s.card(a) { it.copy(owner = -1) }, "with a controller of no seat" to s.card(a) { it.copy(controller = 2) },
            "with a place of no card" to s.seat(1) { it.copy(hand = it.hand + 77) }, "with a material of no card" to made.card(a) { it.copy(under = listOf(77)) }, "with a card in a Deck twice" to s.seat(0) { it.copy(deck = it.deck + a) }, "with a card in a zone and a pile" to s.seat(1) { it.copy(gy = it.gy + a) },
            "with a card in both Extra Monster Zones" to made.seat(0) { it.copy(monsters = List(5) { null }) }.copy(emz = listOf(a, a)), "with a card in the Field Zone and a hand" to made.seat(0) { it.copy(monsters = List(5) { null }, field = a, hand = it.hand + a) }, "with a card in a Spell Zone and banished" to made.seat(0) { it.copy(monsters = List(5) { null }, spells = listOf(null, a, null, null, null), banished = it.banished + a) },
            "with a card in an Extra Deck twice" to s.seat(1) { it.copy(extra = it.extra + it.extra.take(1)) }, "with a card by another's number" to s.copy(cards = s.cards.toMap() + (a to s.cards.getValue(b))),
            "of one seat" to s.copy(seats = s.seats.take(1)), "of three seats" to s.copy(seats = s.seats + SeatState()), "of four Monster Zones" to s.seat(0) { it.copy(monsters = List(4) { null }) }, "of six Spell and Trap Zones" to s.seat(1) { it.copy(spells = List(6) { null }) }, "of one Extra Monster Zone" to s.copy(emz = listOf(null)),
            "on a turn of no seat" to s.copy(active = 2), "at its last token" to s.copy(nextUid = 2_000_000_000), "past its last token" to s.copy(nextUid = 2_000_000_001), "at its last lock" to s.copy(lastLock = 2_000_000_000), "past its last lock" to s.copy(lastLock = 2_000_000_001),
            "with a lock at the last" to s.copy(locks = listOf(lock.copy(id = 2_000_000_000))), "with a lock past the last" to s.copy(locks = listOf(lock.copy(id = 2_000_000_001))), "with a card in no place" to s.seat(0) { it.copy(deck = it.deck - a) },
        )
        val after = listOf(DuelAction.Chat(0, "x"), DuelAction.Move(b, Place.Pile(0, PileKind.GY)), DuelAction.EndTurn)
        return tables.map { (name, t) -> "a table $name" to DuelCodec.encode(DuelRecord(h.copy(start = t), after.mapIndexed { i, x -> DuelEntry(i, 0L, 0, i, x) })) }.toMap() + ("numbers past the last" to
            DuelCodec.encode(DuelRecord(h, listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1), uid = 1_000_000_001), DuelAction.Lock(0, "x", id = Int.MAX_VALUE), DuelAction.Lock(0, "x", id = 1_000_000_002), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 1), uid = 1_000_000_000), DuelAction.Lock(0, "y", id = 1_000_000_000)).mapIndexed { i, x -> DuelEntry(i, 0L, 0, i, x) })))
    }

    /** The duel files `duel-codec` reads, folded: each build's log played as a duel. */
    private fun oldCases(): List<ParityCase> = buildList {
        val texts = ParityDuel.oldRecords + ("1.0.85 with refusals" to oldLog) + ("a cursor before the end" to """{"header":{"seed":2,"seats":[{"main":[900000001,900000002,900000003]},{}]},"entries":[{"i":0,"action":{"t":"draw","seat":0,"n":2}},{"i":7,"seat":0,"group":4,"action":{"t":"draw","seat":0}},{"i":3,"seat":0,"group":4,"action":{"t":"draw","seat":0}}],"cursor":2}""") +
            ("a fork's table that holds a uid twice" to """{"header":{"start":{"cards":{"1":{"uid":1,"code":5,"owner":0},"2":{"uid":2,"code":6,"owner":0,"under":[1]}},"seats":[{"hand":[1],"monsters":[2,null,null,null,null]},{}],"phase":"MAIN1"}},"entries":[{"i":0,"seat":0,"action":{"t":"move","uid":1,"to":{"t":"pile","seat":0,"kind":"GY"}}},{"i":1,"seat":0,"action":{"t":"move","uid":2,"to":{"t":"pile","seat":0,"kind":"GY"}}}]}""") +
            ("a card its own material" to """{"header":{"start":{"cards":{"1":{"uid":1,"code":5,"owner":0,"pos":"FACE_UP_ATK","under":[1]}},"seats":[{"monsters":[1,null,null,null,null]},{}]}},"entries":[{"i":0,"seat":1,"action":{"t":"chat","seat":1,"text":"x"}}]}""") +
            ("a token on a seat the table has not" to """{"header":{"seats":[{"main":[1]},{}]},"entries":[{"i":0,"seat":0,"action":{"t":"token","seat":0,"to":{"seat":4,"kind":"SPELL"}}}]}""")
        for ((label, text) in texts + unsound().toList()) {
            val r = DuelCodec.decode(text)!!
            val answer = runCatching {
                val g = DuelGame.of(r)
                val (_, refused) = DuelSetup.fold(r.header, r.entries)
                val more = g.act(listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 3)), DuelAction.Lock(0, "z"), DuelAction.Shuffle(0)), 0, by = ai)
                buildJsonObject {
                    put("cursor", g.cursor); put("floor", g.floor)
                    put("state", ParityDuel.out(ParityDuel.stateJson(g.state)))
                    put("refused", buildJsonArray { refused.forEach { add(it) } })
                    put("onField", buildJsonArray { g.state.onField().forEach { add(it) } })
                    put("names", buildJsonArray { for (seat in 0..2) add(com.kaiharimoto.mastertool.core.duel.text.DuelWords.seatName(g.state, seat)) })
                    put("more", sha(recordText(more.game))); put("problem", more.problem?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("initial", sha(stateText(DuelSetup.initial(r.header))))
                    put("opening", buildJsonArray { DuelSetup.opening(r.header).forEach { add(actionText(it)) } })
                }
            }.getOrElse { buildJsonObject { put("throws", true) } }
            add(ParityCase("folded as $label wrote it", buildJsonObject { put("op", "fold"); put("record", text) }, answer))
        }
    }

    /** The page's cache of the log: what it read of each entry, and the table at any entry, as the log is edited. */
    private fun foldCases(): List<ParityCase> = buildList {
        for (seed in 1L..3L) {
            val h = header(200 + seed)
            var g = DuelGame.start(h)
            for ((a, by) in ParityDuel.walk(g.state, seed + 50, 70)) g = runCatching { g.act(listOf(a), by).game }.getOrDefault(g)
            val entries = g.entries
            val folds = DuelFolds(h) { e, before, after, applied -> "${e.i}:${applied}:${before.turn}:${after.cards.size}" }
            // A cut c: the first c entries; -1 every entry; below -1, every entry but the (-c)th. An entry taken out of
            // a log the folds already hold past it is an edit before the end, read again from there.
            val cuts = listOf(10, -1, -41, 40, -41, -1, -6, 3, -1)
            val logs = cuts.map { c ->
                when {
                    c == -1 -> entries
                    c < -1 -> entries.take(-c - 1) + entries.drop(-c)
                    else -> entries.take(c)
                }
            }
            val answers = buildJsonArray {
                for (log in logs) {
                    folds.sync(log)
                    add(buildJsonObject {
                        put("size", folds.size)
                        put("results", buildJsonArray { folds.results().forEach { add(it) } })
                        put("states", buildJsonArray { for (n in listOf(0, 5, 31, 32, 33, 64, 999)) add(sha(stateText(folds.stateAt(n)))) })
                        put("some", buildJsonArray { folds.results(5).forEach { add(it) } })
                    })
                }
            }
            add(ParityCase("folds $seed", buildJsonObject { put("op", "folds"); put("game", recordText(g)); put("cuts", buildJsonArray { cuts.forEach { add(it) } }) }, answers))
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // duel-view
    // ---------------------------------------------------------------------------------------------------------

    private fun view(): ParityLane = ParityLane(
        "duel-view",
        "DuelView.of, veil; DuelSight sees, onChain, knowers; DuelReach hidden, refusal, check, inHandOrDeck; DuelFork source, table; DuelSeats",
        buildList {
            for (seed in (1L..16L) + ParityStir.made("duel-view-walk", 4) { i, _ -> listOf(30_000L + i) }) {
                val start = DuelGame.start(header(300 + seed, solo = seed % 5 == 0L, opening = seed % 4 == 0L))
                val steps = ParityDuel.walk(start.state, seed + 300, if (seed > 16) 120 else 30)
                var s = start.state
                val answers = buildJsonArray {
                    for ((a, by) in steps) {
                        add(buildJsonObject {
                            put("hashes", buildJsonArray { for (viewer in listOf(null, 0, 1)) add(Provenance.viewHash(s, viewer, 300 + seed)) })
                            put("refusals", buildJsonArray { for (seat in 0..1) add(DuelReach.refusal(s, seat, a)?.let { JsonPrimitive(it) } ?: JsonNull) })
                            put("hidden", s.cards.keys.joinToString(",") { u -> (listOf(0, 1).count { DuelReach.hidden(s, u, it) } + 10 * listOf(0, 1).count { DuelReach.inHandOrDeck(s, u, it) }).toString() })
                            put("onChain", buildJsonArray { for (u in s.cards.keys) if (DuelSight.onChain(s, u)) add(u) })
                        })
                        s = (runCatching { DuelRules.apply(s, a, by) }.getOrNull() as? Outcome.Ok)?.state ?: s
                    }
                }
                add(
                    ParityCase(
                        "views along walk $seed", buildJsonObject { put("op", "walk"); put("game", json.encodeToString(DuelHeader.serializer(), start.header)); put("steps", buildJsonArray { steps.forEach { (a, by) -> add(buildJsonObject { put("a", actionText(a)); put("by", by?.let { JsonPrimitive(it) } ?: JsonNull) }) } }) },
                        buildJsonObject {
                            put("answers", answers)
                            put("views", buildJsonArray { for (viewer in listOf(null, 0, 1)) add(sha(json.encodeToString(DuelView.serializer(), DuelView.of(s, viewer, 300 + seed)))) })
                            put("check", buildJsonArray { for (seat in 0..1) add(runCatching { DuelReach.check(start.state, seat, steps.map { it.first }) }.fold({ it?.let { JsonPrimitive(it) } ?: JsonNull }, { JsonPrimitive("throws") })) })
                        },
                    ),
                )
            }
            for (secret in listOf(0L, 1L, -1L, 300L, Long.MIN_VALUE)) {
                add(ParityCase("veils by $secret", buildJsonObject { put("op", "veil"); put("secret", secret) }, buildJsonArray { for (uid in listOf(0, 1, 7, 1001, 100_000, -5, Int.MAX_VALUE)) for (epoch in listOf(0, 1, 2, -1, Int.MAX_VALUE)) add(DuelView.veil(secret, uid, epoch)) }))
            }
            // Forks of games along a walk: the seat's view, its decklist, and the fork's own table.
            for (seed in (1L..8L) + ParityStir.made("duel-fork-walk", 8) { i, _ -> listOf(40_000L + i) }) {
                var g = DuelGame.start(header(400 + seed).let { it.copy(seats = it.seats.map { s -> s.copy(main = s.main + s.extra) }) })
                for ((a, by) in ParityDuel.walk(g.state, seed + 400, if (seed > 8) 90 else 25)) g = runCatching { g.act(listOf(a), by).game }.getOrDefault(g)
                for (knows in listOf("self", "full", "opponent", "auto")) for (seat in 0..1) {
                    val src = DuelFork.source(g, seat, knows)
                    val fork = DuelFork.table(src, seed * 13 + seat, "fork-$seed")
                    add(
                        ParityCase(
                            "fork $seed of seat $seat knowing $knows", buildJsonObject { put("op", "fork"); put("game", recordText(g)); put("seat", seat); put("knows", knows); put("seed", seed * 13 + seat) },
                            buildJsonObject {
                                put("view", sha(json.encodeToString(DuelView.serializer(), src.view)))
                                put("header", ParityDuel.out(el(json.encodeToString(DuelHeader.serializer(), src.header.copy(start = null)))))
                                put("fork", sha(DuelCodec.encode(fork.record())))
                            },
                        ),
                    )
                }
            }
            // Views of tables a file made.
            for ((label, text) in listOf(
                "a card its own material" to """{"cards":{"1":{"uid":1,"code":5,"owner":0,"under":[1]}},"seats":[{"monsters":[1,null,null,null,null]},{}]}""",
                "a uid with no card" to """{"seats":[{"hand":[9]},{}]}""",
                "materials of materials" to """{"cards":{"1":{"uid":1,"code":5,"owner":0,"under":[2]},"2":{"uid":2,"code":6,"owner":1,"under":[3]},"3":{"uid":3,"code":7,"owner":1,"pos":"FACE_DOWN_DEF"}},"seats":[{"monsters":[1,null,null,null,null]},{}],"seen":{"3":[1]},"epoch":{"3":4}}""",
                "a hand before the roll" to """{"cards":{"1":{"uid":1,"code":5,"owner":0}},"seats":[{"hand":[1]},{}],"opening":{}}""",
                "a hand on the chain" to """{"cards":{"1":{"uid":1,"code":5,"owner":0},"2":{"uid":2,"code":6,"owner":1}},"seats":[{"hand":[1]},{"hand":[2]}],"chain":[{"seat":0,"uid":1,"targets":[2]}],"arrows":[{"seat":1,"from":2,"to":[1]}],"attacks":[{"seat":1,"attacker":2,"target":1}],"resolved":[2]}""",
                "a deck with a known card" to """{"cards":{"1":{"uid":1,"code":5,"owner":0},"2":{"uid":2,"code":6,"owner":0}},"seats":[{"deck":[1,2]},{}],"seen":{"2":[0,1]}}""",
                "three seats" to """{"cards":{"1":{"uid":1,"code":5,"owner":2}},"seats":[{},{},{"hand":[1]}]}""",
            )) {
                val s = json.decodeFromString(DuelState.serializer(), text)
                val answer = buildJsonArray {
                    for (viewer in listOf(null, 0, 1, 2)) add(runCatching { ParityDuel.out(el(json.encodeToString(DuelView.serializer(), DuelView.of(s, viewer, 5L)))) }.getOrElse { buildJsonObject { put("throws", true) } })
                    add(buildJsonArray { for (u in s.cards.keys) add(buildJsonArray { for (viewer in listOf(null, 0, 1)) add(DuelSight.sees(s, u, viewer)) }) })
                }
                add(ParityCase("a view of $label", buildJsonObject { put("op", "table"); put("table", text) }, answer))
            }
            // What a seat may do to the other's hidden cards, one action at a time.
            val hidden = """{"cards":{"1":{"uid":1,"code":5,"owner":0},"2":{"uid":2,"code":6,"owner":0,"pos":"FACE_UP_ATK"},"1001":{"uid":1001,"code":7,"owner":1},"1002":{"uid":1002,"code":8,"owner":1},"1003":{"uid":1003,"code":9,"owner":1,"pos":"FACE_DOWN_DEF"},"100000":{"uid":100000,"code":0,"owner":1,"pos":"FACE_DOWN_DEF","token":true,"name":"Made-up Token","atk":5,"def":6}},"seats":[{"hand":[1],"monsters":[2,null,null,null,null]},{"hand":[1001],"deck":[1002],"monsters":[1003,100000,null,null,null]}],"seen":{"1002":[1]}}"""
            val hs = json.decodeFromString(DuelState.serializer(), hidden)
            val reachActions = listOf(
                DuelAction.Move(1001, Place.Pile(0, PileKind.GY)), DuelAction.Move(1001, Place.Pile(0, PileKind.BANISHED)), DuelAction.Move(1001, Place.Pile(0, PileKind.HAND)),
                DuelAction.Move(1003, Place.Zone(1, ZoneKind.MONSTER, 4)), DuelAction.Move(1003, Place.Zone(1, ZoneKind.MONSTER, 4), CardPosition.FACE_DOWN_DEF),
                DuelAction.Move(1003, Place.Zone(0, ZoneKind.MONSTER, 4), CardPosition.FACE_DOWN_DEF), DuelAction.Move(1003, Place.Under(2)), DuelAction.Move(100_000, Place.Void),
                DuelAction.Position(1003, CardPosition.FACE_UP_ATK), DuelAction.Position(1003, CardPosition.FACE_DOWN_ATK), DuelAction.ChainAdd(0, 1003), DuelAction.ChainAdd(0, 2, targets = listOf(1001)),
                DuelAction.ChainAdd(0, 2, targets = listOf(1002)), DuelAction.Target(0, 2, listOf(1003)), DuelAction.Target(0, 2, listOf(1002)), DuelAction.Reveal(0, listOf(1, 2)), DuelAction.Reveal(0, listOf(1003)), DuelAction.Reveal(0, listOf(77)),
                DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, over = true), DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK),
                DuelAction.Move(1001, Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, over = true), DuelAction.Move(1003, Place.Zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_DOWN_ATK, over = true),
                DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, over = true), DuelAction.Move(1, Place.Pile(1, PileKind.GY), over = true),
                DuelAction.Move(1, Place.Zone(7, ZoneKind.MONSTER, 0), over = true), DuelAction.Move(1, Place.Zone(1, ZoneKind.MONSTER, 9), over = true), DuelAction.Move(1001, Place.Zone(0, ZoneKind.EMZ, 0), over = true),
            )
            add(
                ParityCase(
                    "reach", buildJsonObject { put("op", "reach"); put("table", hidden); put("actions", buildJsonArray { reachActions.forEach { add(actionText(it)) } }) },
                    buildJsonObject {
                        put("refusals", buildJsonArray { for (a in reachActions) for (seat in 0..1) add(DuelReach.refusal(hs, seat, a)?.let { JsonPrimitive(it) } ?: JsonNull) })
                        put("checks", buildJsonArray {
                            for (k in reachActions.indices) {
                                for (seat in 0..1) add(DuelReach.check(hs, seat, listOf(DuelAction.Draw(seat, 9)) + reachActions.drop(k))?.let { JsonPrimitive(it) } ?: JsonNull)
                                add(DuelReach.check(hs, 0, listOf(DuelAction.Phase(DuelPhase.MAIN1)) + reachActions.drop(k))?.let { JsonPrimitive(it) } ?: JsonNull)
                            }
                        })
                        put("views", buildJsonArray { for (viewer in listOf(null, 0, 1)) add(ParityDuel.out(el(json.encodeToString(DuelView.serializer(), DuelView.of(hs, viewer, 9L))))) })
                    },
                ),
            )
            // The order a java.util.HashMap holds a fork's cards in, as its table grows.
            for ((label, keys) in listOf(
                "a seat's cards" to (1..40).toList() + (601..630).toList() + (1001..1040).toList() + (1601..1620).toList(),
                "a crowded bucket" to (0..12).map { it * 16 } + (1..30).toList(),
                "a crowded bucket at 32" to (0..10).map { it * 32 + 3 } + (40..60).toList(),
                // A crowded bucket grows a table well under its load, so the order is a larger table's for good.
                "nine in one bucket" to (0..8).map { it * 16 },
                "ten in one bucket, crowded twice" to (0..9).map { it * 32 },
                "the edges of each size" to (1..12).toList(), "thirteen" to (1..13).toList(), "forty-eight" to (100 downTo 53).toList(), "forty-nine" to (100 downTo 52).toList(),
                "tokens and negatives" to listOf(100_000, 100_001, 165_536, 65_536, -1, -65_536, 7, 1007, 0, Int.MAX_VALUE, Int.MIN_VALUE),
                "a key twice" to listOf(5, 21, 5, 37, 21),
            )) {
                val map = HashMap<Int, Int>()
                keys.forEach { map[it] = it }
                add(ParityCase("hash order of $label", buildJsonObject { put("op", "hashOrder"); put("keys", buildJsonArray { keys.forEach { add(it) } }) }, buildJsonArray { map.keys.forEach { add(it) } }))
            }
            // Whose cards the person plays.
            add(
                ParityCase(
                    "seats", buildJsonObject { put("op", "seats") },
                    buildJsonArray {
                        for (knowledge in listOf("all", "seat", "All", "")) for (networked in listOf(false, true)) for (aiSeated in listOf(false, true)) add(DuelSeats.playsBoth(DuelPrefs(knowledge = knowledge), networked, aiSeated))
                        for (solo in listOf(false, true)) for (pile in 0..1) for (bottom in 0..1) for (both in listOf(false, true)) add(DuelSeats.stripPlays(DuelState(solo = solo), pile, bottom, both))
                    },
                ),
            )
        },
    )
}

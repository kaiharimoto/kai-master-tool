package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCheckpoints
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.ResponseWindow
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.effects.Ban
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.Deed
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxEvent
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxLink
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxRules
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import com.kaiharimoto.mastertool.core.duel.effects.FxState
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.LevelChange
import com.kaiharimoto.mastertool.core.duel.effects.Negation
import com.kaiharimoto.mastertool.core.duel.effects.OptUse
import com.kaiharimoto.mastertool.core.duel.effects.Pending
import com.kaiharimoto.mastertool.core.duel.effects.ProcKind
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Interruptions
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Options
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TableKey
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.MapMoves
import com.kaiharimoto.mastertool.core.duel.match.AiMatch
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchReferee
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.match.SeatDoor
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.search.BattlePlan
import com.kaiharimoto.mastertool.core.duel.search.Carry
import com.kaiharimoto.mastertool.core.duel.search.Deciders
import com.kaiharimoto.mastertool.core.duel.search.GateRecord
import com.kaiharimoto.mastertool.core.duel.search.PlayAround
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.Regret
import com.kaiharimoto.mastertool.core.duel.search.Root
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.SearchVersion
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.SearchWords
import com.kaiharimoto.mastertool.core.duel.search.Seen
import com.kaiharimoto.mastertool.core.duel.search.TableCue
import com.kaiharimoto.mastertool.core.duel.search.TurnLine
import com.kaiharimoto.mastertool.core.duel.search.TurnOption
import com.kaiharimoto.mastertool.core.duel.search.TurnSearch
import com.kaiharimoto.mastertool.core.duel.search.TurnStep
import com.kaiharimoto.mastertool.core.duel.search.TurnValue
import com.kaiharimoto.mastertool.core.duel.search.ValueTuning
import com.kaiharimoto.mastertool.core.duel.search.ValueWeights
import com.kaiharimoto.mastertool.core.duel.search.Worlds
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.BradleyTerry
import com.kaiharimoto.mastertool.core.duel.search.ladder.GreedyPlayer
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGame
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGate
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderMatch
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderReading
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRoster
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRun
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainGate
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs

/*
 * R4.3, the duel's search (docs/rust/R4.md): the moves a search tries and the key of a table (`search-moves`), a turn's
 * value and the board it reads (`search-value`), the Battle Phase planned (`search-battle`), the turn's search and its
 * line (`search-turn`), what a seat has seen, its worlds and a decision across them (`search-worlds`), the versions
 * (`search-versions`), the ladder's games (`search-ladder`) and its ratings (`search-ratings`). Every card is FxRef's,
 * made-up passcodes 900000001 to 900000101, on the ladder's own bench.
 *
 * A table is handed over as a duel file and read back through the bench's kit, on both sides. The ladder's games are
 * played here by the ladder's own players at its own table; each player's door is recorded (what it asked, and what the
 * table answered, and where the table stood after), and the port's players are cued again through a door that answers
 * from the record: the port must ask the same, call for call. The search's effort is the player's Fast, cut short by
 * a count of its own `cancelled` checks a decision (a debug build makes a Fast decision in seconds), and the game is
 * capped at two turns.
 *
 * A double held exactly is written as its bits in hex. One that passed through `exp` or `ln` (the ladder's ratings) is
 * written `near`, the runner declaring the tolerance; whatever is decided from such a value is exact, and no case is
 * written whose value lies within twice that tolerance of the line it is judged against.
 */
internal object ParityDuelSearch {
    fun lanes(): List<ParityLane> = listOf(moves(), value(), battle(), turn(), worlds(), versions(), words(), cues(), ladder(), ratings()).map { l ->
        ParityLane(l.name, l.kotlin, l.cases.map { c -> ParityCase(c.name, c.input, packed(c.expect), c.note) })
    }

    // ---- packing, as ParityEffects packs ------------------------------------------------------------------------

    private const val MOST_NODES = 400
    private const val MOST_PACKED = 64

    private fun nodes(e: JsonElement): Int = when (e) {
        is JsonObject -> 1 + e.values.sumOf { nodes(it) }
        is JsonArray -> 1 + e.sumOf { nodes(it) }
        else -> 1
    }

    private fun packed(expect: JsonElement): JsonElement = if (nodes(expect) <= MOST_NODES) expect else pack(ParityDuel.out(expect))

    private fun pack(e: JsonElement): JsonElement = when {
        (e is JsonObject || e is JsonArray) && nodes(e) <= MOST_PACKED -> JsonPrimitive(buildString { canonical(e, this) })
        e is JsonObject -> JsonObject(e.mapValues { (_, v) -> pack(v) })
        e is JsonArray -> JsonArray(e.map { pack(it) })
        else -> e
    }

    private fun canonical(e: JsonElement, out: StringBuilder) {
        when (e) {
            is JsonObject -> {
                out.append('{')
                e.keys.sorted().forEachIndexed { i, k ->
                    if (i > 0) out.append(',')
                    quoted(k, out)
                    out.append(':')
                    canonical(e.getValue(k), out)
                }
                out.append('}')
            }
            is JsonArray -> {
                out.append('[')
                e.forEachIndexed { i, v ->
                    if (i > 0) out.append(',')
                    canonical(v, out)
                }
                out.append(']')
            }
            is JsonPrimitive -> if (e.isString) quoted(e.content, out) else out.append(e.content)
        }
    }

    private fun quoted(s: String, out: StringBuilder) {
        val hex = "0123456789abcdef"
        out.append('"')
        for (c in s) {
            when {
                c == '"' -> out.append("\\\"")
                c == '\\' -> out.append("\\\\")
                c == '\n' -> out.append("\\n")
                c == '\r' -> out.append("\\r")
                c == '\t' -> out.append("\\t")
                c == '\b' -> out.append("\\b")
                c == '\u000c' -> out.append("\\f")
                c < ' ' -> out.append("\\u00").append(hex[c.code shr 4]).append(hex[c.code and 15])
                else -> out.append(c)
            }
        }
        out.append('"')
    }

    // ---- words -------------------------------------------------------------------------------------------------

    private val kit get() = Bench.kit

    /** A double held exactly: its bits in hex. */
    private fun hex(x: Double): String = java.lang.Long.toHexString(x.toBits()).padStart(16, '0')

    /** A double held within the runner's tolerance. */
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", hex(x)) }

    private fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun opt(n: Int?): JsonElement = n?.let { JsonPrimitive(it) } ?: JsonNull

    /** A move in a word: `a1234:e1`, `n1234`, `s1234`, `p1234:0`, `fEND`, `x`, `r`. */
    private fun mv(m: FxMove): String = when (m) {
        is FxMove.Activate -> "a${m.uid}:${m.effect}"
        is FxMove.NormalSummon -> (if (m.set) "s" else "n") + m.uid
        is FxMove.Procedure -> "p${m.uid}:${m.proc}"
        is FxMove.Phase -> "f" + m.to.name
        FxMove.Pass -> "x"
        FxMove.Resolve -> "r"
    }

    private fun answers(a: List<List<Int>>): String = a.joinToString(";") { it.joinToString(",") }

    /** A step of a line in a word. */
    private fun step(s: TurnStep): String = when (s) {
        is TurnStep.Move -> "M${s.seat}:${mv(s.move)}:${answers(s.answers)}:${s.card ?: "-"}"
        is TurnStep.Sets -> "S" + s.uids.joinToString(",")
        is TurnStep.Attack -> "A${s.step.attack.attacker}>${s.step.attack.target ?: "d"}:${s.step.actions.size}"
    }

    fun root(r: Root): String = when (r) {
        is Root.Move -> "m:" + mv(r.move)
        is Root.End -> "e:" + r.sets.joinToString(",")
        Root.Battle -> "b"
        Root.LetGo -> "l"
        is Root.Attack -> "t:${r.attacker}>${r.target ?: "d"}"
    }

    private fun traits(b: BoardTraits): String =
        listOf(b.interruptions, b.negates, b.removal, b.bodies, b.set, b.hand, b.gy, b.banished, b.handInterruptions).joinToString(",")

    private fun parts(p: TurnValue.Parts): String =
        traits(p.mine) + "|" + listOf(p.theirBodies, p.theirInterruptions, p.dealt, p.taken).joinToString(",") + "|" + p.won + "," + p.lost

    /** Never through a Double: a key whose bits are a NaN's would be written as every other NaN is. */
    private fun keyText(k: TableKey.Key): String = listOf(k.a, k.b).joinToString(":") { java.lang.Long.toHexString(it).padStart(16, '0') }

    // ---- tables ------------------------------------------------------------------------------------------------

    /** A game as the port reads it back: its file, read through the codec, so both sides start from the same table. */
    private fun reread(g: DuelGame): DuelGame = DuelGame.of(DuelCodec.decode(DuelCodec.encode(g.record()))!!)

    /** [g]'s engine table through the bench's kit, the engine's state folded from its log. */
    private fun tableOf(g: DuelGame): FxTable =
        FxTable(g.state, FxFold.fold(g.header, g.played, kit.book, kit.facts, g.state), kit.book, kit.facts, g.header.seed)

    private class Laid(val name: String, val game: DuelGame) {
        val t: FxTable by lazy { tableOf(game) }
        fun input(): JsonObject = buildJsonObject { put("record", DuelCodec.encode(game.record())) }
    }

    private fun slot(code: Int, index: Int, pos: CardPosition = CardPosition.FACE_UP_ATK, kind: ZoneKind = ZoneKind.MONSTER) = FxRef.Slot(code, index, pos, kind)

    private fun laid(name: String, you: FxRef.Side, them: FxRef.Side, turn: Int, active: Int, phase: DuelPhase, seed: Long = 7L) =
        Laid(name, reread(FxRef.game(you, them, turn, active, phase, FxRef.book, seed).first))

    /** The layouts every lane asks: FxRef's full table, the play-around set's, and a few made for battle and Sets. */
    private val layouts: List<Laid> by lazy {
        val r = FxRef
        listOf(
            Laid("full 3", reread(r.full(3).first)),
            laid(
                "bait", FxRef.Side(hand = listOf(r.CALL, r.OATH), deck = listOf(r.SCOUT, r.KNIGHT, r.PAWN)),
                FxRef.Side(hand = listOf(r.WARD), field = listOf(slot(r.WARDEN, 0)), deck = List(5) { r.PAWN }), 2, 0, DuelPhase.MAIN1,
            ),
            laid(
                "battle", FxRef.Side(field = listOf(slot(r.KNIGHT, 0), slot(r.COLOSSUS, 1), slot(r.PAWN, 2, CardPosition.FACE_UP_DEF), slot(r.WARDEN, 3)), deck = List(5) { r.PAWN }),
                FxRef.Side(field = listOf(slot(r.PAWN, 0), slot(r.WARDEN, 1, CardPosition.FACE_DOWN_DEF), slot(r.LAMP, 2, CardPosition.FACE_UP_DEF), slot(r.SCOUT, 3)), deck = List(5) { r.PAWN }),
                3, 0, DuelPhase.BATTLE,
            ),
            laid(
                "direct", FxRef.Side(field = listOf(slot(r.KNIGHT, 0), slot(r.PAWN, 1), slot(r.SCOUT, 2, CardPosition.FACE_DOWN_DEF)), deck = List(5) { r.PAWN }),
                FxRef.Side(hand = listOf(r.WARD), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.BATTLE,
            ),
            laid(
                "sets", FxRef.Side(hand = listOf(r.SNARE, r.SNARE, r.FLASH, r.DENIAL, r.CROSSROADS, r.FLASH, r.PAWN), field = listOf(slot(r.EDICT, 0, kind = ZoneKind.SPELL)), deck = List(5) { r.PAWN }),
                FxRef.Side(hand = listOf(r.WARD), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.MAIN1,
            ),
            laid(
                "their turn", FxRef.Side(hand = listOf(r.WARD, r.VEIL, r.ECHO), field = listOf(slot(r.SNARE, 0, CardPosition.FACE_DOWN_DEF, ZoneKind.SPELL)), deck = List(5) { r.PAWN }),
                FxRef.Side(hand = listOf(r.SCOUT, r.CALL, r.LAMP, r.OATH), deck = listOf(r.SCOUT, r.KNIGHT, r.PAWN, r.LAMP)), 4, 1, DuelPhase.MAIN1,
            ),
            laid(
                "small", FxRef.Side(hand = listOf(r.LAMP, r.PAWN), deck = List(5) { r.PAWN }),
                FxRef.Side(field = listOf(slot(r.PAWN, 0)), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.MAIN1,
            ),
        )
    }

    /** Points of the ladder's games where a seat was cued, read back from their files: real bench positions. */
    private val snapshots: List<Laid> by lazy {
        val out = ArrayList<Laid>()
        for (g in games) {
            var taken = 0
            for ((i, cue) in g.cues.withIndex()) {
                if (cue.kind != "PLAY" && cue.kind != "CHAIN" && cue.kind != "RESPOND") continue
                if (taken >= 4) break
                val at = g.at(cue.start)
                if (at.state.phase != DuelPhase.MAIN1 && at.state.phase != DuelPhase.BATTLE && at.state.chain.isEmpty()) continue
                out += Laid("${g.name} cue $i", reread(at.copy(state = at.state.copy(window = null))))
                taken++
            }
        }
        out
    }

    /** [from] after [seat] makes the first move [pick] names, each choice its first answer: a table made by the engine. */
    private fun after(name: String, from: Laid, seat: Int, pick: (FxTable, FxMove) -> Boolean): Laid {
        val t = from.t.current()
        val m = FxEngine.moves(t, seat).first { pick(t, it) }
        val answers = ArrayList<List<Int>>()
        FxEngine.play(t, seat, m) { d -> Deciders.first(d).also { answers += it } }
        val played = TurnLine.play(from.game, from.t, seat, listOf(TurnStep.Move(seat, m, answers)))
        require(played.problem == null) { "$name: ${played.problem}" }
        return Laid(name, reread(played.game.copy(state = played.game.state.copy(window = null))))
    }

    /** [t] after [mover] makes [m], each choice its first answer unless [chooser] says otherwise. */
    private fun stepped(t: FxTable, mover: Int, m: FxMove, chooser: Chooser = Chooser { d -> Deciders.first(d) }): FxTable {
        val p = FxEngine.play(t, mover, m, chooser) as FxPlay.Done
        return FxTable(p.state, p.fx, t.book, t.facts, t.seed).current()
    }

    /** Whether, once [seat] plays [code] on [l] and each seat lets the chain resolve, a choice falls to a seat not making the move. */
    private fun otherChooses(l: Laid, seat: Int, code: Int): Boolean {
        var t = l.t.current()
        var other = false
        val watch = { mover: Int -> Chooser { d -> if (Deciders.of(d, t.state, mover) != mover) other = true; Deciders.first(d) } }
        t = stepped(t, seat, FxEngine.moves(t, seat).first { it is FxMove.Activate && t.state.cards[it.uid]?.code == code }, watch(seat))
        var guard = 0
        while (!other && t.state.chain.isNotEmpty() && guard++ < 20) {
            val mover = FxEngine.next(t)
            t = stepped(t, mover, FxEngine.moves(t, mover).first { it == FxMove.Pass || it == FxMove.Resolve }, watch(mover))
        }
        return other
    }

    /**
     * Tables made for a rule no other table reaches, each held to it here: the other seat's answer to an activation (its
     * way on, once it lets the moment go, is Resolve alone; its answer and its letting go come to different values), and a
     * choice inside the seat's own move that falls to the other seat (their trigger, which its Resolve sets off).
     */
    private val made: List<Laid> by lazy {
        val r = FxRef
        val asked = laid(
            "their answer", FxRef.Side(hand = listOf(r.WARD, r.VEIL, r.ECHO), deck = List(5) { r.PAWN }),
            FxRef.Side(hand = listOf(r.OATH, r.SCOUT), deck = listOf(r.SCOUT, r.KNIGHT, r.PAWN, r.LAMP)), 4, 1, DuelPhase.MAIN1,
        )
        val answer = after("their answer", asked, 1) { t, m -> m is FxMove.Activate && t.state.cards[m.uid]?.code == r.OATH }
        val at = answer.t.current()
        require(FxEngine.next(at) == 0 && FxEngine.moves(at, 0).any { it is FxMove.Activate }) { "their answer: seat 0 may answer" }
        // Once it answers and the moment is let go, its link resolves in the pass, and the turn's own link waits on Resolve alone.
        val answered = stepped(stepped(stepped(at, 0, FxEngine.moves(at, 0).first { it is FxMove.Activate }), 1, FxMove.Pass), 0, FxMove.Pass)
        require(FxEngine.next(answered) == 1 && FxEngine.moves(answered, 1) == listOf(FxMove.Resolve)) { "their answer: Resolve alone lets it go" }
        val ember = laid(
            "an ember", FxRef.Side(hand = listOf(r.FLASH), deck = List(5) { r.PAWN }),
            FxRef.Side(field = listOf(slot(r.EMBER, 0)), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.MAIN1,
        )
        require(otherChooses(ember, 0, r.FLASH)) { "an ember: a choice inside the seat's move falls to the other seat" }
        listOf(answer, ember)
    }

    /** Tables strewn by a stir, some of them a few of the engine's moves on; none in an ordinary run. */
    private val strewn: List<Laid> by lazy {
        ParityStir.made("search-strewn", 8) { i, r ->
            var at = Laid("strewn $i", reread(ParityEffects.strewn(r, "strewn $i").make().first))
            repeat(r.below(5)) { k ->
                val t = at.t.current()
                val seat = FxEngine.next(t)
                val m = FxEngine.moves(t, seat).ifEmpty { return@repeat }.let { it[r.below(it.size)] }
                at = runCatching { after("strewn $i, $k on", at, seat) { _, one -> one == m } }.getOrDefault(at)
            }
            listOf(at)
        }
    }

    private val tables: List<Laid> by lazy { layouts + snapshots + made + strewn }

    /** The same tables for a match's own door, which plays the engine's moves on them. */
    fun games(): List<Pair<String, DuelGame>> = tables.map { it.name to it.game }

    // ---- search-moves -------------------------------------------------------------------------------------------

    /** Every move's choices, made with each first answer as the search's tape makes them: each decision's answers. */
    private fun tapes(t: FxTable, seat: Int, moves: List<FxMove>): JsonArray = buildJsonArray {
        val options = Options(false)
        val key = TableKey(t, false)
        val inert = { uid: Int -> kit.inertUid(uid, t) }
        for (m in moves) {
            val asked = ArrayList<String>()
            val p = runCatching {
                FxEngine.play(t, seat, m, object : Chooser {
                    override fun choose(d: Decision): List<Int> {
                        val opts = options.of(key, d, inert)
                        val a = opts.firstOrNull() ?: Chooser.CANCEL
                        asked += opts.joinToString("/") { it.joinToString(",") } + (if (Options(false).inertUse(d, a, inert)) "!" else "") +
                            "@" + Deciders.of(d, t.state, seat) + ":" + Deciders.first(d).joinToString(",")
                        return a
                    }
                    override fun told(d: Decision, answer: List<Int>) {
                        asked += "told " + answer.joinToString(",") + (if (Options(false).inertUse(d, answer, inert)) "!" else "")
                    }
                })
            }.getOrNull()
            add(buildJsonObject {
                put("move", mv(m))
                put("asked", strs(asked))
                put("done", p is FxPlay.Done)
            })
        }
        add(buildJsonObject { put("truncated", options.truncated) })
    }

    private fun moves(): ParityLane = ParityLane(
        "search-moves",
        "core/duel/mapper/MapMoves.kt, core/duel/effects/goldfish/GoldfishTable.kt (TableKey, Options), GoldfishDeck.kt (GoldfishKit)",
        buildList {
            for (laid in tables) {
                val t = laid.t
                val open = FxRules.open(t)
                val uids = t.state.cards.keys.sorted()
                add(ParityCase(
                    "${laid.name}: the key", buildJsonObject { put("op", "key"); put("record", laid.input().getValue("record")) },
                    buildJsonObject {
                        for (ordered in listOf(false, true)) {
                            val k = TableKey(t, ordered)
                            put(if (ordered) "ordered" else "plain", buildJsonObject {
                                put("text", Sha256.hex(k.build()))
                                put("stored", keyText(k.stored()))
                                put("key", keyText(k.key()))
                                put("tokens", Sha256.hex(uids.joinToString(";") { k.token(it) }))
                            })
                        }
                        put("inert", ints(uids.filter { kit.inertUid(it, t) }))
                        put("known", ints(uids.mapNotNull { t.state.cards[it]?.code }.distinct().sorted().filter { kit.known(it) }))
                    },
                ))
                for (seat in 0..1) {
                    val plain = MapMoves.distinct(t, seat, open)
                    val ordered = MapMoves.distinct(t, seat, !open, ordered = true)
                    val sets = MapMoves.setChoices(t, kit, seat)
                    add(ParityCase(
                        "${laid.name}: seat $seat's moves", buildJsonObject { put("op", "moves"); put("record", laid.input().getValue("record")); put("seat", seat) },
                        buildJsonObject {
                            put("distinct", strs(plain.map(::mv)))
                            put("flipped", strs(ordered.map(::mv)))
                            put("sets", strs(sets.ways.map { (s, table) -> s.joinToString(",") + "=" + keyText(TableKey(table, false).key()) }))
                            put("cut", sets.cut)
                            put("tapes", tapes(t, seat, plain))
                        },
                    ))
                }
            }
            // Who makes a choice, and its first answer, on decisions made by hand: the edges no bench table asks.
            val laid = layouts.first { it.name == "their turn" }
            val s = laid.t.state
            val mine = s.cards.values.filter { it.controller == 0 }.minOf { it.uid }
            val theirs = s.cards.values.filter { it.controller == 1 }.minOf { it.uid }
            val gone = s.cards.keys.max() + 1000
            add(ParityCase(
                "who chooses, and the first answer",
                buildJsonObject { put("op", "deciders"); put("record", laid.input().getValue("record")); put("uids", ints(listOf(mine, theirs, gone))) },
                buildJsonObject {
                    put("decisions", strs(deciders(mine, theirs, gone).map { d -> Deciders.first(d).joinToString(",") + "@" + Deciders.of(d, s, 0) + "/" + Deciders.of(d, s, 1) }))
                },
            ))
        },
    )

    /** Decisions made by hand, the runner's list too: [mine] a card of seat 0's, [theirs] one of seat 1's, [gone] no card's uid. */
    private fun deciders(mine: Int, theirs: Int, gone: Int): List<Decision> {
        fun src(u: Int) = FxSource(u, "e1")
        val pend = Pending(theirs, FxRef.ECHO, "e1", 1, false, FxEvent(Event.SENT_TO_GY, theirs, 1))
        return listOf(
            Decision.Cards("Up to", listOf(5, 6, 7), 0, 2),
            Decision.Cards("None there", emptyList(), 0, 1),
            Decision.Cards("Too few", listOf(5), 2, 2),
            Decision.Cards("Three", listOf(5, 6, 7, 8), 3, 4),
            Decision.Cards("Theirs, by you", listOf(5, 6), 1, 1, effect = src(theirs), by = 0),
            Decision.Cards("Theirs", listOf(5, 6), 1, 1, effect = src(theirs)),
            Decision.Cards("Gone", listOf(5, 6), 1, 1, effect = src(gone)),
            Decision.Zone(emptyList(), effect = src(theirs)),
            Decision.Position(mine, listOf(CardPosition.FACE_UP_ATK, CardPosition.FACE_UP_DEF)),
            Decision.Order(listOf(pend, pend.copy(uid = mine)), by = 1),
            Decision.Order(listOf(pend)),
            Decision.YesNo("Use?", effect = src(theirs)),
            Decision.YesNo("Use?", effect = src(theirs), by = 0),
            Decision.Option(listOf("A", "B"), effect = src(gone)),
            Decision.Declare(DeclareKind.ATTRIBUTE, listOf("LIGHT"), effect = src(mine)),
        )
    }

    // ---- search-value -------------------------------------------------------------------------------------------

    private val weightsTried: List<Pair<String, ValueWeights>> by lazy {
        listOf("v0" to ValueWeights()) + ValueTuning.steps().take(8).map { s -> s to ValueTuning.apply(SearchVersions.V0, s, 2).weights } +
            listOf("odd" to ValueWeights(interruptions = 0.1, negates = 0.7, bodies = 1.3, set = 2.9, hand = 0.3, handTraps = 1.7, damage = 0.9, taken = 1.1, theirBodies = 0.3, theirInterruptions = 7.0))
    }

    private fun value(): ParityLane = ParityLane(
        "search-value",
        "core/duel/search/TurnValue.kt, core/duel/mapper/BoardRead.kt (BoardTraits), core/duel/effects/goldfish/EndBoard.kt (Interruptions)",
        buildList {
            for (laid in tables) {
                val t = laid.t
                val hand0 = t.state.seats[0].hand
                for (seat in 0..1) {
                    for (fodder in listOf(emptySet(), hand0.take(2).toSet()).distinct()) {
                        add(ParityCase(
                            "${laid.name}: seat $seat, fodder ${fodder.sorted()}",
                            buildJsonObject { put("record", laid.input().getValue("record")); put("seat", seat); put("fodder", ints(fodder.sorted())) },
                            buildJsonObject {
                                val p = TurnValue.V0.parts(t, seat, fodder)
                                put("parts", parts(p))
                                put("words", TurnValue.words(p))
                                put("theirs", traits(BoardTraits.of(t, 1 - seat)))
                                put("groups", strs(Interruptions.groups(t, seat).map { (k, v) -> "$k=${v.first}:${v.second}" }))
                                put("values", strs(weightsTried.map { (n, w) -> n + "=" + hex(TurnValue(w).of(t, seat, fodder)) }))
                            },
                        ))
                    }
                }
            }
            // The words of every kind of end, and the sum's order of operations, on parts written here.
            val r = SplitMix(43)
            repeat(24) { i ->
                val mine = BoardTraits(r.below(4), r.below(3), r.below(3), r.below(6), r.below(5), r.below(7), r.below(9), r.below(4), handInterruptions = r.below(3))
                val p = TurnValue.Parts(mine, r.below(3), r.below(3), r.below(4) * 700 + r.below(2), r.below(3) * 300, won = i == 5, lost = i == 6)
                add(ParityCase(
                    "parts $i",
                    buildJsonObject {
                        put("op", "parts")
                        put("mine", ints(listOf(mine.interruptions, mine.negates, mine.removal, mine.bodies, mine.set, mine.hand, mine.gy, mine.banished, mine.handInterruptions)))
                        put("theirs", ints(listOf(p.theirBodies, p.theirInterruptions, p.dealt, p.taken)))
                        put("won", p.won); put("lost", p.lost)
                    },
                    buildJsonObject {
                        put("words", TurnValue.words(p))
                        put("values", strs(weightsTried.map { (n, w) -> n + "=" + hex(TurnValue(w).of(p)) }))
                    },
                ))
            }
        },
    )

    // ---- search-battle ------------------------------------------------------------------------------------------

    /** The value the battle lane plans by: plain arithmetic both sides can write. */
    private fun planValue(s: DuelState, seat: Int): Double =
        (8000 - s.seats[1 - seat].lp) * 1.0 - BattlePlan.monsters(s, 1 - seat).size * 250.0 + BattlePlan.monsters(s, seat).size * 100.0 + s.attacks.size * 0.5

    private fun stepEl(st: BattlePlan.Step): JsonObject = buildJsonObject {
        put("attack", "${st.attack.seat}:${st.attack.attacker}>${st.attack.target ?: "d"}")
        put("actions", buildJsonArray { st.actions.forEach { add(DuelCodec.json.encodeToString(DuelAction.serializer(), it)) } })
    }

    private fun battle(): ParityLane = ParityLane(
        "search-battle",
        "core/duel/search/BattlePlan.kt",
        buildList {
            for (laid in tables) {
                val s = laid.t.state
                if (s.phase != DuelPhase.BATTLE && laid.name != "full 3") continue
                for (seat in 0..1) {
                    for (most in listOf(BattlePlan.MOST_POSITIONS, 3, 1)) {
                        add(ParityCase(
                            "${laid.name}: seat $seat, at most $most",
                            buildJsonObject { put("record", laid.input().getValue("record")); put("seat", seat); put("most", most) },
                            buildJsonObject {
                                put("monsters", ints(BattlePlan.monsters(s, seat)))
                                put("attacks", buildJsonArray { BattlePlan.attacks(s, seat, kit.catalog).forEach { add(stepEl(it)) } })
                                val plan = BattlePlan.best(s, seat, kit.catalog, { planValue(it, seat) }, most)
                                put("plan", strs(plan.steps.map { "${it.attack.attacker}>${it.attack.target ?: "d"}" }))
                                put("value", hex(plan.value))
                                put("end", Sha256.hex(DuelCodec.json.encodeToString(DuelState.serializer(), plan.end)))
                                val mine = BattlePlan.monsters(s, seat)
                                val theirs = BattlePlan.monsters(s, 1 - seat) + listOf<Int?>(null)
                                put("steps", strs(mine.flatMap { a -> theirs.map { tgt -> "$a>${tgt ?: "d"}=" + (BattlePlan.step(s, seat, a, tgt, kit.catalog)?.actions?.size ?: -1) } }))
                            },
                        ))
                    }
                }
            }
        },
    )

    // ---- search-turn ------------------------------------------------------------------------------------------------

    /** A search's settings as the port is handed them. */
    private class Ask(val budget: Int, val depth: Int, val answers: Boolean, val soft: Boolean, val hold: Double?) {
        fun el(): JsonObject = buildJsonObject {
            put("budget", budget); put("depth", depth); put("answers", answers); put("soft", soft)
            put("hold", hold?.let { JsonPrimitive(hex(it)) } ?: JsonNull)
        }
        fun search(): TurnSearch = TurnSearch(kit, TurnValue.V0, budget, depth, answers = answers, soft = soft, hold = hold)
    }

    private fun optionEl(o: TurnOption): String = root(o.root) + "=" + hex(o.value) + "|" + o.steps.joinToString(" ") { step(it) }

    /** [laid] searched for [seat] by [ask], and its line played on the table as the duel would play it. */
    private fun searchCase(laid: Laid, seat: Int, ask: Ask): ParityCase {
        val t = laid.t.current()
        val search = ask.search()
        val r = search.search(t, seat)
        val line = TurnLine.play(laid.game, tableOf(laid.game), seat, r.steps)
        return ParityCase(
            "${laid.name}: search ${ask.budget}",
            buildJsonObject { put("op", "search"); put("record", laid.input().getValue("record")); put("seat", seat); put("ask", ask.el()) },
            buildJsonObject {
                put("steps", strs(r.steps.map { step(it) }))
                put("value", hex(r.value))
                put("parts", r.parts?.let { JsonPrimitive(parts(it)) } ?: JsonNull)
                put("end", r.end?.let { JsonPrimitive(keyText(TableKey(it, false).key())) } ?: JsonNull)
                put("complete", r.complete); put("moves", r.moves); put("positions", r.positions)
                put("played", Sha256.hex(DuelCodec.encode(line.game.record())))
                put("problem", line.problem?.let { JsonPrimitive(it) } ?: JsonNull)
                put("same", line.problem == null && r.end != null && TableKey(line.table, false).key() == TableKey(r.end!!, false).key())
            },
        )
    }

    /**
     * A Main Phase from which two orders of attack reach one table whose `seen` holds its keys in two orders: each seat's
     * stronger monster beats the other's weaker, the first attack destroys its target and the second its attacker, so the
     * cards reach the Graveyard, and `seen`, in the order the attacks were made. The Battle Phase's plan keeps its tables in
     * a `HashMap` (`BattlePlan.best`, `TurnSearch.fought`), which finds the second as the first by `Map.equals`, so it is
     * planned once and the moves spent say so. The ladder at Fast strength found the port planning it twice (R4.3).
     */
    private val orders: Laid by lazy {
        val r = FxRef
        val laid = laid(
            "attack orders", FxRef.Side(field = listOf(slot(r.KNIGHT, 0), slot(r.SPRITE, 1)), deck = List(5) { r.PAWN }),
            FxRef.Side(field = listOf(slot(r.SPRITE, 0), slot(r.PAWN, 1)), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.MAIN1,
        )
        val s = laid.game.state.copy(phase = DuelPhase.BATTLE)
        val (strong, weak) = s.seats[0].monsters.filterNotNull()
        val (low, high) = s.seats[1].monsters.filterNotNull()
        fun at(t: DuelState, a: Int, target: Int) = DuelRules.applyAll(t, BattlePlan.step(t, 0, a, target, kit.catalog)!!.actions, 0).first!!
        val first = at(at(s, strong, low), weak, high)
        val second = at(at(s, weak, high), strong, low)
        require(first == second && first.seen.keys.toList() != second.seen.keys.toList()) { "attack orders: one table, its seen in two orders" }
        laid
    }

    private fun turn(): ParityLane = ParityLane(
        "search-turn",
        "core/duel/search/TurnSearch.kt, TurnLine.kt, PlayAround.kt, Deciders.kt; core/duel/mapper/MapSearch.kt (MovePrior.NONE)",
        buildList {
            val asks = listOf(
                Ask(300, TurnSearch.DEFAULT_DEPTH, answers = false, soft = false, hold = null),
                Ask(70, TurnSearch.DEFAULT_DEPTH, answers = true, soft = true, hold = null),
                Ask(90, TurnSearch.DEFAULT_DEPTH, answers = true, soft = true, hold = 0.3),
                Ask(50, 3, answers = true, soft = true, hold = 0.7),
            )
            // Every layout, and every other point of the games: a debug build pays for each engine move.
            val searched = layouts + snapshots.filterIndexed { i, _ -> i % 2 == 0 } + made + strewn
            for ((n, laid) in searched.withIndex()) {
                val t = laid.t.current()
                val s = t.state
                val seat = if (s.chain.isEmpty()) s.active else FxEngine.next(t)
                val big = laid.name == "full 3" || laid in snapshots
                for ((i, ask) in asks.withIndex()) {
                    // A small layout is searched whole and by each soft ask; a big table by one soft ask, in turn.
                    if (big && i != 1 + n % 3) continue
                    if (!big && i == 3 && n % 2 == 1) continue
                    add(searchCase(laid, seat, ask))
                    if (i == 1 || i == 2) {
                        for (decider in listOf((n + i) % 2)) {
                            val o = ask.search()
                            val opts = o.options(t, seat, decider)
                            add(ParityCase(
                                "${laid.name}: seat $decider's ways, ${ask.budget}",
                                buildJsonObject { put("op", "options"); put("record", laid.input().getValue("record")); put("seat", seat); put("decider", decider); put("ask", ask.el()) },
                                buildJsonObject {
                                    put("ways", strs(opts.map(::optionEl)))
                                    put("complete", o.complete); put("moves", o.spentMoves); put("refused", o.priorRefused)
                                },
                            ))
                        }
                    }
                }
            }
            // Cut short after a few moves (B175): what it had found stands, or the turn as it is where that is worth more.
            val short = Ask(6, TurnSearch.DEFAULT_DEPTH, answers = false, soft = false, hold = null)
            for (laid in searched) add(searchCase(laid, laid.t.current().let { if (it.state.chain.isEmpty()) it.state.active else FxEngine.next(it) }, short))
            // Two orders of attack to one table, its `seen` in two orders: planned once, by every ask.
            for (ask in asks) add(searchCase(orders, 0, ask))
            // The play-around set: its lead and where its line plays the key and the bait.
            for (p in PlayAround.all) {
                val search = TurnSearch(kit, TurnValue.V0, 300, answers = true, soft = true, hold = Worlds.HOLD_BACK)
                val r = search.search(p.table, 0)
                add(ParityCase(
                    "play-around ${p.id}",
                    buildJsonObject { put("op", "around"); put("id", p.id) },
                    buildJsonObject {
                        put("about", p.about)
                        put("cards", ints(listOf(p.bait, p.key, p.answer)))
                        put("bait", mv(p.lead(p.bait))); put("key", mv(p.lead(p.key)))
                        put("steps", strs(r.steps.map { step(it) }))
                        put("plays", ints(listOf(p.plays(r.steps, p.bait, 0), p.plays(r.steps, p.key, 0), p.plays(r.steps, p.answer, 1))))
                        put("value", hex(r.value)); put("moves", r.moves); put("complete", r.complete)
                    },
                ))
            }
        },
    )

    // ---- search-worlds --------------------------------------------------------------------------------------------

    /** The priors the worlds lane deals from. */
    private val priors: List<Pair<String, Prior>> by lazy {
        listOf(
            "blank" to Prior.Blank,
            "bench" to Bench.prior,
            "decklist" to Prior.Decklist(Bench.deck("giants")!!.main, Bench.deck("giants")!!.extra),
            "interaction" to Prior.Interaction(mapOf(FxRef.WARD to 0.4, FxRef.VEIL to 0.35, FxRef.ECHO to 0.0, FxRef.FLASH to 0.5)),
            "empty field" to Prior.Field(listOf(Prior.Strategy(0.0, listOf(listOf(FxRef.PAWN))), Prior.Strategy(1.0, emptyList()))),
        )
    }

    fun priorEl(p: Prior): JsonElement = when (p) {
        Prior.Blank -> JsonPrimitive("blank")
        is Prior.Decklist -> buildJsonObject { put("main", ints(p.main)); put("extra", ints(p.extra)) }
        is Prior.Field -> buildJsonArray { p.strategies.forEach { s -> add(buildJsonObject { put("share", hex(s.share)); put("lists", buildJsonArray { s.lists.forEach { add(ints(it)) } }) }) } }
        // The map in its own order, which the worlds sort: a pair a card.
        is Prior.Interaction -> buildJsonObject { put("interaction", buildJsonArray { p.chance.forEach { (k, v) -> add(buildJsonArray { add(k); add(hex(v)) }) } }) }
    }

    /** A world's table in a word: its cards in the map's order, each uid and code. */
    private fun worldEl(w: com.kaiharimoto.mastertool.core.duel.search.World): String =
        "${w.k}:${hex(w.weight)}:${w.heldBack}:${w.guessed.joinToString(",")}:" +
            Sha256.hex(w.game.state.cards.values.joinToString(";") { "${it.uid}=${it.code}${if (it.extraDeck) "x" else ""}" }) + ":" +
            Sha256.hex(DuelCodec.json.encodeToString(DuelState.serializer(), w.game.state))

    private fun weighedEl(w: Regret.Weighed): String =
        Regret.key(w.root) + "=" + hex(w.regret) + "," + hex(w.mean) + "," + w.worlds + "," + w.values.joinToString(";") { (a, b) -> hex(a) + "/" + hex(b) }

    /** The games the worlds lane reads, each at a point a seat was cued, with what that seat was cued for. */
    private class Point(val name: String, val game: DuelGame, val seat: Int)

    private val points: List<Point> by lazy {
        val out = ArrayList<Point>()
        // A table of five cards: a world's copy of so small a map is sized apart from the fork's.
        val r = FxRef
        val tiny = laid("tiny", FxRef.Side(hand = listOf(r.LAMP), deck = listOf(r.PAWN)), FxRef.Side(hand = listOf(r.WARD, r.ECHO), deck = listOf(r.PAWN)), 3, 0, DuelPhase.MAIN1)
        out += Point("tiny", tiny.game, 0)
        out += Point("tiny, their seat", tiny.game, 1)
        // Laid tables where the seat not to move holds answers and Set cards: their ways, and what a view cuts.
        for (name in listOf("their turn", "sets", "bait")) {
            val l = layouts.first { it.name == name }
            for (seat in 0..1) out += Point("$name, seat $seat", l.game, seat)
        }
        for (g in games) {
            var taken = 0
            for ((i, cue) in g.cues.withIndex()) {
                if (taken >= 2) break
                // A point with passes this turn, or a seat's own turn to play.
                val at = g.at(cue.start)
                val passes = Seen.of(at, cue.seat, kit).passes.size
                if (passes == 0 && (cue.kind != "PLAY" || i % 3 != 0)) continue
                out += Point("${g.name} cue $i", reread(at.copy(state = at.state.copy(window = null))), cue.seat)
                taken++
            }
        }
        // The seat not to move, holding an answer whose use and whose letting go come to different values for the turn.
        out += Point("their answer, seat 0", made.first { it.name == "their answer" }.game, 0)
        // A monster and a card Set this turn by the seat to move, seen from the other: the view's cut forgets what the engine
        // knows of them (the Set monster's deed, the card's Set) with the cards.
        val sets = after("a Set", layouts.first { it.name == "sets" }, 0) { _, m -> m is FxMove.NormalSummon && m.set }
        val snare = sets.t.state.seats[0].hand.first { sets.t.state.cards[it]?.code == FxRef.SNARE }
        val set = TurnLine.play(sets.game, sets.t, 0, listOf(TurnStep.Sets(listOf(snare))))
        require(set.problem == null) { "a Set: ${set.problem}" }
        val across = reread(set.game.copy(state = set.game.state.copy(window = null)))
        val whole = tableOf(across).fx
        val cut = Seen.of(across, 1, kit).fx
        require(snare in whole.setCards && snare !in cut.setCards) { "a Set: the cut forgets the Set" }
        require(whole.deeds.size > cut.deeds.size) { "a Set: the cut forgets the deed" }
        out += Point("a Set, seen across", across, 1)
        out
    }

    private fun worlds(): ParityLane = ParityLane(
        "search-worlds",
        "core/duel/search/Seen.kt, Worlds.kt, Regret.kt",
        buildList {
            for ((n, p) in points.withIndex()) {
                val record = DuelCodec.encode(p.game.record())
                for (knows in listOf(DuelBrief.SELF, DuelBrief.FULL, DuelBrief.OPPONENT)) {
                    val seen = Seen.of(p.game, p.seat, kit, knows)
                    add(ParityCase(
                        "${p.name}: seen, $knows",
                        buildJsonObject { put("op", "seen"); put("record", record); put("seat", p.seat); put("knows", knows) },
                        buildJsonObject {
                            put("seed", seen.seed.toString())
                            put("view", Sha256.hex(DuelCodec.json.encodeToString(com.kaiharimoto.mastertool.core.duel.DuelView.serializer(), seen.view)))
                            put("fx", Sha256.hex(fxText(seen.fx)))
                            put("passes", strs(seen.passes.map { m -> Sha256.hex(fxText(m.fx)) + "/" + m.view.seats.map { it.hand.size } }))
                        },
                    ))
                }
                val seen = Seen.of(p.game, p.seat, kit)
                for ((i, prior) in priors.withIndex()) {
                    if ((n + i) % 2 == 1) continue
                    val hold = if (i % 2 == 0) Worlds.HOLD_BACK else 0.55
                    val ws = Worlds.deal(seen, prior.second, 3, kit, hold)
                    add(ParityCase(
                        "${p.name}: worlds, ${prior.first}",
                        buildJsonObject { put("op", "worlds"); put("record", record); put("seat", p.seat); put("prior", priorEl(prior.second)); put("hold", hex(hold)) },
                        buildJsonObject {
                            put("worlds", strs(ws.map(::worldEl)))
                            put("held", ints(ws.map { w -> Worlds.heldBack(seen, w.guessed, kit) }))
                        },
                    ))
                }
                // A decision across worlds, small: a debug build pays for every engine move.
                for ((i, chance) in listOf(false, true).withIndex()) {
                    if (n % 3 == 2 && i == 1) continue
                    val d = Regret.decide(seen, if (n % 2 == 0) Bench.prior else Prior.Blank, kit, 3, 150, chance = chance, hold = Worlds.HOLD_BACK, canonical = i == 1)
                    if (p.name == "their answer, seat 0") require(d.all.map { it.regret }.distinct().size >= 2) { "their answer: ways of different regret" }
                    add(ParityCase(
                        "${p.name}: decided, chance $chance",
                        buildJsonObject { put("op", "decide"); put("record", record); put("seat", p.seat); put("bench", n % 2 == 0); put("chance", chance) },
                        buildJsonObject {
                            put("choice", d.choice?.let { JsonPrimitive(weighedEl(it)) } ?: JsonNull)
                            put("all", strs(d.all.map(::weighedEl)))
                            put("lines", strs(d.lines.map { (k, o) -> "$k=" + optionEl(o) }))
                            put("complete", d.complete); put("moves", d.moves)
                            put("worlds", strs(d.worlds.map { "${it.k}:${hex(it.weight)}:${it.heldBack}" }))
                        },
                    ))
                }
            }
            // What a view's cut keeps of the engine's state, field by field, on a state made by hand: a card in each seat's
            // hand, a Set card, a card in a Deck and a uid no card has, seen by each seat and by no one.
            val base = layouts.first { it.name == "their turn" }
            val s = base.game.state
            val uids = cutUids(s)
            val fx = cutFx(s, uids)
            for (viewer in listOf(0, 1, null)) {
                val cut = Seen.cut(fx, s, viewer)
                if (viewer != null) {
                    val kept = listOf(
                        cut.uses.size to fx.uses.size, cut.summoned.size to fx.summoned.size, cut.sent.size to fx.sent.size,
                        cut.setCards.size to fx.setCards.size, cut.deeds.size to fx.deeds.size, cut.pending.size to fx.pending.size,
                        cut.levels.size to fx.levels.size, cut.negated.size to fx.negated.size, cut.proper.size to fx.proper.size,
                        cut.lives.size to fx.lives.size, cut.links.sumOf { l -> l.bound.values.sumOf { it.size } } to fx.links.sumOf { l -> l.bound.values.sumOf { it.size } },
                    )
                    require(kept.all { (k, w) -> k in 1 until w }) { "the cut, seen by $viewer: every field loses a card and keeps one: $kept" }
                }
                add(ParityCase(
                    "the cut, seen by ${viewer ?: "no one"}",
                    buildJsonObject { put("op", "cut"); put("record", base.input().getValue("record")); put("uids", ints(uids)); put("viewer", opt(viewer)) },
                    buildJsonObject { put("fx", fxText(cut)) },
                ))
            }
            // Choosing among ways weighed here: the half of the worlds, ties, and the canonical key.
            val r = SplitMix(71)
            repeat(16) { i ->
                val ways = (0 until 2 + r.below(4)).map { j ->
                    val root = when ((i + j) % 6) {
                        0 -> Root.Move(FxMove.Activate(1000 + r.below(40), "e${r.below(3)}"))
                        1 -> Root.Move(if (j % 2 == 0) FxMove.Pass else FxMove.Phase(DuelPhase.BATTLE))
                        2 -> Root.Attack(1000 + r.below(9), if (r.below(2) == 0) null else 2000 + r.below(9))
                        3 -> Root.End(listOf(1003 + r.below(5), 1001))
                        4 -> Root.Battle
                        else -> Root.LetGo
                    }
                    Regret.Weighed(root, (r.below(5) / 4.0), r.below(100) * 0.25, 1 + r.below(4))
                }
                val searched = 1 + r.below(6)
                add(ParityCase(
                    "choose $i",
                    buildJsonObject {
                        put("op", "choose"); put("searched", searched)
                        put("ways", buildJsonArray { ways.forEach { w -> add(buildJsonObject { put("root", rootEl(w.root)); put("regret", hex(w.regret)); put("mean", hex(w.mean)); put("worlds", w.worlds) }) } })
                    },
                    buildJsonObject {
                        put("first", Regret.choose(ways, searched)?.let { JsonPrimitive(Regret.key(it.root)) } ?: JsonNull)
                        put("canonical", Regret.choose(ways, searched, canonical = true)?.let { JsonPrimitive(Regret.key(it.root)) } ?: JsonNull)
                        put("keys", strs(ways.map { Regret.key(it.root) }))
                    },
                ))
            }
        },
    )

    /** The cut's cards on [s]: seat 0's first in hand, seat 1's, the Set card, seat 0's first in the Deck, and a uid no card has. */
    private fun cutUids(s: DuelState): List<Int> = listOf(
        s.seats[0].hand.first(), s.seats[1].hand.first(), s.cards.values.first { it.code == FxRef.SNARE }.uid, s.seats[0].deck.first(),
        s.cards.keys.max() + 1000,
    )

    /** The engine's state made by hand, every field the cut reads holding each of [uids]: the runner makes the same. */
    private fun cutFx(s: DuelState, uids: List<Int>): FxState {
        fun code(u: Int) = s.cards[u]?.code ?: 0
        return FxState(
            uses = uids.map { OptUse(0, code(it), "e1", "k$it", it, 1, 4) },
            summoned = uids.associateWith { ProcKind.NORMAL },
            sent = uids.toSet(),
            setCards = uids.toSet(),
            deeds = uids.map { Deed(0, it, Ban.NORMAL_SUMMON) },
            links = listOf(FxLink(1, 0, uids[0], code(uids[0]), "e1", 1, bound = mapOf("t" to uids, "self" to listOf(uids[1])))),
            pending = uids.map { Pending(it, code(it), "e1", 0, false, FxEvent(Event.SENT_TO_GY, it, 0)) },
            levels = uids.map { LevelChange(it, 1, to = 4) },
            negated = uids.map { Negation(it, 1) },
            proper = uids.toSet(),
            lives = uids.associateWith { 2 },
        )
    }

    private fun rootEl(r: Root): JsonObject = buildJsonObject {
        when (r) {
            is Root.Move -> { put("t", "move"); put("move", ParityEffects.moveEl(r.move)) }
            is Root.End -> { put("t", "end"); put("sets", ints(r.sets)) }
            Root.Battle -> put("t", "battle")
            Root.LetGo -> put("t", "letgo")
            is Root.Attack -> { put("t", "attack"); put("attacker", r.attacker); put("target", opt(r.target)) }
        }
    }

    /** The engine's state as the worlds lane compares it: every list in its order, every look-up sorted. */
    private fun fxText(fx: com.kaiharimoto.mastertool.core.duel.effects.FxState): String = buildString { canonical(ParityDuel.out(ParityEffects.fxEl(fx)), this) }

    // ---- search-versions ------------------------------------------------------------------------------------------

    private fun versionEl(v: SearchVersion): String = listOf(
        v.n, v.name, weightsText(v.weights), hex(v.hold), v.chance, v.parent ?: "-", v.source, v.step ?: "-", v.note,
        v.verdict?.let { "${it.wins}/${it.losses}/${it.ties}/${hex(it.p)}/${hex(it.bar)}/${it.pass}/${it.bench}/${it.at}" } ?: "-", v.at, v.ties,
    ).joinToString("|")

    private fun weightsText(w: ValueWeights): String = listOf(
        w.version.toString(), hex(w.interruptions), hex(w.negates), hex(w.bodies), hex(w.set), hex(w.hand), hex(w.handTraps), hex(w.damage), hex(w.taken),
        hex(w.theirBodies), hex(w.theirInterruptions),
    ).joinToString(",")

    private fun versionIn(v: SearchVersion): JsonObject = buildJsonObject {
        put("n", v.n); put("weights", weightsText(v.weights)); put("hold", hex(v.hold)); put("chance", v.chance); put("parent", opt(v.parent))
        put("source", v.source); put("step", v.step?.let { JsonPrimitive(it) } ?: JsonNull); put("note", v.note); put("at", v.at); put("ties", v.ties)
        put("verdict", v.verdict?.let { g ->
            buildJsonObject {
                put("wins", g.wins); put("losses", g.losses); put("ties", g.ties); put("p", hex(g.p)); put("bar", hex(g.bar)); put("pass", g.pass)
                put("bench", g.bench); put("at", g.at)
            }
        } ?: JsonNull)
    }

    private fun versions(): ParityLane = ParityLane(
        "search-versions",
        "core/duel/search/SearchVersion.kt (SearchVersions, ValueTuning), SearchPlayer.kt (Strength, names), TurnValue.kt (ValueWeights as written)",
        buildList {
            add(ParityCase(
                "built in", buildJsonObject { put("op", "built") },
                buildJsonObject {
                    put("versions", strs(SearchVersions.builtIn.map(::versionEl)))
                    put("steps", strs(ValueTuning.steps()))
                    put("strengths", strs(SearchPlayer.Strength.entries.map { "${it.name}:${it.moves}:${it.worlds}:${it.label}" }))
                    put("of", strs(listOf("fast", "strong", "max", "", "Fast").map { SearchPlayer.Strength.of(it).name }))
                    put("names", strs(listOf(0, 1, 7, -2).map { SearchPlayer.name(it) }))
                    put("next", ValueTuning.next(SearchVersions.builtIn, 9L)?.let { JsonPrimitive(versionEl(it)) } ?: JsonNull)
                    put("canonical", versionEl(SearchVersions.canonicalTies(SearchVersions.V1, 4, 5L)))
                },
            ))
            for ((name, text) in files()) {
                add(ParityCase(
                    "a file: $name", buildJsonObject { put("op", "file"); put("text", text) },
                    SearchVersions.decode(text).let { v ->
                        buildJsonObject { put("version", v?.let { JsonPrimitive(versionEl(it)) } ?: JsonNull); put("written", v?.let { JsonPrimitive(SearchVersions.encode(it)) } ?: JsonNull) }
                    },
                ))
            }
            // Every step from v0, v1 and a version of odd weights, the rounding's edges among them.
            val odd = SearchVersion(3, ValueWeights(interruptions = 0.0015, negates = 2.0005, bodies = 1.0 / 3.0, set = 0.333, hand = 4.0E-4, handTraps = 1.0E9, damage = 0.6665, taken = 2.5, theirBodies = 1.0e-7, theirInterruptions = 19.999), hold = 0.0499, parent = 0, source = SearchVersions.TUNED)
            for ((i, from) in listOf(SearchVersions.V0, SearchVersions.V1, odd, odd.copy(hold = 0.9493)).withIndex()) {
                add(ParityCase(
                    "steps from version $i, v${from.n}", buildJsonObject { put("op", "apply"); put("from", versionIn(from)) },
                    buildJsonObject { put("steps", strs((ValueTuning.steps() + listOf("hold", "damage", "nothing up", "")).map { versionEl(ValueTuning.apply(from, it, 11, 3L)) })) },
                ))
            }
            // The versions in use, the attempts each shares the gate with, and the next number, on made-up lists.
            val r = SplitMix(97)
            repeat(14) { i ->
                val files = (0 until r.below(6)).map { j ->
                    val n = r.below(9)
                    val verdict = if (r.below(3) == 0) GateRecord(1, 2, 3, 0.25, 0.05, r.below(2) == 0) else null
                    SearchVersion(n, hold = 0.1 * j, parent = if (r.below(4) == 0) null else r.below(4), source = if (j % 2 == 0) SearchVersions.TUNED else SearchVersions.PROPOSED, step = if (j % 3 == 0) "damage up" else null, note = "file $j", verdict = verdict)
                }
                val all = SearchVersions.all(files)
                val tried = if (i % 4 == 0) all + ValueTuning.apply(SearchVersions.inUse(all), "interruptions up", 20, 0L) else all
                add(ParityCase(
                    "lists $i", buildJsonObject { put("op", "lists"); put("files", buildJsonArray { files.forEach { add(versionIn(it)) } }); put("tried", i % 4 == 0) },
                    buildJsonObject {
                        put("all", strs(all.map(::versionEl)))
                        put("inUse", versionEl(SearchVersions.inUse(all)))
                        put("next", SearchVersions.next(all))
                        put("attempts", ints(all.map { SearchVersions.attempts(it, all) }))
                        put("tuning", ValueTuning.next(tried, 1L)?.let { JsonPrimitive(versionEl(it)) } ?: JsonNull)
                    },
                ))
            }
        },
    )

    /** A version's file as it may be found: whole, an older one's, one with more in it, and some that are none. */
    private fun files(): List<Pair<String, String>> {
        val gate = GateRecord(31, 17, 0, 0.029, 0.05, true, bench = "a1b2c3", at = 77L)
        val whole = SearchVersion(
            4, ValueWeights(version = 2, interruptions = 4.5, damage = 0.667, theirInterruptions = 1.0E-5), 0.35, true, 0, SearchVersions.TUNED,
            "damage up", "a \"quoted\" note \u00e9", gate, 1_700_000_000_123L, SearchVersions.CANONICAL,
        )
        val text = SearchVersions.encode(whole)
        return listOf(
            "whole" to text,
            "built in" to SearchVersions.encode(SearchVersions.V1),
            "its number alone" to "{\"n\": 9}",
            "no number" to "{\"hold\": 0.5}",
            "more in it" to "{\"n\": 3, \"later\": {\"a\": [1, null]}, \"weights\": {\"bodies\": 2, \"odd\": true}, \"verdict\": null}",
            "a gate with nothing of its bench" to "{\"n\": 5, \"verdict\": {\"wins\": 1, \"losses\": 2, \"ties\": 3, \"p\": 0.5, \"bar\": 0.05, \"pass\": false}}",
            "a gate cut short" to "{\"n\": 5, \"verdict\": {\"wins\": 1}}",
            "a gate that does not say whether it passed" to "{\"n\": 5, \"verdict\": {\"wins\": 1, \"losses\": 2, \"ties\": 3, \"p\": 0.5, \"bar\": 0.05}}",
            "a null source" to "{\"n\": 5, \"source\": null}",
            "a quoted number" to "{\"n\": \"6\", \"hold\": \"0.25\", \"chance\": \"true\"}",
            "a number past an Int" to "{\"n\": 3000000000}",
            "a fraction" to "{\"n\": 1.5}",
            "torn" to text.dropLast(9),
            "a list" to "[1]",
            "nothing" to "",
        )
    }

    // ---- search-words -------------------------------------------------------------------------------------------

    /** Every way a table's moves may be: the engine's own for either seat, the End Phase with Sets, attacks, and a card no table has. */
    private fun waysOn(l: Laid): List<Root> {
        val t = l.t.current()
        val s = t.state
        val moves = (0..1).flatMap { FxEngine.moves(t, it) }.distinct().take(30).map { Root.Move(it) }
        val hands = s.seats.map { it.hand }
        val field = s.onField()
        val fixed = listOf(
            Root.Move(FxMove.Pass), Root.Move(FxMove.Resolve), Root.Move(FxMove.Phase(DuelPhase.MAIN2)), Root.Move(FxMove.Phase(DuelPhase.END)),
            Root.End(emptyList()), Root.Battle, Root.LetGo, Root.Attack(9_999, null), Root.Move(FxMove.Procedure(field.firstOrNull() ?: 9_999, 0)),
        )
        val sets = hands.filter { it.isNotEmpty() }.flatMap { listOf(Root.End(it.take(1)), Root.End(it.take(3)), Root.Move(FxMove.NormalSummon(it.last(), true)), Root.Move(FxMove.NormalSummon(it.last()))) }
        val attacks = field.take(4).flatMap { a -> listOf(Root.Attack(a, null), Root.Attack(a, field.last())) }
        val odd = (field.take(2) + hands.flatMap { it.take(1) }).map { Root.Move(FxMove.Activate(it, "no such effect")) } +
            s.seats.map { Root.Move(FxMove.Activate(it.deck.firstOrNull() ?: 9_999, "e1")) }
        return moves + fixed + sets + attacks + odd
    }

    // ---- table-cue ----------------------------------------------------------------------------------------------

    /** The table after each of: a seat asking to move on, one conceding, life points gone; an engine move, and the passes on it. */
    private fun cued(l: Laid): List<Laid> = buildList {
        add(l)
        val g = l.game
        fun then(name: String, seat: Int, a: DuelAction) { val r = g.act(listOf(a), seat); if (r.problem == null) add(Laid("${l.name}, $name", r.game)) }
        for (seat in 0..1) {
            then("$seat asks to move on", seat, DuelAction.Propose(seat, end = true))
            then("$seat concedes", seat, DuelAction.Concede(seat))
            then("$seat has no life points", seat, DuelAction.Lp(seat, 0, set = 0))
        }
        // The first move of the turn player's that leaves a link, then the passes on it.
        val moves = FxEngine.moves(l.t.current(), g.state.active)
        val linked = moves.firstNotNullOfOrNull { m -> made(g, m)?.takeIf { it.state.chain.size > g.state.chain.size } }
        var on = linked ?: g.takeIf { it.state.chain.isNotEmpty() } ?: return@buildList
        if (linked != null) add(Laid("${l.name}, a link", linked))
        repeat(2) { n ->
            val passed = made(on, FxMove.Pass) ?: return@buildList
            add(Laid("${l.name}, passed ${n + 1}", passed))
            on = passed
        }
    }

    /** [m] made by whoever has it to make, each choice its first answer; null when it is not one. */
    private fun made(g: DuelGame, m: FxMove): DuelGame? {
        val t = tableOf(g).current()
        val seat = if (g.state.chain.isEmpty()) g.state.active else FxEngine.next(t)
        val p = runCatching { FxEngine.play(t, seat, m, Chooser { d -> Deciders.first(d) }) }.getOrNull() as? FxPlay.Done ?: return null
        return g.act(p.actions, seat, fx = p.tags).takeIf { it.problem == null }?.game
    }

    private fun cues(): ParityLane = ParityLane(
        "table-cue",
        "core/duel/search/TableCue.kt",
        buildList {
            fun ask(name: String, l: Laid, window: ResponseWindow? = null, solo: Boolean = false) {
                val s = l.game.state.copy(window = window, solo = solo || l.game.state.solo)
                val t = l.t.copy(state = s)
                add(ParityCase(
                    name,
                    buildJsonObject {
                        put("record", l.input().getValue("record"))
                        put("window", window?.let { ints(listOf(it.opener, it.responder)) } ?: JsonNull)
                        put("solo", solo)
                    },
                    strs((0..1).map { TableCue.of(t, it)?.name ?: "-" }),
                ))
            }
            for (l in tables) for (c in cued(l)) ask(c.name, c)
            val open = tables.first()
            for (seat in 0..1) ask("a window waits on $seat", open, ResponseWindow(1 - seat, seat, 0))
            val asked = Laid("asked", open.game.act(listOf(DuelAction.Propose(1, end = true)), 1).game)
            ask("an ask stands before a window", asked, ResponseWindow(0, 1, 0))
            ask("one player's table", open, solo = true)
            val header = open.game.header
            ask("before the roll is thrown", Laid("roll", DuelGame.start(header.copy(id = "roll", solo = false, openingRoll = true, start = null))))
        },
    )

    private fun words(): ParityLane = ParityLane(
        "search-words",
        "core/duel/search/SearchVersion.kt (SearchWords.root)",
        tables.map { l ->
            val ways = waysOn(l)
            val s = l.t.current().state
            ParityCase(
                l.name,
                buildJsonObject { put("record", l.input().getValue("record")); put("ways", buildJsonArray { ways.forEach { add(rootEl(it)) } }) },
                buildJsonObject {
                    for (seat in 0..1) {
                        put("seat $seat", strs(ways.map { SearchWords.root(it, s, seat, kit.catalog, kit, l.game.header.seed) }))
                        put("seat $seat, no kit", strs(ways.map { SearchWords.root(it, s, seat, kit.catalog) }))
                    }
                },
            )
        },
    )

    // ---- search-ladder ------------------------------------------------------------------------------------------

    /** The turn the lane's games are capped at: past it, the seat ahead on life points wins. */
    private const val TURNS = 2

    /** The `cancelled` checks a decision may make before its search stops: Fast's effort, cut short. */
    private const val CHECKS = 320

    /** One cue as it was played: who, what for, where the table stood, and each answer the door gave. */
    internal class Cue(val seat: Int, val kind: String, val start: JsonObject) {
        val replies = ArrayList<JsonObject>()
        val calls = ArrayList<String>()
    }

    internal class Played(val name: String, val players: List<String>, val seed: Int, val game: DuelGame, val cues: List<Cue>, val result: LadderGame) {
        /** The game at a point: the final log up to its cursor, the window the table held there. */
        fun at(point: JsonObject): DuelGame {
            val cursor = (point.getValue("cursor") as JsonPrimitive).content.toInt()
            val w = point.getValue("window")
            val window = if (w is JsonObject) ResponseWindow(w.int("opener"), w.int("responder"), w.int("entry"), (w.getValue("what") as JsonPrimitive).content) else null
            val entries = game.entries.subList(0, cursor)
            return DuelGame(game.header, entries, cursor, DuelCheckpoints.stateAt(game.header, game.entries, cursor).copy(window = window), game.floor)
        }
    }

    private fun JsonObject.int(k: String): Int = (getValue(k) as JsonPrimitive).content.toInt()

    private fun pointOf(g: DuelGame): JsonObject = buildJsonObject {
        put("cursor", g.cursor)
        val w = g.state.window
        put("window", if (w == null) JsonNull else buildJsonObject { put("opener", w.opener); put("responder", w.responder); put("entry", w.entry); put("what", w.what) })
    }

    /** The precondition refusals of the table's engine door: the engine was never asked. */
    private fun ranEngine(r: String?, rules: MatchRules): Boolean = r != "It is not your cue: wait to be cued." && r != "The duel is over." &&
        r != MatchTable.WAIT && r != "This cue's ${rules.cueMoves} moves are spent."

    /** A door that keeps what its player asked and what the table answered, and the table after each answer. */
    private class Recording(val inner: SeatDoor, val table: MatchTable, val cue: Cue, val rules: MatchRules, val snaps: MutableList<DuelGame>) : SeatDoor {
        override val seat: Int get() = inner.seat
        override val kind get() = inner.kind
        override val kit get() = inner.kit
        override val waitsOnOther: Boolean get() = inner.waitsOnOther
        override fun seen(): Seen = inner.seen()

        private fun reply(ok: Boolean, ran: Boolean) {
            snaps += table.game
            cue.replies += buildJsonObject { put("ok", ok); put("ran", ran); put("at", pointOf(table.game)) }
        }

        override suspend fun engine(move: FxMove, choose: SeatDoor.Choose): String? {
            val answers = ArrayList<String>()
            val noted = object : SeatDoor.Choose {
                override fun choose(d: Decision, cards: List<Int?>): List<Int> =
                    choose.choose(d, cards).also { answers += it.joinToString(",") + "<" + cards.joinToString(",") { c -> c?.toString() ?: "?" } }
                override fun rewind() {
                    answers += "rewind"
                    choose.rewind()
                }
            }
            cue.calls += "engine"
            val at = cue.calls.size - 1
            val r = inner.engine(move, noted)
            cue.calls[at] = "engine ${mv(move)} " + answers.joinToString(" ")
            reply(r == null, ranEngine(r, rules))
            return r
        }

        override suspend fun ops(vararg ops: String): Pair<String, Boolean> {
            cue.calls += "ops " + ops.joinToString("|")
            val r = inner.ops(*ops)
            reply(!r.second, false)
            return r
        }

        override suspend fun settle(): Boolean {
            cue.calls += "settle"
            val r = inner.settle()
            reply(r, false)
            return r
        }
    }

    /** A decision in a word: the way chosen, its numbers, every way's and the engine moves spent. */
    private fun decisionText(d: Regret.Decision): String = "decide " + (d.choice?.let { weighedEl(it) } ?: "none") +
        " all ${d.all.size} lines ${d.lines.keys.joinToString(",")} moves ${d.moves} complete ${d.complete}"

    /**
     * A player of the ladder's, as `LadderRoster.make` makes it, its effort cut by a count of [checks] a decision; with none,
     * never cancelled, as the ladder plays it (`LadderRun.play`). Each decision is noted, which changes nothing it does.
     */
    private fun playerOf(id: String, checks: Int?, notes: () -> Cue?): DoorPlayer {
        var made = 0
        val cancelled: () -> Boolean = if (checks == null) ({ false }) else ({ ++made > checks })
        val decided = { d: Regret.Decision, _: Seen -> made = 0; notes()?.calls?.add(decisionText(d)); Unit }
        return when (id) {
            LadderPlayers.GREEDY -> GreedyPlayer()
            LadderPlayers.BLANK_FAST -> SearchPlayer({ Prior.Blank }, SearchPlayer.Strength.FAST, cancelled, SearchVersions.V0, decided)
            LadderPlayers.FAST -> SearchPlayer({ Bench.prior }, SearchPlayer.Strength.FAST, cancelled, SearchVersions.V0, decided)
            LadderPlayers.STRONG -> SearchPlayer({ Bench.prior }, SearchPlayer.Strength.STRONG, cancelled, SearchVersions.V0, decided)
            LadderPlayers.V1_FAST -> SearchPlayer({ Bench.prior }, SearchPlayer.Strength.FAST, cancelled, SearchVersions.V1, decided)
            else -> error("no ladder player $id in the lane")
        }
    }

    /** The lane's games: each pair from both seats on a seed of the ladder's. */
    private val matches: List<LadderMatch> = listOf(
        LadderMatch(LadderSeeds.of(1)!!, listOf(LadderPlayers.FAST, LadderPlayers.GREEDY)),
        LadderMatch(LadderSeeds.of(1)!!, listOf(LadderPlayers.GREEDY, LadderPlayers.FAST)),
        LadderMatch(LadderSeeds.of(5)!!, listOf(LadderPlayers.V1_FAST, LadderPlayers.FAST)),
        LadderMatch(LadderSeeds.of(5)!!, listOf(LadderPlayers.FAST, LadderPlayers.V1_FAST)),
        LadderMatch(LadderSeeds.of(3)!!, listOf(LadderPlayers.BLANK_FAST, LadderPlayers.GREEDY)),
        LadderMatch(LadderSeeds.of(3)!!, listOf(LadderPlayers.GREEDY, LadderPlayers.BLANK_FAST)),
    )

    private val games: List<Played> by lazy { matches.map(::play) }

    /**
     * [m] played as `LadderRun.play` plays it, to [turns], each search's decision cut after [checks] (none: the ladder's
     * own effort), every cue and door call recorded. The lane's games are two turns cut short; `LadderTraceTest` plays the
     * ladder's ten at full Fast strength for `cargo xtask ladder-gate`.
     */
    internal fun play(m: LadderMatch, turns: Int = TURNS, checks: Int? = CHECKS): Played = runBlocking {
        val seats = LadderRun.seats(m)
        val header = MatchTable.header("ladder-${m.seed.n}-${m.players.joinToString("-")}", m.seed.seed, seats, 0L)
        val rules = MatchRules(turnCap = turns, paceMs = 0, cueMillis = 24L * 60 * 60 * 1000)
        val table = MatchTable(DuelGame.start(header), Bench.kit.catalog, rules)
        val cues = ArrayList<Cue>()
        val snaps = ArrayList<DuelGame>()
        var current: Cue? = null
        val players = m.players.map { id ->
            val inner = playerOf(id, checks) { current }
            object : DoorPlayer {
                override val engine: String = inner.engine
                override suspend fun cue(door: SeatDoor): CueResult {
                    snaps += table.game
                    val c = Cue(door.seat, door.kind.name, pointOf(table.game))
                    cues += c
                    current = c
                    return inner.cue(Recording(door, table, c, rules, snaps))
                }
            }
        }
        val engines = seats.map { DuelResults.Engine(it.connection, it.model) }
        val end = AiMatch(table, players, engines, kit = Bench.kit).run()
        val r = end.result
        val result = LadderGame(m.seed.n, m.players, r?.winner, r?.how.orEmpty(), r?.turns ?: table.state.turn, Bench.print, 0L, pairing = MatchTable.PAIRING)
        val final = table.game
        val played = Played("seed ${m.seed.n} ${m.players.joinToString(" v ")}", m.players, m.seed.n, final, cues, result)
        // Every point the door answered at is the final log's start and the window the table held: what the port rebuilds.
        for (s in snaps) {
            check(final.entries.subList(0, s.cursor) == s.entries.subList(0, s.cursor) && s.entries.size == s.cursor) { "the log was not grown in place" }
            check(played.at(pointOf(s)) == s) { "the table at entry ${s.cursor} is not the log's" }
        }
        played
    }

    private fun ladder(): ParityLane = ParityLane(
        "search-ladder",
        "core/duel/search/SearchPlayer.kt, ladder/GreedyPlayer.kt, Carry.kt, Regret.kt; their doors as the ladder's match table answered them; how a game ends, core/duel/record/DuelResults.kt and match/MatchReferee.kt",
        games.map { g ->
            ParityCase(
                g.name,
                buildJsonObject {
                    put("players", strs(g.players))
                    put("checks", CHECKS)
                    put("record", DuelCodec.encode(g.game.record()))
                    put("floor", g.game.floor)
                    put("cues", buildJsonArray {
                        g.cues.forEach { c ->
                            add(buildJsonObject { put("seat", c.seat); put("kind", c.kind); put("at", c.start); put("replies", JsonArray(c.replies)) })
                        }
                    })
                },
                buildJsonObject {
                    put("cues", buildJsonArray { g.cues.forEach { add(strs(it.calls)) } })
                    put("result", "${g.result.winner ?: "-"}:${g.result.how}:${g.result.turns}")
                },
            )
        } + ends(),
    )

    /**
     * How a game ends, as the result above reads it, on one table changed by hand: life points, a concession, both down, the
     * turn limit level and either way, and a solo table. Each way: solo (1) or not, the seat that conceded (-1 none), each LP.
     */
    private fun ends(): ParityCase {
        val base = layouts.first { it.name == "their turn" }
        val s = base.game.state
        val ways = listOf(
            listOf(0, -1, 8000, 8000), listOf(0, -1, 8000, 3000), listOf(0, -1, 2000, 3000), listOf(0, -1, 0, 3000),
            listOf(0, -1, 500, -100), listOf(0, -1, 0, 0), listOf(0, 0, 8000, 8000), listOf(0, 1, 0, 8000), listOf(1, -1, 0, 8000),
        )
        return ParityCase(
            "how a game ends",
            buildJsonObject {
                put("op", "ends"); put("record", base.input().getValue("record"))
                put("ways", buildJsonArray { ways.forEach { add(ints(it)) } })
            },
            buildJsonObject {
                put("ends", strs(ways.map { (solo, conceded, a, b) ->
                    val t = s.copy(solo = solo == 1, conceded = conceded.takeIf { it >= 0 }, seats = s.seats.mapIndexed { i, x -> x.copy(lp = if (i == 0) a else b) })
                    val e = DuelResults.ending(t)
                    val l = MatchReferee.limit(t)
                    (e?.let { "${it.first ?: "-"}:${it.second}" } ?: "on") + " / ${l.first ?: "-"}:${l.second}"
                }))
            },
        )
    }

    // ---- search-ratings -------------------------------------------------------------------------------------------

    /** The tolerance the runner declares, which every deciding value is kept twice clear of. */
    private const val REL = 1e-9
    private const val ABS = 1e-12

    private fun drift(x: Double): Double = 2 * (ABS + REL * abs(x))

    /** [a] and [b] held within the tolerance, decided between: kept clear of each other. */
    private fun clear(a: Double, b: Double, what: String) {
        if (a == b) return
        require(abs(a - b) > drift(a) + drift(b)) { "$what: $a and $b lie within the tolerance of each other" }
    }

    /** A chance written to three places by truncation, and below 0.001 as "< 0.001": kept clear of every thousandth. */
    private fun clearPlaces(x: Double, what: String) {
        val thousandths = x * 1000
        val edge = Math.rint(thousandths)
        require(abs(thousandths - edge) > 1000 * drift(x)) { "$what: $x lies within the tolerance of a thousandth" }
    }

    private fun ratingEl(r: com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRating): JsonObject = buildJsonObject {
        put("player", r.player); put("elo", near(r.elo)); put("low", near(r.low)); put("high", near(r.high)); put("games", r.games); put("score", hex(r.score))
    }

    private fun gameIn(g: LadderGame): JsonObject = buildJsonObject {
        put("seed", g.seed); put("players", strs(g.players)); put("winner", opt(g.winner)); put("how", g.how); put("turns", g.turns); put("bench", g.bench); put("pairing", g.pairing)
    }

    private fun verdictEl(v: com.kaiharimoto.mastertool.core.duel.search.ladder.LadderVerdict): JsonObject {
        clear(v.p, v.bar, "${v.candidate} against ${v.parent}")
        if (v.seeds >= LadderGate.MIN_SEEDS) {
            clearPlaces(v.p, "p of ${v.candidate}")
        }
        return buildJsonObject {
            put("counts", ints(listOf(v.seeds, v.wins, v.losses, v.ties)))
            put("p", near(v.p)); put("bar", hex(v.bar)); put("pass", v.pass); put("why", v.why); put("words", v.words)
        }
    }

    /** Made-up games on the bench: players drawn from [ids], winners from [r], some on another bench or past the deals. */
    private fun madeUp(r: SplitMix, ids: List<String>, n: Int, lean: Int): List<LadderGame> = (0 until n).map { i ->
        val a = ids[r.below(ids.size)]
        var b = ids[r.below(ids.size)]
        if (b == a) b = ids[(ids.indexOf(a) + 1) % ids.size]
        val w = r.below(10)
        val winner = when {
            w < lean -> 0
            w < 8 -> 1
            else -> null
        }
        val bench = if (i % 11 == 7) "older" else Bench.print
        LadderGame(if (i % 13 == 5) 30 else 1 + r.below(LadderSeeds.COUNT), listOf(a, b), winner, if (winner == null) "limit" else "lp", 1 + r.below(10), bench, 0L, pairing = if (i % 17 == 9) 1 else MatchTable.PAIRING)
    }

    private fun ratings(): ParityLane = ParityLane(
        "search-ratings",
        "core/duel/search/ladder/LadderRatings.kt (BradleyTerry, LadderGate, LadderReading), Ladder.kt, Bench.kt; mapper/train/TrainGate.kt (signTest, ALPHA, Elo.BASE)",
        buildList {
            add(ParityCase(
                "the bench and its seeds", buildJsonObject { put("op", "bench") },
                buildJsonObject {
                    put("print", Bench.print)
                    put("coverage", hex(Bench.coverage()))
                    put("decks", strs(Bench.decks.map { "${it.id}:${it.name}:${it.main.joinToString(",")}|${it.extra.joinToString(",")}" }))
                    put("prior", priorEl(Bench.prior))
                    put("seeds", strs(LadderSeeds.all.map { "${it.n}:${it.seed}:${it.decks.first}/${it.decks.second}" }))
                    put("of", strs(listOf(0, 1, 24, 25).map { LadderSeeds.of(it)?.seed?.toString() ?: "-" }))
                },
            ))
            // The roster for the built-in versions and for made-up lists: players, questions, pairs, who plays.
            val tuned = SearchVersions.all(listOf(
                ValueTuning.apply(SearchVersions.V0, "damage up", 2, 0L),
                ValueTuning.apply(SearchVersions.V0, "hold down", 3, 0L).copy(verdict = GateRecord(9, 2, 13, 0.03, 0.05, true)),
                SearchVersions.canonicalTies(SearchVersions.V0, 4, 0L),
                SearchVersion(5, parent = 3, source = SearchVersions.PROPOSED, note = "  "),
            ))
            for ((name, versions) in listOf("built in" to SearchVersions.builtIn, "tuned" to tuned)) {
                val roster = LadderRoster(versions)
                add(ParityCase(
                    "roster, $name", buildJsonObject { put("op", "roster"); put("versions", buildJsonArray { versions.forEach { add(versionIn(it)) } }) },
                    buildJsonObject {
                        put("all", strs(roster.all.map { "${it.id}|${it.name}|${it.engine}|${it.model}" }))
                        put("inUse", roster.inUse)
                        put("questions", strs(roster.questions.map { "${it.candidate}|${it.parent}|${it.label}|${it.gate}|${it.attempts}" }))
                        put("pairs", strs(roster.pairs.map { "${it.a}|${it.b}|${it.seeds}" }))
                        put("make", strs((roster.all.map { it.id } + listOf("search-v9/field/fast", "search-v/field/fast", "search-v01/field/fast", "nobody")).map { id -> "$id=" + (roster.make(id)?.engine ?: "-") }))
                    },
                ))
            }
            // The sign test on its own: wins against losses.
            for ((w, l) in listOf(0 to 0, 1 to 0, 0 to 1, 5 to 5, 13 to 0, 9 to 3, 3 to 9, 40 to 12, 200 to 180, 2 to 30)) {
                val p = TrainGate.signTest(w, l)
                add(ParityCase("sign test $w-$l", buildJsonObject { put("op", "sign"); put("wins", w); put("losses", l) }, buildJsonObject { put("p", near(p)) }))
            }
            // Books of made-up games: the fit and its ranges, the order of the ratings, each verdict, the games owed.
            val r = SplitMix(1234)
            val ids = listOf(LadderPlayers.GREEDY, LadderPlayers.FAST, LadderPlayers.BLANK_FAST, LadderPlayers.STRONG, LadderPlayers.V1_FAST)
            var made = 0
            var tries = 0
            while (made < 14 && tries < 400) {
                tries++
                val n = listOf(0, 3, 12, 40, 90, 160)[r.below(6)]
                val games = madeUp(r, ids.take(2 + r.below(4)), n, 3 + r.below(5))
                // A pair played on every deal both ways now and then, so a verdict is made.
                val paired = if (made % 3 == 1) (1..LadderSeeds.COUNT).flatMap { s ->
                    val wa = r.below(10)
                    listOf(
                        LadderGame(s, listOf(LadderPlayers.FAST, LadderPlayers.GREEDY), if (wa < 6) 0 else if (wa < 9) 1 else null, "lp", 4, Bench.print, pairing = MatchTable.PAIRING),
                        LadderGame(s, listOf(LadderPlayers.GREEDY, LadderPlayers.FAST), if (wa < 2) 0 else if (wa < 8) 1 else null, "lp", 4, Bench.print, pairing = MatchTable.PAIRING),
                    )
                } else emptyList()
                var book = LadderBook()
                for (g in games + paired) book = book.with(g)
                val roster = if (made % 2 == 0) LadderPlayers.builtIn else LadderRoster(tuned)
                val reading = LadderReading.of(book, roster)
                val ok = runCatching {
                    reading.ratings.zipWithNext().forEach { (a, b) -> clear(a.elo, b.elo, "the order of ${a.player} and ${b.player}") }
                    reading.verdicts.forEach { (_, v) -> verdictEl(v) }
                }.isSuccess
                if (!ok) continue
                add(ParityCase(
                    "book $made of ${book.games.size}",
                    buildJsonObject { put("op", "book"); put("tuned", made % 2 == 1); put("games", buildJsonArray { book.games.forEach { add(gameIn(it)) } }) },
                    buildJsonObject {
                        put("ratings", buildJsonArray { reading.ratings.forEach { add(ratingEl(it)) } })
                        put("verdicts", buildJsonArray { reading.verdicts.forEach { (q, v) -> add(buildJsonObject { put("q", q.label); put("v", verdictEl(v)) }) } })
                        put("counts", ints(listOf(reading.games, reading.owed, reading.older)))
                        put("overlaps", strs(reading.ratings.zipWithNext().map { (a, b) -> "${a.player}/${b.player}=${a.overlaps(b)}" }))
                        put("scores", strs(book.games.take(6).flatMap { g -> ids.take(3).map { p -> g.score(p)?.let { hex(it) } ?: "-" } }))
                    },
                ))
                made++
            }
            // The fit on its own, with an anchor that played nothing and a player the games never name.
            val fitR = SplitMix(55)
            repeat(6) { i ->
                val players = listOf("b", "c", "d").take(1 + i % 3)
                val games = (0 until 4 + fitR.below(30)).map { Triple(listOf("a", "b", "c", "d", "e")[fitR.below(5)], listOf("a", "b", "c", "d")[fitR.below(4)], listOf(0.0, 0.5, 1.0)[fitR.below(3)]) }
                val fit = BradleyTerry.fit(players, games, "a")
                add(ParityCase(
                    "fit $i",
                    buildJsonObject { put("op", "fit"); put("players", strs(players)); put("games", buildJsonArray { games.forEach { (a, b, s) -> add(buildJsonArray { add(a); add(b); add(hex(s)) }) } }) },
                    buildJsonObject { put("ratings", buildJsonArray { fit.forEach { add(ratingEl(it)) } }) },
                ))
            }
            // Inverting a matrix: singular, a pivot taken from below, and a well-made one.
            val mats = listOf(
                arrayOf(doubleArrayOf(2.0, 1.0), doubleArrayOf(1.0, 3.0)),
                arrayOf(doubleArrayOf(0.0, 1.0), doubleArrayOf(1.0, 0.0)),
                arrayOf(doubleArrayOf(1.0, 2.0), doubleArrayOf(2.0, 4.0)),
                arrayOf(doubleArrayOf(4.0, -2.0, 1.0), doubleArrayOf(-2.0, 4.0, -2.0), doubleArrayOf(1.0, -2.0, 4.0)),
                arrayOf(doubleArrayOf(1e-13)),
            )
            for ((i, a) in mats.withIndex()) {
                val inv = BradleyTerry.invert(a)
                add(ParityCase(
                    "invert $i",
                    buildJsonObject { put("op", "invert"); put("m", buildJsonArray { a.forEach { row -> add(strs(row.map(::hex))) } }) },
                    buildJsonObject { put("inverse", inv?.let { m -> buildJsonArray { m.forEach { row -> add(strs(row.map(::hex))) } } } ?: JsonNull) },
                ))
            }
        },
    )
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.DecisionCheck
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.report.ReportMeasures
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.coach.AiBesideYou
import com.kaiharimoto.mastertool.core.duel.coach.Decision
import com.kaiharimoto.mastertool.core.duel.coach.DecisionRoots
import com.kaiharimoto.mastertool.core.duel.coach.Decisions
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.MarkCount
import com.kaiharimoto.mastertool.core.duel.coach.MisplayLessons
import com.kaiharimoto.mastertool.core.duel.coach.MisplayRate
import com.kaiharimoto.mastertool.core.duel.coach.PriorPrint
import com.kaiharimoto.mastertool.core.duel.coach.Review
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.coach.ReviewWords
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.duel.coach.WinChance
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxSummons
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.match.AiMatch
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.search.Deciders
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.Root
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.GreedyPlayer
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.6b, the coach (docs/rust/REMAINING.md): a duel's decisions, each weighed by the app's own search from its player's own
 * view; what the reviews come to in numbers and words; and what is taught from them. The duels are the ladder's bench
 * played by the app's own players, every card made up; the reviews, records and sittings are drawn.
 */
internal object ParityCoach {
    fun lanes(): List<ParityLane> = listOf(review(), words())

    private val T = ParityTables
    private val W = ParityDuelText
    private val S = ParityDuelSearch
    private val json = Json { encodeDefaults = true }
    private val person = Provenance(Provenance.PERSON)

    private fun <X> one(block: suspend () -> X): X {
        var out: Result<X>? = null
        runTest(timeout = kotlin.time.Duration.INFINITE) { out = runCatching { block() } }
        return out!!.getOrThrow()
    }

    private fun near(x: Double): JsonObject = buildJsonObject { put("near", x.toRawBits().toULong().toString(16).padStart(16, '0')) }

    // ---- misplay-review ---------------------------------------------------------------------------------------------

    /** A duel of the bench played by the app's own players: [turns] turns of it. */
    private fun played(a: Int, b: Int, seed: Long, turns: Int, players: List<DoorPlayer>): DuelGame {
        val seats = listOf(a, b).mapIndexed { i, d -> Bench.decks[d].let { MatchSeat(MatchTable.seatName(i), it.id, it.name, it.main, it.extra, connection = "Bench") } }
        val table = MatchTable(DuelGame.start(MatchTable.header("m$seed", seed, seats, 0L).copy(openingRoll = false, first = 0)), Bench.kit.catalog, MatchRules(turnCap = turns, paceMs = 0, cueMillis = Long.MAX_VALUE / 4))
        one { AiMatch(table, players, players.map { DuelResults.Engine("Bench", it.engine) }, kit = Bench.kit).run() }
        return table.game
    }

    private fun search() = SearchPlayer({ Prior.Blank }, SearchPlayer.Strength.FAST)
    private fun read(text: String): DuelGame = DuelGame.of(DuelCodec.decode(text)!!)
    private fun write(g: DuelGame): String = DuelCodec.encode(g.record())

    private fun decisionText(d: Decision): String = "${d.seat} ${d.at}-${d.end} ${d.by?.by} ${d.actions.size} ${d.tags.map { it?.let { t -> "${t.uid} ${t.effect} ${t.part}" } }}"

    /** Every way a decision's own cards might be read as, and some they are not. */
    private fun roots(d: Decision): List<Root> {
        val uids = (d.tags.mapNotNull { it?.uid } + d.actions.flatMap { a -> when (a) { is DuelAction.Move -> listOf(a.uid); is DuelAction.ChainAdd -> listOfNotNull(a.uid); is DuelAction.Attack -> listOfNotNull(a.attacker, a.target); else -> emptyList() } }).filter { it > 0 }.distinct().take(3)
        val effects = (d.tags.mapNotNull { it?.effect } + "e1" + "e2").distinct().take(3)
        val targets = d.actions.filterIsInstance<DuelAction.Attack>().map { it.target } + null
        return uids.flatMap { u -> effects.map { Root.Move(FxMove.Activate(u, it)) } + Root.Move(FxMove.Procedure(u, 0)) + Root.Move(FxMove.NormalSummon(u)) + Root.Move(FxMove.NormalSummon(u, set = true)) + targets.distinct().map { Root.Attack(u, it) } } +
            listOf(DuelPhase.MAIN1, DuelPhase.BATTLE, DuelPhase.MAIN2, DuelPhase.END).map { Root.Move(FxMove.Phase(it)) } + Root.Move(FxMove.Pass) + Root.Move(FxMove.Resolve) + Root.End(emptyList()) + Root.End(listOf(5)) + Root.Battle + Root.LetGo
    }

    private fun matched(d: Decision, g: DuelGame): String = g.stateAt(d.at).let { s -> roots(d).joinToString("") { if (DecisionRoots.matches(d, it, s)) "1" else "0" } }

    private fun decisions(name: String, g: DuelGame): ParityCase = write(g).let { text ->
        val h = read(text).copy(floor = g.floor)
        ParityCase(name, buildJsonObject { put("op", "decisions"); put("record", text); put("floor", g.floor) }, JsonArray(Decisions.of(h).map { d -> W.text("${decisionText(d)} ${matched(d, h)}") }))
    }

    private class How(val prior: Prior = Prior.Blank, val version: Int = 0, val stop: Boolean = false)

    /** A version of the app's own, or one of other weights, ties and hold. */
    private fun version(n: Int) = SearchVersions.builtIn.getOrNull(n) ?: SearchVersions.V0.copy(n = 9, weights = com.kaiharimoto.mastertool.core.duel.search.ValueWeights(bodies = 0.0, set = 4.0, hand = 3.0), hold = 0.9, ties = SearchVersions.CANONICAL)

    private fun judge(g: DuelGame, d: Decision, how: How): JsonElement = T.or {
        val words = { r: Root, s: com.kaiharimoto.mastertool.core.duel.DuelState, seat: Int -> "${S.root(r)} ${s.turn} $seat" }
        val j = Review.judge(g, d, Bench.kit, how.prior, version(how.version), SearchPlayer.Strength.FAST, words, { listOf("${it.worlds.size} worlds", "${it.lines.size} lines") }, { how.stop })
        W.text(json.encodeToString(Judged.serializer(), j))
    }

    /*
     * A search given a prior deals the seat's own Deck out of its list as it was registered, and its order is no secret of
     * the table's: there the twin deals only the other seat's cards otherwise.
     */
    /** Decisions of a duel judged; and judged again with every card the deciding seat never saw dealt otherwise. */
    private fun judged(name: String, g: DuelGame, picks: (List<Decision>) -> List<Decision>, how: How = How(), twins: Boolean = true): ParityCase {
        val text = write(g)
        val h = read(text).copy(floor = g.floor)
        val ds = picks(Decisions.of(h))
        val others = if (!twins) emptyMap() else ds.map { it.seat }.distinct().associateWith { DuelCodec.encode(ParityDuelAi.twin(h, it, own = how.prior == Prior.Blank)) }
        val said = ds.map { judge(h, it, how) }
        return ParityCase(name, buildJsonObject {
            put("op", "judge"); put("record", text); put("floor", g.floor); put("at", T.ints(ds.map { it.at })); put("prior", S.priorEl(how.prior)); put("version", how.version); put("stop", how.stop)
            put("twins", JsonObject(others.entries.associate { (k, v) -> k.toString() to JsonPrimitive(v) }))
        }, buildJsonObject {
            put("judged", JsonArray(said))
            put("twin", buildJsonObject { ds.forEachIndexed { i, d -> others[d.seat]?.let { t -> val o = judge(read(t).copy(floor = g.floor), d, how); if (o != said[i]) put(i.toString(), o) } } })
        })
    }

    private fun DuelGame.then(seat: Int?, vararg a: DuelAction, by: Provenance? = person): DuelGame = act(a.toList(), seat, by = by).also { check(it.ok) { it.problem.orEmpty() } }.game

    private fun lethal(lp: Int = 1000): DuelGame {
        val (g, _) = FxRef.game(FxRef.Side(field = listOf(FxRef.Slot(FxRef.KNIGHT, 0)), hand = listOf(FxRef.PAWN)), FxRef.Side(deck = listOf(FxRef.PAWN, FxRef.LAMP), hand = listOf(FxRef.ECHO)), turn = 2)
        return g.then(null, DuelAction.Lp(1, set = lp), by = null).let { it.copy(floor = it.cursor) }
    }

    /** A chain made by the engine on the bench's whole table: an activation the other seat can answer, its answer or its letting go, and what follows. */
    private fun chained(answers: Boolean, by: Provenance = person): DuelGame {
        val (full, first) = FxRef.full()
        var t = first.current()
        var g = full
        fun make(seat: Int, m: FxMove): Boolean {
            val done = FxEngine.play(t, seat, m) { d -> Deciders.first(d) } as? FxPlay.Done ?: return false
            if (done.actions.isEmpty()) return false
            val r = g.act(done.actions, seat, by = by, fx = done.tags)
            if (!r.ok) return false
            g = r.game
            t = FxTable(g.state, done.fx, t.book, t.facts, t.seed).current()
            return true
        }
        val opened = FxEngine.moves(t, 0).filterIsInstance<FxMove.Activate>().first { m ->
            val p = FxEngine.play(t, 0, m) { d -> Deciders.first(d) } as? FxPlay.Done
            p != null && p.state.chain.isNotEmpty() && FxEngine.moves(FxTable(p.state, p.fx, t.book, t.facts, t.seed).current(), 1).any { it is FxMove.Activate }
        }
        check(make(0, opened))
        if (answers) check(make(1, FxEngine.moves(t, 1).first { it is FxMove.Activate })) else g = g.act(listOf(DuelAction.Answer(1, false)), 1, by = by).game
        if (answers) {
            g = g.act(listOf(DuelAction.Answer(0, false)), 0, by = by).game
            for (k in 0 until 4) { if (g.state.chain.isEmpty()) break; val seat = FxEngine.next(t); if (!make(seat, FxMove.Resolve)) break }
        }
        return g
    }

    /** A trigger waiting to be put on the chain, and the other seat answering before it is. */
    private fun waiting(): DuelGame {
        var g = S.games().first { it.first == "an ember" }.second
        fun table() = FxTable(g.state, com.kaiharimoto.mastertool.core.duel.effects.FxFold.fold(g.header, g.played, Bench.kit.book, Bench.kit.facts, g.state), Bench.kit.book, Bench.kit.facts, g.header.seed).current()
        for (k in 0 until 8) {
            val t = table()
            if (t.state.chain.isEmpty() && t.fx.pending.isNotEmpty()) break
            val seat = if (k == 0) 0 else FxEngine.next(t)
            val m = FxEngine.moves(t, seat).let { all -> if (k == 0) all.first { it is FxMove.Activate } else all.firstOrNull { it == FxMove.Pass || it == FxMove.Resolve } } ?: break
            val done = FxEngine.play(t, seat, m) { d -> Deciders.first(d) } as FxPlay.Done
            g = g.act(done.actions, seat, by = person, fx = done.tags).game
        }
        return g.copy(floor = g.cursor).then(1 - g.state.active, DuelAction.Answer(1 - g.state.active, false))
    }

    private fun uid(g: DuelGame, code: Int): Int = g.state.cards.values.first { it.code == code }.uid

    /** A record of the coach's table, its decks named. */
    private fun kept(g: DuelGame, mine: String? = "d1", theirs: String? = "d2"): String = g.record().let { r -> DuelCodec.encode(r.copy(header = r.header.copy(seats = r.header.seats.mapIndexed { i, s -> s.copy(deckId = if (i == 0) mine else theirs) }))) }

    private fun checked(name: String, plays: List<Play>, records: List<Pair<String, String>>, deck: String, seed: Long, real: Boolean = false, stopAfter: Int = 99): ParityCase {
        val rs = records.map { (id, text) -> id to DuelCodec.decode(text)!! }
        return ParityCase(name, buildJsonObject {
            put("op", "check"); put("plays", PlaybookCodec.write(Playbook("d", plays))); put("ids", T.words(rs.map { it.first })); put("records", T.words(records.map { it.second })); put("deck", deck); put("seed", seed); put("real", real); put("stopAfter", stopAfter)
        }, JsonArray(plays.map { p ->
            T.or {
                val found = DecisionCheck.moments(p, deck, rs, Bench.kit.catalog, seed)
                var asked = 0
                val r = DecisionCheck.run(p, deck, rs, Bench.kit.catalog, seed, { g, d -> if (real) Review.judge(g, d, Bench.kit, Prior.Blank, SearchVersions.V0, SearchPlayer.Strength.FAST, { root, _, _ -> S.root(root) }) else made(d) }, { asked++ >= stopAfter })
                buildJsonObject {
                    put("moments", T.words(found.map { "${it.replay} ${it.at} ${it.seat}" })); put("choices", JsonArray(found.map { m -> DecisionCheck.choiceAt(p, m, rs.toMap().getValue(m.replay), Bench.kit.catalog).let { c -> c?.let { T.actions(it.actions) } ?: JsonNull } }))
                    put("outcomes", T.words(found.map { m -> DecisionCheck.outcome(m, made(Decision(m.seat, m.at, m.at, null, emptyList(), emptyList()))).let { "${it.within} ${it.missed} ${it.why}" } })); put("reading", "${r.state.name} ${r.found} ${r.judged} ${r.within} ${r.why}")
                }
            }
        }))
    }

    /** A judgment made of where the decision was, and of how many moves it holds. */
    private fun made(d: Decision): Judged = Judged(d.at, d.seat, drop = ((d.at * 7 + d.actions.size) % 9).toDouble(), complete = d.at % 5 != 0, why = if (d.at % 7 == 0) "not here" else null)

    private fun review(): ParityLane = ParityLane(
        "misplay-review",
        "Decisions.of; DecisionRoots.matches; WinChance.of; Mark.of; Review.judge; Regret.Weighed.expected; DecisionCheck.moments, choiceAt, outcome, run",
        buildList {
            val values = listOf(0.0, 1.0, -1.0, 4.290780141843972, 12.5, -12.5, 100.0, -100.0, 5_000.0, -5_000.0, 499_999.0, 500_000.0, 600_000.0, -600_000.0, 1_000_000.0, -499_999.0, -500_000.0, -1_000_000.0)
            val points = listOf(0.0, 4.9, 4.9999999989, 4.9999999995, 5.0, 9.9, 9.9999999995, 10.0, 14.9, 14.9999999995, 15.0, 80.0, -3.0, Double.NaN)
            add(ParityCase("a chance of winning, and a mark", buildJsonObject { put("op", "marks"); put("values", JsonArray(values.map(ParityJson::double))); put("points", JsonArray(points.map(ParityJson::double))) }, buildJsonObject {
                put("chances", JsonArray(values.map { near(WinChance.of(it)) })); put("marks", T.words(points.map { "${Mark.of(it)?.name}" })); put("fit", WinChance.FIT); put("ways", Review.MAX_WAYS); put("folder", Review.FOLDER)
            }))
            val greedy = played(0, 1, 11L, 5, listOf(GreedyPlayer(), GreedyPlayer()))
            val other = played(2, 0, 12L, 4, listOf(GreedyPlayer(), GreedyPlayer()))
            val searched = played(1, 2, 13L, 2, listOf(search(), GreedyPlayer()))
            val all = listOf("two greedy players" to greedy, "rites and scouts" to other, "a search and a greedy player" to searched)
            for ((name, g) in all) add(decisions("the decisions of $name", g))

            val g = lethal()
            val knight = uid(g, FxRef.KNIGHT)
            val pawn = g.state.seats[0].hand[0]
            val hand = g.then(0, DuelAction.Note("thinking", 0)).then(0, DuelAction.Chat(0, "a word"), DuelAction.Move(pawn, Place.Zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, FxSummons.HOW_NORMAL)).then(null, DuelAction.Lp(1, delta = -100), by = null)
                .then(0, DuelAction.Lp(0, delta = 0), by = Provenance(Provenance.PERSON, peek = true)).then(1, DuelAction.Lp(1, delta = 50), by = Provenance(Provenance.TABLE)).then(0, DuelAction.ChainAdd(0, knight)).then(1, DuelAction.Answer(1, false)).then(1, DuelAction.Answer(1, true)).then(0, DuelAction.ChainClear)
                .then(0, DuelAction.Phase(DuelPhase.BATTLE), by = Provenance(Provenance.AI, engine = "search-v0", aiKnows = "self")).then(0, DuelAction.Attack(0, knight, null), by = Provenance(Provenance.AI, aiKnows = "full")).then(0, DuelAction.Phase(DuelPhase.END)).then(0, DuelAction.EndTurn)
            val byHand = g.then(0, DuelAction.Move(pawn, Place.Zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF, FxSummons.HOW_SET)).then(0, DuelAction.Move(knight, Place.Zone(0, ZoneKind.MONSTER, 3))).then(0, DuelAction.Move(knight, Place.Pile(0, PileKind.GY)))
                .then(0, DuelAction.Move(knight, Place.Zone(0, ZoneKind.EMZ, 0))).then(0, DuelAction.Move(knight, Place.Pile(0, PileKind.GY))).then(0, DuelAction.Move(knight, Place.Zone(0, ZoneKind.SPELL, 0))).then(0, DuelAction.Move(knight, Place.Pile(0, PileKind.GY)))
                .then(0, DuelAction.Move(knight, Place.Zone(0, ZoneKind.MONSTER, 0)), DuelAction.ChainAdd(0, knight))
            add(decisions("a duel by hand, talk and peeks and all", hand))
            add(decisions("cards moved by hand", byHand))
            // A record nothing stands before: its laying out is a player's too. And one of both seats' moves in a group.
            val laid = FxRef.game(FxRef.Side(field = listOf(FxRef.Slot(FxRef.KNIGHT, 0)), hand = listOf(FxRef.PAWN)), turn = 1).first.copy(floor = 0).then(0, DuelAction.Move(1, Place.Pile(0, PileKind.GY)))
            add(decisions("a duel laid by its player", laid.copy(floor = laid.cursor - 1)))
            val joined = hand.act(listOf(DuelAction.Lp(1, delta = -10)), 1, join = true, by = person).game.act(listOf(DuelAction.Note("a word of the other's", 1)), 1, by = person).game.act(listOf(DuelAction.Chat(1, "only talk")), 1, by = person).game
            add(decisions("both seats' moves in one group", joined))
            val deal = g.then(0, DuelAction.Move(knight, Place.Pile(0, PileKind.GY))).then(0, DuelAction.Move(pawn, Place.Pile(0, PileKind.GY)))
            add(decisions("a floor above a player's own moves", deal.copy(floor = deal.cursor - 1)))
            add(decisions("asks and locks", g.then(0, DuelAction.Lock(0, "a word")).then(1, DuelAction.Propose(1, DuelPhase.BATTLE)).then(0, DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Lock(0, "a word"))))
            // A tag of the engine's own on a hand's decision, one part at a time.
            val s = g.state
            val parts = listOf(FxTag.ACTIVATE, FxTag.COST, FxTag.PROC, FxTag.RESOLVE, "rule", "skip", "none")
            val bare = listOf(listOf(DuelAction.ChainAdd(0, knight)), listOf(DuelAction.Move(pawn, Place.Zone(0, ZoneKind.MONSTER, 1))), listOf(DuelAction.Answer(0, false)), emptyList(), listOf(DuelAction.ChainAdd(0, pawn), DuelAction.Move(knight, Place.Pile(0, PileKind.GY))), listOf(DuelAction.ChainAdd(0, null, "no card"), DuelAction.Move(knight, Place.Pile(0, PileKind.GY))))
            add(ParityCase("a tag of each part", buildJsonObject { put("op", "tags"); put("record", write(g)); put("knight", knight); put("pawn", pawn); put("parts", T.words(parts)); put("actions", JsonArray(bare.map { a -> JsonArray(a.map { JsonPrimitive(DuelCodec.json.encodeToString(DuelAction.serializer(), it)) }) })) }, T.words(bare.flatMap { a -> parts.map { p ->
                val d = Decision(0, 0, 1, person, a, if (p == "none") listOf(null) else listOf(null, FxTag(knight, "e2", p)))
                (roots(d) + Root.Move(FxMove.Procedure(pawn, 0))).joinToString("") { if (DecisionRoots.matches(d, it, s)) "1" else "0" }
            } })))

            add(judged("a turn ended with the win on the table", lethal().then(0, DuelAction.EndTurn), { it }))
            // B174: a turn ended with cards still to Set, none of them, one of them, and more than the zones hold.
            fun holding(vararg cards: Int): DuelGame = FxRef.game(FxRef.Side(field = listOf(FxRef.Slot(FxRef.KNIGHT, 0)), hand = cards.toList()), FxRef.Side(field = listOf(FxRef.Slot(FxRef.COLOSSUS, 0)), deck = listOf(FxRef.PAWN, FxRef.LAMP)), turn = 2).first.let { it.copy(floor = it.cursor) }
            fun DuelGame.setting(code: Int): DuelGame = then(0, DuelAction.Move(uid(this, code), Place.Zone(0, ZoneKind.SPELL, 1), CardPosition.FACE_DOWN_DEF, "set"))
            add(judged("a turn ended with cards still to Set", holding(FxRef.SNARE, FxRef.FLASH, FxRef.PAWN).then(0, DuelAction.EndTurn), { it }))
            add(judged("a turn ended with one Set and one not", holding(FxRef.SNARE, FxRef.FLASH).setting(FxRef.SNARE).then(0, DuelAction.Phase(DuelPhase.END)), { it }))
            add(judged("a turn ended with all of them Set", holding(FxRef.SNARE).setting(FxRef.SNARE).then(0, DuelAction.EndTurn), { it }))
            add(judged("a turn ended with more to Set than there is room", holding(FxRef.SNARE, FxRef.SNARE, FxRef.FLASH, FxRef.FLASH, FxRef.DENIAL, FxRef.CALL).then(0, DuelAction.EndTurn), { it }))
            add(judged("a turn ended in Main 2 with a card to Set", holding(FxRef.SNARE).then(0, DuelAction.Phase(DuelPhase.BATTLE)).then(0, DuelAction.Phase(DuelPhase.MAIN2)).then(0, DuelAction.EndTurn), { l -> l.takeLast(1) }))
            // Whoever did something else is not weighed against ending it with nothing Set.
            add(judged("a turn gone on with a card to Set", holding(FxRef.SNARE).then(0, DuelAction.Phase(DuelPhase.BATTLE)), { it }))
            add(judged("two ways in one gesture", lethal().then(0, DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Phase(DuelPhase.END)), { it }))
            add(judged("the win taken", lethal().then(0, DuelAction.Phase(DuelPhase.BATTLE), by = Provenance(Provenance.AI, aiSeat = 0, aiKnows = "self")), { it }))
            add(judged("the other seat out of its moments", lethal().then(1, DuelAction.Lp(1, delta = -1)), { it }))
            add(judged("a move that is no way of the search's", lethal().then(0, DuelAction.Lp(1, delta = -1)), { it }))
            add(judged("a review stopped before it began", lethal().then(0, DuelAction.EndTurn), { it }, How(stop = true)))
            add(judged("a duel by hand judged", hand, { it.take(6) }))
            add(judged("an answer while a trigger waits", waiting(), { it }))
            add(judged("a table of other weights", lethal(8000).then(0, DuelAction.EndTurn), { it }, How(version = 2)))
            add(judged("before the first turn", DuelGame.start(MatchTable.header("m1", 1L, listOf(0, 1).map { i -> Bench.decks[i].let { MatchSeat(it.id, it.id, it.name, it.main, it.extra) } }, 0L)).let { it.copy(floor = it.cursor) }.then(0, DuelAction.Lp(0, -100)), { it }, twins = false))
            add(judged("a one-player table", lethal().let { l -> l.copy(header = l.header.copy(solo = true)) }.let { read(DuelCodec.encode(it.record())).copy(floor = it.floor) }.then(0, DuelAction.EndTurn), { it }, twins = false))
            fun some(n: Int, from: Int = 0): (List<Decision>) -> List<Decision> = { l -> l.drop(from).let { d -> d.filterIndexed { i, _ -> i % maxOf(1, d.size / n) == 0 }.take(n) } }
            add(judged("a greedy player's decisions", greedy, some(3, 1), twins = false))
            add(judged("rites and scouts judged", other, some(2, 2), How(Bench.prior)))
            add(judged("the search's own decisions", searched, some(3), How(Prior.Interaction(mapOf(FxRef.WARD to 0.4, FxRef.VEIL to 0.2)), version = 1)))
            // Answers alone, whose ways are judged for the seat that is not the turn player.
            for ((name, c) in listOf("answered" to chained(true), "let go" to chained(false, Provenance(Provenance.AI, aiSeat = 1, aiKnows = "self")))) { add(decisions("a chain $name", c)); add(judged("a chain $name, judged", c, { l -> l.filter { it.seat == 1 } })) }

            val entry = Play(id = "x1", kind = Play.Kind.DECISION, title = "Swing with the Knight", cards = listOf(" Example Knight "), choice = "bp", why = "it has lethal")
            val replay = kept(lethal().then(0, DuelAction.Phase(DuelPhase.BATTLE)).then(0, DuelAction.Attack(0, knight, null)).then(0, DuelAction.EndTurn))
            val three = listOf("r2" to replay, "r1" to replay, "r3" to replay)
            val plays = listOf(
                entry, entry.copy(id = "x2", why = "always swing"), entry.copy(id = "x3", cards = listOf("Example Colossus")), entry.copy(id = "x4", againstId = "d9"), entry.copy(id = "x5", againstId = "d2", going = Play.Going.FIRST),
                entry.copy(id = "x6", going = Play.Going.SECOND), entry.copy(id = "x7", choice = "keep the lamp"), entry.copy(id = "x8", choice = "bp; end"), entry.copy(id = "x9", cards = listOf("", "example pawn")), entry.copy(id = "y1", choice = ""), entry.copy(id = "y2", cards = listOf("Example Echo")), entry.copy(id = "y3", againstId = " "),
            )
            add(checked("an entry judged where its cards stand", plays, three, "d1", 1L))
            add(checked("the other deck's decisions", plays.take(6), three, "d2", 1L))
            add(checked("two replays, and one of another deck", plays.take(3), three.take(2) + ("r9" to kept(hand, "d7", "d1")), "d1", 1L))
            add(checked("a mirror, and one player's table", plays.take(4) + entry.copy(id = "y4", againstId = "d1"), listOf("r1" to kept(lethal().then(0, DuelAction.Phase(DuelPhase.BATTLE)).then(1, DuelAction.Lp(1, -1)), "d1", "d1")) + ("r2" to DuelCodec.encode(DuelCodec.decode(replay)!!.let { it.copy(header = it.header.copy(solo = true)) })), "d1", 1L))
            add(checked("a run stopped at once", plays.take(2), three, "d1", 1L, stopAfter = 0))
            add(checked("a run stopped part way", plays.take(2), three, "d1", 1L, stopAfter = 2))
            add(checked("the search's own reading", plays.take(2), three.take(1) + ("r4" to kept(lethal(8000).then(0, DuelAction.EndTurn))) + ("r5" to kept(lethal().then(0, DuelAction.EndTurn))), "d1", 1L, real = true))
            val bench = listOf("g1" to greedy, "g2" to other, "G3" to searched).map { (id, game) -> id to write(game) }
            val scouts = listOf(entry.copy(cards = listOf("Example Scout"), choice = "end"), entry.copy(cards = emptyList(), choice = "m2"), entry.copy(cards = listOf("Example Pawn"), going = Play.Going.FIRST, choice = "set h1 m1; end"), entry.copy(cards = listOf("Example Warden", "Example Scout"), going = Play.Going.SECOND, choice = "n h2 m1"))
            for (seed in listOf(1L, 77L, -5_000_000_000L)) add(checked("an entry over whole duels, seed $seed", scouts, bench, "scouts", seed))
        },
    )

    // ---- misplay-words ----------------------------------------------------------------------------------------------

    private val names = listOf("Example Scout", "Example Knight", "Example Pawn", "Fens", "Scout")

    private fun book(r: SplitMix, id: Int): ReviewBook {
        fun <X> pick(vararg xs: X): X = xs[r.below(xs.size)]
        fun say() = pick("Normal Summon Example Scout", "End the turn", "Attack with Example Knight", "", " ", "Battle Phase", "Activate Example Pawn" + " again and again".repeat(9))
        fun n() = r.below(400) / 10.0
        return ReviewBook(
            "r$id", "d$id", pick("search-v0", "search-v3"), pick("Fast", "Strong"), r.below(50).toLong(), pick(0L, r.below(1000).toLong()),
            List(r.below(14)) {
                Judged(
                    r.below(90), r.below(2), pick("person", "person", "ai", "ai", "guest", null), say(), say(), List(r.below(3)) { say() }, pick(0.0, n(), n(), 12.0, 100.0), n(), pick(null, null, "INACCURACY", "MISTAKE", "BLUNDER", "ODD"), r.below(9),
                    r.below(4) > 0, if (r.below(5) == 0) pick("before the first turn", "") else null, r.below(4), pick("", "Main 1", "Battle"), List(r.below(5)) { Way(say(), n()) }, pick(null, null, null, "search-v0"), pick("self", "self", "self", "auto", null),
                )
            },
            r.below(4) > 0, r.below(3) * 10, pick("", "blank", "interaction", "field", "decklist", "other"), pick("", "0123456789ab"), pick(null, "2026-10-01"),
        )
    }

    private fun monthOf(at: Long): String = listOf("2026-09", "2026-10", "2025-12", "odd", "2026-13", "6-1", "2026-+7", "x-02-y", "-1")[(at % 9).toInt()]

    private fun side(s: AiBesideYou.Side): JsonObject = buildJsonObject { put("counts", "${s.judged} ${s.total} ${s.misplays} ${s.inaccuracies}"); put("numbers", JsonArray(listOf(s.rate, s.range.first, s.range.second, s.meanDrop, s.drop).map(ParityJson::double))) }

    private fun lessons(b: ReviewBook, against: String, id: String, known: Set<String>): JsonArray = JsonArray(MisplayLessons.of(b, names, against, id, known).map { l ->
        val d = l.draft
        T.words(listOf("${l.judged.at}", l.ref, "${d.kind}", "${d.title}", "${d.situation}", "${d.choice}", "${d.why}", "${d.cards}", "${d.against}", "${d.againstId}", "${d.sources?.map { "${it.ref} | ${it.note}" }}", "${d.confidence}", "${d.body} ${d.needs} ${d.steps} ${d.going}"))
    })

    private fun reviews(name: String, texts: List<String>): ParityCase = ParityCase(name, buildJsonObject { put("op", "reviews"); put("books", T.words(texts)); put("names", T.words(names)) }, T.or {
        val books = texts.mapNotNull(ReviewCodec::decode)
        val months = MisplayRate.byMonth(books, monthOf = ::monthOf)
        val others = MisplayRate.byMonth(books, { b, j -> b.complete && j.seat == 1 }, ::monthOf)
        buildJsonObject {
            put("list", ReviewWords.list(books, months) { "The $it" }); put("months", T.words((months + others).map { "${it.month} ${it.decisions} ${it.misplays} ${it.inaccuracies} ${it.label}" })); put("rates", JsonArray(months.flatMap { listOf(it.rate, it.range.first, it.range.second) }.map(ParityJson::double)))
            put("replays", JsonArray(books.map { b -> T.words(listOf(ReviewWords.replay(b, "A name", all = false), ReviewWords.replay(b, "", all = true), "${PriorPrint.words(b)}", MarkCount.of(b, "ai").words, "${MarkCount.of(b, "person")}", "${b.fits(10, b.print)} ${b.fits(0, "")}")) }))
            put("beside", AiBesideYou.read(books)?.let { r -> buildJsonObject { put("ai", side(r.ai)); put("you", side(r.you)); put("reading", "${r.replays} ${r.aiLower} ${r.youLower} ${r.aiFewer} ${r.youFewer}"); put("words", T.words(listOf(AiBesideYou.words(r), AiBesideYou.words(r, "Chessy")))) } } ?: JsonNull)
            put("lessons", JsonArray(books.map { b -> JsonArray(listOf(lessons(b, "", "", emptySet()), lessons(b, "Fens", "d2", b.decisions.take(4).map { MisplayLessons.ref(b.replay, it.at) }.toSet()))) }))
        }
    })

    private fun runs(r: SplitMix): List<ExamRun> = List(r.below(4)) {
        ExamRun(r.below(5).toLong(), if (r.below(3) == 0) "d2" else "d1", model = listOf("", " ", "made-up")[r.below(3)], answers = List(r.below(4) * r.below(5)) { ExamAnswer("a$it", 0, 1, 1, listOf("Fens"), first = r.below(2) == 0) })
    }

    /** Two sittings at one moment, and an opponent whose name is blank. */
    private fun edges(): ParityCase {
        val at = com.kaiharimoto.mastertool.core.duel.record.ResultSeat("Person One", "d2", player = "person")
        val won = List(3) { DuelResult("r$it", winner = if (it == 2) null else it, how = "lp", seats = listOf(at, com.kaiharimoto.mastertool.core.duel.record.ResultSeat("Ai", "d1", player = "ai")), ai = com.kaiharimoto.mastertool.core.duel.record.AiPlay(1, moves = 5)) }
        fun sat(model: String, right: Int) = ExamRun(5L, "d1", model = model, answers = List(4) { ExamAnswer("a$it", 0, 1, 1, listOf("Fens"), first = it < right) })
        return report("the measures' edges", listOf(sat("first", 1), sat("second", 3)), won, emptyList())
    }

    private fun report(name: String, r: SplitMix): ParityCase {
        val exams = runs(r)
        val results = List(r.below(30)) { i -> ParityDuelMatch.result(r, i).let { d -> if (r.below(4) == 0) d.copy(ai = d.ai?.copy(engine = "search-v0")) else d }.let { d -> if (r.below(3) == 0) d.copy(kind = null, whatIf = false, seats = d.seats.mapIndexed { k, s -> s.copy(deckId = if (k == 1) "d1" else listOf("d1", "d2", null)[r.below(3)]) }) else d } }
        val books = List(r.below(4)) { book(r, it) }
        return report(name, exams, results, books)
    }

    private fun report(name: String, exams: List<ExamRun>, results: List<DuelResult>, books: List<ReviewBook>): ParityCase {
        val asked = listOf(Triple("d1", null, null), Triple("d1", "d2", "Fens"), Triple("d1", "d2", " "), Triple("d1", "d1", null), Triple("d9", "d2", "Fens"))
        return ParityCase(name, buildJsonObject {
            put("op", "report"); put("exams", T.words(exams.map { json.encodeToString(ExamRun.serializer(), it) })); put("results", T.words(results.map(DuelResultCodec::encode))); put("books", T.words(books.map(ReviewCodec::encode)))
        }, JsonArray(asked.map { (deck, id, called) -> W.text(json.encodeToString(ListSerializer(ReportMeasures.Measured.serializer()), ReportMeasures.of(deck, exams, results, id, called, books))) }))
    }

    private fun printed(name: String, priors: List<Prior>): ParityCase = ParityCase(name, buildJsonObject { put("op", "priors"); put("priors", JsonArray(priors.map(S::priorEl))) }, JsonArray(priors.map { p ->
        T.words(listOf(PriorPrint.kind(p), PriorPrint.of(p), "${PriorPrint.fromField(p)}", ReviewCodec.encode(ReviewBook("r").under(p, "2026-10-01")), "${PriorPrint.words(ReviewBook("r").under(p))}"))
    }))

    private fun prior(r: SplitMix): Prior = when (r.below(4)) {
        0 -> Prior.Decklist(List(r.below(6)) { 900_000_000 + r.below(9) }, List(r.below(3)) { 900_000_000 + r.below(9) })
        1 -> Prior.Field(List(r.below(4)) { Prior.Strategy(r.below(1000) / 997.0, List(r.below(3)) { List(r.below(4)) { r.below(20) - 5 } }) })
        2 -> Prior.Interaction((0 until r.below(5)).associate { r.below(12) to r.below(1000) / 991.0 })
        else -> Prior.Blank
    }

    private fun words(): ParityLane = ParityLane(
        "misplay-words",
        "MisplayRate.byMonth; Month.rate, label, range; MarkCount; ReviewWords.list, replay; PriorPrint; ReviewBook.under; AiBesideYou; MisplayLessons; ReportMeasures.of",
        buildList {
            add(reviews("no review yet", emptyList()))
            for (k in 1..14) add(reviews("reviews drawn $k", SplitMix(900L + k).let { r -> List(1 + k % 5) { ReviewCodec.encode(book(r, it)) } }))
            // A lesson's edges: one world, the way played among the others, a title at its length, points that round.
            val edge = Judged(3, 1, "ai", "Keep it", "b".repeat(119) + "cde", drop = 12.27, mark = "MISTAKE", worlds = 2, knows = "self", ways = listOf(Way("best", 0.0), Way("Keep it", 12.27), Way("Else", 3.99), Way("Other", 4.0), Way("Last", 5.0)))
            add(reviews("a lesson's edges", listOf(ReviewCodec.encode(ReviewBook("e", decisions = listOf(edge, edge.copy(worlds = 1, at = 9), edge.copy(at = 10, best = "c".repeat(120)), edge.copy(at = 11, mark = "BLUNDER", ways = emptyList())))))))
            // One of the two judged at nothing: neither misplays the less.
            for (who in listOf("ai", "person")) add(reviews("nothing of the $who's judged", List(4) { b -> ReviewCodec.encode(ReviewBook("n$b", at = 5L, decisions = listOf("ai" to 0, "person" to 1).flatMap { (by, seat) -> List(10) { i -> Judged(i, seat, by, mark = if (by == who) null else "BLUNDER", why = if (by == who) "not here" else null, knows = "self") } })) }))
            // Enough of one side's to tell it from the other: Ai's the fewer, then the person's.
            fun met(ai: Int, you: Int, n: Int) = List(n) { b -> ReviewCodec.encode(ReviewBook("m$b", at = 5L, played = 3L, decisions = List(10) { i -> Judged(i, 0, "ai", drop = if (i < ai) 12.0 else 0.0, mark = if (i < ai) "MISTAKE" else null, knows = "self") } + List(10) { i -> Judged(20 + i, 1, "person", drop = if (i < you) 20.0 else 0.5, mark = if (i < you) "BLUNDER" else null) })) }
            add(reviews("Ai misplays less", met(1, 6, 8))); add(reviews("the person misplays less", met(7, 2, 8))); add(reviews("one replay tells nothing", met(1, 2, 1))); add(reviews("each as often", met(3, 3, 4))); add(reviews("fewer by the ranges alone", met(0, 10, 2))); add(reviews("fewer by the days alone", met(3, 4, 7)))
            ParityStir.made("misplay-words") { i, r -> listOf(reviews("reviews of a stir $i", List(1 + r.below(5)) { ReviewCodec.encode(book(r, it)) }), report("measures of a stir $i", r), printed("priors of a stir $i", List(3) { prior(r) })) }.forEach(::add)
            ParityStir.documents("misplay-reviews", listOf(ReviewCodec.encode(book(SplitMix(901L), 3)))).forEach { add(reviews("a review's file ${ParityJson.sha256(it.encodeToByteArray()).take(12)}", listOf(it))) }
            add(edges())
            add(report("a sitting of one answer", listOf(ExamRun(1L, "d1", answers = listOf(ExamAnswer("a", 0, 1, 1, listOf("Fens"), first = true)))), emptyList(), emptyList()))
            for (k in 1..10) add(report("what measured how well it plays $k", SplitMix(40L * k)))
            add(printed("what a review guessed from", listOf(
                Prior.Blank, Prior.Decklist(listOf(3, 1, 2), listOf(9, 8)), Prior.Decklist(listOf(1, 2, 3), listOf(8, 9)), Prior.Decklist(emptyList(), emptyList()), Prior.Field(emptyList()), Prior.Field(listOf(Prior.Strategy(0.5, listOf(listOf(2, 1), listOf(1))), Prior.Strategy(0.25, listOf(listOf(4))))),
                Prior.Field(listOf(Prior.Strategy(0.25, listOf(listOf(4))), Prior.Strategy(0.5, listOf(listOf(1), listOf(1, 2))))), Prior.Interaction(mapOf(7 to 0.42, 3 to 0.18)), Prior.Interaction(mapOf(3 to 0.18, 7 to 0.4200004)), Prior.Interaction(mapOf(3 to 0.18, 7 to 0.43)), Bench.prior,
            )))
            for (k in 1..6) add(printed("priors drawn $k", SplitMix(7L * k).let { r -> List(4) { prior(r) } }))
        },
    )
}

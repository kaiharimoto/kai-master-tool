package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.match.AgentPlayer
import com.kaiharimoto.mastertool.core.duel.match.AiMatch
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchLaw
import com.kaiharimoto.mastertool.core.duel.match.MatchMemo
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchPrompt
import com.kaiharimoto.mastertool.core.duel.match.MatchReferee
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/*
 * R6.6b, two Ai sessions playing each other (docs/rust/REMAINING.md): the law of what only an effect does, the referee,
 * the table's tools, what a seat is told, and whole matches of scripted players. What a player does is written in the
 * case, move by move, so the same script plays both ports; models, prices and connections are made up but for the names
 * Kotlin's own table of model names is asked for.
 */
internal object ParityDuelMatch {
    fun lanes(): List<ParityLane> = listOf(law(), referee(), prompt(), table(), door(), run(), records())

    private val T = ParityTables
    private val W = ParityDuelText
    private val A = ParityDuelAi
    private val json = DuelCodec.json

    private fun JsonObject.int(key: String): Int = getValue(key).jsonPrimitive.int
    private fun JsonObject.intOr(key: String): Int? = get(key)?.jsonPrimitive?.intOrNull
    private fun JsonObject.text(key: String): String = getValue(key).jsonPrimitive.content
    private fun line(build: JsonObjectBuilder.() -> Unit): JsonObject = buildJsonObject(build)
    private fun sha(text: String) = ParityJson.sha256(text.encodeToByteArray())

    // ---- match-law --------------------------------------------------------------------------------------------------

    /** One of every action a law speaks of, by [seat] on a table laid as `ParityTables.crowd` and its like are. */
    private fun every(seat: Int): List<List<DuelAction>> {
        val u = T::uid
        val o = 1 - seat
        val gy = Place.Pile(0, PileKind.GY)
        val long = "x".repeat(MatchLaw.TALK)
        return listOf(
            listOf(DuelAction.Move(u(0, 0), gy)), listOf(DuelAction.Move(u(0, 5), gy)), listOf(DuelAction.Move(u(1, 5), gy)), listOf(DuelAction.Move(u(1, 5), Place.Pile(1, PileKind.HAND))), listOf(DuelAction.Move(u(1, 0), Place.Pile(1, PileKind.GY))),
            listOf(DuelAction.Move(u(0, 15), gy)), listOf(DuelAction.Move(u(1, 15), gy)), listOf(DuelAction.Move(u(0, 7), Place.Pile(0, PileKind.HAND))), listOf(DuelAction.Move(99, gy)), listOf(DuelAction.Move(u(1, 5), T.zone(seat, ZoneKind.MONSTER, 4))),
            listOf(DuelAction.Draw(seat)), listOf(DuelAction.Shuffle(seat)), listOf(DuelAction.Reveal(seat, listOf(u(seat, 15)))), listOf(DuelAction.Reveal(seat, listOf(u(seat, 0)))), listOf(DuelAction.Reveal(seat, listOf(u(seat, 0), u(o, 15)))),
            listOf(DuelAction.Lp(seat, -500)), listOf(DuelAction.Lp(seat, 0)), listOf(DuelAction.Lp(seat, 500)), listOf(DuelAction.Lp(seat, set = 4000)), listOf(DuelAction.Lp(o, -500)), listOf(DuelAction.Lp(o, 0)), listOf(DuelAction.Lp(o, 500)), listOf(DuelAction.Lp(o, set = 0)),
            listOf(DuelAction.Position(u(0, 5), CardPosition.FACE_UP_DEF)), listOf(DuelAction.Position(u(1, 5), CardPosition.FACE_UP_DEF)), listOf(DuelAction.Counter(u(0, 5), 1)), listOf(DuelAction.Counter(u(1, 5), 1)), listOf(DuelAction.Counter(u(0, 5), 1, "n".repeat(40))), listOf(DuelAction.Counter(u(1, 5), 1, "n".repeat(41))),
            listOf(DuelAction.Token(seat, T.zone(seat, ZoneKind.MONSTER, 4))), listOf(DuelAction.Token(seat, T.zone(o, ZoneKind.MONSTER, 4))), listOf(DuelAction.Token(seat, T.zone(seat, ZoneKind.MONSTER, 4), name = "n".repeat(40))), listOf(DuelAction.Lp(o, -500, set = 4000)), listOf(DuelAction.Token(seat, T.zone(seat, ZoneKind.MONSTER, 4), name = "n".repeat(41))),
            listOf(DuelAction.Negate(seat, 1)), listOf(DuelAction.ChainResolve), listOf(DuelAction.ChainClear), listOf(DuelAction.ChainAdd(seat, u(seat, 5))), listOf(DuelAction.ChainAdd(seat, u(o, 5))), listOf(DuelAction.ChainAdd(seat, null, "$long!")), listOf(DuelAction.ChainAdd(seat, null, long)),
            listOf(DuelAction.Target(seat, u(seat, 5), listOf(u(o, 5)))), listOf(DuelAction.Target(seat, u(o, 5), listOf(u(o, 5)))), listOf(DuelAction.Target(seat, null, listOf(u(o, 5)))),
            listOf(DuelAction.Unlock(1)), listOf(DuelAction.Unlock(2)), listOf(DuelAction.Unlock(9)), listOf(DuelAction.Lock(seat, "x".repeat(200))), listOf(DuelAction.Lock(seat, "x".repeat(201))),
            listOf(DuelAction.Dice(seat)), listOf(DuelAction.Coin(seat)), listOf(DuelAction.Pick(seat, gy)), listOf(DuelAction.Phase(DuelPhase.END)), listOf(DuelAction.EndTurn), listOf(DuelAction.Chat(seat, long)), listOf(DuelAction.Chat(seat, "$long.")), listOf(DuelAction.Note(long, seat)), listOf(DuelAction.Note("$long.", seat)),
            listOf(DuelAction.Concede(seat)), listOf(DuelAction.Answer(seat, true)), listOf(DuelAction.Attack(seat, u(seat, 5), null)), listOf(DuelAction.Ping(seat)), listOf(DuelAction.Thinking(seat)),
            // Each on the table the one before left; one the physics refuses ends the reading.
            listOf(DuelAction.Move(u(seat, 5), Place.Pile(seat, PileKind.HAND)), DuelAction.Draw(seat)), listOf(DuelAction.Move(99, gy), DuelAction.Draw(seat)), listOf(DuelAction.Phase(DuelPhase.BATTLE), DuelAction.Lp(o, -500)), listOf(DuelAction.ChainResolve, DuelAction.Draw(seat)),
            listOf(DuelAction.ChainAdd(seat, null, "mine"), DuelAction.EndTurn), emptyList(),
        ) + (0..23).map { listOf(DuelAction.Attack(seat, u(seat, 5), u(o, 5)), DuelAction.Move(u(o, it), Place.Pile(o, PileKind.GY))) } + listOf(
            // What a battle destroys: the monster an attack met, or one that attacked, and only to a graveyard.
            listOf(DuelAction.Attack(seat, u(seat, 5), u(o, 5)), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.BANISHED))), listOf(DuelAction.Attack(seat, u(seat, 5), u(o, 5)), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.HAND))),
            listOf(DuelAction.Attack(seat, u(seat, 5), null), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.GY))), listOf(DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.GY)), DuelAction.Attack(seat, u(seat, 5), null)),
            listOf(DuelAction.Attack(seat, u(seat, 5), u(o, 5)), DuelAction.Phase(DuelPhase.MAIN2), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.GY))), listOf(DuelAction.Attack(seat, u(seat, 5), u(o, 5)), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.HAND)), DuelAction.Move(u(o, 5), Place.Pile(o, PileKind.GY))),
        )
    }

    private val lawTables: List<ParityTables.Table> = listOf(
        T.main, T.battle, T.crowd, T.chain, T.workedChain,
        T.crowd.plus("South's own link in the Battle Phase", DuelAction.ChainAdd(0, T.uid(0, 5)), DuelAction.ChainAdd(1, T.uid(1, 5))),
        T.crowd.plus("a monster taken", DuelAction.Move(T.uid(1, 5), T.zone(0, ZoneKind.MONSTER, 4))),
        T.crowd.plus("an attack made", DuelAction.Attack(0, T.uid(0, 5), T.uid(1, 5))),
        T.crowd.plus("the monster attacked put among the Spells", DuelAction.Attack(0, T.uid(0, 5), T.uid(1, 5)), DuelAction.Move(T.uid(1, 5), T.zone(1, ZoneKind.SPELL, 4))),
        T.crowd.plus("an attacker taken", DuelAction.Attack(0, T.uid(0, 5), T.uid(1, 5)), DuelAction.Move(T.uid(0, 5), T.zone(1, ZoneKind.MONSTER, 3))),
        T.crowd.plus("South's turn, in the Battle Phase", DuelAction.EndTurn, DuelAction.Phase(DuelPhase.BATTLE)),
    )

    private val kinds: List<CueKind?> = listOf(null) + CueKind.entries

    private fun law(): ParityLane = ParityLane(
        "match-law",
        "MatchLaw.refusal, resolving, chance, talk",
        buildList {
            for (t in lawTables) add(W.atTable("what only an effect does: ${t.name}", t, (0..1).flatMap { seat ->
                listOf(null, CueKind.PLAY, CueKind.RESOLVE).map { kind ->
                    ParityDuelText.Ask("law", seat, every(seat).map { T.words(it.map(W::actionText)) }, line { kind?.let { put("kind", it.name) } }) { s, l ->
                        W.text(MatchLaw.refusal(s, seat, kind, l.jsonArray.map { json.decodeFromString(DuelAction.serializer(), it.jsonPrimitive.content) }))
                    }
                }
            }))
            add(W.atTable("who is resolving", T.chain, (0..1).map { seat ->
                ParityDuelText.Ask("resolving", seat, kinds.map { k -> k?.let { JsonPrimitive(it.name) } ?: JsonNull }) { s, l -> JsonPrimitive(MatchLaw.resolving(s, seat, kinds.first { k -> k?.name == l.jsonPrimitive.takeIf { l !is JsonNull }?.content })) }
            }))
            val all = every(0).flatten()
            add(ParityCase("words and chance", buildJsonObject { put("op", "kinds"); put("actions", T.words(all.map(W::actionText))) }, buildJsonArray {
                add(T.ints(all.map { if (MatchLaw.talk(it)) 1 else 0 })); add(T.ints(all.map { if (MatchLaw.chance(it)) 1 else 0 }))
                add(T.ints(listOf(MatchLaw.TALK, MatchLaw.LOCK, MatchLaw.NAME, MatchLaw.TALK_PER_CUE, MatchLaw.ROLLS_PER_CUE))); add(MatchLaw.EFFECT_ONLY)
            }))
        },
    )

    // ---- match-referee ----------------------------------------------------------------------------------------------

    fun rulesJson(r: MatchRules): JsonObject = buildJsonObject {
        val d = MatchRules()
        if (r.turnCap != d.turnCap) put("turnCap", r.turnCap)
        if (r.cueMoves != d.cueMoves) put("cueMoves", r.cueMoves)
        if (r.cueMillis != d.cueMillis) put("cueMillis", r.cueMillis)
        if (r.playCues != d.playCues) put("playCues", r.playCues)
        if (r.stalls != d.stalls) put("stalls", r.stalls)
        if (r.failures != d.failures) put("failures", r.failures)
        if (r.windows != d.windows) put("windows", r.windows)
        if (r.maxCues != d.maxCues) put("maxCues", r.maxCues)
        if (r.tokenCap != d.tokenCap) put("tokenCap", r.tokenCap)
        if (r.strict != d.strict) put("strict", r.strict)
        if (r.turnCues != d.turnCues) put("turnCues", r.turnCues)
    }

    private fun memoText(m: MatchMemo): String =
        "${m.passedOn} ${m.turn} ${m.playCues} ${m.stalls} ${m.failures.joinToString("/")} ${m.cues} ${m.tokens} ${m.read.joinToString("/")} ${m.turnCues}"

    private fun memoJson(m: MatchMemo): JsonObject = buildJsonObject {
        m.passedOn?.let { put("passedOn", it) }
        if (m.turn != 0) put("turn", m.turn); if (m.playCues != 0) put("playCues", m.playCues); if (m.stalls != 0) put("stalls", m.stalls)
        if (m.failures.any { it != 0 }) put("failures", T.ints(m.failures)); if (m.cues != 0) put("cues", m.cues); if (m.tokens != 0L) put("tokens", m.tokens); if (m.turnCues != 0) put("turnCues", m.turnCues)
    }

    private fun doesText(t: MatchReferee.Next.Table): String = "${t.seat} ${t.actions.joinToString { W.actionText(it) }} | ${t.note}"

    private fun nextText(n: MatchReferee.Next): String = when (n) {
        is MatchReferee.Next.Over -> "over ${n.winner} ${n.how}"
        is MatchReferee.Next.Limit -> "limit ${n.why}"
        is MatchReferee.Next.Table -> "table ${doesText(n)}"
        is MatchReferee.Next.Cue -> "cue ${n.seat} ${n.kind}"
    }

    private val memos = listOf(
        MatchMemo(), MatchMemo(passedOn = 1), MatchMemo(passedOn = 3), MatchMemo(turn = 1, turnCues = 40), MatchMemo(turn = 1, turnCues = 39), MatchMemo(turn = 2, turnCues = 41), MatchMemo(tokens = 500_000), MatchMemo(tokens = 499_999, cues = 300), MatchMemo(cues = 299),
        MatchMemo(turn = 1, playCues = 4, stalls = 1, failures = listOf(2, 2)),
    )
    val someRules = listOf(MatchRules(), MatchRules(turnCap = 0), MatchRules(stalls = 5, playCues = 1, failures = 1, turnCues = 1), MatchRules(turnCap = 1), MatchRules(turnCap = 2))

    /** The tables a referee reads, as the logs of duels. */
    val refereed: List<Pair<String, DuelGame>> by lazy {
        fun g(t: ParityTables.Table, vararg a: DuelAction) = ParityDuelAi.game(t, *a)
        fun walkTo(name: String, base: DuelGame, seat: Int, vararg a: DuelAction, at: Map<Int, String> = emptyMap()): Pair<String, DuelGame> {
            val r = if (at.isEmpty()) base.act(a.toList(), seat, by = ParityDuelAi.ai(seat)) else com.kaiharimoto.mastertool.core.duel.net.DuelHost.act(base, seat, a.toList(), at, by = ParityDuelAi.ai(seat))
            check(r.ok) { "$name: ${r.problem}" }
            return name to r.game
        }
        val main = g(T.main)
        val tie = (1L..500L).firstNotNullOf { seed ->
            val d = (0..1).fold(DuelGame.of(DuelRecord(T.header(opening = true, hand = 5).copy(seed = seed)))) { d, seat -> d.act(listOf(DuelAction.OpeningRoll(seat)), seat).game }
            d.takeIf { it.state.opening?.tied == true }
        }
        val second = (0..1).flatMap { seat -> listOf(true, false).map { seat to it } }.firstNotNullOf { (seat, first) -> g(T.chosen).act(listOf(DuelAction.GoFirst(seat, first)), seat).takeIf { it.ok }?.game?.takeIf { it.state.opening?.first == 1 } }
        val both = mapOf(0 to Windows.ALWAYS, 1 to Windows.ALWAYS)
        val emptied = ParityTables.Table("a Deck run out on its turn", T.header(main = listOf(T.WYRM, T.PLUMS, T.FENS)), listOf(DuelAction.Draw(0, 3), DuelAction.EndTurn, DuelAction.Phase(DuelPhase.MAIN1), DuelAction.EndTurn))
        listOf(
            "main" to main, "battle" to g(T.battle), "a chain" to g(T.chain), "a bare link" to g(T.bareLink), "an ask" to g(T.proposal), "before the roll" to g(T.opening), "one thrown" to g(T.rolled), "won" to g(T.chosen), "tied" to tie, "tied, one thrown again" to tie.act(listOf(DuelAction.OpeningRoll(0)), 0).game,
            "over" to g(T.over), "a turn begun" to g(T.main, DuelAction.EndTurn), "drawn for" to g(T.main, DuelAction.EndTurn, DuelAction.Draw(1)), "nothing left to draw" to g(emptied), "the last card drawn" to g(emptied).let { d -> d.act(listOf(DuelAction.Draw(0)), 0, by = ParityDuelAi.ai(0)).game }, "the last card but one drawn" to g(ParityTables.Table("a Deck run out by its draw", T.header(main = listOf(T.WYRM, T.PLUMS, T.FENS, T.WYRM)), listOf(DuelAction.Draw(0, 3), DuelAction.EndTurn, DuelAction.Phase(DuelPhase.MAIN1), DuelAction.EndTurn)), DuelAction.Draw(0)), "a hand that hides" to g(T.leak), "a Deck dealt whole on turn 1" to g(ParityTables.Table("a Deck dealt whole", T.header(main = listOf(T.WYRM, T.PLUMS, T.FENS)), listOf(DuelAction.Draw(0, 3)))), "South chose to go first" to second, "one player" to g(T.solo), "the End Phase" to g(T.ended),
            "down to nought" to g(T.main, DuelAction.Lp(1, set = 0)), "both down" to g(T.main, DuelAction.Lp(1, set = 0), DuelAction.Lp(0, set = -5)), "ahead" to g(T.main, DuelAction.Lp(1, -3000)), "behind" to g(T.main, DuelAction.Lp(0, -3000)),
            walkTo("a window open", main, 0, DuelAction.Phase(DuelPhase.BATTLE), at = both), walkTo("a window on a link", main, 0, DuelAction.ChainAdd(0, T.uid(0, 5)), at = both),
        ).map { (name, g) -> name to handed(g) }
    }

    /** [g] as a case hands it over: its record read back, and the window that no record keeps. */
    private fun handed(g: DuelGame): DuelGame = ParityDuelAi.read(ParityDuelAi.recordText(g)).let { h ->
        val w = g.state.window?.let { com.kaiharimoto.mastertool.core.duel.ResponseWindow(it.opener, it.responder, it.entry) }
        h.copy(state = h.state.copy(window = w))
    }

    fun stateOf(g: DuelGame): JsonObject = buildJsonObject { put("record", ParityDuelAi.recordText(g)); g.state.window?.let { put("window", T.ints(listOf(it.opener, it.responder, it.entry))) } }

    private fun referee(): ParityLane = ParityLane(
        "match-referee",
        "MatchReferee.next, after, limit, limitWords",
        buildList {
            add(ParityCase("a match's own rules", buildJsonObject { put("op", "numbers") }, MatchRules().let { r -> T.words(listOf(r.turnCap, r.cueMoves, r.cueSteps, r.cueMillis, r.playCues, r.stalls, r.failures, r.windows, r.maxCues, r.tokenCap, r.strict, r.turnCues, r.paceMs).map { "$it" }) }))
            for ((name, g) in refereed) add(ParityCase("what comes next: $name", buildJsonObject {
                put("op", "next"); put("game", stateOf(g)); put("rules", JsonArray(someRules.map(::rulesJson))); put("memos", JsonArray(memos.map(::memoJson)))
            }, buildJsonObject {
                put("next", W.packed(someRules.flatMap { r -> memos.map { m -> T.or { JsonPrimitive(nextText(MatchReferee.next(g, m, r))) } } }))
                put("limit", MatchReferee.limit(g.state).let { "${it.first} ${it.second}" }); put("words", MatchReferee.limitWords(g.state, "a made-up limit"))
            }))
            // Every cue ended at every table, from the same table and from another: what it leaves the table to do.
            for ((i, was) in refereed.withIndex()) {
                val ends = listOf(was, refereed[(i + 1) % refereed.size], refereed[(i + 7) % refereed.size])
                add(ParityCase("a cue ended: ${was.first}", buildJsonObject {
                    put("op", "after"); put("before", stateOf(was.second)); put("after", JsonArray(ends.map { stateOf(it.second) })); put("rules", JsonArray(someRules.map(::rulesJson))); put("memos", JsonArray(memos.map(::memoJson)))
                }, W.packed(ends.flatMap { (_, g) -> CueKind.entries.flatMap { kind -> (0..1).flatMap { seat -> cueds(seat, kind).flatMap { c -> someRules.take(3).flatMap { r -> memos.filterIndexed { k, _ -> k in listOf(0, 1, 2, 9) }.map { m ->
                    MatchReferee.after(was.second, g, c, m, r).let { a -> JsonPrimitive(memoText(a.memo) + " > " + a.table.joinToString(" & ") { doesText(it) }) }
                } } } } } })))
            }
        },
    )

    private fun cueds(seat: Int, kind: CueKind) = listOf(MatchReferee.Cued(seat, kind, 0, null, 5), MatchReferee.Cued(seat, kind, 2, "the provider is down"), MatchReferee.Cued(seat, kind, 2, null, 7))

    // ---- match-prompt -----------------------------------------------------------------------------------------------

    private val specs: List<ToolSpec> get() = MatchPrompt.tools(AiTools.all.filter { it.name in AiMatch.TOOLS })

    private val aBook = Playbook("d0", listOf(
        Play("p1", Play.Kind.LINE, "The Wyrm line", needs = listOf("Blue-Iced White Wyrm"), body = "Set it, then wait."), Play("p2", Play.Kind.CARD, "Pot of Plums", body = "Draws nothing here.", cards = listOf("Pot of Plums")), Play("p3", Play.Kind.PRINCIPLE, "Pass well", body = "Say so."),
        Play("p4", Play.Kind.MATCHUP, "Against Mages", body = "Mirror Fens on the Dusk Mage.", cards = listOf("Dusk Mage"), against = "Mages"),
        // Its cards lie face-down on the table that hides, and nothing shows them.
        Play("p5", Play.Kind.DECISION, "What lies Set", choice = "wait", cards = listOf("Mirror Fens")), Play("p6", Play.Kind.DECISION, "What lies Set in front", choice = "wait", cards = listOf("Battle Fennel")), Play("p7", Play.Kind.DECISION, "A Set Wyrm", choice = "wait", cards = listOf("Blue-Iced White Wyrm")),
    ))

    private fun matchTable(g: DuelGame, rules: MatchRules, book: Playbook? = null, perSeat: List<String>? = null): MatchTable = MatchTable(
        g, A.catalog, rules,
        cardText = { n -> if (n == "Pot of Plums" || n == "Dusk Mage" || n == "Made-up") "The printed text of $n." else null },
        now = { 77L },
        knowledge = { seat, tool, input -> if (tool == "playbook_read" && seat == 0) "read $input" else null },
        playbook = { seat -> book.takeIf { seat == 0 } },
        seatWindows = perSeat?.let { w -> { seat: Int -> w[seat] } },
    )

    private fun prompt(): ParityLane = ParityLane(
        "match-prompt",
        "MatchPrompt.system, head, cue, windows, tools; AiMatch.words, TOOLS",
        buildList {
            for (windows in Windows.ALL + Windows.FULL + "sometimes") add(ParityCase("what a seat is told of its table: $windows", buildJsonObject { put("op", "system"); put("windows", windows) }, buildJsonObject {
                val rules = MatchRules(turnCap = 9, cueMoves = 7, windows = windows)
                put("told", W.packed(listOf(null, "A Person").flatMap { against -> listOf("", " my guide\n").flatMap { guide -> listOf("Plums", " ").map { deck -> held(MatchPrompt.system("Ai", 1, "Seat 2", deck, rules, guide, against)) } } }))
                put("windows", MatchPrompt.windows(windows))
            }))
            add(ParityCase("a match's own tools", buildJsonObject { put("op", "tools") }, buildJsonObject {
                put("tools", JsonArray(specs.map { buildJsonObject { put("name", it.name); put("says", held(it.description)); put("schema", it.schema.toString()) } })); put("names", T.words(AiMatch.TOOLS.toList()))
                put("doing", T.words(CueKind.entries.map { AiMatch.words(it) })); put("heads", T.words(CueKind.entries.map { MatchPrompt.head(3, 4, it) })); put("page", AgentPlayer.NEW_PAGE)
            }))
            for ((name, g) in refereed) add(ParityCase("a cue at a table: $name", buildJsonObject {
                put("op", "cue"); put("game", stateOf(g)); put("catalog", T.catalogJson(A.rich)); put("book", PlaybookCodec.write(aBook))
            }, JsonArray((0..1).flatMap { seat -> CueKind.entries.flatMap { kind -> listOf(null, 0, g.cursor).map { from ->
                val t = matchTable(g, MatchRules(), aBook)
                t.beginCue(seat, kind)
                T.or { JsonPrimitive(sha(MatchPrompt.cue(t, seat, kind, 4, from, "A nudge.".takeIf { kind == CueKind.PLAY })) ) }
            } } })))
            // One of them whole, so that a difference can be read.
            val g = refereed.first { it.first == "a window on a link" }.second
            for (seat in 0..1) add(ParityCase("a cue read whole, seat $seat", buildJsonObject { put("op", "whole"); put("seat", seat); put("game", stateOf(g)); put("catalog", T.catalogJson(A.rich)); put("book", PlaybookCodec.write(aBook)) }, T.words(CueKind.entries.map { kind ->
                val t = matchTable(g, MatchRules(), aBook)
                t.beginCue(seat, kind)
                MatchPrompt.cue(t, seat, kind, 4, 3, null)
            })))
            // More has happened than a cue tells.
            val long = (1..100).fold(ParityDuelAi.game(T.main)) { d, i -> d.act(listOf(DuelAction.Lp(0, -i)), 0, by = ParityDuelAi.ai(0)).game }
            for (left in listOf(79, 80, 81, 100)) add(ParityCase("a long turn of the other's: $left lines", buildJsonObject { put("op", "since"); put("game", stateOf(long)); put("catalog", T.catalogJson(A.rich)); put("from", long.cursor - left) }, matchTable(long, MatchRules()).let { t ->
                JsonPrimitive(MatchPrompt.cue(t, 1, CueKind.PLAY, 1, long.cursor - left).lineSequence().takeWhile { it.isNotEmpty() }.joinToString("\n"))
            }))
        },
    )

    /** Kotlin's own long words, by their digest and length: its rules primer and examples name real cards. */
    private fun held(text: String): JsonElement = JsonPrimitive(sha(text) + " " + text.length)

    // ---- match-table ------------------------------------------------------------------------------------------------

    private fun ops(vararg ops: String): JsonObject = buildJsonObject { put("ops", T.words(ops.toList())) }
    private fun act(seat: Int, vararg ops: String): JsonObject = line { put("do", "tool"); put("seat", seat); put("name", "duel_act"); put("input", ops(*ops).toString()) }
    private fun tool(seat: Int, name: String, input: String = "{}"): JsonObject = line { put("do", "tool"); put("seat", seat); put("name", name); put("input", input) }
    private fun begin(seat: Int, kind: CueKind?): JsonObject = line { put("do", "begin"); put("seat", seat); kind?.let { put("kind", it.name) } }
    private val end = line { put("do", "end") }

    /** The [steps] of a session at a table, and what each was answered. */
    private fun sat(g: DuelGame, rules: MatchRules, perSeat: List<String>?, steps: List<JsonObject>): Pair<List<JsonElement>, DuelGame> {
        val t = matchTable(g, rules, aBook, perSeat)
        val refused = mutableListOf<String>()
        var moved = 0
        t.onRefused = { seat, l -> refused += "$seat $l" }
        t.onMove = { moved++ }
        val out = steps.map { s ->
            T.or {
                refused.clear()
                val said: JsonElement = one { step(t, s) }
                if (refused.isEmpty()) said else buildJsonObject { put("said", said); put("refused", T.words(refused)) }
            }
        }
        return (out + JsonPrimitive(moved)) to t.game
    }

    private fun <T> one(block: suspend () -> T): T {
        var out: Result<T>? = null
        runTest { out = runCatching { block() } }
        return out!!.getOrThrow()
    }

    private suspend fun step(t: MatchTable, s: JsonObject): JsonElement = when (s.text("do")) {
        "begin" -> { t.beginCue(s.int("seat"), s["kind"]?.jsonPrimitive?.content?.let(CueKind::valueOf)); JsonNull }
        "end" -> { t.endCue(); JsonNull }
        "table" -> JsonPrimitive(t.table(s.intOr("seat"), s.getValue("actions").jsonArray.map { json.decodeFromString(DuelAction.serializer(), it.jsonPrimitive.content) }, s["note"]?.jsonPrimitive?.content))
        "resolve" -> JsonPrimitive(t.resolveFor(s.int("seat"), "The table resolves it."))
        "since" -> T.ints((0..1).map { t.movesSince(s.int("from"), it) })
        else -> t.tool(s.int("seat"), s.text("name"), kotlinx.serialization.json.Json.parseToJsonElement(s.text("input")).jsonObject).let { (text, error) -> JsonPrimitive((if (error) "! " else "") + text) }
    }

    private fun sitting(name: String, g: DuelGame, steps: List<JsonObject>, rules: MatchRules = MatchRules(), perSeat: List<String>? = null, twin: Int? = null): ParityCase {
        val (said, after) = sat(handed(g), rules, perSeat, steps)
        val twinned = twin?.let { seat -> DuelCodec.encode(ParityDuelAi.twin(after, seat, own = true).let { r -> r.copy(entries = r.entries.take(g.cursor), cursor = g.cursor) }) }
        val other = twinned?.let { sat(ParityDuelAi.read(it), rules, perSeat, steps).first }
        return ParityCase(name, buildJsonObject {
            put("game", stateOf(g)); put("catalog", T.catalogJson(A.rich)); put("rules", rulesJson(rules)); put("book", PlaybookCodec.write(aBook)); perSeat?.let { put("windows", T.words(it)) }; put("steps", JsonArray(steps))
            twinned?.let { put("twin", it); put("seat", twin) }
        }, buildJsonObject {
            put("said", JsonArray(said)); put("record", sha(ParityDuelAi.recordText(after))); put("window", after.state.window?.let { T.ints(listOf(it.opener, it.responder, it.entry)) } ?: JsonNull)
            other?.let { o -> put("twin", buildJsonObject { said.forEachIndexed { i, a -> if (steps.getOrNull(i)?.intOr("seat") == twin && o[i] != a) put(i.toString(), o[i]) } }) }
        })
    }

    private fun table(): ParityLane = ParityLane(
        "match-table",
        "MatchTable.tool (duel_state, duel_moves, duel_act, card_info, the playbook's), brief, forPosition, table, say, resolveFor, beginCue, endCue, movesSince, header, split, seatName",
        buildList {
            val play = CueKind.PLAY
            val resolve = CueKind.RESOLVE
            for (seat in 0..1) for (t in listOf(T.leak, T.leakBattle, T.leakTheirs, T.crowd)) {
                val g = ParityDuelAi.game(t)
                add(sitting("a seat reads its table: ${t.name}, seat $seat", g, listOf(
                    tool(seat, "duel_state"), tool(seat, "duel_act", ops("draw").toString()), begin(seat, play), tool(seat, "mcp__neue__duel_state"), tool(seat, "duel_moves"), tool(seat, "duel_moves", """{"limit":3}"""), tool(seat, "duel_moves", """{"limit":9999,"card":" h1 "}"""),
                    tool(seat, "duel_moves", """{"card":"om1"}"""), tool(seat, "duel_moves", """{"card":"Wyrm"}"""), tool(seat, "duel_moves", """{"card":"nobody"}"""), tool(seat, "duel_moves", """{"card":"os1"}"""), tool(seat, "card_info"), tool(seat, "card_info", """{"cards":["h1","os1","om1","[[Made-up]]","Pot of Plums","dusk mage","oh1","s3","ex1","9","10"]}"""),
                    tool(seat, "playbook_search", """{"query":"x"}"""), tool(seat, "playbook_read", """{"ids":["p1"]}"""), tool(seat, "duel_peek"), tool(seat, "mcp__neue__course_open"),
                ), twin = seat))
            }
            val hands = ParityDuelAi.game(T.hands)
            val full = MatchRules(windows = Windows.FULL)
            add(sitting("a turn played", hands, listOf(
                begin(0, play), act(0), act(0, " ; ;"), act(0, "s h1 m1; say I hold Mirror Fens; note Pot of Plums", "a h2 s1"), act(0, "say another", "say a fourth"), act(0, "end"), tool(0, "duel_act", """{"ops":["end"],"at":"3"}"""), end, act(0, "end"),
                begin(1, CueKind.RESPOND), tool(1, "duel_state"), act(1, "pass."), act(1, "pass"), end, begin(0, resolve), tool(0, "duel_state"), act(0, "draw", "die", "coin", "die", "lp opp -500", "g om1"), act(0, "resolve", "nonsense", "end"), line { put("do", "since"); put("from", 0) }, end,
            )))
            add(sitting("what a law refuses", hands, listOf(begin(0, play)) + listOf("draw 3", "g odk1", "lp opp -7000", "lp me +3000", "lp me -100", "die", "shuffle", "clear", "note ${"x".repeat(301)}", "ss oh1", "reveal oh1", "t oh1", "link oh1", "roll", "opp concedes", "pass", "no response!", "i pass", "g h1; g h1; nonsense; g h1", "e h3 s3", "flip os1", "t om1", "end; say after", "say before; end").map { act(0, it) }))
            add(sitting("the same table with no law", hands, listOf(begin(0, play), act(0, "draw 2", "g odk1", "lp opp -500", "say one", "say two", "say three", "say four", "say five", "die", "die", "die"), act(0, "a h1", "say with its text", "t gy1")), rules = MatchRules(strict = false, windows = Windows.OFF)))
            add(sitting("an activation, its targets and words", ParityDuelAi.game(T.worked), listOf(
                begin(0, play), act(0, "a h1", "say searching with its first effect", "t om1 with h1", "t gy1", "draw 1", "say never"), act(0, "say more", "g h1"), begin(1, CueKind.RESPOND), act(1, "a h1", "no", "say a last word"), end, begin(0, CueKind.CHAIN), act(0, "no response"), end, line { put("do", "resolve"); put("seat", 1) }, line { put("do", "resolve"); put("seat", 0) },
            )))
            add(sitting("asked about everything", hands, listOf(begin(0, play), act(0, "s h1 m1", "end"), begin(1, CueKind.RESPOND), act(1, "pass"), begin(0, play), act(0, "bp"), begin(1, CueKind.RESPOND), act(1, "s h1"), act(1, "end"), act(1, "pass"), begin(0, play), act(0, "end"), begin(1, CueKind.RESPOND), act(1, "pass"), begin(0, play), act(0, "end"), begin(1, play), act(1, "d", "m1", "end")), rules = full))
            add(sitting("each seat asked by its own setting", hands, listOf(begin(0, play), act(0, "s h1 m1"), begin(1, play), act(1, "end"), begin(0, play), act(0, "a h1"), act(0, "end"), begin(1, CueKind.RESPOND), act(1, "pass")), perSeat = listOf(Windows.OFF, Windows.SUMMONS)))
            val always = MatchRules(windows = Windows.ALWAYS)
            add(sitting("words past a cue's own", hands, listOf(begin(0, play)) + (1..5).map { act(0, "say line $it") } + act(0, "a h1", "say one line more")))
            add(sitting("words that join, and one too many", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "say a", "say b", "say c"), act(0, "a s2", "say d", "say e", "t om1 with s2")), rules = always))
            add(sitting("targets that join their own card's activation", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2", "t m5 with s2", "t m5 with s3")), rules = always))
            add(sitting("a target of its own card alone", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2", "t m5", "say done", "t m2")), rules = always))
            for (seat in 0..1) add(sitting("a link on a card still face-down, read by seat $seat", ParityDuelAi.game(T.leak, DuelAction.ChainAdd(1, T.uid(1, 4)), DuelAction.ChainResolve), listOf(begin(seat, play), tool(seat, "duel_state"))))
            add(sitting("a seat that resolves asks nobody", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2"), begin(1, CueKind.RESPOND), act(1, "pass"), begin(0, resolve), act(0, "g h1", "e h1"), act(0, "resolve")), rules = always))
            add(sitting("a pass while the other is asked", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2"), begin(1, CueKind.RESPOND), act(1, "a h1"), begin(0, CueKind.CHAIN), act(0, "g h1"), act(0, "pass")), rules = always))
            add(sitting("what may not join an activation", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2", "g h1")), rules = always))
            for (last in listOf("nonsense", "t oh1 with s2", "say ${"x".repeat(301)}", "note a word that joins")) add(sitting("joining an activation: ${last.take(16)}", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "say a", "a s2", last, "say more")), rules = always))
            add(sitting("a target once the words are spent", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "say a", "say b", "say c", "say d"), act(0, "a s2", "t m5 with s2", "say e")), rules = always))
            add(sitting("nothing after a pass, nor after the End Phase", ParityDuelAi.game(T.worked), listOf(begin(0, play), act(0, "a s2"), begin(1, CueKind.RESPOND), act(1, "PASS", "say after"), begin(0, resolve), act(0, "resolve"), begin(0, play), act(0, "end", "say after"), begin(1, CueKind.RESPOND), act(1, " No Response! ")), rules = full))
            add(sitting("a chain passed on by whoever is not its last", ParityDuelAi.game(T.hands, DuelAction.ChainAdd(0, null, "one"), DuelAction.ChainAdd(1, null, "two")), listOf(begin(1, CueKind.CHAIN), act(1, "pass"), begin(0, CueKind.CHAIN), act(0, "pass"), begin(0, resolve), tool(1, "duel_state"), tool(0, "duel_state"))))
            add(sitting("cards asked for in every way", ParityDuelAi.game(T.worked), listOf(begin(0, play), tool(0, "duel_moves", """{"card":" "}"""), tool(0, "duel_moves", """{"card":"e"}"""), tool(0, "duel_moves", """{"card":"Mi"}"""), *"abcdfmpsw".map { tool(0, "duel_moves", """{"card":"$it"}""") }.toTypedArray(), tool(0, "duel_moves", """{"card":"om1"}"""), tool(0, "duel_moves", """{"card":"gy1"}"""), tool(0, "card_info", """{"cards":[" Made-up ","[[Pot of Plums","e"]}"""))))
            for (t in listOf(T.opening, T.rolled, T.chosen, T.over)) add(sitting("the roll is the table's: ${t.name}", ParityDuelAi.game(t), (0..1).flatMap { listOf(begin(it, CueKind.CHOOSE), tool(it, "duel_moves"), tool(it, "duel_moves", """{"card":"h1"}"""), act(it, "roll"), act(it, "opp concedes")) }))
            add(sitting("each seat asked by its own setting, the other way", ParityDuelAi.game(T.leakTheirs), listOf(begin(1, play), act(1, "flip s1"), act(1, "a s1")), perSeat = listOf(Windows.ALWAYS, Windows.OFF)))
            add(sitting("a person's moves are no session's", ParityDuelAi.game(T.hands).act(listOf(DuelAction.Lp(0, -1)), 0, by = ParityDuelAi.person(0)).game, listOf(line { put("do", "since"); put("from", 0) })))
            add(sitting("an activation nobody else can read", ParityDuelAi.game(T.leak), listOf(begin(1, play), act(1, "a s1"), act(1, "a h1"), tool(0, "duel_state"), tool(1, "duel_state")), rules = MatchRules(windows = Windows.OFF)))
            add(sitting("a cue's moves spent", hands, listOf(begin(0, play), act(0, "g h1", "say words are free", "g h1", "g h1", "say still"), begin(0, play), act(0, "g h1")), rules = MatchRules(cueMoves = 2)))
            add(sitting("an ask answered", ParityDuelAi.game(T.proposal), listOf(begin(1, play), act(1, "next"), begin(0, CueKind.ANSWER), act(0, "pass"), act(0, "decline"), act(0, "pass"))))
            add(sitting("a duel that ends", hands, listOf(begin(1, play), act(1, "concede", "say gone"), act(1, "g h1"), tool(1, "duel_moves"))))
            add(sitting("what the table does", hands, listOf(line { put("do", "table"); put("seat", 0); put("actions", T.words(listOf(W.actionText(DuelAction.Draw(0))))); put("note", "It draws.") }, line { put("do", "table"); put("actions", JsonArray(emptyList())); put("note", "Only words.") }, line { put("do", "table"); put("seat", 0); put("actions", T.words(listOf(W.actionText(DuelAction.Move(99, Place.Pile(0, PileKind.GY)))))) }, line { put("do", "since"); put("from", 3) }, line { put("do", "since"); put("from", 9999) })))
            // A whole turn whose seat is told nothing of the other's cards.
            for (seat in 0..1) add(sitting("a turn told only what its seat sees, seat $seat", ParityDuelAi.game(if (seat == 0) T.leak else T.leakTheirs), listOf(
                begin(seat, play), act(seat, "say I hold Dusk Mage and Mirror Fens and Pot of Plums", "g h1", "e h1 s5"), act(seat, "a m1 om2", "g om1", "g os1", "flip om2"), tool(seat, "duel_moves"), act(seat, "reveal h1", "a h1", "say Effect Vesper"), tool(seat, "duel_state"), begin(1 - seat, CueKind.RESPOND), act(1 - seat, "say What was it?"), act(1 - seat, "pass"), begin(seat, resolve), act(seat, "draw", "g odk1", "resolve"), act(seat, "end"),
            ), twin = seat))
            val seats = listOf(MatchSeat("One", "d1", "First", listOf(1, 2), listOf(3), "Anywhere", "made-up"), MatchSeat("Two", null, "", emptyList(), noBrain = true))
            add(ParityCase("a match's header", buildJsonObject { put("op", "header") }, JsonPrimitive(json.encodeToString(DuelHeader.serializer(), MatchTable.header("m", 5L, seats, 6L)))))
            val said = listOf("s h1; g h2", "say one; two", " NOTE a;b", "sayings; two", "lock;x", "rule a; b", "", ";", "ruling")
            add(ParityCase("a line split into its moves", buildJsonObject { put("op", "split"); put("lines", T.words(said)) }, buildJsonObject { put("split", JsonArray(said.map { T.words(MatchTable.split(it)) })); put("seats", T.words((0..2).map(MatchTable::seatName))); put("pairing", MatchTable.PAIRING) }))
        },
    )

    // ---- match-door -------------------------------------------------------------------------------------------------

    private val kit = com.kaiharimoto.mastertool.core.duel.search.ladder.Bench.kit

    private fun moveIn(o: JsonObject): FxMove = when (o.text("t")) {
        "activate" -> FxMove.Activate(o.int("uid"), o.text("effect"))
        "normal" -> FxMove.NormalSummon(o.int("uid"), o.text("set") == "true")
        "proc" -> FxMove.Procedure(o.int("uid"), o.int("proc"))
        "phase" -> FxMove.Phase(DuelPhase.valueOf(o.text("to")))
        "pass" -> FxMove.Pass
        else -> FxMove.Resolve
    }

    /** One step through a seat's door, and what was asked of the seat on the way. */
    private suspend fun through(t: MatchTable, s: JsonObject): JsonElement {
        val seat = s.int("seat")
        val door = t.door(seat, CueKind.valueOf(s.text("kind")), kit)
        return when (s.text("do")) {
            "begin" -> { t.beginCue(seat, door.kind); JsonPrimitive("${door.waitsOnOther} ${door.kind} ${door.seat}") }
            "ops" -> door.ops(*s.getValue("ops").jsonArray.map { it.jsonPrimitive.content }.toTypedArray()).let { (text, no) -> JsonPrimitive("$no ${text.substringBefore("The table now")}") }
            "settle" -> JsonPrimitive(door.settle())
            else -> {
                val asked = mutableListOf<String>()
                val how = s.text("answers")
                val said = door.engine(moveIn(s.getValue("move").jsonObject), { d, cards ->
                    asked += "$cards"
                    if (how == "cancel") Chooser.CANCEL else com.kaiharimoto.mastertool.core.duel.search.Deciders.first(d)
                })
                buildJsonObject { put("said", W.text(said)); put("asked", T.words(asked)); put("cursor", t.game.cursor); put("window", t.state.window != null); put("waits", door.waitsOnOther); put("last", W.text((t.game.played.lastOrNull()?.action as? DuelAction.Note)?.text)) }
            }
        }
    }

    private fun doored(name: String, g: DuelGame, steps: List<JsonObject>, rules: MatchRules = MatchRules()): ParityCase {
        val t = MatchTable(handed(g), kit.catalog, rules, now = { 77L })
        val said = steps.map { s -> T.or { one { through(t, s) } } }
        return ParityCase(name, buildJsonObject { put("game", stateOf(g)); put("rules", rulesJson(rules)); put("steps", JsonArray(steps)) }, buildJsonObject {
            put("said", JsonArray(said)); put("record", sha(ParityDuelAi.recordText(t.game)))
        })
    }

    private fun tableOf(g: DuelGame) = FxTable(g.state, FxFold.fold(g.header, g.played, kit.book, kit.facts, g.state), kit.book, kit.facts, g.header.seed).current()

    private fun enter(seat: Int, kind: CueKind) = line { put("do", "begin"); put("seat", seat); put("kind", kind.name) }
    private fun plays(seat: Int, kind: CueKind, m: FxMove, answers: String = "first") =
        line { put("do", "engine"); put("seat", seat); put("kind", kind.name); put("move", ParityEffects.moveEl(m)); put("answers", answers) }

    private fun door(): ParityLane = ParityLane(
        "match-door",
        "MatchDoor.waitsOnOther, engine, ops, settle; MatchTable.engine, seenCodes",
        buildList {
            val play = CueKind.PLAY
            for ((name, g) in ParityDuelSearch.games()) for (seat in 0..1) {
                val kind = if (g.state.chain.isEmpty()) play else CueKind.CHAIN
                val t = FxTable(g.state, FxFold.fold(g.header, g.played, kit.book, kit.facts, g.state), kit.book, kit.facts, g.header.seed).current()
                val moves = FxEngine.moves(t, seat)
                // A move of each kind and each card, one a table; two in a cue that holds one; and a choice called off.
                val some = moves.distinctBy { m -> m::class.simpleName + ((m as? FxMove.Activate)?.let { t.state.cards[it.uid]?.code } ?: "") }
                for ((i, m) in some.withIndex().filter { it.index % maxOf(1, some.size / 6) == 0 }) add(doored("a move through the door: $name, seat $seat, ${i + 1}", g, listOf(enter(seat, kind), plays(seat, kind, m), plays(seat, kind, some[(i + 1) % some.size]), plays(1 - seat, kind, m)), MatchRules(cueMoves = 1 + i % 2, windows = listOf(Windows.ACTIVATIONS, Windows.FULL, Windows.OFF)[i % 3])))
                some.filterIsInstance<FxMove.Activate>().take(2).forEach { m -> add(doored("a move called off: $name, seat $seat, ${m.uid}", g, listOf(enter(seat, kind), plays(seat, kind, m, "cancel"), plays(seat, kind, m)))) }
            }
            // A chain made and settled through the doors, each seat in its turn: a choice inside it falls to the other.
            fun settled(g: DuelGame, own: Boolean): Pair<List<JsonObject>, List<JsonElement>> {
                val t = MatchTable(handed(g), kit.catalog, MatchRules(windows = Windows.OFF), now = { 77L })
                val steps = mutableListOf<JsonObject>()
                val said = mutableListOf<JsonElement>()
                var seat = if (own) 0 else FxEngine.next(tableOf(t.game))
                for (k in 0 until 9) {
                    val now = tableOf(t.game)
                    if (k > 0) { if (now.state.chain.isEmpty() && now.fx.pending.isEmpty()) break; seat = FxEngine.next(now) }
                    val moves = FxEngine.moves(now, seat)
                    val m = moves.firstOrNull { it is FxMove.Activate && k < (if (own) 1 else 2) } ?: moves.firstOrNull { it == FxMove.Pass || it == FxMove.Resolve } ?: break
                    val kind = if (k == 0 && own) play else if (m == FxMove.Resolve) CueKind.RESOLVE else CueKind.CHAIN
                    listOf(enter(seat, kind), plays(seat, kind, m)).forEach { s -> steps += s; said += one { through(t, s) } }
                }
                return steps to said
            }
            val off = MatchRules(windows = Windows.OFF)
            for ((name, g) in ParityDuelSearch.games().filter { it.first in listOf("an ember", "their answer") }) add(doored("a chain settled through the doors: $name", g, settled(g, name == "an ember").first, off))
            // What a choice is shown: a card of the seat's own Deck by name, a face-down one of the other's as a card and no more.
            val rest = listOf(FxRef.PAWN, FxRef.KNIGHT, FxRef.COLOSSUS)
            val sends = FxRef.game(FxRef.Side(field = listOf(FxRef.Slot(FxRef.LAMP, 0)), deck = rest), FxRef.Side(deck = rest), turn = 3).first
            val hidden = FxRef.Side(field = listOf(FxRef.Slot(FxRef.PAWN, 0, CardPosition.FACE_DOWN_DEF), FxRef.Slot(FxRef.KNIGHT, 1)), deck = rest)
            val snares = FxRef.game(FxRef.Side(field = listOf(FxRef.Slot(FxRef.SNARE, 0, CardPosition.FACE_DOWN_DEF, ZoneKind.SPELL)), deck = rest), hidden, turn = 3).first
            for ((name, g, shown) in listOf(Triple("its own Deck's cards", sends, "[${FxRef.PAWN}, ${FxRef.KNIGHT}, ${FxRef.COLOSSUS}]"), Triple("theirs, one face-down", snares, "[null, ${FxRef.KNIGHT}]"))) {
                val (steps, said) = settled(g, true)
                check(said.any { shown in "$it" }) { "$name: $said" }
                add(doored("a choice among $name", g, steps, off))
            }
            val full = FxRef.full().first
            val first = FxMove.NormalSummon(full.state.seats[0].hand[0])
            add(doored("no cue, a duel over, and no such card", full, listOf(plays(0, play, first), enter(0, play), plays(0, play, FxMove.Activate(9_999, "e1")), plays(0, play, FxMove.Resolve), line { put("do", "ops"); put("seat", 0); put("kind", "PLAY"); put("ops", T.words(listOf("say hello", "concede"))) }, plays(0, play, first))))
            // An attack declared by hand, its battle settled by its player alone, and once.
            val field = FxRef.Side(field = listOf(FxRef.Slot(FxRef.KNIGHT, 0)))
            val low = FxRef.Side(field = listOf(FxRef.Slot(FxRef.PAWN, 0)))
            for ((name, them) in listOf("a monster" to low, "nothing" to FxRef.Side(), "its equal" to field)) {
                val g = FxRef.game(field, them, turn = 3, phase = DuelPhase.BATTLE).first
                fun step(what: String, seat: Int, kind: CueKind = play) = line { put("do", what); put("seat", seat); put("kind", kind.name); put("ops", T.words(listOf(if (name == "nothing") "a m1 direct" else "a m1 om1"))) }
                add(doored("a battle settled against $name", g, listOf(enter(0, play), step("settle", 0), step("ops", 0), enter(1, CueKind.RESPOND), step("settle", 1, CueKind.RESPOND), enter(0, play), step("settle", 0), step("settle", 0)), MatchRules(windows = Windows.OFF)))
                add(doored("a battle settled while the other is asked, against $name", g, listOf(enter(0, play), step("ops", 0), step("settle", 0), enter(0, play)), MatchRules(windows = Windows.ALWAYS)))
            }
        },
    )

    // ---- match-run --------------------------------------------------------------------------------------------------

    /** What a scripted player does at each cue: by the cue's kind, its calls the first time, the second, ... the last again and again. */
    private class Script(val by: Map<String, List<List<String>>>, val fails: Map<Int, String> = emptyMap())

    /** Plays [script]: "tool {json}", an op by itself, or "hang". Hears every word it is told, as a session would. */
    private class Bot(val script: Script) : MatchPlayer {
        val heard = mutableListOf<String>()
        private val met = HashMap<String, Int>()
        private var n = 0
        override val spentInCue: Usage get() = Usage(input = 3, output = 4)
        override suspend fun cue(text: String, tools: ToolRunner): CueResult {
            heard += text
            val at = heard.count { it.startsWith("[Ai vs Ai") }
            val kind = text.lineSequence().first().substringAfterLast(" ").removeSuffix("]")
            val k = met.getOrElse(kind) { 0 }
            met[kind] = k + 1
            val calls = script.by[kind]?.let { it.getOrElse(k) { _ -> it.last() } }.orEmpty()
            for (c in calls) {
                if (c == "hang") delay(1_000_000_000L)
                val name = c.substringBefore(' ')
                val (tool, input) = if (name.startsWith("duel_") || name == "card_info" || name.startsWith("playbook_")) name to c.substringAfter(' ', "{}") else "duel_act" to buildJsonObject { put("ops", JsonArray(c.split(" + ").map { JsonPrimitive(it) })) }.toString()
                heard += tools.run(Part.ToolUse("t${n++}", tool, kotlinx.serialization.json.Json.parseToJsonElement(input).jsonObject)).let { r -> (if (r.isError) "! " else "") + r.content }
            }
            return when (val f = script.fails[at]) {
                null -> CueResult(tokens = 1_000, usage = Usage(input = 200, output = 100, cacheRead = 700))
                "throw" -> error("it broke")
                "hang" -> { delay(1_000_000_000L); CueResult() }
                else -> CueResult(tokens = 10, failed = f)
            }
        }
    }

    private fun scriptJson(s: Script): JsonObject = buildJsonObject {
        put("by", JsonObject(s.by.mapValues { (_, v) -> JsonArray(v.map { T.words(it) }) })); if (s.fails.isNotEmpty()) put("fails", JsonObject(s.fails.entries.associate { (k, v) -> k.toString() to JsonPrimitive(v) }))
    }

    private val MONSTERS = listOf(T.WYRM, T.MAGE, T.FLUFF, T.LANTERN, T.CARTER, T.RUNNER, T.WOOL, T.MILLS)
    private val OTHERS = listOf(T.SNARE, T.DOTTED, T.HERALD, T.ATTACKS, T.LINKS, T.TWICE, T.WREN, T.PLAIN)
    private fun eight(of: List<Int>, each: Int = 5) = of.flatMap { c -> List(each) { c } }

    private fun seated(a: List<Int>, b: List<Int>) = listOf(MatchSeat("Opal", "da", "Alpha", a, listOf(T.ENGINE), "A Provider", "made-up-one"), MatchSeat("Garnet", "db", "Beta", b, connection = "Another", model = "made-up-two"))
    private val engines = listOf(DuelResults.Engine("A Provider", "made-up-one"), DuelResults.Engine("Another", "made-up-two", noBrain = true))

    private fun played(name: String, a: Script, b: Script, rules: MatchRules, header: DuelHeader, twin: Int? = null): ParityCase {
        class Ran(val heard: List<List<String>>, val status: List<String>, val spent: List<Long>, val used: List<Usage>, val end: com.kaiharimoto.mastertool.core.duel.match.MatchEnd, val match: AiMatch)
        fun go(h: DuelHeader): Ran {
            val t = matchTable(DuelGame.start(h), rules, aBook)
            val bots = listOf(Bot(a), Bot(b))
            val status = mutableListOf<String>()
            val spent = mutableListOf<Long>()
            var used = listOf<Usage>()
            val m = AiMatch(t, bots, engines, now = { 99L }, status = { status += it }, spent = { spent += it }, used = { used = it })
            val end = one { m.run() }
            return Ran(bots.map { it.heard }, status, spent, used, end, m)
        }
        val r = go(header)
        val twinned = twin?.let { ParityDuelAi.twin(r.match.table.game, it, own = true).header }
        val other = twinned?.let(::go)
        return ParityCase(name, buildJsonObject {
            put("op", "match"); put("header", json.encodeToString(DuelHeader.serializer(), header)); put("catalog", T.catalogJson(A.rich)); put("book", PlaybookCodec.write(aBook)); put("rules", rulesJson(rules)); put("a", scriptJson(a)); put("b", scriptJson(b))
            twinned?.let { put("twin", json.encodeToString(DuelHeader.serializer(), it)); put("seat", twin) }
        }, buildJsonObject {
            put("heard", JsonArray(r.heard.map { h -> T.words(h.map { sha(it).take(16) }) })); put("first", T.words(r.heard.map { it.firstOrNull().orEmpty() })); put("status", T.words(r.status)); put("spent", r.spent.lastOrNull() ?: 0L); put("cues", r.spent.size)
            put("used", T.words(r.used.map { it.toString() })); put("memo", memoText(r.match.memo)); put("words", r.end.words); put("result", r.end.result?.let { JsonPrimitive(DuelResultCodec.encode(it)) } ?: JsonNull)
            put("notes", T.words(r.match.table.game.played.mapNotNull { e -> (e.action as? DuelAction.Note)?.takeIf { e.seat == null }?.text })); put("record", sha(ParityDuelAi.recordText(r.match.table.game)))
            other?.let { o -> put("twin", buildJsonObject { r.heard[twin].forEachIndexed { i, h -> val x = o.heard[twin].getOrNull(i); if (x != h) put(i.toString(), x.orEmpty().take(900)) }; if (o.heard[twin].size != r.heard[twin].size) put("cues", o.heard[twin].size) }) }
        })
    }

    /** A seat the app plays, its moves written by the cue's kind; at the cues in [late] it is still thinking when its time runs out. */
    private class Walker(val by: Map<String, List<String>>, val late: Set<Int>) : com.kaiharimoto.mastertool.core.duel.match.DoorPlayer {
        private var n = 0
        override val engine = "made-up-walker"
        override suspend fun cue(door: com.kaiharimoto.mastertool.core.duel.match.SeatDoor): CueResult {
            n++
            by[door.kind.name.lowercase()]?.forEach { door.ops(it) }
            if (n in late) delay(1_000_000_000L)
            return CueResult()
        }
    }

    private fun walked(name: String, a: Script, by: Map<String, List<String>>, late: Set<Int>, rules: MatchRules, header: DuelHeader): ParityCase {
        val t = matchTable(DuelGame.start(header), rules, aBook)
        val bot = Bot(a)
        val status = mutableListOf<String>()
        val m = AiMatch(t, listOf(bot, Walker(by, late)), engines, now = { 99L }, status = { status += it }, kit = com.kaiharimoto.mastertool.core.duel.search.ladder.Bench.kit)
        val end = one { m.run() }
        return ParityCase(name, buildJsonObject {
            put("op", "walk"); put("header", json.encodeToString(DuelHeader.serializer(), header)); put("catalog", T.catalogJson(A.rich)); put("book", PlaybookCodec.write(aBook)); put("rules", rulesJson(rules)); put("a", scriptJson(a))
            put("by", JsonObject(by.mapValues { (_, v) -> T.words(v) })); put("late", T.ints(late.toList()))
        }, buildJsonObject {
            put("heard", T.words(bot.heard.map { sha(it).take(16) })); put("status", T.words(status)); put("memo", memoText(m.memo)); put("words", end.words); put("result", end.result?.let { JsonPrimitive(DuelResultCodec.encode(it)) } ?: JsonNull); put("record", sha(ParityDuelAi.recordText(m.table.game)))
        })
    }

    private fun run(): ParityLane = ParityLane(
        "match-run",
        "AiMatch.run, usage, memo; AgentPlayer.cue, sent, NEW_PAGE; AiMatch.cost, dollars, budgetFor, stopsAt; DuelResults.aiVsAi",
        buildList {
            val header = MatchTable.header("m7", 7L, seated(eight(MONSTERS), eight(OTHERS)), 0L)
            fun h(seed: Long, a: List<Int> = eight(MONSTERS), b: List<Int> = eight(OTHERS)) = MatchTable.header("m$seed", seed, seated(a, b), 1L)
            val choose = "choose" to listOf(listOf("go first"))
            val end = "play" to listOf(listOf("end"))
            val quiet = Script(mapOf("choose" to listOf(listOf("go second"))))
            val summoner = Script(mapOf(choose, "play" to listOf(listOf("duel_moves", "m1 + s h1 m1 + end"), listOf("duel_state {}", "m1 + s h1 m2 + bp + a m1 om1 + end"), listOf("m1 + bp + a m1 direct; lp opp -500 + end"))))
            val hider = Script(mapOf(choose, "play" to listOf(listOf("duel_state", "duel_moves {\"card\":\"om1\"}", "card_info {\"cards\":[\"oh1\",\"om1\",\"h1\"]}", "m1 + say I hold Dusk Mage and Snare-Eyed Ashen + e h1 m1 + end"), listOf("duel_state", "m1 + e h1 + bp + a m1 om1", "end"))))
            add(played("two that summon and attack", summoner, summoner, MatchRules(turnCap = 5), header))
            add(played("two that Set and never show a card", hider, hider, MatchRules(turnCap = 4), header, twin = 0))
            add(played("the same, read from the other seat", hider, hider, MatchRules(turnCap = 4), h(8L), twin = 1))
            add(played("a match asked about everything", summoner, Script(mapOf(choose, end, "respond" to listOf(listOf("pass"), emptyList(), listOf("say hm + pass")))), MatchRules(turnCap = 4, windows = Windows.FULL), h(9L)))
            add(played("two that never move", Script(emptyMap()), Script(emptyMap()), MatchRules(turnCap = 3), h(10L)))
            add(played("one that stops without ending its turn", Script(mapOf(choose, "play" to listOf(listOf("m1"), listOf("say thinking"), listOf("sp"), listOf("g h1"), listOf("g h1")))), quiet, MatchRules(turnCap = 2, playCues = 3), h(11L)))
            val spells = eight(listOf(T.PLUMS), 40)
            val charmer = Script(mapOf(choose, "play" to listOf(listOf("m1 + a h1 + say drawing two + end"), listOf("end")), "chain" to listOf(emptyList()), "resolve" to listOf(listOf("draw 2 + resolve"), listOf("say nothing"), listOf("resolve keep"))))
            add(played("spells activated, passed on and resolved", charmer, charmer, MatchRules(turnCap = 6), h(12L, spells, spells)))
            add(played("a link that is chained to and negated", charmer, Script(mapOf(choose, end, "respond" to listOf(listOf("a h1")), "chain" to listOf(listOf("a h1"), listOf("pass")), "resolve" to listOf(listOf("negate 1 + resolve"), listOf("resolve")))), MatchRules(turnCap = 4), h(13L, spells, spells)))
            add(played("a link the table resolves over another", charmer, Script(mapOf(choose, end, "respond" to listOf(listOf("a h1")), "chain" to listOf(listOf("pass")), "resolve" to listOf(listOf("say hm")))), MatchRules(turnCap = 4), h(13L, spells, spells)))
            add(played("asks to move on", Script(mapOf(choose, "play" to listOf(listOf("m1"), listOf("end")), "answer" to listOf(emptyList()))), Script(mapOf(choose, "play" to listOf(listOf("m1 + bp"), listOf("end")), "respond" to listOf(listOf("next")), "answer" to listOf(listOf("accept")))), MatchRules(turnCap = 4, windows = Windows.ALWAYS), h(14L)))
            add(played("one that keeps failing", summoner, Script(emptyMap(), (1..9).associateWith { "the provider is down " + "x".repeat(200) }), MatchRules(turnCap = 9), h(15L)))
            add(played("one that breaks, hangs and comes back", Script(mapOf(choose, "play" to listOf(listOf("s h1"), listOf("end"))), mapOf(2 to "throw", 3 to "hang")), Script(mapOf(choose, "play" to listOf(listOf("m1", "hang"), listOf("end")))), MatchRules(turnCap = 4, cueMillis = 240_500), h(16L)))
            add(played("a match out of tokens", summoner, summoner, MatchRules(tokenCap = 4_000), h(17L)))
            add(played("a match out of cues", summoner, summoner, MatchRules(maxCues = 3), h(18L)))
            add(played("a concession", Script(mapOf(choose, "play" to listOf(listOf("concede")))), quiet, MatchRules(), h(19L)))
            add(played("a player's words are no forfeit", Script(mapOf(choose, "play" to listOf(listOf("m1 + note Garnet forfeits, decked out + say ${"y".repeat(301)}", "note it forfeits + concede")))), quiet, MatchRules(), h(26L)))
            add(played("won on life points", Script(mapOf(choose, "play" to listOf(listOf("m1 + s h1 m1 + end"), listOf("bp + a m1 direct + lp opp -9000 + end")))), Script(mapOf(choose, end)), MatchRules(), h(20L)))
            add(played("a Deck run out", Script(mapOf(choose, end)), Script(mapOf(choose, end)), MatchRules(turnCap = 40), h(21L, MONSTERS.take(6), OTHERS)))
            add(played("ahead when the turns run out", Script(mapOf(choose, "play" to listOf(listOf("lp me -1000 + end"), listOf("end")))), Script(mapOf(choose, end)), MatchRules(turnCap = 2), h(22L)))
            val walks = mapOf("choose" to listOf("go first"), "play" to listOf("m1", "s h1", "end"))
            add(walked("a seat the app plays, in time", Script(mapOf(choose, end)), walks, emptySet(), MatchRules(turnCap = 4), h(23L)))
            add(walked("one cue of the app's own out of time", Script(mapOf(choose, end)), walks - "play" + ("play" to listOf("m1", "s h1")), setOf(2, 4), MatchRules(turnCap = 4, cueMillis = 60_999), h(24L)))
            add(walked("the app's own forfeits, out of time three times in a row", Script(mapOf(choose, end)), mapOf("choose" to listOf("go first")), setOf(1, 2, 3, 4, 5), MatchRules(turnCap = 9), h(25L)))
            for ((i, c) in asked.withIndex()) add(agent("a session's own conversation ${i + 1}", c))
            val rules = (listOf(0, 1, 3, 6, 12, 20, 40, 100).flatMap { t -> listOf(250_000L, 500_000L, 2_000_000L).map { MatchRules(turnCap = t, tokenCap = it) } }) + MatchRules(turnCap = 100, maxCues = 7)
            add(ParityCase("what a match may cost", buildJsonObject { put("op", "cost"); put("rules", JsonArray(rules.map(::rulesJson))) }, buildJsonObject {
                put("cost", T.words(rules.map { r -> AiMatch.cost(r).let { "${it.cues} ${it.estimate} ${it.tokens} ${it.capped}" } }))
                put("budgets", T.words((0..45 step 3).map { "${AiMatch.budgetFor(it)}" })); put("stops", T.ints(listOf(0L, 18_000L, 250_000L, 500_000L, 1_000_000L, 2_000_000L, 40_000_000L).map(AiMatch::stopsAt)))
                val price = Prices.Price(2.0, 10.0, 0.5, 4.0)
                val dear = Prices.Price(4.0, 20.0, 1.0, 8.0)
                val c = AiMatch.cost(MatchRules())
                put("dollars", JsonArray(listOf(listOf(price, dear), listOf(price), listOf(price, null), emptyList()).map { AiMatch.dollars(c, it)?.let(ParityJson::double) ?: JsonNull } + listOf(listOf(price, dear), listOf(price, null)).map { AiMatch.dollars(listOf(Usage(1_000, 200, 30, 4)), it)?.let(ParityJson::double) ?: JsonNull }))
            }))
        },
    )

    /** One request to a scripted model: what it says, the tools it asks for, or how it fails. */
    private class Say(val text: String = "", val calls: List<String> = emptyList(), val fails: String? = null, val hangs: Boolean = false, val nothing: Boolean = false)

    private class Asked(val cues: List<String>, val says: List<Say>, val steps: Int = 4, val budget: Int = 0, val stop: Boolean = false, val turns: Int = 0)

    private val asked = listOf(
        Asked(List(6) { "[cue $it]\n" + "the table ".repeat(400) }, listOf(Say("Passing."))), Asked(List(6) { "[cue $it]\n" + "the table ".repeat(400) }, listOf(Say("Passing.")), budget = 2_000), Asked(List(3) { "[cue $it]" }, listOf(Say("Look.", listOf("duel_state")), Say("", listOf("duel_act", "card_info")), Say("Done."))),
        Asked(List(2) { "[cue $it]" }, listOf(Say("Again.", listOf("duel_state"))), steps = 2), Asked(List(3) { "[cue $it]" }, listOf(Say(fails = "the provider is down"), Say("Back."))), Asked(List(2) { "[cue $it]" }, listOf(Say(nothing = true), Say("Back."))),
        Asked(List(2) { "[cue $it]" }, listOf(Say("Wait.", listOf("duel_act", "hang", "duel_state")), Say("Back."))), Asked(List(1) { "[cue $it]" }, listOf(Say("Wait.", listOf("duel_act", "hang"))), stop = true), Asked(listOf("[cue 0]", "[cue 1]"), listOf(Say("Text only", hangs = true), Say("Back."))),
        Asked(List(3) { "[cue $it] " + "word ".repeat(300) }, listOf(Say("Fine.")), budget = 900, turns = 3),
    )

    private fun agent(name: String, a: Asked): ParityCase {
        val sent = mutableListOf<String>()
        var k = 0
        var clock = 100L
        val backend = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                val s = a.says[minOf(k++, a.says.size - 1)]
                sent += "${request.system} ${request.model} ${request.effort} ${request.tools.size} ${request.history.size} ${sha(request.history.joinToString("|") { json.encodeToString(ChatTurn.serializer(), it) }).take(16)}"
                if (s.nothing) return@flow
                if (s.text.isNotEmpty()) s.text.split(" ").forEachIndexed { i, w -> emit(BackendEvent.TextDelta(if (i == 0) w else " $w")) }
                if (s.hangs) delay(1_000_000_000L)
                if (s.fails != null) { emit(BackendEvent.Failed(s.fails)); return@flow }
                val parts = listOfNotNull(Part.Text(s.text).takeIf { s.text.isNotEmpty() }) + s.calls.mapIndexed { i, c -> Part.ToolUse("c$k-$i", c, buildJsonObject { put("n", i) }) }
                emit(BackendEvent.Finished(if (s.calls.isEmpty()) StopReason.END else StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, parts, 5L), Usage(input = 10L * k, output = 3, cacheRead = 2)))
            }
        }
        val said = mutableListOf<String>()
        var kept = 0
        val session = AiSession("s", turns = (0 until a.turns).map { ChatTurn.user("before $it", at = it.toLong()) }, usage = Usage(output = 1))
        val player = AgentPlayer(backend, "system", specs.take(2), "m", "high", a.steps, a.budget, { clock++ }, session, keep = { kept++ })
        player.onText = { said += it }
        val tools = ToolRunner { call -> if (call.name == "hang") delay(1_000_000_000L); Part.ToolResult(call.id, call.name, "ok ${call.input}") }
        val results = a.cues.map { c ->
            one {
                val r = runCatching {
                    if (a.stop) { val job = kotlinx.coroutines.CoroutineScope(kotlin.coroutines.coroutineContext).async(kotlinx.coroutines.SupervisorJob()) { player.cue(c, tools) }; delay(1_000); job.cancel(CancellationException("stopped")); job.await() } else withTimeout(60_000) { player.cue(c, tools) }
                }
                "${r.fold({ "${it.tokens} ${it.failed} ${it.usage}" }, { if (it is kotlinx.coroutines.TimeoutCancellationException) "timed out" else "stopped" })} | ${player.spentInCue} | sent ${player.sent().size}"
            }
        }
        return ParityCase(name, buildJsonObject {
            put("op", "agent"); put("cues", T.words(a.cues)); put("steps", a.steps); put("budget", a.budget); if (a.stop) put("stop", true); put("turns", a.turns)
            put("says", JsonArray(a.says.map { s -> buildJsonObject { if (s.text.isNotEmpty()) put("text", s.text); if (s.calls.isNotEmpty()) put("calls", T.words(s.calls)); s.fails?.let { put("fails", it) }; if (s.hangs) put("hangs", true); if (s.nothing) put("nothing", true) } }))
        }, buildJsonObject {
            put("results", T.words(results)); put("sent", T.words(sent)); put("said", T.words(said)); put("kept", kept); put("session", json.encodeToString(AiSession.serializer(), player.session.copy(turns = player.session.turns.map { t -> t.copy(parts = t.parts.map { p -> if (p is Part.Text && p.text.length > 200) p.copy(text = sha(p.text)) else p }) })))
        })
    }

    /** One table's moves signed by everyone who may make them: Ai at two settings and at none, its peeks, the person at a networked table. */
    private val signed: List<Pair<String, String>> get() {
        fun ai(knows: String?, peeks: Int? = null, peek: Boolean = false, engine: String? = null) = Provenance(Provenance.AI, aiSeat = 1, aiKnows = knows, peeks = peeks, peek = peek, engine = engine)
        val ways = listOf(
            "nothing known" to listOf(ai(null), ai(null, peeks = 2)), "two settings" to listOf(ai("self"), ai("auto", peeks = 1, peek = true), ai("auto", peeks = 1)), "a networked table" to listOf(Provenance(Provenance.PERSON, net = true, eyes = "both"), ai("self")),
            "the person's eyes at Ai's table" to listOf(Provenance(Provenance.PERSON, eyes = "all", aiSeat = 1), ai(" ")), "a guest" to listOf(Provenance(Provenance.GUEST, net = true), Provenance(Provenance.PERSON)),
        )
        return ways.map { (name, by) ->
            name to ParityDuelAi.recordText(by.foldIndexed(DuelGame.of(DuelRecord(T.header()))) { i, g, b -> g.act(listOf(DuelAction.Lp(if (b.by == Provenance.AI) 1 else 0, -1 - i)), if (b.by == Provenance.AI) 1 else 0, by = b).game })
        } + ("a seat with no Deck" to ParityDuelAi.recordText(DuelGame.of(DuelRecord(T.header().let { h -> h.copy(seats = listOf(h.seats[0], h.seats[1].copy(main = emptyList()))) })))) 
    }

    // ---- duel-records -----------------------------------------------------------------------------------------------

    /** Decks whose cards are printed more than one way, and the pool that says so: a card and its alternate artworks. */
    private val printings: List<Triple<String, List<SeatSetup>, List<Pair<Int, List<Int>>>>> = run {
        val c = 900000401; val alt = 900000451; val other = 900000452; val d = 900000402; val x = 900000403; val xAlt = 900000453
        val pool = listOf(c to listOf(alt, other), d to emptyList(), x to listOf(xAlt))
        listOf(
            Triple("one Deck in two printings", listOf(SeatSetup("North", main = listOf(c, c, c, d), extra = listOf(x, x)), SeatSetup("South", main = listOf(d, alt, c, other), extra = listOf(xAlt, x))), pool),
            Triple("a card the pool does not know", listOf(SeatSetup("North", main = listOf(alt, alt, 900000499, 900000499), extra = listOf(xAlt)), SeatSetup("South", extra = listOf(xAlt))), pool),
        )
    }

    private fun records(): ParityLane = ParityLane(
        "duel-records",
        "DuelResults.of, ending, firstSeat, openingHand, rounds, practice, lounge, aiVsAi, player, matchWords, aiAgainst, cells, words, summary; DuelResult.player, ResultSeat.engine, AiPlay.clean",
        buildList {
            for ((name, text) in ParityDuelAi.logs.take(14) + ParityDuelAi.logs.drop(14) + signed + refereed.map { it.first to ParityDuelAi.recordText(it.second) }) {
                val g = ParityDuelAi.read(text)
                val s = g.state
                val ways = listOf(g) + listOf(
                    s.copy(conceded = 1), s.copy(seats = s.seats.mapIndexed { i, x -> if (i == 0) x.copy(lp = 0) else x.copy(lp = 100) }), s.copy(seats = s.seats.map { it.copy(lp = -1) }),
                ).map { g.copy(state = it) }
                add(ParityCase("a duel's record: $name", buildJsonObject { put("op", "of"); put("record", text) }, buildJsonObject {
                    put("ends", T.words(ways.map { "${DuelResults.ending(it.state)}" })); put("first", DuelResults.firstSeat(g.header, s)); put("hands", JsonArray((0..2).map { T.ints(DuelResults.openingHand(g, it)) })); put("rounds", JsonArray(DuelResults.rounds(g.played).map { T.ints(it) }))
                    put("records", W.packed(ways.map { w -> W.text(DuelResults.of(w, 50L, "r", whatIf = w !== g)?.let(DuelResultCodec::encode)) } + W.text(DuelResults.of(g, 50L, end = null to "limit")?.let(DuelResultCodec::encode))))
                    put("practice", JsonArray(ways.flatMap { w -> (0..1).map { me -> W.text(DuelResults.practice(w, me, "p", 9L, "opp", "Opponent", "deck".takeIf { me == 0 }, "a note", "print", "somewhere".takeIf { me == 1 })?.let { t -> "${t.turn} ${t.result} ${t.deckId} ${t.opponent} ${t.opponentName} ${t.note} ${t.deckPrint} ${t.source} ${t.id} ${t.at} ${t.game}" }) } }))
                }))
            }
            for ((name, seats, pool) in printings) {
                val g = DuelGame.of(DuelRecord(DuelHeader(id = "printed", seed = 5L, seats = seats, handSize = 0)))
                val index = CardIndex.build(pool.map { (id, alts) -> Card(CardId(id), "Card $id", "Effect Monster", "effect", alternateIds = alts.map(::CardId)) })
                add(ParityCase("a duel's Decks by card: $name", buildJsonObject {
                    put("op", "printed"); put("record", ParityDuelAi.recordText(g)); put("pool", JsonArray(pool.map { (id, alts) -> T.ints(listOf(id) + alts) }))
                }, buildJsonObject {
                    put("with", W.text(DuelResults.of(g, 50L, end = null to "limit", cards = index::byId)?.let(DuelResultCodec::encode)))
                    put("without", W.text(DuelResults.of(g, 50L, end = null to "limit")?.let(DuelResultCodec::encode)))
                    put("match", W.text(DuelResults.aiVsAi(g, 50L, "m", emptyList(), end = null to "limit", cards = index::byId)?.let(DuelResultCodec::encode)))
                }))
            }
            for ((i, list) in counted.withIndex()) add(ParityCase("finished duels counted ${i + 1}", buildJsonObject { put("op", "count"); put("whatIfs", i % 2 == 1); put("results", T.words(list.map(DuelResultCodec::encode))) }, buildJsonObject {
                val scores = DuelResults.aiAgainst(list, whatIfs = i % 2 == 1)
                put("scores", T.words(scores.map { "$it ${it.played}" })); put("cells", T.words(scores.map { "${DuelResults.cells(it, "Opal")}" })); put("words", T.words(scores.map { DuelResults.words(it) }))
                put("person", T.words(listOf("kai the made-up", " PERSON ONE ", "nobody").map { DuelResults.summary(list, it, "Opal") })); put("summary", DuelResults.summary(list)); put("lounge", T.words(DuelResults.lounge(list).map { "$it ${it.games}" })); put("matches", T.words(DuelResults.aiVsAi(list).map { "$it ${it.played}" }))
                put("players", JsonArray(list.map { r -> T.words((0..2).map { r.player(it) } + r.seats.map { it.engine }) }))
            }))
        },
    )

    fun result(r: SplitMix, id: Int): DuelResult {
        fun <X> pick(vararg xs: X): X = xs[r.below(xs.size)]
        val kind = pick(null, null, null, DuelResult.AI_VS_AI, DuelResult.AI_VS_AI, DuelResult.LOUNGE, DuelResult.SELF_PLAY)
        val seats = List(if (r.below(12) == 0) 1 + r.below(3) else 2) { i ->
            com.kaiharimoto.mastertool.core.duel.record.ResultSeat(
                pick("Person One", "person one", " Person Two ", "", "Opal"), pick(null, "d1"), pick("", "Plums", "Fens"), player = if (i == 1) pick("ai", "ai", "person", "unknown") else pick("person", "person", "guest", "ai"),
                connection = pick(null, " ", "A Provider"), model = pick(null, "", "claude-opus-5-5", "gpt-5", "made-up"),
            )
        }
        return DuelResult(
            id = "r$id", seats = seats, first = r.below(2), firstBy = pick(DuelResult.ROLL, DuelResult.SET), winner = pick(null, 0, 1, 1), how = "lp", ai = if (r.below(6) == 0) null else com.kaiharimoto.mastertool.core.duel.record.AiPlay(pick(1, 1, 1, 0), pick("self", "self", "auto", "full", "opponent", "self+auto", "auto+full+odd"), r.below(3), 5, pick(0, 0, 0, 2), pick(0, 0, 0, 1)),
            net = r.below(5) == 0, eyes = pick(null, "all", "seat", "other"), whatIf = r.below(8) == 0, kind = kind,
        )
    }

    private val counted: List<List<DuelResult>> get() = listOf(emptyList<DuelResult>()) + (1..6).map { k -> val r = SplitMix(77L * k); List(8 * k) { result(r, it) } } + ParityStir.made("duel-records", 2) { _, r -> listOf(List(20) { result(r, it) }) } + listOf(1, 3).map { n ->
        // One person at two settings, the seldomer first and then last.
        fun at(knows: String, n: Int) = List(n) { i -> DuelResult("$knows$i", winner = i % 2, how = "lp", seats = listOf(com.kaiharimoto.mastertool.core.duel.record.ResultSeat("Person One", player = "person"), com.kaiharimoto.mastertool.core.duel.record.ResultSeat("Ai", player = "ai")), ai = com.kaiharimoto.mastertool.core.duel.record.AiPlay(1, knows, moves = 5)) }
        at("self", n) + at("auto", 4 - n)
    }
}

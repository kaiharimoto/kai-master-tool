package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckChange
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.match.SeatDoor
import com.kaiharimoto.mastertool.core.duel.match.series.MatchSeries
import com.kaiharimoto.mastertool.core.duel.match.series.OpponentRun
import com.kaiharimoto.mastertool.core.duel.match.series.PlaybookSeriesRecord
import com.kaiharimoto.mastertool.core.duel.match.series.PlayerSeries
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCodec
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCoverage
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesDeck
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesExpect
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesGame
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesMatch
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesOpponent
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesReading
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRun
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRunner
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesWords
import com.kaiharimoto.mastertool.core.duel.search.LineHint
import com.kaiharimoto.mastertool.core.duel.search.PlaybookOrder
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.Seen
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.GreedyPlayer
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.SidePlan
import kotlinx.coroutines.test.runTest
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
 * R6.6b, versions measured in matches the app plays by itself (docs/rust/REMAINING.md): one best of three, two versions
 * over a field, two players on one deck, and the lines a search is handed of its own playbook. The decks are the
 * ladder's bench, every card of it made up; a match is played whole by Kotlin's own players and by the port's.
 */
internal object ParityDuelSeries {
    fun lanes(): List<ParityLane> = listOf(series(), lines())

    private val T = ParityTables
    private val W = ParityDuelText
    private val json = Json { encodeDefaults = true }

    private fun <X> one(block: suspend () -> X): X {
        var out: Result<X>? = null
        runTest(timeout = kotlin.time.Duration.INFINITE) { out = runCatching { block() } }
        return out!!.getOrThrow()
    }

    private val isExtra: (CardId) -> Boolean = { FxRef.facts[it.value]?.extraDeck == true }
    private fun ids(vararg xs: Int) = xs.map(::CardId)
    private fun codes(xs: List<CardId>) = T.ints(xs.map { it.value })
    private fun deckJson(d: Deck): JsonObject = buildJsonObject { put("main", codes(d.main)); put("extra", codes(d.extra)); put("side", codes(d.side)) }
    private fun planJson(p: SidePlan): JsonObject = buildJsonObject { put("out", codes(p.out)); put("in", codes(p.into)) }
    private fun seriesDeck(d: SeriesDeck): JsonObject = buildJsonObject { put("id", d.id); put("name", d.name); put("deck", deckJson(d.deck)); put("first", planJson(d.first)); put("second", planJson(d.second)) }
    private fun hintJson(h: LineHint): JsonObject = buildJsonObject { put("needs", T.ints(h.needs)); put("cards", T.ints(h.cards)); put("sure", h.sure) }
    private fun bits(x: Double): JsonElement = ParityJson.double(x)

    private fun bench(i: Int, first: SidePlan = SidePlan(), second: SidePlan = SidePlan(), side: List<CardId> = emptyList()): SeriesDeck {
        val b = Bench.decks[i]
        return SeriesDeck(b.id, b.name, Deck(b.main.map(::CardId), b.extra.map(::CardId), side), first, second)
    }

    private val sided = bench(0, SidePlan(ids(Bench.decks[0].main[0]), ids(FxRef.WARD)), SidePlan(ids(Bench.decks[0].main[0], Bench.decks[0].main[1]), ids(FxRef.WARD, FxRef.ARCH)), ids(FxRef.WARD, FxRef.ARCH))

    /** A player by its name in a case, and what it was told: the other deck, and the lines its door handed it. */
    private class Told(val inner: DoorPlayer, val said: MutableList<String>) : DoorPlayer {
        override val engine: String get() = inner.engine
        override suspend fun cue(door: SeatDoor): CueResult {
            val seen: Seen = door.seen()
            if (said.none { it.startsWith("sat ${door.seat}") }) said += "sat ${door.seat} ${seen.source.header.let { h -> "${h.id} ${h.created} ${h.first} ${h.openingRoll} ${h.seats.map { "${it.name} ${it.deckId} ${it.deckName}" }}" }}"
            said += "${door.seat} ${door.kind} ${seen.view.turn} ${seen.seed} ${seen.lines.map { "${it.needs} ${it.cards} ${it.sure}" }}"
            return inner.cue(door)
        }
    }

    private fun player(name: String): DoorPlayer = when (name) {
        "greedy" -> GreedyPlayer()
        "search" -> SearchPlayer({ Prior.Blank }, SearchPlayer.Strength.FAST)
        else -> SearchPlayer({ Prior.Blank }, SearchPlayer.Strength.FAST, lines = true)
    }

    private fun matchJson(m: SeriesMatch): JsonElement = JsonPrimitive(json.encodeToString(SeriesMatch.serializer(), m))

    private fun played(name: String, a: SeriesDeck, b: SeriesDeck, deal: Pair<Long, Int>, players: List<String>, turns: Int, lines: List<LineHint> = emptyList()): ParityCase {
        val said = mutableListOf<String>()
        val m = one {
            MatchSeries.play(a, b, deal.first, deal.second, Bench.kit, { seat, against ->
                said += "$seat against ${against.main.map { it.value }} ${against.extra.map { it.value }} ${against.side.size}"
                Told(player(players[seat]), said)
            }, isExtra, turns, { seat -> if (seat == 0) lines else emptyList() })
        }
        return ParityCase(name, buildJsonObject {
            put("op", "play"); put("a", seriesDeck(a)); put("b", seriesDeck(b)); put("seed", deal.first); put("opener", deal.second); put("players", T.words(players)); put("turns", turns); put("lines", JsonArray(lines.map(::hintJson)))
        }, buildJsonObject { put("match", matchJson(m)); put("told", T.words(said)) })
    }

    private fun games(vararg winners: Int?): List<SeriesGame> = winners.map { SeriesGame(0, it) }

    private fun m(seed: Long, opener: Int, winner: Int?) = SeriesMatch(seed, opener, listOf(SeriesGame(opener, winner)), winner)

    private fun run(r: SplitMix, opponents: Int, n: Int, complete: Boolean): SeriesRun {
        fun w() = when (r.below(5)) { 0 -> null; 1, 2 -> 0; else -> 1 }
        fun side() = (0 until n).filter { r.below(6) > 0 }.map { m((it / 2).toLong(), it % 2, w()) }
        return SeriesRun(
            "r${r.below(1000)}", "d", if (r.below(3) == 0) " " else "A label", "Mine", "Mine changed", "p1", "p2", n / 2, "search-v0", "Fast",
            (0 until opponents).map { OpponentRun("o$it", "Opponent $it", if (r.below(6) == 0) 0.0 else r.below(100) / 7.0, side(), side()) },
            (0..opponents).map { val c = r.below(60); SeriesCoverage("o$it", "Opponent $it", if (c == 0) 0 else r.below(c + 1), c) }, 9L, complete, pairing = if (r.below(4) == 0) 1 else 2,
        )
    }

    private fun reading(name: String, run: SeriesRun): ParityCase = reading(name, SeriesCodec.encode(run))

    private fun reading(name: String, text: String): ParityCase = ParityCase(name, buildJsonObject { put("op", "read"); put("run", text) }, T.or {
        SeriesCodec.decode(text)?.let { run ->
            val r = SeriesReading.of(run)
            buildJsonObject {
                put("again", SeriesCodec.encode(run)); put("played", run.played); put("total", run.total); put("pairs", r.pairs); put("verdict", r.verdict)
                put("numbers", JsonArray(listOf(r.difference, r.interval.first, r.interval.second, r.a, r.b).map(::bits))); put("shares", JsonArray(run.coverage.map { bits(it.share) }))
                put("headline", T.words(listOf(SeriesWords.headline(r), SeriesWords.headline(r, playing = true)))); put("words", SeriesWords.of(run, r)); put("expect", W.text(SeriesExpect.of(run)?.let { json.encodeToString(com.kaiharimoto.mastertool.core.ai.proposals.Expect.serializer(), it) }))
                put("refusals", JsonArray(listOf("p1" to "p2", "p2" to "p2", "p1" to "p1", "" to "").map { (a, b) -> W.text(SeriesExpect.refusal(run, a, b)) })); put("proposal", SeriesExpect.forProposal(run, "p1", "p2") != null)
            }
        } ?: JsonNull
    })

    private fun opponent(name: String, share: Double, i: Int = 1) = PlayerSeries.Opponent(bench(i).copy(name = name), share)

    private fun planned(name: String, field: List<PlayerSeries.Opponent>, seeds: Int, attempts: Int): ParityCase = ParityCase(name, buildJsonObject {
        put("op", "plan"); put("names", T.words(field.map { it.deck.name })); put("shares", JsonArray(field.map { bits(it.share) })); put("seeds", seeds); put("attempts", attempts)
    }, T.or {
        val p = PlayerSeries.plan(field, seeds, attempts, "a made-up player")
        // Judged on every way a run of these deals may have gone, made from its own numbers.
        val ways = listOf<(Int) -> Pair<Int?, Int?>>({ 1 to 0 }, { 0 to 0 }, { null to 0 }, { 0 to 1 }, { listOf(0, 1, null)[it % 3] to listOf(0, 0, 1, null)[it % 4] })
        val runs = ways.map { w -> p.deals.mapIndexed { i, d -> val (a, b) = w(i); PlayerSeries.Paired(d, a, b) } }
        buildJsonObject {
            put("deals", ParityJson.sha256(p.deals.joinToString(";") { "${it.opponent} ${it.seed} ${it.opener}" }.encodeToByteArray())); put("count", p.deals.size); put("bar", bits(p.bar)); put("words", p.words)
            put("verdicts", JsonArray(runs.map { r -> verdict(PlayerSeries.judge(p, r)) })); put("none", JsonArray(listOf(runs[0].drop(1), runs[0] + runs[0].take(1), runs[0].drop(1) + runs[0][1], runs[0].drop(1) + PlayerSeries.Paired(PlayerSeries.Deal(0, 99L, 0), 1, 0)).map { r -> verdict(PlayerSeries.judge(p, r)) }))
        }
    })

    /** A verdict without its p, which passes through ln and exp and is `search-ratings`' to hold: cut out of the words. */
    private fun verdict(v: PlayerSeries.Verdict?): JsonElement = v?.let { buildJsonObject { put("counts", "${it.ahead} ${it.behind} ${it.even} ${it.pass}"); put("bar", bits(it.bar)); put("words", it.words.replace("p ${it.p};", "p;")) } } ?: JsonNull

    private fun series(): ParityLane = ParityLane(
        "match-series",
        "MatchSeries.play, seeds, gameSeed, nextFirst, winner, over, decksFor, known, changed, mix; MatchDoor; SeriesReading, SeriesRunner, SeriesWords, SeriesCodec, SeriesExpect, SeriesCoverage; PlayerSeries.plan, judge, run, spend, percent; PlaybookSeriesRecord",
        buildList {
            val seeds = MatchSeries.seeds(4)
            for (k in 0..1) add(played("two greedy players, a best of three, opener $k", sided, bench(1), seeds[k], listOf("greedy", "greedy"), 10))
            add(played("a short match of a search and a greedy player", bench(2), bench(0), seeds[2], listOf("search", "greedy"), 1))
            val hints = listOf(LineHint(listOf(Bench.decks[0].main[0]), Bench.decks[0].main.distinct().take(3), true), LineHint(Bench.decks[0].main.distinct().takeLast(2), Bench.decks[0].main.distinct().takeLast(3)), LineHint(emptyList(), listOf(FxRef.WARD)))
            add(played("a search that reads its own lines", sided, bench(1), seeds[4], listOf("lines", "greedy"), 1, hints))
            add(played("the same lines handed to one that reads none", sided, bench(1), seeds[5], listOf("search", "greedy"), 1, hints))
            add(ParityCase("seeds, and what they deal", buildJsonObject { put("op", "seeds") }, buildJsonObject {
                put("seeds", T.words((MatchSeries.seeds(5) + MatchSeries.seeds(2, -7L) + MatchSeries.seeds(0)).map { "${it.first} ${it.second}" })); put("games", T.words((1..3).map { MatchSeries.gameSeed(seeds[0].first, it).toString() }))
                put("numbers", T.words(listOf(MatchSeries.BEST_OF, MatchSeries.TURNS, MatchSeries.SEED, PlayerSeries.SEEDS, SeriesCodec.FOLDER).map { it.toString() })); put("floor", bits(SeriesCoverage.FLOOR))
            }))
            val all = listOf(games(), games(0), games(1), games(null), games(0, 0), games(1, 1), games(0, 1), games(null, null), games(0, null, null), games(0, 1, null), games(null, null, null), games(1, null, 1), games(0, 1, 1), games(null, null, 1))
            add(ParityCase("who has won a match", buildJsonObject { put("op", "winner"); put("games", JsonArray(all.map { g -> JsonPrimitive(json.encodeToString(kotlinx.serialization.builtins.ListSerializer(SeriesGame.serializer()), g)) })) }, JsonArray(all.map { g ->
                T.words(listOf("${MatchSeries.winner(g)}", "${MatchSeries.over(g)}") + g.map { MatchSeries.nextFirst(it).toString() } + g.map { MatchSeries.nextFirst(it.copy(first = 1)).toString() })
            })))
            val deck = Deck(ids(FxRef.PAWN, FxRef.PAWN, FxRef.KNIGHT), ids(FxRef.BRIDGE), ids(FxRef.WARD, FxRef.ARCH))
            val plans = SeriesDeck("x", "X", deck, SidePlan(ids(FxRef.PAWN), ids(FxRef.WARD)), SidePlan(ids(FxRef.KNIGHT, FxRef.BRIDGE), ids(FxRef.ARCH)))
            val changes = listOf(DeckChange(out = FxRef.PAWN, into = FxRef.LAMP, copies = 2), DeckChange(into = FxRef.ARCH), DeckChange(out = FxRef.KNIGHT, copies = 2), DeckChange(out = FxRef.BRIDGE), DeckChange(out = FxRef.PAWN), DeckChange(out = FxRef.BRIDGE, into = FxRef.PAWN), DeckChange(out = FxRef.SCOUT_ALT))
            val scouts = deck.copy(main = ids(FxRef.SCOUT, FxRef.PAWN))
            add(ParityCase("a deck sided, known and changed", buildJsonObject {
                put("op", "decks"); put("deck", seriesDeck(plans)); put("scouts", deckJson(scouts)); put("changes", JsonArray(changes.map { c -> T.ints(listOf(c.out ?: 0, c.into ?: 0, c.copies)) }))
            }, buildJsonObject {
                put("sided", JsonArray((1..3).flatMap { g -> listOf(true, false).map { f -> deckJson(MatchSeries.decksFor(plans, g, f, isExtra)) } })); put("known", JsonArray((1..3).map { deckJson(MatchSeries.known(deck, it, isExtra)) }))
                put("changed", JsonArray(changes.flatMap { c -> listOf(MatchSeries.changed(deck, c, isExtra), MatchSeries.changed(scouts, c, isExtra, FxRef.facts::canonical)) }.map { it?.let(::deckJson) ?: JsonNull }))
                put("coverage", T.words(listOf(deck, deck.copy(main = ids(FxRef.PAWN, 900_000_777)), Deck(), deck.copy(main = ids(FxRef.SCOUT_ALT, FxRef.PAWN, 900_000_777))).map { SeriesCoverage.of("i", "n", it, Bench.kit).let { c -> "${c.deck} ${c.name} ${c.written} ${c.copies}" } }))
            }))
            // A comparison played by its runner: whole, stopped part way and gone on with.
            val sidedBase = bench(0, side = ids(FxRef.WARD, FxRef.WARD))
            val versions = listOf(sidedBase, sidedBase.copy(deck = MatchSeries.changed(sidedBase.deck, DeckChange(out = Bench.decks[0].main[0], into = FxRef.WARD), isExtra)!!))
            val field = listOf(SeriesOpponent(bench(1), 0.6, listOf(SidePlan() to SidePlan(ids(FxRef.PAWN), ids(FxRef.WARD)), SidePlan(ids(FxRef.PAWN), ids(FxRef.WARD)) to SidePlan(ids(FxRef.KNIGHT, FxRef.KNIGHT), ids(FxRef.WARD, FxRef.WARD)))), SeriesOpponent(bench(2), 0.4))
            val begun = SeriesRun("c", pairs = 1, opponents = field.map { OpponentRun(it.deck.id, it.deck.name, it.share) }, pairing = 2)
            fun go(run: SeriesRun, most: Int): Pair<SeriesRun, List<String>> {
                val kept = mutableListOf<String>()
                val out = one { SeriesRunner.run(run, versions, field, Bench.kit, { _, _ -> GreedyPlayer() }, isExtra, 1, { kept.size >= most }) { kept += "${it.played} ${it.complete}" } }
                return out to kept
            }
            val (part, first) = go(begun, 3)
            val (whole, rest) = go(part, 99)
            add(ParityCase("a comparison played, stopped and gone on with", buildJsonObject {
                put("op", "runner"); put("versions", JsonArray(versions.map(::seriesDeck))); put("field", JsonArray(field.map { f -> buildJsonObject { put("deck", seriesDeck(f.deck)); put("plans", JsonArray(f.plans.map { (a, b) -> JsonArray(listOf(planJson(a), planJson(b))) })) } })); put("run", SeriesCodec.encode(begun)); put("most", 3)
            }, buildJsonObject { put("part", SeriesCodec.encode(part)); put("whole", SeriesCodec.encode(whole)); put("kept", T.words(first + rest)) }))
            // Told to stop while a match is played: that match is not kept. And a comparison whose first seed is played already.
            fun counted(run: SeriesRun, field: List<SeriesOpponent>, calls: Int): SeriesRun { var n = 0; return one { SeriesRunner.run(run, versions, field, Bench.kit, { _, _ -> GreedyPlayer() }, isExtra, 1, { ++n >= calls }) { } } }
            val had = MatchSeries.seeds(1).map { (s, o) -> SeriesMatch(s, o, winner = 0) }
            val half = SeriesRun("h", pairs = 2, opponents = listOf(OpponentRun(field[1].deck.id, field[1].deck.name, 1.0, had, had)), pairing = 2)
            for ((name, run, on, calls) in listOf(listOf("a stop in the middle of a match", begun, field, 2), listOf("a comparison whose first seed is played", half, field.drop(1), 3))) add(ParityCase(name as String, buildJsonObject {
                put("op", "counted"); put("versions", JsonArray(versions.map(::seriesDeck))); put("field", JsonArray((on as List<*>).map { f -> f as SeriesOpponent; buildJsonObject { put("deck", seriesDeck(f.deck)); put("plans", JsonArray(f.plans.map { (a, b) -> JsonArray(listOf(planJson(a), planJson(b))) })) } })); put("run", SeriesCodec.encode(run as SeriesRun)); put("calls", calls as Int)
            }, JsonPrimitive(SeriesCodec.encode(counted(run as SeriesRun, on as List<SeriesOpponent>, calls as Int)))))
            add(reading("one pair alone", SeriesRun("s", pairs = 1, opponents = listOf(OpponentRun("x", "X", 1.0, listOf(m(1L, 0, 1)), listOf(m(1L, 0, 0)))), complete = true)))
            for (i in 0 until 24) add(reading("two versions read in pairs ${i + 1}", run(SplitMix(500L + i), i % 4, 2 + i % 9 * 4, i % 3 > 0)))
            add(reading("a change that gains every match", SeriesRun("s", pairs = 3, opponents = listOf(OpponentRun("x", "X", 1.0, List(6) { m(it.toLong(), 0, 1) }, List(6) { m(it.toLong(), 0, 0) })), complete = true)))
            add(reading("a change that loses every match", SeriesRun("s", pairs = 3, opponents = listOf(OpponentRun("x", "X", 3.0, List(6) { m(it.toLong(), 0, 0) }, List(6) { m(it.toLong(), 0, 1) }), OpponentRun("y", "Y", 1.0, List(6) { m(it.toLong(), 0, 0) }, List(6) { m(it.toLong(), 0, 1) })), complete = true)))
            // Stopped part way with every match gained; two opponents of whom nothing is paired; and a range that would pass below never.
            add(reading("every match gained, and stopped", SeriesRun("s", pairs = 9, opponents = listOf(OpponentRun("x", "X", 1.0, List(6) { m(it.toLong(), 0, 1) }, List(6) { m(it.toLong(), 0, 0) })))))
            add(reading("two opponents and nothing paired", SeriesRun("s", pairs = 9, opponents = listOf(OpponentRun("x", "X", 1.0, List(2) { m(it.toLong(), 0, 1) }), OpponentRun("y", "Y", 1.0)))))
            for (turned in listOf(0, 1)) add(reading("a range past the end of all $turned", SeriesRun("s", pairs = 1, complete = true, opponents = listOf(OpponentRun("x", "X", 1.0, List(2) { m(it.toLong(), 0, turned) }, List(2) { m(it.toLong(), 0, 1 - turned) }), OpponentRun("y", "Y", 1.0, List(2) { m(it.toLong(), 0, if (it == 0) turned else 1) }, List(2) { m(it.toLong(), 0, if (it == 0) 1 - turned else 1) })))))
            val texts = listOf("", "{}", """{"id":"x"}""", """{"id":"x","opponents":[{"id":"o","name":"O","share":1}],"more":1}""", """{"id":"x","pairs":2147483647,"opponents":[{"id":"o","name":"O","share":-1.5,"a":[{"seed":1,"opener":0,"winner":0}],"b":[{"seed":1,"opener":0,"winner":1},{"seed":1,"opener":0,"winner":0}]}],"complete":true}""")
            (texts + ParityStir.documents("match-series", listOf(SeriesCodec.encode(run(SplitMix(9L), 2, 6, true)), texts[4]))).forEach { add(reading("a comparison's file ${ParityJson.sha256(it.encodeToByteArray()).take(12)}", it)) }
            ParityStir.made("match-series-run") { i, r -> listOf(reading("a comparison of a stir $i", run(r, i % 5, 2 + i % 40, i % 4 > 0))) }.forEach(::add)
            val ids = listOf("s1760000000000", "a-b_C9", "", "../x", "a/b", "x.json", "a b", "s1\u0000", "\u00e9", "x".repeat(120), "x".repeat(121))
            add(ParityCase("an id that may stand in a path", buildJsonObject { put("op", "safe"); put("ids", T.words(ids)) }, T.ints(ids.map { if (SeriesCodec.safeId(it)) 1 else 0 })))
            add(planned("a plan over a field", listOf(opponent("Bronze", 0.5), opponent("Yew", 0.3), opponent("Snare", 0.2)), PlayerSeries.SEEDS, 1)); add(planned("a plan with no shares", listOf(opponent("Bronze", 0.0), opponent("Yew", -1.0), opponent("Snare", 0.0)), 24, 2)); add(planned("a plan of few seeds", listOf(opponent("Bronze", 98.0), opponent("Yew", 2.0)), 5, 50))
            add(planned("a plan against nobody", emptyList(), 3, 1)); add(planned("a plan of one seed", listOf(opponent("Bronze", 1.0)), 1, 0)); add(planned("a plan on a half", listOf(opponent("Bronze", 1.0), opponent("Yew", 1.0)), 5, 100)); add(planned("no seeds at all", listOf(opponent("Bronze", 1.0)), 0, 3))
            val bars = (1..12).map(PlayerSeries::spend) + listOf(PlayerSeries.spend(50), PlayerSeries.spend(100), PlayerSeries.spend(10_000), PlayerSeries.spend(-3), 0.05, 1.0, 0.0, -1.0, 0.123456, 0.1, 0.01, 0.00999, 0.999, 12.3)
            add(ParityCase("a bar as a percentage", buildJsonObject { put("op", "bars"); put("bars", JsonArray(bars.map(::bits))) }, buildJsonObject { put("said", T.words(bars.map(PlayerSeries::percent))); put("spent", JsonArray((listOf(-1, 0) + (1..12)).map { bits(PlayerSeries.spend(it)) })) }))
            val plan = PlayerSeries.plan(listOf(opponent("Bronze", 1.0)), 1)
            val said = mutableListOf<String>()
            val (paired, verdict) = one { PlayerSeries.run(plan, sided, listOf(opponent("Bronze", 1.0)), Bench.kit, { said += "base"; GreedyPlayer() }, { said += "candidate"; Told(GreedyPlayer(), said) }, { said += "field"; Told(GreedyPlayer(), said) }, isExtra, hints, { said += "dealt ${it.deal.opener}" }) }
            val stopped = one { PlayerSeries.run(plan, sided, listOf(opponent("Bronze", 1.0)), Bench.kit, { GreedyPlayer() }, { GreedyPlayer() }, { GreedyPlayer() }, isExtra, cancelled = { true }) }
            add(ParityCase("two players on one deck", buildJsonObject { put("op", "players"); put("mine", seriesDeck(sided)); put("field", seriesDeck(opponent("Bronze", 1.0).deck)); put("lines", JsonArray(hints.map(::hintJson))) }, buildJsonObject {
                put("paired", T.words(paired.map { "${it.deal.seed} ${it.deal.opener} ${it.base} ${it.candidate}" })); put("verdict", verdict(verdict)); put("told", ParityJson.sha256(said.joinToString("\n").encodeToByteArray())); put("stopped", "${stopped.first.size} ${stopped.second}")
            }))
            val on = PlaybookSeriesRecord("d1", "print-a", pass = true, words = "ahead on 9", at = 3L, use = true, attempts = mapOf("print-a" to 2, "print-b" to Int.MAX_VALUE))
            val records = listOf(on, on.copy(use = false), on.copy(pass = false), on.copy(print = " "), PlaybookSeriesRecord("d1", "", false, ""))
            val recordTexts = records.map(PlaybookSeriesRecord::write) + listOf("", "null", """{"deck":"d","print":"p1","pass":true,"words":"w"}""", """{"deck":"d","print":"p1","pass":true}""") + ParityStir.documents("playbook-series", listOf(PlaybookSeriesRecord.write(on)))
            recordTexts.forEach { text ->
                val r = PlaybookSeriesRecord.read(text)
                add(ParityCase("a series' own record ${ParityJson.sha256(text.encodeToByteArray()).take(12)}", buildJsonObject { put("op", "record"); put("text", text) }, buildJsonObject {
                    put("again", W.text(r?.let(PlaybookSeriesRecord::write))); put("verdict", r?.hasVerdict == true)
                    put("offers", T.words(listOf(null, "print-a", "print-b", "p1", " ").map { p -> r?.let { "${it.offer(p)} ${it.inUse(p)} ${it.withdrawn(p)?.let { (x, why) -> "${x.use} $why" }}" }.orEmpty() })); put("next", T.ints(listOf(null, "print-a", "print-b", "p1").map { PlaybookSeriesRecord.next(r, it) }))
                    put("after", T.words(listOf("print-a" to true, "print-a" to false, "print-b" to true).map { (p, pass) -> PlaybookSeriesRecord.write(PlaybookSeriesRecord.after(r, "d2", p, pass, "words", 8L)) })); put("tried", T.words(listOf("print-a", "print-c").map { PlaybookSeriesRecord.write(PlaybookSeriesRecord.tried(r, "d2", it)) }))
                }))
            }
            add(ParityCase("no record yet", buildJsonObject { put("op", "record") }, buildJsonObject { put("next", PlaybookSeriesRecord.next(null, "p")); put("after", PlaybookSeriesRecord.write(PlaybookSeriesRecord.after(null, "d", "p", true, "w", 1L))); put("tried", PlaybookSeriesRecord.write(PlaybookSeriesRecord.tried(null, "d", "p"))); put("path", PlaybookSeriesRecord.path("d")) }))
        },
    )

    // ---- search-lines -----------------------------------------------------------------------------------------------

    private fun moveText(m: FxMove): String = m.toString()

    private fun lines(): ParityLane = ParityLane(
        "search-lines",
        "PlaybookOrder.of, lines, live, handOf, order, at; Seen.of's lines",
        buildList {
            val (g, t) = FxRef.full()
            val canonical: (Int) -> Int = FxRef.facts::canonical
            val moves = FxEngine.moves(t, 0)
            val hand = PlaybookOrder.handOf(t, 0)
            val sets = listOf(
                emptyList(), listOf(LineHint(listOf(FxRef.SCOUT), listOf(FxRef.RALLY, FxRef.SCOUT_ALT, FxRef.FLASH), true)), listOf(LineHint(listOf(FxRef.ECHO), listOf(FxRef.ORACLE, FxRef.ECHO)), LineHint(listOf(FxRef.LAMP, FxRef.LAMP), listOf(FxRef.LAMP), true), LineHint(listOf(FxRef.SCOUT_ALT, FxRef.CALL), listOf(FxRef.ECHO, FxRef.CALL, FxRef.ORACLE), true)),
                listOf(LineHint(listOf(FxRef.LAMP), emptyList())), listOf(LineHint(emptyList(), listOf(FxRef.LAMP))), listOf(LineHint(listOf(FxRef.LAMP), List(1_200) { if (it < 1_150) 5 else if (it % 2 == 0) FxRef.LAMP else FxRef.SCOUT }), LineHint(listOf(FxRef.LAMP), listOf(5, FxRef.SCOUT), false)), listOf(LineHint(listOf(FxRef.LAMP), listOf(777), true)),
            )
            // Lines of the cards this very table can play, by the order the engine lists them in.
            val played = moves.mapNotNull { m -> when (m) { is FxMove.Activate -> m.uid; is FxMove.NormalSummon -> m.uid; is FxMove.Procedure -> m.uid; else -> null } }.mapNotNull { t.state.cards[it]?.code }.distinct()
            val summoned = moves.filterIsInstance<FxMove.Procedure>().mapNotNull { t.state.cards[it.uid]?.code }.distinct()
            val need = hand.take(1)
            val more = listOf(
                listOf(LineHint(need, listOf(played[5], played[4])), LineHint(need, listOf(played[3], played[4]), true)), listOf(LineHint(need, listOf(played[2], played[1], played[2]))), listOf(LineHint(need, summoned.reversed() + played[0], true)),
                listOf(LineHint(need, List(1_100) { if (it == 1_050) played[6] else 5 }, true), LineHint(need, listOf(played[7], played[8]))), listOf(LineHint(need, List(1_100) { if (it == 1_050) played[6] else 5 }, true), LineHint(need, List(3) { 5 } + played[7])),
            )
            for ((i, hints) in (sets + more).withIndex()) add(ParityCase("a playbook's order ${i + 1}", buildJsonObject { put("op", "order"); put("hints", JsonArray(hints.map(::hintJson))) }, buildJsonObject {
                fun said(p: com.kaiharimoto.mastertool.core.duel.mapper.MovePrior) = T.words(p.order(t, 0, moves).map(::moveText))
                val of = PlaybookOrder.of(hints, 0, canonical)
                val late = PlaybookOrder.lines(hints, 0, canonical)
                put("of", said(of)); put("lines", said(late)); put("at", said(late.at(t, 0))); put("again", said(of.at(t, 0))); put("theirs", T.words(late.at(t, 1).order(t, 0, moves).map(::moveText))); put("asked", T.words(of.order(t, 1, moves).map(::moveText))); put("one", T.words(of.order(t, 0, moves.take(1)).map(::moveText)))
                put("live", T.words(PlaybookOrder.live(hints, hand, canonical).map { "${it.needs} ${it.sure}" })); put("bare", PlaybookOrder.live(hints, emptyList(), canonical).size); put("hand", T.ints(hand))
            }))
            // A search its budget cuts short: what its own lines change of what it comes to.
            val dealt = DuelGame.start(com.kaiharimoto.mastertool.core.duel.match.MatchTable.header("m5", 5L, listOf(2, 1).map { b -> Bench.decks[b].let { com.kaiharimoto.mastertool.core.duel.match.MatchSeat(it.id, it.id, it.name, it.main, it.extra) } }, 0L).copy(openingRoll = false))
            val opened = DuelCodec.encode(dealt.act(listOf(com.kaiharimoto.mastertool.core.duel.DuelAction.Phase(com.kaiharimoto.mastertool.core.board.DuelPhase.MAIN1)), 0).game.record())
            for (reads in listOf(false, true)) {
                val game = DuelGame.of(DuelCodec.decode(opened)!!)
                val held = game.state.seats[0].hand.mapNotNull { game.state.cards[it]?.code }
                val lines = listOf(LineHint(held.take(1), held.distinct().reversed(), true))
                val table = com.kaiharimoto.mastertool.core.duel.match.MatchTable(game, Bench.kit.catalog, com.kaiharimoto.mastertool.core.duel.match.MatchRules(), lines = { lines })
                val made = mutableListOf<String>()
                val asked = SearchPlayer({ Prior.Blank }, SearchPlayer.Strength.FAST, cancelled = { made.isNotEmpty() }, lines = reads, decided = { d, _ -> made += "${d.moves} ${d.complete} ${d.choice?.root?.let(ParityDuelSearch::root)} ${d.all.joinToString { ParityDuelSearch.root(it.root) + " " + it.worlds }}" })
                table.beginCue(0, com.kaiharimoto.mastertool.core.duel.match.CueKind.PLAY)
                one { asked.cue(table.door(0, com.kaiharimoto.mastertool.core.duel.match.CueKind.PLAY, Bench.kit)) }
                add(ParityCase("a search that reads its lines: $reads", buildJsonObject { put("op", "search"); put("record", opened); put("hints", JsonArray(lines.map(::hintJson))); put("reads", reads) }, T.words(made.take(1) + "${made.size}")))
            }
            // The lines a seat is handed: its own turn's, by the hand its plays began from.
            val hints = sets[2] + LineHint(listOf(FxRef.BEACON), listOf(FxRef.BEACON)) + LineHint(listOf(FxRef.PAWN), listOf(FxRef.PAWN)) + hand.distinct().take(12).flatMap { c -> listOf(LineHint(listOf(c), listOf(c)), LineHint(listOf(c, c), listOf(c, 2)), LineHint(listOf(c, c, c), listOf(c, 3))) }
            val drawn = g.act(listOf(com.kaiharimoto.mastertool.core.duel.DuelAction.Draw(0, 3), com.kaiharimoto.mastertool.core.duel.DuelAction.Move(g.state.seats[0].hand[1], com.kaiharimoto.mastertool.core.duel.Place.Pile(0, com.kaiharimoto.mastertool.core.duel.PileKind.GY)), com.kaiharimoto.mastertool.core.duel.DuelAction.Phase(com.kaiharimoto.mastertool.core.board.DuelPhase.BATTLE)), 0).game
            val ended = drawn.act(listOf(com.kaiharimoto.mastertool.core.duel.DuelAction.EndTurn), 0).game
            val whole = g.act(listOf(com.kaiharimoto.mastertool.core.duel.DuelAction.Draw(0, g.state.seats[0].deck.size)), 0).game
            val walks = listOf(g, drawn, ended, whole)
            add(ParityCase("the lines a seat is handed", buildJsonObject { put("op", "seen"); put("records", T.words(walks.map { DuelCodec.encode(it.record()) })); put("hints", JsonArray(hints.map(::hintJson))) }, JsonArray(walks.flatMap { w -> (0..1).map { seat ->
                val h = DuelCodec.decode(DuelCodec.encode(w.record()))!!.let(com.kaiharimoto.mastertool.core.duel.DuelGame::of)
                T.words(Seen.of(h, seat, Bench.kit, lines = hints).lines.map { "${it.needs} ${it.cards} ${it.sure}" })
            } })))
        },
    )
}

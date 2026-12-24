package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.search.GateRecord
import com.kaiharimoto.mastertool.core.duel.search.SearchVersion
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.ValueProposal
import com.kaiharimoto.mastertool.core.duel.search.ValueTuning
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGame
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderJudge
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderMatch
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderReading
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRoster
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRun
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderWords
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.floor

/*
 * Test scores' ladder as it is kept, played, said and judged (docs/rust/REMAINING.md, R7.13): `<data>/duel/ladder.json`
 * and a version's file both ways, a game played whole on the bench, `LadderWords`, `LadderJudge` and `ValueProposal`.
 * The ratings behind the words are `search-ratings`'; a number they round is kept clear of the line it is rounded at.
 */
internal object ParityLadderBook {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(book()))

    private val T = ParityTables
    private fun bits(x: Double): JsonElement = JsonPrimitive("%016x".format(x.toRawBits()))
    private fun near(x: Double): JsonElement = buildJsonObject { put("near", "%016x".format(x.toRawBits())) }
    private fun text(t: String?): JsonElement = t?.let(::JsonPrimitive) ?: JsonNull

    private fun game(n: Int, a: String, b: String, winner: Int?, bench: String = Bench.print, pairing: Int = MatchTable.PAIRING, at: Long = 0L) =
        LadderGame(n, listOf(a, b), winner, if (winner == null) "limit" else "lp", 3 + n % 7, bench, at, pairing)

    /** [a] and [b] on their first [n] deals from both seats: of each four, [a] takes [ahead] deals whole and the rest are even. */
    private fun paired(a: String, b: String, n: Int, ahead: Int): List<LadderGame> = (1..n).flatMap { i ->
        val whole = i % 4 < ahead
        listOf(game(i, a, b, 0), game(i, b, a, if (whole) 1 else if (i % 8 == 7) null else 0))
    }

    private fun clear(x: Double, what: String) = require(abs(x - floor(x) - 0.5) > 1e-5) { "$what: $x lies at the line it is rounded at" }

    private fun words(name: String, book: LadderBook, versions: List<SearchVersion>, puzzles: Pair<Int, Int>? = null, count: Int = 0): ParityCase {
        val r = LadderReading.of(book, LadderRoster(versions))
        r.ratings.forEach { x -> clear(x.elo, x.player); clear(x.low, x.player); clear(x.high, x.player) }
        r.verdicts.forEach { (q, v) -> require(v.p > 0.999999 || v.p < 0.000999 || abs(v.p * 1000 - Math.rint(v.p * 1000)) > 1e-5) { "${q.label}: ${v.p}" } }
        return ParityCase(name, buildJsonObject {
            put("op", "words"); put("book", LadderCodec.encode(book)); put("versions", T.words(versions.map(SearchVersions::encode)))
            put("puzzles", puzzles?.let { T.ints(listOf(it.first, it.second)) } ?: JsonNull); put("count", count)
        }, JsonPrimitive(LadderWords.of(r, puzzles, count)))
    }

    private fun judged(name: String, book: LadderBook, versions: List<SearchVersion>): ParityCase = ParityCase(name, buildJsonObject {
        put("op", "judge"); put("book", LadderCodec.encode(book)); put("versions", T.words(versions.map(SearchVersions::encode))); put("at", 77L)
    }, JsonArray(LadderJudge.judge(book, versions, 77L).map { v ->
        buildJsonObject { put("version", SearchVersions.encode(v.copy(verdict = v.verdict?.copy(p = 0.0)))); put("p", near(v.verdict?.p ?: -1.0)) }
    }))

    private fun proposed(name: String, from: SearchVersion, weights: Map<String, Double>, hold: Double?, chance: Boolean?, why: String): ParityCase {
        val (v, refused) = ValueProposal.of(from, weights, hold, chance, why)
        return ParityCase(name, buildJsonObject {
            put("op", "propose"); put("from", SearchVersions.encode(from)); put("names", T.words(weights.keys)); put("weights", JsonArray(weights.values.map(::bits)))
            put("hold", hold?.let(::bits) ?: JsonNull); put("chance", chance?.let(::JsonPrimitive) ?: JsonNull); put("why", why)
        }, buildJsonObject { put("version", text(v?.let(SearchVersions::encode))); put("refused", text(refused)) })
    }

    private fun played(n: Int, a: String, b: String): ParityCase {
        val m = LadderMatch(LadderSeeds.of(n)!!, listOf(a, b))
        var out: LadderGame? = null
        runTest(timeout = kotlin.time.Duration.INFINITE) { out = LadderRun.play(m, { 5L }) }
        return ParityCase("a game played whole, seed $n, $a against $b", buildJsonObject { put("op", "play"); put("seed", n); put("players", T.words(m.players)) }, buildJsonObject {
            put("game", LadderCodec.encode(LadderBook(games = listOf(out!!))))
            put("seats", T.words(LadderRun.seats(m).map { "${it.name}|${it.deckId}|${it.deckName}|${it.main.joinToString(",")}|${it.extra.joinToString(",")}|${it.connection}|${it.model}|${it.noBrain}" }))
        })
    }

    private fun kept(name: String, text: String): ParityCase = ParityCase(name, buildJsonObject { put("op", "book"); put("text", text) }, buildJsonObject {
        val read = LadderCodec.read(text)
        put("read", text(read?.let(LadderCodec::encode))); put("decoded", LadderCodec.encode(LadderCodec.decode(text)))
        put("with", text(read?.with(game(3, "a", "b", 1))?.let(LadderCodec::encode))); put("on", read?.on()?.size ?: -1); put("earlier", read?.earlierPairing()?.size ?: -1)
    })

    private fun version(name: String, text: String): ParityCase = ParityCase(name, buildJsonObject { put("op", "version"); put("text", text) }, text(SearchVersions.decode(text)?.let(SearchVersions::encode)))

    private fun book(): ParityLane = ParityLane(
        "ladder-book",
        "LadderCodec.encode, read, decode; LadderBook.on, earlierPairing; LadderRun.play, seats, owed(pair); LadderWords.of; LadderJudge.judge; ValueProposal.of; SearchVersions.encode, decode, file",
        buildList {
            val g = LadderPlayers.GREEDY
            val f = LadderPlayers.FAST
            val v0 = SearchVersions.V0
            val some = LadderBook(games = listOf(game(1, f, g, 0, at = 11L), game(2, g, f, null), game(3, f, g, 1, bench = "older"), game(4, f, g, 1, pairing = 1), game(30, f, g, 0)))
            val books = listOf(
                LadderCodec.encode(LadderBook()), LadderCodec.encode(some),
                """{"version":1,"games":[{"seed":3,"players":["a","b"],"winner":0,"bench":"${Bench.print}"}]}""",
                """{"games":[{"seed":3,"players":["a"],"later":1}],"later":{"x":[1]}}""", """{"version":4}""",
                "", "null", "[]", "{}", "not json", """{"games":null}""", """{"games":[{"players":["a","b"]}]}""", """{"games":[{"seed":"3","players":[]}]}""", """{"games":[{"seed":1,"players":["a","b"],"how":null}]}""",
            )
            books.forEachIndexed { i, t -> add(kept("a kept ladder $i", t)) }
            ParityStir.documents("ladder", books.take(3)).forEachIndexed { i, t -> add(kept("a kept ladder shaken $i", t)) }

            val tuned = ValueTuning.apply(v0, "damage up", 2, 3L)
            val passed = ValueTuning.apply(v0, "hold down", 3, 4L).copy(verdict = GateRecord(9, 2, 13, 0.03, 0.05, true, "older", 5L))
            val canonical = SearchVersions.canonicalTies(v0, 4, 6L)
            val files = listOf(
                SearchVersions.encode(tuned), SearchVersions.encode(passed), SearchVersions.encode(canonical), SearchVersions.encode(SearchVersions.V1),
                """{"n":7}""", """{"n":7,"weights":{"damage":2},"verdict":null,"later":1}""", """{"weights":{}}""", """{"n":7,"verdict":{"wins":1}}""", """{"n":7.5}""", "", "null", "[7]", """{"n":7,"hold":"0.5","source":""}""",
            )
            files.forEachIndexed { i, t -> add(version("a kept version $i", t)) }
            ParityStir.documents("versions", files.take(3)).forEachIndexed { i, t -> add(version("a kept version shaken $i", t)) }
            add(ParityCase("the files' names", buildJsonObject { put("op", "names") }, T.words(listOf(LadderCodec.FILE, SearchVersions.FOLDER, SearchVersions.file(0), SearchVersions.file(12), LadderRun.TURNS.toString(), ValueProposal.MAX_WEIGHT.toString()))))

            for ((n, a, b) in listOf(Triple(2, g, g), Triple(5, g, g), Triple(24, g, g))) add(played(n, a, b))
            add(played(2, f, g))

            val built = SearchVersions.builtIn
            val all = SearchVersions.all(listOf(tuned, passed, canonical))
            val v2 = LadderPlayers.fast(2)
            val v4 = LadderPlayers.fast(4)
            val full = LadderBook(games = paired(f, g, 24, 3) + paired(LadderPlayers.BLANK_FAST, g, 24, 2) + paired(f, LadderPlayers.BLANK_FAST, 24, 1) + paired(LadderPlayers.STRONG, f, 12, 1) + paired(v2, f, 24, 1) + paired(v4, f, 24, 2) + some.games.drop(2))
            add(words("the words of an empty ladder", LadderBook(), built))
            add(words("the words of an empty ladder, and puzzles", LadderBook(), built, 0 to 3, 4))
            add(words("the words of games kept and none counted", LadderBook(games = some.games.drop(2)), built))
            add(words("the words of a few games", some, built))
            add(words("the words of one game kept and not counted", LadderBook(games = some.games.take(3)), built))
            add(words("the words of a whole ladder", full, all, 7 to 11, 12))
            add(words("the words of games by versions with no file here", full, built))
            add(words("the words of a gate passed", LadderBook(games = paired(LadderPlayers.V1_FAST, f, 24, 3) + paired(f, g, 24, 2)), built))

            add(judged("no candidate's games", LadderBook(), all))
            add(judged("every candidate's games", full, all))
            add(judged("one judged before, its games all played", LadderBook(games = paired(LadderPlayers.fast(3), f, 24, 2)), all))
            add(judged("games of another bench beside its own", LadderBook(games = full.games.map { it.copy(bench = "older", winner = 1 - (it.winner ?: 0)) } + full.games), all))
            add(judged("built in, and never judged", LadderBook(games = paired(LadderPlayers.V1_FAST, f, 24, 3)), built))
            add(judged("a game short", LadderBook(games = full.games.filterNot { it.seed == 24 && it.players == listOf(f, v2) }), all))
            add(judged("a game of the older pairing", LadderBook(games = full.games.map { if (it.seed == 9 && v4 in it.players) it.copy(pairing = 1) else it }), all))
            add(judged("a parent with no file here", LadderBook(games = full.games), SearchVersions.all(listOf(tuned.copy(parent = 6), canonical.copy(parent = null)))))
            add(judged("more than the pair's own deals", LadderBook(games = full.games + game(3, v2, g, 1) + game(5, v4, v2, 0)), all))
            add(judged("a candidate well ahead", LadderBook(games = paired(v2, f, 24, 4)), SearchVersions.all(listOf(tuned))))

            val more = SearchVersion(3, v0.weights.copy(version = 3, set = -0.0, damage = 1.5), hold = 0.4, chance = true, parent = 0)
            val whys = "It gives the turn's damage its due."
            for ((i, p) in listOf<Triple<Map<String, Double>, Double?, Boolean?>>(
                Triple(mapOf("damage" to 2.0), null, null), Triple(emptyMap(), null, null), Triple(emptyMap(), 0.5, null), Triple(emptyMap(), 0.05, null), Triple(emptyMap(), 0.95, null), Triple(emptyMap(), 0.049, null), Triple(emptyMap(), 0.951, null),
                Triple(emptyMap(), Double.NaN, null), Triple(emptyMap(), Double.POSITIVE_INFINITY, true), Triple(emptyMap(), null, true), Triple(emptyMap(), null, false), Triple(emptyMap(), 0.4, null),
                Triple(mapOf("zeal" to 1.0, "Damage" to 1.0, "\uD83D\uDE00" to 1.0, "\uFF21" to 1.0, "damage" to 99.0), null, null), Triple(mapOf("damage" to 20.0, "taken" to 0.0), null, null), Triple(mapOf("hand" to 1.0, "damage" to 20.001, "taken" to -1.0), null, null),
                Triple(mapOf("taken" to -0.001), null, null), Triple(mapOf("taken" to Double.NaN), null, null), Triple(mapOf("hold" to 0.7), null, null), Triple(mapOf("hold" to 21.0), null, null), Triple(mapOf("set" to 0.0), null, null), Triple(mapOf("set" to -0.0), null, null),
                Triple(ValueTuning.coordinates.withIndex().associate { (k, c) -> c to 1.25 + k }, 0.3, false), Triple(mapOf("damage" to 1.0), null, null), Triple(mapOf("damage" to 1.5), null, null),
            ).withIndex()) for ((from, name) in listOf(v0 to "v0", more to "v3")) add(proposed("a proposal $i from $name", from, p.first, p.second, p.third, whys))
            for ((i, why) in listOf("", " \n", "  padded \u00a0", "x".repeat(401), " " + "ab ".repeat(140), "\uD83D\uDE00".repeat(201)).withIndex()) add(proposed("a why $i", v0, mapOf("damage" to 2.0), null, null, why))
        },
    )
}

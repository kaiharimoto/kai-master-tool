package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.Mapper
import com.kaiharimoto.mastertool.core.duel.mapper.MapperRun
import com.kaiharimoto.mastertool.core.duel.mapper.MapperSetup
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoal
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.PuzzleAnswer
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSet
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGame
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json

/*
 * R7.5, the files the Mapper and the ladder keep (`duel-stores`): each read, written again and read once more. Those named as
 * Kotlin's are made by the app's own code, a map of FxRef's made-up cards, a puzzle of its table; the rest are older, newer,
 * careless and torn ones.
 *
 * A board's stress results are a map, written here in the order they came and there in their keys': a library and a run are
 * compared as documents, and every other file to the letter.
 */
internal object ParityDuelStores {
    fun lanes(): List<ParityLane> = listOf(ParityLane("duel-stores", "LadderCodec, MapPuzzles, BoardLibrary, MapperRun and StressSuite as they are kept", Asking().also(::asked).cases))

    /** A ladder that does not read is an empty one here, and none there, where the page leaves the file alone: the runner says it. */
    private fun ladder(t: String) = LadderCodec.decode(t).let { b ->
        val g = LadderGame(3, listOf("a", "b"), 1, "lp", 4, Bench.print, 9L, 2)
        listOf(LadderCodec.FILE, b.version, LadderCodec.encode(b), LadderCodec.encode(b.with(g)), b.on("x").map { it.seed }, b.earlierPairing().map { it.seed }, b.games.map { listOf(it.score("a"), it.score("b")) })
    }

    private fun puzzle(t: String) = MapPuzzles.decode(t)?.let { p ->
        listOf(MapPuzzles.encode(p), p.goal.words { "card $it" }, p.record.entries.size, p.answer?.verdict)
    }

    private fun library(t: String) = BoardLibrary.decode(t)?.let { l ->
        listOf(Json.parseToJsonElement(l.encode()), l.boards.map { it.key }, l.live.size, l.keys)
    }

    private fun run(t: String) = MapperRun.decode(t)?.let { r ->
        listOf(Json.parseToJsonElement(r.encode()), r.stale("p1", "l"), r.adopted(setOf("p1"), "p9").deck, r.incomplete, r.parts.map { it.ends })
    }

    private fun suite(t: String) = StressSuite.decode(t)?.let { s ->
        listOf(s.encode(), s.put(StressSet(listOf(900000009, 900000001), "ai", "why", 0.25, 3L)).encode(), s.sets.map { it.key }.let { ks -> ks.map { k -> s.remove(k).encode() } })
    }

    private fun asked(a: Asking) {
        val games = listOf(
            LadderGame(1, listOf("a", "b"), 0, "lp", 5, "x", 11L, 2), LadderGame(1, listOf("b", "a"), null, "turns", 10, "x", 12L, 2),
            LadderGame(3, listOf("a", "b"), 0, "deck", 7, Bench.print, 13L, 2), LadderGame(2, listOf("a", "b"), 1, "lp", 3, "x", 14L), LadderGame(99, listOf("c", "d"), 1, "lp", 3, "x", 15L, 2),
        )
        val ladders = listOf(
            LadderCodec.encode(LadderBook(games = games)), LadderCodec.encode(LadderBook()), "{}", "{\"version\":7,\"games\":[{\"seed\":4,\"players\":[\"a\"]}],\"later\":{\"x\":1}}",
            "{\"games\":[{\"seed\":4}]}", "{\"games\":[{\"seed\":4,\"players\":[],\"winner\":\"0\"}]}", "{\"games\":null}", "[]", "", "{\"version\":1,\"games\":[",
        )
        for (t in ladders + ParityStir.documents("ladders", ladders.take(4))) a.ask("the ladder's book", "ladder", "text" to t) { ladder(t) }

        val goals = listOf(
            BoardGoal.TheirLp(0), BoardGoal.TheirLp(500), BoardGoal.YourLp(4000), BoardGoal.TheirFieldClear, BoardGoal.TheirMonsters(1), BoardGoal.TheirAnswers(0), BoardGoal.TheirAnswers(2),
            BoardGoal.Interruptions(3), BoardGoal.Negates(1), BoardGoal.Bodies(2), BoardGoal.Control(FxRef.SCOUT), BoardGoal.All(listOf(BoardGoal.TheirFieldClear, BoardGoal.All(emptyList()), BoardGoal.Bodies(1))),
        )
        val duel = FxRef.full(7L).first
        val puzzles = goals.mapIndexed { i, g ->
            val p = MapPuzzles.of(duel, if (i % 2 == 0) DuelBrief.SELF else DuelBrief.FULL, g, "p$i", if (i % 3 == 0) "" else " A made-up puzzle $i ", "The duel in play", 40L + i)
                ?: error("the table makes a puzzle")
            MapPuzzles.encode(if (i % 4 == 1) p.copy(answer = PuzzleAnswer("SOLVED", listOf("one", "two"), "their LP 0", 5, 6, true, "print", 77L)) else p)
        }
        val goal = { g: String -> "{\"goal\":$g}" }
        val odd = listOf(
            "{}", "{\"seat\":2}", "{\"seat\":-1}", "{\"version\":4,\"id\":\"x\",\"seat\":1,\"knows\":\"?\",\"later\":[]}", goal("{\"type\":\"a later goal\"}"), goal("{\"type\":\"your-lp\"}"),
            goal("{\"type\":\"their-lp\"}"), goal("{\"type\":\"their-answers\",\"more\":1}"), goal("{\"atMost\":3,\"type\":\"their-monsters\"}"), goal("{\"atMost\":3}"), goal("null"), goal("{\"type\":\"all\",\"all\":[{\"type\":\"nothing\"}]}"),
            goal("{\"type\":\"all\",\"all\":[]}"), goal("{\"type\":\"their-field-clear\",\"x\":2}"), "{\"answer\":{}}", "{\"answer\":null}", "{\"record\":{\"entries\":[{\"later\":1}]}}", "x", "",
        )
        for (t in puzzles + odd + ParityStir.documents("puzzles", odd.take(4) + puzzles.takeLast(1))) a.ask("a saved puzzle", "puzzle", "text" to t) { puzzle(t) }

        val bench = Bench.decks[0]
        val (counts, boards) = runBlocking { Mapper.run(MapperSetup(GoldfishDeck(bench.main, bench.extra, id = "d", fingerprint = "p1", name = bench.name), hands = 4, seed = 5L, budget = 60), Bench.kit, BoardLibrary(deckId = "d", deck = "p1", library = "l"), workers = 1) }
        val whole = boards.copy(boards = boards.boards.take(5))
        val line = "{\"deal\":{\"hand\":[900000001,900000003]},\"steps\":[{\"kind\":\"a\",\"seat\":1,\"uid\":3,\"what\":\"e1\",\"answers\":[[1],[]],\"card\":900000001},{\"kind\":\"x\"},{\"kind\":\"a later move\"}],\"sets\":[4],\"deck\":\"p1\"}"
        val short = "{\"deal\":{\"hand\":[900000001],\"first\":false,\"seed\":3,\"fodder\":[900000009]},\"steps\":[]}"
        val traits = "{\"interruptions\":2,\"bodies\":1,\"through\":{\"900000009\":1,\"900000001\":0},\"handInterruptions\":1}"
        val cards = "{\"monsters\":[900000001],\"setMonsters\":[900000002],\"spells\":[3],\"set\":[4],\"hand\":[5],\"gy\":[6],\"banished\":[7],\"under\":[\"1:2\"],\"lp\":7000,\"tokens\":[\"Sheep\"]}"
        val entry = { key: String, lines: String, more: String -> "{\"key\":\"$key\",\"cards\":$cards,\"traits\":$traits,\"lines\":[$lines]$more}" }
        val libraries = listOf(
            whole.encode(), "{}", "{\"boards\":[${entry("k", line, "")}]}",
            "{\"version\":3,\"deckId\":\"d\",\"deck\":\"p1\",\"library\":\"l\",\"first\":false,\"runs\":4,\"keys\":0,\"boards\":[${entry("old", line, ",\"starters\":[[2,1],[1]],\"found\":50,\"run\":2,\"stale\":true")},${entry("older", "$short,$line", ",\"starters\":[[1],[9]],\"found\":20,\"run\":1")}],\"later\":true}",
            "{\"keys\":0,\"boards\":[${entry("one", line, ",\"stale\":true")},${entry("two", line, ",\"stale\":true")}]}",
            "{\"boards\":[{\"key\":\"k\"}]}", "{\"boards\":[{\"key\":\"k\",\"cards\":{},\"traits\":{\"through\":{\"a\":null}}}]}", "{\"boards\":[{\"key\":\"k\",\"cards\":{},\"traits\":{}}]}", "{\"boards\":[{\"key\":\"k\",\"cards\":{},\"traits\":{},\"lines\":[{\"steps\":[]}]}]}", "null", "[]", "", "{\"boards\":[",
        )
        for (t in libraries + ParityStir.documents("board libraries", libraries.subList(1, 5))) a.ask("a deck's boards", "library", "text" to t) { library(t) }

        val runs = listOf(
            counts.copy(ms = 0L).encode(), "{}", "{\"keys\":1,\"deck\":\"p1\",\"library\":\"l\",\"deal\":2}",
            "{\"version\":2,\"deckId\":\"d\",\"deck\":\"p1\",\"library\":\"m\",\"first\":false,\"hands\":3,\"seed\":-9,\"budget\":40,\"keys\":0,\"traits\":[$traits,{}],\"added\":[\"k\"],\"parts\":[{\"cards\":[900000001],\"fodder\":[2],\"hands\":2,\"ends\":[0,1],\"complete\":false,\"moves\":8},{\"cards\":[],\"ends\":[-1]}],\"dealt\":[0,1,-1],\"moves\":5000000000,\"ms\":3,\"at\":2,\"stopped\":true,\"deal\":2}",
            "{\"parts\":[{}]}", "{\"dealt\":[1.5]}", "{\"hands\":3000000000}", "x", "", "[]",
        )
        for (t in runs + ParityStir.documents("mapper runs", runs.subList(1, 4))) a.ask("a run's counts", "run", "text" to t) { run(t) }

        val suites = listOf(
            StressSuite(sets = listOf(StressSet(listOf(900000009), "person", "", null, 5L), StressSet(listOf(900000001, 900000009), "ai", "Seen often", 0.125, 6L))).encode(), "{}",
            "{\"version\":3,\"sets\":[{\"cards\":[3,1]},{\"cards\":[],\"share\":1}],\"later\":0}", "{\"sets\":[{}]}", "{\"sets\":[{\"cards\":[1],\"share\":\"half\"}]}", "{\"sets\":[{\"cards\":[1],\"share\":null,\"why\":\"\\u00e9\"}]}", "", "[]",
        )
        for (t in suites + ParityStir.documents("stress suites", suites.take(3))) a.ask("a deck's stress suite", "suite", "text" to t) { suite(t) }
    }
}

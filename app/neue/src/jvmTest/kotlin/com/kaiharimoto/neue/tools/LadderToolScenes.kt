package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.search.GateRecord
import com.kaiharimoto.mastertool.core.duel.search.SearchVersion
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.ValueTuning
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGame
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat

/** The app's own search on its ladder (`duel_ladder`), and the weights Ai proposes for it (`value_propose`). */
object LadderToolScenes {
    private fun paired(a: String, b: String, n: Int, ahead: Int) = (1..n).flatMap { i ->
        fun game(p: List<String>, winner: Int?) = LadderGame(i, p, winner, if (winner == null) "limit" else "lp", 3 + i % 7, Bench.print, 1_000L + i, MatchTable.PAIRING)
        listOf(game(listOf(a, b), 0), game(listOf(b, a), if (i % 4 < ahead) 1 else if (i % 8 == 7) null else 0))
    }

    private fun kept(v: SearchVersion) = "duel/${SearchVersions.FOLDER}/${SearchVersions.file(v.n)}" to SearchVersions.encode(v)
    private fun book(games: List<LadderGame>) = "duel/${LadderCodec.FILE}" to LadderCodec.encode(LadderBook(games = games))
    private val passed = ValueTuning.apply(SearchVersions.V0, "damage up", 3, 2_000L).copy(verdict = GateRecord(9, 2, 13, 0.03, 0.05, true, Bench.print, 3_000L))
    private fun propose(vararg given: Pair<String, Any?>) = call("value_propose", *given)

    val scenes: List<Scene> = listOf(
        Scene(
            "nothing played, and weights proposed until enough wait", session = chat(),
            calls = listOf(
                call("duel_ladder"), propose(), propose("why" to "It should."), propose("weights" to input("damage" to 2), "why" to " "),
                propose("weights" to input("zeal" to 1, "Damage" to 2, "bodies" to 2), "why" to "New ones."), propose("weights" to input("damage" to 21), "why" to "More."), propose("weights" to input("damage" to "much"), "why" to "More."),
                propose("weights" to input("damage" to "2.5"), "why" to "  A turn's damage is worth more than it says.  "), propose("weights" to "damage", "why" to "Words."), propose("hold" to 0.96, "why" to "Held."), propose("hold" to 0.35, "why" to "They hold less."),
                call("duel_ladder"), propose("chance" to true, "why" to "Answers as chance."), propose("chance" to false, "why" to "As it is."),
                propose("weights" to input("hold" to 0.5), "why" to "In the wrong place."), propose("weights" to input("set" to 0, "taken" to 1.25), "hold" to 0.5, "chance" to true, "why" to "x".repeat(420)), propose("hold" to 0.4, "why" to "One more."), propose("hold" to 0.45, "why" to "And one."), propose("hold" to 0.55, "why" to "And another."),
                call("duel_ladder"),
            ),
        ),
        Scene(
            "a ladder played, and a version in use", session = chat(),
            files = mapOf(
                book(paired(LadderPlayers.FAST, LadderPlayers.GREEDY, 24, 3) + paired(LadderPlayers.BLANK_FAST, LadderPlayers.GREEDY, 24, 2) + paired(LadderPlayers.fast(3), LadderPlayers.FAST, 24, 2) + LadderGame(4, listOf(LadderPlayers.FAST, LadderPlayers.GREEDY), 1, bench = "older")),
                kept(passed), "duel/search/value-4.json" to "a newer version", "duel/search/notes.json" to "{}",
            ),
            calls = listOf(call("duel_ladder"), propose("weights" to input("damage" to 1.5), "why" to "As it is."), propose("weights" to input("damage" to 1), "why" to "Back again."), call("duel_ladder")),
        ),
        Scene(
            "a ladder that cannot be read", session = chat(), files = mapOf("duel/${LadderCodec.FILE}" to "a newer ladder"),
            calls = listOf(call("duel_ladder"), propose("hold" to 0.5, "why" to "Held."), call("duel_ladder")),
        ),
    )
}

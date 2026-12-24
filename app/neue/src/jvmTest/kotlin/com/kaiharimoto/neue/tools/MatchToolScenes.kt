package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.duel.match.series.OpponentRun
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCodec
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesCoverage
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesGame
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesMatch
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesRun
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the simulated matches' tools are asked: a comparison offered, which begins nothing, and the ones kept read back. */
object MatchToolScenes {
    private fun played(vararg winners: Int?) = winners.mapIndexed { i, w -> SeriesMatch(100L + i / 2, i % 2, listOf(SeriesGame(i % 2, w, "life", 6), SeriesGame(1, w, "life", 7)), w) }
    private val half = SeriesRun(
        "s1", "deck-lanterns", "Cut 1 Hollow Archive", "Lanterns", "Lanterns, changed", "p1", "p2", 4, "search-v0", "Fast",
        listOf(OpponentRun("deck-tide", "Tide", 3.0, played(0, 1, 0, null), played(0, 0, 0, 0)), OpponentRun("deck-field", "Embers of the field", 1.0, played(1, 1), played(0, 1))),
        listOf(SeriesCoverage("deck-lanterns", "Lanterns", 9, 12), SeriesCoverage("deck-lanterns", "Lanterns, changed", 8, 12), SeriesCoverage("deck-tide", "Tide", 1, 5), SeriesCoverage("deck-field", "Embers of the field", 0, 0)), BEGAN,
    )
    private val whole = half.copy(
        id = "s2", label = " ", pairs = 2, at = BEGAN + 5, complete = true, pairing = 2,
        opponents = listOf(OpponentRun("deck-tide", "Tide", 1.0, played(1, 1, 1, 0), played(0, 0, 0, 0))),
    )
    private val none = half.copy(id = "s3", label = "Not begun", at = BEGAN + 9, opponents = listOf(OpponentRun("deck-tide", "Tide", 1.0)))
    private val kept = listOf(half, whole, none).associate { "duel/${SeriesCodec.FOLDER}/${it.id}.json" to SeriesCodec.encode(it) } + ("duel/${SeriesCodec.FOLDER}/torn.json" to "{")

    private fun on(name: String, open: String? = "deck-lanterns", files: Map<String, String> = emptyMap(), calls: List<Call>) =
        Scene(name, DeckToolScenes.decks, open, webs = DeckToolScenes.webs, session = chat(), files = files, calls = calls)

    private val asks = listOf(
        call("match_request", "cut" to id(5).value), call("match_request", "add" to id(6).value, "copies" to 9), call("match_request", "cut" to id(1).value, "add" to id(1).value, "copies" to 0), call("match_request", "cut" to 3),
        call("match_request", "deck_id" to "deck-tide"), call("match_request", "deck_id" to " deck-tide ", "cut" to 1), call("match_request", "deck_id" to "deck-none"), call("match_request", "deck_id" to " "), call("match_request", "deck_id" to "open"), call("match_request", "copies" to 2),
    )
    val scenes = listOf(
        on("nothing kept", calls = misshapen("match_request", "match_results") + badly("match_request", "cut" to "one") + badly("match_results", "id" to 4) + call("match_results", "id" to "s1") + call("match_results", "id" to " ")),
        on("a comparison offered", calls = asks), on("no deck saved", null, calls = asks.take(1) + asks[4] + call("match_request")),
        on("comparisons kept", files = kept, calls = listOf(call("match_results")) + listOf("s1", "s2", " s3 ", "torn", "s9").map { call("match_results", "id" to it) }),
    )
}

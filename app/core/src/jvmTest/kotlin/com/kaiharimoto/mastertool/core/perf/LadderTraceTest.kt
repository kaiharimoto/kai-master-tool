package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderMatch
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRun
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import com.kaiharimoto.mastertool.core.parity.ParityDuelSearch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import kotlin.test.Test

/**
 * The ladder's players at the app's own strength, for `cargo xtask ladder-gate` (docs/rust/R4.md, R4.3): what the
 * `search-ladder` lane holds at two turns and 320 checks a decision, played as `LadderRun.play` plays a ladder game. Each
 * pair of the greedy player, search v0 and search v1 at Fast plays from both seats on the [SEEDS] of `LadderSeeds`, to the
 * ladder's turn limit ([LadderRun.TURNS]), no decision cancelled. Every cue is recorded as the lane records it: the
 * door each player was handed (the seat, what for, where the table stood, every answer the table gave) and every call and
 * decision it made. The port's players are cued again through a door that answers from the record, and must make each one.
 *
 * Measuring only: it runs when `NEUE_LADDER_TRACE` names the folder to write to.
 * - `games.jsonl`, a game a line: its name, players, the ladder's seed, the final log (`record`, `floor`) and how it ended.
 * - `cues.jsonl`, a cue a line: its game, seat, kind, point and replies, and Kotlin's `calls` (door calls and decisions).
 * - `kotlin.txt`: `games G, cues C, decisions D, calls K` first, then the players, the seeds and the time it took.
 *
 * The bench's cards are FxRef's made-up ones; nothing of anyone's is written.
 */
class LadderTraceTest {
    @Test
    fun ladderTrace() {
        val dir = System.getenv("NEUE_LADDER_TRACE")?.let(::File) ?: return
        dir.mkdirs()
        val pairs = listOf(
            LadderPlayers.FAST to LadderPlayers.GREEDY,
            LadderPlayers.V1_FAST to LadderPlayers.GREEDY,
            LadderPlayers.V1_FAST to LadderPlayers.FAST,
        )
        val matches = SEEDS.flatMap { n ->
            val seed = LadderSeeds.of(n)!!
            pairs.flatMap { (a, b) -> listOf(LadderMatch(seed, listOf(a, b)), LadderMatch(seed, listOf(b, a))) }
        }
        val t0 = System.nanoTime()
        var cues = 0
        var decisions = 0
        var calls = 0
        val lines = ArrayList<String>()
        dir.resolve("games.jsonl").bufferedWriter().use { games ->
            dir.resolve("cues.jsonl").bufferedWriter().use { out ->
                matches.forEachIndexed { i, m ->
                    val g0 = System.nanoTime()
                    val g = ParityDuelSearch.play(m, turns = LadderRun.TURNS, checks = null)
                    val result = "${g.result.winner ?: "-"}:${g.result.how}:${g.result.turns}"
                    games.write(
                        buildJsonObject {
                            put("game", i); put("name", g.name); put("seed", g.seed)
                            put("players", buildJsonArray { g.players.forEach { add(it) } })
                            put("record", DuelCodec.encode(g.game.record())); put("floor", g.game.floor)
                            put("result", result); put("cues", g.cues.size)
                        }.toString(),
                    )
                    games.write("\n")
                    g.cues.forEachIndexed { j, c ->
                        out.write(
                            buildJsonObject {
                                put("game", i); put("cue", j); put("seat", c.seat); put("kind", c.kind); put("at", c.start)
                                put("replies", JsonArray(c.replies))
                                put("calls", JsonArray(c.calls.map(::JsonPrimitive)))
                            }.toString(),
                        )
                        out.write("\n")
                    }
                    val made = g.cues.sumOf { c -> c.calls.count { it.startsWith("decide ") } }
                    cues += g.cues.size
                    decisions += made
                    calls += g.cues.sumOf { it.calls.size }
                    lines += "game $i, ${g.name}: $result, ${g.cues.size} cues, $made decisions, ${(System.nanoTime() - g0) / 1_000_000} ms"
                }
            }
        }
        val ms = (System.nanoTime() - t0) / 1_000_000
        val head = "games ${matches.size}, cues $cues, decisions $decisions, calls $calls"
        val text = listOf(
            head,
            "players ${pairs.flatMap { listOf(it.first, it.second) }.distinct().joinToString(" ")}",
            "seeds ${SEEDS.joinToString(" ") { n -> "${LadderSeeds.of(n)!!.n}:${LadderSeeds.of(n)!!.seed}" }}",
            "turns ${LadderRun.TURNS}, strength Fast, no decision cancelled",
            "played in $ms ms",
        ) + lines
        dir.resolve("kotlin.txt").writeText(text.joinToString("\n") + "\n")
        text.forEach { println("LadderTrace: $it") }
    }

    companion object {
        /**
         * The ladder's deals played, each by every pair from both seats: the first nine, which are the bench's nine pairings of
         * decks (`LadderSeeds.all`), so every deck meets every deck from either seat. 54 games, about two and a half minutes on
         * the desk the gate was written on.
         */
        val SEEDS: List<Int> = (1..9).toList()
    }
}

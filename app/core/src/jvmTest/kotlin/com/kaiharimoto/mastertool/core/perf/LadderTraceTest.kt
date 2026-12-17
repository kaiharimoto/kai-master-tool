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
 * ladder's turn limit ([LadderRun.TURNS]), no decision cancelled. Then search v0 at Strong, the table's own strength
 * (`DuelPrefs.aiStrength`'s default, `SearchPlayer.Strength.of`), against the greedy player and against v0 at Fast, from both
 * seats on the [STRONG_SEEDS]: these games come after the Fast ones, so the Fast games keep their numbers. Every cue is
 * recorded as the lane records it: the door each player was handed (the seat, what for, where the table stood, every answer
 * the table gave) and every call and decision it made. The port's players are cued again through a door that answers from
 * the record, and must make each one.
 *
 * Measuring only: it runs when `NEUE_LADDER_TRACE` names the folder to write to.
 * - `games.jsonl`, a game a line: its name, players, the ladder's seed, the final log (`record`, `floor`) and how it ended.
 * - `cues.jsonl`, a cue a line: its game, seat, kind, point and replies, and Kotlin's `calls` (door calls and decisions).
 * - `kotlin.txt`: `games G, cues C, decisions D, calls K` first, then the games at each strength with their players and seeds,
 *   and the time it took.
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
        fun played(seeds: List<Int>, pairs: List<Pair<String, String>>): List<LadderMatch> = seeds.flatMap { n ->
            val seed = LadderSeeds.of(n)!!
            pairs.flatMap { (a, b) -> listOf(LadderMatch(seed, listOf(a, b)), LadderMatch(seed, listOf(b, a))) }
        }
        val fast = played(SEEDS, pairs)
        val strong = played(STRONG_SEEDS, STRONG_PAIRS)
        val matches = fast + strong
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
        fun seeds(ns: List<Int>) = ns.joinToString(" ") { n -> "${LadderSeeds.of(n)!!.n}:${LadderSeeds.of(n)!!.seed}" }
        fun players(ps: List<Pair<String, String>>) = ps.flatMap { listOf(it.first, it.second) }.distinct().joinToString(" ")
        val text = listOf(
            head,
            "games 0 to ${fast.size - 1} at Fast: players ${players(pairs)}; seeds ${seeds(SEEDS)}",
            "games ${fast.size} to ${matches.size - 1} at Strong: players ${players(STRONG_PAIRS)}; seeds ${seeds(STRONG_SEEDS)}",
            "turns ${LadderRun.TURNS}, no decision cancelled",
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

        /**
         * The deals the Strong games are played on: the bench's six pairings of two different decks (`LadderSeeds`: seed n is
         * the bench's pairing n − 1; seeds 1, 5 and 9 are the mirrors), so the Strong player plays every deck against every
         * other from both seats. 24 games, about two minutes on the machine the gate was extended on.
         */
        val STRONG_SEEDS: List<Int> = listOf(2, 3, 4, 6, 7, 8)

        /** Search v0 at Strong against the greedy player and against itself at Fast. */
        val STRONG_PAIRS: List<Pair<String, String>> = listOf(
            LadderPlayers.STRONG to LadderPlayers.GREEDY,
            LadderPlayers.STRONG to LadderPlayers.FAST,
        )
    }
}

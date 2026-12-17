package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoal
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.PuzzleSolve
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressRun
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.parity.ParityCase
import com.kaiharimoto.mastertool.core.parity.ParityMapper
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import java.io.File
import kotlin.test.Test

/**
 * The Gameplay Mapper at the app's own budgets, for `cargo xtask mapper-gate` (docs/rust/R4.md): the cases the `mapper-run`,
 * `mapper-stress` and `mapper-puzzle` lanes hold at a few hundred engine moves a map, made at the budgets the app runs with.
 * - **A run on each bench deck**, as the Mapper page's Run makes one (`Mappers.startHands` from `MapperPage`): [HANDS] hands
 *   dealt from seed 1 going first, each mapped at [RUN_BUDGET] engine moves to `MapSearch.DEFAULT_DEPTH`, every card written,
 *   on one thread (`Mapper.runHere`), into an empty library.
 * - **A stress run** at `StressRun.BOARD_BUDGET` a test: [STRESS_SET] against the first `StressRun.MOST_BOARDS` boards of
 *   [STRESS_DECK]'s starter table, singles and pairs, and against every starter. The table is mapped at [STARTER_BUDGET], where
 *   the page's Map starters maps at `MapSearch.DEFAULT_BUDGET`: that took four and a half minutes for this deck alone.
 * - **Puzzles solved** at `PuzzleSolve.BUDGET`: one the budget cuts short ([FxRef.full]'s table), one with no solution and one
 *   solved, both searched whole (a [small] table).
 *
 * Each case is written as its lane writes one: its input and Kotlin's answer, packed as the lane packs a large one. The port's
 * runner of that lane answers the input and must give the same answer.
 *
 * Measuring only: it runs when `NEUE_MAPPER_TRACE` names the folder to write to.
 * - `cases.jsonl`, a case a line: its lane, name, input and Kotlin's answer (`expect`).
 * - `kotlin.txt`: what the answers count first (the line `mapper-gate` reads), then each case and the time it took.
 *
 * Every card is FxRef's made-up one; nothing of anyone's is written.
 */
class MapperTraceTest {
    @Test
    fun mapperTrace() {
        val dir = System.getenv("NEUE_MAPPER_TRACE")?.let(::File) ?: return
        dir.mkdirs()
        val made: List<Pair<String, () -> ParityCase>> =
            Bench.decks.map { d -> "mapper-run" to { ParityMapper.gateRun(d.id, HANDS, SEED, RUN_BUDGET) } } +
                listOf(
                    "mapper-stress" to {
                        ParityMapper.gateStress(STRESS_DECK, STRESS_SET, STARTER_BUDGET, StressRun.MOST_BOARDS, StressRun.BOARD_BUDGET, pairs = true)
                    },
                    "mapper-puzzle" to { ParityMapper.gateSolve("the full table", FxRef.full(7L).first, BoardGoal.TheirLp(0), PuzzleSolve.BUDGET) },
                    "mapper-puzzle" to { ParityMapper.gateSolve("a small table", small(), BoardGoal.TheirLp(0), PuzzleSolve.BUDGET) },
                    "mapper-puzzle" to { ParityMapper.gateSolve("a small table", small(), BoardGoal.Bodies(3), PuzzleSolve.BUDGET) },
                )
        val t0 = System.nanoTime()
        val lines = ArrayList<String>()
        var counts = Counts()
        dir.resolve("cases.jsonl").bufferedWriter().use { out ->
            for ((lane, make) in made) {
                val c0 = System.nanoTime()
                val case = make()
                val counted = counted(lane, case.expect)
                counts += counted
                val packed = ParityMapper.packedCase(case)
                out.write(
                    buildJsonObject {
                        put("lane", lane); put("name", case.name); put("input", case.input); put("expect", packed.expect)
                    }.toString(),
                )
                out.write("\n")
                lines += "${case.name} ($lane): ${counted.say()}, ${(System.nanoTime() - c0) / 1_000_000} ms"
            }
        }
        val ms = (System.nanoTime() - t0) / 1_000_000
        val text = listOf(
            counts.say(),
            "runs: ${HANDS} hands from seed $SEED going first on each bench deck (${Bench.decks.joinToString(" ") { it.id }}), $RUN_BUDGET engine moves a map, depth ${MapSearch.DEFAULT_DEPTH}, one thread",
            "stress: $STRESS_DECK through ${STRESS_SET.joinToString("+")}, its starters and pairs mapped at $STARTER_BUDGET, ${StressRun.MOST_BOARDS} boards, ${StressRun.BOARD_BUDGET} engine moves a test",
            "puzzles: FxRef.full(7) and a small table as seat 0 sees them, ${PuzzleSolve.BUDGET} engine moves",
            "made in $ms ms",
        ) + lines
        dir.resolve("kotlin.txt").writeText(text.joinToString("\n") + "\n")
        text.forEach { println("MapperTrace: $it") }
    }

    /** What the cases' answers count, read off the answers as `mapper-gate` reads them. */
    private data class Counts(
        val cases: Long = 0, val runs: Long = 0, val stress: Long = 0, val puzzles: Long = 0,
        val hands: Long = 0, val parts: Long = 0, val kinds: Long = 0, val boards: Long = 0, val moves: Long = 0, val incomplete: Long = 0,
        val settled: Long = 0, val starters: Long = 0, val stressMoves: Long = 0,
        val puzzleMoves: Long = 0, val whole: Long = 0,
    ) {
        operator fun plus(o: Counts) = Counts(
            cases + o.cases, runs + o.runs, stress + o.stress, puzzles + o.puzzles,
            hands + o.hands, parts + o.parts, kinds + o.kinds, boards + o.boards, moves + o.moves, incomplete + o.incomplete,
            settled + o.settled, starters + o.starters, stressMoves + o.stressMoves,
            puzzleMoves + o.puzzleMoves, whole + o.whole,
        )

        /** The counts in words, `mapper-gate`'s order: the first line of `kotlin.txt`. */
        fun say(): String =
            "cases $cases (runs $runs, stress $stress, puzzles $puzzles), hands $hands, maps $parts, kinds $kinds, boards $boards, " +
                "moves $moves, cut short $incomplete, settled $settled, starters $starters, stress moves $stressMoves, " +
                "puzzle moves $puzzleMoves, searched whole $whole"
    }

    private fun at(e: JsonElement?, vararg path: String): JsonElement? =
        path.fold(e) { v, k -> when (v) { is JsonObject -> v[k]; is JsonArray -> k.toIntOrNull()?.let { v.getOrNull(it) }; else -> null } }

    private fun number(e: JsonElement?, vararg path: String): Long = (at(e, *path) as? JsonPrimitive)?.longOrNull ?: 0L

    private fun length(e: JsonElement?, vararg path: String): Long = (at(e, *path) as? JsonArray)?.size?.toLong() ?: 0L

    /** What one answer counts, by its lane, before it is packed. */
    private fun counted(lane: String, a: JsonElement): Counts = when (lane) {
        "mapper-run" -> (0 until length(a, "runs").toInt()).fold(Counts(cases = 1, runs = 1)) { c, i ->
            val r = "$i"
            c + Counts(
                hands = number(a, "runs", r, "run", "hands"), parts = length(a, "runs", r, "run", "parts"),
                kinds = length(a, "runs", r, "run", "traits"), boards = length(a, "runs", r, "library", "boards"),
                moves = number(a, "runs", r, "run", "moves"), incomplete = number(a, "runs", r, "run", "incomplete"),
            )
        }
        "mapper-stress" -> Counts(
            cases = 1, stress = 1, settled = number(a, "counts", "2"), starters = length(a, "hands"), stressMoves = number(a, "moves"),
        )
        else -> Counts(
            cases = 1, puzzles = 1, puzzleMoves = number(a, "answer", "moves"),
            whole = if ((at(a, "answer", "complete") as? JsonPrimitive)?.content == "true") 1 else 0,
        )
    }

    companion object {
        /**
         * The hands a run deals: the desk's default on the Mapper page (`Mappers.DESK_HANDS`, in `:neue`, which `:core`'s tests
         * cannot read; `MapperSetup`'s own default, `Mapper.DESK_HANDS`, is not what the page runs).
         */
        const val HANDS = 500

        /** The engine moves a dealt hand's map may spend on the page (`Mappers.RUN_BUDGET`), and the page's seed (`Mappers.seed`). */
        const val RUN_BUDGET = 20_000
        const val SEED = 1L

        /**
         * The stress run's deck and set: the bench's searcher deck, through both of the bench's hand traps. Its singles' tests
         * all settle within a few hundred engine moves; a pair's test runs to the budget.
         */
        const val STRESS_DECK = "scouts"
        val STRESS_SET: List<Int> = listOf(FxRef.WARD, FxRef.VEIL)

        /** The engine moves a starter's map may spend for the stress run's table: a dealt hand's on the page (`Mappers.RUN_BUDGET`). */
        const val STARTER_BUDGET = RUN_BUDGET

        /** A table a solve searches whole: a Knight out, three cards in hand, and their Warden and Ember behind a Ward. */
        fun small(): DuelGame = FxRef.game(
            FxRef.Side(hand = listOf(FxRef.SCOUT, FxRef.CALL, FxRef.LAMP), field = listOf(FxRef.Slot(FxRef.KNIGHT, 0)), deck = listOf(FxRef.SCOUT, FxRef.LAMP, FxRef.PAWN, FxRef.ECHO, FxRef.PAWN)),
            FxRef.Side(hand = listOf(FxRef.WARD), field = listOf(FxRef.Slot(FxRef.WARDEN, 0), FxRef.Slot(FxRef.EMBER, 1)), deck = List(5) { FxRef.PAWN }),
            turn = 3, active = 0, phase = DuelPhase.MAIN1,
        ).first
    }
}

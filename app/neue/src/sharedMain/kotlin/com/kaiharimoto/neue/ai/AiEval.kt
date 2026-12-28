package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalRun
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Graded
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.eval.Grading
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleBaselines
import com.kaiharimoto.mastertool.core.ai.eval.Optimizations
import com.kaiharimoto.mastertool.core.ai.eval.OptimizeTable
import com.kaiharimoto.mastertool.core.ai.eval.PuzzleTable
import com.kaiharimoto.mastertool.core.ai.eval.Puzzles
import com.kaiharimoto.mastertool.core.ai.rules.RulesPrimer
import com.kaiharimoto.mastertool.core.ai.vision.Vision
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.concurrent.Volatile

// Test scores (1.0.99, Phase A, docs/phases/A.md; named Trust until the design review), on [AiState]: a set of questions with known answers run against a
// connection, each answer graded by code, every run kept per connection (`ai/evals/<connection>.json`).

/**
 * The tools a question is answered with: the ones that look up, as a person's question is answered. `banlist` (1.1.2,
 * the Card truth set) reads any past list and only reads; `validate_deck` is left out — it checks the person's own
 * decks, never a list written in the question.
 */
internal val EVAL_TOOLS = setOf("card_info", "search_cards", "rulings", "calculate", "hand_odds", "resolve_cards", "banlist")

/** Roughly what one question costs, in tokens read and written, for the estimate shown before a run. */
internal const val EVAL_TOKENS_EACH = 6_000

/** A decklist picture is a question with a picture: about 1,600 tokens of picture on top of the words (I.6). */
internal const val PICTURE_TOKENS_EACH = 8_000

/** A puzzle is a short game: the table read and played over several rounds (Phase C stage 3). */
internal const val PUZZLE_TOKENS_EACH = 30_000

/** An optimization is a short study: the deck read, the odds asked before and after, a proposal (Phase G, G.9). */
internal const val OPTIMIZE_TOKENS_EACH = 24_000

internal fun tokensEach(set: EvalSet): Int = when (set.id) {
    EvalSets.PUZZLES -> PUZZLE_TOKENS_EACH
    EvalSets.OPTIMIZE -> OPTIMIZE_TOKENS_EACH
    EvalSets.DECKLIST_PICTURES -> PICTURE_TOKENS_EACH
    else -> EVAL_TOKENS_EACH
}

/**
 * The puzzle set's bounds, worked out by playing it (Phase C stage 3): doing nothing, a battle-only greedy player and the
 * recorded solutions, each through the same table and referee a model plays.
 */
internal val PUZZLE_BOUNDS: Triple<Int, Int, Int> by lazy { PuzzleBaselines.bounds() }

@Volatile
private var puzzleSearched: Int? = null

/**
 * What the app's own search scores on the puzzles (Phase E, E.2; `PuzzleBaselines.searchedCount`): no model, every line the
 * referee allows. Seconds of work, so it is worked out off the frame thread the first time it is shown, then kept.
 */
internal suspend fun puzzleSearchBound(): Int = puzzleSearched
    ?: withContext(Dispatchers.Default) { PuzzleBaselines.searchedCount() }.also { puzzleSearched = it }

/** The search's score once worked out, else null. */
internal val PUZZLE_SEARCHED: Int? get() = puzzleSearched

/** How many puzzles the set holds: the scale's far end. */
internal val PUZZLE_COUNT: Int get() = Puzzles.all.size

/** A connection's runs, oldest first. */
fun AiState.evalRuns(connection: String): List<EvalRun> = EvalLog.read(files.read(EvalLog.path(connection)))

/**
 * Runs [set] against [connection], [tries] times an item, in the background: progress in [evalProgress], the run kept
 * in the connection's log when done (or stopped — what was graded is kept, marked as stopped early).
 */
fun AiState.startEval(set: EvalSet, connection: AiConnection, tries: Int = 1) {
    if (evalJob?.isActive == true) return
    val model = runCatching { backendFor(connection) }.getOrNull() ?: run {
        evalNote = "Could not connect to ${connection.label.ifBlank { connection.provider }}."
        return
    }
    if (model.runsOwnLoop) {
        evalNote = "Test scores run on API connections: a plan's command-line app runs its own loop and every tool, so its answers cannot be held to the look-up tools."
        return
    }
    if (set.items.any { it.picture != null } && Vision.of(connection.provider, connection.model) == Vision.Sight.NO) {
        evalNote = "${set.title} are pictures, and ${connection.model} does not see pictures: run them on a model that does."
        return
    }
    evalNote = null
    evalProgress = Triple(set.id, 0, set.items.size)
    evalJob = scope.launch {
        val started = System.currentTimeMillis()
        val outcomes = mutableListOf<ItemOutcome>()
        var usage = Usage()
        var stopped = true
        try {
            for ((i, item) in set.items.withIndex()) {
                var passes = 0
                var first: Graded? = null
                var firstAnswer = ""
                val t0 = System.currentTimeMillis()
                repeat(tries) { k ->
                    val (graded, answer, spent) = when {
                        set.checker -> checkPlanted(model, connection, item)
                        item.grader is Grader.Puzzle -> playPuzzle(model, connection, item)
                        item.grader is Grader.Optimize -> optimize(model, connection, item)
                        else -> answer(model, connection, item)
                    }
                    usage += spent
                    if (graded.pass) passes++
                    if (k == 0) {
                        first = graded
                        firstAnswer = answer
                    }
                }
                val g = first ?: Graded(false, "not run")
                outcomes += ItemOutcome(item.id, passes, tries, g.pass, g.read.take(200), firstAnswer.takeLast(400), System.currentTimeMillis() - t0)
                evalProgress = Triple(set.id, i + 1, set.items.size)
            }
            stopped = false
        } catch (gone: AskedNoMore) {
            // Ai turned off, or its connection taken away: the rest are not wrong answers of its, so none of them is marked.
            evalNote = "Stopped after ${outcomes.size} of ${set.items.size}: ${gone.message}"
        } catch (c: CancellationException) {
            if (!prefs.enabled) evalNote = "Stopped after ${outcomes.size} of ${set.items.size}: ${HeldBackend.AI_OFF}"
            throw c
        } finally {
            if (outcomes.isNotEmpty()) {
                val run = EvalRun(set.id, connection.id, connection.model, started, tries, outcomes.toList(), usage.input + usage.cacheRead, usage.output, stoppedEarly = stopped)
                orSaid { files.write(EvalLog.path(connection.id), EvalLog.write(files.readToChange(EvalLog.path(connection.id), EvalLog::readOrNull) + run)) }
                evalVersion++
            }
            evalProgress = null
            evalJob = null
        }
    }
}

fun AiState.stopEval() {
    evalJob?.cancel()
}

/** A model may be asked no more ([HeldBackend.ends]), in [why]'s words: what it was asked ends there, unanswered. */
internal class AskedNoMore(why: String) : Exception(why)

/** Throws where [failed], a model's own word of its failure, is that it may be asked no more. */
internal fun askedNoMore(failed: String?) {
    if (failed != null && HeldBackend.ends(failed)) throw AskedNoMore(failed)
}

/**
 * One question asked as a person's would be — the rules primer in, the look-up tools offered — and its answer graded. The
 * advisor trial (O.3, `AdvisorTrial`) asks on another [modelName] of the connection and offers [extra] tools, answered by
 * [extraRun].
 */
internal suspend fun AiState.answer(
    model: ModelBackend,
    connection: AiConnection,
    item: EvalItem,
    modelName: String = connection.model,
    extra: List<ToolSpec> = emptyList(),
    extraRun: suspend (Part.ToolUse) -> Part.ToolResult? = { null },
): Triple<Graded, String, Usage> {
    val runner = ToolRunner { call ->
        if (call.name.removePrefix("mcp__neue__") in EVAL_TOOLS) host.run(call)
        else extraRun(call) ?: Part.ToolResult(call.id, call.name, "Only look-ups are used while being tested.", isError = true)
    }
    var said = ""
    var spent = Usage()
    var gone: String? = null
    // A decklist picture is drawn for the question and sent with it, its bytes in the part alone (I.6).
    val pictures = item.picture?.let { p -> listOf(withContext(Dispatchers.Default) { EvalPictures.image(p) }) }.orEmpty()
    AgentLoop(model, runner, maxSteps = 8, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(
            TurnRequest(
                EvalSets.INSTRUCTIONS + "\n\n" + RulesPrimer.TEXT,
                listOf(ChatTurn.user(item.prompt, images = pictures)),
                tools.filter { it.name in EVAL_TOOLS } + extra,
                modelName,
                prefs.effort,
            ),
        )
        .tracedFor(this, "test-scores", "test-scores", connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Done -> spent = e.usage
                is AgentEvent.Failed -> {
                    said = "(failed: ${e.message})"
                    gone = e.message
                }
                else -> Unit
            }
        }
    askedNoMore(gone)
    return Triple(Grading.grade(item.grader, said), said, spent)
}

/**
 * A duel puzzle played (Phase C stage 3): Ai gets a table of its own with the puzzle's position and the three duel tools
 * it plays kai with — `duel_state`, `duel_moves`, `duel_act`, answered by the puzzle's [PuzzleTable] and never by the
 * duel in play — acts within the budget, and the goal is checked on the table after its moves.
 */
private suspend fun AiState.playPuzzle(model: ModelBackend, connection: AiConnection, item: EvalItem): Triple<Graded, String, Usage> {
    val puzzle = Puzzles.byId((item.grader as Grader.Puzzle).id) ?: return Triple(Graded(false, "no puzzle ${item.id}"), "", Usage())
    val table = PuzzleTable(puzzle)
    val runner = ToolRunner { call ->
        val (text, error) = table.tool(call.name, call.input)
        Part.ToolResult(call.id, call.name, text, isError = error)
    }
    var said = ""
    var spent = Usage()
    var gone: String? = null
    AgentLoop(model, runner, maxSteps = PUZZLE_STEPS + puzzle.budget, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(
            TurnRequest(
                PuzzleTable.RULES + "\n\n" + RulesPrimer.TEXT,
                listOf(ChatTurn.user(item.prompt)),
                tools.filter { it.name in PuzzleTable.TOOLS },
                connection.model,
                prefs.effort,
            ),
        )
        .tracedFor(this, "test-scores", "test-scores", connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Done -> spent = e.usage
                is AgentEvent.Failed -> {
                    said = "(failed: ${e.message})"
                    gone = e.message
                }
                else -> Unit
            }
        }
    askedNoMore(gone)
    val moves = table.lines.joinToString("; ").ifBlank { "no moves" }
    return Triple(table.grade(), "Played: $moves\n$said", spent)
}

/**
 * An optimization case (Phase G, G.9): Ai gets the deck's own table — `get_deck`, `hand_odds` counted over its groups and
 * `deck_propose`, answered by [OptimizeTable] and never by the person's decks — and passes on a proposal that undoes the
 * plant with numbers the table computed.
 */
private suspend fun AiState.optimize(model: ModelBackend, connection: AiConnection, item: EvalItem): Triple<Graded, String, Usage> {
    val case = Optimizations.byId((item.grader as Grader.Optimize).id) ?: return Triple(Graded(false, "no case ${item.id}"), "", Usage())
    val table = OptimizeTable(case, System.currentTimeMillis())
    val runner = ToolRunner { call ->
        val (text, error) = table.tool(call.name, call.input)
        Part.ToolResult(call.id, call.name, text, isError = error)
    }
    var said = ""
    var spent = Usage()
    var gone: String? = null
    AgentLoop(model, runner, maxSteps = OPTIMIZE_STEPS, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(
            TurnRequest(
                Optimizations.RULES + "\n\n" + RulesPrimer.TEXT,
                listOf(ChatTurn.user(item.prompt)),
                tools.filter { it.name in OptimizeTable.TOOLS },
                connection.model,
                prefs.effort,
            ),
        )
        .tracedFor(this, "test-scores", "test-scores", connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Done -> spent = e.usage
                is AgentEvent.Failed -> {
                    said = "(failed: ${e.message})"
                    gone = e.message
                }
                else -> Unit
            }
        }
    askedNoMore(gone)
    return Triple(table.grade(), said, spent)
}

/** Rounds an optimization may take: the deck read, odds asked before and after a few changes, and the proposal. */
private const val OPTIMIZE_STEPS = 14

/** Rounds a puzzle may take beyond its budget of moves: reading the table and the menu. */
private const val PUZZLE_STEPS = 8

/** A planted answer given to the checker the chat uses, and its claims graded: a mistake caught, a clean answer left alone. */
private suspend fun AiState.checkPlanted(model: ModelBackend, connection: AiConnection, item: EvalItem): Triple<Graded, String, Usage> {
    val (claims, spent, _, failed) = runChecker(model, connection, item.prompt)
    askedNoMore(failed)
    val graded = Grading.planted(item.grader as Grader.Planted, claims)
    return Triple(graded, claims.joinToString("\n") { "${it.verdict}: ${it.claim}" }, spent)
}

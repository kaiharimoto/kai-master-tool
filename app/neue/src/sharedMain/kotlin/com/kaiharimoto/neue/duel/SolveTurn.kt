package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.search.TurnLine
import com.kaiharimoto.mastertool.core.duel.search.TurnSolve
import com.kaiharimoto.mastertool.core.duel.search.TurnValue
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Words
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.concurrent.Volatile

/**
 * Solve this turn (Phase E, E.2; `docs/phases/E.md` §4.2): the best whole turn the written effects allow for the seat whose
 * turn it is, searched off the frame thread on the table as that seat sees it ([TurnSolve]). Never at a table with another
 * player, never for Ai's seat (its hand is its own), never while an Ai vs Ai match is watched. The line opens as an unsaved
 * replay of the fork it was found on, so the duel in play is never touched.
 */
class TurnSolver(private val h: NeueHolders) {
    private val scope = Background.scope("Solve this turn", Dispatchers.Main)

    var open by mutableStateOf(false)
        private set
    var running by mutableStateOf(false)
        private set
    var solved by mutableStateOf<TurnSolve.Solved?>(null)
        private set
    var problem by mutableStateOf<String?>(null)
        private set

    /** One a search: a search started again stops the one before it, whose thread the job's cancel cannot reach. */
    private class Flag {
        @Volatile
        var on = false
    }

    private var stopped = Flag()
    private var job: Job? = null

    /** The duel a solve reads: the one on screen (a replay at its step, or the duel in play). */
    private val game: DuelGame? get() = h.duel.shown

    /** Why the turn on screen cannot be solved now, or null. */
    fun refusal(): String? {
        val d = h.duel
        val g = game ?: return "No duel is on the table."
        if (d.networked) return "A table with another player is theirs and yours: nothing is solved there."
        if (d.spectating) return "An Ai vs Ai match is on the table."
        val seat = g.state.active
        if (!g.state.solo && d.aiEngaged && h.neue.prefs.duel.aiSeat == seat && d.replay == null) {
            return "It is ${h.ai.name}'s turn, and its hand is its own."
        }
        return TurnSolve.refusal(g, seat)
    }

    /** Opens the dialog and starts the search, or says why it cannot. */
    fun start() {
        stopped.on = true
        job?.cancel()
        open = true
        solved = null
        problem = refusal()
        val g = game
        if (problem != null || g == null) return
        val seat = g.state.active
        val kit = h.goldfishKit()
        val flag = Flag().also { stopped = it }
        running = true
        job = scope.launch {
            val got = withContext(Dispatchers.Default) {
                runCatching { TurnSolve.solve(g, seat, kit, by = Provenance(Provenance.TABLE)) { flag.on } }
            }
            running = false
            got.onSuccess { s ->
                solved = s
                if (s == null) problem = TurnSolve.refusal(g, seat)
            }.onFailure { problem = "The search failed: ${it.message ?: it::class.simpleName}" }
        }
    }

    /** Stops the search: what it found so far stands. */
    fun stop() {
        stopped.on = true
    }

    fun close() {
        stopped.on = true
        job?.cancel()
        running = false
        open = false
        solved = null
        problem = null
    }

    /** The line, on the fork it was found on, as an unsaved replay. */
    fun play() {
        val s = solved ?: return
        h.duel.openGame("Solved: turn ${s.fork.state.turn}", s.game)
        close()
    }

    fun name(code: Int): String = h.builder.index.byId(CardId(code))?.name ?: "#$code"
}

/** What the search found: its value in words, the line a step a row, what it assumed, and the way to play it. */
@Composable
internal fun SolveTurnDialog(h: NeueHolders) {
    val solver = h.solver
    val s = solver.solved
    NuDialog(
        "Solve this turn",
        { solver.close() },
        width = 560.dp,
        description = "The best whole turn the written effects allow, as the turn player sees the table.",
        footer = {
            if (solver.running) Action("Stop", { solver.stop() })
            else Action("Search again", { solver.start() }, enabled = solver.refusal() == null, reason = solver.refusal())
            Action("Close", { solver.close() })
            if (s != null && s.result.steps.isNotEmpty()) Action("Play it as a replay", { solver.play() }, primary = true)
        },
    ) {
        Form {
            val problem = solver.problem
            when {
                problem != null -> Words(problem)
                solver.running || s == null -> Words("Searching every line the written effects allow…")
                else -> SolvedLine(solver, s)
            }
        }
    }
}

@Composable
private fun SolvedLine(solver: TurnSolver, s: TurnSolve.Solved) {
    val r = s.result
    val cards = s.fork.state.cards
    fun uidName(u: Int): String = cards[u]?.code?.let(solver::name) ?: "a card"
    val words = TurnLine.words(r.steps, s.seat, solver::name, ::uidName)
    // Parts of the dialog's form, a line apart; where a rule stood, the space doubles (§6.13).
    Labelled("It comes to") { Words(r.parts?.let(TurnValue::words) ?: "nothing to measure") }
    Space()
    Labelled("The line") {
        if (words.isEmpty()) {
            Words(TurnSolve.nothing(r.complete))
        } else {
            words.forEachIndexed { i, w ->
                Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Label((i + 1).toString().padStart(2, '0'), Modifier.width(20.dp), quiet = true)
                    Words(w)
                }
            }
        }
        s.problem?.let { Words("It could not be played out to the end: $it") }
    }
    Space()
    Column {
        Words(TurnSolve.ASSUMES, quiet = true)
        Label(
            (if (r.complete) "Every line searched" else if (words.isEmpty()) "Not every line searched" else "The search was cut short: the best line found") +
                " · ${r.moves} moves · ${r.positions} tables",
            quiet = true,
        )
    }
}

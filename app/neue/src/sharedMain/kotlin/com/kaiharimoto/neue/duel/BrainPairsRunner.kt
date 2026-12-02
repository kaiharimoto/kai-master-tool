package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.brain.BrainPairs
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.match.MatchEnd
import com.kaiharimoto.neue.NeueHolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

/**
 * W.6b's automatic series runner (`W.md` §12.21, 2026-12): the person's one Start in the Ai vs Ai dialog plays every game of
 * a [BrainPairs] plan, one match after another on the table as any match is played, each kept as its record; Test scores'
 * "Does the brain make Ai play better" reads them paired. Off unless the person chooses a count; a Stop ends the series where
 * it stands, and nothing plays by itself after it.
 */
class BrainPairsRunner internal constructor(private val h: NeueHolders) {
    private val scope = Background.scope("brain pairs", Dispatchers.Main)

    var running by mutableStateOf(false)
        private set
    var played by mutableStateOf(0)
        private set
    var total by mutableStateOf(0)
        private set
    var said by mutableStateOf<String?>(null)
        private set

    /** The series playing now ([BrainPairs.tag]), which a reading leaves unsaid until it ends; null when none plays. */
    var playing by mutableStateOf<String?>(null)
        private set

    private var job: Job? = null

    /** The person pressed Stop: the series was stopped, not ended by a match that could not go on. */
    private var stoppedByPerson = false

    /** Plays [pairs] pairs of [choice] with [seat] with its brain and without; null when started, else why not. */
    fun start(choice: MatchChoice, seat: Int, pairs: Int): String? {
        if (running) return "A series is already playing."
        if (pairs <= 0) return "Choose how many pairs."
        if (seat !in choice.seats.indices) return "Choose the seat that plays without its brain."
        val base = choice.seed ?: (System.nanoTime() and 0x7fffffff)
        val plan = BrainPairs.plan(base, pairs)
        running = true
        stoppedByPerson = false
        playing = BrainPairs.tag(base, pairs)
        played = 0
        total = plan.size
        said = BrainPairs.words(base, pairs)
        job = scope.launch {
            try {
                for (g in plan) {
                    val c = choice.copy(seed = g.seed, series = BrainPairs.tag(base, pairs), seats = choice.seats.mapIndexed { i, s -> s.copy(noBrain = i == seat && g.noBrain) })
                    val end = play(c) ?: break
                    if (end.stopped) {
                        // The person's Stop is a stop; a match that failed ends the series and says why (the review).
                        said = if (stoppedByPerson) "Stopped after $played of $total matches: what was played is read as it stands."
                        else "The series ended after $played of $total matches: ${end.words}"
                        break
                    }
                    played++
                }
                if (played == total) said = "Played all $total matches: Test scores reads them, paired by deal."
            } finally {
                running = false
                playing = null
                job = null
            }
        }
        return null
    }

    /** One match to its end, or null when it could not start (said). */
    private suspend fun play(c: MatchChoice): MatchEnd? = suspendCancellableCoroutine { cont ->
        val why = startAiVsAi(h, c) { end -> if (cont.isActive) cont.resume(end) }
        if (why != null) {
            said = "The series ended: $why"
            if (cont.isActive) cont.resume(null)
        }
    }

    /** The person's Stop: the match in play and the rest of the series. */
    fun stop() {
        stoppedByPerson = true
        job?.cancel()
        h.duel.matches.stop()
    }
}

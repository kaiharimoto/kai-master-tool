package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers
import com.kaiharimoto.mastertool.core.duel.ai.Watch

/**
 * Ai's response triggers (1.0.85), a part of [Duels]: the watches Ai left, the hits waiting for it, a phase change held
 * for its answer, and the marks of who is acting. [Duels.act] checks the person's moves against them; [Duels] forwards
 * every member under its own name. Not core's `DuelTriggers`, which is the arithmetic this reads.
 */
class DuelAiWatch(private val d: Duels) {
    private companion object {
        const val LATE = "Moves were taken back since you were asked, so the table is not the one you read. Move nothing now: say what you would do, and move when you are next asked to."
    }

    /** Ai's watches: its private plan for what it would answer. Never in the log, the record or the network. */
    var watches by mutableStateOf<List<Watch>>(emptyList())
    private var nextWatch = 1
    /** Watches that fired and wait for Ai: the page cues it with them as soon as it is free. */
    var fired by mutableStateOf<List<com.kaiharimoto.mastertool.core.duel.ai.Hit>>(emptyList())
    /** A phase change held while Ai decides whether to respond before it: a phase_leave watch fired. */
    var held by mutableStateOf<Duels.Held?>(null)
    /** Ai is answering a trigger: the person's moves wait for it, unless they say Don't wait. */
    var aiAnswering by mutableStateOf(false)
    /** The seat Ai watches as, set by the page while Ai sits at the table; null otherwise. */
    var watcher: Int? = null
    /** A cue given while Ai was still answering, kept for when it is free (1.0.85; before, it was dropped). */
    var queuedCue by mutableStateOf<Pair<String, String>?>(null)
    var releasing = false
    /** Ai is playing its moves out (duel_act, a combo it runs, a move into the past): never the person's moves (1.0.85). */
    var aiActing = false

    /** The engine making Ai's moves while it acts, when it is the app's own search (E.3b): stamped on them. */
    var aiEngine: String? = null
    /**
     * Ends Ai's answer to the duel on the table, a cue's or a watch's, or the search's, set by the app: no other duel, nor a
     * table put back, gets a late move of it.
     */
    var endAnswer: (() -> Unit)? = null
    /** The same of the search's alone. */
    var endSearch: (() -> Unit)? = null

    /** An answer of Ai's under way: which it is, and whether it was handed the move, rather than asked something in words. */
    class Answering(val run: Int, val handed: Boolean)

    /** Ai's answer under way, wherever it was asked, set by the app; null while it is at none. */
    var answering: (() -> Answering?)? = null

    /** The answer that Undo or Redo came under: asked in the person's words, it goes on, and moves nothing. */
    private var late: Int? = null
    /** Stops Ai's answer, set by the page: Don't wait means Ai's late answer never lands (1.0.85). */
    var stopAi: (() -> Unit)? = null

    /**
     * The one way what Ai's seat cannot see is told to it: [sees] is read off the table and handed back only once the [line]
     * that says it looked is in this duel's log and in its file. Null, and why it is told nothing, otherwise.
     */
    suspend fun <T : Any> looks(line: String, seat: Int, sees: (DuelState) -> T): Pair<T?, String> {
        // The line would be the replay's, and a match of Ai's takes none.
        if (d.replay != null) return null to "A replay is open on the table; the person must close it first."
        if (d.spectating) return null to LiveMatch.ON_THE_TABLE
        if (d.network.role != null) return null to "This table is two people's: you look at nobody's cards there."
        val was = d.game ?: return null to "There is no duel on the table."
        val acted = aiActing
        aiActing = true
        val made = try { d.act(listOf(DuelAction.Note(line, seat)), seat, peek = true) } finally { aiActing = acted }
        fun stands() = d.game?.let { it.header.id == was.header.id && it.cursor > was.cursor } == true
        val now = d.game
        if (!made || now == null || !stands()) return null to "That you looked could not be written in the log, so you are told nothing: ${d.problem ?: "the table refused it"}"
        if (!d.saveNow(now)) return null to "That you looked could not be kept in the duel's file, so you are told nothing."
        // The table may have ended, or its last move been taken back, while the file was written.
        if (!stands()) return null to "The duel changed as you looked, so you are told nothing. Read the table again."
        return sees(was.state) to ""
    }

    fun watch(w: Watch): Watch {
        val kept = w.copy(id = nextWatch++)
        watches = watches + kept
        return kept
    }

    fun unwatch(id: Int?): Int {
        val before = watches.size
        watches = if (id == null) emptyList() else watches.filter { it.id != id }
        return before - watches.size
    }

    fun nextWatchId(): Int = nextWatch

    /** Ai's watches as of now: a turn's watch is gone with its turn. */
    fun liveWatches(): List<Watch> {
        val turn = d.game?.state?.turn ?: return emptyList()
        val alive = DuelTriggers.alive(watches, turn)
        if (alive.size != watches.size) watches = alive
        return alive
    }

    /** The seat Ai's watches were left for: they are forgotten only when Ai changes seats, not each time the page opens. */
    var watchSeat: Int? = null
    /** Moves were taken back under Ai's read mark (an undo that kept the talk after it): its next cue says so. */
    var aiTookBack = false

    /**
     * The table was put back by Undo or Redo, and the person has not moved on it since: nobody is cued on it (B1160). Cued at
     * once, the app's turn was played again under the person's hand, and Undo could never go back past it.
     */
    var putBack by mutableStateOf(false)
        private set

    /** Undo or Redo put the table back: whatever Ai's seat was at for the table before it ends, and it waits for the person. */
    fun tablePutBack() {
        val under = answering?.invoke()
        if (under?.handed == true) {
            // Cut short, the move is still owed: its turn is asked for again once the person has moved.
            endAnswer?.invoke()
            d.aiAskedTurn = -1
        } else {
            // What the person asked in words is answered, and paid for once; its turn, where it has played it, is not owed.
            endSearch?.invoke()
            late = under?.run
        }
        // A cue kept for when Ai is free was for that table; words the person typed to it are still theirs to have answered.
        if (queuedCue?.second?.isBlank() == true) queuedCue = null
        putBack = true
    }

    /** Why Ai moves nothing now: it was asked at a table that the person has since put back. */
    fun lateMove(actions: List<DuelAction>): String? {
        val run = late ?: return null
        val moves = actions.any { !it.social && it !is DuelAction.OpeningRoll && it !is DuelAction.GoFirst }
        return LATE.takeIf { aiActing && aiEngine == null && moves && answering?.invoke()?.run == run }
    }

    /** The duel read from its file with moves taken back stands as Undo left it. */
    fun readBack() { putBack = d.game?.canRedo == true }

    /** The person asked Ai's seat to go on from the table as it stands: the turn begun there is asked for. */
    fun goOn() {
        if (!putBack) return
        putBack = false
        d.game?.let { d.aiAskedTurn = it.state.turn }
    }

    /**
     * The person moved on [before]. A turn of Ai's begun, or moves of its made, in what they took back are owed again; where
     * all of it was put back by Redo, nothing is.
     */
    fun personMoved(before: DuelGame) {
        if (!putBack) return
        putBack = false
        val gone = before.entries.drop(before.cursor)
        if (d.aiAskedTurn > before.state.turn || gone.any { it.by?.byAi == true }) d.aiAskedTurn = -1
    }

    /** Everything about Ai's answers let go: a new duel, a what-if, a replay, the network, another seat for Ai. */
    fun forgetTriggers(clearWatches: Boolean) {
        if (clearWatches) watches = emptyList()
        fired = emptyList()
        held = null
        aiAnswering = false
    }

    /**
     * Another duel comes to the table: Ai's answer to the last one ends with it (B447), but for the answer that deals the new
     * one ([byAi]); a cue kept for it is dropped, and no turn of the new duel has been asked for (B448).
     */
    fun otherDuel(byAi: Boolean = false) {
        if (!byAi) endAnswer?.invoke()
        forgetTriggers(clearWatches = true)
        queuedCue = null
        putBack = false
        d.aiAskedTurn = -1
    }

    /** Whether the person's table moves wait on Ai now. */
    val waitingOnAi: Boolean get() = aiAnswering || held != null || fired.isNotEmpty()

    fun summonsThisTurn(): (Int) -> Int {
        val n by lazy { d.game?.let { DuelTriggers.summonsThisTurn(it, d.catalog) } }
        return { seat -> n?.getOrNull(seat) ?: 0 }
    }

    fun fire(hits: List<com.kaiharimoto.mastertool.core.duel.ai.Hit>): List<Watch> {
        if (hits.isEmpty()) return emptyList()
        val gone = hits.filter { it.watch.once }.map { it.watch }
        if (gone.isNotEmpty()) watches = watches.filter { w -> gone.none { it.id == w.id } }
        fired = fired + hits
        return gone
    }

    /**
     * The phase change held for Ai, made now: Ai has answered, or the person will not wait. Only onto the table it was
     * held against — if Ai responded (the log moved, a chain is open), the person moves the phase on again themselves
     * once the chain is done; on a replay, the past or the network it is let go (1.0.85, the red team).
     */
    fun releaseHeld() {
        val h = held ?: return
        held = null
        val g = d.game ?: return
        if (d.replayer.replay != null || d.network.role != null) return
        // Ai's words are not a response; a table move of its is.
        val moved = g.cursor < h.cursor || g.played.drop(h.cursor).any { !it.action.social }
        if (moved || g.state.chain.isNotEmpty()) {
            d.problem = "Ai responded — move the phase on again once the chain is done."
            // The opening stops here too: made again at once it would wake Ai a second time for the same step.
            d.opener.autoTurn = null
            return
        }
        releasing = true
        d.opener.autoActing = h.auto
        val wasAi = aiActing
        aiActing = false
        try { d.act(h.actions, h.seat) } finally { releasing = false; d.opener.autoActing = false; aiActing = wasAi }
        d.opener.resumeTurn()
    }

    /**
     * The held phase change taken back (Undo): the once-watches it spent stand again, and Ai is not asked, or asked no more,
     * about a change nobody makes.
     */
    fun dropHeld() {
        val h = held ?: return
        held = null
        fired = emptyList()
        if (aiAnswering) stopAi?.invoke()
        aiAnswering = false
        if (h.spent.isNotEmpty()) watches = watches + h.spent.filter { w -> watches.none { it.id == w.id } }
    }

    /** The person goes on without Ai's answer: Ai is stopped, so a late answer never lands on a table moved on. */
    fun dontWait() {
        if (aiAnswering) stopAi?.invoke()
        aiAnswering = false
        fired = emptyList()
        releaseHeld()
        d.opener.resumeTurn()
    }
}

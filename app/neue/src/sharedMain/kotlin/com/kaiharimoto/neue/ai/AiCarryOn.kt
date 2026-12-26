package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.operator.ChannelThread
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Crews that keep going (`docs/operator/REDTEAM.md` G1; IMPROVEMENTS #1, #12, #14): when a profiled crew's root ends an
 * answer with budget left, the supervisor ([CrewCarryOn], the app's code) cues it again while its plan or its profile's
 * parts are open, or when it ran out of rounds mid-work — bounded by the budget, a no-change stop and a cap on cues. The cue
 * is the app's turn ([CrewCarryOn.BY]), never the person's words.
 */

/**
 * Null when the supervisor cued [runSession]'s root to carry on (its run then goes on); else why the crew's run ends, which
 * its log keeps ([com.kaiharimoto.mastertool.core.ai.crew.CrewEntry.why]).
 */
internal fun AiState.carryOn(runSession: String): String? {
    val engine = crews.budgeted(runSession) ?: return CrewCarryOn.DONE
    val s = session?.takeIf { it.id == runSession } ?: return "its conversation was no longer the one in the panel"
    val profile = crews.profileOf(runSession)?.sanitised() ?: return CrewCarryOn.DONE
    val next = CrewCarryOn.next(
        parts = profile.parts,
        plan = todos,
        outOfSteps = cutShort,
        budgetLeft = !engine.ended && engine.limited == null,
        stopped = stopping,
        failed = problem != null,
        changes = workDone(s),
        memo = carryMemos[runSession] ?: CrewCarryOn.Memo(),
    )
    return when (next) {
        is CrewCarryOn.Next.End -> {
            carryMemos.remove(runSession)
            next.why?.let { why ->
                DiagnosticLog.event("crew $runSession: $why")
                h.operator.tell(OperatorInbox.NOTICE, "crew $runSession: $why", listOf("crew:$runSession"))
            }
            // Why it ended, kept in the crew's log (G1): its caller lets the run end with it.
            next.reason
        }
        is CrewCarryOn.Next.Cue -> {
            carryMemos[runSession] = next.memo
            DiagnosticLog.event("crew $runSession: the supervisor cued its root to carry on (cue ${next.memo.cues})")
            scope.launch {
                // A moment after the answer lands, so it is read before the next turn; nothing is cued past a Stop meanwhile.
                delay(CUE_DELAY_MS)
                val still = !running && session?.id == runSession && crews.budgeted(runSession) != null
                if (!still) crews.rootDone(runSession, "the supervisor's cue found the crew stopped or another conversation open")
                else if (sendTurn(next.words, CrewCarryOn.BY) == null) crews.rootDone(runSession, "the supervisor's cue could not be sent")
            }
            null
        }
    }
}

/**
 * The changes that landed in a conversation so far, counted by code (S5, G1): its own writes that went through, and its
 * crew's writes not undone. What the governor's and the supervisor's no-change stops compare. Never agents started or ended
 * (the review of S5, finding 5): a spawn that only looks would otherwise count as progress for ever.
 */
internal fun AiState.workDone(s: AiSession): Long {
    val writes = runCatching { crews.reviews.of(s.id).count { it.state != CrewWrite.UNDONE } }.getOrDefault(0)
    return ChannelThread.writes(s.turns).toLong() + writes
}

/**
 * The changes kept in a conversation: its crew's writes kept, and nothing else (the second review, L9) — what the channel's
 * no-change stop asks to rise. A write still waiting overnight for kai's Keep is not one yet, so the supervisor's cues read
 * [workDone] instead: counting only kept writes would stop every overnight crew after three cues.
 */
internal fun AiState.keptWork(s: AiSession): Long =
    runCatching { crews.reviews.of(s.id).count { it.state == CrewWrite.KEPT }.toLong() }.getOrDefault(0L)

/**
 * Whether [conversation] stands in the middle of an answer: its last turn is words or results nobody answered yet, or calls
 * nobody ran. Null for one that is not kept.
 */
internal fun AiState.rootCutOff(conversation: String): Boolean? {
    val last = (session?.takeIf { it.id == conversation } ?: files.loadSession(conversation))?.turns?.lastOrNull() ?: return null
    // A scheduled run's brief is answered by nobody there: its agent's report is all that comes (B476).
    if (last.by == Schedules.BY) return false
    return last.role != Role.ASSISTANT || last.toolUses.isNotEmpty()
}

/**
 * A crew taken up again after the app closed under it (G1, REDTEAM R2): its root's own answer was cut off too. When its
 * conversation is the panel's and the panel is idle, and its profile goes on by itself, the supervisor cues the root to carry
 * on; otherwise Claude is told, and the root waits for the conversation to be opened.
 */
internal fun AiState.resumeRoot(conversation: String) {
    val profile = crews.profileOf(conversation)?.sanitised() ?: return
    if (!profile.resume) return
    val s = session?.takeIf { it.id == conversation }
    if (rootCutOff(conversation) != true) return
    if (s == null || running) {
        h.operator.tell(OperatorInbox.NOTICE, "swarm $conversation's root was cut off when the app closed: open its conversation in the panel to carry it on", listOf("crew:$conversation"))
        return
    }
    scope.launch {
        delay(CUE_DELAY_MS)
        if (!running && session?.id == conversation) {
            sendTurn(CrewCarryOn.lead("The app closed while you were answering, and your swarm was taken up again: carry on where you were."), CrewCarryOn.BY)
        }
    }
}

private const val CUE_DELAY_MS = 1_500L

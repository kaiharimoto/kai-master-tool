package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.CrewEngine
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.operator.ChannelThread
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.ai.OperatorWords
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
    val left = !engine.ended && engine.limited == null
    if (problem != null && CrewCarryOn.waitsOut(profile, passes, stopping, left)) {
        val inRow = crews.waitsInRow.merge(runSession, 1, Int::plus) ?: 1
        if (inRow > crews.waitsMost) return ends(runSession, CrewCarryOn.Next.End(CrewCarryOn.SILENT, CrewCarryOn.SILENT))
        DiagnosticLog.event("crew $runSession: its provider is busy or out of reach; the root is cued again in ${crews.waitMs / 60_000} minutes (wait $inRow)")
        waitsOut(runSession, engine, s.connection)
        return null
    }
    val writes = profile.tiers.write != TierPrefs.OFF
    val next = CrewCarryOn.next(
        parts = profile.parts,
        plan = todos,
        outOfSteps = cutShort,
        budgetLeft = left,
        stopped = stopping,
        failed = problem != null,
        changes = workDone(s),
        memo = carryMemos[runSession] ?: CrewCarryOn.Memo(),
        writes = writes,
        // One started for a question, that only looks, is over with its answer, as a lesson's own is: only a night's goes on.
        timed = profile.budget.kind != RunBudget.NONE && (writes || !profile.asksNearEnd),
    )
    return when {
        // Done, or given up on: what the person wrote meanwhile is still this run's to answer, and at that answer's end it is asked
        // again, by the same count of cues (B1302).
        next is CrewCarryOn.Next.End && (next.why != null || next.reason == CrewCarryOn.DONE) && (queued.isNotEmpty() || inFlight.isNotEmpty()) -> {
            looks(runSession) { crews.rootDone(runSession, ends(runSession, next)) }
            null
        }
        // Why it ended, kept in the crew's log (G1): its caller lets the run end with it.
        next is CrewCarryOn.Next.End -> ends(runSession, next)
        else -> {
            next as CrewCarryOn.Next.Cue
            looks(runSession) { there ->
                if (!there) crews.rootDone(runSession, "the supervisor's cue found the crew stopped or another conversation open")
                else if (cued(runSession, next.words)) {
                    carryMemos[runSession] = next.memo
                    DiagnosticLog.event("crew $runSession: the supervisor cued its root to carry on (cue ${next.memo.cues})")
                } else crews.rootDone(runSession, "the supervisor's cue could not be sent")
            }
            null
        }
    }
}

/**
 * [conversation]'s root cued again once its provider had [time] to come back, and its conversation is in the panel, for a wait is long
 * and another may be opened meanwhile. What the person writes there is answered at once, and that answer's end decides anew. Over
 * before that at a Stop, where its crew is forgotten, where its budget is spent, and where its connection [on] is gone.
 */
private fun AiState.waitsOut(conversation: String, engine: CrewEngine, on: String?, time: Long = crews.waitMs) {
    val look = Any()
    val until = System.currentTimeMillis() + time
    crews.looks[conversation] = look
    crews.waits[conversation] = until
    scope.launch {
        var waited = 0L
        // not ambient: one wait for a provider, of an unattended run; it ends with its cue, its budget, its connection or a Stop.
        while (true) {
            val step = minOf(CUE_DELAY_MS, crews.waitMs)
            delay(step)
            waited += step
            if (crews.looks[conversation] !== look) return@launch
            when {
                // Forgotten with everything else: there is no run to go on with, nor one to end.
                engine.ended -> return@launch crews.letsLook(conversation)
                engine.limited != null -> return@launch crews.rootDone(conversation, CrewCarryOn.SPENT)
                on != null && prefs.connections.none { it.id == on } -> return@launch crews.rootDone(conversation, CrewCarryOn.UNREACHED)
            }
            val due = waited >= time || System.currentTimeMillis() >= until
            if (due && session?.id == conversation && !running) break
        }
        crews.waits.remove(conversation)
        looks(conversation) { there ->
            if (!there) waitsOut(conversation, engine, on, time = 0)
            else if (cued(conversation, CrewCarryOn.WAITED)) DiagnosticLog.event("crew $conversation: the supervisor cued its root after the wait")
            else crews.rootDone(conversation, "the supervisor's cue could not be sent")
        }
    }
}

/** The reason a run ends for, said to Claude where the supervisor gave it up. */
private fun AiState.ends(runSession: String, end: CrewCarryOn.Next.End): String {
    end.why?.let { why ->
        DiagnosticLog.event("crew $runSession: $why")
        h.operator.tell(OperatorInbox.NOTICE, "crew $runSession: $why", listOf("crew:$runSession"))
    }
    return end.reason
}

/**
 * Looks a moment after the answer lands, so that it is read before the next turn, whether [conversation]'s root is idle, and does
 * [then] once it is, told whether it is still the panel's. An answer begun meanwhile is looked at as it ends, and this look lets go
 * (B1301), as it does at a Stop. A summary under way is waited for, and so is the answer to a turn of Claude's just written.
 */
private fun AiState.looks(conversation: String, then: (Boolean) -> Unit) {
    val look = Any()
    crews.looks[conversation] = look
    scope.launch {
        var waited = 0
        // not ambient: one look while an answer or its cue is awaited; it ends with the first of them, or at a Stop.
        while (true) {
            delay(CUE_DELAY_MS)
            if (crews.looks[conversation] !== look) return@launch
            val s = session?.takeIf { it.id == conversation } ?: break
            if (running) continue
            val claudes = s.turns.lastOrNull()?.let { it.role == Role.USER && it.by == OperatorWords.BY } == true
            if (!claudes || waited++ >= CLAUDES_TURN) break
        }
        crews.looks.remove(conversation, look)
        if (crews.budgeted(conversation) != null) then(session?.id == conversation)
    }
}

/** [words] sent to [conversation]'s root, and its answer begun. On another connection than the one in use they would begin another conversation. */
private fun AiState.cued(conversation: String, words: String): Boolean =
    session?.let { it.id == conversation && it.connection == prefs.connection?.id } == true && sendTurn(words, CrewCarryOn.BY) != null && running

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
    // One that waits for its provider is cued by its wait.
    if (conversation in crews.waits || rootCutOff(conversation) != true) return
    val waits = {
        h.operator.tell(OperatorInbox.NOTICE, "swarm $conversation's root was cut off when the app closed: open its conversation in the panel to carry it on", listOf("crew:$conversation"))
    }
    // An answer or a summary under way there is somebody at work: no look waits through it.
    if (session?.id != conversation || running) {
        waits()
        return
    }
    looks(conversation) { there ->
        val words = CrewCarryOn.lead("The app closed while you were answering, and your swarm was taken up again: carry on where you were.")
        if (!there || rootCutOff(conversation) == true && !cued(conversation, words)) waits()
    }
}

private const val CUE_DELAY_MS = 1_500L

/** How often a turn of Claude's that nobody answers is waited for. */
private const val CLAUDES_TURN = 10

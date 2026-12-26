package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.chessy.SlashCommand
import com.kaiharimoto.mastertool.core.ai.vision.PictureFit
import com.kaiharimoto.neue.Note

// Messages queued while Ai works (kai, 2026-12: "queue messages while the ai works without interrupting like how claude
// currently works"). The composer's Enter and Send queue while a run is under way; the run reads the queue at its next
// step (`AgentLoop`'s inbox: with the next tool results on an API, through stdin on Claude Code), and what is left when the
// answer lands is sent as the next message. Stop gives every queued message back to the box. The state is `AiState.queued`
// and `AiState.inFlight` (what a run took and has not shown yet).

/** A message the person sent while Ai worked: its words and pictures, waiting in order. */
class QueuedMessage(val id: Long, val text: String, val pictures: List<Attachment> = emptyList(), val at: Long = System.currentTimeMillis()) {
    /** Read mid-run, or only sent when the answer lands: a message with pictures waits (no wire takes them with results). */
    val midRun: Boolean get() = pictures.isEmpty()
}

/**
 * The composer's Enter and Send (2026-12): sent at once when Ai is idle, else queued — never dropped and never an
 * interruption. A command (`/chessy`…) is the app's, at once, either way.
 */
fun AiState.submit(text: String) {
    val words = text.trim()
    val pictures = attached
    if (running && pictures.isEmpty()) SlashCommand.parse(words)?.let {
        command(it)
        return
    }
    if (!running) {
        send(text)
        return
    }
    if (words.isEmpty() && pictures.isEmpty()) return
    queued = queued + QueuedMessage(++queuedIds, words, pictures)
    draft = ""
    attached = emptyList()
    // On the disk as it is queued: the app may be ended before Ai reads it (B1273).
    keepUnsent()
    focusTick++
}

/** A queued message back into the box to edit (its words after whatever is typed, its pictures beside), off the queue. */
fun AiState.editQueued(id: Long) {
    val m = queued.firstOrNull { it.id == id } ?: return
    queued = queued.filter { it.id != id }
    draft = listOf(draft.trim(), m.text).filter { it.isNotEmpty() }.joinToString("\n")
    attachAll(m.pictures)
    keepUnsent()
    focusTick++
}

/** A queued message taken off the queue, unsent. */
fun AiState.removeQueued(id: Long) {
    queued = queued.filter { it.id != id }
    keepUnsent()
}

/**
 * What the run of [sessionId] reads now (its inbox): the queued messages from the front that may be read mid-run — up to
 * the first with pictures, which waits with everything after it, so the order holds. Kept in [AiState.inFlight] until the
 * run shows them ([delivered]). Nothing for a run whose conversation is no longer on screen. No file is touched here.
 */
internal fun AiState.takeQueued(sessionId: String): List<Queued> {
    if (session?.id != sessionId) return emptyList()
    val q = queued.takeWhile { it.midRun }
    if (q.isEmpty()) return emptyList()
    queued = queued.drop(q.size)
    inFlight.addLast(q)
    return q.map { Queued(it.text) }
}

/** A run showed a batch it took as the person's turn: it is in the conversation now, no longer in flight. */
internal fun AiState.delivered() {
    inFlight.removeFirstOrNull()
}

/** What a run took and never showed, back at the front of the queue, in order. */
private fun AiState.reclaim() {
    if (inFlight.isEmpty()) return
    queued = inFlight.flatten() + queued
    inFlight.clear()
}

/** Stop, or a run that failed (2026-12): every queued message back into the box, in order, as Claude Code does. */
internal fun AiState.queueToBox() {
    reclaim()
    val q = queued
    if (q.isEmpty()) return
    queued = emptyList()
    draft = (listOf(draft.trim()) + q.map { it.text }).filter { it.isNotEmpty() }.joinToString("\n\n")
    attachAll(q.flatMap { it.pictures })
    focusTick++
}

/** [pictures] beside the box's own, every one kept; past what one message takes, a note says how many to take out. */
private fun AiState.attachAll(pictures: List<Attachment>) {
    if (pictures.isEmpty()) return
    attached = attached + pictures
    if (attached.size > PictureFit.MOST) {
        h.neue.note = Note("${attached.size} pictures are in the box; a message takes ${PictureFit.MOST}. Take ${attached.size - PictureFit.MOST} out before sending")
    }
}

/**
 * The answer has landed (2026-12): what is still queued goes as the next message — the messages from the front, as many
 * as one message's pictures allow (at least one); the rest wait for that answer. A message that could not be sent (no
 * connection) goes back into the box; one that was sent is never also put back.
 */
internal fun AiState.sendQueuedNext() {
    reclaim()
    val q = queued
    if (q.isEmpty() || running) return
    var pictures = 0
    val batch = q.takeWhile { m -> (pictures + m.pictures.size <= PictureFit.MOST || pictures == 0).also { if (it) pictures += m.pictures.size } }
        .ifEmpty { q.take(1) }
    queued = q.drop(batch.size)
    val before = draft to attached
    val turnsBefore = session?.turns?.size
    attached = batch.flatMap { it.pictures }
    sendingQueued = true
    try {
        send(batch.joinToString("\n\n") { it.text })
    } finally {
        sendingQueued = false
    }
    val committed = session?.turns?.size != turnsBefore
    // What was being typed meanwhile stays in the box (send clears it only when it sends).
    draft = before.first
    attached = before.second
    // Not sent at all (no connection, nothing written): back to the box, never lost. Written but not answered: it is in
    // the conversation, and the person sees why below it.
    if (!committed) {
        queued = batch + queued
        queueToBox()
    } else if (!running) {
        queueToBox()
    }
}

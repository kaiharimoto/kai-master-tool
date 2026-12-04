package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.vision.PictureFit

// Messages queued while Ai works (kai, 2026-12: "queue messages while the ai works without interrupting like how claude
// currently works"). The composer's Enter and Send queue while a run is under way; the run reads the queue at its next
// step (`AgentLoop`'s inbox: with the next tool results on an API, through stdin on Claude Code), and what is left when the
// answer lands is sent as the next message. Stop gives every queued message back to the box. The state is `AiState.queued`.

/** A message the person sent while Ai worked: its words and pictures, waiting in order. */
class QueuedMessage(val id: Long, val text: String, val pictures: List<Attachment> = emptyList())

/**
 * The composer's Enter and Send (2026-12): sent at once when Ai is idle, else queued — never dropped and never an
 * interruption. A command (`/chessy`…) is the app's at once either way.
 */
fun AiState.submit(text: String) {
    if (!running) {
        send(text)
        return
    }
    val words = text.trim()
    val pictures = attached
    if (words.isEmpty() && pictures.isEmpty()) return
    if (pictures.isEmpty() && com.kaiharimoto.mastertool.core.ai.chessy.SlashCommand.parse(words) != null) {
        send(text)
        return
    }
    queued = queued + QueuedMessage(++queuedIds, words, pictures)
    draft = ""
    attached = emptyList()
    focusTick++
}

/** A queued message back into the box to edit (its words after whatever is typed, its pictures beside), off the queue. */
fun AiState.editQueued(id: Long) {
    val m = queued.firstOrNull { it.id == id } ?: return
    queued = queued.filter { it.id != id }
    draft = listOf(draft.trim(), m.text).filter { it.isNotEmpty() }.joinToString("\n")
    attached = (attached + m.pictures).take(PictureFit.MOST)
    focusTick++
}

/** A queued message taken off the queue, unsent. */
fun AiState.removeQueued(id: Long) {
    queued = queued.filter { it.id != id }
}

/**
 * What the run of [sessionId] reads now (its inbox): every queued message, taken, its pictures filed under the
 * conversation and their bytes put in for the wire. Nothing for a run whose conversation is no longer on screen.
 */
internal fun AiState.takeQueued(sessionId: String): List<Queued> {
    if (session?.id != sessionId) return emptyList()
    val q = queued
    if (q.isEmpty()) return emptyList()
    queued = emptyList()
    return q.map { m ->
        val images = m.pictures.map { files.putImage(sessionId, it.bytes, it.mime, it.width, it.height) }
        val hydrated = if (images.isEmpty()) emptyList() else files.hydrate(listOf(ChatTurn(Role.USER, images))).single().parts.filterIsInstance<Part.Image>()
        Queued(m.text, hydrated)
    }
}

/** Stop, or a run that failed (2026-12): every queued message back into the box, in order, as Claude Code does. */
internal fun AiState.queueToBox() {
    val q = queued
    if (q.isEmpty()) return
    queued = emptyList()
    draft = (listOf(draft.trim()) + q.map { it.text }).filter { it.isNotEmpty() }.joinToString("\n\n")
    attached = (attached + q.flatMap { it.pictures }).take(PictureFit.MOST)
    focusTick++
}

/** The answer has landed (2026-12): what is still queued goes as the next message, all of it as one. */
internal fun AiState.sendQueuedNext() {
    val q = queued
    if (q.isEmpty() || running) return
    queued = emptyList()
    val before = draft to attached
    attached = q.flatMap { it.pictures }.take(PictureFit.MOST)
    send(q.joinToString("\n\n") { it.text })
    // What was being typed meanwhile stays in the box (send clears it only when it sent).
    if (running) {
        draft = before.first
        attached = before.second
    } else {
        // Not sent (no connection): back into the box, never lost.
        attached = before.second
        queued = q
        queueToBox()
    }
}

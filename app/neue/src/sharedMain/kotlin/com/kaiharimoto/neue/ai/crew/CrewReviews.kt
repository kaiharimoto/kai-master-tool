package com.kaiharimoto.neue.ai.crew

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiState
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * The crew-wide review in the app (O.4c): each write an agent made to what it claimed, recorded with its undo as it was
 * made (`<data>/ai/crews/<conversation>/wrote.json`, this device's), offered for Keep or Undo by task, kept as it stands
 * when the conversation's next crew begins.
 */
class CrewReviews(private val ai: AiState) {
    private val lock = Mutex()

    /** Bumped on every change: the review's dialog and the tray read it. */
    var revision by mutableIntStateOf(0)
        private set

    /** What a write by [tool] on [resource] changes, as the review keeps it: the file and its kind, or null (not reviewed). */
    fun target(tool: String, resource: String): Pair<String, String>? {
        val kind = resource.substringBefore(':')
        val id = resource.substringAfter(':', "")
        return when {
            kind == "guide" -> AiMemory.path(MemoryKind.GUIDE, id) to CrewWrite.MEMORY
            kind == "web" -> AiMemory.path(MemoryKind.WEB, id) to CrewWrite.MEMORY
            kind == "playbook" -> PlaybookPaths.of(id) to CrewWrite.PLAYBOOK
            kind == "brain" && tool == "code_propose" -> CodePaths.manifest(id) to CrewWrite.FILE
            else -> null
        }
    }

    /** The texts of [resources]' files now: taken before a write, to compare after. */
    fun snapshot(tool: String, resources: List<String>): Map<String, String?> =
        resources.mapNotNull { r -> target(tool, r)?.first?.let { r to ai.files.read(it) } }.toMap()

    /** After [tool] by [agent] wrote: each of [before]'s files compared, and what changed kept for the review. */
    suspend fun wrote(agent: CrewRun, tool: String, words: String, before: Map<String, String?>) = lock.withLock {
        val path = CrewReview.path(agent.crew)
        var all = CrewReview.read(ai.files.read(path))
        before.forEach { (resource, was) ->
            val (file, kind) = target(tool, resource) ?: return@forEach
            val now = ai.files.read(file)
            val base = CrewWrite((all.maxOfOrNull { it.n } ?: 0) + 1, agent.task, agent.role.name, tool, resource, words.take(300), System.currentTimeMillis(), file, kind)
            val w = when (kind) {
                CrewWrite.MEMORY -> CrewReview.memory(base, was, now)
                CrewWrite.PLAYBOOK -> {
                    val deck = resource.substringAfter(':')
                    CrewReview.playbook(base, PlaybookCodec.read(was, deck), PlaybookCodec.read(now, deck))
                }
                else -> CrewReview.file(base, was, now)
            }
            if (w != null) all = all + w
        }
        ai.files.write(path, CrewReview.write(all))
        revision++
    }

    fun of(conversation: String): List<CrewWrite> = CrewReview.read(ai.files.read(CrewReview.path(conversation)))

    fun waiting(conversation: String): Int = of(conversation).count { it.pending }

    suspend fun keep(conversation: String, n: Int) = decide(conversation, n, CrewWrite.KEPT, "")

    /** Undoes write [n]: its own change taken back, or why not (what changed since is never written over). */
    suspend fun undo(conversation: String, n: Int): String? = lock.withLock {
        val all = CrewReview.read(ai.files.read(CrewReview.path(conversation)))
        val w = all.firstOrNull { it.n == n && it.pending } ?: return@withLock "That write is decided already."
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        if (all.any { it.pending && it.path == w.path && it.n > n }) return@withLock "A later write to the same place waits: decide it first."
        val now = ai.files.read(w.path)
        val refused: String? = when (w.kind) {
            CrewWrite.MEMORY -> {
                val next = CrewReview.undoMemory(w, now)
                if (next == null) ai.files.file(w.path).delete() else ai.files.write(w.path, next)
                null
            }
            CrewWrite.PLAYBOOK -> {
                val deck = w.resource.substringAfter(':')
                val book = PlaybookCodec.read(now, deck) ?: return@withLock "The playbook could not be read; nothing was undone."
                CrewReview.undoPlaybook(w, book).fold({ AiLearn(ai.h, ai).save(it); null }, { it.message })
            }
            else -> CrewReview.undoFile(w, now).fold({ t -> if (t == null) ai.files.file(w.path).delete() else ai.files.write(w.path, t); null }, { it.message })
        }
        if (refused == null) {
            ai.files.write(CrewReview.path(conversation), CrewReview.write(CrewReview.decide(all, n, CrewWrite.UNDONE)))
            revision++
        }
        refused
    }

    private suspend fun decide(conversation: String, n: Int, state: String, why: String) = lock.withLock {
        val path = CrewReview.path(conversation)
        ai.files.write(path, CrewReview.write(CrewReview.decide(CrewReview.read(ai.files.read(path)), n, state, why)))
        revision++
    }

    /** The conversation's next crew begins: what still waits is kept as it stands, and said so. */
    fun settle(conversation: String) {
        val path = CrewReview.path(conversation)
        val all = CrewReview.read(ai.files.read(path))
        if (all.any { it.pending }) {
            ai.files.write(path, CrewReview.write(CrewReview.settle(all)))
            revision++
        }
    }
}

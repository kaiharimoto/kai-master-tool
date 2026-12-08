package com.kaiharimoto.neue.ai.crew

import kotlinx.serialization.json.Json
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.ListSerializer
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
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
import com.kaiharimoto.neue.ai.AiCodeTools
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiState

/**
 * The crew-wide review in the app (O.4c): each write an agent made to what it claimed, recorded with its undo as it was
 * made (`<data>/ai/crews/<conversation>/wrote.json`, this device's), offered for Keep or Undo by task, kept as it stands
 * when the conversation's next crew begins.
 */
class CrewReviews(private val ai: AiState) {
    /** One lock for the review's files: their reads and writes are short, and settle takes it from a plain call. */
    private val lock = Any()

    /** Bumped on every change: the review's dialog and the tray read it. */
    var revision by mutableIntStateOf(0)
        private set

    /** What a write by [tool] on [resource] changes, as the review keeps it: the file and its kind, or null (not reviewed). */
    fun target(tool: String, resource: String): Pair<String, String>? {
        val kind = resource.substringBefore(':')
        val id = resource.substringAfter(':', "")
        return when {
            kind == "guide" -> AiMemory.path(MemoryKind.GUIDE, id) to CrewWrite.MEMORY
            kind == "notes" -> AiMemory.path(MemoryKind.DECK, id) to CrewWrite.MEMORY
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
    fun wrote(agent: CrewRun, tool: String, words: String, before: Map<String, String?>) = synchronized(lock) {
        val path = CrewReview.path(agent.crew)
        var all = CrewReview.read(ai.files.read(path))
        before.forEach { (resource, was) ->
            val (file, kind) = target(tool, resource) ?: return@forEach
            val now = ai.files.read(file)
            val base = CrewWrite(
                (all.maxOfOrNull { it.n } ?: 0) + 1, agent.task, agent.role.name, tool, resource, words.take(300), System.currentTimeMillis(), file, kind,
                outside = outsideOf(agent.crew, agent.task),
            )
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

    // ---- O.4d: what each task read from outside -------------------------------------------------------------------

    private val taintJson = Json { ignoreUnknownKeys = true }

    /** The record's key that says this desk watched the conversation from its start ([begunHere]). */
    private val DESK = "@desk"
    private val taintSer = MapSerializer(String.serializer(), ListSerializer(String.serializer()))

    private fun taintPath(conversation: String) = "${CrewLog.FOLDER}/${AiMemory.safeId(conversation)}/outside.json"

    /**
     * The file's reading: its map (none when there is no file), or null when it is there and cannot be read — unknown, so
     * read as tainted (the review of G2, C(c)), never as nothing read.
     */
    private fun read(conversation: String): Map<String, List<String>>? {
        val text = runCatching { ai.files.read(taintPath(conversation)) }.getOrElse { return null } ?: return emptyMap()
        return runCatching { taintJson.decodeFromString(taintSer, text) }.getOrNull()
    }

    /**
     * What [task] read from outside the app so far, or nothing. Unknown is tainted (the review of G2, C): an unreadable record
     * reads as such for every task; and the root of a conversation this desk did not watch from its start — begun on another
     * device, before this build, or arrived by sync — reads as such too, since what it read elsewhere was never written here.
     */
    fun outsideOf(conversation: String, task: String): List<String> {
        val all = read(conversation) ?: return listOf(Taint.UNREADABLE)
        val mine = all[task].orEmpty()
        return if (task == CrewEntry.ROOT && DESK !in all) Taint.add(mine, listOf(Taint.NOT_WATCHED)) else mine
    }

    /** [conversation] was begun on this desk: its root's outside reads are all written here from now ([outsideOf]). */
    fun begunHere(conversation: String) = synchronized(lock) {
        val all = read(conversation) ?: return@synchronized
        if (DESK in all) return@synchronized
        ai.files.write(taintPath(conversation), taintJson.encodeToString(taintSer, all + (DESK to emptyList())))
    }

    /**
     * [to] carries a summary of [from] (Start fresh, `carriedFrom`): what [from]'s root had read from outside is [to]'s root's
     * too, unknown included (the review of G2, C(b)).
     */
    fun carry(from: String, to: String) {
        taint(to, CrewEntry.ROOT, outsideOf(from, CrewEntry.ROOT))
    }

    /** [conversation]'s file arrived from another device: what was read there is not known here (the review of G2, C(a)). */
    fun arrived(conversation: String) {
        taint(conversation, CrewEntry.ROOT, listOf(Taint.ARRIVED))
    }

    /** [task] read [sources] from outside: every write it makes from now waits for the person's Keep. */
    fun taint(conversation: String, task: String, sources: List<String>) = synchronized(lock) {
        if (sources.isEmpty()) return@synchronized
        // An unreadable record is left as it is: everything in it reads as tainted ([outsideOf]); a fresh map would forget it.
        val all = read(conversation) ?: return@synchronized
        ai.files.write(taintPath(conversation), taintJson.encodeToString(taintSer, all + (task to Taint.add(all[task].orEmpty(), sources))))
        runCatching { onTaint?.invoke(conversation, sources) }
    }

    /**
     * Told of every outside read as it is recorded (the on-path review): Heavy Swarm puts it on the unit's draft at once, so
     * a unit the app stopped mid-run carries its taint on — never only at its end.
     */
    @Volatile var onTaint: ((conversation: String, sources: List<String>) -> Unit)? = null

    /** [task] read the reports of [read] (its own agents): their outside sources are its too, unknown included. */
    fun inherit(conversation: String, task: String, read: List<String>) {
        taint(conversation, task, read.flatMap { outsideOf(conversation, it) })
    }

    /** [task] read a deck's knowledge: the sources of every tainted write still waiting in this conversation are its too. */
    fun launder(conversation: String, task: String) {
        val waiting = of(conversation).filter { it.pending && it.tainted && it.task != task }
        taint(conversation, task, waiting.flatMap { it.outside })
    }

    fun of(conversation: String): List<CrewWrite> = CrewReview.read(ai.files.read(CrewReview.path(conversation)))

    fun waiting(conversation: String): Int = of(conversation).count { it.pending }

    /** Write [n] kept; [why] is who kept it and on what, when it was not the person's own hand (K6: Claude's, with its proofs). */
    fun keep(conversation: String, n: Int, why: String = "") = decide(conversation, n, CrewWrite.KEPT, why)

    /** Undoes write [n]: its own change taken back, or why not (what changed since is never written over). */
    fun undo(conversation: String, n: Int): String? = synchronized(lock) {
        val all = CrewReview.read(ai.files.read(CrewReview.path(conversation)))
        val w = all.firstOrNull { it.n == n && it.pending } ?: return@synchronized "That write is decided already."
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        if (all.any { it.pending && it.path == w.path && it.n > n }) return@synchronized "A later write to the same place waits: decide it first."
        val now = ai.files.read(w.path)
        val refused: String? = when (w.kind) {
            CrewWrite.MEMORY -> {
                val next = CrewReview.undoMemory(w, now)
                if (next == null) ai.files.file(w.path).delete() else ai.files.write(w.path, next)
                null
            }
            CrewWrite.PLAYBOOK -> {
                val deck = w.resource.substringAfter(':')
                val book = PlaybookCodec.read(now, deck) ?: return@synchronized "The playbook could not be read; nothing was undone."
                CrewReview.undoPlaybook(w, book).fold({ AiLearn(ai.h, ai).save(it); null }, { it.message })
            }
            else -> CrewReview.undoFile(w, now).fold({ t ->
                if (t == null) ai.files.file(w.path).delete() else ai.files.write(w.path, t)
                // The code library's manifest put back: numbers of a package no longer in use go stale (W.4d; the red team).
                if (w.resource.startsWith("brain:")) AiCodeTools.restale(ai, w.resource.substringAfter(':'))
                null
            }, { it.message })
        }
        if (refused == null) {
            ai.files.write(CrewReview.path(conversation), CrewReview.write(CrewReview.decide(all, n, CrewWrite.UNDONE)))
            revision++
        }
        refused
    }

    private fun decide(conversation: String, n: Int, state: String, why: String) = synchronized(lock) {
        val path = CrewReview.path(conversation)
        ai.files.write(path, CrewReview.write(CrewReview.decide(CrewReview.read(ai.files.read(path)), n, state, why)))
        revision++
    }

    /** The conversation's next crew begins: what still waits is kept as it stands, and said so. */
    fun settle(conversation: String) = synchronized(lock) {
        val path = CrewReview.path(conversation)
        val all = CrewReview.read(ai.files.read(path))
        if (all.any { it.pending }) {
            ai.files.write(path, CrewReview.write(CrewReview.settle(all)))
            revision++
        }
    }
}

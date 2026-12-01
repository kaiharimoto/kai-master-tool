package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * The crew-wide review (Phase O, O.4c; `O.md` §14.12): each write a crew's agents made to what they claimed, with its undo,
 * kept as it was made; grouped by task beside its report; **Keep** or **Undo** each. A write waits until the person
 * decides, or until the conversation's next crew run, which keeps what was not undone. The keep-rate is counted per role.
 */
@Serializable
data class CrewWrite(
    val n: Int,
    val task: String,
    val role: String,
    val tool: String,
    /** The claimed resource it wrote: `guide:<deck>`, `playbook:<deck>`, `web:<id>`, `brain:<deck>`. */
    val resource: String,
    /** In words, for the review. */
    val words: String,
    val at: Long,
    /** The file under `<data>/ai/` it changed. */
    val path: String,
    val kind: String,
    /** [MEMORY]: entries added and removed. */
    val added: List<String> = emptyList(),
    val removed: List<String> = emptyList(),
    /** [PLAYBOOK]: each entry changed, as JSON before and after (null: not there). */
    val entries: List<EntryChange> = emptyList(),
    /** [FILE]: the whole file before and after. */
    val before: String? = null,
    val after: String? = null,
    val state: String = PENDING,
    val why: String = "",
    /** O.4d: what its task read from outside before it wrote; such a write waits for the person's Keep, whatever else happens. */
    val outside: List<String> = emptyList(),
) {
    @Serializable
    data class EntryChange(val id: String, val before: String? = null, val after: String? = null)

    val pending: Boolean get() = state == PENDING
    val tainted: Boolean get() = outside.isNotEmpty()

    companion object {
        const val MEMORY = "memory"
        const val PLAYBOOK = "playbook"
        const val FILE = "file"

        const val PENDING = "pending"
        const val KEPT = "kept"
        const val UNDONE = "undone"
    }
}

object CrewReview {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun path(conversation: String) = "${CrewLog.FOLDER}/${AiMemory.safeId(conversation)}/wrote.json"

    fun read(text: String?): List<CrewWrite> =
        if (text.isNullOrBlank()) emptyList() else runCatching { json.decodeFromString(ListSerializer(CrewWrite.serializer()), text) }.getOrDefault(emptyList())

    fun write(all: List<CrewWrite>): String = json.encodeToString(ListSerializer(CrewWrite.serializer()), all)

    /** A memory file's write: its entries added and removed, or null when nothing changed. */
    fun memory(base: CrewWrite, before: String?, after: String?): CrewWrite? {
        val c = MemoryReview.diff(mapOf(base.path to before), mapOf(base.path to after)).firstOrNull() ?: return null
        if (c.added.isEmpty() && c.removed.isEmpty()) return null
        return base.copy(kind = CrewWrite.MEMORY, added = c.added, removed = c.removed)
    }

    /** A playbook's write: each entry whose words changed, by id; null when none did. */
    fun playbook(base: CrewWrite, before: Playbook?, after: Playbook?): CrewWrite? {
        fun enc(p: Play) = json.encodeToString(Play.serializer(), p)
        val b = before?.entries.orEmpty().associate { it.id to enc(it) }
        val a = after?.entries.orEmpty().associate { it.id to enc(it) }
        val changed = (b.keys + a.keys).filter { b[it] != a[it] }.map { CrewWrite.EntryChange(it, b[it], a[it]) }
        return if (changed.isEmpty()) null else base.copy(kind = CrewWrite.PLAYBOOK, entries = changed)
    }

    /** A whole file's write (the code library's manifest); null when it did not change. */
    fun file(base: CrewWrite, before: String?, after: String?): CrewWrite? =
        if (before == after) null else base.copy(kind = CrewWrite.FILE, before = before, after = after)

    /** What undoing [w] makes of a memory file [now]: what it added gone, what it removed back — nothing else touched. */
    fun undoMemory(w: CrewWrite, now: String?): String? = MemoryReview.revert(now, MemoryChange(w.path, w.added, w.removed))

    /**
     * What undoing [w] makes of the playbook [now], or why not: each entry put back as it was before, only if it still
     * reads as the write left it — an entry changed since is never written over (all or nothing).
     */
    fun undoPlaybook(w: CrewWrite, now: Playbook): Result<Playbook> {
        fun enc(p: Play) = json.encodeToString(Play.serializer(), p)
        val byId = now.entries.associateBy { it.id }
        w.entries.firstOrNull { c -> byId[c.id]?.let(::enc) != c.after }?.let { c ->
            return Result.failure(IllegalStateException("${c.id} changed since this write: undo it by hand, or keep it."))
        }
        var entries = now.entries
        w.entries.forEach { c ->
            val was = c.before?.let { json.decodeFromString(Play.serializer(), it) }
            entries = when {
                was == null -> entries.filter { it.id != c.id }
                c.after == null -> entries + was
                else -> entries.map { if (it.id == c.id) was else it }
            }
        }
        return Result.success(now.copy(entries = entries))
    }

    /** What undoing [w] makes of a whole file [now], or why not: only while it is still what the write left. */
    fun undoFile(w: CrewWrite, now: String?): Result<String?> =
        if (now != w.after) Result.failure(IllegalStateException("${w.path} changed since this write: keep it, or change it by hand.")) else Result.success(w.before)

    /** [all] with [n] decided. */
    fun decide(all: List<CrewWrite>, n: Int, state: String, why: String = ""): List<CrewWrite> =
        all.map { if (it.n == n && it.pending) it.copy(state = state, why = why) else it }

    /**
     * The conversation's next crew run began: what still waits is kept as it is, and said so — **except a write whose task
     * read outside the app (O.4d), which waits for the person's own Keep however many runs begin**.
     */
    fun settle(all: List<CrewWrite>): List<CrewWrite> =
        all.map { if (it.pending && !it.tainted) it.copy(state = CrewWrite.KEPT, why = "kept: the next run began") else it }

    /** Per role: kept and decided (kept + undone), for the keep-rate. Waiting writes are not counted. */
    fun keepRate(all: List<CrewWrite>): Map<String, Pair<Int, Int>> =
        all.filter { !it.pending }.groupBy { it.role }.mapValues { (_, ws) -> ws.count { it.state == CrewWrite.KEPT } to ws.size }

    /** The review grouped by task, in the order the tasks wrote. */
    fun byTask(all: List<CrewWrite>): Map<String, List<CrewWrite>> = all.groupBy { it.task }
}

package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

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
    /** The resource it wrote: `guide:<deck>`, `playbook:<deck>`, `web:<id>`, `brain:<deck>`, `deck:<id>` (its guide book). */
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
    /** [PLAYBOOK]: each entry changed, as JSON before and after (null: not there). [BOOK]: each chapter, and each part of its front. */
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
        /** A deck's guide book, chapter by chapter. */
        const val BOOK = "book"

        const val PENDING = "pending"
        const val KEPT = "kept"
        const val UNDONE = "undone"
    }
}

object CrewReview {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun path(conversation: String) = "${CrewLog.FOLDER}/${AiMemory.safeId(conversation)}/wrote.json"

    /** What says that [conversation] was deleted, beside the writes of it that wait ([left]). */
    fun deleted(conversation: String) = "${CrewLog.FOLDER}/${AiMemory.safeId(conversation)}/deleted.json"

    fun read(text: String?): List<CrewWrite> =
        if (text.isNullOrBlank()) emptyList() else runCatching { json.decodeFromString(ListSerializer(CrewWrite.serializer()), text) }.getOrDefault(emptyList())

    /** [read], telling a record that does not read (null) from an empty one. */
    fun readable(text: String?): List<CrewWrite>? =
        if (text.isNullOrBlank()) emptyList() else runCatching { json.decodeFromString(ListSerializer(CrewWrite.serializer()), text) }.getOrNull()

    /**
     * What stays of the record [text] once its conversation is deleted: the writes that read outside and wait for the person's
     * Keep, which stand in Ai's knowledge still; null when there is none. One that does not read stays as it is.
     */
    fun left(text: String?): String? {
        val all = readable(text) ?: return text
        return all.filter { it.pending && it.tainted }.takeIf { it.isNotEmpty() }?.let(::write)
    }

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

    /** An entry of a [CrewWrite.BOOK] that is no chapter: a part of the book's front ("@bigIdea"), its chapters' order, or the book itself. */
    private const val FRONT = "@"
    private const val ORDER = "@chapters"
    private const val WHOLE = "@book"

    /** Stamps of every write, which say nothing of what it wrote. */
    private val STAMPS = setOf("chapters", "updatedAt", "notesHash")

    private fun words(c: GuideBook.Chapter): String = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), c)

    /** The book's front, part by part: everything but its chapters and the stamps. */
    private fun front(b: GuideBook?): Map<String, String> =
        if (b == null) emptyMap()
        else GuideBook.json.encodeToJsonElement(GuideBook.serializer(), b).jsonObject.filterKeys { it !in STAMPS }.entries.associate { (k, v) -> FRONT + k to v.toString() }

    private fun ids(of: List<String>): String = JsonArray(of.map(::JsonPrimitive)).toString()

    private fun listed(text: String?): List<String> = text?.let { t -> (Json.parseToJsonElement(t) as JsonArray).map { it.jsonPrimitive.content } }.orEmpty()

    /**
     * A guide book's write: each chapter whose words changed, by its id, each part of the front that did, and the chapters'
     * order where the list of them is another; null when nothing did. A book that cannot be read is kept whole ([file]).
     */
    fun book(base: CrewWrite, before: String?, after: String?): CrewWrite? {
        if (before == after) return null
        val was = GuideBook.read(before)?.withIds()
        val now = GuideBook.read(after)?.withIds()
        if (now == null || (was == null && !before.isNullOrBlank())) return file(base, before, after)
        val b = was?.chapters.orEmpty().associate { it.id to words(it) }
        val a = now.chapters.associate { it.id to words(it) }
        // An id that would read as a part of the front: the file is kept whole.
        if ((b.keys + a.keys).any { it.startsWith(FRONT) }) return file(base, before, after)
        val bf = front(was)
        val af = front(now)
        val changed = buildList {
            if (was == null) add(CrewWrite.EntryChange(WHOLE, null, "new"))
            (bf.keys + af.keys).filter { bf[it] != af[it] }.forEach { add(CrewWrite.EntryChange(it, bf[it], af[it])) }
            if (b.keys.toList() != a.keys.toList()) add(CrewWrite.EntryChange(ORDER, ids(b.keys.toList()), ids(a.keys.toList())))
            (b.keys + a.keys).filter { b[it] != a[it] }.forEach { add(CrewWrite.EntryChange(it, b[it], a[it])) }
        }
        return if (changed.isEmpty()) null else base.copy(kind = CrewWrite.BOOK, entries = changed)
    }

    /** Whether a later write [other] to the same file must be decided before [w]: a book's only where they changed one chapter or part. */
    fun after(w: CrewWrite, other: CrewWrite): Boolean {
        if (!other.pending || other.path != w.path || other.n <= w.n) return false
        if (w.kind != CrewWrite.BOOK || other.kind != CrewWrite.BOOK) return true
        val mine = w.entries.mapTo(HashSet()) { it.id } - ORDER
        return other.entries.any { it.id in mine }
    }

    /** What [w] changed of a book, for the review: its chapters by title. */
    fun chapters(w: CrewWrite): List<String> = w.entries.filter { !it.id.startsWith(FRONT) }.map { c ->
        val title = (c.after ?: c.before)?.let { t -> runCatching { GuideBook.json.decodeFromString(GuideBook.Chapter.serializer(), t).title }.getOrNull() } ?: c.id
        // The title is a model's word: quoted as one field, so it is never read as the app's.
        val said = OneLine.quoted(title)
        when {
            c.before == null -> "$said added"
            c.after == null -> "$said removed"
            else -> said
        }
    }

    private const val UNREADABLE = "The guide book could not be read; nothing was undone."

    /**
     * What undoing [w] makes of the guide book [now], or why not (null: no book was there before, and nothing else is in it
     * now): each chapter and part of the front put back as it was, only where it still reads as the write left it. Every other
     * chapter, and what a newer build keeps in the file, is left as it is. [at] stamps the change.
     */
    fun undoBook(w: CrewWrite, now: String?, at: Long): Result<String?> = runCatching { rebuilt(w, now, at) }.getOrElse { no(UNREADABLE) }

    private fun no(why: String): Result<String?> = Result.failure(IllegalStateException(why))

    private fun rebuilt(w: CrewWrite, now: String?, at: Long): Result<String?> {
        val root = now?.let { runCatching { Json.parseToJsonElement(it) }.getOrNull() } as? JsonObject ?: return no(UNREADABLE)
        val book = GuideBook.read(now)?.withIds() ?: return no(UNREADABLE)
        val raw = (root["chapters"] as? JsonArray).orEmpty()
        if (raw.size != book.chapters.size) return no(UNREADABLE)
        val changes = w.entries.filter { it.id != WHOLE && it.id != ORDER }
        val chapters = book.chapters.associate { it.id to words(it) }
        val front = front(book)
        changes.firstOrNull { c -> (if (c.id.startsWith(FRONT)) front[c.id] else chapters[c.id]) != c.after }?.let { c ->
            val what = if (c.id.startsWith(FRONT)) "The guide's front" else OneLine.quoted(book.chapters.firstOrNull { it.id == c.id }?.title ?: c.id)
            return no("$what changed since this write: undo it by hand, or keep it.")
        }
        val order = w.entries.firstOrNull { it.id == ORDER }
        val old = listed(order?.before)
        val new = listed(order?.after)
        // The chapters both lists hold, in the order this write gave them: a write that moved them is undone only while they stand so.
        val held = book.chapters.map { it.id }.filter { it in old && it in new }
        val back = old.filter { it in held }
        val moved = back != new.filter { it in held }
        if (moved && held != new.filter { it in held }) return no("The guide's chapters were put in another order since this write: undo it by hand, or keep it.")

        val out = ArrayList<Pair<String, JsonElement>>()
        val places = back.iterator()
        val byId = book.chapters.indices.associate { book.chapters[it].id to raw[it] }
        for (c in book.chapters) {
            val id = if (moved && c.id in held) places.next() else c.id
            out += id to byId.getValue(id)
        }
        for (c in changes.filter { !it.id.startsWith(FRONT) }) {
            val i = out.indexOfFirst { it.first == c.id }
            val was = c.before?.let { Json.parseToJsonElement(it) }
            when {
                was == null -> if (i >= 0) out.removeAt(i)
                i >= 0 -> out[i] = c.id to was
                else -> {
                    // After the nearest chapter that stood before it and still does.
                    val behind = old.take(old.indexOf(c.id).coerceAtLeast(0)).lastOrNull { o -> out.any { it.first == o } }
                    out.add(out.indexOfFirst { it.first == behind } + 1, c.id to was)
                }
            }
        }
        val fields = LinkedHashMap(root)
        val begun = w.entries.any { it.id == WHOLE }
        for (c in changes.filter { it.id.startsWith(FRONT) }) {
            val key = c.id.removePrefix(FRONT)
            when {
                c.before != null -> fields[key] = Json.parseToJsonElement(c.before)
                // A book others have written in since keeps the name it was begun under.
                begun && key == "title" -> Unit
                else -> fields.remove(key)
            }
        }
        if (begun && out.isEmpty() && fields.keys.all { it in STAMPS || it == "title" }) return Result.success(null)
        fields["chapters"] = JsonArray(out.map { it.second })
        fields["updatedAt"] = JsonPrimitive(maxOf(at, book.updatedAt + 1))
        val text = JsonObject(fields).toString()
        return if (GuideBook.read(text) == null) no(UNREADABLE) else Result.success(text)
    }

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

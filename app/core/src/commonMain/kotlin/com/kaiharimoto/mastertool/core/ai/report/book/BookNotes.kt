package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull

/**
 * The person's own marks in a reader's guide (Phase H, H.6): a block highlighted, a note written under it. Kept beside the
 * book as `guides/<deck>.notes.json` — synced and backed up with Ai's notes, deleted with the deck — and keyed by each
 * block's stable id ([GuideBook.withIds]), so a mark survives the book being rewritten around it. A mark whose block a
 * rewrite took out is never dropped: it waits in [orphans] until the person removes it.
 *
 * Ai reads the marks through [words] and never writes them. Private editorial decisions travel in the same file,
 * separately from marks. Only the local [write] codec includes them, never the general-purpose serializer.
 */
@Serializable
data class BookNotes(
    val version: Int = 1,
    val marks: List<Mark> = emptyList(),
    /**
     * What the file held that this build could not read as a mark, as it was (the red team, 2026-10): a mark a newer build
     * wrote in a shape this one does not know, or one a sync broke — or, when the file would not read at all, its whole text.
     * Kept and written back among the marks ([write]), never dropped: one bad mark once read as no marks, and the next mark
     * the person made wrote over the file. Never shown or read by Ai.
     */
    @Transient val unread: List<JsonElement> = emptyList(),
    @Transient val reviews: Map<String, ReviewRecord> = emptyMap(),
    @Transient val reviewScope: String = "",
    /** A newer or damaged decision must not count as reviewed or be overwritten during unrelated edits. */
    @Transient val unreadReviews: Map<String, JsonElement> = emptyMap(),
    @Transient private val preserved: Map<String, JsonElement> = emptyMap(),
) {
    /** A malformed container or scope is kept intact. Individual unknown records only block their own keys. */
    val reviewStorageReadable: Boolean get() = "reviews" !in preserved && "reviewScope" !in preserved

    /**
     * One block's mark: [highlight], a [note] in the person's words, and when it was last changed. The interactive book
     * (H.6) keeps here too what the person did with the block: a checklist's [ticks] by item, and a puzzle's hands they
     * graded themselves — [got] or [missed] — by hand.
     */
    @Serializable
    data class Mark(
        val block: String,
        val highlight: Boolean = false,
        val note: String = "",
        val at: Long = 0L,
        val ticks: List<Int> = emptyList(),
        val got: List<Int> = emptyList(),
        val missed: List<Int> = emptyList(),
        @Transient internal val extra: Map<String, JsonElement> = emptyMap(),
    ) {
        val empty: Boolean get() = !highlight && note.isBlank() && ticks.isEmpty() && got.isEmpty() && missed.isEmpty()

        /** How the person graded hand [hand]: true had it, false missed it, null not graded. */
        fun graded(hand: Int): Boolean? = when (hand) {
            in got -> true
            in missed -> false
            else -> null
        }
    }

    fun of(block: String): Mark? = marks.firstOrNull { it.block == block }

    /** [block] highlighted, or not. */
    fun highlight(block: String, on: Boolean, at: Long): BookNotes = put((of(block) ?: Mark(block)).copy(highlight = on, at = at))

    /** [block]'s note set to [text]; blank removes it. */
    fun note(block: String, text: String, at: Long): BookNotes = put((of(block) ?: Mark(block)).copy(note = text.trim().take(NOTE_MAX), at = at))

    /** [block]'s checklist item [item] ticked, or not. */
    fun tick(block: String, item: Int, on: Boolean, at: Long): BookNotes {
        val m = of(block) ?: Mark(block)
        return put(m.copy(ticks = (if (on) m.ticks + item else m.ticks - item).distinct().sorted(), at = at))
    }

    /** [block]'s puzzle hand [hand] graded by the person: had it ([got] true), missed it (false), or not graded (null). */
    fun grade(block: String, hand: Int, got: Boolean?, at: Long): BookNotes {
        val m = of(block) ?: Mark(block)
        return put(m.copy(got = (m.got - hand + listOfNotNull(hand.takeIf { got == true })).sorted(), missed = (m.missed - hand + listOfNotNull(hand.takeIf { got == false })).sorted(), at = at))
    }

    fun remove(block: String): BookNotes = copy(marks = marks.filterNot { it.block == block })

    private fun put(m: Mark): BookNotes = copy(marks = (marks.filterNot { it.block == m.block } + m).filterNot { it.empty })

    /** The marks whose block is no longer in [book]: a rewrite took it out. */
    fun orphans(book: GuideBook): List<Mark> {
        val ids = book.blockIds()
        return marks.filter { it.block !in ids }
    }

    /**
     * Whether a file made of [book], as it leaves the app, has a highlight or a note of the person's to leave out: what the
     * switch beside the exports is shown for. A mark on a part a rewrite took out is on no
     * file, and a stepper's frame goes with its stepper.
     */
    fun onExport(book: GuideBook): Boolean {
        val ids = book.blockIds()
        return marks.any { (it.highlight || it.note.isNotBlank()) && it.block.substringBefore("/frame/") in ids }
    }

    /**
     * What a guide saved as a file carries of the person's: their highlights and notes where they asked for them ([asked]), and
     * nothing else. What they ticked, and how they graded themselves, is not what the switch asks about.
     */
    fun forExport(asked: Boolean): BookNotes = if (!asked) BookNotes() else
        copy(marks = marks.map { it.copy(ticks = emptyList(), got = emptyList(), missed = emptyList()) }.filterNot { it.empty })

    companion object {
        /** The longest note kept: a margin, not a chapter. */
        const val NOTE_MAX = 2_000

        private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = false; prettyPrint = true }

        /** Where a deck's notes are kept, beside its book. */
        fun path(deckId: String): String = "guides/${AiMemory.safeId(deckId)}.notes.json"

        private val markFields = setOf("block", "highlight", "note", "at", "ticks", "got", "missed")

        /** The private notes file. Clearing the last mark still writes a complete review ledger. */
        fun write(n: BookNotes): String {
            val marks = n.marks.map {
                val known = JSON.encodeToJsonElement(Mark.serializer(), it) as JsonObject
                if (it.extra.isEmpty()) known else JsonObject(it.extra + known)
            } + n.unread
            val root = n.preserved.toMutableMap()
            root["version"] = JsonPrimitive(n.version)
            root["marks"] = JsonArray(marks)
            if (n.reviewStorageReadable) {
                require(n.reviews.keys.none { it in n.unreadReviews }) { "A saved review needs a newer app or recovery." }
                val entries = n.reviews.mapValues { JSON.encodeToJsonElement(ReviewRecord.serializer(), it.value) }
                root["reviews"] = JsonObject(entries + n.unreadReviews)
                root["reviewScope"] = JsonPrimitive(n.reviewScope)
            } else {
                require(n.reviews.isEmpty() && n.reviewScope.isEmpty()) { "The saved review ledger cannot be read." }
            }
            return JSON.encodeToString(JsonObject.serializer(), JsonObject(root))
        }

        /**
         * A file read forgivingly, a mark at a time (as Shootout's trials are): nothing is no marks; a mark that will not read
         * is kept apart in [unread], the others read; a file that will not read at all is kept whole there as its text.
         */
        fun read(text: String?): BookNotes {
            if (text.isNullOrBlank()) return BookNotes()
            val root = runCatching { JSON.parseToJsonElement(text) }.getOrNull() as? JsonObject
                ?: return BookNotes(unread = listOf(JsonPrimitive(text)))
            val version = (root["version"] as? JsonPrimitive)?.intOrNull ?: 1
            val raw = when (val m = root["marks"]) {
                null, is JsonNull -> emptyList()
                is JsonArray -> m.toList()
                else -> listOf(m)
            }
            val marks = ArrayList<Mark>()
            val unread = ArrayList<JsonElement>()
            for (e in raw) {
                val mark = runCatching { JSON.decodeFromJsonElement(Mark.serializer(), e) }.getOrNull()
                if (mark == null || e !is JsonObject) unread += e
                else marks += mark.copy(extra = e - markFields)
            }
            val other = root - setOf("version", "marks")
            val entries = root["reviews"]
            val scope = root["reviewScope"]
            if ((entries != null && entries !is JsonObject) || (scope != null && (scope !is JsonPrimitive || !scope.isString))) {
                return BookNotes(version, marks, unread, preserved = other)
            }
            val reviews = linkedMapOf<String, ReviewRecord>()
            val unknown = linkedMapOf<String, JsonElement>()
            for ((key, value) in (entries as? JsonObject).orEmpty()) {
                // Strict here. A newer field could change what a signature means, so retain the entire entry.
                val record = runCatching { Json.decodeFromJsonElement(ReviewRecord.serializer(), value) }.getOrNull()
                if (key.isBlank() || record == null || record.revision.isBlank() || record.at < 0L) unknown[key] = value
                else reviews[key] = record
            }
            return BookNotes(version, marks, unread, reviews, (scope as? JsonPrimitive)?.content.orEmpty(), unknown,
                preserved = other - setOf("reviews", "reviewScope"))
        }

        /**
         * The person's marks in words, as Ai reads them: each with where it is (chapter and section) and the start of the
         * block's words; [chapter] for one chapter's only. Empty when there are none.
         */
        fun words(notes: BookNotes, book: GuideBook, chapter: String? = null): String {
            val where = HashMap<String, String>()
            val what = HashMap<String, String>()
            val items = HashMap<String, Int>()
            book.chapters.forEach { c ->
                if (chapter != null && c.id != chapter) return@forEach
                c.sections.forEach { s ->
                    s.blocks.forEach { b ->
                        where[b.id] = "${c.title} › ${s.title}"
                        what[b.id] = (b as? Block.Text)?.text?.take(80)?.let { "“$it${if (it.length == 80) "…" else ""}”" } ?: b::class.simpleName.orEmpty().lowercase()
                        (b as? Block.Checklist)?.let { items[b.id] = it.items.size }
                    }
                }
            }
            val shown = notes.marks.filter { it.block in where }
            val lost = if (chapter == null) notes.orphans(book) else emptyList()
            if (shown.isEmpty() && lost.isEmpty()) return ""
            return buildString {
                append("The person's own marks in the reader (theirs alone: read them, never write them):")
                shown.forEach { m ->
                    append("\n- ").append(where.getValue(m.block)).append(", ").append(what.getValue(m.block)).append(":")
                    if (m.highlight) append(" highlighted.")
                    if (m.ticks.isNotEmpty()) append(" ticked ").append(m.ticks.size).append(items[m.block]?.let { " of $it" }.orEmpty()).append(".")
                    if (m.got.isNotEmpty() || m.missed.isNotEmpty()) {
                        append(" puzzle hands: had ").append(m.got.size).append(", missed ").append(m.missed.size)
                        if (m.missed.isNotEmpty()) append(" (hand ").append(m.missed.joinToString(", ") { (it + 1).toString() }).append(" missed: worth teaching again)")
                        append(".")
                    }
                    if (m.note.isNotBlank()) append(" Their note: ").append(m.note)
                }
                if (lost.isNotEmpty()) {
                    append("\n").append(lost.size).append(if (lost.size == 1) " mark is" else " marks are").append(" on parts a rewrite took out")
                    lost.filter { it.note.isNotBlank() }.forEach { append("\n- Their note: ").append(it.note) }
                }
            }
        }
    }
}

/** Every block id in the book. */
fun GuideBook.blockIds(): Set<String> = chapters.flatMap { c -> c.sections.flatMap { s -> s.blocks.map { it.id } } }.filter { it.isNotEmpty() }.toSet()

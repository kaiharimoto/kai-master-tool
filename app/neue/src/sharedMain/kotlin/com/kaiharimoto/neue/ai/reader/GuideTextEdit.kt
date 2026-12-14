package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookProse
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.BookLocks
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

/** Names a place across edits and reordering. A card's note follows its printed name within its block. */
internal data class GuidePlace(
    val chapter: String = "", val section: String = "", val block: String = "", val card: String = "",
    val style: Boolean = false, val hand: Int = -1, val methodology: Boolean = false,
)

internal data class GuideField(
    val key: String, val label: String, val value: String, val required: Boolean = false, val singleLine: Boolean = false,
)

internal data class GuideEdit(
    val place: GuidePlace,
    val title: String,
    val fields: List<GuideField>,
    // Resolved against the current file, never the indexes from when the editor opened.
    val path: List<String>,
    val subject: String = "",
    val newGuideTitle: String? = null,
) {
    fun compatible(other: GuideEdit?) = other != null && place == other.place && title == other.title &&
        subject == other.subject && fields.map { it.key } == other.fields.map { it.key }

    fun conflicts(latest: GuideEdit, draft: Map<String, String>): List<GuideField> =
        latest.fields.filterIndexed { i, now ->
            val was = fields[i].value
            val proposed = draft[now.key] ?: was
            now.value != was && proposed != was && now.value != proposed
        }
}

/** Only authored words are writable. Leave computed fields, card identities, quantities and layout to their own tools. */
internal fun GuideBook.editAt(place: GuidePlace): GuideEdit? {
    val path = mutableListOf<String>()
    fun edit(title: String, vararg fields: GuideField, subject: String = "") =
        GuideEdit(place, title, fields.toList(), path, subject)
    fun heading(text: String) = GuideField("title", "Title", text, required = true, singleLine = true)
    fun body(text: String) = GuideField("text", "Text", text, required = true)
    fun label(text: String) = GuideField("label", "Label (optional)", text, singleLine = true)
    if (place.methodology) return edit("Methodology", GuideField("methodology", "Public disclosure", methodology))
    if (place.style) return edit("Writing style", GuideField("writingStyle", "Voice and perspective", writingStyle))
    if (place.chapter.isBlank()) return edit(
        "Guide title", heading(title), GuideField("subtitle", "Subtitle", subtitle, singleLine = true),
        GuideField("bigIdea", "Main idea", bigIdea),
    )
    val ci = chapters.indexOfFirst { it.id == place.chapter }
    val chapter = chapters.getOrNull(ci) ?: return null
    if (GuideBook.isView(chapter)) return null
    path += listOf("chapters", ci.toString())
    if (place.section.isBlank()) return edit("Chapter", heading(chapter.title), GuideField("summary", "Summary", chapter.summary))
    val si = chapter.sections.indexOfFirst { it.id == place.section }
    val section = chapter.sections.getOrNull(si) ?: return null
    path += listOf("sections", si.toString())
    if (place.block.isBlank()) return edit("Section", heading(section.title))
    val bi = section.blocks.indices.singleOrNull { section.blocks[it].id == place.block } ?: return null
    path += listOf("blocks", bi.toString())
    return when (val b = section.blocks[bi]) {
        is Block.Text -> edit("Paragraph", body(b.text), label(b.label))
        is Block.Callout -> edit("Callout", body(b.text), subject = b.card)
        is Block.Lesson -> edit("Lesson", GuideField("maxim", "Main point", b.maxim, required = true), label(b.label), subject = b.card)
        is Block.Abstract -> edit("Overview", body(b.text))
        is Block.Caption -> edit("Caption", body(b.text))
        is Block.Note -> edit("Endnote", body(b.text), GuideField("source", "Source", b.source))
        is Block.Hands -> {
            val hand = b.hands.getOrNull(place.hand) ?: return null
            path += listOf("hands", place.hand.toString())
            edit(
                "Opening hand", GuideField("verdict", "Verdict", hand.verdict), GuideField("answer", "Answer", hand.answer),
                subject = hand.cards.joinToString(", "),
            )
        }
        is Block.CardNotes -> {
            val i = b.cards.indices.singleOrNull { b.cards[it].card == place.card } ?: return null
            path += listOf("cards", i.toString())
            edit("Card note", GuideField("note", b.cards[i].card, b.cards[i].note), subject = place.card)
        }
        is Block.Checklist, is Block.Objectives -> {
            val (name, items) = if (b is Block.Checklist) b.title to b.items else (b as Block.Objectives).let { it.title to it.items }
            val fields = listOf(GuideField("title", "Title", name, singleLine = true)) + items.mapIndexed { i, text ->
                GuideField("items.$i", "Item ${i + 1}", text, required = true)
            }
            GuideEdit(place, if (b is Block.Checklist) "Checklist" else "Objectives", fields, path)
        }
        is Block.Claim -> edit(
            "Claim", GuideField("claim", "Claim", b.claim, required = true), GuideField("mechanism", "How it works", b.mechanism),
            GuideField("evidence", "Evidence", b.evidence), GuideField("consequence", "What follows", b.consequence),
        )
        is Block.Choice -> edit(
            "Card choice", GuideField("why", "Why this card", b.why), GuideField("count", "Why this many", b.count), subject = b.card,
        )
        is Block.Term -> edit("Definition", GuideField("definition", b.term, b.definition, required = true), subject = b.term)
        is Block.Board -> edit("Board", GuideField("caption", "Caption", b.caption))
        is Block.Formula -> edit("Formula", GuideField("words", "Explanation", b.words))
        is Block.Line, is Block.Lanes -> {
            val line = if (b is Block.Line) b.line else (b as Block.Lanes).line
            path += "line"
            edit(
                if (b is Block.Line) "Line" else "Timeline",
                GuideField("name", "Name", line.name, required = true, singleLine = true),
                GuideField("note", "Note", line.note),
            )
        }
        is Block.Ledger -> {
            path += "side"
            edit("Matchup", GuideField("plan", "Plan", b.side.plan), GuideField("why", "Reason", b.side.why), subject = b.side.matchup)
        }
        else -> null
    }
}

private const val CHANGED = "This passage changed. Compare the saved text with your draft before saving."
private const val UNAVAILABLE = "This passage moved or was removed. Copy your draft and reopen the passage."

/** Modify the latest JSON in place by address. Unknown fields and block kinds must survive an older phone's edits. */
internal fun saveGuideText(files: AiFiles, deckId: String, base: GuideEdit, draft: Map<String, String>) =
    saveGuideEdits(files, deckId, mapOf(base to draft))

/** One verified write for the whole selection. A changed chapter invalidates the proposal even if the edited lines match. */
internal fun saveGuideEdits(
    files: AiFiles, deckId: String, edits: Map<GuideEdit, Map<String, String>>, chapter: GuideBook.Chapter? = null,
) {
    BookLocks.with(deckId) {
        val file = GuideBook.path(deckId)
        // A first-run style may precede chapter one. Never recreate a removed book or overwrite an unreadable file.
        val raw = files.read(file) ?: run {
            val seed = edits.keys.singleOrNull()?.takeIf { it.place.style }?.newGuideTitle
            check(seed != null && !files.file(file).exists()) { "The guide could not be read. Copy your draft and reopen the guide." }
            GuideBook.write(GuideBook(seed))
        }
        val book = checkNotNull(GuideBook.read(raw)) { "The saved guide could not be read. Update Neue before saving." }.withIds()
        if (chapter != null) {
            require(edits.keys.all { it.place.chapter == chapter.id })
            check(book.chapters.singleOrNull { it.id == chapter.id } == chapter) {
                "This chapter changed during the review. Run a new pass on the latest text."
            }
        }
        val format = Json(GuideBook.json) { prettyPrint = true }
        val original = format.parseToJsonElement(raw)
        val updated = edits.entries.fold(original) { node, (base, draft) -> patchGuideText(node, book, base, draft) }
        if (updated === original) return@with
        val result = format.encodeToString(JsonElement.serializer(), updated)
        val verified = checkNotNull(GuideBook.read(result)?.withIds())
        if (chapter != null) {
            val proposed = verified.chapters.single { it.id == chapter.id }
            val issues = BookProse.check(chapter, proposed)
            check(issues.isEmpty()) { issues.first() }
        }
        for ((base, draft) in edits) {
            val saved = verified.editAt(base.place)
            check(saved != null && base.fields.all { field ->
                val value = draft[field.key]
                value == null || value == field.value || saved.fields.any { it.key == field.key && it.value == value }
            }) { "The guide edit could not be verified. Copy your draft and reopen the guide." }
        }
        files.write(file, result)
    }
}

private fun patchGuideText(source: JsonElement, book: GuideBook, base: GuideEdit, draft: Map<String, String>): JsonElement {
    val current = checkNotNull(book.editAt(base.place)) { UNAVAILABLE }
    check(base.compatible(current)) { UNAVAILABLE }
    check(base.conflicts(current, draft).isEmpty()) { CHANGED }
    val changes = buildMap<String, JsonPrimitive> {
        for ((i, field) in base.fields.withIndex()) {
            val value = draft[field.key] ?: continue
            if (value == field.value || value == current.fields[i].value) continue
            require(!field.required || value.isNotBlank()) { "${field.label} cannot be empty." }
            if (base.place.style) require(value.length <= GuideBook.WRITING_STYLE_MAX) { "Shorten the writing style before saving." }
            put(field.key, JsonPrimitive(value))
        }
    }
    if (changes.isEmpty()) return source
    val path = current.path
    fun patch(node: JsonElement, depth: Int): JsonElement {
        if (node is JsonArray) {
            val index = path[depth].toInt()
            val children = node.toMutableList()
            children[index] = patch(children[index], depth + 1)
            return JsonArray(children)
        }
        val fields = node.jsonObject.toMutableMap()
        // Old guides can have implicit ids derived from their titles. A rename must keep their notes and links.
        val id = when (path.getOrNull(depth - 2)) {
            "chapters" -> base.place.chapter
            "sections" -> base.place.section
            "blocks" -> base.place.block
            else -> ""
        }
        if (id.isNotEmpty()) fields["id"] = JsonPrimitive(id)
        if (depth == path.size) {
            for ((key, value) in changes) {
                if (key.startsWith("items.")) {
                    val items = (fields.getValue("items") as JsonArray).toMutableList()
                    items[key.substringAfter('.').toInt()] = value
                    fields["items"] = JsonArray(items)
                } else fields[key] = value
            }
        } else {
            val key = path[depth]
            val child = fields.getValue(key)
            if (key == "blocks") check(child is JsonArray && child.all { it is JsonObject }) { UNAVAILABLE }
            fields[key] = patch(child, depth + 1)
        }
        if (depth == 0) fields["updatedAt"] = JsonPrimitive(maxOf(System.currentTimeMillis(), book.updatedAt + 1))
        return JsonObject(fields)
    }
    return patch(source, 0)
}

/** Apply only the reader marks changed by this action, keeping any other device's edits to the other blocks. */
internal fun saveGuideMarks(files: AiFiles, deckId: String, base: BookNotes, next: BookNotes) {
    BookLocks.with(deckId) {
        val file = BookNotes.path(deckId)
        val text = files.read(file)
        check(text != null || !files.file(file).exists()) { "Your notes could not be read. Try again." }
        val latest = BookNotes.read(text)
        check(latest.unread.none { it is JsonPrimitive }) { "Your saved notes could not be read. Check your original copies before editing." }
        val before = base.marks.associateBy { it.block }
        val after = next.marks.associateBy { it.block }
        val changed = (before.keys + after.keys).filterTo(mutableSetOf()) { before[it] != after[it] }
        if (changed.isEmpty()) return@with
        check(changed.all { latest.of(it) == before[it] || latest.of(it) == after[it] }) {
            "A mark on this passage changed. Check the latest note and try again."
        }
        val out = latest.copy(marks = latest.marks.filterNot { it.block in changed } + next.marks.filter { it.block in changed })
        files.write(file, BookNotes.write(out))
    }
}

package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.report.book.BookFreshness
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.swarmWritesOnDesk
import com.kaiharimoto.neue.ai.writing
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject

// An acknowledgement stays on this device. Only a review changes the synced book.
internal fun reminderPath(deckId: String) = "reader-notices/${AiMemory.safeId(deckId)}.txt"
internal fun reminderKey(print: String?, notesHash: String?) = "deck=${print.orEmpty()}\nnotes=${notesHash.orEmpty()}"

internal fun markGuideReviewed(files: AiFiles, deckId: String, chapter: GuideBook.Chapter, print: String) {
    require(print.isNotBlank() && chapter.written && !GuideBook.isView(chapter))
    BookLocks.with(deckId) {
        val path = GuideBook.path(deckId)
        val raw = checkNotNull(files.read(path)) { "Reopen the guide and try again." }
        val book = checkNotNull(GuideBook.read(raw)) { "This guide could not be read." }.withIds()
        val index = book.chapters.indices.singleOrNull { book.chapters[it].id == chapter.id }
        check(index != null && book.chapters[index] == chapter) { "This chapter changed. Check the latest text before marking it reviewed." }
        val json = Json(GuideBook.json) { prettyPrint = true }
        val root = json.parseToJsonElement(raw).jsonObject
        val chapters = root.getValue("chapters").jsonArray.toMutableList()
        // Keep unknown blocks and fields from newer devices. A deck check says nothing about teaching notes or roles.
        chapters[index] = JsonObject(chapters[index].jsonObject + ("deckPrint" to JsonPrimitive(print)))
        val result = JsonObject(root + mapOf(
            "chapters" to JsonArray(chapters),
            "updatedAt" to JsonPrimitive(maxOf(System.currentTimeMillis(), book.updatedAt + 1)),
        ))
        val text = json.encodeToString(JsonElement.serializer(), result)
        check(GuideBook.read(text)?.withIds()?.chapters?.getOrNull(index) == chapter.copy(deckPrint = print))
        files.write(path, text)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GuideReview(
    h: NeueHolders, deckId: String, book: GuideBook, status: BookFreshness.Status, at: Int, print: String?,
    dismissed: Boolean, toggleReminder: () -> Unit, showNumbers: Boolean, toggleNumbers: () -> Unit,
    jump: (String) -> Unit, pass: () -> Unit, write: () -> Unit, close: () -> Unit,
) {
    val ai = h.ai
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var feedback by remember { mutableStateOf<String?>(null) }
    val chapter = book.chapters.getOrNull(at)?.takeIf { it.written && !GuideBook.isView(it) }
    val needsCheck = status.olderDeck + status.olderNotes
    val onBuilder = deckId == h.builder.deckId
    val canWrite = onBuilder && ai.configured && !ai.writing
    val why = when {
        !onBuilder -> "Open this deck in the builder first"
        ai.writing -> "A guide update is in progress"
        else -> "Set up ${ai.name} first"
    }
    NuDialog(
        "Update guide", { if (!busy) close() },
        footer = { Action("Close", close, enabled = !busy) },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
            if (chapter != null) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label("Chapter ${(at + 1).toString().padStart(2, '0')}", quiet = true)
                    Words(chapter.title, medium = true)
                    when {
                        print.isNullOrBlank() -> Words("Open the deck to compare this chapter.", quiet = true)
                        chapter.id in status.olderDeck || chapter.deckPrint.isBlank() -> {
                            Words("After checking this chapter against the current deck, mark it reviewed. This keeps the text and all other chapters as they are.")
                            Action(if (busy) "Saving…" else "Mark reviewed", {
                                busy = true
                                scope.launch {
                                    val outcome = withContext(Dispatchers.IO) {
                                        runCatching {
                                            check(!swarmWritesOnDesk(ai, deckId)) { "Pause the campaign before reviewing this chapter." }
                                            markGuideReviewed(ai.files, deckId, chapter, print)
                                        }
                                    }
                                    busy = false
                                    ai.bookChanged()
                                    outcome.fold(
                                        onSuccess = { h.neue.note = Note("Chapter reviewed"); close() },
                                        onFailure = { feedback = it.message ?: "Could not save the review." },
                                    )
                                }
                            }, Modifier.flushStart(), primary = true, enabled = !busy && !ai.writing)
                        }
                        else -> Words("This chapter matches the current deck.", quiet = true)
                    }
                    feedback?.let { Words(it) }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Label("Writing", quiet = true)
                Words("Compare proposed edits to one chapter before applying them. A writing pass uses the guide’s writing style.")
                FlowRow(Modifier.fillMaxWidth()) {
                    Action("Writing pass", pass, Modifier.flushStart(), opens = true, enabled = !busy && !ai.writing)
                    Action("Update with ${ai.name}", write, opens = true, enabled = canWrite && !busy, reason = why)
                }
            }
            if (status.stale) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label("Changes to check", quiet = true)
                    if (status.olderDeck.isNotEmpty()) Words("The deck changed. Calculated odds are live. Check any numbers written into the text.")
                    if (status.frontOnOlderDeck) Words("The card roles on the cover use an earlier deck.")
                    if (status.olderNotes.isNotEmpty()) Words("Teaching notes changed. A deck review leaves those reminders in place.")
                    FlowRow(Modifier.fillMaxWidth()) {
                        Action(if (dismissed) "Show reminder" else "Dismiss reminder", toggleReminder, Modifier.flushStart(), enabled = !busy,
                            caption = "On this device until the deck or teaching notes change")
                        if (status.olderDeck.isNotEmpty()) Action(if (showNumbers) "Hide number notes" else "Flag older numbers", toggleNumbers, enabled = !busy)
                    }
                }
                if (needsCheck.isNotEmpty()) {
                    Column {
                        Label("Open a chapter to review it", Modifier.padding(bottom = 8.dp), quiet = true)
                        for ((i, ch) in book.chapters.withIndex()) {
                            if (ch.id in needsCheck) {
                                val reason = when {
                                    ch.id !in status.olderNotes -> "Deck"
                                    ch.id !in status.olderDeck -> "Notes"
                                    else -> "Deck and notes"
                                }
                                Action("${(i + 1).toString().padStart(2, '0')}   ${ch.title} · $reason", { jump(ch.id) },
                                    Modifier.flushStart(), enabled = !busy, goes = true)
                            }
                        }
                    }
                }
            }
        }
    }
}

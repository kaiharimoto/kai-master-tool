package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.swarmWritesOnDesk
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Proposals live only in the dialog. Closing or stopping the pass never changes a synced chapter. */
@Composable
internal fun ChapterWritingPass(
    h: NeueHolders, deckId: String, chapterId: String?, book: GuideBook?, close: () -> Unit,
) = key(deckId) {
    val ai = h.ai
    val scope = rememberCoroutineScope()
    val connection = ai.prefs.connection?.takeIf { ai.enabled }
    val chapters = remember(book) { book?.chapters.orEmpty().filter { GuideBook.kept(it) } }
    var selected by remember { mutableStateOf(chapterId) }
    var choosing by remember { mutableStateOf(false) }
    val chapter = chapters.firstOrNull { it.id == selected } ?: chapters.firstOrNull()
    val current = remember(book, chapter) { if (book != null && chapter != null) ChapterPass(deckId, book, chapter) else null }
    var direction by remember { mutableStateOf("") }
    var draft by remember { mutableStateOf<ChapterPass?>(null) }
    var changes by remember { mutableStateOf<List<PassChange>>(emptyList()) }
    var skipped by remember { mutableStateOf(emptySet<Int>()) }
    var batch by remember { mutableStateOf(0) }
    var saving by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }
    val included = changes.filter { it.line.number !in skipped }
    val reviewing = changes.isNotEmpty()
    val stale = reviewing && draft?.chapter != current?.chapter

    fun generate() {
        val pass = current ?: return
        if (batch != 0 || connection == null || pass.lines.isEmpty()) return
        draft = pass
        message = null
        batch = 1
        scope.launch {
            try {
                changes = withContext(Dispatchers.IO) {
                    ai.draftChapter(pass, direction, connection) { withContext(Dispatchers.Main) { batch = it } }
                }
                skipped = emptySet()
                if (changes.isEmpty()) message = "The assistant suggested no changes."
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                message = e.message ?: "The writing pass could not finish. Try again."
            } finally {
                batch = 0
            }
        }
    }

    fun applySelection() {
        val pass = draft ?: return
        if (saving || stale || included.isEmpty()) return
        saving = true
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    check(!swarmWritesOnDesk(ai, deckId)) { "Your desktop is updating this guide. Pause that campaign before applying edits." }
                    pass.apply(ai.files, included)
                }
            }
            saving = false
            ai.bookChanged()
            result.fold(
                onSuccess = { h.neue.note = Note("Saved changes to “${pass.chapter.title}”"); close() },
                onFailure = { message = it.message ?: "The guide could not be saved. Try again." },
            )
        }
    }

    key(choosing, batch > 0, reviewing) {
        NuDialog(
            title = when {
                choosing -> "Choose a chapter"
                reviewing -> "Review writing changes"
                else -> "Chapter writing pass"
            },
            width = if (reviewing) 900.dp else 560.dp,
            onDismiss = { if (!saving) close() },
            footer = {
                when {
                    choosing -> Action("Back", { choosing = false })
                    batch > 0 -> Action("Stop", close)
                    reviewing -> {
                        Action("Discard", close, enabled = !saving)
                        Action("Revise request", { changes = emptyList(); draft = null; message = null }, enabled = !saving)
                        Action(if (saving) "Saving…" else "Apply selected (${included.size})", ::applySelection,
                            primary = true, enabled = !saving && !stale && included.isNotEmpty())
                    }
                    else -> {
                        Action("Cancel", close)
                        Action("Draft changes", ::generate, primary = true, enabled = connection != null && !current?.lines.isNullOrEmpty())
                    }
                }
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                if (!choosing) message?.let { Words(it, medium = true) }
                when {
                    choosing -> Column {
                        for (item in chapters) {
                            Action(item.title, { selected = item.id; choosing = false; message = null },
                                Modifier.flushStart(), toggled = item.id == chapter?.id)
                        }
                    }
                    batch > 0 -> {
                        Words(draft?.chapter?.title.orEmpty(), medium = true)
                        Words("Drafting part $batch of ${draft?.batches?.size}…", quiet = true)
                    }
                    reviewing -> {
                        Words(draft?.chapter?.title.orEmpty(), medium = true)
                        if (stale) Words("The chapter changed elsewhere. Revise the request to use the latest text.")
                        else Words("Check the wording and facts. Only selected changes will be saved.", quiet = true)
                        for ((line, after) in changes) {
                            val number = line.number
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                Label("$number · ${line.label}", maxLines = 3)
                                CompareWording(line.field.value, after)
                                Toggle(number !in skipped, { skipped = if (it) skipped - number else skipped + number },
                                    name = "Include change $number", enabled = !saving)
                            }
                        }
                    }
                    current == null -> Words("The guide has no written chapters yet.")
                    else -> {
                        Column {
                            Label("Chapter", quiet = true)
                            Words(current.chapter.title, medium = true)
                            if (chapters.size > 1) Action("Change chapter", { choosing = true }, Modifier.flushStart())
                        }
                        Field(direction, { direction = it; message = null }, Modifier.fillMaxWidth(),
                            label = "Direction for this pass (optional)", placeholder = "Keep the reader on the player’s side")
                        when {
                            current.lines.isEmpty() -> Words("This chapter has no editable prose.")
                            connection == null -> Words("Set up a connection in Assistant to draft changes.")
                            else -> {
                                val model = connection.model.ifBlank { connection.label.ifBlank { connection.provider } }
                                val requests = if (current.batches.size == 1) "one request" else "${current.batches.size} requests"
                                Words("Send this chapter’s prose, the guide’s writing style and your direction to $model in $requests. Review every change before saving.", quiet = true)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CompareWording(before: String, after: String) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth >= 620.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                Column(Modifier.weight(1f)) { Label("Before", quiet = true); Words(before) }
                Column(Modifier.weight(1f)) { Label("After"); Words(after) }
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Label("Before", quiet = true)
                Words(before)
                Label("After")
                Words(after)
            }
        }
    }
}

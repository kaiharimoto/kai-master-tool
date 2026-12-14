package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.swarmWritesOnDesk
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The draft belongs to the open dialog. A refreshed book changes the comparison, never the editor's text. */
@Composable
internal fun GuideTextEditor(h: NeueHolders, deckId: String, book: GuideBook?, original: GuideEdit, close: () -> Unit) {
    val scope = rememberCoroutineScope()
    var base by remember { mutableStateOf(original) }
    val draft = remember { mutableStateMapOf<String, String>().apply { original.fields.forEach { put(it.key, it.value) } } }
    var busy by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf(false) }
    var feedback by remember { mutableStateOf<String?>(null) }
    val latest = remember(book, original) {
        if (book == null && original.newGuideTitle != null) original
        else book?.editAt(original.place)?.takeIf { original.compatible(it) }
    }
    LaunchedEffect(latest) {
        // Follow changes to fields the person has left alone, even if a different field is still being typed.
        if (latest != null) {
            base = base.copy(fields = base.fields.mapIndexed { i, old ->
                val now = latest.fields[i]
                if (draft[old.key] == old.value || draft[old.key] == now.value) {
                    draft[old.key] = now.value
                    now
                } else old
            })
        }
    }
    val conflicts = latest?.let { base.conflicts(it, draft) }.orEmpty()
    val dirty = base.fields.any { draft[it.key] != it.value }
    val missing = base.fields.firstOrNull { it.required && draft[it.key].isNullOrBlank() }
    val problem = when {
        latest == null -> "This passage moved or was removed. Copy your draft before closing."
        conflicts.isNotEmpty() -> "This text changed elsewhere. Compare both versions before saving."
        missing != null -> "${missing.label} cannot be empty."
        original.place.style && draft["writingStyle"].orEmpty().length > GuideBook.WRITING_STYLE_MAX ->
            "Shorten the style to ${GuideBook.WRITING_STYLE_MAX} characters."
        else -> null
    }
    fun cancel() {
        if (busy) return
        if (dirty) confirm = true else close()
    }
    fun save() {
        if (busy || !dirty || problem != null || confirm) return
        val changes = draft.toMap()
        busy = true
        scope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    check(!swarmWritesOnDesk(h.ai, deckId)) { "Your desk is updating this guide. Pause the campaign or edit on the desk." }
                    saveGuideText(h.ai.files, deckId, base, changes)
                }
            }
            busy = false
            // A competing write may have reached the file before the reader heard about it.
            h.ai.bookChanged()
            result.fold(
                onSuccess = { h.neue.note = Note("Guide saved"); close() },
                onFailure = { feedback = it.message ?: "Could not save the guide. Try again." },
            )
        }
    }
    NuDialog(
        title = "Edit ${original.title.lowercase()}",
        onDismiss = ::cancel,
        modifier = Modifier.onPreviewKeyEvent {
            val shortcut = (it.isCtrlPressed || it.isMetaPressed) && it.key == Key.S
            if (shortcut && it.type == KeyEventType.KeyDown) save()
            shortcut
        },
        footer = {
            if (confirm) {
                Action("Discard draft", close)
                Action("Keep editing", { confirm = false }, primary = true)
            } else {
                Action("Cancel", ::cancel, enabled = !busy)
                Action("Save", ::save, primary = true, enabled = !busy && dirty && problem == null, reason = problem)
            }
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
            if (original.place.methodology) {
                Words("This text appears in the published guide. Describe the pilot’s role, AI assistance, checks, open questions and a corrections link. Leave blank to omit it. Private review records stay separate.")
            }
            if (original.place.style) {
                Words("These instructions guide future drafts and writing passes for this guide. Existing chapters stay as written. Clear the field to use the default style.")
            }
            if (confirm) Words("Discard your unsaved changes?")
            if (busy) Words("Saving…")
            if (problem != null) Words(problem, medium = true)
            if (latest != null && conflicts.isNotEmpty()) {
                for (field in conflicts) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Label("Saved elsewhere · ${field.label}", maxLines = 2)
                        Words(field.value.ifBlank { "Empty" })
                        Row {
                            Action("Use saved", {
                                base = base.copy(fields = base.fields.map { if (it.key == field.key) field else it })
                                draft[field.key] = field.value
                                feedback = null
                            }, Modifier.flushStart())
                            Action("Keep draft", {
                                base = base.copy(fields = base.fields.map { if (it.key == field.key) field else it })
                                feedback = null
                            })
                        }
                    }
                }
            }
            if (latest == null || feedback != null || conflicts.isNotEmpty()) {
                Action("Copy draft", {
                    Platform.copy(base.fields.joinToString("\n\n") { draft[it.key].orEmpty() })
                    feedback = "Draft copied."
                }, Modifier.flushStart())
            }
            feedback?.let { Words(it) }
            if (!confirm && !busy) {
                for (field in base.fields) {
                    val update: (String) -> Unit = { draft[field.key] = it; feedback = null }
                    val area = Modifier.fillMaxWidth().semantics { contentDescription = field.label }
                    if (field.singleLine) {
                        Field(draft.getValue(field.key), update, area, label = field.label)
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            val style = original.place.style
                            Label(if (style) "${field.label} · ${draft.getValue(field.key).length}/${GuideBook.WRITING_STYLE_MAX}" else field.label, maxLines = 3)
                            BasicTextField(
                                value = draft.getValue(field.key),
                                onValueChange = update,
                                modifier = area.cursor(CursorMode.TEXT, singleLine = false),
                                minLines = if (style) 6 else 3, maxLines = 10,
                                decorationBox = { editor ->
                                    Box {
                                        if (style && draft.getValue(field.key).isEmpty()) {
                                            Words("For example, write in first person. Call the other player “my opponent” and use “you” when coaching the reader.", quiet = true)
                                        }
                                        editor()
                                    }
                                },
                                textStyle = NuType.text(LocalNuFonts.current).copy(color = Nu.colors.ink),
                                cursorBrush = SolidColor(Nu.colors.caret),
                                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                            )
                        }
                    }
                }
            }
        }
    }
}

package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.swarmWritesOnDesk
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

/** Change only the two cover fields, preserving concurrent chapter edits and fields added by newer clients. */
internal fun saveKeyTagline(files: AiFiles, deckId: String, original: KeyTagline, next: KeyTagline) {
    next.problem()?.let { throw IllegalArgumentException(it) }
    BookLocks.with(deckId) {
        val path = GuideBook.path(deckId)
        val text = checkNotNull(files.read(path)) { "The guide could not be read. Reopen it to try again." }
        val current = checkNotNull(GuideBook.read(text)) { "The saved guide could not be read. Reopen it to try again." }
        if (current.keyTagline != next) {
            check(current.keyTagline == original) { "The saved tagline changed. Reopen Key tagline to edit the latest version." }
            val format = GuideBook.json
            val fields = format.parseToJsonElement(text).jsonObject.toMutableMap()
            fields["keyTagline"] = format.encodeToJsonElement(KeyTagline.serializer(), next)
            fields["updatedAt"] = JsonPrimitive(maxOf(System.currentTimeMillis(), current.updatedAt + 1))
            files.write(path, Json(format) { prettyPrint = true }.encodeToString(JsonObject.serializer(), JsonObject(fields)))
        }
    }
}

/** Whether anything written here is not kept: in the template chosen, or in another one written in before it. */
internal fun taglineChanged(original: KeyTagline, template: String, drafts: Collection<KeyTagline>): Boolean =
    template != original.template || drafts.any { it != if (it.template == original.template) original else KeyTagline(template = it.template) }

@Composable
internal fun KeyTaglineEditor(ai: AiState, deckId: String, original: KeyTagline, facts: GuideFacts, close: () -> Unit) {
    var template by remember { mutableStateOf(original.template) }
    val drafts = remember { mutableStateMapOf(original.template to original) }
    val draft = drafts[template] ?: KeyTagline(template = template)
    val problem = draft.problem()
    val preview = remember(draft, facts) { draft.resolve(facts) }
    var saving by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun cancel() {
        if (saving) return
        if (taglineChanged(original, template, drafts.values)) confirm = true else close()
    }

    NuDialog(
        title = "Key tagline",
        onDismiss = ::cancel,
        footer = {
            if (confirm) {
                Action("Discard draft", close)
                Action("Keep editing", { confirm = false }, primary = true)
            } else {
                Action("Cancel", ::cancel, enabled = !saving)
                Action("Save", {
                    saving = true
                    scope.launch {
                        val result = withContext(Dispatchers.IO) {
                            runCatching {
                                check(!swarmWritesOnDesk(ai, deckId)) { "Your desk is updating this guide. Edit its tagline on the desk or pause that campaign." }
                                saveKeyTagline(ai.files, deckId, original, draft)
                            }
                        }
                        saving = false
                        result.fold(
                            onSuccess = { ai.bookChanged(); close() },
                            onFailure = { error = it.message ?: "The tagline could not be saved. Try again." },
                        )
                    }
                }, primary = true, enabled = !saving && problem == null, reason = problem)
            }
        },
    ) {
        if (saving) {
            Words("Saving…")
        } else if (confirm) {
            Words("Discard your unsaved changes?")
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                Column {
                    Label("Template")
                    KeyTagline.templates.forEach { (id, label) ->
                        Action(label, { template = id }, Modifier.flushStart(), toggled = template == id)
                    }
                }
                if (template == KeyTagline.CUSTOM) {
                    Field(draft.value, { drafts[template] = draft.copy(value = it) }, Modifier.fillMaxWidth().semantics { contentDescription = "Tagline figure" }, label = "Figure (optional)", placeholder = "For example, 50%")
                }
                if (template != KeyTagline.NONE) {
                    val defaultText = if (template == KeyTagline.CUSTOM) "What should readers take away?" else "Use the template wording"
                    Field(draft.text, { drafts[template] = draft.copy(text = it) }, Modifier.fillMaxWidth().semantics { contentDescription = "Tagline caption" }, label = "Caption", placeholder = defaultText)
                    Column {
                        Label("Cover preview")
                        when {
                            problem != null -> Words(problem, quiet = true)
                            preview != null -> {
                                if (preview.value.isNotBlank()) Title(preview.value)
                                Words(preview.text)
                            }
                            else -> Words("This deck has no figure for this template.", quiet = true)
                        }
                    }
                }
                error?.let { Words(it) }
            }
        }
    }
}

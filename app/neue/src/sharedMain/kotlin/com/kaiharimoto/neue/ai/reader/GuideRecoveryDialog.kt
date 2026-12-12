package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.deliverFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Read only. SyncCenter supplies exact paths for this deck's recovery files, never arbitrary input. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun GuideRecoveryDialog(h: NeueHolders, deckId: String, close: () -> Unit) {
    val copies = h.sync.guideRecoveries(deckId)
    var selected by remember(deckId) { mutableStateOf(copies.firstOrNull()) }
    val path = selected?.takeIf { it in copies } ?: copies.firstOrNull()
    val scope = rememberCoroutineScope()
    key(path) {
        val result by produceState<Result<String>?>(null) {
            if (path != null) value = withContext(Dispatchers.IO) {
                runCatching { checkNotNull(h.ai.files.read(path.removePrefix("ai/"))) }
            }
        }
        val text = result?.getOrNull()
        var page by remember { mutableIntStateOf(0) }
        var feedback by remember { mutableStateOf<String?>(null) }
        NuDialog(
            "Recovered copies", onDismiss = close,
            description = "These originals are read-only. Copy the words you need, then use Edit in the guide.",
            footer = {
                if (text != null && path != null) {
                    Action("Copy source", { Platform.copy(text); feedback = "Source copied." })
                    Action("Save JSON", {
                        scope.launch {
                            val name = "recovered-" + path.substringAfterLast('/')
                            feedback = runCatching { deliverFile(name, "application/json", text.encodeToByteArray()) }
                                .getOrElse { it.message ?: "Could not export this copy." }
                        }
                    }, opens = true)
                }
                Action("Close", close)
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                FlowRow {
                    copies.forEachIndexed { i, file ->
                        val label = if (".notes.json/" in file) "Notes" else "Guide"
                        Action("$label ${i + 1}", { selected = file }, toggled = file == path)
                    }
                }
                feedback?.let { Words(it) }
                when {
                    path == null -> Words("No recovered copies for this deck.")
                    result == null -> Words("Loading…")
                    text == null -> Words("This copy is unavailable. Close this window and sync again.")
                    else -> {
                        val pages = remember(text) { text.chunked(3000).ifEmpty { listOf("") } }
                        if (pages.size > 1) Row(verticalAlignment = Alignment.CenterVertically) {
                            Action("Previous", { page-- }, Modifier.flushStart(), enabled = page > 0)
                            Label("${page + 1} / ${pages.size}")
                            Action("Next", { page++ }, enabled = page < pages.lastIndex)
                            Action("Copy page", { Platform.copy(pages[page]); feedback = "Page copied." })
                        }
                        SelectionContainer { Words(pages[page]) }
                    }
                }
            }
        }
    }
}

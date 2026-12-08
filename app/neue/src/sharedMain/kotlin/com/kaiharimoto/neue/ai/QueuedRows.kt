package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words

/**
 * The messages queued while Ai works (2026-12), above the message box: each a row of its words (one line), when it goes,
 * Edit (back into the box) and Remove. Narrow enough for a phone at 360 dp: the words take what the two buttons leave.
 */
@Composable
internal fun QueuedRows(ai: AiState) {
    val q = ai.queued
    if (q.isEmpty()) return
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        // A message with pictures waits for the answer on every connection; words alone are read at the next step where
        // the connection can (an API, Claude Code), else sent when it finishes (Codex).
        Label(if (ai.queueMidRun && q.first().midRun) "Queued · ${ai.name} reads it at its next step" else "Queued · sent when it finishes")
        // Each message a line of words with its presses at its end: no wash behind it (NEUE-UI §6.13).
        q.forEach { m ->
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                val pictures = m.pictures.size
                val words = m.text.ifBlank { if (pictures == 1) "A picture" else "$pictures pictures" } +
                    (if (m.text.isNotBlank() && pictures > 0) "  · ${if (pictures == 1) "a picture" else "$pictures pictures"}" else "") +
                    (if (ai.queueMidRun && !m.midRun) "  · when it finishes" else "")
                Words(words, Modifier.weight(1f), maxLines = 1)
                Action("Edit", { ai.editQueued(m.id) })
                Action("Remove", { ai.removeQueued(m.id) })
            }
        }
    }
}

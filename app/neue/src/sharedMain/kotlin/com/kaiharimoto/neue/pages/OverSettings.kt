package com.kaiharimoto.neue.pages

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf

/** What stands over the whole of Settings: its dialogs, whichever row opened them. */
internal class SettingsOver {
    val shown = mutableStateListOf<@Composable () -> Unit>()
}

internal val LocalSettingsOver = staticCompositionLocalOf<SettingsOver?> { null }

/**
 * [content], a dialog, drawn over the page and not in the row that opens it. The rows scroll, and what scrolls has no height of its
 * own: a dialog there has no middle, so the backups to restore from were never seen. Anywhere else it is drawn where it stands.
 */
@Composable
internal fun OverSettings(content: @Composable () -> Unit) {
    val over = LocalSettingsOver.current ?: return content()
    val now by rememberUpdatedState(content)
    val slot: @Composable () -> Unit = remember { { now() } }
    DisposableEffect(over) {
        over.shown += slot
        onDispose { over.shown -= slot }
    }
}

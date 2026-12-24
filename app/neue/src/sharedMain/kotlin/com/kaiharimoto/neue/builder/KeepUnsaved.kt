package com.kaiharimoto.neue.builder

import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.NuDialog

/** Before a deck never saved gives way to another, by whatever way that one comes (`DeckBuilderState.asking`). */
@Composable
internal fun KeepUnsaved(state: DeckBuilderState) {
    val asked = state.asking ?: return
    NuDialog(
        title = "Keep the unsaved deck?",
        onDismiss = state::stay,
        description = "“${asked.name}” has never been saved. ${asked.by} replaces it on the builder.",
        footer = {
            Action("Discard it", { state.answer(save = false) })
            Action("Save it", { state.answer(save = true) }, primary = true)
        },
    ) {}
}

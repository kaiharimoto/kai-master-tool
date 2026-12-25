package com.kaiharimoto.mastertool

import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.Exported
import com.kaiharimoto.mastertool.ui.ImportedFile

/**
 * The deck files' pickers and the share sheet, asked of the activity on screen now (2026-12, the activity leak): the
 * holders outlive every activity, so they hold this, never an activity. With none on screen, nothing is picked.
 */
internal class CurrentFileAccess(private val app: MasterToolApplication) : DeckFileAccess {
    private val activity: MainActivity? get() = app.current?.get()?.takeUnless { it.isDestroyed }

    override suspend fun importDeck(): ImportedFile? = activity?.importDeck()

    override suspend fun exportDeck(suggestedName: String, content: String): Exported = activity?.exportDeck(suggestedName, content) ?: Exported.PutAway

    override suspend fun shareDeck(suggestedName: String, content: String) {
        activity?.shareDeck(suggestedName, content)
    }
}

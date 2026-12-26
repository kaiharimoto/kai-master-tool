package com.kaiharimoto.neue

/**
 * A deck another app opened with this one, taken where it is seen (B1318): what covers the whole window goes first. Under it the
 * deck came in unseen, and so did the question of the unsaved one it replaces.
 */
fun NeueHolders.takeOpenedDeck() {
    neue.companionOpen = false
    present.stop()
    uncovers()
    neue.page = Page.BUILDER
    builder.importFromFile()
}

/** The guide, the search pop-out, a card opened large and a phone's Ai, as Back closes them: what was written in them is kept. */
private fun NeueHolders.uncovers() {
    neue.showcase = null
    neue.menu = null
    neue.viewing = null
    neue.studio = null
    neue.paletteOpen = false
    // A dialog over the guide goes with it, and what is written in the dialog would too.
    if (!overlays.dialogOpen) neue.reading = null
    if (neue.aiSheet) ai.setOpen(false)
}

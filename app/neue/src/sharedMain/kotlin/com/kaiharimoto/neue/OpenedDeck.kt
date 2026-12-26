package com.kaiharimoto.neue

/**
 * A deck another app opened with this one, taken where it is seen (B1318): what covers the whole window goes first, the companion and a
 * show. Under them the deck came in unseen, and so did the question of the unsaved one it replaces.
 */
fun NeueHolders.takeOpenedDeck() {
    neue.companionOpen = false
    present.stop()
    neue.page = Page.BUILDER
    builder.importFromFile()
}

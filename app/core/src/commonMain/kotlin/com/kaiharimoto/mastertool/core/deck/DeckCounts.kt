package com.kaiharimoto.mastertool.core.deck

import com.kaiharimoto.mastertool.core.model.Deck

/**
 * The deck's three counts on one line, over the main deck (kai, 2026-12-08: "add a side deck card count too beside the
 * maindeck one, dont need to mention 40-60 just have it be whatever the card count is and a dot then side deck count and
 * extra deck count Main 40 - Extra 15 - Side 15"). Live counts, a zero as 0, no range, limit or target: whether the deck is
 * legal is said in the bar, in words.
 */
object DeckCounts {
    /** The words between two counts: the dot, a space each side. */
    const val DOT = " · "

    /**
     * The line in every form it can take, longest first, for a row to draw the first that fits it: the sections' names
     * whole, then the row's own short words for the extra and side decks (`Ex`, `Si`, its switches' when it is tight), then
     * the numbers alone.
     */
    fun forms(main: Int, extra: Int, side: Int): List<String> = listOf(
        "Main $main${DOT}Extra $extra${DOT}Side $side",
        "Main $main${DOT}Ex $extra${DOT}Si $side",
        "$main$DOT$extra$DOT$side",
    )

    fun forms(deck: Deck): List<String> = forms(deck.main.size, deck.extra.size, deck.side.size)

    /** What a screen reader says, whichever form is drawn: words, with commas for the dots. */
    fun spoken(main: Int, extra: Int, side: Int): String = "Main $main, Extra $extra, Side $side"

    fun spoken(deck: Deck): String = spoken(deck.main.size, deck.extra.size, deck.side.size)
}

package com.kaiharimoto.mastertool.core.duel.text

/**
 * The table's own hints, said to the hand that is there: a mouse points, clicks and presses keys; a finger taps, holds and
 * drags, and has no key to press. What each does is [com.kaiharimoto.mastertool.core.input.DuelMouse]'s and `DuelTouch`'s.
 */
object HandWords {
    /** Where no card is read: how one is, and what else a hand does with it. */
    fun read(touch: Boolean): String =
        if (touch) "Tap a card to read it here. Press and hold it for what it can do; double-tap does the default action; drag puts it anywhere."
        else "Point at a card to read it here. Click it for what it can do; right-click does the default action; drag puts it anywhere."

    /** How the opening dice are thrown, by the key [key] too where there is one to press. */
    fun roll(touch: Boolean, key: String?): String = when {
        key != null && touch -> "Throw with a drag, a tap, or $key"
        key != null -> "Throw with a drag, a click, or $key"
        touch -> "Throw with a drag or a tap"
        else -> "Throw with a drag or a click"
    }

    /** "1 step", "4 steps". */
    fun steps(n: Int): String = if (n == 1) "1 step" else "$n steps"
}

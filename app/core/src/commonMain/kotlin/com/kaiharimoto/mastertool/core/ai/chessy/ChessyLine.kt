package com.kaiharimoto.mastertool.core.ai.chessy

import com.kaiharimoto.mastertool.core.ai.avatar.Expression

/**
 * chessy's line in chrome (NEUE-UI §15, board `24-chessy`; kai, 2026-12-07: "just have it as chessy (lower case) with a
 * japanese emoticon in a terminal style since shes a hacker"; the spec's `ChessyFaces` is this, since [ChessyFaces] are her
 * sheet faces): her name lower case, set like a terminal in JetBrains Mono,
 * with the emoticon of her mood. Where her name and ears mark stood in chrome — the bar, the panel's head, a reply's
 * byline, Settings, the phone's bar — this is what is written. Her face is not this: it stays wherever it is drawn.
 *
 * Every glyph is JetBrains Mono's (`ChessyLineTest` reads the face's map): `ω · • ° º ˘ ´ ‿ ×`, the block `█` and ASCII.
 * Never `･ ・ ≧ ≦ ⌒ ♡ ♥ ☆ ★ ♪`, which most kaomoji lean on and the face lacks — refused, never fallen back to.
 *
 * Stored names never change: [Expression]'s own `kaomoji` stay Ai's, `AiState.name` stays `Chessy` in prose, and her
 * persona key is untouched. Only chrome writes [NAME].
 */
object ChessyLine {
    /** Her name in chrome: lower case. Prose keeps "Chessy". */
    const val NAME = "chessy"

    /** The prompt before the emoticon (treatment D): `chessy:~$ `. */
    const val PROMPT = "$NAME:~$ "

    /** The phone's bar, which has no room for her name: `~$ `. */
    const val SHORT_PROMPT = "~$ "

    /** The block caret after it, drawn and never blinking (still, NEUE-UI §15's recommendation). */
    const val CARET = "█"

    /** Her emoticon for [mood]: one for each of the twenty, so the line says how she is. */
    fun of(mood: Expression): String = when (mood) {
        Expression.IDLE -> "(=^·ω·^=)"
        Expression.LISTENING -> "(=^°ω°^=)"
        Expression.THINKING -> "(=^-ω·^=)"
        Expression.WORKING -> "(=^•ω•^=)>"
        Expression.READING -> "(=^·ω·^=)_"
        Expression.SPEAKING -> "(=^·o·^=)"
        Expression.FOUND -> "(=^°ω°^=)!"
        Expression.DONE -> "(=^‿^=)"
        Expression.WAITING -> "(=^·ω·^=)~"
        Expression.OOPS -> "(=^×ω×^=)"
        Expression.SURPRISED -> "(=^ºoº^=)!?"
        Expression.WINK -> "(=^·ω-^=)"
        Expression.SAD -> "(=^;ω;^=)"
        Expression.SLEEPING -> "(=^-ω-^=)zZ"
        Expression.WAKING -> "(=^·ω·^=)?"
        Expression.DELIGHTED -> "(=^˘ω˘^=)"
        Expression.LOVE -> "(=^˘ω˘^=)<3"
        Expression.SHY -> "(=^/ω\\^=)"
        Expression.ANGRY -> "(=^`ω´^=)"
        Expression.CRYING -> "(=^TωT^=)"
    }

    /** The whole line for [mood], treatment D, still: `chessy:~$ (=^·ω·^=)█`; [short] is the phone's, `~$ (=^·ω·^=)█`. */
    fun line(mood: Expression, short: Boolean = false): String = (if (short) SHORT_PROMPT else PROMPT) + of(mood) + CARET

    /** What a screen reader hears for the line: her name, never the punctuation of a face. */
    const val SPOKEN = NAME
}

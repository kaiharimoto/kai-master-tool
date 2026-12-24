package com.kaiharimoto.neue.ai

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

/**
 * The words heard, as they stand in the message box (B347): after what stood there as the microphone opened, and after what is
 * typed there since. Each time more is heard they are put in place of what was heard before.
 */
internal class HeardWords(box: String) {
    /** The box as it was last left here: what is typed since makes it another. */
    private var left = box

    /** What was put in it, and where it begins. */
    private var put = ""
    private var at = 0

    /**
     * [words] put in the [box]. The caret of one nobody touched goes after the words; else it stays where the person left it.
     */
    fun heard(box: TextFieldValue, words: String): TextFieldValue {
        val text = box.text
        val said = words.trim()
        val touched = text != left
        // By where it was edited and never by looking for them: a short word heard may stand in what was typed too.
        val stands = when {
            put.isEmpty() -> -1
            text.startsWith(left.substring(0, at + put.length)) -> at
            text.endsWith(left.substring(at)) -> at + text.length - left.length
            else -> -1
        }
        // The space somebody has just typed is theirs: the next word they type goes after it.
        val from = if (stands >= 0) stands else if (touched || said.isEmpty()) text.length else text.trimEnd().length
        val to = if (stands >= 0) stands + put.length else text.length
        val gap = if (stands >= 0 || said.isEmpty() || from == 0 || text[from - 1].isWhitespace()) "" else " "
        val now = text.substring(0, from) + gap + said + text.substring(to)
        val caret = box.selection.end
        val then = when {
            (!touched && caret >= text.length) || text.isEmpty() -> now.length
            caret <= from -> caret
            stands >= 0 && caret >= to -> caret - to + from + said.length
            else -> from
        }
        at = from + gap.length
        put = said
        left = now
        return TextFieldValue(now, TextRange(then))
    }
}

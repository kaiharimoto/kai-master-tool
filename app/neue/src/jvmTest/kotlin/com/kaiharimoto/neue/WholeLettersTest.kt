package com.kaiharimoto.neue

import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * What the arrows, Backspace and Delete take of a letter written with several signs, as Compose has it: held here because the
 * Rust app's fields go by the same answers (`neue-pages/src/letters.rs`, B581).
 */
@OptIn(ExperimentalTestApi::class)
class WholeLettersTest {
    @Test
    fun theKeysGoByWholeLetters() = runComposeUiTest {
        val rocket = "\uD83D\uDC69\u200D\uD83D\uDE80"
        val thumb = "\uD83D\uDC4D\uD83C\uDFFD"
        // Left from the end, Right from the start, what Backspace leaves, what Delete takes, and Ctrl Left from the end.
        val answers = listOf(
            "ab $rocket" to listOf(3, 1, 3, 1, 3),
            thumb to listOf(0, 4, 0, 4, 0),
            "a\uD83C\uDDEB\uD83C\uDDF7\uD83C\uDDEF\uD83C\uDDF5" to listOf(5, 1, 5, 1, 5),
            "\u2764\uFE0F" to listOf(0, 2, 0, 2, 0),
            "ae\u0301" to listOf(1, 1, 2, 1, 0),
            "\u05E9\u05C1\u05B8" to listOf(0, 3, 2, 3, 0),
            "cafe\u0301s" to listOf(5, 1, 5, 1, 0),
            "cafe\u0301 $thumb" to listOf(6, 1, 6, 1, 6),
        )
        val value = mutableStateOf(TextFieldValue(""))
        setContent { BasicTextField(value.value, { value.value = it }) }
        onNode(hasSetTextAction()).performClick()
        for ((text, theirs) in answers) {
            fun press(at: Int, key: Key, ctrl: Boolean = false): TextFieldValue {
                value.value = TextFieldValue(text, TextRange(at))
                waitForIdle()
                onNode(hasSetTextAction()).performKeyInput { if (ctrl) withKeyDown(Key.CtrlLeft) { pressKey(key) } else pressKey(key) }
                waitForIdle()
                return value.value
            }
            // In Hebrew alone Left at the end still goes back here: a field with no style has the window's own direction.
            val ours = listOf(
                press(text.length, Key.DirectionLeft).selection.start,
                press(0, Key.DirectionRight).selection.start,
                press(text.length, Key.Backspace).text.length,
                text.length - press(0, Key.Delete).text.length,
                press(text.length, Key.DirectionLeft, ctrl = true).selection.start,
            )
            assertEquals(theirs, ours, text)
        }
    }
}

package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.MuInput
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * A field not being typed in shows its start (Material part one: a group's name laid out once in a narrower column stayed
 * scrolled to its end and read "abrynth engine"). A single line keeps its caret in view, so the caret of a field at rest is at
 * its start; focused by code (the search's `/`), the caret goes to the end, as it always has.
 */
@OptIn(ExperimentalTestApi::class)
class FieldStartTest {
    @Test
    fun aFieldAtRestShowsItsStartAndFocusedByCodeItsEnd() = runComposeUiTest {
        val name = "Labrynth engine, the whole of it"
        val focus = FocusRequester()
        var width by mutableStateOf(40.dp)
        setContent {
            Box(Modifier.width(width)) { MuInput(name, {}, focusRequester = focus) }
        }
        fun selection() = onNode(hasSetTextAction()).fetchSemanticsNode().config[SemanticsProperties.TextSelectionRange]
        // Laid out narrower than its words, then wider, as the column is while the window settles.
        waitForIdle()
        assertEquals(TextRange.Zero, selection(), "narrow, at rest: its start")
        width = 400.dp
        waitForIdle()
        assertEquals(TextRange.Zero, selection(), "wider, at rest: still its start")
        // Focused by code: the caret at the end, to type on.
        runOnIdle { focus.requestFocus() }
        waitForIdle()
        assertEquals(TextRange(name.length), selection(), "focused by code: the caret at its end")
    }
}

package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertTrue

/** What a soft keyboard leaves of a phone lying down is some 140 dp (B843): a dialog's words have room in it still. */
class LowDialogTest {
    /** The field and the action, with [own] over a list of its own that the dialog scrolls itself. */
    private fun shown(height: Int, turn: Int, own: Boolean = false): Pair<Rect, Rect> {
        var field = Rect.Zero
        var save = Rect.Zero
        val scene = ImageComposeScene(780, height, Density(1f))
        scene.setContent {
            NuTheme(NuLook.LIGHT) {
                NuDialog("Edit paragraph", {}, scrolls = !own, footer = { Action("Save", {}, Modifier.onGloballyPositioned { save = it.boundsInWindow() }) }) {
                    Box(Modifier.fillMaxWidth().height(if (own) 40.dp else 100.dp).onGloballyPositioned { field = it.boundsInWindow() })
                    if (own) LazyColumn(Modifier.fillMaxWidth().padding(top = 24.dp).height(440.dp)) { items(30) { Box(Modifier.height(24.dp)) } }
                }
            }
        }
        var t = 0L
        fun frame() { t += 16; scene.render(t * 1_000_000L) }
        repeat(3) { frame() }
        repeat(turn) {
            scene.sendPointerEvent(PointerEventType.Scroll, Offset(390f, height / 2f), scrollDelta = Offset(0f, 3f), timeMillis = t)
            repeat(20) { frame() }
        }
        scene.close()
        return field to save
    }

    @Test
    fun aDialogInALowRoomShowsItsWordsAndReachesItsActions() {
        assertTrue(shown(140, 1).first.height >= 40f, "${shown(140, 1)}")
        assertTrue(shown(140, 12).second.height >= 20f, "${shown(140, 12)}")
        // With room for all three, they stand as they did: the actions in sight from the first.
        assertTrue(shown(360, 0).let { it.first.height == 100f && it.second.height >= 20f })
    }

    @Test
    fun aDialogThatScrollsItselfDoesTooInALowRoom() {
        assertTrue(shown(140, 1, own = true).first.height >= 30f, "${shown(140, 1, own = true)}")
        // Its list first, then the dialog round it.
        assertTrue(shown(140, 40, own = true).second.height >= 20f, "${shown(140, 40, own = true)}")
        assertTrue(shown(360, 0, own = true).let { it.first.height == 40f && it.second.height >= 20f })
    }

    /** The field that has the keys as the keyboard comes: 360 dp of window, then 140. */
    @Test
    fun whatIsWrittenInStaysInSightAsTheKeyboardComes() {
        for ((own, step) in listOf(false to 20, true to 20, false to 220, true to 220)) {
            var field = Rect.Zero
            val keys = FocusRequester()
            val scene = ImageComposeScene(780, 360, Density(1f))
            scene.setContent {
                NuTheme(NuLook.LIGHT) {
                    NuDialog("Edit paragraph", {}, scrolls = !own, description = "What it is.\nAnd what it is for.\nAnd how.", footer = { Action("Save", {}) }) {
                        BasicTextField("Words", {}, Modifier.fillMaxWidth().height(24.dp).focusRequester(keys).onGloballyPositioned { field = it.boundsInWindow() })
                        if (own) LazyColumn(Modifier.fillMaxWidth().height(440.dp)) { items(30) { Box(Modifier.height(24.dp)) } }
                    }
                }
            }
            var t = 0L
            fun frames() = repeat(40) { t += 16; scene.render(t * 1_000_000L) }
            frames()
            keys.requestFocus()
            frames()
            // It comes in a few frames, or in one before Android 11.
            for (height in (360 - step) downTo 140 step step) {
                scene.constraints = Constraints.fixed(780, height)
                t += 16
                scene.render(t * 1_000_000L)
            }
            frames()
            scene.close()
            assertTrue(field.height >= 20f && field.bottom <= 140f, "$own, $step: $field")
        }
    }
}

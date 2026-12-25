package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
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
    private fun shown(height: Int, turn: Int): Pair<Rect, Rect> {
        var field = Rect.Zero
        var save = Rect.Zero
        val scene = ImageComposeScene(780, height, Density(1f))
        scene.setContent {
            NuTheme(NuLook.LIGHT) {
                NuDialog("Edit paragraph", {}, footer = { Action("Save", {}, Modifier.onGloballyPositioned { save = it.boundsInWindow() }) }) {
                    Box(Modifier.fillMaxWidth().height(100.dp).onGloballyPositioned { field = it.boundsInWindow() })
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
}

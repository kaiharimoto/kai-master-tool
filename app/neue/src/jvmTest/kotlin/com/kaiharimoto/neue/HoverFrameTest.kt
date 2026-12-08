package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.cursor.LocalCursor
import com.kaiharimoto.neue.cursor.NeueCursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.LocalOverlays
import com.kaiharimoto.neue.kit.Overlays
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import org.jetbrains.skia.Bitmap
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertFalse

/**
 * The kit's controls carry no hover or press transition (the perf session's Settings measure, 2026-12: most of the idle
 * machinery was MuButton's, Segmented's and MuSwitch's animate*AsState and LaunchedEffects, a control each). Neue UI's chrome
 * changes state at once (NEUE-UI §5), so a pointer in and out over an [Action], a [Choice.row] and a [Toggle] leaves their
 * pixels as they were, frame by frame on a hand clock, and asks for no frame once it has moved. The cursor, which says the
 * hover, is the window's own and is not drawn here.
 */
class HoverFrameTest {
    @Test
    fun aPointerInAndOutChangesNoControlsPixelsAndRunsNothing() {
        val (w, h) = 360 to 200
        val cursor = NeueCursor()
        val overlays = Overlays()
        val scene = ImageComposeScene(w, h, Density(1f)) {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalCursor provides cursor, LocalOverlays provides overlays) {
                    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        Action("Save", onClick = {})
                        Choice.row("Light", listOf("Light", "Dark", "Material"), { it }, onSelect = {})
                        Toggle(on = true, onChange = {}, name = "Motion")
                    }
                }
            }
        }
        var t = 0L
        fun frame(): IntArray {
            val bitmap = Bitmap.makeFromImage(scene.render(t))
            t += 16_666_667L
            return IntArray(w * h) { bitmap.getColor(it % w, it / w) }
        }
        try {
            repeat(5) { frame() }
            val still = frame()
            // Over the Action, the second option of the row, and the toggle, in turn, and out of the window.
            for (at in listOf(Offset(36f, 28f), Offset(130f, 76f), Offset(40f, 124f))) {
                scene.sendPointerEvent(PointerEventType.Enter, at)
                scene.sendPointerEvent(PointerEventType.Move, at)
                repeat(12) { i -> assertContentEquals(still, frame(), "hovering at $at, frame $i changed a control's pixels") }
                assertFalse(scene.hasInvalidations(), "hovering at $at still asks for frames: something is animating")
                scene.sendPointerEvent(PointerEventType.Exit, at)
                repeat(12) { i -> assertContentEquals(still, frame(), "leaving $at, frame $i changed a control's pixels") }
                assertFalse(scene.hasInvalidations(), "after leaving $at it still asks for frames")
            }
        } finally {
            scene.close()
        }
    }
}

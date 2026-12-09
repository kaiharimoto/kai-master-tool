package com.kaiharimoto.neue.perf

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.cursor.CursorLayer
import com.kaiharimoto.neue.cursor.NeueCursor
import com.kaiharimoto.neue.cursor.LocalCursor
import com.kaiharimoto.neue.cursor.cursorPointer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The cursor asks for frames only while it is drawn moving (kai's PC on 1.2.20: the family cursor drew every vsync of a 240 Hz
 * display for half an hour with nobody there, and every frame minimised, because a snap the pointer left the window in the
 * middle of kept its frame clock running). Neue UI's triangle (`NeueCursor`, CURSOR.md) has no snap and no clock of its own:
 * a move draws it, and nothing else does. Held the same way, frames counted as a 240 Hz display draws them.
 */
class CursorRestTest {
    /** Frames the scene asks for over [ms] real milliseconds on a 240 Hz grid (at most one a vsync, when asked). */
    private suspend fun frames(scene: ImageComposeScene, clock: LongArray, ms: Long): Int {
        var frames = 0
        val start = System.nanoTime()
        while (System.nanoTime() - start < ms * 1_000_000L) {
            val vsync = System.nanoTime() / VSYNC_NS * VSYNC_NS
            if (vsync > clock[0]) {
                clock[0] = vsync
                if (scene.hasInvalidations() && (SceneFrames.wants(scene) ?: true)) {
                    scene.render(vsync)
                    frames++
                }
            }
            delay(1)
        }
        return frames
    }

    /** Two targets side by side, the cursor's layer over them, and the window's watcher reporting to the cursor. */
    private fun scene(cursor: NeueCursor, context: kotlin.coroutines.CoroutineContext) =
        ImageComposeScene(320, 120, Density(1f), coroutineContext = context) {
            CompositionLocalProvider(LocalCursor provides cursor) {
                Box(
                    Modifier.fillMaxSize().pointerInput(Unit) {
                        awaitPointerEventScope {
                            while (true) {
                                val e = awaitPointerEvent(PointerEventPass.Initial)
                                cursor.moved(if (e.type == PointerEventType.Exit) null else e.changes.firstOrNull()?.position, false)
                            }
                        }
                    },
                ) {
                    Box(Modifier.offset(20.dp, 30.dp).size(100.dp, 50.dp).cursorPointer("Open"))
                    Box(Modifier.offset(180.dp, 30.dp).size(100.dp, 50.dp).cursorPointer("Close"))
                    CursorLayer(cursor)
                }
            }
        }

    @Test
    fun aPointerThatLeavesMidSnapLeavesNothingAsking() = runBlocking(Dispatchers.Swing) {
        val cursor = NeueCursor()
        val clock = longArrayOf(0L)
        val scene = scene(cursor, coroutineContext)
        try {
            scene.sendPointerEvent(PointerEventType.Enter, Offset(70f, 55f))
            scene.sendPointerEvent(PointerEventType.Move, Offset(70f, 55f))
            frames(scene, clock, 500)
            // Across to the other target (a snap, and its caption), and out of the window two frames into it.
            scene.sendPointerEvent(PointerEventType.Move, Offset(230f, 55f))
            frames(scene, clock, 10)
            scene.sendPointerEvent(PointerEventType.Exit, Offset(230f, 55f))
            val out = frames(scene, clock, 1_000)
            println("CURSOR REST: $out frames in the second after the pointer left mid-snap (240 Hz)")
            // a frame or two to see the snap out (1.2.20: 234, every vsync)
            assertTrue(out <= 4, "the cursor kept asking for frames with the pointer out of the window: $out in a second at 240 Hz")
        } finally {
            scene.close()
        }
    }

    @Test
    fun aMoveInTheWindowDrawsAndThenRests() = runBlocking(Dispatchers.Swing) {
        val cursor = NeueCursor()
        val clock = longArrayOf(0L)
        val scene = scene(cursor, coroutineContext)
        try {
            scene.sendPointerEvent(PointerEventType.Enter, Offset(70f, 55f))
            scene.sendPointerEvent(PointerEventType.Move, Offset(70f, 55f))
            frames(scene, clock, 500)
            scene.sendPointerEvent(PointerEventType.Move, Offset(230f, 55f))
            // The triangle moves to the other target and its caption changes at once (no snap, CURSOR.md): a frame or two.
            val move = frames(scene, clock, 400)
            val after = frames(scene, clock, 1_000)
            println("CURSOR REST: the move drew $move frames in 0.4 s, then $after in the next second (240 Hz)")
            assertTrue(move >= 1, "the move drew nothing: the cursor did not follow the pointer")
            assertTrue(after <= 4, "the cursor kept asking after the move: $after frames in a second at 240 Hz")
        } finally {
            scene.close()
        }
    }

    private companion object {
        const val VSYNC_NS = 4_166_667L
    }
}

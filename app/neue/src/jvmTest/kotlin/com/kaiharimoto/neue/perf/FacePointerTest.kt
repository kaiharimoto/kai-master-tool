package com.kaiharimoto.neue.perf

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.neue.ai.avatar.AiAvatar
import com.kaiharimoto.neue.ai.chessy.ChessyAvatar
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Ai's face keeps its own clock (IMPROVEMENTS #41): a pointer sweeping past a calm face asks for no more frames than its
 * calm steps and its blinks. The window repaints for the cursor on each move; before, the face turned to the
 * pointer and asked for every frame between the moves too, and for 0.7 s after the last. Its eyes still follow, read at
 * each of its own steps.
 */
class FacePointerTest {
    @Volatile private var pointer: Offset? = Offset(400f, 0f)

    /**
     * Frames the scene asks for over [ms] real milliseconds, drawn as a 60 Hz display draws them (at most one a vsync, when
     * asked), [move] run every 8 ms as a mouse reports.
     */
    private suspend fun frames(scene: ImageComposeScene, clock: LongArray, ms: Long, move: (Long) -> Unit): Int {
        var frames = 0
        val start = System.nanoTime()
        var lastMove = -8L
        while (System.nanoTime() - start < ms * 1_000_000L) {
            val t = (System.nanoTime() - start) / 1_000_000L
            if (t - lastMove >= 8) { lastMove = t; move(t) }
            // At each vsync (a 60 Hz grid, its time the frame's), a frame if one is asked for then, as a window would draw
            // one (SceneFrames), not the face's coroutine resuming from its delay: asked between two, it waits for the next.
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

    private fun measure(size: Dp, chessy: Boolean = false) = runBlocking(Dispatchers.Swing) {
        Ambient.input()
        val clock = longArrayOf(0L)
        val scene = ImageComposeScene(200, 200, Density(1f), coroutineContext = coroutineContext) {
            Box(Modifier.fillMaxSize().background(Color.White)) {
                if (chessy) ChessyAvatar(Expression.IDLE, size, pointer = { pointer }) else AiAvatar(Expression.IDLE, size, pointer = { pointer })
            }
        }
        try {
            // The face eases in, then is calm.
            frames(scene, clock, 2_500) { }
            Ambient.input()
            val still = frames(scene, clock, 2_000) { }
            Ambient.input()
            val swept = frames(scene, clock, 2_000) { t -> pointer = Offset(-300f + (t % 1000) * 0.6f, 40f) }
            Ambient.input()
            // And the 0.7 s a turn used to keep it lively after the pointer stopped.
            val after = frames(scene, clock, 700) { }
            println("FACE POINTER (${if (chessy) "Chessy " else ""}$size): $still frames in 2 s with the pointer still, $swept with it sweeping, $after in the 0.7 s after")
            Triple(still, swept, after)
        } finally {
            scene.close()
        }
    }

    // The bounds: the calm step's count (2 s / 65 ms, 31) and one blink's lively stretch (about a quarter of a second) with
    // slack for a slow machine; before, a sweep kept the face lively throughout: 60 frames for the glyph (30 a second), 120
    // for the panel's face, and 21 and 42 in the 0.7 s after.

    @Test fun theBarsGlyphKeepsItsClock() {
        val (_, swept, after) = measure(28.dp)
        assertTrue(swept <= 46, "sweeping, the bar's glyph stepped as if lively: $swept frames in 2 s")
        assertTrue(after <= 20, "after the sweep the glyph stayed lively: $after frames in 0.7 s")
    }

    @Test fun thePanelsFaceKeepsItsClock() {
        val (_, swept, after) = measure(64.dp)
        assertTrue(swept <= 70, "sweeping, the panel's face stepped as if lively: $swept frames in 2 s")
        assertTrue(after <= 32, "after the sweep the face stayed lively: $after frames in 0.7 s")
    }

    /**
     * Chessy in the chat box (132 dp): a pointer sweeping past her asks for no more frames than her calm steps and her blinks
     * (the coordinator's ruling: as Ai's face). Before, every turn to the pointer and the hair it swung kept her lively, a
     * frame every vsync: 118 frames in the 2 s sweep and 42 in the 0.7 s after. Her room and the takeover still answer the
     * hand at once (`answersHand`).
     */
    @Test fun chessysFaceKeepsItsClock() {
        val (_, swept, after) = measure(132.dp, chessy = true)
        assertTrue(swept <= 75, "sweeping, Chessy stepped as if lively: $swept frames in 2 s")
        assertTrue(after <= 32, "after the sweep Chessy stayed lively: $after frames in 0.7 s")
    }

    private companion object {
        const val VSYNC_NS = 16_666_667L
    }
}

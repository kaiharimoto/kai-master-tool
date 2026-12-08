package com.kaiharimoto.neue.perf

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.neue.ai.avatar.AiAvatar
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Ai's face steps at its own rate, whatever the display's (the coordinator, 2026-12-08: kai's display is 240 Hz): at work
 * it is lively and steps up to thirty times a second as the bar's glyph, sixty as the panel's face, each step on a vsync and
 * one frame. Counted as a 60, a 144 and a 240 Hz display draw: at most one frame a vsync, when one is asked for.
 */
class FaceCadenceTest {
    private suspend fun frames(scene: ImageComposeScene, vsyncNs: Long, ms: Long): Int {
        var frames = 0
        var last = 0L
        val start = System.nanoTime()
        while (System.nanoTime() - start < ms * 1_000_000L) {
            val vsync = System.nanoTime() / vsyncNs * vsyncNs
            if (vsync > last) {
                last = vsync
                if (scene.hasInvalidations() && (SceneFrames.wants(scene) ?: true)) {
                    scene.render(vsync)
                    frames++
                }
            }
            delay(1)
        }
        return frames
    }

    private fun perSecond(size: Dp, hz: Int): Double = runBlocking(Dispatchers.Swing) {
        Ambient.input()
        val scene = ImageComposeScene(200, 200, Density(1f), coroutineContext = coroutineContext) {
            Box(Modifier.fillMaxSize().background(Color.White)) { AiAvatar(Expression.WORKING, size) }
        }
        try {
            val vsync = 1_000_000_000L / hz
            frames(scene, vsync, 800)
            Ambient.input()
            val n = frames(scene, vsync, 3_000)
            n / 3.0
        } finally {
            scene.close()
        }
    }

    @Test
    fun theFaceAtWorkStepsAtItsOwnRate() {
        val rows = listOf(60, 144, 240).flatMap { hz -> listOf(28.dp to 30, 64.dp to 60).map { (size, own) -> Triple(hz, size, own) } }
        val seen = rows.map { (hz, size, own) -> Triple(hz, size, own) to perSecond(size, hz) }
        seen.forEach { (row, fps) -> println("FACE CADENCE: ${row.second} at ${row.first} Hz, ${"%.1f".format(fps)} frames a second (its own steps: ${row.third})") }
        for ((row, fps) in seen) {
            val (hz, size, own) = row
            // A step falls on the first vsync at least its interval (less the face's 2 ms of slack) after the last: so many a
            // second, one frame each. Before, at 144 and 240 Hz the face woke a fixed 8 ms early and asked for one or two
            // frames more a step that drew nothing new (57 and 96 at 144 Hz, 86 and 166 at 240).
            val vsyncs = kotlin.math.ceil((1.0 / own - .002) * hz)
            val steps = hz / vsyncs
            assertTrue(fps <= steps * 1.1 + 2, "the face at $size asked for ${"%.1f".format(fps)} frames a second at $hz Hz; it steps ${"%.1f".format(steps)}")
            assertTrue(fps >= steps * .85, "the face at $size stepped only ${"%.1f".format(fps)} times a second at $hz Hz, not ${"%.1f".format(steps)}")
        }
    }
}

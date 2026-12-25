package com.kaiharimoto.neue.ai.chessy

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.ai.chessy.Takeover
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.perf.SceneFrames
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing

/**
 * Chessy's takeover once it has played (docs/PERFORMANCE.md §2.2e): up to [Takeover.END] it draws every frame, as it always
 * has; from there Ai's question waits for an answer with the picture held, and the layer asks for no frame while it waits.
 * 1.2.20 asked for every vsync until someone answered: all night when a crew's fifth reply set it off with nobody there (the
 * crew soak, +270 MB and 630 frames a minute). Counted on a 240 Hz grid, the faces inside at rest as they are overnight.
 */
class TakeoverRestTest {
    /** The screen's refreshes at which nothing was asked for. */
    private var idle = 0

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
                } else idle++
            }
            delay(1)
        }
        return frames
    }

    @Test
    fun theQuestionWaitsWithoutAskingForFrames() {
        // the holders made off the UI thread: making them waits for the card index, which a blocked Swing thread never fills
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val h = TestHolders.make(scope)
        runBlocking(Dispatchers.Swing) { measure(h, scope) }
    }

    private suspend fun measure(h: com.kaiharimoto.neue.NeueHolders, scope: CoroutineScope) {
        val ai = h.ai
        // no sound on a test machine; the picture is the same either way
        h.neue.update { it.copy(ai = it.ai.copy(takeoverSound = false)) }
        Ambient.input()
        val clock = longArrayOf(0L)
        val scene = ImageComposeScene(1280, 800, Density(1f), coroutineContext = kotlin.coroutines.coroutineContext) {
            NuTheme(NuLook.LIGHT) { TakeoverLayer(ai) }
        }
        try {
            // the last seconds of the cinematic: it draws every frame, as before (the first composition, her pictures and words,
            // takes a moment of its own first)
            ai.takeovers.start(Takeover.END - 3f)
            frames(scene, clock, 1_000)
            idle = 0
            val playing = frames(scene, clock, 500)
            val passed = idle
            assertTrue(ai.takeovers.t < Takeover.END, "still playing while counted")
            // its end: the question shown, the clock stopped
            val until = System.nanoTime() + 5_000_000_000L
            while (ai.takeovers.t < Takeover.END && System.nanoTime() < until) frames(scene, clock, 50)
            assertEquals(Takeover.END, ai.takeovers.t, "the clock reached its end")
            // nobody there: the faces settle and rest as they do overnight; the layer asks for nothing more
            Ambient.restNow()
            frames(scene, clock, 3_500)
            val waiting = frames(scene, clock, 2_000)
            println("TAKEOVER: $playing frames in 0.5 s before its end, $waiting in 2 s while the question waits at rest (240 Hz)")
            // each of its frames costs about 60 ms in software here, and more on a busy machine: it draws one after another, as fast as
            // they come, so where there was no room for four, it let no refresh by
            assertTrue(playing >= 4 || playing > 0 && passed == 0, "the cinematic draws frame after frame before its end: $playing in 0.5 s, $passed let by")
            assertEquals(0, waiting, "the takeover asked for frames while its question waited")
            assertTrue(ai.takeovers.run != null, "the question still waits for an answer")
        } finally {
            Ambient.input()
            scene.close()
            scope.cancel()
        }
    }

    private companion object {
        const val VSYNC_NS = 1_000_000_000L / 240
    }
}

package com.kaiharimoto.neue.perf

import androidx.compose.foundation.layout.Row
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.neue.ai.avatar.AiAvatar
import com.kaiharimoto.neue.ai.chessy.ChessyAvatar
import com.kaiharimoto.neue.ai.chessy.ChessySizes
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * kai's PC overnight (docs/harness/DECISIONS.md, 2026-12-08): Chessy docked on the Builder, an empty chat's greeting and the
 * chat box, Ai at work with nobody at the desk, often minimised. The faces show the work while someone is there; once
 * Ambient rests (a minute without input, the window unfocused) or is away (minimised), they hold the frame they last drew and
 * ask for nothing, talking or not, whatever mood the work gives them. Until 1.2.21 Ai's work held them awake for ten
 * minutes past the last input. Counted as a 240 Hz display draws.
 */
class OvernightRestTest {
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

    /** Her greeting and her chat box, talking as she does while words stream, and Ai's own face beside them, all at work. */
    private fun scene(context: kotlin.coroutines.CoroutineContext) = ImageComposeScene(520, 200, Density(1f), coroutineContext = context) {
        Row {
            ChessyAvatar(Expression.WORKING, ChessySizes.greeting, talking = true)
            ChessyAvatar(Expression.WORKING, ChessySizes.chat, talking = true)
            AiAvatar(Expression.WORKING, 64.dp)
        }
    }

    @Test
    fun facesAtWorkRestWithNobodyThere() = runBlocking(Dispatchers.Swing) {
        val clock = longArrayOf(0L)
        Ambient.input()
        val scene = scene(coroutineContext)
        try {
            val awake = frames(scene, clock, 1_000)
            // A minute without input: the faces finish settling (at most three seconds), then hold still.
            Ambient.restNow()
            frames(scene, clock, 3_500)
            val rested = frames(scene, clock, 2_000)
            // And minimised.
            Ambient.input()
            frames(scene, clock, 500)
            Ambient.gone()
            frames(scene, clock, 3_500)
            val away = frames(scene, clock, 2_000)
            println("OVERNIGHT: $awake frames in a second awake and talking, then $rested in 2 s at rest and $away in 2 s minimised (240 Hz)")
            assertTrue(awake > 20, "the faces did not show the work while someone was there: $awake frames in a second")
            assertEquals(0, rested, "faces at work asked for frames at rest")
            assertEquals(0, away, "faces at work asked for frames minimised")
        } finally {
            Ambient.input()
            scene.close()
        }
    }

    private companion object {
        const val VSYNC_NS = 4_166_667L
    }
}

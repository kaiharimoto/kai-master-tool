package com.kaiharimoto.neue.perf

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.neue.ai.avatar.AiAvatar
import com.kaiharimoto.neue.ai.avatar.FaceClock
import com.kaiharimoto.neue.ai.avatar.LocalFaceClock
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlinx.coroutines.yield
import kotlin.test.Test
import kotlin.test.assertSame
import kotlin.test.assertTrue

/**
 * Ai's face steps at its own rate, whatever the display's (the coordinator, 2026-12-08: kai's display is 240 Hz): at work
 * it is lively and steps up to thirty times a second as the bar's glyph, sixty as the panel's face, each step on a vsync and
 * one frame. Counted as a 60, a 144 and a 240 Hz display draw: at most one frame a vsync, when one is asked for.
 *
 * On a clock the test owns ([Vsyncs]): the face reads its time and sleeps through [LocalFaceClock], and the display's
 * vsyncs are steps of that clock, so a loaded machine running the test cannot change what it counts. The wall-clock
 * version failed once on a loaded CI runner (42 frames a second at 60 Hz for the glyph, build 48175245174) because it
 * rendered a frame stamped with a vsync that had passed before the face asked for it, which a real window never does.
 */
class FaceCadenceTest {
    /** A display's vsyncs on a clock of the test's own: time moves only when the test moves it. */
    private class Vsyncs : FaceClock {
        private var t = 1_000_000_000L
        private val sleepers = mutableListOf<Pair<Long, CompletableDeferred<Unit>>>()

        override fun now(): Long = t

        override suspend fun sleep(ms: Long) {
            val woken = CompletableDeferred<Unit>()
            sleepers += (t + ms * 1_000_000L) to woken
            woken.await()
        }

        /** Moves the clock to [time], waking each sleeper due by then at its own time, in order. */
        suspend fun advanceTo(time: Long) {
            while (true) {
                val next = sleepers.filter { it.first <= time }.minByOrNull { it.first } ?: break
                sleepers.remove(next)
                t = next.first
                next.second.complete(Unit)
                settle()
            }
            t = time
        }

        /** The face's coroutine runs on to its next suspension: it and the test share the Swing thread, first come first. */
        suspend fun settle() = repeat(4) { yield() }
    }

    /** Frames drawn at [hz] over [seconds] of the test's clock, one at most a vsync, and only when one is asked for. */
    private suspend fun frames(scene: ImageComposeScene, clock: Vsyncs, hz: Int, seconds: Int): Int {
        val vsync = 1_000_000_000L / hz
        var frames = 0
        repeat(hz * seconds) {
            val at = (clock.now() / vsync + 1) * vsync
            clock.advanceTo(at)
            if (scene.hasInvalidations() && (SceneFrames.wants(scene) ?: true)) {
                scene.render(at)
                frames++
            }
            clock.settle()
        }
        return frames
    }

    private fun perSecond(size: Dp, hz: Int): Double = runBlocking(Dispatchers.Swing) {
        Ambient.input()
        val clock = Vsyncs()
        val scene = ImageComposeScene(200, 200, Density(1f), coroutineContext = coroutineContext) {
            CompositionLocalProvider(LocalFaceClock provides clock) {
                Box(Modifier.fillMaxSize().background(Color.White)) { AiAvatar(Expression.WORKING, size) }
            }
        }
        try {
            frames(scene, clock, hz, 1)
            Ambient.input()
            frames(scene, clock, hz, 3) / 3.0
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

    /** In the app the face runs on the system's clock: the seam's default is `System.nanoTime` and `delay`. */
    @Test
    fun theAppsFaceRunsOnTheSystemsClock() = runBlocking(Dispatchers.Swing) {
        var seen: FaceClock? = null
        val scene = ImageComposeScene(10, 10, Density(1f), coroutineContext = coroutineContext) { seen = LocalFaceClock.current }
        try {
            scene.render(0L)
        } finally {
            scene.close()
        }
        assertSame(FaceClock.Real, seen)
        val drift = kotlin.math.abs(FaceClock.Real.now() - System.nanoTime())
        assertTrue(drift < 50_000_000L, "FaceClock.Real is not System.nanoTime: $drift ns apart")
        val before = System.nanoTime()
        FaceClock.Real.sleep(20)
        assertTrue(System.nanoTime() - before >= 20_000_000L, "FaceClock.Real.sleep(20) did not wait 20 ms")
    }
}

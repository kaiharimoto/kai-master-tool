package com.kaiharimoto.neue.perf

import androidx.compose.runtime.mutableStateOf
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.zenFloat
import com.kaiharimoto.neue.zenMayFloat
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Zen's float holds while nobody can see it (`docs/PERFORMANCE.md` §2.2): the window unfocused, or Ambient away. Held, it
 * asks for no frame; any input floats it on from where it stopped, never by the time it was held. While it floats it is
 * the clock it always was: each frame's time, at most a tenth of a second.
 */
class ZenFloatTest {
    private val focused = mutableStateOf(true)
    private var time = 0f

    @AfterTest fun wake() {
        Ambient.alwaysAwake = false
        Ambient.input()
    }

    private fun float(test: suspend HandClock.() -> Unit) {
        val clock = HandClock()
        runBlocking(clock) {
            Ambient.input()
            val job = launch { zenFloat(floating = { true }, mayFloat = { zenMayFloat(focused.value) }) { time += it } }
            settle()
            clock.test()
            job.cancel()
        }
    }

    private fun assertTime(expected: Float, why: String) = assertEquals(expected, time, 1e-4f, why)

    @Test fun whileItFloatsEachFrameIsItsTime() = float {
        for (ms in listOf(0L, 16L, 33L, 50L)) {
            assertTrue(asked, "a floating zen asks for its next frame")
            draw(ms)
            settle()
        }
        assertTime(0.050f, "the float's clock is the frames' own")
        // A long frame counts a tenth of a second, as before.
        draw(2_000)
        settle()
        assertTime(0.150f, "a late frame counts at most a tenth of a second")
    }

    @Test fun focusLostHoldsItAndFocusFloatsItOnWithoutAJump() = float {
        draw(0); settle(); draw(16); settle(); draw(32); settle()
        assertTime(0.032f, "floating")
        focused.value = false
        settle()
        // The frame asked for before focus went may still be drawn: it moves nothing.
        draw(48); settle()
        assertTime(0.032f, "a frame drawn after focus went moves nothing")
        assertFalse(asked, "unfocused, zen asks for no frame")
        // Thirty seconds away from the window.
        draw(30_000); settle()
        assertFalse(asked, "still none")
        focused.value = true
        settle()
        assertTrue(asked, "focus back, it asks for its frame again")
        draw(30_016); settle()
        assertTime(0.032f, "the first frame back starts the clock again: the time held is not the float's")
        draw(30_032); settle()
        assertTime(0.048f, "and it floats on from where it stopped")
    }

    @Test fun awayHoldsItAndInputFloatsItOn() = float {
        draw(0); settle(); draw(16); settle()
        assertTime(0.016f, "floating")
        Ambient.gone()
        settle()
        draw(32); settle()
        assertFalse(asked, "away (minimised, locked, ten minutes idle), zen asks for no frame")
        Ambient.input()
        settle()
        assertTrue(asked, "input floats it on")
        draw(600_000); settle(); draw(600_016); settle()
        assertTime(0.032f, "ten minutes away add nothing to the float's time")
    }

    @Test fun restIsNotAHold() = float {
        // Ambient's minute of rest is what zen is for: the deck floats while someone watches it.
        Ambient.restNow()
        settle()
        draw(0); settle(); draw(16); settle()
        assertTrue(asked, "at rest but focused and not away, zen floats on")
        assertTime(0.016f, "and its clock runs")
    }

    @Test fun alwaysAwakeNeverHolds() {
        Ambient.alwaysAwake = true
        Ambient.gone()
        assertTrue(zenMayFloat(focused = false), "-Dneue.ambient=always measures motion as it was")
        Ambient.alwaysAwake = false
        assertFalse(zenMayFloat(focused = true), "away holds it")
        Ambient.input()
        assertTrue(zenMayFloat(focused = true))
        assertFalse(zenMayFloat(focused = false))
    }
}

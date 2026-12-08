package com.kaiharimoto.neue.perf

import com.kaiharimoto.mastertool.core.ai.chessy.Box
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyCrewPlan
import com.kaiharimoto.mastertool.core.ai.chessy.Side
import com.kaiharimoto.neue.ai.chessy.ChessyCrew
import com.kaiharimoto.neue.ai.chessy.auraClock
import com.kaiharimoto.neue.ai.chessy.crewClock
import com.kaiharimoto.neue.ai.chessy.giftTurn
import com.kaiharimoto.neue.ai.chessy.mindBeat
import com.kaiharimoto.neue.ai.chessy.roomClock
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.world.desk.waitingBreath
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The loops that moved on their own (`docs/PERFORMANCE.md` §2.2): Chessy's aura and her room's clock, the gift drawer's
 * turning gift, World's waiting ring, and her copies beside Ai's work. Awake they run as they always did; at rest each asks for no frame and writes nothing,
 * and input takes it up from where it stopped.
 */
class AmbientLoopsTest {
    @AfterTest fun wake() = Ambient.input()

    private fun loop(body: suspend CoroutineScope.(HandClock) -> Unit) {
        val clock = HandClock()
        runBlocking(clock) {
            Ambient.input()
            settle()
            body(clock)
        }
    }

    /** At rest: the minute without input (`Ambient.restNow`), the same as the window losing focus. */
    private suspend fun rest() {
        Ambient.restNow()
        settle()
    }

    private suspend fun wakeUp() {
        Ambient.input()
        settle()
    }

    @Test fun herAuraAsksForNoFrameAtRest() = loop { clock ->
        val frames = ArrayList<Long>()
        val job = launch { auraClock(calm = { false }) { frames += it } }
        settle()
        assertTrue(clock.asked, "awake, the aura asks for its frame")
        clock.draw(0); settle()
        assertTrue(clock.asked, "and the next, every frame while the room moves")
        rest()
        // The frame asked for before the rest may still be drawn; then nothing.
        clock.draw(16); settle()
        assertFalse(clock.asked, "at rest the aura asks for no frame")
        delay(100); settle()
        assertFalse(clock.asked, "still none")
        assertEquals(2, frames.size)
        wakeUp()
        assertTrue(clock.asked, "input wakes it")
        job.cancel()
    }

    @Test fun herCalmAuraStepsAndRests() = loop { clock ->
        var frames = 0
        val job = launch { auraClock(calm = { true }) { frames++ } }
        settle()
        clock.draw(0); settle()
        // Calm, it waits its step before asking again.
        delay(60); settle()
        assertTrue(clock.asked, "a calm aura asks again after its step")
        rest()
        clock.draw(16)
        delay(120); settle()
        assertFalse(clock.asked, "at rest a calm aura asks for nothing either")
        wakeUp()
        assertTrue(clock.asked)
        assertEquals(2, frames)
        job.cancel()
    }

    @Test fun herRoomStillAtRestWritesNothing() = loop { clock ->
        var steps = 0
        val job = launch { roomClock(moving = { false }) { steps++ } }
        delay(350); settle()
        assertTrue(steps >= 2, "awake and still, her room steps ten times a second: $steps")
        assertFalse(clock.asked, "a still room asks for no frame of its own")
        rest()
        delay(150) // a step under way finishes
        val atRest = steps
        delay(400); settle()
        assertEquals(atRest, steps, "at rest her room writes nothing")
        wakeUp()
        delay(250); settle()
        assertTrue(steps > atRest, "input takes her room up again")
        job.cancel()
    }

    @Test fun herMindHoldsAtRestAndTakesUpWhereSheWas() = loop { clock ->
        // the textbook branch's studio (2026-12-08): her beat ran on at rest, and she fell asleep inside the rest window,
        // typing her line there; held, she says and does nothing until someone is back, and her clocks lose the time held
        var beats = 0
        val held = ArrayList<Double>()
        val job = launch { mindBeat(rested = { held += it }) { beats++ } }
        delay(1_250); settle()
        assertEquals(2, beats, "awake, her mind beats every half second")
        assertTrue(held.isEmpty(), "awake, nothing is held")
        rest()
        delay(3_000); settle()
        assertEquals(2, beats, "at rest she says and does nothing, even the beat under way as the rest began")
        assertFalse(clock.asked, "and asks for no frame")
        wakeUp()
        assertEquals(1, held.size, "waking, the time held is given back to her clocks once")
        assertTrue(held[0] > 0.0)
        delay(750); settle()
        assertEquals(3, beats, "and she beats on from there")
        job.cancel()
    }

    @Test fun herRoomMovingRestsAndTakesUpWithNoJump() = loop { clock ->
        val dts = ArrayList<Float>()
        val job = launch { roomClock(moving = { true }) { dts += it } }
        settle()
        clock.draw(0); settle(); clock.draw(16); settle(); clock.draw(32); settle()
        assertEquals(3, dts.size)
        listOf(1f / 60f, .016f, .016f).zip(dts).forEach { (want, got) -> assertEquals(want, got, 1e-6f, "awake, each frame's own time") }
        rest()
        clock.draw(48); settle() // asked before the rest
        assertFalse(clock.asked, "at rest a moving room asks for no frame")
        delay(100); settle()
        assertFalse(clock.asked)
        wakeUp()
        assertTrue(clock.asked, "input takes it up")
        clock.draw(60_000); settle()
        assertEquals(1f / 60f, dts.last(), 1e-6f, "the first frame back is a frame's step, never the minute held")
        job.cancel()
    }

    @Test fun theGiftStopsTurningAtRestAndTurnsOnFromThere() = loop { clock ->
        val turned = ArrayList<Float>()
        val job = launch { giftTurn { turned += it } }
        settle()
        assertTrue(clock.asked, "awake, the gift asks for its frame")
        clock.draw(System.nanoTime() / 1_000_000L - 1_000L); settle()
        rest()
        delay(40); settle()
        // A frame asked for before the rest may still be drawn; then nothing.
        if (clock.asked) { clock.draw(System.nanoTime() / 1_000_000L - 1_000L); settle(); delay(40); settle() }
        assertFalse(clock.asked, "at rest the gift asks for no frame")
        val before = turned.last()
        delay(500); settle()
        assertFalse(clock.asked)
        wakeUp()
        assertTrue(clock.asked, "input turns it on")
        clock.draw(System.nanoTime() / 1_000_000L - 1_000L); settle()
        val after = turned.last()
        assertTrue(after - before < .3f, "it turns on from where it stopped, not by the half second held: $before → $after")
        job.cancel()
    }

    @Test fun theWaitingRingHoldsAtRestAndBreathesOnFromThere() = loop { _ ->
        val elapsed = ArrayList<Long>()
        val job = launch { waitingBreath { elapsed += it } }
        delay(200); settle()
        assertTrue(elapsed.size >= 2, "awake, the ring breathes twenty steps a second: ${elapsed.size}")
        rest()
        delay(80) // a step under way finishes
        val atRest = elapsed.size
        val before = elapsed.last()
        delay(600); settle()
        assertEquals(atRest, elapsed.size, "at rest the ring writes nothing")
        wakeUp()
        delay(20); settle()
        assertTrue(elapsed.size > atRest, "input wakes it")
        val after = elapsed[atRest]
        assertTrue(after - before < 300, "it breathes on from where it held, not by the 600 ms held: $before → $after ms")
        job.cancel()
    }

    /** Draws every frame asked for over [ms] of real time, as a window would. */
    private suspend fun HandClock.pump(ms: Long) {
        val until = System.nanoTime() + ms * 1_000_000L
        while (System.nanoTime() < until) {
            if (asked) draw(System.nanoTime() / 1_000_000L)
            delay(5)
            settle()
        }
    }

    private fun copy(crew: ChessyCrew) = Box(0f, 0f, 10f, 10f).let { ChessyCrew.Copy(1, it, it, Side.RIGHT, crew.clock(), "Searching cards") }

    @Test fun herCopiesAskForFramesOnlyWhileTheyBlink() = loop { clock ->
        val crew = ChessyCrew()
        val c = copy(crew)
        crew.copies += c
        val shown = ArrayList<Float>()
        val job = launch { crewClock(crew) { t -> shown += ChessyCrewPlan.shown(t, c.came, c.goes) } }
        settle()
        assertTrue(clock.asked, "a copy blinking in asks for frames")
        clock.pump(ChessyCrewPlan.BLINK_MS + 60)
        assertEquals(1f, shown.last(), "the blink ends drawn whole")
        assertFalse(clock.asked, "standing beside her work, a copy asks for no frame: she is drawn the same whatever the time")
        val standing = shown.size
        delay(300); settle()
        assertFalse(clock.asked)
        assertEquals(standing, shown.size, "and the clock is not given again")
        // Her work done, she leaves: she stands until her blink out, blinks, and is let go.
        c.goes = crew.clock() + ChessyCrewPlan.BLINK_MS + 150
        settle()
        assertFalse(clock.asked, "nothing to draw until her leaving starts")
        clock.pump(ChessyCrewPlan.BLINK_MS + 300)
        assertTrue(crew.copies.isEmpty(), "she is let go")
        assertTrue(job.isCompleted, "and the clock ends with the last copy")
        assertTrue(shown.any { it in 0.01f..0.99f }, "her leaving was drawn as a blink: $shown")
    }

    @Test fun herCopiesAskForNothingAtRestAndStillGoOnTime() = loop { clock ->
        val crew = ChessyCrew()
        val c = copy(crew)
        crew.copies += c
        val job = launch { crewClock(crew) { } }
        clock.pump(ChessyCrewPlan.BLINK_MS + 60)
        rest()
        c.goes = crew.clock() + 250
        settle()
        val until = System.nanoTime() + 600_000_000L
        while (System.nanoTime() < until && crew.copies.isNotEmpty()) {
            assertFalse(clock.asked, "at rest her copies ask for no frame, leaving or not")
            delay(10); settle()
        }
        assertTrue(crew.copies.isEmpty(), "a copy that has left is let go on time at rest too, so none pile up through a night's crew")
        assertTrue(job.isCompleted)
    }
}

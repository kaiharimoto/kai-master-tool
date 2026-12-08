package com.kaiharimoto.mastertool.core.look.material

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The ground's time (MATERIAL.md §4.1, §5): fifteen steps a second of awake time, and nothing at all while it rests. */
class MaterialCadenceTest {
    private val p = 1_000_000_000L / 15

    @Test
    fun onCadenceEachStepSpansOneStep() {
        val c = MaterialCadence()
        c.start(0)
        assertNull(c.take(p - 1), "not due before its period")
        assertEquals(1.0, c.take(p))
        assertEquals(1.0, c.take(2 * p))
        assertEquals(p, c.dueIn(2 * p))
    }

    @Test
    fun theRemainderCarriesSoTheCadenceIsSteady() {
        val c = MaterialCadence()
        c.start(0)
        c.take(p + p / 4)
        // A quarter late, the next is still due at two periods, not two and a quarter.
        assertEquals(2 * p - (p + p / 4), c.dueIn(p + p / 4))
    }

    @Test
    fun aLateStepIsNeverMadeUpTwiceAndSpansAtMostFour() {
        val c = MaterialCadence()
        c.start(0)
        val late = 10 * p
        assertEquals(4.0, c.take(late), "a long stall spans four steps, not ten")
        assertNull(c.take(late), "and the backlog is not made up")
        assertEquals(p, c.dueIn(late))
    }

    @Test
    fun aRestIsNoTimeAndAWakeStartsTheCadenceAfresh() {
        val c = MaterialCadence()
        c.start(0)
        c.take(p)
        c.rest(p + p / 2)
        assertTrue(c.resting)
        assertEquals(Long.MAX_VALUE, c.dueIn(p * 1000))
        assertNull(c.take(p * 1000), "no step while resting")
        val night = p + p / 2 + 8L * 3600 * 1_000_000_000
        assertEquals(p + p / 2, c.awake(night), "the night is no time")
        c.wake(night)
        assertNull(c.take(night + p - 1))
        assertEquals(1.0, c.take(night + p), "the first step after a wake spans one step")
        assertEquals(p + p / 2 + p, c.awake(night + p))
    }

    @Test
    fun oneStepIsMaterialJsTime() {
        assertEquals(2.2 / 15, MaterialCadence.groundDt(MaterialSettings.KAI, 1.0, 1.0))
        assertEquals(2.2 * 0.4 / 15, MaterialCadence.groundDt(MaterialSettings.KAI, 0.4, 1.0))
        assertEquals(1.0 / 15, MaterialCadence.awakeDt(1.0))
    }
}

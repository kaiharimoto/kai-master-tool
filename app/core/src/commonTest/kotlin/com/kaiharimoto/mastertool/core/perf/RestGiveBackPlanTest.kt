package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.perf.RestGiveBackPlan.Flags
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class RestGiveBackPlanTest {
    /** The JVM's check on every step: a lower bound above the upper one is refused. */
    private fun apply(from: Flags, steps: List<Pair<String, String>>): Flags {
        var min = from.minFree
        var max = from.maxFree
        var periodic = from.periodicMs
        for ((name, value) in steps) {
            when (name) {
                RestGiveBackPlan.MIN_FREE -> { val v = value.toInt(); assertTrue(v <= max, "MinHeapFreeRatio $v set above $max"); min = v }
                RestGiveBackPlan.MAX_FREE -> { val v = value.toInt(); assertTrue(v >= min, "MaxHeapFreeRatio $v set below $min"); max = v }
                RestGiveBackPlan.PERIODIC -> periodic = value.toLong()
                else -> error("unknown option $name")
            }
        }
        return Flags(min, max, periodic)
    }

    @Test
    fun goingToRestLowersTheLowerBoundFirst() {
        val steps = RestGiveBackPlan.steps(RestGiveBackPlan.JDK_DEFAULTS, RestGiveBackPlan.AT_REST)
        assertEquals(listOf("MinHeapFreeRatio" to "10", "MaxHeapFreeRatio" to "30", "G1PeriodicGCInterval" to "300000"), steps)
        assertEquals(RestGiveBackPlan.AT_REST, apply(RestGiveBackPlan.JDK_DEFAULTS, steps))
    }

    @Test
    fun wakingRaisesTheUpperBoundFirst() {
        val steps = RestGiveBackPlan.steps(RestGiveBackPlan.AT_REST, RestGiveBackPlan.JDK_DEFAULTS)
        assertEquals(listOf("MaxHeapFreeRatio" to "70", "MinHeapFreeRatio" to "40", "G1PeriodicGCInterval" to "0"), steps)
        assertEquals(RestGiveBackPlan.JDK_DEFAULTS, apply(RestGiveBackPlan.AT_REST, steps))
    }

    @Test
    fun everyPairOfValidSettingsIsReachedWithoutARefusal() {
        val all = buildList { for (min in 0..100 step 5) for (max in min..100 step 5) add(Flags(min, max, 0L)) }
        for (from in all) for (to in all) assertEquals(to, apply(from, RestGiveBackPlan.steps(from, to)), "$from → $to")
    }

    @Test
    fun aTargetThatContradictsItselfIsRefusedBeforeAnythingIsSet() {
        assertFailsWith<IllegalArgumentException> { RestGiveBackPlan.steps(RestGiveBackPlan.JDK_DEFAULTS, Flags(50, 30, 0L)) }
    }

    @Test
    fun theWordsSayWhatIsSet() {
        assertEquals("heap kept 10–30 % free, a collection every 5.0 min with none other", RestGiveBackPlan.words(RestGiveBackPlan.AT_REST))
        assertEquals("heap kept 40–70 % free, no periodic collection", RestGiveBackPlan.words(RestGiveBackPlan.JDK_DEFAULTS))
    }
}

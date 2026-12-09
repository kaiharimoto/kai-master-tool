package com.kaiharimoto.neue.perf

import com.kaiharimoto.mastertool.core.perf.RestGiveBackPlan
import com.sun.management.HotSpotDiagnosticMXBean
import java.lang.management.ManagementFactory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The running JVM takes the rest's settings and gives the started ones back (`docs/PERFORMANCE.md` §2.2j): all three are
 * `manageable`, so the desktop app changes them with no launcher option, and a JVM that refused one would be said in the log.
 */
class RestGiveBackTest {
    private val bean = ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean::class.java)

    @Test
    fun theJvmTakesTheRestsSettingsAndGivesTheStartedOnesBack() {
        val started = RestGiveBack.read(bean)
        try {
            assertTrue(RestGiveBack.set(bean, started, RestGiveBackPlan.AT_REST), "the JVM refused a setting at rest")
            assertEquals(RestGiveBackPlan.AT_REST, RestGiveBack.read(bean))
        } finally {
            assertTrue(RestGiveBack.set(bean, RestGiveBack.read(bean), started), "the JVM refused the started settings back")
        }
        assertEquals(started, RestGiveBack.read(bean))
    }

    @Test
    fun allThreeAreManageable() {
        for (name in listOf(RestGiveBackPlan.MIN_FREE, RestGiveBackPlan.MAX_FREE, RestGiveBackPlan.PERIODIC)) {
            assertTrue(bean.getVMOption(name).isWriteable, "$name is not manageable on this JVM")
        }
    }
}

package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.perf.MemoryGuard.Act
import com.kaiharimoto.mastertool.core.perf.MemoryGuard.Memory
import com.kaiharimoto.mastertool.core.perf.MemoryGuard.Scene
import kotlin.test.Test
import kotlin.test.assertEquals

class MemoryGuardTest {
    // kai's PC: 16 GB, a commit limit of 65,369 MB
    private val kai = MemoryGuard.limits(16_217, 65_369)
    private val idle = Scene(idle = true, busy = false)
    private val using = Scene(idle = false, busy = false)
    private val hour = 60 * 60_000L

    @Test
    fun kaisThresholds() {
        assertEquals(4_096, kai.warnMb)
        assertEquals(8_192, kai.restartMb)
        assertEquals(49_026, kai.ceilingMb)
        // a big machine scales them
        assertEquals(MemoryGuard.Limits(16_384, 32_768, 98_304), MemoryGuard.limits(65_536, 131_072))
        // no commit limit known: twice the memory stands in
        assertEquals(24_325, MemoryGuard.limits(16_217, null).ceilingMb)
    }

    @Test
    fun underTheWarningNothingHappens() {
        assertEquals(Act.NONE, MemoryGuard.decide(900, kai, idle, Memory(), 0))
    }

    @Test
    fun theWarningIsWrittenOnce() {
        assertEquals(Act.WARN, MemoryGuard.decide(5_000, kai, using, Memory(), 0))
        assertEquals(Act.NONE, MemoryGuard.decide(5_000, kai, using, MemoryGuard.after(Memory(), Act.WARN, 0), 60_000))
    }

    @Test
    fun overTheRestartWithNobodyThereItRestarts() {
        assertEquals(Act.RESTART, MemoryGuard.decide(9_000, kai, idle, Memory(), 0))
    }

    @Test
    fun overTheRestartWhileSomeoneWorksItOnlySaysSoHourly() {
        assertEquals(Act.NOTE, MemoryGuard.decide(9_000, kai, using, Memory(), 0))
        val noted = MemoryGuard.after(Memory(), Act.NOTE, 0)
        assertEquals(Act.NONE, MemoryGuard.decide(9_000, kai, using, noted, hour - 1))
        assertEquals(Act.NOTE, MemoryGuard.decide(9_000, kai, using, noted, hour))
        // idle but busy (Ai running, a crew, a recording): never cut short
        assertEquals(Act.NOTE, MemoryGuard.decide(9_000, kai, Scene(idle = true, busy = true), Memory(), 0))
    }

    @Test
    fun pastTheCeilingItRestartsEvenInUse() {
        assertEquals(Act.RESTART, MemoryGuard.decide(50_000, kai, Scene(idle = false, busy = true), Memory(), 0))
    }

    @Test
    fun twoRestartsInSixHoursAndItOnlyNotes() {
        val twice = Memory(warned = true, restarts = listOf(0L, hour))
        assertEquals(Act.NOTE, MemoryGuard.decide(9_000, kai, idle, twice, 2 * hour))
        assertEquals(Act.NOTE, MemoryGuard.decide(50_000, kai, idle, twice, 2 * hour))
        // the window passes: it may restart again
        assertEquals(Act.RESTART, MemoryGuard.decide(9_000, kai, idle, twice, 7 * hour))
    }
}

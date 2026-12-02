package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Sleep's own profile (2026-12, `W.md` §12.6–12.7): kept clean, a cap that needs a price, the person's alone. */
class SleepProfileTest {
    @Test
    fun theDefaultIsTheSleepAsBeforeTheProfile() {
        val p = SleepProfile()
        assertEquals(10, p.minutes)
        assertEquals("medium", p.effort)
        assertTrue(p.merges && p.distils)
        assertEquals(0.0, p.dollars)
        assertFalse(p.capReached(1_000.0), "no cap")
    }

    @Test
    fun itIsKeptCleanAndNeverRunsNothing() {
        val p = SleepProfile(minutes = 9_999, dollars = -3.0, connection = "  c1 ", effort = "bogus", merges = false, distils = false).sanitised()
        assertEquals(SleepProfile.MAX_MINUTES, p.minutes)
        assertEquals(0.0, p.dollars)
        assertEquals("c1", p.connection)
        assertEquals("medium", p.effort)
        assertTrue(p.merges, "a profile with no part runs the merges")
        assertEquals(0.0, SleepProfile(dollars = Double.NaN).sanitised().dollars)
    }

    @Test
    fun aCapStopsAtItsPriceAndNeedsOne() {
        val p = SleepProfile(dollars = 0.5)
        assertFalse(p.capReached(0.49))
        assertTrue(p.capReached(0.5))
        assertNotNull(SleepProfile.refusal(p, priced = false))
        assertNull(SleepProfile.refusal(p, priced = true))
        assertNull(SleepProfile.refusal(SleepProfile(), priced = false), "no cap, no price needed")
        assertEquals("20 min, at most $0.50 · merges · on the panel's connection, thinking high", SleepProfile(20, 0.5, effort = "high", distils = false).words())
    }

    @Test
    fun itIsTheSafeguardOfThePersonAndAnOlderDocumentReadsTheDefault() {
        assertTrue("ai.sleep" in AiSettings.GUARDS)
        val old = """{"ai":{"connections":[{"id":"c1","provider":"anthropic","model":"claude-opus-5-5"}],"active":"c1"}}"""
        val read = Json { ignoreUnknownKeys = true }.decodeFromString(NeuePreferences.serializer(), old).sanitised()
        assertEquals(SleepProfile(), read.ai.sleep)
    }
}

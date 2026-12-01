package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/**
 * The review of 2aeebc15: a line's measured rate is a proof — a guide entry that writes it passes `Evidence.judge` from the
 * brain's record on this deck print, stamped with the print and the effects, and goes stale when either moves.
 */
class LineReachProofTest {
    private val record = BrainCheck("p:line-1", "line", "lp", "print-1", "measured", "followed in 39 of 50", 1L, seed = 7, followed = 39, decided = 50, library = "abcdef012345")
    private val entry = "The Pond Net line gets there 78 % of the time."

    @Test
    fun aMeasuredRateVouchesForTheGuideOnThisPrintOnly() {
        val sources = BrainChecks.sources(listOf(record), "print-1")
        assertEquals(Evidence.LINE_REACH, sources.single().tool)
        val v = assertIs<Evidence.Verdict.Proved>(Evidence.judge(entry, sources, "print-1", 5L))
        val proof = v.proven.proofs.single()
        assertEquals(Evidence.LINE_REACH, proof.tool)
        assertEquals("print-1", proof.deck)
        assertEquals("abcdef012345", proof.library)
        // Stale with the print, and with the written effects.
        assertEquals(Proven.Status.STALE, Ledger.staleAgainst(listOf(v.proven), "print-2").single().status)
        assertEquals(Proven.Status.STALE, Ledger.staleAgainst(listOf(v.proven), "print-1", library = "000000000000").single().status)
        // Another print's record is no source; nothing else computed it, so the line's number is refused.
        assertTrue(BrainChecks.sources(listOf(record), "print-2").isEmpty())
        assertIs<Evidence.Verdict.Refused>(Evidence.judge(entry, BrainChecks.sources(listOf(record), "print-2"), "print-2", 5L))
        // A record with no hands decided, or not a line's, vouches for nothing.
        assertTrue(BrainChecks.sources(listOf(record.copy(decided = 0), record.copy(kind = "card")), "print-1").isEmpty())
    }
}

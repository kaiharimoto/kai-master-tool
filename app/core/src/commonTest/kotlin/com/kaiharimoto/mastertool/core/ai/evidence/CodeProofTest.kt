package com.kaiharimoto.mastertool.core.ai.evidence

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.4d: a number Ai's code computed vouches only where the caller says it is admitted, is said apart, never raises CHECKED, and goes stale unmounted. */
class CodeProofTest {
    private val entry = "Ash is in the opening hand 33.76% of the time."
    private val answer = Evidence.codeLine("odds", 3, "1a2b3c4d5e6f7788") + "\nodds@3\nAnswer: 0.3376"
    private val src = Evidence.Source(Evidence.CODE_RUN, "{}", answer)

    @Test
    fun itVouchesOnlyWhenAdmittedAndIsSaidApart() {
        assertTrue(Evidence.judge(entry, listOf(src), "p", 0) is Evidence.Verdict.Refused, "by default Ai's code vouches for nothing")
        val v = Evidence.judge(entry, listOf(src), "p", 0, admitted = { true }) as Evidence.Verdict.Proved
        val proof = v.proven.proofs.single()
        assertEquals("odds@3#1a2b3c4d5e6f", proof.code)
        assertEquals("p", proof.deck, "stale with the deck")
        assertEquals("computed by Ai's code (odds@3)", Evidence.proofWords(proof))
        assertTrue(Evidence.byCode(v.proven))
        // Never the brain's CHECKED.
        val item = BrainItems.guide(listOf(entry), listOf(v.proven)).single()
        assertEquals(BrainState.SHOWN, item.state)
        assertTrue("Ai's code" in item.why)
        // A line with no package mark is no code proof, admitted or not.
        assertTrue(Evidence.judge(entry, listOf(src.copy(content = "Answer: 0.3376")), "p", 0, admitted = { true }) is Evidence.Verdict.Refused)
    }

    @Test
    fun unmountedItsNumbersGoStale() {
        val v = (Evidence.judge(entry, listOf(src), "p", 0, admitted = { true }) as Evidence.Verdict.Proved).proven
        val app = Proven("Other 50%.", listOf(Proof("hand_odds", "{}")))
        assertEquals(listOf(v, app), Evidence.unmounted(listOf(v, app), setOf("odds@3#1a2b3c4d5e6f")))
        val after = Evidence.unmounted(listOf(v, app), emptySet())
        assertEquals(Proven.Status.STALE, after[0].status)
        assertEquals(Proven.Status.CHECKED, after[1].status, "the app's own never")
    }
}

/** The review of 7e31419e (5): switching Ai's code off as a proof stales every entry it vouched for, and only those. */
class CodeOffTest {
    @Test
    fun switchingOffStalesOnlyCodesProofs() {
        val code = Proven("By code 30%.", listOf(Proof("code_run", "{}", code = "odds@1#1a2b3c4d5e6f")))
        val app = Proven("By the app 40%.", listOf(Proof("hand_odds", "{}")))
        val off = Evidence.codeOff(listOf(code, app))
        assertEquals(Proven.Status.STALE, off[0].status)
        assertEquals(Proven.Status.CHECKED, off[1].status)
    }
}

package com.kaiharimoto.mastertool.core.ai.advisor

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** O.3b: Anthropic's advisor, offered only on a valid priced pair, set once a conversation, its cost counted whole. */
class AdvisorTest {
    private val CHAT = com.kaiharimoto.mastertool.core.ai.AiSession.MODE_CHAT
    private val priced: (String) -> Boolean = { Prices.of("anthropic", it) != null }

    @Test
    fun thePairsAreTheReferencesTable() {
        assertTrue(Advisor.valid("claude-opus-5-5", "claude-fable-5-2"))
        assertTrue(Advisor.valid("claude-opus-5-5", "claude-opus-5"))
        assertFalse(Advisor.valid("claude-opus-5-5", "claude-opus-4-8"), "an Opus 5.5 executor takes only 5-family advisors")
        // Fable and Mythos 5.2 executors take only Fable or Mythos 5.2.
        assertTrue(Advisor.valid("claude-fable-5-2", "claude-mythos-5-2"))
        assertFalse(Advisor.valid("claude-fable-5-2", "claude-fable-5-1"))
        assertFalse(Advisor.valid("claude-mythos-5-2", "claude-opus-5-5"))
        // Sonnet 5.5 refuses Opus 4.x and Sonnet 5 advisors.
        assertFalse(Advisor.valid("claude-sonnet-5-5", "claude-opus-4-8"))
        assertFalse(Advisor.valid("claude-sonnet-5-5", "claude-sonnet-5"))
        assertTrue(Advisor.valid("claude-sonnet-5-5", "claude-sonnet-5-5"))
        // Dated and windowed ids read as their model; a model the table lacks is never paired.
        assertTrue(Advisor.valid("claude-haiku-4-5-20251001", "claude-sonnet-4-6"))
        assertTrue(Advisor.valid("claude-opus-5-5[1m]", "claude-opus-5-5"))
        assertFalse(Advisor.valid("gpt-5", "claude-opus-5-5"))
    }

    @Test
    fun offeredOnlyOnAnthropicOnAValidPricedPair() {
        assertEquals("claude-fable-5-2", Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", null, CHAT, priced = priced))
        assertNull(Advisor.offer("openai", "claude-opus-5-5", "claude-fable-5-2", null, CHAT, priced = priced))
        assertNull(Advisor.offer("anthropic", "claude-opus-5-5", "claude-opus-4-8", null, CHAT, priced = priced))
        assertNull(Advisor.offer("anthropic", "claude-opus-5-5", "", null, CHAT, priced = priced))
        assertNull(Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", null, CHAT) { it != "claude-fable-5-2" }, "an unpriced advisor would go uncounted")
    }

    /** The review of the plan, 3: a conversation that used one advisor is never offered another. */
    @Test
    fun aConversationKeepsTheAdvisorItFirstUsed() {
        // The setting changed after the first request: the conversation keeps its own.
        assertEquals("claude-fable-5-2", Advisor.offer("anthropic", "claude-fable-5-2", "claude-mythos-5-2", "claude-fable-5-2", CHAT, priced = priced))
        assertEquals("claude-opus-5-5", Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", "claude-opus-5-5", CHAT, priced = priced))
        // Turned off in Settings: still sent, since a pending call needs the tool and dropping it is an edit.
        assertEquals("claude-opus-5-5", Advisor.offer("anthropic", "claude-opus-5-5", "", "claude-opus-5-5", CHAT, priced = priced))
    }

    /** The review of the plan, 1: an advisor iteration's tokens are priced at the advisor's model, beside the executor's. */
    @Test
    fun aRoundWithAnAdvisorCostsBothModelsParts() {
        val own = Usage(input = 10_000, output = 2_000)
        val advice = Usage(input = 20_000, output = 1_000)
        val u = Advisor.fold("anthropic", "claude-sonnet-5-5", own, listOf(Advisor.Iteration("claude-opus-5-5", advice)))
        assertEquals(30_000, u.input)
        assertEquals(3_000, u.output)
        val expected = Prices.cost(Prices.of("anthropic", "claude-sonnet-5-5")!!, own) + Prices.cost(Prices.of("anthropic", "claude-opus-5-5")!!, advice)
        assertTrue(abs(u.costUsd!! - expected) < 1e-9, "${u.costUsd} vs $expected")
        // Priced at the executor's rate alone it would be less: the advisor's own rate is what counts.
        assertTrue(u.costUsd!! > Prices.cost(Prices.of("anthropic", "claude-sonnet-5-5")!!, u.copy(costUsd = null)))
        // An advisor with no price: no cost at all, never an under-count.
        assertNull(Advisor.fold("anthropic", "claude-sonnet-5-5", own, listOf(Advisor.Iteration("claude-unknown", advice))).costUsd)
        // No advisor call: the round's tokens as they were, priced at the executor's rate (the review of 46658159).
        assertEquals(own.copy(costUsd = Prices.cost(Prices.of("anthropic", "claude-sonnet-5-5")!!, own)), Advisor.fold("anthropic", "claude-sonnet-5-5", own, emptyList()))
    }

    /** h2b's review: the advisor reads the whole transcript, so it is never offered where something is held out or a seat is alone. */
    @Test
    fun neverOfferedInAStudyPrinciplesAMatchTheTableOrACrewTask() {
        listOf(
            com.kaiharimoto.mastertool.core.ai.AiSession.MODE_COURSE, com.kaiharimoto.mastertool.core.ai.AiSession.MODE_PRINCIPLES,
            com.kaiharimoto.mastertool.core.ai.AiSession.MODE_MATCH, com.kaiharimoto.mastertool.core.ai.AiSession.MODE_DUEL,
            com.kaiharimoto.mastertool.core.ai.AiSession.MODE_AGENT,
        ).forEach { m -> assertNull(Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", "claude-fable-5-2", mode = m, priced = priced), m) }
        assertEquals("claude-fable-5-2", Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", null, mode = com.kaiharimoto.mastertool.core.ai.AiSession.MODE_CHAT, priced = priced))
    }

    /** The review of 46658159: every round on the advisor's path priced, and the advisor's reading never the executor's window. */
    @Test
    fun everyRoundIsPricedAndTheAdvisorsReadingIsNotTheWindow() {
        val own = Usage(input = 10_000, output = 500, cacheRead = 40_000)
        val plain = Advisor.fold("anthropic", "claude-opus-5-5", own, emptyList())
        assertTrue((plain.costUsd ?: 0.0) > 0.0, "a round without an advisor call still has its price")
        assertEquals(own.read, plain.window)
        val advised = Advisor.fold("anthropic", "claude-opus-5-5", own, listOf(Advisor.Iteration("claude-fable-5-2", Usage(input = 50_000, output = 800))))
        assertEquals(own.read + 50_000, advised.read, "its reading is in what the run read")
        assertEquals(own.read, advised.window, "and never in the executor's window")
        val total = plain + advised
        assertEquals(plain.costUsd!! + advised.costUsd!!, total.costUsd!!, 1e-12)
        assertEquals(50_000, total.advisorRead)
    }

    /** The review of 46658159: never first offered mid-way; a conversation that began with it keeps it. */
    @Test
    fun theAdvisorIsOfferedOnlyFromAConversationsStart() {
        assertEquals("claude-fable-5-2", Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", null, CHAT, answered = false, priced = priced))
        assertNull(Advisor.offer("anthropic", "claude-opus-5-5", "claude-fable-5-2", null, CHAT, answered = true, priced = priced), "never added mid-way")
        assertEquals("claude-fable-5-2", Advisor.offer("anthropic", "claude-opus-5-5", "", "claude-fable-5-2", CHAT, answered = true, priced = priced), "kept once set")
    }
}

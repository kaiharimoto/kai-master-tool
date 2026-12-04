package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The start card's orders (the provider mix): kai's example — Claude Code alone decides, DeepSeek alone writes — in two clicks. */
class StartOrdersTest {
    private val cli = AiConnection("cc", "claude-code", model = "claude-opus-4-8")
    private val ds = AiConnection("ds", "compatible", model = "deepseek-flash")
    private val grok = AiConnection("gk", "compatible", model = "grok-4.7")
    private val all = listOf(ds, cli, grok)

    @Test
    fun theDefaultIsThePanelsFirstThenTheRest() {
        assertEquals(listOf("cc", "ds", "gk"), StartOrders.steps(StartOrders.default(all, "cc")).map { it.connection })
    }

    @Test
    fun kaisExampleTakesAClickAnOrder() {
        val base = StartOrders.default(all, "cc")
        val decides = StartOrders.steps(StartOrders.only(base, "cc"))
        val writes = StartOrders.steps(StartOrders.only(base, "ds"))
        assertEquals(listOf(RouteStep("cc")), decides)
        assertEquals(listOf(RouteStep("ds")), writes)
        assertTrue(StartOrders.oneMaker(decides, all), "one maker decides: outside-sourced drafts wait")
        assertFalse(StartOrders.oneMaker(StartOrders.steps(base), all))
    }

    @Test
    fun aStepKeepsItsModelAndRowsMove() {
        val rows = StartOrders.default(all, "cc").map { if (it.connection == "ds") it.copy(model = "deepseek-v4-pro") else it }
        assertEquals("deepseek-v4-pro", StartOrders.steps(rows).first { it.connection == "ds" }.model)
        assertEquals(listOf("ds", "cc", "gk"), StartOrders.move(rows, 1, -1).map { it.connection })
        assertEquals(rows, StartOrders.move(rows, 0, -1))
    }
}

/** The provider mix's prices: DeepSeek and Grok only on their own hosts, Grok's long prompts at the higher rate. */
class MixPricesTest {
    private fun at(base: String, model: String) = com.kaiharimoto.mastertool.core.prefs.AiConnection("x", "compatible", model = model, baseUrl = base)

    @Test
    fun pricedByTheirOwnHostAlone() {
        val P = com.kaiharimoto.mastertool.core.ai.providers.Prices
        assertEquals(0.30, P.of(at("https://api.deepseek.com/v1", "deepseek-flash"))!!.input)
        assertEquals(P.of(at("https://api.deepseek.com", "deepseek-flash")), P.of(at("https://api.deepseek.com", "deepseek-v4-flash")))
        assertEquals(3.96, P.of(at("https://api.deepseek.com", "deepseek-v4-pro"))!!.output)
        assertEquals(null, P.of(at("https://openrouter.example/v1", "deepseek-flash")), "another host bills its own rates")
        val grok = P.of(at("https://api.x.ai/v1", "grok-4.7"))!!
        val short = com.kaiharimoto.mastertool.core.ai.Usage(input = 100_000, output = 1_000_000)
        val long = com.kaiharimoto.mastertool.core.ai.Usage(input = 200_000, output = 1_000_000)
        assertEquals(6.0 + 0.2, P.cost(grok, short), 1e-9)
        assertEquals(12.0 + 0.8, P.cost(grok, long), 1e-9)
        assertEquals(1.25, P.of(at("https://api.x.ai/v1", "grok-4.20-0309-reasoning"))!!.input)
    }
}

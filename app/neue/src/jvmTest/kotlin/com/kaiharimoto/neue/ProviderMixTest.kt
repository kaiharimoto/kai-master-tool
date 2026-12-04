package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** The provider mix on the real app (2026-12): a campaign's order decides the connection, and who may decide is its order. */
class ProviderMixTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val cli = AiConnection("cc", "claude-code", model = "claude-opus-4-8")
    private val ds = AiConnection("ds", "compatible", model = "deepseek-flash", baseUrl = "https://api.deepseek.com")

    private fun setUp(): NeueHolders {
        val h = TestHolders.make(scope)
        h.neue.update {
            it.copy(ai = it.ai.copy(
                heavySwarm = true, connections = listOf(cli, ds), active = cli.id,
                // A custom worker route on the CLI, Claude's family: inside a campaign it never moves the connection.
                routes = RoutePrefs(Routes.CUSTOM, mapOf(Roles.WORKER.name to Route(family = "haiku"))), routeConnections = mapOf(Roles.WORKER.name to cli.id),
            ))
        }
        h.ai.crews.listModelsFor = { c -> if (c.id == cli.id) listOf("claude-haiku-4-5", "claude-opus-4-8") else listOf("deepseek-flash", "deepseek-v4-pro") }
        return h
    }

    @Test
    fun insideACampaignTheOrderDecidesTheConnection() = runBlocking {
        val h = setUp()
        // Outside a campaign the custom route stands: the CLI's newest Haiku.
        val crew = h.ai.crews.route(Roles.WORKER, ds) as Routes.Resolved.To
        assertEquals("cc" to "claude-haiku-4-5", crew.connection.id to crew.model)
        // Inside, the step's connection stays; its own model, or the step's pin over the route's.
        val own = h.ai.crews.route(Roles.WORKER, ds, campaignPin = "") as Routes.Resolved.To
        assertEquals("ds" to "deepseek-flash", own.connection.id to own.model)
        val pinned = h.ai.crews.route(Roles.WORKER, ds, campaignPin = "deepseek-v4-pro") as Routes.Resolved.To
        assertEquals("ds" to "deepseek-v4-pro", pinned.connection.id to pinned.model)
    }

    @Test
    fun anOrderThePersonSetIsTheWholeListOfWhoDecides() {
        val h = setUp()
        val c = h.swarm.campaigns.start("deck-mix-" + java.util.UUID.randomUUID().toString().take(6), "", "Mix", decides = listOf(RouteStep("cc")), writes = listOf(RouteStep("ds")))
        h.swarm.campaigns.stop(c.id)
        assertEquals(listOf("cc"), h.swarm.keeperCandidates(c.id).map { it.connection }, "DeepSeek never ends up an advisor")
        assertEquals(listOf("ds"), h.swarm.campaigns.campaign(c.id)!!.failover["worker"]!!.map { it.connection })
    }
}

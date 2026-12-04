package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** Phase O, O.3c: routes — the panel's by default, a family resolved against the live list, never a guessed model. */
class RoutesTest {
    private val panel = AiConnection("p", "anthropic", model = "claude-opus-5-5")
    private val other = AiConnection("o", "openai", model = "gpt-6-sol")
    private val live = listOf("claude-haiku-4-5-20251001", "claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-4-8", "claude-opus-5-5", "claude-fable-5-2")

    @Test
    fun theNewestOfAFamilyIsReadOffItsVersion() {
        assertEquals("claude-opus-5-5", Routes.newest(live, "opus"))
        assertEquals("claude-haiku-5-5", Routes.newest(live, "haiku"))
        assertEquals("claude-fable-5-2", Routes.newest(live, "fable"))
        assertEquals("claude-opus-5-5", Routes.newest(listOf("claude-opus-5-5-20261101", "claude-opus-5-5"), "opus"), "undated above dated")
        assertEquals(null, Routes.newest(listOf("gpt-6-sol"), "opus"))
        assertEquals("opus", Routes.newest(Routes.FAMILIES, "opus"), "Claude Code's own names")
    }

    /** The review of the O.3 plan: nothing changes what the person pays until they choose. */
    @Test
    fun theDefaultIsThePanelUnchanged() {
        assertEquals(Routes.SAME, AiPrefs().routes.preset)
        Routes.ROLES.forEach { role ->
            val r = assertIs<Routes.Resolved.To>(Routes.resolve(Routes.routeFor(RoutePrefs(), role), listOf(panel), panel) { error("never read") })
            assertSame(panel, r.connection)
            assertEquals(panel.model, r.model)
            assertEquals("", r.effort)
        }
    }

    @Test
    fun aPresetResolvesNowAndSaysItsPriceOrThatItIsUnknown() {
        val balanced = RoutePrefs(Routes.BALANCED)
        val scout = assertIs<Routes.Resolved.To>(Routes.resolve(Routes.routeFor(balanced, "scout"), listOf(panel), panel) { live })
        assertEquals("claude-haiku-5-5", scout.model)
        assertEquals("low", scout.effort)
        val advisor = assertIs<Routes.Resolved.To>(Routes.resolve(Routes.routeFor(balanced, "advisor"), listOf(panel), panel) { live })
        assertEquals("claude-opus-5-5", advisor.model)
        assertTrue("per million tokens" in advisor.words, advisor.words)
        val best = assertIs<Routes.Resolved.To>(Routes.resolve(Routes.routeFor(RoutePrefs(Routes.BEST), "advisor"), listOf(panel), panel) { live })
        assertTrue(best.price == null || "per million" in best.words)
        val pinned = assertIs<Routes.Resolved.To>(Routes.resolve(Route(model = "claude-made-up-9"), listOf(panel), panel) { live })
        assertTrue("price unknown" in pinned.words, pinned.words)
    }

    @Test
    fun aRouteThatCannotResolveSaysWhyAndNeverGuesses() {
        assertIs<Routes.Resolved.Not>(Routes.resolve(Route(family = "opus"), listOf(panel), panel) { null })
        // Another maker's connection (the provider mix): a preset's family falls back to its own model, said — never refused.
        val fell = Routes.resolve(Route(connection = "o", family = "opus"), listOf(panel, other), panel) { listOf("gpt-6-sol") } as Routes.Resolved.To
        assertEquals("gpt-6-sol", fell.model)
        assertTrue("offers no Opus" in fell.words, fell.words)
        // Its list unread changes nothing there: the family is Claude's.
        assertEquals("gpt-6-sol", (Routes.resolve(Route(connection = "o", family = "opus"), listOf(panel, other), panel) { null } as Routes.Resolved.To).model)
        // A connection not set up on this device is read as the panel's, said so (the review of the brain's finish).
        val elsewhere = Routes.resolve(Route(connection = "x"), listOf(panel), panel) { live } as Routes.Resolved.To
        assertEquals(panel, elsewhere.connection)
        assertTrue(Routes.NOT_HERE in elsewhere.words, elsewhere.words)
        // Each device its own connection for a role; the synced route keeps the rest.
        assertEquals(Route(connection = "mine", family = "opus"), Routes.onDevice(Route(connection = "theirs", family = "opus"), "scout", mapOf("scout" to "mine")))
        assertEquals(Route(connection = "theirs"), Routes.onDevice(Route(connection = "theirs"), "scout", emptyMap()))
        assertIs<Routes.Resolved.Not>(Routes.resolve(Route(), emptyList(), null) { live })
    }

    @Test
    fun aChangeOfModelSinceTheLastStartIsSaid() {
        val seen = Routes.readSeen(Routes.writeSeen(mapOf("look-only" to mapOf("scout" to "claude-haiku-4-5", "advisor" to "claude-opus-5-5"))))
        val now = mapOf("scout" to "claude-haiku-5-5", "advisor" to "claude-opus-5-5")
        assertEquals(mapOf("scout" to ("claude-haiku-4-5" to "claude-haiku-5-5")), Routes.changed(seen, "look-only", now))
        assertEquals(emptyMap(), Routes.changed(seen, "study", now), "never started: nothing to compare")
        assertTrue(Routes.writeSeen(seen).trimStart().startsWith("{"))
        assertEquals(emptyMap(), Routes.readSeen("[1]"))
    }

    @Test
    fun theRoutesAreSafeAndThePersonsAlone() {
        val odd = RoutePrefs("whatever", mapOf("scout" to Route(family = "GPT", effort = "turbo"), "root" to Route(model = "x"))).sanitised()
        assertEquals(Routes.SAME, odd.preset)
        assertEquals(setOf("scout"), odd.roles.keys)
        assertEquals("", odd.roles.getValue("scout").family)
        assertEquals("", odd.roles.getValue("scout").effort)
        assertTrue("ai.routes" in AiSettings.GUARDS)
        assertEquals(null, Roles.named("advisor"), "a route never makes an advisor startable by name")
    }

    /** O.3c's review, 2: a dollar budget needs every model priced, and no plan's app anywhere in the crew. */
    @Test
    fun dollarsNeedEveryRoutePricedAndNoPlanAnywhere() {
        val api = AiConnection("a", "anthropic", model = "claude-opus-5-5")
        val plan = AiConnection("cc", "claude-code")
        fun to(c: AiConnection, model: String) = Routes.resolve(Route(connection = c.id, model = model), listOf(api, plan), api) { null }
        val dollars = CrewForm.Fields("brief", RunProfile.LOOK_ONLY, RunBudget.DOLLARS, "", "2", null, null)
        fun read(routes: List<Routes.Resolved>) = Routes.budgetable(api, routes).let { (priced, isPlan) -> CrewForm.read(dollars, priced, isPlan) }
        assertTrue(read(listOf(to(api, "claude-haiku-5-5"))).refusal == null, "every model priced, all on the API")
        assertTrue(read(listOf(to(api, "claude-made-up-9"))).refusal != null, "a route with no price: no dollar budget")
        val onPlan = read(listOf(to(api, "claude-haiku-5-5"), to(plan, "opus")))
        assertEquals(CrewForm.read(dollars, priced = true, plan = true).refusal, onPlan.refusal, "a route on a plan's app: the plan's words")
        assertTrue(onPlan.refusal!!.startsWith("A plan is not billed by the call"))
    }

    @Test
    fun aCeilingIsHeldTierByTier() {
        val panel = TierCeiling(write = "allow", outward = "ask", destructive = "off")
        val route = TierCeiling(write = "ask", outward = "allow", destructive = "ask")
        assertEquals(TierCeiling("ask", "ask", "off"), panel.with(route))
        assertEquals(panel.with(route), route.with(panel))
    }

    @Test
    fun workersAreRoutedAndACampaignsOrderDecidesTheConnection() {
        assertTrue(Roles.WORKER.name in Routes.ROLES)
        assertEquals(Roles.WORKER, Routes.roleOf(Roles.WORKER.name))
        assertEquals("Workers (agents that write)", Routes.roleWords(Roles.WORKER.name))
        // The presets send workers where they send scouts.
        assertEquals(Routes.routeFor(RoutePrefs(Routes.BALANCED), Roles.SCOUT.name), Routes.routeFor(RoutePrefs(Routes.BALANCED), Roles.WORKER.name))
        val deepseek = AiConnection("ds", "compatible", model = "deepseek-flash")
        val custom = Route(connection = "p", family = "haiku", effort = "low")
        // Inside a campaign the route never moves the connection, and the step's pin wins over the route's model.
        val inside = Routes.inCampaign(custom, deepseek, pinned = "")
        val r = Routes.resolve(inside, listOf(panel, deepseek), panel) { null } as Routes.Resolved.To
        assertEquals("ds", r.connection.id)
        assertEquals("deepseek-flash", r.model)
        val pinned = Routes.resolve(Routes.inCampaign(Route(connection = "p", model = "claude-haiku-4-5"), deepseek, pinned = "deepseek-v4-pro"), listOf(panel, deepseek), panel) { null } as Routes.Resolved.To
        assertEquals("ds" to "deepseek-v4-pro", pinned.connection.id to pinned.model)
    }
}

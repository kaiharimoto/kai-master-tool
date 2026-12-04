package com.kaiharimoto.mastertool.core.ai.crew

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The routes editor (2026-12, O.3c's later slice): the person's own routes, edited role by role, kept clean. */
class RoutesEditorTest {
    @Test
    fun yourOwnStartsFromThePresetSoChoosingItChangesNothing() {
        val balanced = RoutePrefs(Routes.BALANCED)
        val own = balanced.custom()
        assertEquals(Routes.CUSTOM, own.preset)
        Routes.ROLES.forEach { role -> assertEquals(Routes.routeFor(balanced, role), Routes.routeFor(own, role), role) }
        assertEquals(own, own.custom(), "already the person's own")
        assertTrue(RoutePrefs().custom().roles.isEmpty(), "the panel's for every role, nothing to write")
    }

    @Test
    fun aRoleIsEditedCleanAndTheOthersKept() {
        val own = RoutePrefs(Routes.BALANCED).custom()
        val edited = own.withRole(Roles.SCOUT.name, Route(connection = "  c1  ", family = "Sonnet", effort = "bogus"))
        assertEquals(Route(connection = "c1", family = "sonnet"), edited.roles[Roles.SCOUT.name])
        assertEquals(own.roles[Roles.ADVISOR.name], edited.roles[Roles.ADVISOR.name])
        assertEquals(null, edited.withRole(Roles.SCOUT.name, Route()).roles[Roles.SCOUT.name], "reset to the panel's is dropped")
        assertEquals(edited, edited.withRole("planner", Route(family = "opus")), "only a route's roles (workers are one since the provider mix)")
        assertEquals(null, edited.withRole(Roles.SCOUT.name, Route(family = "gpt")).roles[Roles.SCOUT.name], "a family not in the list is the panel's, and dropped")
    }

    @Test
    fun aRouteIsSaidInWords() {
        assertEquals("its own model on the panel's connection", Routes.routeWords(Route()))
        assertEquals("the newest Opus on connection 'c1', thinking high", Routes.routeWords(Route("c1", "opus", effort = "high")))
        assertEquals("claude-sonnet-5-5 on the panel's connection", Routes.routeWords(Route(model = "claude-sonnet-5-5")))
    }
}

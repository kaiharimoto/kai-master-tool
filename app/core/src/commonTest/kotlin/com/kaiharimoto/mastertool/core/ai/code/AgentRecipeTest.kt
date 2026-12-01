package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.4f: an agent package is a look-only role from an allow-list, its packages and steps pinned. */
class AgentRecipeTest {
    private fun read(s: String) = AgentRecipe.read(Json.parseToJsonElement(s))

    @Test
    fun aRecipeIsALookOnlyRoleFromTheAllowList() {
        val r = read("""{"instructions": "Read a hand and name its lines.", "tools": ["card_info", "code_run"], "packages": ["opener"], "steps": 8}""").getOrThrow()
        val role = r.role("reader", "names a hand's lines")
        assertEquals("agent:reader", role.name)
        assertTrue(role.looksOnly && role.spawns.isEmpty())
        assertEquals(setOf("opener"), role.packages)
        assertEquals(8, role.mostSteps)
        assertTrue("card_info" in role.tools && "playbook_write" !in role.tools)
    }

    @Test
    fun outwardWritingOrUnboundedRecipesAreRefusedByName() {
        val outward = read("""{"instructions": "x", "tools": ["web_fetch"]}""")
        assertTrue(outward.isFailure && "web_fetch" in outward.exceptionOrNull()!!.message!!)
        assertTrue(read("""{"instructions": "x", "tools": ["playbook_write"]}""").isFailure)
        assertTrue(read("""{"instructions": "x", "tools": ["card_info"], "steps": 31}""").isFailure)
        assertTrue(read("""{"instructions": "x", "tools": ["card_info"], "packages": ["opener"]}""").isFailure, "runs packages without code_run")
        assertTrue(read("""{"tools": ["card_info"]}""").isFailure)
        // The allow-list holds nothing outward and nothing that changes.
        AgentRecipe.ALLOW.forEach { name ->
            assertTrue(name !in ToolTiers.OUTWARD, name)
            assertTrue(name in AiTools.readOnly, "$name only reads")
        }
    }
}

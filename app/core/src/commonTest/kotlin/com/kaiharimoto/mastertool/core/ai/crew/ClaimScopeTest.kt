package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** O.4b: a claim only inside the crew's scope, a worker's write only inside its claims, and the screen nobody's but the conversation's. */
class ClaimScopeTest {
    private fun input(vararg kv: Pair<String, String>) = JsonObject(kv.associate { it.first to JsonPrimitive(it.second) })
    private val onD1 = RunProfile(scope = listOf("deck:d1"))

    @Test
    fun aClaimIsGrantedOnlyInsideTheScope() {
        assertNull(ClaimScope.spawnRefusal(listOf(Claim("playbook:d1", true), Claim("guide:d1", true), Claim("brain:d1", true)), onD1))
        assertNotNull(ClaimScope.spawnRefusal(listOf(Claim("playbook:d2", true)), onD1), "another deck's playbook")
        assertNotNull(ClaimScope.spawnRefusal(listOf(Claim("prefs", true)), onD1), "the settings")
        // A read blocks nothing and is never refused; ui never, under any profile or none.
        assertNull(ClaimScope.spawnRefusal(listOf(Claim("playbook:d2", false)), onD1))
        assertNotNull(ClaimScope.spawnRefusal(listOf(Claim("ui", true)), RunProfile(scope = listOf("*"))))
        assertNotNull(ClaimScope.spawnRefusal(listOf(Claim("ui", false)), null))
        assertNull(ClaimScope.spawnRefusal(listOf(Claim("prefs", true)), RunProfile(scope = listOf("*"))))
    }

    @Test
    fun aWorkerWritesOnlyWhatItClaimed() {
        val mine = listOf(Claim("playbook:d1", true), Claim("world:w1", true), Claim("guide:d1", false))
        fun refusal(name: String, i: JsonObject = input()) = ClaimScope.writeRefusal(name, ClaimScope.needed(name, i, "d1", null, "w1"), mine)
        assertNull(refusal("playbook_write"))
        assertNotNull(refusal("playbook_write", input("deck_id" to "d2")), "another deck's playbook")
        assertNotNull(refusal("brain_check"), "the brain was not claimed")
        assertNotNull(refusal("memory", input("scope" to "guide")), "a read claim is no write")
        assertNull(refusal("world_write", input("path" to "notes/a.md")), "under the world it claimed")
        assertNull(refusal("deck_propose"), "a proposal changes nothing until the person applies it")
        assertNotNull(refusal("memory", input("scope" to "user")), "what no claim can hold")
        assertNotNull(refusal("edit_deck"), "a deck's cards are claimed by no worker")
    }

    @Test
    fun theWorkerIsHeadlessAndEveryWriteItHoldsIsClaimable() {
        val w = Roles.WORKER
        assertTrue(ClaimScope.HEADLESS.none { it in w.tools }, "it holds nothing that moves the screen")
        assertTrue(ClaimScope.DECK_CARDS.none { it in w.tools })
        // Every changing tool it holds can be held by some claim — so none is offered only to be refused every time.
        val writes = w.tools.mapNotNull { AiTools.named(it) }.filter { s -> ToolTiers.tiersOf(s, input()).any { it == ToolTier.WRITE || it == ToolTier.DESTRUCTIVE } }
        assertTrue(writes.isNotEmpty())
        writes.forEach { s ->
            val i = if (s.name == "memory") input("scope" to "guide") else input()
            assertNotNull(ClaimScope.needed(s.name, i, "d1", "web1", "w1"), "${s.name} is offered to a worker but no claim holds it")
        }
        assertEquals(Roles.WORKER, Roles.named("worker"))
    }
}

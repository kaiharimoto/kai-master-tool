package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** What `present_edit` says is done is done (B719). */
class PresentOpsTest {
    @Test
    fun anOpWithNoActionLeavesTheOpsBeforeItDone() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            fun edit(ops: String) = runBlocking { h.ai.host.run(Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject)) }
            assertTrue(!edit("""{"action":"create"}""").isError)
            val said = edit("""{"action":"set_props","name":"Kept"},{"slide":1},{"action":"set_props","name":"Never"}""")
            assertTrue("2. An op has no action." in said.content && "the ops before it are done" in said.content, said.content)
            assertEquals("Kept", h.present.open?.name)
        } finally {
            scope.cancel()
        }
    }

    /** What the person does to the open talk while a profile is made stands, and none is opened over a show begun meanwhile. */
    @Test
    fun whatThePersonDoesWhileAProfileIsMadeStands() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val card = Card(CardId(900_000_401), "Example Herald", "Effect Monster", "effect")
            val h = TestHolders.make(scope, cards = listOf(card), fill = { decks, _ -> decks.save("deck-a", "A deck", Deck(List(3) { card.id }, emptyList(), emptyList()), null) })
            fun call(ops: String) = Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject)
            val said = runBlocking {
                h.ai.host.run(call("""{"action":"create","name":"First"}"""))
                // Its prints are asked for and waited for, so there is a moment to do something in.
                val made = async(Dispatchers.Default) { h.ai.host.run(call("""{"action":"set_props","name":"Ai's"},{"action":"create","guide_profile":true,"deck_id":"deck-a"}""")) }
                withTimeout(20_000) { while (h.present.open?.name != "Ai's") delay(1) }
                withContext(Dispatchers.Main) {
                    h.present.commit(h.present.open!!.copy(creator = "The person"), "Mine")
                    h.present.present(0)
                }
                made.await()
            }
            assertTrue("Profile unchanged. Wait until the running presentation" in said.content, said.content)
            assertEquals("Ai's" to "The person", h.present.open?.let { it.name to it.creator })
            assertTrue(h.present.playing != null)
        } finally {
            scope.cancel()
        }
    }
}

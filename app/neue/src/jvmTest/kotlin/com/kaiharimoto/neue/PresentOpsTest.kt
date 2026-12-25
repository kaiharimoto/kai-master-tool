package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import kotlin.coroutines.CoroutineContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.launch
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
            // The profile's deck is read no sooner than the person is done: with no pictures to fetch it is made in a moment,
            // before or after what they do.
            val decks = Held(scope)
            val h = TestHolders.make(scope, cards = listOf(card), library = decks, fill = { decks, _ -> decks.save("deck-a", "A deck", Deck(List(3) { card.id }, emptyList(), emptyList()), null) })
            fun call(ops: String) = Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject)
            val said = runBlocking {
                // Ai's tools are run on the page's own thread, as the person's presses are.
                withContext(Dispatchers.Main) { h.ai.host.run(call("""{"action":"create","name":"First"}""")) }
                decks.holds = true
                val made = async(Dispatchers.Main) { h.ai.host.run(call("""{"action":"set_props","name":"Ai's"},{"action":"create","guide_profile":true,"deck_id":"deck-a"}""")) }
                try {
                    withTimeout(20_000) { decks.asked.await() }
                    withContext(Dispatchers.Main) {
                        h.present.commit(h.present.open!!.copy(creator = "The person"), "Mine")
                        h.present.present(0)
                    }
                    assertTrue(!made.isCompleted)
                } finally {
                    decks.done.complete(Unit)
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

    /** Whatever is asked of the saved decks waits, once it [holds], for [done]. */
    private class Held(private val scope: CoroutineScope) : CoroutineDispatcher() {
        val done = CompletableDeferred<Unit>()

        /** Something was asked, and waits. */
        val asked = CompletableDeferred<Unit>()

        @Volatile var holds = false

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            scope.launch(Dispatchers.IO) {
                if (holds) {
                    asked.complete(Unit)
                    done.await()
                }
                block.run()
            }
        }
    }

    /** What the person does while a module's data is asked for stands, whether the module is made or not, and the batch is one step of Undo (B1063). */
    @Test
    fun whatThePersonDoesWhileAModuleIsMadeStands() {
        for ((ops, says) in listOf(
            """{"action":"add_module","type":"SIDING"}""" to "Added siding",
            """{"action":"add_module","type":"SIDING","matchups":["Nobody"]}""" to "no siding plans",
            """{"action":"refresh_module","slide":1}""" to "Refreshed slide",
        )) {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            try {
                val card = Card(CardId(900_000_401), "Example Herald", "Effect Monster", "effect")
                val side = Card(CardId(900_000_402), "Example Lantern", "Effect Monster", "effect")
                val plan = SidePlan(listOf(card.id), listOf(side.id))
                val sided = SidingCodec.write(null, DeckSiding(listOf(Matchup("m", "Made-up field", first = plan, second = plan))))
                val decks = Held(scope)
                val h = TestHolders.make(scope, cards = listOf(card, side), library = decks, fill = { saved, _ ->
                    saved.save("deck-a", "A deck", Deck(List(3) { card.id }, emptyList(), listOf(side.id)), sided)
                })
                suspend fun edit(ops: String) = h.ai.host.run(Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject))
                val said = runBlocking {
                    withContext(Dispatchers.Main) {
                        edit("""{"action":"create","name":"First","deck_id":"deck-a"}""")
                        if ("refresh" in ops) {
                            edit("""{"action":"add_module","type":"SIDING"}""")
                            // Its siding slide first, so that every batch here finds its own by the same number.
                            h.present.commit(h.present.open!!.let { p -> p.copy(slides = p.slides.sortedBy { it.module == null }) }, "Order")
                        }
                    }
                    decks.holds = true
                    val made = async(Dispatchers.Main) { edit("""{"action":"set_props","name":"Ai's"},$ops,{"action":"set_props","theme":"ink"}""") }
                    try {
                        withTimeout(20_000) { decks.asked.await() }
                        withContext(Dispatchers.Main) { h.present.commit(h.present.open!!.copy(creator = "The person"), "Mine") }
                        assertTrue(!made.isCompleted)
                    } finally {
                        decks.done.complete(Unit)
                    }
                    made.await()
                }
                assertTrue(says in said.content, said.content)
                assertEquals("Ai's" to "The person", h.present.open?.let { it.name to it.creator }, ops)
            } finally {
                scope.cancel()
            }
        }
    }

    /** With nobody at it meanwhile, all of a batch is one step of Undo. */
    @Test
    fun aBatchThatWaitsIsOneStepOfUndo() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            fun edit(ops: String) = runBlocking { withContext(Dispatchers.Main) { h.ai.host.run(Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject)) } }
            edit("""{"action":"create","name":"First"}""")
            val before = h.present.open!!.slides.size
            val said = edit("""{"action":"set_props","name":"Second"},{"action":"add_module","type":"SHOUTOUTS","shoutouts":[{"name":"Made up"}]},{"action":"set_props","creator":"Ai"}""")
            assertEquals(Triple("Second", "Ai", before + 1), h.present.open!!.let { Triple(it.name, it.creator, it.slides.size) }, said.content)
            runBlocking { withContext(Dispatchers.Main) { h.present.undo() } }
            assertEquals("First" to before, h.present.open!!.let { it.name to it.slides.size })
            assertTrue(!h.present.canUndo)
        } finally {
            scope.cancel()
        }
    }
}

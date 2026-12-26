package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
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

    /**
     * What the person does to the open talk while a profile is made stands, and none is opened over a show begun meanwhile. The
     * twelve seconds a missing print is waited for are a clock's this test turns, so there is as long as it takes to do something in.
     */
    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun whatThePersonDoesWhileAProfileIsMadeStands() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val clock = TestCoroutineScheduler()
        val tools = CoroutineScope(SupervisorJob() + StandardTestDispatcher(clock))
        try {
            val card = Card(CardId(900_000_401), "Example Herald", "Effect Monster", "effect")
            val h = TestHolders.make(scope, cards = listOf(card), fill = { decks, _ -> decks.save("deck-a", "A deck", Deck(List(3) { card.id }, emptyList(), emptyList()), null) })
            // A print is waited for only by somebody who has agreed to the pictures.
            h.art.enable(true)
            fun begun(ops: String) = tools.async { h.ai.host.run(Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject)) }
            /** [run] gone on with, its reads and writes on threads of their own, until [there]; what it answered, if it is over before. */
            fun until(run: Deferred<Part.ToolResult>, there: () -> Boolean) {
                val ends = System.nanoTime() + 60_000_000_000
                while (true) {
                    clock.runCurrent()
                    if (there()) return
                    if (run.isCompleted) fail("It was over before: ${runBlocking { run.await() }.content}")
                    if (System.nanoTime() > ends) fail("Nothing came of it in a minute. The talk is ${h.present.open?.name}")
                    Thread.sleep(1)
                }
            }
            begun("""{"action":"create","name":"First"}""").let { first -> until(first) { first.isCompleted } }
            assertEquals("First", h.present.open?.name)
            val made = begun("""{"action":"set_props","name":"Ai's"},{"action":"create","guide_profile":true,"deck_id":"deck-a"}""")
            until(made) { h.present.open?.name == "Ai's" }
            runBlocking(Dispatchers.Main) {
                h.present.commit(h.present.open!!.copy(creator = "The person"), "Mine")
                h.present.present(0)
            }
            until(made) { clock.advanceTimeBy(1_000); made.isCompleted }
            val said = runBlocking { made.await() }
            assertTrue("Profile unchanged. Wait until the running presentation" in said.content, said.content)
            assertEquals("Ai's" to "The person", h.present.open?.let { it.name to it.creator })
            assertTrue(h.present.playing != null)
        } finally {
            tools.cancel()
            scope.cancel()
        }
    }
}

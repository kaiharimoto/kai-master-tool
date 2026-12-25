package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.neue.present.Presentations
import kotlin.coroutines.CoroutineContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlin.test.fail
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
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

    /**
     * [ops] while the person does [meanwhile] to a talk of six slides, a to f, whose data the siding module waits for; what was
     * answered, and its slides then: `+` for each that was added.
     */
    private fun interrupted(ops: String, meanwhile: (Presentations) -> Unit): Pair<String, String> {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val card = Card(CardId(900_000_401), "Example Herald", "Effect Monster", "effect")
            val plan = SidePlan(listOf(card.id), listOf(card.id))
            val decks = Held(scope)
            val h = TestHolders.make(scope, cards = listOf(card), library = decks, fill = { saved, _ ->
                saved.save("deck-a", "A deck", Deck(List(3) { card.id }, emptyList(), listOf(card.id)), SidingCodec.write(null, DeckSiding(listOf(Matchup("m", "Made-up field", first = plan, second = plan)))))
            })
            suspend fun edit(ops: String) = h.ai.host.run(Part.ToolUse("call", "present_edit", Json.parseToJsonElement("""{"ops":[$ops]}""").jsonObject))
            val said = runBlocking {
                withContext(Dispatchers.Main) {
                    edit("""{"action":"create","name":"First","deck_id":"deck-a"}""")
                    h.present.commit(h.present.open!!.copy(slides = "abcdef".map { Slide("$it") }), "Six")
                }
                decks.holds = true
                val made = async(Dispatchers.Main) { edit(ops) }
                try {
                    withTimeout(20_000) { decks.asked.await() }
                    withContext(Dispatchers.Main) { meanwhile(h.present) }
                } finally {
                    decks.done.complete(Unit)
                }
                made.await().content
            }
            return said to h.present.open!!.slides.joinToString("") { if (it.id.length == 1) it.id else "+" }
        } finally {
            scope.cancel()
        }
    }

    /** A slide's number is the one Ai read: where the person moved the slides meanwhile, it is never another slide's (B1063). */
    @Test
    fun aNumberIsNeverAnotherSlidesAfterAWait() {
        fun first(present: Presentations) = present.commit(present.open!!.let { it.copy(slides = it.slides.drop(1)) }, "Delete")
        val module = """{"action":"add_module","type":"SIDING"}"""
        for (next in listOf(
            """{"action":"remove","slide":"3"}""", """{"action":"remove","slide":3}""", """{"action":"reorder","slide":"c","to":2}""",
            """{"action":"add_module","type":"SIDING","after":"2"}""", """{"action":"refresh_module","slide":"3"}""",
        )) {
            val (said, slides) = interrupted("$module,$next", ::first)
            assertTrue("changed the slides' order meanwhile" in said && "Stopped there" in said, "$next: $said")
            assertEquals("bcdef+", slides, next)
        }
        // By its id it is the same slide, and with nothing moved a number is what it was.
        assertEquals("bdef+", interrupted("""$module,{"action":"remove","slide":"c"}""", ::first).second)
        assertEquals("abdef+", interrupted("""$module,{"action":"remove","slide":"3"}""") { it.commit(it.open!!.copy(creator = "The person"), "Mine") }.second)
        // The module itself follows the slide that had the number.
        assertEquals("bc+def", interrupted("""{"action":"add_module","type":"SIDING","after":"3"}""", ::first).second)
        val (said, slides) = interrupted("""{"action":"add_module","type":"SIDING","after":"1"}""", ::first)
        assertTrue("taken away meanwhile; nothing added" in said, said)
        assertEquals("bcdef", slides)
    }

    /** Nothing is put in a talk that is being shown. */
    @Test
    fun aModuleIsNotPutInAShowBegunMeanwhile() {
        val (said, slides) = interrupted("""{"action":"add_module","type":"SIDING"}""") { it.present(0) }
        assertTrue("Wait until the running presentation" in said && "Nothing was added" in said, said)
        assertEquals("abcdef", slides)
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

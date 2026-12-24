package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.util.UUID
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * A profiled crew's root writes into its crew's review (kai, 2026-12-08: "I want it all to be autonomous"): as the task
 * "root", through the path an agent's writes take, so there is a Keep or Undo row; a write after the root read outside the
 * app waits for a Keep, and Claude's Keep (K6) takes it only when the app has verified it. A conversation with no crew is as
 * it was.
 */
class CrewRootReviewTest {
    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val conn = AiConnection("c-root", "anthropic", model = "scripted")
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    /** A crew begun on [conversation] under Free hand, with a saved deck open, the person's changes allowed. */
    private suspend fun ready(conversation: String, crew: Boolean = true): Pair<NeueHolders, String> {
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ALLOW, outward = TierPrefs.OFF))) }
        }
        val deck = "deck-root-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Root deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        h.ai.session = AiSession(conversation, connection = conn.id, turns = listOf(ChatTurn.user("Write the guide.")))
        withContext(Dispatchers.IO) { h.ai.crews.reviews.begunHere(conversation) }
        if (crew) h.ai.crews.begin(conversation, RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30)))
        return h to deck
    }

    /** The root's own call, as the panel's run makes it: no agent, no operator. */
    private suspend fun NeueHolders.rootWrites(text: String) = ai.host.run(
        Part.ToolUse("m-" + System.nanoTime(), "memory", JsonObject(mapOf("action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive(text)))),
    )

    @Test
    fun anUntaintedRootsWriteIsARowToKeepOrUndo() = runBlocking {
        val conversation = "s-root-" + System.nanoTime()
        val (h, deck) = ready(conversation)
        assertFalse(h.rootWrites("Game plan: lead with the engine.").isError)
        val w = h.ai.crews.reviews.of(conversation).single()
        assertEquals(CrewEntry.ROOT, w.task)
        assertEquals(CrewEntry.ROOT, w.role)
        assertEquals("guide:$deck", w.resource)
        assertEquals(CrewWrite.PENDING, w.state)
        assertFalse(w.tainted)
        assertTrue(w.added.any { "lead with the engine" in it }, w.added.toString())
        // Kept by the next run when nobody decided, as an agent's untainted write is.
        assertEquals(CrewWrite.KEPT, CrewReview.settle(listOf(w)).single().state)
        // Claude's Keep at the desk takes it: nothing from outside to verify.
        val kept = OperatorOperate(h).run(OperatorTools.CREW, obj("""{"op":"keep","conversation":"$conversation","n":${w.n}}"""), "here 127.0.0.1")
        assertFalse(kept.error, kept.text)
        assertEquals(CrewWrite.KEPT, h.ai.crews.reviews.of(conversation).single().state)
    }

    @Test
    fun aRootThatReadOutsideHasItsWriteHeldUntilAKeepThatReadIt() = runBlocking {
        val conversation = "s-root-out-" + System.nanoTime()
        val (h, _) = ready(conversation)
        // What the root read from outside, as rootRead records it after a web read.
        h.ai.crews.reviews.taint(conversation, CrewEntry.ROOT, listOf("web_fetch https://example.com/ash"))
        assertFalse(h.rootWrites("From a guide online: keep Ash for their second summon.").isError)
        val w = h.ai.crews.reviews.of(conversation).single()
        assertEquals(CrewEntry.ROOT, w.task)
        assertTrue(w.tainted && w.outside == listOf("web_fetch https://example.com/ash"), w.outside.toString())
        // Held: the next run never keeps it.
        assertEquals(CrewWrite.PENDING, CrewReview.settle(listOf(w)).single().state)
        // Claude's Keep (K6, widened by kai on 2026-12-08): unverified prose from outside is Claude's to keep only after
        // Claude's own read of the crew, logged after the write. Unread, it is refused and stays.
        val keep = """{"op":"keep","conversation":"$conversation","n":${w.n}}"""
        val refused = OperatorOperate(h).run(OperatorTools.CREW, obj(keep), "here 127.0.0.1")
        assertTrue(refused.error && refused.text.startsWith("[${OperatorCodes.LAW}]") && "Read it yourself first" in refused.text, refused.text)
        assertEquals(CrewWrite.PENDING, h.ai.crews.reviews.of(conversation).single().state)
        // Read, it keeps, and the review says what it was kept on: read, not verified.
        h.operator.called(
            OperatorCall(System.currentTimeMillis() + 1, "here", "127.0.0.1", OperatorTools.RUNS, reads = OperatorLock.readTargets(OperatorTools.RUNS, conversation, null)),
        )
        val kept = OperatorOperate(h).run(OperatorTools.CREW, obj(keep), "here 127.0.0.1")
        assertFalse(kept.error, kept.text)
        val after = h.ai.crews.reviews.of(conversation).single()
        assertEquals(CrewWrite.KEPT, after.state)
        assertTrue("read, not verified" in after.why, after.why)
    }

    @Test
    fun aConversationWithNoCrewIsAsItWas() = runBlocking {
        val conversation = "s-nocrew-" + System.nanoTime()
        val (h, _) = ready(conversation, crew = false)
        assertFalse(h.rootWrites("Game plan: lead with the engine.").isError)
        assertTrue(h.ai.crews.reviews.of(conversation).isEmpty(), "no review without a crew")
    }

    private suspend fun NeueHolders.rootTool(name: String, input: String) = ai.host.run(Part.ToolUse("t-" + System.nanoTime(), name, obj(input)))

    /** Writes a chapter; one that is there is read first, for the base a rewrite names. */
    private suspend fun NeueHolders.chapter(id: String, words: String, there: Boolean = false) = rootTool(
        "reader_guide",
        """{"action":"write_chapter",${if (there) "\"base\":\"${baseOf(id)}\"," else ""}"chapter":{"id":"$id","title":"Chapter $id","sections":[{"title":"One","blocks":[{"type":"text","text":"$words"}]}]}}""",
    ).also { assertFalse(it.isError, it.content) }

    private suspend fun NeueHolders.baseOf(id: String): String {
        val read = rootTool("reader_guide", """{"action":"read_chapter","id":"$id"}""").content
        return checkNotNull(Regex("base[^0-9a-f]+([0-9a-f]{8,})").find(read)) { read }.groupValues[1]
    }

    private fun NeueHolders.book(deck: String) = GuideBook.read(ai.files.read(GuideBook.path(deck)))

    @Test
    fun aChapterWrittenAfterAWebReadWaitsAndItsUndoLeavesAChapterWrittenSince() = runBlocking {
        val conversation = "s-book-" + System.nanoTime()
        val (h, deck) = ready(conversation)
        h.chapter("mine", "Lead with the engine and hold the rest until they have answered it.")
        h.chapter("theirs", "Go second when you can, and keep the hand you were dealt for their turn.")
        val clean = h.ai.crews.reviews.of(conversation)
        assertEquals(listOf("deck:$deck", "deck:$deck"), clean.map { it.resource }, "a clean write has its row too")
        assertTrue(clean.all { it.kind == CrewWrite.BOOK && !it.tainted && it.pending })
        val stood = h.book(deck)!!.chapters.single { it.id == "mine" }

        h.ai.crews.reviews.taint(conversation, CrewEntry.ROOT, listOf("web_fetch https://example.com/pond"))
        h.chapter("mine", "A page says to lead with something else entirely, whatever you hold in hand.", there = true)
        val w = h.ai.crews.reviews.of(conversation).last()
        assertTrue(w.tainted && w.outside == listOf("web_fetch https://example.com/pond"), w.outside.toString())
        assertTrue(CrewReview.settle(h.ai.crews.reviews.of(conversation)).last().pending, "the next run never keeps it")

        h.chapter("since", "Side out the slow cards on the play, and bring them back on the draw.")
        assertEquals(null, h.ai.crews.reviews.undo(conversation, w.n))
        val after = h.book(deck)!!.chapters
        assertEquals(stood.sections, after.single { it.id == "mine" }.sections)
        assertEquals(setOf("mine", "theirs", "since"), after.map { it.id }.toSet())
        assertEquals(CrewWrite.UNDONE, h.ai.crews.reviews.of(conversation).single { it.n == w.n }.state)
    }

    @Test
    fun aRootsSkillAndItsNotesOnThePersonAreRowsToo() = runBlocking {
        val conversation = "s-skill-" + System.nanoTime()
        val (h, _) = ready(conversation)
        h.ai.crews.reviews.taint(conversation, CrewEntry.ROOT, listOf("web_fetch https://example.com/pond"))
        assertFalse(h.rootTool("skill_manage", """{"action":"create","name":"pond folding","description":"When to fold.","body":"Fold once."}""").isError)
        assertFalse(h.rootTool("memory", """{"action":"add","scope":"user","text":"Prefers to go second."}""").isError)
        val rows = h.ai.crews.reviews.of(conversation)
        assertEquals(listOf("skill:pond-folding", "user"), rows.map { it.resource })
        assertTrue(rows.all { it.tainted && it.pending })
        rows.reversed().forEach { assertEquals(null, h.ai.crews.reviews.undo(conversation, it.n)) }
        assertTrue(h.ai.files.ownSkills().none { it.name == "pond-folding" })
    }

    @Test
    fun aRootThatReadOutsideDeletesNothingAndChangesNoSetting() = runBlocking {
        val conversation = "s-delete-" + System.nanoTime()
        val (h, deck) = ready(conversation)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(alwaysAllow = true)) } }
        assertFalse(h.rootTool("set_setting", """{"key":"limitMarks","value":false}""").let { "read from outside" in it.content }, "nothing read yet")
        h.ai.crews.reviews.taint(conversation, CrewEntry.ROOT, listOf("web_fetch https://example.com/pond"))
        val refused = h.rootTool("delete_deck", """{"deck_id":"$deck"}""")
        assertTrue(refused.isError && "read from outside" in refused.content && "report" in refused.content, refused.content)
        assertTrue(h.deps.deckRepository.byId(deck) != null, "the deck is still there")
        assertTrue(h.rootTool("set_setting", """{"key":"limitMarks","value":true}""").let { it.isError && "read from outside" in it.content })
        // The person's own chat, with no crew, is as it was.
        val (own, mine) = ready("s-own-" + System.nanoTime(), crew = false)
        withContext(Dispatchers.Main) { own.neue.update { it.copy(ai = it.ai.copy(alwaysAllow = true)) } }
        own.ai.crews.reviews.taint(own.ai.session!!.id, CrewEntry.ROOT, listOf("web_fetch https://example.com/pond"))
        assertFalse("read from outside" in own.rootTool("delete_deck", """{"deck_id":"$mine"}""").content)
    }
}

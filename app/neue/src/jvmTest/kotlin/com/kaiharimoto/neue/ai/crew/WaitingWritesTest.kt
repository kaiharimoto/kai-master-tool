package com.kaiharimoto.neue.ai.crew

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiDirectory
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Where an entry that waits for its Keep came from, said wherever Ai reads it, by whichever conversation. */
class WaitingWritesTest {
    private val page = "web_fetch https://example.com/tides"

    private class Answers : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Read."), Usage(input = 10, output = 1)))
        }
    }

    /** The app with a saved deck open, and "s-first", whose conversation read [page]. */
    private fun app(test: suspend (h: NeueHolders, deck: String) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        var crews: File? = null
        try {
            val h = TestHolders.make(scope)
            // The tests share a folder: what waits in it is this one's alone.
            crews = h.ai.files.file(CrewLog.FOLDER)
            crews?.deleteRecursively()
            h.builder.adoptIndex(CardIndex.build(listOf(Card(CardId(900_000_001), "Lantern Keeper", "Effect Monster", "effect"))))
            val made = h.ai.host.run(Part.ToolUse("d", "new_deck", buildJsonObject { put("name", "Tides"); putJsonArray("main") { add(JsonPrimitive("3 Lantern Keeper")) } }))
            assertFalse(made.isError, made.content)
            h.ai.crews.reviews.taint("s-first", CrewEntry.ROOT, listOf(page))
            test(h, h.builder.deckId!!)
        } finally {
            scope.cancel()
            crews?.deleteRecursively()
        }
    }

    /** "s-first" writes [text] in [path] by [tool]: a write that waits. */
    private fun NeueHolders.writes(tool: String, resource: String, path: String, text: String) {
        val reviews = ai.crews.reviews
        val before = reviews.snapshot(tool, listOf(resource))
        val book = if (tool == "reader_guide") BookWrite(resource.substringAfter(':')).also { it.before = ai.files.read(path); it.after = text } else null
        ai.files.write(path, text)
        reviews.wroteRoot("s-first", tool, "It wrote.", before, book)
    }

    private fun NeueHolders.play(deck: String, id: String) = writes(
        "playbook_write", "playbook:$deck", PlaybookPaths.of(deck),
        PlaybookCodec.write(Playbook(deck, listOf(Play(id, Play.Kind.PRINCIPLE, "Wait for the tide", body = "the lanterns go last", sources = listOf(Source("test")))))),
    )

    private suspend fun NeueHolders.reads(conversation: String, tool: String, vararg args: Pair<String, JsonElement>): Part.ToolResult {
        withContext(Dispatchers.Main) { ai.session = AiSession(conversation, connection = "c") }
        return withTimeout(10_000) { ai.host.run(Part.ToolUse("c-$tool", tool, JsonObject(args.toMap()))) }
    }

    private fun NeueHolders.outside(conversation: String, task: String = CrewEntry.ROOT) = ai.crews.reviews.outsideOf(conversation, task)

    private fun s(text: String) = JsonPrimitive(text)
    private fun ids(vararg of: String) = JsonArray(of.map(::s))

    /** [answer], read by [conversation], says that what it gives waits, and the reader is as its writer was. */
    private fun NeueHolders.waits(conversation: String, answer: Part.ToolResult, vararg names: String) {
        assertFalse(answer.isError, answer.content)
        assertTrue("waits for the person's Keep" in answer.content && page in answer.content, answer.content)
        names.forEach { assertTrue(it in answer.content.substringBefore("\n\n"), "$it: ${answer.content}") }
        assertEquals(listOf(page), outside(conversation), conversation)
    }

    @Test
    fun aPlaybooksEntryIsReadAsItsWriterReadIt() = app { h, deck ->
        h.play(deck, "pr-1")
        h.waits("s-read", h.reads("s-read", "playbook_read", "ids" to ids("pr-1")), "pr-1")
        h.waits("s-search", h.reads("s-search", "playbook_search", "query" to s("tide"), "deck_id" to s(deck)), "pr-1")
        h.waits("s-brain", h.reads("s-brain", "brain_read", "ids" to ids("p:pr-1")), "pr-1")
        h.waits("s-found", h.reads("s-found", "brain_search", "query" to s("tide")), "pr-1")
        // An agent of another conversation's crew, and not that conversation itself.
        val worker = CrewRun("s-crew", "t1", Roles.WORKER, AiSession.MODE_CHAT)
        val read = withContext(worker) { h.ai.host.run(Part.ToolUse("c", "playbook_read", buildJsonObject { put("deck_id", deck); put("ids", ids("pr-1")) })) }
        assertTrue("waits for the person's Keep" in read.content, read.content)
        assertEquals(listOf(page), h.outside("s-crew", "t1"))
        assertEquals(emptyList(), h.outside("s-crew"))
    }

    @Test
    fun whatIsWrittenAfterItWaitsToo() = app { h, deck ->
        h.play(deck, "pr-1")
        h.reads("s-next", "playbook_read", "ids" to ids("pr-1"))
        val path = AiMemory.path(MemoryKind.DECK, deck)
        val before = h.ai.crews.reviews.snapshot("memory", listOf("notes:$deck"))
        h.ai.files.write(path, "# Notes\n\n- Lanterns go last.\n")
        h.ai.crews.reviews.wroteRoot("s-next", "memory", "Noted.", before)
        h.ai.crews.reviews.settle("s-next")
        assertEquals(listOf(true to listOf(page)), h.ai.crews.reviews.of("s-next").map { it.pending to it.outside })
        // And whoever reads that one is as its writer was.
        h.waits("s-third", h.reads("s-third", "memory_read", "scope" to s("deck")), "Lanterns go last")
    }

    @Test
    fun aMemorysEntryIsReadAsItsWriterReadIt() = app { h, deck ->
        h.writes("memory", "guide:$deck", AiMemory.path(MemoryKind.GUIDE, deck), "# Guide\n\n- Lines: the lanterns go last.\n")
        h.waits("s-guide", h.reads("s-guide", "memory_read", "scope" to s("guide")), "the lanterns go last")
        h.waits("s-recall", h.reads("s-recall", "recall", "query" to s("lanterns"), "scope" to s("memory")))
        h.writes("skill_manage", "skill:tides", Skills.path("tides"), "---\nname: tides\ndescription: Read the tide\n---\nWait.\n")
        h.waits("s-skill", h.reads("s-skill", "skill_view", "name" to s("tides")), "tides")
    }

    @Test
    fun aGuidesChapterIsReadAsItsWriterReadIt() = app { h, deck ->
        val book = GuideBook("Tides", chapters = listOf(GuideBook.Chapter("c-1", "High water", sections = listOf(GuideBook.Section("s-1", "First")))))
        h.writes("reader_guide", "deck:$deck", GuideBook.path(deck), GuideBook.write(book))
        h.waits("s-outline", h.reads("s-outline", "reader_guide", "action" to s("outline")), "High water")
        h.waits("s-chapter", h.reads("s-chapter", "reader_guide", "action" to s("read_chapter"), "id" to s("c-1")), "High water")
    }

    /** What was asked for outside is named in the note, and proves no number: the guide's facts are the app's own reckoning. */
    @Test
    fun whatIsSaidOfItProvesNoNumber() = app { h, deck ->
        h.ai.crews.reviews.taint("s-first", CrewEntry.ROOT, listOf("web_search opens 37.4% of hands"))
        val path = AiMemory.path(MemoryKind.GUIDE, deck)
        h.writes("memory", "guide:$deck", path, "# Guide\n\n- Lines: the lanterns go last.\n")
        val call = Part.ToolUse("c-facts", "reader_guide", buildJsonObject { put("action", "facts") })
        withContext(Dispatchers.Main) { h.ai.session = AiSession("s-facts", connection = "c") }
        val facts = withTimeout(10_000) { h.ai.host.run(call) }
        assertTrue(!facts.isError && "37.4%" in facts.content, facts.content)
        val said = Evidence.sources(listOf(ChatTurn(Role.ASSISTANT, listOf(call)), ChatTurn(Role.USER, listOf(facts)))).single()
        assertTrue(Evidence.computed(said) && "37.4%" !in said.content && said.content.isNotBlank(), said.content)
    }

    /** Deleting the conversation takes all of its crew's away but the writes that wait, and those with the last of them decided. */
    @Test
    fun aDeletedConversationsWritesWaitStill() = app { h, deck ->
        val reviews = h.ai.crews.reviews
        val folder = h.ai.files.file("${CrewLog.FOLDER}/s-first")
        h.play(deck, "pr-1")
        h.writes("memory", "guide:$deck", AiMemory.path(MemoryKind.GUIDE, deck), "# Guide\n\n- Lanterns go last.\n")
        assertNull(reviews.keep("s-first", 1))
        File(folder, "log-1.jsonl").writeText("{}")
        h.ai.files.saveSession(AiSession("s-first", connection = "c"))
        assertEquals(emptyList(), reviews.leftBehind(), "it is there to be opened")
        withContext(Dispatchers.Main) { h.ai.delete("s-first") }
        assertEquals(listOf("deleted.json", "wrote.json"), folder.list().orEmpty().sorted())
        assertEquals(listOf(2), reviews.of("s-first").map { it.n }, "what was decided goes")
        assertEquals(listOf("s-first"), reviews.leftBehind())
        h.waits("s-late", h.reads("s-late", "memory_read", "scope" to s("guide")), "Lanterns go last")
        assertNull(reviews.undo("s-first", 2))
        assertFalse(folder.exists())
        assertEquals(emptyList(), reviews.leftBehind())
        assertFalse("Lanterns" in h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deck)).orEmpty(), "and it is undone as any other")
        // One that has nothing waiting goes whole, and one that does not read is left as it is.
        h.ai.files.write(CrewReview.path("s-none"), "[]")
        h.ai.files.write(CrewReview.path("s-torn"), "[{")
        withContext(Dispatchers.Main) { listOf("s-none", "s-torn").forEach(h.ai::delete) }
        assertFalse(h.ai.files.file("${CrewLog.FOLDER}/s-none").exists())
        assertEquals("[{", h.ai.files.read(CrewReview.path("s-torn")))
    }

    /** An agent in the middle of a step when its conversation is deleted writes as the reader it is, and begins no record again. */
    @Test
    fun anAgentOfADeletedConversationIsTheReaderItWas() = app { h, deck ->
        val reviews = h.ai.crews.reviews
        val folder = h.ai.files.file("${CrewLog.FOLDER}/s-first")
        h.ai.files.write("${CrewLog.FOLDER}/s-torn/outside.json", "{")
        withContext(Dispatchers.Main) { listOf("s-first", "s-torn").forEach(h.ai::delete) }
        assertFalse(folder.exists() || h.ai.files.file("${CrewLog.FOLDER}/s-torn").exists())
        assertEquals(listOf(page), h.outside("s-first"))
        assertEquals(listOf(Taint.UNREADABLE), h.outside("s-torn", "t9"), "nobody knows what it read")
        // One that had read nothing leaves nothing behind.
        val notes = AiMemory.path(MemoryKind.DECK, deck)
        val before = reviews.snapshot("memory", listOf("notes:$deck"))
        h.ai.files.write(notes, "# Notes\n\n- Plain.\n")
        reviews.wrote(CrewRun("s-first", "t2", Roles.WORKER, AiSession.MODE_CHAT), "memory", "Noted.", before)
        assertFalse(folder.exists())
        h.play(deck, "pr-1")
        assertEquals(listOf("s-first"), reviews.leftBehind())
        h.waits("s-late", h.reads("s-late", "playbook_read", "ids" to ids("pr-1")), "pr-1")
        // The last of it decided while it works still.
        assertNull(reviews.undo("s-first", 1))
        assertFalse(folder.exists())
        reviews.taint("s-first", CrewEntry.ROOT, listOf("web_search tides"))
        assertFalse(folder.exists())
        h.play(deck, "pr-2")
        assertEquals(listOf(page, "web_search tides"), reviews.of("s-first").single().outside)
        assertTrue(File(folder, "deleted.json").isFile, "the next run of the app knows it as deleted")
    }

    /** A conversation that comes back, from another device or a backup, is one like any other. */
    @Test
    fun aConversationThatComesBackKeepsItsCrewsFiles() = app { h, deck ->
        val reviews = h.ai.crews.reviews
        val log = h.ai.files.file("${CrewLog.FOLDER}/s-first/log-2.jsonl")
        h.play(deck, "pr-1")
        withContext(Dispatchers.Main) { h.ai.delete("s-first") }
        assertEquals(listOf("s-first"), reviews.leftBehind())
        h.ai.files.saveSession(AiSession("s-first", connection = "c"))
        reviews.arrived("s-first")
        assertEquals(emptyList(), reviews.leftBehind(), "it is there to be opened")
        log.writeText("{}")
        assertNull(reviews.keep("s-first", 1))
        assertTrue(log.exists())
        // And what was read is in its record again, for the next run of the app.
        assertEquals(listOf(page), CrewReviews(h.ai).outsideOf("s-first", CrewEntry.ROOT))
    }

    /** The person finds it behind the panel's More, and decides it there. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun whatWaitsOfADeletedConversationIsFoundBehindMore() = app { h, deck ->
        h.play(deck, "pr-1")
        withContext(Dispatchers.Main) { h.ai.delete("s-first"); h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
        runComposeUiTest {
            setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.width(420.dp).height(900.dp)) { AiDirectory(h.ai) } } }
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("From a deleted conversation").fetchSemanticsNodes().isNotEmpty() }
            onNodeWithText("Keep").performClick()
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("From a deleted conversation").fetchSemanticsNodes().isEmpty() }
        }
        assertFalse(h.ai.files.file("${CrewLog.FOLDER}/s-first").exists())
        h.reads("s-kept", "playbook_read", "ids" to ids("pr-1"))
        assertEquals(emptyList(), h.outside("s-kept"))
    }

    /** The note stands first and is short, so an answer cut in its middle keeps it whole, and it is taken off whole. */
    @Test
    fun aLongAnswerCutShortKeepsWhatIsSaidOfIt() {
        val sources = List(5) { "web_search ${"lanterns ".repeat(12)}37.4% $it" }
        fun play(n: Int) = CrewWrite(
            n, "root", "root", "playbook_write", "playbook:d", "", 0, "playbooks/d.json", CrewWrite.PLAYBOOK,
            entries = List(12) { CrewWrite.EntryChange("a-long-name-of-an-entry-$n-$it") }, outside = sources,
        )
        for (many in listOf(1, 3, 40)) {
            val said = KnowledgeReach.words(List(many, ::play), listOf("s-torn"))
            assertTrue(said.length < 1_600 && "a-long-name-of-an-entry-0-0" in said && "s-torn" in said && "more" in said, "${said.length}: $said")
            val cut = Compaction.cut(said + "x".repeat(30_000), Compaction.RESULT_CAP)
            assertTrue(cut.startsWith(said))
            assertFalse("37.4%" in KnowledgeReach.without(cut), "none of its numbers is left")
            assertTrue(KnowledgeReach.without(cut).startsWith("xxx"))
        }
        // Cut within the note itself: nothing of it is taken for the tool's.
        assertFalse("37.4%" in KnowledgeReach.without(Compaction.cut(KnowledgeReach.words(List(3, ::play)) + "x".repeat(9_000), 1_000)))
        assertEquals("Its own.", KnowledgeReach.without("Its own."))
    }

    /** At a table of the person's own, a deck not named is the one Ai plays there, whatever the builder shows. */
    @Test
    fun theDeckAiPlaysIsReadAsAnyOther() = app { h, _ ->
        h.play("d-seat", "pr-1")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(duel = it.duel.copy(aiKnowledge = DuelBrief.FULL)) }
            h.duel.start(DuelHeader("g-1", 1L, listOf("d-mine", "d-seat").map { SeatSetup("Deck", List(40) { 900_000_001 }, deckId = it) }))
        }
        withContext(Dispatchers.Main) { h.ai.session = AiSession("s-table", connection = "c", mode = AiSession.MODE_DUEL) }
        val read = withTimeout(10_000) { h.ai.host.run(Part.ToolUse("c", "playbook_read", buildJsonObject { put("ids", ids("pr-1")) })) }
        h.waits("s-table", read, "pr-1")
    }

    /** What a conversation is told and never asks for: Ai's notes as it begins, the open deck's guide and its notes. */
    @Test
    fun whatAConversationIsToldIsWeighedBeforeItsAnswer() = app { h, deck ->
        val conn = AiConnection("c-tide", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id)) }
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Answers()
        }
        suspend fun said(): List<String> {
            withContext(Dispatchers.Main) { h.ai.session = null; h.ai.send("What do we do first?") }
            withTimeout(20_000) { while (h.ai.running) delay(20) }
            return h.outside(h.ai.session!!.id)
        }
        assertEquals(emptyList(), said())
        val places = listOf("agent" to AiMemory.path(MemoryKind.AGENT, null), "guide:$deck" to AiMemory.path(MemoryKind.GUIDE, deck), "notes:$deck" to AiMemory.path(MemoryKind.DECK, deck))
        for ((n, place) in places.withIndex()) {
            val (resource, path) = place
            h.writes("memory", resource, path, "# Notes\n\n- The lanterns go last.\n")
            assertEquals(listOf(page), said(), resource)
            assertNull(h.ai.crews.reviews.keep("s-first", n + 1))
            assertEquals(emptyList(), said(), "$resource, kept")
        }
    }

    @Test
    fun onceItIsDecidedItIsReadAsAnyOther() = app { h, deck ->
        h.play(deck, "pr-1")
        assertNull(h.ai.crews.reviews.keep("s-first", 1))
        val kept = h.reads("s-kept", "playbook_read", "ids" to ids("pr-1"))
        assertFalse("waits for" in kept.content, kept.content)
        assertEquals(emptyList(), h.outside("s-kept"))
        h.play(deck, "pr-2")
        assertNull(h.ai.crews.reviews.undo("s-first", 2))
        h.reads("s-undone", "playbook_read", "ids" to ids("pr-1"))
        assertEquals(emptyList(), h.outside("s-undone"))
    }

    /** What waits in one deck's playbook is nothing to the reader of another's, or of that deck's own notes. */
    @Test
    fun anotherDecksReaderIsLeftAlone() = app { h, deck ->
        h.play("d-other", "pr-1")
        h.play(deck, "pr-2")
        assertNull(h.ai.crews.reviews.keep("s-first", 2))
        val read = h.reads("s-alone", "playbook_read", "ids" to ids("pr-2"))
        assertFalse(read.isError || "waits for" in read.content, read.content)
        h.reads("s-alone", "memory_read", "scope" to s("guide"))
        assertEquals(emptyList(), h.outside("s-alone"))
    }

    @Test
    fun aRecordThatDoesNotReadIsNotTakenForNothingWaiting() = app { h, deck ->
        h.play(deck, "pr-1")
        h.ai.files.write(CrewReview.path("s-first"), "[{\"n\":1,")
        val read = h.reads("s-torn", "playbook_read", "ids" to ids("pr-1"))
        assertTrue(Taint.unreadableWaiting("s-first") in read.content && "s-first" in read.content, read.content)
        assertEquals(listOf(Taint.unreadableWaiting("s-first")), h.outside("s-torn"))
        // What gives nothing of Ai's knowledge is not marked by it.
        h.reads("s-own", "recall", "query" to s("tide"))
        assertEquals(emptyList(), h.outside("s-own"))
    }
}

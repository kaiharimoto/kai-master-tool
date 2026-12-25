package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import java.io.File
import java.nio.file.Files
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * A file of Ai's that is there and cannot be read (B428) is never taken as empty and written over: another program held it
 * for a moment, and one new note replaced everything it said.
 */
class UnreadableFilesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A file any user may see and nobody can read, root too; none on a system without it. */
    private val nobodys = File("/proc/self/mem")
    private val here = nobodys.isFile && runCatching { nobodys.readText() }.isFailure

    /** [path] with [text], put out of reach while [does] runs; whether it was still in its place after. */
    private fun held(files: AiFiles, path: String, text: String, does: () -> Unit) {
        val file = files.file(path)
        file.parentFile.mkdirs()
        file.delete()
        Files.createSymbolicLink(file.toPath(), nobodys.toPath())
        try {
            does()
            assertTrue(Files.isSymbolicLink(file.toPath()), "$path was written over while it could not be read")
        } finally {
            file.delete()
            file.writeText(text)
        }
    }

    private suspend fun ask(h: NeueHolders, tool: String, vararg input: Pair<String, JsonElement>): Part.ToolResult =
        h.ai.host.run(Part.ToolUse("t", tool, JsonObject(input.toMap())))

    private fun s(text: String) = JsonPrimitive(text)

    private suspend fun open(h: NeueHolders): String {
        val deck = "deck-u-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Deck U", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        return deck
    }

    @Test
    fun aNoteIsRefusedAndTheFileStays() = runBlocking {
        if (!here) return@runBlocking
        val h = TestHolders.make(scope)
        val deck = open(h)
        h.ai.session = AiSession("s-u")
        val files = h.ai.files
        val scopes = mapOf(
            "user" to MemoryKind.USER.file,
            "agent" to MemoryKind.AGENT.file,
            "deck" to AiMemory.path(MemoryKind.DECK, deck),
            "guide" to AiMemory.path(MemoryKind.GUIDE, deck),
        )
        for ((of, path) in scopes) {
            held(files, path, "# Kept\n\n- An older note.\n") {
                runBlocking {
                    val said = ask(h, "memory", "action" to s("add"), "scope" to s(of), "text" to s("A newer note."))
                    assertTrue(said.isError, "$of: ${said.content}")
                    assertTrue("could not be read" in said.content && "nothing was written" in said.content, said.content)
                    // Nor is it said to hold nothing.
                    val read = ask(h, "memory_read", "scope" to s(of))
                    assertTrue(read.isError && "could not be read" in read.content, "$of: ${read.content}")
                }
            }
            // Within reach again, it takes the note beside the older one.
            val kept = ask(h, "memory", "action" to s("add"), "scope" to s(of), "text" to s("A newer note."))
            assertFalse(kept.isError, "$of: ${kept.content}")
            val text = files.read(path).orEmpty()
            assertTrue("An older note." in text && "A newer note." in text, text)
            files.delete(path)
        }
    }

    @Test
    fun aGuidesProofsArePutAsideForNothing() = runBlocking {
        if (!here) return@runBlocking
        val h = TestHolders.make(scope)
        val deck = open(h)
        h.ai.session = AiSession("s-u")
        held(h.ai.files, Ledger.path(deck), "[]") {
            runBlocking {
                val said = ask(h, "memory", "action" to s("add"), "scope" to s("guide"), "text" to s("Go second."))
                assertTrue(said.isError && "could not be read" in said.content, said.content)
            }
        }
        // Neither half was written.
        assertNull(h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deck)))
    }

    /** B660: there, and read, and nothing this version makes anything of: a damaged one, or a newer version's. */
    @Test
    fun proofsAndPredictionsThatSayNothingAreNeverWrittenOver() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = open(h)
        h.ai.session = AiSession("s-u")
        val files = h.ai.files
        val path = Ledger.path(deck)
        for (torn in listOf("""[{"entry":"It opens 40% of""", """{"version":9,"proofs":[]}""")) {
            files.write(path, torn, whole = true)
            val said = ask(h, "memory", "action" to s("add"), "scope" to s("guide"), "text" to s("Go second."))
            assertTrue(said.isError && "$path is there but this version of Neue cannot read what it says" in said.content, said.content)
            assertTrue("update Neue" in said.content && "from a backup" in said.content, said.content)
            assertEquals(torn, files.read(path))
            // Neither half was written.
            assertNull(files.read(AiMemory.path(MemoryKind.GUIDE, deck)))
        }
        files.write(path, "[]", whole = true)
        assertFalse(ask(h, "memory", "action" to s("add"), "scope" to s("guide"), "text" to s("Go second.")).isError)

        val torn = """{"version":1,"predictions":[{"id":"p1","chance":0."""
        files.write(Predictions.PATH, torn, whole = true)
        val why = assertFailsWith<UnreadableFile> { h.ai.predictions(toAdd = true) }
        assertTrue("nothing was written" in why.message.orEmpty(), why.message)
        assertEquals(emptyList(), h.ai.predictions())
        assertEquals(torn, files.read(Predictions.PATH))
        files.delete(Predictions.PATH)
        files.delete(path)
        files.delete(AiMemory.path(MemoryKind.GUIDE, deck))
        assertEquals(emptyList(), h.ai.predictions(toAdd = true))
    }

    @Test
    fun aPlaybookIsLeftAsItIs() = runBlocking {
        if (!here) return@runBlocking
        val h = TestHolders.make(scope)
        val deck = open(h)
        h.ai.session = AiSession("s-u")
        held(h.ai.files, PlaybookPaths.of(deck), """{"deckId":"$deck"}""") {
            runBlocking {
                val entry = JsonObject(mapOf("kind" to s("principle"), "title" to s("Go second"), "body" to s("It wants to see their board first."), "source" to s("the person")))
                val said = ask(h, "playbook_write", "op" to s("add"), "deck_id" to s(deck), "entries" to JsonArray(listOf(entry)))
                assertEquals(AiLearn.UNREADABLE, said.content)
            }
        }
    }

    @Test
    fun whateverIsReadToBeChangedIsHeldToIt() = runBlocking {
        if (!here) return@runBlocking
        val h = TestHolders.make(scope)
        val files = h.ai.files
        for (path in listOf(ProposalPaths.of("deck-u"), ExamLog.path("deck-u"), Ledger.path("deck-u"))) {
            held(files, path, "{}") {
                assertNull(files.read(path))
                // Who reads it to change it hears so at once, whatever another reader finds meanwhile.
                assertFailsWith<UnreadableFile> { files.readToChange(path) }
                val why = assertFailsWith<UnreadableFile> { files.write(path, "new") }
                assertTrue("nothing was written" in why.message.orEmpty())
            }
            assertEquals("{}", files.read(path))
            files.write(path, "new")
            assertEquals("new", files.read(path))
            files.delete(path)
        }
    }

    @Test
    fun aClickSaysSoAndTheAppStaysOpen() = runBlocking {
        if (!here) return@runBlocking
        val h = TestHolders.make(scope)
        val files = h.ai.files
        val p = Proposal("p-u", "deck-u", "A change")
        held(files, ProposalPaths.of("deck-u"), "{}") {
            h.neue.note = null
            h.ai.answerProposal(p.copy(state = Proposal.DECLINED))
            assertTrue("could not be read" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
        }
        // An undo of the only entry of a file takes the file away: never one it could not read.
        val path = AiMemory.path(MemoryKind.DECK, "deck-u")
        held(files, path, "# Kept\n\n- An older note.\n") {
            h.neue.note = null
            h.ai.previewTuning(null, listOf(MemoryChange(path, listOf("A newer note."), emptyList())))
            h.ai.undoReview()
            assertTrue("could not be read" in h.neue.note?.message.orEmpty(), h.neue.note?.message)
            // Still listed, to be undone when it can be.
            assertEquals(1, h.ai.review?.size)
        }
        files.delete(path)
        files.delete(ProposalPaths.of("deck-u"))
    }
}

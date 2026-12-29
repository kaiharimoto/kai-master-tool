package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.tools.DeckToolScenes
import java.util.UUID
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/**
 * Undo all after a teaching run takes back what it wrote in the playbook, as it does its memory (B1396): only the playbook's words
 * went back, and Ai went on playing from what the person had refused. What somebody else wrote there meanwhile stays, and a
 * siding plan, which is the deck's own, is said.
 */
class UndoneWithItsPlaybookTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun principle(id: String, title: String) =
        Play(id, Play.Kind.PRINCIPLE, title, body = "The person holds to this in every made-up game that they play.", sources = listOf(Source("made-up notes")))

    private suspend fun NeueHolders.seeded(): String {
        val deck = "undone-" + UUID.randomUUID().toString().take(6)
        // A deck that can be sided: forty, and none of them the Extra Deck's (`SidingJudge`).
        deps.deckRepository.save(deck, "Lamps", Deck(DeckToolScenes.codes(1, 2, 3, 6, 7, 12, 13, 14).flatMap { c -> List(5) { c } }, emptyList(), DeckToolScenes.codes(14)))
        AiLearn(this, ai).save(Playbook(deck, listOf(principle("principle-1", "Go first"), principle("principle-2", "Keep one back")), next = 3))
        return deck
    }

    private suspend fun NeueHolders.write(deck: String, op: String, more: JsonObjectBuilder.() -> Unit) {
        val said = ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), "playbook_write", buildJsonObject { put("deck_id", deck); put("op", op); more() }))
        assertFalse(said.isError, said.content)
    }

    private suspend fun NeueHolders.adds(deck: String, title: String) = write(deck, "add") {
        putJsonArray("entries") {
            addJsonObject {
                put("kind", "principle"); put("title", title); put("body", "What a teaching run made of it, in words enough to be kept.")
                putJsonArray("sources") { addJsonObject { put("ref", "first principles") } }
            }
        }
    }

    private fun NeueHolders.titles(deck: String) = ai.playbookStored(deck)!!.entries.map { it.title }.sorted()

    @Test
    fun undoAllPutsThePlaybookBack() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            val was = h.ai.playbookStored(deck)!!.entries
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            h.adds(deck, "Never play around it")
            h.adds(deck, "Written, then taken out")
            h.write(deck, "remove") { put("id", h.ai.playbookStored(deck)!!.entries.last().id) }
            h.write(deck, "update") { put("id", "principle-1"); putJsonObject("entry") { put("body", "The other way about, as this run has it in its own words.") } }
            h.write(deck, "remove") { put("id", "principle-2") }
            h.ai.settleTuning()

            val change = h.ai.review!!.single()
            assertEquals(PlaybookPaths.of(deck), change.path)
            assertEquals(2 to 2, change.added.size to change.removed.size, "$change")
            h.ai.undoReview()
            assertNull(h.ai.review)
            assertEquals(was.sortedBy { it.id }, h.ai.playbookStored(deck)!!.entries.map { it.copy(updatedAt = 0) }.sortedBy { it.id })
            assertTrue("Never play around it" !in h.ai.files.read(PlaybookPaths.of(deck).removeSuffix(".json") + ".md")!!)
        }
    }

    @Test
    fun whatSomebodyElseWroteStaysAndIsSaid() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            h.adds(deck, "Never play around it")
            h.adds(deck, "Always play around it")
            // A lesson of a duel, kept by the person's own press meanwhile.
            AiLearn(h, h.ai).keep(deck, listOf(PlaybookEdits.Draft(Play.Kind.PRINCIPLE, "The person's own", "They pressed to have this one kept, and it is theirs alone.", sources = listOf(Source("a duel")))))
            h.ai.settleTuning()
            assertEquals(2, h.ai.review!!.single().added.size)
            val book = h.ai.playbookStored(deck)!!
            val changed = book.entries.single { it.title == "Always play around it" }
            AiLearn(h, h.ai).save(book.copy(entries = book.entries.map { if (it.id == changed.id) it.copy(body = "Put right by somebody since.") else it }))
            h.ai.undoReview()
            assertEquals(listOf("Always play around it", "Go first", "Keep one back", "The person's own"), h.titles(deck))
            assertEquals("“Always play around it” was changed since, and left as the playbook has it now.", h.neue.note?.message)
        }
    }

    /** A course's study writes by its own steps, days apart: kept with the course, and in no lesson's review. */
    @Test
    fun aStudysWritesAreItsOwn() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            withContext(StudyRun("made-up-course", deck, "Lamps", { emptyList() })) { h.adds(deck, "From the course") }
            assertTrue("From the course" in h.ai.files.read("courses/made-up-course/wrote.json").orEmpty())
            h.ai.settleTuning()
            assertNull(h.ai.review)
        }
    }

    /** Everything forgotten, nothing of it waits in a review: Undo all would write it back, and the run under way would offer it (B1381). */
    @Test
    fun whatIsForgottenIsInNoReview() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            // Two runs over, one review under the other, and a third under way.
            repeat(3) { n ->
                h.ai.files.write("USER.md", "- made-up words $n\n")
                h.ai.tuneBefore = h.ai.reviewSnapshot()
                h.adds(deck, "Learned in run $n")
                h.ai.files.write("USER.md", "- other words $n\n")
                if (n < 2) h.ai.settleTuning()
            }
            assertEquals(1, h.ai.reviewsUnder.size)
            assertEquals(0, h.ai.forgetEverything())
            assertNull(h.ai.review)
            h.ai.newChat()
            repeat(4) { h.ai.undoReview() }
            assertNull(h.ai.review)
            assertNull(h.ai.files.read("USER.md"))
            assertNull(h.ai.files.read(PlaybookPaths.of(deck)))
        }
    }

    /** What a tool or Ai itself said is not the person's word, though the entry quotes it to the letter (B1398). */
    @Test
    fun onlyWhatThePersonSaidIsTheirWord() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            val read = Part.ToolUse("read", "memory_read", buildJsonObject { })
            h.ai.session = AiSession(
                "s-" + UUID.randomUUID(), "c",
                turns = listOf(
                    ChatTurn.user("I always hold two lamps back."),
                    ChatTurn(Role.ASSISTANT, listOf(Part.Text("You never light the red lamp first."), read)),
                    ChatTurn(Role.USER, listOf(Part.ToolResult("read", "memory_read", "They light the blue lamp last."))),
                ),
            )
            for ((words, theirs) in listOf("always hold two lamps back" to true, "never light the red lamp first" to false, "light the blue lamp last" to false)) {
                h.write(deck, "add") {
                    putJsonArray("entries") {
                        addJsonObject {
                            put("kind", "principle"); put("title", words); put("body", "What a teaching run made of it, in words enough to be kept.")
                            putJsonArray("sources") { addJsonObject { put("ref", "the person"); put("note", words) } }
                        }
                    }
                }
                val ref = h.ai.playbookStored(deck)!!.entries.single { it.title == words }.sources.single().ref
                assertEquals(if (theirs) "the person" else "Ai's account of the person", ref, words)
            }
        }
    }

    @Test
    fun aSidingPlanIsSaid() = runBlocking {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        withContext(Dispatchers.Main) {
            val deck = h.seeded()
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            suspend fun sides() {
                val said = h.ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), "set_siding_plan", buildJsonObject { put("deck_id", deck); put("against", "Mirrors"); put("turn", "first"); put("why", "To see") }))
                assertFalse(said.isError, said.content)
            }
            sides()
            h.ai.settleTuning()
            assertNull(h.ai.review)
            assertEquals(sidedWords(listOf("Lamps against Mirrors")), h.ai.notice)
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            h.adds(deck, "Never play around it")
            sides()
            h.ai.settleTuning()
            assertEquals(listOf("Lamps against Mirrors"), h.ai.reviewSided)
            h.ai.undoReview()
            assertEquals(emptyList(), h.ai.reviewSided)
        }
    }
}

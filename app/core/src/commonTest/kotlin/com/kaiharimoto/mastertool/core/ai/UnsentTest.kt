package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.operator.OperatorFiles
import com.kaiharimoto.mastertool.core.sync.InboundPath
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B790: what is half written to Ai is there again when Android has ended the app. */
class UnsentTest {
    private fun again(u: Unsent, id: String?, text: String, stands: (String) -> Boolean = { true }) =
        Unsent.read(u.toKeep(id, text)?.let(Unsent::write), stands)

    @Test
    fun theWordsWaitForTheirConversation() {
        val u = again(Unsent.read(null) { true }, "lamps", "Half a \"question\"\nand a line")
        assertNull(u.take(null), "not another's")
        assertEquals("Half a \"question\"\nand a line", u.take("lamps"))
        assertNull(u.take("lamps"), "given back once")
        // Given back and sent: the file is to hold none of it.
        assertEquals(Unsent.Kept(), u.toKeep("lamps", " "))
    }

    @Test
    fun wordsNeverGivenBackStandBeforeTheNewOnes() {
        val u = again(Unsent.read(null) { true }, "lamps", "First")
        assertEquals(mapOf("lamps" to "First\n\nThen"), u.toKeep("lamps", "Then")?.words)
        assertEquals(mapOf("lamps" to "First", "" to "To nobody yet"), u.toKeep(null, "To nobody yet")?.words)
    }

    @Test
    fun aConversationThatIsGoneTakesItsWordsWithIt() {
        val u = again(Unsent.read(null) { true }, "lamps", "First") { false }
        assertNull(u.take("lamps"))
        assertEquals(Unsent.Kept(), u.toKeep(null, ""), "and the file lets go of them")
    }

    @Test
    fun whatTheFileSaysAlreadyIsNotWrittenAgainAndOneThatDoesNotReadNever() {
        val u = again(Unsent.read(null) { true }, "lamps", "First")
        assertNull(u.toKeep(null, ""))
        assertNull(Unsent.read(null) { true }.toKeep(null, ""), "nothing written, nothing made")
        for (bad in listOf("[1, 2", "[]", "")) assertNull(Unsent.read(bad) { true }.toKeep(null, "Words"), bad)
    }

    @Test
    fun itIsThisDevicesAlone() {
        assertTrue(InboundPath.aiPrivate(Unsent.PATH))
        assertNotNull(OperatorFiles.refusal("ai/${Unsent.PATH}"))
    }

    private fun waited(vararg w: Pair<Long, String>) = w.map { (at, text) -> Unsent.Waiting(at, text) }
    private fun person(at: Long, vararg words: String) = ChatTurn(Role.USER, words.map { Part.Text(it) }, at)

    /** B1273: what waits while Ai works is there again after the box's own words, and one an older app would pass over. */
    @Test
    fun whatWaitedIsBackAfterTheBoxsWords() {
        val kept = Unsent.read(null) { true }.toKeep("lamps", "Half", waited(5L to "One", 6L to " ", 7L to "Two"))!!
        val text = Unsent.write(kept)
        assertEquals("""{"lamps":"Half","queued":{"lamps":[{"at":5,"text":"One"},{"at":7,"text":"Two"}]}}""", text)
        val u = Unsent.read(text) { it == "lamps" }
        assertNull(u.toKeep(null, ""), "the file says it already")
        assertEquals("Half\n\nOne\n\nTwo", u.take("lamps", listOf(person(4, "One"))))
        assertEquals(Unsent.Kept(), u.toKeep("lamps", ""))
        // Never given back, they go on waiting before those queued now; and go with their conversation.
        val v = Unsent.read(text) { true }
        assertEquals(waited(5L to "One", 7L to "Two", 9L to "Three"), v.toKeep("lamps", "", waited(9L to "Three"))?.queued?.get("lamps"))
        v.forget("lamps")
        assertEquals(Unsent.Kept(), v.toKeep(null, ""))
        assertNull(Unsent.read(text) { false }.take("lamps"))
    }

    /** One the conversation holds from when it was queued was told: read at a step, or sent with others as one message. */
    @Test
    fun whatWasToldIsNotGivenBackAsWell() {
        fun left(vararg turns: ChatTurn) = Unsent.read(Unsent.write(Unsent.Kept(queued = mapOf("lamps" to waited(5L to "Yes", 8L to "Yes", 9L to "And boats?"))))) { true }.take("lamps", turns.toList())
        assertEquals("Yes\n\nYes\n\nAnd boats?", left(person(4, "Yes"), person(9, "Yes, please"), ChatTurn(Role.ASSISTANT, listOf(Part.Text("And boats?")), 9)))
        assertEquals("Yes\n\nAnd boats?", left(person(6, "Yes")))
        assertEquals("Yes\n\nAnd boats?", left(QueuedWords.turn(listOf(Queued("Yes")), 6)))
        assertNull(left(person(9, "Yes\n\nYes\n\nAnd boats?")))
        assertEquals("Yes\n\nYes\n\nAnd boats?", left(person(9, "Yes\n\nYes\n\nAnd boats?").copy(by = "app:crew")))
    }
}

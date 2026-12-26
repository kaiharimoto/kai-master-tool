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
        assertEquals(emptyMap(), u.toKeep("lamps", " "))
    }

    @Test
    fun wordsNeverGivenBackStandBeforeTheNewOnes() {
        val u = again(Unsent.read(null) { true }, "lamps", "First")
        assertEquals(mapOf("lamps" to "First\n\nThen"), u.toKeep("lamps", "Then"))
        assertEquals(mapOf("lamps" to "First", "" to "To nobody yet"), u.toKeep(null, "To nobody yet"))
    }

    @Test
    fun aConversationThatIsGoneTakesItsWordsWithIt() {
        val u = again(Unsent.read(null) { true }, "lamps", "First") { false }
        assertNull(u.take("lamps"))
        assertEquals(emptyMap(), u.toKeep(null, ""), "and the file lets go of them")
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
}

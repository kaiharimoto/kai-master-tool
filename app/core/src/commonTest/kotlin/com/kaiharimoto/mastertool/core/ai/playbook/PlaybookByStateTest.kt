package com.kaiharimoto.mastertool.core.ai.playbook

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** W.2b (`W.md` §7): the table's playbook by card id and state, behind its switch; off, the table reads as it did. */
class PlaybookByStateTest {
    private fun decision(id: String, card: String) = Play(id, Play.Kind.DECISION, "Use $card", cards = listOf(card), situation = "s", choice = "c", sources = listOf(Source("x")))

    private val book = Playbook("d1", listOf(decision("a", "Ash Blossom"), decision("b", "Ash Blossom"), decision("c", "Ash Blossom")))
    private val at = PlaybookSearch.Position(hand = listOf("Ash Blossom"))

    /** Two names for one card: the key reads both as the card. */
    private val key: (String) -> String = { n -> if (n.lowercase().startsWith("ash blossom")) "#14558127" else n.lowercase() }

    @Test
    fun offTheTableReadsAsItDid() {
        assertEquals(PlaybookSearch.relevant(book, at, 6_000), PlaybookSearch.relevant(book, at, 6_000, by = null))
        assertFalse("[said]" in PlaybookSearch.relevant(book, at, 6_000).first)
    }

    @Test
    fun aContradictedEntryIsNeverShownAndACheckedOneComesFirstTagged() {
        val by = PlaybookSearch.ByState(key, mapOf("p:a" to "said", "p:b" to "contradicted", "p:c" to "checked"))
        val (text, _) = PlaybookSearch.relevant(book, at, 6_000, by)
        assertFalse("[b]" in text, text)
        val lines = text.lines().filter { it.startsWith("[") }
        assertTrue(lines.first().startsWith("[chk] [c]"), text)
        assertTrue(lines.any { it.startsWith("[said] [a]") }, text)
    }

    @Test
    fun aCardIsFoundByIdWhateverItsNameAtTheTable() {
        val at = PlaybookSearch.Position(hand = listOf("Ash Blossom & Joyous Spring"))
        // By name the table's spelling misses the entry's; by id it is the same card.
        assertTrue(PlaybookSearch.relevant(book, at, 6_000).first.length < PlaybookSearch.relevant(book, at, 6_000, PlaybookSearch.ByState(key, emptyMap())).first.length)
    }
}

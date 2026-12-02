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
        // Two names no reading of words joins — only the card's id does (an alternate name, a translation). Beside it, an entry
        // about another card with more sources: by name it ranks first, since nothing in the hand meets either; by id the
        // entry the hand holds ranks first (the review of 46658159: compared by length, the tags alone made the old test pass).
        val other = decision("z", "Raigeki").copy(sources = (1..5).map { Source("s$it") })
        val book = Playbook("d1", listOf(other, decision("a", "Kaiser Colosseum")))
        val at = PlaybookSearch.Position(hand = listOf("Coliseum of the Emperor"))
        val key: (String) -> String = { n -> if ("colosseum" in n.lowercase() || "coliseum" in n.lowercase()) "#35059553" else n.lowercase() }
        fun first(text: String) = text.lines().first { it.startsWith("[") }
        val byName = PlaybookSearch.relevant(book, at, 6_000).first
        val byId = PlaybookSearch.relevant(book, at, 6_000, PlaybookSearch.ByState(key, emptyMap())).first
        assertTrue(first(byName).startsWith("[z]"), "by name: $byName")
        assertTrue(first(byId).startsWith("[said] [a]"), "by id: $byId")
    }

    /**
     * Cue cooling (after Dec 7, its own switch): a cold entry ranks after every warm one, whatever its state, and fills only
     * room the warm ones left; with no cold marks the table reads exactly as W.2b left it.
     */
    @Test
    fun aColdEntryComesAfterEveryWarmOneAndOnlyInRoomLeft() {
        val states = mapOf("p:a" to "said", "p:b" to "said", "p:c" to "checked")
        val warm = PlaybookSearch.relevant(book, at, 6_000, PlaybookSearch.ByState(key, states))
        assertEquals(warm, PlaybookSearch.relevant(book, at, 6_000, PlaybookSearch.ByState(key, states, cold = emptySet())), "no marks: as before")
        val cooled = PlaybookSearch.ByState(key, states, cold = setOf("p:c"))
        val lines = PlaybookSearch.relevant(book, at, 6_000, cooled).first.lines().filter { it.startsWith("[") }
        assertTrue(lines.last().startsWith("[chk] [c]"), "the checked entry, cooled, comes last: $lines")
        assertEquals(3, lines.size, "never deleted: shown where there is room")
        // Room for two: the cold one is the one left out.
        val one = PlaybookSearch.relevant(book, at, 6_000, cooled).first.lines().filter { it.startsWith("[") }.take(2).joinToString("\n").length + 1
        val tight = PlaybookSearch.relevant(book, at, one, cooled).first
        assertFalse("[c]" in tight, tight)
    }

    /** The review of 1cab99a6: a matchup named for a card the other seat has shown counts the same by id as by name. */
    @Test
    fun aMatchupNamedForACardTheyShowedCountsByIdToo() {
        val matchup = Play("m", Play.Kind.MATCHUP, "Into Branded", against = "Branded Despia", sources = listOf(Source("x")))
        val book = Playbook("d1", listOf(matchup))
        val at = PlaybookSearch.Position(theirs = listOf("Branded Despia"))
        val byName = PlaybookSearch.relevant(book, at, 6_000)
        val byId = PlaybookSearch.relevant(book, at, 6_000, PlaybookSearch.ByState({ "#1" }, emptyMap()))
        assertTrue("[m]" in byName.first, byName.first)
        assertTrue("[m]" in byId.first, byId.first)
    }
}

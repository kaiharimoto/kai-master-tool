package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.playbook.MatchupWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.siding.Turn
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B1391 and B1393: what Ai writes of siding and of an opponent, judged by code before it is kept. */
class SidingJudgeTest {
    private fun card(id: Int, name: String, frame: String = "effect", other: List<Int> = emptyList()) =
        Card(id = CardId(id), name = name, type = if (frame == "fusion") "Fusion Monster" else "Effect Monster", frameType = frame, alternateIds = other.map(::CardId))

    private val index = CardIndex.build(
        listOf(card(1, "Lantern Fox", other = listOf(11)), card(2, "Quiet Reed"), card(3, "Marsh Bell"), card(4, "Ember, the Second"), card(5, "Tide Wyrm", "fusion"), card(6, "Elsewhere")),
    )
    private fun of(vararg n: Pair<Int, Int>) = n.flatMap { (id, k) -> List(k) { CardId(id) } }
    private val deck = Deck(main = of(11 to 3, 2 to 37), extra = of(5 to 1), side = of(3 to 3, 4 to 2, 5 to 1))

    private fun problems(out: List<String>, into: List<String>) = SidingJudge.judge(deck, out, into, index).problems

    @Test
    fun aPlanThatCanBePlayedIsTheDecksOwnCopies() {
        val plan = assertNotNull(SidingJudge.judge(deck, listOf("2 Lantern Fox", "Quiet Reed"), listOf("3 Marsh Bell"), index).plan)
        assertEquals(of(11 to 2, 2 to 1), plan.out, "another printing is the same card, and the deck's own copies go")
        assertEquals(of(3 to 3), plan.into)
        assertNotNull(SidingJudge.judge(deck, emptyList(), emptyList(), index).plan, "nothing moved is a plan")
    }

    @Test
    fun aPlanThatCannotIsRefusedWholeWithEveryReason() {
        assertEquals(
            listOf("Elsewhere is not in the Main or Extra Deck, so it cannot go out", "The Side Deck holds 2 Ember, the Second: 3 cannot come in"),
            problems(listOf("Elsewhere"), listOf("3 Ember, the Second")),
        )
        assertEquals(listOf("1 go out and 3 come in: as many come in as go out"), problems(listOf("Lantern Fox"), listOf("3 Marsh Bell")))
        assertEquals(listOf("The Main or Extra Deck holds 3 Lantern Fox: 4 cannot go out"), problems(listOf("4 Lantern Fox"), emptyList()))
        assertTrue(problems(listOf("Zzz Nobody"), emptyList()).single().startsWith("no card is called “Zzz Nobody”"))
        assertTrue(problems(listOf("Lantern Fox"), listOf("Tide Wyrm")).single().startsWith("Your Main Deck needs"), "legal after, by the one rule")
        assertNull(SidingJudge.judge(deck, listOf("Lantern Fox", "Elsewhere"), listOf("Marsh Bell"), index).plan, "never in part")
    }

    private fun matchup(body: String, cards: List<String> = emptyList(), sources: List<String> = listOf("replay 7, game 2"), kind: Play.Kind = Play.Kind.MATCHUP) =
        Play("matchup-1", kind, "Against Marsh", body, cards = cards, against = "Marsh", sources = sources.map { Source(it) })

    private val held = MatchupWords.Held(::problems, listOf("Lantern Fox", "Marsh Bell"), { index.byName(it) != null })
    private fun missided(body: String) = MatchupWords.missided(matchup(body), held)

    @Test
    fun aMatchupsPlanIsReadFromItsLines() {
        val body = "Slow them down.\n- **Going first, out:** 1 Lantern Fox, 2 Quiet Reed.\n- Going first, in: 1 Marsh Bell, 2 Ember, the Second\nGoing second out: nothing\nGoing second in: none"
        assertEquals(
            listOf(
                MatchupWords.Written(Turn.FIRST, listOf("1 Lantern Fox", "2 Quiet Reed."), listOf("1 Marsh Bell", "2 Ember, the Second")),
                MatchupWords.Written(Turn.SECOND, emptyList(), emptyList()),
            ),
            MatchupWords.plans(body),
        )
        assertNull(missided(body))
        assertEquals("its plan going second cannot be played: 2 go out and 0 come in: as many come in as go out", missided("Second, out: 2 Quiet Reed"))
        assertTrue(MatchupWords.plans("In short: win. The way out: none. Out of cards: lose.").isEmpty(), "words are no plan")
    }

    /** The form a model comes near to is the form: neither read nor sent back, a plan was never judged. */
    @Test
    fun aPlanNearTheFormIsReadToo() {
        val out = listOf("4 Lantern Fox")
        for ((line, turn) in listOf(
            "1. Going first, out: 4 Lantern Fox" to Turn.FIRST, "Going 1st, out: 4 Lantern Fox" to Turn.FIRST, "2) Going 2nd out: 4 Lantern Fox" to Turn.SECOND,
            "Game 2 going second, out: 4 Lantern Fox" to Turn.SECOND, "Going first (if they open: slow), out: 4 Lantern Fox" to Turn.FIRST,
            "Out going first: 4 Lantern Fox" to Turn.FIRST, "Out (going second): 4 Lantern Fox" to Turn.SECOND, "Going first \u2014 side out: 4 Lantern Fox" to Turn.FIRST,
            "Going first: out: 4 Lantern Fox" to Turn.FIRST, "In the second game, going first, out: 4 Lantern Fox" to Turn.FIRST, "Going first:\nOut: 4 Lantern Fox" to Turn.FIRST,
            "3. Out: 4 Lantern Fox" to null, "Side out: 4 Lantern Fox" to null,
        )) {
            assertEquals(listOf(MatchupWords.Written(turn, out, emptyList())), MatchupWords.plans(line), line)
            assertTrue(assertNotNull(missided(line), line).contains("holds 3 Lantern Fox"), line)
        }
        val both = "**Going first**\nOut: 1 Lantern Fox\nIn: 1 Marsh Bell\n**Going second:**\nOut: 1 Quiet Reed\nIn: 1 Marsh Bell"
        assertEquals(listOf(Turn.FIRST, Turn.SECOND), MatchupWords.plans(both).map { it.turn }, "each under its own heading")
        assertNull(missided(both))
    }

    /** What has a turn and a way and cards with counts, and is not the form, is sent back for it; words about them are left. */
    @Test
    fun aPlanTooFarFromTheFormIsSentBack() {
        listOf(
            "Going first against slow decks out: 1 Lantern Fox", "Going first: out 1 Lantern Fox, in 1 Marsh Bell", "Going second, out on the draw: 1 Lantern Fox",
            "Going first or going second, out: 1 Lantern Fox", "Going first, out:\n- 4 Lantern Fox", "Out: 1 Quiet Reed\nIn: 1 Marsh Bell\nGoing first the cards that go in: 1 Lantern Fox",
        ).forEach { assertTrue(assertNotNull(missided(it), it).contains(MatchupWords.FORM), it) }
        listOf(
            "In game 1 going first: they open Marsh Bell.", "In the first turn: Marsh Bell comes down.", "Going first, in the mirror: 2 Marsh Bell win it.", "The second effect comes out: Marsh Bell.",
            "On their first turn they bring out: 2 Marsh Bell.", "Going second they side in: 2 Marsh Bell.", "First: hold Lantern Fox.", "Going first: 1 Lantern Fox is enough.", "Go first and side in",
        ).forEach { assertNull(missided(it), it); assertTrue(MatchupWords.plans(it).isEmpty(), it) }
    }

    /** Only a sentence that tells to side a card: one refused for nothing at night costs a unit. */
    @Test
    fun sidingToldWithNoPlanIsSentBackForOne() {
        assertTrue(assertNotNull(missided("Going second, side out Lantern Fox for speed.")).contains(MatchupWords.FORM))
        // A count straight after it asks for the form, whatever the card: one of neither deck is the worst of them.
        for (told in listOf("Side out 3 Elsewhere Heron.", "Going first, side out 3 Elsewhere Heron.", "Siding in 2x Elsewhere Heron is right.")) {
            assertTrue(assertNotNull(missided(told), told).contains(MatchupWords.FORM), told)
        }
        for (left in listOf("They side out 3 Elsewhere Heron.", "Never side out 3 Elsewhere Heron.", "After siding in 3 Elsewhere Heron, wait.", "3 Elsewhere Heron come from the side.")) {
            assertNull(missided(left), left)
        }
        fun tells(text: String) = MatchupWords.tellsToSide(text, listOf("Lantern Fox", "Ember, the Second"))
        assertTrue(tells("Going second, side in Ember, the Second."))
        assertTrue(tells("Side in ember, the first of the line"), "a longer name by its first two words")
        listOf(
            "They side in Lantern Fox.", "Your opponent may side out his Lantern Fox.", "Never side out Lantern Fox here.", "Hold Lantern Fox on the side.",
            // What an opponent-read unit writes, all of it true (critic A's reading of B1391).
            "Watch for Lantern Fox from the side.", "They may have Lantern Fox from the side.", "After siding in, Lantern Fox slows every opener.", "Side in or out, Lantern Fox is their best card.",
            "Bring Ember the Second in from the side deck.",
            "Side out the slow cards. Lantern Fox stays.", "The author sides out Lantern Fox.", "Side in the traps.",
        ).forEach { assertFalse(tells(it), it) }
        assertNull(MatchupWords.missided(matchup("Side out Lantern Fox.", kind = Play.Kind.PRINCIPLE), held))
    }

    @Test
    fun whatAnOpponentPlaysRestsOnSomethingRead() {
        fun why(p: Play) = MatchupWords.unnamed(p, held) ?: MatchupWords.unsourced(p)
        assertNull(why(matchup("It works.", listOf("Marsh Bell"))))
        assertTrue(assertNotNull(why(matchup("It works.", listOf("Marsh Bell", "Marsh Nobody")))).contains("“Marsh Nobody”"))
        listOf("general knowledge", "General knowledge of Marsh decks", "My own reasoning", "Common knowledge").forEach {
            assertTrue(assertNotNull(why(matchup("It works.", sources = listOf(it)))).contains(it), it)
        }
        // A date is no reading: every skill has one written after its source (critic A's reading of B1393).
        listOf(
            "general knowledge, 2026-12-28", "general knowledge, 2026-12-28 10:20", "general knowledge, 2026-12-28T10:20", "model knowledge 2026", "training data, 2026-12-28", "Training data (28 December 2026)", "general knowledge: December 28th, 2026", "training data/general knowledge",
            "own reasoning, 28/12/2026", "from memory as of 2026-12", "2026-12-28", "common knowledge, 20261228",
        ).forEach { assertTrue(assertNotNull(why(matchup("It works.", sources = listOf(it))), it).contains("read somewhere first"), it) }
        listOf("the person, 2026-12-28", "game 2", "game 2, 2026-12-28", "first principles, 2026-12-28", "Marsh list, 28 December 2026", "made.up/knowledge").forEach { assertNull(why(matchup("It works.", sources = listOf(it))), it) }
        assertNull(why(matchup("It works.", sources = listOf("general knowledge", "Marsh list, 3rd place"))), "one that was read is enough")
        listOf("https://made.up/knowledge", "course:marsh-knowledge", "seminar:s1@00:07", "the deck in the web").forEach { assertNull(why(matchup("It works.", sources = listOf(it))), it) }
        assertNotNull(why(matchup("Theirs.", sources = listOf("general knowledge"), kind = Play.Kind.CARD)))
        assertNull(why(matchup("A rule.", sources = listOf("general knowledge"), kind = Play.Kind.PRINCIPLE)))
    }

    /** An entry of before keeps its words when only a source is added to it. */
    @Test
    fun onlyWhatAnEntryNowSaysIsJudged() {
        val old = matchup("Side out Lantern Fox.", sources = listOf("general knowledge"))
        assertTrue(MatchupWords.changed(null, old))
        assertFalse(MatchupWords.changed(old, old.copy(sources = old.sources + Source("replay 2"), updatedAt = 5)))
        assertTrue(MatchupWords.changed(old, old.copy(body = "Side out Quiet Reed.")))
    }
}

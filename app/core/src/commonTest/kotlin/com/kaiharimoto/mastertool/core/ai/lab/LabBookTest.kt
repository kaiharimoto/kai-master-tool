package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A made-up deck (the repository is public: kai's lists never enter it). */
internal object LabFixture {
    val names = listOf("Arianna the Labrynth Servant", "Welcome Labrynth", "Lady Labrynth of the Silver Castle", "Ash Blossom & Joyous Spring", "Big Welcome Labrynth", "Pot of Greed")
    val texts = mapOf(
        "arianna the labrynth servant" to "If this card is Normal or Special Summoned: You can add 1 \"Labrynth\" Spell/Trap from your Deck to your hand, except \"Arianna the Labrynth Servant\".",
        "welcome labrynth" to "Special Summon 1 \"Labrynth\" monster from your hand or Deck.",
        "lady labrynth of the silver castle" to "Your Normal Trap Cards that leave the field are banished instead.",
        "ash blossom & joyous spring" to "When a card or effect is activated that includes adding a card from the Deck to the hand: You can discard this card; negate that effect.",
        "big welcome labrynth" to "Special Summon 1 \"Labrynth\" monster from your hand or Deck.",
        "pot of greed" to "Draw 2 cards.",
    )
    val known: (String) -> String? = { n -> names.firstOrNull { it.equals(n.trim(), ignoreCase = true) } }
    val text: (String) -> String? = { n -> texts[n.trim().lowercase()] }
    val main = List(3) { "Arianna the Labrynth Servant" } + List(3) { "Welcome Labrynth" } + List(2) { "Big Welcome Labrynth" } + List(32) { "Lady Labrynth of the Silver Castle" }
    val deck = GuideMeasures.Deck(main, emptyList(), List(3) { "Ash Blossom & Joyous Spring" })
    val ctx = BookWriter.Context(known, main, now = 1000L, deckPrint = "print-1", notesHash = "notes-1")

    fun obj(s: String): JsonObject = Json.parseToJsonElement(s).jsonObject

    /** A transcript where hand_odds said 74.2 %. */
    val oddsSaid: List<ChatTurn> = listOf(
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c1", "hand_odds", obj("""{"cards":["Arianna the Labrynth Servant"]}"""))), 1),
        ChatTurn(Role.USER, listOf(Part.ToolResult("c1", "hand_odds", "At least one in five cards: 74.2 %")), 2),
    )
}

class LabBookTest {
    private val f = LabFixture
    private fun write(json: String) = f.obj("""{"action":"write_chapter","chapter":$json}""")
    private val good = """{"title":"Lines","sections":[{"title":"Arianna alone","blocks":[{"type":"text","text":"Open [[Arianna the Labrynth Servant]]: 74.2 % of hands."}]}]}"""

    @Test
    fun aChapterIsKeptAsTheShippedToolKeepsIt() {
        val out = LabBook.run(write(good), GuideBook("Deck"), f.ctx, f.oddsSaid, emptyList())
        assertTrue(out.result.ok, out.result.message)
        assertNull(out.refused)
        assertEquals("print-1", out.result.book.chapters.single().deckPrint)
        assertEquals(out.result.book, BookWriter.writeChapter(GuideBook("Deck"), f.obj(good), f.ctx).book)
    }

    @Test
    fun aNumberNothingComputedIsRefusedAndTheLabsOwnFirstMessageProvesNothing() {
        val none = LabBook.run(write(good), GuideBook("Deck"), f.ctx, emptyList(), emptyList())
        assertFalse(none.result.ok)
        assertEquals(LabBook.NUMBERS, none.refused)
        assertTrue("74.2 %" in none.result.message)
        // The brief is the lab's, not a person's: a number in it proves nothing.
        val brief = listOf(ChatTurn.user("Write the guide. Arianna opens 74.2 % of hands."))
        assertEquals(LabBook.NUMBERS, LabBook.run(write(good), GuideBook("Deck"), f.ctx, brief, emptyList()).refused)
        // The guide's notes prove a number, as in the shipped check; and an estimate is left alone.
        assertTrue(LabBook.run(write(good), GuideBook("Deck"), f.ctx, emptyList(), listOf("Arianna opens 74.2 % of hands.")).result.ok)
        val estimate = good.replace("74.2 % of hands.", "about 74 % of hands (estimate).")
        assertTrue(LabBook.run(write(estimate), GuideBook("Deck"), f.ctx, emptyList(), emptyList()).result.ok)
    }

    @Test
    fun withPartialChaptersTheSectionsThatPassAreKept() {
        val mixed = """{"title":"Lines","sections":[
            {"title":"Arianna alone","blocks":[{"type":"text","text":"Open [[Arianna the Labrynth Servant]]."}]},
            {"title":"Odds","blocks":[{"type":"text","text":"It opens 91 % of hands."}]},
            {"title":"Ghost","blocks":[{"type":"lesson","maxim":"m","card":"Not A Card"}]}]}"""
        val whole = LabBook.run(write(mixed), GuideBook("Deck"), f.ctx, emptyList(), emptyList())
        assertFalse(whole.result.ok)
        val part = LabBook.run(write(mixed), GuideBook("Deck"), f.ctx, emptyList(), emptyList(), partial = true)
        assertTrue(part.result.ok, part.result.message)
        assertEquals(1, part.keptSections)
        assertEquals(3, part.sentSections)
        assertEquals(listOf("Arianna alone"), part.result.book.chapters.single().sections.map { it.title })
        assertTrue("Kept 1 of 3 sections" in part.result.message, part.result.message)
        assertTrue("91 %" in part.result.message && "Not A Card" in part.result.message, part.result.message)
        assertEquals(LabBook.CHECK, part.refused)
        // Nothing passing is the whole refusal, as shipped.
        val bad = """{"title":"Lines","sections":[{"title":"Odds","blocks":[{"type":"text","text":"It opens 91 % of hands."}]}]}"""
        val none = LabBook.run(write(bad), GuideBook("Deck"), f.ctx, emptyList(), emptyList(), partial = true)
        assertFalse(none.result.ok)
        assertEquals(LabBook.NUMBERS, none.refused)
    }

    @Test
    fun theOtherActionsAreBookWritersOwn() {
        val outlined = LabBook.run(f.obj("""{"action":"set_outline","chapters":[{"title":"Lines"},{"title":"Matchups"}]}"""), GuideBook("Deck"), f.ctx, emptyList(), emptyList())
        assertTrue(outlined.result.ok)
        assertEquals(2, outlined.result.book.chapters.size)
        val facts = LabBook.run(f.obj("""{"action":"facts"}"""), outlined.result.book, f.ctx, emptyList(), emptyList())
        // The deck's facts are worked out from the run's deck whether or not roles are set yet: the cards fall under "Other".
        assertTrue("Deck: 40 cards" in facts.result.message, facts.result.message)
        val front = LabBook.run(
            f.obj("""{"action":"set_front","roles":[{"name":"Starters","cards":[{"card":"Nope Card","copies":3}]}]}"""), outlined.result.book, f.ctx, emptyList(), emptyList(),
        )
        assertFalse(front.result.ok)
        assertEquals(LabBook.CHECK, front.refused)
        assertFalse(LabBook.run(f.obj("""{"action":"replace_everything"}"""), GuideBook("Deck"), f.ctx, emptyList(), emptyList()).result.ok)
    }
}

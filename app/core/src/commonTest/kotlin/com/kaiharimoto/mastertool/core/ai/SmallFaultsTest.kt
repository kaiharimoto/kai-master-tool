package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.MatchupCheck
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepAnswers
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeStream
import com.kaiharimoto.mastertool.core.ai.cli.CliCarry
import com.kaiharimoto.mastertool.core.ai.code.Admit
import com.kaiharimoto.mastertool.core.ai.code.Mutants
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.memory.MemoryQuery
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.DeckSkills
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepGates
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Themes
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Small faults in what Ai is told and what is read of it, each once wrong (`docs/rust/BUGS.md`, by number). */
class SmallFaultsTest {
    private fun json(text: String): JsonObject = Json.parseToJsonElement(text).jsonObject

    /** B31: a card with no letter in its name is in every deck's name. */
    @Test
    fun aNameOfMarksAloneIsNobodysMatchup() {
        val matchup = Play("matchup-1", Play.Kind.MATCHUP, "Into the Lamps", body = "Hold back.", against = "Lamps", sources = listOf(Source("ch. 1")))
        val principle = Play("principle-2", Play.Kind.PRINCIPLE, "Count your cards", sources = listOf(Source("ch. 1")))
        val at = PlaybookSearch.Position(theirs = listOf("???"))
        assertTrue(PlaybookSearch.relevant(Playbook("d", listOf(matchup, principle)), at, 10_000).first.startsWith("[principle-2]"))
        val named = PlaybookSearch.Position(theirs = listOf("Lamps"))
        assertTrue(PlaybookSearch.relevant(Playbook("d", listOf(matchup, principle)), named, 10_000).first.startsWith("[matchup-1]"))
    }

    /** B32: a wrong version is another version, and only the word itself is a `return` or an `if`. */
    @Test
    fun aWrongVersionIsNeverTheSameCode() {
        for (src in listOf(
            "function main(a) { if (a.x) { } return a.y; }", "function main(a) { if (a.x) { /* later */ } return a.y; }",
            "function main(a) { return null; }", "function main(a) { return  null ; }",
        )) assertTrue(Mutants.all(src).none { it.code.filterNot(Char::isWhitespace) == src.filterNot(Char::isWhitespace) }, src)
        assertTrue(Mutants.all("function main(a) { if (a.x) { /* later */ } }").isEmpty())
        assertTrue(Mutants.all("my_return (a); return_all (b); \$return (c);").isEmpty())
        assertTrue(Mutants.all("my_if (a) { b(); } if_any (a) { b(); } \$if (a) { b(); }").isEmpty())
        assertEquals(listOf(Mutants.BRANCH), Mutants.all("if (a) { b(); }").map { it.kind })
    }

    /** B32: a report whose words are lists or objects is read, never thrown on. */
    @Test
    fun aReportOfOddShapesIsRead() {
        val odd = Json.parseToJsonElement("""[{"name":["a"],"ok":true},{"name":"b","ok":{}},{"name":"c","ok":true}]""")
        assertEquals(listOf("" to true, "b" to false, "c" to true), Admit.cases(Admit.Ran(odd, "")))
    }

    /** B33: the person's word, not a book whose title begins like it. */
    @Test
    fun onlyThePersonIsThePerson() {
        fun of(ref: String) = BrainItems.sourceOf(Play("card-1", Play.Kind.CARD, "A card", sources = listOf(Source(ref))))
        assertEquals(BrainItems.AUTHOR, of("The Personal Guide"))
        assertEquals(BrainItems.AUTHOR, of("the persons2"))
        for (ref in listOf("the person", " The person, 2026-11-01", "the person's notes", "the person (chat)")) {
            assertEquals(BrainItems.PERSON, of(ref), ref)
            assertTrue(KeepGates.personRef(ref), ref)
        }
        assertFalse(KeepGates.personRef("The Personal Guide"))
    }

    /** B48: the numbers, not the names of them. */
    @Test
    fun theCheckToolSaysItsNumbers() {
        val said = BrainTools.check.description + BrainTools.check.schema
        assertFalse("\${" in said, said)
        assertTrue("Up to 20 ids" in said || Regex("Up to \\d+ ids").containsMatchIn(said), said)
    }

    /** B51: `İ` is two characters in lower case, so a place found there is not the same place in the words themselves. */
    @Test
    fun anExcerptStandsRoundWhatWasFound() {
        val entry = "İ".repeat(300) + " " + "x".repeat(200) + " lantern " + "y ".repeat(300)
        val hit = MemoryQuery.search(mapOf("memory.md" to "- $entry"), "lantern").single()
        assertTrue("lantern" in hit.excerpt, hit.excerpt)
        val session = AiSession(id = "s", title = "t", turns = listOf(ChatTurn(Role.USER, listOf(Part.Text(entry)))))
        assertTrue("lantern" in Recall.search(listOf(session), "lantern").single().excerpt)
    }

    /** B52: null is nothing, not a chapter called "null". */
    @Test
    fun aTitleOfNullIsNoTitle() {
        val book = GuideBook("A guide")
        val r = BookWriter.setOutline(book, listOf(json("""{"title":null}"""), json("""{"title":"One","id":null,"summary":null,"part":null}""")))
        assertEquals(listOf("One"), r.book.chapters.map { it.title })
        assertEquals("", r.book.chapters.single().summary)
        assertEquals("", r.book.chapters.single().part)
        assertFalse(BookWriter.keepsUnknownBlocks("0.4.92"))
        assertFalse(BookWriter.keepsUnknownBlocks("0.9.0"))
        assertTrue(BookWriter.keepsUnknownBlocks("1.4.92"))
    }

    /** B53: the entry's own id is said, whatever way it was typed. */
    @Test
    fun anUpdateSaysTheEntrysOwnId() {
        val book = Playbook("d", listOf(Play("card-1", Play.Kind.CARD, "A card", body = "What it does.", cards = listOf("A card"), sources = listOf(Source("ch. 1")))))
        val out = PlaybookEdits.update(book, " CARD-1", PlaybookEdits.Draft(title = "The card"), 5)
        assertEquals(listOf("card-1"), out.changed)
        assertTrue(out.said.single().startsWith("Updated card-1:"), out.said.single())
    }

    /** B53: one count is said one way, whatever the verdict. */
    @Test
    fun asksNotAnsweredAreSaidOneWay() {
        for (v in SleepAnswers.Verdict.entries) {
            val r = SleepAnswers.Reading(12, 3, 10.0, 9.0, 1.0, v.name)
            assertTrue(SleepAnswers.words(r).endsWith(" 3 asks were not answered and count neither way."), SleepAnswers.words(r))
            assertTrue(SleepAnswers.words(r.copy(notAnswered = 1)).endsWith(" 1 ask was not answered and counts neither way."))
            assertFalse("answered and" in SleepAnswers.words(r.copy(notAnswered = 0)))
        }
    }

    /** B160: Neue's own looks are named with the others. */
    @Test
    fun everyLookIsNamed() {
        val skill = DeckSkills.RESTYLE
        assertTrue("neue," in skill && "neue-ink" in skill)
        for (t in listOf("neue", "neue-ink", "master", "master-dark")) assertTrue(Themes.named(t) != null, t)
    }

    /** B161: a sentence does not end at "vs." or "i.e.". */
    @Test
    fun aLineNeverEndsAtAShortenedWord() {
        for (short in listOf("e.g.", "i.e.", "vs.", "I.e.")) {
            val quote = "Keep the lantern back, $short the wide boards of the late rounds. Then attack with all of it."
            assertEquals("Keep the lantern back, $short the wide boards of the late rounds.", GuideProfile.line(quote, 80), short)
        }
        assertEquals("Read it on both canvs.", GuideProfile.line("Read it on both canvs. Then attack with all of it.", 40))
    }

    /** B436: an event's own words are not what the app worked out. */
    @Test
    fun anEventsWordsProveNothing() {
        val said = "Events:\n- Cup 61% (id e): 2027-01-02\n\nField: none\nDeck: none\nNotes: we win 62% of these\nCountdown:\n\nstill notes, 63%\n\nCountdown:\n- Event: 2027-01-02 (in 3 days)\n\n" +
            "At the event: R1 WIN vs Lamps 64%\nPredictions scored: 65% right"
        val turns = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("a", "prep_state", JsonObject(emptyMap())))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("a", "prep_state", said))),
        )
        val source = Evidence.sources(turns).single().content
        for (n in 61..64) assertFalse("$n%" in source, source)
        assertTrue("65%" in source && "in 3 days" in source, source)
    }

    /** B436: a name that states a rate is told without its numbers, and what a check says an entry claims is no proof of it. */
    @Test
    fun namesAndClaimsProveNothing() {
        val names = listOf("Lantern Cup, about 62% ours", "62% ours", "Round 2", "3 in 4 of them")
        assertEquals(
            "Lantern Cup, about ##% ours: Round 2, 62%; ##% ours; # in # of them",
            Evidence.unproved("Lantern Cup, about 62% ours: Round 2, 62%; 62% ours; 3 in 4 of them", names),
        )
        val turns = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("a", "brain_check", JsonObject(emptyMap())))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("a", "brain_check", "matchup-1: contradicted — claims 62 %, but won 2 of 10 (6 %–51 %)"))),
        )
        val source = Evidence.sources(turns).single().content
        assertFalse("62" in source, source)
        assertTrue("2 of 10 (6 %–51 %)" in source, source)
    }

    /** B435, B697: a matchup's claim is said back as it was made. */
    @Test
    fun aClaimIsSaidBackAsItWasMade() {
        val games = List(20) { TestGame("g$it", 1L, "d", "lamps", "Lamps", TestGame.FIRST, result = if (it < 6) TestGame.WIN else TestGame.LOSS, source = TestGame.SOURCE_PERSON) }
        for (n in 1..99) {
            val p = Play("matchup-1", Play.Kind.MATCHUP, "We win $n% of these", against = "Lamps")
            assertTrue(MatchupCheck.read(p, games)!!.why.startsWith("claims $n %"), MatchupCheck.read(p, games)!!.why)
        }
    }

    /** B470: the end of the message under way, or one asked for before, is no sign that words written meanwhile were read. */
    @Test
    fun onlyAMessageBegunAfterATurningHasReadTheQueue() {
        val s = ClaudeStream()
        val at = listOf(
            """{"type":"stream_event","event":{"type":"message_start"}}""", """{"type":"assistant","message":{"model":"m","content":[]}}""",
            """{"type":"assistant","message":{"model":"m","content":[]}}""", """{"type":"user","message":{"content":[]}}""",
            """{"type":"stream_event","event":{"type":"message_start"}}""", """{"type":"result","result":"x"}""",
        ).map { s.line(it); s.steps to s.turnings }
        assertEquals(listOf(1 to 0, 1 to 0, 1 to 0, 1 to 1, 2 to 1, 2 to 2), at)
    }

    /** B470: what Ai said before it had read the queued words stands before them, so they go with the next message. */
    @Test
    fun anAnswerStandsBeforeWhatItNeverRead() {
        val asked = ChatTurn.user("Add three").copy(taken = true)
        val queued = QueuedWords.turn(listOf(Queued("Not three")), 1)
        val said = ChatTurn.assistant("Let me look …")
        val cut = CliCarry.answered(listOf(asked, queued), said)
        assertEquals(listOf(asked, said, queued), cut)
        assertEquals(listOf(queued), CliCarry.unheard(cut + ChatTurn.user("Go on")))
        val read = listOf(asked, queued.copy(taken = true))
        assertEquals(read + said, CliCarry.answered(read, said))
        assertEquals(listOf(true, false), CliCarry.taken(listOf(asked, queued), 1).map { it.taken })
    }
}

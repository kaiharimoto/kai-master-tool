package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideMeasuresTest {
    private val f = LabFixture

    private fun line(vararg steps: ReaderGuide.Step, board: List<String> = emptyList()) = Block.Line(ReaderGuide.Line("L", steps = steps.toList(), endBoard = board))

    private val book = GuideBook(
        "Deck",
        roles = listOf(ReaderGuide.Role("Starters", listOf(ReaderGuide.RoleCard("Arianna the Labrynth Servant", copies = 3), ReaderGuide.RoleCard("Welcome Labrynth", copies = 3)))),
        chapters = listOf(
            GuideBook.Chapter(
                "lines", "Lines",
                sections = listOf(
                    GuideBook.Section(
                        "s", "Arianna",
                        listOf(
                            Block.Text("Open with [[Arianna the Labrynth Servant]]: 74.2 % of hands. Against the field deck Snake-Eye, keep Ash."),
                            line(
                                // Supported: Arianna's text quotes "Labrynth", which Big Welcome Labrynth holds.
                                ReaderGuide.Step("Arianna the Labrynth Servant", "Normal Summon. Add [[Big Welcome Labrynth]].", stoppedBy = listOf("Ash Blossom & Joyous Spring")),
                                // Not in its text: Pot of Greed draws, it never summons Lady.
                                ReaderGuide.Step("Pot of Greed", "Activate, then Special Summon Lady Labrynth of the Silver Castle."),
                                board = listOf("Lady Labrynth of the Silver Castle", "Pot of Greed"),
                            ),
                            Block.Ledger(ReaderGuide.Side("Snake-Eye", sideIn = listOf("Ash Blossom & Joyous Spring"))),
                            Block.Text("Roughly half your hands brick, 50 % (estimate)."),
                            Block.Text("And 12.5 % that nothing computed."),
                        ),
                    ),
                ),
            ),
            GuideBook.Chapter("matchups", "Matchups"),
        ),
    )

    private val record = RunRecord("t", "a", 0, 0, end = RunRecord.DONE, usage = Usage(input = 100, output = 50, cacheRead = 1000), rounds = 7, started = 0, ended = 120_000)

    @Test
    fun authorDisclosureDoesNotAffectTheWritingMetrics() {
        val proofs = LabBook.proofs(GuideBook("x"), f.ctx, f.oddsSaid, emptyList())
        fun measure(guide: GuideBook) = GuideMeasures.of(guide, f.deck, listOf("Tenpai"), record, proofs, "quick", f.text)
        val result = measure(book.copy(methodology = "We tested Tenpai in 25% of our sessions. [[Example]]"))
        assertEquals(measure(book), result)
    }

    @Test
    fun everyMeasureIsCountedFromTheBookAndTheRun() {
        val m = GuideMeasures.of(book, f.deck, listOf("Snake-Eye", "Tenpai"), record, LabBook.proofs(GuideBook("x"), f.ctx, f.oddsSaid, emptyList()), "quick", f.text)
        assertEquals(2, m.chaptersPlanned)
        assertEquals(1, m.chaptersWritten)
        assertEquals(1, m.sections)
        assertEquals(5, m.blocks)
        // (b) Pot of Greed is played and not run; Ash in "stopped by" and the ledger is theirs or sided, never "played".
        assertEquals(listOf("Pot of Greed"), m.playedNotInDeckNames)
        assertEquals(2, m.stepClaims)
        assertEquals(1, m.stepClaimsSupported)
        assertEquals(1, m.stepClaimsNotInText)
        assertEquals(0.5, m.stepSupport)
        // (c) 74.2 proven by hand_odds, 50 marked an estimate, 12.5 nothing computed.
        assertEquals(3, m.numbers)
        assertEquals(1, m.numbersProven)
        assertEquals(1, m.numbersEstimate)
        assertEquals(1, m.numbersUnproven)
        assertEquals(0.5, m.provenShare)
        // (d) the deck's five distinct cards (four main, one side); Big Welcome is named in a step's words, Ash where it stops one.
        assertEquals(5, m.deckCards)
        assertEquals(5, m.deckCardsCovered)
        assertEquals(4, m.mainCards)
        assertEquals(2, m.mainInRoles)
        assertEquals(1, m.lines)
        assertEquals(1, m.lineStarts)
        assertEquals(2, m.fieldDecks)
        assertEquals(1, m.matchupsCovered)
        assertEquals(1, m.ledgers)
        assertTrue(m.words > 20)
        assertTrue(m.coveragePerKiloword > 0)
        // (e), (f)
        assertEquals(1150L, m.tokens)
        assertEquals(7, m.rounds)
        assertEquals(5, m.chaptersTarget)
        assertFalse(m.completed)
    }

    @Test
    fun completedMeansFinishedWithTheIntensitysChapters() {
        val five = book.copy(chapters = List(5) { i -> book.chapters[0].copy(id = "c$i", title = "C$i") })
        val proofs = LabBook.proofs(GuideBook("x"), f.ctx, emptyList(), emptyList())
        assertTrue(GuideMeasures.of(five, f.deck, emptyList(), record, proofs, "quick", f.text).completed)
        assertFalse(GuideMeasures.of(five, f.deck, emptyList(), record, proofs, "standard", f.text).completed)
        assertFalse(GuideMeasures.of(five, f.deck, emptyList(), record.copy(end = RunRecord.OUT_OF_STEPS), proofs, "quick", f.text).completed)
    }

    @Test
    fun anEmptyBookMeasuresNothingAndNeverDividesByZero() {
        val m = GuideMeasures.of(GuideBook("Deck"), f.deck, emptyList(), record, LabBook.proofs(GuideBook("x"), f.ctx, emptyList(), emptyList()), "quick", f.text)
        assertEquals(0, m.chaptersWritten)
        assertEquals(0.0, m.provenShare)
        assertEquals(0.0, m.matchupCoverage)
        assertEquals(0.0, m.coveragePerKiloword)
    }

    @Test
    fun theTextbooksBlocksAreCountedWhetherThisBuildReadsThemOrKeepsThemUnknown() {
        fun unknown(json: String) = Block.Unknown(f.obj(json))
        val book = GuideBook(
            "Deck",
            chapters = listOf(
                GuideBook.Chapter(
                    "why", "Why it is good",
                    sections = listOf(
                        GuideBook.Section(
                            "s", "S",
                            listOf(
                                Block.Text("Each Rank counts a turn."),
                                unknown("""{"type":"term","term":"Rank","definition":"A turn of the trap cycle."}"""),
                                unknown("""{"type":"term","term":"Loop","definition":"The traps set again."}"""),
                                Block.Text("The Loop wins long games."),
                                unknown("""{"type":"claim","kind":"strength","claim":"It wins long games.","mechanism":"[[Lady Labrynth of the Silver Castle]] sets a trap a turn.","evidence":"It answers two plays in 61% of hands.","consequence":"Trade early."}"""),
                                unknown("""{"type":"claim","kind":"weakness","claim":"It starts slow.","mechanism":"Few starters."}"""),
                                unknown("""{"type":"choice","card":"Welcome Labrynth","copies":3,"why":"It is the engine.","count":"Three, to see one."}"""),
                                unknown("""{"type":"choice","card":"Pot of Greed","copies":1,"why":"Draws.","count":"Draws."}"""),
                                unknown("""{"type":"worked","compute":"at-least-one","role":"Starters","hand":5}"""),
                                unknown("""{"type":"worked","title":"One step","steps":[{"math":"1","words":"x"}],"result":{"value":"1"}}"""),
                            ),
                        ),
                    ),
                ),
            ),
        )
        val t = GuideMeasures.textbook(book, f.deck)
        assertEquals(2, t.claims)
        assertEquals(1, t.claimsWhole)
        assertEquals(1, t.claimsEvidenced)
        assertEquals(2, t.choices)
        assertEquals(1, t.choicesReasoned, "a count that repeats the why carries no reason")
        assertEquals(1, t.mainExplained, "Pot of Greed is not the deck's")
        assertEquals(1, t.worked, "a written example needs two steps")
        assertEquals(2, t.terms)
        assertEquals(1, t.termsBeforeUse, "Rank is used before it is defined; Loop after")
        val m = GuideMeasures.of(book, f.deck, emptyList(), record.copy(firstChapterRound = 4), LabBook.proofs(GuideBook("x"), f.ctx, emptyList(), emptyList()), "quick", f.text)
        assertEquals(4, m.firstChapterRound)
        assertEquals(0.25, m.choicesCoverage)
        assertTrue(m.claimsWholePerK > 0)
        assertEquals(0.5, m.termsInOrder)
    }

    @Test
    fun theTextbooksProseIsReadAsProseOnceThisBuildKnowsItsBlocks() {
        // Checkpoint 3: the blocks are this build's own, so the prose a trial writes in them is measured and counted.
        val blocks = listOf(
            Block.Claim("It wins long games.", "strength", mechanism = "It sets a trap a turn.", evidence = "Two answers a game.", consequence = "Trade early."),
            Block.Choice("Welcome Labrynth", 3, why = "It is the engine.", count = "Three, to see one."),
            Block.Abstract("Why the deck is good."),
            Block.Note("Per the author."),
            Block.Term("Rank", "A turn of the trap cycle."),
            Block.Worked(steps = listOf(Block.Worked.Step("1", "One way."), Block.Worked.Step("2", "Another way.")), result = Block.Worked.Result("3", "Both ways.")),
        )
        val book = GuideBook("Deck", chapters = listOf(GuideBook.Chapter("c", "Why", sections = listOf(GuideBook.Section("s", "S", blocks)))))
        val prose = GuideMeasures.prose(book)
        listOf("It wins long games.", "Trade early.", "It is the engine.", "Three, to see one.", "Why the deck is good.", "Per the author.", "A turn of the trap cycle.", "Both ways.")
            .forEach { assertTrue(it in prose, "“$it” in $prose") }
        assertEquals(47, GuideMeasures.words(book), "every word a reader reads, the titles included")
        assertTrue("welcome labrynth" in GuideMeasures.played(book).map { it.lowercase() })
        val t = GuideMeasures.textbook(book, f.deck)
        assertEquals(1, t.claimsWhole)
        assertEquals(1, t.choicesReasoned)
        assertEquals(1, t.worked)
        assertEquals(1, t.terms)
    }

    @Test
    fun theTextbookBriefAsksForWhatKaiAskedFor() {
        val b = LabBriefs.of(LabBriefs.TEXTBOOK, "Deck", com.kaiharimoto.mastertool.core.ai.TuneIntensity.QUICK, null)
        listOf("thesis", "strengths and its weaknesses", "mechanism", "evidence", "consequence", "why that card and why that many", "worked step by step", "lesson from zero", "hardest to use well", "padding is not")
            .forEach { assertTrue(it in b, it) }
        assertTrue("on Pot of Greed:" in LabBriefs.textbook("Deck", com.kaiharimoto.mastertool.core.ai.TuneIntensity.QUICK, null, "Pot of Greed"))
        assertEquals(com.kaiharimoto.mastertool.core.ai.report.book.WriteBrief.of("Deck", com.kaiharimoto.mastertool.core.ai.TuneIntensity.QUICK, null), LabBriefs.of(LabBriefs.BASELINE, "Deck", com.kaiharimoto.mastertool.core.ai.TuneIntensity.QUICK, null))
    }
}

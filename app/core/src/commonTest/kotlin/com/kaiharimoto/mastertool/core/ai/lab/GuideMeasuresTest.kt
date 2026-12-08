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
}

package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class LabReadingTest {
    private fun run(arm: String, pair: Int, end: String = RunRecord.DONE) = RunRecord("t", arm, pair, pair * 2, end = end)
    private fun m(words: Int, rounds: Int) = GuideMeasures(words = words, rounds = rounds)

    @Test
    fun theOrderIsInterleavedABBA() {
        val plan = TrialPlan("t", deckId = "d", connection = "c", arms = listOf("a", "b"), repeats = 4)
        assertEquals(listOf(0 to "a", 0 to "b", 1 to "b", 1 to "a", 2 to "a", 2 to "b", 3 to "b", 3 to "a"), plan.order())
        assertTrue(plan.problems().isEmpty())
        assertTrue(plan.copy(arms = listOf("a")).problems().isNotEmpty())
        assertTrue(plan.copy(judge = "c").problems().isNotEmpty())
        assertTrue(plan.copy(task = "duel").problems().isNotEmpty())
    }

    @Test
    fun aClearDifferenceIsShownAndNoiseIsCalledNoDifference() {
        val runs = (0 until 5).flatMap { k -> listOf(run("a", k) to m(1000 + k, 30), run("b", k) to m(2000 + k * 3, 30 + (k % 2))) }
        val r = LabReading.read("t", "a", "b", runs)
        assertEquals(5, r.pairs)
        val words = r.measures.first { it.name == "words" }
        assertEquals("B higher, shown at 95 %", words.call)
        assertEquals(5, words.bUp)
        val rounds = r.measures.first { it.name == "rounds" }
        assertEquals("no difference shown", rounds.call)
        assertTrue(r.words().any { "Few pairs" in it })
    }

    @Test
    fun aPairWithAVoidRunIsLeftOutAndSaid() {
        val runs = listOf(run("a", 0) to m(1, 1), run("b", 0) to m(2, 1), run("a", 1) to m(1, 1), run("b", 1, RunRecord.VOID) to m(9, 9))
        val r = LabReading.read("t", "a", "b", runs)
        assertEquals(1, r.pairs)
        assertEquals(1, r.leftOut)
        assertEquals("one pair: no interval", r.measures.first { it.name == "words" }.call)
    }

    @Test
    fun kaisPicksAndTheJudgeAreCountedAndAJudgeThatFollowsTheOrderIsNoVerdict() {
        val runs = (0 until 6).flatMap { k -> listOf(run("a", k) to m(1, 1), run("b", k) to m(1, 1)) }
        val r = LabReading.read(
            "t", "a", "b", runs,
            picks = (0 until 6).associateWith { "b" },
            judged = mapOf(0 to ("b" to "b"), 1 to ("a" to "b"), 2 to ("tie" to "b"), 3 to ("tie" to "tie"), 4 to ("a" to "a")),
        )
        assertEquals(6, r.kaiB)
        assertTrue(r.kaiP < LabReading.ALPHA)
        assertEquals(2, r.judgeB)
        assertEquals(1, r.judgeA)
        assertEquals(1, r.judgeTie)
        assertEquals(1, r.judgeFlipped)
        assertTrue(r.words().any { "B preferred, shown" in it })
    }

    @Test
    fun theJudgeSeesTheBooksAsWordsAndSaysOneOfThree() {
        val text = LabJudge.text(GuideMeasuresFixtures.small)
        assertTrue("## 1. Lines" in text && "Arianna the Labrynth Servant — Normal Summon" in text, text)
        val brief = LabJudge.brief(LabFixture.deck, GuideMeasuresFixtures.small, GuideBook("Other"))
        assertTrue(brief.indexOf("=== First ===") < brief.indexOf("=== Second ==="))
        assertTrue("3 Arianna the Labrynth Servant" in brief)
        assertEquals("second", LabJudge.verdict("""Sure. {"better": "Second", "why": "clearer lines"}"""))
        assertNull(LabJudge.verdict("Both are fine."))
        assertEquals("b", LabJudge.winner("second", "a", "b"))
        // The side each pair shows first comes from the seed, both ways over the pairs, never from the arm.
        val firsts = (0 until 20).map { LabJudge.firstOf(42L, it, listOf("a", "b")) }
        assertTrue("a" in firsts && "b" in firsts)
        assertEquals(firsts, (0 until 20).map { LabJudge.firstOf(42L, it, listOf("a", "b")) })
    }

    @Test
    fun aVariantIsAdoptedOnlyOnANamedTrialAndKaisPickAndRevertedOnlyOnNewEvidence() {
        val read = LabReading.Reading("t1", "baseline", "v1", 5, 0, emptyList(), kaiA = 1, kaiB = 4)
        val adopt = VariantDecision(100, "v1", VariantDecision.ADOPT, "t1", "kai chose v1 4 of 5", "kai", kaiPicked = true)
        assertNull(VariantDecision.refusal(adopt, emptyList(), read, 50))
        assertNotNull(VariantDecision.refusal(adopt, emptyList(), null, 50))
        assertNotNull(VariantDecision.refusal(adopt.copy(variant = "v2"), emptyList(), read, 50))
        assertNotNull(VariantDecision.refusal(adopt, emptyList(), read.copy(kaiA = 4, kaiB = 1), 50))
        assertNotNull(VariantDecision.refusal(adopt.copy(evidence = ""), emptyList(), read, 50))
        val revert = VariantDecision(200, "v1", VariantDecision.REVERT, "t1", "new numbers", "claude for kai")
        assertNotNull(VariantDecision.refusal(revert, listOf(adopt), read, 50), "the same trial is no new evidence")
        assertNull(VariantDecision.refusal(revert.copy(trial = "t1"), listOf(adopt), read, 150))
        // Twice in thirty days is kai's.
        val again = adopt.copy(at = 300, by = "claude for kai")
        assertNotNull(VariantDecision.refusal(again, listOf(adopt, revert), read, 50))
        assertEquals(listOf(adopt), VariantDecision.read(VariantDecision.line(adopt) + "\n{broken\n"))
        val e = LabEvent(1, "started", "t1", "00-a")
        assertEquals(listOf(e), LabEvent.read(LabEvent.line(e) + "\n\n"))
    }
}

internal object GuideMeasuresFixtures {
    val small = GuideBook(
        "Deck",
        chapters = listOf(
            GuideBook.Chapter(
                "lines", "Lines",
                sections = listOf(
                    GuideBook.Section(
                        "s", "Arianna",
                        listOf(
                            com.kaiharimoto.mastertool.core.ai.report.book.Block.Line(
                                com.kaiharimoto.mastertool.core.ai.report.ReaderGuide.Line(
                                    "One card",
                                    steps = listOf(com.kaiharimoto.mastertool.core.ai.report.ReaderGuide.Step("Arianna the Labrynth Servant", "Normal Summon. Add Big Welcome Labrynth.")),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    )
}

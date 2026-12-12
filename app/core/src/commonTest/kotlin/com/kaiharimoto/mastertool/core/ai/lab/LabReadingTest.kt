package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.json.Json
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
        // The writer's own connection may judge (kai has one API connection): allowed, and marked weak.
        assertTrue(plan.copy(judge = "c").problems().isEmpty())
        assertTrue(plan.copy(judge = "c").judgeWeak)
        assertTrue(plan.copy(brief = "poem").problems().isNotEmpty())
        assertTrue(plan.copy(arms = listOf("a", "a")).problems().isNotEmpty())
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
        // One pair has no interval, kept as none: the reading is written as JSON, which cannot hold ±∞ (the lab's first CI run).
        assertTrue(r.measures.all { it.low == null && it.high == null })
        val written = Json.encodeToString(LabReading.Reading.serializer(), r)
        assertEquals(r, Json.decodeFromString(LabReading.Reading.serializer(), written))
        assertTrue(r.words().any { "no interval" in it })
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
        val j = r.judges.single()
        assertEquals(LabJudge.API, j.judge)
        assertEquals(2, j.b)
        assertEquals(1, j.a)
        assertEquals(1, j.tie)
        assertEquals(1, j.flipped)
        assertTrue(r.words().any { "B preferred, shown" in it })
        // Two judges, each on both questions; the writer's own connection said weak; Claude at the desk named as such.
        val two = LabReading.read(
            "t", "a", "b", runs,
            judges = listOf(
                LabReading.JudgeInput(LabJudge.API, true, mapOf(0 to ("a" to "a")), mapOf(0 to ("b" to "b"))),
                LabReading.JudgeInput(LabJudge.OPERATOR, false, mapOf(0 to ("b" to "b"), 1 to ("b" to "a")), mapOf(0 to ("a" to "a"))),
            ),
        )
        assertEquals(listOf(1, 0), two.judges.map { it.readsB })
        assertEquals(1, two.judges[1].flipped)
        assertTrue(two.words().any { "weak" in it && "Reads better: A 0, B 1" in it }, two.words().toString())
        assertTrue(two.words().any { "Claude at the desk" in it })
    }

    @Test
    fun theJudgeReadsTheTextbooksBlocksInWords() {
        // Checkpoint 3: the chapters a trial writes are the textbook's, so each of its blocks reaches the judge — written ones
        // in their words, what the app works out when it draws named as such, never dropped.
        val blocks = listOf(
            Block.Claim("The deck wins long games", "strength", mechanism = "traps recur", evidence = "[[Labrynth Labyrinth]]", consequence = "trade one for one"),
            Block.Choice("Arianna the Labrynth Servant", 3, why = "she searches", count = "a fourth would brick", instead = listOf("Ash Blossom & Joyous Spring")),
            Block.Formula("F + 2R = N", words = "the Cannons' sum", ref = "4.1"),
            Block.Worked(compute = "at-least-one", role = "Starters"),
            Block.Worked(steps = listOf(Block.Worked.Step("1 - C(32,5)/C(40,5)", "none of eight")), result = Block.Worked.Result("one in three")),
            Block.Matrix("When to cannon", Block.Matrix.Axis("Their field", listOf("0", "2")), Block.Matrix.Axis("Your hand", listOf("5")), listOf(listOf("wait"), listOf("fire"))),
            Block.Lookup("cannons", from = 10, to = 12),
            Block.Stepper(frames = listOf(Block.Stepper.Frame("Set the Cannons", you = Block.Stepper.Side(hand = 4, spells = listOf("Simultaneous Equation Cannons"))))),
            Block.Chart("bars", title = "Games", bars = listOf(Block.Chart.Bar("Maliss", 62.0, 55.0, 69.0)), source = "Logged games"),
            Block.Chart("copies", role = "Starters"),
            Block.Abstract("What the chapter holds"), Block.Objectives(listOf("count your outs")), Block.Term("Out", "a card that wins"),
            Block.Caption("The board after turn one"), Block.Note("Per the rulebook", source = "Konami"),
            Block.Callout("Too early.", "misplay"), Block.Callout("Plain words.", ""),
        )
        val text = LabJudge.text(GuideBook("Deck", chapters = listOf(GuideBook.Chapter("c1", "The math", sections = listOf(GuideBook.Section("s1", "All", blocks))))))
        listOf(
            "Common misplay: Too early.\nPlain words.",
            "Strength: The deck wins long games How: traps recur", "Card choice: Arianna the Labrynth Servant ×3", "Formula (4.1): F + 2R = N",
            "[A worked example the app writes: at-least-one for Starters", "Result: one in three", "Their field × Your hand", "2 | fire",
            "[A table the app works out from the deck: cannons]", "1. Set the Cannons", "Maliss 62% (55–69)", "[A chart the app draws: copies of Starters",
            "Abstract: What", "- count your outs", "Term: Out — a card that wins", "Caption: The board", "Note: Per the rulebook (Konami)",
        ).forEach { assertTrue(it in text, "“$it” in:\n$text") }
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
        val both = """{"teaches": "first", "reads": "second", "why": "x"}"""
        assertEquals("first", LabJudge.verdict(both, "teaches"))
        assertEquals("second", LabJudge.verdict(both, "reads"))
        assertTrue("Which teaches better" in LabJudge.INSTRUCTIONS && "Which reads better" in LabJudge.INSTRUCTIONS)
        // Claude at the desk: the seed's order on the first ask, swapped on the second; read back as arms.
        val one = LabJudge.operatorSides(9L, 3, 1, "06-a", "07-b")
        val two = LabJudge.operatorSides(9L, 3, 2, "06-a", "07-b")
        assertEquals(one.first, two.second)
        assertEquals(one.second, two.first)
        val v = listOf(
            LabJudge.OperatorVerdict(3, 1, one.first, one.second, "left", "tie"),
            LabJudge.OperatorVerdict(3, 2, two.first, two.second, "right", "tie"),
        )
        val arm = { run: String -> run.substringAfter('-') }
        // Left on the first ask and right on the second is the same book both times: no order effect.
        assertEquals(mapOf(3 to (arm(one.first) to arm(one.first))), LabJudge.operatorRead(v, arm) { it.teaches })
        assertEquals(mapOf(3 to ("tie" to "tie")), LabJudge.operatorRead(v, arm) { it.reads })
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

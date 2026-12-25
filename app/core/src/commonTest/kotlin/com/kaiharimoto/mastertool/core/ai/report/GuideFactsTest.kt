package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.EngineLayout
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The reader's guide's numbers and the engine map's layout (1.0.67): worked out, so they can be checked. */
class GuideFactsTest {
    private val guide = ReaderGuideSample.labrynth
    private val facts = GuideFacts.of(guide)

    @Test
    fun theFortyCardsAreTheRolesAndTheirCopies() {
        assertEquals(40, facts.deckSize, "the Las Vegas list is forty cards")
        assertEquals(40, facts.cells.size)
        assertEquals(facts.roles.sumOf { it.count }, facts.cells.size)
        facts.roles.forEachIndexed { i, r -> assertEquals(r.count, facts.cells.count { it == i }, r.name) }
        assertEquals(GuideFacts.Fill.SOLID, facts.roles.first().fill)
    }

    @Test
    fun theOddsAreTheHypergeometric() {
        // Fourteen starters in forty: 1 − C(26,5)/C(40,5) = 0.9000.
        assertTrue(abs(facts.startFirst - 0.9000) < 0.0005, "${facts.startFirst}")
        assertTrue(facts.startSecond > facts.startFirst)
        assertTrue(abs(facts.brick - (1 - facts.startFirst)) < 1e-9)
        // The lesson's other number: nine monster starters alone, 74%.
        assertEquals("74%", GuideFacts.percent(GuideFacts.atLeastOne(9, 40, 5)))
        assertEquals("90%", GuideFacts.percent(facts.startFirst))
    }

    @Test
    fun sampleHandsAreDealtTheSameEveryTime() {
        assertEquals(facts.hands, GuideFacts.of(guide).hands)
        assertTrue(facts.hands.isNotEmpty())
        facts.hands.forEach { assertEquals(5, it.cards.size) }
        assertEquals(facts.hands.map { it.verdict }.distinct(), facts.hands.map { it.verdict }, "one hand of each kind")
    }

    @Test
    fun sidingIsCountedAndBalanced() {
        val maliss = facts.sides.first()
        assertEquals(listOf("Rescue-ACE Impulse" to 3, "Different Dimension Ground" to 1), maliss.ins)
        assertEquals(maliss.ins.sumOf { it.second }, maliss.outs.sumOf { it.second })
        assertEquals(3, GuideFacts.theirTurn(guide.lines.first()))
    }

    @Test
    fun theEngineMapRunsDownAndFindsItsHubs() {
        val map = EngineLayout.of(guide.connections)
        map.edges.forEach { e -> assertTrue(map.rowOf(e.from) < map.rowOf(e.to), "${e.from} → ${e.to} runs down the page") }
        assertEquals(map.rows.flatten().size, map.rows.flatten().distinct().size, "each card once")
        assertTrue("Lady Labrynth of the Silver Castle" in map.hubs, "every route passes through Lady")
        assertTrue(map.rows.first().contains("Arianna the Labrynth Servant"))
        // A cycle does not hang it, and still places every card.
        val loop = EngineLayout.of(listOf(ReaderGuide.Edge("A", "B"), ReaderGuide.Edge("B", "C"), ReaderGuide.Edge("C", "A")))
        assertEquals(setOf("A", "B", "C"), loop.rows.flatten().toSet())
        // Nor does one beside a card that starts another chain (B76): it ran the stack out.
        val beside = EngineLayout.of(listOf("A" to "B", "B" to "C", "C" to "A", "X" to "Y").map { (a, b) -> ReaderGuide.Edge(a, b) })
        assertEquals(listOf(listOf("A", "X"), listOf("B", "Y"), listOf("C")), beside.rows)
    }

    // ---- the textbook's numbers (TEXTBOOK.md §5): exact, and the same as the hand odds the app already trusts ----------

    private fun near(a: Double, b: Double, what: String) = assertTrue(abs(a - b) < 1e-12, "$what: $a against $b")

    @Test
    fun countsAreExactAndAgreeWithTheHandOdds() {
        for (n in 0..60) for (k in 0..10) assertEquals(com.kaiharimoto.mastertool.core.hand.HandOdds.binomial(n, k), GuideFacts.choose(n, k).toDouble(), "C($n, $k)")
        assertEquals(658_008L, GuideFacts.choose(40, 5))
        assertEquals(75_394_027_566L, GuideFacts.choose(60, 10), "the largest count a guide needs fits a Long")
    }

    @Test
    fun exactlyAtLeastAndTheDistributionAreTheHypergeometric() {
        val odds = com.kaiharimoto.mastertool.core.hand.HandOdds
        for (deck in listOf(40, 45, 60)) for (copies in listOf(1, 3, 9, 14)) for (hand in 5..6) {
            val dist = GuideFacts.distribution(copies, deck, hand)
            near(dist.sumOf { it.p }, 1.0, "the distribution is every hand")
            dist.forEachIndexed { k, c ->
                val q = com.kaiharimoto.mastertool.core.hand.HandQuery(listOf(com.kaiharimoto.mastertool.core.hand.HandConstraint("g", k, k)))
                near(c.p, odds.probability(mapOf("g" to copies), deck, hand, q), "exactly $k of $copies in $hand of $deck")
            }
            (0..minOf(copies, hand)).forEach { k ->
                val q = com.kaiharimoto.mastertool.core.hand.HandQuery(listOf(com.kaiharimoto.mastertool.core.hand.HandConstraint("g", k, hand)))
                near(GuideFacts.atLeast(k, copies, deck, hand).p, odds.probability(mapOf("g" to copies), deck, hand, q), "at least $k")
            }
            near(GuideFacts.atLeast(1, copies, deck, hand).p, GuideFacts.atLeastOne(copies, deck, hand), "at least one, both ways")
            near(GuideFacts.none(copies, deck, hand).p, 1 - GuideFacts.atLeastOne(copies, deck, hand), "none")
        }
    }

    @Test
    fun twoThingsAtOnceIsInclusionAndExclusion() {
        val odds = com.kaiharimoto.mastertool.core.hand.HandOdds
        fun need(k: String) = com.kaiharimoto.mastertool.core.hand.HandConstraint(k, 1, 6)
        listOf(Triple(14, 9, 5), Triple(14, 9, 6), Triple(3, 3, 5), Triple(20, 15, 5)).forEach { (a, b, hand) ->
            val q = com.kaiharimoto.mastertool.core.hand.HandQuery(listOf(need("a"), need("b")))
            near(GuideFacts.both(a, b, 40, hand).p, odds.probability(mapOf("a" to a, "b" to b), 40, hand, q), "both of $a and $b")
            near(GuideFacts.all(listOf(GuideFacts.Need(a), GuideFacts.Need(b)), 40, hand).p, GuideFacts.both(a, b, 40, hand).p, "all of two is both")
        }
        // Three groups, one needing two.
        val q = com.kaiharimoto.mastertool.core.hand.HandQuery(listOf(com.kaiharimoto.mastertool.core.hand.HandConstraint("a", 1, 6), com.kaiharimoto.mastertool.core.hand.HandConstraint("b", 2, 6), com.kaiharimoto.mastertool.core.hand.HandConstraint("c", 1, 6)))
        near(GuideFacts.all(listOf(GuideFacts.Need(12), GuideFacts.Need(9, 2), GuideFacts.Need(6)), 40, 6).p, odds.probability(mapOf("a" to 12, "b" to 9, "c" to 6), 40, 6, q), "three groups")
    }

    @Test
    fun oneCopyMoreAlwaysHelpsAndByLessEachTime() {
        val s = GuideFacts.sensitivity(3, 40, 5)
        assertEquals(listOf(2, 3, 4), s.map { it.first })
        val gains = (1..10).map { c -> GuideFacts.atLeast(1, c + 1, 40, 5).p - GuideFacts.atLeast(1, c, 40, 5).p }
        assertTrue(gains.all { it > 0 } && gains.zipWithNext().all { (a, b) -> b < a }, "$gains")
        val seen = GuideFacts.byHand(3, 40)
        assertEquals((5..10).toList(), seen.map { it.first })
        assertTrue(seen.zipWithNext().all { (a, b) -> b.second.p > a.second.p })
    }

    @Test
    fun aWorkedExampleIsTheAppsArithmeticWritten() {
        val w = GuideFacts.worked("at-least-one", "starters", 14, 40, 5)!!
        assertEquals("90%", w.value)
        assertTrue(w.steps.any { "658,008" in it.math } && w.steps.any { "65,780" in it.math }, w.steps.joinToString { it.math })
        assertTrue(w.words.endsWith("at least one starter."), w.words)
        val both = GuideFacts.worked("both", "starters", 14, 40, 5, other = 9, otherName = "going second cards")!!
        assertEquals(GuideFacts.percent(GuideFacts.both(14, 9, 40, 5).p), both.value)
        val two = GuideFacts.worked("at-least", "traps", 11, 40, 5, k = 2)!!
        assertEquals(GuideFacts.percent(GuideFacts.atLeast(2, 11, 40, 5).p), two.value)
        assertEquals(null, GuideFacts.worked("exactly", "traps", 11, 40, 5, k = 6), "no hand of five holds six")
        assertEquals("98,280", GuideFacts.count(98_280))
        assertEquals("0.1494", GuideFacts.decimal(98_280.0 / 658_008))
        // Every step's working reads as a formula.
        (w.steps + both.steps + two.steps).forEach { assertEquals(null, com.kaiharimoto.mastertool.core.ai.report.book.BookMath.check(it.math), it.math) }
    }
}

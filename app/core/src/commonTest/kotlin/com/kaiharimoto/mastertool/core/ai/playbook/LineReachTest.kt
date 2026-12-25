package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.RulingCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.CALLER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.FROG
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.NET
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.SAGE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.STONE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WALL
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/**
 * W.2a: a line's reach on real hands — every hand run, k of 40 with its range, the app's seeds, and a missing effect never
 * counted against a line. On the goldfish's toy cards, whose every line can be worked out by hand.
 */
class LineReachTest {
    private val kit: GoldfishKit = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts))
    private val pool = GoldfishFixtures.cards + FxRef.cards
    private val byName: (String) -> Int? = { n -> pool.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) }?.id?.value }
    private val pond = GoldfishDeck(GoldfishFixtures.deck(CALLER to 3, NET to 3, SAGE to 3, FROG to 3, WALL to 3, STONE to 25), id = "pond")

    private fun line(needs: List<String>, steps: List<Pair<String, String>>, board: String, title: String = "a line") =
        Play("line-1", Play.Kind.LINE, title, needs = needs, steps = steps.map { (c, a) -> Step(c, a) }, endBoard = board, sources = listOf(Source("test")))

    private val netCaller = line(
        listOf("Pond Net"),
        listOf("Pond Net" to "activate: add Pond Caller from the Deck", "Pond Caller" to "activate: Special Summon Pond Sage from the Deck"),
        "Pond Sage on the field",
    )

    @Test
    fun aTrueLineFollowsOnEveryRealHandAndTheSameEveryTime() {
        val seed = LineReach.seed("print-1", "p:line-1")
        val r = assertIs<LineReach.Reading.Ran>(LineReach.run(netCaller, pond, kit, byName, seed))
        assertEquals(LineReach.HANDS, r.hands)
        assertEquals(LineReach.HANDS, r.followed, "every real hand holding Pond Net makes it")
        assertEquals(LineReach.Verdict.ALL, LineReach.verdict(r, conditional = false))
        assertEquals(r, LineReach.run(netCaller, pond, kit, byName, seed), "the same hands, the same reading")
        assertTrue(LineReach.seed("print-1", "p:line-1") != LineReach.seed("print-2", "p:line-1"), "a new print deals new hands")
    }

    /** What plays a ruling's position refused it for not being a line, so none could ever be checked (B689). */
    @Test
    fun aRulingsPositionIsPlayedAsALineIs() {
        val ruling = netCaller.copy(id = "ruling-1", kind = Play.Kind.RULING)
        val r = assertIs<LineReach.Reading.Ran>(LineReach.run(ruling, pond, kit, byName, 1L))
        assertEquals(LineReach.HANDS, r.followed)
        assertEquals(BrainState.CHECKED, RulingCheck.read(ruling, r).state)
        assertIs<LineReach.Reading.Uncheckable>(LineReach.run(ruling.copy(kind = Play.Kind.CARD), pond, kit, byName, 1L))
    }

    @Test
    fun aLineThatRarelyFollowsIsContradictedUnlessItNamesACondition() {
        // Its second step needs Pond Net, which its needs never put in hand: it follows only on the hands that happen to
        // hold a Net beside the Caller — about three in ten — and wave 1's blanks check stops it at once.
        val wrong = line(
            listOf("Pond Caller"),
            listOf("Pond Caller" to "activate: Special Summon Pond Sage", "Pond Net" to "activate: add Pond Wall"),
            "Pond Sage on the field",
        )
        val r = assertIs<LineReach.Reading.Ran>(LineReach.run(wrong, pond, kit, byName, 7L))
        assertTrue(r.followed in 1 until r.decided / 2, "some real hands hold a Net, most do not: ${r.followed} of ${r.decided}")
        assertEquals(LineReach.Verdict.CONTRADICTED, LineReach.verdict(r, LineReach.conditional(wrong)))
        val iffy = wrong.copy(title = "if Pond Net is drawn")
        assertEquals(LineReach.Verdict.MEASURED, LineReach.verdict(r, LineReach.conditional(iffy)))
        assertTrue("of 40" in LineReach.words(r, false) && "names no condition" in LineReach.words(r, false), LineReach.words(r, false))
    }

    /** The review of the W.2 plan, 3: a line through a card with no written effect is uncheckable, never contradicted. */
    @Test
    fun aLineThroughAnUnwrittenCardIsUncheckableNeverContradicted() {
        val bare = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts.filter { it.card != CALLER }))
        val u = assertIs<LineReach.Reading.Uncheckable>(LineReach.run(netCaller, pond, bare, byName, 1L))
        assertTrue("Pond Caller" in u.why && "isn't written" in u.why, u.why)
        assertEquals(listOf(CALLER), u.cards)
    }

    @Test
    fun theRangeIsWilsons() {
        val (lo, hi) = LineReach.wilson(40, 40)
        assertTrue(lo > 0.9 && hi == 1.0, "$lo–$hi")
        val (lo2, hi2) = LineReach.wilson(20, 40)
        assertTrue(lo2 < 0.5 && hi2 > 0.5)
        assertEquals(0.0 to 1.0, LineReach.wilson(0, 0))
    }

    /** W.2a: a line that claims a rate is run on 200 hands, and the claim judged against the run's range. */
    @Test
    fun aClaimedRateIsJudgedAgainstWhatTheRunMeasured() {
        val rare = line(
            listOf("Pond Caller"),
            listOf("Pond Caller" to "activate: Special Summon Pond Sage", "Pond Net" to "activate: add Pond Wall"),
            "Pond Sage on the field",
        )
        assertEquals(0.9, LineReach.claim(rare.copy(body = "It gets there about 90% of the time.")))
        assertEquals(null, LineReach.claim(rare))
        val r = assertIs<LineReach.Reading.Ran>(LineReach.run(rare, pond, kit, byName, 3L, LineReach.CLAIMED))
        assertEquals(LineReach.CLAIMED, r.hands)
        assertEquals(LineReach.Verdict.CONTRADICTED, LineReach.judgeClaim(r, 0.9), "${r.followed} of ${r.decided}")
        val honest = r.followed.toDouble() / r.decided
        assertEquals(LineReach.Verdict.MEASURED, LineReach.judgeClaim(r, honest))
    }
    /** The review of W.2a, 5(a): every step made is not enough — the board the line names must be the board it ends on. */
    @Test
    fun theStepsMadeWithoutItsBoardIsNotFollowed() {
        val more = line(listOf("Pond Caller"), listOf("Pond Caller" to "activate: Special Summon"), "Pond Sage and Pond Frog on the field")
        val r = assertIs<LineReach.Reading.Ran>(LineReach.run(more, pond, kit, byName, 5L))
        assertEquals(0, r.followed, "Pond Caller is made on every hand; Pond Frog beside the Sage on none")
        assertEquals(LineReach.Verdict.CONTRADICTED, LineReach.verdict(r, LineReach.conditional(more)))
    }

    /** The review of W.2a, 5(b): a line with no end board is never followed, nor measured — by either check. */
    @Test
    fun aLineWithNoEndBoardIsUncheckableByBothChecks() {
        listOf("", "   ").forEach { board ->
            val bare = netCaller.copy(endBoard = board)
            val u = assertIs<LineReach.Reading.Uncheckable>(LineReach.run(bare, pond, kit, byName, 1L))
            assertTrue("no end board to reach" in u.why, u.why)
            val v = assertIs<LineCheck.Verdict.Unread>(LineCheck.run(bare, pond, kit, byName))
            assertTrue("no end board to reach" in v.words, "${v.words}")
        }
    }

    /** The review of 2aeebc15: only a rate is a claim — a percentage, odds or a probability, never a level, a count or ATK. */
    @Test
    fun onlyARateIsAClaimAndOnlyAClaimRunsTwoHundredHands() {
        listOf("Summon the Level 4 Pond Sage", "It needs 2 materials", "a 3000 ATK boss on 1 card", "Turn 1: 5 cards in hand").forEach { words ->
            val p = netCaller.copy(body = words)
            assertEquals(null, LineReach.claim(p), words)
            assertEquals(LineReach.HANDS, LineReach.handsFor(p), words)
        }
        listOf("It gets there 70% of the time" to 0.7, "about 2 in 3 hands" to 2.0 / 3, "a probability of 0.85" to 0.85).forEach { (words, rate) ->
            val p = netCaller.copy(body = words)
            val got = LineReach.claim(p)
            assertTrue(got != null && kotlin.math.abs(got - rate) < 0.01, "$words → $got")
            assertEquals(LineReach.CLAIMED, LineReach.handsFor(p), words)
        }
    }
}

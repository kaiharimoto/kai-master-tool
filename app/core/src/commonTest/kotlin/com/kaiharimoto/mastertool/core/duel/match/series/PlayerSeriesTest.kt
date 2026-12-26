package com.kaiharimoto.mastertool.core.duel.match.series

import com.kaiharimoto.mastertool.core.ai.code.PriorPackage
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.5d and W.4 `prior`'s gate: a plan said before it plays, judged once on every deal; a prior only from an admitted package. */
class PlayerSeriesTest {
    private fun opp(name: String, share: Double) = PlayerSeries.Opponent(SeriesDeck(name, name, Deck()), share)

    @Test
    fun thePlanIsFixedAndSaidBeforeTheFirstDeal() {
        val plan = PlayerSeries.plan(listOf(opp("Branded", 0.5), opp("Yubel", 0.3), opp("Snake-Eye", 0.2)))
        assertEquals(plan, PlayerSeries.plan(listOf(opp("Branded", 0.5), opp("Yubel", 0.3), opp("Snake-Eye", 0.2))), "the same deals every time")
        assertTrue(plan.deals.size >= 2 * PlayerSeries.SEEDS - 2)
        // Both openers on every seed.
        plan.deals.groupBy { it.seed }.values.forEach { d -> assertEquals(setOf(0, 1), d.map { it.opener }.toSet()) }
        assertTrue("Branded ×12" in plan.words && "below p" in plan.words, plan.words)
        // The first attempt spends half the 5 %, so every later one together can spend no more than the rest.
        assertEquals(0.025, plan.bar, 1e-12)
        assertEquals(0.05 / 6, PlayerSeries.plan(listOf(opp("Branded", 1.0)), attempts = 2).bar, 1e-12)
    }

    @Test
    fun judgedOnceOnEveryDealAndNeverOnAStoppedRun() {
        val plan = PlayerSeries.plan(listOf(opp("Branded", 1.0)), seeds = 3)
        val all = plan.deals.map { PlayerSeries.Paired(it, base = 1, candidate = 0) }
        assertNull(PlayerSeries.judge(plan, all.dropLast(1)), "a stopped run has no verdict")
        val v = assertNotNull(PlayerSeries.judge(plan, all))
        assertEquals(6, v.ahead)
        assertEquals(0, v.behind)
        assertTrue(v.p < 0.05 && v.pass)
        // A deal not in the plan is never counted: no deal added after.
        assertNull(PlayerSeries.judge(plan, all + PlayerSeries.Paired(PlayerSeries.Deal(0, 99L, 0), 1, 0)))
        val even = assertNotNull(PlayerSeries.judge(plan, plan.deals.map { PlayerSeries.Paired(it, 0, 0) }))
        assertFalse(even.pass)
        assertEquals(6, even.even)
    }

    @Test
    fun aPriorFeedsASearchOnlyFromAnAdmittedPackage() {
        val answer = buildJsonObject { put("Ash Blossom", 0.6); put("Maxx C", JsonPrimitive(0.3)) }
        val cards = mapOf("Ash Blossom" to 14558127, "Maxx C" to 23434538)
        assertNull(PriorPackage.read(answer, admitted = false, cards::get).prior)
        assertEquals(mapOf(14558127 to 0.6, 23434538 to 0.3), PriorPackage.read(answer, admitted = true, cards::get).prior!!.chance)
        assertNull(PriorPackage.read(buildJsonObject { put("Ash Blossom", 1.5) }, true, cards::get).prior)
        assertNull(PriorPackage.read(buildJsonObject { put("Nobody", 0.5) }, true, cards::get).prior)
    }

    /** The review of slice f: "Use it at the table" only beside a pass on the deck as it is; a change or a later failure withdraws it. */
    @Test
    fun useAtTheTableIsOfferedOnlyOnAPassOnThisPrintAndWithdrawnInWords() {
        val passed = PlaybookSeriesRecord("d1", "print-a", pass = true, words = "ahead on 9")
        assertTrue(passed.offer("print-a").first)
        assertFalse(passed.inUse("print-a"), "off by default")
        val on = passed.copy(use = true)
        assertTrue(on.inUse("print-a"))
        // The deck changed: offer gone, switch withdrawn with words.
        assertFalse(on.inUse("print-b"))
        val (off, why) = assertNotNull(on.withdrawn("print-b"))
        assertFalse(off.use)
        assertTrue("changed" in why, why)
        // A newer run that did not pass turns it off; another pass on the same print keeps it.
        assertFalse(PlaybookSeriesRecord.after(on, "d1", "print-a", pass = false, words = "even", at = 2).use)
        assertTrue(PlaybookSeriesRecord.after(on, "d1", "print-a", pass = true, words = "ahead", at = 2).use)
        assertFalse(PlaybookSeriesRecord.after(on, "d1", "print-b", pass = true, words = "ahead", at = 2).use, "a pass on another print starts off")
        // Never offered without a pass.
        assertFalse(PlaybookSeriesRecord("d1", "print-a", pass = false, words = "").offer("print-a").first)
        assertNull(passed.withdrawn("print-b"), "nothing on, nothing to withdraw")
    }

    /** B219: Stop pressed while the last deal plays cuts its searches short, so neither it nor a verdict is counted. */
    @Test
    fun aRunStoppedInItsLastDealIsNeverJudged() = kotlinx.coroutines.test.runTest {
        val field = listOf(opp("Branded", 1.0))
        val plan = PlayerSeries.plan(field, seeds = 1)
        var deals = 0
        var made = 0
        val player = { _: com.kaiharimoto.mastertool.core.model.Deck -> made++; com.kaiharimoto.mastertool.core.duel.search.ladder.GreedyPlayer() }
        val (paired, verdict) = PlayerSeries.run(
            plan, field[0].deck, field, com.kaiharimoto.mastertool.core.duel.search.ladder.Bench.kit, player, player, player, { false },
            onDeal = { deals++; made = 0 }, cancelled = { deals == plan.deals.size - 1 && made > 0 },
        )
        assertEquals(plan.deals.size - 1, paired.size)
        assertNull(verdict)
    }

    /** The review of 46658159: every run on a print counted, each candidate's, and the next one's bar split among them. */
    @Test
    fun eachRunOnAPrintIsCountedAndTheNextBarSplitAmongThem() {
        assertEquals(1, PlaybookSeriesRecord.next(null, "p1"))
        val one = PlaybookSeriesRecord.after(null, "d", "p1", false, "behind", 1)
        val two = PlaybookSeriesRecord.tried(one, "d", "p1")
        assertEquals(3, PlaybookSeriesRecord.next(two, "p1"), "a prior's run counts too")
        assertEquals(1, PlaybookSeriesRecord.next(two, "p2"), "a new version of the deck starts again")
        assertEquals("p1", two.print, "a prior's run leaves the lines' verdict as it was")
        assertTrue(two.hasVerdict)
        assertFalse(PlaybookSeriesRecord.tried(null, "d", "p1").hasVerdict, "a prior's first run makes no verdict to show")
        val plan = PlayerSeries.plan(listOf(opp("Branded", 1.0)), attempts = PlaybookSeriesRecord.next(two, "p1"))
        assertEquals(0.05 / 12, plan.bar, 1e-12)
        assertTrue("attempt 3" in plan.words, plan.words)
        assertEquals(two, PlaybookSeriesRecord.read(PlaybookSeriesRecord.write(two)))
        assertEquals(emptyMap(), PlaybookSeriesRecord.read("""{"deck":"d","print":"p1","pass":true,"words":"w"}""")!!.attempts, "an older record reads")
    }

    /** The review of 1cab99a6: the bars of every attempt on a print sum to at most 5 %, however many there are. */
    @Test
    fun everyAttemptsBarTogetherStaysWithinFivePercent() {
        assertTrue((1..50).sumOf { PlayerSeries.spend(it) } <= 0.05)
        assertTrue((1..10_000).sumOf { PlayerSeries.spend(it) } <= 0.05)
        assertEquals(0.025, PlayerSeries.spend(1), 1e-12)
    }

    /** A chance is said with four decimals at most, and alike on every computer, whose own arithmetic gives 0.06249999999999998 or 0.0625. */
    @Test
    fun aChanceIsSaidShortAndAlikeEverywhere() {
        for ((said, all) in mapOf(
            "0.0625" to listOf(0.0625, 0.06249999999999998, 0.0625000000000001),
            // Half way between two: the even one, whichever side the arithmetic ends on.
            "0.0312" to listOf(0.03125, 0.031249999999999986, 0.03125000000000002),
            "0.0938" to listOf(0.09375, 0.09374999999999994, 0.09375000000000008),
            "0.5" to listOf(0.5, 0.49999999999999994), "1" to listOf(1.0), "0.0001" to listOf(0.0001, 0.00012),
            "under 0.0001" to listOf(0.0000999, 0.0),
        )) all.forEach { assertEquals(said, PlayerSeries.chance(it), "$it") }
    }

    /** The review of 789343e2: the plan says its bar as a percentage, never a raw fraction. */
    @Test
    fun theBarIsSaidAsAPercentage() {
        assertEquals("2.5 %", PlayerSeries.percent(PlayerSeries.spend(1)))
        assertEquals("0.83 %", PlayerSeries.percent(PlayerSeries.spend(2)))
        assertEquals("0.002 %", PlayerSeries.percent(PlayerSeries.spend(50)))
        assertEquals("0.0005 %", PlayerSeries.percent(PlayerSeries.spend(100)), "never in E notation")
        assertEquals("5 %", PlayerSeries.percent(0.05))
        val words = PlayerSeries.plan(listOf(opp("Branded", 1.0)), attempts = 2).words
        assertTrue("below p 0.83 %" in words && "0.00833" !in words, words)
    }
}

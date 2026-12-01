package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * W.3d, Deep's answer probes: drawn from the frozen brain, graded by code, each side answering from its own brain alone —
 * so a difference planted between the two shows in the answers — and read as paired non-inferiority where too few pairs
 * is underpowered, never passed.
 */
class SleepAnswersTest {
    private val cards = List(30) { "Card $it" }
    private val decisions = cards.mapIndexed { i, c ->
        Play("decision-$i", Play.Kind.DECISION, "Answer number $i", situation = "facing threat $i", choice = "use $c", cards = listOf(c), sources = listOf(Source("chapter $i")), updatedAt = 1)
    }

    private fun items(v: BrainView): List<BrainItem> = BrainItems.of(v.book) + BrainItems.guide(v.guide, v.ledger)

    /** A model that answers only from what its side shows: the entry its search finds for the situation, and the card it uses. */
    private fun scripted(view: BrainView, q: SleepAnswers.Question): String {
        val situation = q.text.substringAfter("“").substringBefore("”")
        val block = SleepAnswers.search(view, items(view), "decision", limit = 100).split("\n\n")
            .firstOrNull { b -> b.lines().any { it.trim().endsWith(situation) } }
        val card = block?.let { Regex("use (Card \\d+|Nothing)").find(it)?.groupValues?.get(1) }
        return "ANSWER: ${card ?: "unknown"}"
    }

    private fun ask(before: BrainView, after: BrainView, qs: List<SleepAnswers.Question>): List<SleepAnswers.Asked> = qs.flatMap { q ->
        (1..SleepAnswers.ASKS).flatMap { k ->
            listOf(SleepAnswers.BEFORE to before, SleepAnswers.AFTER to after).map { (side, v) ->
                SleepAnswers.Asked(q.id, side, k, answered = true, pass = SleepAnswers.grade(q, scripted(v, q)))
            }
        }
    }

    private val before = BrainView(Playbook("deck", decisions, 40))

    @Test
    fun eachSideAnswersFromItsOwnBrainAndAPlantedDifferenceShows() {
        val qs = SleepAnswers.draw(before)
        assertEquals(30, qs.size)
        assertTrue(qs.all { it.kind == "choice" })
        // The same brain on both sides: no worse.
        val same = SleepAnswers.read(ask(before, before, qs))
        assertEquals(SleepAnswers.Verdict.PASSED.name, same.verdict, "$same")
        // Half the decisions now choose another card: the after side's answers say so.
        val changed = before.copy(book = before.book.copy(entries = decisions.mapIndexed { i, p -> if (i % 2 == 0) p.copy(choice = "use Nothing") else p }))
        val worse = SleepAnswers.read(ask(before, changed, qs))
        assertEquals(SleepAnswers.Verdict.WORSE.name, worse.verdict, "$worse")
        assertEquals(30.0, worse.before)
        assertEquals(15.0, worse.after)
    }

    @Test
    fun tooFewPairsAndUnansweredAsksAreNeverAPass() {
        val qs = SleepAnswers.draw(before).take(SleepAnswers.ENOUGH - 1)
        val few = SleepAnswers.read(ask(before, before, qs))
        assertEquals(SleepAnswers.Verdict.UNDERPOWERED.name, few.verdict)
        assertNull(few.upper)
        // Every after-side ask errored or expired: nothing paired, not answered counted, never right or wrong.
        val all = SleepAnswers.draw(before)
        val expired = ask(before, before, all).map { if (it.side == SleepAnswers.AFTER) it.copy(answered = false, pass = false) else it }
        val r = SleepAnswers.read(expired)
        assertEquals(0, r.pairs)
        assertEquals(all.size * SleepAnswers.ASKS, r.notAnswered)
        assertEquals(SleepAnswers.Verdict.UNDERPOWERED.name, r.verdict)
        assertTrue("Underpowered" in SleepAnswers.words(r))
    }

    @Test
    fun theCostIsSaidBeforeAndHalvedWhenBatched() {
        val price = Prices.Price(3.0, 15.0)
        val inline = SleepAnswers.estimate(40, price, batched = false)!!
        assertEquals(inline / 2, SleepAnswers.estimate(40, price, batched = true)!!, 1e-9)
        assertEquals(160, SleepAnswers.calls(40))
        assertNull(SleepAnswers.estimate(40, null, batched = true), "a plan's is said in calls")
        // Needs are graded as a set; anything else by the answer named.
        val q = SleepAnswers.Question("q", "p:line-1", "needs", "", listOf("Aluber", "Branded Fusion"))
        assertTrue(SleepAnswers.grade(q, "Thinking.\nANSWER: branded fusion; Aluber"))
        assertTrue(!SleepAnswers.grade(q, "ANSWER: Aluber"))
    }
}

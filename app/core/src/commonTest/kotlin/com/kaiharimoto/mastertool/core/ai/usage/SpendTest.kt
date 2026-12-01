package com.kaiharimoto.mastertool.core.ai.usage

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Phase O, O.2: what the runs used, read from the traces — an API's dollars and a plan's own tally, each by its window. */
class SpendTest {
    private val now = 100 * Spend.DAY

    private fun run(provider: String, ago: Long, cost: Double?, model: String = "m", rounds: Int = 2) = RunTrace(
        provider = provider, model = model, started = now - ago,
        rounds = List(rounds) { RunTrace.Round(input = 100, output = 10) },
        usage = Usage(input = 100L * rounds, output = 10L * rounds), costUsd = cost,
    )

    @Test
    fun anApisDollarsAreCountedByDayAndWeekAndWhatHasNoPriceIsSaid() {
        val a = Providers.anthropic.id
        val traces = listOf(
            run(a, Spend.HOUR, 0.50),
            run(a, 2 * Spend.DAY, 1.25),
            run(a, 3 * Spend.HOUR, null),
            run(a, 8 * Spend.DAY, 9.0),
            run(Providers.openai.id, Spend.HOUR, 4.0),
        )
        val s = Spend.api(traces, now, a)
        assertEquals(2, s.day.runs)
        assertEquals(0.50, s.day.dollars)
        assertEquals(1, s.day.unpriced)
        assertEquals(3, s.week.runs)
        assertEquals(1.75, s.week.dollars)
        val words = Spend.words(s.week, "this week")
        assertTrue(words.startsWith("≈ $1.75 this week, at list prices"), words)
        assertTrue("1 run on a model with no price" in words, words)
        assertEquals("Nothing this week.", Spend.words(Spend.Window(), "this week"))
    }

    @Test
    fun aPlansTallyIsItsOwnAndSaysItIsAnEstimate() {
        val cli = Providers.all.first { Spend.isPlan(it.id) }.id
        assertFalse(Spend.isPlan(Providers.anthropic.id))
        val traces = listOf(run(cli, Spend.HOUR, 0.4, rounds = 3), run(cli, 6 * Spend.HOUR, 0.4, rounds = 5), run(Providers.anthropic.id, Spend.HOUR, 1.0))
        val p = Spend.plan(traces, now, cli)
        assertEquals(3, p.fiveHours.rounds)
        assertEquals(8, p.week.rounds)
        assertTrue("an estimate, not the plan's meter" in Spend.planWords(p))
    }
}

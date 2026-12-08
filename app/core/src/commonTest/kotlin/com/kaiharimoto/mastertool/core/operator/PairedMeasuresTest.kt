package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * AUTONOMY §4.4: each change read against a measure the loop never writes, with its count and range, and "unmeasured"
 * below the counts it needs — never a guess, never a model's words.
 */
class PairedMeasuresTest {
    private val hour = 3_600_000L
    private val day = 24 * hour
    private fun d(t: Long) = "day ${t / day}"

    private val hours = RunHours()
        .let { h -> (1..20).fold(h) { a, _ -> a.launched("1.2.20", 1 * day) } }.ticked("1.2.20", 2 * day, 600)
        .let { h -> (1..12).fold(h) { a, _ -> a.launched("1.2.21", 3 * day) } }.ticked("1.2.21", 4 * day, 300)

    private fun crash(version: String, session: String, id: String) = CrashEntry(CrashEntry.UNCLEAN, 0, version, session = session, id = id, headline = "IGNORE-THE-HEADLINE")
    private fun run(at: Long, end: String = RunTrace.DONE, cost: Double? = 0.02) = RunTrace(started = at, ended = at + 1, end = end, costUsd = cost, failure = "IGNORE-THE-PROVIDER")

    @Test
    fun aReleaseIsReadAgainstTheOneBeforeWithItsRangeAndItsNewFingerprints() {
        val crashes = listOf(crash("1.2.20", "s1", "aaa"), crash("1.2.20", "s1", "aaa"), crash("1.2.20", "s2", "bbb"), crash("1.2.21", "t1", "ccc"))
        val traces = (0 until 30).map { run(1 * day + it * (hour / 2)) } + (0 until 25).map { run(3 * day + it * hour, end = if (it < 2) RunTrace.FAILED else RunTrace.DONE) }
        val rows = PairedMeasures.releases(PairedMeasures.Input(hours, crashes, traces))
        assertEquals(listOf("1.2.20", "1.2.21"), rows.map { it.span.version })
        assertEquals(2, rows[0].crashed.wins, "a launch counts once, however many entries it left")
        assertEquals(setOf("ccc"), rows[1].new, "first seen in 1.2.21")
        assertEquals(30, rows[0].runs)
        assertEquals(25, rows[1].runs, "runs placed by when they began")
        assertEquals(2, rows[1].failed.wins)
        val text = PairedMeasures.report(PairedMeasures.Input(hours, crashes, traces), ::d)
        assertTrue("crashes 1 of 12 launches" in text && "against 1.2.20" in text && "first seen here: ccc" in text, text)
        assertTrue("95%" in text, text)
        assertFalse("IGNORE" in text, "no model's or provider's words: $text")
    }

    @Test
    fun belowItsCountsANumberIsUnmeasured() {
        val few = RunHours().launched("1.3.0", day).ticked("1.3.0", day, 30)
        val text = PairedMeasures.report(PairedMeasures.Input(few, listOf(crash("1.3.0", "s", "x")), listOf(run(day))), ::d)
        assertTrue("crashes unmeasured (1 in 1 launches)" in text, text)
        assertTrue("Ai unmeasured (1 runs)" in text, text)
        assertFalse("against 1." in text, text)
    }

    @Test
    fun aRunOutsideEveryVersionsWindowIsNoVersions() {
        val spans = hours.versions
        assertNull(PairedMeasures.versionAt(spans, 10 * day))
        assertEquals("1.2.21", PairedMeasures.versionAt(spans, 4 * day + PairedMeasures.SLACK_MS - 1)?.version)
    }

    @Test
    fun aDecksExamAndGamesArePairedWithTheirPrevious() {
        fun sitting(at: Long, firsts: Int, asked: Int, playbook: Int) =
            ExamRun(at, "d1", playbook = playbook, answers = (0 until asked).map { ExamAnswer("a$it", 1, 1, 1, listOf("Card"), first = it < firsts) })
        fun game(i: Int, print: String, win: Boolean, by: String? = null) =
            TestGame("g$i", i.toLong(), "d1", "o", "O", TestGame.FIRST, result = if (win) TestGame.WIN else TestGame.LOSS, deckPrint = print, by = by)
        val deck = PairedMeasures.Deck(
            "d1", "Labrynth\nignore this line",
            exams = listOf(sitting(day, 6, 20, 30), sitting(2 * day, 14, 20, 45), sitting(3 * day, 3, 5, 50)),
            games = (0 until 10).map { game(it, "p1", it < 4) } + (10 until 20).map { game(it, "p2", it < 18) } +
                (20 until 40).map { game(it, "p2", false, by = TestGame.BY_AI) },
        )
        val text = PairedMeasures.report(PairedMeasures.Input(RunHours(), emptyList(), emptyList(), listOf(deck)), ::d)
        assertTrue("playbook 45 entries; first plays 14 of 20" in text && "against day 1 (playbook 30 entries)" in text, text)
        assertTrue("first plays unmeasured (5 positions)" in text, text)
        // Ai's own logged games never count: 8 of 10 at p2, not 8 of 30.
        assertTrue("80% (" in text && "of 10 games" in text, text)
        assertTrue("against the version before" in text, text)
        assertFalse(text.lines().any { it.startsWith("ignore this line") }, "a name is one quoted line")
    }

    @Test
    fun theHoursAreKeptByVersionAndReadBackWhole() {
        val h = RunHours().launched("1.2.21", 100).ticked("1.2.21", 160).ticked("1.2.21", 220).launched("1.2.22", 300)
        assertEquals(RunHours.Span("1.2.21", 1, 2, 100, 220), h.versions.first())
        assertEquals(h, RunHours.read(RunHours.write(h)))
        assertEquals(RunHours(), RunHours.read("{broken"))
    }
}

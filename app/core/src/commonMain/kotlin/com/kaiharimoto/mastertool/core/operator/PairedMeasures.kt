package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.prep.TestStats
import kotlin.math.roundToLong

/**
 * Paired measures (AUTONOMY §4.4, A2): each thing the loop changes, read against a measure the loop never writes, so an
 * improvement is shown or not by numbers it cannot touch.
 *
 * - **A release ↔ its crashes and Ai's runs**: crashes per launch from the crash journal, Ai's failed runs and spend per run
 *   from the traces, each against [RunHours]' exposure, paired with the release before.
 * - **A deck's playbook ↔ its exam**: the first plays the exam agreed on, sitting after sitting, beside the playbook's size.
 * - **A deck's version ↔ its games**: the person's games by the print they were played at ([MatchupLedger.byVersion]).
 *
 * Every number carries its count and a 95 % range; below [MIN_LAUNCHES], [MIN_RUNS], [MIN_ASKED] or [MIN_GAMES] it is said
 * "unmeasured", never guessed. Computed from records the app's own code wrote — no model's words are read (a run's failure,
 * a crash's headline, an answer's text), and the games are the people's alone, never ones Ai logged. Pure.
 */
object PairedMeasures {
    const val MIN_LAUNCHES = 10
    const val MIN_RUNS = 20
    const val MIN_ASKED = 10
    const val MIN_GAMES = 8

    /** A deck's evidence: its exam sittings and the games played with it. */
    data class Deck(val id: String, val name: String, val exams: List<ExamRun> = emptyList(), val games: List<TestGame> = emptyList())

    data class Input(
        val hours: RunHours,
        val crashes: List<CrashEntry>,
        val traces: List<RunTrace>,
        val decks: List<Deck> = emptyList(),
    )

    /** A release as measured: its exposure, the launches a crash ended, the fingerprints first seen in it, Ai's runs. */
    data class Release(
        val span: RunHours.Span,
        val crashed: TestStats.Rate,
        val fingerprints: Set<String>,
        val new: Set<String>,
        val runs: Int,
        val failed: TestStats.Rate,
        val refusals: Int,
        val priced: Int,
        val costUsd: Double,
    )

    /** Every release with its measures, oldest first. */
    fun releases(input: Input): List<Release> {
        val spans = input.hours.versions.filter { it.version != RunHours.UNKNOWN }.sortedBy { it.first }
        val seen = HashSet<String>()
        return spans.map { s ->
            val mine = input.crashes.filter { it.version == s.version }
            // A launch a crash ended counts once, however many entries it left (its session names it; else its time).
            val ended = mine.map { it.session.ifBlank { it.at.toString() } }.distinct().size.coerceAtMost(s.launches)
            val prints = mine.map { it.id.ifBlank { it.fingerprint } }.filter { it.isNotBlank() }.toSet()
            val new = prints - seen
            seen += prints
            val runs = input.traces.filter { versionAt(spans, it.started)?.version == s.version }
            val priced = runs.mapNotNull { it.costUsd }
            Release(
                s, TestStats.Rate(ended, s.launches), prints, new, runs.size,
                TestStats.Rate(runs.count { it.end == RunTrace.FAILED }, runs.size), runs.sumOf { it.refusals },
                priced.size, priced.sum(),
            )
        }
    }

    /** The version running at [t]: the newest begun by then whose last minute is not before it. */
    fun versionAt(spans: List<RunHours.Span>, t: Long): RunHours.Span? =
        spans.filter { it.first <= t && t <= it.last + SLACK_MS }.maxByOrNull { it.first }

    /** What desk_measures says, a section a kind, each line naming the records it is read from. */
    fun report(input: Input, day: (Long) -> String): String = buildString {
        appendLine("Paired measures: each change the loop makes, read against records it never writes. Below the counts each needs (launches $MIN_LAUNCHES, Ai runs $MIN_RUNS, exam positions $MIN_ASKED, games $MIN_GAMES) a number is unmeasured, never guessed.")
        appendLine()
        appendLine("Releases (operator/hours.json, crashes/, ai/traces/):")
        val rows = releases(input)
        if (rows.isEmpty()) appendLine("- No release has run here since the hours were first kept.")
        rows.takeLast(RELEASES).forEach { r ->
            val before = rows.getOrNull(rows.indexOf(r) - 1)
            appendLine("- " + release(r, before, day))
        }
        input.decks.filter { it.exams.isNotEmpty() || it.games.isNotEmpty() }.forEach { d ->
            appendLine()
            appendLine("Deck ${OneLine.quoted(d.name.ifBlank { d.id }, 80)} (${d.id}):")
            exams(d, day).forEach { appendLine("- $it") }
            games(d, day).forEach { appendLine("- $it") }
        }
    }.trimEnd()

    /** The newest release's line, for the digest: desk_measures has the rest. Empty when no release has run here yet. */
    fun latest(input: Input, day: (Long) -> String): String {
        val rows = releases(input)
        return rows.lastOrNull()?.let { release(it, rows.getOrNull(rows.size - 2), day) }.orEmpty()
    }

    private fun release(r: Release, before: Release?, day: (Long) -> String): String = buildString {
        append("${OneLine.of(r.span.version, 40)} (from ${day(r.span.first)}, ${r.span.launches} launches, ${hours(r.span.minutes)}): ")
        append("crashes ")
        if (r.span.launches < MIN_LAUNCHES) append("unmeasured (${r.crashed.wins} in ${r.span.launches} launches)")
        else {
            append("${r.crashed.wins} of ${r.span.launches} launches ${pct(r.crashed)}")
            if (before != null && before.span.launches >= MIN_LAUNCHES) {
                MatchupLedger.difference(before.crashed, r.crashed)?.let { append(", against ${OneLine.of(before.span.version, 40)} ").append(MatchupLedger.differenceWords(it)) }
            }
        }
        if (r.new.isNotEmpty()) append("; first seen here: ").append(r.new.sorted().take(4).joinToString(", ")).append(if (r.new.size > 4) " and ${r.new.size - 4} more" else "")
        append("; Ai ")
        if (r.runs < MIN_RUNS) append("unmeasured (${r.runs} runs)")
        else {
            append("${r.runs} runs, ${r.failed.wins} failed ${pct(r.failed)}, ${r.refusals} refusals")
            if (r.priced > 0) append(", $${money(r.costUsd / r.priced)} a run (${r.priced} priced)")
            if (before != null && before.runs >= MIN_RUNS) {
                MatchupLedger.difference(before.failed, r.failed)?.let { append("; failed runs against ${OneLine.of(before.span.version, 40)} ").append(MatchupLedger.differenceWords(it)) }
            }
        }
    }

    /** The exam's sittings, each paired with the one before: the playbook's size beside the first plays it agreed on. */
    fun exams(d: Deck, day: (Long) -> String): List<String> {
        val runs = d.exams.filter { !it.control }.sortedBy { it.at }
        if (runs.isEmpty()) return emptyList()
        return runs.takeLast(SITTINGS).map { r ->
            val first = TestStats.Rate(r.firsts, r.asked)
            val prev = runs.getOrNull(runs.indexOf(r) - 1)
            buildString {
                append("Exam ${day(r.at)} (ai/exams/, exam ${r.version}): playbook ${r.playbook} entries; first plays ")
                if (r.asked < MIN_ASKED) append("unmeasured (${r.asked} positions)")
                else {
                    append("${r.firsts} of ${r.asked} ${pct(first)}")
                    if (prev != null && prev.version == r.version && prev.asked >= MIN_ASKED) {
                        append("; against ${day(prev.at)} (playbook ${prev.playbook} entries) ")
                        MatchupLedger.difference(TestStats.Rate(prev.firsts, prev.asked), first)?.let { append(MatchupLedger.differenceWords(it)) }
                    }
                }
            }
        }
    }

    /** The people's games by the deck's version, each paired with the version before. Games Ai logged are never counted. */
    fun games(d: Deck, day: (Long) -> String): List<String> {
        val mine = d.games.filter { it.by == null && MatchupLedger.people(it) }
        if (mine.isEmpty()) return emptyList()
        val versions = MatchupLedger.byVersion(mine).sortedBy { it.last }
        return versions.takeLast(SITTINGS).map { v ->
            val prev = versions.getOrNull(versions.indexOf(v) - 1)
            buildString {
                append("Games at version ${OneLine.of(v.print ?: "before prints were kept", 24)} (to ${day(v.last)}, the Prep log and duel/records/): ")
                if (v.all.games < MIN_GAMES) append("unmeasured (${v.all.games} decided)")
                else {
                    append(MatchupLedger.rateWords(v.all))
                    if (prev != null && prev.all.games >= MIN_GAMES) {
                        MatchupLedger.difference(prev.all, v.all)?.let { append("; against the version before ").append(MatchupLedger.differenceWords(it)) }
                    }
                }
            }
        }
    }

    private fun pct(r: TestStats.Rate): String {
        val (lo, hi) = r.wilson()
        fun p(x: Double) = (x * 100).roundToLong()
        return "(${p(r.pct)}%, 95% ${p(lo)}–${p(hi)}%)"
    }

    private fun hours(minutes: Long): String = if (minutes < 60) "$minutes min" else "${(minutes / 6.0).roundToLong() / 10.0} h"

    private fun money(x: Double): String = ((x * 1000).roundToLong() / 1000.0).toString()

    /** A run that begins up to this long after a version's last minute line is still that version's (the line is a minute apart). */
    const val SLACK_MS = 5 * 60_000L
    const val RELEASES = 6
    const val SITTINGS = 6
}

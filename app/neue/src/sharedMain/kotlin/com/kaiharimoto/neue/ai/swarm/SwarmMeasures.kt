package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateEntry
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateLedger
import com.kaiharimoto.mastertool.core.ai.swarm.measure.SealedExam
import com.kaiharimoto.neue.ai.AiState
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.temporal.IsoFields

/**
 * Heavy Swarm's measurement on the desk (Phase X, `X.md` §14): the gate ledger — a question declared before its series plays,
 * its verdict read from the series' own record — and the weekly sealed exam, sat once the deck's writers are done. **The
 * exam's score chooses no work and rates no part**: it is a line of the campaign's log for the regional view and the progress
 * chapter, and two falls in a row raise a hold for the person.
 */
internal class SwarmMeasures(private val swarms: Swarms, private val ai: AiState) {
    private fun file(rel: String) = File(ai.files.root, rel)

    fun gates(campaign: String): List<GateEntry> = GateLedger.read(ai.files.read(SwarmPaths.gates(campaign)))

    private fun append(campaign: String, e: GateEntry) {
        val f = file(SwarmPaths.gates(campaign))
        f.parentFile?.mkdirs()
        f.appendText(GateLedger.line(e))
    }

    private fun week(at: Long): String {
        val d = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
        return "${d.get(IsoFields.WEEK_BASED_YEAR)}-W${d.get(IsoFields.WEEK_OF_WEEK_BASED_YEAR).toString().padStart(2, '0')}"
    }

    /**
     * The standing question (§14.1, `W.md` §9): the search seat with the kept playbook as its order against without. Declared
     * by code when [NEW_LINES] kept lines are new since the last gate, its series started; its verdict written once the series'
     * record is newer than the declaration. Never re-run with more seeds.
     */
    suspend fun gate(c: Campaign) {
        val all = gates(c.id)
        val series = ai.h.playbookSeries
        val now = System.currentTimeMillis()
        // A declared question waiting: its verdict when the series has one newer than it.
        all.filter { it.kind == GateEntry.DECLARED && all.none { v -> v.kind == GateEntry.VERDICT && v.key == it.key } }.forEach { d ->
            val r = series.record(c.deck) ?: return@forEach
            if (r.hasVerdict && r.at > d.at) {
                GateLedger.verdict(gates(c.id), d.key, now, r.pass, null, r.words).getOrNull()?.let { v ->
                    append(c.id, v)
                    swarms.campaigns.append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.GATE_VERDICT, target = d.key, why = (if (r.pass) "passed: " else "did not pass: ") + r.words.take(300)) }
                }
            }
        }
        val since = all.filter { it.kind == GateEntry.DECLARED }.maxOfOrNull { it.at } ?: 0L
        val newLines = swarms.journal(c.id).count { it.outcome == JournalOutcome.KEPT && it.kind == "line" && it.at > since }
        if (newLines < NEW_LINES) return
        val print = series.printNow(c.deck) ?: return
        val d = GateLedger.declare(
            gates(c.id), now, QUESTION, "the search seat alone", "the search seat with the kept playbook as its order", print,
            emptyList(), 0, "the series' own sign test, declared in its record", week(now),
        ).getOrNull() ?: return
        append(c.id, d)
        swarms.campaigns.append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.GATE_DECLARED, target = d.key, why = QUESTION) }
        series.start(c.deck)
    }

    /**
     * The weekly sealed exam (§14.2): for each course of the deck, once a week, on the panel's connection (never Codex), with
     * no unit of the campaign at work. Its sitting is read back on a later cycle as one whole-deck number.
     */
    fun exam(c: Campaign): Boolean {
        val exams = ai.exams
        val courses = runCatching { ai.courses.courses().filter { it.deckId == c.deck } }.getOrDefault(emptyList())
        if (courses.isEmpty()) return false
        val log = swarms.campaigns.log(c.id)
        val now = System.currentTimeMillis()
        // Read back what sat since: one line of the log each, and two falls in a row raise a hold.
        val sat = log.filter { it.kind == CampaignKinds.EXAM_SAT }
        val seen = sat.map { it.target }.toSet()
        exams.results(c.deck).filter { !it.control && "${it.at}" !in seen && it.at > (log.firstOrNull()?.at ?: 0L) }.forEach { r ->
            val right = r.answers.map { it.recall >= 0.5 }
            val score = if (right.isEmpty()) 0.0 else right.count { it }.toDouble() / right.size
            swarms.campaigns.append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.EXAM_SAT, target = "${r.at}", gain = score, why = "sealed exam: ${right.count { it }} of ${right.size}") }
        }
        val sittings = swarms.campaigns.log(c.id).filter { it.kind == CampaignKinds.EXAM_SAT }.map { e -> SealedExam.Sitting(e.at, List(100) { i -> i < ((e.gain ?: 0.0) * 100).toInt() }) }
        if (SealedExam.twoFalls(sittings) && log.none { it.kind == EXAM_HOLD && it.at > (sittings.lastOrNull()?.at ?: 0L) }) {
            swarms.campaigns.append(c.id) { n -> CampaignEntry(n, now, EXAM_HOLD, why = "The sealed exam fell two sittings running: look at what was kept since.") }
        }
        val last = sat.maxOfOrNull { it.at }
        if (!SealedExam.due(last, now) || exams.running) return false
        val writers = swarms.units.values.count { it.campaign == c.id }
        if (SealedExam.refusal(ai.prefs.connection?.provider, writers) != null) return writers > 0
        courses.firstOrNull { exams.refusal(it) == null }?.let { exams.start(it) } ?: return false
        return true
    }

    companion object {
        const val NEW_LINES = 5
        const val QUESTION = "Does the kept playbook, read as the search's move order, make the search seat play better?"
        /** A hold the exam raised for the person, in the log. */
        const val EXAM_HOLD = "exam-hold"
    }
}

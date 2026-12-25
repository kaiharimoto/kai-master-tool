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
import com.kaiharimoto.neue.ai.playbookStored
import java.util.concurrent.ConcurrentHashMap
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.mastertool.core.duel.match.series.PlayerSeries
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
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

    /**
     * [c]'s deck's gate ledger (the X.5 review): the deck's own file, read with every campaign's older one of the same deck,
     * so a decided question is never asked again by a new campaign.
     */
    fun gates(c: Campaign): List<GateEntry> {
        val legacy = swarms.campaignIds().mapNotNull { id -> swarms.campaigns.campaign(id)?.takeIf { it.deck == c.deck }?.id }
            .flatMap { id -> GateLedger.read(ai.files.read(SwarmPaths.gates(id))) }
        return GateLedger.read(ai.files.read(SwarmPaths.deckGates(c.deck))) + legacy
    }

    private fun append(c: Campaign, e: GateEntry) {
        SwarmFiles.append(file(SwarmPaths.deckGates(c.deck)), GateLedger.line(e))
    }

    private fun week(at: Long): String {
        val d = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
        return "${d.get(IsoFields.WEEK_BASED_YEAR)}-W${d.get(IsoFields.WEEK_OF_WEEK_BASED_YEAR).toString().padStart(2, '0')}"
    }

    /** The playbook's print for the gate's key: its checked lines, each by its own print. */
    private fun bookPrint(deck: String): String? {
        val book = ai.playbookStored(deck) ?: return null
        val lines = book.entries.filter { it.kind == Play.Kind.LINE && it.checked }.map { LinePrint.of(it) }.sorted()
        return Sha256.hex(lines.joinToString("\n")).take(24)
    }

    /** The plans of declarations started in this run of the app, by key: a run answers only its own declaration's deals. */
    private val started = ConcurrentHashMap<String, Boolean>()

    /**
     * The standing question (§14.1, `W.md` §9): the search seat with the kept playbook as its order against without. Declared
     * by code when [NEW_LINES] kept lines are new since the last gate — its seeds, how many deals, the deck's print and the
     * playbook's fixed in the declaration — and its series started on exactly those deals. Its verdict is written from that run
     * alone, and only when the deck and its playbook are still the declared ones. Never re-run with more seeds.
     */
    suspend fun gate(c: Campaign) {
        val series = ai.h.playbookSeries
        val now = System.currentTimeMillis()
        val all = gates(c)
        // A declaration still waiting and not playing in this run of the app: its own deals again (never more), if they are.
        all.filter { it.kind == GateEntry.DECLARED && all.none { v -> v.kind == GateEntry.VERDICT && v.key == it.key } }.forEach { d ->
            if (started[d.key] == true || series.running) return@forEach
            val plan = series.planFor(c.deck).getOrNull() ?: return@forEach
            if (GateLedger.runRefusal(d, plan.deals.map { it.seed }) != null) return@forEach
            if (series.printNow(c.deck) != d.print || bookPrint(c.deck) != d.book) return@forEach
            run(c, d, plan)
        }
        val since = all.filter { it.kind == GateEntry.DECLARED }.maxOfOrNull { it.at } ?: 0L
        val newLines = swarms.journal(c.id).count { it.outcome == JournalOutcome.KEPT && it.kind == "line" && it.at > since }
        if (newLines < NEW_LINES || series.running) return
        val print = series.printNow(c.deck) ?: return
        val book = bookPrint(c.deck) ?: return
        // The swarm's own plan for its own deck: never the person's prepared one.
        val plan = series.planFor(c.deck).getOrNull() ?: return
        val seeds = plan.deals.map { it.seed }
        val d = GateLedger.declare(
            gates(c), now, QUESTION, "the search seat alone", "the search seat with the kept playbook as its order", print,
            seeds, seeds.size, "the series' own sign test, declared in its record", week(now), book,
        ).getOrNull() ?: return
        append(c, d)
        swarms.campaigns.append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.GATE_DECLARED, target = d.key, why = QUESTION) }
        run(c, d, plan)
    }

    /** [d]'s series on [plan]'s deals; its verdict written from this run alone, and only on the declared deck and playbook. */
    private fun run(c: Campaign, d: GateEntry, plan: PlayerSeries.Plan) {
        GateLedger.runRefusal(d, plan.deals.map { it.seed })?.let { return }
        val why = ai.h.playbookSeries.startDeclared(c.deck, plan) { v, print -> verdictCame(c, d, v, print) }
        if (why == null) started[d.key] = true
    }

    /**
     * A declared series' end: its verdict written into the deck's gate ledger and the campaign's log. Nothing is written once
     * Heavy Swarm or Ai is off (§17, the independent review); the declared deals may run again later, from the start.
     */
    internal fun verdictCame(c: Campaign, d: GateEntry, v: PlayerSeries.Verdict?, print: String?) {
        started.remove(d.key)
        if (!(ai.prefs.heavySwarm && ai.prefs.enabled)) return
        if (v == null || print == null) return
        val at = System.currentTimeMillis()
        GateLedger.verdictOf(gates(c), d.key, at, v.pass, v.p, v.words, print, bookPrint(c.deck).orEmpty()).fold(
            { e ->
                append(c, e)
                swarms.campaigns.append(c.id) { n -> CampaignEntry(n, at, CampaignKinds.GATE_VERDICT, target = d.key, why = (if (v.pass) "passed: " else "did not pass: ") + v.words.take(300)) }
            },
            { err -> DiagnosticLog.note("heavy-swarm", "the gate ${d.key} answers nothing: ${DiagnosticLog.fault(err)}") },
        )
    }

    /**
     * The weekly sealed exam (§14.2): for each course of the deck, once a week, on the panel's connection (never Codex), with
     * no unit of the campaign at work. Its sitting is read back on a later cycle as one whole-deck number.
     */
    fun exam(c: Campaign): Boolean {
        // Switched off this release (the X.5 review): never sat, never holding writers, nothing logged.
        if (!SealedExam.ENABLED) return false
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

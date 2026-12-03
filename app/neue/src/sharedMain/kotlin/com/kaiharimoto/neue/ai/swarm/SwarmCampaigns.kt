package com.kaiharimoto.neue.ai.swarm

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.swarm.Backlog
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignFold
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignView
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.Handover
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmRestore
import com.kaiharimoto.mastertool.core.ai.swarm.UnitView
import com.kaiharimoto.mastertool.core.ai.swarm.WarnLine
import com.kaiharimoto.mastertool.core.ai.swarm.ProgressChapter
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.platform.KeepAwake
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Heavy Swarm's campaigns on this desk (Phase X, `X.md` §6, §9, §11): each a loop that keeps its lanes full of units,
 * moves a unit to the next step of its failover order when a connection is out, holds writing units back while the
 * advisor's backlog is full, logs what each unit spent and warns once a day past the line — and never stops on it. Every
 * file is the desk's own; the campaign, its log and the journal are backed up by name (`SwarmPaths.backedUp`).
 */
class SwarmCampaigns(private val swarms: Swarms, private val ai: AiState) {
    private val work = Background.scope("Heavy Swarm's campaigns", Dispatchers.Default)
    private val loops = ConcurrentHashMap<String, Job>()
    private val fileLock = Any()

    /** Connections out, to when they may be tried again. */
    private val outUntil = ConcurrentHashMap<String, Long>()

    /** Bumped on every change to a campaign: the views read it. */
    var revision by mutableIntStateOf(0)
        private set

    // ---- files ----------------------------------------------------------------------------------------------------

    private fun file(rel: String) = File(ai.files.root, rel)

    fun campaign(id: String): Campaign? = CampaignCodec.read(ai.files.read(SwarmPaths.campaign(id)))

    fun all(): List<Campaign> = swarms.campaignIds().mapNotNull(::campaign)

    fun log(id: String): List<CampaignEntry> = CampaignLog.read(ai.files.read(SwarmPaths.log(id)))

    fun view(id: String): CampaignView = CampaignFold.fold(log(id), ::day)

    internal fun append(id: String, e: (Int) -> CampaignEntry): CampaignEntry = synchronized(fileLock) {
        val entry = e(CampaignLog.next(log(id)))
        val f = file(SwarmPaths.log(id))
        f.parentFile?.mkdirs()
        f.appendText(CampaignLog.line(entry))
        revision++
        entry
    }

    internal fun save(c: Campaign) = synchronized(fileLock) {
        ai.files.write(SwarmPaths.campaign(c.id), CampaignCodec.write(c))
        revision++
    }

    // ---- the person's controls ------------------------------------------------------------------------------------

    /**
     * A campaign on [deck] and [web], started by the person's click after the start card (`X.md` §6). One campaign a deck:
     * the deck's running one is returned instead.
     */
    fun start(deck: String, web: String, name: String): Campaign {
        all().firstOrNull { it.deck == deck && view(it.id).state != Campaign.STOPPED }?.let { return it }
        val now = System.currentTimeMillis()
        val c = Campaign(
            id = "c" + now, name = name.ifBlank { "Campaign" }, deck = deck, web = web, made = now, desk = "desk",
            profile = swarms.unitProfile(deck), failover = mapOf("worker" to defaultOrder(), "keeper" to defaultOrder()),
        ).sanitised()
        save(c)
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.MADE, why = c.startWords) }
        run(c.id)
        return c
    }

    fun pause(id: String) {
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.PAUSED) }
    }

    fun resume(id: String) {
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.RESUMED) }
        run(id)
    }

    /** Stopped for good: every unit that did not end is cancelled, its crew with it. */
    fun stop(id: String) {
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.STOPPED) }
        loops.remove(id)?.cancel()
        swarms.units.filterValues { it.campaign == id }.keys.forEach { ai.crews.stop(it) }
        awake()
    }

    /** This desk's connections, the panel's first: the default order for every role until the person sets one. */
    private fun defaultOrder(): List<RouteStep> {
        val first = ai.prefs.connection
        return (listOfNotNull(first) + ai.prefs.connections.filter { it.id != first?.id }).map { RouteStep(it.id) }
    }

    // ---- at launch (§11) -------------------------------------------------------------------------------------------

    /**
     * Each RUNNING campaign taken up (`X.md` §9, §11): its log folded, and each unit it left running re-queued with its saved
     * drafts — never run twice. `Crews.resume` takes a task up in a stored conversation's mode, and a unit's crew has none,
     * so a unit's crew is never resumed: its work goes on as a new crew from its draft and the handover brief.
     */
    fun restore() {
        if (!ai.prefs.heavySwarm || !ai.crews.here) return
        all().forEach { c ->
            val v = view(c.id)
            if (v.state == Campaign.STOPPED) return@forEach
            v.running.forEach { u ->
                if (SwarmRestore.decide(u, v, ai.prefs.connections.map { it.id }.toSet(), crewResumable = false) == SwarmRestore.Decision.REQUEUE) {
                    append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, why = "the app restarted") }
                }
            }
            if (v.state == Campaign.RUNNING) run(c.id)
        }
    }

    // ---- the loop -------------------------------------------------------------------------------------------------

    private fun run(id: String) {
        if (loops[id]?.isActive == true) return
        loops[id] = work.launch { loop(id) }
        awake()
    }

    /** Hold the desk awake while any campaign runs, if the person asked (§11); let go when none does. */
    private fun awake() {
        val running = loops.values.any { it.isActive }
        if (running && ai.prefs.swarmKeepAwake) KeepAwake.hold() else if (!running) KeepAwake.release()
    }

    private suspend fun loop(id: String) {
        try {
            while (true) {
                val c = campaign(id) ?: return
                val v = view(id)
                if (v.state == Campaign.STOPPED || !ai.prefs.heavySwarm) return
                if (v.state == Campaign.RUNNING) tick(c, v)
                delay(TICK_MS)
            }
        } finally {
            loops.remove(id)
            awake()
        }
    }

    /**
     * A cycle's end (§7.6, §10.1): a `cycle-began` line, and the progress chapter written whole by code into the deck's book.
     * Also called when a hold is raised. The desk is the book's only writer while a campaign runs.
     */
    fun writeProgress(c: Campaign, cycleEnds: Boolean = false) {
        val log = log(c.id)
        val since = log.lastOrNull { it.kind == CampaignKinds.CYCLE_BEGAN }?.drafts?.firstOrNull()?.toIntOrNull() ?: 0
        val journal = swarms.journal(c.id)
        val v = view(c.id)
        val now = System.currentTimeMillis()
        val providers = ai.prefs.connections.map { k ->
            val out = outUntil[k.id]?.takeIf { it > now }
            "${k.model.ifBlank { k.provider }} on ${k.label.ifBlank { k.id }}: " + if (out != null) "out for now" else "answering"
        }
        val chapter = ProgressChapter.build(ProgressChapter.Input(
            c, v, journal, since, KeeperCalibration.read(journal, c.bar), WarnLine.read(v, day(now), c.warnAt), providers,
        ))
        val path = GuideBook.path(c.deck)
        val book = ProgressChapter.into(GuideBook.read(ai.files.read(path)), chapter, c.name)
        ai.files.write(path, GuideBook.write(book))
        if (!cycleEnds) return
        val top = journal.maxOfOrNull { it.n } ?: 0
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.CYCLE_BEGAN, cycle = v.cycle + 1, drafts = listOf(top.toString())) }
    }

    private suspend fun tick(c: Campaign, v: CampaignView) {
        val began = log(c.id).lastOrNull { it.kind == CampaignKinds.CYCLE_BEGAN }?.at ?: log(c.id).firstOrNull()?.at ?: 0L
        if (System.currentTimeMillis() - began >= c.cycleHours * 3_600_000L) writeProgress(c, cycleEnds = true)
        // Drafts waiting for the advisor are tried again: only a keeper or the person ever settles one.
        swarms.drafts(c.id).filter { it.state == DraftState.AWAITING_KEEPER || it.state == DraftState.WAITING }.take(4).forEach { swarms.judge(c.id, it.id) }
        val hour = Instant.now().atZone(ZoneId.systemDefault()).hour
        if (c.quiet?.quiet(hour) == true) return
        val running = swarms.units.values.count { it.campaign == c.id }
        val lanes = c.lanes.perConnection * maxOf(1, ai.prefs.connections.size)
        if (running >= lanes) return
        val waiting = Backlog.waiting(swarms.drafts(c.id))
        if (!Backlog.writingAllowed(waiting, c)) return
        // In this slice a campaign's only unit kind is study-line; the gap board chooses from X.4 on.
        val next = v.queued.firstOrNull() ?: queue(c)
        launchUnit(c, next)
    }

    private fun queue(c: Campaign): UnitView {
        val unit = "u" + System.currentTimeMillis()
        val e = append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_QUEUED, unit = unit, unitKind = STUDY_LINE, draft = unit) }
        return UnitView(e.unit, e.unitKind, state = UnitView.QUEUED, draft = unit)
    }

    private fun launchUnit(c: Campaign, u: UnitView) {
        val now = System.currentTimeMillis()
        outUntil.entries.removeIf { it.value <= now }
        val conns = ai.prefs.connections.map { Failover.Conn(it.id, it.provider, it.model) }
        val order = c.failover["worker"].orEmpty().ifEmpty { defaultOrder() }
        val choice = Failover.choose(order, conns, outUntil.keys, blind = false)
        if (choice !is Failover.Choice.On) return
        val connection = ai.prefs.connections.first { it.id == choice.conn.id }.let { if (choice.step.model.isNotBlank()) it.copy(model = choice.step.model) else it }
        // Marked running at once, so the next tick does not start it twice.
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind, connection = connection.id, provider = connection.provider, model = connection.model) }
        work.launch { runOne(c, u, connection) }
    }

    private suspend fun runOne(c: Campaign, u: UnitView, connection: AiConnection) {
        val carried = swarms.draft(c.id, u.draft.ifBlank { u.unit })?.takeIf { it.state == DraftState.OPEN }
        val handed = u.handovers > 0 || carried != null
        val base = swarms.studyLineBrief("")
        val brief = if (handed) Handover.brief(base, listOfNotNull(carried), "Check each line you write with playbook_check.", "another connection", "the connection it was on was out") else base
        val r = try {
            swarms.runUnit(c.id, c.deck, u.draft.ifBlank { u.unit }, brief, connection, carried) { crew, task ->
                append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind, connection = connection.id, crew = crew, task = task) }
            }
        } catch (e: CancellationException) {
            throw e
        } catch (t: Throwable) {
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, why = "failed: ${t.message}") }
            return
        }
        spent(c, connection, r)
        val out = outOf(r.failure)
        if (out != null) {
            // The unit moves, not the task: its crew is already cancelled; its draft goes on, under a handover brief.
            outUntil[connection.id] = System.currentTimeMillis() + Failover.PATIENCE_MS
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.HANDOVER, unit = u.unit, connection = connection.id, why = out.words) }
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, drafts = listOfNotNull(r.draft?.id), why = out.words) }
            return
        }
        val d = r.draft
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, drafts = listOfNotNull(d?.id), why = r.state?.name?.lowercase().orEmpty()) }
        if (d == null || d.ops.isEmpty()) {
            d?.let { swarms.saveDraft(it.copy(state = DraftState.UNDONE)) }
            return
        }
        swarms.saveDraft(d.copy(state = DraftState.WAITING))
        swarms.judge(c.id, d.id)
    }

    /** What a unit's model rounds cost, logged for the warning line: priced at list, said as unpriced when it cannot be. */
    private fun spent(c: Campaign, connection: AiConnection, r: Swarms.UnitResult) {
        val plan = Spend.isPlan(connection.provider)
        val price = Prices.of(connection.provider, connection.model)
        val dollars = when {
            plan -> null
            r.spent.costUsd != null -> r.spent.costUsd
            price != null && !r.unpriced -> Prices.cost(price, r.spent)
            else -> null
        }
        val now = System.currentTimeMillis()
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.SPENT, unit = "", connection = connection.id, provider = connection.provider, model = connection.model, dollars = dollars, plan = plan) }
        val reading = WarnLine.read(view(c.id), day(now), c.warnAt)
        if (WarnLine.notify(reading, view(c.id))) {
            append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.WARNED, why = WarnLine.words(reading)) }
        }
    }

    /** The day of [at] on this desk. */
    fun day(at: Long): String = LocalDate.ofInstant(Instant.ofEpochMilli(at), ZoneId.systemDefault()).toString()

    /** Today's spend against [c]'s line, in words. */
    fun today(c: Campaign): String = WarnLine.words(WarnLine.read(view(c.id), day(System.currentTimeMillis()), c.warnAt))

    companion object {
        const val STUDY_LINE = "study-line"
        const val TICK_MS = 30_000L

        /** A failure's words read as a connection out (§9), or null: an ordinary failure ends the unit. */
        fun outOf(failure: String): Failover.Out? {
            val f = failure.lowercase()
            return when {
                f.isBlank() -> null
                listOf("401", "403", "invalid api key", "invalid x-api-key", "authentication", "no key saved").any { it in f } -> Failover.Out.KEY
                listOf("rate limit", "429", "overloaded", "usage limit", "quota", "529").any { it in f } -> Failover.Out.LIMIT
                listOf("budget", "spent").any { it in f } -> Failover.Out.SPENT
                else -> null
            }
        }
    }
}

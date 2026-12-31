package com.kaiharimoto.neue.ai.swarm

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.swarm.Backlog
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignDecisions
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignFold
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignView
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.Rests
import com.kaiharimoto.mastertool.core.ai.swarm.Handover
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmRestore
import com.kaiharimoto.mastertool.core.ai.swarm.UnitView
import com.kaiharimoto.mastertool.core.ai.swarm.WarnLine
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.ai.swarm.measure.ThreeWay
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.GapBoard
import com.kaiharimoto.mastertool.core.ai.swarm.ProgressChapter
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.neue.platform.DiagnosticLog
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.supervisorScope
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import androidx.compose.runtime.mutableStateOf
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.platform.KeepAwake
import com.kaiharimoto.neue.platform.LoginStart
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.delay
import kotlinx.coroutines.job
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch

/**
 * Heavy Swarm's campaigns on this desk (Phase X, `X.md` §6, §9, §11): each a loop that keeps its lanes full of units,
 * moves a unit to the next step of its failover order when a connection is out, holds writing units back while the
 * advisor's backlog is full, logs what each unit spent and warns once a day past the line — and never stops on it. Every
 * file is the desk's own; the campaign, its log and the journal are backed up by name (`SwarmPaths.backedUp`).
 */
class SwarmCampaigns(private val swarms: Swarms, private val ai: AiState) {
    private val work = Background.scope("Heavy Swarm's campaigns", Dispatchers.Default)

    /**
     * The OS's own calls (keep awake, start at login), one at a time and in the order asked (the independent review): a
     * quick off and on can never have a release land after the hold that followed it.
     */
    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    private val osCalls = Dispatchers.IO.limitedParallelism(1)
    private val loops = ConcurrentHashMap<String, Job>()
    private val fileLock = Any()

    /** Connections out, to when they may be tried again. */
    private val outUntil = ConcurrentHashMap<String, OutFor>()

    /** A connection that is out: until when, and why. */
    private class OutFor(val until: Long, val why: Failover.Out)

    /** Those out now: one whose time is over may be asked again, by a unit or the planner (B486). */
    private fun outNow(): Set<String> {
        val now = System.currentTimeMillis()
        outUntil.entries.removeIf { it.value.until <= now }
        return outUntil.keys
    }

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
        // The next number from the last append's when the file is as that append left it (the independent review): the
        // whole log is read again only when something else wrote it (a restore, another build).
        val f = file(SwarmPaths.log(id))
        val next = tails[id]?.takeIf { it.first == f.length() }?.second ?: CampaignLog.next(log(id))
        val made = e(next)
        // One line each, its words capped: a model's failure or a long reason never grows the log past reading.
        val entry = made.copy(why = CampaignDecisions.why(made.why).takeIf { made.why.length > CampaignDecisions.WHY_CHARS || '\n' in made.why } ?: made.why)
        SwarmFiles.append(f, CampaignLog.line(entry))
        // A campaign's pause or stop says why in the app's log too (2026-12): its reason, never a word of the work.
        if (entry.kind == CampaignKinds.PAUSED || entry.kind == CampaignKinds.STOPPED) {
            DiagnosticLog.event("heavy-swarm campaign $id ${if (entry.kind == CampaignKinds.PAUSED) "paused" else "stopped"}: ${entry.why.ifBlank { "by the person" }}")
        }
        tails[id] = f.length() to (entry.n + 1)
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
    fun start(deck: String, web: String, name: String, decides: List<RouteStep>? = null, writes: List<RouteStep>? = null): Campaign {
        swarms.found(deck)
        all().firstOrNull { it.deck == deck && view(it.id).state != Campaign.STOPPED }?.let { return it }
        val now = System.currentTimeMillis()
        // The orders the person set on the start card (the provider mix): who decides (the planner and the advisor) and who
        // writes (the units); empty, today's default — the panel's first, then the rest.
        val c = Campaign(
            id = "c" + now, name = name.ifBlank { "Campaign" }, deck = deck, web = web, made = now, desk = deskId,
            profile = swarms.unitProfile(deck),
            failover = mapOf("worker" to (writes?.takeIf { it.isNotEmpty() } ?: defaultOrder()), "keeper" to (decides?.takeIf { it.isNotEmpty() } ?: defaultOrder())),
            ordersSet = decides?.isNotEmpty() == true,
        ).sanitised()
        save(c)
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.MADE, why = c.startWords) }
        run(c.id)
        return c
    }

    fun pause(id: String) {
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.PAUSED) }
        awake()
        swarms.judgeHandWaiting()
    }

    fun resume(id: String) {
        // Gone on with here, it is this desk's from now: never paused again at launch for being another's (the X.1–X.3 review).
        val c = campaign(id)
        c?.takeIf { it.desk != deskId }?.let { save(it.copy(desk = deskId)) }
        // Its deck may have been deleted and put back since the app opened: what is studied there is judged again.
        c?.let { swarms.found(it.deck) }
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.RESUMED) }
        run(id)
        awake()
    }

    /**
     * Stopped for good: its loop cancelled, and with it every unit, judge and three-way it started — they are the loop's
     * children — each unit's crew cancelled as it goes.
     */
    fun stop(id: String, why: String = "") {
        append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.STOPPED, why = why) }
        loops.remove(id)?.cancel()
        swarms.units.filterValues { it.campaign == id }.keys.forEach { ai.crews.stop(it) }
        awake()
        // What it had decided and not written down whole is nobody's to look at after this (B481).
        swarms.judgeHandWaiting()
    }

    /**
     * The deck [deck] is out of the library, whoever deleted it (B1320): its campaign is stopped for good, and so is a unit started
     * by hand there; what waited for an advisor asks none. Returns once their loops have ended, for what is kept for the deck to go
     * next, or after a moment where one will not.
     */
    suspend fun deckGone(deck: String) = withContext(Dispatchers.IO) {
        swarms.lost(deck)
        val its = all().filter { it.deck == deck && view(it.id).state != Campaign.STOPPED }.map { it.id }
        val ending = its.mapNotNull { loops[it] }
        its.forEach { stop(it, DECK_GONE) }
        swarms.units.filterValues { it.deck == deck }.keys.forEach { ai.crews.stop(it) }
        withTimeoutOrNull(5_000) { ending.joinAll() }
        swarms.dropWaiting(deck)
    }

    /**
     * Heavy Swarm or Ai switched off (the X.2 review): every loop and its units cancelled — the campaigns keep their state,
     * and run again only when the switch is on and the app is opened — the desk let sleep, and the start at login taken out.
     */
    fun switchedOff() {
        if (loops.isNotEmpty()) DiagnosticLog.event("heavy-swarm switched off: ${loops.size} campaign loop(s) stopped, their state kept")
        // A declared gate series stops with the switch (§17): it writes nothing after.
        ai.h.playbookSeries.stopDeclared()
        // One at a time, off the list and cancelled: one that begins meanwhile is never let go of uncancelled.
        loops.keys.forEach { loops.remove(it)?.cancel() }
        swarms.units.keys.forEach { ai.crews.stop(it) }
        awakeWhy = null
        awakeAsked.set(false)
        // Switched on again, the campaigns left running are taken up as at launch.
        restored.set(false)
        // The OS's own calls (PowerShell on Windows waits for its word) never on the frame thread (the off-path review); the
        // login entry and its switch go together, so the switch never says on while the entry is gone.
        work.launch(osCalls) {
            computer.release()
            if (ai.prefs.swarmLoginStart && LoginStart.set(false) == null) {
                withContext(Dispatchers.Main) { ai.h.neue.update { it.copy(ai = it.ai.copy(swarmLoginStart = false)) } }
            }
        }
    }

    /** The person's "Start when you log in": the OS's entry set off the frame thread, the switch saved when it took. */
    fun setLoginStart(on: Boolean, said: (String) -> Unit) {
        work.launch(osCalls) {
            val why = LoginStart.set(on)
            withContext(Dispatchers.Main) {
                if (why == null) ai.h.neue.update { it.copy(ai = it.ai.copy(swarmLoginStart = on)) } else said(why)
            }
        }
    }

    /** Why the desk could not be held awake, said in Settings; null when it is, or when it was not asked. */
    var awakeWhy by mutableStateOf<String?>(null)
        private set

    /** This desk's id (`swarm/desk-id`): what a campaign's `desk` is checked against at launch. */
    val deskId: String by lazy { SwarmFiles.deskId(ai.files.root) }

    /** This desk's connections, the panel's first: the default order for every role until the person sets one. */
    internal fun defaultOrder(): List<RouteStep> {
        val first = ai.prefs.connection
        return (listOfNotNull(first) + ai.prefs.connections.filter { it.id != first?.id }).map { RouteStep(it.id) }
    }

    // ---- at launch (§11) -------------------------------------------------------------------------------------------

    /**
     * Each unit the log of [id] leaves running and not at work here queued again with its saved draft as its loop is begun: at
     * launch, and as a campaign that was paused when the app ended is gone on with (B487). [run]'s alone.
     */
    private fun queueAgain(id: String) {
        val atWork = swarms.units.values.flatMap { listOf(it.unit, it.conversation) }.toSet()
        CampaignDecisions.requeue(view(id).running, atWork).forEach { u ->
            if (u.kind != SwarmScheduler.CHECK) {
                // What it spent died with the app: said, never guessed.
                append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.SPENT, connection = u.connection, why = "unpriced: the unit ended with the app") }
            }
            append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, why = "the app restarted") }
        }
    }

    /**
     * Each RUNNING campaign taken up at launch (`X.md` §9, §11) — **once a run of the app, by one instance of it**: the
     * first call holds `swarm/desk.lock` for the process's life, and a second app open on this desk runs no campaign. A
     * campaign made on another desk is paused for the person; each unit the log leaves running and not at work here is
     * queued again with its saved draft — never run twice. A unit's crew is never resumed (`Crews.resume` takes a task up in a
     * stored conversation's mode, which a unit's crew has none of): its work goes on as a new crew from its draft and the
     * handover brief.
     */
    fun restore() {
        if (!ai.prefs.heavySwarm || !ai.prefs.enabled || !ai.crews.here) return
        if (!restored.compareAndSet(false, true)) return
        val holds = lockDesk()
        if (!holds) {
            awakeWhy = SECOND
            DiagnosticLog.note("heavy-swarm", "another copy of the app holds this desk's campaigns: none is run here")
        }
        all().forEach { c ->
            val v = view(c.id)
            val made = c.desk.takeIf { it != LEGACY_DESK }.orEmpty()
            when (CampaignDecisions.atLaunch(v.state, made, deskId, holds)) {
                CampaignDecisions.AtLaunch.LEAVE -> {}
                CampaignDecisions.AtLaunch.PAUSE -> append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.PAUSED, why = "made on another desk: press Go on to run it here") }
                CampaignDecisions.AtLaunch.RUN -> {
                    run(c.id)
                }
            }
        }
        // Drafts of units started by hand that were left waiting are judged again here too (the on-path review), and a Keep that
        // landed in a campaign that does not run is written down.
        if (holds) swarms.judgeHandWaiting()
    }

    private val restored = AtomicBoolean(false)

    /** This process's hold on the desk's campaigns: a lock file, kept for the app's life. False when another holds it. */
    private fun lockDesk(): Boolean = SwarmFiles.lockDesk(file("${SwarmPaths.ROOT}/desk.lock"))

    /** Whether this process may run campaigns: it holds the desk's lock (taken at launch, or now). */
    private fun holdsDesk(): Boolean = lockDesk()

    // ---- the loop -------------------------------------------------------------------------------------------------

    /** Each log's length after this process's last append, and the number the next entry takes. */
    private val tails = HashMap<String, Pair<Long, Int>>()

    /** A unit's id, unique however many are queued in one millisecond (the independent review). */
    private fun newUnit(): String = "u" + System.currentTimeMillis() + "-" + java.util.UUID.randomUUID().toString().take(8)

    private fun run(id: String) {
        if (loops[id]?.isActive == true) return
        if (!holdsDesk()) {
            awakeWhy = SECOND
            return
        }
        // Looked at and begun as one: a phone's Go on and the desk's at once begin one loop, never two.
        loops.compute(id) { _, was ->
            was?.takeIf { it.isActive } ?: run {
                swarms.moment(Swarms.Moment.LOOP_BEGINS)
                // Inside the claim, by whoever won it: of two Go ons at once one queues again what was cut off (B487).
                queueAgain(id)
                work.launch { loop(id) }
            }
        }
        awake()
    }

    /** Hold the desk awake while any campaign runs, if the person asked (§11); let go when none does. Why not, said. */
    private fun awake() {
        // Looked at and done as one, off the caller's thread (Windows waits up to 20 s for its word) and in order with every other:
        // one that saw none run never lets go behind one that began meanwhile.
        work.launch(osCalls) {
            // A paused campaign's loop waits, and holds nothing (the independent review): only a running one keeps the desk up.
            val running = loops.filterValues { it.isActive }.keys.any { runCatching { view(it).state == Campaign.RUNNING }.getOrDefault(false) }
            if (running && ai.prefs.swarmKeepAwake) {
                // Asked once a run of the app: a failure is said, not tried again on every Start (the X.1–X.3 review). Turning the
                // switch off and on asks again.
                if (!computer.held && awakeAsked.compareAndSet(false, true)) awakeWhy = computer.hold()
            } else if (!running) {
                swarms.moment(Swarms.Moment.NONE_RUNS)
                // Held before, a later run asks again.
                if (computer.held) awakeAsked.set(false)
                computer.release()
            }
        }
    }

    private val awakeAsked = AtomicBoolean(false)

    /** What holds the computer awake: [KeepAwake], or a test's own. */
    internal interface Computer {
        val held: Boolean
        fun hold(): String?
        fun release()
    }

    internal var computer: Computer = object : Computer {
        override val held get() = KeepAwake.held
        override fun hold() = KeepAwake.hold()
        override fun release() = KeepAwake.release()
    }

    /** The loop of campaign [id] on the list, for a test. */
    internal fun loopOf(id: String): Job? = loops[id]

    /** The person turned "Keep the computer awake" on or off: asked again on, let go off. */
    fun keepAwakeChanged(on: Boolean) {
        awakeAsked.set(false)
        if (on) awake() else {
            work.launch(osCalls) { computer.release() }
            awakeWhy = null
        }
    }

    /**
     * A campaign's loop: every unit, judge and three-way it starts is its child, so Stop or a switch off ends them with it.
     * Each step reads both switches; a step that fails is logged and the loop backs off, doubling to an hour, never ending.
     */
    private suspend fun loop(id: String) {
        try {
            // A supervisor (the X.1–X.3 review): one unit's throw never cancels its siblings or ends the loop; each child's
            // failure is caught and logged by [child].
            supervisorScope {
                var failures = 0
                // not ambient: off the frame thread: a Heavy Swarm campaign's own work loop, its waits the campaign's
                while (true) {
                    val c = campaign(id) ?: break
                    val v = view(id)
                    if (CampaignDecisions.ends(v.state, ai.prefs.heavySwarm, ai.prefs.enabled)) break
                    if (CampaignDecisions.mayStep(v.state, ai.prefs.heavySwarm, ai.prefs.enabled)) {
                        try {
                            tick(this, c, v)
                            failures = 0
                        } catch (e: CancellationException) {
                            throw e
                        } catch (t: Throwable) {
                            failures++
                            DiagnosticLog.note("heavy-swarm", "a step of ${c.id} failed: ${DiagnosticLog.fault(t)}")
                            append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.FAILED, why = CampaignDecisions.why(t.message ?: t::class.simpleName)) }
                        }
                    }
                    delay(CampaignDecisions.backoffMs(failures, TICK_MS))
                }
                // Ended (stopped, or a switch off): what it started ends with it.
                coroutineContext.cancelChildren()
            }
        } finally {
            swarms.moment(Swarms.Moment.LOOP_LEAVES)
            // Itself alone: switched off and on again before it had ended, another stands in its place.
            loops.remove(id, currentCoroutineContext().job)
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
            val out = outUntil[k.id]?.takeIf { it.until > now }
            "${k.model.ifBlank { k.provider }} on ${k.label.ifBlank { k.id }}: " + when {
                out != null -> "out for now: ${out.why.words}"
                busySince.containsKey(k.id) -> "busy: asked again in turn"
                else -> "answering"
            }
        }
        val chapter = ProgressChapter.build(ProgressChapter.Input(
            c, v, journal, since, swarms.classReadings(c.id), WarnLine.read(v, day(now), c.warnAt), providers,
            log = log, written = WRITTEN.format(Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault())),
        ))
        SwarmFiles.intoBook(ai, c.deck, c.name, "the progress chapter") { b -> ProgressChapter.into(b, chapter, c.name) }
        if (!cycleEnds) return
        val top = journal.maxOfOrNull { it.n } ?: 0
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.CYCLE_BEGAN, cycle = v.cycle + 1, drafts = listOf(top.toString())) }
    }

    /** The scheduler (X.4): parts, ratings, the planner and the allocation. */
    private val scheduler by lazy { SwarmScheduler(swarms, ai) }

    /** Each campaign's parts and ratings as its cycle last read them. */
    private val cycleRead = ConcurrentHashMap<String, Pair<List<Part>, Map<String, Rating>>>()

    /**
     * A cycle (§7.6): the code-only re-check (§12), the parts and their ratings, the planner once, the regional view and the
     * progress chapter; then the lanes are filled by the allocation until the cycle's end.
     */
    private suspend fun cycle(c: Campaign) {
        val v = view(c.id)
        val now = System.currentTimeMillis()
        val rechecked = runCatching { scheduler.recheck(c) }.getOrDefault(0)
        if (rechecked > 0) append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.BOARD, why = "re-checked $rechecked stale lines (not a sleep)", cycle = v.cycle + 1) }
        val before = cycleRead[c.id]?.first.orEmpty()
        val parts = scheduler.parts(c)
        Parts.changes(before, parts).takeIf { before.isNotEmpty() }?.forEach { w -> append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.PARTS, why = w, cycle = v.cycle + 1) } }
        var ratings = scheduler.rate(c, parts)
        val board = GapBoard.compute(parts, ratings, emptyList())
        // The planner on the first step of the keeper's order that answers: the strongest route the campaign has.
        val conns = ai.prefs.connections.map { Failover.Conn(it.id, it.provider, it.model) }
        // Once a cycle, remembered in the log, so a restart does not ask the planner again (the X.4 review).
        val planned = log(c.id).any { it.kind == CampaignKinds.PLANNED && it.cycle == v.cycle + 1 }
        val tried = HashSet<String>()
        // Nobody is paid to plan what no unit would write.
        val every = scheduler.resting(c, parts).second
        if (!planned && every) append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.BOARD, why = Rests.NO_PLAN, cycle = v.cycle + 1) }
        while (!planned && !every) {
            val step = Failover.choose(c.failover["keeper"].orEmpty().ifEmpty { defaultOrder() }, conns, outNow() + tried, blind = false) as? Failover.Choice.On
            if (step == null) {
                append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.BOARD, why = "no plan this cycle: no connection that decides can be asked now", cycle = v.cycle + 1) }
                break
            }
            // The step's own model when it pins one (the provider mix): the order says which model decides, not only where.
            val planner = ai.prefs.connections.firstOrNull { it.id == step.conn.id }?.let { cn -> if (step.step.model.isNotBlank()) cn.copy(model = step.step.model) else cn } ?: break
            var why = ""
            val admission = runCatching { scheduler.plan(c, parts, ratings, board, planner, { u, measured -> spentOn(c.id, planner, u, !measured, "the planner") }) { why = it } }.getOrNull()
            currentCoroutineContext().ensureActive()
            if (admission != null) {
                if (admission.estimates.isNotEmpty()) ratings = scheduler.rate(c, parts, admission.estimates.associate { it.part to (it.value to it.why) })
                break
            }
            // It could not be asked there: said, out for everybody where its account or its key is why, and the next is asked (B486).
            CampaignDecisions.outage(CampaignDecisions.ended(why, false, null, System.currentTimeMillis()))?.let { outUntil[planner.id] = OutFor(System.currentTimeMillis() + Failover.PATIENCE_MS, it) }
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.BOARD, connection = planner.id, why = CampaignDecisions.why("the planner could not be asked: ${why.ifBlank { "no reason was given" }}"), cycle = v.cycle + 1) }
            tried += planner.id
            if (!goesOn(c.id)) break
        }
        parts.forEach { p -> ratings[p.id]?.let { r -> append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.RATED, part = p.id, why = "${r.kind} ${r.low}–${r.high}", cycle = v.cycle + 1) } } }
        cycleRead[c.id] = parts to ratings
        runCatching { scheduler.regional(c, parts, ratings) }
        // Measurement (§14): a gate declared before its series plays; the weekly sealed exam, which chooses no work.
        runCatching { measures.gate(c) }
        writeProgress(c, cycleEnds = true)
    }

    /** The open cycle's parts and ratings, read again after a restart: no planner, no re-check, no new cycle. */
    private suspend fun resumeCycle(c: Campaign) {
        val parts = scheduler.parts(c)
        cycleRead[c.id] = parts to scheduler.rate(c, parts)
    }

    /** Whether [c]'s quiet hours hold now: no model is asked in them (§7.9) — not a unit, the advisor or the planner. */
    private fun quiet(c: Campaign): Boolean = c.quiet?.quiet(Instant.now().atZone(ZoneId.systemDefault()).hour) == true

    /** Enough of [c]'s drafts wait for the person to say so, or no longer ([ForReview]): a line of its log, and one quiet note; it goes on all the same. */
    private fun reviewTurn(c: Campaign) {
        val held = ForReview.held(swarms.draftsOf(c.id))
        val turn = ForReview.turn(log(c.id), held) ?: return
        val words = ForReview.words(Campaign.RUNNING, held)
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), turn, why = words) }
        DiagnosticLog.event("heavy-swarm campaign ${c.id}" + if (words.isEmpty()) ": fewer than ${ForReview.MOST} drafts wait for review" else ": $held drafts to review")
        if (words.isNotEmpty()) ai.h.neue.note = Note("${c.name}. $words. It goes on meanwhile.")
    }

    /** The gate ledger and the sealed exam (X.5). */
    internal val measures by lazy { SwarmMeasures(swarms, ai) }

    /** Whether [id] may begin something new now: read again after every wait. */
    private fun goesOn(id: String): Boolean = CampaignDecisions.mayStep(view(id).state, ai.prefs.heavySwarm, ai.prefs.enabled)

    internal suspend fun tick(scope: CoroutineScope, c: Campaign, v: CampaignView) {
        // Quiet hours first (the X.4 review): no model is asked in them — not a unit, the advisor or the planner.
        if (quiet(c)) return
        // Nothing is rated, checked or paid for by cards that are not there: every checked line would read as stale, its part's
        // rating stay low after, and what was written wait all the same.
        if (swarms.noCards()) return
        reviewTurn(c)
        val began = log(c.id).lastOrNull { it.kind == CampaignKinds.CYCLE_BEGAN }?.at
        if (began == null || System.currentTimeMillis() - began >= c.cycleHours * 3_600_000L) cycle(c)
        // After a restart the open cycle is taken up as it was (the X.4 review): its parts and ratings read again, and nothing
        // it already did — the planner, a new `cycle-began`, the re-check — is done again.
        else if (cycleRead[c.id] == null) resumeCycle(c)
        // Drafts waiting for the advisor are tried again: only a keeper or the person ever settles one.
        // Only once what each waited on has changed (the X.1–X.3 review): a waiting draft is never re-judged every tick.
        swarms.draftsOf(c.id).filter { it.state == DraftState.AWAITING_KEEPER || it.state == DraftState.WAITING }.filter { swarms.readyAgain(it) }.take(4).forEach {
            if (!goesOn(c.id)) return
            swarms.judge(c.id, it.id)
        }
        // Paused while the planner or the advisor was asked, which takes minutes: nothing new starts (B484).
        if (!goesOn(c.id)) return
        // Lanes are the desk's, shared by every campaign on it: units at work here, of any campaign, and their checks.
        val others = all()
        var running = swarms.units.size + others.sumOf { o -> view(o.id).running.count { it.kind == SwarmScheduler.CHECK } }
        val lanes = c.lanes.perConnection * maxOf(1, ai.prefs.connections.size)
        if (running >= lanes) return
        val waiting = Backlog.waiting(swarms.draftsOf(c.id))
        // Past the advisor's backlog only units that need no model start (§5.4); while the sealed exam is due or sitting,
        // the deck's writers drain first (§14.2).
        val sitting = runCatching { measures.exam(c) }.getOrDefault(false)
        // A sitting the person started by hand on this deck holds the swarm's writing too: the exam reads what it would write.
        val writing = Backlog.writingAllowed(waiting, c) && !sitting && !swarms.sitting(c.deck)
        val (parts, ratings) = cycleRead[c.id] ?: return
        // The seminar first (§16): while any part of it is unread, a seminar-read unit goes ahead of the allocation.
        if (writing && v.queued.none { it.kind == SwarmScheduler.SEMINAR_READ }) {
            scheduler.nextSeminarPart(c)?.let { (target, _) ->
                val unit = newUnit()
                append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_QUEUED, unit = unit, unitKind = SwarmScheduler.SEMINAR_READ, part = Parts.PLAN, target = target, why = "the seminar is read first", draft = unit) }
                if (launchUnit(scope, c, view(c.id).queued.first { it.unit == unit })) running++
            }
        }
        // Units queued before (a restart, a handover) go first, as lanes allow. One that waits for a connection that is out takes
        // none, or four of them would hold every lane from what another connection can do (B1404).
        val stuck = ArrayList<UnitView>()
        for (queued in view(c.id).queued) {
            if (running >= lanes) return
            if (!writing && queued.kind != SwarmScheduler.CHECK) continue
            if (launchUnit(scope, c, queued)) running++ else stuck += queued
        }
        if (!goesOn(c.id)) return
        val conns = ai.prefs.connections.map { Failover.Conn(it.id, it.provider, it.model) }
        val begins = Failover.choose(workers(c), conns, outNow(), blind = false, allows = { k -> allows(c, k) }) is Failover.Choice.On
        val left = view(c.id).queued.map { it.unit }.toSet()
        val waits = stuck.filter { it.unit in left }
        sayWaits(c, waits, begins)
        if (running >= lanes) return
        // Every free lane chosen at once (the X.4 review), its shares counted across the cycle; re-read as each unit ends.
        val said = runCatching { scheduler.saidLines(c) }.getOrDefault(0)
        val marks = Steer.marks(log(c.id))
        val (resting, again) = scheduler.restTurn(c, parts)
        val free = (lanes - running).let { if (again > 0) minOf(it, again) else it }
        // Nothing is queued that nobody can begin, nor for a part [MOST_WAIT] of whose units wait already: it would pile up a step at a time.
        val full = waits.groupingBy { it.part }.eachCount().filterValues { it >= MOST_WAIT }.keys
        for (ch in scheduler.choose(c, parts, ratings, free, writing && begins, cycleLanes = lanes, saidLines = said, resting = resting + full)) {
            if (running >= lanes) break
            val part = parts.firstOrNull { it.id == ch.part }
            val mark = marks.lastOrNull { it.target == ch.part }?.mark
            if (ch.unitKind == SwarmScheduler.MATCHUP_STUDY && ThreeWay.wanted(mark, part?.weight, heldBySingle = false) && running + 3 <= lanes) {
                running += launchThree(scope, c, queue(c, ch), part)
            } else if (launchUnit(scope, c, queue(c, ch))) {
                running++
            }
        }
    }

    /** What a steer mark may name in [c] (§10.3): its parts as the cycle last read them, else read now. */
    fun targets(c: Campaign): List<SwarmFeed.Target> =
        (cycleRead[c.id]?.first ?: runCatching { scheduler.parts(c) }.getOrDefault(emptyList())).map { SwarmFeed.Target(it.id, it.words) }

    private fun queue(c: Campaign, ch: Allocation.Choice): UnitView {
        val unit = newUnit()
        val e = append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_QUEUED, unit = unit, unitKind = ch.unitKind, part = ch.part, why = ch.why, draft = unit) }
        return UnitView(e.unit, e.unitKind, e.part, state = UnitView.QUEUED, draft = unit)
    }

    /** [u] begun on the first connection of the order that may do it now. Whether it was; one that was not stays queued, or is given up. */
    private fun launchUnit(scope: CoroutineScope, c: Campaign, u: UnitView): Boolean {
        // Counted before anything is looked at: Ai turned off from here on is found (B1407).
        val since = ai.crews.stops.get()
        if (!goesOn(c.id)) return false
        val now = System.currentTimeMillis()
        if (u.kind == SwarmScheduler.CHECK) {
            append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind) }
            child(scope, c.id) { runCheck(c, u) }
            return true
        }
        val conns = ai.prefs.connections.map { Failover.Conn(it.id, it.provider, it.model) }
        val order = workers(c)
        // One that refused this very unit is not asked for it again while another of the order may do it, though that one be out for
        // a while: the unit waits for it (B1404).
        val no = refusedBy(c, u.unit)
        val out = if (anotherMay(c, no)) outNow() + no else outNow()
        val choice = Failover.choose(order, conns, out, blind = false, allows = { k -> allows(c, k) })
        if (choice !is Failover.Choice.On) {
            giveUp(c, u, no)
            return false
        }
        val connection = ai.prefs.connections.first { it.id == choice.conn.id }.let { if (choice.step.model.isNotBlank()) it.copy(model = choice.step.model) else it }
        // Marked running at once, so the next tick does not start it twice.
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind, connection = connection.id, provider = connection.provider, model = connection.model) }
        child(scope, c.id) { runOne(c, u, connection, pin = choice.step.model, since) }
        return true
    }

    /** The order [c]'s units are begun on. */
    private fun workers(c: Campaign): List<RouteStep> = c.failover["worker"].orEmpty().ifEmpty { defaultOrder() }

    /** [id] as the person knows it. */
    private fun named(id: String): String = ai.prefs.connections.firstOrNull { it.id == id }?.let { it.label.ifBlank { it.model } } ?: id

    /** Those of [c]'s order beside [no] that may do a unit's work and are out now, by id, and why; null where one of them is not out. */
    private fun outBeside(c: Campaign, no: Set<String>): List<Pair<String, Failover.Out>>? {
        val now = outNow()
        return workers(c).map { it.connection }.distinct().filter { it !in no && allows(c, Failover.Conn(it, "", "")) }
            .map { it to (outUntil[it]?.takeIf { _ -> it in now }?.why ?: return null) }
    }

    /**
     * [u], which [no] have refused, ends where every other connection is out until the person sees to it (a key, an empty account):
     * it would wait for good. What it wrote so far goes to the advisor (B1404).
     */
    private fun giveUp(c: Campaign, u: UnitView, no: Set<String>) {
        if (no.isEmpty()) return
        val out = outBeside(c, no)?.takeIf { l -> l.isNotEmpty() && l.all { (_, why) -> why.lasts } } ?: return
        val d = swarms.draft(c.id, u.draft.ifBlank { u.unit })?.takeIf { it.state == DraftState.OPEN }
        d?.let { swarms.saveDraft(it.copy(state = if (it.ops.isEmpty()) DraftState.UNDONE else DraftState.WAITING)) }
        val why = Failover.nobody(no.map(::named), out.map { (id, w) -> named(id) to w })
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, unitKind = u.kind, part = u.part, drafts = listOfNotNull(d?.id), why = why, hours = 0.0, gain = 0.0) }
    }

    /**
     * Which connections [stuck] units wait for, or every new one does where none [begins], and why: said in the log once a cycle,
     * and to the person where waiting alone brings none of them back ([Failover.stands]).
     */
    private fun sayWaits(c: Campaign, stuck: List<UnitView>, begins: Boolean) {
        val waits = stuck.flatMap { u -> outBeside(c, refusedBy(c, u.unit)).orEmpty() } + if (begins) emptyList() else outBeside(c, emptySet()).orEmpty()
        val out = workers(c).mapNotNull { s -> waits.firstOrNull { it.first == s.connection } }.distinct()
        if (out.isEmpty()) return
        val by = out.map { (id, w) -> named(id) to w }
        val why = Failover.waits(by)
        val since = log(c.id).lastOrNull { it.kind == CampaignKinds.CYCLE_BEGAN || it.kind == CampaignKinds.RESUMED }?.n ?: 0
        if (log(c.id).any { it.n > since && it.kind == CampaignKinds.BOARD && it.why == why }) return
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.BOARD, why = why, cycle = view(c.id).cycle) }
        if (!begins && Failover.stands(out.map { it.second })) ai.h.neue.note = Note(Failover.standsNote(c.name, by))
    }

    /** [body] as a child of the loop's [scope]: its failure caught and logged, never its siblings' or the loop's end. */
    private fun child(scope: CoroutineScope, campaign: String, body: suspend CoroutineScope.() -> Unit) {
        scope.supervisedChild({ t ->
            DiagnosticLog.note("heavy-swarm", "a unit of $campaign failed: ${DiagnosticLog.fault(t)}")
            runCatching { append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.FAILED, why = CampaignDecisions.why(t.message ?: t::class.simpleName)) } }
        }, body)
    }

    /**
     * Whether a unit may run on [k] (§9): its connection's own ceiling (`AiConnection.ceiling`) must allow what a unit writes —
     * its playbook drafts — under the unit's profile; a connection limited below that is passed over, never asked.
     */
    private fun allows(c: Campaign, k: Failover.Conn): Boolean {
        val conn = ai.prefs.connections.firstOrNull { it.id == k.id } ?: return false
        return conn.ceiling.sanitised().write == TierPrefs.ALLOW
    }

    private suspend fun runOne(c: Campaign, u: UnitView, connection: AiConnection, pin: String, since: Int) {
        val stored = swarms.draft(c.id, u.draft.ifBlank { u.unit })
        if (stored != null && stored.state != DraftState.OPEN) {
            // Queued again after a restart that fell between its draft's save and its end (the on-path review): the unit ends
            // here, its settled draft untouched — a waiting one is judged where it waits, never written again.
            if (stored.state == DraftState.WAITING && !quiet(c)) swarms.judge(c.id, stored.id)
            // Ended with no hours and no gain: its work was counted when it first ended (the independent review: yield).
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, unitKind = u.kind, part = u.part, drafts = listOf(stored.id), why = Swarms.SETTLED, hours = 0.0, gain = 0.0) }
            return
        }
        val carried = stored
        val handed = u.handovers > 0 || carried != null
        val part = cycleRead[c.id]?.first?.firstOrNull { it.id == u.part }
        val base = if (u.kind == SwarmScheduler.SEMINAR_READ) seminarPart(c, u.target) else scheduler.brief(u.kind, part) + scheduler.shown(c, u.part)
        if (base == null) {
            ended(c, u, 0, 0.0, emptyList(), "its seminar part is gone")
            return
        }
        val lowBefore = cycleRead[c.id]?.second?.get(u.part)?.low ?: 0.0
        val brief = if (handed) Handover.brief(base, listOfNotNull(carried), "Check each line you write with playbook_check.", "another connection", "the connection it was on was out") else base
        val r = try {
            swarms.runUnit(
                c.id, c.deck, u.draft.ifBlank { u.unit }, brief, connection, carried, against = part?.takeIf { it.kind in AGAINST }?.target.orEmpty(), unitKind = u.kind,
                campaignPin = pin,
                since = since,
                began = { crew, task -> append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind, connection = connection.id, crew = crew, task = task) } },
                cancelled = { used, unpriced, on -> spentOn(c.id, on, used, unpriced, "a unit stopped") },
            )
        } catch (e: CancellationException) {
            // Cancelled (Stop, a switch off, the app closing): queued again with its draft, which a later run carries on and
            // the advisor judges — never left open for ever (the X.1–X.3 review).
            withContext(NonCancellable) {
                append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, drafts = listOf(u.draft.ifBlank { u.unit }), why = "cancelled: it goes on from its draft") }
            }
            throw e
        } catch (t: Throwable) {
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, unitKind = u.kind, part = u.part, why = "failed: ${CampaignDecisions.why(t.message)}") }
            return
        }
        spent(c, r.connection, r)
        if (r.cutOff) {
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, drafts = listOfNotNull(r.draft?.id), why = "cut off: it goes on from its draft") }
            return
        }
        if (CampaignDecisions.pauses(r.failure) && passesOver(c, u.unit, r.connection.id)) {
            handedOver(c, u, r, Failover.Out.REFUSED)
            return
        }
        if (pauseFor(c.id, u.unit, r.draft?.id, r.connection.id, r.failure)) return
        val e = ended(r)
        val out = CampaignDecisions.outage(e)
        if (!e.limited) busySince.remove(r.connection.id)
        if (CampaignDecisions.retryLater(e)) {
            // Busy, not yet waited out: queued again with its draft, on the same order, until the patience is spent.
            append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, drafts = listOfNotNull(r.draft?.id), connection = r.connection.id, why = "its connection is busy: tried again") }
            return
        }
        if (out != null) {
            // The unit moves, not the task: its crew is already cancelled; its draft goes on, under a handover brief.
            busySince.remove(r.connection.id)
            outUntil[r.connection.id] = OutFor(System.currentTimeMillis() + Failover.PATIENCE_MS, out)
            handedOver(c, u, r, out)
            return
        }
        val d = r.draft
        if (d != null && d.ops.isNotEmpty()) {
            swarms.saveDraft(d.copy(state = DraftState.WAITING))
            // In quiet hours it waits, unjudged: the next tick after them judges it.
            if (!quiet(c)) swarms.judge(c.id, d.id)
        } else {
            d?.let { swarms.saveDraft(it.copy(state = DraftState.UNDONE)) }
        }
        val how = r.state?.name?.lowercase().orEmpty() + if (r.failure.isNotBlank()) ": " + CampaignDecisions.why(r.failure) else ""
        ended(c, u, r.workedMs, lowBefore, listOfNotNull(d?.id), how)
    }

    /** [u] goes on with the next connection of the order, since the one it was on is [out]. */
    private fun handedOver(c: Campaign, u: UnitView, r: Swarms.UnitResult, out: Failover.Out) {
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.HANDOVER, unit = u.unit, connection = r.connection.id, why = out.words + ": " + CampaignDecisions.why(r.failure)) }
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = u.unit, drafts = listOfNotNull(r.draft?.id), why = out.words) }
    }

    /**
     * The connection that [refused] [unit] is out for a while, where another of [c]'s order may do it, now or once it answers
     * again: one that has not refused this unit too since the campaign last went on, however long ago, or a unit nobody can do
     * would go round for ever. Where none may, it is left as it is. Whether another may.
     */
    private fun passesOver(c: Campaign, unit: String, refused: String): Boolean {
        val another = anotherMay(c, refusedBy(c, unit) + refused)
        if (another) outUntil[refused] = OutFor(System.currentTimeMillis() + Failover.PATIENCE_MS, Failover.Out.REFUSED)
        return another
    }

    /** The connections that have refused [unit] since [c] last went on. */
    private fun refusedBy(c: Campaign, unit: String): Set<String> {
        val log = log(c.id)
        val since = log.lastOrNull { it.kind == CampaignKinds.RESUMED }?.n ?: 0
        return log.filter { it.n > since && it.unit == unit && it.kind == CampaignKinds.HANDOVER && it.why.startsWith(Failover.Out.REFUSED.words) }.map { it.connection }.toSet()
    }

    /** Whether [c]'s order has a connection that is set up here and allowed a unit's writes, beside [no]: now, or once it answers again. */
    private fun anotherMay(c: Campaign, no: Set<String>): Boolean =
        workers(c).any { it.connection !in no && allows(c, Failover.Conn(it.connection, "", "")) }

    /**
     * A unit's end that would come the same on every relaunch ([CampaignDecisions.pauses]): the unit queued again with its
     * draft, the campaign paused for the person with the reason in its log, and the desk let sleep. Whether it paused.
     */
    internal fun pauseFor(campaign: String, unit: String, draft: String?, connection: String, failure: String): Boolean {
        if (!CampaignDecisions.pauses(failure)) return false
        append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.REQUEUED, unit = unit, drafts = listOfNotNull(draft), connection = connection, why = "its campaign paused") }
        val said = append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.PAUSED, why = "paused: " + CampaignDecisions.why(failure)) }
        // Told once, by the first of the units that ends so.
        if (log(campaign).lastOrNull { it.n < said.n && (it.kind == CampaignKinds.PAUSED || it.kind == CampaignKinds.RESUMED) }?.kind != CampaignKinds.PAUSED) {
            val on = ai.prefs.connections.firstOrNull { it.id == connection }
            ai.h.neue.note = Note(CampaignDecisions.pausedNote(campaign(campaign)?.name.orEmpty(), on?.let { it.label.ifBlank { it.model } } ?: connection, failure))
        }
        awake()
        return true
    }

    /**
     * How a unit's end reads for its connection, from what is typed (§9; the X.2 review): the status a provider's refusal
     * carried, and whether the unit's own clock ended it — never a model's words about limits or budgets.
     */
    private fun ended(r: Swarms.UnitResult): CampaignDecisions.Ended {
        val now = System.currentTimeMillis()
        val e = CampaignDecisions.ended(r.failure, r.budgetSpent, busySince[r.connection.id], now)
        // When a connection first stays busy: how long it has been is what `Failover.out` weighs (§9).
        if (e.limited) busySince.putIfAbsent(r.connection.id, now)
        return CampaignDecisions.ended(r.failure, r.budgetSpent, busySince[r.connection.id], now)
    }

    /** When each connection began to stay busy, cleared when a unit on it ends otherwise. */
    private val busySince = ConcurrentHashMap<String, Long>()

    /**
     * Three writers on one piece of work (§15), each its own crew on its own step of the failover order where there are three
     * (else the steps there are, said in the journal as one model), none seeing another's draft; judged together. The lanes it took.
     */
    private fun launchThree(scope: CoroutineScope, c: Campaign, u: UnitView, part: Part?): Int {
        // Switched off this release (the X.5 review): the ordinary single unit, judged by `judgeNow`.
        if (!ThreeWay.ENABLED) {
            return if (launchUnit(scope, c, u)) 1 else 0
        }
        val conns = ai.prefs.connections.map { Failover.Conn(it.id, it.provider, it.model) }
        val order = c.failover["worker"].orEmpty().ifEmpty { defaultOrder() }
        val steps = order.filter { s -> conns.any { it.id == s.connection } && s.connection !in outNow() && allows(c, Failover.Conn(s.connection, "", "")) }.mapNotNull { s -> ai.prefs.connections.firstOrNull { it.id == s.connection } }
        if (steps.isEmpty()) return 0
        val now = System.currentTimeMillis()
        append(c.id) { n -> CampaignEntry(n, now, CampaignKinds.UNIT_BEGAN, unit = u.unit, unitKind = u.kind, why = "three ways") }
        child(scope, c.id) {
            val brief = scheduler.brief(u.kind, part)
            val lowBefore = cycleRead[c.id]?.second?.get(u.part)?.low ?: 0.0
            val ids = ThreeWay.LABELS.indices.map { i -> "${u.unit}-${i + 1}" }
            val results = ids.mapIndexed { i, id ->
                async {
                    val on = steps[i % steps.size]
                    try {
                        swarms.runUnit(c.id, c.deck, id, brief, on, null, against = part?.target.orEmpty(), unitKind = u.kind, campaignPin = "", cancelled = { used, unpriced, k -> spentOn(c.id, k, used, unpriced, "a unit stopped") })
                    } catch (e: CancellationException) {
                        throw e
                    } catch (t: Throwable) {
                        null
                    }
                }
            }.map { it.await() }
            results.filterNotNull().forEach { r -> spent(c, r.connection, r) }
            val drafts = results.mapNotNull { it?.draft }.filter { it.ops.isNotEmpty() }
            drafts.forEach { swarms.saveDraft(it.copy(state = DraftState.WAITING)) }
            val merge = if (quiet(c)) false else swarms.judgeThree(c.id, drafts.map { it.id }, brief)
            if (merge) {
                val merged = newUnit()
                append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_QUEUED, unit = merged, unitKind = u.kind, part = u.part, why = "a merged draft: the advisor picked none of three", draft = merged) }
            }
            ended(c, u, results.maxOfOrNull { it?.workedMs ?: 0 } ?: 0, lowBefore, drafts.map { it.id }, "three ways")
        }
        return 3
    }

    /** A seminar-read unit's brief for [target] (`<id>#<part>`): the part's text, as the timeline renders it now. */
    private fun seminarPart(c: Campaign, target: String): String? {
        val id = target.substringBefore('#')
        val k = target.substringAfter('#').toIntOrNull() ?: return null
        val s = scheduler.seminars(c.deck).firstOrNull { it.id == id } ?: return null
        val chunk = SeminarTimeline.chunks(s).getOrNull(k) ?: return null
        return scheduler.seminarBrief(s, chunk.text)
    }

    /** A `check` unit (§7.1): the app's own run of the deck's said lines; no model, no connection. */
    private suspend fun runCheck(c: Campaign, u: UnitView) {
        val startedAt = System.currentTimeMillis()
        val lowBefore = cycleRead[c.id]?.second?.get(u.part)?.low ?: 0.0
        val n = runCatching { scheduler.check(c) }.getOrDefault(0)
        ended(c, u, System.currentTimeMillis() - startedAt, lowBefore, emptyList(), "checked $n lines")
    }

    /** A unit's end, with what it did to its part (§7.5): hours and the rise of the part's low end, for the yield. */
    private suspend fun ended(c: Campaign, u: UnitView, workedMs: Long, lowBefore: Double, drafts: List<String>, why: String) {
        val hours = workedMs / 3_600_000.0
        val parts = cycleRead[c.id]?.first.orEmpty()
        val after = runCatching { scheduler.rate(c, parts) }.getOrNull()
        after?.let { r -> cycleRead[c.id] = parts to r }
        val gain = ((after?.get(u.part)?.low ?: lowBefore) - lowBefore).coerceAtLeast(0.0)
        append(c.id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.UNIT_ENDED, unit = u.unit, unitKind = u.kind, part = u.part, drafts = drafts, why = why, hours = hours, gain = gain) }
    }

    /** What a unit's model rounds cost, logged for the warning line, on the connection it ran on (its route's). */
    private fun spent(c: Campaign, connection: AiConnection, r: Swarms.UnitResult) = spentOn(c.id, connection, r.spent, r.unpriced, "a unit")

    /**
     * What a model's rounds cost on [connection] — a unit's, the advisor's or the planner's (the X.2 review) — logged for the
     * warning line: priced at list on the model it ran, said as unpriced when it cannot be.
     */
    internal fun spentOn(campaign: String, connection: AiConnection, used: Usage, unpriced: Boolean, who: String) {
        // A unit started by hand has a log and no campaign file (`Swarms.handCampaign`): its spend is logged all the same
        // (the on-path review), with no warning line to read it against.
        val c = campaign(campaign)
        if (c == null && !campaign.startsWith(Swarms.HAND)) return
        if (used.input + used.output + used.cacheRead + used.cacheWrite == 0L && used.costUsd == null) return
        val plan = Spend.isPlan(connection.provider)
        val price = Prices.of(connection)
        val dollars = when {
            plan -> null
            used.costUsd != null -> used.costUsd
            price != null && !unpriced -> Prices.cost(price, used)
            else -> null
        }
        val now = System.currentTimeMillis()
        append(campaign) { n -> CampaignEntry(n, now, CampaignKinds.SPENT, unit = "", connection = connection.id, provider = connection.provider, model = connection.model, dollars = dollars, plan = plan, why = who) }
        if (c == null) return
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

        /** The part kinds whose units work against another deck: their drafts carry it. */
        val AGAINST = setOf(Parts.FIELD, Parts.MATCHUP, Parts.SIDING)
        const val TICK_MS = 30_000L

        /** How many units of a part may wait for a connection that is out before no more is queued for it. */
        private const val MOST_WAIT = 3

        /** Why a campaign ended whose deck was deleted. */
        const val DECK_GONE = "its deck was deleted"

        /** A time as the app's lists say it, in the guide's own language. */
        private val WRITTEN = java.time.format.DateTimeFormatter.ofPattern("d MMM yyyy, HH:mm", java.util.Locale.ENGLISH)

        /** Said in Settings on a second copy of the app: the first holds the desk's campaigns. */
        const val SECOND = "Another copy of Neue on this computer runs the campaigns: this one runs none."

        /** A campaign whose `desk` an older build wrote, before desks had ids: read as this desk's. */
        const val LEGACY_DESK = "desk"
    }
}

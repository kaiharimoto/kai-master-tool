package com.kaiharimoto.neue.ai.swarm

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.keep.UnitJob
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.ai.heldTo
import com.kaiharimoto.neue.ai.sleepView
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.UnreadableFile
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.ReplayExam
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.CrewClock
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.Rests
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Conflicts
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignDecisions
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepApply
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepGates
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperBrief
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperPick
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Outcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Verdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.swarm.keep.WaitFor
import com.kaiharimoto.mastertool.core.ai.swarm.measure.ThreeWay
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.deckIsGone
import com.kaiharimoto.neue.ai.playbookStored
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/**
 * Heavy Swarm (Phase X, `docs/phases/X.md`), the desk's alone and built only while `AiPrefs.heavySwarm` is on (`h.swarm`):
 * its units at work, their drafts, and the advisor's Keep — every draft through the code gates first ([KeepGates]), then
 * the keeper ([keepVerdict]), then into the playbook through its own save ([KeepApply]), each outcome one journal entry.
 * **A draft never enters the stores before Keep**: the table, the search, Teach Ai and sync read kept items only.
 */
class Swarms(private val h: NeueHolders) {
    private val ai: AiState get() = h.ai
    private val work = Background.scope("Heavy Swarm", Dispatchers.Default)
    internal val units = ConcurrentHashMap<String, SwarmUnit>()
    private val fileLock = Any()

    init {
        // Taint recorded on a unit's draft as it happens (the on-path review), not only at the unit's end.
        ai.crews.reviews.onTaint = { conv, sources -> units[conv]?.outside(sources) }
    }

    /** One draft judged at a time, in the order they arrive: a Keep is a write to the stores. */
    private val judging = Mutex()

    /** The campaigns on this desk (X.2): built with the holder, started only by the person. */
    val campaigns: SwarmCampaigns by lazy { SwarmCampaigns(this, ai) }

    /** The deck the start card is open for, or null. */
    var startDeck by mutableStateOf<String?>(null)

    /** The advisor's journal is open at the desk. */
    var journalOpen by mutableStateOf(false)

    /** What the last unit started by hand came to, in words. */
    var lastUnit by mutableStateOf("")
        internal set

    /** Bumped on every change to a journal or a draft: the journal's view reads it. */
    var revision by mutableIntStateOf(0)
        private set

    /** The unit working in the crew conversation [conversation], or null. */
    fun unitOf(conversation: String): SwarmUnit? = units[conversation]

    // ---- files: the desk's own ------------------------------------------------------------------------------------

    private fun file(rel: String) = File(ai.files.root, rel)

    fun drafts(campaign: String): List<Draft> =
        file(SwarmPaths.drafts(campaign)).listFiles().orEmpty().filter { it.name.endsWith(".json") }
            .mapNotNull { f -> DraftCodec.read(runCatching { f.readText() }.getOrNull()) }.sortedBy { it.at }

    fun draft(campaign: String, id: String): Draft? = DraftCodec.read(ai.files.read(SwarmPaths.draft(campaign, id)))

    internal fun saveDraft(d: Draft) {
        synchronized(fileLock) {
            // An open draft never replaces a settled one (the on-path review): a unit queued again after a restart, or a call
            // still in flight, cannot write over a draft already waiting, kept, held or refused.
            if (d.state == DraftState.OPEN && settled(draft(d.campaign, d.id))) return
            ai.files.write(SwarmPaths.draft(d.campaign, d.id), DraftCodec.write(d))
        }
        draftRev.incrementAndGet()
        revision++
    }

    /** Whether [d] is past its unit: waiting for the advisor, or decided. */
    private fun settled(d: Draft?): Boolean = d != null && d.state != DraftState.OPEN

    /** Bumped on every draft saved: [draftsOf]'s cache is read again after it (the X.4 review). */
    private val draftRev = AtomicInteger()
    private val draftCache = ConcurrentHashMap<String, Pair<Int, List<Draft>>>()

    /** [drafts] of [campaign], read from the disk again only when a draft was saved since. */
    fun draftsOf(campaign: String): List<Draft> {
        val rev = draftRev.get()
        draftCache[campaign]?.takeIf { it.first == rev }?.let { return it.second }
        return drafts(campaign).also { draftCache[campaign] = rev to it }
    }

    fun journal(campaign: String): List<JournalEntry> = KeepJournal.read(ai.files.read(SwarmPaths.journal(campaign)))

    /** [journal], for the law: [UnreadableFile] when it is there and cannot be read, or no line of it says anything. */
    fun journalToJudge(campaign: String): List<JournalEntry> {
        val path = SwarmPaths.journal(campaign)
        val text = ai.files.readToChange(path)
        val all = KeepJournal.read(text)
        if (all.isEmpty() && !text.isNullOrBlank()) throw UnreadableFile(path, again = false)
        return all
    }

    /** [e] numbered after the journal as it is now and added to it, under one lock: no two entries share a number. */
    private fun journalNow(campaign: String, e: JournalEntry): JournalEntry = synchronized(fileLock) {
        val entry = e.copy(n = KeepJournal.next(journal(campaign)), at = System.currentTimeMillis())
        SwarmFiles.append(file(SwarmPaths.journal(campaign)), KeepJournal.line(entry))
        entry
    }.also { revision++ }

    /** Every campaign with a folder on this desk. */
    fun campaignIds(): List<String> = file(SwarmPaths.ROOT).listFiles().orEmpty().filter { it.isDirectory }.map { it.name }.sorted()

    // ---- a unit, started by hand (X.1) ---------------------------------------------------------------------------

    /** The campaign a unit started by hand at the desk belongs to, one a deck. */
    fun handCampaign(deck: String) = HAND + AiMemory.safeId(deck)

    /**
     * Drafts of units started by hand left waiting (the advisor out, a claim, a sitting) judged again once what each waited on
     * changed, as a campaign's tick does (the on-path review), and the Keeps of campaigns that do not run finished where the app
     * ended in the middle (B481): one loop, ending when none waits or Heavy Swarm is off, and never while a look
     * is asked for that it has not had (B1159).
     */
    fun judgeHandWaiting() {
        if (!handLooks.ask()) return
        work.launch {
            // not ambient: off the frame thread: the hand's judgment retried while a draft waits, ending when none does
            while (true) {
                handLooks.begins()
                try {
                    if (on() && judgeHandOnce() > 0) {
                        delay(if (noCards()) CARDS_MS else WaitFor.RETRY_MS)
                        continue
                    }
                } catch (t: Throwable) {
                    // It ends with what broke it, as it did, unless a look was asked for meanwhile.
                    if (handLooks.isOver()) throw t
                    DiagnosticLog.note("heavy-swarm", "a look at the waiting drafts failed: ${DiagnosticLog.fault(t)}")
                    continue
                }
                moment(Moment.HAND_LOOP_ENDS)
                if (handLooks.isOver()) break
            }
        }
    }

    private val handLooks = Looks()

    /** The moments another hand could fall into: a test holds them open ([moment]). */
    internal enum class Moment {
        /** A unit is in its campaign's log as begun, and has no crew yet. */
        UNIT_STARTS,

        /** The last look of the loop over waiting drafts found none, and it has not ended. */
        HAND_LOOP_ENDS,

        /** A campaign was found with no loop, and none has begun. */
        LOOP_BEGINS,

        /** A campaign's loop has ended, and is about to leave the list. */
        LOOP_LEAVES,

        /** No campaign was seen to run, and the computer is still held awake. */
        NONE_RUNS,

        /** A Keep has been decided, and is about to land. */
        KEEP_LANDS,

        /** A Keep's entries are in the playbook, and its lines are about to be checked there. */
        KEEP_SAVED,
    }

    /** A test's seam: called in each [Moment]. */
    internal var moment: (Moment) -> Unit = {}

    /** The decks deleted since the app opened: a unit that was at work there as it went has its draft judged by nobody (B1320). */
    private val gone = ConcurrentHashMap.newKeySet<String>()

    internal fun lost(deck: String) {
        gone += deck
    }

    /** The person starts something on [deck]: it is there again. */
    internal fun found(deck: String) {
        gone -= deck
    }

    /** What still waits of [deck]'s drafts waits no more, and asks no advisor. */
    internal fun dropWaiting(deck: String) {
        campaignIds().flatMap(::drafts).filter { it.deck == deck && (it.state == DraftState.WAITING || it.state == DraftState.AWAITING_KEEPER) }
            .forEach { saveDraft(it.copy(state = DraftState.UNDONE)) }
    }

    private suspend fun judgeHandOnce(): Int {
        var left = 0
        val (hands, others) = campaignIds().partition { it.startsWith(HAND) }
        // One that runs looks at its own.
        for (id in others.filter { campaigns.view(it).state != Campaign.RUNNING }) {
            for (d in draftsOf(id).filter { it.state == DraftState.WAITING }) {
                if (!on()) return left
                if (finishDecided(id, d.id) && draft(id, d.id)?.state == DraftState.WAITING) left++
            }
        }
        for (id in hands) {
            val waiting = draftsOf(id).filter { it.state == DraftState.WAITING || it.state == DraftState.AWAITING_KEEPER }
            left += waiting.size
            for (d in waiting.filter { readyAgain(it) }.take(4)) {
                if (!on()) return left
                judge(id, d.id)
            }
        }
        return left
    }

    /**
     * One `study-line` unit on [deck], started by the person at the desk (X.1): an ordinary crew of one worker in a
     * conversation of its own, under a profile with destructive Off, writing drafts only; its draft judged once it ends.
     * Returns what came of it in words.
     */
    fun studyLine(deck: String, focus: String) {
        found(deck)
        lastUnit = "A unit is studying a line…"
        work.launch {
            lastUnit = try {
                runStudyLine(deck, focus)
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                "The unit failed: ${t.message ?: "no reason given"}"
            }
        }
    }

    internal suspend fun runStudyLine(deck: String, focus: String, campaign: String = handCampaign(deck)): String {
        if (!on()) return "Heavy Swarm is off."
        if (!ai.crews.here) return "A campaign's units run on the desk."
        if (ai.exams.sitsOn(deck)) return "The deck's exam is sitting: a unit starts once it ends."
        val connection = ai.prefs.connection ?: return "No connection is set up."
        val at = System.currentTimeMillis()
        val r = runUnit(
            campaign, deck, "u$at", studyLineBrief(focus), connection, null,
            cancelled = { used, unpriced, on -> campaigns.spentOn(campaign, on, used, unpriced, "a unit stopped") },
        )
        // What it cost, in the hand campaign's log like a campaign's unit (the on-path review).
        campaigns.spentOn(campaign, r.connection, r.spent, r.unpriced, "a unit")
        r.failure.takeIf { it.isNotBlank() && r.draft == null }?.let { return it }
        val ended = r.draft ?: return "The unit drafted nothing."
        if (ended.ops.isEmpty()) {
            saveDraft(ended.copy(state = DraftState.UNDONE))
            return "The unit drafted nothing."
        }
        saveDraft(ended.copy(state = DraftState.WAITING))
        return judge(campaign, ended.id).also { if (draft(campaign, ended.id)?.state in WAITS) judgeHandWaiting() }
    }

    /** What came of one unit's crew: its draft as it stands, how its task ended, and what it spent. */
    internal class UnitResult(
        val draft: Draft?,
        val state: TaskState?,
        val failure: String,
        val spent: Usage,
        val unpriced: Boolean,
        val crew: String,
        val task: String,
        /** The connection the crew's route resolved and the unit ran on: the one benched, priced and named as its writer. */
        val connection: AiConnection,
        /** The unit's own budget (its clock) ended it: the crew's typed stop, the unit's limit — never the connection's. */
        val budgetSpent: Boolean = false,
        /** How long its crew worked: a night the computer slept through is none of it (B485). */
        val workedMs: Long = 0,
        /** Ai was turned off, or its connection removed, under it: its work is not done ([CampaignDecisions.cutOff]). */
        val cutOff: Boolean = false,
    )

    /**
     * One unit run as an ordinary crew (`X.md` §6): a worker in a conversation of its own on [connection], under the unit's
     * profile, its playbook writes drafted into [carried] (a unit taken over goes on in its draft) or a new draft. Waited
     * for; the draft is left open for the caller to judge. [began] hears the crew and task once it has started.
     */
    internal suspend fun runUnit(
        campaign: String, deck: String, unitId: String, brief: String, connection: AiConnection, carried: Draft?,
        against: String = "",
        unitKind: String = "",
        began: (crew: String, task: String) -> Unit = { _, _ -> },
        /** What the crew spent, said when the unit is cancelled (a Stop, the app closing): the campaign's log keeps it. */
        cancelled: (Usage, Boolean, AiConnection) -> Unit = { _, _, _ -> },
        /**
         * The campaign step's own pinned model (blank for none), when [connection] is a campaign order's step: the order
         * decides the connection and the pin wins over the worker's route (`X.md` §9, the provider mix). Null for a unit
         * started by hand, which routes as any crew's worker.
         */
        campaignPin: String? = null,
        /** The crews' [com.kaiharimoto.neue.ai.crew.Crews.stops] as the unit was begun. */
        since: Int = ai.crews.stops.get(),
    ): UnitResult {
        val at = System.currentTimeMillis()
        // A unit whose draft is already settled never runs again over it (the on-path review: a unit queued again after a
        // restart between its draft's save and its end): it ends with no draft of its own, and the settled one stands.
        if (carried == null && settled(draft(campaign, unitId))) {
            return UnitResult(null, null, SETTLED, Usage(), false, "", "", connection)
        }
        val conversation = PREFIX + AiMemory.safeId(campaign) + "-" + AiMemory.safeId(unitId) + "-" + at
        val crews = ai.crews
        // The worker's route resolved now, as the spawn resolves it: the connection it really runs on is its writer.
        val on = (crews.route(Roles.WORKER, connection, campaignPin) as? Routes.Resolved.To)
            ?.let { if (it.model == it.connection.model) it.connection else it.connection.copy(model = it.model) } ?: connection
        val writer = Who(on.id, on.provider, on.model)
        val start = (carried ?: Draft(
            id = unitId, campaign = campaign, unit = unitId, role = Roles.WORKER.name, at = at, resource = "playbook:$deck", deck = deck,
        )).let { d ->
            // A draft carried over keeps who wrote it before: the advisor is never any of them (KeeperPick).
            val before = if (carried != null) carried.allWriters.filter { it != writer } else emptyList()
            d.copy(writer = writer, writers = before, state = DraftState.OPEN, against = against.ifBlank { carried?.against.orEmpty() }, unitKind = unitKind.ifBlank { carried?.unitKind.orEmpty() })
        }
        val unit = SwarmUnit(campaign, unitId, deck, conversation, brief, start, ::saveDraft) { d -> draft(d.campaign, d.id) }
        saveDraft(start)
        units[conversation] = unit
        var state: TaskState? = null
        var failure = ""
        var task = ""
        var missed = false
        try {
            // A unit's conversation is made here by code: begun on this desk before anything can spawn (the review of G2, C).
            withContext(Dispatchers.IO) { crews.reviews.begunHere(conversation) }
            moment(Moment.UNIT_STARTS)
            crews.begin(conversation, unitProfile(deck))
            // No write claim: a unit's writes are its own draft's (a file of its own), so units on one deck never wait on each
            // other; the playbook is claimed only by the Keep, briefly, as it writes.
            val s = crews.spawn(
                caller = null, conversation = conversation, role = Roles.WORKER, brief = brief, steps = null, mode = AiSession.MODE_SWARM,
                connection = connection, campaignPin = campaignPin,
            )
            task = s.task ?: return UnitResult(unit.draft, null, "${CampaignDecisions.COULD_NOT_START}: ${s.refused ?: "no reason given"}.", Usage(), false, conversation, "", on)
            began(conversation, task)
            // Ai was turned off as it started, and no crew of its was there yet to be stopped: it is now, though Ai is on again (B1407).
            missed = crews.stops.get() != since
            if (missed) crews.of(conversation).cancel(listOf(task))
            val v = try {
                crews.of(conversation).wait(listOf(task), all = true, timeoutMs = UNIT_WAIT, waiter = CrewEntry.ROOT).singleOrNull()
            } catch (c: CancellationException) {
                withContext(NonCancellable) {
                    // Taint is never lost: what it read outside is on its draft before the draft is carried on.
                    runCatching { unit.outside(crews.reviews.outsideOf(conversation, task)) }
                    unit.freeze()
                    crews.of(conversation).cancel(listOf(task))
                    val snap = crews.of(conversation).snapshot()
                    runCatching { cancelled(snap.spent, snap.unpriced, on) }
                    crews.forgetCrew(conversation)
                }
                throw c
            }
            state = v?.state
            failure = v?.why.orEmpty()
            // A unit's crew never goes on by itself: whatever did not end (a wait that timed out) is cancelled, and the unit is
            // frozen first, so a call still in flight writes nothing into its draft.
            unit.freeze()
            if (state != TaskState.DONE) crews.of(conversation).cancel(listOf(task))
            unit.outside(crews.reviews.outsideOf(conversation, task))
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            // A throw still costs what the crew spent: said before the throw goes on (the X.1–X.3 review).
            withContext(NonCancellable) {
                runCatching { unit.outside(crews.reviews.outsideOf(conversation, task)) }
                val snap = crews.of(conversation).snapshot()
                runCatching { cancelled(snap.spent, snap.unpriced, on) }
            }
            throw t
        } finally {
            unit.freeze()
            units.remove(conversation)
        }
        val cutOff = crews.wasCutOff(conversation) || missed || CampaignDecisions.cutOff(failure)
        val snap = crews.of(conversation).snapshot()
        val worked = CrewClock.worked(crews.of(conversation).entries.value, System.currentTimeMillis(), live = true)
        crews.forgetCrew(conversation)
        return UnitResult(unit.draft, state, failure, snap.spent, snap.unpriced, conversation, task, on, budgetSpent = snap.limit != null, workedMs = worked, cutOff = cutOff && state != TaskState.DONE)
    }

    /** A unit's profile (`X.md` §6): its deck, writing drafts, the web for reading, destructive Off, never asking, no resume. */
    fun unitProfile(deck: String): RunProfile = RunProfile.preset(RunProfile.OVERNIGHT, deck = deck).copy(
        name = RunProfile.CAMPAIGN,
        scope = listOf("deck:$deck"),
        asks = RunProfile.ASSUME,
        resume = false,
        budget = RunBudget(RunBudget.CLOCK, minutes = UNIT_MINUTES),
        writeEffects = TierPrefs.OFF,
    ).sanitised()

    internal fun studyLineBrief(focus: String) = """
        Study one deck's lines for its playbook. ${focus.trim().ifBlank { "Find a line the playbook lacks: an opener the deck makes often." }}
        - Read the deck and the playbook first (playbook_search, get_deck); never repeat a kept line.
        - Write each line with playbook_write (kind line: needs, its steps card by card, its end board, its sources), then run
          playbook_check on it. A line whose check fails is rewritten or left out.
        - What you write is a draft: the advisor keeps or undoes it after the app's gates. Save your work as you go; what is
          only in this conversation is lost.
    """.trimIndent()

    // ---- the advisor's Keep -------------------------------------------------------------------------------------

    /** [id] of [campaign] judged now: the gates, then the advisor, then Keep; its outcome in words. */
    suspend fun judge(campaign: String, id: String): String = judging.withLock {
        val d = draft(campaign, id) ?: return@withLock "No draft $id."
        if (d.state in DraftState.SETTLED) return@withLock "Draft $id is already ${d.state}."
        if (d.deck in gone) return@withLock deckGone(d)
        withContext(Dispatchers.Main) { judgeNow(d) }
    }

    private fun deckGone(d: Draft): String {
        saveDraft(d.copy(state = DraftState.UNDONE))
        return "The deck was deleted: nothing is kept for it."
    }

    /** Whether Heavy Swarm may act now: its switch and Ai's, read at every step (the X.1 review). */
    private fun on(): Boolean = ai.prefs.heavySwarm && ai.prefs.enabled

    /**
     * [d] waits, and why, said once in the journal (the X.1 review: every early return is journalled): a WAITING line
     * decides nothing. [waitFor] says what must change before it is judged again ([WaitFor.ready]); [decided] is a decision
     * already made that lands once it may, never asked again.
     */
    private fun waits(d: Draft, state: String, why: String, waitFor: String = WaitFor.READ, decided: JournalEntry? = d.decided): String {
        saveDraft(d.copy(state = state, waitFor = waitFor, waitedAt = System.currentTimeMillis(), decided = decided))
        if (!KeepJournal.saidWaiting(journal(d.campaign), d.id, why)) journalNow(d.campaign, entryOf(d, JournalOutcome.WAITING).copy(reasons = listOf(why)))
        return why.replaceFirstChar(Char::titlecase) + "."
    }

    /** Whether a sitting of [deck]'s exam runs now: the swarm writes nothing into the playbook while it does. */
    fun sitting(deck: String): Boolean = ai.exams.sitsOn(deck)

    /**
     * The app's own check of [deck]'s [lines] for the scheduler (a check unit, a cycle's re-check), as a Keep writes (the
     * on-path review): never during a sitting of the deck's exam, and only under the playbook's claim, never waiting on it —
     * busy, it is skipped (false) and runs next time. A check writes the entries' Check records, so it is a playbook write.
     */
    internal suspend fun checkLines(deck: String, holder: String, lines: List<String>): Boolean {
        if (sitting(deck) || !on()) return false
        val crews = ai.crews
        crews.jobsAlive += holder
        try {
            if (crews.board.take(holder, listOf(Claim("playbook:$deck", write = true)), wait = false) != null) return false
            if (sitting(deck)) return false
            val r = withContext(Dispatchers.Main) { AiLearn(h, ai).check(deck, lines) }
            // A check that could not run (the Mapper busy, the deck gone) is no check (the independent review): tried later.
            return !r.isError && AiLearn.DECK_MOVED !in r.content
        } finally {
            withContext(NonCancellable) { crews.board.release(holder) }
            crews.jobsAlive -= holder
        }
    }

    /** Whether the app has not read its cards yet: nothing is judged by them then, or a right siding is refused for good. */
    internal fun noCards(): Boolean = h.builder.index.size == 0

    /** [d] waits until the cards are read, and is judged at the next look after that. */
    private fun waitsForCards(d: Draft, decided: JournalEntry? = d.decided): String = waits(d, DraftState.WAITING, NO_CARDS, waitFor = "", decided)

    /** Whether [d], waiting, may be judged again now (the X.1–X.3 review): only once what it waited on has changed. */
    internal suspend fun readyAgain(d: Draft): Boolean {
        if (noCards()) return false
        val busy = ai.crews.board.holders().values.any { cs -> cs.any { it.write && it.resource == "playbook:${d.deck}" } }
        return WaitFor.ready(d.waitFor, d.waitedAt, System.currentTimeMillis(), engineBusy = h.mapper.running != null, claimBusy = busy, sitting = ai.exams.sitsOn(d.deck))
    }

    private fun settledState(outcome: JournalOutcome): String = when (outcome) {
        JournalOutcome.KEPT -> DraftState.KEPT
        JournalOutcome.UNDONE -> DraftState.UNDONE
        JournalOutcome.REFUSED -> DraftState.REFUSED
        JournalOutcome.HELD -> DraftState.HELD
        JournalOutcome.WAITING -> DraftState.WAITING
    }

    private fun settledAlready(d: Draft, e: JournalEntry): String {
        saveDraft(d.copy(state = settledState(e.outcome), entry = e.n, decided = null, waitFor = ""))
        return "Draft ${d.id} is already ${e.outcome.word}."
    }

    /** [d]'s Keep under way whose entries are in the playbook. */
    private fun landed(journal: List<JournalEntry>, d: Draft, stored: Playbook): JournalEntry? =
        KeepJournal.keeping(journal, d.id)?.takeIf { KeepApply.landed(stored, it.undo) && !KeepJournal.givenAway(journal, it) }

    /**
     * Whether what stands under the ids of a Keep that [landed] is the Keep's own, edited since or not (reviewer B). An id with a
     * print of the entry's words in it (B400) is given to no other; one of before, a number alone, may have been given to somebody
     * else's entry when the Keep never came to the playbook, so there the entry has to read as the Keep set it.
     */
    private fun itsOwn(stored: Playbook, intent: JournalEntry): Boolean =
        intent.undo.none { it.before == null && PlaybookIds.shared(it.id) } || KeepApply.stands(stored, intent.undo)

    /** Settled as any Keep lands (the on-path review): under the playbook's claim, never during a sitting, past a cancellation. */
    private suspend fun finishKeep(d: Draft, intent: JournalEntry): String = landKeep(d, intent.copy(reasons = intent.reasons.drop(1)), recovered = intent)

    /**
     * A waiting draft whose decision was made and never written down whole, since the app ended in the middle: finished, whatever
     * has become of its campaign (B481). One that is not decided is left as it is: nobody is asked. Whether it was one.
     */
    private suspend fun finishDecided(campaign: String, id: String): Boolean = judging.withLock {
        val d = draft(campaign, id)?.takeIf { it.state !in DraftState.SETTLED } ?: return@withLock false
        withContext(Dispatchers.Main) {
            val journal = withContext(Dispatchers.IO) { runCatching { journalToJudge(campaign) }.getOrNull() } ?: return@withContext false
            KeepJournal.settledBy(journal, d)?.let { settledAlready(d, it); return@withContext true }
            val stored = withContext(Dispatchers.IO) { ai.playbookStored(d.deck) } ?: return@withContext false
            val intent = landed(journal, d, stored)?.takeIf { itsOwn(stored, it) } ?: return@withContext false
            finishKeep(d, intent)
            true
        }
    }

    private suspend fun judgeNow(whole: Draft): String {
        var d = whole
        if (!on()) return "Heavy Swarm is off: the draft waits."
        // Files are read off the frame thread (the X.4 review); only the stores' writes come back to it.
        // One that is there and does not read says nothing of what was decided: nothing is judged on it (B465).
        val journal = withContext(Dispatchers.IO) { runCatching { journalToJudge(d.campaign) }.getOrNull() }
            ?: return "The campaign's journal could not be read: the draft waits."
        // Decided, and the app ended before its draft said so (B465): settled by that line, never judged or kept again.
        KeepJournal.settledBy(journal, d)?.let { e ->
            return settledAlready(d, e)
        }
        val stored = withContext(Dispatchers.IO) { ai.playbookStored(d.deck) } ?: return waits(d, DraftState.WAITING, "the playbook of ${d.deck} could not be read: the draft waits")
        // A Keep the app stopped between its save and its journal: its entries are there, so it is checked as any Keep is (G10)
        // and settled — never applied twice, never journalled KEPT without its check.
        landed(journal, d, stored)?.let { intent ->
            if (itsOwn(stored, intent)) return finishKeep(d, intent)
            // Edited since, or somebody else's under the same number (B482): nobody can tell which, so it is not
            // said to be the advisor's, nor kept a second time beside it.
            settle(d, DraftState.HELD, entryOf(d, JournalOutcome.HELD).copy(reasons = listOf(NOT_AS_KEPT)))
            return "Held for you: its entry does not read as it was kept."
        }
        // A campaign whose file cannot be read has no scope to check G8 against (the independent review): its drafts are held
        // for the person, never refused for good, and its log says why once.
        if (!d.campaign.startsWith(HAND) && withContext(Dispatchers.IO) { campaigns.campaign(d.campaign) } == null) {
            withContext(Dispatchers.IO) {
                if (campaigns.log(d.campaign).none { it.why == CAMPAIGN_UNREADABLE }) {
                    campaigns.append(d.campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.FAILED, why = CAMPAIGN_UNREADABLE) }
                }
            }
            settle(d, DraftState.HELD, entryOf(d, JournalOutcome.HELD).copy(reasons = listOf(CAMPAIGN_UNREADABLE)))
            return "Held for you: its campaign's file could not be read."
        }
        if (noCards()) return waitsForCards(d)
        val ctx = withContext(Dispatchers.IO) { gateContext(d, stored) } ?: return waits(d, DraftState.WAITING, "the deck's brain could not be read whole, so the gates cannot run: the draft waits")
        var gates = KeepGates.judge(d, ctx)
        // The entries that fail alone are refused alone (B1394), and the rest judged again; a draft already decided on stays whole.
        while (gates.isNotEmpty() && d.decided == null) {
            val (refused, rest) = KeepGates.apart(d, gates) ?: break
            refuseApart(refused, gates)
            saveDraft(rest)
            d = rest
            gates = KeepGates.judge(d, ctx)
        }
        val base = entryOf(d, JournalOutcome.REFUSED)
        if (gates.isNotEmpty()) {
            settle(d, DraftState.REFUSED, base.copy(by = DecidedBy(gate = gates.first().gate), reasons = gates.map { it.toString().take(300) }.take(6)))
            return "Refused by ${gates.first()}"
        }
        // A decision already made (the advisor's keep, or the person's) lands as it is: the advisor is never asked twice.
        d.decided?.let { return landKeep(d, it) }
        // Read off the frame thread (the X.4 review): the journal, the classes, precedents and related entries.
        val cls = KeeperCalibration.of(base)
        val (paused, prior) = withContext(Dispatchers.IO) { pausedClasses(d.campaign) to precedents(d) }
        val (candidates, rel, cards) = withContext(Dispatchers.IO) { Triple(Conflicts.candidates(d, stored), related(d, stored), cardsOf(d)) }
        // H4: a class the person's checks paused holds its drafts for them (§5.8).
        if (paused.contains(cls.id)) {
            settle(d, DraftState.HELD, base.copy(outcome = JournalOutcome.HELD, reasons = listOf("${cls.words} is paused by your checks: held for you")))
            return "Held for you: its class is paused."
        }
        val brief = KeeperBrief.of(
            d, unitBriefOf(d), candidates,
            related = rel, cards = cards, precedents = prior,
            deck = deckOf(d.deck)?.let { UnitJob.list(it) { id -> h.builder.index.byId(id)?.name } }.orEmpty(), omitted = Conflicts.omitted(d, stored),
        )
        // The keeper's failover order (§9): a keeper whose provider fails is passed over for the next; when none answers the
        // draft waits for the advisor — never held, which would be a decision it did not make. Two advisors for an
        // outside-sourced draft (D2): one of them failing is a Hold, never a single advisor's Keep. The advisor runs on
        // exactly the connection and model the pick chose, and the journal names what ran.
        val tried = HashSet<String>()
        var chosen: KeeperPick.Pick
        var runs: List<KeeperRun>
        while (true) {
            if (!on()) return "Heavy Swarm is off: the draft waits."
            val pick = KeeperPick.choose(d, keeperCandidates(d.campaign).filter { it.connection !in tried })
            if (pick is KeeperPick.Result.None) return waits(d, DraftState.AWAITING_KEEPER, "waiting for the advisor: ${pick.why}")
            chosen = (pick as KeeperPick.Result.Chosen).pick
            runs = chosen.keepers.map { k ->
                val c = ai.prefs.connections.firstOrNull { it.id == k.connection }?.let { if (k.model.isNotBlank()) it.copy(model = k.model) else it }
                if (c == null) KeeperRun(Verdict(Outcome.HOLD, void = "the advisor's connection is gone"), failed = true, Usage(), true)
                else withContext(Dispatchers.Default) { ai.keepVerdict(d, brief, c) }.also { r -> keeperSpent(d.campaign, c, r) }
            }
            val failedOn = chosen.keepers.zip(runs).filter { it.second.failed }.map { it.first.connection }
            if (failedOn.isEmpty()) break
            DiagnosticLog.note("heavy-swarm", "an advisor failed on ${d.id}: " + runs.filter { it.failed }.joinToString { it.verdict.void.take(200) })
            // Turned off between the two: that is no failure of theirs, and it waits.
            if (!on()) return "Heavy Swarm is off: the draft waits."
            if (d.outsideSourced && chosen.keepers.size >= 2) {
                settle(d, DraftState.HELD, base.copy(outcome = JournalOutcome.HELD, by = DecidedBy(keepers = runs.map { it.verdict.keeper }), reasons = listOf("one of its two advisors failed, and an outside-sourced draft needs both: held for you")))
                return "Held for you: one of its two advisors failed."
            }
            tried += failedOn
            // No other advisor after this one: it waits, and is tried again later, not every tick.
            if (keeperCandidates(d.campaign).none { it.connection !in tried }) return waits(d, DraftState.AWAITING_KEEPER, "every advisor failed just now: tried again later")
        }
        val verdicts = runs.map { it.verdict }
        val (outcome, why) = KeeperVerdict.combine(verdicts, d.outsideSourced)
        val decided = base.copy(
            by = DecidedBy(keepers = verdicts.map { it.keeper }), // Why it waits comes before what its advisor thought of it: the progress chapter tells the first.
            reasons = verdicts.flatMap { it.reasons }.take(8).let { if (why == KeeperVerdict.ONE_MAKER) listOf(why) + it else if (why.isNotBlank()) it + why else it },
            relied = verdicts.flatMap { it.relied }.distinct(), sure = verdicts.minOfOrNull { it.sure } ?: 0, sameModel = chosen.sameModel,
        )
        return when (outcome) {
            Outcome.UNDO -> { settle(d, DraftState.UNDONE, decided.copy(outcome = JournalOutcome.UNDONE)); "Undone by the advisor." }
            Outcome.HOLD -> {
                settle(d, DraftState.HELD, decided.copy(outcome = JournalOutcome.HELD))
                // A hold raised: the progress chapter says so now, not at the cycle's end (§10.1).
                campaigns.campaign(d.campaign)?.let { c -> runCatching { campaigns.writeProgress(c) } }
                "Held for you: ${why.ifBlank { "the advisor held it" }}."
            }
            Outcome.KEEP -> landKeep(d, decided.copy(outcome = JournalOutcome.KEPT))
        }
    }

    /** What an advisor's run cost, in the campaign's log beside the units' spend (the X.2 review). */
    private fun keeperSpent(campaign: String, c: AiConnection, r: KeeperRun) {
        runCatching { campaigns.spentOn(campaign, c, r.usage, !r.priced, "the advisor") }
    }

    /**
     * Three drafts of one piece of work judged together (`X.md` §15): each gated alone; the survivors shown to one keeper as A,
     * B, C in an order code shuffles, writers withheld; the pick kept through the ordinary Keep, the others undone as not
     * picked. `none` undoes all three and says a merged draft is wanted (true); a hold holds them all.
     */
    suspend fun judgeThree(campaign: String, ids: List<String>, unitBrief: String): Boolean = judging.withLock {
        // Switched off this release (the X.5 review): each draft is judged alone, by the ordinary path.
        if (!ThreeWay.ENABLED) {
            ids.forEach { id -> draft(campaign, id)?.takeIf { it.state !in DraftState.SETTLED }?.let { withContext(Dispatchers.Main) { judgeNow(it) } } }
            return@withLock false
        }
        withContext(Dispatchers.Main) { judgeThreeNow(campaign, ids, unitBrief) }
    }

    private suspend fun judgeThreeNow(campaign: String, ids: List<String>, unitBrief: String): Boolean {
        val drafts = ids.mapNotNull { draft(campaign, it) }.filter { it.state !in DraftState.SETTLED && it.ops.isNotEmpty() }
        if (drafts.isEmpty()) return false
        val stored = ai.playbookStored(drafts.first().deck) ?: run {
            drafts.forEach { waits(it, DraftState.WAITING, "the playbook of ${it.deck} could not be read: the draft waits") }
            return false
        }
        val survivors = drafts.filter { d ->
            if (noCards()) {
                waitsForCards(d)
                return@filter false
            }
            val ctx = gateContext(d, stored) ?: run {
                waits(d, DraftState.WAITING, "the deck's brain could not be read whole, so the gates cannot run: the draft waits")
                return@filter false
            }
            val gates = KeepGates.judge(d, ctx)
            if (gates.isNotEmpty()) settle(d, DraftState.REFUSED, entryOf(d, JournalOutcome.REFUSED).copy(by = DecidedBy(gate = gates.first().gate), reasons = gates.map { it.toString().take(300) }.take(6)))
            gates.isEmpty()
        }
        if (!on()) return false
        if (survivors.size <= 1) {
            survivors.forEach { judgeNow(it) }
            return false
        }
        val labelled = ThreeWay.labelled(survivors, survivors.first().at)
        val pick = KeeperPick.choose(survivors.first(), keeperCandidates(campaign))
        val keeper = (pick as? KeeperPick.Result.Chosen)?.pick?.keepers?.firstOrNull()?.let { k -> ai.prefs.connections.firstOrNull { it.id == k.connection }?.let { if (k.model.isNotBlank()) it.copy(model = k.model) else it } }
        if (keeper == null) {
            survivors.forEach { waits(it, DraftState.AWAITING_KEEPER, "waiting for the advisor: no connection is set up for it") }
            return false
        }
        val facts = KeeperVerdict.Facts("three-${survivors.first().unit}", survivors.flatMap { d -> d.runs.map { it.ref } }.toSet(), emptySet(), settled = true)
        val run = withContext(Dispatchers.Default) { ai.keepVerdict(survivors.first(), KeeperBrief.Brief(ThreeWay.brief(labelled, unitBrief), facts), keeper) }
        keeperSpent(campaign, keeper, run)
        if (run.failed) {
            // The advisor failed, not held: the three wait for it, each said once.
            survivors.forEach { waits(it, DraftState.AWAITING_KEEPER, "waiting for the advisor: ${run.verdict.void}") }
            return false
        }
        val v = run.verdict
        val chosen = labelled.firstOrNull { it.first == v.pick }?.second
        val by = DecidedBy(keepers = listOf(v.keeper))
        when {
            v.outcome == Outcome.KEEP && chosen != null -> {
                landKeep(chosen, entryOf(chosen, JournalOutcome.KEPT).copy(by = by, reasons = v.reasons, relied = v.relied, sure = v.sure, sameModel = (pick as KeeperPick.Result.Chosen).pick.sameModel))
                labelled.filter { it.second !== chosen }.forEach { (label, d) ->
                    settle(d, DraftState.UNDONE, entryOf(d, JournalOutcome.UNDONE).copy(by = by, reasons = listOf("not picked: the advisor kept draft ${labelled.first { it.second === chosen }.first} of three; this was $label")))
                }
                return false
            }
            v.pick == "NONE" && v.void.isBlank() -> {
                survivors.forEach { d -> settle(d, DraftState.UNDONE, entryOf(d, JournalOutcome.UNDONE).copy(by = by, reasons = listOf("none of three picked: a merged draft is written next") + v.reasons.take(2))) }
                return true
            }
            else -> {
                survivors.forEach { d -> settle(d, DraftState.HELD, entryOf(d, JournalOutcome.HELD).copy(by = by, reasons = listOf(v.void.ifBlank { "the advisor held the three drafts" }) + v.reasons.take(2))) }
                return false
            }
        }
    }

    /**
     * A Keep into the playbook (`X.md` §5.9) — the advisor's, or the person's ([decided] is the decision, by keepers or a
     * reversal by the person): applied, saved, its lines checked again on the stored entries. It never waits while holding
     * anything (the X.1–X.3 review): a sitting, a busy engine or another job's claim on the playbook makes the draft WAIT with
     * its decision kept, nothing applied, judged again only once that has changed. Once it may land, the intent is journalled
     * first and the save, the check and the journal run past a cancellation under a brief claim on the playbook.
     */
    private suspend fun landKeep(d: Draft, decided: JournalEntry, recovered: JournalEntry? = null): String {
        if (!on()) return waits(d, DraftState.WAITING, "Heavy Swarm is off: the Keep lands when it is on again", WaitFor.READ, decided)
        if (ai.exams.sitsOn(d.deck)) return waits(d, DraftState.WAITING, "the deck's exam is sitting: the Keep waits until it ends", WaitFor.SITTING, decided)
        val checked = d.after.any { it.kind in CHECKED_KINDS }
        if (checked && noCards()) return waitsForCards(d, decided)
        if (checked && h.mapper.running != null) return waits(d, DraftState.WAITING, "the engine is busy, so the check at Keep cannot run: the Keep waits", WaitFor.ENGINE, decided)
        moment(Moment.KEEP_LANDS)
        val holder = "swarm-keep/${d.campaign}/${d.id}"
        val crews = ai.crews
        crews.jobsAlive += holder
        try {
            crews.board.take(holder, listOf(Claim("playbook:${d.deck}", write = true)), wait = false)?.let { why ->
                return waits(d, DraftState.WAITING, "the playbook is being written by another job ($why): the Keep waits", WaitFor.CLAIM, decided)
            }
            return withContext(NonCancellable) {
                // The switch read again with the claim held: a Keep never lands after Heavy Swarm was turned off.
                if (!on()) return@withContext waits(d, DraftState.WAITING, "Heavy Swarm is off: the Keep lands when it is on again", WaitFor.READ, decided)
                // And the deck: deleted while the advisor was asked, its playbook is never made again.
                if (d.deck in gone) return@withContext deckGone(d)
                if (recovered != null) recoverHeld(d.copy(decided = null, waitFor = ""), decided, recovered)
                else keepHeld(d.copy(decided = null, waitFor = ""), decided)
            }
        } finally {
            withContext(NonCancellable) { crews.board.release(holder) }
            crews.jobsAlive -= holder
        }
    }

    /**
     * A Keep whose entries landed before the app stopped (its KEEPING intent journalled), settled with the claim held: read
     * again under it, its lines checked as any Keep's; gone since, it is judged afresh.
     */
    private suspend fun recoverHeld(d: Draft, decided: JournalEntry, intent: JournalEntry): String {
        val stored = ai.playbookStored(d.deck) ?: return waits(d, DraftState.WAITING, "the playbook could not be read at Keep: the draft waits", WaitFor.READ)
        if (!KeepApply.landed(stored, intent.undo)) return waits(d, DraftState.WAITING, "its Keep's entries changed while it waited: judged again", WaitFor.READ)
        return proveAndSettle(d, decided, intent.undo, intent.items, intent.undo.map { it.id }, AiLearn(h, ai)) { u -> decided.copy(outcome = JournalOutcome.KEPT, undo = u) }
    }

    private suspend fun keepHeld(d: Draft, decided: JournalEntry): String {
        val learn = AiLearn(h, ai)
        val stored = ai.playbookStored(d.deck) ?: return waits(d, DraftState.WAITING, "the playbook could not be read at Keep: the draft waits", WaitFor.READ, decided)
        val applied = KeepApply.apply(stored, d, System.currentTimeMillis()).getOrElse { e ->
            settle(d, DraftState.REFUSED, refusal(decided, KeepGates.G7, e.message ?: "it could not be placed"))
            return "Refused: ${e.message}"
        }
        // The draft is WAITING with its decision before the intent is journalled (the independent review): a crash between the
        // save and the check leaves a draft the recovery path owns, never a HELD or UNDONE one whose entries are in the playbook.
        saveDraft(d.copy(state = DraftState.WAITING, decided = decided, waitFor = WaitFor.READ, waitedAt = 0))
        journalNow(d.campaign, decided.copy(outcome = JournalOutcome.WAITING, reasons = listOf(KeepJournal.KEEPING) + decided.reasons, undo = applied.undo, items = applied.items))
        learn.save(applied.book)
        return proveAndSettle(d, decided, applied.undo, applied.items, applied.ids.values.toList(), learn) { u ->
            decided.copy(outcome = JournalOutcome.KEPT, undo = u, items = applied.items)
        }
    }

    /** [decided] refused by [gate]: a gate's line, never the person's reversal or the advisor's. */
    private fun refusal(decided: JournalEntry, gate: String, why: String) =
        decided.copy(outcome = JournalOutcome.REFUSED, by = DecidedBy(gate = gate), reasons = listOf(why), reverses = null, agrees = null)

    /**
     * The check run again at Keep on the stored entries (§5.9), [LineCheck.MOST] lines a run: that run writes the Check record.
     * A line it does not prove is taken back out and the draft refused by G10; when the check cannot run (the Mapper busy),
     * the Keep is taken back and the draft waits. [entry] makes the journal's line from the undo as it stands after the check.
     */
    private suspend fun proveAndSettle(
        d: Draft, decided: JournalEntry, undo0: List<CrewWrite.EntryChange>, items: List<String>, ids: List<String>, learn: AiLearn,
        entry: (List<CrewWrite.EntryChange>) -> JournalEntry,
    ): String {
        val kept = ai.playbookStored(d.deck)
        val lines = ids.filter { id -> kept?.entry(id)?.kind in CHECKED_KINDS }
        fun takeBack(why: String): Boolean {
            val now = ai.playbookStored(d.deck) ?: run {
                // Not read, so not taken back: said, and the draft held — never journalled KEPT by a later judging.
                journalNow(d.campaign, decided.copy(outcome = JournalOutcome.HELD, by = DecidedBy(gate = KeepGates.G10), reasons = listOf("$why, and the playbook could not be read to take it back out"), undo = undo0, items = items, reverses = null, agrees = null))
                saveDraft(d.copy(state = DraftState.HELD, decided = null))
                return false
            }
            val back = KeepApply.undo(now, KeepApply.checkedSince(now, undo0)).getOrElse { err ->
                journalNow(d.campaign, decided.copy(outcome = JournalOutcome.HELD, by = DecidedBy(gate = KeepGates.G10), reasons = listOf("$why, and it could not be taken back out cleanly: ${err.message}"), undo = undo0, items = items, reverses = null, agrees = null))
                saveDraft(d.copy(state = DraftState.HELD))
                return false
            }
            learn.save(back)
            return true
        }
        if (lines.isNotEmpty()) {
            moment(Moment.KEEP_SAVED)
            val refused = lines.chunked(LineCheck.MOST).mapNotNull { chunk -> learn.check(d.deck, chunk).takeIf { it.isError || AiLearn.DECK_MOVED in it.content }?.let { it.summary.ifBlank { it.content } } }
            val after = ai.playbookStored(d.deck)
            val unproven = lines.filter { id -> after?.entry(id)?.checked != true }
            if (refused.isNotEmpty() && unproven.isNotEmpty()) {
                // The check could not run (the Mapper busy, the deck changing): taken back, and the draft judged again later.
                if (!takeBack("the check at Keep could not run")) return "Held: the check at Keep could not run, and the Keep could not be taken back."
                val engine = h.mapper.running != null
                return waits(d, DraftState.WAITING, "the check at Keep could not run (${refused.first().take(160)}): the Keep waits", if (engine) WaitFor.ENGINE else WaitFor.DECK, decided)
            }
            if (unproven.isNotEmpty()) {
                if (!takeBack("the check at Keep did not prove ${unproven.joinToString()}")) return "Held: the check failed and the Keep could not be taken back."
                settle(d, DraftState.REFUSED, refusal(decided, KeepGates.G10, "the check at Keep did not prove ${unproven.joinToString()}"))
                return "Refused: the check at Keep did not prove ${unproven.joinToString()}."
            }
        }
        val e = entry(KeepApply.checkedSince(ai.playbookStored(d.deck), undo0))
        settle(d, DraftState.KEPT, e)
        return if (e.reverses != null) "Kept." else "Kept by the advisor: ${ids.joinToString()}."
    }

    /**
     * The refused part of a draft written and journalled before the rest goes on without it (B1394): the app closing in between
     * finds the draft whole again, and what it then sets apart under the same name is this one, never a second.
     */
    private fun refuseApart(refused: Draft, gates: List<KeepGates.Refusal>) {
        val named = generateSequence(1) { it + 1 }.map { n -> refused.copy(id = if (n == 1) refused.id else "${refused.id}-$n") }
            .first { d -> draft(d.campaign, d.id)?.let { it.ops == d.ops } ?: true }
        saveDraft(named.copy(state = DraftState.REFUSED))
        val said = KeepJournal.settledBy(journal(named.campaign), named)
        if (said != null) saveDraft(named.copy(state = DraftState.REFUSED, entry = said.n))
        else settle(named, DraftState.REFUSED, entryOf(named, JournalOutcome.REFUSED).copy(by = DecidedBy(gate = gates.first().gate), reasons = gates.map { it.toString().take(300) }.take(6)))
    }

    private fun settle(d: Draft, state: String, e: JournalEntry) {
        val entry = journalNow(d.campaign, e)
        saveDraft(d.copy(state = state, entry = entry.n, decided = null, waitFor = ""))
    }

    private fun entryOf(d: Draft, outcome: JournalOutcome) = JournalEntry(
        n = 0, at = 0, campaign = d.campaign, draft = d.id, unit = d.unit, kind = d.kind, deck = d.deck, against = d.against,
        resource = d.resource, title = KeepJournal.title(d), summary = "${d.ops.size} change${if (d.ops.size == 1) "" else "s"}, ${d.runs.count { it.ok }} run${if (d.runs.count { it.ok } == 1) "" else "s"} passed",
        outcome = outcome, outside = d.outside, writer = d.writer, read = d.read,
    )

    /**
     * What the gates read (§5.3): the store as kept, and the deck's brain whole as Sleep reads it — its marks, archive, ledger
     * and checks, each view's states computed (G5). Null when the brain cannot be read: the gates fail closed and the draft
     * waits. Whoever asks has seen that there are cards ([noCards]).
     */
    private suspend fun gateContext(d: Draft, stored: Playbook): KeepGates.Context? {
        val courses = runCatching { ai.courses.courses().filter { it.deckId == d.deck } }.getOrDefault(emptyList())
        val (brain, reread) = ai.sleepView(d.deck) ?: return null
        val deck = deckOf(d.deck)
        val index = h.builder.index
        return KeepGates.Context(
            stored = stored,
            heldOut = { ref ->
                ref.startsWith("exam:") || ref.startsWith("sitting:") || (DbReplays.id(ref) != null && ReplayExam.heldFor(ref, courses))
            },
            // G8 against what the draft does not say of itself (the on-path review): the campaign's own deck, as its file holds
            // it — or, for a unit started by hand, the deck its hand campaign is named for. A draft naming another deck fails.
            scope = setOfNotNull((campaigns.campaign(d.campaign)?.deck ?: d.deck.takeIf { handCampaign(it) == d.campaign })?.let { "playbook:$it" }),
            states = reread(brain.copy(book = stored)).first.states,
            now = System.currentTimeMillis(),
            // G11: a seminar citation resolved against the deck's seminar as it is on this desk.
            seminars = { id -> SeminarCodec.read(ai.files.read(SeminarPaths.path(d.deck, id))) },
            brain = brain,
            reread = reread,
            matchups = heldTo(deck, listOfNotNull(d.against.takeIf { it.isNotBlank() }?.let { deckOf(it) }), index),
        )
    }

    /** [id] as kept: the builder's while it is open there, else the library's. */
    private suspend fun deckOf(id: String): Deck? =
        if (id == h.builder.deckId) h.builder.deck else h.deps.deckRepository.byId(id)?.entry?.deck

    /**
     * This desk's connections as the pick weighs them (§9): in the campaign's keeper order when it has one, then the panel's
     * first and the rest — never one the order does not hold before one it does.
     */
    internal fun keeperCandidates(campaign: String): List<KeeperPick.Candidate> {
        val all = ai.prefs.connections
        val order = campaigns.campaign(campaign)?.failover?.get("keeper").orEmpty()
        val first = ai.prefs.connection
        val ordered = order.mapNotNull { s -> all.firstOrNull { it.id == s.connection }?.let { c -> if (s.model.isNotBlank()) c.copy(model = s.model) else c } }
        // An order the person set is the whole list of who may decide (the provider mix): nothing is added after it.
        if (campaigns.campaign(campaign)?.ordersSet == true) return ordered.distinctBy { it.id }.map { KeeperPick.Candidate(it.id, it.provider, it.model) }
        val rest = (listOfNotNull(first) + all).filter { c -> ordered.none { it.id == c.id } }
        return (ordered + rest).distinctBy { it.id }.map { KeeperPick.Candidate(it.id, it.provider, it.model) }
    }

    /** The job [d]'s unit had, in the app's words, its opponent by its deck's name (B1392). */
    private suspend fun unitBriefOf(d: Draft): String {
        val them = d.against.takeIf { it.isNotBlank() }?.let { h.deps.deckRepository.byId(it)?.entry?.name }.orEmpty()
        return UnitJob.words(d.unitKind, OneLine.of(them).take(80))
    }

    private fun related(d: Draft, stored: Playbook): List<Play> {
        val cards = d.after.flatMap { it.allCards }.map { it.lowercase() }.toSet()
        return stored.entries.filter { p -> p.allCards.any { it.lowercase() in cards } }.take(KeeperBrief.MOST_RELATED)
    }

    private fun cardsOf(d: Draft): Map<String, String> {
        val index = h.builder.index
        return d.after.flatMap { it.allCards }.distinct().take(KeeperBrief.MOST_CARDS)
            .mapNotNull { n -> index.byName(n)?.let { c -> c.name to c.description } }.toMap()
    }

    /** The person's reasons when they reversed the advisor on drafts of the same kind: precedents, their words. */
    private fun precedents(d: Draft): List<String> =
        journal(d.campaign).let { all -> KeeperCalibration.precedents(all, KeeperCalibration.of(entryOf(d, JournalOutcome.WAITING))) }

    // ---- calibration and the phone (X.3) --------------------------------------------------------------------------

    /**
     * [campaign]'s calibration classes as they read now (§5.8): the person's resumes lift a pause from before them, and a
     * class the person paused by hand (`Class(pause)`) stays paused until they resume it. What the feed, the progress chapter
     * and H4 all read (the X.4 review), so the three never disagree.
     */
    fun classReadings(campaign: String): List<KeeperCalibration.Reading> {
        val log = campaigns.log(campaign)
        val all = journal(campaign)
        val classLog = log.filter { it.kind == CLASS_KIND }
        val resumed = classLog.filter { it.why == "resume" }.groupBy { it.part }.mapValues { (_, es) -> all.filter { it.at <= es.maxOf { e -> e.at } }.maxOfOrNull { it.n } ?: 0 }
        val byHand = classLog.groupBy { it.part }.mapValues { (_, es) -> es.maxBy { it.n }.why == "pause" }.filterValues { it }.keys
        val bar = campaigns.campaign(campaign)?.bar ?: 0.85
        return KeeperCalibration.read(all, bar, resumed).map { r ->
            if (r.cls.id in byHand && !r.paused) r.copy(paused = true, why = "you paused it") else r
        }
    }

    /** The classes paused now: by the person's checks, or by the person's own word, until resumed. */
    fun pausedClasses(campaign: String): Set<String> = classReadings(campaign).filter { it.paused }.map { it.cls.id }.toSet()

    /**
     * Today's spot check of [campaign] (§5.8): drawn once a day and kept in the campaign's log (`spot`), so what the person
     * does to a drawn entry never moves the draw under their phone (the X.4 review). What they had looked at when it was
     * drawn is never drawn.
     */
    fun spot(campaign: String): Set<Int> {
        val c = campaigns.campaign(campaign) ?: return emptySet()
        val day = campaigns.day(System.currentTimeMillis())
        campaigns.log(campaign).lastOrNull { it.kind == CampaignKinds.SPOT && it.target == day }?.let { e -> return e.drafts.mapNotNull { it.toIntOrNull() }.toSet() }
        val all = journal(campaign)
        val looked = KeeperCalibration.reviews(all).map { it.first.n }.toSet()
        val drawn = KeeperCalibration.sample(all, c.id, day, c.spotCheck, looked).map { it.n }
        if (drawn.isNotEmpty()) campaigns.append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.SPOT, target = day, drafts = drawn.map { it.toString() }) }
        return drawn.toSet()
    }

    /** Heavy Swarm as a paired phone is shown it (§10.2): bounded, words and states only. Read off the frame thread. */
    suspend fun feed(): SwarmFeed = withContext(Dispatchers.IO) { feedNow() }.also { shown = it }

    @Volatile private var shown: SwarmFeed? = null

    /**
     * The feed for a caller on the frame thread (the remote's own feed, built there): the last one read, and a fresh read
     * started off it (the X.4 review). What a phone signs is checked against [feed] read fresh, never this.
     */
    fun shownFeed(): SwarmFeed {
        // One read in flight, shared by every phone (the X.4 review): reads never pile up behind a slow disk.
        if (reading.compareAndSet(false, true)) work.launch {
            try {
                runCatching { feed() }
            } finally {
                reading.set(false)
            }
        }
        return shown ?: SwarmFeed(System.currentTimeMillis())
    }

    private val reading = AtomicBoolean(false)

    private fun feedNow(): SwarmFeed {
        val cs = campaigns.all()
        val rows = ArrayList<SwarmFeed.Row>()
        val drafts = ArrayList<SwarmFeed.DraftStatus>()
        val classes = ArrayList<SwarmFeed.ClassCard>()
        val cards = cs.map { c ->
            val v = campaigns.view(c.id)
            val all = journal(c.id)
            val standing = KeepJournal.standing(all)
            val reversed = all.mapNotNull { it.reverses }.toSet()
            SwarmFeed.shown(KeepJournal.decisions(all), standing, reversed).forEach { e -> rows += SwarmFeed.row(e, KeeperCalibration.of(e).id, e.n in reversed, standing[e.draft]) }
            val ds = draftsOf(c.id)
            ds.filter { it.state in setOf(DraftState.WAITING, DraftState.AWAITING_KEEPER, DraftState.HELD, DraftState.REFUSED) }
                .takeLast(SwarmFeed.MOST_DRAFTS).forEach { d -> drafts += SwarmFeed.DraftStatus(c.id, d.id, KeepJournal.title(d), d.state, d.entry) }
            classReadings(c.id).forEach { r ->
                val card = SwarmFeed.ClassCard(r.cls.id, r.words, r.paused, campaign = c.id)
                classes += card.copy(print = SwarmFeed.print(card))
            }
            val card = SwarmFeed.CampaignCard(
                c.id, c.name, c.deck, v.state, v.running.size, v.queued.size, spot = spot(c.id).sorted(),
                waiting = ds.count { it.state == DraftState.WAITING || it.state == DraftState.AWAITING_KEEPER },
                held = standing.values.count { it.outcome == JournalOutcome.HELD },
                spend = campaigns.today(c),
                counts = KeepJournal.counts(all).mapKeys { it.key.word },
                targets = campaigns.targets(c),
                review = Rests.page(v.state, ForReview.held(ds), campaigns.log(c.id)),
            )
            card.copy(print = SwarmFeed.print(card))
        }
        return SwarmFeed(System.currentTimeMillis(), cards, rows, drafts, classes, orders().keys.toList())
    }

    /** The failover orders saved on the desk, by name (§9): what a phone's Route may name. Connections only, never a key. */
    fun orders(): Map<String, List<RouteStep>> {
        val all = ai.prefs.connections
        fun first(maker: String) = (all.filter { KeeperPick.maker(it.provider, it.model) == maker } + all.filter { KeeperPick.maker(it.provider, it.model) != maker }).map { RouteStep(it.id) }
        return linkedMapOf(
            "Claude first" to first("anthropic"),
            "OpenAI first" to first("openai"),
            "Plans only" to all.filter { Spend.isPlan(it.provider) }.map { RouteStep(it.id) },
        ).filterValues { it.isNotEmpty() }
    }

    /** The row entry [n] of [campaign] is shown as now, with its draft's standing decision: what a phone's signature must match. */
    fun rowOf(campaign: String, n: Int): SwarmFeed.Row? {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return null
        return SwarmFeed.row(e, KeeperCalibration.of(e).id, all.any { it.reverses == n }, KeepJournal.standing(all)[e.draft])
    }

    /** Up to twenty decisions reversed together, signed over their rows as shown (§5.7). */
    suspend fun reverseBatch(campaign: String, ns: List<Int>, to: JournalOutcome, device: String, why: String, print: String, sampled: Set<Int> = emptySet()): String {
        val rows = withContext(Dispatchers.IO) { ns.map { rowOf(campaign, it) } }
        if (rows.any { it == null }) return "Not every one of those decisions is here."
        if (SwarmFeed.batchPrint(rows.filterNotNull()) != print) return STALE
        val said = ArrayList<String>()
        // Each checked again under the lock against the row as signed, so one that moved meanwhile is refused alone.
        for ((n, row) in ns.zip(rows)) said += "$n: " + reverse(campaign, n, to, device, why, sampled = n in sampled, print = row!!.print)
        return said.joinToString("\n")
    }

    /**
     * A steer mark from the person (§10.3), applied by the desk: a `steer` line in the campaign's log, a gain where work goes,
     * and a WRONG with words kept as the person's own correction in the playbook — their words, never reworded.
     */
    fun steer(campaign: String, deck: String, target: String, mark: String, words: String): String {
        val c = campaigns.campaign(campaign) ?: return "No campaign $campaign on this desk."
        if (c.deck != deck) return "That campaign studies another deck."
        if (mark !in RemoteMessages.STEER_MARKS) return "No mark '$mark'."
        if (campaigns.targets(c).none { it.id == target }) return "Nothing called '${target.take(80)}' is studied in that campaign: choose one of its parts."
        val view = campaigns.view(campaign)
        val e = campaigns.append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.STEER, target = target.take(200), part = mark, why = words.take(2_000), cycle = view.cycle) }
        if (mark == Steer.WRONG && words.isNotBlank()) {
            val draft = Steer.correction(words, target, e.n, campaigns.day(e.at))
            val said = AiLearn(h, ai).keep(deck, listOf(draft))
            // Said as kept only when the playbook holds them (the on-path review): never claimed from the call alone.
            val kept = ai.playbookStored(deck)?.entries?.any { p -> p.title == draft.title && p.sources.any { it.note == "steer:${e.n}" } } == true
            return if (kept) "Marked wrong; your words are kept as your own." else "Marked wrong. Your words could not be kept in the playbook: $said"
        }
        return "Marked ${mark.lowercase()}."
    }

    /** A saved order named by the phone (§9): the campaign's units start on it from now; running ones finish where they are. */
    fun route(campaign: String, order: String): String {
        val c = campaigns.campaign(campaign) ?: return "No campaign $campaign on this desk."
        val steps = orders()[order] ?: return "No order called '$order' is saved on this desk."
        campaigns.save(c.copy(failover = c.failover + ("worker" to steps) + ("keeper" to steps)))
        return "Units start on '$order' from now."
    }

    /** A class paused or resumed by the person (§5.8): a line of the campaign's log, never a threshold moved. */
    fun cls(campaign: String, cls: String, op: String): String {
        if (campaigns.campaign(campaign) == null) return "No campaign $campaign on this desk."
        val k = KeeperCalibration.of(cls) ?: return "No class '$cls'."
        campaigns.append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CLASS_KIND, part = k.id, why = op) }
        return if (op == "resume") "${k.words}: the advisor decides again." else "${k.words}: held for you."
    }

    // ---- the person's review --------------------------------------------------------------------------------------

    /**
     * The person reverses entry [n] of [campaign] to [to] (keep or undo), from [device] with [why] (`X.md` §5.7). A reversed
     * Keep takes the undo back if the store allows and flags what was built on it; a reversed Undo or Hold runs the gates on
     * today's stores before it applies — the person's word never lifts G1–G5. Its outcome in words. [law] is asked once it is
     * its turn, for one who may not decide everything the person may: why not, in words.
     */
    suspend fun reverse(campaign: String, n: Int, to: JournalOutcome, device: String, why: String, sampled: Boolean = false, print: String? = null, law: suspend () -> String? = { null }): String = judging.withLock {
        // A phone's signature is checked under the lock (the X.4 review): a decision that moved since — a Keep at the desk,
        // another phone — is refused, never applied on top of what the phone showed.
        if (print != null) {
            val row = withContext(Dispatchers.IO) { rowOf(campaign, n) } ?: return@withLock "No entry $n."
            if (row.print != print) return@withLock STALE
        }
        law()?.let { return@withLock it }
        withContext(Dispatchers.Main) { reverseNow(campaign, n, to, device, why, sampled) }
    }

    private suspend fun reverseNow(campaign: String, n: Int, to: JournalOutcome, device: String, why: String, sampled: Boolean = false): String {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return "No entry $n."
        val standing = KeepJournal.standing(all)[e.draft] ?: e
        var d = draft(campaign, e.draft) ?: return "The draft of entry $n is gone."
        // The person's own Keep still waiting to land (a sitting, the claim, the engine) is theirs to withdraw (the on-path
        // review): it goes back to where it stood, and lands no more.
        if (to != JournalOutcome.KEPT && d.decided?.reverses != null && d.state in WAITS) {
            // Never while its Keep is landing (the independent review): its entries may be in the playbook already.
            if (KeepJournal.keeping(all, d.id) != null) return "Your Keep of entry $n is landing now: undo it once it has."
            val back = when (standing.outcome) {
                JournalOutcome.UNDONE -> DraftState.UNDONE
                JournalOutcome.REFUSED -> DraftState.REFUSED
                JournalOutcome.KEPT -> DraftState.KEPT
                else -> DraftState.HELD
            }
            saveDraft(d.copy(state = back, decided = null, waitFor = ""))
            d = draft(campaign, e.draft) ?: return "The draft of entry $n is gone."
            if (to == standing.outcome) return "Your Keep is withdrawn before it landed: entry $n stays ${standing.outcome.word}."
        }
        if (to == standing.outcome) return "Entry $n is already ${standing.outcome.word}."
        // A store write (an undo of a Keep, a Keep) under the playbook's claim and past a cancellation, like the advisor's.
        // A HELD row from an undo that failed (or a Keep that could not be taken back) left its entries in the playbook:
        // undoing it takes them out, or says it could not (the on-path review) — never "Undone" with them still there.
        val left = to == JournalOutcome.UNDONE && standing.outcome == JournalOutcome.HELD && standing.undo.isNotEmpty() &&
            withContext(Dispatchers.IO) { ai.playbookStored(d.deck) }.let { it == null || KeepApply.leftIn(it, standing.undo) }
        val writes = (to == JournalOutcome.UNDONE && standing.outcome == JournalOutcome.KEPT) || to == JournalOutcome.KEPT || left
        if (!writes) {
            // A held or refused draft the person undoes: settled as undone, nothing written to a store.
            if (to != JournalOutcome.UNDONE) return "Entry $n is ${standing.outcome.word}: keep it or undo it."
            val r = journalNow(campaign, KeepJournal.reversal(all, standing, JournalOutcome.UNDONE, device, why, System.currentTimeMillis(), sampled = sampled))
            saveDraft(d.copy(state = DraftState.UNDONE, entry = r.n))
            return "Undone."
        }
        if (ai.exams.sitsOn(d.deck)) return "The deck's exam is sitting, and reads the playbook: try again once it ends."
        if (to == JournalOutcome.KEPT) return keepByHand(campaign, d, standing, device, why, sampled)
        // Taking a Keep back: never waiting on the claim (the X.1–X.3 review) — busy, the person is told to try again.
        val holder = "swarm-keep/$campaign/${d.id}"
        ai.crews.jobsAlive += holder
        try {
            ai.crews.board.take(holder, listOf(Claim("playbook:${d.deck}", write = true)), wait = false)?.let { return "The playbook is being written by another job: try again in a moment. ($it)" }
            return withContext(NonCancellable) { undoKeep(campaign, d, standing, device, why, sampled) }
        } finally {
            withContext(NonCancellable) { ai.crews.board.release(holder) }
            ai.crews.jobsAlive -= holder
        }
    }

    /** The person takes back a Keep (§5.7): its undo, if the store allows, and what was built on it flagged. */
    private fun undoKeep(campaign: String, d: Draft, standing: JournalEntry, device: String, why: String, sampled: Boolean = false): String {
        val learn = AiLearn(h, ai)
        val all = journal(campaign)
        val now = System.currentTimeMillis()
        val book = ai.playbookStored(d.deck) ?: return "The playbook cannot be read."
        val back = KeepApply.undo(book, standing.undo).getOrElse { err ->
            // The HELD row keeps the undo it could not apply: a later Keep sees its entries are still there (stillIn).
            journalNow(campaign, KeepJournal.reversal(all, standing, JournalOutcome.HELD, device, "$why — could not undo cleanly: ${err.message}", now, undo = standing.undo, items = standing.items))
            saveDraft(d.copy(state = DraftState.HELD))
            return "Could not undo cleanly: ${err.message}"
        }
        learn.save(back)
        val r = journalNow(campaign, KeepJournal.reversal(all, standing, JournalOutcome.UNDONE, device, why, now, sampled = sampled))
        saveDraft(d.copy(state = DraftState.UNDONE, entry = r.n))
        val built = KeepJournal.builtOn(all, standing.n)
        return "Undone." + if (built.isNotEmpty()) " Built on it: entries ${built.joinToString()} — they are flagged to check again." else ""
    }

    /**
     * The person keeps what the advisor undid or held (§5.7): the gates run again on today's stores — their word never lifts
     * one — and the kept lines are checked again on the stored entries, as the advisor's Keep is (the X.1 review).
     */
    private suspend fun keepByHand(campaign: String, d: Draft, standing: JournalEntry, device: String, why: String, sampled: Boolean = false): String {
        if (ai.deckIsGone(d.deck)) return "Not kept: its deck is not in the library any more. The draft stays as it is."
        val stored = ai.playbookStored(d.deck) ?: return "The playbook cannot be read."
        // An undo that failed left its entries in the playbook: keeping it again would write them twice.
        if (KeepApply.stillIn(stored, standing.undo) || KeepApply.stillIn(stored, KeepJournal.lastUndo(journal(campaign), d.id))) {
            return "Not kept: its entries are still in the playbook from before. Undo them there first."
        }
        if (noCards()) return "Not kept: the app is still reading its cards, so the gates cannot run. Try again in a moment."
        val ctx = gateContext(d, stored) ?: return "Not kept: the deck's brain could not be read whole, so the gates cannot run."
        val gates = KeepGates.judge(d, ctx)
        if (gates.isNotEmpty()) return "Not kept: ${gates.first()} still refuses it, and your word does not lift a gate."
        // The person's decision, carried as theirs through any wait: it lands as their reversal, never one the advisor makes.
        val decided = KeepJournal.reversal(journal(campaign), standing, JournalOutcome.KEPT, device, why, System.currentTimeMillis(), sampled = sampled)
        return landKeep(d, decided)
    }

    /**
     * A phone's agreement, signed over the row it showed: the print worked out again and the line written under the journal's
     * lock (the on-path review), so a decision that moved since is refused, never agreed with on top of what the phone showed.
     */
    suspend fun agreeSigned(campaign: String, n: Int, device: String, sampled: Boolean, print: String): Result<String> = judging.withLock {
        withContext(Dispatchers.IO) {
            val row = rowOf(campaign, n) ?: return@withContext Result.failure(IllegalStateException("No decision $n in that campaign."))
            if (row.print != print) return@withContext Result.failure(IllegalStateException(STALE))
            agree(campaign, n, device, sampled)
            Result.success("Agreed.")
        }
    }

    /** The person opened entry [n] and agreed with it: a line of its own, counted for calibration. */
    fun agree(campaign: String, n: Int, device: String = DecidedBy.DESK, sampled: Boolean = false) {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return
        journalNow(campaign, KeepJournal.agreement(all, e, device, System.currentTimeMillis(), sampled))
    }

    companion object {
        /** The start of every unit's crew conversation: what the host knows a swarm's writes by. */
        const val PREFIX = "swarm-"

        /** The start of a hand campaign's id: a unit started at the desk by hand, with a log and no campaign file. */
        const val HAND = "desk-"

        /** Why a draft waits while the app has not read its cards. */
        const val NO_CARDS = "the app is still reading its cards: the draft waits"

        /** How soon the hand's drafts are looked at again while there are no cards. */
        private const val CARDS_MS = 2_000L

        private val WAITS = setOf(DraftState.WAITING, DraftState.AWAITING_KEEPER)

        /** Why a draft is held whose Keep the app ended in, where what stands under its entry's id reads otherwise. */
        const val NOT_AS_KEPT = "the app ended while this was being kept, and the playbook's entry under its id does not read as it was kept: it may be your own. Held for you"
        /** Said when a campaign's own file cannot be read: its drafts are held, never refused by G8. */
        const val CAMPAIGN_UNREADABLE = "its campaign's file could not be read, so its scope cannot be checked: its drafts are held for you"

        /** A unit that did not run because its draft was already settled. */
        const val SETTLED = "its draft was already settled, so it was not written again"

        /** Said when a phone's signed screen no longer matches the desk: it moved, or the phone shows it as an older version does. */
        const val STALE = "That decision is not as your phone showed it: open the journal again. If this keeps happening, update Neue on your phone."

        /** A class paused or resumed by the person, in the campaign's log. */
        const val CLASS_KIND = "class"

        /** The writes a unit makes that become drafts; every other write of a unit's crew is refused by the host. */
        val DRAFTED = setOf("playbook_write", "playbook_check")
        const val UNIT_MINUTES = 60
        const val UNIT_WAIT = 75L * 60_000L
        val CHECKED_KINDS = setOf(Play.Kind.LINE)

        /** Kinds G10 holds to a check no unit can run in this release: a unit's write of one is refused at once. */
        val UNCHECKABLE_HERE = setOf(Play.Kind.DECISION, Play.Kind.RULING)

        /** Said when a unit's crew writes with no unit at work: a campaign stopped, an app restarted. */
        const val ORPHAN = "This Heavy Swarm unit's campaign is not running here: nothing is written."

        /** The crew conversation of the agent asking, when it is a swarm unit's; null for everything else. */
        suspend fun crewHere(): String? = currentCoroutineContext()[CrewRun]?.crew?.takeIf { it.startsWith(PREFIX) }
    }
}

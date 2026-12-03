package com.kaiharimoto.neue.ai.swarm

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.ReplayExam
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Conflicts
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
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
import com.kaiharimoto.mastertool.core.ai.swarm.measure.ThreeWay
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.playbookStored
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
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
        synchronized(fileLock) { ai.files.write(SwarmPaths.draft(d.campaign, d.id), DraftCodec.write(d)) }
        revision++
    }

    fun journal(campaign: String): List<JournalEntry> = KeepJournal.read(ai.files.read(SwarmPaths.journal(campaign)))

    private fun append(e: JournalEntry) {
        synchronized(fileLock) {
            val f = file(SwarmPaths.journal(e.campaign))
            f.parentFile?.mkdirs()
            f.appendText(KeepJournal.line(e))
        }
        revision++
    }

    /** Every campaign with a folder on this desk. */
    fun campaignIds(): List<String> = file(SwarmPaths.ROOT).listFiles().orEmpty().filter { it.isDirectory }.map { it.name }.sorted()

    // ---- a unit, started by hand (X.1) ---------------------------------------------------------------------------

    /** The campaign a unit started by hand at the desk belongs to, one a deck. */
    fun handCampaign(deck: String) = "desk-" + AiMemory.safeId(deck)

    /**
     * One `study-line` unit on [deck], started by the person at the desk (X.1): an ordinary crew of one worker in a
     * conversation of its own, under a profile with destructive Off, writing drafts only; its draft judged once it ends.
     * Returns what came of it in words.
     */
    fun studyLine(deck: String, focus: String) {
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
        if (!ai.prefs.heavySwarm) return "Heavy Swarm is off."
        if (!ai.crews.here) return "A campaign's units run on the desk."
        val connection = ai.prefs.connection ?: return "No connection is set up."
        val at = System.currentTimeMillis()
        val r = runUnit(campaign, deck, "u$at", studyLineBrief(focus), connection, null)
        r.failure.takeIf { it.isNotBlank() && r.draft == null }?.let { return it }
        val ended = r.draft ?: return "The unit drafted nothing."
        if (ended.ops.isEmpty()) {
            saveDraft(ended.copy(state = DraftState.UNDONE))
            return "The unit drafted nothing."
        }
        saveDraft(ended.copy(state = DraftState.WAITING))
        return judge(campaign, ended.id)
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
    ): UnitResult {
        val at = System.currentTimeMillis()
        val conversation = PREFIX + AiMemory.safeId(campaign) + "-" + AiMemory.safeId(unitId) + "-" + at
        val start = (carried ?: Draft(
            id = unitId, campaign = campaign, unit = unitId, role = Roles.WORKER.name, at = at, resource = "playbook:$deck", deck = deck,
        )).copy(writer = Who(connection.id, connection.provider, connection.model), state = DraftState.OPEN, against = against.ifBlank { carried?.against.orEmpty() }, unitKind = unitKind.ifBlank { carried?.unitKind.orEmpty() })
        val unit = SwarmUnit(campaign, unitId, deck, conversation, brief, start, ::saveDraft)
        saveDraft(start)
        units[conversation] = unit
        var state: TaskState? = null
        var failure = ""
        var task = ""
        val crews = ai.crews
        try {
            crews.begin(conversation, unitProfile(deck))
            val s = crews.spawn(
                caller = null, conversation = conversation, role = Roles.WORKER, brief = brief, steps = null, mode = AiSession.MODE_SWARM,
                connection = connection, claims = listOf(Claim("playbook:$deck", write = true)),
            )
            task = s.task ?: return UnitResult(unit.draft, null, "The unit could not start: ${s.refused ?: "no reason given"}.", Usage(), false, conversation, "")
            began(conversation, task)
            val v = try {
                crews.of(conversation).wait(listOf(task), all = true, timeoutMs = UNIT_WAIT, waiter = CrewEntry.ROOT).singleOrNull()
            } catch (c: CancellationException) {
                withContext(NonCancellable) { crews.of(conversation).cancel(listOf(task)) }
                throw c
            }
            state = v?.state
            failure = v?.why.orEmpty()
            // A unit's crew never goes on by itself: whatever did not end is cancelled, so nothing takes it up again.
            if (state != TaskState.DONE) crews.of(conversation).cancel(listOf(task))
            unit.outside(crews.reviews.outsideOf(conversation, task))
        } finally {
            units.remove(conversation)
        }
        val snap = crews.of(conversation).snapshot()
        return UnitResult(unit.draft, state, failure, snap.spent, snap.unpriced, conversation, task)
    }

    /** A unit's profile (`X.md` §6): its deck, writing drafts, the web for reading, destructive Off, never asking, no resume. */
    fun unitProfile(deck: String): RunProfile = RunProfile.preset(RunProfile.OVERNIGHT, deck = deck).copy(
        name = "heavy-swarm",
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
        withContext(Dispatchers.Main) { judgeNow(d) }
    }

    private suspend fun judgeNow(d: Draft): String {
        val stored = ai.playbookStored(d.deck) ?: return "The playbook of ${d.deck} cannot be read: the draft waits."
        val gates = KeepGates.judge(d, gateContext(d, stored))
        val base = entryOf(d, JournalOutcome.REFUSED)
        if (gates.isNotEmpty()) {
            settle(d, DraftState.REFUSED, base.copy(by = DecidedBy(gate = gates.first().gate), reasons = gates.map { it.toString().take(300) }.take(6)))
            return "Refused by ${gates.first()}"
        }
        val candidates = Conflicts.candidates(d, stored)
        // H4: a class the person's checks paused holds its drafts for them (§5.8).
        val cls = KeeperCalibration.of(base)
        if (pausedClasses(d.campaign).contains(cls.id)) {
            settle(d, DraftState.HELD, base.copy(outcome = JournalOutcome.HELD, reasons = listOf("${cls.words} is paused by your checks: held for you")))
            return "Held for you: its class is paused."
        }
        val pick = KeeperPick.choose(d, keeperCandidates())
        if (pick is KeeperPick.Result.None) {
            // When the advisor's connections run out, drafts wait: nothing is auto-kept, by time or by count.
            saveDraft(d.copy(state = DraftState.AWAITING_KEEPER))
            return "Waiting for the advisor: ${pick.why}."
        }
        val chosen = (pick as KeeperPick.Result.Chosen).pick
        val brief = KeeperBrief.of(
            d, unitBriefOf(d), candidates,
            related = related(d, stored), cards = cardsOf(d), precedents = precedents(d),
        )
        val verdicts = chosen.keepers.map { k ->
            val c = ai.prefs.connections.firstOrNull { it.id == k.connection }
            if (c == null) Verdict(Outcome.HOLD, void = "the advisor's connection is gone") else withContext(Dispatchers.Default) { ai.keepVerdict(d, brief, c) }
        }
        val (outcome, why) = KeeperVerdict.combine(verdicts)
        val decided = base.copy(
            by = DecidedBy(keepers = verdicts.map { it.keeper }), reasons = verdicts.flatMap { it.reasons }.take(8).let { if (why.isNotBlank()) it + why else it },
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
            Outcome.KEEP -> keep(d, decided)
        }
    }

    /**
     * Three drafts of one piece of work judged together (`X.md` §15): each gated alone; the survivors shown to one keeper as A,
     * B, C in an order code shuffles, writers withheld; the pick kept through the ordinary Keep, the others undone as not
     * picked. `none` undoes all three and says a merged draft is wanted (true); a hold holds them all.
     */
    suspend fun judgeThree(campaign: String, ids: List<String>, unitBrief: String): Boolean = judging.withLock {
        withContext(Dispatchers.Main) { judgeThreeNow(campaign, ids, unitBrief) }
    }

    private suspend fun judgeThreeNow(campaign: String, ids: List<String>, unitBrief: String): Boolean {
        val drafts = ids.mapNotNull { draft(campaign, it) }.filter { it.state !in DraftState.SETTLED && it.ops.isNotEmpty() }
        if (drafts.isEmpty()) return false
        val stored = ai.playbookStored(drafts.first().deck) ?: return false
        val survivors = drafts.filter { d ->
            val gates = KeepGates.judge(d, gateContext(d, stored))
            if (gates.isNotEmpty()) settle(d, DraftState.REFUSED, entryOf(d, JournalOutcome.REFUSED).copy(by = DecidedBy(gate = gates.first().gate), reasons = gates.map { it.toString().take(300) }.take(6)))
            gates.isEmpty()
        }
        if (survivors.size <= 1) {
            survivors.forEach { judgeNow(it) }
            return false
        }
        val labelled = ThreeWay.labelled(survivors, survivors.first().at)
        val pick = KeeperPick.choose(survivors.first(), keeperCandidates())
        val keeper = (pick as? KeeperPick.Result.Chosen)?.pick?.keepers?.firstOrNull()?.let { k -> ai.prefs.connections.firstOrNull { it.id == k.connection } }
        if (keeper == null) {
            survivors.forEach { saveDraft(it.copy(state = DraftState.AWAITING_KEEPER)) }
            return false
        }
        val facts = KeeperVerdict.Facts("three-${survivors.first().unit}", survivors.flatMap { d -> d.runs.map { it.ref } }.toSet(), emptySet(), settled = true)
        val v = withContext(Dispatchers.Default) { ai.keepVerdict(survivors.first(), KeeperBrief.Brief(ThreeWay.brief(labelled, unitBrief), facts), keeper) }
        val chosen = labelled.firstOrNull { it.first == v.pick }?.second
        val by = DecidedBy(keepers = listOf(v.keeper))
        when {
            v.outcome == Outcome.KEEP && chosen != null -> {
                keep(chosen, entryOf(chosen, JournalOutcome.KEPT).copy(by = by, reasons = v.reasons, relied = v.relied, sure = v.sure, sameModel = (pick as KeeperPick.Result.Chosen).pick.sameModel))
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

    /** A kept draft into the playbook (`X.md` §5.9): applied, saved, its lines checked again on the stored entries. */
    private suspend fun keep(d: Draft, decided: JournalEntry): String {
        val learn = AiLearn(h, ai)
        val stored = ai.playbookStored(d.deck) ?: return "The playbook cannot be read: the draft waits."
        val applied = KeepApply.apply(stored, d, System.currentTimeMillis()).getOrElse { e ->
            settle(d, DraftState.REFUSED, decided.copy(outcome = JournalOutcome.REFUSED, by = DecidedBy(gate = KeepGates.G7), reasons = listOf(e.message ?: "it could not be placed")))
            return "Refused: ${e.message}"
        }
        learn.save(applied.book)
        // The check run again at Keep, on the stored entry: that run is what writes the Check record. A line it does not prove
        // is taken back out, and the draft refused by G10.
        val lines = applied.ids.values.filter { id -> applied.book.entry(id)?.kind in CHECKED_KINDS }
        if (lines.isNotEmpty()) {
            learn.check(d.deck, lines)
            val after = ai.playbookStored(d.deck)
            val unproven = lines.filter { id -> after?.entry(id)?.checked != true }
            if (unproven.isNotEmpty()) {
                val back = after?.let { KeepApply.undo(it, applied.undo.map { c -> c.copy(after = it.entry(c.id)?.let(DraftCodec::encode) ?: c.after) }).getOrNull() }
                back?.let(learn::save)
                settle(d, DraftState.REFUSED, decided.copy(outcome = JournalOutcome.REFUSED, by = DecidedBy(gate = KeepGates.G10), reasons = listOf("the check at Keep did not prove ${unproven.joinToString()}")))
                return "Refused: the check at Keep did not prove ${unproven.joinToString()}."
            }
        }
        val now = ai.playbookStored(d.deck)
        val undo = applied.undo.map { c -> c.copy(after = now?.entry(c.id)?.let(DraftCodec::encode) ?: c.after) }
        settle(d, DraftState.KEPT, decided.copy(outcome = JournalOutcome.KEPT, undo = undo, items = applied.items))
        return "Kept by the advisor: ${applied.ids.values.joinToString()}."
    }

    private fun settle(d: Draft, state: String, e: JournalEntry) {
        val all = journal(d.campaign)
        val entry = e.copy(n = KeepJournal.next(all), at = System.currentTimeMillis())
        append(entry)
        saveDraft(d.copy(state = state, entry = entry.n))
    }

    private fun entryOf(d: Draft, outcome: JournalOutcome) = JournalEntry(
        n = 0, at = 0, campaign = d.campaign, draft = d.id, unit = d.unit, kind = d.kind, deck = d.deck, against = d.against,
        resource = d.resource, title = KeepJournal.title(d), summary = "${d.ops.size} change${if (d.ops.size == 1) "" else "s"}, ${d.runs.count { it.ok }} run${if (d.runs.count { it.ok } == 1) "" else "s"} passed",
        outcome = outcome, outside = d.outside, writer = d.writer, read = d.read,
    )

    private fun gateContext(d: Draft, stored: Playbook): KeepGates.Context {
        val courses = runCatching { ai.courses.courses().filter { it.deckId == d.deck } }.getOrDefault(emptyList())
        return KeepGates.Context(
            stored = stored,
            heldOut = { ref ->
                ref.startsWith("exam:") || ref.startsWith("sitting:") || (DbReplays.id(ref) != null && ReplayExam.heldFor(ref, courses))
            },
            scope = setOf("playbook:${d.deck}"),
            now = System.currentTimeMillis(),
            // G11: a seminar citation resolved against the deck's seminar as it is on this desk.
            seminars = { id -> SeminarCodec.read(ai.files.read(SeminarPaths.path(d.deck, id))) },
        )
    }

    /** This desk's connections as the pick weighs them: the panel's first, then the rest in the person's order. */
    private fun keeperCandidates(): List<KeeperPick.Candidate> {
        val all = ai.prefs.connections
        val first = ai.prefs.connection
        return (listOfNotNull(first) + all.filter { it.id != first?.id }).map { KeeperPick.Candidate(it.id, it.provider, it.model) }
    }

    private fun unitBriefOf(d: Draft): String = "Study the deck's lines for its playbook (a study-line unit)."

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

    /** The classes paused now: by the person's checks, or by the person's own word (`Class(pause)`), until resumed. */
    fun pausedClasses(campaign: String): Set<String> {
        val log = campaigns.log(campaign)
        val classLog = log.filter { it.kind == CLASS_KIND }
        val resumed = classLog.filter { it.why == "resume" }.groupBy { it.part }.mapValues { (_, es) -> journalAt(campaign, es.maxOf { it.at }) }
        val byHand = classLog.groupBy { it.part }.mapValues { (_, es) -> es.maxBy { it.n }.why == "pause" }.filterValues { it }.keys
        val bar = campaigns.campaign(campaign)?.bar ?: 0.85
        return KeeperCalibration.read(journal(campaign), bar, resumed).filter { it.paused }.map { it.cls.id }.toSet() + byHand
    }

    /** The journal's last entry number at [at]: where a resume lifts a class's past from. */
    private fun journalAt(campaign: String, at: Long): Int = journal(campaign).filter { it.at <= at }.maxOfOrNull { it.n } ?: 0

    /** Heavy Swarm as a paired phone is shown it (§10.2): bounded, words and states only. */
    fun feed(): SwarmFeed {
        val cs = campaigns.all()
        val rows = ArrayList<SwarmFeed.Row>()
        val drafts = ArrayList<SwarmFeed.DraftStatus>()
        val cards = cs.map { c ->
            val v = campaigns.view(c.id)
            val all = journal(c.id)
            val standing = KeepJournal.standing(all)
            val reversed = all.mapNotNull { it.reverses }.toSet()
            all.filter { it.agrees == null }.takeLast(SwarmFeed.MOST_ROWS).forEach { e -> rows += SwarmFeed.row(e, KeeperCalibration.of(e).id, e.n in reversed) }
            drafts(c.id).filter { it.state in setOf(DraftState.WAITING, DraftState.AWAITING_KEEPER, DraftState.HELD, DraftState.REFUSED) }
                .takeLast(SwarmFeed.MOST_DRAFTS).forEach { d -> drafts += SwarmFeed.DraftStatus(c.id, d.id, KeepJournal.title(d), d.state, d.entry) }
            val spot = KeeperCalibration.sample(all, c.id, campaigns.day(System.currentTimeMillis()), c.spotCheck).map { it.n }
            val card = SwarmFeed.CampaignCard(
                c.id, c.name, c.deck, v.state, v.running.size, v.queued.size, spot = spot,
                waiting = drafts(c.id).count { it.state == DraftState.WAITING || it.state == DraftState.AWAITING_KEEPER },
                held = standing.values.count { it.outcome == JournalOutcome.HELD },
                spend = campaigns.today(c),
                counts = KeepJournal.counts(all).mapKeys { it.key.word },
            )
            card.copy(print = SwarmFeed.print(card))
        }
        val classes = cs.firstOrNull()?.let { c ->
            val paused = pausedClasses(c.id)
            KeeperCalibration.read(journal(c.id), c.bar).map { r ->
                val card = SwarmFeed.ClassCard(r.cls.id, r.words, r.cls.id in paused)
                card.copy(print = SwarmFeed.print(card))
            }
        }.orEmpty()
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

    /** The row entry [n] of [campaign] is shown as now: what a phone's signature must match. */
    fun rowOf(campaign: String, n: Int): SwarmFeed.Row? {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return null
        return SwarmFeed.row(e, KeeperCalibration.of(e).id, all.any { it.reverses == n })
    }

    /** Up to twenty decisions reversed together, signed over their rows as shown (§5.7). */
    suspend fun reverseBatch(campaign: String, ns: List<Int>, to: JournalOutcome, device: String, why: String, print: String): String {
        val rows = ns.map { rowOf(campaign, it) ?: return "No entry $it." }
        if (SwarmFeed.batchPrint(rows) != print) return "Those decisions are not the ones your phone showed: open the journal again."
        val said = ArrayList<String>()
        for (n in ns) said += "$n: " + reverse(campaign, n, to, device, why)
        return said.joinToString("\n")
    }

    /**
     * A steer mark from the person (§10.3), applied by the desk: a `steer` line in the campaign's log, a gain where work goes,
     * and a WRONG with words kept as the person's own correction in the playbook — their words, never reworded.
     */
    fun steer(campaign: String, deck: String, target: String, mark: String, words: String): String {
        val c = campaigns.campaign(campaign) ?: return "No campaign $campaign on this desk."
        if (c.deck != deck) return "That campaign studies another deck."
        val view = campaigns.view(campaign)
        val e = campaigns.append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.STEER, target = target.take(200), part = mark, why = words.take(2_000), cycle = view.cycle) }
        if (mark == Steer.WRONG && words.isNotBlank()) {
            val said = AiLearn(h, ai).keep(deck, listOf(Steer.correction(words, target, e.n, campaigns.day(e.at))))
            return "Marked wrong; your words are kept as your own: $said"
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
        val k = KeeperCalibration.of(cls) ?: return "No class '$cls'."
        campaigns.append(campaign) { n -> CampaignEntry(n, System.currentTimeMillis(), CLASS_KIND, part = k.id, why = op) }
        return if (op == "resume") "${k.words}: the advisor decides again." else "${k.words}: held for you."
    }

    // ---- the person's review --------------------------------------------------------------------------------------

    /**
     * The person reverses entry [n] of [campaign] to [to] (keep or undo), from [device] with [why] (`X.md` §5.7). A reversed
     * Keep takes the undo back if the store allows and flags what was built on it; a reversed Undo or Hold runs the gates on
     * today's stores before it applies — the person's word never lifts G1–G5. Its outcome in words.
     */
    suspend fun reverse(campaign: String, n: Int, to: JournalOutcome, device: String, why: String): String = judging.withLock {
        withContext(Dispatchers.Main) { reverseNow(campaign, n, to, device, why) }
    }

    private suspend fun reverseNow(campaign: String, n: Int, to: JournalOutcome, device: String, why: String): String {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return "No entry $n."
        val standing = KeepJournal.standing(all)[e.draft] ?: e
        val d = draft(campaign, e.draft) ?: return "The draft of entry $n is gone."
        val learn = AiLearn(h, ai)
        val now = System.currentTimeMillis()
        return when {
            to == JournalOutcome.UNDONE && standing.outcome == JournalOutcome.KEPT -> {
                val book = ai.playbookStored(d.deck) ?: return "The playbook cannot be read."
                val back = KeepApply.undo(book, standing.undo).getOrElse { err ->
                    append(KeepJournal.reversal(all, standing, JournalOutcome.HELD, device, "$why — could not undo cleanly: ${err.message}", now))
                    saveDraft(d.copy(state = DraftState.HELD))
                    return "Could not undo cleanly: ${err.message}"
                }
                learn.save(back)
                val r = KeepJournal.reversal(all, standing, JournalOutcome.UNDONE, device, why, now)
                append(r)
                saveDraft(d.copy(state = DraftState.UNDONE, entry = r.n))
                val built = KeepJournal.builtOn(all, standing.n)
                "Undone." + if (built.isNotEmpty()) " Built on it: entries ${built.joinToString()} — they are flagged to check again." else ""
            }
            to == JournalOutcome.KEPT && standing.outcome != JournalOutcome.KEPT -> {
                val stored = ai.playbookStored(d.deck) ?: return "The playbook cannot be read."
                val gates = KeepGates.judge(d, gateContext(d, stored))
                if (gates.isNotEmpty()) return "Not kept: ${gates.first()} still refuses it, and your word does not lift a gate."
                val applied = KeepApply.again(stored, d, now).getOrElse { return "Not kept: ${it.message}" }
                learn.save(applied.book)
                val r = KeepJournal.reversal(all, standing, JournalOutcome.KEPT, device, why, now, applied.undo, applied.items)
                append(r)
                saveDraft(d.copy(state = DraftState.KEPT, entry = r.n))
                "Kept."
            }
            // A held or refused draft the person undoes: settled as undone, nothing written to a store.
            to == JournalOutcome.UNDONE && standing.outcome != JournalOutcome.UNDONE && standing.outcome != JournalOutcome.KEPT -> {
                val r = KeepJournal.reversal(all, standing, JournalOutcome.UNDONE, device, why, now)
                append(r)
                saveDraft(d.copy(state = DraftState.UNDONE, entry = r.n))
                "Undone."
            }
            else -> "Entry $n is already ${standing.outcome.word}."
        }
    }

    /** The person opened entry [n] and agreed with it: a line of its own, counted for calibration. */
    fun agree(campaign: String, n: Int, device: String = DecidedBy.DESK, sampled: Boolean = false) {
        val all = journal(campaign)
        val e = all.firstOrNull { it.n == n } ?: return
        append(KeepJournal.agreement(all, e, device, System.currentTimeMillis(), sampled))
    }

    companion object {
        /** The start of every unit's crew conversation: what the host knows a swarm's writes by. */
        const val PREFIX = "swarm-"

        /** A class paused or resumed by the person, in the campaign's log. */
        const val CLASS_KIND = "class"

        /** The writes a unit makes that become drafts; every other write of a unit's crew is refused by the host. */
        val DRAFTED = setOf("playbook_write", "playbook_check")
        const val UNIT_MINUTES = 60
        const val UNIT_WAIT = 75L * 60_000L
        val CHECKED_KINDS = setOf(Play.Kind.LINE)

        /** Said when a unit's crew writes with no unit at work: a campaign stopped, an app restarted. */
        const val ORPHAN = "This Heavy Swarm unit's campaign is not running here: nothing is written."

        /** The crew conversation of the agent asking, when it is a swarm unit's; null for everything else. */
        suspend fun crewHere(): String? = currentCoroutineContext()[CrewRun]?.crew?.takeIf { it.startsWith(PREFIX) }
    }
}

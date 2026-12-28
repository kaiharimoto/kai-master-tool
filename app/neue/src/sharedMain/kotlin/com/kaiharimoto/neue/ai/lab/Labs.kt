package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyVoice
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.lab.GuideMeasures
import com.kaiharimoto.mastertool.core.ai.lab.HarnessVariant
import com.kaiharimoto.mastertool.core.ai.lab.LabBook
import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabDesk
import com.kaiharimoto.mastertool.core.ai.lab.LabEvent
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.LabPaths
import com.kaiharimoto.mastertool.core.ai.lab.LabStart
import com.kaiharimoto.mastertool.core.ai.lab.LabPickPage
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.mastertool.core.ai.lab.LabPrompt
import com.kaiharimoto.mastertool.core.ai.lab.LabReading
import com.kaiharimoto.mastertool.core.ai.lab.LabSnapshot
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.lab.VariantDecision
import com.kaiharimoto.mastertool.core.ai.lab.problems
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.files.insist
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.closeBackend
import com.kaiharimoto.neue.ai.newBackend
import com.kaiharimoto.neue.ai.promptMemory
import com.kaiharimoto.neue.ai.windowOf
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.bookChanged
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import com.kaiharimoto.mastertool.core.ai.lab.LabKept
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import java.io.File
import java.io.RandomAccessFile
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale

/**
 * The harness lab (kai, 2026-12-08, `docs/harness/LAB.md`): trials of Ai's own harness, two arms of a task on copies, read as
 * pairs. Started and read by Claude through the operator, and by kai; **never by Ai** — no tool, action, palette entry or
 * preference of Ai's reaches it, and a lab run is told nothing of the lab (`LabLawTest`).
 *
 * Everything it writes is under `<data>/lab/` (`InboundPath.DEVICE_FOLDERS`: never synced, backed up or restored). The real
 * stores — the deck's guide, book, notes, playbook, ledger, the site — are read once, into a trial's snapshot, and never
 * written (`LabStoresTest`). One run at a time, never beside another of Ai's runs, within kai's budget ([LabBudget]).
 */
class Labs(
    private val h: NeueHolders,
    /** The lab's folder: `<data>/lab` in the app, a test's own folder in a test. */
    internal val root: File = File(Platform.dataDir, LabPaths.FOLDER),
    /** A model for a connection: `newBackend` in the app, a scripted one in a test. */
    /** A backend of the connection's own; the flag sends an arm's effort on a DeepSeek connection (`LabWire`). */
    internal val make: (AiConnection, Boolean) -> ModelBackend = { c, effort -> h.ai.newBackend(c, sendEffort = effort) },
    internal val close: (ModelBackend) -> Unit = { closeBackend(it) },
) {
    private val scope = Background.scope("the harness lab", Dispatchers.Main)
    private val ai get() = h.ai
    private val json get() = LabPaths.json

    @Volatile
    private var job: Job? = null

    /** The trial running now and the run within it, for status; null when none. */
    @Volatile
    var running: Pair<String, String>? = null
        private set

    /** The last line the lab said: what it did or why it stopped. */
    @Volatile
    var said: String = ""
        private set

    /** Until the job has ended: one stopped still writes what its run had, and nothing else may write there meanwhile (B1142). */
    val busyRunning: Boolean get() = job?.isCompleted == false

    /** Why no trial starts now: one runs, or is stopped and still being written. */
    private fun oneAtATime(): String? {
        val now = job?.takeIf { !it.isCompleted } ?: return null
        val at = running?.let { "${it.first}, run ${it.second}" }
        return if (now.isCancelled) "Stopping ${at ?: "a trial"}: what it had is still being written. Start again in a moment."
        else "A trial is running: ${at ?: "starting"}. One at a time."
    }

    /** Whether all of the last run is written: one that was stopped is no longer running, and keeps what it has a moment after. */
    internal val atRest: Boolean get() = job?.isCompleted != false

    // ---- files ----------------------------------------------------------------------------------------------------------

    internal fun file(rel: String) = File(root, rel)

    internal fun read(rel: String): String? = file(rel).takeIf { it.isFile }?.readText()

    /** Written whole, through a temporary file: a run cut short never leaves half a record. */
    internal fun write(rel: String, text: String) {
        file(rel).writeWhole(text)
    }

    private fun log(kind: String, trial: String = "", run: String = "", words: String = "") {
        val f = file(LabPaths.LOG)
        f.parentFile?.mkdirs()
        f.appendText(LabEvent.line(LabEvent(System.currentTimeMillis(), kind, trial, run, words)) + "\n")
        said = listOf(kind, trial, run, words).filter { it.isNotBlank() }.joinToString(" · ")
    }

    fun events(): List<LabEvent> = LabEvent.read(read(LabPaths.LOG))

    // ---- variants -------------------------------------------------------------------------------------------------------

    fun variants(): List<HarnessVariant> = listOf(HarnessVariant()) +
        (file("variants").listFiles { f -> f.extension == "json" }?.sortedBy { it.name }.orEmpty()).mapNotNull { HarnessVariant.read(it.readText()).getOrNull() }
            .filter { it.id != HarnessVariant.BASELINE }

    fun variant(id: String): HarnessVariant? = variants().firstOrNull { it.id == id }

    /** The shipped write prompt's sections, the skills and the shipped tools, as a variant is checked against them. */
    private fun checkAgainst(): Triple<List<String>, Set<String>, Set<String>> {
        val snap = sample()
        val skills = ai.skills()
        return Triple(LabPrompt.sections(snap.shippedPrompt(Skills.index(skills))), skills.map { it.name }.toSet(), shippedTools(ai.prefs.connection).toSet())
    }

    /** A variant written to `variants/<id>.json`, or why not: never "baseline", and never one that does not fit. */
    fun saveVariant(text: String): Result<HarnessVariant> = runCatching {
        val v = HarnessVariant.read(text).getOrElse { throw IllegalArgumentException("The variant did not read: ${it.message}") }
        require(v.id != HarnessVariant.BASELINE) { "\"baseline\" is the shipped harness and cannot be written." }
        val (sections, skills, tools) = checkAgainst()
        val problems = v.problems(sections, skills, tools)
        require(problems.isEmpty()) { problems.joinToString(" ") }
        write(LabPaths.variant(v.id), HarnessVariant.write(v))
        log("variant", words = "${v.id}: ${v.note}")
        v
    }

    // ---- trials ---------------------------------------------------------------------------------------------------------

    fun trials(): List<TrialPlan> = file("trials").listFiles { f -> f.isDirectory }?.sortedBy { it.name }.orEmpty()
        .mapNotNull { d -> runCatching { json.decodeFromString(TrialPlan.serializer(), File(d, "trial.json").readText()) }.getOrNull() }

    fun trial(id: String): TrialPlan? = trials().firstOrNull { it.id == id }

    fun snapshot(id: String): LabSnapshot? = read("${LabPaths.snapshot(id)}.json")?.let { runCatching { json.decodeFromString(LabSnapshot.serializer(), it) }.getOrNull() }

    /** Why [c] may not write or judge in the lab, or null: an API connection only, never a command-line app (which runs its own tools). */
    fun connectionRefusal(c: AiConnection?, what: String): String? {
        if (c == null) return "$what: no such connection."
        BlindWork.refusal(c.provider, what)?.let { return it }
        val wire = Providers.byId(c.provider)?.wire ?: return "$what: unknown provider ${c.provider}."
        if (wire == Wire.CLAUDE_CLI || wire == Wire.CODEX_CLI) return "$what runs on API connections only: a plan's command-line app runs its own tools, and a lab run answers every tool itself."
        return null
    }

    /**
     * A trial made: checked, its snapshot taken from the deck and Ai's stores as they are now (read, never written), and kept.
     * It does not start; [start] does.
     */
    suspend fun make(plan: TrialPlan): Result<TrialPlan> = runCatching {
        require(plan.problems().isEmpty()) { plan.problems().joinToString(" ") }
        require(trial(plan.id) == null) { "A trial ${plan.id} exists: name another." }
        plan.arms.forEach { require(variant(it) != null) { "No variant $it: write it first." } }
        val conn = ai.prefs.connections.firstOrNull { it.id == plan.connection }
        connectionRefusal(conn, "A lab run")?.let { throw IllegalArgumentException(it) }
        if (plan.judge.isNotEmpty()) connectionRefusal(ai.prefs.connections.firstOrNull { it.id == plan.judge }, "The blind judge")?.let { throw IllegalArgumentException(it) }
        val (sections, skills, tools) = checkAgainst()
        plan.arms.mapNotNull(::variant).forEach { v ->
            val p = v.problems(sections, skills, tools)
            require(p.isEmpty()) { "${v.id}: ${p.joinToString(" ")}" }
        }
        val snap = take(plan.deckId, conn!!, plan.startFrom)
        val made = plan.copy(
            deckName = snap.deckName, model = conn.model, deckPrint = snap.deckPrint,
            created = System.currentTimeMillis(), seed = if (plan.seed != 0L) plan.seed else System.nanoTime(),
        )
        withContext(Dispatchers.IO) {
            write("${LabPaths.snapshot(made.id)}.json", json.encodeToString(LabSnapshot.serializer(), snap))
            write(LabPaths.plan(made.id), json.encodeToString(TrialPlan.serializer(), made))
        }
        log("made", made.id, words = "${made.arms.joinToString(" against ")} · ${made.repeats} pairs · ${made.intensity} · ${made.why}")
        made
    }

    /** What the shipped write mode offers on [connection], under the person's tiers, by name. */
    private fun shippedTools(connection: AiConnection?): List<String> =
        ToolTiers.offered(ai.tools.filter { it.name !in AiTools.barredIn(AiSession.MODE_WRITE) }, ai.prefs, connection).map { it.name }

    /** A snapshot with no deck: what a variant's prompt edits are checked against. */
    private fun sample(): LabSnapshot = LabSnapshot(
        "deck", "Deck", emptyList(), name = ai.name, soul = ai.files.soul(ai.name), voice = ChessyVoice.section(ai.voiceNow),
        user = ai.files.entries(MemoryKind.USER), agent = "", skills = ai.skills().map { LabSnapshot.SkillCopy(it.name, it.description, it.body, it.builtIn) },
    )

    /** The deck and Ai's stores read once, into a snapshot. Read only: nothing here writes. */
    private suspend fun take(deckId: String, connection: AiConnection, startFrom: String = LabStart.EMPTY): LabSnapshot {
        // The deck's own book, read once, read-only (kai: trials write what the guide can use); never written from here.
        val book = if (startFrom != LabStart.BOOK) null else withContext(Dispatchers.IO) { ai.files.read(GuideBook.path(deckId)) }?.also { text ->
            require(GuideBook.read(text) != null) { "This deck's guide book cannot be read by this version, so a trial cannot start from it: start from an empty book, or update." }
        }
        val stored = withContext(Dispatchers.IO) { h.deps.deckRepository.byId(deckId) } ?: throw IllegalArgumentException("No deck $deckId.")
        val index = h.builder.index
        val deck = stored.entry.deck
        fun names(ids: List<CardId>) = ids.mapNotNull { index.byId(it)?.name }
        val web = h.webs.webOf(deckId)
        val field = web?.entries?.filter { it.deckId != deckId }?.mapNotNull { e -> withContext(Dispatchers.IO) { h.deps.deckRepository.byId(e.deckId) }?.entry?.name }.orEmpty()
        val (scopeNotes, scopeLabel, scopePath) = if (web != null) {
            Triple(ai.promptMemory(MemoryKind.WEB, web.id, "web", on = connection), "web “${web.name}”", AiMemory.path(MemoryKind.WEB, web.id))
        } else {
            Triple(ai.promptMemory(MemoryKind.DECK, deckId, "deck", on = connection), "deck “${stored.entry.name}”", AiMemory.path(MemoryKind.DECK, deckId))
        }
        val today = LocalDate.now()
        return LabSnapshot(
            deckId = deckId,
            deckName = stored.entry.name,
            main = names(deck.main), extra = names(deck.extra), side = names(deck.side),
            deckPrint = Ledger.fingerprint(deck, index::byId),
            notes = withContext(Dispatchers.IO) { ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId)).orEmpty() },
            scopeNotes = scopeNotes, scopeLabel = scopeLabel, scopePath = scopePath,
            user = ai.files.entries(MemoryKind.USER),
            agent = ai.promptMemory(MemoryKind.AGENT, null, "agent", on = connection),
            name = ai.name, soul = ai.files.soul(ai.name), voice = ChessyVoice.section(ai.voiceNow),
            skills = ai.skills().map { LabSnapshot.SkillCopy(it.name, it.description, it.body, it.builtIn) },
            field = field,
            tools = shippedTools(connection),
            window = ai.windowOf(connection),
            format = h.builder.format.name,
            book = book,
            takenAt = System.currentTimeMillis(),
            day = "$today (${today.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.ENGLISH)})",
        )
    }

    // ---- running --------------------------------------------------------------------------------------------------------

    /** What else of Ai's is running now, or null (AUTONOMY A11: never two at once). The cheap checks, read every round. */
    fun busyNow(): String? = when {
        !ai.prefs.enabled -> "Ai is off"
        ai.running -> "Ai is answering in the panel"
        ai.evalJob?.isActive == true -> "Test scores are running"
        ai.crews.shown.values.any { it.active.isNotEmpty() || it.asking != null } -> "a swarm is at work"
        ai.crews.jobsAlive.isNotEmpty() || ai.exams.running -> "one of the app's own jobs (a sleep, a study, an exam) is running"
        else -> null
    }

    /** [busyNow], and the costlier checks made before a run starts: a course study, a Heavy Swarm campaign. */
    suspend fun busyAtStart(): String? = busyNow() ?: when {
        ai.courses.running -> "a course study is running"
        h.swarmStarted && ai.prefs.heavySwarm && withContext(Dispatchers.IO) {
            runCatching { h.swarm.campaigns.all().any { h.swarm.campaigns.view(it.id).state == Campaign.RUNNING } }.getOrDefault(true)
        } -> "a Heavy Swarm campaign is running"
        else -> null
    }

    fun day(): LabBudget.Day = read(LabPaths.SPEND)?.let { runCatching { json.decodeFromString(LabBudget.Day.serializer(), it) }.getOrNull() }
        ?.let { LabBudget.on(it, today()) } ?: LabBudget.Day(today())

    private fun today() = LocalDate.now().toString()

    /**
     * Starts [trialId]'s runs not yet made, in the trial's order, in the background; or says why not. A trial stopped or
     * waiting for tomorrow's budget carries on from its next run when started again.
     */
    suspend fun start(trialId: String): String? {
        oneAtATime()?.let { return it }
        val plan = trial(trialId) ?: return "No trial $trialId."
        val snap = snapshot(trialId) ?: return "Trial $trialId has no snapshot."
        busyAtStart()?.let { return "Not now: $it. A lab run never runs beside another of Ai's." }
        LabBudget.startRefusal(h.neue.prefs.lab, day())?.let { return it }
        val connection = ai.prefs.connections.firstOrNull { it.id == plan.connection } ?: return "The trial's connection ${plan.connection} is gone."
        connectionRefusal(connection, "A lab run")?.let { return it }
        // Asked again: another may have started while this one asked what else is at work.
        oneAtATime()?.let { return it }
        job = scope.launch { runTrial(plan, snap, connection) }
        return null
    }

    fun stop() {
        job?.cancel()
    }

    private suspend fun runTrial(plan: TrialPlan, snap: LabSnapshot, connection: AiConnection) {
        log("started", plan.id)
        try {
            for ((seq, step) in plan.order().withIndex()) {
                val (pair, arm) = step
                val dir = LabPaths.run(plan.id, seq, arm)
                val done = read("$dir/run.json")?.let { runCatching { json.decodeFromString(RunRecord.serializer(), it) }.getOrNull() }
                if (done != null && done.counts) continue
                busyAtStart()?.let { why -> log("refused", plan.id, "$seq-$arm", "paused: $why"); return }
                LabBudget.startRefusal(h.neue.prefs.lab, day())?.let { why -> log("refused", plan.id, "$seq-$arm", why); return }
                val now = withContext(Dispatchers.IO) { h.deps.deckRepository.byId(plan.deckId) }?.entry?.deck
                if (now == null || Ledger.fingerprint(now, h.builder.index::byId) != plan.deckPrint) {
                    log("refused", plan.id, "$seq-$arm", "the deck changed since the trial was made: make a new trial")
                    return
                }
                val variant = variant(arm) ?: run { log("refused", plan.id, "$seq-$arm", "no variant $arm"); return }
                running = plan.id to "$seq-$arm"
                val record = runOne(plan, snap, variant, connection, pair, seq, dir)
                log("ended", plan.id, "$seq-$arm", "${record.end}${record.why.takeIf { it.isNotBlank() }?.let { ": $it" } ?: ""} · ${record.rounds} rounds · ${LabBudget.tokens(record.usage)} tokens")
                if (record.end == RunRecord.VOID) { log("void", plan.id, "$seq-$arm", record.why); return }
                if (plan.judge.isNotEmpty()) judgePair(plan, snap, pair)
            }
            writeReading(plan)
            log("finished", plan.id)
        } finally {
            running = null
        }
    }

    private suspend fun runOne(plan: TrialPlan, snap: LabSnapshot, variant: HarnessVariant, connection: AiConnection, pair: Int, seq: Int, dir: String): RunRecord {
        val run = LabRun(
            h, plan, snap, variant, connection, pair, seq,
            save = { book, notes ->
                // Paid for, so tried again where it is held, and written though the run is being stopped.
                withContext(NonCancellable + Dispatchers.IO) {
                    insist { write("$dir/book.json", GuideBook.write(book)) }
                    insist { write("$dir/notes.md", notes) }
                }
            },
            stillAlone = ::busyNow,
            make = make,
            close = close,
        )
        val record = try {
            run.run()
        } catch (c: CancellationException) {
            withContext(NonCancellable) { finish(run, dir, plan, snap, stoppedRecord(run, plan, variant, pair, seq)) }
            throw c
        } catch (t: Throwable) {
            RunRecord(plan.id, variant.id, pair, seq, connection.id, connection.model, end = RunRecord.FAILED, why = (t.message ?: t::class.simpleName.orEmpty()).take(300))
        }
        finish(run, dir, plan, snap, record)
        return record
    }

    private fun stoppedRecord(run: LabRun, plan: TrialPlan, variant: HarnessVariant, pair: Int, seq: Int): RunRecord =
        runCatching { run.record }.getOrElse { RunRecord(plan.id, variant.id, pair, seq) }.copy(end = RunRecord.STOPPED, why = "stopped")

    /** The run's record, transcript and measures written; the day's spend counted. */
    private suspend fun finish(run: LabRun, dir: String, plan: TrialPlan, snap: LabSnapshot, record: RunRecord) = withContext(Dispatchers.IO) {
        // What it cost first: whatever is refused after it, the money is counted.
        insist { write(LabPaths.SPEND, json.encodeToString(LabBudget.Day.serializer(), LabBudget.add(day(), today(), record.usage, record.cents))) }
        insist { write("$dir/run.json", json.encodeToString(RunRecord.serializer(), record)) }
        insist { write("$dir/transcript.json", json.encodeToString(ListSerializer(ChatTurn.serializer()), run.turns.toList())) }
        val book = runCatching { run.host.book }.getOrNull() ?: GuideBook(snap.deckName)
        if (!file("$dir/book.json").isFile) insist { write("$dir/book.json", GuideBook.write(book)) }
        val m = measures(plan, snap, record, LabStart.own(startOf(snap), book), run.turns.toList(), runCatching { run.host.notes }.getOrDefault(snap.notes))
        insist { write("$dir/measures.json", json.encodeToString(GuideMeasures.serializer(), m)) }
    }

    private fun measures(plan: TrialPlan, snap: LabSnapshot, record: RunRecord, book: GuideBook, turns: List<ChatTurn>, notes: String): GuideMeasures {
        val index = h.builder.index
        val ctx = labBookContext(h, snap.main, snap.extra, record.ended, snap.deckPrint)
        val proofs = LabBook.proofs(book, ctx, turns, AiMemory.parse(notes).entries)
        return GuideMeasures.of(book, snap.deck, snap.field, record, proofs, plan.intensity) { n -> index.byName(n)?.description }
    }

    // ---- reading --------------------------------------------------------------------------------------------------------

    /** Every run of [trialId] kept, with its measures, in the trial's order. */
    fun runs(trialId: String): List<Pair<RunRecord, GuideMeasures?>> =
        file(LabPaths.trial(trialId) + "/runs").listFiles { f -> f.isDirectory }?.sortedBy { it.name }.orEmpty().mapNotNull { d ->
            val r = runCatching { json.decodeFromString(RunRecord.serializer(), File(d, "run.json").readText()) }.getOrNull() ?: return@mapNotNull null
            r to runCatching { json.decodeFromString(GuideMeasures.serializer(), File(d, "measures.json").readText()) }.getOrNull()
        }

    fun book(trialId: String, seq: Int, arm: String): GuideBook? = GuideBook.read(read("${LabPaths.run(trialId, seq, arm)}/book.json"))

    fun picks(trialId: String): List<LabJudge.Pick> =
        read(LabPaths.picks(trialId))?.let { runCatching { json.decodeFromString(ListSerializer(LabJudge.Pick.serializer()), it) }.getOrNull() }.orEmpty()

    fun judged(trialId: String): List<LabJudge.Judged> =
        read(LabPaths.judged(trialId))?.let { runCatching { json.decodeFromString(ListSerializer(LabJudge.Judged.serializer()), it) }.getOrNull() }.orEmpty()

    fun reading(trialId: String): LabReading.Reading? {
        val plan = trial(trialId) ?: return null
        val runs = runs(trialId).mapNotNull { (r, m) -> m?.let { r to it } }
        return LabReading.read(
            plan.id, plan.arms[0], plan.arms[1], runs,
            picks = picks(trialId).mapNotNull { p -> p.chosen?.let { p.pair to armOf(runs, it) } }.toMap(),
            reads = picks(trialId).mapNotNull { p -> p.reads?.let { p.pair to armOf(runs, it) } }.toMap(),
            judges = judgeInputs(trialId, runs),
        )
    }

    /** Every judge's readings: the API judge's (weak when it is the writer's own connection), and Claude at the desk's. */
    private fun judgeInputs(trialId: String, runs: List<Pair<RunRecord, GuideMeasures>>): List<LabReading.JudgeInput> {
        val api = judged(trialId).filter { it.judge == LabJudge.API }
        val op = operatorVerdicts(trialId)
        return listOfNotNull(
            api.takeIf { it.isNotEmpty() }?.let { j ->
                LabReading.JudgeInput(
                    LabJudge.API, j.any { it.weak },
                    j.associate { it.pair to (it.first to it.second) },
                    j.filter { it.readsFirst.isNotEmpty() }.associate { it.pair to (it.readsFirst to it.readsSecond) },
                )
            },
            op.takeIf { it.isNotEmpty() }?.let { v ->
                val arm = { run: String -> armOf(runs, run) }
                LabReading.JudgeInput(LabJudge.OPERATOR, false, LabJudge.operatorRead(v, arm) { it.teaches }, LabJudge.operatorRead(v, arm) { it.reads })
            },
        )
    }

    /** The arm of the run whose folder name is [run] ("03-arm"). */
    private fun armOf(runs: List<Pair<RunRecord, GuideMeasures>>, run: String): String =
        runs.firstOrNull { (r, _) -> "${r.seq.toString().padStart(2, '0')}-${r.arm}" == run }?.first?.arm ?: run.substringAfter('-')

    /** The reading, kept beside the runs. A reading that cannot be written is logged, never the end of the trial that made it. */
    private fun writeReading(plan: TrialPlan) {
        runCatching {
            val r = reading(plan.id) ?: return
            write(LabPaths.reading(plan.id), json.encodeToString(LabReading.Reading.serializer(), r))
        }.onFailure { log("error", plan.id, words = "the reading was not written: ${it.message ?: it::class.simpleName}") }
    }

    // ---- the judge and kai's pick ---------------------------------------------------------------------------------------

    /** Pair [pair] read by the blind judge in both orders, once both its runs count. Its spend is the lab's day's too. */
    private suspend fun judgePair(plan: TrialPlan, snap: LabSnapshot, pair: Int) {
        val runs = runs(plan.id).filter { it.first.pair == pair && it.first.counts }
        val a = runs.firstOrNull { it.first.arm == plan.arms[0] }?.first ?: return
        val b = runs.firstOrNull { it.first.arm == plan.arms[1] }?.first ?: return
        if (judged(plan.id).any { it.pair == pair }) return
        val judge = ai.prefs.connections.firstOrNull { it.id == plan.judge } ?: return
        // What each run wrote, not the chapters it was handed (LabStart.own).
        val bookA = book(plan.id, a.seq, a.arm)?.let { LabStart.own(startOf(snap), it) } ?: return
        val bookB = book(plan.id, b.seq, b.arm)?.let { LabStart.own(startOf(snap), it) } ?: return
        val firstArm = LabJudge.firstOf(plan.seed, pair, plan.arms)
        val one = if (firstArm == a.arm) (a.arm to bookA) to (b.arm to bookB) else (b.arm to bookB) to (a.arm to bookA)
        val session = "lab-${plan.id}-judge-$pair"
        val r1 = LabRun.judge(h, judge, snap, one.first, one.second, session, make, close)
        val r2 = if (r1.gone != null) r1.copy(usage = Usage()) else LabRun.judge(h, judge, snap, one.second, one.first, session, make, close)
        val spent = r1.usage + r2.usage
        val cents = (Prices.of(judge)?.let { Prices.cost(it, spent) * 100 })
        withContext(Dispatchers.IO) {
            insist { write(LabPaths.SPEND, json.encodeToString(LabBudget.Day.serializer(), LabBudget.add(day(), today(), spent, cents))) }
            // One asked no more has read nothing: the pair waits, and is never kept as read without a verdict.
            if (r2.gone != null) return@withContext
            val all = judged(plan.id) + LabJudge.Judged(
                pair, r1.teaches ?: "none", r2.teaches ?: "none", r1.why, r2.why, judge.model,
                readsFirst = r1.reads ?: "none", readsSecond = r2.reads ?: "none", judge = LabJudge.API, weak = plan.judgeWeak,
            )
            insist { write(LabPaths.judged(plan.id), json.encodeToString(ListSerializer(LabJudge.Judged.serializer()), all)) }
        }
        r2.gone?.let { why -> log("refused", plan.id, "pair $pair", "not judged: $why"); return }
        log("judged", plan.id, "pair $pair", "${r1.teaches ?: "no verdict"} / ${r2.teaches ?: "no verdict"}${if (plan.judgeWeak) " (weak: the writer's own connection)" else ""}")
    }

    // ---- Claude at the desk as a judge (the orchestrator, 2026-12-08) ---------------------------------------------------

    /** Claude at the desk has read [trialId]'s measures: its blind judging of that trial is over (`LabDesk.blindRefusal`). */
    fun seen(trialId: String) {
        if (events().none { it.kind == LabDesk.SEEN && it.trial == trialId }) log(LabDesk.SEEN, trialId, words = "Claude at the desk read the measures")
    }

    fun operatorVerdicts(trialId: String): List<LabJudge.OperatorVerdict> =
        read("${LabPaths.trial(trialId)}/judge-operator.json")?.let { runCatching { json.decodeFromString(ListSerializer(LabJudge.OperatorVerdict.serializer()), it) }.getOrNull() }.orEmpty()

    /** What Claude at the desk is handed to judge: a pair's two books as words, Left and Right, which arm is which withheld. */
    class OperatorAsk(val pair: Int, val ask: Int, val left: String, val right: String, val deck: GuideMeasures.Deck)

    /**
     * The next reading owed by Claude at the desk, or null when every counted pair has both: the first ask in the seed's order,
     * the second with the sides swapped, never shown together and never with the arms' names.
     */
    fun operatorNext(trialId: String): OperatorAsk? {
        val plan = trial(trialId) ?: return null
        val snap = snapshot(trialId) ?: return null
        val done = operatorVerdicts(trialId).map { it.pair to it.ask }.toSet()
        val runs = runs(trialId).filter { it.first.counts }
        for (k in runs.map { it.first.pair }.distinct().sorted()) {
            val a = runs.firstOrNull { it.first.pair == k && it.first.arm == plan.arms[0] }?.first ?: continue
            val b = runs.firstOrNull { it.first.pair == k && it.first.arm == plan.arms[1] }?.first ?: continue
            for (ask in 1..2) {
                if ((k to ask) in done) continue
                val (left, right) = LabJudge.operatorSides(plan.seed, k, ask, runName(a), runName(b))
                val l = GuideBook.read(read("${LabPaths.trial(trialId)}/runs/$left/book.json"))?.let { LabStart.own(startOf(snap), it) } ?: continue
                val r = GuideBook.read(read("${LabPaths.trial(trialId)}/runs/$right/book.json"))?.let { LabStart.own(startOf(snap), it) } ?: continue
                return OperatorAsk(k, ask, LabJudge.text(l), LabJudge.text(r), snap.deck)
            }
        }
        return null
    }

    /**
     * Claude's verdict on [pair]'s [ask] ("left", "right" or "tie", for which teaches and which reads better), kept once and never
     * changed; the sides it judged are the ones [operatorNext] handed over. Returns why not, or null when kept.
     */
    fun operatorVerdict(trialId: String, pair: Int, ask: Int, teaches: String, reads: String, why: String): String? {
        val plan = trial(trialId) ?: return "No trial $trialId."
        if (ask !in 1..2) return "ask is 1 or 2."
        val words = setOf("left", "right", "tie")
        if (teaches !in words || reads !in words) return "teaches and reads are each left, right or tie."
        val all = operatorVerdicts(trialId)
        if (all.any { it.pair == pair && it.ask == ask }) return "Pair $pair's reading $ask is kept already: a verdict never changes."
        val runs = runs(trialId).filter { it.first.counts && it.first.pair == pair }
        val a = runs.firstOrNull { it.first.arm == plan.arms[0] }?.first ?: return "Pair $pair has no counted run of ${plan.arms[0]}."
        val b = runs.firstOrNull { it.first.arm == plan.arms[1] }?.first ?: return "Pair $pair has no counted run of ${plan.arms[1]}."
        val (left, right) = LabJudge.operatorSides(plan.seed, pair, ask, runName(a), runName(b))
        val kept = all + LabJudge.OperatorVerdict(pair, ask, left, right, teaches, reads, why.take(LabJudge.WHY_MAX), System.currentTimeMillis())
        write("${LabPaths.trial(trialId)}/judge-operator.json", json.encodeToString(ListSerializer(LabJudge.OperatorVerdict.serializer()), kept))
        log("judged", trialId, "pair $pair", "Claude at the desk, reading $ask")
        writeReading(plan)
        return null
    }

    // ---- kai's "Add to my guide" (kai, 2026-12-08: what the trials write is used, or usable for the guide) ----------------

    /** The chapters run [run] (its folder, "03-arm") wrote that its starting book did not have: what kai may add to the guide. */
    fun adoptable(trialId: String, run: String): List<GuideBook.Chapter> {
        val snap = snapshot(trialId) ?: return emptyList()
        val book = GuideBook.read(read("${LabPaths.trial(trialId)}/runs/$run/book.json")) ?: return emptyList()
        return LabStart.added(startOf(snap), book)
    }

    /** The trials' chapters kai kept, and undid, in order. */
    fun kept(): List<LabKept> = LabKept.read(read(LabPaths.KEPT))

    /** Whether [title] of run [run] stands kept in the guide (kept, and not undone). */
    fun adopted(trialId: String, run: String, title: String): Boolean = LabKept.standing(kept(), trialId, run, title) != null

    /**
     * kai's Keep, a tap alone (`LabPickDialog`, held by `LabLawTest`): chapter [chapterId] of run [run] into the deck's real
     * guide, through the shipped tool's checks — card names as printed, every number proven by what the run itself computed or
     * by the deck's facts — under the book's lock, re-read before writing. A new chapter is added; a chapter the guide has is
     * replaced only while it is still the one the run was handed (kai's own edits since are never written over). Never on a
     * deck changed since the trial, never over a book this build cannot read. Undo ([undoDraft]) puts back what was there.
     * Returns why not, or null when it stands in the guide.
     */
    internal suspend fun keepDraft(trialId: String, run: String, chapterId: String): String? = withContext(Dispatchers.IO) {
        val plan = trial(trialId) ?: return@withContext "No trial $trialId."
        val snap = snapshot(trialId) ?: return@withContext "Trial $trialId has no snapshot."
        val dir = "${LabPaths.trial(trialId)}/runs/$run"
        val runBook = GuideBook.read(read("$dir/book.json")) ?: return@withContext "This run's book is missing."
        val start = startOf(snap)
        val chapter = LabStart.added(start, runBook).firstOrNull { it.id == chapterId }
            ?: return@withContext "That chapter is not one this run wrote."
        if (adopted(trialId, run, chapter.title)) return@withContext "“${chapter.title}” from this run is in your guide already."
        val stored = h.deps.deckRepository.byId(plan.deckId)?.entry ?: return@withContext "The deck is gone."
        val index = h.builder.index
        if (Ledger.fingerprint(stored.deck, index::byId) != plan.deckPrint) {
            return@withContext "The deck changed since this trial: its numbers were worked out on the old list. A new trial on the deck as it is writes one you can keep."
        }
        val path = GuideBook.path(plan.deckId)
        val text = runCatching { ai.files.readToChange(path) }.getOrElse { return@withContext it.message }
        val real = if (text == null) GuideBook(stored.name) else GuideBook.read(text)
            ?: return@withContext "Your guide book cannot be read by this version: nothing is written over it."
        val had = real.chapters.firstOrNull { it.written && it.title.equals(chapter.title, ignoreCase = true) }
        if (had != null && start?.chapters?.firstOrNull { it.title.equals(chapter.title, ignoreCase = true) } != had) {
            return@withContext "Your chapter “${had.title}” changed since this trial was made: nothing is written over it."
        }
        val notesHash = ReaderGuide.hashOf(ai.files.read(AiMemory.path(MemoryKind.GUIDE, plan.deckId)).orEmpty())
        val ctx = labBookContext(
            h, stored.deck.main.mapNotNull { index.byId(it)?.name }, stored.deck.extra.mapNotNull { index.byId(it)?.name },
            System.currentTimeMillis(), plan.deckPrint, notesHash,
        )
        // What the run itself computed is what proves the chapter's numbers, as it proved them in the run.
        val turns = read("$dir/transcript.json")?.let { runCatching { json.decodeFromString(ListSerializer(ChatTurn.serializer()), it) }.getOrNull() }.orEmpty()
        val runNotes = read("$dir/notes.md")?.let { AiMemory.parse(it).entries }.orEmpty()
        val proofs = LabBook.proofs(runBook, ctx, turns, runNotes)
        val words = GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), chapter) as JsonObject
        val body = JsonObject(words - setOf("id", "deckPrint", "notesHash") + (had?.let { mapOf("id" to JsonPrimitive(it.id)) } ?: emptyMap()))
        val input = JsonObject(
            mapOf("action" to JsonPrimitive("write_chapter"), "chapter" to body) +
                (had?.let { mapOf("base" to JsonPrimitive(GuidePages.stamp(it))) } ?: emptyMap()),
        )
        val result = ReaderGuideTool.run(real, input, ctx, { proofs.sources }, { proofs.calculated }, { proofs.heard })
        if (!result.ok) return@withContext result.message
        val now = result.book.chapters.firstOrNull { it.title.equals(chapter.title, ignoreCase = true) && it.written }
            ?: return@withContext "The chapter did not land in the book: nothing is written."
        val chapterJson = { c: GuideBook.Chapter -> GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), c) }
        val line = LabKept(trialId, run, chapter.title, now.id, had?.let(chapterJson), chapterJson(now), System.currentTimeMillis())
        val wrote = runCatching {
            BookLocks.with(plan.deckId) {
                if (ai.files.read(path) != text) false else {
                    // What the guide said before is written down first (B731): the guide is never changed with no way back.
                    appendKept(line)
                    runCatching { ai.files.write(path, GuideBook.write(result.book.copy(notesHash = notesHash))) }.onFailure {
                        runCatching { appendKept(line.copy(undone = System.currentTimeMillis())) }
                    }.getOrThrow()
                    true
                }
            }
        }.getOrElse { return@withContext "It could not be written, and your guide is as it was: ${it.message}" }
        if (!wrote) return@withContext "Your guide changed just now: nothing was written. Try again."
        withContext(Dispatchers.Main) { ai.bookChanged() }
        log(ADOPTED, trialId, run, chapter.title)
        null
    }

    /**
     * kai's Undo of a Keep (a tap alone, like Keep): the guide's chapter put back as it was before — or taken out, if the Keep
     * added it — only while it is still exactly as kept; kai's own edits since are never lost. Returns why not, or null.
     */
    internal suspend fun undoDraft(trialId: String, run: String, title: String): String? = withContext(Dispatchers.IO) {
        val plan = trial(trialId) ?: return@withContext "No trial $trialId."
        val k = LabKept.standing(kept(), trialId, run, title) ?: return@withContext "Nothing of this run is kept to undo."
        val path = GuideBook.path(plan.deckId)
        val text = ai.files.read(path) ?: return@withContext "Your guide book is gone."
        val real = GuideBook.read(text) ?: return@withContext "Your guide book cannot be read by this version: nothing is changed."
        val stands = real.chapters.firstOrNull { it.id == k.chapterId }
        // The guide says already what it said before Keep (the app closed between the two writes, or an Undo was not written
        // down): only the line is owed, or neither Keep nor Undo could ever be pressed again (B731).
        if (stands?.let { GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), it) } == k.before) {
            runCatching { appendKept(k.copy(undone = System.currentTimeMillis())) }.onFailure {
                return@withContext "Your guide is as it was before Keep, but that could not be written down here: ${it.message}"
            }
            log(UNDONE, trialId, run, title)
            return@withContext null
        }
        val now = stands ?: return@withContext "“$title” is no longer in your guide."
        if (GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), now) != k.after) {
            return@withContext "You changed “$title” since you kept it: Undo would lose that, so nothing is changed."
        }
        val before = k.before?.let { b -> runCatching { GuideBook.json.decodeFromString(GuideBook.Chapter.serializer(), b) }.getOrNull() ?: return@withContext "The chapter as it was cannot be read: nothing is changed." }
        val next = if (before == null) real.copy(chapters = real.chapters.filterNot { it.id == k.chapterId })
        else real.copy(chapters = real.chapters.map { if (it.id == k.chapterId) before else it })
        val wrote = runCatching {
            BookLocks.with(plan.deckId) {
                if (ai.files.read(path) != text) false else {
                    ai.files.write(path, GuideBook.write(next))
                    true
                }
            }
        }.getOrElse { return@withContext "It could not be undone, and your guide is as it was: ${it.message}" }
        if (!wrote) return@withContext "Your guide changed just now: nothing was changed. Try again."
        // After the guide: an Undo written down that did not happen would leave nothing to undo by.
        runCatching { appendKept(k.copy(undone = System.currentTimeMillis())) }.onFailure {
            withContext(Dispatchers.Main) { ai.bookChanged() }
            return@withContext "Your guide is as it was before Keep, but that could not be written down here: ${it.message}"
        }
        withContext(Dispatchers.Main) { ai.bookChanged() }
        log(UNDONE, trialId, run, title)
        null
    }

    /** [line] at the end of what was kept, whole or not at all: half a line would spoil the next one. */
    private fun appendKept(line: LabKept) {
        val kept = file(LabPaths.KEPT).apply { parentFile?.mkdirs() }
        val length = kept.length()
        runCatching { kept.appendText(LabKept.line(line) + "\n") }.onFailure {
            runCatching { if (kept.length() > length) RandomAccessFile(kept, "rw").use { file -> file.setLength(length) } }
        }.getOrThrow()
    }

    /** The book a trial's runs started from: the deck's own, as read when the trial was made, or none. */
    private fun startOf(snap: LabSnapshot): GuideBook? = snap.book?.let(GuideBook::read)

    private fun runName(r: RunRecord) = "${r.seq.toString().padStart(2, '0')}-${r.arm}"

    /** The pairs kai has to pick, each with its two runs on the sides the trial's seed gives; unlabelled. */
    fun toPick(trialId: String): List<LabJudge.Pick> {
        val plan = trial(trialId) ?: return emptyList()
        val runs = runs(trialId).filter { it.first.counts }
        val picked = picks(trialId).filter { it.chosen != null }.map { it.pair }.toSet()
        return runs.map { it.first.pair }.distinct().sorted().filter { it !in picked }.mapNotNull { k ->
            val a = runs.firstOrNull { it.first.pair == k && it.first.arm == plan.arms[0] }?.first ?: return@mapNotNull null
            val b = runs.firstOrNull { it.first.pair == k && it.first.arm == plan.arms[1] }?.first ?: return@mapNotNull null
            val name = { r: RunRecord -> "${r.seq.toString().padStart(2, '0')}-${r.arm}" }
            if (LabJudge.firstOf(plan.seed + 1, k, plan.arms) == a.arm) LabJudge.Pick(k, name(a), name(b)) else LabJudge.Pick(k, name(b), name(a))
        }
    }

    /**
     * kai's choice on a pair: the run chosen (null: "not now"), and a word why. Written only from kai's own tap in the lab's pick
     * view (`LabPickDialog`) — never by Claude, never by Ai (`LabLawTest`).
     */
    internal fun pick(trialId: String, p: LabJudge.Pick) {
        val all = picks(trialId).filter { it.pair != p.pair } + p.copy(at = System.currentTimeMillis())
        write(LabPaths.picks(trialId), json.encodeToString(ListSerializer(LabJudge.Pick.serializer()), all.sortedBy { it.pair }))
        log("picked", trialId, "pair ${p.pair}", if (p.chosen == null) "not now" else "a book chosen")
        trial(trialId)?.let(::writeReading)
    }

    /**
     * The two books of a pick, side by side, as the app's own HTML export draws them (the reader's pictures, no notes, no
     * labels): `lab/pick/<trial>-<pair>/`, opened in the browser. Left and Right only; which arm is which is in the pick.
     */
    internal suspend fun openPair(trialId: String, p: LabJudge.Pick): String? {
        val snap = snapshot(trialId) ?: return "No snapshot for $trialId."
        // kai compares what each run wrote, not the chapters both were handed.
        fun runBook(run: String) = GuideBook.read(read("${LabPaths.trial(trialId)}/runs/$run/book.json"))?.let { LabStart.own(startOf(snap), it) }
        val left = runBook(p.left) ?: return "The left book is missing."
        val right = runBook(p.right) ?: return "The right book is missing."
        val dir = "pick/$trialId-${p.pair}"
        val l = AiDocs.bookHtml(h, left, snap.main, BookNotes(), snap.extra, snap.side)
        val r = AiDocs.bookHtml(h, right, snap.main, BookNotes(), snap.extra, snap.side)
        withContext(Dispatchers.IO) {
            write("$dir/left.html", l)
            write("$dir/right.html", r)
            write("$dir/index.html", LabPickPage.html(p.pair))
        }
        h.neue.show(file("$dir/index.html"))
        return null
    }

    /** The variant decision log (AUTONOMY A3), oldest first. */
    fun decisions(): List<VariantDecision> = VariantDecision.read(read(LabPaths.DECISIONS))

    /**
     * A decision on a variant written down, or why not (`VariantDecision.refusal`): on a named trial with a reading, kai's
     * pick counted from the picks — never typed — and a revert only on a trial made after the adoption it undoes.
     */
    fun decide(d: VariantDecision): String? {
        val reading = reading(d.trial)
        val picked = reading?.let { r -> if (d.variant == r.armB) r.kaiB > r.kaiA else r.kaiA > r.kaiB } ?: false
        val made = d.copy(at = System.currentTimeMillis(), kaiPicked = picked)
        VariantDecision.refusal(made, decisions(), reading, trial(d.trial)?.created)?.let { return it }
        file(LabPaths.DECISIONS).apply { parentFile?.mkdirs() }.appendText(VariantDecision.line(made) + "\n")
        log("decided", d.trial, words = "${d.decision} ${d.variant}: ${d.evidence}")
        return null
    }

    /** kai's budget, from Settings › Lab alone (`LabLawTest`): never Ai's, never the operator's (`OperatorReach`). */
    internal fun setBudget(p: LabPrefs) {
        h.neue.update { it.copy(lab = LabPrefs(p.runTokens.coerceAtLeast(0), p.runCents.coerceAtLeast(0), p.dayTokens.coerceAtLeast(0), p.dayCents.coerceAtLeast(0), p.allowed, p.totalCents.coerceAtLeast(0))) }
    }

    /** The lab in a few lines: what runs, the day's spend, each trial and where it stands. */
    fun status(): String = buildString {
        val prefs = h.neue.prefs.lab
        val d = day()
        appendLine("Lab: ${running?.let { "running ${it.first}, run ${it.second}" } ?: "nothing running"}${said.takeIf { it.isNotBlank() }?.let { " · last: $it" } ?: ""}")
        appendLine("Today: ${d.tokens} of ${prefs.dayTokens} tokens, ${"%.2f".format(d.cents / 100)} of ${"%.2f".format(prefs.dayCents / 100.0)} dollars at list price; a run may take ${prefs.runTokens} tokens or ${"%.2f".format(prefs.runCents / 100.0)} dollars.")
        appendLine("In all: ${"%.2f".format(d.allCents / 100)} of kai's ${"%.2f".format(prefs.totalCents / 100.0)} dollars (${d.allTokens} tokens).")
        appendLine("Variants: ${variants().joinToString { it.id }}")
        trials().forEach { t ->
            val rs = runs(t.id)
            appendLine("Trial ${t.id}: ${t.arms.joinToString(" vs ")}, ${rs.count { it.first.counts }} of ${t.repeats * 2} runs counted, ${toPick(t.id).size} pairs for kai to pick — ${t.why}")
        }
    }.trim()
}

/** The lab log's lines that kai kept a trial's chapter in the deck's guide, and undid it. */
private const val ADOPTED = "kept"
private const val UNDONE = "undone"

package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.async.Awake
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepBrief
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepGate
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProbes
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOps
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecheck
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Sleeper
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepSuggest
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// Sleep, the light sweep (Phase W, W.3a; docs/phases/W.md §8), on [AiState]: a deck's brain read as Sleep reads it, a light
// sleep run by code and kept as `brain/<deck>/sleep/<n>.json`, and each of its changes kept or undone by the person alone.
// Nothing here runs a model; nothing applies without the person's Keep.

/** [deck]'s brain as Sleep reads it, and the reader for any view of it; null when the playbook or a store cannot be read. */
internal suspend fun AiState.sleepView(deck: String): Pair<BrainView, (BrainView) -> Pair<BrainView, List<BrainItem>>>? {
    val r = brainRead(deck) ?: return null
    val marks = SleepCodec.marks(files.read(SleepPaths.marks(deck))) ?: return null
    val archive = SleepCodec.archive(files.read(SleepPaths.archive(deck))) ?: return null
    if (files.unreadable(SleepPaths.marks(deck)) || files.unreadable(SleepPaths.archive(deck))) return null
    val read: (BrainView) -> Pair<BrainView, List<BrainItem>> = { v ->
        val items = r.items(v.book, v.guide, v.ledger, v.checks)
        v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
    }
    return BrainView(r.book, r.guide, r.ledger, marks, archive, checks = r.checks) to read
}

/** [deck]'s sleeps, newest first. */
internal fun AiState.sleeps(deck: String): List<SleepRecord> =
    files.file(SleepPaths.sleeps(deck)).listFiles { f -> f.name.endsWith(".json") }.orEmpty()
        .mapNotNull { SleepCodec.record(it.readText()) }
        .sortedByDescending { it.n }

/**
 * The highest number a sleep of [deck] has, by its file's name too: one this version cannot read is a sleep all the same, and the
 * next one never takes its number and its file (B1141). Zero before the first.
 */
private fun AiState.lastSleep(deck: String): Int {
    val named = files.file(SleepPaths.sleeps(deck)).list().orEmpty().filter { it.endsWith(".json") }.mapNotNull { it.removeSuffix(".json").toIntOrNull() }
    return (named + sleeps(deck).map { it.n }).maxOrNull() ?: 0
}

/** A light sleep of [deck], by code alone, kept as its record: the changeset waits for the person. The record, or why not. */
internal suspend fun AiState.sleepLight(deck: String): Result<SleepRecord> = runCatching { oneJob(deck, awake = false) { lightNow(deck) } }

private suspend fun AiState.lightNow(deck: String): SleepRecord {
    // Its checks would find no card, and every item read as stale.
    if (h.builder.index.size == 0) error(AiLearn.NO_CARDS)
    val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
    val n = lastSleep(deck) + 1
    // Where the folder could not be listed for a moment, none is seen in it: never written where one stands.
    if (files.file(SleepPaths.record(deck, n)).exists()) error("This deck's sleeps could not be read just now, so none was made. Try again.")
    val b = h.builder
    val print = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) Ledger.fingerprint(b.deck, b.index::byId) else ""
    val (v, items) = withContext(Dispatchers.Default) { read(view) }
    // Part 1 (W.3b): the stale items run again by the app's own checks — cards, matchups, then lines within the budget —
    // their records proposed, never written until the person keeps them. Never wave 1's verifying run.
    val (stale, left) = SleepRecheck.plan(v)
    val rechecked = if (stale.isEmpty()) emptyList() else AiBrainTools(h, this) { _, _ -> error("Sleep never verifies a line") }.measure(deck, stale).second
    // The deck's latest exam when it began (W.3e): the measure across sleeps, read and never written.
    val exam = ExamLog.read(files.read(ExamLog.path(deck))).filter { !it.control }.maxByOrNull { it.at }
    val record = withContext(Dispatchers.Default) {
        Sleeper.light(n, deck, v, items, System.currentTimeMillis(), print, rechecked, left, read)
    }.copy(examBefore = exam?.let { "${it.firsts} of ${it.asked} first choices" }.orEmpty(), examAt = exam?.at ?: 0)
    files.write(SleepPaths.record(deck, n), SleepCodec.write(record))
    return record
}

/** What [sleepDecide] may write over, as each says now; [UnreadableFile] when one is there and cannot be read, or not by this version. */
private fun AiState.brainFiles(deck: String): List<String?> {
    files.readToChange(Ledger.path(deck), Ledger::readOrNull)
    files.readToChange(BrainChecks.path(deck), BrainChecks::readOrNull)
    return listOf(AiMemory.path(MemoryKind.GUIDE, deck), Ledger.path(deck), PlaybookPaths.of(deck), SleepPaths.marks(deck), SleepPaths.archive(deck), BrainChecks.path(deck))
        .map { files.readToChange(it) }
}

/**
 * The person's Keep or Undo on op [op] of sleep [n]: held to the gate again against the brain as it is now, written whole
 * (the playbook with its words, the marks, the archive) and the op's status kept. The new record, or why not.
 */
internal suspend fun AiState.sleepDecide(deck: String, n: Int, op: Int, keep: Boolean): Result<SleepRecord> = runCatching {
    val record = SleepCodec.record(files.read(SleepPaths.record(deck, n))) ?: error("That sleep is gone.")
    if (n != lastSleep(deck)) error("Only the latest sleep's changes can be kept or undone: the ones before are folded in.")
    val o = record.ops.firstOrNull { it.n == op } ?: error("That change is not in the sleep.")
    if (keep && h.builder.index.size == 0) error(AiLearn.NO_CARDS)
    val was = brainFiles(deck)
    val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
    val now = System.currentTimeMillis()
    val after = withContext(Dispatchers.Default) {
        val (v, items) = read(view)
        if (keep) Sleeper.keep(v, items, o, record.probes, n, now, read).getOrThrow()
        else {
            if (o.status != SleepOp.KEPT) error("Only a kept change can be undone.")
            SleepOps.undo(v, o).getOrThrow()
        }
    }
    // One change over several files: every one within reach, and as it was when the change was worked out, or none is written.
    if (brainFiles(deck) != was) error("The deck's brain changed while this was worked out: nothing was written. Try again.")
    // A distil's or reword's guide (the review of 7e31419e): written beside the marks and forwards it goes with, or a kept
    // distil's forwards would point at entries the guide never held, and every later Keep would be refused.
    if (after.guide != view.guide) {
        val path = AiMemory.path(MemoryKind.GUIDE, deck)
        val doc = files.readToChange(path)?.let { AiMemory.parse(it) } ?: MemoryDoc(emptyList(), emptyList())
        files.write(path, doc.copy(entries = after.guide).render())
    }
    if (after.ledger != view.ledger) files.write(Ledger.path(deck), Ledger.write(after.ledger))
    if (after.book != view.book) AiLearn(h, this).save(after.book)
    if (after.marks != view.marks) files.write(SleepPaths.marks(deck), SleepCodec.write(after.marks))
    if (after.archive != view.archive) files.write(SleepPaths.archive(deck), SleepCodec.writeArchive(after.archive))
    if (after.checks != view.checks) files.write(BrainChecks.path(deck), BrainChecks.write(after.checks))
    val next = record.copy(ops = record.ops.map { if (it.n == op) it.copy(status = if (keep) SleepOp.KEPT else SleepOp.UNDONE, refused = "") else it })
    files.write(SleepPaths.record(deck, n), SleepCodec.write(next))
    next
}

/**
 * Sleep with Ai (W.3c; `W.md` §8.1, parts 3 and 5): a light sleep first (the code parts and the frozen probes), then the
 * sweep's model shown one cluster of near-duplicates or one label of the guide a call, offered `sleep_propose` alone —
 * no tool that writes, no check, no advisor — within [minutes]. Its proposals become ops held to the same gate on the same
 * frozen probes; what the minutes did not reach is said, never half-done. Nothing is written but the record: the person
 * keeps each op. On the desk it runs as a task of its own crew, seen and stoppable. API connections only for now.
 */
internal suspend fun AiState.sleepWithAi(
    deck: String,
    minutes: Int,
    profile: SleepProfile = prefs.sleep,
    make: (AiConnection) -> ModelBackend = { newBackend(it) },
): Result<SleepRecord> = runCatching {
    val connection = sleepConnectionOrError(profile)
    // The frozen probes are on this computer's disk: never where the model can read the disk (BlindWork; the review of W.3d).
    BlindWork.refusal(connection.provider, "Sleep with Ai")?.let { error(it) }
    SleepProfile.refusal(profile, Prices.of(connection) != null)?.let { error(it) }
    oneJob(deck, awake = true) { withAiNow(deck, minutes, make, connection, profile) }
}

/**
 * The connection Sleep with Ai runs on under [profile] (2026-12, Sleep's own profile): the panel's, or the one it names —
 * null when that is gone, never another in its place.
 */
internal fun AiState.sleepConnection(profile: SleepProfile): AiConnection? {
    // This device's own choice (the review of the brain's finish), else the profile's as an older build wrote it; one not set
    // up on this device is the panel's, never a refusal: another device's choice never stops this one's sleep.
    val id = prefs.sleepConnection.ifBlank { profile.connection }
    return prefs.connections.firstOrNull { it.id == id } ?: prefs.connection
}

private fun AiState.sleepConnectionOrError(profile: SleepProfile): AiConnection =
    sleepConnection(profile) ?: error("Set up a connection first.")

internal suspend fun AiState.withAiNow(
    deck: String,
    minutes: Int,
    make: (AiConnection) -> ModelBackend,
    connection: AiConnection,
    profile: SleepProfile = SleepProfile(),
): SleepRecord {
    val light = lightNow(deck)
    val work: suspend () -> String = { SleepCodec.write(sweep(deck, light, connection, minutes, make, profile)) }
    val text = if (crews.here) crews.codeTask("sleep-$deck-${light.n}", null, "Sleep ${light.n}: Ai tidies this deck's brain for your review", Roles.SLEEPER, work).getOrThrow() else work()
    val record = SleepCodec.record(text) ?: error("The sleep's record could not be read.")
    files.write(SleepPaths.record(deck, record.n), SleepCodec.write(record))
    return record
}

/**
 * Why a sleep may not start on [deck] now (W.3e: one learning job a deck): a course study or a Fine Tuning run working on
 * it. Another sleep is a claim on the board (O.4a), refused there. Null when it may.
 */
internal fun AiState.learningBusy(deck: String): String? = when {
    courses.running && courses.current?.deckId == deck -> "A course study is working on this deck: Sleep waits until it is paused or done."
    running && session?.deckId == deck && session?.mode in AiSession.DECK_MODES -> "Fine Tuning is working on this deck: Sleep waits until it is done."
    else -> null
}

/**
 * [body] as the deck's one learning job (W.3e), its write claim on `brain:<deck>` taken on the crews' board (O.4a) — so a
 * second sleep, or a crew's worker claiming the deck's brain, is refused or waits; on a phone or tablet, Ai's work held
 * awake while a model is asked ([awake]).
 */
private val jobs = AtomicLong()

internal suspend fun <T> AiState.oneJob(deck: String, awake: Boolean, body: suspend () -> T): T {
    learningBusy(deck)?.let { error(it) }
    // Each job its own name on the board: two sleeps of one deck are two holders, so the second is refused.
    val holder = "sleep/$deck#${jobs.incrementAndGet()}"
    crews.jobsAlive += holder
    crews.board.take(holder, listOf(Claim("brain:$deck", write = true)), wait = false)?.let { why ->
        crews.jobsAlive -= holder
        error(if (why.contains("by sleep/")) "A sleep is already working on this deck." else "Sleep waits: $why.")
    }
    if (awake) Platform.keepAwake("sleep", true, "$name is sleeping on a deck", "Tidying what it learned, for your review")
    try {
        return body()
    } finally {
        crews.board.release(holder)
        crews.jobsAlive -= holder
        if (awake) Platform.keepAwake("sleep", false, "", "")
    }
}

/** Why a sleep is suggested for [deck] now, or null (W.3e, `SleepSuggest`): a line beside its brain, never a sleep started alone. */
internal fun AiState.sleepSuggestion(deck: String): String? {
    val book = PlaybookCodec.read(files.read(PlaybookPaths.of(deck)), deck) ?: return null
    val b = h.builder
    val print = if (deck == b.deckId && !b.dirty && b.deck.main.isNotEmpty()) Ledger.fingerprint(b.deck, b.index::byId) else ""
    return SleepSuggest.why(sleeps(deck).firstOrNull(), book, print, System.currentTimeMillis())
}

private suspend fun AiState.sweep(
    deck: String,
    light: SleepRecord,
    connection: AiConnection,
    minutes: Int,
    make: (AiConnection) -> ModelBackend,
    profile: SleepProfile,
): SleepRecord {
    // A plan's command-line app (W.3d) reaches the proposal through a tool server of the sweep's own, serving it alone.
    var take: (Part.ToolUse) -> Part.ToolResult = { c -> Part.ToolResult(c.id, c.name, "Not now.", isError = true) }
    val served = if (runsAsCli(connection)) ownMcp(listOf(SleepBrief.SPEC)) { c -> take(c) } ?: error("The app could not open the sleep's tool to the command-line app.") else null
    // Its minutes, of those this computer is awake (B1224).
    val clock = scope.launch(Dispatchers.Default) { Awake.delay(minutes.coerceIn(1, CrewForm.MAX_MINUTES) * 60_000L) }
    val model = if (served != null) newBackend(connection, served) else make(connection)
    try {
        val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
        val (v, _) = withContext(Dispatchers.Default) { read(view) }
        // The profile's parts (2026-12): a part it leaves out is neither shown nor counted as not reached.
        val clusters = if (profile.merges) SleepBrief.clusters(v) else emptyList()
        val labels = if (profile.distils) SleepBrief.labels(v) else emptyList()
        val price = Prices.of(connection)
        // The cap at list prices: checked before each ask, so a sleep stops at the first ask past it, what is left said.
        val total = clusters.size + labels.size
        var shown = 0
        var usage = Usage()
        fun capped(): Boolean = price != null && profile.capReached(Prices.cost(price, usage))
        val proposed = ArrayList<SleepOp>()
        var n = (light.ops.maxOfOrNull { it.n } ?: 0) + 1
        suspend fun ask(brief: String): JsonObject? {
            var got: JsonObject? = null
            take = { call ->
                if (call.name.removePrefix("mcp__neue__") == SleepBrief.TOOL && got == null) {
                    got = call.input
                    Part.ToolResult(call.id, call.name, "Noted for the person's review.")
                } else Part.ToolResult(call.id, call.name, "One proposal a call, with ${SleepBrief.TOOL} alone.", isError = true)
            }
            val runner = ToolRunner { call -> take(call) }
            AgentLoop(model, runner, maxSteps = 3, now = System::currentTimeMillis, budget = budgetFor(connection))
                .run(TurnRequest(SleepBrief.SYSTEM, listOf(ChatTurn.user(brief)), listOf(SleepBrief.SPEC), connection.model, profile.effort))
                .tracedFor(this, AiSession.MODE_SLEEP, "sleep-$deck-${light.n}", connection).collect { e ->
                    // Every call's usage, an ask that failed included (the review of the brain's finish).
                    if (e is AgentEvent.Round) usage += e.usage
                }
            return got
        }
        for (group in clusters) {
            if (clock.isCompleted || capped()) break
            shown++
            ask(SleepBrief.cluster(v, group))?.let { SleepBrief.read(it, v, group, n) }?.let { proposed += it; n++ }
        }
        for ((label, entries) in labels) {
            if (clock.isCompleted || capped()) break
            shown++
            ask(SleepBrief.label(label, entries))?.let { SleepBrief.readDistil(it, entries, n) }?.let { proposed += it; n++ }
        }
        // Held to the gate on the probes frozen before any of it, beside the code's passing ops.
        val passingCode = light.ops.filter { it.status == SleepOp.PROPOSED }
        // Cools last: when ops clash the gate refuses last first, and cooling is worth least.
        val ordered = (passingCode + proposed).sortedBy { if (it.kind == SleepOp.COOL) 1 else 0 }
        val judged = withContext(Dispatchers.Default) { SleepGate.judge(v, ordered, light.probes, light.n, read) }
        val ops = light.ops.filter { it.status != SleepOp.PROPOSED } + judged
        val (after, itemsAfter) = withContext(Dispatchers.Default) {
            read(judged.filter { it.status == SleepOp.PROPOSED }.fold(v) { acc, op -> SleepOps.apply(acc, op, light.n).getOrThrow() })
        }
        return light.copy(
            level = SleepRecord.STANDARD, ops = ops.sortedBy { it.n }, after = SleepProbes.score(after, itemsAfter, light.probes),
            spent = price?.let { Prices.cost(it, usage) } ?: 0.0, costUnknown = price == null,
            aiShown = shown, notReached = total - shown,
        )
    } finally {
        clock.cancel()
        closeBackend(model)
        served?.stop()
    }
}

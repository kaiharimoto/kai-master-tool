package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.async.Awake
import kotlinx.coroutines.launch
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.anthropic.client.AnthropicClient
import com.anthropic.client.okhttp.AnthropicOkHttpClient
import com.anthropic.models.messages.batches.BatchCreateParams
import com.anthropic.models.messages.batches.MessageBatch
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepAnswers
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOps
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Message Batches (O.3d, folded into W.3d): many single messages at half price, answered within a day. Anthropic's API only.
 * Results are read by `custom_id`, never by position.
 */
internal interface SleepBatches {
    fun create(model: String, system: String, asks: List<Pair<String, String>>): String

    /** Whether the batch has ended (every request answered, errored or expired). */
    fun ended(id: String): Boolean

    /** Each request's text, or null when it errored, expired or was cancelled; and what it used. */
    fun results(id: String): Map<String, Pair<String?, Usage>>
}

internal class AnthropicBatches(key: String, baseUrl: String?) : SleepBatches {
    private val client: AnthropicClient = AnthropicOkHttpClient.builder().apiKey(key).apply { if (!baseUrl.isNullOrBlank()) baseUrl(baseUrl) }.build()

    override fun create(model: String, system: String, asks: List<Pair<String, String>>): String {
        val b = BatchCreateParams.builder()
        for ((id, user) in asks) {
            b.addRequest(
                BatchCreateParams.Request.builder().customId(id)
                    .params(BatchCreateParams.Request.Params.builder().model(model).maxTokens(1_024).system(system).addUserMessage(user).build())
                    .build(),
            )
        }
        return client.messages().batches().create(b.build()).id()
    }

    override fun ended(id: String): Boolean = client.messages().batches().retrieve(id).processingStatus() == MessageBatch.ProcessingStatus.ENDED

    override fun results(id: String): Map<String, Pair<String?, Usage>> = client.messages().batches().resultsStreaming(id).use { stream ->
        stream.stream().iterator().asSequence().associate { r ->
            val m = r.result().succeeded().map { it.message() }.orElse(null)
            val text = m?.content()?.mapNotNull { b -> b.text().map { it.text() }.orElse(null) }?.joinToString("\n")
            val usage = m?.usage()?.let { u -> Usage(input = u.inputTokens(), output = u.outputTokens()) } ?: Usage()
            r.customId() to (text to usage)
        }
    }
}

/** The batches for [c], where its provider has them: Anthropic's API, with its key. */
internal fun AiState.batchesFor(c: AiConnection): SleepBatches? {
    if (Providers.byId(c.provider)?.wire != Wire.ANTHROPIC) return null
    return AnthropicBatches(secret(c) ?: return null, c.baseUrl)
}

/**
 * A Deep sleep (W.3d; `W.md` §8.3): Sleep with Ai first, then the answer probes on both sides — the frozen brain, and the
 * changeset applied — each ask one message of its side's own brain. Batched at half price where the connection has batches
 * (the record keeps the batch's id and the sleep resumes by it after a restart: [sleepResume]); else asked inline, a plan's
 * app through a tool server of its own that serves nothing. The paired reading decides: worse offers Ai's ops as Undo,
 * underpowered leaves them to the person, passed says so.
 */
internal suspend fun AiState.sleepDeep(
    deck: String,
    minutes: Int,
    make: (AiConnection) -> ModelBackend = { newBackend(it) },
    batches: SleepBatches? = sleepConnection(prefs.sleep)?.let { batchesFor(it) },
    profile: SleepProfile = prefs.sleep,
): Result<SleepRecord> = runCatching {
    val connection = sleepConnection(profile) ?: error("Set up a connection first.")
    // The questions and their answers are on this computer's disk (BlindWork): never asked where the model can read it.
    BlindWork.refusal(connection.provider, "A Deep sleep")?.let { error(it) }
    SleepProfile.refusal(profile, Prices.of(connection) != null)?.let { error(it) }
    oneJob(deck, awake = true) { deepNow(deck, minutes, make, batches, connection, profile) }
}

private suspend fun AiState.deepNow(
    deck: String,
    minutes: Int,
    make: (AiConnection) -> ModelBackend,
    batches: SleepBatches?,
    connection: AiConnection,
    profile: SleepProfile,
): SleepRecord {
    // The profile's cap is the sweep's; the answer probes' cost is said before Deep starts and kept in its review.
    val standard = withAiNow(deck, minutes, make, connection, profile)
    val (asks, questions) = probeAsks(deck, standard)
    val price = Prices.of(connection)
    val estimate = SleepAnswers.estimate(questions.size, price, batched = batches != null)
    var record = standard.copy(level = SleepRecord.DEEP, questions = questions, estimate = estimate)
    // The profile's cap covers the probes too (the review of the brain's finish): a batch whose estimate is past what is left is
    // not sent — the probes are asked inline instead, stopping at the cap.
    val left = if (profile.dollars > 0.0) profile.dollars - standard.spent else null
    val batchFits = left == null || (estimate != null && estimate <= left)
    if (batches != null && batchFits) {
        val id = withContext(Dispatchers.IO) { batches.create(connection.model, SleepAnswers.SYSTEM, asks) }
        record = record.copy(batch = id)
        files.write(SleepPaths.record(deck, record.n), SleepCodec.write(record))
        return record
    }
    // Asked as the sleep's own task (O.5a): seen in the crew's block and stopped by its Stop, like the sweep before it.
    val answer: suspend () -> String = {
        val answered = askInline(connection, asks, make, minutes.coerceAtLeast(1), capOf(profile, price, standard.spent))
        SleepCodec.write(finishDeep(deck, record, answered, price, batched = false, connection, make, profile))
    }
    val text = if (crews.here) crews.codeTask("sleep-$deck-${record.n}", null, "Sleep ${record.n}, Deep: the answer probes asked, before and after", Roles.SLEEPER, answer).getOrThrow() else answer()
    return SleepCodec.record(text) ?: error("The sleep's record could not be read.")
}

/**
 * A Deep sleep waiting for its batch, looked at again (on opening the brain, after a restart): finished when the batch has
 * ended — an errored or expired ask asked once more inline, else not answered — and still waiting otherwise.
 */
internal suspend fun AiState.sleepResume(
    deck: String,
    make: (AiConnection) -> ModelBackend = { newBackend(it) },
    batches: SleepBatches? = sleepConnection(prefs.sleep)?.let { batchesFor(it) },
): SleepRecord? {
    val r = sleeps(deck).firstOrNull() ?: return null
    if (r.level != SleepRecord.DEEP || r.batch.isEmpty() || r.answers != null) return r
    val b = batches ?: return r
    // Sleep's own connection, as the batch was made on (the review of the brain's finish), never the panel's.
    val connection = sleepConnection(prefs.sleep) ?: return r
    if (!withContext(Dispatchers.IO) { runCatching { b.ended(r.batch) }.getOrDefault(false) }) return r
    val got = withContext(Dispatchers.IO) { b.results(r.batch) }
    return finishDeep(deck, r, got, Prices.of(connection), batched = true, connection, make, prefs.sleep)
}

/** Every ask of a sleep's probes: its key and its message, each side from its own brain; and the questions, frozen. */
private suspend fun AiState.probeAsks(deck: String, r: SleepRecord): Pair<List<Pair<String, String>>, List<SleepAnswers.Question>> {
    val (view, read) = sleepView(deck) ?: error("This deck's brain could not be read.")
    return withContext(Dispatchers.Default) {
        val (before, itemsBefore) = read(view)
        val passing = r.ops.filter { it.status == SleepOp.PROPOSED }
        val (after, itemsAfter) = read(passing.fold(before) { v, op -> SleepOps.apply(v, op, r.n).getOrThrow() })
        val questions = SleepAnswers.draw(before)
        val asks = questions.flatMapIndexed { i, q ->
            (1..SleepAnswers.ASKS).flatMap { k ->
                listOf(
                    SleepAnswers.key(i, SleepAnswers.BEFORE, k) to SleepAnswers.message(before, itemsBefore, q),
                    SleepAnswers.key(i, SleepAnswers.AFTER, k) to SleepAnswers.message(after, itemsAfter, q),
                )
            }
        }
        asks to questions
    }
}

/** Whether the asks' [Usage] so far, on top of [spent], has reached [profile]'s cap at [price]'s list prices. */
private fun capOf(profile: SleepProfile, price: Prices.Price?, spent: Double): (Usage) -> Boolean =
    { u -> price != null && profile.capReached(spent + Prices.cost(price, u)) }

/**
 * Asks answered one at a time, no tools; a plan's app through a tool server that serves none. Unreached within [minutes] this computer is awake (B1224), or past
 * the cap ([capped], on every call's usage so far, a failed ask's too): null.
 */
private suspend fun AiState.askInline(
    connection: AiConnection,
    asks: List<Pair<String, String>>,
    make: (AiConnection) -> ModelBackend,
    minutes: Int,
    capped: (Usage) -> Boolean = { false },
): Map<String, Pair<String?, Usage>> {
    val served = if (runsAsCli(connection)) ownMcp(emptyList()) { c -> Part.ToolResult(c.id, c.name, "No tools here.", isError = true) } else null
    val model = if (served != null) newBackend(connection, served) else make(connection)
    val clock = scope.launch(Dispatchers.Default) { Awake.delay(minutes * 60_000L) }
    try {
        val out = LinkedHashMap<String, Pair<String?, Usage>>()
        var total = Usage()
        for ((id, user) in asks) {
            if (clock.isCompleted || capped(total)) { out[id] = null to Usage(); continue }
            var said: String? = null
            var used = Usage()
            AgentLoop(model, ToolRunner { c -> Part.ToolResult(c.id, c.name, "No tools here.", isError = true) }, maxSteps = 1, now = System::currentTimeMillis, budget = budgetFor(connection))
                .run(TurnRequest(SleepAnswers.SYSTEM, listOf(ChatTurn.user(user)), emptyList(), connection.model, "low"))
                .tracedFor(this, AiSession.MODE_SLEEP, "sleep-probes", connection).collect { e ->
                    when (e) {
                        is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                        is AgentEvent.Round -> used += e.usage
                        else -> Unit
                    }
                }
            total += used
            out[id] = said to used
        }
        return out
    } finally {
        clock.cancel()
        closeBackend(model)
        served?.stop()
    }
}

/** Every ask graded by its key; one not answered asked once more inline, else not answered; then read, priced and kept. */
private suspend fun AiState.finishDeep(
    deck: String,
    r: SleepRecord,
    got: Map<String, Pair<String?, Usage>>,
    price: Prices.Price?,
    batched: Boolean,
    connection: AiConnection,
    make: (AiConnection) -> ModelBackend,
    profile: SleepProfile,
): SleepRecord {
    val (asks, _) = probeAsks(deck, r)
    val missing = asks.filter { (id, _) -> got[id]?.first == null }
    var usage = Usage()
    var usageInline = Usage()
    got.values.forEach { usage += it.second }
    // What the first asks cost, the batch's at half: an ask again stops at what is left of the cap.
    val spentSoFar = r.spent + (price?.let { Prices.cost(it, usage) * (if (batched) 0.5 else 1.0) } ?: 0.0)
    val again = if (missing.isEmpty()) emptyMap() else askInline(connection, missing, make, 10, capOf(profile, price, spentSoFar))
    again.values.forEach { usageInline += it.second }
    val asked = r.questions.flatMapIndexed { i, q ->
        (1..SleepAnswers.ASKS).flatMap { k ->
            listOf(SleepAnswers.BEFORE, SleepAnswers.AFTER).map { side ->
                val key = SleepAnswers.key(i, side, k)
                val said = got[key]?.first ?: again[key]?.first
                SleepAnswers.Asked(q.id, side, k, answered = said != null, pass = said != null && SleepAnswers.grade(q, said))
            }
        }
    }
    val reading = SleepAnswers.read(asked)
    // Worse: Ai's merges and distils are offered as Undo — they stay proposed for the person, marked by the reading.
    val spentProbes = price?.let { Prices.cost(it, usage) * (if (batched) 0.5 else 1.0) + Prices.cost(it, usageInline) } ?: 0.0
    val done = r.copy(asked = asked, answers = reading, spent = r.spent + spentProbes, costUnknown = r.costUnknown || price == null)
    files.write(SleepPaths.record(deck, done.n), SleepCodec.write(done))
    return done
}

/** What a Deep sleep of [deck] will cost, said before it starts: dollars at list prices (halved when batched), or a plan's calls. */
internal suspend fun AiState.deepEstimate(deck: String): String {
    val connection = sleepConnection(prefs.sleep) ?: return "Set up a connection first."
    BlindWork.refusal(connection.provider, "A Deep sleep")?.let { return it }
    val (view, read) = sleepView(deck) ?: return "This deck's brain could not be read."
    val questions = withContext(Dispatchers.Default) { SleepAnswers.draw(read(view).first).size }
    if (questions == 0) return "Nothing in this brain makes a question code can grade yet: a Deep sleep would be underpowered."
    val calls = SleepAnswers.calls(questions)
    val batched = batchesFor(connection) != null
    val dollars = SleepAnswers.estimate(questions, Prices.of(connection), batched)
    return "Deep: $questions questions, $calls answers" + (if (batched) " in a batch at half price (up to a day)" else "") + ", besides Ai's tidying: " +
        (dollars?.let { "≈ ${Prices.dollars(it)} at list prices." } ?: "about $calls calls of your plan.")
}

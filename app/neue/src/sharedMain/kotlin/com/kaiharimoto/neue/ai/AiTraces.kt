package com.kaiharimoto.neue.ai

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.ai.trace.traced
import com.kaiharimoto.mastertool.core.ai.trace.tracedTurn
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.time.LocalDate

/**
 * Every run of Ai, traced (Phase H, H.8; `docs/ROADMAP.md` F5): kept in memory for the Context panel and appended to
 * `<data>/ai/traces/<day>.jsonl`, the days past two weeks deleted. This device's own, never synced or backed up, and never
 * a word of the conversation ([RunTrace]): what the diagnostics file carries.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class AiTraces internal constructor(private val dir: () -> File) {
    // One writer at a time, so two runs ending together never interleave their lines.
    private val scope = Background.scope("Ai's traces", Dispatchers.IO.limitedParallelism(1))
    private var pruned = ""

    /** This launch's runs, newest last, at most [MAX]. */
    var recent by mutableStateOf<List<RunTrace>>(emptyList())
        private set

    fun keep(t: RunTrace) {
        live.remove(t.id)
        // Runs end on several threads at once now (a crew's agents): one at a time, or one would lose another's.
        synchronized(this) { recent = (recent + t).takeLast(MAX) }
        scope.launch { write(t) }
    }

    /** Runs under way, by id: their spend so far counts before they end (the second review, M3). */
    private val live = java.util.concurrent.ConcurrentHashMap<String, RunTracer>()

    /** The ids given in the millisecond [given]. */
    private val inIt = HashSet<String>()
    private var given = 0L

    /** The id of a run of [session] begun at [now]: a crew's agents are all of one conversation, and begin at once (B1270). */
    fun idOf(session: String, now: Long): String = synchronized(inIt) {
        if (now != given) inIt.clear()
        given = now
        val own = "$session-$now"
        generateSequence(1) { it + 1 }.map { if (it == 1) own else "$own-$it" }.first(inIt::add)
    }

    /** [t] has begun: its spend counts from now ([readKnown]); [keep] lets it go when it ends. */
    fun begun(id: String, t: RunTracer) {
        live[id] = t
    }

    /** This launch's runs of conversation [session]. */
    fun of(session: String): List<RunTrace> = recent.filter { it.session == session }

    /** The runs of the last [days] days on this device, oldest first: what the diagnostics file carries. */
    suspend fun read(days: Int = TraceBook.KEEP_DAYS): List<RunTrace> = withContext(Dispatchers.IO) {
        dir().listFiles().orEmpty().filter { it.name.endsWith(".jsonl") }.sortedBy { it.name }.takeLast(days)
            .flatMap { f -> runCatching { TraceBook.read(f.readText()) }.getOrDefault(emptyList()) }
    }

    /**
     * The last [days] of traces, or a failure when a day's file is there and cannot be read: what the channel's governor reads
     * (the review of S5, finding 5), where spend that cannot be measured must never read as none. No files yet is none spent.
     */
    suspend fun readKnown(days: Int): Result<List<RunTrace>> = withContext(Dispatchers.IO) {
        runCatching {
            val d = dir()
            // A folder there that cannot be listed is a failure, never "no runs"; no folder yet is no run yet.
            val files = if (!d.exists()) emptyArray() else d.listFiles() ?: error("The traces' folder could not be listed")
            val ended = files.filter { it.name.endsWith(".jsonl") }.sortedBy { it.name }.takeLast(days)
                .flatMap { f -> TraceBook.readStrict(f.readText()) }
            // And the runs under way (the second review, M3): a long run's spend counts before it ends.
            val ids = ended.mapTo(HashSet()) { it.id }
            ended + live.values.map { it.live() }.filter { it.id !in ids }
        }
    }

    /** The day files, for the diagnostics file to carry whole. */
    fun files(): List<File> = dir().listFiles().orEmpty().filter { it.name.endsWith(".jsonl") }.sortedBy { it.name }

    private fun write(t: RunTrace) {
        val d = dir()
        d.mkdirs()
        val day = LocalDate.now().toString()
        File(d, TraceBook.file(day)).appendText(TraceBook.line(t) + "\n")
        if (pruned != day) {
            pruned = day
            TraceBook.stale(d.list().orEmpty().toList(), day).forEach { File(d, it).delete() }
        }
    }

    companion object {
        const val MAX = 200
    }
}

/** [this] run's events traced into [ai]'s traces: the form a loop's `.run(…)` takes before its `.collect`. */
internal fun Flow<AgentEvent>.tracedFor(ai: AiState, mode: String, session: String, connection: AiConnection): Flow<AgentEvent> =
    ai.traced(this, mode, session, connection)

/**
 * [this] turn, asked of a backend directly rather than through a loop (a summary for compaction), traced into [ai]'s traces
 * as a run of its own: the form a bare `model.turn(…)` takes before its `.collect`.
 */
internal fun Flow<BackendEvent>.turnTracedFor(ai: AiState, mode: String, session: String, connection: AiConnection): Flow<BackendEvent> {
    val now = System.currentTimeMillis()
    val id = ai.traces.idOf(session, now)
    val tracer = RunTracer(id, session, mode, connection.provider, connection.model, now)
    ai.traces.begun(id, tracer)
    return tracedTurn(tracer, System::currentTimeMillis) { ai.traces.keep(it) }
}

/**
 * [events] of a run in [mode] on [connection] (conversation [session]), traced into [AiState.traces] as they pass: every
 * loop Ai runs goes through this, the panel's and the helpers' alike.
 */
internal fun AiState.traced(events: Flow<AgentEvent>, mode: String, session: String, connection: AiConnection): Flow<AgentEvent> {
    val now = System.currentTimeMillis()
    val id = traces.idOf(session, now)
    val tracer = RunTracer(id, session, mode, connection.provider, connection.model, now)
    traces.begun(id, tracer)
    return events.traced(tracer, System::currentTimeMillis) { traces.keep(it) }
}

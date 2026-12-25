package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import kotlin.math.round

/** A crew's run as its log folds it, with when the log began and when it last said something. */
data class DigestCrew(val conversation: String, val started: Long, val last: Long, val snapshot: CrewSnapshot)

/** Everything the digest reads, each from a log the app's own code wrote (G4: never a model's words). */
data class DigestInput(
    val from: Long,
    val to: Long,
    val crews: List<DigestCrew> = emptyList(),
    val calls: List<OperatorCall> = emptyList(),
    val inbox: List<InboxMessage> = emptyList(),
    val decisions: List<Decision> = emptyList(),
    val traces: List<RunTrace> = emptyList(),
    val crashes: List<CrashEntry> = emptyList(),
    val readers: Map<String, OperatorReader> = emptyMap(),
    val alive: OperatorAlive? = null,
    /** Knocks refused at the door in the window (`refused.jsonl`'s counts). */
    val knocksRefused: Int = 0,
    /** When a digest was last read before this one (desk_digest in the operator's log), or 0. */
    val lastDigest: Long = 0,
    /** The newest release's paired measures ([PairedMeasures.latest]), or empty. */
    val measures: String = "",
    /** The person's one-tap feedback, every tap kept ([Feedback]); null where it could not be read. */
    val feedback: List<Tap>? = null,
    /** The campaigns that wait for the person's review, each as [OperatorDigest.waits] says it. */
    val reviews: List<String> = emptyList(),
)

/**
 * The daily digest (`docs/operator/REDTEAM.md` G4, U10, A7; AUTONOMY §4.2): what ran, what ended and why, what was learned
 * (G2's decisions), what was refused, the channel's volume apart from everything else (A10), what was spent, the app's
 * health, and who has been in touch — computed from the logs alone, never written by a model, and short on a quiet night.
 * Each line names the file it came from, so any number in it can be checked. Pure.
 */
object OperatorDigest {
    /** At most this many items named in one line; the rest are counted. */
    const val NAMED = 5

    fun of(d: DigestInput, time: (Long) -> String): String = buildString {
        val span = d.to - d.from
        append("Digest of ${time(d.from)} to ${time(d.to)} (${hours(span)}), computed from the app's logs; no model wrote it.\n")
        if (d.lastDigest > 0) append("Your last digest: ${time(d.lastDigest)}, ${hours(d.to - d.lastDigest)} ago.\n")
        else append("No digest was read before this one.\n")
        fun inWindow(at: Long) = at in d.from..d.to

        // What ran: every run of Ai by its mode (ai/traces/), and crews begun (ai/crews/).
        val runs = d.traces.filter { inWindow(it.started) }
        val begun = d.crews.filter { inWindow(it.started) }
        if (runs.isEmpty() && begun.isEmpty()) append("Ran: nothing.\n") else {
            append("Ran: ${runs.size} run${s(runs.size)} of Ai")
            if (runs.isNotEmpty()) append(" (" + runs.groupingBy { it.mode.ifBlank { "chat" } }.eachCount().entries.sortedByDescending { it.value }.joinToString { "${it.key} ${it.value}" } + ")")
            if (begun.isNotEmpty()) append("; ${begun.size} crew${s(begun.size)} begun: ${named(begun.map { OneLine.of(it.conversation) })}")
            append(". [ai/traces/, ai/crews/]\n")
        }

        // What ended, and why: a crew's run over, and every task that ended short of done.
        val over = d.crews.filter { it.snapshot.over && inWindow(it.last) }
        val short = d.crews.flatMap { c -> c.snapshot.tasks.filter { it.state.ended && it.state != TaskState.DONE && (it.endedAt ?: 0) in d.from..d.to }.map { c.conversation to it } }
        if (over.isNotEmpty() || short.isNotEmpty()) {
            append("Ended:")
            over.take(NAMED).forEach { c -> append(" crew ${OneLine.of(c.conversation)} over" + (c.snapshot.overWhy?.let { ": ${OneLine.quoted(it, 120)}" } ?: "") + ";") }
            if (over.size > NAMED) append(" ${over.size - NAMED} more crews over;")
            short.take(NAMED).forEach { (c, t) -> append(" ${OneLine.of(c)}/${OneLine.of(t.id)} ${t.state.word}" + (t.why.takeIf { it.isNotBlank() }?.let { ": ${OneLine.quoted(it, 120)}" } ?: "") + ";") }
            if (short.size > NAMED) append(" ${short.size - NAMED} more tasks short of done;")
            append(" [ai/crews/]\n")
        }

        // What was learned or decided (G2): by kind and by who the record names.
        val decided = d.decisions.filter { inWindow(it.at) }
        if (decided.isNotEmpty()) {
            append("Decided: ")
            append(decided.groupBy { it.who }.entries.joinToString("; ") { (who, ds) ->
                who.words + ": " + ds.groupingBy { "${it.kind} ${it.outcome}" }.eachCount().entries.joinToString { "${it.value} ${it.key}" }
            })
            append(". [desk_decisions]\n")
        }

        // A campaign with too many drafts held for the person starts nothing that asks a model until some are reviewed.
        if (d.reviews.isNotEmpty()) append("Paused for review: ${named(d.reviews)}. [ai/swarm/]\n")

        // What was refused: the operator's calls by code, Ai's messages by the governor, knocks at the door.
        val calls = d.calls.filter { inWindow(it.at) }
        val refusedCalls = calls.filter { !it.ok && it.code.isNotEmpty() }
        val governor = d.inbox.filter { inWindow(it.at) && it.kind == OperatorInbox.NOTICE && OperatorCodes.GOVERNOR in it.words }
        if (refusedCalls.isEmpty() && governor.isEmpty() && d.knocksRefused == 0) append("Refused: nothing.\n") else {
            append("Refused:")
            if (refusedCalls.isNotEmpty()) append(" your calls ${refusedCalls.size} (" + refusedCalls.groupingBy { it.code }.eachCount().entries.joinToString { "${it.key} ${it.value}" } + ");")
            if (governor.isNotEmpty()) append(" Ai's messages ${governor.size} by the governor;")
            if (d.knocksRefused > 0) append(" knocks at the door ${d.knocksRefused};")
            append(" [operator/log.jsonl, operator/inbox.jsonl, operator/refused.jsonl]\n")
        }

        // The channel, apart from the ground truth (REDTEAM A10).
        val fromAi = d.inbox.filter { OperatorInbox.fromAi(it) && inWindow(it.at) }
        val turns = calls.count { it.ok && it.tool == OperatorTools.AI_SAY }
        if (fromAi.isNotEmpty() || turns > 0) {
            append("Channel: Ai sent ${fromAi.size}")
            if (fromAi.isNotEmpty()) append(" (" + fromAi.groupingBy { it.kind.removePrefix("ai_") }.eachCount().entries.joinToString { "${it.key} ${it.value}" } + ")")
            append("; your turns to Ai $turns. [operator/channel.json]\n")
        }

        // What was spent: the traces' tokens and list-price dollars.
        if (runs.isNotEmpty()) {
            val read = runs.sumOf { it.usage.read }
            val written = runs.sumOf { it.usage.output }
            val dollars = runs.mapNotNull { it.costUsd }.sum()
            val unpriced = runs.count { it.costUsd == null && it.usage.read + it.usage.output > 0 }
            append("Spent: ${tokens(read)} tokens read, ${tokens(written)} written")
            if (dollars > 0) append(", about $" + cents(dollars) + " at list prices")
            if (unpriced > 0) append(" ($unpriced run${s(unpriced)} with no price: a plan's, counted in tokens only)")
            append(". [ai/traces/]\n")
        }

        // The app's health: crashes and ends it could not catch, and this launch's stamps.
        val crashes = CrashJournal.crashes(d.crashes).filter { inWindow(it.at) }
        append("Health: ")
        if (crashes.isEmpty()) append("no crash") else {
            append("${crashes.size} crash${if (crashes.size == 1) "" else "es"} (" + crashes.groupingBy { it.kind }.eachCount().entries.joinToString { "${it.key} ${it.value}" } + "; ")
            append("fingerprints " + named(crashes.map { it.fingerprint.take(12) }.distinct()) + ")")
        }
        d.alive?.let { a ->
            append("; ${a.version} running since ${time(a.at)}, its server " + if (a.serverAt > 0) "open since ${time(a.serverAt)}" else "not open")
        }
        append(". [crashes/, operator/alive.json]\n")
        // AUTONOMY §4.4: the release against the one before, on records the loop never writes; each deck's in desk_measures.
        if (d.measures.isNotBlank()) append("Measures: ").append(d.measures).append(" [operator/hours.json, crashes/, ai/traces/; desk_measures]\n")
        // AUTONOMY §3 and A14: the person's taps in the window, and when they have been quiet, the sentence Claude reads.
        d.feedback?.let { append(Feedback.digest(it, d.from, d.to)).append("\n") }

        // Missed check-ins (G3): a reader past the cadence it declared.
        CheckIns.missed(d.readers, d.to).forEach { append("Missed: ").append(CheckIns.words(it, time)).append(" [operator/readers.json]\n") }

        // Who has been in touch: each reader's last read and where it read to.
        val newest = d.inbox.maxOfOrNull { it.id } ?: 0
        if (d.readers.isEmpty()) append("Contact: no reader has read the inbox.\n") else {
            append("Contact: " + d.readers.entries.joinToString("; ") { (name, r) ->
                val unread = d.inbox.count { it.id > r.cursor }
                "${OneLine.of(name)} last here ${if (r.at > 0) "${hours(d.to - r.at)} ago" else "never"}, ${if (unread == 0) "nothing unread" else "$unread unread (newest #$newest)"}"
            } + ". [operator/readers.json]\n")
        }
    }

    /** Campaign [id] waiting for the person, [words] as the app tells them (`ForReview.words`). */
    fun waits(id: String, name: String, words: String): String = "${OneLine.of(name.ifBlank { id }, 80)} ($id) tells kai “$words”"

    private fun s(n: Int) = if (n == 1) "" else "s"

    private fun named(all: List<String>): String =
        all.take(NAMED).joinToString() + if (all.size > NAMED) " and ${all.size - NAMED} more" else ""

    fun hours(ms: Long): String {
        val m = (ms / 60_000).coerceAtLeast(0)
        return when {
            m < 60 -> "$m min"
            m < 48 * 60 -> "${m / 60} h" + if (m % 60 >= 1 && m < 6 * 60) " ${m % 60} min" else ""
            else -> "${m / (24 * 60)} days"
        }
    }

    private fun tokens(n: Long): String = when {
        n >= 1_000_000 -> "${n / 100_000 / 10.0}M"
        n >= 1_000 -> "${n / 1_000}k"
        else -> "$n"
    }

    private fun cents(d: Double): String {
        val c = round(d * 100).toLong()
        return "${c / 100}." + (c % 100).toString().padStart(2, '0')
    }
}

/**
 * Missed check-ins (`docs/operator/REDTEAM.md` G3, R15, A7): a reader that said how often it checks in ([OperatorReader.every])
 * and has not read the inbox for that long and its [grace]. The app says so to kai once a spell, and the digest says so. Pure.
 */
object CheckIns {
    const val HOUR_MS = 3_600_000L
    /** The longest cadence a reader may declare: a week. */
    const val MAX_HOURS = 168

    data class Missed(val reader: String, val last: Long, val every: Long, val late: Long)

    /** Room past a cadence before it counts as missed: a quarter of it, and at least a quarter of an hour. */
    fun grace(every: Long): Long = maxOf(every / 4, 15 * 60_000L)

    fun missed(readers: Map<String, OperatorReader>, now: Long): List<Missed> = readers.mapNotNull { (name, r) ->
        if (r.every <= 0 || r.at <= 0) return@mapNotNull null
        val late = now - r.at - r.every
        if (late > grace(r.every)) Missed(name, r.at, r.every, late) else null
    }

    /** A miss by its reader and the call it is late after: said once, dismissed once (the review of G2, E). */
    fun key(m: Missed): String = "${m.reader}@${m.last}"

    /** `operator/checkins.json`: the misses already said in the log, and those kai dismissed — across restarts. */
    const val FILE = "checkins.json"

    @kotlinx.serialization.Serializable
    data class Marks(val said: List<String> = emptyList(), val dismissed: List<String> = emptyList()) {
        /** [key] said; at most [KEEP] of each kept, the newest. */
        fun said(key: String) = copy(said = (said - key + key).takeLast(KEEP))
        fun dismissed(key: String) = copy(dismissed = (dismissed - key + key).takeLast(KEEP))
    }

    private const val KEEP = 200
    private val json = kotlinx.serialization.json.Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun read(text: String?): Marks = text?.let { runCatching { json.decodeFromString(Marks.serializer(), it) }.getOrNull() } ?: Marks()

    fun write(marks: Marks): String = json.encodeToString(Marks.serializer(), marks)

    /** The line kai reads in the app, and the digest says. */
    fun words(m: Missed, time: (Long) -> String): String =
        "Claude (${OneLine.quoted(m.reader, 40)}) has not called since ${time(m.last)}: it said it would check in every ${OperatorDigest.hours(m.every)}."
}

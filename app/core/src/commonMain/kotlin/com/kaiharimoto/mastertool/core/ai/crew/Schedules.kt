package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * A standing schedule (Phase O, O.2c; `docs/phases/O.md` §8.4): a crew started on a rhythm, under a profile the person
 * confirmed. kai: Ai "has the ability to start it on a regular basis" when the person tells it to — the person's yes on the
 * confirm card, shown whatever the tiers, is that telling.
 *
 * A schedule runs on the desk that confirmed it ([desk]) and nowhere else: synced, it is listed on every device ("made on
 * <deskName>") and runs on one, so two desks never both run it, and a schedule that arrived by sync is never run by a desk
 * that did not confirm it. It runs only while the app is open; a run missed while it was closed happens once at the next
 * open. Every run is a new conversation; a run is skipped while the schedule's last crew still works. Its profile is
 * clamped at each call by the person's settings as they are then (`RunProfile.policy`), never as they were at the yes.
 */
@Serializable
data class Schedule(
    val version: Int = 1,
    val id: String,
    val brief: String,
    val profile: RunProfile,
    /** How often: at least an hour, at most four weeks. */
    val everyMinutes: Int,
    /** The desk that confirmed it, the only one that runs it. */
    val desk: String,
    val deskName: String = "",
    val createdAt: Long = 0L,
    val paused: Boolean = false,
    /** When it last began a run (0: never). */
    val lastRun: Long = 0L,
    /** The conversation its last run began, while that crew may still work. */
    val lastConversation: String = "",
) {
    /** When it is next due: one rhythm after its last run, or after it was made. */
    val nextAt: Long get() = (if (lastRun > 0) lastRun else createdAt) + everyMinutes * 60_000L
}

object Schedules {
    /**
     * [com.kaiharimoto.mastertool.core.ai.ChatTurn.by] of a scheduled run's brief (the review of S5, finding 5): written when
     * the schedule was made — by Ai's tool as often as the person — and put in by the app's clock, so never the person's words
     * there, never evidence, and never the start of a thread to Claude.
     */
    const val BY = "app:schedule"

    /** What a run is said to have come to when its agent left no words at all. */
    const val NO_REPORT = "The run ended without a report."

    /** Whether [run], a scheduled run's conversation, still waits for its report (B476): nothing stands after its brief. */
    fun owed(run: AiSession): Boolean = run.turns.lastOrNull()?.by == BY

    /**
     * What [crew], a scheduled run's, came to: its agent's report, or why it ended. Null while it works, and while it stands
     * as the app closed under it and may still go on: its report comes then.
     */
    fun report(crew: CrewSnapshot): String? {
        val agent = crew.tasks.firstOrNull() ?: return NO_REPORT
        if (!agent.state.ended || (agent.state == TaskState.STOPPED && agent.resumable && !crew.over)) return null
        return agent.report.ifBlank { agent.why }.ifBlank { NO_REPORT }
    }

    /** [run] with its report [words] kept at [now]: after its brief, before whatever the person said there meanwhile. */
    fun reported(run: AiSession, words: String, now: Long): AiSession {
        val after = run.turns.indexOfLast { it.by == BY }.let { if (it < 0) run.turns.size else it + 1 }
        return run.copy(turns = run.turns.take(after) + ChatTurn.assistant(words, now) + run.turns.drop(after), updatedAt = now)
    }

    /** Under `<data>/ai/`: synced, so every device lists them; a bare array, a shape kept for good. */
    const val PATH = "schedules.json"

    const val HOUR = 60
    const val DAY = 24 * 60
    const val WEEK = 7 * DAY
    const val MOST = 4 * WEEK

    private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    /** Forgiving: an entry that cannot be read is passed over, and a file that cannot be read is no schedules. */
    fun read(text: String?): List<Schedule> = readOrNull(text).orEmpty()

    /** [read], telling a file that does not read (null) from an empty one: for whoever writes it back. */
    fun readOrNull(text: String?): List<Schedule>? = if (text.isNullOrBlank()) emptyList() else
        runCatching { JSON.decodeFromString(ListSerializer(Schedule.serializer()), text) }.getOrNull()?.let(::sane)

    private fun sane(read: List<Schedule>): List<Schedule> = read.filter { it.id.isNotBlank() && it.everyMinutes > 0 }
        // At least an hour, at most four weeks, whatever a synced file says (the red team on 680dbe9c): a rhythm clamped is a
        // changed schedule, whose print no longer matches, so it asks for a yes again.
        .map { it.copy(profile = it.profile.sanitised(), everyMinutes = it.everyMinutes.coerceIn(HOUR, MOST)) }

    fun write(list: List<Schedule>): String = JSON.encodeToString(ListSerializer(Schedule.serializer()), list)

    /** A rhythm in words: "daily", "weekly", or "every N hours" (1–672). Null when it is none of these. */
    fun rhythm(words: String?): Int? {
        val w = words?.trim()?.lowercase() ?: return null
        return when {
            w == "daily" || w == "every day" -> DAY
            w == "weekly" || w == "every week" -> WEEK
            w == "hourly" || w == "every hour" -> HOUR
            else -> Regex("""every (\d{1,3}) hours?""").matchEntire(w)?.groupValues?.get(1)?.toIntOrNull()?.takeIf { it in 1..MOST / 60 }?.times(60)
        }
    }

    fun rhythmWords(minutes: Int): String = when (minutes) {
        DAY -> "every day"
        WEEK -> "every week"
        HOUR -> "every hour"
        else -> if (minutes % 60 == 0) "every ${minutes / 60} hours" else "every $minutes minutes"
    }

    /**
     * What a yes was given to (the review of 933f74b3): a fingerprint of the schedule's brief, profile, rhythm and desk —
     * never its pause or its last run, which may change by sync without a new yes. The desk's stamp in the synced file is
     * no proof of a confirmation; this fingerprint, kept on the desk that said yes and never synced, is.
     */
    fun print(s: Schedule): String =
        // SHA-256 (the red team on 680dbe9c; FNV-1a 64 before could be collided in about 2^32 tries) over exactly the fields the
        // card shows ([fields], the re-check of f3caf14a): what the person reads is what a yes is to. A yes kept under an
        // older print no longer matches, so each schedule confirmed before asks once more.
        Sha256.hex(fields(s).joinToString("\n") { (k, v) -> "$k=$v" })

    /**
     * Every field a yes is to, in words, as the card shows it and the print covers it: never its pause, last run or the
     * desk's name, which change by sync without a new yes. One list for both, so the card can never show less than is signed.
     */
    fun fields(s: Schedule): List<Pair<String, String>> {
        val p = s.profile.sanitised()
        val b = p.budget.sanitised()
        return listOf(
            "Schedule" to s.id,
            BRIEF to s.brief,
            "How often" to "${rhythmWords(s.everyMinutes)} (${s.everyMinutes} minutes)",
            "Runs on the desk" to s.desk,
            "Profile" to "'${p.name}'",
            "May write" to p.tiers.write,
            "May reach outside the app" to p.tiers.outward,
            "May delete" to p.tiers.destructive,
            "What it may touch" to (if (p.scope.isEmpty()) "nothing named (reading only)" else p.scope.joinToString(", ")),
            "Card effects" to p.writeEffects + if (p.effectsBudget > 0) ", up to ${p.effectsBudget} cards without asking" else "",
            "Each run within" to when (b.kind) {
                RunBudget.CLOCK -> "${b.minutes} minutes"
                RunBudget.PLAN -> "${b.planPercent} % of the plan's week"
                RunBudget.DOLLARS -> "$" + b.dollars
                else -> "no limit set"
            },
            "Agents at once" to p.parallel.toString(),
            "How deep agents start others" to p.depth.toString(),
            "When an agent needs you" to p.asks,
            "After a restart" to if (p.resume) "goes on by itself" else "waits for your Go on",
            "Consults per task" to p.consults.toString(),
            "Versions" to "schedule ${s.version}, profile ${p.version}",
        )
    }

    /** Where this desk keeps what it said yes to: under `<data>/ai/run/`, never synced. A bare object, id to fingerprint. */
    const val CONFIRMED_PATH = "run/confirmed.json"

    fun readConfirmed(text: String?): Map<String, String> = text?.let { t ->
        runCatching { JSON.decodeFromString(MapSerializer(String.serializer(), String.serializer()), t) }.getOrNull()
    }.orEmpty()

    fun writeConfirmed(map: Map<String, String>): String = JSON.encodeToString(MapSerializer(String.serializer(), String.serializer()), map)

    /** Whether [s] is what this desk said yes to, as it stands now. */
    fun confirmedHere(s: Schedule, desk: String, confirmed: Map<String, String>): Boolean =
        desk.isNotBlank() && s.desk == desk && confirmed[s.id] == print(s)

    /**
     * [s] with no moment later than [now] (B418): one that ran, or was made, while the computer's clock stood ahead would not
     * run until that time came. Its rhythm goes from now instead. Only once it has stood ahead for [AHEAD_TICKS] ([ahead]).
     */
    fun righted(s: Schedule, now: Long): Schedule =
        if (s.lastRun <= now && s.createdAt <= now) s else s.copy(lastRun = minOf(s.lastRun, now), createdAt = minOf(s.createdAt, now))

    /**
     * How many ticks of the clock in a row a schedule stands ahead before it is [righted]: an hour of them. A computer whose clock
     * stands far behind for a moment, until the network sets it, has every schedule ahead too: righted then, each would run again,
     * and be paid for, as soon as the clock was right.
     */
    const val AHEAD_TICKS = 60

    /** The schedules of [desk] that stand ahead of [now], each with how many ticks in a row it has: [was] is the last tick's. */
    fun ahead(list: List<Schedule>, now: Long, desk: String, was: Map<String, Int>): Map<String, Int> =
        list.filter { it.desk == desk && (it.lastRun > now || it.createdAt > now) }.associate { it.id to (was[it.id] ?: 0) + 1 }

    /**
     * What is due on [desk] at [now] — only what this desk confirmed as it stands ([confirmed]) — and what is skipped because
     * its last crew still works ([live]).
     */
    data class Due(val run: List<Schedule>, val skipped: List<Schedule>)

    fun due(list: List<Schedule>, now: Long, desk: String, confirmed: Map<String, String>, live: (Schedule) -> Boolean): Due {
        val ready = list.filter { !it.paused && confirmedHere(it, desk, confirmed) && now >= it.nextAt }
        val (skip, run) = ready.partition(live)
        return Due(run, skip)
    }

    /**
     * [list] once Forget everything has run on the desk [desk]: its own schedules gone, every other desk's kept (the review of
     * W.2a). A deletion merges as gone on every device, so this desk's go everywhere and the others' nowhere.
     */
    fun forget(list: List<Schedule>, desk: String): List<Schedule> = if (desk.isBlank()) list else list.filter { it.desk != desk }

    /** [s] as begun at [now] in [conversation]: a missed run happens once, never once per rhythm missed. */
    fun ran(s: Schedule, now: Long, conversation: String): Schedule = s.copy(lastRun = now, lastConversation = conversation)

    /**
     * A schedule's card, said in full before the person's yes: every field its print covers ([fields]) — what it does, how
     * often, where, and everything its profile allows (the re-check of f3caf14a: a planted schedule cannot read like a
     * harmless one) — then how it runs.
     */
    fun card(s: Schedule): String = buildString {
        fun line(k: String, v: String) = "$k: ${OneLine.flat(v, v.length)}"
        val fields = fields(s)
        fields.filter { it.first != BRIEF }.forEach { (k, v) ->
            appendLine(line(k, if (k == "Runs on the desk") "${s.deskName.ifBlank { "this desk" }} ($v)" else v))
        }
        appendLine("Each run is a new conversation, while the app is open on that computer.")
        appendLine("It never goes past Settings › Ai as they are at each run. Pause or delete it in Settings › Ai › Schedules.")
        append(line(BRIEF, s.brief))
    }

    /** The brief's name on the card: whoever wrote it, it stands last and on one line, so none of it reads as a line above. */
    private const val BRIEF = "What"
}

package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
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
    /** Under `<data>/ai/`: synced, so every device lists them; a bare array, a shape kept for good. */
    const val PATH = "schedules.json"

    const val HOUR = 60
    const val DAY = 24 * 60
    const val WEEK = 7 * DAY
    const val MOST = 4 * WEEK

    private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    /** Forgiving: an entry that cannot be read is passed over, and a file that cannot be read is no schedules. */
    fun read(text: String?): List<Schedule> = text?.let { t ->
        runCatching { JSON.decodeFromString(ListSerializer(Schedule.serializer()), t) }.getOrNull()
    }.orEmpty().filter { it.id.isNotBlank() && it.everyMinutes > 0 }.map { it.copy(profile = it.profile.sanitised()) }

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

    /** What is due on [desk] at [now], and what is skipped because its last crew still works ([live]). */
    data class Due(val run: List<Schedule>, val skipped: List<Schedule>)

    fun due(list: List<Schedule>, now: Long, desk: String, live: (Schedule) -> Boolean): Due {
        val ready = list.filter { !it.paused && it.desk == desk && desk.isNotBlank() && now >= it.nextAt }
        val (skip, run) = ready.partition(live)
        return Due(run, skip)
    }

    /** [s] as begun at [now] in [conversation]: a missed run happens once, never once per rhythm missed. */
    fun ran(s: Schedule, now: Long, conversation: String): Schedule = s.copy(lastRun = now, lastConversation = conversation)

    /** A schedule's card, said in full before the person's yes: its profile, its budget per run, its rhythm, its desk. */
    fun card(s: Schedule): String = buildString {
        appendLine("What: ${s.brief}")
        appendLine("How often: ${rhythmWords(s.everyMinutes)}, while the app is open on this computer (${s.deskName.ifBlank { "this desk" }}).")
        appendLine("Each run: a new conversation under '${s.profile.name}', within ${s.profile.budget.words}.")
        if (!s.profile.resume) appendLine("A run the app closed under does not go on by itself: its agents wait for your Go on.")
        append("It never goes past Settings › Ai as they are at each run. Pause or delete it in Settings › Ai › Schedules.")
    }
}

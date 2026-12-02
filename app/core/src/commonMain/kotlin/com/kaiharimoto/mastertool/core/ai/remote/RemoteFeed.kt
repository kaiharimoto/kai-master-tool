package com.kaiharimoto.mastertool.core.ai.remote

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What the desk shows a paired phone (O.3e; `O.md` §10.1): its crews folded as the Crew panel folds them, the questions
 * waiting in the tray, the schedules, and the profiles a Start may name. Words and states only — never a key, a pin, a
 * transcript or a brief longer than a glance.
 */
@Serializable
data class RemoteFeed(
    val crews: List<Crew> = emptyList(),
    val questions: List<Question> = emptyList(),
    val schedules: List<Sched> = emptyList(),
    val profiles: List<Profile> = emptyList(),
    /**
     * The crews' changes waiting for the person's Keep (2026-12, review from the phone): each in words a glance long, named by
     * its crew's conversation and its number. Kept or undone only by a signed message, one change at a time.
     */
    val reviews: List<Change> = emptyList(),
    /** The desk through kai's door (2026-12, [DoorThrottle.url]), when the person allows it there; "" for the home network only. */
    val door: String = "",
) {
    /** A profile a Start may name, with the minutes the person last gave it at the desk: the phone's default. */
    @Serializable
    data class Profile(val name: String, val minutes: Int)

    @Serializable
    data class Crew(val conversation: String, val title: String, val tasks: List<Task>, val over: Boolean = false, val limit: String = "")

    @Serializable
    data class Task(val id: String, val role: String, val state: String, val progress: String = "", val report: String = "")

    @Serializable
    data class Question(
        val conversation: String,
        val id: String,
        val who: String,
        val title: String,
        val detail: String,
        /** [RemoteMessages.print] of this question, as the desk sent it: what a yes signs with its id. */
        val print: String = "",
    )

    /** One change waiting for Keep: what made it, on what, and what it changed, in words. [outside]: it read outside the app. */
    @Serializable
    data class Change(
        val conversation: String,
        val n: String,
        val who: String,
        val on: String,
        val words: String,
        val summary: String,
        val outside: Boolean = false,
        /** [RemoteMessages.print] of this change, as the desk sent it: what the phone signs with its number. */
        val print: String = "",
    )

    @Serializable
    data class Sched(val id: String, val brief: String, val rhythm: String, val paused: Boolean, val runsHere: Boolean, val print: String = "")

    /** Every text cut to a glance. */
    fun clipped(): RemoteFeed = copy(
        crews = crews.take(MOST).map { c -> c.copy(title = c.title.take(120), tasks = c.tasks.take(MOST).map { t -> t.copy(progress = t.progress.take(200), report = t.report.take(600)) }) },
        questions = questions.take(MOST).map { q -> q.copy(title = q.title.take(160), detail = q.detail.take(400)) },
        schedules = schedules.take(MOST).map { s -> s.copy(brief = s.brief.take(120)) },
        reviews = reviews.take(MOST).map { r -> r.copy(who = r.who.take(40), on = r.on.take(120), words = r.words.take(200), summary = r.summary.take(300)) },
    )

    companion object {
        const val MOST = 30
        private val JSON = Json { ignoreUnknownKeys = true }

        fun encode(f: RemoteFeed): String = JSON.encodeToString(serializer(), f.clipped())

        fun decode(text: String): RemoteFeed? = runCatching { JSON.decodeFromString(serializer(), text) }.getOrNull()
    }
}

package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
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
    /** The deck open on the desk now (its id and name; "" for none): what a crew started from the phone works on. */
    val deck: String = "",
    val deckName: String = "",
    /** Heavy Swarm (Phase X, `X.md` §10.2): its campaigns, journal and drafts, bounded on its own; null while it is off. */
    val swarm: SwarmFeed? = null,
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
        /** Too long to show whole on the phone ([ITEM_MOST]): its title only, and nothing to sign there. */
        val tooLong: Boolean = false,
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
        /** Too long to show whole on the phone ([ITEM_MOST]): named only, and nothing to sign there. */
        val tooLong: Boolean = false,
    )

    @Serializable
    data class Sched(
        val id: String,
        val brief: String,
        val rhythm: String,
        val paused: Boolean,
        val runsHere: Boolean,
        val print: String = "",
        /**
         * The schedule whole (the red team on 680dbe9c): the phone shows its card ([com.kaiharimoto.mastertool.core.ai.crew.Schedules.card])
         * and works out the print it signs from it, never trusting [print] alone.
         */
        val schedule: Schedule? = null,
        /** Too long to show whole on the phone ([ITEM_MOST]): its brief's start only, and nothing to confirm there. */
        val tooLong: Boolean = false,
    )

    /**
     * Every text cut to a glance, at most [most] of each. What a print covers is never clipped (the red team on 680dbe9c: the
     * phone signs only what it shows whole); an item too long to show whole ([ITEM_MOST]) goes as a name and a note instead,
     * with nothing to sign (the re-check of f3caf14a).
     */
    fun clipped(most: Int = MOST): RemoteFeed = copy(
        crews = crews.take(most).map { c -> c.copy(title = c.title.take(120), tasks = c.tasks.take(MOST).map { t -> t.copy(progress = t.progress.take(200), report = t.report.take(600)) }) },
        questions = questions.take(most).map { q ->
            if (q.who.length + q.title.length + q.detail.length <= ITEM_MOST) q
            else q.copy(who = q.who.take(40), title = q.title.take(160), detail = "", print = "", tooLong = true)
        },
        schedules = schedules.take(most).map { s ->
            val card = s.schedule?.let(Schedules::card).orEmpty()
            if (card.length <= ITEM_MOST) s else s.copy(brief = s.brief.take(120), print = "", schedule = null, tooLong = true)
        },
        reviews = reviews.take(most).map { r ->
            if (r.who.length + r.on.length + r.words.length + r.summary.length <= ITEM_MOST) r
            else r.copy(who = r.who.take(40), on = r.on.take(120), words = "", summary = r.summary.take(120), print = "", tooLong = true)
        },
    )

    companion object {
        const val MOST = 30

        /** The most characters of one question, change or schedule card the phone is sent to sign (the re-check of f3caf14a). */
        const val ITEM_MOST = 2_000

        /** The most characters of a whole feed, on the line or in sync: past it, fewer of each are sent. */
        const val BYTES_MOST = 256_000

        private val JSON = Json { ignoreUnknownKeys = true }

        /** [f] clipped, and within [BYTES_MOST] whole: fewer of each kind until it fits (none, at worst). */
        fun encode(f: RemoteFeed): String {
            var most = MOST
            while (true) {
                val text = JSON.encodeToString(serializer(), f.clipped(most))
                if (text.length <= BYTES_MOST || most == 0) return text
                most /= 2
            }
        }

        fun decode(text: String): RemoteFeed? = runCatching { JSON.decodeFromString(serializer(), text) }.getOrNull()
    }
}

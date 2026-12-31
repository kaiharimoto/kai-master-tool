package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback as FeedbackTaps
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmFeed
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.neue.ai.AiState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * What a paired phone sees of the desk and what its messages do (O.3e; `O.md` §10.1), once the door has judged them: the
 * crews as the panel folds them, the tray, the schedules, the profiles a Start may name; and each message applied by the
 * supervisor's own means, as if pressed at the desk. Nothing here widens a tier or edits a profile.
 */
class RemoteDesk(private val ai: AiState) {
    /** The profiles a phone may start by name: the ones the desk's own start dialog offers. */
    val profiles: Set<String> get() = CrewForm.OFFERED.toSet()

    /** The desk now, as the phone is shown it. */
    fun feed(): RemoteFeed {
        val crews = ai.crews
        return RemoteFeed(
            crews = crews.shown.entries.map { (conversation, snap) ->
                RemoteFeed.Crew(
                    conversation,
                    ai.stored(conversation)?.title.orEmpty().ifBlank { conversation },
                    snap.tasks.map { t -> RemoteFeed.Task(t.id, t.role, t.state.name.lowercase(), t.progress, t.report) },
                    over = snap.over,
                    limit = snap.limit.orEmpty(),
                )
            },
            questions = crews.tray.toList().map { r -> question(r.conversation, r.id, r.who, r.title, r.detail) },
            schedules = crews.schedules.list.map { s ->
                RemoteFeed.Sched(s.id, s.brief, Schedules.rhythmWords(s.everyMinutes), s.paused, crews.schedules.runsHere(s), Schedules.print(s), schedule = s)
            },
            profiles = profiles.map { RemoteFeed.Profile(it, CrewForm.minutesFor(it, lastMinutes(ai)[it])) },
            door = if (RemoteDoor.doorEnd != null) DoorThrottle.url(ai.h.neue.prefs.lounge.address).orEmpty() else "",
            deck = ai.h.builder.deckId.orEmpty(),
            deckName = if (ai.h.builder.deckId == null) "" else ai.h.builder.deckName,
            reviews = crews.shown.keys.flatMap { conversation ->
                crews.reviews.of(conversation).filter { it.pending }.map { w -> change(conversation, w) }
            },
            // Heavy Swarm (Phase X): only while its switch is on and it was built; off, the phone is shown nothing of it.
            swarm = if (ai.prefs.heavySwarm && ai.h.swarmStarted) SwarmFeed.decode(SwarmFeed.encode(ai.h.swarm.shownFeed())) else null,
        )
    }

    /** One waiting question as the phone is shown it, with its print ([RemoteMessages.print]). */
    private fun question(conversation: String, id: String, who: String, title: String, detail: String): RemoteFeed.Question {
        val q = RemoteFeed.Question(conversation, id, who, title, detail)
        return q.copy(print = RemoteMessages.print(q))
    }

    /** One waiting change as the phone is shown it, with its print ([RemoteMessages.print]). */
    internal fun change(conversation: String, w: CrewWrite): RemoteFeed.Change {
        val what = when {
            w.kind == CrewWrite.BOOK -> CrewReview.chapters(w).joinToString().ifEmpty { "the guide's front" }
            w.entries.isNotEmpty() -> "${w.entries.size} playbook entries"
            w.added.isNotEmpty() || w.removed.isNotEmpty() -> "+${w.added.size} −${w.removed.size} entries"
            else -> "the file changed"
        }
        val c = RemoteFeed.Change(conversation, w.n.toString(), "${w.role} (${w.task})", "${w.tool} · ${w.resource}", w.words, what, outside = w.tainted)
        return c.copy(print = RemoteMessages.print(c))
    }

    /** [m] from [device], already judged by the door: done by the desk's own means, said in words. */
    suspend fun apply(device: RemoteDevice, m: RemoteMessage): String {
        // Ai off: nothing a phone sends is acted on, by the door or by sync (the red team on 680dbe9c).
        if (!ai.h.neue.prefs.ai.enabled) error(AI_OFF)
        return applyOn(device, m)
    }

    private suspend fun applyOn(device: RemoteDevice, m: RemoteMessage): String = when (m) {
        is RemoteMessage.Answer -> {
            val row = withContext(Dispatchers.Main) { ai.crews.tray.firstOrNull { it.id == m.question && it.conversation == m.conversation } }
                ?: error("That question is no longer waiting.")
            // What the phone showed is what a yes grants (the review of slice 11): the question's print worked out again, live.
            RemoteMessages.notAsShown(m, question(row.conversation, row.id, row.who, row.title, row.detail))?.let { error(it) }
            // Assume means "no, and say so": a phone's assumption never grants.
            row.reply(m.reply == RemoteMessages.YES)
            if (m.reply == RemoteMessages.YES) "Allowed." else "Not allowed."
        }
        is RemoteMessage.Stop -> {
            // On the window's thread: the panel's own run is ended there, and its state and what waits to be saved are touched there alone.
            withContext(Dispatchers.Main) { if (m.task.isBlank()) ai.stopCrew(m.conversation) else ai.crews.cancel(m.conversation, m.task) }
            "Stopping."
        }
        is RemoteMessage.Start -> {
            // The budget the person signed, read as the desk's own start dialog reads it: minutes, within its limits.
            val deck = ai.h.builder.deckId
            // The deck the phone showed and signed is the deck it works on (the red team on 680dbe9c).
            RemoteMessages.deckRefusal(m, deck.orEmpty())?.let { error(it) }
            val read = CrewForm.read(
                // Nothing from outside the app as the phone signed it (#78): read as the dialog's switch is.
                CrewForm.Fields(m.brief, m.profile, RunBudget.CLOCK, m.minutes.toString(), "", deck, deck?.let { ai.h.webs.library.webOf(it)?.id }, insideOnly = m.insideOnly),
                priced = false,
                plan = false,
            )
            val profile = read.profile ?: error(read.refusal ?: "That swarm cannot start.")
            withContext(Dispatchers.Main) {
                if (ai.running) error("The desk is answering something now; try again when it is done.")
                ai.startCrew(m.brief, profile)
            }
            "Started under '${m.profile}', for ${m.minutes} minutes" + (if (profile.insideOnly) ", reading nothing from outside the app." else ".")
        }
        // Review from the phone (2026-12): one change, signed on the phone after its owner read it, kept or undone by the
        // review's own means — an undo never writes over what changed since, and said in words when it cannot.
        is RemoteMessage.Review -> {
            val n = m.change.toIntOrNull() ?: error("A change is named by its number.")
            val reviews = ai.crews.reviews
            val w = reviews.of(m.conversation).firstOrNull { it.n == n } ?: error("That change is not in this swarm's review.")
            if (!w.pending) error("That change is decided already.")
            // What the phone showed is what is kept or undone (the review of slice 10): its print worked out again, live.
            if (change(m.conversation, w).print != m.print) error("That change is not the one your phone showed: open the review again.")
            if (m.keep) {
                reviews.keep(m.conversation, n)?.let { error(it) } ?: "Kept."
            } else {
                reviews.undo(m.conversation, n)?.let { error(it) } ?: "Undone."
            }
        }
        // The person's one-tap feedback from the phone (AUTONOMY §3): on the change their phone showed, kept as their word.
        is RemoteMessage.Feedback -> {
            val n = m.change.toIntOrNull() ?: error("A change is named by its number.")
            val w = ai.crews.reviews.of(m.conversation).firstOrNull { it.n == n } ?: error("That change is not in this swarm's review.")
            if (change(m.conversation, w).print != m.print) error("That change is not the one your phone showed: open the review again.")
            withContext(Dispatchers.IO) { ai.feedback.tap(FeedbackTaps.crew(m.conversation, n), m.kind, via = "phone:" + device.name.take(60)) }
                ?: error("That could not be marked.")
            "Marked ${RemoteMessages.FEEDBACK_WORDS[m.kind] ?: m.kind}."
        }
        is RemoteMessage.SwarmReverse, is RemoteMessage.SwarmReverseBatch, is RemoteMessage.SwarmSteer,
        is RemoteMessage.SwarmRoute, is RemoteMessage.SwarmClass, is RemoteMessage.SwarmStart -> swarm(device, m)
        is RemoteMessage.Schedule -> {
            val s = ai.crews.schedules
            when (m.op) {
                "pause" -> s.pause(m.id, true).let { "Paused." }
                "resume" -> s.pause(m.id, false).let { "Resumed." }
                else -> s.confirmFromRemote(m.id, m.print)?.let { error(it) } ?: "Confirmed to run on this desk."
            }
        }
    }

    /**
     * Heavy Swarm from the phone (Phase X, `X.md` §5.7, §10.3, §10.4): each kind signed after the phone's unlock, its print
     * worked out again here from the live journal or campaign before it is applied — a stale or planted screen changes nothing.
     */
    private suspend fun swarm(device: RemoteDevice, m: RemoteMessage): String {
        if (!ai.prefs.heavySwarm || !ai.h.swarmStarted) error("Heavy Swarm is off on the desk: turn it on there.")
        val s = ai.h.swarm
        return when (m) {
            is RemoteMessage.SwarmReverse -> {
                // The phone's signed `sampled`, as it showed the row (the X.4 review); the print is checked under the journal's
                // lock, so a decision that moved since is refused there.
                if (m.to == "agree") {
                    // Checked and written under the journal's lock (the on-path review), as a reversal is.
                    return s.agreeSigned(m.campaign, m.n, device.fingerprint.take(16), m.sampled, m.print).getOrElse { error(it.message ?: Swarms.STALE) }
                }
                s.reverse(m.campaign, m.n, if (m.to == "keep") JournalOutcome.KEPT else JournalOutcome.UNDONE, device.fingerprint.take(16), m.why, sampled = m.sampled, print = m.print)
            }
            is RemoteMessage.SwarmReverseBatch ->
                s.reverseBatch(m.campaign, m.ns, if (m.to == "keep") JournalOutcome.KEPT else JournalOutcome.UNDONE, device.fingerprint.take(16), m.why, m.print, m.sampled.toSet())
            is RemoteMessage.SwarmSteer -> {
                val card = s.feed().campaigns.firstOrNull { it.id == m.campaign } ?: error("No campaign ${m.campaign} on this desk.")
                if (card.print != m.print) error("That campaign is not as your phone showed it: open it again.")
                withContext(Dispatchers.Main) { s.steer(m.campaign, m.deck, m.target, m.mark, m.words) }
            }
            is RemoteMessage.SwarmRoute -> {
                val card = s.feed().campaigns.firstOrNull { it.id == m.campaign } ?: error("No campaign ${m.campaign} on this desk.")
                if (card.print != m.print) error("That campaign is not as your phone showed it: open it again.")
                withContext(Dispatchers.IO) { s.route(m.campaign, m.order) }
            }
            is RemoteMessage.SwarmClass -> {
                if (s.campaigns.campaign(m.campaign) == null) error("No campaign ${m.campaign} on this desk.")
                val card = s.feed().classes.firstOrNull { it.campaign == m.campaign && it.cls == m.cls } ?: error("No class ${m.cls} in that campaign.")
                if (card.print != m.print) error("That class is not as your phone showed it: open it again. If this keeps happening, update Neue on your phone.")
                withContext(Dispatchers.IO) { s.cls(m.campaign, m.cls, m.op) }
            }
            is RemoteMessage.SwarmStart -> {
                val card = s.feed().campaigns.firstOrNull { it.id == m.campaign } ?: error("A campaign is saved on the desk before the phone starts it.")
                if (card.print != m.print) error("That campaign is not as your phone showed it: open it again.")
                withContext(Dispatchers.IO) {
                    when (m.op) {
                        "pause" -> s.campaigns.pause(m.campaign).let { "Paused." }
                        "stop" -> s.campaigns.stop(m.campaign).let { "Stopped." }
                        else -> s.campaigns.resume(m.campaign).let { "Running." }
                    }
                }
            }
            else -> error("Not a Heavy Swarm message.")
        }
    }

    companion object {
        /** Said to a phone while the desk's assistant is off. */
        const val AI_OFF = "Ai is off on the desk: turn it on there, then try again."

        /** The minutes the person last gave each preset at the desk: the phone's defaults. This desk's alone. */
        const val LAST_MINUTES = "run/start-minutes.json"

        private val JSON = Json { ignoreUnknownKeys = true }
        private val MAP = MapSerializer(String.serializer(), Int.serializer())

        fun lastMinutes(ai: AiState): Map<String, Int> =
            ai.files.read(LAST_MINUTES)?.let { runCatching { JSON.decodeFromString(MAP, it) }.getOrNull() }.orEmpty()

        /** [profile]'s minutes kept as the phone's next default, when its budget is a clock. */
        fun remember(ai: AiState, profile: RunProfile) {
            if (profile.budget.kind != RunBudget.CLOCK) return
            ai.files.write(LAST_MINUTES, JSON.encodeToString(MAP, lastMinutes(ai) + (profile.name to profile.budget.minutes)), whole = true)
        }
    }
}

package com.kaiharimoto.neue.remote

import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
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
            questions = crews.tray.toList().map { r -> RemoteFeed.Question(r.conversation, r.id, r.who, r.title, r.detail) },
            schedules = crews.schedules.list.map { s ->
                RemoteFeed.Sched(s.id, s.brief, Schedules.rhythmWords(s.everyMinutes), s.paused, crews.schedules.runsHere(s))
            },
            profiles = profiles.map { RemoteFeed.Profile(it, lastMinutes(ai)[it] ?: START_MINUTES) },
        )
    }

    /** [m] from [device], already judged by the door: done by the desk's own means, said in words. */
    suspend fun apply(device: RemoteDevice, m: RemoteMessage): String = when (m) {
        is RemoteMessage.Answer -> {
            val row = withContext(Dispatchers.Main) { ai.crews.tray.firstOrNull { it.id == m.question && it.conversation == m.conversation } }
                ?: error("That question is no longer waiting.")
            // Assume means "no, and say so": a phone's assumption never grants.
            row.reply(m.reply == RemoteMessages.YES)
            if (m.reply == RemoteMessages.YES) "Allowed." else "Not allowed."
        }
        is RemoteMessage.Stop -> {
            if (m.task.isBlank()) ai.crews.stop(m.conversation) else ai.crews.cancel(m.conversation, m.task)
            "Stopping."
        }
        is RemoteMessage.Start -> {
            // The budget the person signed, read as the desk's own start dialog reads it: minutes, within its limits.
            val deck = ai.h.builder.deckId
            val read = CrewForm.read(
                CrewForm.Fields(m.brief, m.profile, RunBudget.CLOCK, m.minutes.toString(), "", deck, deck?.let { ai.h.webs.library.webOf(it)?.id }),
                priced = false,
                plan = false,
            )
            val profile = read.profile ?: error(read.refusal ?: "That crew cannot start.")
            withContext(Dispatchers.Main) {
                if (ai.running) error("The desk is answering something now; try again when it is done.")
                ai.startCrew(m.brief, profile)
            }
            "Started under '${m.profile}', for ${m.minutes} minutes."
        }
        is RemoteMessage.Review -> error("Reviewing a run's changes from the phone comes later: use the desk.")
        is RemoteMessage.Schedule -> {
            val s = ai.crews.schedules
            when (m.op) {
                "pause" -> s.pause(m.id, true).let { "Paused." }
                "resume" -> s.pause(m.id, false).let { "Resumed." }
                else -> if (s.confirmFromRemote(m.id, device.name)) "Confirmed to run on this desk." else error("That schedule is not this desk's.")
            }
        }
    }

    companion object {
        /** A preset's default on the phone when the desk never started it. */
        const val START_MINUTES = 30

        /** The minutes the person last gave each preset at the desk: the phone's defaults. This desk's alone. */
        const val LAST_MINUTES = "run/start-minutes.json"

        private val JSON = Json { ignoreUnknownKeys = true }
        private val MAP = MapSerializer(String.serializer(), Int.serializer())

        fun lastMinutes(ai: AiState): Map<String, Int> =
            ai.files.read(LAST_MINUTES)?.let { runCatching { JSON.decodeFromString(MAP, it) }.getOrNull() }.orEmpty()

        /** [profile]'s minutes kept as the phone's next default, when its budget is a clock. */
        fun remember(ai: AiState, profile: RunProfile) {
            if (profile.budget.kind != RunBudget.CLOCK) return
            ai.files.write(LAST_MINUTES, JSON.encodeToString(MAP, lastMinutes(ai) + (profile.name to profile.budget.minutes)))
        }
    }
}

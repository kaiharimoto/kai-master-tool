package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * A finished crew as history (Phase O, O.5d): what its agents were asked and reported, kept beside the conversation and
 * synced, so another device can show it. **Read-only outside text**: shown as history, never resumed or reviewed there, and
 * never put in a prompt — no recall, memory, brain or brief reads `crewhistory/` — nor counted as a source or a proof. A
 * running crew, its review (`wrote.json`), its taint and its transcripts never leave the device.
 */
@Serializable
data class CrewHistory(
    val conversation: String,
    /** The log's own name: one crew a file. */
    val run: String,
    val endedAt: Long = 0,
    val profile: String = "",
    val tasks: List<Task> = emptyList(),
) {
    @Serializable
    data class Task(val id: String, val role: String, val state: String, val brief: String = "", val report: String = "", val why: String = "")

    companion object {
        const val FOLDER = "crewhistory"

        /** The app's own work (checks, sleeps, Shootout's requests) is no crew of agents: it is not history to sync. */
        private val OWN = setOf(Roles.CHECKER.name, Roles.SLEEPER.name, Roles.JUDGE.name, Roles.SEAT.name)

        /**
         * A match's crew (O.5c) is never history, whatever else ran in it: a seat's reasoning about its hidden hand never
         * reaches another device's Ai.
         */
        const val MATCH = Roles.MATCH_CREW

        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        fun dir(conversation: String) = "$FOLDER/${AiMemory.safeId(conversation)}"
        fun path(conversation: String, run: String) = "${dir(conversation)}/${AiMemory.safeId(run)}.json"

        /** [crew] as history once every task has ended and one of them was a model's agent; else null. */
        fun of(conversation: String, run: String, crew: CrewSnapshot, now: Long): CrewHistory? {
            if (conversation.startsWith(MATCH) || crew.tasks.any { it.role == Roles.SEAT.name }) return null
            if (crew.tasks.isEmpty() || crew.active.isNotEmpty() || crew.tasks.all { it.role in OWN }) return null
            return CrewHistory(
                conversation, run, crew.tasks.mapNotNull { it.endedAt }.maxOrNull() ?: now, crew.profile?.name.orEmpty(),
                crew.tasks.filter { it.role !in OWN }.map { Task(it.id, it.role, it.state.word, it.brief.take(2_000), it.report.take(20_000), it.why.take(600)) },
            )
        }

        fun read(text: String?): CrewHistory? = text?.let { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }
        fun write(h: CrewHistory): String = json.encodeToString(serializer(), h)
    }
}

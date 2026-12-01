package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.ScheduleTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.ai.MetaAnswer
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.neue.sync.SyncPlatform
import java.util.UUID

/**
 * `schedule_run` (Phase O, O.2c): a standing schedule, made only on the person's yes to its card — shown every time,
 * whatever the write tier, with its profile, budget per run, rhythm and desk. An agent never makes one.
 */
internal class AiScheduleTools(private val ai: AiState) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? = when (name) {
        "schedule_run" -> make(i)
        else -> null
    }

    private suspend fun make(i: JsonObject): MetaAnswer {
        if (!ai.crews.here) return fail("Schedules run on the desktop app only.")
        if (currentCoroutineContext()[CrewRun] != null) return fail("Only the conversation the person is in sets a schedule: say it in your report.")
        val every = Schedules.rhythm(ToolArgs.string(i, "every")) ?: return fail("Say how often: 'daily', 'weekly' or 'every N hours'.")
        val connection = ai.prefs.connection ?: return fail("No connection is set up.")
        // The same form the person's crew dialog reads: a budget the engine can hold, or why not.
        val read = CrewForm.read(
            CrewForm.Fields(
                brief = ToolArgs.string(i, "brief").orEmpty(),
                preset = ToolArgs.string(i, "preset")?.takeIf { it in CrewForm.OFFERED } ?: RunProfile.LOOK_ONLY,
                kind = RunBudget.CLOCK,
                minutes = (ToolArgs.int(i, "minutes") ?: 30).toString(),
                dollars = "",
                deck = ai.h.builder.deckId,
                deckWeb = ai.h.builder.deckId?.let { ai.h.webs.library.webOf(it)?.id },
            ),
            priced = false,
            plan = false,
        )
        val profile = read.profile ?: return fail(read.refusal ?: "That schedule cannot be made.")
        val s = Schedule(
            id = UUID.randomUUID().toString().take(8),
            brief = ToolArgs.string(i, "brief").orEmpty().trim(),
            profile = profile,
            everyMinutes = every,
            desk = ai.crews.schedules.desk,
            deskName = SyncPlatform.deviceName,
            createdAt = System.currentTimeMillis(),
        )
        // The person's yes, on the whole card, every time: this is the "tells the ai" (kai, 2026-11-30).
        if (!ai.ask(Confirm("Run this on a schedule?", Schedules.card(s), action = ScheduleTools.run.name))) return fail(ToolTiers.DENIED)
        ai.crews.schedules.add(s)
        ai.crews.schedules.start()
        return MetaAnswer(
            "Set: ${Schedules.rhythmWords(every)}, on this computer while the app is open, each run a new conversation. " +
                "It is listed in Settings › Ai › Schedules, where the person pauses or deletes it.",
            "Set a schedule",
        )
    }
}

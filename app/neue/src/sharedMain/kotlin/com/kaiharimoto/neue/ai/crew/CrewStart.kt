package com.kaiharimoto.neue.ai.crew

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/** A crew Ai proposed (`profile_propose`, O.2): the start dialog's first values, nothing more. */
data class CrewProposal(val brief: String, val preset: String, val minutes: Int? = null, val dollars: Double? = null)

/**
 * A crew started by the person (Phase O, O.2; `docs/phases/O.md` §8.1): what to do, a preset to start from, the budget
 * and the effects line — the profile is the person's, set here and nowhere else. It begins a new conversation whose
 * agents run under it, held by the engine in code. Desk only: runs are the desk's (kai, 2026-11-30).
 */
@Composable
fun CrewStartDialog(ai: AiState) {
    if (!ai.crewStartOpen) return
    val c = Mu.colors
    // Ai's proposal, when there is one, fills it in; the person's edits and Start are the only way it runs.
    val p = ai.crewProposal
    var brief by remember(p) { mutableStateOf(p?.brief.orEmpty()) }
    var preset by remember(p) { mutableStateOf(p?.preset ?: RunProfile.LOOK_ONLY) }
    var kind by remember(p) { mutableStateOf(if (p?.dollars != null && p.minutes == null) RunBudget.DOLLARS else RunBudget.CLOCK) }
    var minutes by remember(p) { mutableStateOf((p?.minutes ?: 30).toString()) }
    var dollars by remember(p) { mutableStateOf(p?.dollars?.toString() ?: "2") }
    var effects by remember { mutableStateOf(TierPrefs.ASK) }
    val budget = when (kind) {
        RunBudget.CLOCK -> RunBudget(RunBudget.CLOCK, minutes = minutes.toIntOrNull() ?: 0)
        RunBudget.DOLLARS -> RunBudget(RunBudget.DOLLARS, dollars = dollars.toDoubleOrNull() ?: 0.0)
        else -> RunBudget()
    }
    val profile = RunProfile.preset(preset, writeEffects = effects, deck = ai.h.builder.deckId).copy(budget = budget).sanitised()
    val why = when {
        !ai.crews.here -> "Crews run on the desktop app."
        ai.prefs.connection == null -> "Set up a connection first."
        brief.isBlank() -> "Say what the crew should do."
        ai.running -> "Wait for the answer under way."
        else -> null
    }
    val close = {
        ai.crewStartOpen = false
        ai.crewProposal = null
    }
    MuDialog(
        title = if (p != null) "${ai.name} proposes a crew" else "Start a crew",
        onDismiss = close,
        width = 560.dp,
        description = "${ai.name} works on it with agents of its own, at once. What they may do and spend is yours, set here; " +
            "they never go past your settings in Settings › Ai.",
        footer = {
            MuButton("Cancel", close, variant = BtnVariant.SECONDARY)
            MuButton("Start", {
                close()
                ai.startCrew(brief, profile)
            }, variant = BtnVariant.PRIMARY, enabled = why == null, reason = why)
        },
    ) {
        Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Column {
                FieldLabel("What to do")
                MuInput(brief, { brief = it }, Modifier.fillMaxWidth(), placeholder = "Find the three lists that beat Labrynth most at regionals this month")
            }
            Column {
                FieldLabel("Start from")
                Segmented(preset, RunProfile.PRESETS, ::presetName, { preset = it }, small = true)
                Help(presetWords(preset), Modifier.padding(top = 4.dp))
            }
            Column {
                FieldLabel("Budget")
                Segmented(kind, listOf(RunBudget.CLOCK, RunBudget.DOLLARS, RunBudget.PLAN), { budgetName(it) }, { kind = it }, small = true)
                when (kind) {
                    RunBudget.CLOCK -> MuInput(minutes, { minutes = it.filter(Char::isDigit).take(4) }, Modifier.padding(top = 6.dp), placeholder = "minutes", mono = true)
                    RunBudget.DOLLARS -> MuInput(dollars, { dollars = it.filter { ch -> ch.isDigit() || ch == '.' }.take(7) }, Modifier.padding(top = 6.dp), placeholder = "dollars", mono = true)
                    else -> Help("A share of a plan's week needs the plan's own reading, which the app cannot make yet. Choose minutes or dollars.", Modifier.padding(top = 6.dp))
                }
                Help(
                    "At four fifths of it you are asked once whether to go on; at the end every agent writes its report and stops. " +
                        "What a run used is never refunded: Undo takes back what it wrote, not what it spent.",
                    Modifier.padding(top = 6.dp),
                )
            }
            Column {
                FieldLabel("Writing card effects")
                Segmented(effects, TierPrefs.POLICIES, { it.replaceFirstChar(Char::uppercase) }, { effects = it }, small = true)
                Help("Yours in every crew: no preset decides it.", Modifier.padding(top = 4.dp))
            }
            if (kind == RunBudget.PLAN) Small("Start is open with minutes or dollars only.", color = c.ink70)
        }
    }
}

private fun presetName(id: String): String = when (id) {
    RunProfile.STUDY -> "Study this deck"
    RunProfile.FREE_HAND -> "Free hand"
    RunProfile.OVERNIGHT -> "Overnight"
    else -> "Look only"
}

private fun presetWords(id: String): String = when (id) {
    RunProfile.STUDY -> "Writes to the open deck's notes and reaches the web. Deletes nothing."
    RunProfile.FREE_HAND -> "Writes and reaches the web anywhere; asks before deleting."
    RunProfile.OVERNIGHT -> "As Free hand, deletes nothing, and goes on by itself on its assumptions."
    else -> "Reads the app and nothing else."
} + " Never more than Settings › Ai allows."

private fun budgetName(kind: String): String = when (kind) {
    RunBudget.CLOCK -> "Minutes"
    RunBudget.DOLLARS -> "Dollars"
    else -> "Plan's week"
}

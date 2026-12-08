package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.present.ai.PresentBrief
import com.kaiharimoto.mastertool.core.present.modules.Modules
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart

/**
 * Build with Ai (1.0.71): how long the video runs, its tone, the modules and whether Ai writes
 * the script — then a Present conversation that builds the open presentation from it, slide by
 * slide, each one checked. Everything Ai makes is one step of Undo at a time, and editable.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BuildWithAiDialog(h: NeueHolders) {
    val present = h.present
    if (!present.briefing) return
    val p = present.open ?: run { present.briefing = false; return }
    val ai = h.ai
    var length by remember { mutableStateOf(PresentBrief.STANDARD) }
    var tone by remember { mutableStateOf(PresentBrief.TONE_TEACHING) }
    var modules by remember { mutableStateOf(setOf<String>()) }
    var script by remember { mutableStateOf(true) }
    var extra by remember { mutableStateOf("") }

    fun go() {
        present.briefing = false
        ai.buildPresentation(
            PresentBrief(
                presentationId = p.id,
                deckId = p.deck?.deckId,
                deckName = p.deck?.name.orEmpty(),
                style = p.style,
                length = length,
                tone = tone,
                modules = PresentBrief.OFFERED.filter { it in modules },
                script = script,
                extra = extra,
            ),
        )
    }

    MuDialog(
        "Build with ${ai.name}",
        { present.briefing = false },
        width = 620.dp,
        description = "${ai.name} reads the deck, its siding and its record, then fills these slides in and checks each one. Every change is yours to undo or edit.",
        footer = {
            Action("Cancel", { present.briefing = false })
            Action("Build the slides", { go() }, primary = true)
        },
    ) {
        // Board `04-dialog`: a form, its parts a line apart; the modules words that stay on while chosen (§6.5 A).
        Form {
            Labelled("How long the video runs") {
                Choice.row(length, PresentBrief.LENGTHS, { PresentBrief.lengthName(it) }, { length = it }, Modifier.flushStart())
                Words(PresentBrief.lengthLine(length), quiet = true)
            }
            Labelled("Tone") {
                Choice.row(tone, PresentBrief.TONES, PresentBrief::toneName, { tone = it }, Modifier.flushStart())
            }
            Labelled("Modules") {
                FlowRow(Modifier.flushStart()) {
                    PresentBrief.OFFERED.forEach { t ->
                        Action(Modules.name(t), { modules = if (t in modules) modules - t else modules + t }, toggled = t in modules)
                    }
                }
                Words("Made from the app's own data where it has it.", quiet = true)
            }
            Labelled("Write my script") {
                Toggle(script, { script = it }, Modifier.flushStart(), name = "Write my script")
                Words(if (script) "In each slide's speaker notes, fitted to the length." else "A few cue words per slide; you talk freely.", quiet = true)
            }
            Field(extra, { extra = it }, Modifier.fillMaxWidth(), label = "Anything else, if you like", placeholder = "Say the deck topped a regional; keep the combo short")
        }
    }
}

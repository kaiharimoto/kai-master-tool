package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileReasons
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.pages.NotesField
import com.kaiharimoto.neue.present.paint.SlideTypeCheck
import com.kaiharimoto.neue.present.paint.SlideView

/** A guided pass on existing slides. Do not put a prompt, an inferred motive or a blank
 * placeholder label in the show. The underlying saved deck and guide are read-only here. */
@Composable
internal fun CardReasonEditor(
    h: NeueHolders,
    p: Presentation,
    choice: ProfileReasons.Choice,
    hasNext: Boolean,
    finish: (next: Boolean) -> Unit,
) {
    val present = h.present
    val original = remember(choice.slide.id) { choice }
    var answer by remember(original) { mutableStateOf(original.answer) }
    var notes by remember(original) { mutableStateOf(original.slide.notes) }
    val editable = ProfileReasons.canEdit(original.field)
    val slide = remember(original, answer, notes) { ProfileReasons.answer(original.slide, answer, notes) }
    val preview = remember(p, slide) { p.copy(slides = listOf(slide)) }
    val ctx = rememberSlideContext(h, preview)
    val show = remember(preview) { CompiledShow(preview) }
    val measurer = rememberTextMeasurer(cacheSize = 24)
    val density = LocalDensity.current
    val warnings = remember(show, density, ctx) {
        SlideTypeCheck.findings(SlideTypeCheck.measure(measurer, ctx, show, 0, density), 0)
            .map { it.message } + listOfNotNull(show.cues[0].warning)
    }
    val changed = original.slide != slide
    val stale = choice != original

    fun save(next: Boolean) {
        if (present.open !== p || stale) return
        if (changed) {
            present.commit(PresentEdits.updateSlide(p, slide.id) { slide }, "Explain ${original.title}")
            present.seal()
        }
        finish(next)
    }

    NuDialog(
        "Card choices", { finish(false) }, width = 990.dp,
        description = "Slide ${choice.index + 1}    /    ${choice.label}",
        footer = {
            Action(if (changed) "Cancel" else "Close", { finish(false) })
            if (changed && hasNext) Action("Save", { save(false) }, enabled = !stale, reason = "Review the newer slide first")
            val label = when {
                !hasNext && changed -> "Save"
                !hasNext -> "Done"
                changed -> "Save and next"
                else -> "Next"
            }
            Action(label, { save(hasNext) }, primary = true, enabled = !stale, reason = "Review the newer slide first")
        },
    ) {
        val form: @Composable () -> Unit = {
            Form {
                Words(original.question, medium = true)
                Labelled("On the slide") {
                    if (editable) NotesField(answer, { answer = it }, "One decision a viewer should remember")
                    else Words("Edit the custom text on the slide itself.", quiet = true)
                }
                Labelled("Private speaker notes") {
                    NotesField(notes, { notes = it }, "The trade, a specific hand or a question to revisit")
                }
                if (stale) Words("This slide changed during the edit. Copy any new words and reopen it.")
            }
        }
        val view: @Composable () -> Unit = {
            Form {
                SlideView(ctx, slide, show.zone(0), show.stage(0), Modifier.fillMaxWidth().aspectRatio(16f / 9f).slideEdge())
                for (issue in warnings) Words(issue)
                if (slide.source?.credit?.isNotBlank() == true) Words(slide.source?.credit.orEmpty(), quiet = true)
                Words("Edits apply to this presentation only.", quiet = true)
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            if (maxWidth >= 690.dp) Row(horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                Column(Modifier.weight(.93f)) { form() }
                Column(Modifier.weight(1.07f)) { view() }
            } else Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                view()
                form()
            }
        }
    }
}

@Composable
internal fun ReasonList(
    entries: List<ProfileReasons.Choice>,
    blankOnly: Boolean,
    toggle: (Boolean) -> Unit,
    edit: (String) -> Unit,
) {
    val blanks = entries.count { it.empty }
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.flushStart()) {
        Action("All (${entries.size})", { toggle(false) }, toggled = !blankOnly)
        Action("Unanswered ($blanks)", { toggle(true) }, toggled = blankOnly)
    }
    Words("Explain the count in each pile. Keep longer examples in the speaker notes.", quiet = true)
    if (blankOnly && blanks == 0) Words("Every card slide has text or notes.")
    var pile = ""
    for (item in entries) {
        if (blankOnly && !item.empty) continue
        if (pile != item.zone) {
            pile = item.zone
            Words(ProfileInputs.zoneName(pile), medium = true,
                modifier = Modifier.fillMaxWidth())
        }
        val status = when {
            item.empty -> "Add reason"
            item.answer.isBlank() -> "Notes only"
            item.slide.notes.isBlank() -> "Slide only"
            else -> "Edit"
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Action((item.index + 1).toString().padStart(2, '0'), { edit(item.slide.id) },
                Modifier.flushStart(), caption = "Slide ${item.index + 1}")
            Words("${item.copies} × ${item.title}", Modifier.weight(1f))
            Action(status, { edit(item.slide.id) }, caption = "Edit ${item.title}")
        }
    }
}

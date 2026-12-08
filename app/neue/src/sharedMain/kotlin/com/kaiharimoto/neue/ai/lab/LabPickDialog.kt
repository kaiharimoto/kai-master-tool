package com.kaiharimoto.neue.ai.lab

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.launch

/**
 * kai's pick (`docs/harness/LAB.md` §5): one pair at a time, the two books opened side by side as Left and Right — the sides
 * from the trial's seed, never the arm — and one tap for the better one, with a word why if kai has one. The only place a
 * pick is written (`LabLawTest`): never by Claude at the desk, never by Ai. kai's pick outranks every other measure.
 */
@Composable
fun LabPickDialog(labs: Labs, trialId: String, onDismiss: () -> Unit) {
    val c = Mu.colors
    val scope = rememberCoroutineScope()
    var version by remember { mutableStateOf(0) }
    val open = remember(version) { labs.toPick(trialId) }
    val pick = open.firstOrNull()
    var why by remember(pick?.pair) { mutableStateOf("") }
    var problem by remember(pick?.pair) { mutableStateOf<String?>(null) }
    // Asked apart (2026-12-08): which reads better, its prose — optional, and never the same tap as which teaches better.
    var reads by remember(pick?.pair) { mutableStateOf<String?>(null) }
    fun choose(run: String?) {
        val p = pick ?: return
        labs.pick(trialId, p.copy(chosen = run, why = why.trim(), reads = reads))
        version++
    }
    MuDialog(
        title = "Which book teaches better?",
        onDismiss = onDismiss,
        width = 560.dp,
        description = if (pick == null) "Every pair of this trial is picked. Thank you." else
            "${open.size} to compare. Two books on the same deck, written two ways. Open them side by side, read them as a player, " +
                "and choose the one that would make you play the deck better. Which way wrote which is not shown.",
        footer = {
            if (pick != null) {
                MuButton("Not now", { choose(null) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
                MuButton("Left", { choose(pick.left) }, size = BtnSize.SM)
                MuButton("Right", { choose(pick.right) }, size = BtnSize.SM)
            } else {
                MuButton("Close", onDismiss, size = BtnSize.SM)
            }
        },
    ) {
        // kai (2026-12-08): what the trials write is used. The chapters of the books kai chose, each one tap from the guide.
        val offers = remember(version) {
            labs.picks(trialId).mapNotNull { it.chosen }.distinct().flatMap { run -> labs.adoptable(trialId, run).map { run to it } }
        }
        if (offers.isNotEmpty()) {
            Body(
                "Drafts from the books you chose, a chapter at a time: Keep puts it in your guide, checked as the guide checks every " +
                    "chapter (a chapter you have is replaced only if you have not changed it since); Undo puts back what was there. " +
                    "The other book's draft stays in the lab beside it.",
                color = c.ink70,
            )
            offers.forEach { (run, chapter) ->
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Small(chapter.title, color = c.ink)
                    if (labs.adopted(trialId, run, chapter.title)) {
                        Small("Kept", color = c.ink70)
                        MuButton("Undo", { scope.launch { problem = labs.undoDraft(trialId, run, chapter.title); version++ } }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
                    } else {
                        MuButton("Keep in my guide", { scope.launch { problem = labs.keepDraft(trialId, run, chapter.id); version++ } }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
                    }
                }
            }
            problem?.takeIf { pick == null }?.let { Small(it, color = c.ink) }
        }
        if (pick != null) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                MuButton("Open both side by side", { scope.launch { problem = labs.openPair(trialId, pick) } }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, arrow = true)
                Small("Pair ${pick.pair + 1}", color = c.ink70)
            }
            problem?.let { Small(it, color = c.ink) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Body("Reads better (optional):", color = c.ink70)
                MuButton("Left", { reads = if (reads == pick.left) null else pick.left }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, toggled = reads == pick.left)
                MuButton("Right", { reads = if (reads == pick.right) null else pick.right }, variant = BtnVariant.SUBTLE, size = BtnSize.SM, toggled = reads == pick.right)
            }
            Body("Why, in a word (optional):", color = c.ink70)
            MuInput(why, { why = it.take(400) }, Modifier.fillMaxWidth(), placeholder = "clearer lines, wrong ruling, too long…", dense = true)
        }
    }
}

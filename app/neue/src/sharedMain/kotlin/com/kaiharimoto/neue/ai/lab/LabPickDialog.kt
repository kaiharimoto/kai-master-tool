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
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import kotlinx.coroutines.launch

/**
 * kai's pick (`docs/harness/LAB.md` §5): one pair at a time, the two books opened side by side as Left and Right — the sides
 * from the trial's seed, never the arm — and one tap for the better one, with a word why if kai has one. The only place a
 * pick is written (`LabLawTest`): never by Claude at the desk, never by Ai. kai's pick outranks every other measure.
 */
@Composable
fun LabPickDialog(labs: Labs, trialId: String, onDismiss: () -> Unit) {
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
    NuDialog(
        title = "Which book teaches better?",
        onDismiss = onDismiss,
        width = 560.dp,
        description = if (pick == null) "Every pair of this trial is picked. Thank you." else
            "${open.size} to compare. Two books on the same deck, written two ways. Open them side by side, read them as a player, " +
                "and choose the one that would make you play the deck better. Which way wrote which is not shown.",
        footer = {
            if (pick != null) {
                Action("Not now", { choose(null) })
                Action("Left", { choose(pick.left) })
                Action("Right", { choose(pick.right) })
            } else {
                Action("Close", onDismiss)
            }
        },
    ) {
        // kai (2026-12-08): what the trials write is used. The chapters of the books kai chose, each one tap from the guide.
        val offers = remember(version) {
            labs.picks(trialId).mapNotNull { it.chosen }.distinct().flatMap { run -> labs.adoptable(trialId, run).map { run to it } }
        }
        if (offers.isNotEmpty()) {
            Words(
                "Drafts from the books you chose, a chapter at a time: Keep puts it in your guide, checked as the guide checks every " +
                    "chapter (a chapter you have is replaced only if you have not changed it since); Undo puts back what was there. " +
                    "The other book's draft stays in the lab beside it.",
            )
            offers.forEach { (run, chapter) ->
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(chapter.title)
                    if (labs.adopted(trialId, run, chapter.title)) {
                        Words("Kept", quiet = true)
                        Action("Undo", { scope.launch { problem = labs.undoDraft(trialId, run, chapter.title); version++ } })
                    } else {
                        Action("Keep in my guide", { scope.launch { problem = labs.keepDraft(trialId, run, chapter.id); version++ } })
                    }
                }
            }
            problem?.takeIf { pick == null }?.let { Words(it, medium = true) }
        }
        if (pick != null) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Action("Open both side by side", { scope.launch { problem = labs.openPair(trialId, pick) } }, Modifier.flushStart(), goes = true)
                Words("Pair ${pick.pair + 1}", quiet = true)
            }
            problem?.let { Words(it, medium = true) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Words("Reads better (optional):")
                Action("Left", { reads = if (reads == pick.left) null else pick.left }, toggled = reads == pick.left)
                Action("Right", { reads = if (reads == pick.right) null else pick.right }, toggled = reads == pick.right)
            }
            Field(why, { why = it.take(400) }, Modifier.fillMaxWidth(), label = "Why, in a word (optional)", placeholder = "clearer lines, wrong ruling, too long…", dense = true)
        }
    }
}

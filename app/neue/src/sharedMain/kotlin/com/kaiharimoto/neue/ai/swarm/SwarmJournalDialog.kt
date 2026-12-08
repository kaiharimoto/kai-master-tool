package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The advisor's journal at the desk (Phase X, `X.md` §5.7; X.1): every decision of every campaign on this desk, newest
 * first, with who decided and why; a kept entry may be undone, an undone or held one kept — the gates run again, and the
 * person's word never lifts one. Agree marks an entry looked at. Open while [Swarms.journalOpen].
 */
@Composable
fun SwarmJournalDialog(h: NeueHolders) {
    if (!h.swarmStarted) return
    val s = h.swarm
    if (!s.journalOpen) return
    val scope = rememberCoroutineScope()
    var said by remember { mutableStateOf("") }
    // Read once a change, off the frame thread (the independent review), never every frame.
    val standing by produceState(emptyList<JournalEntry>(), s.revision) {
        value = withContext(Dispatchers.IO) {
            s.campaignIds().flatMap { s.journal(it) }.groupBy { it.campaign }.values.flatMap { KeepJournal.standing(it).values }.sortedByDescending { it.at }
        }
    }
    MuDialog(
        title = "The advisor's journal",
        onDismiss = { s.journalOpen = false },
        width = 720.dp,
        description = "What the advisor kept, undid and held, and what the app's gates refused. Undo a Keep, or keep what it " +
            "undid: the gates run again first, and your word never lifts one.",
        footer = { MuButton("Close", { s.journalOpen = false }, variant = BtnVariant.SECONDARY) },
    ) {
        val counts = standing.groupingBy { it.outcome }.eachCount()
        Small(JournalOutcome.entries.joinToString(" · ") { "${counts[it] ?: 0} ${it.word}" })
        if (said.isNotBlank()) Help(said)
        if (standing.isEmpty()) Help("Nothing decided yet. Start a unit from Settings › Ai › Heavy Swarm.")
        Column(verticalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(top = 8.dp)) {
            standing.take(MOST).forEach { e -> EntryRow(e, onUndo = {
                scope.launch { said = s.reverse(e.campaign, e.n, JournalOutcome.UNDONE, DecidedBy.DESK, "") }
            }, onKeep = {
                scope.launch { said = s.reverse(e.campaign, e.n, JournalOutcome.KEPT, DecidedBy.DESK, "") }
            }, onAgree = { s.agree(e.campaign, e.n); said = "Marked as looked at." }, onTap = { kind ->
                // One-tap feedback (AUTONOMY §3): the person's word on the decision, the loop's ground truth.
                scope.launch {
                    val kept = withContext(Dispatchers.IO) { h.ai.feedback.tap(Feedback.swarm(e.campaign, e.n), kind) } != null
                    said = if (kept) "Marked ${if (kind == Feedback.GOOD) "good" else "not good"}." else "That could not be marked."
                }
            }) }
        }
    }
}

@Composable
private fun EntryRow(e: JournalEntry, onUndo: () -> Unit, onKeep: () -> Unit, onAgree: () -> Unit, onTap: (String) -> Unit) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Body("${e.n}. ${e.title}", maxLines = 2)
        Small(
            "${e.outcome.word.replaceFirstChar { it.uppercase() }} by ${e.by.words}" +
                (if (e.sameModel) " · judged by the model that wrote it" else "") +
                (if (e.outsideSourced) " · read from outside" else "") +
                (if (e.sure > 0) " · sure ${e.sure}/5" else ""),
            color = c.ink70,
        )
        e.reasons.take(4).forEach { Small("– $it", color = c.ink70) }
        if (e.why.isNotBlank()) Small("Your words: ${e.why}", color = c.ink70)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            // A hold that kept its undo (an undo or a take-back that failed) may be undone here too (the independent review).
            if (e.outcome == JournalOutcome.KEPT || (e.outcome == JournalOutcome.HELD && e.undo.isNotEmpty())) MuButton("Undo", onUndo, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
            if (e.outcome == JournalOutcome.UNDONE || e.outcome == JournalOutcome.HELD) MuButton("Keep", onKeep, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
            MuButton("Agree", onAgree, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
            MuButton("Good", { onTap(Feedback.GOOD) }, variant = BtnVariant.GHOST, size = BtnSize.SM)
            MuButton("Not good", { onTap(Feedback.NOT_GOOD) }, variant = BtnVariant.GHOST, size = BtnSize.SM)
        }
    }
}

private const val MOST = 200

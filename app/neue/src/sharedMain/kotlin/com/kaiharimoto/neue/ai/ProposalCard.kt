package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.whileWanted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Ai's `deck_propose` in the chat (Phase G, G.9; the red team's A1): the change as its cards — out, then in — why, what it
 * should do with its numbers, and **Apply** and **Not now**. Apply makes the edit on the builder as one step of undo; until
 * then nothing changes. Once applied it says so, and later what the games since said (`Proposals.outcome`).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ProposalCard(ai: AiState, shown: Proposal) {
    val h = ai.h
    val scope = rememberCoroutineScope()
    // As it stands in its deck's book: applied or put aside since it was drawn.
    val p by produceState(shown, shown.id, ai.proposalsRevision) { value = withContext(Dispatchers.IO) { ai.proposalNow(shown) } }
    var said by remember(p.id) { mutableStateOf<String?>(null) }
    val outcome by produceState<Proposals.Outcome?>(null, p.state, p.toPrint, h.prep.doc.games) {
        if (p.state == Proposal.APPLIED) value = whileWanted { Proposals.outcome(p, h.ledger(p.deckId, null).all) }.getOrNull()
    }
    val open = p.state == Proposal.OPEN
    // A proposal set apart by space, no box; open, its title in Medium (it asks), answered, in Text.
    Column(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Label("A change, proposed")
        Words(p.title.ifBlank { Proposals.opsWords(p.ops) }, medium = open)
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val across = if (LocalPhone.current) 5 else 6
            val w: Dp = ((maxWidth - 4.dp * (across - 1)) / across).coerceIn(40.dp, 64.dp)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(
                    "Out" to p.ops.filter { it.op == "remove" || it.op == "move" },
                    "In" to p.ops.filter { it.op == "add" || it.op == "set" },
                ).filter { it.second.isNotEmpty() }.forEach { (label, ops) ->
                    Label(label)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        ops.forEach { o -> ChatCard(ai, o.card, w, mark = (o.count ?: 1).takeIf { it > 1 }?.let { "×$it" }) }
                    }
                }
            }
        }
        Words(Proposals.opsWords(p.ops))
        if (p.why.isNotBlank()) Words(p.why)
        p.expect.forEach { e -> Words(Proposals.expectWords(e)) }
        if (p.evidence.isNotEmpty()) Words("From: " + p.evidence.joinToString(" · "), quiet = true)
        when (p.state) {
            Proposal.APPLIED -> {
                Words(said ?: "Applied on the builder: save the deck to keep it.")
                outcome?.let { Words(Proposals.outcomeWords(it)) }
            }
            Proposal.DECLINED -> Words("Not now: the deck was left as it was.")
            else -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                // Why an Apply did not go through (unsaved changes on another deck, a deck no longer kept).
                said?.let { Words(it, medium = true) }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Action("Not now", { ai.answerProposal(p.copy(state = Proposal.DECLINED, decidedAt = System.currentTimeMillis())) }, Modifier.flushStart())
                    Action(
                        "Apply",
                        { scope.launch { said = runCatching { ai.host.applyProposal(p) }.getOrElse { it.message ?: "It could not be applied." } } },
                        primary = true,
                        enabled = !ai.running,
                        reason = "${ai.name} is still answering: Stop it first, or wait",
                    )
                }
            }
        }
    }
}

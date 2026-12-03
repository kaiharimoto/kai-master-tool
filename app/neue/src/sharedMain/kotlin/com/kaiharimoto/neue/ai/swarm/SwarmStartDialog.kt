package com.kaiharimoto.neue.ai.swarm

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Small

/**
 * The start card (Phase X, `X.md` §6): what a campaign on the open deck may do and spend, the connections it moves between,
 * and the sentence the person says yes to — the advisor keeps or undoes without asking. Start is the person's click alone.
 */
@Composable
fun SwarmStartDialog(h: NeueHolders) {
    if (!h.swarmStarted) return
    val s = h.swarm
    val deck = s.startDeck ?: return
    val close = { s.startDeck = null }
    val ai = h.ai
    val profile = s.unitProfile(deck)
    val order = (listOfNotNull(ai.prefs.connection) + ai.prefs.connections.filter { it.id != ai.prefs.connection?.id })
    MuDialog(
        title = "Start a campaign on ${h.builder.deckName.ifBlank { "this deck" }}",
        onDismiss = close,
        width = 560.dp,
        description = Campaign.START_WORDS,
        footer = {
            MuButton("Cancel", close, variant = BtnVariant.SECONDARY)
            MuButton("Start", {
                close()
                s.campaigns.start(deck, web = "", name = h.builder.deckName)
            }, variant = BtnVariant.PRIMARY, enabled = order.isNotEmpty(), reason = "Set up a connection first")
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier) {
            Body("Each unit is a crew of one agent working on this deck's playbook: ${profile.budget.words} a unit, writing drafts only, never deleting, never asking you.")
            Small("Connections, in order: " + order.joinToString(" → ") { it.label.ifBlank { it.model.ifBlank { it.provider } } } + ". When one runs out, the unit moves to the next.")
            Small("Spending: a warning past ${"$"}${Campaign.DEFAULT_WARN.toLong()} a day. Nothing stops on it.")
            Help("It runs until you stop it — through restarts, a provider running out, and the night. Undo anything it kept from the advisor's journal.")
        }
    }
}

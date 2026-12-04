package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.StartOrders
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.MuSwitch
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/**
 * The start card (Phase X, `X.md` §6, §9): what a campaign on the open deck may do and spend, **who decides and who writes**
 * (the provider mix, 2026-12: two orders, each connection on or off, with a model of its own list), and the sentence the
 * person says yes to — the advisor keeps or undoes without asking. Start is the person's click alone.
 */
@Composable
fun SwarmStartDialog(h: NeueHolders) {
    if (!h.swarmStarted) return
    val s = h.swarm
    val deck = s.startDeck ?: return
    val close = { s.startDeck = null }
    val ai = h.ai
    val profile = s.unitProfile(deck)
    val connections = ai.prefs.connections
    var decides by remember(deck) { mutableStateOf(StartOrders.default(connections, ai.prefs.connection?.id)) }
    var writes by remember(deck) { mutableStateOf(StartOrders.default(connections, ai.prefs.connection?.id)) }
    val decideSteps = StartOrders.steps(decides)
    val writeSteps = StartOrders.steps(writes)
    val why = when {
        connections.isEmpty() -> "Set up a connection first"
        decideSteps.isEmpty() -> "Turn on a connection that decides"
        writeSteps.isEmpty() -> "Turn on a connection that writes"
        else -> null
    }
    MuDialog(
        title = "Start a campaign on ${h.builder.deckName.ifBlank { "this deck" }}",
        onDismiss = close,
        width = 620.dp,
        description = Campaign.START_WORDS,
        footer = {
            MuButton("Cancel", close, variant = BtnVariant.SECONDARY)
            MuButton("Start", {
                close()
                s.campaigns.start(deck, web = "", name = h.builder.deckName, decides = decideSteps, writes = writeSteps)
            }, variant = BtnVariant.PRIMARY, enabled = why == null, reason = why)
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier) {
            Body("Each unit is a crew of one agent working on this deck's playbook: ${profile.budget.words} a unit, writing drafts only, never deleting, never asking you.")
            Order(ai, "Decides", "The planner and the advisor who keeps or undoes each draft, in this order: the next is asked when one runs out.", decides) { decides = it }
            if (decideSteps.isNotEmpty() && StartOrders.oneMaker(decideSteps, connections)) Small(StartOrders.ONE_MAKER, color = Mu.colors.ink)
            Order(ai, "Writes", "The agents that study and draft, in this order: a unit moves to the next when one runs out.", writes) { writes = it }
            Small("Spending: a warning past ${"$"}${Campaign.DEFAULT_WARN.toLong()} a day. Nothing stops on it.")
            Help("It runs until you stop it — through restarts, a provider running out, and the night. Undo anything it kept from the advisor's journal.")
        }
    }
}

/** One order: each connection on or off, its model from its own list, moved up or down, or made the only one. */
@Composable
private fun Order(ai: AiState, title: String, words: String, rows: List<StartOrders.Row>, onChange: (List<StartOrders.Row>) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        FieldLabel(title)
        Help(words)
        rows.forEachIndexed { i, row ->
            val c = ai.prefs.connections.firstOrNull { it.id == row.connection } ?: return@forEachIndexed
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                MuSwitch(row.on, { on -> onChange(rows.map { if (it.connection == row.connection) it.copy(on = on) else it }) }, label = "$title: ${named(c)}")
                Small(named(c), color = if (row.on) Mu.colors.ink else Mu.colors.ink70)
                if (row.on) ModelPick(ai, c, row.model) { m -> onChange(rows.map { if (it.connection == row.connection) it.copy(model = m) else it }) }
                MuButton("Only", { onChange(StartOrders.only(rows, row.connection)) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
                if (i > 0) MuButton("Up", { onChange(StartOrders.move(rows, i, -1)) }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
            }
        }
    }
}

/** A step's model: the connection's own, or one of its live list. */
@Composable
private fun ModelPick(ai: AiState, c: AiConnection, model: String, onPick: (String) -> Unit) {
    val listed by produceState<List<String>?>(null, c.id) { value = ai.crews.liveModels(c) }
    val options = listOf("") + listed.orEmpty().let { l -> if (model.isNotBlank() && model !in l) l + model else l }
    MuSelect(model, options, { m -> if (m.isBlank()) "Its own (${ModelNames.label(c.model, c.provider)})" else ModelNames.label(m, c.provider) }, onPick, small = true)
}

private fun named(c: AiConnection) = c.label.ifBlank { c.provider } + (c.model.takeIf { it.isNotBlank() }?.let { " · ${ModelNames.label(it, c.provider).substringBefore(':')}" } ?: "")

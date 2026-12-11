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
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart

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
    NuDialog(
        title = "Start a campaign on ${h.builder.deckName.ifBlank { "this deck" }}",
        onDismiss = close,
        width = 620.dp,
        description = Campaign.START_WORDS,
        footer = {
            Action("Cancel", close)
            Action("Start the campaign", {
                close()
                s.campaigns.start(deck, web = "", name = h.builder.deckName, decides = decideSteps, writes = writeSteps)
            }, primary = true, enabled = why == null, reason = why)
        },
    ) {
        // Board `04-dialog`: a form; each order a part, its connections words that stay on while on (§6.5 A).
        Form {
            Words("Each unit is a swarm of one agent working on this deck's playbook: ${profile.budget.words} a unit, writing drafts only, never deleting, never asking you.")
            Column {
                Order(ai, "Decides", "The planner and the advisor who keeps or undoes each draft, in this order: the next is asked when one runs out.", decides) { decides = it }
                if (decideSteps.isNotEmpty() && StartOrders.oneMaker(decideSteps, connections)) Words(StartOrders.ONE_MAKER)
            }
            Order(ai, "Writes", "The agents that study and draft, in this order: a unit moves to the next when one runs out.", writes) { writes = it }
            Column {
                Words("Spending: a warning past ${"$"}${Campaign.DEFAULT_WARN.toLong()} a day. Nothing stops on it.")
                Words("It runs until you stop it — through restarts, a provider running out, and the night. Undo anything it kept from the advisor's journal.", quiet = true)
            }
        }
    }
}

/** One order: each connection on or off, its model from its own list, moved up or down, or made the only one. */
@Composable
private fun Order(ai: AiState, title: String, words: String, rows: List<StartOrders.Row>, onChange: (List<StartOrders.Row>) -> Unit) {
    Labelled(title) {
        Words(words, quiet = true)
        // Each connection its name, a word that stays on while it is on (§6.5 A), flush; then its model, Only and Up.
        // No `return@` out of the loop: a composable's inline lambda keeps its calls whole (NonLocalReturnTest).
        rows.mapIndexedNotNull { i, row -> ai.prefs.connections.firstOrNull { it.id == row.connection }?.let { Triple(i, row, it) } }.forEach { (i, row, c) ->
            Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Toggle(row.on, { on -> onChange(rows.map { if (it.connection == row.connection) it.copy(on = on) else it }) }, name = named(c), bar = true)
                if (row.on) ModelPick(ai, c, row.model) { m -> onChange(rows.map { if (it.connection == row.connection) it.copy(model = m) else it }) }
                Action("Only", { onChange(StartOrders.only(rows, row.connection)) })
                if (i > 0) Action("Up", { onChange(StartOrders.move(rows, i, -1)) })
            }
        }
    }
}

/** A step's model: the connection's own, or one of its live list. */
@Composable
private fun ModelPick(ai: AiState, c: AiConnection, model: String, onPick: (String) -> Unit) {
    val listed by produceState<List<String>?>(null, c.id) { value = ai.crews.liveModels(c) }
    val options = listOf("") + listed.orEmpty().let { l -> if (model.isNotBlank() && model !in l) l + model else l }
    Choice.menu(model, options, { m -> if (m.isBlank()) "Its own (${ModelNames.label(c.model, c.provider)})" else ModelNames.label(m, c.provider) }, onPick, name = "model")
}

private fun named(c: AiConnection) = c.label.ifBlank { c.provider } + (c.model.takeIf { it.isNotBlank() }?.let { " · ${ModelNames.shortLabel(it, c.provider)}" } ?: "")

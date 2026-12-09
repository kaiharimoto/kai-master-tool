package com.kaiharimoto.neue.ai.crew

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
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words

/**
 * One kind of agent's route (O.3c; the provider mix, 2026-12), in Settings and the crew's start dialog: its connection, its
 * model — a Claude family where the connection offers Claude's, else a model from **the connection's own live list** (another
 * maker's line-up has no families we can rank), or typed when the list cannot be read — and its thinking.
 */
@Composable
fun RouteEditor(ai: AiState, role: String, route: Route, onChange: (Route) -> Unit) {
    val connections = ai.prefs.connections
    val on: AiConnection? = connections.firstOrNull { it.id == route.connection } ?: ai.prefs.connection
    val families = on != null && on.provider in Routes.FAMILY_PROVIDERS
    // The chosen connection's models as its provider lists them, read once a run of the app (Crews.liveModels).
    val listed by produceState<List<String>?>(null, on?.id) { value = on?.let { ai.crews.liveModels(it) } }
    val kinds = listOf("") + (if (families) Routes.FAMILIES else emptyList()) + PINNED
    // Pinning is chosen before a model is: the choice is held here until one is.
    var pinning by remember(role) { mutableStateOf(route.model.isNotBlank()) }
    val kind = if (pinning || route.model.isNotBlank() || (!families && route.family.isNotBlank())) PINNED else route.family
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label(Routes.roleWords(role))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Choice.menu(route.connection, listOf("") + connections.map { it.id }, { id ->
                if (id.isBlank()) "The panel's" else connections.firstOrNull { it.id == id }?.let { c -> c.label.ifBlank { c.provider } } ?: id
            }, { id ->
                // Another connection's line-up: a pin or a family of the last one may not be there, so it starts from its own.
                onChange(if (id == route.connection) route else route.copy(connection = id, model = "", family = ""))
                pinning = false
            }, name = "connection")
            Choice.menu(kind, kinds, { k ->
                when (k) {
                    "" -> "Its own model"
                    PINNED -> "A model of its list"
                    else -> "Newest " + k.replaceFirstChar(Char::titlecase)
                }
            }, { k ->
                pinning = k == PINNED
                onChange(if (k == PINNED) route.copy(family = "") else route.copy(family = k, model = ""))
            }, name = "model")
            Choice.menu(route.effort, listOf("") + Routes.EFFORTS, { e -> if (e.isBlank()) "Its thinking" else "Thinking $e" }, { e -> onChange(route.copy(effort = e)) }, name = "thinking")
        }
        if (kind == PINNED) {
            val list = listed
            if (!list.isNullOrEmpty()) {
                Choice.menu(route.model, listOf("") + list, { m -> m.ifBlank { "Choose a model" } }, { m -> onChange(route.copy(model = m, family = "")) }, name = "model")
            } else {
                // The list could not be read (a plan's app, the network): the id typed, as before.
                Field(route.model, { m -> onChange(route.copy(model = m, family = "")) }, placeholder = on?.model?.ifBlank { null } ?: "model id", dense = true)
            }
        }
        Words(Routes.routeWords(route), quiet = true)
    }
}

/** The editor's choice of a model pinned by id. */
private const val PINNED = "pinned"

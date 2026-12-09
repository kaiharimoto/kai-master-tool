package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart

/**
 * A connection's model, chosen (kai, 2026-12: "It's not clear which models I'm using, and I can't choose fable 5.2 as my
 * orchestrator"): the provider's presets or its live list, each said by name ([ModelNames]), or any id typed; what Default
 * means there; and a provider's own line (Fable on a plan). It changes the connection's model, as quick settings always
 * did — quick settings and the crew start's Orchestrator both draw it. [small]: the start dialog's denser rows.
 */
@Composable
fun ModelPicker(ai: AiState, connection: AiConnection, small: Boolean = false, label: String = "Model") {
    val provider = Providers.byId(connection.provider) ?: return
    var models by remember(connection.id) { mutableStateOf(provider.presetModels.filter { it.isNotBlank() }) }
    var listing by remember(connection.id) { mutableStateOf(false) }
    // The provider's own list of models, fetched once per connection shown; a plan's app offers its presets.
    LaunchedEffect(connection.id) {
        if (provider.wire == Wire.CLAUDE_CLI || provider.wire == Wire.CODEX_CLI) return@LaunchedEffect
        listing = true
        listModels(provider, ai.secret(connection).orEmpty(), connection.baseUrl ?: provider.baseUrl).onSuccess { if (it.isNotEmpty()) models = it }
        listing = false
    }
    var typed by remember(connection.id) { mutableStateOf(connection.model) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // The label above, where it is asked and how many are offered after it (NEUE-UI §6.11, §6.12).
        Label("$label · " + if (listing) "asking ${provider.label}…" else "${provider.label}${if (models.isNotEmpty()) " · ${models.size} offered" else ""}")
        if (models.isNotEmpty()) {
            val options = listOf("") + models.let { l -> if (connection.model.isNotBlank() && connection.model !in l) l + connection.model else l }
            Choice.menu(connection.model, options, { ModelNames.label(it, connection.provider) }, { m ->
                typed = m
                ai.tweak(connection.id) { it.copy(model = m) }
            }, Modifier.fillMaxWidth(), name = "model")
        }
        Field(typed, { typed = it.trim() }, Modifier.fillMaxWidth(), placeholder = "Or type a model's id", dense = true, onSubmit = {
            ai.tweak(connection.id) { it.copy(model = typed) }
        })
        if (typed != connection.model) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Use ${typed.ifBlank { "the default" }}", { ai.tweak(connection.id) { it.copy(model = typed) } }, Modifier.flushStart())
                Words("Enter does the same.", quiet = true)
            }
        }
        Words(ModelNames.defaultMeans(connection.provider), quiet = true)
        ModelNames.note(connection.provider)?.let { Words(it, quiet = true) }
    }
}

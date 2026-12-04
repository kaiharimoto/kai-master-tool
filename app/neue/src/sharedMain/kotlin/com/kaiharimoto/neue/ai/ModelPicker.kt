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
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/**
 * A connection's model, chosen (kai, 2026-12: "It's not clear which models I'm using, and I can't choose fable 5.2 as my
 * orchestrator"): the provider's presets or its live list, each said by name ([ModelNames]), or any id typed; what Default
 * means there; and a provider's own line (Fable on a plan). It changes the connection's model, as quick settings always
 * did — quick settings and the crew start's Orchestrator both draw it. [small]: the start dialog's denser rows.
 */
@Composable
fun ModelPicker(ai: AiState, connection: AiConnection, small: Boolean = false, label: String = "Model") {
    val c = Mu.colors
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
        FieldLabel(label, hint = if (listing) "asking ${provider.label}…" else "${provider.label}${if (models.isNotEmpty()) " · ${models.size} offered" else ""}")
        if (models.isNotEmpty()) {
            val options = listOf("") + models.let { l -> if (connection.model.isNotBlank() && connection.model !in l) l + connection.model else l }
            MuSelect(connection.model, options, { ModelNames.label(it, connection.provider) }, { m ->
                typed = m
                ai.tweak(connection.id) { it.copy(model = m) }
            }, Modifier.fillMaxWidth(), small = small)
        }
        MuInput(typed, { typed = it.trim() }, Modifier.fillMaxWidth(), placeholder = "Or type a model's id", mono = true, dense = true, onSubmit = {
            ai.tweak(connection.id) { it.copy(model = typed) }
        })
        if (typed != connection.model) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuButton("Use ${typed.ifBlank { "the default" }}", { ai.tweak(connection.id) { it.copy(model = typed) } }, variant = BtnVariant.SECONDARY, size = if (small) BtnSize.SM else BtnSize.MD)
                Small("Enter does the same.", color = c.ink45)
            }
        }
        Help(ModelNames.defaultMeans(connection.provider))
        ModelNames.note(connection.provider)?.let { Help(it) }
    }
}

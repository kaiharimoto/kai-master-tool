package com.kaiharimoto.neue.ai

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.ContextWindows
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.providers.ConnectKind
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.MicroLink
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.Voice
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.launch

/**
 * Quick settings (1.0.54, kai: "allow the user to change which model and effort they use, as well
 * as other configuration parameters that would be useful, without having to go through the entire
 * setup process in an accessible way, perhaps by clicking the top model name as a button"). Every
 * change applies at once and keeps the conversation: which connection, its model (the provider's
 * own list, or any id typed), how hard it thinks, how its thinking shows, how long Fine Tuning
 * runs, whether deleting asks first, and its name. The full setup is one button away, for a new
 * connection.
 */
@Composable
fun QuickSettings(ai: AiState) {
    if (!ai.quickOpen) return
    val prefs = ai.prefs
    val connection = prefs.connection
    val provider = Providers.byId(connection?.provider)
    var name by remember { mutableStateOf(ai.name) }
    MuDialog(
        title = "${ai.name} · settings",
        onDismiss = {
            if (name.isNotBlank() && name != ai.name) ai.rename(name)
            ai.quickOpen = false
        },
        width = 560.dp,
        description = "Changes apply at once, and the conversation carries on.",
        footer = {
            Action("Its brain", {
                ai.quickOpen = false
                ai.memoryOpen = "USER.md"
            }, opens = true)
            Action("New connection", {
                ai.quickOpen = false
                ai.openWizard(adding = true)
            }, opens = true)
            Action("Done", {
                if (name.isNotBlank() && name != ai.name) ai.rename(name)
                ai.quickOpen = false
            }, primary = true)
        },
    ) {
        // Board `04-dialog`: a form, each part its Label over what it sets, a line apart; what a part means, quiet under it.
        Form {
            Field(name, { name = it.take(AiPrefs.MAX_NAME) }, Modifier.fillMaxWidth(), label = "Name", onSubmit = { if (name.isNotBlank()) ai.rename(name) })
            if (prefs.connections.size > 1) {
                Labelled("Connection, ${prefs.connections.size} saved") {
                    Choice.menu(connection, prefs.connections, { it?.label?.ifBlank { null } ?: Providers.byId(it?.provider)?.label ?: "None" }, { it?.let { ai.use(it.id) } }, name = "connection")
                }
            }
            if (connection != null && provider != null) {
                // The model (2026-12): shared with the crew start's Orchestrator, each said by name.
                ModelPicker(ai, connection)
                // How much the model reads at once (1.0.56): read off its name, unless the person knows better.
                if (provider.wire != com.kaiharimoto.mastertool.core.ai.providers.Wire.CLAUDE_CLI && provider.wire != com.kaiharimoto.mastertool.core.ai.providers.Wire.CODEX_CLI) {
                    val guessed = ContextWindows.of(connection.provider, connection.model, provider.kind == ConnectKind.LOCAL)
                    var windowText by remember(connection.id) { mutableStateOf(connection.window?.toString().orEmpty()) }
                    Column {
                        Field(windowText, { v ->
                            windowText = v.filter { it.isDigit() }.take(8)
                            val n = windowText.toIntOrNull()?.takeIf { it >= 2_000 }
                            ai.tweak(connection.id) { it.copy(window = n) }
                        }, Modifier.fillMaxWidth(), label = "Context window", placeholder = "Leave empty for ${ContextWindows.words(guessed.toLong())}", dense = true)
                        Words("The tokens it reads at once: ${ContextWindows.words(guessed.toLong())} for this model.", quiet = true)
                    }
                }
                if (provider.efforts.isNotEmpty()) {
                    Labelled("Effort") {
                        Choice.row(prefs.effort, listOf("") + provider.efforts, { if (it.isBlank()) "Default" else it.replaceFirstChar { ch -> ch.uppercase() } }, { e ->
                            ai.h.neue.update { it.copy(ai = it.ai.copy(effort = e)) }
                        }, Modifier.flushStart())
                        Words("How hard it thinks: higher is slower and costs more.", quiet = true)
                    }
                }
            }
            // Voice (1.0.57): the speech model on the desk, and talk mode's answers — parts of their own.
            VoiceSettings(ai)
            // Videos (1.0.62): a YouTube link watched by Gemini, frames and sound, with this key.
            Labelled("Videos") { VideoKey(ai) }
            // The fact-check pass (1.0.58).
            Labelled("Check its answers") {
                Choice.row(prefs.factCheck, listOf(true, false), { if (it) "Check" else "Don't check" }, { v ->
                    ai.h.neue.update { it.copy(ai = it.ai.copy(factCheck = v)) }
                }, Modifier.flushStart())
                Words("Its claims about cards, rulings and numbers, against the card text.", quiet = true)
            }
            Labelled("Its thinking in the conversation") {
                Choice.row(prefs.showReasoning, AiPrefs.REASONINGS, { it.replaceFirstChar { ch -> ch.uppercase() } }, { v ->
                    ai.h.neue.update { it.copy(ai = it.ai.copy(showReasoning = v)) }
                }, Modifier.flushStart())
            }
            Labelled("How long Fine Tuning and Learn About You run") {
                Choice.row(TuneIntensity.of(prefs.tuneIntensity), TuneIntensity.entries, { it.label }, { v ->
                    ai.h.neue.update { it.copy(ai = it.ai.copy(tuneIntensity = v.id)) }
                }, Modifier.flushStart())
            }
            Labelled("Deleting a deck or a web") {
                Choice.row(prefs.alwaysAllow, listOf(false, true), { if (it) "Never ask" else "Ask me first" }, { v ->
                    ai.h.neue.update { it.copy(ai = it.ai.copy(alwaysAllow = v)) }
                }, Modifier.flushStart())
            }
            if (connection != null) {
                Words("${connection.label.ifBlank { provider?.label.orEmpty() }}: the key, the address and the program stay as set up. Change them with New connection.", quiet = true)
            }
        }
    }
}

/**
 * The key Ai watches videos with (1.0.62): Gemini's, kept in the secret store under its own name,
 * so the conversation can run on any model. A Gemini connection's key serves when there is none.
 */
@Composable
internal fun VideoKey(ai: AiState, explain: Boolean = true, onSaved: () -> Unit = {}) {
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    var typed by remember { mutableStateOf(SecretStore.get(AiVideo.KEY).orEmpty()) }
    var said by remember { mutableStateOf<String?>(null) }
    var trying by remember { mutableStateOf(false) }
    val viaConnection = ai.prefs.connections.any { it.provider == "gemini" && !ai.secret(it).isNullOrBlank() }
    if (explain) Words(
        quiet = true,
        text = when {
            SecretStore.get(AiVideo.KEY) != null -> "Link a YouTube video — a deck profile, a combo guide — and Ai watches it with this key, whatever model it chats with."
            viaConnection -> "Your Gemini connection's key is used to watch videos. Add one here to keep them apart."
            else -> "Link a YouTube video and Ai watches it with Gemini, which sees the frames and hears the words. It needs a Gemini key: free from Google AI Studio."
        },
    )
    SecretField(typed, { typed = it.trim(); said = null }, "Gemini API key")
    // The key's actions, the first flush with the field above it (board `04-dialog`).
    Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
        Action(if (trying) "Trying" else "Save the key", {
            if (typed.isBlank()) {
                SecretStore.remove(AiVideo.KEY)
                said = "Removed."
                return@Action
            }
            scope.launch {
                trying = true
                said = AiVideo.check(typed).fold(
                    { model ->
                        SecretStore.put(AiVideo.KEY, typed)
                        onSaved()
                        "✓ Saved: videos will be watched with $model."
                    },
                    { "✕ ${it.message}" },
                )
                trying = false
            }
        }, enabled = !trying, reason = "Trying the key")
        Action("Get a free key", { Platform.browse(AiVideo.KEY_PAGE) }, goes = true)
    }
    said?.let { Words(it) }
}

/**
 * The key's box in the chat (1.0.62, kai: "will the setup be complicated?"): a video was linked
 * and there is no key, so it stands under the answer — the free key's link, the field, Save —
 * and goes once a key works; asking again then watches the video.
 */
@Composable
internal fun VideoKeyCard(ai: AiState) {
    val c = Mu.colors
    Column(
        Modifier.fillMaxWidth().border(1.dp, c.ink).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Micro("Watch videos with Gemini", Modifier.weight(1f))
            MicroLink("Not now", { ai.videoKeyAsked = false })
        }
        Small("1. Get a free key: a Google account, no card. 2. Paste it here and Save. 3. Ask again.", color = c.ink70)
        VideoKey(ai, explain = false, onSaved = {
            ai.videoKeyAsked = false
            ai.notice = "Gemini key saved. Ask again, and ${ai.name} will watch the video."
        })
    }
}


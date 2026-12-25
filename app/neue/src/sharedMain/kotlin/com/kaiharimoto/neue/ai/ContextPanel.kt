package com.kaiharimoto.neue.ai

import androidx.compose.ui.text.style.TextAlign
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.ContextBreakdown
import com.kaiharimoto.mastertool.core.ai.ContextWindows
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.trace.TraceWords
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid

/*
 * Context you can see and steer (1.0.56, kai: "implement context management tools and
 * indicators"): how full the model's window is, in the panel's head; what fills it, and what to do
 * about it, in a dialog. Ai sees the same numbers through `context_status`.
 */

/**
 * How full the window is, in the head (1.0.56): the tokens used of the model's window, in words;
 * a click opens the Context panel.
 */
@Composable
internal fun ContextGauge(ai: AiState) {
    val s = ai.session ?: return
    if (s.turns.isEmpty()) return
    val used = ai.contextUsed
    val window = ai.window.coerceAtLeast(1)
    val share = (used.toFloat() / window).coerceIn(0f, 1f)
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    val tip = buildString {
        append(if (ai.contextMeasured) "" else "About ")
        append("${ContextWindows.words(used)} of ${ContextWindows.words(window.toLong())} tokens")
        append(" — ${(share * 100).toInt()}% of what the model can read at once. ")
        append(if (share >= 0.6f) "Nearly full: the start will be summarised soon. " else "")
        append("Click to see what fills it.")
    }
    Tip(tip) {
        // Board `06-ai`: the figure alone, in words; ink when nearly full or hovered (no cells, Neue UI).
        Column(
            Modifier
                .hoverable(source)
                .cursorPointer(caption = "Context")
                .muClickable(interactionSource = source) { ai.contextOpen = true },
        ) {
            Label((if (ai.contextMeasured) "" else "≈") + ContextWindows.words(used), quiet = !(hovered || share >= 0.6f))
        }
    }
}

/** What fills the window, part by part, and what to do about it (1.0.56). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ContextPanel(ai: AiState) {
    if (!ai.contextOpen) return
    val s = ai.session
    var focus by remember { mutableStateOf("") }
    NuDialog(
        title = "${ai.name}'s context",
        onDismiss = { ai.contextOpen = false },
        width = 620.dp,
        description = "What ${ai.name} reads each time it answers: its instructions, the rules, what it remembers, its tools and this conversation. " +
            "The model reads only so much at once; past most of it, the start of the conversation is summarised.",
        footer = {
            Action("Done", { ai.contextOpen = false }, primary = true)
        },
    ) {
        if (s == null) {
            Words("No conversation yet.")
            return@NuDialog
        }
        val used = ai.contextUsed
        val window = ai.window.coerceAtLeast(1)
        val slices = ContextBreakdown.of(s, ai.tools, s.context)
        val total = slices.sumOf { it.tokens }.coerceAtLeast(1)
        // Board `04-dialog` and `06-ai`: a form of figures in words — the one figure in Title, the parts' shares as a table
        // of words (§6.14, §6.15), no cells or bars.
        Form {
            Column {
                Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Title((if (ai.contextMeasured) "" else "≈ ") + ContextWindows.words(used))
                    Words("of ${ContextWindows.words(window.toLong())} tokens · ${used * 100 / window}%", quiet = true)
                }
                Words(
                    when {
                        ai.ownsContext -> "This connection's app keeps its own history and compacts it itself; these are the app's estimate."
                        ai.contextMeasured -> "As the provider counted it on the last answer."
                        else -> "An estimate, until the next answer is counted."
                    },
                    quiet = true,
                )
            }
            Labelled("What fills it") {
                slices.forEach { slice ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Words(slice.label, Modifier.weight(1f), maxLines = 1)
                        Label(ContextWindows.words(slice.tokens), Modifier.width(56.dp), quiet = true, align = TextAlign.End)
                        Label("${slice.tokens * 100 / total}%", Modifier.width(40.dp), align = TextAlign.End)
                    }
                }
            }
            if (s.summarized > 0 || s.carriedFrom != null || s.clearedBefore > 0) {
                Labelled("Already done") {
                    if (s.summarized > 0) Words("The first ${s.summarized} messages are summarised. ${ai.name} can still recall their words.")
                    if (s.carriedFrom != null) Words("This conversation carries on from an earlier one, with its summary.")
                    if (s.clearedBefore > 0) Words("Old tool results are sent cut short.")
                }
            }
            Labelled("What it remembers, read every time") {
                val deckId = ai.h.builder.deckId
                // Kept whole, read within a budget (1.1.11): each file's size, and how much of it goes in front of the model.
                // Measured off the frame thread: a guide may be a megabyte.
                val memory by androidx.compose.runtime.produceState(emptyList<Triple<String, String, Pair<Int, Int>>>(), deckId, s.id) {
                    val files = listOf(
                        Triple("About you", MemoryKind.USER, null),
                        Triple("Its own notes", MemoryKind.AGENT, null),
                    ) + listOfNotNull(deckId?.let { Triple("This deck's guide", MemoryKind.GUIDE, it) })
                    value = files.map { (label, kind, id) ->
                        val path = AiMemory.path(kind, id)
                        val size = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { ai.files.read(path)?.length ?: 0 }
                        Triple(label, path, size to minOf(size, ai.memoryRoom(kind)))
                    }
                }
                memory.forEach { (label, path, sizes) ->
                    val (size, read) = sizes
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Words(label, Modifier.weight(1f), maxLines = 1)
                        Label(
                            when {
                                size == 0 -> "empty"
                                read >= size -> "${ContextWindows.words(size / 4L)} tokens"
                                else -> "${ContextWindows.words(read / 4L)} of ${ContextWindows.words(size / 4L)} tokens"
                            },
                            quiet = true,
                        )
                        Action("Open", { ai.contextOpen = false; ai.memoryOpen = path }, opens = true)
                    }
                }
            }
            if (!ai.ownsContext) {
                Column {
                    Field(focus, { focus = it }, Modifier.fillMaxWidth(), label = "Make room", placeholder = "What a summary must keep (optional)")
                    // The ways to make room, the first flush with the field above (board `04-dialog`).
                    // On a phone they go on to a second line, or the last is cut to "Start f…" (B336).
                    FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        Action(
                            "Compact now",
                            { ai.contextOpen = false; ai.compactNow(focus.ifBlank { null }) },
                            enabled = s.turns.size > 4 && !ai.running,
                            reason = if (ai.running) "Answering" else "Too short to summarise yet",
                        )
                        Action(
                            "Clear old tool results",
                            { ai.clearToolResults() },
                            enabled = s.turns.any { it.isToolResults } && s.clearedBefore < s.turns.size,
                            reason = "No tool results to clear",
                        )
                        Action(
                            "Start fresh with a summary",
                            { ai.contextOpen = false; ai.startFresh() },
                            enabled = s.turns.isNotEmpty() && !ai.running,
                            reason = "Answering",
                        )
                    }
                    Words("Compact summarises all but the last few exchanges. Clearing cuts old tool results short, which costs nothing. A fresh start keeps only a summary.", quiet = true)
                }
            }
            Labelled("Spent in this conversation") {
                Words(
                    "${ContextWindows.words(s.usage.read)} read · ${ContextWindows.words(s.usage.output)} written" +
                        (s.usage.cacheRead.takeIf { it > 0 }?.let { " · ${ContextWindows.words(it)} from cache" }.orEmpty()) +
                        (s.usage.costUsd?.let { " · about $" + "%.2f".format(it) }.orEmpty()),
                )
            }
            // Each run of this conversation, traced (H.8): rounds, tools, time, tokens and cost — never what was said.
            val runs = ai.traces.of(s.id)
            if (runs.isNotEmpty()) {
                Labelled("Its runs since the app opened") {
                    runs.takeLast(RUNS_SHOWN).forEach { t -> Words(TraceWords.run(t)) }
                    if (runs.size > RUNS_SHOWN) Words("${runs.size - RUNS_SHOWN} before these.", quiet = true)
                    TraceWords.slowest(runs).takeIf { it.isNotEmpty() }?.let { Words("Slowest tools: " + it.joinToString(" · "), quiet = true) }
                    Words("Kept on this device for two weeks, never a word of the conversation: Settings › Diagnostics saves them to send.", quiet = true)
                }
            }
        }
    }
}

/** The runs the Context panel lists, newest last. */
private const val RUNS_SHOWN = 6

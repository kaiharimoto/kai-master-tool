package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.BoxWithConstraints
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.neue.kit.MicroLink
import com.kaiharimoto.neue.kit.keepsPresses
import com.kaiharimoto.neue.ai.chessy.chessySpot
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import com.kaiharimoto.mastertool.core.ai.AiModes
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.softKeyboardVisible
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import com.kaiharimoto.neue.kit.MuIcon
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.cursor.cursorPointer
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.Key
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.VRule
import com.kaiharimoto.neue.kit.WordToggle
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import com.kaiharimoto.neue.kit.hold

/**
 * Ai's panel (1.0.43), docked down the right of every page on the desk and the
 * tablet, the deck re-fitting beside it as it does beside the Groups panel. Its head
 * names the assistant and the model it is talking through, and holds the history,
 * a new conversation, the setup and the close; its body is the conversation, the
 * setup wizard or the list of past conversations. [phone] draws it full screen.
 */
@Composable
fun AiPanel(
    h: NeueHolders,
    modifier: Modifier = Modifier,
    phone: Boolean = false,
    /** The rule to drag for its width: not in the builder's column, whose width is whole modules (LAYOUT.md §4). */
    edge: Boolean = true,
) {
    val ai = h.ai
    val c = Mu.colors
    // The history's lines read ahead, off the main thread, so the list opens at once (1.0.92).
    LaunchedEffect(ai) { withContext(Dispatchers.IO) { runCatching { ai.files.warm() } } }
    Row(
        modifier
            .hold()
            // the panel is a surface, not a window onto the page (kai: "on the android app I'm able to touch elements
            // behind the Ai chat window like a card"): a press anywhere on it is the panel's, so nothing under it hears one
            .keepsPresses()
            .then(if (com.kaiharimoto.neue.ai.chessy.LocalChessy.current != null) Modifier.chessySpot(com.kaiharimoto.neue.ai.chessy.ChessyCrew.PANEL) else Modifier),
    ) {
        if (!phone && edge) PanelEdge(h)
        // A phone's soft keyboard takes half the screen: the field and Send keep it (the red team, 2026-10), so the
        // tools under the head step aside and the face shrinks to its glyph while it is up.
        val typing = phone && softKeyboardVisible()
        Column(
            Modifier
                .weight(1f)
                .fillMaxHeight()
                // the tablet's docked panel too (the red team, 2026-10): its composer sat under the soft keyboard
                .imePadding()
                // A picture dropped anywhere on the panel goes with the next message (1.0.55).
                .let { if (!ai.wizardOpen && ai.configured) it.takesPictures(ai) else it },
        ) {
            Head(ai, phone)
            if (!ai.wizardOpen && AiState.PHASE >= 3 && ai.configured && !typing) Tools(ai)
            // Study a course: while one is going, what it is doing and the person's few controls.
            if (!ai.wizardOpen && AiState.PHASE >= 3) com.kaiharimoto.neue.ai.course.CourseStrip(ai)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    ai.demoOpen && !ai.wizardOpen -> AiDemoView(ai, Modifier.fillMaxSize())
                    ai.wizardOpen -> SetupWizard(ai, Modifier.fillMaxSize())
                    ai.historyOpen -> SessionList(ai, Modifier.fillMaxSize())
                    else -> Transcript(ai, Modifier.fillMaxSize())
                }
            }
            if (!ai.wizardOpen && !ai.historyOpen && !ai.demoOpen) Composer(ai, phone = phone, compact = typing)
        }
    }
}

@Composable
private fun Head(ai: AiState, phone: Boolean) {
    val c = Mu.colors
    val connection = ai.prefs.connection
    val provider = Providers.byId(connection?.provider)
    // Board `06-ai`: the name and the model's line in words, then the context's figure, Crew, Seminar and More… — no rule
    // under it, no icons (Neue UI). What the icons were (brain, history, a new conversation, setup, close) is in More….
    // The model is the line's word and is never cut (the coordinator, 2026-12-08): the provider gives way to it, and on a
    // narrow panel Crew and Seminar fold into More… first.
    BoxWithConstraints(Modifier.fillMaxWidth()) {
    val roomy = maxWidth >= HEAD_ROOMY
    Row(
        Modifier
            .fillMaxWidth()
            .height(NuGrid.bar)
            .padding(horizontal = NuGrid.gutter),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
    ) {
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
            NameInHead(ai)
            // The model by name, and the one the provider says answered when that differs (2026-12, kai: "It's not clear
            // which models I'm using"); the provider only where no model is named.
            val model = connection?.model?.takeIf { it.isNotBlank() }?.let { ModelNames.shortLabel(it, connection.provider) }
            val who = (model ?: provider?.label.orEmpty()) +
                (ai.served?.takeIf { (id, setting, ran) -> connection != null && id == connection.id && setting == connection.model && ran != setting }
                    ?.let { " → " + ModelNames.shortLabel(it.third) } ?: "")
            val line = when {
                ai.wizardOpen -> "Setting up"
                provider == null -> "Not connected"
                ai.profiling -> "Learn About You · $who"
                ai.refactoring -> "Refactor guide · $who"
                ai.writing -> "Reader's guide · $who"
                // A mode with a heading of its own (the duel table, Ai World, writing effects, Shootout's interview): AiModes.
                ai.session?.mode?.let { AiModes.of(it).heading } != null -> AiModes.of(ai.session!!.mode).heading + " · $who"
                ai.tuning -> "Fine Tuning · " + when (ai.session?.mode) {
                    AiSession.MODE_STUDY -> "studying"
                    AiSession.MODE_PRINCIPLES -> "first principles"
                    else -> "being taught"
                } + " · $who"
                else -> who
            }
            // The model's name is the way to its settings (1.0.54): model, effort and the rest, without the setup.
            if (provider != null && !ai.wizardOpen) {
                val source = remember { MutableInteractionSource() }
                val hovered by source.collectIsHoveredAsState()
                Tip("Model, effort and the rest: change them here") {
                    Row(
                        Modifier
                            .hoverable(source)
                            .cursorPointer(caption = "Settings")
                            .muClickable(interactionSource = source) { ai.quickOpen = true },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        // the model's settings are a press away; the model is never cut
                        Label("$line…", quiet = !hovered)
                    }
                }
            } else {
                Label(line, quiet = true)
            }
        }
        // How full the model's window is (1.0.56); a click shows what fills it.
        if (!ai.wizardOpen && ai.configured) ContextGauge(ai)
        if (!ai.wizardOpen && !phone && roomy) {
            // A crew the person starts, under a profile and budget of theirs (O.2): the desk's alone.
            if (ai.crews.here && ai.configured) {
                Tip("Start a crew: agents working at once, within a budget you set") {
                    Action("Crew", { ai.crewStartOpen = true }, opens = true)
                }
            }
            // A seminar (kai, 2026-12): what the person does and says, recorded for Ai to learn from; the desk's alone.
            if (ai.h.seminars.canRecord) {
                val recording = ai.h.seminarRecording
                Tip(if (recording) "Stop the seminar and keep it" else "Record a seminar: talk through the deck and play it, for ${ai.name} to learn from") {
                    Action(if (recording) "Stop seminar" else "Seminar", { ai.h.seminars.let { if (it.recording) it.stop() else it.asking = true } }, opens = !recording)
                }
            }
        }
        // Its brain lives here, with it (1.0.63, kai), with the history, a new conversation, the setup and Close: one word.
        var moreAt by remember { mutableStateOf(Offset.Zero) }
        Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
            Action("More", { ai.h.neue.menu = MenuSpec(moreAt, headMenu(ai, folded = !roomy && !phone)) }, opens = true, caption = "${ai.name}'s brain, past conversations, a new one")
        }
    }
    }
}

/** Under this width the head folds Crew and Seminar into More…, so the model's name keeps its room. */
private val HEAD_ROOMY = 400.dp

/** The head's More…: the brain, the history, a new conversation, the setup and Close; on a narrow head Crew and Seminar too. */
private fun headMenu(ai: AiState, folded: Boolean = false): List<MenuEntry> = if (ai.wizardOpen) {
    listOf(
        MenuEntry("Back to the conversation") { ai.wizardOpen = false },
        MenuEntry("Close", hint = DeskShortcuts.chordFor(DeskAction.AI_PANEL)?.let(DeskShortcuts::kbd)) { ai.setOpen(false) },
    )
} else {
    listOfNotNull(
        // Folded in from a narrow head: a crew and a seminar, the desk's alone.
        if (folded && ai.crews.here && ai.configured) MenuEntry("Crew…", hint = "Agents working at once, within a budget you set") { ai.crewStartOpen = true } else null,
        if (folded && ai.h.seminars.canRecord) {
            if (ai.h.seminarRecording) MenuEntry("Stop seminar") { ai.h.seminars.stop() } else MenuEntry("Seminar…", hint = "Talk through the deck and play it") { ai.h.seminars.asking = true }
        } else {
            null
        },
        MenuEntry(if (ai.memoryOpen != null) "Close the brain" else "Brain", hint = "What ${ai.name} knows and how it thinks", separatorBefore = folded) {
            ai.memoryOpen = if (ai.memoryOpen != null) null else "USER.md"
        },
        MenuEntry(if (ai.historyOpen) "Back to the conversation" else "Past conversations") { ai.historyOpen = !ai.historyOpen },
        MenuEntry(
            "New conversation",
            hint = "Memory as it stands now",
            enabled = ai.configured && !ai.running,
            reason = if (ai.running) "Answering" else "Set up first",
        ) { ai.newChat() },
        // The seminars kept (kai, 2026-12): read, written out, deleted; the desk's alone.
        *(if (ai.h.seminars.canRecord) arrayOf(MenuEntry("Seminars", hint = "What you recorded for ${ai.name} to learn from") { ai.h.seminars.listOpen = true }) else emptyArray()),
        MenuEntry("Set up…", hint = "Connect ${ai.name} to a model") { ai.openWizard() },
        MenuEntry("Close", hint = DeskShortcuts.chordFor(DeskAction.AI_PANEL)?.let(DeskShortcuts::kbd)) { ai.setOpen(false) },
    )
}

/**
 * The name at the top of the panel, renamed in place (1.0.46, kai: "let me change the name
 * of the AI without having to go through setup every time"): a click makes it a field,
 * Enter or leaving it keeps the new name, Esc keeps the old one.
 */
@Composable
private fun NameInHead(ai: AiState) {
    val c = Mu.colors
    // Chessy's name is her own (kai): shown, never renamed here; Ai's name waits for Ai to come back
    if (com.kaiharimoto.neue.ai.chessy.LocalChessy.current != null) {
        Tip("${ai.name}'s name is her own. Switch back to Ai in Settings to rename Ai.") { AiName(ai.name, c.ink) }
        return
    }
    var editing by remember { mutableStateOf(false) }
    var draft by remember { mutableStateOf(ai.ownName) }
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    if (editing) {
        fun keep() {
            if (draft.isNotBlank()) ai.rename(draft)
            editing = false
        }
        LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
        MuInput(
            draft,
            { draft = it.take(AiPrefs.MAX_NAME) },
            Modifier.width(180.dp).onPreviewKeyEvent { e ->
                if (e.type == KeyEventType.KeyDown && e.key == Key.Escape) {
                    draft = ai.ownName
                    editing = false
                    true
                } else {
                    false
                }
            },
            placeholder = ai.name,
            dense = true,
            focusRequester = focus,
            onFocusChange = { focused -> if (!focused && editing) keep() },
            onSubmit = { keep() },
        )
    } else {
        val source = remember { MutableInteractionSource() }
        val hovered by source.collectIsHoveredAsState()
        Row(
            Modifier
                .hoverable(source)
                .cursorPointer(caption = "Rename")
                .muClickable(interactionSource = source) {
                    draft = ai.ownName
                    editing = true
                },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            AiName(ai.name, c.ink)
            if (hovered || LocalTouchFirst.current) {
                MuIcon(Icons.Pencil, c.ink45, Modifier.size(11.dp))
            }
        }
    }
}

/** The panel's left edge: a rule to drag for its width, like the pool's. */
@Composable
private fun PanelEdge(h: NeueHolders) {
    val c = Mu.colors
    val density = LocalDensity.current
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    val scale = h.neue.prefs.scale
    val width = h.neue.prefs.ai.panelWidth
    // A finger needs more than 7 dp to find the edge (the red team, 2026-10, as the builder's ResizeRule): on touch the
    // grip is 32 dp wide, centred on the rule, with no layout width of its own.
    val grip = if (LocalTouchFirst.current) 32.dp else 7.dp
    Box(Modifier.width(7.dp).fillMaxHeight(), contentAlignment = Alignment.Center) {
        VRule(Modifier.width(if (hovered) 2.dp else 1.dp), color = c.ink)
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val p = measurable.measure(constraints.copy(minWidth = grip.roundToPx(), maxWidth = grip.roundToPx()))
                    layout(7.dp.roundToPx(), p.height) { p.place((7.dp.roundToPx() - p.width) / 2, 0) }
                }
                .fillMaxHeight()
                .hoverable(source)
                .cursor(CursorMode.DRAG, caption = h.ai.name, value = "${kotlin.math.round(width).toInt()} px")
                .draggable(
                    rememberDraggableState { px ->
                        val dp = with(density) { px.toDp().value } * scale
                        // Dragged left, the panel grows: its edge is on its left.
                        h.neue.update(debounce = true) { it.copy(ai = it.ai.copy(panelWidth = it.ai.panelWidth - dp)) }
                    },
                    Orientation.Horizontal,
                ),
        )
    }
}

/**
 * Under the head (1.0.54): what Ai learns and keeps — Teach (Fine Tuning of the open deck, three
 * ways), its Guide to that deck, and About you (the person's profile, Learn About You). While one
 * of them runs, Finish ends it.
 */
@Composable
private fun Tools(ai: AiState) {
    val c = Mu.colors
    val saved = ai.h.builder.deckId != null
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = NuGrid.gutter),
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (ai.tuning) {
            Tip(if (ai.refactoring || ai.writing) "Finish: every change to the guide, to keep or undo" else "Finish: its report, and what it learned to keep or undo") {
                Action("Finish", { ai.finishTuning() }, opens = true, primary = true)
            }
            // The book as it is written (1.0.67): open it beside the session and watch the chapters land.
            if (ai.writing) Tip("Read the guide as it is written") { Action("Read", { ai.openBook() }, goes = true) }
            Label(
                when {
                    ai.profiling -> "Learning about you"
                    ai.refactoring -> "Refactoring ${ai.h.builder.deckName}'s guide"
                    ai.writing -> "Writing ${ai.h.builder.deckName}'s guide"
                    ai.session?.mode == AiSession.MODE_RUBRIC -> "Writing the Shootout rubric"
                    else -> "Learning ${ai.h.builder.deckName}"
                },
                quiet = true,
            )
        } else {
            Tip("Fine Tuning: teach ${ai.name} the open deck, let it study it, learn it from first principles, or refactor its guide") {
                Action("Teach", { ai.askTune() }, opens = true)
            }
            Tip(if (saved) "${ai.name}'s guide to ${ai.h.builder.deckName}: kept across sessions, as a PDF too" else "Save the deck first: the guide belongs to a saved deck") {
                Action("Guide", { ai.openGuide() }, toggled = (ai.docOpen is LivingDoc.Guide).takeIf { it })
            }
            Tip("Learn About You: ${ai.name} interviews you, and keeps your profile") {
                Action("About you", { ai.profileAsk = true }, opens = true, toggled = (ai.docOpen == LivingDoc.Profile).takeIf { it })
            }
        }
    }
}

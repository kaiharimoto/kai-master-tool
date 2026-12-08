package com.kaiharimoto.neue.builder

import com.kaiharimoto.neue.kit.keepsPresses
import com.kaiharimoto.neue.kit.hold
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.unit.Dp
import androidx.compose.foundation.layout.Spacer
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPoint
import com.kaiharimoto.neue.ai.chessy.chessySpot
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.WordToggle
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.shell.BarGap
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.releasesTypingOnFinger
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.ui.layout.layout
import com.kaiharimoto.mastertool.core.layout.PaneBudget
import com.kaiharimoto.neue.kit.reportsTextFocus
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.kaiharimoto.neue.web.Webs
import com.kaiharimoto.neue.zen.LocalZen
import androidx.compose.ui.zIndex
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.mastertool.core.input.CursorMode
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.muClickable
import androidx.compose.ui.text.rememberTextMeasurer
import com.kaiharimoto.neue.kit.MicroLink
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.VRule
import com.kaiharimoto.neue.kit.animatedColor
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuType
import com.kaiharimoto.neue.zen.zenQuiet

private fun kbd(action: DeskAction) = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd)

/**
 * `02 Builder`: pool, deck and inspector side by side, under the window's one
 * bar — into which the builder puts [BuilderBar]: the deck's name, whether it
 * may be played, every action on it, and Save.
 *
 * It was a page header 92px tall and a footer of 64 around the deck, then (1.0.9)
 * a bar of its own under the app's; kai's brief both times was that any pixel is
 * a win for the cards, and from 1.0.10 the page has no bar of its own at all.
 */
@Composable
fun BuilderPage(
    state: DeckBuilderState,
    neue: NeueState,
    drag: NeueDrag,
    onSearchEffects: (Boolean) -> Unit,
    /** Ai's panel, docked in the side column's place on the builder (LAYOUT.md §4); the shell docks it on every other page. */
    ai: @Composable (Modifier) -> Unit = {},
) {
    // Immersive: the bar folds out when the pointer reaches the top edge, so the
    // page keeps a strip of paper under it — the deck's first row is not the edge.
    // Deep zen: the pool and the inspector are faded out, not gone, and a hover, a
    // click or a wheel on them must not reach them (kai, 1.0.15). Each is shielded,
    // and the deck is lifted over both, so a card floated over where they were is
    // still a card under the pointer. From the moment zen is deep, not halfway into
    // its fade (1.0.24): the pointer is the garden's from then on.
    val zen = LocalZen.current
    val asleep = zen.asleep
    // The page's width, shared by PaneBudget (touch swarm, rec 1). Widths there are
    // physical — dp at a scale of one — so the interface scale grows what is in the
    // panes, never the panes; the tablet's pool and inspector are 320 and yield to
    // the deck's floor, and with Groups on the Groups panel takes the inspector's place.
    val scale = neue.prefs.scale
    // An upright phone (v1.3.5): the deck on top and the pool docked under the thumbs.
    if (neue.phone && neue.posture.isTall) {
        Box(Modifier.fillMaxSize().padding(top = if (neue.immersive) IMMERSIVE_TOP else 0.dp)) {
            TallBuilder(state, neue, drag, onSearchEffects)
        }
        return
    }
    val phone = neue.phone
    BoxWithConstraints(Modifier.fillMaxSize()) {
    fun physical(w: Float) = (w / scale).dp
    if (phone) {
        // A phone lying down (v1.3.5): the pool and the deck, no column — a tap opens the card large — and the groups a
        // tab of the pool's.
        val phonePanes = PaneBudget.phone(maxWidth.value * scale, railOut = false, poolVisible = neue.prefs.poolVisible)
        Row(Modifier.fillMaxSize().padding(top = if (neue.immersive) IMMERSIVE_TOP else 0.dp)) {
            if (neue.prefs.poolVisible) {
                Box(Modifier.width(physical(phonePanes.pool)).fillMaxHeight()) {
                    PhonePool(state, neue, drag, onSearchEffects, Modifier.fillMaxSize())
                    ZenShield(asleep)
                }
                Box(Modifier.fillMaxHeight().zIndex(1f)) {
                    ResizeRule("Pool", phonePanes.pool, scale, neue.touchFirst) { delta -> neue.update(debounce = true) { it.copy(poolWidth = it.poolWidth + delta) } }
                    ZenShield(asleep)
                }
            }
            DeckColumn(state, neue, drag, Modifier.weight(1f).fillMaxHeight().zIndex(if (asleep) 1f else 0f), groupsBeside = false)
        }
        return@BoxWithConstraints
    }
    // kai's layout 2, One side column (LAYOUT.md): the pool at the left margin, the side column at the right, the deck
    // between, on the grid; below the deck's floor the panes give way in PaneBudget's order and the last two become layers.
    val panes = PaneBudget.solve(
        width = (maxWidth.value * scale).toInt(),
        height = (maxHeight.value * scale).toInt(),
        touch = neue.touchFirst,
        groupsOn = groupsOn(state),
        aiDocked = neue.aiDocked,
        poolHidden = !neue.prefs.poolVisible,
        columnHidden = !neue.prefs.inspectorVisible,
    )
    SideEffect { neue.builderPanes = panes }
    DisposableEffect(Unit) {
        onDispose {
            neue.builderPanes = null
            neue.poolOut = false
            neue.columnOut = false
        }
    }
    // A layer goes when the width brings its pane back beside the deck.
    if (!panes.poolLayer && neue.poolOut) SideEffect { neue.poolOut = false }
    if (!panes.columnLayer && neue.columnOut) SideEffect { neue.columnOut = false }
    val margin = physical(PaneBudget.MARGIN.toFloat())
    val gap = physical(PaneBudget.PANE_GAP.toFloat())
    val hideColumn = {
        neue.columnOut = false
        neue.update { it.copy(inspectorVisible = false) }
    }
    Box(Modifier.fillMaxSize().padding(top = if (neue.immersive) IMMERSIVE_TOP else 0.dp)) {
        Row(Modifier.fillMaxSize().padding(horizontal = margin)) {
            if (panes.pool > 0) {
                Box(Modifier.width(physical(panes.pool.toFloat())).fillMaxHeight()) {
                    PoolPane(state, neue, drag, onSearchEffects, Modifier.fillMaxSize())
                    ZenShield(asleep)
                }
                Spacer(Modifier.width(gap))
            }
            DeckColumn(state, neue, drag, Modifier.weight(1f).fillMaxHeight().zIndex(if (asleep) 1f else 0f), groupsBeside = false)
            if (panes.column > 0) {
                Spacer(Modifier.width(gap))
                Box(Modifier.width(physical(panes.column.toFloat())).fillMaxHeight().releasesTypingOnFinger()) {
                    SideColumn(state, neue, panes.holds, ai, hideColumn, Modifier.fillMaxSize())
                    ZenShield(asleep)
                }
            }
        }
        // The panes the width hid, out over the deck as layers when asked for: the deck is not re-fitted, so no card jumps.
        if (neue.poolOut && panes.poolLayer) {
            PaneLayer(Alignment.TopStart, physical(panes.poolLayerWidth.toFloat()), margin, onDismiss = { neue.poolOut = false }) {
                PoolPane(state, neue, drag, onSearchEffects, Modifier.fillMaxSize())
            }
        }
        if (neue.columnOut && panes.columnLayer) {
            PaneLayer(Alignment.TopEnd, physical(panes.columnLayerWidth.toFloat()), margin, onDismiss = { neue.columnOut = false }) {
                SideColumn(state, neue, panes.holds, ai, hideColumn, Modifier.fillMaxSize())
            }
        }
    }
    }
}

/** How tall the column's Groups part is: twelve lines and a blank and its gap, so the card part starts 360 down (§3). */
private val GROUPS_PART = 360.dp

/** The least a finger's card part keeps under the Groups part: the card, about 204 dp down, and its name. */
private val CARD_PART_LEAST = 240.dp

/**
 * The side column (LAYOUT.md §3–§4): Groups on top and the card being read under it; Groups alone where the width took the
 * card part; the card alone with groups off; or Ai, docked, in place of both.
 */
@Composable
private fun SideColumn(
    state: DeckBuilderState,
    neue: NeueState,
    holds: PaneBudget.Holds,
    ai: @Composable (Modifier) -> Unit,
    hide: () -> Unit,
    modifier: Modifier,
) {
    when (holds) {
        PaneBudget.Holds.AI -> ai(modifier)
        PaneBudget.Holds.GROUPS_AND_CARD -> BoxWithConstraints(modifier) {
            // A finger's rows are twice the desk's: on touch the Groups part is as tall as it needs, leaving the card part
            // its card and name, and scrolls past that; on the desk it is the twelve lines of §3, so the card part never moves.
            val part = if (neue.touchFirst) Modifier.heightIn(max = maxOf(GROUPS_PART, maxHeight - CARD_PART_LEAST)) else Modifier.height(GROUPS_PART)
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxWidth().then(part)) {
                    GroupsPanel(state, neue, Modifier.zenQuiet().chessySpot(ChessyPoint.GROUPS), column = true, onHide = hide)
                }
                // The card part a section's gap below (§3): the desk's twelve lines leave it; a finger's part, sized to its
                // rows, does not (the coordinator, 2026-12-08).
                if (neue.touchFirst) Spacer(Modifier.height(NuGrid.line))
                CardPart(state, neue, Modifier.fillMaxWidth().weight(1f))
            }
        }
        PaneBudget.Holds.GROUPS -> GroupsPanel(state, neue, modifier.zenQuiet().chessySpot(ChessyPoint.GROUPS), column = true, onHide = hide)
        PaneBudget.Holds.CARD -> CardPart(state, neue, modifier, hide = hide)
        PaneBudget.Holds.NONE -> Unit
    }
}

/**
 * A pane out over the deck as a layer (LAYOUT.md §2): on paper, at its own edge of the page, until Esc, a press outside it,
 * or its word or key again. It keeps its presses, so the deck under it hears none.
 */
@Composable
internal fun BoxScope.PaneLayer(edge: Alignment, width: Dp, margin: Dp, onDismiss: () -> Unit, content: @Composable () -> Unit) {
    Box(
        Modifier.matchParentSize().pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent()
                    if (event.type == androidx.compose.ui.input.pointer.PointerEventType.Press) {
                        event.changes.forEach { it.consume() }
                        onDismiss()
                    }
                }
            }
        },
    )
    Box(
        Modifier
            .align(edge)
            .fillMaxHeight()
            .width(width + margin * 2)
            .hold()
            .keepsPresses()
            .padding(horizontal = margin),
    ) {
        content()
    }
}

/**
 * What a hidden side pane leaves behind: a 36 px strip with the button that brings it
 * back — and the whole strip brings it back too (kai, 1.0.24: "reopen them by clicking
 * anywhere on the drawer rather than just the button"). Only while hidden: the panes
 * still hide from their own buttons. The strip is framed by the family cursor with
 * `Show`, and faintly shaded under the pointer, so it reads as the one target it is;
 * a tap on it is the same on the tablet. [modifier] carries the pool's gutter as
 * padding outside the strip, so the gutter itself stays paper that clicks nothing.
 */
@Composable
private fun HiddenPane(modifier: Modifier, icon: androidx.compose.ui.graphics.vector.ImageVector, tip: String, chord: String?, onShow: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    val name = tip.removePrefix("Show the ").replaceFirstChar { it.uppercase() }
    Box(
        modifier
            .width(36.dp)
            .fillMaxHeight()
            .background(animatedColor(if (hovered) Mu.colors.ink06 else androidx.compose.ui.graphics.Color.Transparent))
            .hoverable(source)
            .cursorPointer(caption = "Show", label = name)
            .muClickable(interactionSource = source, onClick = onShow)
            .padding(top = 10.dp),
        contentAlignment = Alignment.TopCenter,
    ) {
        Tip(tip, kbd = chord) { IconButton(icon, onShow, size = 28.dp, label = name) }
    }
}

/** Over a pane faded out by deep zen: takes every pointer event, so nothing under it hears one. */
@Composable
private fun BoxScope.ZenShield(on: Boolean) {
    if (!on) return
    Box(
        Modifier
            .matchParentSize()
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) awaitPointerEvent().changes.forEach { it.consume() }
                }
            },
    )
}

/**
 * The paper at the top of the page in immersive mode (kai, 1.0.12): the bar
 * comes out at 8 px from the edge, and the lens row's buttons sat inside that
 * reach. This strip is the baseline; the deck's spare height is then shared
 * above and below it, so the deck is centred and a click on its own row never
 * calls the bar.
 */
val IMMERSIVE_TOP = 32.dp

/** The builder's part of the window's bar. [narrow] drops the words from the tools and keeps their icons and tooltips. */
@Composable
fun RowScope.BuilderBar(
    state: DeckBuilderState,
    neue: NeueState,
    play: PlayChoice,
    onPlay: (PlayChoice) -> Unit,
    onScreenshot: () -> Unit,
    onSave: () -> Unit,
    narrow: Boolean,
    webs: Webs? = null,
    onStepWeb: (Int) -> Unit = {},
    onOpenDeck: (String) -> Unit = {},
) {
    val c = Mu.colors
    // A deck of a web (1.0.33): the web, where the deck stands in it, and ‹ › through it.
    webs?.webOf(state.deckId)?.let { web -> WebSwitch(web, webs, state, neue, onStepWeb, onOpenDeck) }
    // The field hugs the name (48 to 560 dp), so its standing stands right after it (the 1.1.2 design review, finding 2).
    // No weight of its own: a weighted share it did not fill was left empty at the bar's right end.
    DeckNameField(state, hug = true)
    Standing(state, neue, compact = true)
    Box(Modifier.weight(1f))
    Tip("Undo", kbd = kbd(DeskAction.UNDO)) { Action("Undo", state::undo, enabled = state.canUndo, reason = "Nothing to undo") }
    Tip("Redo", kbd = kbd(DeskAction.REDO)) { Action("Redo", state::redo, enabled = state.canRedo, reason = "Nothing to redo") }
    // The history (kai, 1.0.17): every step undo can take back and redo put back, in words — and the saved versions (G.8).
    var historyAt by remember { mutableStateOf(Offset.Zero) }
    val holders = LocalEffectsHolders.current
    Tip("History: every change, and a click goes back to it") {
        Box(Modifier.chessySpot(ChessyPoint.UNDO).onGloballyPositioned { historyAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
            Action(
                "History",
                {
                    val h = holders
                    val saved = state.deckId?.let { id -> h?.versions?.of(id) }.orEmpty()
                    neue.menu = MenuSpec(historyAt, historyMenu(state, touch = neue.touchFirst, versions = saved) { n, v -> state.setCards(v.deck, "Put v$n back. Save to keep it.") })
                },
                enabled = state.canUndo || state.canRedo || state.deckId != null,
                reason = "Nothing changed yet",
            )
        }
    }
    BarGap()
    // What is played (the 1.1.2 design review, finding 3, kai's option A): Genesys stands where the region does.
    Segmented(play, PlayChoice.entries, { it.label }, onPlay, small = true, compact = true)
    BarGap()
    // Import, Export and Picture are words everywhere now (NEUE-UI §3.3), each with `…`: each asks before it acts.
    val touch = neue.touchFirst
    // On a phone or a tablet Import is a menu: a file, or a deck's QR code (v1.3.7).
    var importAt by remember { mutableStateOf(Offset.Zero) }
    Box(Modifier.chessySpot(ChessyPoint.IMPORT).onGloballyPositioned { importAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
        if (touch) {
            Tool("Import", "Import a .ydk or .ydkx, or scan a deck's QR code", kbd(DeskAction.IMPORT)) {
                neue.menu = MenuSpec(importAt, CardActions.importMenu(state, neue))
            }
        } else {
            Tool("Import", "Import a .ydk or .ydkx", kbd(DeskAction.IMPORT), state::importFromFile)
        }
    }
    Box(Modifier.chessySpot(ChessyPoint.EXPORT).onGloballyPositioned { neue.exportAnchor = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
        Tool("Export", "Export: a .ydk or .ydkx file, a YDKe code or a text list to paste, or a QR code to scan", kbd(DeskAction.EXPORT)) {
            neue.menu = MenuSpec(neue.exportAnchor, CardActions.exportMenu(state, neue))
        }
    }
    // The deck picture has no Android half yet, so a tablet is not offered it.
    if (!touch) Tool("Picture", "A picture of the deck, without the window around it", kbd(DeskAction.SCREENSHOT), onScreenshot)
    BarGap()
    // Auto save (kai, 1.0.18): beside Save, and while it is on the deck is written a moment after each change.
    Tip(if (neue.prefs.autoSave) "Auto save: on. Every change is saved a moment after it is made. Click to turn off" else "Auto save: off. Click to save every change by itself") {
        Toggle(neue.prefs.autoSave, { on -> neue.update { it.copy(autoSave = on) } }, name = "Auto save", bar = true)
    }
    // Unlike neighbours a finger could take one for the other stand apart.
    if (touch) Box(Modifier.width(12.dp))
    // Saved is a state, said quietly; Save is the one press, in Medium (NEUE-UI §6.2).
    Tip(if (state.dirty) "Save the deck" else "Saved", kbd = kbd(DeskAction.SAVE)) {
        Action(if (neue.prefs.autoSave && !state.dirty) "Saved" else "Save", onSave, primary = state.dirty, enabled = state.dirty || !neue.prefs.autoSave, reason = "Saved")
    }
}

/**
 * The deck's name: the page's title, and editable where it stands. The desk's bar
 * and the phone's (v1.3.5) both write it; [small] is the phone's size. [hug] sizes the
 * field to the name (between 48 and 560 dp), so what stands after it stands right after it.
 */
@Composable
fun DeckNameField(state: DeckBuilderState, modifier: Modifier = Modifier, small: Boolean = false, hug: Boolean = false) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val source = remember { MutableInteractionSource() }
    val focusManager = LocalFocusManager.current
    val focused by source.collectIsFocusedAsState()
    // A field clips to its line, and the type scale's display leading is
    // tighter than a descender: the tail of a y was cut off at 1.05.
    // Title (20/28) on the desk, the deck's subject; the phone's bar sets it in Text Medium (NEUE-UI §7). A field has no
    // line under it (§6.11): the caret and the cursor's Rename say it can be typed in.
    val style = if (small) NuType.textMedium(f).copy(color = c.ink) else NuType.title(f).copy(color = c.ink)
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val hugged = if (hug) {
        val px = remember(state.deckName, style, measurer) { measurer.measure(state.deckName.ifEmpty { " " }, style, maxLines = 1).size.width }
        // Room for the caret at the end of the name.
        with(density) { (px.toDp() + 4.dp).coerceIn(48.dp, 560.dp) }
    } else {
        null
    }
    BasicTextField(
        value = state.deckName,
        onValueChange = state::rename,
        singleLine = true,
        textStyle = style,
        cursorBrush = SolidColor(c.ink),
        interactionSource = source,
        // Enter is done: the name is kept, and the field lets go.
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { focusManager.clearFocus() }),
        modifier = modifier
            .let { if (hugged != null) it.width(hugged) else it }
            .onPreviewKeyEvent { e ->
                if (e.type == KeyEventType.KeyDown && (e.key == Key.Enter || e.key == Key.NumPadEnter)) {
                    focusManager.clearFocus()
                    true
                } else {
                    false
                }
            }
            .cursor(CursorMode.TEXT, caption = "Rename", fontSize = 20.sp, focused = focused)
            .hoverable(source)
            .reportsTextFocus()
            .onFocusChanged { state.onTextFieldFocusChanged(it.isFocused) },
    )
}

/** A tool on the bar: its verb with `…`, since each asks before it acts (a file, a menu, a place to save). */
@Composable
private fun Tool(label: String, tip: String, chord: String?, onClick: () -> Unit) {
    Tip(tip, kbd = chord) { Action(label, onClick, opens = true) }
}

/**
 * Whether the deck may be played, and the way to the reasons when it may not. [compact] is the desk's bar: Label beside
 * the deck's name (board `01-builder`: `Legal in TCG`), issues and notes counted in words, since Neue UI has no ✓ or ✕
 * (NEUE-UI §3.3). A chosen day or Genesys is said after it — `Legal in TCG · 1 May 2025`, `2 issues · Genesys 466/100` —
 * since a choice forgotten (and synced to every device) is exactly when the words are needed (the 1.1.2 design review,
 * finding 2). The phone's line is the short form (finding 9).
 */
@Composable
internal fun Standing(state: DeckBuilderState, neue: NeueState, compact: Boolean = false) {
    val c = Mu.colors
    val validation = state.validation
    val issues = validation.errors.size
    val notes = validation.warnings.size
    val ruled = state.rulesInForce
    val rules = ruled.words()
    val points = remember(state.deck, state.rules, state.index) { ruled.points(state.deck, state.index::byId)?.points }
    val tag = ruled.tag(points)
    val short = ruled.short(points)
    val key = kbd(DeskAction.ISSUES)
    val open = { neue.drawer = Drawer.ISSUES }
    // In words (NEUE-UI §3.3): ✓ and ✕ are not Instrument Sans's. `Legal in TCG`, `2 issues`, `Legal · 1 note`, and what it
    // is checked against when that is not the default (`· 1 May 2025`, `· Genesys 92/100`).
    when {
        issues > 0 -> Tip("${if (issues == 1) "An issue" else "$issues issues"} stop this deck being played in $rules. Click to read them", kbd = key) {
            if (compact) Mark(if (issues == 1) "1 issue" else "$issues issues", tag?.let { "· $it" }, true, open) else Action("${if (issues == 1) "1 issue" else "$issues issues"} · $short", open, goes = true)
        }
        notes > 0 -> Tip("Legal in $rules, with ${if (notes == 1) "a note" else "$notes notes"}. Click to read", kbd = key) {
            if (compact) Mark("Legal · ${if (notes == 1) "1 note" else "$notes notes"}", tag?.let { "· $it" }, false, open) else Action("Legal · $short · ${if (notes == 1) "1 note" else "$notes notes"}", open, goes = true)
        }
        // The words open the drawer too (1.1.1): what it is checked against is chosen there.
        compact -> Tip("Legal in $rules. Click to choose what it is checked against", kbd = key) {
            Mark("Legal in $short", null, false, open)
        }
        else -> Tip("Legal in $rules. Tap to choose what it is checked against") {
            Action("Legal · $short", open)
        }
    }
}

/** The bar's standing, in Label beside the deck's name: ink when it stops the deck, quiet when it is legal. */
@Composable
private fun Mark(words: String, tag: String?, stops: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .cursorPointer(caption = "Legality", showsWords = true)
            .muClickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit),
    ) {
        Label(words, quiet = !stops)
        if (tag != null) Label(tag, quiet = !stops)
    }
}

/**
 * A pane edge you can drag: a 1px ink rule inside a 6px grip with a resize
 * cursor. Widths are stored at a scale of one, so a pane keeps its size when
 * the interface is zoomed.
 */
@Composable
private fun ResizeRule(name: String, width: Float, scale: Float, touch: Boolean, onDrag: (Float) -> Unit) {
    val density = LocalDensity.current
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    val c = Mu.colors
    // A finger needs more than 7dp to find the edge (rec 1): on touch the grip is
    // 32dp wide, centred on the rule, with no layout width of its own — it lies
    // over the paper at the pane's and the deck's edges, never over a card.
    val grip = if (touch) 32.dp else 7.dp
    Box(Modifier.width(7.dp).fillMaxHeight(), contentAlignment = Alignment.Center) {
        VRule(Modifier.width(if (hovered) 2.dp else 1.dp), color = c.ink)
        Box(
            Modifier
                .zenQuiet()
                .layout { measurable, constraints ->
                    val p = measurable.measure(constraints.copy(minWidth = grip.roundToPx(), maxWidth = grip.roundToPx()))
                    layout(7.dp.roundToPx(), p.height) { p.place((7.dp.roundToPx() - p.width) / 2, 0) }
                }
                .fillMaxHeight()
                .hoverable(source)
                // A drag: the family cursor names the pane and reads its width as it moves.
                .cursor(CursorMode.DRAG, caption = name, value = "${kotlin.math.round(width).toInt()} px")
                .draggable(
                    // Widths are physical (at a scale of one), so a drag's dp is multiplied back by the scale.
                    rememberDraggableState { px -> onDrag(with(density) { px.toDp().value } * scale) },
                    Orientation.Horizontal,
                ),
        )
    }
}

/**
 * The history menu: the steps redo would put back, then the steps undo would take
 * back, newest first, each in words (`DeckHistory`). A click on a step goes to the
 * deck as it was just after it — undoing or redoing everything in between.
 */
fun historyMenu(
    state: DeckBuilderState,
    touch: Boolean = false,
    /** The deck's saved versions, oldest first (Phase G, G.8), and what putting one back does. */
    versions: List<DeckVersion> = emptyList(),
    onVersion: (Int, DeckVersion) -> Unit = { _, _ -> },
): List<MenuEntry> {
    val view = state.history()
    return buildList {
        // On the tablet the step a finger reaches for is the mistake, and says so (touch swarm, rec 22).
        if (touch && view.done.isNotEmpty()) add(MenuEntry("Undo: ${view.done[0]}") { state.travel(1) })
        if (view.undone.isNotEmpty()) {
            add(MenuEntry("Undone"))
            view.undone.take(HISTORY_SHOWN).forEachIndexed { i, text ->
                add(MenuEntry(text, hint = "Redo ${i + 1}") { state.travel(-(i + 1)) })
            }
        }
        add(MenuEntry("Done", separatorBefore = view.undone.isNotEmpty() || touch && view.done.isNotEmpty()))
        if (view.done.isEmpty()) add(MenuEntry("Nothing yet", enabled = false))
        view.done.take(HISTORY_SHOWN).forEachIndexed { i, text ->
            // The newest is the deck as it is: going back to it is going nowhere.
            add(MenuEntry(text, hint = if (i == 0) "Now" else "Undo $i", enabled = i > 0) { state.travel(i) })
        }
        if (view.done.size > HISTORY_SHOWN) add(MenuEntry("${view.done.size - HISTORY_SHOWN} earlier", enabled = false))
        // Saved versions (Phase G, G.8): each save that changed the cards, put back as one step of undo.
        val now = state.deckId?.let { DeckVersions.print(state.deck, state.index::byId.takeIf { state.index.cards.isNotEmpty() }) }
        val saved = DeckVersions.numbered(versions).reversed().take(VERSIONS_SHOWN)
        if (saved.size > 1 || saved.any { it.second.print != now }) {
            add(MenuEntry("Saved versions", separatorBefore = true))
            saved.forEach { (n, v) ->
                val day = IsoDate.of(Math.floorDiv(v.at, 86_400_000L))
                add(MenuEntry("v$n · $day", hint = if (v.print == now) "Now" else "Put back", enabled = v.print != now) { onVersion(n, v) })
            }
        }
    }
}

private const val VERSIONS_SHOWN = 6

private const val HISTORY_SHOWN = 14

/**
 * The web the deck on the builder belongs to (1.0.33: "when in a web, the user can
 * easily change decks in the web in the deck builder"): its name and the deck's place
 * in it, a list of its decks to jump to, and ‹ › — `Alt ←`/`Alt →` — one along. The
 * deck on the builder is saved as it goes.
 */
@Composable
private fun WebSwitch(
    web: DeckWeb,
    webs: Webs,
    state: DeckBuilderState,
    neue: NeueState,
    onStep: (Int) -> Unit,
    onOpen: (String) -> Unit,
) {
    val id = state.deckId ?: return
    var at by remember { mutableStateOf(Offset.Zero) }
    var names by remember(web.id) { mutableStateOf<Map<String, String>>(emptyMap()) }
    LaunchedEffect(web.deckIds, webs.revision, state.deckName) {
        names = webs.decks(web).associate { it.entry.id to it.entry.name }
    }
    val alone = web.entries.size < 2
    Tip("${web.name}: every deck of the web. ${kbd(DeskAction.WEB_PREVIOUS)} and ${kbd(DeskAction.WEB_NEXT)} step through them") {
        Box(Modifier.onGloballyPositioned { at = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
            Action(
                "${web.name.ifBlank { "Web" }} · ${web.position(id) ?: 1}/${web.entries.size}",
                {
                    neue.menu = MenuSpec(
                        at,
                        web.entries.map { entry ->
                            // The deck open is chosen (Medium), yours are said in words: no ★ or ✓ (NEUE-UI §3.3).
                            MenuEntry(
                                (names[entry.deckId] ?: "…") + if (entry.mine) " · yours" else "",
                                hint = "${web.position(entry.deckId)}",
                                chosen = entry.deckId == id,
                            ) { onOpen(entry.deckId) }
                        } + MenuEntry("Side this deck", hint = "Matchups", separatorBefore = true) {
                            webs.side(id)
                        } + MenuEntry("Open the web in Format") {
                            webs.selectedId = web.id
                            webs.sidingDeckId = null
                            neue.go(com.kaiharimoto.neue.Page.FORMAT)
                        },
                    )
                },
                opens = true,
            )
        }
    }
    Tip("Previous deck in the web", kbd = kbd(DeskAction.WEB_PREVIOUS)) {
        IconButton(Icons.ChevronLeft, { onStep(-1) }, enabled = !alone, size = 32.dp, label = "Previous deck", reason = "The only deck in the web")
    }
    Tip("Next deck in the web", kbd = kbd(DeskAction.WEB_NEXT)) {
        IconButton(Icons.ChevronRight, { onStep(1) }, enabled = !alone, size = 32.dp, label = "Next deck", reason = "The only deck in the web")
    }
}

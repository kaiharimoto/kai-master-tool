package com.kaiharimoto.neue.builder

import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuGrid
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.layout.heightIn
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.collectIsHotAsState
import androidx.compose.foundation.layout.imePadding
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.cursor.cursorPointer
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import kotlinx.coroutines.delay
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isSecondaryPressed
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.kit.onContextMenu
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.hand.LensOdds
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.MicroLink
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.animatedColor
import com.kaiharimoto.neue.kit.percent
import com.kaiharimoto.neue.theme.Mu

/** A figure's column in the Groups panel (`1st`, `2nd`): wide enough for `>99`. */
private val FIGURE: Dp = 32.dp

/** How wide the Groups panel is, beside the deck: declared to the fitter, which takes it off the cards. */
val GROUPS_PANEL: Dp = 288.dp

/**
 * The user's groups, down the right of the deck, each editable where it stands:
 * name, colour, count and opening rate, and Edit cards, reorder and Delete on the
 * row (1.0.15). Opened with the deck's pieces by the boxed **Groups** button (or
 * K): the Roles lens and this panel are one switch.
 *
 * While a group is being drawn up the panel becomes the draft: its name, its
 * colour, how many cards are in it, and Save. Clicks on the main deck add and
 * remove cards from it until then — the one modal gesture in the builder, as on
 * the tablet — and the panel is out for as long as it lasts.
 */
@OptIn(ExperimentalComposeUiApi::class, ExperimentalLayoutApi::class)
@Composable
fun GroupsPanel(
    state: DeckBuilderState,
    neue: NeueState,
    modifier: Modifier = Modifier,
    fillWidth: Boolean = false,
    /**
     * The side column's Groups part (kai's layout 2, LAYOUT.md §3): from the column's top, on its own edge, `Hide` at the
     * questions' line end ([onHide]), and Share of the deck and the palettes in `More…` at the end of `New group…`.
     */
    column: Boolean = false,
    onHide: (() -> Unit)? = null,
) {
    val c = Mu.colors
    // Centred down the column (kai, 1.0.16): the column is taller than its groups, and
    // their top edge under the window's bar is where a reach for a row brought the bar
    // out instead. A list taller than the column still starts at the top and scrolls.
    // Where the panel is, for the window's watcher: a press anywhere else folds the palettes.
    androidx.compose.runtime.DisposableEffect(Unit) {
        onDispose {
            neue.groupsPanel = null
            neue.groupPalettesOpen = false
        }
    }
    BoxWithConstraints(
        modifier
            // On a phone (v1.3.5) the panel is the dock's second tab, the width of the window.
            .let { if (fillWidth || column) it.fillMaxWidth() else it.width(GROUPS_PANEL) }
            .let { if (column) it else it.fillMaxHeight() }
            .onGloballyPositioned { neue.groupsPanel = it.boundsInWindow() }
            // A group's name being typed stays above the soft keyboard (touch swarm, rec 10).
            .imePadding(),
    ) {
    Column(
        Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .let { if (column) it else it.heightIn(min = maxHeight).padding(start = NuGrid.gutter, end = NuGrid.gutter, top = NuGrid.margin, bottom = NuGrid.margin) },
        verticalArrangement = Arrangement.spacedBy(if (column) 0.dp else NuGrid.unit * 2, if (column) Alignment.Top else Alignment.CenterVertically),
    ) {
        val draft = state.groupDraft
        if (draft != null) {
            Label(if (draft.isNew) "New group" else "Edit group")
            MuInput(
                value = draft.name,
                onValueChange = state::setDraftName,
                placeholder = "Name it",
                dense = true,
                onFocusChange = state::onTextFieldFocusChanged,
                onSubmit = state::saveGroupDraft,
                modifier = Modifier.fillMaxWidth(),
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                GroupMarkers.hues.forEachIndexed { i, hue ->
                    Box(
                        Modifier
                            .size(20.dp)
                            .background(hue)
                            .border(if (draft.color == i) 2.dp else 0.dp, if (draft.color == i) c.ink else Color.Transparent)
                            .cursorPointer(caption = "Pick")
                            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { state.setDraftColor(i) },
                    )
                }
            }
            Words(if (draft.selection.size == 1) "1 card" else "${draft.selection.size} cards")
            Words("Click cards in the deck — main, extra or side — to add or remove them", quiet = true)
            // Save is the one press, last on its line (NEUE-UI §6.2).
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                if (!draft.isNew) {
                    Tip("Delete the group. Its cards stay in the deck") { Action("Delete group", state::deleteDraftGroup) }
                }
                Box(Modifier.weight(1f))
                Action("Cancel", state::cancelGroupDraft)
                Action("Save group", state::saveGroupDraft, primary = true)
            }
            return@Column
        }

        // The groups themselves, each editable where it stands (kai, 1.0.15: "editing the
        // groups should be more accessible because that's what the roles tab is primarily
        // for"): its name is a field, its colour six swatches, and Edit cards, the arrows
        // and Delete are on the row. The drawer that used to hold all this is gone.
        val groups = state.groups.ordered()
        val keying = state.keying(DeckSection.MAIN)
        // Going first and going second, labelled (Phase G: ">99 %" alone did not say which hand it was).
        val odds = LensOdds.atLeastOne(keying, state.deck.main.size)
        val odds2 = LensOdds.atLeastOne(keying, state.deck.main.size, LensOdds.DEFAULT_HAND + 1)
        // Which set these are, once the deck has more than one (2026-10); on a phone, whose deck
        // row has no room for it, the sets button itself.
        // The deck's questions first (Phase G, G.3): what the groups are for.
        QuestionsStrip(state, neue, trailing = onHide?.let { hide ->
            {
                Tip("Hide the column", kbd = DeskShortcuts.chordFor(DeskAction.TOGGLE_INSPECTOR)?.let(DeskShortcuts::kbd)) {
                    Action("Hide", hide, Modifier.padding(start = NuGrid.unit * 2), caption = "Hide the column")
                }
            }
        })
        if (column) Space(height = NuGrid.line)
        if (neue.phone) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Label("Groups")
                GroupSetButton(state, neue, nameWidth = 160.dp)
            }
        } else {
            // The head over the groups' figures (board `01-builder`): `Groups  1st 2nd`, each figure in its own column.
            Row(Modifier.padding(top = NuGrid.unit * 3), verticalAlignment = Alignment.CenterVertically) {
                Label(if (state.groupSets.isPlain) "Groups" else "Groups · ${state.groupSets.current.name}", Modifier.weight(1f))
                if (groups.isNotEmpty()) {
                    Label("1st", Modifier.width(FIGURE), quiet = true, align = TextAlign.End)
                    Label("2nd", Modifier.width(FIGURE), quiet = true, align = TextAlign.End)
                }
            }
        }
        if (groups.isEmpty()) {
            Words("No groups yet. Press N, or hold a card in the deck and choose New group from this card.", quiet = true)
        }
        // In the side column the actions stand under the chosen group alone (LAYOUT.md §3): the one isolated, else the
        // selected card's; every group's row still has them on its right-click and hold menu.
        val chosenKey = if (!column) null else state.isolatedKey ?: neue.selection?.card?.let { state.groups.groupOf(it.id) }
        groups.forEachIndexed { i, group ->
            GroupRow(
                actions = !column || group.id == chosenKey,
                lined = column && !neue.touchFirst,
                state = state,
                neue = neue,
                group = group,
                // Every section's cards: a group may hold extra- and side-deck cards (1.0.17).
                count = DeckSection.entries.sumOf { state.groups.countIn(state.deck[it], group.id) },
                odds = odds[group.id],
                odds2 = odds2[group.id],
                first = i == 0,
                last = i == groups.lastIndex,
                index = i,
            )
        }
        // A button, not a link (kai, 1.0.16): making a group is what this column is for. In the side column `More…` stands at
        // the line's end, Groups' own menu: Share of the deck and the palettes (LAYOUT.md §3).
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Tip("Name a group, then click its cards in the main deck", kbd = "N") {
                Action("New group", { state.startGroupDraft() }, opens = true)
            }
            if (column) {
                Box(Modifier.weight(1f))
                var moreAt by remember { mutableStateOf(androidx.compose.ui.geometry.Offset.Zero) }
                Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft }) {
                    Action("More", { neue.menu = MenuSpec(moreAt, groupsMore(neue, moreAt)) }, opens = true, caption = "Share of the deck, the palettes")
                }
            }
        }
        if (!column) {
            if (groups.isNotEmpty()) Words(DeskWords.groupsHelp(LocalTouchFirst.current), quiet = true)
            GroupSlides(state, neue, Modifier.padding(top = NuGrid.margin))
            PalettePicker(neue, Modifier.padding(top = NuGrid.unit * 2))
        }
    }
}
}

/** Groups' own menu in the side column (LAYOUT.md §3): Share of the deck…, and the seven palettes, the one in use chosen. */
private fun groupsMore(neue: NeueState, at: androidx.compose.ui.geometry.Offset): List<MenuEntry> = buildList {
    add(MenuEntry("Share of the deck", hint = "Each group's count and share") { neue.sharesAt = at })
    add(MenuEntry("Palette: ${GroupMarkers.byId(neue.prefs.groupPalette).name}", separatorBefore = true))
    GroupMarkers.palettes.forEach { palette ->
        add(MenuEntry(palette.name, chosen = neue.prefs.groupPalette == palette.id) { neue.update { it.copy(groupPalette = palette.id) } })
    }
}

/** One group, editable where it stands. */
@OptIn(ExperimentalComposeUiApi::class, ExperimentalLayoutApi::class)
@Composable
private fun GroupRow(
    state: DeckBuilderState,
    neue: NeueState,
    group: DeckGroup,
    count: Int,
    odds: Double?,
    odds2: Double?,
    first: Boolean,
    last: Boolean,
    index: Int,
    /** Its `Edit cards  ↑ ↓  Delete` line under it: every group beside the deck, the chosen one alone in the side column. */
    actions: Boolean = true,
    /** On lines of 24 (the side column on the desk, LAYOUT.md §3), not 32. */
    lined: Boolean = false,
) {
    val c = Mu.colors
    val isolated = state.isolatedKey == group.id
    val source = remember(group.id) { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    var at by remember(group.id) { mutableStateOf(Offset.Zero) }
    // The swatches stay out while the pointer is on the square or on them, and a
    // moment after, so crossing the gap between the two does not put them away.
    val squareSource = remember(group.id) { MutableInteractionSource() }
    val swatchSource = remember(group.id) { MutableInteractionSource() }
    val onSquare by squareSource.collectIsHoveredAsState()
    val onSwatches by swatchSource.collectIsHoveredAsState()
    var lingering by remember(group.id) { mutableStateOf(false) }
    LaunchedEffect(onSquare, onSwatches) {
        if (onSquare || onSwatches) lingering = true else { delay(450); lingering = false }
    }
    // A finger cannot hover: on a touch screen a tap on the square brings the colours
    // out (and a second puts them away); isolating is on the row's held-finger menu.
    var tapped by remember(group.id) { mutableStateOf(false) }
    val swatchesOut = onSquare || onSwatches || lingering || tapped
    // A finger's sizes (touch swarm, rec 19): a 32dp square, 32dp swatches on a line of
    // their own, 40dp arrows 8dp apart, and Delete only on the row's hold menu.
    val touch = neue.touchFirst
    val square = if (touch) TouchMetrics.CHIP.dp else 16.dp
    // No box round a group (NEUE-UI §6.13): its name, its figures in their columns, and its actions under it. Seen alone,
    // its name is in Medium.
    Column(
        Modifier
            .fillMaxWidth()
            .onGloballyPositioned { at = it.positionInWindow() }
            .hoverable(source)
            // Right-click, or a finger held on the row (1.3.0).
            .onContextMenu { local ->
                run {
                    neue.menu = MenuSpec(
                        at + local,
                        listOf(
                            MenuEntry("Edit cards in “${group.name}”") { state.editGroup(group) },
                            MenuEntry(if (isolated) "Show every group" else "See it alone") { state.toggleIsolation(group.id) },
                            // More cards for its role (Phase G, G.7): searched by the group's own cards; it never assigns.
                            MenuEntry("More like these") {
                                val members = (state.deck.main + state.deck.extra + state.deck.side).filter { state.groups.groupOf(it) == group.id }
                                    .mapNotNull(state.index::byId).distinctBy { it.id }
                                neue.showLike(state, members, "Like ${group.name}")
                            },
                            MenuEntry("Delete group", danger = true, separatorBefore = true) { com.kaiharimoto.neue.shell.deleteGroup(state, group.id) },
                        ),
                    )
                }
            }
            .padding(vertical = if (lined) 0.dp else NuGrid.unit),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            // The colour square isolates on a click, and on a hover brings out the six
            // colours to choose from (kai, 1.0.18: all six on every row all the time was
            // a distraction). No tip over it: a tip is a window of its own, and moving
            // onto it would count as leaving the square.
            Box(
                Modifier
                    .size(square)
                    .background(GroupMarkers.hue(group.color))
                    .hoverable(squareSource)
                    .cursorPointer(caption = if (isolated) "Show all" else "Isolate")
                    .muClickable(interactionSource = squareSource) {
                        if (neue.touchFirst) tapped = !tapped else state.toggleIsolation(group.id)
                    },
            )
            // Renamed where it stands: written once on Enter or on leaving the field,
            // so a name is one step of undo rather than one per letter.
            var text by remember(group.id, group.name) { mutableStateOf(group.name) }
            fun commit() {
                val name = text.trim()
                if (name.isNotEmpty() && name != group.name) state.updateGroups { it.upsert(group.copy(name = name)) }
                if (name.isEmpty()) text = group.name
            }
            MuInput(
                value = text,
                onValueChange = { text = it },
                placeholder = "Name it",
                dense = true,
                onFocusChange = { focused ->
                    state.onTextFieldFocusChanged(focused)
                    if (!focused) commit()
                },
                onSubmit = ::commit,
                modifier = Modifier.weight(1f),
            )
            Words(count.toString(), quiet = true, maxLines = 1)
            // At least one going first, and going second: each under its head.
            Words(odds?.let(::pctBare).orEmpty(), Modifier.width(FIGURE), medium = isolated, maxLines = 1, align = TextAlign.End)
            Words(odds2?.let(::pctBare).orEmpty(), Modifier.width(FIGURE), medium = isolated, maxLines = 1, align = TextAlign.End)
        }
        val swatches: @Composable () -> Unit = {
            Row(Modifier.hoverable(swatchSource), horizontalArrangement = Arrangement.spacedBy(if (touch) 8.dp else 3.dp)) {
                GroupMarkers.hues.forEachIndexed { h, hue ->
                    Box(
                        Modifier
                            .size(if (touch) TouchMetrics.CHIP.dp else 14.dp)
                            .background(hue)
                            .border(if (group.color == h) 2.dp else 0.dp, if (group.color == h) c.ink else Color.Transparent)
                            .cursorPointer(caption = "Colour")
                            .muClickable {
                                state.updateGroups { it.upsert(group.copy(color = h)) }
                                tapped = false
                            },
                    )
                }
            }
        }
        if (touch && swatchesOut) swatches()
        // Its actions under its name, as words (board `01-builder`: `Edit cards  ↑ ↓  Delete`), from the name's edge.
        if (actions) Row(Modifier.padding(start = square + NuGrid.unit * 2), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (touch) NuGrid.unit * 2 else 0.dp)) {
            if (!touch && swatchesOut) swatches() else {
                Action("Edit cards", { state.editGroup(group) })
                Glyph("↑", { state.updateGroups { it.reorder(group.id, index - 1) } }, label = "Move up", enabled = !first, reason = "Already first")
                Glyph("↓", { state.updateGroups { it.reorder(group.id, index + 1) } }, label = "Move down", enabled = !last, reason = "Already last")
                // Beside Move down a thumb could delete a group: on a tablet it is on the hold menu only.
                if (!touch) Action("Delete", { com.kaiharimoto.neue.shell.deleteGroup(state, group.id) })
            }
        }
    }
}

/**
 * The groups' palette (kai, 1.0.17: "more choices in color palettes with the
 * empty space we have in the groups column"): every palette as a row of its six
 * colours under its name, the one in use ruled in ink. Choosing one recolours
 * every group at once and changes nothing in the deck (`GroupMarkers.palettes`).
 */
@Composable
private fun PalettePicker(neue: NeueState, modifier: Modifier = Modifier) {
    val c = Mu.colors
    // Folded to the one in use (kai, 1.0.18): the others come out on a click, and stay
    // out while one is tried after another (1.0.24) — kai: "the user is most likely going
    // to choose between the palettes to their liking". A press off the Groups panel, Esc,
    // or the header again folds them (`NeueState.groupPalettesOpen`).
    val open = neue.groupPalettesOpen
    // A draft takes the picker's place: it comes back folded.
    androidx.compose.runtime.DisposableEffect(Unit) { onDispose { neue.groupPalettesOpen = false } }
    val current = GroupMarkers.byId(neue.prefs.groupPalette)
    // Board `01-builder`: `Palette  Prism…` and its six colours, no box; open, each palette is a line of its name and its
    // colours, the one in use in Medium.
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(0.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label("Palette")
            Action(current.name, { neue.groupPalettesOpen = !open }, opens = !open, caption = if (open) "Fold" else "Palettes")
            Box(Modifier.weight(1f))
            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) { current.colors.forEach { Box(Modifier.size(10.dp).background(it)) } }
        }
        if (open) GroupMarkers.palettes.forEach { palette ->
            val chosen = neue.prefs.groupPalette == palette.id
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = NuGrid.line)
                    .cursorPointer(caption = if (chosen) "In use" else "Use", showsWords = true)
                    .muClickable { neue.update { it.copy(groupPalette = palette.id) } },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
            ) {
                Words(palette.name, Modifier.weight(1f), medium = chosen, quiet = !chosen, maxLines = 1)
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    palette.colors.forEach { Box(Modifier.size(10.dp).background(it)) }
                }
            }
        }
    }
}

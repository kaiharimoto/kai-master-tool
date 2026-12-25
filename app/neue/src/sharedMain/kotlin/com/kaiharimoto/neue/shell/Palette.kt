package com.kaiharimoto.neue.shell

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.widthIn
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.duel.text.CommandHelp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskMenuBar
import com.kaiharimoto.mastertool.core.input.DeskMouse
import com.kaiharimoto.mastertool.core.input.DeskScope
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.DeskTouch
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.mastertool.core.input.DuelMouse
import com.kaiharimoto.mastertool.core.input.DuelTarget
import com.kaiharimoto.mastertool.core.input.DuelTouch
import com.kaiharimoto.mastertool.core.input.MapperMouse
import com.kaiharimoto.mastertool.core.input.MapperTarget
import com.kaiharimoto.mastertool.core.input.MapperTouch
import com.kaiharimoto.mastertool.core.input.MouseTarget
import com.kaiharimoto.mastertool.core.input.PresentMouse
import com.kaiharimoto.mastertool.core.input.PresentTarget
import com.kaiharimoto.mastertool.core.input.PresentTouch
import com.kaiharimoto.mastertool.core.input.ShootoutMouse
import com.kaiharimoto.mastertool.core.input.ShootoutTarget
import com.kaiharimoto.mastertool.core.input.ShootoutTouch
import com.kaiharimoto.mastertool.core.input.TouchGesture
import com.kaiharimoto.mastertool.core.layout.FollowScroll
import com.kaiharimoto.mastertool.core.text.Words
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** One row of the palette: its group, its label, a hint (usually a shortcut), and what it does. */
data class Command(
    val group: String,
    val label: String,
    val hint: String? = null,
    /** Shift + Enter, where it means something (add a card to the side deck). */
    val alt: (() -> Unit)? = null,
    /** What else the row answers to, beyond its label and group ("banlist" finds Legality). */
    val words: List<String> = emptyList(),
    val run: () -> Unit,
)

/**
 * The command palette (§6, board `11-palette`): `Ctrl K`, a field on the veil, and every command and
 * card in one list. Groups in the family's order — Go, then this object's
 * actions, then App, then search results.
 */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun CommandPalette(commands: (String) -> List<Command>, onDismiss: () -> Unit) {
    val c = Nu.colors
    var query by remember { mutableStateOf("") }
    var highlighted by remember { mutableStateOf(0) }
    val focus = remember { FocusRequester() }
    // A card search over the whole pool is too much for the frame thread on every key (1.0.92): from two letters on,
    // the list settles 130 ms after the last key, worked out off it, as the pool's does; shorter queries (commands
    // only) answer at once, and Enter on a list not yet settled works out the current one first.
    var settled by remember { mutableStateOf("" to emptyList<Command>()) }
    val quick = query.trim().length < 2
    val instant = remember(query) { if (quick) commands(query) else null }
    LaunchedEffect(query) {
        if (!quick) {
            delay(130)
            val made = withContext(Dispatchers.Default) { commands(query) }
            settled = query to made
        }
    }
    val rows = instant ?: settled.second
    fun current(): List<Command> = instant ?: if (settled.first == query) settled.second else commands(query).also { settled = query to it }
    val list = rememberLazyListState()
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    // The list follows the keys' highlight only (kai, 1.0.24): the pointer's is under it
    // already, and once a wheel, a touchpad, a finger or the scrollbar has moved the
    // list, it is the hand's until the palette closes (`FollowScroll`).
    val follow = remember { FollowScroll() }
    var keyed by remember { mutableStateOf(0) }
    LaunchedEffect(keyed) {
        if (keyed > 0 && rows.isNotEmpty() && follow.follows(byKeys = true)) list.animateScrollToItem((highlighted - 3).coerceAtLeast(0))
    }
    // A new query is a new list: it starts at its top, where its first row is highlighted.
    LaunchedEffect(query) { if (list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset > 0) list.scrollToItem(0) }
    fun step(by: Int) {
        if (rows.isEmpty()) return
        highlighted = (highlighted + by + rows.size) % rows.size
        keyed++
    }

    fun run(row: Command, shift: Boolean) {
        onDismiss()
        if (shift && row.alt != null) row.alt.invoke() else row.run()
    }

    // Board `11-palette` (NEUE-UI §6.9): the palette stands on the veil itself, no box — the field, then the commands
    // a line below, each group named once in Label, the keys' row marked by the small triangle, keys in quiet Label.
    val touch = LocalTouchFirst.current
    val line = if (touch) 48.dp else NuGrid.line
    Box(
        Modifier.fillMaxSize().recede()
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = onDismiss)
            .imePadding(),
    ) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            Column(
                Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = maxHeight * 0.15f)
                    .width(minOf(640.dp, maxWidth * 0.9f))
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {},
            ) {
                // The group column is as wide as the longest group showing, so none is cut ("SHOO…", finding 11).
                val fonts = LocalNuFonts.current
                val label = NuType.label(fonts)
                val widest = rows.map { it.group }.distinct().maxOfOrNull { NuType.widthOf(it, label) } ?: 0.dp
                val groupWidth = (widest + 2.dp).coerceIn(48.dp, 120.dp)
                Row(
                    Modifier.fillMaxWidth().heightIn(min = line),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
                ) {
                    Box(Modifier.weight(1f)) {
                        if (query.isEmpty()) Words("Type a command or a card name", quiet = true, maxLines = 1)
                        BasicTextField(
                            value = query,
                            onValueChange = { query = it; highlighted = 0 },
                            singleLine = true,
                            textStyle = NuType.text(fonts).copy(color = c.ink),
                            cursorBrush = SolidColor(c.ink),
                            // The palette is a command line: the soft keyboard's key reads Go and runs
                            // the highlighted row, as a hardware Enter does (touch swarm, rec 9).
                            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = androidx.compose.ui.text.input.ImeAction.Go),
                            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onGo = { current().getOrNull(highlighted)?.let { run(it, false) } }),
                            modifier = Modifier
                                .fillMaxWidth()
                                .cursor(CursorMode.TEXT, fontSize = 14.sp, focused = true)
                                .focusRequester(focus)
                                .reportsTextFocus()
                                .onPreviewKeyEvent { e ->
                                    if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                                    when (e.key) {
                                        Key.DirectionDown -> { step(1); true }
                                        Key.DirectionUp -> { step(-1); true }
                                        Key.Enter, Key.NumPadEnter -> { current().getOrNull(highlighted)?.let { run(it, e.isShiftPressed) }; true }
                                        Key.Escape -> { onDismiss(); true }
                                        else -> false
                                    }
                                },
                        )
                    }
                    Keys("Esc", always = true)
                }
                Space(height = NuGrid.line)
                if (rows.isEmpty()) {
                    Words("No matches.", quiet = true)
                } else {
                    Box(
                        Modifier
                            .heightIn(max = 480.dp)
                            // Watched on the way down, consuming nothing: a wheel or a touchpad over
                            // the list, or a press dragged across it (a finger, the scrollbar's thumb).
                            .pointerInput(follow) {
                                awaitPointerEventScope {
                                    var pressedAt: Offset? = null
                                    while (true) {
                                        val event = awaitPointerEvent(PointerEventPass.Initial)
                                        val change = event.changes.firstOrNull() ?: continue
                                        when (event.type) {
                                            PointerEventType.Scroll -> follow.scrolledByHand()
                                            PointerEventType.Press -> pressedAt = change.position
                                            PointerEventType.Release -> pressedAt = null
                                            PointerEventType.Move -> {
                                                val from = pressedAt
                                                if (from != null && change.pressed && (change.position - from).getDistance() > viewConfiguration.touchSlop) {
                                                    follow.scrolledByHand()
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                    ) {
                        LazyColumn(state = list) {
                            itemsIndexed(rows) { i, row ->
                                val on = i == highlighted
                                val first = i == 0 || rows[i - 1].group != row.group
                                // A blank line before each group but the first: the groups are told apart by space.
                                if (first && i > 0) Space(height = NuGrid.line)
                                Row(
                                    Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = line)
                                        .onPointer(PointerEventType.Enter) { highlighted = i }
                                        .cursorPointer(caption = if (row.group == "Cards") "Add" else "Run", showsWords = true)
                                        .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) { run(row, false) },
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
                                ) {
                                    Box(Modifier.width(groupWidth)) { if (first) Label(row.group, maxLines = 1) }
                                    FocusMark(on)
                                    Words(row.label, Modifier.weight(1f), maxLines = 1)
                                    if (row.hint != null) Label(row.hint, quiet = true)
                                }
                            }
                        }
                        ScrollbarFor(list)
                    }
                }
            }
        }
    }
}

/** The keyboard, rendered from the table — so it cannot list a key that does nothing. */
@Composable
fun HelpDialog(onDismiss: () -> Unit) {
    val c = Nu.colors
    val touch = LocalTouchFirst.current
    val keyboard = LocalHardwareKeyboard.current
    // On a tablet (touch swarm, rec 20) the finger's table leads, and the keyboard's is
    // there only when a keyboard is: the dialog is "Fingers", and tells what it is.
    val title = if (touch) "Fingers" else "Keyboard and mouse"
    val description = if (touch) {
        "What a finger does to a card, and the rest of the tablet's gestures." + if (keyboard) " A keyboard's shortcuts are below." else ""
    } else {
        "Every shortcut in Neue Master Tool, and what the mouse does to a card. The palette, ${DeskShortcuts.chordFor(DeskAction.PALETTE)?.let(DeskShortcuts::kbd)}, reaches every shortcut by name."
    }
    NuDialog(title, onDismiss, width = 896.dp, description = description, scrolls = false) {
        val scroll = androidx.compose.foundation.rememberScrollState()
        Box(Modifier.heightIn(max = 520.dp)) {
        Column(Modifier.padding(end = 12.dp).verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(24.dp)) {
            if (touch) {
                GestureTable(touch = true)
                Words(DeskWords.TOUCH_FOOTER, quiet = true)
            }
            if (!touch || keyboard) KeyTable()
            PresentGestureTable(touch)
            DuelGestureTable(touch)
            ShootoutGestureTable(touch)
            MapperGestureTable(touch)
            CommandModeTable()
            if (!touch) {
                GestureTable(touch = false)
                Words("The index folds away: move to the left edge of the window to bring it out. F11 is immersive mode, where the top and bottom bars fold away too.", quiet = true)
            }
        }
        ScrollbarFor(scroll)
        }
    }
}

/** The least a column of the help is, and the room between two. */
private val HELP_COLUMN = 230.dp
private val HELP_APART = 40.dp

/**
 * The help's columns: as many side by side as fit, [most] at the most, and [of] shared between them in order. Three stood side by
 * side on a phone too, 80 dp each, and said "U" for Undo (B535). [column] is told half of its column, the most a gesture may take.
 */
@Composable
private fun <T> HelpColumns(of: List<T>, most: Int, between: Dp = 0.dp, column: @Composable (T, Dp) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val beside = ((maxWidth + HELP_APART) / (HELP_COLUMN * LocalDensity.current.fontScale + HELP_APART)).toInt().coerceIn(1, most)
        val half = ((maxWidth + HELP_APART) / beside - HELP_APART) / 2
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(HELP_APART)) {
            of.chunked((of.size + beside - 1) / beside).forEach { some ->
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(between)) {
                    some.forEach { Column { column(it, half) } }
                }
            }
        }
    }
}

/** What something does, whole, and the keys or the gesture that does it. */
@Composable
private fun HelpRow(words: String, does: String, half: Dp, always: Boolean = false) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Words(words, Modifier.weight(1f))
        if (always || LocalHardwareKeyboard.current) Label(does, Modifier.widthIn(max = half), quiet = true, maxLines = Int.MAX_VALUE)
    }
}

@Composable
private fun HelpHeading(words: String) =
    Label(words, Modifier.padding(top = NuGrid.unit * 3, bottom = NuGrid.unit), maxLines = Int.MAX_VALUE)

/** The keyboard, from its own table: every scope, in two columns where they fit. */
@Composable
private fun KeyTable() {
    HelpColumns(DeskScope.entries, most = 2, between = 24.dp) { scope, half ->
        Label(scope.heading, Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        DeskShortcuts.all.filter { it.scope == scope && (it.action !in DeskAction.AI || DeskMenuBar.aiShown) }.distinctBy { it.action to it.description }.forEach { row ->
            HelpRow(
                if (row.action == DeskAction.AI_PANEL) "${DeskMenuBar.aiName}: open or close" else Words.named(row.description, DeskMenuBar.aiName),
                DeskShortcuts.kbd(row.chord),
                half,
            )
        }
    }
}

/** The duel's gestures (1.0.74), from its own tables: what a press means on the duel table. */
@Composable
private fun DuelGestureTable(touch: Boolean) {
    val rows = if (touch) DuelTouch.all else DuelMouse.all
    Column {
        Label("Duel: the table", Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        HelpColumns(DuelTarget.entries, most = (DuelTarget.entries.size + 2) / 3) { target, half ->
            val mine = rows.filter { it.target == target }
            HelpHeading(target.heading)
            mine.forEach { row -> HelpRow(Words.named(row.description, DeskMenuBar.aiName), row.gesture, half, always = true) }
        }
    }
}

/**
 * Command mode (1.0.87): the duel played by typing and by voice — the coordinates, the verb letters, lines to type,
 * phrases to say and the Spotlight's keys, all read from the tables the Line itself reads (`CommandHelp`).
 */
@Composable
private fun CommandModeTable() {
    val help = CommandHelp
    @Composable
    fun Rows(title: String, rows: List<CommandHelp.Row>, half: Dp, mono: Boolean = true) {
        HelpHeading(title)
        rows.forEach { row ->
            Row(
                Modifier.fillMaxWidth().padding(vertical = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val left = Modifier.widthIn(max = half)
                if (mono) Label(row.left, left, maxLines = Int.MAX_VALUE) else Words(row.left, left)
                Words(row.right, Modifier.weight(1f))
            }
        }
    }
    Column {
        Label("Duel: command mode", Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        Words("Type a move, or hold M and say it: the Spotlight shows what it will do, and Enter makes it. Places are coordinates from your side of the table, as a chessboard's squares are.", quiet = true)
        HelpColumns(listOf(true, false), most = 2) { written, half ->
            if (written) {
                Rows("The coordinates", help.notation, half)
                Rows("Verb letters, before a coordinate", help.letters, half)
                Rows("Opening the box", help.opening.map { CommandHelp.Row(DeskShortcuts.kbd(it.chord), it.description) }, half)
                Rows("In the box", help.keys, half)
            } else {
                Rows("Lines to type", help.examples, half)
                Rows("Hold M and say", help.spoken, half, mono = false)
            }
        }
    }
}

/** Shootout's gestures (1.1.2), from its own tables: answering a hand, choosing one of two, reading a card. */
@Composable
private fun ShootoutGestureTable(touch: Boolean) {
    val rows = if (touch) ShootoutTouch.all else ShootoutMouse.all
    Column {
        Label("Shootout: judging hands", Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        HelpColumns(ShootoutTarget.entries, most = (ShootoutTarget.entries.size + 2) / 3) { target, half ->
            val mine = rows.filter { it.target == target }
            if (mine.isNotEmpty()) HelpHeading(target.heading)
            mine.forEach { row -> HelpRow(Words.named(row.description, DeskMenuBar.aiName), row.gesture, half, always = true) }
        }
    }
}

/** Gameplay Mapper's gestures (Phase M), from its own tables: a board read and replayed, a weight dragged, a card's rule. */
@Composable
private fun MapperGestureTable(touch: Boolean) {
    val rows = if (touch) MapperTouch.all else MapperMouse.all
    Column {
        Label("Gameplay Mapper: the board library", Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        HelpColumns(MapperTarget.entries, most = (MapperTarget.entries.size + 2) / 3) { target, half ->
            val mine = rows.filter { it.target == target }
            if (mine.isNotEmpty()) HelpHeading(target.heading)
            mine.forEach { row -> HelpRow(row.description, row.gesture, half, always = true) }
        }
    }
}

/** Present's gestures (1.0.70), from its own tables: what a press means on a slide and while presenting. */
@Composable
private fun PresentGestureTable(touch: Boolean) {
    val rows = if (touch) PresentTouch.all else PresentMouse.all
    Column {
        Label("Present: making and showing slides", Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        HelpColumns(PresentTarget.entries, most = (PresentTarget.entries.size + 2) / 3) { target, half ->
            val mine = rows.filter { it.target == target }
            HelpHeading(target.heading)
            mine.forEach { row -> HelpRow(Words.named(row.description, DeskMenuBar.aiName), row.gesture, half, always = true) }
        }
    }
}

/** A card's two places side by side, from the finger's table or the mouse's, and on a touch screen the window's own. */
@Composable
private fun GestureTable(touch: Boolean) {
    val upright = LocalPhone.current && LocalWindowInfo.current.containerSize.let { it.height > it.width }
    val places = MouseTarget.entries.map { target ->
        target.heading to if (touch) {
            // Upright on a phone the deck is above the pool, and the pool's drag is a hold then up (the red team, 2026-10).
            DeskTouch.all.filter { it.target == target }.map { b ->
                val words = if (b.target == MouseTarget.POOL && b.gesture == TouchGesture.DRAG) DeskWords.poolDrag(upright) else b.description
                words to b.gesture.label
            }
        } else {
            DeskMouse.all.filter { it.target == target }.map { it.description to it.gesture.label }
        }
    }
    // The window's own: two fingers undo, three redo (touch swarm, rec 22).
    val window = if (touch) listOf("Anywhere" to DeskTouch.window.map { it.description to it.gesture.label }) else emptyList()
    val all = places + window
    HelpColumns(all, most = all.size, between = 24.dp) { (heading, rows), half ->
        Label(heading, Modifier.padding(bottom = NuGrid.unit * 2), maxLines = Int.MAX_VALUE)
        rows.forEach { (words, gesture) -> HelpRow(Words.named(words, DeskMenuBar.aiName), gesture, half, always = true) }
    }
}

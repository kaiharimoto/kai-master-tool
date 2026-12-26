package com.kaiharimoto.neue.kit

import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf

/*
 * Neue UI's kit (`docs/neue-ui/NEUE-UI.md` §6, §14): words where Master UI drew boxes. Nothing here draws a box, a line, a
 * fill or an icon, and nothing changes by itself: a state is a word's weight (Medium for "this one") or its tone (quiet for
 * off, not chosen, disabled), set at once — so a hovered or chosen control costs one frame, never a fade's eight.
 *
 * A control's hit area is its line: at least a line (24) high and its words plus a unit either side on the desk, 48 to a
 * finger. What a press would do is the cursor's caption (§8), so a word does not change under the pointer.
 */

/** A line on the desk, two to a finger (§2). */
@Composable
internal fun lineHeight(): Dp = if (LocalTouchFirst.current) TOUCH_LINE else NuGrid.line

private val TOUCH_LINE = 48.dp

/** Either side of a control's words: two units on the desk, so two words side by side stand a gutter apart. */
internal val WORD_PAD = 8.dp

/**
 * A word control that starts a line under a Label or beside a field (a form: a dialog's body, Settings): its words flush with
 * the edge the Label and the field stand on (NEUE-UI §6.11, board `04-dialog`), where its own [WORD_PAD] put them 8 dp in.
 * It is laid out [WORD_PAD] narrower and placed [WORD_PAD] to the start, so its hit area reaches past the column's edge
 * rather than the words standing in from it, and a row of controls after it keeps its gaps. Only the line's first control
 * takes it; on a field, which has no inset of its own, it would push the text out of the column.
 */
fun Modifier.flushStart(): Modifier = layout { measurable, constraints ->
    val pad = WORD_PAD.roundToPx()
    val wider = if (constraints.hasBoundedWidth) constraints.copy(maxWidth = constraints.maxWidth + pad) else constraints
    val placeable = measurable.measure(wider)
    layout(maxOf(0, placeable.width - pad), placeable.height) { placeable.place(-pad, 0) }
}

// ---------------------------------------------------------------------------------------------------------------- words

/** Text (14/20): everything read. [medium] is "this one"; [quiet] is off, not chosen, a placeholder, help. */
@Composable
fun Words(
    text: String,
    modifier: Modifier = Modifier,
    medium: Boolean = false,
    quiet: Boolean = false,
    maxLines: Int = Int.MAX_VALUE,
    align: TextAlign? = null,
) {
    val f = LocalNuFonts.current
    val c = Nu.colors
    NuText(text, modifier, if (medium) NuType.textMedium(f) else NuType.text(f), if (quiet) c.quiet else c.ink, maxLines, align)
}

/** Label (12/16 Medium): what names — a field, a column's head, a section, a key, a count over a list. Never capitals. */
@Composable
fun Label(text: String, modifier: Modifier = Modifier, quiet: Boolean = false, maxLines: Int = 1, align: TextAlign? = null) {
    val c = Nu.colors
    NuText(text, modifier, NuType.label(LocalNuFonts.current), if (quiet) c.quiet else c.ink, maxLines, align)
}

/** Title (20/28): a page's subject, a dialog's title, one figure. */
@Composable
fun Title(text: String, modifier: Modifier = Modifier, maxLines: Int = 1, quiet: Boolean = false) {
    val c = Nu.colors
    NuText(text, modifier, NuType.title(LocalNuFonts.current), if (quiet) c.quiet else c.ink, maxLines)
}

/** A figure with what it is: its label above (quiet), its value in Text, or in Title when it is the one figure ([big]). */
@Composable
fun Figure(label: String, value: String, modifier: Modifier = Modifier, big: Boolean = false) {
    Column(modifier) {
        Label(label, quiet = true)
        if (big) Title(value) else Words(value, maxLines = 1)
    }
}

/** A key's name beside the action it presses, in Label quiet (§6.18): `Ctrl K`. Drawn only while a keyboard is there. */
@Composable
fun Keys(text: String, modifier: Modifier = Modifier, always: Boolean = false) {
    if (!always && !LocalHardwareKeyboard.current) return
    Label(text, modifier, quiet = true)
}

/** Progress and busy, in words and a figure (§6.15): `Art  13,880 of 14,709`, `Working  48%`. */
@Composable
fun Working(words: String, figure: String? = null, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(WORD_PAD), verticalAlignment = Alignment.CenterVertically) {
        Label(words)
        if (figure != null) Words(figure, maxLines = 1)
    }
}

// ------------------------------------------------------------------------------------------------------------- actions

/**
 * An action (§6.1, §6.2): a verb in Text. [primary] is the one to press, in Medium, last on its line. [opens] adds `…` (it
 * asks before it acts: a menu, a dialog); [goes] adds `→` (it goes somewhere else). [toggled], when given, makes it a
 * word that stays on: Medium ink on, Regular quiet off, and it keeps its Medium width either way so nothing beside it
 * moves. Disabled, it is quiet and the cursor says [reason].
 */
@Composable
fun Action(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    toggled: Boolean? = null,
    opens: Boolean = false,
    goes: Boolean = false,
    enabled: Boolean = true,
    reason: String? = null,
    /** What a press does, when the words do not say it all: the cursor's caption. */
    caption: String? = null,
) {
    // The words, and what follows them (`…` when it asks first, ` →` when it goes) drawn apart and kept out of the
    // control's name: a screen reader and the emulator's walk hear "Download", never "Download right arrow".
    val words = label
    val tail = actionWords(label, opens, goes).removePrefix(label)
    val f = LocalNuFonts.current
    val c = Nu.colors
    val medium = primary || toggled == true
    val style = if (medium) NuType.textMedium(f) else NuType.text(f)
    val tone = when {
        !enabled -> c.quiet
        toggled == false -> c.quiet
        else -> c.ink
    }
    val reserve = if (toggled != null) NuType.widthOf(words, NuType.textMedium(f)) else 0.dp
    Box(
        modifier
            .heightIn(min = lineHeight())
            .let { if (LocalTouchFirst.current) it.widthIn(min = TOUCH_LINE) else it }
            .cursorPointer(caption = caption, label = label, showsWords = true, enabled = enabled, reason = reason)
            .muClickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (toggled != null) Modifier.semantics { selected = toggled } else Modifier)
            .explainsWhenDisabled(enabled, reason)
            .padding(horizontal = WORD_PAD),
        contentAlignment = Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            NuText(words, Modifier.widthIn(min = reserve), style, tone, maxLines = 1, align = TextAlign.Center)
            if (tail.isNotEmpty()) NuText(tail, Modifier.clearAndSetSemantics {}, style, tone, maxLines = 1)
        }
    }
}

/** The words an action shows: `…` when it asks first, `→` when it goes, never twice. */
fun actionWords(label: String, opens: Boolean = false, goes: Boolean = false): String {
    var w = label
    if (opens && !w.endsWith("…") && !w.endsWith("...")) w += "…"
    if (goes && !w.endsWith("→")) w += " →"
    return w
}

/**
 * A glyph that is type, standing alone where a word would be absurd (§3.3): `← ↑ → ↓`, `×` to close or remove where the row
 * names what goes, `+ −` beside a number, `‹ ›` for previous and next. Its [label] is what the cursor and a screen reader
 * say. Set at the size of the words round it, in a target at least a line square.
 */
@Composable
fun Glyph(
    glyph: String,
    onClick: () -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    reason: String? = null,
    toggled: Boolean = false,
) {
    val f = LocalNuFonts.current
    val c = Nu.colors
    val side = lineHeight()
    Box(
        modifier
            .heightIn(min = side)
            .widthIn(min = side)
            .cursorPointer(label = label, enabled = enabled, reason = reason)
            .muClickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (toggled) Modifier.semantics { selected = true } else Modifier)
            .explainsWhenDisabled(enabled, reason),
        contentAlignment = Alignment.Center,
    ) {
        NuText(glyph, style = if (toggled) NuType.textMedium(f) else NuType.text(f), color = if (enabled) c.ink else c.quiet, maxLines = 1)
    }
}

// ------------------------------------------------------------------------------------------------------------- choices

/** Letters over this many times their size may not fit what was laid out for them. */
private const val LARGE_LETTERS = 1.3f

/** Choosing one of few or of many (§6.5): [row] shows every option, [menu] the chosen one with `…` and the rest a press away. */
object Choice {
    /**
     * Every option in view and in its place (§6.5 A, up to five): the chosen one in Medium ink, the rest in Regular quiet,
     * each keeping its Medium width. [fill] spreads them evenly over the width [modifier] gives (a phone's row). [role]
     * is what each option is to a screen reader: a radio button, or a tab.
     */
    @Composable
    fun <T> row(
        value: T,
        options: List<T>,
        label: (T) -> String,
        onSelect: (T) -> Unit,
        modifier: Modifier = Modifier,
        fill: Boolean = false,
        role: Role = Role.RadioButton,
        /** Why an option cannot be chosen now, or null when it can. */
        reasonOf: (T) -> String? = { null },
        /** Whether the options go on to another line where a phone has no room for them on one. */
        wraps: Boolean = false,
    ) {
        val f = LocalNuFonts.current
        val c = Nu.colors
        val medium = NuType.textMedium(f)
        val regular = NuType.text(f)
        val all: @Composable (Modifier) -> Unit = { each ->
            options.forEach { option ->
                val chosen = option == value
                val words = label(option)
                val reason = reasonOf(option)
                val enabled = reason == null
                Box(
                    Modifier
                        .then(each)
                        .heightIn(min = lineHeight())
                        // The option shows its words, so the cursor adds none (they were said twice beside it); they are its
                        // name to a screen reader.
                        .cursorPointer(label = words, showsWords = true, enabled = enabled, reason = reason)
                        .muClickable(enabled = enabled, role = role) { if (!chosen) onSelect(option) }
                        .semantics { selected = chosen }
                        .explainsWhenDisabled(enabled, reason)
                        .padding(horizontal = WORD_PAD),
                    contentAlignment = Alignment.Center,
                ) {
                    NuText(
                        words,
                        Modifier.widthIn(min = NuType.widthOf(words, medium)),
                        if (chosen) medium else regular,
                        if (chosen) c.ink else c.quiet,
                        maxLines = 1,
                        align = TextAlign.Center,
                    )
                }
            }
        }
        // With large letters any of them may have more than its line.
        if (wraps || (!fill && LocalDensity.current.fontScale > LARGE_LETTERS)) FlowRow(modifier, itemVerticalAlignment = Alignment.CenterVertically) { all(Modifier) }
        else Row(modifier, verticalAlignment = Alignment.CenterVertically) { all(if (fill) Modifier.weight(1f) else Modifier) }
    }

    /**
     * The chosen value with `…`, the rest a press away (§6.5 B, six or more, and a phone's rows): a press opens them as a
     * [Menu] under it, the chosen entry in Medium.
     */
    @Composable
    fun <T> menu(
        value: T,
        options: List<T>,
        label: (T) -> String,
        onSelect: (T) -> Unit,
        modifier: Modifier = Modifier,
        /** What it chooses, for the cursor's caption and a screen reader. */
        name: String? = null,
    ) {
        val overlays = LocalOverlays.current
        val density = LocalDensity.current
        var anchor by remember { mutableStateOf(Offset.Zero) }
        var widthPx by remember { mutableStateOf(0) }
        val line = lineHeight()
        var open by remember { mutableStateOf(false) }
        val list: @Composable () -> Unit = {
            Menu(
                options.map { option ->
                    MenuEntry(label(option), chosen = option == value) { onSelect(option) }
                },
                onDismiss = { if (overlays != null) overlays.dismiss() else open = false },
                modifier = Modifier.widthIn(min = with(density) { widthPx.toDp() }.coerceAtLeast(MENU_MIN)),
            )
        }
        Box(
            modifier
                .heightIn(min = line)
                .onSizeChanged { widthPx = it.width }
                .onGloballyPositioned { anchor = it.positionInWindow() }
                .cursorPointer(caption = name?.let { "Choose the $it" } ?: "Choose", showsWords = true)
                .muClickable(role = Role.DropdownList) {
                    // In the window's own layer, under the cursor; its words start where the value's do, a line below.
                    if (overlays != null) {
                        overlays.show(Offset(anchor.x - with(density) { MENU_INSET.toPx() }, anchor.y + with(density) { line.toPx() }), onDismiss = {}, content = list)
                    } else {
                        open = true
                    }
                }
                .then(if (name != null) Modifier.semantics { contentDescription = name } else Modifier),
            contentAlignment = Alignment.CenterStart,
        ) {
            Words("${label(value)}…", maxLines = 1)
            if (open && overlays == null) {
                // Where there is no window layer (a bare host), a popup under the value.
                androidx.compose.ui.window.Popup(
                    offset = androidx.compose.ui.unit.IntOffset(-with(density) { MENU_INSET.roundToPx() }, with(density) { line.roundToPx() }),
                    onDismissRequest = { open = false },
                    properties = androidx.compose.ui.window.PopupProperties(focusable = true),
                ) { list() }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------- toggles

/**
 * A switch (§6.5): in a form its two state words, `On  Off`, the one in force in Medium ink and the other quiet, each a
 * press that sets it; in a bar ([bar]) the word [name] itself, Medium when on and quiet when off. A switch to a screen
 * reader either way, named [name].
 */
@Composable
fun Toggle(
    on: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    name: String? = null,
    bar: Boolean = false,
    enabled: Boolean = true,
    reason: String? = null,
) {
    val f = LocalNuFonts.current
    val c = Nu.colors
    val medium = NuType.textMedium(f)
    val regular = NuType.text(f)
    val latest by rememberUpdatedState(onChange)
    if (bar && name != null) {
        Box(
            modifier
                .heightIn(min = lineHeight())
                .cursorPointer(caption = if (on) "Turn off" else "Turn on", label = name, showsWords = true, enabled = enabled, reason = reason)
                .restingFingerFiresNothing()
                .toggleable(value = on, enabled = enabled, interactionSource = remember { MutableInteractionSource() }, indication = null, role = Role.Switch, onValueChange = { latest(it) })
                .explainsWhenDisabled(enabled, reason)
                .padding(horizontal = WORD_PAD),
            contentAlignment = Alignment.Center,
        ) {
            NuText(name, Modifier.widthIn(min = NuType.widthOf(name, medium)), if (on) medium else regular, if (on && enabled) c.ink else c.quiet, maxLines = 1, align = TextAlign.Center)
        }
        return
    }
    Row(
        modifier
            .heightIn(min = lineHeight())
            .restingFingerFiresNothing()
            // The pair is one switch to a screen reader and the keys; each word is its own press for the pointer.
            .toggleable(value = on, enabled = enabled, interactionSource = remember { MutableInteractionSource() }, indication = null, role = Role.Switch, onValueChange = { latest(it) })
            .then(if (name != null) Modifier.semantics { contentDescription = name } else Modifier)
            .explainsWhenDisabled(enabled, reason),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        listOf(true to "On", false to "Off").forEach { (state, word) ->
            val chosen = state == on
            Box(
                Modifier
                    .heightIn(min = lineHeight())
                    .cursorPointer(caption = if (chosen) null else if (state) "Turn on" else "Turn off", label = name, showsWords = true, enabled = enabled, reason = reason)
                    .then(
                        if (enabled) {
                            // Pressing the word in force does nothing: a caller that toggles on any change must not flip.
                            Modifier.pointerInput(state, on) { detectTapGestures { if (state != on) latest(state) } }
                        } else {
                            Modifier
                        },
                    )
                    .padding(horizontal = WORD_PAD),
                contentAlignment = Alignment.Center,
            ) {
                NuText(word, Modifier.widthIn(min = NuType.widthOf(word, medium)), if (chosen) medium else regular, if (chosen && enabled) c.ink else c.quiet, maxLines = 1, align = TextAlign.Center)
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------- amounts

/**
 * An amount (§14): `−  82%  +`. The glyphs step; a drag across the figure scrubs (its width the whole range); the arrow
 * keys step it while focused. [valueText] is the figure as people read it; [name] what it sets.
 */
@Composable
fun Amount(
    value: Float,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    range: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    name: String? = null,
    valueText: String? = null,
) {
    val span = range.endInclusive - range.start
    val step = if (steps > 0) span / (steps + 1) else span / 100f
    fun snap(v: Float): Float {
        val clamped = v.coerceIn(range.start, range.endInclusive)
        if (steps <= 0) return clamped
        return range.start + kotlin.math.round((clamped - range.start) / step) * step
    }
    val shown = valueText ?: twoPlaces(value)
    val latest by rememberUpdatedState(value)
    val change by rememberUpdatedState(onChange)
    var widthPx by remember { mutableStateOf(1) }
    Row(
        modifier
            .semantics {
                name?.let { contentDescription = it }
                stateDescription = shown
                progressBarRangeInfo = ProgressBarRangeInfo(value, range, steps)
                setProgress { target -> onChange(snap(target)); true }
            }
            .onKeyEvent { e ->
                when {
                    e.type != KeyEventType.KeyDown -> false
                    e.key == Key.DirectionLeft || e.key == Key.DirectionDown || e.key == Key.Minus -> { change(snap(latest - step)); true }
                    e.key == Key.DirectionRight || e.key == Key.DirectionUp || e.key == Key.Plus || e.key == Key.Equals -> { change(snap(latest + step)); true }
                    else -> false
                }
            }
            // The keys step it while it has focus: the key handler stands outside the focus target, which is what hears keys.
            .focusable(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph("−", { onChange(snap(value - step)) }, label = name?.let { "Less $it" } ?: "Less", enabled = value > range.start, reason = "At the least")
        Box(
            Modifier
                .weight(1f, fill = false)
                .widthIn(min = 40.dp)
                .heightIn(min = lineHeight())
                .onSizeChanged { widthPx = it.width.coerceAtLeast(1) }
                .cursor(CursorMode.DRAG, caption = name, value = shown, slider = true)
                .pointerInput(range, steps) {
                    var from = 0f
                    var travelled = 0f
                    detectHorizontalDragGestures(
                        onDragStart = { from = latest; travelled = 0f },
                    ) { change0, dx ->
                        change0.consume()
                        travelled += dx
                        change(snap(from + travelled / widthPx * span))
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Words(shown, maxLines = 1, align = TextAlign.Center)
        }
        Glyph("+", { onChange(snap(value + step)) }, label = name?.let { "More $it" } ?: "More", enabled = value < range.endInclusive, reason = "At the most")
    }
}

/** `−  3  +`, for copies and hand sizes. */
@Composable
fun Amount(count: Int, onChange: (Int) -> Unit, modifier: Modifier = Modifier, min: Int = 0, max: Int = 3, name: String? = null) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Glyph("−", { onChange(count - 1) }, label = "Remove one", enabled = count > min, reason = "None to remove")
        Words(count.toString(), Modifier.widthIn(min = NuGrid.line), maxLines = 1, align = TextAlign.Center)
        Glyph("+", { onChange(count + 1) }, label = "Add one", enabled = count < max, reason = "No more allowed")
    }
}

// --------------------------------------------------------------------------------------------------------------- notes

/**
 * A note (§6.9, a toast; `Note` in the spec, named apart from the window's `Note` state): its words on a ground, the ground
 * reaching a gutter past them, no edge.
 */
@Composable
fun Notice(message: String, action: String?, onAction: () -> Unit, modifier: Modifier = Modifier, onDismiss: (() -> Unit)? = null) {
    val line = NuType.text(LocalNuFonts.current).lineHeight
    Layout(
        {
            Words(message, maxLines = 10)
            if (action != null && onDismiss != null) {
                Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                    Action("Dismiss", onDismiss)
                    Action(action, onAction, primary = true)
                }
            } else if (action != null) {
                Action(action, onAction, primary = true)
            }
        },
        modifier.widthIn(max = 480.dp).holdOver().padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2),
    ) { parts, room ->
        // Its words are said whole: where they would take more than three lines beside the action, as with large letters on
        // a phone, the action stands under them.
        val gap = NuGrid.gutter.roundToPx()
        val pressed = parts.getOrNull(1)?.measure(Constraints(maxWidth = room.maxWidth))
        val left = if (pressed == null) room.maxWidth else (room.maxWidth - pressed.width - gap).coerceAtLeast(0)
        val under = pressed != null && parts[0].minIntrinsicHeight(left) > line.toPx() * 3.5f
        // Where the room is lower than the words they are cut in it, and never drawn over what stands beside the note.
        val low = if (!room.hasBoundedHeight || !under) room.maxHeight else (room.maxHeight - pressed!!.height).coerceAtLeast(0)
        val words = parts[0].measure(Constraints(maxWidth = if (under) room.maxWidth else left, maxHeight = low))
        if (pressed == null) return@Layout layout(words.width, words.height) { words.place(0, 0) }
        if (under) {
            val wide = maxOf(words.width, pressed.width)
            return@Layout layout(wide, words.height + pressed.height) {
                words.place(0, 0)
                pressed.place(wide - pressed.width, words.height)
            }
        }
        val tall = maxOf(words.height, pressed.height)
        layout(words.width + gap + pressed.width, tall) {
            // Half a pixel goes down, as a row's middle puts it.
            words.place(0, Alignment.CenterVertically.align(words.height, tall))
            pressed.place(words.width + gap, Alignment.CenterVertically.align(pressed.height, tall))
        }
    }
}

/** A gap of [width] and [height], for the space that replaces a rule (§6.13). */
@Composable
fun Space(width: Dp = 0.dp, height: Dp = 0.dp) = Spacer(Modifier.widthIn(min = width).heightIn(min = height))

// --------------------------------------------------------------------------------------------------------------- forms

/**
 * A form (§6.11, §6.13; board `04-dialog`): its fields and parts one under another, a line (24) apart — space separates
 * them, nothing else. A dialog's body is one: each child a [Field] with its label, a [Labelled] part, or words.
 */
@Composable
fun Form(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier, verticalArrangement = Arrangement.spacedBy(NuGrid.line), content = content)

/** A part of a form that is not typed into (§6.11): its [label] above, what it holds under it, as a field's value is. */
@Composable
fun Labelled(label: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier) {
        Label(label)
        content()
    }

internal val MENU_MIN = 176.dp

/** A menu's ground reaches this far past its words (§6.9): a gutter. */
internal val MENU_INSET = 16.dp

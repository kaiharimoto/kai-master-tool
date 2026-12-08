package com.kaiharimoto.neue.kit

import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import kotlinx.coroutines.launch
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf

/**
 * Master UI faded a colour over 120 ms; Neue UI changes state at once (NEUE-UI §5): a hovered row costs one frame, not
 * eight. Kept so its callers compile; it returns [target] as it is (PLAN slice 8 deletes it).
 */
@Composable
fun animatedColor(target: Color): Color = target

enum class BtnVariant { PRIMARY, SECONDARY, SUBTLE, GHOST }

enum class BtnSize(val height: Dp, val padding: Dp, val text: TextUnit, val icon: Dp) {
    SM(32.dp, 12.dp, 11.sp, 14.dp),
    MD(36.dp, 16.dp, 12.sp, 16.dp),
    LG(48.dp, 24.dp, 13.sp, 16.dp),
}

/**
 * Master UI's button, now an [Action] (NEUE-UI §14): its words in Text, [BtnVariant.PRIMARY] in Medium, every other
 * variant plain; no box, no icon ([icon] is dropped: the words say it), [arrow] is `→`; [toggled] Medium while on.
 * Kept under its old name so the other branches compile unchanged (PLAN slice 8 deletes it).
 */
@Composable
fun MuButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: BtnVariant = BtnVariant.SECONDARY,
    size: BtnSize = BtnSize.MD,
    enabled: Boolean = true,
    icon: ImageVector? = null,
    arrow: Boolean = false,
    toggled: Boolean = false,
    /** Why it is disabled, when that is not obvious: the cursor's caption over it. */
    reason: String? = null,
) {
    Action(
        label = label,
        onClick = onClick,
        modifier = if (size == BtnSize.LG) modifier.heightIn(min = NuGrid.bar) else modifier,
        primary = variant == BtnVariant.PRIMARY,
        toggled = if (toggled) true else null,
        goes = arrow,
        enabled = enabled,
        reason = reason,
    )
}

/**
 * Master UI's icon button (NEUE-UI §3.3, §14): there are no icons in chrome, so it is its [label]'s words — the label it
 * already gave the cursor — or, where a word would be absurd, a glyph of the family's: `×` to close, `+ −`, `↑ ↓`, `‹ ›`.
 * [toggled] is Medium. Its old [size] is now its least height. Kept under its old name (PLAN slice 8 deletes it).
 */
@Composable
fun IconButton(
    icon: ImageVector,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 28.dp,
    enabled: Boolean = true,
    toggled: Boolean = false,
    variant: BtnVariant = BtnVariant.GHOST,
    /** What it does, in a word or two: its words now, and its name to the cursor and a screen reader. */
    label: String? = null,
    /** Why it is disabled, when that is not obvious. */
    reason: String? = null,
) {
    val words = label ?: Icons.nameOf(icon)
    val glyph = Icons.glyphOf(icon)
    if (glyph != null) {
        Glyph(glyph, onClick, label = words, modifier = modifier.heightIn(min = size), enabled = enabled, reason = reason, toggled = toggled)
    } else {
        Action(words, onClick, modifier.heightIn(min = size), toggled = if (toggled) true else null, enabled = enabled, reason = reason)
    }
}

/** Master UI's micro-caps link (`Show log`, `All decks →`), now an [Action] in Text. [color] is no longer read. */
@Composable
fun MicroLink(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color = Mu.colors.ink45) {
    Action(text, onClick, modifier)
}

/**
 * A field (§6.11): its value in Text on its line, a placeholder in quiet while it is empty, the caret its one mark. No
 * underline, no box, no leading icon: the label above (the caller's, [FieldLabel]) and the value or placeholder below
 * are the field. [mono] is kept for source compatibility: figures are tabular in the one face.
 */
@Composable
fun MuInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    mono: Boolean = false,
    dense: Boolean = false,
    focusRequester: FocusRequester? = null,
    onFocusChange: (Boolean) -> Unit = {},
    onSubmit: (() -> Unit)? = null,
    textStyle: TextStyle? = null,
    /**
     * The soft keyboard's action key (touch swarm, rec 9). It always ends editing —
     * the keyboard goes and the field lets go — whatever it is labelled; a search
     * field's reads Search and only hides the keyboard, since its results are live.
     * [onSubmit] is a hardware Enter's, as on the desk.
     */
    imeAction: ImeAction = ImeAction.Done,
    keyboardType: androidx.compose.ui.text.input.KeyboardType = androidx.compose.ui.text.input.KeyboardType.Text,
    /** A password: shown as dots, and the keyboard offers no suggestions (sync's WebDAV, 1.0.68). */
    secret: Boolean = false,
) = Field(value, onValueChange, modifier, placeholder = placeholder, dense = dense, focusRequester = focusRequester, onFocusChange = onFocusChange, onSubmit = onSubmit, textStyle = textStyle, imeAction = imeAction, keyboardType = keyboardType, secret = secret)

/**
 * A field (NEUE-UI §6.11): [label], when given, above in Label; the value in Text on the line below, the placeholder in
 * quiet while it is empty; the caret is its one mark. Three presses select its whole line (kai, 1.0.14).
 */
@Composable
fun Field(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String? = null,
    placeholder: String = "",
    dense: Boolean = false,
    focusRequester: FocusRequester? = null,
    onFocusChange: (Boolean) -> Unit = {},
    onSubmit: (() -> Unit)? = null,
    textStyle: TextStyle? = null,
    imeAction: ImeAction = ImeAction.Done,
    keyboardType: androidx.compose.ui.text.input.KeyboardType = androidx.compose.ui.text.input.KeyboardType.Text,
    secret: Boolean = false,
) {
    if (label != null) {
        Column(modifier) {
            Label(label)
            Field(value, onValueChange, Modifier.fillMaxWidth(), null, placeholder, dense, focusRequester, onFocusChange, onSubmit, textStyle, imeAction, keyboardType, secret)
        }
        return
    }
    val c = Nu.colors
    val f = LocalMuFonts.current
    val focusManager = androidx.compose.ui.platform.LocalFocusManager.current
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val style = (textStyle ?: NuType.text(f)).copy(color = c.ink)
    // The field keeps its own selection; the text is the caller's. A text changed from
    // outside (a cleared search) puts the caret at its end.
    var field by remember { mutableStateOf(TextFieldValue(value, TextRange(value.length))) }
    // Not being typed in, a field shows its start: a single line keeps its caret in view, and a caret at the end of a name
    // laid out once in a narrower box left it scrolled there for good (the column read "abrynth engine", Material part one).
    val shown = when {
        !focused -> TextFieldValue(value, TextRange.Zero)
        field.text == value -> field
        else -> TextFieldValue(value, TextRange(value.length))
    }
    // Focused by a key or by code (the search's `/`), the caret goes to the end as it always has; focused by a press, it is
    // where the press put it.
    val pressing = remember { BooleanArray(1) }
    LaunchedEffect(focused) {
        if (focused && !pressing[0]) field = TextFieldValue(value, TextRange(value.length))
        // Spent by this change of focus: a press that focused nothing (the field was already focused) counts for no later one.
        pressing[0] = false
    }
    val scope = rememberCoroutineScope()
    val latest by rememberUpdatedState(value)
    val lineHeight = if (dense) NuGrid.line else if (LocalTouchFirst.current) 48.dp else 28.dp
    Box(
        modifier
            .heightIn(min = lineHeight)
            // Three clicks select everything (kai, 1.0.14: "so I can delete it and search
            // for the next card"). Counted on the way down and never consumed, so the
            // field's own click and double-click are untouched; the whole line is selected
            // a frame after the third release, once the field has placed its own caret.
            .pointerInput(Unit) {
                awaitPointerEventScope {
                    var count = 0
                    var lastAt = 0L
                    var lastPos = Offset.Zero
                    // not ambient: a pointer loop counting a triple click; its frame wait selects the text once
                    while (true) {
                        val event = awaitPointerEvent(PointerEventPass.Initial)
                        val change = event.changes.firstOrNull() ?: continue
                        // A press about to focus the field: some platforms focus it on the release, so it is spent by the focus.
                        if (event.type == PointerEventType.Press) pressing[0] = true
                        if (event.type == PointerEventType.Press && event.isPrimaryPress) {
                            val near = (change.position - lastPos).getDistance() < TRIPLE_SLOP
                            count = if (change.uptimeMillis - lastAt < TRIPLE_MS && near) count + 1 else 1
                            lastAt = change.uptimeMillis
                            lastPos = change.position
                        } else if (event.type == PointerEventType.Release && count >= 3) {
                            count = 0
                            scope.launch {
                                withFrameNanos { }
                                val text = latest
                                field = TextFieldValue(text, TextRange(0, text.length))
                            }
                        }
                    }
                }
            }
            .cursor(CursorMode.TEXT, fontSize = style.fontSize, focused = focused),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (value.isEmpty() && placeholder.isNotEmpty()) {
            MuText(placeholder, style = style, color = c.quiet, maxLines = 1)
        }
        BasicTextField(
            value = shown,
            onValueChange = {
                field = it
                if (it.text != value) onValueChange(it.text)
            },
            singleLine = true,
            textStyle = style,
            cursorBrush = SolidColor(c.caret),
            interactionSource = source,
            keyboardOptions = KeyboardOptions(
                imeAction = imeAction,
                keyboardType = if (secret) androidx.compose.ui.text.input.KeyboardType.Password else keyboardType,
                autoCorrectEnabled = !secret,
            ),
            visualTransformation = if (secret) androidx.compose.ui.text.input.PasswordVisualTransformation() else androidx.compose.ui.text.input.VisualTransformation.None,
            keyboardActions = KeyboardActions(onAny = {
                focusManager.clearFocus()
                keyboard?.hide()
            }),
            // The whole line is the field (§6.11): a press anywhere on it, not only on its words, puts the caret there.
            decorationBox = { inner -> Box(Modifier.fillMaxWidth().heightIn(min = lineHeight), contentAlignment = Alignment.CenterStart) { inner() } },
            modifier = Modifier
                .fillMaxWidth()
                .onPreviewKeyEvent { e ->
                    val enter = e.key == androidx.compose.ui.input.key.Key.Enter || e.key == androidx.compose.ui.input.key.Key.NumPadEnter
                    if (onSubmit != null && enter && e.type == androidx.compose.ui.input.key.KeyEventType.KeyDown) {
                        onSubmit()
                        true
                    } else {
                        false
                    }
                }
                .let { if (focusRequester != null) it.focusRequester(focusRequester) else it }
                .reportsTextFocus()
                .onFocusChanged { onFocusChange(it.isFocused) },
        )
    }
}

/** Three presses this close together in time, and this close on the screen, select a field's whole line. */
private const val TRIPLE_MS = 500L
private const val TRIPLE_SLOP = 8f

/** Master UI's select, now [Choice.menu] (§6.5 B): the value with `…`, the options a press away on a ground. */
@Composable
fun <T> MuSelect(
    value: T,
    options: List<T>,
    label: (T) -> String,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    small: Boolean = false,
) = Choice.menu(value, options, label, onSelect, modifier)

/** Master UI's segmented control, now [Choice.row] (§6.5 A): every option a word, the chosen one Medium. */
@Composable
fun <T> Segmented(
    value: T,
    options: List<T>,
    label: (T) -> String,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    small: Boolean = false,
    /** Stays small on a tablet too: it is spent from the deck's own budget (the lens row, the bar). */
    compact: Boolean = false,
    /** Equal cells across the width it is given ([modifier] sets that width): a phone's full-width row. */
    fill: Boolean = false,
) = Choice.row(value, options, label, onSelect, modifier, fill = fill)

/** Master UI's boxed word that stays on ("Auto zen", "Auto save"), now a [Toggle] in a bar: the word itself, Medium while on. */
@Composable
fun WordToggle(label: String, on: Boolean, onClick: () -> Unit) =
    Toggle(on, { onClick() }, name = label, bar = true)

/** Master UI's switch, now a [Toggle] (§6.5): `On  Off`, the one in force in Medium. */
@Composable
fun MuSwitch(
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    /** What it turns on and off, for a screen reader, when no words beside it are joined to it. */
    label: String? = null,
) = Toggle(checked, onChange, modifier, name = label)

/**
 * Master UI's checkbox, now one word that is its state (§6.5): `On` in Medium while ticked, `Off` quiet while not, each
 * keeping the wider's width. A checkbox to a screen reader, named [label].
 */
@Composable
fun MuCheckbox(
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    /** What it ticks, for a screen reader, when no words beside it are joined to it. */
    label: String? = null,
) {
    val c = Nu.colors
    val f = LocalMuFonts.current
    val medium = NuType.textMedium(f)
    val word = if (checked) "On" else "Off"
    Box(
        modifier
            .heightIn(min = lineHeight())
            .cursorPointer(caption = if (checked) "Clear" else "Tick", label = label)
            .restingFingerFiresNothing()
            .toggleable(value = checked, interactionSource = remember { MutableInteractionSource() }, indication = null, role = Role.Checkbox, onValueChange = onChange)
            .padding(horizontal = WORD_PAD),
        contentAlignment = Alignment.CenterStart,
    ) {
        MuText(word, Modifier.widthIn(min = NuType.widthOf("Off", medium)), if (checked) medium else NuType.text(f), if (checked) c.ink else c.quiet, maxLines = 1)
    }
}

/** Master UI's slider, now an [Amount] (§14): `−  value  +`, a drag across the value scrubs. */
@Composable
fun MuSlider(
    value: Float,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    range: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    /** Its name, for the cursor's caption. */
    name: String? = null,
    /** Its value as people read it (`3:00`, `72%`), kept in step by the caller. */
    valueText: String? = null,
) = Amount(value, onChange, modifier, range, steps, name, valueText)

/** `−  3  +`, for copies and hand sizes: an [Amount] of a count. */
@Composable
fun Stepper(
    count: Int,
    onChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
    min: Int = 0,
    max: Int = 3,
) = Amount(count, onChange, modifier, min, max)

/** Master UI's tabs, now [Choice.row] of tabs: the active one Medium, the rest quiet, no underline. */
@Composable
fun <T> MuTabs(value: T, options: List<T>, label: (T) -> String, onSelect: (T) -> Unit, modifier: Modifier = Modifier) =
    Choice.row(value, options, label, onSelect, modifier, role = Role.Tab)

/**
 * A menu's entry (§6.9): its words in Text on a line (two to a finger), its key or hint right in Label quiet, Medium when
 * it is the [selected] option. Nothing changes under the pointer: the cursor's caption names the entry. [danger] and
 * [icon] are no longer drawn (the words say it); a disabled entry is quiet and says why.
 */
@Composable
fun MenuRow(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    last: Boolean = false,
    hint: String? = null,
    icon: ImageVector? = null,
    danger: Boolean = false,
    enabled: Boolean = true,
    reason: String? = null,
) {
    val c = Nu.colors
    val f = LocalMuFonts.current
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = lineHeight())
            .cursorPointer(showsWords = true, enabled = enabled, reason = reason)
            .muClickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (selected) Modifier.semantics { this.selected = true } else Modifier)
            .explainsWhenDisabled(enabled, reason)
            .padding(horizontal = WORD_PAD),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
    ) {
        MuText(text, Modifier.weight(1f), if (selected) NuType.textMedium(f) else NuType.text(f), if (enabled) c.ink else c.quiet, maxLines = 1)
        if (hint != null) Label(hint, quiet = true)
    }
}

/** A focusable no-op, so a click on empty chrome takes focus off a text field. */
fun Modifier.focusSink(): Modifier = this.focusable()

@Composable
fun Gap(width: Dp = 0.dp, height: Dp = 0.dp) = Spacer(Modifier.width(width).height(height))

/** Keeps a caller's focus request from racing composition. */
@Composable
fun RequestFocusOnce(requester: FocusRequester, key: Any? = Unit) {
    LaunchedEffect(key) { runCatching { requester.requestFocus() } }
}

/** A field's label (§6.11): Label above the field, a hint right in Label quiet. */
@Composable
fun FieldLabel(text: String, modifier: Modifier = Modifier, hint: String? = null) {
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Label(text, Modifier.weight(1f))
        if (hint != null) Label(hint, quiet = true)
    }
}

@Composable
fun MinWidth(min: Dp, content: @Composable () -> Unit) = Box(Modifier.defaultMinSize(minWidth = min)) { content() }

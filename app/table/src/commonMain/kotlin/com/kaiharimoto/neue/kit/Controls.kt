package com.kaiharimoto.neue.kit

import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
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
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlinx.coroutines.launch

/**
 * Master UI faded a colour over 120 ms; Neue UI changes state at once (NEUE-UI §5): a hovered row costs one frame, not
 * eight. Kept so its callers compile; it returns [target] as it is (PLAN slice 8 deletes it).
 */
@Composable
fun animatedColor(target: Color): Color = target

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
    onImeSearch: (() -> Unit)? = null,
    /** Whether it holds a key, drawn as dots or, at the person's word, as it is ([KeysShown]). */
    holdsKey: Boolean = secret,
) {
    if (label != null) {
        Column(modifier) {
            Label(label)
            Field(value, onValueChange, Modifier.fillMaxWidth(), null, placeholder, dense, focusRequester, onFocusChange, onSubmit, textStyle, imeAction, keyboardType, secret, onImeSearch, holdsKey)
        }
        return
    }
    val c = Nu.colors
    val f = LocalNuFonts.current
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
    val keys = LocalTextFocus.current
    LaunchedEffect(focused) {
        if (focused && !pressing[0] && keys?.returned != true) field = TextFieldValue(value, TextRange(value.length))
        // Spent by this change of focus: a press that focused nothing (the field was already focused) counts for no later one.
        pressing[0] = false
    }
    val scope = rememberCoroutineScope()
    val latest by rememberUpdatedState(value)
    // Dense or not, a finger is given its own line to press (B1053).
    val lineHeight = if (LocalTouchFirst.current) 48.dp else if (dense) NuGrid.line else 28.dp
    Box(
        (if (holdsKey) modifier.holdsKey(value) else modifier)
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
            NuText(placeholder, style = style, color = c.quiet, maxLines = 1)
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
                if (imeAction == ImeAction.Search && onImeSearch != null) onImeSearch() else focusManager.clearFocus()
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

/**
 * A menu's entry (§6.9): its words in Text on a line (two to a finger), its key or hint right in Label quiet, Medium when
 * it is the [selected] option. Nothing changes under the pointer: the cursor's caption names the entry. [danger] is no
 * longer drawn (the words say it); a disabled entry is quiet and says why.
 */
@Composable
fun MenuRow(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    last: Boolean = false,
    hint: String? = null,
    danger: Boolean = false,
    enabled: Boolean = true,
    reason: String? = null,
) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    NameAndHint(
        modifier
            .fillMaxWidth()
            .heightIn(min = lineHeight())
            .cursorPointer(showsWords = true, enabled = enabled, reason = reason)
            .muClickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (selected) Modifier.semantics { this.selected = true } else Modifier)
            .explainsWhenDisabled(enabled, reason)
            .padding(horizontal = WORD_PAD),
        name = { NuText(text, style = if (selected) NuType.textMedium(f) else NuType.text(f), color = if (enabled) c.ink else c.quiet, maxLines = 1) },
        hint = hint?.let { { Label(it, quiet = true) } },
    )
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

@Composable
fun MinWidth(min: Dp, content: @Composable () -> Unit) = Box(Modifier.defaultMinSize(minWidth = min)) { content() }

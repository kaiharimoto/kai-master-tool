package com.kaiharimoto.neue.kit

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.foundation.clickable
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.runtime.setValue
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isPrimaryPressed
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.changedToDown
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.PointerInputEventHandler
import androidx.compose.ui.input.pointer.SuspendingPointerInputModifierNode
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatingNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.PointerInputModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.unit.IntSize
import com.kaiharimoto.mastertool.core.input.DeskTouch

/**
 * [onEvent] for every pointer event of [type] — Compose Desktop's
 * `Modifier.onPointerEvent`, which exists only on the desktop, rewritten on the
 * common `pointerInput` so the same line works on Android. It behaves as the
 * desktop one does: the handler is read fresh on each event (a lambda closing
 * over state must not see the state of the composition that installed it), the
 * events are not consumed, and the detector is keyed on the type and the pass.
 *
 * A modifier node (1.0.92), not `composed {}`: equal for the same type, pass and
 * handler, so what wears it can skip recomposing.
 */
fun Modifier.onPointer(
    type: PointerEventType,
    pass: PointerEventPass = PointerEventPass.Main,
    onEvent: AwaitPointerEventScope.(event: PointerEvent) -> Unit,
): Modifier = this then OnPointerElement(type, pass, onEvent)

private data class OnPointerElement(
    val type: PointerEventType,
    val pass: PointerEventPass,
    val onEvent: AwaitPointerEventScope.(event: PointerEvent) -> Unit,
) : ModifierNodeElement<OnPointerNode>() {
    override fun create() = OnPointerNode(type, pass, onEvent)

    override fun update(node: OnPointerNode) = node.update(type, pass, onEvent)

    override fun InspectorInfo.inspectableProperties() {
        name = "onPointer"
        properties["type"] = type
        properties["pass"] = pass
    }
}

/** The detector: restarted when the type or the pass changes, the handler swapped in place (read fresh on each event). */
private class OnPointerNode(
    private var type: PointerEventType,
    private var pass: PointerEventPass,
    private var handler: AwaitPointerEventScope.(event: PointerEvent) -> Unit,
) : DelegatingNode() {
    // Nothing here draws, measures or places.
    override val shouldAutoInvalidate: Boolean get() = false

    private val input = delegate(
        SuspendingPointerInputModifierNode(
            PointerInputEventHandler {
                val wanted = type
                val at = pass
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(at)
                        if (event.type == wanted) handler(event)
                    }
                }
            },
        ),
    )

    fun update(type: PointerEventType, pass: PointerEventPass, onEvent: AwaitPointerEventScope.(event: PointerEvent) -> Unit) {
        handler = onEvent
        if (type != this.type || pass != this.pass) {
            this.type = type
            this.pass = pass
            input.resetPointerInputHandler()
        }
    }
}

/** A finger or a pen, rather than a mouse: no buttons, no hover. */
val PointerInputChange.byFinger: Boolean
    get() = type == PointerType.Touch || type == PointerType.Stylus || type == PointerType.Eraser

/**
 * Whether this press is the primary one: a mouse's left button, or a finger or
 * a pen, which press with no button at all (Android reports none for a touch).
 */
val PointerEvent.isPrimaryPress: Boolean
    get() = buttons.isPrimaryPressed || changes.any { it.byFinger }

/**
 * A surface that keeps presses from what lies under it — a panel or a drawer over the page — without spoiling its own
 * controls (1.1.36). Being a hit target is what stops the siblings under it; a press or a lift nothing inside took is
 * spent after them, so nothing round it starts one. **Never consume the moves**: a scroll or a button inside gives up
 * the gesture the moment an ancestor has spent a move it was still weighing, and a finger always moves a little — the
 * Keepsakes drawer neither scrolled nor took a tap on the phone while it spent them.
 */
fun Modifier.keepsPresses(): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) awaitPointerEvent().changes.forEach { if (!it.isConsumed && (it.changedToDown() || it.changedToUp())) it.consume() }
    }
}

/**
 * Paper that stands over a scroll (a running head): a tap on it presses nothing of what has gone under it, and a finger or a
 * wheel begun on it still scrolls what is there. So it hears the pointer beside what it covers, first, and spends only a lift
 * that has gone nowhere.
 */
fun Modifier.keepsTaps(): Modifier = this then KeepsTapsElement

private object KeepsTapsElement : ModifierNodeElement<KeepsTapsNode>() {
    override fun create() = KeepsTapsNode()
    override fun update(node: KeepsTapsNode) {}
    override fun InspectorInfo.inspectableProperties() { name = "keepsTaps" }
    override fun hashCode() = 7
    override fun equals(other: Any?) = other === this
}

private class KeepsTapsNode : Modifier.Node(), PointerInputModifierNode, CompositionLocalConsumerModifierNode {
    private var from: Offset? = null

    override fun sharePointerInputWithSiblings() = true

    override fun onPointerEvent(pointerEvent: PointerEvent, pass: PointerEventPass, bounds: IntSize) {
        if (pass != PointerEventPass.Initial) return
        for (change in pointerEvent.changes) when {
            change.changedToDown() -> from = change.position
            change.changedToUp() -> {
                val slop = currentValueOf(LocalViewConfiguration).touchSlop
                if (from?.let { (change.position - it).getDistance() <= slop } == true) change.consume()
                from = null
            }
        }
    }

    override fun onCancelPointerInput() {
        from = null
    }
}

/**
 * A context menu's gesture, both idioms (1.3.0): a right-click, or a finger held
 * still for the system's hold (`DeskTouch.holdMs`). [onOpen]
 * hears where, in the element's own pixels. The rest of a held finger is spent,
 * so the tap under it does not fire as it lifts.
 */
fun Modifier.onContextMenu(onOpen: (Offset) -> Unit): Modifier = composed {
    val handler by rememberUpdatedState(onOpen)
    pointerInput(Unit) {
        awaitEachGesture {
            var event: PointerEvent
            do {
                event = awaitPointerEvent()
            } while (event.type != PointerEventType.Press)
            val change = event.changes.firstOrNull() ?: return@awaitEachGesture
            if (event.buttons.isSecondaryPressed) {
                handler(change.position)
                return@awaitEachGesture
            }
            if (!change.byFinger) return@awaitEachGesture
            val slop = viewConfiguration.touchSlop
            // The platform's hold, as the cards use (touch swarm, rec 11).
            val held = withTimeoutOrNull(DeskTouch.holdMs(viewConfiguration.longPressTimeoutMillis)) {
                var total = Offset.Zero
                while (true) {
                    val next = awaitPointerEvent()
                    val c = next.changes.firstOrNull { it.id == change.id } ?: return@withTimeoutOrNull false
                    if (!c.pressed) return@withTimeoutOrNull false
                    total += c.positionChange()
                    if (total.getDistance() > slop) return@withTimeoutOrNull false
                }
                @Suppress("UNREACHABLE_CODE")
                false
            } ?: true
            if (held) {
                handler(change.position)
                do {
                    val rest = awaitPointerEvent()
                    rest.changes.forEach { it.consume() }
                } while (rest.changes.any { it.pressed })
            }
        }
    }
}

/** Whether this window is a touch screen first (a tablet), for what would otherwise wait on a hover. */
val LocalTouchFirst = androidx.compose.runtime.staticCompositionLocalOf { false }

/** A phone (v1.3.5, `FormFactor.PHONE`): pages lay themselves out for a narrow screen held close. */
val LocalPhone = androidx.compose.runtime.compositionLocalOf { false }

/**
 * How many text fields have focus, anywhere in the window (touch swarm, rec 6).
 *
 * A keyboard cover on a tablet types into the window like a desk's keyboard,
 * and the shortcut table stays out of the way of a focused field — but only of
 * the fields that remembered to say so. Fields said so one by one, and the ones
 * that forgot let "n" open a group draft and Backspace delete a card while a
 * name was being typed. Every kit field reports here instead, so none can forget.
 */
class TextFocus {
    var count by androidx.compose.runtime.mutableIntStateOf(0)
        private set
    val any: Boolean get() = count > 0

    /**
     * Told of every change, for a log (the tablet walk of d396821, 2026-12-09: a search field let go of its focus by itself
     * about three seconds after a finger's tap, with no input between, and nothing said who). Null, nothing is built.
     */
    var trace: ((String) -> Unit)? = null

    /** A number each focus taken gets, rising: which typing a soft keyboard served (`KeyboardLetGo`). State, so a field
     *  switched to with the keyboard up is seen. */
    private var taken by androidx.compose.runtime.mutableLongStateOf(0L)

    /** The typing session in force: the number of the latest focus taken, or null while no field has focus. */
    val session: Long? get() = if (any) taken else null

    /** The field with the focus, to be given it back after whatever takes the keyboard for a while (B164). */
    var field: FocusRequester? = null
        private set

    /** The field with the focus was given it back, and keeps the caret it had. */
    internal var returned = false
        private set

    /** [to] has the keyboard again, as it left it; nothing where it is no longer on screen. */
    fun giveBack(to: FocusRequester) {
        returned = true
        if (runCatching { to.requestFocus() }.isFailure) returned = false
    }

    internal fun changed(focused: Boolean, why: String, by: FocusRequester? = null) {
        if (focused) taken++
        if (focused) field = by else if (field === by) field = null
        if (!focused) returned = false
        count = (count + if (focused) 1 else -1).coerceAtLeast(0)
        trace?.let { it("text focus ${if (focused) "taken" else "let go"} ($why), now $count: ${callers()}") }
    }

    /** The app's own frames on the stack as focus moved, innermost first: who asked for it. */
    private fun callers(): String =
        Throwable().stackTraceToString().lineSequence()
            .map { it.trim().removePrefix("at ") }
            .filter { it.startsWith("com.kaiharimoto.") && !it.contains(".kit.TextFocus") && !it.contains("reportsTextFocus") }
            .take(8)
            .joinToString(" < ")
            .ifEmpty { "no frame of the app's: the system's own" }
}

val LocalTextFocus = androidx.compose.runtime.staticCompositionLocalOf<TextFocus?> { null }

/** Reports this text field's focus to [LocalTextFocus], once per change, and lets go of it if the field leaves while focused. */
fun Modifier.reportsTextFocus(): Modifier = composed {
    val sink = LocalTextFocus.current
    val was = androidx.compose.runtime.remember { booleanArrayOf(false) }
    val own = androidx.compose.runtime.remember { FocusRequester() }
    androidx.compose.runtime.DisposableEffect(sink) {
        onDispose { if (was[0]) sink?.changed(false, "its field left", own); was[0] = false }
    }
    focusRequester(own).onFocusChanged { state ->
        if (state.isFocused != was[0]) {
            was[0] = state.isFocused
            sink?.changed(state.isFocused, "focus moved", own)
        }
    }
}

/** Where a disabled control's reason goes when a finger taps it (touch swarm, rec 8): the window's note. */
val LocalReasonNote = androidx.compose.runtime.staticCompositionLocalOf<((String) -> Unit)?> { null }

/**
 * On a touch screen, a tap on a disabled control that knows why it is disabled
 * says why — the desk shows the reason in the cursor's caption, and a finger has
 * no cursor. Everywhere else, nothing.
 */
fun Modifier.explainsWhenDisabled(enabled: Boolean, reason: String?): Modifier = composed {
    val note = LocalReasonNote.current
    if (enabled || reason == null || note == null || !LocalTouchFirst.current) {
        Modifier
    } else {
        this.then(
            Modifier.clickable(
                interactionSource = androidx.compose.runtime.remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                indication = null,
            ) { note(reason) },
        )
    }
}

/**
 * On a touch screen, a finger's press here lets go of the text field that has the
 * keyboard (touch swarm, rec 10): the deck and the inspector are where a hand goes
 * when typing is done, and the soft keyboard otherwise stays up over half the
 * window through everything that follows. Nothing is consumed, so the press still
 * does what it does. The pool's cards are not wrapped — a tap there keeps typing,
 * so a query can be refined.
 */
fun Modifier.releasesTypingOnFinger(): Modifier = composed {
    val touch = LocalTouchFirst.current
    val typing = LocalTextFocus.current
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    if (!touch) {
        Modifier
    } else {
        this.then(
            Modifier.pointerInput(Unit) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                        if (event.type == androidx.compose.ui.input.pointer.PointerEventType.Press &&
                            event.changes.any { it.byFinger } && typing?.any == true
                        ) {
                            focus.clearFocus()
                        }
                    }
                }
            },
        )
    }
}

/**
 * A press here — mouse or finger — lets go of the text field that has the keyboard (1.0.78, kai: "if I
 * typed into the command bar … and wanted to click outside of it and do an action, it would be stuck
 * trying to type"). On a desktop nothing else takes focus from a field, so without this a click on the
 * duel table leaves every key typing. Nothing is consumed: the press still does what it does. Put it
 * only on surfaces with no text field of their own.
 */
fun Modifier.releasesTyping(): Modifier = composed {
    val typing = LocalTextFocus.current
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    this.then(
        Modifier.pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                    if (event.type == androidx.compose.ui.input.pointer.PointerEventType.Press && typing?.any == true) focus.clearFocus()
                }
            }
        },
    )
}

/** Whether a keyboard is attached: always on the desk; on a tablet, only with a keyboard cover or a paired one. */
val LocalHardwareKeyboard = androidx.compose.runtime.compositionLocalOf { true }

/**
 * `clickable` for the kit, with one rule a finger needs (touch swarm, rec 23):
 * a finger's click must be a tap. Compose fires a click on the lift however long
 * the press lasted, so a left thumb gripping the tablet's corner rested on the
 * rail's Search, Settings and theme, and fired one of them when it let go; a thumb
 * on a dialog's scrim cancelled the dialog. Here a finger that stayed down longer
 * than the hold and a little more, or travelled past the slop, fires nothing —
 * [DeskTouch.isTap], the rule the cards use, so chrome and cards agree on what a
 * tap is. A mouse is unchanged.
 */
fun Modifier.muClickable(
    enabled: Boolean = true,
    interactionSource: androidx.compose.foundation.interaction.MutableInteractionSource? = null,
    /** What it is to a screen reader (Phase I, I.3): a button, a tab… — none says nothing more than "can be pressed". */
    role: androidx.compose.ui.semantics.Role? = null,
    onClick: () -> Unit,
): Modifier = composed {
    val source = interactionSource ?: androidx.compose.runtime.remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    this
        .restingFingerFiresNothing()
        .clickable(enabled = enabled, interactionSource = source, indication = null, role = role, onClick = onClick)
}

/** The lift of a finger that rested rather than tapped is spent before anything below hears it (rec 23). */
fun Modifier.restingFingerFiresNothing(): Modifier = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        if (!down.byFinger) return@awaitEachGesture
        val hold = DeskTouch.holdMs(viewConfiguration.longPressTimeoutMillis)
        var travel = 0f
        while (true) {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            val change = event.changes.firstOrNull { it.id == down.id } ?: break
            travel = maxOf(travel, (change.position - down.position).getDistance())
            if (!change.pressed) {
                val tap = DeskTouch.isTap(
                    down.uptimeMillis, change.uptimeMillis, travel, viewConfiguration.touchSlop, hold,
                )
                if (!tap) change.consume()
                break
            }
        }
    }
}

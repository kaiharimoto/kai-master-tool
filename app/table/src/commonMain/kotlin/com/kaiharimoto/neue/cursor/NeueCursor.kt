package com.kaiharimoto.neue.cursor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusEventModifierNode
import androidx.compose.ui.focus.FocusState
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.PointerInputEventHandler
import androidx.compose.ui.input.pointer.SuspendingPointerInputModifierNode
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.DelegatingNode
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.SemanticsModifierNode
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.invalidateSemantics
import androidx.compose.ui.node.requireDensity
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.input.CursorBox
import com.kaiharimoto.mastertool.core.input.CursorBusy
import com.kaiharimoto.mastertool.core.input.CursorCaption
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.CursorTarget
import com.kaiharimoto.mastertool.core.input.TriangleCursor
import com.kaiharimoto.mastertool.core.input.TriangleCursor.Pointer
import com.kaiharimoto.neue.ai.chessy.ChessyInk
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/**
 * Neue UI's cursor (`docs/neue-ui/CURSOR.md`, NEUE-UI §8): **a triangle, its caption bare type** — kai's, replacing Crop
 * caption. The arithmetic is `core/input/TriangleCursor.kt`, tested there.
 *
 * Compose has no DOM to read, so a target says what it is with [cursor] — the Compose form of the kit's `data-cursor*`
 * hooks — and Compose's own hit testing decides which targets the pointer is over, so a dialog or a drawer occludes what
 * is under it exactly as it does for a click.
 *
 * **What it costs.** Where the platform can show a custom pointer ([CursorImages]), the triangle is the system's own: the
 * shell sets it ([CursorIconBox]) and a pointer crossing a still page asks the app for no frame at all. The app draws only
 * the caption ([CursorLayer]), which stands by its target and is written here only when it must move — a new target, new
 * words, or a wide target's pointer a whole line from where its caption was placed. Everything that changes on each move
 * ([position] aside, which only the drawn fallback and Chessy's paw read in a draw) is a plain field. Where the platform
 * cannot show one (the studio, headless), the layer draws the triangle itself, in a layer of its own that redraws alone.
 *
 * One per window, installed by the shell.
 */
class NeueCursor {
    /**
     * Where the pointer is, in window pixels, or null while it is out of the window. A state, written on every move, so
     * Ai's eyes (which poll it) and Chessy's room (which draws by it) can follow it; read in a draw nowhere else, so the
     * writes ask for no frame.
     */
    var position by mutableStateOf<Offset?>(null)

    /** A mouse button is held. Plain: what it changes is [pointer]. */
    var pressed: Boolean = false
        private set

    /** A long job: busy overrides every other state while it is set. */
    var busy: CursorBusy? = null
        private set

    internal val hovered = mutableListOf<CursorHook>()
    internal val tips = mutableListOf<TipHook>()

    /** A drag or a text target held under the button: the state stays until it is let go. */
    internal var locked: CursorHook? = null

    /** The pointer the system shows (or the layer draws). Written only when it changes. */
    var pointer by mutableStateOf(Pointer.SOLID)
        private set

    /** What the caption shows and where, or null; written only when it must move (see the class's comment). */
    internal var shown by mutableStateOf<Shown?>(null)

    /** Chessy's paw is drawn in place of the triangle (her room). */
    internal var paw by mutableStateOf(false)

    /** The control the keys are on, for the focus mark (§6.6), while the keys led last. */
    internal var focusMark by mutableStateOf<Rect?>(null)

    /**
     * Whether the app draws the triangle itself, because the platform cannot show it as its own pointer. Decided once;
     * the studio may set it to measure either way.
     */
    var drawsTriangle by mutableStateOf(!CursorImages.available)

    /** A card or a thing carried under the pointer: the carried thing is the pointer, and the triangle hides. */
    var carrying: Boolean = false
        set(value) {
            if (field != value) {
                field = value
                refresh()
            }
        }

    /** The window's density, for the arithmetic in dp: set by the layer. */
    internal var density: Float = 1f

    /**
     * How many frames the cursor itself has asked for: each write of a state its layer or the shell reads (the caption,
     * the pointer, the paw, the focus mark, and the pointer's place while the app draws the pointer). Plain; the studio's
     * sweep reads it (`CURSOR.md` §3).
     */
    var framesAsked: Long = 0L
        private set

    // What the caption was last placed for: a move that changes none of these draws nothing.
    private var placedHook: CursorHook? = null
    private var placedMode: CursorMode? = null
    private var placedWords: CursorCaption? = null
    private var placedBounds: Rect = Rect.Zero
    private var placedAt: Offset = Offset.Zero
    private var focused: CursorHook? = null
    private var keysLed = false

    /** `setCursorBusy(…)`. */
    fun setBusy(label: String? = null, pct: Float? = null) {
        busy = CursorBusy(label, pct)
        refresh()
    }

    fun clearBusy() {
        if (busy == null) return
        busy = null
        refresh()
    }

    /** The target under the pointer now: the locked one, else the innermost hovered. */
    internal fun under(at: Offset? = position): CursorHook? {
        locked?.let { return it }
        at ?: return null
        return TriangleCursor.innermost(hovered, at.x, at.y) { it.box() }
    }

    /** The state and the caption it would show, for the studio's log. */
    fun debugResolve(): Pair<CursorMode, String?> {
        val hook = under()
        val mode = TriangleCursor.modeOf(hook?.target(), busy)
        return mode to shown?.words?.shown?.let { "“$it”" }
    }

    /** The target under the pointer, by identity, for the studio's sweep. */
    fun debugTarget(): Any? = under()

    /** The window's pointer watcher reports here, on every event. */
    fun moved(at: Offset?, buttonsDown: Boolean) {
        if (position != at) {
            position = at
            if (drawsTriangle || paw) framesAsked++
        }
        if (buttonsDown && !pressed) {
            pressed = true
            keysLed = false
            focusMark = null
            val hook = under(at)
            val mode = TriangleCursor.modeOf(hook?.target(), busy)
            if (mode == CursorMode.DRAG || mode == CursorMode.TEXT || hook?.holdOnPress == true) locked = hook
        } else if (!buttonsDown && pressed) {
            pressed = false
            locked = null
        }
        refresh()
    }

    /** A key was pressed: the keys lead, and the focus mark shows where they are (§6.6). */
    fun keyed() {
        if (keysLed) return
        keysLed = true
        showFocus()
    }

    internal fun focusChanged(hook: CursorHook, focused: Boolean) {
        if (focused) this.focused = hook else if (this.focused === hook) this.focused = null
        showFocus()
    }

    internal fun focusMoved(hook: CursorHook) {
        if (hook === focused) showFocus()
    }

    private fun showFocus() {
        val f = focused
        val rect = if (keysLed && f != null) f.bounds else null
        if (rect != focusMark) {
            focusMark = rect
            framesAsked++
        }
    }

    /**
     * Works out the pointer and the caption from where the pointer is and what it is over, and writes either only when it
     * changes. Called on every pointer event, on a target entered or left, and when a target under the pointer changes.
     */
    internal fun refresh() {
        val at = position
        val hook = under(at)
        val target = hook?.target()
        val mode = TriangleCursor.modeOf(target, busy)
        val next = TriangleCursor.pointerOf(mode, target, pressed, hidden = carrying)
        if (next != pointer) {
            pointer = next
            framesAsked++
        }
        val isPaw = mode == CursorMode.PAW
        if (isPaw != paw) {
            paw = isPaw
            framesAsked++
        }
        if (at == null || carrying) {
            place(null, null, null, Rect.Zero, Offset.Zero, null)
            return
        }
        val s = density
        val dp = target?.let { t -> t.copy(bounds = CursorBox(t.bounds.x / s, t.bounds.y / s, t.bounds.w / s, t.bounds.h / s), fontSize = t.fontSize / s) }
        val tip = if (dp?.caption == null) TriangleCursor.innermost(tips, at.x, at.y) { it.box() }?.words else null
        val words = TriangleCursor.caption(mode, dp, busy, tip)
        if (words == null) {
            place(null, null, null, Rect.Zero, Offset.Zero, null)
            return
        }
        val byPointer = TriangleCursor.byPointer(mode, dp)
        val bounds = hook?.bounds ?: Rect.Zero
        val same = hook === placedHook && mode == placedMode && words == placedWords && shown != null
        if (same && (if (byPointer) !TriangleCursor.stepped(placedAt.x / s, placedAt.y / s, at.x / s, at.y / s) else bounds == placedBounds)) return
        // A target's caption starts where the pointer came in; a wide one's where the pointer is now.
        val anchor = if (!byPointer && hook === placedHook && mode == placedMode) placedAt else at
        place(hook, mode, words, bounds, anchor, Shown(words, dp?.bounds?.takeIf { !byPointer }, anchor.x / s, anchor.y / s, quiet = mode == CursorMode.NO, overArt = target?.emphasis == true))
    }

    private fun place(hook: CursorHook?, mode: CursorMode?, words: CursorCaption?, bounds: Rect, at: Offset, next: Shown?) {
        placedHook = hook
        placedMode = mode
        placedWords = words
        placedBounds = bounds
        placedAt = at
        if (next != shown) {
            shown = next
            framesAsked++
        }
    }

    companion object {
        /**
         * The system pointer, hidden: a one-pixel transparent image. Where the toolkit cannot make one (headless, as the
         * studio runs), the normal arrow.
         */
        val BLANK: PointerIcon by lazy { blankPointerIcon() }
    }
}

/** Crop caption's holder, by its old name, for the branches that name it (PLAN slice 8 deletes the alias). */
typealias FamilyCursor = NeueCursor

/** What the caption layer draws: the words, the target's box in dp when it stands at its foot, the pointer in dp. */
internal data class Shown(
    val words: CursorCaption,
    val target: CursorBox?,
    val x: Float,
    val y: Float,
    val quiet: Boolean,
    val overArt: Boolean,
)

/** A target the cursor knows about: what it is, and where it is. Plain fields: the cursor reads them when it resolves. */
internal class CursorHook {
    var holdOnPress = false
    var spec = CursorTarget(CursorMode.DEFAULT, NO_BOX)
    var bounds = Rect.Zero

    fun box(): CursorBox = CursorBox(bounds.left, bounds.top, bounds.width, bounds.height)

    fun target(): CursorTarget = spec.copy(bounds = box())
}

/** A tip round a target: its words, and where it is. */
internal class TipHook {
    var words: String = ""
    var bounds = Rect.Zero
    fun box(): CursorBox = CursorBox(bounds.left, bounds.top, bounds.width, bounds.height)
}

private val NO_BOX = CursorBox(0f, 0f, 0f, 0f)

val LocalCursor = staticCompositionLocalOf<NeueCursor?> { null }

/**
 * What the pointer means over this element — the kit's `data-cursor` hooks.
 *
 * - [mode]: `data-cursor`. A disabled control is [CursorMode.NO].
 * - [caption]: `data-cursor-caption`, what a press does: `Open it large · Hold`.
 * - [label]: `aria-label`, captioned only when [showsWords] is false; always its name to a screen reader.
 * - [reason]: `data-cursor-reason`, why a disabled control is disabled.
 * - [value]: `data-cursor-value`, a drag's live value as people read it: `3 modules`.
 * - [fontSize], [singleLine], [focused]: what a text field's caret needs.
 * - [slider]: a horizontal range.
 * - [emphasis]: a card: its caption stands by the pointer, paper edged in ink.
 *
 * A modifier node (1.0.92), not `composed {}`: two calls with the same words are equal, so what wears one (every card)
 * can skip recomposing, and nothing here is read in composition.
 */
fun Modifier.cursor(
    mode: CursorMode,
    caption: String? = null,
    label: String? = null,
    showsWords: Boolean = false,
    reason: String? = null,
    value: String? = null,
    fontSize: TextUnit = 14.sp,
    singleLine: Boolean = true,
    focused: Boolean = false,
    slider: Boolean = false,
    emphasis: Boolean = false,
    /** Keep the cursor on this target while the button is held, as a drag does: a thing carried under the pointer. */
    holdOnPress: Boolean = false,
): Modifier = this then CursorElement(
    CursorWords(mode, caption, label, showsWords, reason, value, fontSize, singleLine, focused, slider, emphasis),
    holdOnPress,
)

/** Everything a target says about itself, as given: its font size still in its own unit. */
private data class CursorWords(
    val mode: CursorMode,
    val caption: String?,
    val label: String?,
    val showsWords: Boolean,
    val reason: String?,
    val value: String?,
    val fontSize: TextUnit,
    val singleLine: Boolean,
    val focused: Boolean,
    val slider: Boolean,
    val emphasis: Boolean,
) {
    /** The target at [density]: a font size not in sp is the kit's 14 sp. */
    fun spec(density: Density): CursorTarget = CursorTarget(
        mode = mode,
        bounds = NO_BOX,
        caption = caption,
        label = label,
        showsWords = showsWords,
        reason = reason,
        value = value,
        fontSize = with(density) { if (fontSize.isSp) fontSize.toPx() else 14.sp.toPx() },
        singleLine = singleLine,
        focused = focused,
        slider = slider,
        emphasis = emphasis,
    )
}

private data class CursorElement(val words: CursorWords, val holdOnPress: Boolean) : ModifierNodeElement<CursorNode>() {
    override fun create() = CursorNode(words, holdOnPress)

    override fun update(node: CursorNode) = node.update(words, holdOnPress)

    override fun InspectorInfo.inspectableProperties() {
        name = "cursor"
        properties["words"] = words
        properties["holdOnPress"] = holdOnPress
    }
}

/**
 * A target's hook: hovered as Compose's hit testing sees it, its bounds kept as it is placed, its focus reported for the
 * focus mark, and let go of as it leaves.
 */
private class CursorNode(
    private var words: CursorWords,
    private var holdOnPress: Boolean,
) : DelegatingNode(), CompositionLocalConsumerModifierNode, GlobalPositionAwareModifierNode, SemanticsModifierNode, FocusEventModifierNode {
    private var cursor: NeueCursor? = null
    private var hook = CursorHook()

    /** The density the spec was worked out at: a new one (the scale setting) works it out again. */
    private var specDensity = Float.NaN
    private var specFontScale = Float.NaN
    private var hasFocus = false

    // Nothing here draws, measures or places: an update has nothing to invalidate.
    override val shouldAutoInvalidate: Boolean get() = false

    init {
        delegate(
            SuspendingPointerInputModifierNode(
                PointerInputEventHandler {
                    val cursor = cursor ?: return@PointerInputEventHandler
                    // Hover, as Compose's hit testing sees it: what occludes a click occludes this.
                    awaitPointerEventScope {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            val hook = hook
                            when (event.type) {
                                PointerEventType.Exit -> if (cursor.hovered.remove(hook)) cursor.refresh()
                                else -> if (hook !in cursor.hovered) {
                                    cursor.hovered.add(hook)
                                    cursor.refresh()
                                }
                            }
                        }
                    }
                },
            ),
        )
    }

    override fun onAttach() {
        cursor = currentValueOf(LocalCursor)
        hook.holdOnPress = holdOnPress
        respec(force = true)
    }

    fun update(words: CursorWords, holdOnPress: Boolean) {
        val changed = words != this.words
        this.words = words
        this.holdOnPress = holdOnPress
        hook.holdOnPress = holdOnPress
        if (changed && isAttached) {
            respec(force = true)
            invalidateSemantics()
            if (isUnder()) cursor?.refresh()
        }
    }

    private fun isUnder(): Boolean = cursor?.let { hook in it.hovered || it.locked === hook } == true

    /**
     * What a screen reader hears of the target (Phase I, I.3): the kit's `aria-label` is [CursorWords.label], so a target
     * that shows no words is named by it, and a control disabled for a reason says the reason. One declaration serves the
     * cursor and the reader, so they never drift.
     */
    override fun SemanticsPropertyReceiver.applySemantics() {
        val w = words
        if (!w.showsWords && w.mode != CursorMode.TEXT) w.label?.let { contentDescription = it }
        if (w.mode == CursorMode.NO) w.reason?.let { stateDescription = it }
        else w.value?.let { stateDescription = it }
    }

    /** The spec, worked out again when the words or the density changed. */
    private fun respec(force: Boolean) {
        val density = requireDensity()
        if (!force && density.density == specDensity && density.fontScale == specFontScale) return
        specDensity = density.density
        specFontScale = density.fontScale
        hook.spec = words.spec(density)
    }

    override fun onGloballyPositioned(coordinates: LayoutCoordinates) {
        // A new density moves everything, so it is seen here.
        respec(force = false)
        val bounds = coordinates.boundsInWindow()
        if (bounds == hook.bounds) return
        hook.bounds = bounds
        val cursor = cursor ?: return
        if (isUnder()) cursor.refresh()
        if (hasFocus) cursor.focusMoved(hook)
    }

    override fun onFocusEvent(focusState: FocusState) {
        // The focus mark (§6.6) is a control's, never a field's: a field's own mark is its caret.
        val now = focusState.isFocused && words.mode != CursorMode.TEXT
        if (now == hasFocus) return
        hasFocus = now
        cursor?.focusChanged(hook, now)
    }

    private fun letGo() {
        val cursor = cursor ?: return
        var changed = cursor.hovered.remove(hook)
        if (cursor.locked === hook) {
            cursor.locked = null
            changed = true
        }
        if (hasFocus) {
            hasFocus = false
            cursor.focusChanged(hook, false)
        }
        if (changed) cursor.refresh()
    }

    override fun onReset() {
        // Reused for another item (a lazy list's): a new target, as a new composition had.
        letGo()
        hook = CursorHook().also { it.holdOnPress = holdOnPress }
        respec(force = true)
    }

    override fun onDetach() {
        letGo()
        cursor = null
    }
}

/** A clickable thing: captioned with [caption] (or [label] when it shows no words), half strength and [reason] when not [enabled]. */
fun Modifier.cursorPointer(
    caption: String? = null,
    label: String? = null,
    showsWords: Boolean = false,
    enabled: Boolean = true,
    reason: String? = null,
    /** A card: its caption stands by the pointer, paper edged in ink, to read on any art. */
    emphasis: Boolean = false,
    holdOnPress: Boolean = false,
): Modifier = cursor(
    mode = if (enabled) CursorMode.POINTER else CursorMode.NO,
    caption = caption,
    label = label,
    showsWords = showsWords,
    reason = reason,
    emphasis = emphasis,
    holdOnPress = holdOnPress,
)

/**
 * A tip round what it wraps (NEUE-UI §6.9): its [words] (and [keys], `Ctrl E`) become the cursor's caption over anything
 * inside that says nothing of its own — `Export the deck · Ctrl E`. It draws nothing itself.
 */
fun Modifier.cursorTip(words: String, keys: String? = null): Modifier =
    this then TipElement(if (keys.isNullOrBlank()) words else "$words · $keys")

private data class TipElement(val words: String) : ModifierNodeElement<TipNode>() {
    override fun create() = TipNode(words)
    override fun update(node: TipNode) = node.update(words)
    override fun InspectorInfo.inspectableProperties() {
        name = "cursorTip"
        properties["words"] = words
    }
}

private class TipNode(words: String) : DelegatingNode(), CompositionLocalConsumerModifierNode, GlobalPositionAwareModifierNode {
    private var cursor: NeueCursor? = null
    private val tip = TipHook().also { it.words = words }
    override val shouldAutoInvalidate: Boolean get() = false

    init {
        delegate(
            SuspendingPointerInputModifierNode(
                PointerInputEventHandler {
                    val cursor = cursor ?: return@PointerInputEventHandler
                    awaitPointerEventScope {
                        while (true) {
                            val event = awaitPointerEvent(PointerEventPass.Initial)
                            when (event.type) {
                                PointerEventType.Exit -> if (cursor.tips.remove(tip)) cursor.refresh()
                                else -> if (tip !in cursor.tips) {
                                    cursor.tips.add(tip)
                                    cursor.refresh()
                                }
                            }
                        }
                    }
                },
            ),
        )
    }

    fun update(words: String) {
        if (words == tip.words) return
        tip.words = words
        if (cursor?.tips?.contains(tip) == true) cursor?.refresh()
    }

    override fun onAttach() {
        cursor = currentValueOf(LocalCursor)
    }

    override fun onGloballyPositioned(coordinates: LayoutCoordinates) {
        tip.bounds = coordinates.boundsInWindow()
    }

    override fun onDetach() {
        cursor?.let { if (it.tips.remove(tip)) it.refresh() }
        cursor = null
    }
}

/**
 * The window's root, wearing the cursor's pointer for everything inside it (over every child's own icon). Its own scope:
 * when the pointer changes (a press, a field entered) only this recomposes; [content] is skipped.
 */
@Composable
fun CursorIconBox(cursor: NeueCursor, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val icon = CursorImages.iconFor(cursor.pointer, cursor.drawsTriangle)
    Box(modifier.pointerHoverIcon(icon, overrideDescendants = true), content = content)
}

/**
 * Draws what the app draws of the cursor, last in the window, taking no input: the caption (bare type, Label, by its
 * target), the focus mark (§6.6), and — only where the platform cannot show the triangle as its pointer, or in Chessy's
 * room — the pointer itself, in a layer of its own so a move redraws that layer alone.
 */
@Composable
fun CursorLayer(cursor: NeueCursor, modifier: Modifier = Modifier) {
    val c = Nu.colors
    val fonts = LocalNuFonts.current
    val measurer = rememberTextMeasurer()
    val style = remember(fonts) { NuType.label(fonts) }
    val triangle = remember { trianglePath() }
    val mark = remember { focusPath() }
    Canvas(
        modifier
            .fillMaxSize()
            .onSizeChanged { cursor.refresh() }
            .graphicsLayer(),
    ) {
        cursor.density = density
        cursor.focusMark?.let { r ->
            val (x, y) = TriangleCursor.focusAt(CursorBox(r.left / density, r.top / density, r.width / density, r.height / density))
            translate(x * density, y * density) { scale(density, density, pivot = Offset.Zero) { drawPath(mark, c.ink) } }
        }
        val shown = cursor.shown ?: return@Canvas
        drawCaption(shown, measurer, style, c.ink, c.quiet, c.paper)
    }
    if (cursor.drawsTriangle || cursor.paw) {
        Canvas(Modifier.fillMaxSize().graphicsLayer()) {
            val at = cursor.position ?: return@Canvas
            val pointer = cursor.pointer
            if (cursor.paw) {
                // Chessy's petting mode: a paw in place of the triangle (kai), her ink file draws it.
                with(ChessyInk) { drawPaw(at, density, cursor.pressed, c.ink, c.paper) }
                return@Canvas
            }
            drawPointer(pointer, at, triangle, c.ink, c.paper)
        }
    }
}

/**
 * The caption: Label in ink (quiet when it says why something is off) with a paper halo round each glyph, so it reads over a
 * dense column; over a card, paper with an ink edge round each glyph.
 */
private fun DrawScope.drawCaption(shown: Shown, measurer: androidx.compose.ui.text.TextMeasurer, style: TextStyle, ink: Color, quiet: Color, paper: Color) {
    val layout = measurer.measure(shown.words.shown, style)
    val s = density
    val (x, y) = TriangleCursor.captionAt(
        shown.target,
        byPointer = shown.target == null,
        x = shown.x,
        y = shown.y,
        capW = layout.size.width / s,
        capH = layout.size.height / s,
        windowWidth = size.width / s,
        windowHeight = size.height / s,
    )
    val at = Offset(x * s, y * s)
    if (shown.overArt) {
        drawText(layout, color = ink, topLeft = at, drawStyle = Stroke(width = 2f * s * TriangleCursor.EDGE))
        drawText(layout, color = paper, topLeft = at)
    } else {
        // The halo: each glyph's outline stroked in the ground's colour, half of it outside the letter, then the letter.
        drawText(layout, color = paper, topLeft = at, drawStyle = Stroke(width = 2f * s * TriangleCursor.HALO, join = StrokeJoin.Round))
        drawText(layout, color = if (shown.quiet) quiet else ink, topLeft = at)
    }
}

/** The pointer, drawn by the app where the system cannot show it: the same drawing the system's images are made of. */
private fun DrawScope.drawPointer(pointer: Pointer, at: Offset, triangle: Path, ink: Color, paper: Color) {
    val s = density
    when (pointer) {
        Pointer.HIDDEN, Pointer.SYSTEM -> return
        Pointer.CARET -> translate(at.x, at.y) {
            val h = TriangleCursor.CARET_H * s
            drawRect(ink, Offset(-s / 2f, -h / 2f), androidx.compose.ui.geometry.Size(s, h))
            val cap = Path().apply {
                moveTo(0f, -h / 2f - TriangleCursor.CARET_CAP * s)
                lineTo(TriangleCursor.CARET_CAP * s / 2f, -h / 2f)
                lineTo(-TriangleCursor.CARET_CAP * s / 2f, -h / 2f)
                close()
            }
            drawPath(cap, ink)
        }
        Pointer.RESIZE_H, Pointer.RESIZE_V -> translate(at.x, at.y) {
            val half = TriangleCursor.WIDTH * s / 2f
            val gap = 2f * s
            val horizontal = pointer == Pointer.RESIZE_H
            for (dir in listOf(-1f, 1f)) {
                val p = Path().apply {
                    if (horizontal) {
                        moveTo(dir * (gap + half * 1.4f), 0f); lineTo(dir * gap, -half); lineTo(dir * gap, half)
                    } else {
                        moveTo(0f, dir * (gap + half * 1.4f)); lineTo(-half, dir * gap); lineTo(half, dir * gap)
                    }
                    close()
                }
                drawPath(p, paper)
                drawPath(p, ink, style = Stroke(TriangleCursor.EDGE * s))
            }
        }
        // One cached path in dp, scaled as it is drawn: a move allocates nothing.
        else -> translate(at.x, at.y) {
            scale(s, s, pivot = Offset.Zero) {
                val alpha = if (pointer == Pointer.HALF) 0.5f else 1f
                if (pointer == Pointer.HOLLOW) {
                    drawPath(triangle, ink, style = Stroke(TriangleCursor.HOLLOW))
                } else {
                    drawPath(triangle, paper, alpha = alpha, style = Fill)
                    drawPath(triangle, ink, alpha = alpha, style = Stroke(TriangleCursor.EDGE))
                }
            }
        }
    }
}

/** The triangle's path in dp, tip at the origin. */
private fun trianglePath(): Path = polygon(TriangleCursor.triangle())

private fun focusPath(): Path = polygon(TriangleCursor.focusMark())

private fun polygon(points: FloatArray): Path = Path().apply {
    moveTo(points[0], points[1])
    var i = 2
    while (i < points.size) {
        lineTo(points[i], points[i + 1])
        i += 2
    }
    close()
}

/** The system pointer, hidden, where a platform can hide it; else its normal pointer. */
internal expect fun blankPointerIcon(): PointerIcon

/**
 * The triangle as the platform's own pointer, one image per [Pointer] state (CURSOR.md says which platforms can):
 * [available] is false where none can be made, and the layer draws it instead.
 */
internal expect object CursorImages {
    val available: Boolean

    /** The platform's image for [pointer], or null where there is none. */
    fun icon(pointer: Pointer): PointerIcon?
}

/** The icon the shell wears for [pointer]: the platform's image, or the hidden pointer while the app draws its own. */
internal fun CursorImages.iconFor(pointer: Pointer, drawn: Boolean): PointerIcon = when {
    pointer == Pointer.SYSTEM -> PointerIcon.Default
    drawn -> NeueCursor.BLANK
    else -> icon(pointer) ?: NeueCursor.BLANK
}

package com.kaiharimoto.neue.kit

import androidx.compose.foundation.layout.imePadding
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.onFocusedBoundsChanged
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import androidx.compose.ui.input.key.key
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import com.kaiharimoto.neue.cursor.LocalCursor
import com.kaiharimoto.neue.cursor.cursorTip
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuMotion
import kotlin.math.roundToInt

/**
 * A tip (§6.9): words about what is under the pointer. On the desk it is **the cursor's caption** — one place beside the
 * pointer for words about what is under it, `Export the deck · Ctrl E` — so it draws nothing of its own. Where there is no
 * cursor (the Lounge's page), it stands on a ground of paper, no edge, opening [above] near the window's foot. On a touch
 * screen nothing: a control's words are its label.
 */
@Composable
fun Tip(text: String, modifier: Modifier = Modifier, kbd: String? = null, above: Boolean = false, content: @Composable () -> Unit) {
    if (LocalCursor.current != null) {
        val keys = kbd?.takeIf { LocalHardwareKeyboard.current }
        Box(modifier.cursorTip(text, keys)) { content() }
        return
    }
    PlatformTip(
        tooltip = {
            Row(
                Modifier.widthIn(max = 320.dp).holdOver().padding(horizontal = MENU_INSET, vertical = NuGrid.unit * 2),
                horizontalArrangement = Arrangement.spacedBy(WORD_PAD),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Words(text)
                if (kbd != null) Keys(kbd)
            }
        },
        modifier = modifier,
        above = above,
        content = content,
    )
}

/**
 * Where a platform shows a tooltip: on the desktop a hover of 300 ms, under the
 * component (or [above] it); on a touch screen nothing — a long-press there is
 * the card's, and a control's words are its label.
 */
@Composable
internal expect fun PlatformTip(tooltip: @Composable () -> Unit, modifier: Modifier, above: Boolean, content: @Composable () -> Unit)

/** The text fields' own right-click menu, where a platform has one (the desktop's, drawn as a family menu). */
@Composable
expect fun ProvideTextMenus(content: @Composable () -> Unit)

/**
 * One entry in a context menu. A null [onClick] is a group label. [reason] says why a disabled one is. [chosen] is the
 * option in force, set in Medium (a select's list). [separatorBefore] is half a line of space before it (§6.9).
 */
data class MenuEntry(
    val label: String,
    val hint: String? = null,
    val danger: Boolean = false,
    val enabled: Boolean = true,
    val separatorBefore: Boolean = false,
    val reason: String? = null,
    val chosen: Boolean = false,
    val onClick: (() -> Unit)? = null,
)

/** A menu open at a point in the window, one at a time. [beneath] hears where a press that closes it fell; most menus spend it. */
data class MenuSpec(val at: Offset, val entries: List<MenuEntry>, val beneath: ((Offset) -> Unit)? = null)

/**
 * Something anchored above the page but inside the window's own layer: a
 * select's list. A Compose `Popup` draws above everything in the window, the
 * family cursor included, and the family cursor must stay over the kit's own
 * menus (`CURSOR.md`, Rules) — so menus open here, and the cursor is drawn after.
 */
class Overlays {
    internal var layer by mutableStateOf<Anchored?>(null)

    fun show(at: Offset, onDismiss: () -> Unit, content: @Composable () -> Unit) {
        layer = Anchored(at, onDismiss, content)
    }

    /** Closes what is open. Returns false when nothing was, so Esc can fall through. */
    fun dismiss(): Boolean {
        val open = layer ?: return false
        layer = null
        open.onDismiss()
        return true
    }

    val isOpen: Boolean get() = layer != null

    /**
     * Every [NuDialog] on screen, the newest last (the red team, 2026-10): a dialog registers itself, so
     * Esc and Android's Back close it whoever opened it. Before, only the dialogs `hasTop` listed were on
     * the chain, and Back closed the page or left the app with the rest still up.
     */
    internal val dialogs = mutableStateListOf<OpenDialog>()

    /** Closes the newest dialog. Returns false when none is open. */
    fun dismissDialog(): Boolean {
        val open = dialogs.lastOrNull() ?: return false
        open.dismiss()
        return true
    }

    val dialogOpen: Boolean get() = dialogs.isNotEmpty()
}

/** One open dialog; compared by identity, so two alike are two entries. */
internal class OpenDialog(val dismiss: () -> Unit)

internal class Anchored(val at: Offset, val onDismiss: () -> Unit, val content: @Composable () -> Unit)

val LocalOverlays = staticCompositionLocalOf<Overlays?> { null }

/** The window's anchored layer: whatever [Overlays.show] opened, over the page and under the cursor. */
@Composable
fun OverlayLayer(overlays: Overlays) {
    val open = overlays.layer ?: return
    AnchoredBox(open.at, { overlays.dismiss() }) { open.content() }
}

/**
 * [content] at [at] in the window, kept inside it, over a transparent layer
 * that closes it on a press anywhere else — the press is spent on closing.
 */
@Composable
fun AnchoredBox(at: Offset, onDismiss: () -> Unit, beneath: ((Offset) -> Unit)? = null, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize()) {
        Box(
            Modifier.fillMaxSize().pointerInput(beneath) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent()
                        if (event.type == PointerEventType.Press) {
                            event.changes.forEach { it.consume() }
                            onDismiss()
                            beneath?.invoke(event.changes.first().position)
                        }
                    }
                }
            },
        )
        Layout(content = content, modifier = Modifier.fillMaxSize()) { measurables, constraints ->
            val placed = measurables.map { it.measure(Constraints(maxWidth = constraints.maxWidth, maxHeight = constraints.maxHeight)) }
            layout(constraints.maxWidth, constraints.maxHeight) {
                placed.forEach { p ->
                    val x = at.x.toInt().coerceIn(0, (constraints.maxWidth - p.width).coerceAtLeast(0))
                    val y = if (at.y + p.height > constraints.maxHeight) (constraints.maxHeight - p.height).coerceAtLeast(0) else at.y.toInt()
                    p.place(x, y)
                }
            }
        }
    }
}

/** The window's menu (§6.9): on a ground, in its own layer, one at a time. */
@Composable
fun MenuLayer(spec: MenuSpec?, onDismiss: () -> Unit) {
    if (spec == null) return
    // In the window's own layer rather than a Popup, so the cursor is drawn over it.
    // Esc reaches it through the window's key handler (NeueState.dismissTop).
    // Taller than the window (a phone lying down, v1.3.5), the menu scrolls inside it.
    AnchoredBox(spec.at, onDismiss, spec.beneath) { Box(Modifier.verticalScroll(rememberScrollState())) { Menu(spec.entries, onDismiss) } }
}

/**
 * A menu (§6.9): entries as lines of words on a ground of paper that reaches a gutter past them, with **no edge**. The
 * entry under the pointer is the one the cursor's caption names; nothing on the entry changes. Groups are half a line
 * apart ([MenuEntry.separatorBefore]); a group's name and an entry's key or hint stand in Label quiet; the chosen entry is
 * in Medium. A disabled entry is quiet and the cursor says why.
 */
@Composable
fun Menu(entries: List<MenuEntry>, onDismiss: () -> Unit, modifier: Modifier = Modifier.widthIn(min = MENU_MIN, max = 320.dp)) {
    val keys = LocalHardwareKeyboard.current
    Column(Modifier.holdOver().padding(horizontal = MENU_INSET - WORD_PAD, vertical = NuGrid.unit * 2).then(modifier)) {
        entries.forEachIndexed { i, entry ->
            if (entry.separatorBefore && i > 0) Spacer(Modifier.height(NuGrid.line / 2))
            val click = entry.onClick
            if (click == null) {
                Label(entry.label, Modifier.padding(start = WORD_PAD, end = WORD_PAD, top = if (i > 0) NuGrid.unit * 2 else 0.dp), quiet = true)
            } else {
                MenuRow(
                    text = entry.label,
                    // A key is said only where there are keys (B1277).
                    hint = entry.hint?.takeIf { keys || it !in CHORDS },
                    danger = entry.danger,
                    enabled = entry.enabled,
                    reason = entry.reason,
                    selected = entry.chosen,
                    last = true,
                    onClick = { onDismiss(); click() },
                )
            }
        }
    }
}

/** Every key the app answers to, as a menu writes it. */
private val CHORDS by lazy { DeskShortcuts.all.mapTo(HashSet()) { DeskShortcuts.kbd(it.chord) } }

/** Swallows clicks so nothing under an overlay reacts. */
private fun Modifier.blockClicks() = pointerInput(Unit) {
    awaitPointerEventScope { while (true) awaitPointerEvent() }
}

/** The room under which a dialog's words have none left between its title and its actions. */
private val LOW = 260.dp

/** What a body that scrolls itself is given there, about what a phone lying down gives it with no keyboard. */
private val LOW_BODY = 240.dp

/** About what stands round a dialog's body: its margins, its title, a line or two of description and its actions. */
private val AROUND = 200.dp

/**
 * A dialog (§6.10): **words on a paper field** over the veil. The page recedes behind it and the dialog stands on an
 * opaque field of the paper colour a margin wider than its words (kai, 2026-12-08) — no edge, no shadow, no radius, no
 * close button (Esc, Back and a press on the veil close it, as before). Its title in Title, its words in Text, its actions
 * at the foot on the right, the one to press last and in Medium. Five modules of words wide by default.
 *
 * It fits any window (the phone, v1.3.5): never wider than the window less a margin each side, never taller than it; the
 * body scrolls between the title and the footer, which stay on screen, and the footer's actions wrap onto a second
 * line rather than run off the edge. [scrolls] is false for a body that scrolls itself (a lazy grid) at a height it sets;
 * that height is capped by the window all the same. In a window under [LOW] all of it scrolls, title and footer too, and a
 * body that scrolls itself has [LOW_BODY] at the most.
 *
 * [least] is the least height a body of several parts that scrolls itself can be used in (Ai's brain, Replays). In a window that
 * leaves less for it, by about what a title, a line of description and a footer take, all of it scrolls round a body a third as
 * tall again.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun NuDialog(
    title: String,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    width: Dp = NuGrid.span(5),
    description: String? = null,
    footer: (@Composable RowScope.() -> Unit)? = null,
    scrolls: Boolean = true,
    least: Dp = 0.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val overlays = LocalOverlays.current
    val dismissNow by rememberUpdatedState(onDismiss)
    DisposableEffect(overlays) {
        val open = OpenDialog { dismissNow() }
        overlays?.dialogs?.add(open)
        onDispose { overlays?.dialogs?.remove(open) }
    }
    BoxWithConstraints(
        Modifier.fillMaxSize().recede()
            .muClickable(onClick = onDismiss)
            // A dialog's field stays above the soft keyboard (touch swarm, rec 10).
            .imePadding(),
        contentAlignment = Alignment.Center,
    ) {
        // In what scrolls there is no end to the height, and the middle would be given none of it (B1188): the window's is taken there.
        val tall = if (constraints.hasBoundedHeight) maxHeight else with(LocalDensity.current) { LocalWindowInfo.current.containerSize.height.toDp() }
        val phone = maxWidth < 600.dp
        val margin = if (phone) NuGrid.phoneMargin else NuGrid.margin
        val fitted = minOf(width, maxWidth - margin * 2)
        // The dialog stands on paper (kai, 2026-12-08): an opaque field of the paper colour a margin wider than its words,
        // no edge, no shadow, no radius, so a busy page behind (the duel's zones, a full deck) never runs through them.
        val field = margin
        // Where a soft keyboard leaves too little of the window, the title and the actions go with what they stand round:
        // between them its words had no room at all on a phone lying down.
        val letters = LocalDensity.current.fontScale
        val low = tall < LOW || (least > 0.dp && tall < (least + AROUND) * letters)
        val lowBody = maxOf(LOW_BODY, least * letters * (4f / 3f))
        val rows = rememberScrollState()
        // The field with the keys is brought back into sight as the dialog turns low, where a keyboard comes in one step (Android
        // before 11): what scrolls is another box from then on, which keeps no field in sight that it did not show before.
        val held = remember { arrayOfNulls<LayoutCoordinates>(2) }
        LaunchedEffect(low) {
            if (!low) return@LaunchedEffect
            withFrameNanos { }
            val (field, all) = held
            if (field?.isAttached == true && all?.isAttached == true) {
                val at = all.localBoundingBoxOf(field, clipBounds = false)
                val to = rows.value.toFloat().coerceIn(minOf(at.bottom - rows.viewportSize, at.top), at.top)
                rows.scrollTo(to.roundToInt())
            }
        }
        Column(
            modifier
                .width(fitted + field * 2)
                .heightIn(max = (tall - margin * 2 + field * 2).coerceAtMost(tall).coerceAtLeast(120.dp))
                // A press on the dialog's own words is the dialog's, never the veil's.
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                .hold()
                // By its margins it is scrolled past a list of its own, which has no end a finger soon comes to.
                .then(if (low) Modifier.verticalScroll(rows) else Modifier)
                .onPlaced { held[1] = it }
                .onFocusedBoundsChanged { held[0] = it }
                .padding(field),
        ) {
            Title(title, maxLines = 2)
            Column(
                if (low) Modifier else Modifier.weight(1f, fill = false).let { if (scrolls) it.verticalScroll(rows) else it },
            ) {
                if (description != null) Words(description, Modifier.padding(top = NuGrid.unit * 2), maxLines = 6)
                Column(
                    Modifier.padding(top = NuGrid.line).then(if (low && !scrolls) Modifier.heightIn(max = lowBody) else Modifier),
                    content = content,
                )
            }
            if (footer != null) {
                FlowRow(
                    Modifier.fillMaxWidth().padding(top = NuGrid.line),
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2, Alignment.End),
                    verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                ) { footer() }
            }
        }
    }
}

/**
 * A drawer (§6.10): the same as a dialog, its words from the window's right edge, a pane wide, over the veil. It appears
 * as the veil fades in (chrome never moves, §5), and Esc closes it (the window's key handler, through `DISMISS`).
 */
@Composable
fun BoxScope.NuDrawer(
    visible: Boolean,
    onDismiss: () -> Unit,
    header: @Composable ColumnScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    AnimatedVisibility(visible, enter = fadeIn(tween(NuMotion.FAST)), exit = fadeOut(tween(NuMotion.FAST))) {
        Box(Modifier.fillMaxSize()) {
            Box(Modifier.fillMaxSize().recede().muClickable(onClick = onDismiss))
            Box(Modifier.fillMaxHeight().fillMaxWidth(0.85f).widthIn(max = 800.dp).align(Alignment.CenterEnd), contentAlignment = Alignment.CenterEnd) {
                Column(
                    Modifier
                        .fillMaxHeight()
                        .widthIn(max = 800.dp)
                        .fillMaxWidth()
                        .blockClicks(),
                ) {
                    Row(Modifier.fillMaxWidth().padding(start = NuGrid.margin, end = NuGrid.unit * 2, top = NuGrid.margin, bottom = NuGrid.line), verticalAlignment = Alignment.Top) {
                        Column(Modifier.weight(1f)) { header() }
                        Glyph("×", onDismiss, label = "Close")
                    }
                    content()
                }
            }
        }
    }
}

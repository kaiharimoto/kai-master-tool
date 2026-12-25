package com.kaiharimoto.neue.world.browser

import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isTertiaryPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Icon
import com.kaiharimoto.mastertool.core.world.desk.PageLead
import com.kaiharimoto.mastertool.core.world.desk.Tab
import com.kaiharimoto.mastertool.core.world.desk.TabStrip
import com.kaiharimoto.mastertool.core.world.desk.TabTitles
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.world.CardChip
import com.kaiharimoto.neue.world.desk.deskTarget
import java.text.SimpleDateFormat
import java.util.Date
import kotlin.math.roundToInt

/*
 * Tabs anyone can tell apart at a glance (kai: "the tabs names are all truncated so it's hard to tell which tab is which,
 * so we need to also integrate a visually intuitive solution to tell which tab is which"; READABILITY.md §4), in Neue
 * UI's words (NEUE-UI §6.5, §12: the strip is chrome):
 *
 * - each tab its number (`Ctrl 1`–`Ctrl 9`) in quiet Label, the art of the card it is about where it is about one
 *   (`PageLead`), and a title of the words that tell it from its neighbours (`TabTitles`), the tab shown in Medium and
 *   the rest in quiet — tabs never narrower than `TabStrip.MIN_W`; past the room, whole tabs and a count;
 * - Ai's mark, a `•` before the title where Ai changed a tab not shown;
 * - a group's pages side by side, a gutter of space where another run's begin;
 * - a pointer resting on a tab (a held finger) shows the page itself, small, with its whole title and where it came from;
 * - the count opens every tab as pictures, searched, closed and reordered there.
 */

/** A page drawn as a picture of itself: no avatar targets reported, no hand reaching inside. */
internal val LocalPagePreview = staticCompositionLocalOf { false }

private val CLOCK = SimpleDateFormat("HH:mm")

/** What the strip, the preview and the overview say of a tab; [glyph] is its kind's icon, kept for the page's own paint. */
internal data class TabFace(val title: String, val glyph: Icon, val card: String?, val source: String)

@Composable
internal fun tabFace(h: NeueHolders, t: Tab): TabFace {
    val w = h.world.open
    val a = t.parsed
    val board = (a as? WorldAddress.Board)?.let { w?.board(it.id) }
    return remember(t.address, board) {
        TabFace(pageTitle(h, a), pageGlyph(h, a), board?.let(PageLead::card), pageSource(h, a))
    }
}

/** Where a page came from, in a line: `from openings.js · 17:35`. */
internal fun pageSource(h: NeueHolders, a: WorldAddress): String = when (a) {
    is WorldAddress.Board -> h.world.open?.board(a.id)?.let { b ->
        val run = runOf(h, b.id)
        val at = run?.t ?: b.updated.takeIf { it > 0 }
        listOfNotNull(b.source?.let { "from $it" }, at?.let { (if (run != null) "ran " else "pinned ") + CLOCK.format(Date(it)) }).joinToString(" · ").ifEmpty { "a page of this world" }
    } ?: "taken down"
    is WorldAddress.Home -> "every page of this world"
    is WorldAddress.File -> a.path
    is WorldAddress.Run -> "a run · " + CLOCK.format(Date(a.t))
    is WorldAddress.Instrument -> "an instrument"
    is WorldAddress.App -> "an app"
    is WorldAddress.Unknown -> a.raw
}

/** The tab strip's height: room for the body tier and a card's art. */
internal val TAB_H = 36.dp

/** About how wide a character of the body tier is, to give [TabTitles.short] its room. */
private const val CHAR_DP = 7.1f

/** The tabs (§4): whole tabs as wide as the room allows and never narrower than a readable title, `+`, and the count. */
@Composable
fun BrowserTabStrip(h: NeueHolders, modifier: Modifier = Modifier, onPeek: (String?) -> Unit = {}, onOverview: () -> Unit = {}) {
    val browser = h.world.browser
    val tabs = browser.tabs
    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            .height(TAB_H)
            .deskTarget(h, BuiltInApp.BROWSER.id, Anchor.TABS),
    ) {
        val fit = TabStrip.fit(maxWidth.value.toDouble(), tabs.tabs.size)
        // The first tab shown: kept while the selected one is in view, moved the least that brings it in. Plain, not state:
        // where the window stood is only ever read to decide where it stands next.
        val first = remember { intArrayOf(0) }
        val selected = tabs.tabs.indexOfFirst { it.id == tabs.selected }
        val start = TabStrip.follow(first[0], selected, fit.shown, tabs.tabs.size)
        first[0] = start
        val shown = tabs.tabs.subList(start, (start + fit.shown).coerceAtMost(tabs.tabs.size))
        val titles = tabs.tabs.map { pageTitle(h, it.parsed) }
        Row(Modifier.fillMaxHeight(), verticalAlignment = Alignment.CenterVertically) {
            shown.forEachIndexed { k, t ->
                val i = start + k
                key(t.id) { TabCell(h, t, i, t.id == tabs.selected, fit.width.dp, tabs.startsGroup(i), titles, onPeek) }
            }
            Tip("A new tab", kbd = "Ctrl T") {
                Glyph("+", { browser.open() }, label = "New tab", modifier = Modifier.width(TabStrip.NEW_W.dp))
            }
            Box(Modifier.weight(1f))
            AllTabs(tabs.tabs.size, fit.hidden, onOverview)
        }
    }
}

/** The count of every tab, and how many the strip leaves out, with `…`: opens them all as pictures. */
@Composable
private fun AllTabs(count: Int, hidden: Int, onClick: () -> Unit) {
    Tip(if (hidden > 0) "$hidden more — every tab, as pictures" else "Every tab, as pictures") {
        Box(Modifier.width(TabStrip.LIST_W.dp).fillMaxHeight(), contentAlignment = Alignment.Center) {
            Action(if (hidden > 0) "+$hidden" else "$count", onClick, opens = true, caption = "All tabs")
        }
    }
}

@Composable
private fun TabCell(h: NeueHolders, t: Tab, index: Int, selected: Boolean, width: Dp, groupStart: Boolean, titles: List<String>, onPeek: (String?) -> Unit) {
    val browser = h.world.browser
    val phone = LocalPhone.current
    val source = remember { MutableInteractionSource() }
    val hot by source.collectIsHotAsState()
    val face = tabFace(h, t)
    // A pointer resting on a tab shows its page, small, after a moment; leaving it puts the picture away.
    LaunchedEffect(hot) {
        if (hot) {
            kotlinx.coroutines.delay(PEEK_AFTER_MS)
            onPeek(t.id)
        } else if (browser.peek == t.id) {
            onPeek(null)
        }
    }
    val closes = hot || selected || phone
    // Another run's pages begin here: a gutter of space before the tab, where a rule stood (NEUE-UI §6.13).
    val lead = if (groupStart && !selected) 20f else 8f
    val room = width.value - lead - 4f - (if (index < 9) 16f else 0f) - (if (t.mark) 12f else 0f) - (if (face.card != null) 19f else 0f) - (if (closes) 24f else 0f)
    val short = remember(face.title, titles, room) { TabTitles.short(face.title, (room / CHAR_DP).toInt(), titles - face.title) }
    val f = LocalNuFonts.current
    val c = Nu.colors
    Tip(face.title + " · " + face.source) {
        Row(
            Modifier
                .width(width)
                .fillMaxHeight()
                .onGloballyPositioned { browser.tabX[t.id] = it.boundsInParent().left }
                .deskTarget(h, BuiltInApp.BROWSER.id, Anchor.TAB, t.id)
                .hoverable(source)
                .cursorPointer(caption = if (selected) null else "Show", label = face.title, showsWords = true)
                .onPointer(PointerEventType.Press) { e -> if (e.buttons.isTertiaryPressed) browser.close(t.id) }
                .onContextMenu { onPeek(t.id) }
                .muClickable(interactionSource = source, role = androidx.compose.ui.semantics.Role.Tab) { onPeek(null); browser.select(t.id) }
                .padding(start = lead.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (index < 9) Label("${index + 1}", Modifier.width(10.dp), quiet = true)
            // Ai changed it while it was not shown: a bullet before the title, never taking much of its room.
            if (t.mark) Label("•")
            face.card?.let { CardChip(h, it, 13.dp) }
            // The tab shown in Medium ink, the rest in Regular quiet (NEUE-UI §6.5).
            NuText(short, Modifier.weight(1f), style = if (selected) NuType.textMedium(f) else NuType.text(f), color = if (selected) c.ink else c.quiet, maxLines = 1)
            // × on the tab in view and the one under the pointer (always, to a finger); the others give its room to the title.
            if (closes) Glyph("×", { browser.close(t.id) }, label = "Close tab")
        }
    }
}

private const val PEEK_AFTER_MS = 450L

/** The preview of a tab's page under the strip: the page, small, its whole title and where it came from. */
@Composable
internal fun TabPeek(h: NeueHolders, t: Tab, x: Float, onShow: () -> Unit) {
    val face = tabFace(h, t)
    Column(
        Modifier
            // Under its tab, held inside the window: a tab at the right end opens its picture leftwards.
            .layout { m, c ->
                val p = m.measure(Constraints())
                val px = x.roundToInt().coerceIn(0, (c.maxWidth - p.width).coerceAtLeast(0))
                layout(p.width, p.height) { p.place(px, TAB_H.roundToPx() + 2) }
            }
            .width(PEEK_W)
            // It stands over the page on the ground held for it, no edge (NEUE-UI §6.9).
            .holdOver()
            .cursorPointer(caption = "Show")
            .muClickable(onClick = onShow),
    ) {
        PagePreview(h, t.parsed, PEEK_W, PEEK_W * 0.6f, scale = 0.4f)
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                face.card?.let { CardChip(h, it, 18.dp) }
                Words(face.title, Modifier.weight(1f), maxLines = 3)
            }
            Words(face.source, quiet = true, maxLines = 1)
        }
    }
}

private val PEEK_W = 300.dp

/**
 * A page as a picture: [PageAt] laid out at the size a window would give it and drawn at a fraction, through one layer,
 * so it is drawn again only when the page changes (never a frame loop). Nothing inside it reports to the avatar or answers
 * a hand.
 */
@Composable
internal fun PagePreview(h: NeueHolders, a: WorldAddress, width: Dp, height: Dp, scale: Float = 0.32f) {
    Box(Modifier.size(width, height).clipToBounds()) {
        CompositionLocalProvider(LocalPagePreview provides true) {
            Layout(
                content = {
                    Box(Modifier.graphicsLayer { scaleX = scale; scaleY = scale; transformOrigin = TransformOrigin(0f, 0f) }) { PageAt(h, a) }
                },
            ) { measurables, _ ->
                val w = (width.toPx() / scale).roundToInt()
                val ht = (height.toPx() / scale).roundToInt()
                val p = measurables.first().measure(Constraints.fixed(w, ht))
                layout(width.roundToPx(), height.roundToPx()) { p.place(0, 0) }
            }
        }
        // A sheet over the picture: the page's own buttons never hear a hand here.
        Box(Modifier.matchParentSize().pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } })
    }
}

/**
 * Every tab as a picture (the strip's count): its page small, its number, glyph and card, its whole title and where it
 * came from; grouped by what made them, a quiet label over each group. Typing searches the titles and addresses; ✕
 * closes a tab; a picture dragged onto another takes its place.
 */
@Composable
internal fun TabOverview(h: NeueHolders, onDone: () -> Unit) {
    val browser = h.world.browser
    val tabs = browser.tabs.tabs
    var query by remember { mutableStateOf("") }
    val faces = tabs.map { tabFace(h, it) }
    val shown = tabs.indices.filter { i ->
        val q = query.trim().lowercase()
        q.isEmpty() || faces[i].title.lowercase().contains(q) || tabs[i].address.lowercase().contains(q) || faces[i].card?.lowercase()?.contains(q) == true
    }
    val bounds = remember { mutableStateMapOf<String, Rect>() }
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 10.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Label("${tabs.size} tabs", quiet = true)
            Field(query, { query = it }, Modifier.weight(1f), placeholder = "Find a tab by its title, its card or its address")
            Glyph("×", onDone, label = "Back to the page")
        }
        BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
            val across = ((maxWidth - 32.dp) / (CARD_W + 16.dp)).toInt().coerceAtLeast(1)
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                if (shown.isEmpty()) Words("No tab has “${query.trim()}” in its title, card or address.", quiet = true)
                // Groups in tab order: a run of tabs made by one thing is one group (none while searching).
                val groups = if (query.isBlank()) shown.fold(mutableListOf<MutableList<Int>>()) { acc, i ->
                    if (acc.isEmpty() || browser.tabs.startsGroup(i)) acc += mutableListOf(i) else acc.last() += i
                    acc
                } else listOf(shown).filter { it.isNotEmpty() }
                groups.forEach { g ->
                    val lead = tabs[g.first()]
                    if (query.isBlank() && lead.group != null) Label(groupLabel(faces[g.first()].source, g.size))
                    g.chunked(across).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                            row.forEach { i ->
                                key(tabs[i].id) {
                                    OverviewCard(h, tabs[i], i, faces[i], tabs[i].id == browser.tabs.selected, query.isBlank(), bounds, onDone)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A group's label: what made it, and how many pages. */
private fun groupLabel(source: String, n: Int): String = source.substringBefore(" · ran").substringBefore(" · pinned").ifBlank { "Pages" } + " · $n page" + if (n == 1) "" else "s"

private val CARD_W = 236.dp

@Composable
private fun OverviewCard(
    h: NeueHolders,
    t: Tab,
    index: Int,
    face: TabFace,
    selected: Boolean,
    reorders: Boolean,
    bounds: MutableMap<String, Rect>,
    onDone: () -> Unit,
) {
    val browser = h.world.browser
    // Where the hand has carried the picture: state read only in the layout phase (`offset {}`), so a drag never recomposes.
    var drag by remember { mutableStateOf(Offset.Zero) }
    var dragging by remember { mutableStateOf(false) }
    val at = remember { arrayOf(Rect.Zero) }
    Column(
        Modifier
            .width(CARD_W)
            .zIndex(if (dragging) 1f else 0f)
            .offset { IntOffset(drag.x.roundToInt(), drag.y.roundToInt()) }
            .onGloballyPositioned { if (!dragging) { at[0] = it.windowBounds(); bounds[t.id] = at[0] } }
            // A picture carried over the others stands on the ground held for it; at rest, it is known by what it shows.
            .then(if (dragging) Modifier.holdOver() else Modifier)
            .cursorPointer(caption = if (reorders) "Show, or drag to move" else "Show")
            .let { m ->
                if (!reorders) m else m.pointerInput(t.id) {
                    detectDragGestures(
                        onDragStart = { dragging = true },
                        onDragEnd = {
                            val centre = at[0].center + drag
                            val to = bounds.entries.minByOrNull { (_, r) -> (r.center - centre).getDistance() }?.key
                            drag = Offset.Zero
                            dragging = false
                            val target = browser.tabs.tabs.indexOfFirst { it.id == to }
                            if (to != null && to != t.id && target >= 0) browser.move(t.id, target)
                        },
                        onDragCancel = { drag = Offset.Zero; dragging = false },
                    ) { change, d ->
                        change.consume()
                        drag += d
                    }
                }
            }
            .muClickable { browser.select(t.id); onDone() },
    ) {
        PagePreview(h, t.parsed, CARD_W, CARD_W * 0.58f, scale = 0.26f)
        Column(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (index < 9) Label("${index + 1}", quiet = true)
                if (t.mark) Label("•")
                face.card?.let { CardChip(h, it, 14.dp) }
                Box(Modifier.weight(1f))
                if (t.kept) Label("Kept", quiet = true)
                Glyph("×", { browser.close(t.id) }, label = "Close tab")
            }
            // The tab shown in Medium (NEUE-UI §6.5).
            Words(face.title, medium = selected, maxLines = 2)
            Words(face.source, quiet = true, maxLines = 1)
        }
    }
}

/** This node's bounds in the window, for the overview's drop: the nearest picture's centre takes the dragged tab's place. */
private fun androidx.compose.ui.layout.LayoutCoordinates.windowBounds(): Rect {
    val p = localToWindow(Offset.Zero)
    return Rect(p, Size(size.width.toFloat(), size.height.toFloat()))
}

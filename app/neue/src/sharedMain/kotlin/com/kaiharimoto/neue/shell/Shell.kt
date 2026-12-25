package com.kaiharimoto.neue.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPoint
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.offline.WorkReadout
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.chessy.chessySpot
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.WithLetters
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.fittedLetters
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid

/** What the title bar reports on the right: a status in micro caps, with a square that breathes while it is true. */
data class ShellStatus(val text: String, val running: Boolean)

/**
 * The window's one bar (NEUE-UI §7, board `01-builder`): two lines high, no rule under it. From the margin, where you are —
 * the page's numeral in Label and its name in Text, which open the index; then the page's subject in Title from the deck's
 * pane edge ([BarSlot.edgePx], else three modules in), so the title and the deck below it start on one edge; then the
 * page's actions, in groups two gutters apart; what the app is fetching, the update, Ai's face and Full screen.
 *
 * A page's subject and actions come by [content] (the builder, the duel, the World) or by the bar's slot, where
 * [PageHeader][com.kaiharimoto.neue.pages.PageHeader] puts them. [edged] says the content starts with a subject that
 * stands on the edge.
 */
@Composable
fun TitleBar(
    neue: NeueState,
    update: String?,
    onUpdate: () -> Unit,
    onImmersive: () -> Unit = {},
    modifier: Modifier = Modifier,
    work: WorkReadout? = null,
    onWork: () -> Unit = {},
    /** Before the bar's own switches: the assistant's (1.0.43). */
    trailing: @Composable () -> Unit = {},
    /** Full screen; a page whose own row carries it (Duel, 1.0.78) leaves it out. Auto zen is in Settings (1.0.88). */
    switches: Boolean = true,
    /** The content's first item is the page's subject, set on the deck's edge. */
    edged: Boolean = false,
    content: @Composable RowScope.(narrow: Boolean) -> Unit = {},
) {
    val c = Nu.colors
    val slot = LocalBarSlot.current
    val claim = slot?.shown
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val narrow = maxWidth < 1500.dp
        val width = maxWidth
        val tight = edged && width < 900.dp
        // No ground of its own: the bar stands on the window's (Material's moves under it, MATERIAL.md §1); out over the page in
        // immersive mode, the column that slides it holds it.
        Row(
            Modifier
                .fillMaxWidth()
                .height(NuGrid.bar)
                .padding(horizontal = if (tight) NuGrid.phoneMargin else NuGrid.margin),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tight) NuGrid.phoneGutter else NuGrid.gutter),
        ) {
            // Keep the pane alignment where there is room. On a small tablet that blank third
            // of the bar would crowd the deck name, Guide and the update off the end.
            val onEdge = edged || claim?.subject != null
            val edgeLimit = if (edged) minOf(width / 3, width - 1136.dp) else width / 3
            Box(if (onEdge) Modifier.toEdge(slot, edgeLimit, if (!neue.indexStands || neue.phone) 0.dp else if (neue.touchFirst) NuGrid.strip else NuGrid.rail) else Modifier) {
                Place(neue)
            }
            if (claim != null) {
                // The subject takes what the actions leave, its words at its start: one weight in the row, so no share is
                // left empty at the bar's end.
                Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                    // What stands after a long name has its room first (B301).
                    claim.subject?.let { Title(it, if (claim.after != null) Modifier.weight(1f, fill = false) else Modifier, maxLines = 1) }
                    claim.detail?.let { Label(it, quiet = true) }
                    claim.after?.invoke(this)
                }
                claim.actions?.let { actions -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) { actions() } }
            } else {
                content(narrow)
            }
            if (work != null) {
                if (!tight) BarGap()
                Tip(work.detail) {
                    Box(Modifier.cursorPointer(caption = "Settings →").muClickable(onClick = onWork)) {
                        Working(if (narrow) "" else work.label, work.figure)
                    }
                }
            }
            if (update != null) {
                if (!tight) BarGap()
                Tip("A newer build is ready. Click to read what changed and install it") {
                    Action(if (edged && narrow) "Update" else "Update $update", onUpdate, primary = true, opens = true, caption = "Update to $update")
                }
            }
            if (!tight) BarGap()
            trailing()
            if (switches) {
                val label = if (neue.immersive) "Leave full screen" else "Full screen"
                Tip(label, kbd = DeskShortcuts.chordFor(DeskAction.IMMERSIVE)?.let(DeskShortcuts::kbd)) {
                    // Instrument Sans carries the outward diagonal. Turn it inward to return.
                    Glyph("↗", onImmersive, label, Modifier.rotate(if (neue.immersive) 180f else 0f))
                }
            }
        }
    }
}

/**
 * Between two groups of a bar's actions (NEUE-UI §7): nothing, standing between
 * two of the bar's gutters, so the groups are two gutters apart and the words in a group one.
 */
@Composable
fun BarGap() = Space()

/**
 * Where you are, from the margin: the page's numeral in Label and its name in Text, alone (kai, 2026-12-08: "top left corner
 * doesnt need the logo. just 01 builder title is good, otherwise its redundant with the ai icon"). A press on it opens the
 * index — or, with the index standing beside the page, goes home to the builder — as the logo's did (kai, 1.0.89).
 */
@Composable
private fun Place(neue: NeueState) {
    val does = when {
        neue.indexStands -> "Go to the Builder"
        neue.railHeld -> "Fold the index"
        else -> "Open the index"
    }
    Row(
        Modifier
            // Its words are on show; to a screen reader it says where you are and what the press does.
            .cursorPointer(caption = if (neue.indexStands) "Builder →" else if (neue.railHeld) "Fold the index" else "The index", label = "${neue.page.title}: $does")
            .muClickable(role = Role.Button) { if (neue.indexStands) neue.go(Page.BUILDER) else neue.railHeld = !neue.railHeld },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
    ) {
        neue.page.numeral?.let { Label(it.toString().padStart(2, '0')) }
        Words(neue.page.title, maxLines = 1)
    }
}

/**
 * Widens where-you-are so what follows starts on the page's edge: the deck's pane ([BarSlot.edgePx]), else the margin, three
 * modules and a pane's gap (400 on the boards), after what of the [index] stands beside the page: the rail, or a tablet's strip. Read in layout, so the pane moving costs
 * a layout. The shell caps this blank space at [limit] to keep the actions in view.
 */
private fun Modifier.toEdge(slot: BarSlot?, limit: Dp, index: Dp): Modifier = layout { m, cons ->
    val p = m.measure(cons.copy(minWidth = 0))
    val fallback = (NuGrid.margin + NuGrid.span(3) + NuGrid.pane + index).toPx()
    val edge = slot?.edgePx?.takeIf { it > 0f } ?: fallback
    val want = (edge - NuGrid.margin.toPx() - NuGrid.gutter.toPx()).toInt().coerceAtMost(limit.roundToPx())
    val w = maxOf(p.width, want).coerceAtMost(cons.maxWidth)
    layout(w, p.height) { p.place(0, 0) }
}

/**
 * The index rail (NEUE-UI §7): two modules of the pages, each its numeral in Label and its name in Text, the page you are
 * on in Medium — no rules, no inverted row, no arrow sliding in. What is being fetched, Search, Settings, the look, Keys
 * and Pin stand at its foot, and the version, quiet.
 */
@Composable
fun Rail(
    neue: NeueState,
    version: String,
    counts: Map<Page, String>,
    modifier: Modifier = Modifier,
    status: ShellStatus? = null,
    art: String? = null,
) {
    if (neue.touchFirst) {
        IndexStrip(neue, counts, modifier, status)
        return
    }
    Column(
        modifier
            .width(NuGrid.rail)
            .fillMaxHeight()
            .hold()
            .padding(vertical = NuGrid.unit * 3),
    ) {
        Page.entries.filter { it.numeral != null }.forEach { page ->
            RailRow(page, neue.page == page, counts[page]) { neue.go(page) }
        }
        Box(Modifier.weight(1f))
        // The art's line stood inside the pool's block, and so showed only while the pool synced: it stands on its own.
        if (status != null || art != null) {
            Column(Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin, vertical = NuGrid.unit * 3), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                // What the app is fetching, when it is: the card pool, the full-size art.
                if (status != null) Working(status.text)
                if (art != null) Working(art)
            }
        }
        Row(
            Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin - NuGrid.unit * 2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Tip("Search cards, decks and every action", kbd = DeskShortcuts.chordFor(DeskAction.PALETTE)?.let(DeskShortcuts::kbd), above = true) {
                Action("Search", { neue.paletteOpen = true })
            }
            Box(Modifier.weight(1f))
            Keys(DeskShortcuts.chordFor(DeskAction.PALETTE)?.let(DeskShortcuts::kbd) ?: "Ctrl K", Modifier.padding(end = NuGrid.unit * 2))
        }
        RailRow(Page.SETTINGS, neue.page == Page.SETTINGS, null) { neue.go(Page.SETTINGS) }
        Row(
            Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin - NuGrid.unit * 2, vertical = NuGrid.unit * 2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Light and dark, by name: the look to go to (kai, 1.0.15, was a sun and a moon).
            val paper = neue.prefs.theme == NeueTheme.PAPER
            Tip(if (paper) "Switch to Dark" else "Switch to Light", kbd = DeskShortcuts.chordFor(DeskAction.TOGGLE_THEME)?.let(DeskShortcuts::kbd), above = true) {
                Action(if (paper) "Dark" else "Light", neue::toggleTheme)
            }
            Action("Keys", { neue.helpOpen = true })
            // A tablet's index is always out: pinning means nothing there (touch swarm, rec 27).
            if (!neue.immersive && !neue.touchFirst) {
                Tip(if (neue.prefs.railPinned) "Fold the index away until the pointer reaches the left edge" else "Keep the index out", above = true) {
                    Action(if (neue.prefs.railPinned) "Unpin" else "Pin", { neue.update { it.copy(railPinned = !it.railPinned) } })
                }
            }
            Box(Modifier.weight(1f))
            Label("v$version", Modifier.padding(end = NuGrid.unit * 2), quiet = true)
        }
    }
}

@Composable
private fun RailRow(page: Page, active: Boolean, count: String?, onClick: () -> Unit) {
    val chord = when (page) {
        Page.DECKS -> DeskAction.GO_DECKS
        Page.BUILDER -> DeskAction.GO_BUILDER
        Page.SIDING -> DeskAction.GO_SIDING
        Page.FORMAT -> DeskAction.GO_FORMAT
        Page.PREP -> DeskAction.GO_PREP
        Page.PRESENT -> DeskAction.GO_PRESENT
        Page.DUEL -> DeskAction.GO_DUEL
        Page.WORLD -> DeskAction.GO_WORLD
        Page.SHOOTOUT -> DeskAction.GO_SHOOTOUT
        Page.MAPPER -> DeskAction.GO_MAPPER
        Page.SETTINGS -> DeskAction.GO_SETTINGS
    }.let { DeskShortcuts.chordFor(it)?.let(DeskShortcuts::kbd) }
    Tip(page.title, kbd = chord) {
        Row(
            Modifier
                .fillMaxWidth()
                .height(NuGrid.line + NuGrid.unit * 2)
                .chessySpot(ChessyPoint.page(page.name.lowercase()))
                .cursorPointer(caption = if (active) null else "${page.title} →", showsWords = true)
                .muClickable(onClick = onClick)
                .padding(horizontal = NuGrid.margin),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
        ) {
            // The numeral holds a column of its own, so every page's name starts on one edge; Settings, which has none,
            // starts at the margin with the rest of the rail's foot.
            if (page.numeral != null) {
                Box(Modifier.width(NuGrid.gutter + NuGrid.unit)) { Label(page.numeral.toString().padStart(2, '0'), quiet = !active) }
            }
            Words(page.title, Modifier.weight(1f), medium = active, maxLines = 1)
            if (count != null) Label(count, quiet = true)
        }
    }
}

/**
 * The index on a tablet (touch swarm, rec 1): a strip of numerals, [NuGrid.strip] wide, in place of the rail — which on a
 * 1280dp tablet took the deck's width for four rows of words. Every row is still a finger's square, in the same order as
 * the rail's; the page's own name is in the window's bar, and holding a numeral reads its name (rec 8). Its foot is words
 * in Label (NEUE-UI §3.3): `?`, `Search`, `Settings`, and the look to go to.
 */
@Composable
private fun IndexStrip(neue: NeueState, counts: Map<Page, String>, modifier: Modifier, status: ShellStatus?) =
    CompositionLocalProvider(LocalStripScale provides neue.prefs.textScaleOn(neue.touchFirst, neue.phone)) { IndexStripIn(neue, modifier, status) }

@Composable
private fun IndexStripIn(neue: NeueState, modifier: Modifier, status: ShellStatus?) {
    Column(
        modifier
            .width(NuGrid.strip)
            .fillMaxHeight()
            .hold(),
    ) {
        // The foot stays and the pages share what is left: ten pages and the foot are ~800 dp, and a 1280×800 tablet
        // has ~700 under the bar, so Settings and the theme were squeezed to nothing (the red team, 2026-10). The pages
        // give way to a finger's least row, 44 dp, before they scroll.
        val pages = Page.entries.filter { it.numeral != null }
        BoxWithConstraints(Modifier.weight(1f)) {
            val row = (maxHeight / pages.size).coerceIn(TouchMetrics.MIN_PITCH.dp, NuGrid.railRow)
            Column(Modifier.verticalScroll(rememberScrollState())) {
                pages.forEach { page ->
                    StripCell(page.title, neue.page == page, onClick = { neue.go(page) }, height = row) { active ->
                        StripWord(page.numeral!!.toString().padStart(2, '0'), active)
                    }
                }
            }
        }
        // The pool syncing, said as the desk's rail says work: a word, while it is true.
        if (status != null && status.running) {
            Box(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 3), contentAlignment = Alignment.Center) { Label("Sync", quiet = true) }
        }
        // The gestures, one tap away (touch swarm, rec 20): the desk's rail has its Keys.
        StripCell("Gestures", neue.helpOpen, onClick = { neue.helpOpen = true }) { active -> StripWord("?", active) }
        StripCell("Search", false, onClick = { neue.paletteOpen = true }) { StripWord("Search", false) }
        StripCell(Page.SETTINGS.title, neue.page == Page.SETTINGS, onClick = { neue.go(Page.SETTINGS) }) { active -> StripWord("Settings", active) }
        val paper = neue.prefs.theme == NeueTheme.PAPER
        StripCell(if (paper) "Switch to Dark" else "Switch to Light", false, onClick = neue::toggleTheme) { StripWord(if (paper) "Dark" else "Light", false) }
    }
}

/**
 * A word of the strip's: Label, ink when it is where you are, quiet otherwise. At the kit's own 12, never the tablet's larger
 * text: the strip is a finger's 56 wide, and "Settings" at the tablet's size took all of it, touching the window's edge
 * (the coordinator, 2026-12-08). Its cell keeps 4 dp each side.
 */
@Composable
private fun StripWord(text: String, active: Boolean) {
    WithLetters(LocalDensity.current.fontScale / LocalStripScale.current) {
        // Nor larger than the strip is wide, where the system's own letters are (B533).
        WithLetters(fittedLetters(listOf(text), NuGrid.strip - NuGrid.unit * 2)) { Label(text, quiet = !active, maxLines = 1) }
    }
}

/** The tablet's text size the strip's words undo, from the shell's preferences ([IndexStrip]). */
private val LocalStripScale = androidx.compose.runtime.staticCompositionLocalOf { 1f }

@Composable
private fun StripCell(name: String, active: Boolean, onClick: () -> Unit, height: Dp = NuGrid.railRow, content: @Composable (Boolean) -> Unit) {
    Tip(name) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(height)
                .cursorPointer(caption = name, label = name)
                .muClickable(onClick = onClick)
                .padding(horizontal = NuGrid.unit),
            contentAlignment = Alignment.Center,
        ) { content(active) }
    }
}

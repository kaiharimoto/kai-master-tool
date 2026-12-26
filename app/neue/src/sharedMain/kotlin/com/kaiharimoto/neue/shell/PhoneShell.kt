package com.kaiharimoto.neue.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.builder.DeckNameField
import com.kaiharimoto.neue.builder.GuideAction
import com.kaiharimoto.neue.builder.Standing
import com.kaiharimoto.neue.builder.UndoRedo
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.WithLetters
import com.kaiharimoto.neue.kit.fittedLetters
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf

/**
 * The phone's bar (v1.3.5): one 48dp line with nothing hidden off its end. The
 * desk's bar holds about 1400dp of tools; on a 412dp phone it ran off the edge,
 * and the Update pill with it — the app could not update itself. So this is a
 * different bar, not a squeezed copy: the page's name (or, in the builder, the
 * deck's, editable where it stands, with its standing), Guide, the
 * Update chip whenever there is one, and the overflow — which holds every tool
 * the desk's bar has.
 */
@Composable
fun PhoneBar(
    neue: NeueState,
    state: DeckBuilderState,
    update: String?,
    onUpdate: () -> Unit,
    onGuide: () -> Unit,
    menu: (Offset) -> List<MenuEntry>,
    modifier: Modifier = Modifier,
    working: Boolean = false,
    /** Ai's marquee while it is on (1.0.52), told whether the Update chip is taking room from it. */
    ai: (@Composable (narrow: Boolean) -> Unit)? = null,
    /** The page's own title in place of its numeral and name (Ai World's app, 1.1.x). */
    title: (@Composable RowScope.() -> Unit)? = null,
) {
    var moreAt by remember { mutableStateOf(Offset.Zero) }
    // Measure the trailing actions first. An update, a running sync and the assistant
    // can all be present at once, even on the smallest phone.
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = NuGrid.bar)
            .hold()
            .padding(start = NuGrid.phoneMargin, end = NuGrid.phoneMargin - NuGrid.unit * 2, top = NuGrid.unit, bottom = NuGrid.unit),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.phoneGutter),
    ) {
        if (neue.page == Page.BUILDER) {
            BoxWithConstraints(Modifier.weight(1f)) {
                val room = maxWidth / LocalDensity.current.fontScale.coerceAtLeast(1f)
                // Before the deck's name has no room, the guide gives way: Decks has it too.
                val name = NAME_LEAST * LocalDensity.current.fontScale.coerceAtLeast(1f)
                val guides = maxWidth >= NuType.widthOf("Guide", NuType.text(LocalNuFonts.current)) + NuGrid.unit * 4 + NuGrid.phoneGutter + name
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.phoneGutter)) {
                    Column(Modifier.weight(1f)) {
                        DeckNameField(state, Modifier.fillMaxWidth(), small = true)
                        if (working) Label("Sync", quiet = true) else Standing(state, neue, compact = true)
                    }
                    if (guides) GuideAction(state, onGuide)
                    // Both also live together at the start of More on a phone.
                    if (room >= 316.dp) UndoRedo(state)
                }
            }
        } else {
            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                if (title != null) {
                    title()
                } else {
                    neue.page.numeral?.let { Label(it.toString().padStart(2, '0'), quiet = true) }
                    Title(neue.page.title)
                }
            }
        }
        // The pool syncing: a word, while it is true.
        if (working && neue.page != Page.BUILDER) Label("Sync", quiet = true)
        if (update != null) {
            // Never in the overflow: an update is what a phone that cannot fit the bar missed.
            Tip("A newer build is ready: read what changed and install it") {
                Action("Update", onUpdate, primary = true, opens = true)
            }
        }
        // Never in the overflow either: shorter while the Update chip is out.
        if (ai != null) ai(update != null)
        Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
            Tip("Everything else: import, export, save, search, rotate, updates") {
                Action("More", { neue.menu = MenuSpec(moreAt, menu(moreAt)) }, opens = true)
            }
        }
    }
}

/** The least of the bar that the deck's name keeps, at the letters' own size: three of them and the dots. */
private val NAME_LEAST = 34.dp

/**
 * The pages a phone's tab bar holds, in the rail's order, Settings last. Shootout (1.1.2) is a thumb's page — a
 * trial is a glance and a swipe — so it has a tab; Present, Duel and Ai World are in the More menu.
 */
private val TABS = listOf(Page.BUILDER, Page.DECKS, Page.SIDING, Page.FORMAT, Page.PREP, Page.SHOOTOUT, Page.SETTINGS)

/**
 * The phone's index (v1.3.5, board `09-phone-builder`): the pages as tabs along the bottom, under the thumbs, on paper —
 * numeral in Label over name, the page you are on in Medium ink and the rest quiet. Each tab is as wide as its name
 * plus an equal share of what is left, so the words stand evenly apart at 360 dp and every press lands on a tab. Lying
 * down, they stand as a strip down the left ([vertical]), since there a row along the bottom is a row off every card's
 * height.
 */
@Composable
fun TabBar(neue: NeueState, modifier: Modifier = Modifier, vertical: Boolean = false, onSearch: () -> Unit = {}) {
    if (vertical) {
        // The strip's words no larger than it is wide, 2 dp either side (B533).
        val letters = minOf(fittedLetters(listOf("Search"), NuGrid.strip - 4.dp), fittedLetters(listOf(Page.SETTINGS.title), NuGrid.strip - 4.dp))
        Column(
            modifier
                .width(NuGrid.strip)
                .fillMaxHeight()
                .hold(),
        ) {
            // The tabs scroll and Search stays put: seven tabs and Search are 392 dp, and a phone on its side has
            // 270 to 320 under the bar, so Settings and Search had no height (the red team, 2026-10).
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                TABS.forEach { page ->
                    WithLetters(letters) { Tab(page, neue.page == page, Modifier.fillMaxWidth().height(48.dp), compact = true) { neue.go(page) } }
                }
            }
            Box(
                Modifier.fillMaxWidth().height(48.dp).cursorPointer(caption = "Search", label = "Search").muClickable(onClick = onSearch),
                contentAlignment = Alignment.Center,
            ) { WithLetters(letters) { Label("Search") } }
        }
        return
    }
    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            .height(PHONE_TABS)
            .hold()
            .padding(horizontal = NuGrid.unit * 2),
    ) {
        // The bar is as tall and as wide as it is: past the letters it was made for, they grow while every name is whole (B533).
        val asked = LocalDensity.current.fontScale
        val most = minOf(fittedLetters(TABS.map { it.title }, maxWidth - TAB_GAP * TABS.size), PHONE_TABS / TAB_WORDS)
        val letters = if (asked <= 1f) asked else most.coerceAtLeast(1f)
        WithLetters(letters) {
            val label = NuType.label(LocalNuFonts.current)
            val words = TABS.map { NuType.widthOf(it.title, label).value }
            // What is left, shared alike: the gutter as it was where the letters are the bar's own.
            val gap = if (letters <= 1f) NuGrid.gutter.value else ((maxWidth.value - words.sum()) / TABS.size).coerceIn(0f, NuGrid.gutter.value)
            Row(Modifier.fillMaxSize()) {
                TABS.forEachIndexed { i, page ->
                    Tab(page, neue.page == page, Modifier.weight(words[i] + gap).fillMaxHeight()) { neue.go(page) }
                }
            }
        }
    }
}

/** The least between two names of the tab bar. */
private val TAB_GAP = 4.dp

/** The bar's two lines of Label at the kit's own size, and 4 dp over and under them. */
private val TAB_WORDS = 40.dp

/** How tall the phone's tab bar is: a thumb's target, and the rail's row. */
val PHONE_TABS = 56.dp

@Composable
private fun Tab(page: Page, active: Boolean, modifier: Modifier, compact: Boolean = false, onClick: () -> Unit) {
    Column(
        modifier
            .cursorPointer(caption = if (active) null else "${page.title} →", label = page.title)
            .muClickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        // Settings has no numeral: an empty line in its place keeps every name on one line along the bottom.
        if (page.numeral != null) Label(page.numeral.toString().padStart(2, '0'), quiet = !active)
        else if (!compact) Spacer(Modifier.height(16.dp))
        // Lying down the strip is the numerals; Settings, which has none, is its name there.
        if (!compact || page.numeral == null) Label(page.title, quiet = !active)
    }
}

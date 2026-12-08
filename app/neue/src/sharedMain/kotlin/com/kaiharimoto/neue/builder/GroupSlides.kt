package com.kaiharimoto.neue.builder

import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuGrid
import androidx.compose.foundation.layout.heightIn
import com.kaiharimoto.neue.kit.collectIsHotAsState
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.GroupReport
import com.kaiharimoto.mastertool.core.deck.GroupStat
import com.kaiharimoto.mastertool.core.deck.GroupStats
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.animatedColor
import com.kaiharimoto.neue.kit.percent
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuMotion
import kotlinx.coroutines.delay
import com.kaiharimoto.neue.kit.Ambient

/** One slide: a title, and a bar per group with the number it stands for. */
private class Slide(val title: String, val note: String, val rows: (GroupReport) -> List<Bar>)

/** A group's bar; [second], when there is one, is drawn under it, fainter: the same group going second. */
private class Bar(val label: String, val color: Color?, val share: Float, val value: String, val second: Float? = null)

/**
 * The deck's groups in numbers, as slides (kai, 1.0.18: "data analysis visuals
 * in a box that changes like slides, with an auto play slide feature that can be
 * toggled"). Views of `GroupStats`, a bar per group in its own colour — the group
 * markers are the colour this app is allowed — turning every [TURN_MS] when
 * autoplay is on and the pointer is not resting on them. Card types and the
 * spread across main, extra and side were dropped in 1.0.24, kai: "basically
 * useless to players".
 */
@Composable
fun GroupSlides(state: DeckBuilderState, neue: NeueState, modifier: Modifier = Modifier) {
    val c = Mu.colors
    val report = remember(state.deck, state.groups, state.index) { GroupStats.of(state.deck, state.groups, state.index::byId) }
    if (report.groups.isEmpty()) return
    val slides = remember { SLIDES }
    var at by remember { mutableIntStateOf(0) }
    val source = remember { MutableInteractionSource() }
    val resting by source.collectIsHoveredAsState()
    val auto = neue.prefs.slidesAutoplay
    LaunchedEffect(auto, at, resting) {
        if (!auto || resting) return@LaunchedEffect
        delay(TURN_MS)
        // At rest the slides hold the one shown and turn again once someone is back (docs/PERFORMANCE.md §1): each turn
        // is a crossfade, frames for the whole window, and kai's Groups panel turned them all night.
        Ambient.awaitAwake()
        at = (at + 1) % slides.size
    }
    // Board `01-builder`: `Share of the deck  1 / 4  ‹ ›  Auto`, then the slide as lines of words and figures — no box, no
    // bars (NEUE-UI §6.15: figures, not meters), and the next slide in at once rather than through a fade.
    val slide = slides[at]
    Column(
        modifier
            .fillMaxWidth()
            .hoverable(source),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label(slide.title, Modifier.weight(1f), maxLines = 2)
            Label("${at + 1} / ${slides.size}", quiet = true)
            Glyph("‹", { at = (at - 1 + slides.size) % slides.size }, label = "Previous")
            Glyph("›", { at = (at + 1) % slides.size }, label = "Next")
            Toggle(auto, { on -> neue.update { it.copy(slidesAutoplay = on) } }, name = "Auto", bar = true)
        }
        slide.rows(report).forEach { BarRow(it) }
        Words(slide.note, Modifier.padding(top = NuGrid.unit), quiet = true)
    }
}

/** One line of a slide: what it is, then its figure; the second figure (going second), quiet, when there is one. */
@Composable
private fun BarRow(bar: Bar) {
    Row(Modifier.fillMaxWidth().heightIn(min = NuGrid.line), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        // A long group name wraps rather than ending in an ellipsis; the number keeps its line.
        Words(bar.label, Modifier.weight(1f), maxLines = 3)
        Words(bar.value, maxLines = 1)
    }
}

/** How long a slide stands before the next, with autoplay on. */
private const val TURN_MS = 6_000L

private fun hueOf(s: GroupStat) = GroupMarkers.hue(s.color)

private val SLIDES = listOf(
    Slide("Share of the main deck", "Ungrouped is what no group claims.") { r ->
        val n = r.mainSize.coerceAtLeast(1)
        r.groups.map { Bar(it.name, hueOf(it), it.main.toFloat() / n, "${it.main} · ${percent(it.main.toDouble() / n)}") } +
            Bar("Ungrouped", null, r.ungroupedMain.toFloat() / n, "${r.ungroupedMain} · ${percent(r.ungroupedMain.toDouble() / n)}")
    },
    // kai's picks for 1.0.24, in place of card types and the spread across the deck.
    Slide("Going first and second", "The chance of at least one: five cards going first, six going second (the fainter bar).") { r ->
        r.groups.map { Bar(it.name, hueOf(it), it.opening.toFloat(), "${percent(it.opening)} · ${percent(it.openingSecond)}", it.openingSecond.toFloat()) }
    },
    Slide("Expected in a hand", "How many of each a five-card hand holds, on average.") { r ->
        val most = r.groups.maxOfOrNull { it.expected }?.toFloat()?.coerceAtLeast(1f) ?: 1f
        r.groups.map { Bar(it.name, hueOf(it), it.expected.toFloat() / most, "%.2f".format(it.expected)) }
    },
    Slide("Two or more", "The chance of two or more in five cards: a flood of bricks or garnets, a second answer for hand traps.") { r ->
        r.groups.map { Bar(it.name, hueOf(it), it.flood.toFloat(), percent(it.flood)) }
    },
)

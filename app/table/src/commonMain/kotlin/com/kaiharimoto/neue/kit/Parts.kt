package com.kaiharimoto.neue.kit

import kotlinx.coroutines.delay
import androidx.compose.runtime.withFrameMillis
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.LaunchedEffect
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.cursor.cursorPointer

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.PointerIcon
import androidx.compose.ui.input.pointer.pointerHoverIcon
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuColors
import com.kaiharimoto.neue.theme.MuMotion
import com.kaiharimoto.neue.theme.MuType
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf

/** Master UI's badge, now a figure in Medium (§14): a Label, no frame. [inverted] is no longer drawn. */
@Composable
fun Badge(text: String, modifier: Modifier = Modifier, inverted: Boolean = false) {
    Label(text, modifier)
}

/**
 * Master UI's tag, now a word that is chosen or not (§6.5): Medium ink when [selected], Regular quiet when not, keeping
 * its Medium width; its [count] after it in Label quiet. No chip.
 */
@Composable
fun Tag(text: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, count: String? = null, caption: String? = null) {
    val c = Nu.colors
    val f = LocalMuFonts.current
    val medium = NuType.textMedium(f)
    Row(
        modifier
            .heightIn(min = lineHeight())
            .cursorPointer(caption = caption, showsWords = true)
            .muClickable(role = Role.Button, onClick = onClick)
            .semantics { this.selected = selected }
            .padding(horizontal = WORD_PAD),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit),
    ) {
        MuText(text, Modifier.widthIn(min = NuType.widthOf(text, medium)), if (selected) medium else NuType.text(f), if (selected) c.ink else c.quiet, maxLines = 1)
        if (count != null) Label(count, quiet = true)
    }
}

/** Master UI's key in a frame, now [Keys] (§6.18): its name in Label quiet, drawn only while a keyboard is there. */
@Composable
fun Kbd(text: String, modifier: Modifier = Modifier, always: Boolean = false) = Keys(text, modifier, always)

/** Master UI's rule, now space (§6.13): where a rule was drawn, the space doubles — half a line. [color] is not read. */
@Composable
fun HRule(modifier: Modifier = Modifier, strong: Boolean = false, color: Color = Color.Unspecified) {
    Spacer(modifier.fillMaxWidth().height(if (strong) NuGrid.line else NuGrid.line / 2))
}

/** Master UI's vertical rule, now a gutter of space (§6.13). [color] is not read. */
@Composable
fun VRule(modifier: Modifier = Modifier, color: Color = Color.Unspecified) {
    Spacer(modifier.width(NuGrid.gutter))
}

/** Master UI's progress bar, now [Working] (§6.15): its percentage in words, or `Working` while it is not known. */
@Composable
fun Progress(fraction: Float?, modifier: Modifier = Modifier) {
    if (fraction == null) {
        Label("Working", modifier)
    } else {
        Label(percent(fraction.coerceIn(0f, 1f).toDouble()), modifier)
    }
}

/** Master UI's meter, now its figure (§6.15): `3 of 5`. */
@Composable
fun Meter(on: Int, cells: Int, modifier: Modifier = Modifier) {
    Label("$on of $cells", modifier)
}

/**
 * Master UI's hatch, which meant placeholder (static) or pending (live): Neue UI says it in words where it matters
 * (§6.15), so the hatch draws nothing and asks for no frames. Its old area stays as space.
 */
@Composable
fun Hatch(modifier: Modifier = Modifier, live: Boolean = false, color: Color = Color.Unspecified) {
    Spacer(modifier)
}

/** The 45° hatch as a drawing, for content that draws one (a missing picture on a card's place). */
fun DrawScope.drawHatch(color: Color, shift: Float = 0f, period: Float = 8.dp.toPx(), stroke: Float = 1.dp.toPx()) {
    clipRect {
        val h = size.height
        var x = -h - period + (shift % period)
        while (x < size.width + period) {
            drawLine(color, Offset(x, h), Offset(x + h, 0f), stroke)
            x += period
        }
    }
}

private const val BREATH_MS = 1200L
private const val BREATH_STEP_MS = 66L

/** The 6px square that breathes while something runs (§7). Never on text. */
@Composable
fun Breathe(modifier: Modifier = Modifier, running: Boolean = true, color: Color = Mu.colors.ink) {
    // The breath is read in the draw, so the square redraws without recomposing. It paces itself (the red
    // team, 2026-10): an infinite transition asked for every frame for as long as an update waited, all day on a
    // tablet; a 6 px square easing over 1.2 s looks the same stepped fifteen times a second.
    val alpha = remember { mutableFloatStateOf(1f) }
    if (running) {
        LaunchedEffect(Unit) {
            var start = withFrameMillis { it }
            while (true) {
                // At rest (`Ambient`) it holds full and asks for nothing, and breathes in again from full on waking.
                if (!Ambient.awake) {
                    alpha.floatValue = 1f
                    Ambient.awaitAwake()
                    start = withFrameMillis { it }
                }
                val t = (withFrameMillis { it } - start) % (BREATH_MS * 2)
                val u = (t % BREATH_MS) / BREATH_MS.toFloat()
                alpha.floatValue = if (t < BREATH_MS) 1f + (0.35f - 1f) * MuMotion.ease.transform(u) else 0.35f + (1f - 0.35f) * MuMotion.ease.transform(u)
                delay(BREATH_STEP_MS)
            }
        }
    }
    Box(
        modifier.size(6.dp).drawBehind {
            // What `background` draws: the colour over the whole box, unless it is unspecified.
            val shown = color.copy(alpha = color.alpha * (if (running) alpha.floatValue else 1f))
            if (shown != Color.Unspecified) drawRect(shown)
        },
    )
}

/**
 * Empty state: a sentence in Title, one line in Text under it, an optional action. [inset] is its left and right margin,
 * so it can line up with what stands above it (a drawer's 24). [boxed] is no longer drawn.
 */
@Composable
fun EmptyState(
    title: String,
    line: String,
    modifier: Modifier = Modifier,
    boxed: Boolean = false,
    inset: Dp = 32.dp,
    action: (@Composable () -> Unit)? = null,
) {
    Column(
        modifier.padding(horizontal = inset, vertical = NuGrid.line * 2),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Title(title, Modifier.widthIn(max = 672.dp), maxLines = 3)
        Words(line, Modifier.widthIn(max = 448.dp))
        if (action != null) Box(Modifier.padding(top = NuGrid.unit * 2)) { action() }
    }
}

/** A titled section: its numeral in Label quiet before its name in Title, a control on the right. No rule. */
@Composable
fun SectionTitle(n: Int?, title: String, modifier: Modifier = Modifier, trailing: (@Composable () -> Unit)? = null) {
    Row(
        modifier.fillMaxWidth().padding(bottom = NuGrid.unit * 2),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
    ) {
        if (n != null) Label(n.toString().padStart(2, '0'), Modifier.padding(bottom = NuGrid.unit), quiet = true)
        Title(title, Modifier.weight(1f))
        trailing?.invoke()
    }
}

/** A list's head: `Main deck … 40` in Label, what follows it on the right. No rule. [inset] lines it up with the rows. */
@Composable
fun Strip(label: String, modifier: Modifier = Modifier, dense: Boolean = false, inset: Dp = 16.dp, trailing: (@Composable () -> Unit)? = null) {
    Row(
        modifier
            .fillMaxWidth()
            .padding(horizontal = inset, vertical = if (dense) 0.dp else NuGrid.unit * 2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
    ) {
        Label(label, Modifier.weight(1f))
        trailing?.invoke()
    }
}

/** A stat, now a [Figure]: its label in Label quiet over its value in Text. */
@Composable
fun Stat(label: String, value: String, modifier: Modifier = Modifier) = Figure(label, value, modifier)

/** The family scrollbar (§5): 8px, square, ink-25 thumb, ink on hover, no track. Each platform draws its own. */
@Composable
expect fun BoxScope.ScrollbarFor(state: ScrollState)

@Composable
expect fun BoxScope.ScrollbarFor(state: LazyListState)

@Composable
expect fun BoxScope.ScrollbarFor(state: LazyGridState)

/** Square, always: used where an API insists on a shape. */
val Square = GenericShape { size, _ -> addRect(androidx.compose.ui.geometry.Rect(Offset.Zero, size)) }

@Composable
fun Pad(all: Dp, content: @Composable () -> Unit) = Box(Modifier.padding(all)) { content() }

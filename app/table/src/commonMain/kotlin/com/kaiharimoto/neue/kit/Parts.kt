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

/** Badge (§6): micro caps in a 20px frame. Inverted is the only emphasis a badge gets. */
@Composable
fun Badge(text: String, modifier: Modifier = Modifier, inverted: Boolean = false) {
    val c = Mu.colors
    Box(
        modifier
            .height(20.dp)
            .background(if (inverted) c.ink else Color.Transparent)
            .border(1.dp, if (inverted) c.ink else c.ink25)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Micro(text, color = if (inverted) c.paper else c.ink70)
    }
}

/** Tag (§6): a selectable square chip, inverted when on. */
@Composable
fun Tag(text: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, count: String? = null, caption: String? = null) {
    val c = Mu.colors
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHotAsState()
    // A chip is 32dp to a finger, whatever height its row asked for (touch swarm, rec 18).
    val touch = LocalTouchFirst.current
    Row(
        modifier
            .let { if (touch) it.height(TouchMetrics.CHIP.dp) else it.height(28.dp) }
            .background(animatedColor(if (selected) c.ink else Color.Transparent))
            .border(1.dp, animatedColor(if (selected || hovered) c.ink else c.ink25))
            .hoverable(source)
            .cursorPointer(caption = caption, showsWords = true)
            .muClickable(interactionSource = source, onClick = onClick)
            .padding(horizontal = if (touch) TouchMetrics.CHIP_PAD.dp else 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Small(text, color = if (selected) c.paper else if (hovered) c.ink else c.ink70, maxLines = 1)
        if (count != null) Mono(count, color = if (selected) c.paper.copy(alpha = 0.6f) else c.ink45)
    }
}

/** Kbd (§6): `Ctrl K` in mono 10 inside a hairline frame. */
@Composable
fun Kbd(text: String, modifier: Modifier = Modifier, always: Boolean = false) {
    // A key hint is a promise a keyboard keeps: on a tablet with none attached it is
    // noise, so it is drawn only when one is (touch swarm, rec 16). A gesture's name
    // in the same box ([always]) is a finger's, and is always drawn.
    if (!always && !LocalHardwareKeyboard.current) return
    val c = Mu.colors
    Box(modifier.border(1.dp, c.ink25).padding(horizontal = 6.dp, vertical = 2.dp)) {
        Mono(text, color = c.ink70, size = 10.sp)
    }
}

@Composable
fun HRule(modifier: Modifier = Modifier, strong: Boolean = false, color: Color = if (strong) Mu.colors.ink else Mu.colors.ink12) {
    Box(modifier.fillMaxWidth().height(if (strong) 2.dp else 1.dp).background(color))
}

@Composable
fun VRule(modifier: Modifier = Modifier, color: Color = Mu.colors.ink) {
    Box(modifier.fillMaxHeight().width(1.dp).background(color))
}

/** Progress (§6): a 3px track, ink fill; indeterminate is the live hatch. */
@Composable
fun Progress(fraction: Float?, modifier: Modifier = Modifier) {
    val c = Mu.colors
    Box(modifier.fillMaxWidth().height(3.dp).background(c.ink12).clipToBounds()) {
        if (fraction == null) {
            Hatch(Modifier.fillMaxSize(), live = true)
        } else {
            Box(Modifier.fillMaxHeight().fillMaxWidth(fraction.coerceIn(0f, 1f)).background(c.ink))
        }
    }
}

/** Meter (§6): discrete cells, on = ink. */
@Composable
fun Meter(on: Int, cells: Int, modifier: Modifier = Modifier) {
    val c = Mu.colors
    Row(modifier.height(8.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        repeat(cells) { i ->
            Box(Modifier.weight(1f).fillMaxHeight().background(if (i < on) c.ink else Color.Transparent).border(1.dp, c.ink))
        }
    }
}

/**
 * The 45° hatch (§5): 1px ink lines on an 8px period. Static means placeholder
 * or missing; live drifts 16px every 0.6s and means pending.
 */
@Composable
fun Hatch(modifier: Modifier = Modifier, live: Boolean = false, color: Color = Mu.colors.ink) {
    // The drift is read in the draw, so a live hatch redraws without recomposing.
    val shift = if (live) {
        val t = rememberInfiniteTransition(label = "hatch")
        t.animateFloat(0f, 16f, infiniteRepeatable(tween(600, easing = LinearEasing)), label = "drift")
    } else {
        null
    }
    Canvas(modifier.clipToBounds()) { drawHatch(color, (shift?.value ?: 0f).dp.toPx()) }
}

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
 * Empty state (§6): a display sentence with a full stop, one line under it, an optional action. [inset] is its
 * left and right margin, so it can line up with what stands above it (a drawer's 24).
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
    val c = Mu.colors
    Column(
        modifier
            .let { if (boxed) it.border(1.dp, c.ink).padding(40.dp) else it.padding(horizontal = inset, vertical = 64.dp) },
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        MuText(title, Modifier.widthIn(max = 672.dp), MuType.display(LocalMuFonts.current))
        Body(line, Modifier.widthIn(max = 448.dp), color = c.ink70)
        if (action != null) Box(Modifier.padding(top = 8.dp)) { action() }
    }
}

/** A titled section: numeral + h2 over a structural rule, a control on the right. */
@Composable
fun SectionTitle(n: Int?, title: String, modifier: Modifier = Modifier, trailing: (@Composable () -> Unit)? = null) {
    val c = Mu.colors
    Row(
        modifier
            .fillMaxWidth()
            .drawBehind { drawLine(c.ink, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1.dp.toPx()) }
            .padding(bottom = 8.dp),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (n != null) Numeral(n, Modifier.padding(bottom = 3.dp))
        H2(title, Modifier.weight(1f))
        trailing?.invoke()
    }
}

/** A micro-caps strip heading a list: `Main deck … 40`. [inset] lines it up with the rows under it. */
@Composable
fun Strip(label: String, modifier: Modifier = Modifier, dense: Boolean = false, inset: Dp = 16.dp, trailing: (@Composable () -> Unit)? = null) {
    val c = Mu.colors
    Row(
        modifier
            .fillMaxWidth()
            .drawBehind { drawLine(c.ink, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1.dp.toPx()) }
            .padding(horizontal = inset, vertical = if (dense) 0.dp else 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Micro(label, Modifier.weight(1f), color = c.ink70)
        trailing?.invoke()
    }
}

/** A stat: micro label over a 14px value. */
@Composable
fun Stat(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Micro(label, color = Mu.colors.ink45)
        Mono(value, color = Mu.colors.ink, size = 14.sp)
    }
}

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

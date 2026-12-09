package com.kaiharimoto.neue.kit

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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameMillis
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuMotion
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import kotlinx.coroutines.delay

/**
 * Master UI's tag, now a word that is chosen or not (§6.5): Medium ink when [selected], Regular quiet when not, keeping
 * its Medium width; its [count] after it in Label quiet. No chip.
 */
@Composable
fun Tag(text: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, count: String? = null, caption: String? = null) {
    val c = Nu.colors
    val f = LocalNuFonts.current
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
        NuText(text, Modifier.widthIn(min = NuType.widthOf(text, medium)), if (selected) medium else NuType.text(f), if (selected) c.ink else c.quiet, maxLines = 1)
        if (count != null) Label(count, quiet = true)
    }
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

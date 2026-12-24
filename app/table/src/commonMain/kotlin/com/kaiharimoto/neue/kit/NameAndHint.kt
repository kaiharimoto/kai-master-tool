package com.kaiharimoto.neue.kit

import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.theme.NuGrid

/** The least of a menu's hint worth showing: under it there are two letters and an ellipsis. */
private val HINT_LEAST = 40.dp

/** A menu row's [name], and its [hint] at the row's end. Where there is no room for both, the hint gives way and not the name (B532). */
@Composable
internal fun NameAndHint(modifier: Modifier, name: @Composable () -> Unit, hint: (@Composable () -> Unit)?) {
    Layout(content = { name(); hint?.invoke() }, modifier = modifier) { parts, within ->
        val named = parts[0]
        val hinted = parts.getOrNull(1)
        val gap = NuGrid.gutter.roundToPx()
        val loose = within.copy(minWidth = 0, minHeight = 0)
        val left = (within.maxWidth - gap - named.maxIntrinsicWidth(within.maxHeight)).coerceAtLeast(0)
        val shown = hinted?.takeIf { left >= minOf(HINT_LEAST.roundToPx(), it.maxIntrinsicWidth(within.maxHeight)) }?.measure(loose.copy(maxWidth = left))
        val rest = if (shown == null) within.maxWidth else within.maxWidth - gap - shown.width
        val said = named.measure(Constraints(minWidth = rest, maxWidth = rest, minHeight = 0, maxHeight = within.maxHeight))
        val height = maxOf(said.height, shown?.height ?: 0, within.minHeight)
        layout(within.maxWidth, height) {
            said.place(0, Alignment.CenterVertically.align(said.height, height))
            shown?.place(within.maxWidth - shown.width, Alignment.CenterVertically.align(shown.height, height))
        }
    }
}

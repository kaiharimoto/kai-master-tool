package com.kaiharimoto.neue.kit

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.ScrollbarStyle
import androidx.compose.foundation.VerticalScrollbar
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.rememberScrollbarAdapter
import androidx.compose.foundation.v2.ScrollbarAdapter
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.theme.MuColors

/**
 * No scrollbar is drawn (NEUE-UI §6.16): a region says its range in its label, and a list that continues shows its next
 * row cut by its edge. What a scrollbar did for a mouse stays — **a drag in the region's right gutter** (8 dp) moves it,
 * the cursor's drag state over it with the caption `Scroll` — through the desktop's own scrollbar, drawn in no colour.
 */
fun muScrollbarStyle(@Suppress("UNUSED_PARAMETER") c: MuColors) = ScrollbarStyle(
    minimalHeight = 24.dp,
    thickness = 8.dp,
    shape = RectangleShape,
    hoverDurationMillis = 0,
    unhoverColor = Color.Transparent,
    hoverColor = Color.Transparent,
)

private val unseen = muScrollbarStyle(MuColors.Paper)

@Composable
private fun BoxScope.Gutter(adapter: ScrollbarAdapter) {
    VerticalScrollbar(
        adapter,
        Modifier.align(Alignment.CenterEnd).fillMaxHeight().cursor(CursorMode.DRAG, caption = "Scroll"),
        style = unseen,
    )
}

@Composable
actual fun BoxScope.ScrollbarFor(state: ScrollState) = Gutter(rememberScrollbarAdapter(state))

@Composable
actual fun BoxScope.ScrollbarFor(state: LazyListState) = Gutter(rememberScrollbarAdapter(state))

@Composable
actual fun BoxScope.ScrollbarFor(state: LazyGridState) = Gutter(rememberScrollbarAdapter(state))

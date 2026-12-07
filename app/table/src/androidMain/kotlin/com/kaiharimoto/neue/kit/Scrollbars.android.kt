package com.kaiharimoto.neue.kit

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable

/*
 * No scrollbar is drawn (NEUE-UI §6.16). Touch swarm rec 28 drew a thumb because a pane that went on below the fold looked
 * finished; Neue UI answers it with words and the cut: a region says its range in its label (`1–48 of 150`), and a list
 * that continues shows its next row cut by the region's edge — a cut card is a promise of more. A finger scrolls what it
 * touches.
 */

@Composable
actual fun BoxScope.ScrollbarFor(state: ScrollState) = Unit

@Composable
actual fun BoxScope.ScrollbarFor(state: LazyListState) = Unit

@Composable
actual fun BoxScope.ScrollbarFor(state: LazyGridState) = Unit

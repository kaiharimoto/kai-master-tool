package com.kaiharimoto.neue.zen

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.theme.Nu

/**
 * The box being dragged over the cards in deep zen (`ZenGestures`, 1.0.14): a 1px ink hairline on the play surface, a mark
 * among the cards (NEUE-UI §12), drawn over the whole window in its pixels.
 */
@Composable
internal fun ZenMarquee(box: Rect) {
    val ink = Nu.colors.ink
    Canvas(Modifier.fillMaxSize()) {
        drawRect(ink, box.topLeft, box.size, style = Stroke(1.dp.toPx()))
    }
}

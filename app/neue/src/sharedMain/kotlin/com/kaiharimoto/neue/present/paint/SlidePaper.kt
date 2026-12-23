package com.kaiharimoto.neue.present.paint

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import kotlin.math.roundToInt

/** The slide's design coordinate system, independent of the window, display scale and UI font preference. */
internal val paperDensity = Density(1f)

/**
 * Lay out type once in slide units, as in a 1920 × 1080 export. If fitting is repeated at preview size,
 * an 8 px label can inherit a much taller base line box. It can shrink to the minimum or wrap even when
 * there is ample room in the original. Scale the vector drawing instead, leaving the host UI alone.
 *
 * A plain Canvas needs no extra backing surface. Only the live text field uses layer placement, so
 * pointer coordinates, selection and the caret follow its transform. Card images stay at output size.
 */
@Composable
internal fun SlidePaper(
    width: Float,
    height: Float,
    zoom: Float,
    input: Boolean = false,
    content: @Composable () -> Unit,
) {
    val ink = if (input || zoom == 1f) Modifier else Modifier.drawWithContent {
        withTransform({ scale(zoom, zoom, Offset.Zero) }) { this@drawWithContent.drawContent() }
    }
    CompositionLocalProvider(LocalDensity provides paperDensity) {
        Box(ink.layout { measurable, constraints ->
            val w = width.roundToInt().coerceIn(1, MAX_LAYOUT)
            val h = height.roundToInt().coerceIn(1, MAX_LAYOUT)
            val paper = measurable.measure(Constraints.fixed(w, h))
            layout(constraints.maxWidth, constraints.maxHeight) {
                if (input) paper.placeWithLayer(0, 0) {
                    scaleX = zoom
                    scaleY = zoom
                    transformOrigin = TransformOrigin(0f, 0f)
                } else paper.place(0, 0)
            }
        }) { content() }
    }
}

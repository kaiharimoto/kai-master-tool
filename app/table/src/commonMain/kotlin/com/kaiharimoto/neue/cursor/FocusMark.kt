package com.kaiharimoto.neue.cursor

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.TriangleCursor
import com.kaiharimoto.neue.theme.Nu

/**
 * The keyboard's place in a list the keys walk (NEUE-UI §6.6, board `11-palette`): the cursor's small triangle, in ink,
 * before the row the keys are on. Its room is kept whether it is drawn or not, so no row's words move as the keys do.
 * [onCard]: at a card's corner on the duel's table (§6.6), in paper with an ink edge.
 */
@Composable
fun FocusMark(shown: Boolean, modifier: Modifier = Modifier, onCard: Boolean = false) {
    val ink = Nu.colors.ink
    val paper = Nu.colors.paper
    val path = remember {
        val p = TriangleCursor.focusMark()
        Path().apply {
            moveTo(p[0], p[1])
            var i = 2
            while (i < p.size) {
                lineTo(p[i], p[i + 1])
                i += 2
            }
            close()
        }
    }
    Spacer(
        modifier
            .size(TriangleCursor.FOCUS_W.dp, TriangleCursor.FOCUS_H.dp)
            .drawBehind {
                if (shown) scale(density, pivot = Offset.Zero) {
                    // Over a card, paper with an ink edge, as the triangle is (§6.6, §8): seen at 3 : 1 on any art.
                    if (onCard) {
                        drawPath(path, paper)
                        drawPath(path, ink, style = Stroke(1f))
                    } else drawPath(path, ink)
                }
            },
    )
}

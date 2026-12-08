package com.kaiharimoto.neue.shell

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.ai.avatar.AiMark
import com.kaiharimoto.neue.ai.chessy.LocalChessy
import com.kaiharimoto.neue.theme.Nu

/**
 * The app's logo where it stands (NEUE-UI §16): Ai's still mark — the real traced art, drawn once, no frame loop — or the
 * family's basic mark, as [NeuePreferences.logoInForce] says (basic whenever Ai is disabled). Ai's own mark even while
 * Chessy is the assistant: the app's logo is Ai, and her line is hers.
 */
@Composable
fun AppLogo(prefs: NeuePreferences, size: Dp, modifier: Modifier = Modifier) {
    if (prefs.logoInForce() == NeuePreferences.LOGO_AI) {
        CompositionLocalProvider(LocalChessy provides null) { AiMark(size, modifier, name = "Neue Master Tool") }
    } else {
        Mark(size, ink = Nu.colors.ink, paper = Nu.colors.paper, modifier = modifier)
    }
}

/**
 * The mark of Neue Master Tool (§13, `guides/MARK.md`): an ink square carrying
 * a paper diagram of what the app acts on — a deck, three cards stacked up
 * the 45° diagonal. Never a letter.
 *
 * Grammar: 100 × 100, geometry inside the 16–84 field, even coordinates,
 * paper shapes on ink with ink shapes cutting them, one weight, five elements,
 * nothing under 8 units. The cards are 32 × 46, which is 59 : 86 to within
 * a unit. `tools/neue/mark.py` draws the same numbers into the icon files.
 */
object NeueMark {
    /** (x, y, w, h, paper?) in 100-unit space, painted in order. */
    val shapes = listOf(
        Shape(44f, 16f, 32f, 46f, paper = true), // the back card
        Shape(32f, 24f, 36f, 50f, paper = false), // cut
        Shape(34f, 26f, 32f, 46f, paper = true), // the middle card
        Shape(22f, 34f, 36f, 50f, paper = false), // cut
        Shape(24f, 36f, 32f, 46f, paper = true), // the card on top
    )

    data class Shape(val x: Float, val y: Float, val w: Float, val h: Float, val paper: Boolean)
}

@Composable
fun Mark(size: Dp, ink: Color, paper: Color, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) {
        val k = this.size.width / 100f
        drawRect(ink)
        NeueMark.shapes.forEach { s ->
            drawRect(if (s.paper) paper else ink, Offset(s.x * k, s.y * k), Size(s.w * k, s.h * k))
        }
    }
}

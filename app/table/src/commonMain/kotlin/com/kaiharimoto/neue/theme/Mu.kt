package com.kaiharimoto.neue.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp

/**
 * Master UI, in Compose.
 *
 * `/home/user/Master-UI/kit/MASTER-UI.md` is the specification and this is a
 * translation of §2 of it, not an interpretation: two fills, the ink ramp as
 * alphas of the one ink, one easing, three durations. Dark is not a second
 * palette — it is [MuColors.of] with paper and ink swapped, which is the whole
 * of law 7.
 *
 * Nothing in `neue/` may name a colour that is not black, white or an alpha of
 * one of them. `MasterUiLawTest` reads the sources and fails the build on one.
 *
 * **The ramp is darker than the kit's, on kai's instruction** ("make light and
 * dark mode more accessible"). The kit's .70/.60/.25/.12 put micro-caps labels
 * and meta text close to the 4.5:1 floor and every field border well under the
 * 3:1 that a control's outline needs. The names keep their places in the ramp;
 * the alphas moved so that every step clears its bar on both fills, and
 * [MuColors.high] moves them again for anyone who wants more:
 *
 * | step   | standard (paper · ink) | high  | what it has to clear            |
 * |--------|------------------------|-------|---------------------------------|
 * | ink70  | .80                    | .92   | body text, 7:1                  |
 * | ink45  | .66 · .62              | .82   | small text, 4.5:1 with margin   |
 * | ink25  | .45                    | .65   | a control's outline, 3:1        |
 * | ink12  | .16                    | .32   | a hairline that is seen         |
 * | ink06  | .07                    | .12   | a hover wash that is seen       |
 * The two exceptions — card foil and the deck's group markers — live in files
 * the test names, because kai granted exactly those two.
 */
@Immutable
data class MuColors(
    val paper: Color,
    val ink: Color,
    /** Secondary text, labels. */
    val ink70: Color,
    /** Meta, hints, numerals, placeholders. */
    val ink45: Color,
    /** Field borders, scrollbar thumb. */
    val ink25: Color,
    /** Hairlines between rows, progress track. */
    val ink12: Color,
    /** Hover wash, skeleton base. */
    val ink06: Color,
    /** Behind dialogs and drawers: paper at 90%, never a dark scrim. */
    val overlay: Color,
    val isInk: Boolean,
    /** The high-contrast ramp: the same two fills, the greys moved toward ink. */
    val high: Boolean = false,
) {
    companion object {
        /**
         * Master UI's names, as views of Neue UI's tokens while the kit moves over (`docs/neue-ui/NEUE-UI.md` §14):
         * `ink70` is ink and `ink45` is quiet (the words' two colours); `ink25`, `ink12` and `ink06` keep their values
         * for the outlines, hairlines and washes that remain until their components go (PLAN slice 2), and nothing new
         * may use them.
         */
        fun of(ink: Boolean, high: Boolean = false): MuColors {
            val nu = NuColors.of(if (ink) NuLook.DARK else NuLook.LIGHT, high)
            val i = nu.ink
            return MuColors(
                paper = nu.paper,
                ink = i,
                ink70 = i,
                ink45 = nu.quiet,
                ink25 = i.copy(alpha = if (high) 0.65f else 0.45f),
                ink12 = i.copy(alpha = if (high) 0.32f else 0.16f),
                ink06 = i.copy(alpha = if (high) 0.12f else 0.07f),
                overlay = nu.veil,
                isInk = ink,
                high = high,
            )
        }

        val Paper = of(ink = false)
        val Ink = of(ink = true)
    }
}

/** The spacing scale. There is no spacing outside it (§4). */
object MuSpace {
    val s1 = 4.dp
    val s2 = 8.dp
    val s3 = 12.dp
    val s4 = 16.dp
    val s5 = 20.dp
    val s6 = 24.dp
    val s8 = 32.dp
    val s10 = 40.dp
    val s12 = 48.dp
    val s16 = 64.dp
}

/** One easing, three durations (§7). Nothing springs, bounces or scales. */
object MuMotion {
    val ease: Easing = CubicBezierEasing(0.2f, 0f, 0f, 1f)
    const val FAST = 120
    const val BASE = 180
    const val SLOW = 320
    const val PAGE = 100
    const val PANEL = 220
}

/** Shell dimensions (§4). */
object MuShell {
    val top = 48.dp
    val rail = 232.dp
    /** The index on a tablet: numerals only (touch swarm, rec 1; `PaneBudget.TOUCH_RAIL`). */
    val strip = 56.dp
    val railRow = 56.dp
    val footer = 56.dp
}

val LocalMu = staticCompositionLocalOf { MuColors.Paper }

/** Whatever text a component draws unless it says otherwise; set by [MuTheme] and by inverted surfaces. */
val LocalMuText = staticCompositionLocalOf { TextStyle.Default }

object Mu {
    val colors: MuColors
        @Composable get() = LocalMu.current
}

/** Master UI's theme, now Neue UI's ([NuTheme]) under its old name until every caller moves (PLAN slice 8). */
@Composable
fun MuTheme(ink: Boolean, high: Boolean = false, content: @Composable () -> Unit) =
    NuTheme(if (ink) NuLook.DARK else NuLook.LIGHT, high, content)

/**
 * The surface a component sits on, turned over: ink block, paper text.
 *
 * Emphasis in this system is inversion (law 4), and anything inside an
 * inverted row must read its colours from here rather than from the theme, or
 * a selected row carries ink text on an ink block.
 */
@Composable
fun Inverted(on: Boolean = true, content: @Composable () -> Unit) {
    if (!on) return content()
    val base = Mu.colors
    val flipped = MuColors.of(!base.isInk, base.high)
    CompositionLocalProvider(
        LocalMu provides flipped,
        LocalNu provides NuColors.of(if (base.isInk) NuLook.LIGHT else NuLook.DARK, base.high),
        LocalMuText provides LocalMuText.current.copy(color = flipped.ink),
        content = content,
    )
}

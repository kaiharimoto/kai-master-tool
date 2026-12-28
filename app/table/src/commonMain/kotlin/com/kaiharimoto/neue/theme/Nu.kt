package com.kaiharimoto.neue.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp

/**
 * Neue UI, in Compose (`docs/neue-ui/NEUE-UI.md`).
 *
 * The kit draws on a [Ground], not on white or black: Light and Dark are two flat grounds, and Material (designed in its
 * own round, §9.2) will be a third that is not flat. So no token here assumes the ground is one of two extremes: the
 * words' two colours, [NuColors.ink] and [NuColors.quiet], are chosen for the ground's luminance band and handed to the
 * kit; nothing in chrome samples the ground.
 *
 * Two fills, one quiet step for words, a veil (§4). The ramp of Master UI (`ink70` … `ink06`) is not here: it drew
 * secondary words, outlines, hairlines and washes, and outlines, hairlines and washes are gone.
 */
enum class NuLook {
    LIGHT, DARK,

    /** The coloured pixel ground between Light and Dark (`docs/neue-ui/MATERIAL.md`): light ink, drawn by [MaterialGround]. */
    MATERIAL;

    companion object {
        /** A look by its stored word (`NeuePreferences.lookInForce`); one this build has not got reads as Light. */
        fun of(word: String?): NuLook = when (word) {
            "dark" -> DARK
            "material" -> MATERIAL
            else -> LIGHT
        }
    }
}

/**
 * What the kit draws on (NEUE-UI §9.2). A flat ground is its [paper]; a ground that moves (Material) draws itself under
 * everything at no more than [stepsPerSecond], keeps its luminance within [band], settles under a dialog ([veil] for a
 * flat one: its `recede`), calms under a menu ([paper] inside the rect for a flat one: its `hold`), and shows a still
 * frame at rest.
 */
@Immutable
data class Ground(
    /** The flat fill: the page itself, and the `hold` under a menu, a tip or a note. */
    val paper: Color,
    /** Behind a dialog, the palette, a drawer: the ground's `recede`. Paper at 88 % on a flat ground. */
    val veil: Color,
    /** The luminance range the ground keeps to, everywhere and at every moment. */
    val bandLow: Float,
    val bandHigh: Float,
    /** Which way the band leans, for content that needs to know (the foil's light, Chessy's ink). */
    val isDarkish: Boolean,
    /** Its declared step rate (0 for a flat ground; at most 15, `docs/PERFORMANCE.md` §1). */
    val stepsPerSecond: Int = 0,
) {
    companion object {
        fun flat(paper: Color, high: Boolean): Ground {
            val l = if (paper == Color.Black) 0f else 1f
            return Ground(
                paper = paper,
                veil = paper.copy(alpha = if (high) 0.94f else 0.88f),
                bandLow = l,
                bandHigh = l,
                isDarkish = l < 0.5f,
            )
        }
    }
}

/**
 * The colours of words, handed to the kit. [ink] reads at 7 : 1 or better over every luminance of the ground's band,
 * [quiet] at 4.5 : 1 or better (6.2 : 1 on Light, 7.8 : 1 on Dark, standard contrast). Nothing is set fainter than quiet.
 */
@Immutable
data class NuColors(
    val ground: Ground,
    /** Everything that is read. */
    val ink: Color,
    /** What is off, not chosen, disabled or a placeholder; help under a setting; the other seat's lines. */
    val quiet: Color,
    /** Selected text in a field (the platform's), never a row. */
    val selection: Color,
    /** The text caret. */
    val caret: Color,
    val look: NuLook,
    val high: Boolean = false,
) {
    val paper: Color get() = ground.paper
    val veil: Color get() = ground.veil
    val isDark: Boolean get() = ground.isDarkish

    companion object {
        /** Quiet's alpha: 62 % (§4), 80 % at High contrast. */
        const val QUIET = 0.62f
        const val QUIET_HIGH = 0.80f

        fun of(look: NuLook, high: Boolean = false): NuColors {
            if (look == NuLook.MATERIAL) return MaterialLook.colors(high)
            val dark = look == NuLook.DARK
            val paper = if (dark) Color.Black else Color.White
            val ink = if (dark) Color.White else Color.Black
            return NuColors(
                ground = Ground.flat(paper, high),
                ink = ink,
                quiet = ink.copy(alpha = if (high) QUIET_HIGH else QUIET),
                selection = ink.copy(alpha = if (high) 0.30f else if (dark) 0.24f else 0.18f),
                caret = ink,
                look = look,
                high = high,
            )
        }

        val Light = of(NuLook.LIGHT)
        val Dark = of(NuLook.DARK)
    }
}

/**
 * The grid (§2), never drawn: units of 4, lines of 24, modules of 104 with gutters of 16 — the reader's guide's desk
 * (`BookGrid.DESK`), so the reader opened in the app sits on the app's own columns. The phone has six fluid columns.
 */
object NuGrid {
    val unit: Dp = 4.dp
    /** A row, a menu entry, one line of the bar's two; to a finger a row is two lines. */
    val line: Dp = 24.dp
    val module: Dp = 104.dp
    val gutter: Dp = 16.dp
    val margin: Dp = 24.dp
    /** Between two panes: two gutters. */
    val pane: Dp = 32.dp
    /** The one bar: two lines. */
    val bar: Dp = 48.dp
    val phoneMargin: Dp = 16.dp
    val phoneGutter: Dp = 8.dp
    const val PHONE_COLUMNS = 6

    /** The index rail's width, and on a tablet the strip of numerals in its place, each of its cells a row this tall. */
    val rail: Dp = 232.dp
    val strip: Dp = 56.dp
    val railRow: Dp = 56.dp

    /** The width of [n] whole modules and the gutters between them: 2 → 224, 3 → 344, 5 → 584. */
    fun span(n: Int): Dp = module * n + gutter * (n - 1).coerceAtLeast(0)
}

/**
 * Chrome changes state at once (§5); only the veil fades, over [FAST], so a dialog's arrival is seen. The rest is content's
 * motion (§11): cards settling, zen's fades, the duel's cards, the World's windows and Ai's plate, on [ease] over [BASE] or
 * [SLOW]. Cards lean by `DeskLean`.
 */
object NuMotion {
    const val FAST = 120
    const val BASE = 180
    const val SLOW = 320
    /** The page's crossfade and a panel's slide (the phone's dock), kept at Master UI's timings; §5 asks chrome to change
     *  at once, which kai decides. */
    const val PAGE = 100
    const val PANEL = 220
    val ease: Easing = CubicBezierEasing(0.2f, 0f, 0f, 1f)
}

/**
 * Content's lines and washes (§11): a card's face, the dice, the World's paint, Chessy's toys and a slide's swatches draw
 * in these, Master UI's values kept so their pixels hold. Chrome never does: the law refuses `.ink25`, `.ink12` and `.ink06`
 * outside content.
 */
val NuColors.ink25: Color get() = ink.copy(alpha = if (high) 0.65f else 0.45f)
val NuColors.ink12: Color get() = ink.copy(alpha = if (high) 0.32f else 0.16f)
val NuColors.ink06: Color get() = ink.copy(alpha = if (high) 0.12f else 0.07f)

val LocalNu = staticCompositionLocalOf { NuColors.Light }

object Nu {
    val colors: NuColors
        @Composable get() = LocalNu.current
}

/** Whatever text a component draws unless it says otherwise: the text style in ink, set by [NuTheme]. */
val LocalNuText = staticCompositionLocalOf { TextStyle.Default }

/**
 * The theme for every window of the app and the Lounge's page: the look's colours, the family and the text style. Read and laid
 * out from the left on every system: the app is English, and one in Arabic or Hebrew had all of it mirrored (B578).
 */
@Composable
fun NuTheme(look: NuLook, high: Boolean = false, content: @Composable () -> Unit) =
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) { Themed(look, high, content) }

@Composable
private fun Themed(look: NuLook, high: Boolean, content: @Composable () -> Unit) {
    val nu = NuColors.of(look, high)
    val fonts = NuType.rememberFamilies()
    // One measurer for the window's reserved widths (§6.5), kept for the theme's lifetime: its own cache is ours.
    val measurer = androidx.compose.ui.text.rememberTextMeasurer(cacheSize = 0)
    val widths = androidx.compose.runtime.remember(measurer) { NuWidths(measurer) }
    CompositionLocalProvider(
        LocalNuWidths provides widths,
        LocalNu provides nu,
        LocalNuFonts provides fonts,
        LocalNuText provides NuType.text(fonts).copy(color = nu.ink),
        LocalTextSelectionColors provides TextSelectionColors(handleColor = nu.caret, backgroundColor = nu.selection),
        // No ripple, no press overlay: a state is a word's weight or tone (§6).
        LocalIndication provides NoIndication,
        content = content,
    )
}

package com.kaiharimoto.neue.kit

import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.kaiharimoto.neue.theme.Nu

/**
 * The two states of the ground the kit draws on (NEUE-UI §6.9, §6.10, §9.2), and the only fills chrome has. A flat ground
 * (Light, Dark) draws them as paper and as the veil; Material's will draw its own still state and its own quieter one.
 *
 * - [hold]: under a menu, a tip or a note — the ground's still, even state inside the rect, with **no edge**: over the page
 *   it is invisible and the words simply appear on a page cleared for them.
 * - [recede]: behind a dialog, the palette or a drawer — the whole window settling so the dialog is the only ink left.
 *
 * `NeueUiLawTest` allows `.background(` with these two tokens in this file alone.
 */
@Composable
fun Modifier.hold(): Modifier = background(Nu.colors.paper)

@Composable
fun Modifier.recede(): Modifier = background(Nu.colors.veil)

/** The veil at [alpha] of itself (0..1): a dialog's arrival is seen as the veil fades in over [com.kaiharimoto.neue.theme.NuMotion.FAST]. */
@Composable
fun Modifier.recede(alpha: Float): Modifier {
    val veil = Nu.colors.veil
    return background(if (alpha >= 1f) veil else veil.copy(alpha = veil.alpha * alpha.coerceIn(0f, 1f)))
}

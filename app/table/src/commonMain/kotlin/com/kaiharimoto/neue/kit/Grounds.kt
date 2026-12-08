package com.kaiharimoto.neue.kit

import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.kaiharimoto.neue.theme.LocalMaterialGround
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.materialHold
import com.kaiharimoto.neue.theme.materialRecede

/**
 * The two states of the ground the kit draws on (NEUE-UI §6.9, §6.10, §9.2), and the only fills chrome has. A flat ground
 * (Light, Dark) draws them as paper and as the veil; Material's will draw its own still state and its own quieter one.
 *
 * - [hold]: under a menu, a tip or a note — the ground's still, even state inside the rect, with **no edge**: over the page
 *   it is invisible and the words simply appear on a page cleared for them.
 * - [recede]: behind a dialog, the palette or a drawer — the whole window settling so the dialog is the only ink left.
 *
 * `NeueUiLawTest` allows `.background(` with these two tokens in this file alone. On Material both are the live ground
 * ([holdOver], [recede]; `MaterialGround.kt`).
 */
@Composable
fun Modifier.hold(): Modifier = background(Nu.colors.paper)

/**
 * [hold] under something that stands over the page for a moment — a menu, a tip, a note. On Material it is the live ground
 * held in its rect with no edge (`docs/neue-ui/MATERIAL.md` §10); a pane keeps [hold], since the ground holds two rects.
 */
@Composable
fun Modifier.holdOver(): Modifier {
    val ground = LocalMaterialGround.current
    return if (ground != null) materialHold(ground) else background(Nu.colors.paper)
}

@Composable
fun Modifier.recede(): Modifier = recede(1f)

/**
 * The veil at [alpha] of itself (0..1): a dialog's arrival is seen as the veil fades in over [com.kaiharimoto.neue.theme.NuMotion.FAST].
 * On Material the veil is the receded ground itself, drawn again over the page (§10).
 */
@Composable
fun Modifier.recede(alpha: Float): Modifier {
    val veil = Nu.colors.veil
    val ground = LocalMaterialGround.current
    if (ground != null) return materialRecede(ground, alpha, veil.alpha)
    return background(if (alpha >= 1f) veil else veil.copy(alpha = veil.alpha * alpha.coerceIn(0f, 1f)))
}

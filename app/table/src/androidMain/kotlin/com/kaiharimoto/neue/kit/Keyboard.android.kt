package com.kaiharimoto.neue.kit

import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import com.kaiharimoto.mastertool.core.input.KeyboardState

/**
 * Whether the soft keyboard is up. Derived (the red team, 2026-10): the inset is animated, and read straight
 * it recomposed the whole shell on every frame of the keyboard's slide; this changes twice a slide.
 */
@Composable
actual fun softKeyboardVisible(): Boolean {
    val ime = WindowInsets.ime
    val density = LocalDensity.current
    val open by remember(ime, density) { derivedStateOf { ime.getBottom(density) > 0 } }
    return open
}

/**
 * The soft keyboard settled up, settled down, or sliding: the inset against where its animation is going. Up only once the
 * inset has reached a target above the bottom, so a show that rises and falls back (Android's own failed show, the tablet
 * walk of d396821) is a slide, never up and then put away. Derived, so it changes a few times a slide, not every frame.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
actual fun softKeyboardState(): KeyboardState {
    val ime = WindowInsets.ime
    val target = WindowInsets.imeAnimationTarget
    val density = LocalDensity.current
    val state by remember(ime, target, density) {
        derivedStateOf {
            val now = ime.getBottom(density)
            val to = target.getBottom(density)
            when {
                now != to -> KeyboardState.MOVING
                now > 0 -> KeyboardState.SHOWN
                else -> KeyboardState.HIDDEN
            }
        }
    }
    return state
}

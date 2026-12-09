package com.kaiharimoto.neue.kit

import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.core.input.KeyboardState

/** Whether a soft keyboard is up: always false on the desk, which has none. */
@Composable
expect fun softKeyboardVisible(): Boolean

/**
 * The soft keyboard settled up, settled down, or sliding (a show may yet fail): what `KeyboardLetGo` reads, so a slide that
 * falls back is never taken for the person putting the keyboard away. Always down on the desk.
 */
@Composable
expect fun softKeyboardState(): KeyboardState

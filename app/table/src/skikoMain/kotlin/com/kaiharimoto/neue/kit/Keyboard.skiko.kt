package com.kaiharimoto.neue.kit

import androidx.compose.runtime.Composable
import com.kaiharimoto.mastertool.core.input.KeyboardState

@Composable
actual fun softKeyboardVisible(): Boolean = false

@Composable
actual fun softKeyboardState(): KeyboardState = KeyboardState.HIDDEN

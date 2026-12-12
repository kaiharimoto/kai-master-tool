package com.kaiharimoto.neue.companion

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.neue.kit.rememberDeviceTilt

/** The desktop card already catches light from the pointer. */
@Composable
internal actual fun rememberCompanionTilt(): State<Tilt?> = rememberDeviceTilt(on = false)

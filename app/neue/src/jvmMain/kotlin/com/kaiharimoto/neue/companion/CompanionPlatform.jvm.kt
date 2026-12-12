package com.kaiharimoto.neue.companion

internal actual fun companionElapsedMillis(): Long = System.currentTimeMillis()
internal actual fun canPinCompanion(): Boolean = false
internal actual fun pinCompanion(): Boolean = false

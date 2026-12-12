package com.kaiharimoto.neue.companion

/** The shortcut always targets the same single-task activity. No URI, deck or match data travels in it. */
const val OPEN_COMPANION = "com.kaiharimoto.mastertool.action.DUEL_COMPANION"

internal expect fun companionElapsedMillis(): Long
internal expect fun canPinCompanion(): Boolean
internal expect fun pinCompanion(): Boolean

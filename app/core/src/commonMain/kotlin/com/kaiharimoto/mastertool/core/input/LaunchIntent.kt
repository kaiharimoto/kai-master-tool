package com.kaiharimoto.mastertool.core.input

/** Android's launch intent, which the system hands an activity again each time it makes it (B9). */
object LaunchIntent {
    /** `Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY`: opened from the recent apps. */
    const val FROM_HISTORY = 0x00100000

    /**
     * Whether what the intent asks for (a deck file from another app, the companion's shortcut) is still to be done: not where it
     * was [answered] before the system took the activity away, and not where [flags] say that the person came back to the app.
     */
    fun asks(answered: Boolean, flags: Int): Boolean = !answered && flags and FROM_HISTORY == 0
}

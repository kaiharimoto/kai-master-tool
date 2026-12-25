package com.kaiharimoto.mastertool.core.files

/**
 * What another app or the companion's shortcut handed Android's app as it was opened: a deck's file, or the companion
 * asked for. Android opens the app again with the same intent, hours later too, and a deck taken a second time stood over
 * the one on the builder (B9). So it is taken once.
 */
object HandedOver {
    /**
     * Whether it is still to be taken. [taken] is what the app that was opened with it said of it as it was put away, null
     * where the app is opened and not made again. [fromRecents]: opened from the list of recent apps, where the system hands
     * over what the app was first opened with, though it was closed since.
     */
    fun waits(taken: Boolean?, fromRecents: Boolean): Boolean = if (taken == null) !fromRecents else !taken
}

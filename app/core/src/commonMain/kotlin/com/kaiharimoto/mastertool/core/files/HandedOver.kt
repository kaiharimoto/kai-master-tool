package com.kaiharimoto.mastertool.core.files

/**
 * What another app or the companion's shortcut handed Android's app and is not taken yet: a deck's file, by its address, or
 * the companion asked for. Android opens the app again with the intent it was first opened with, hours later too, and a deck
 * taken a second time stood over the one on the builder (B9). So it is taken once.
 */
data class HandedOver(val deck: String? = null, val companion: Boolean = false) {
    companion object {
        /**
         * What waits as the app's window is made. [kept] is what still waited in the window this one stands in for, null where
         * the app is [opened] and not made again: it alone counts then, since what the app was opened with was taken, or a
         * newer deck came after it. [fromRecents]: opened from the list of recent apps, where the system hands over what the
         * app was first opened with, though it was closed since.
         */
        fun waiting(opened: HandedOver, kept: HandedOver?, fromRecents: Boolean): HandedOver =
            kept ?: if (fromRecents) HandedOver() else opened
    }
}

package com.kaiharimoto.neue.platform

/**
 * Heavy Swarm staying up (Phase X, `X.md` §11), the desk's alone: while a campaign runs the system is asked not to sleep —
 * the display may. [hold] says why it could not, or null; [release] lets go. On a phone or tablet it is never held.
 */
expect object KeepAwake {
    fun hold(): String?
    fun release()
    val held: Boolean
}

/** The app started when the person logs in (`X.md` §11), so a running campaign is taken up; the desk's alone. */
expect object LoginStart {
    /** Turns it [on] or off; why it could not, or null. */
    fun set(on: Boolean): String?
}

package com.kaiharimoto.mastertool.core.data

/**
 * Where a stored document that does not read is kept whole (B643), before the app goes on with an empty one in its place.
 * What the app makes of it then is not the person's: sync meets its place afresh while it knows of one it did not before.
 */
fun interface Unread {
    /** Keeps [text], which was stored as [name], for the person to get back. False when it could not be kept. */
    fun keep(name: String, text: String): Boolean

    companion object {
        /** Nowhere: a test's, and the studio's. */
        val NOWHERE = Unread { _, _ -> true }
    }
}

/** Whether a file that says this holds nothing: an empty one, or one of zero bytes, as a power cut leaves. It is as none. */
fun holdsNothing(text: String): Boolean = text.all { it == '\u0000' || it.isWhitespace() }

package com.kaiharimoto.neue.platform

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.widget.Toast

/**
 * What [uri] holds; null where it is more than [most] bytes or cannot be read, which the person is told either way (B1319), but where
 * [quietly] one that cannot be read is one of several looked at. Off the main thread where the caller can.
 */
fun Context.handed(uri: Uri, most: Long, quietly: Boolean = false): ByteArray? {
    fun unread(): ByteArray? = null.also { if (!quietly) said(HandedFile.UNREAD) }
    val stream = runCatching { contentResolver.openInputStream(uri) }.getOrNull() ?: return unread()
    return try {
        stream.use { HandedFile.read(it, most) } ?: null.also { tooLarge(most) }
    } catch (e: OutOfMemoryError) {
        // Under its limit, and more than there is memory for: said as it is.
        tooLarge(HandedFile.ANY)
        null
    } catch (e: Exception) {
        unread()
    }
}

/** Said over whatever is on show: a file may be handed over before the app's own window is there to say it. */
fun Context.tooLarge(most: Long) = said(HandedFile.refused(most))

private fun Context.said(words: String) {
    val app = applicationContext
    Handler(Looper.getMainLooper()).post { Toast.makeText(app, words, Toast.LENGTH_LONG).show() }
}

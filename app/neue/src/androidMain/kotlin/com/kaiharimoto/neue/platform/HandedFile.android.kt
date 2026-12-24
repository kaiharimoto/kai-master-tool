package com.kaiharimoto.neue.platform

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.widget.Toast

/** What [uri] holds; null where it is more than [most] bytes, which the person is told, or cannot be read. Off the main thread where the caller can. */
fun Context.handed(uri: Uri, most: Long): ByteArray? {
    val stream = runCatching { contentResolver.openInputStream(uri) }.getOrNull() ?: return null
    val read = runCatching { stream.use { HandedFile.read(it, most) } }.getOrElse { return null }
    if (read == null) tooLarge(most)
    return read
}

/** Said over whatever is on show: a file may be handed over before the app's own window is there to say it. */
fun Context.tooLarge(most: Long) {
    val app = applicationContext
    Handler(Looper.getMainLooper()).post { Toast.makeText(app, HandedFile.refused(most), Toast.LENGTH_LONG).show() }
}

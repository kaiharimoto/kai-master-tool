package com.kaiharimoto.neue.platform

/** A phone or tablet supervises a campaign; it never runs one (`X.md` D4), so it holds nothing. */
actual object KeepAwake {
    actual fun hold(): String? = "A campaign runs on the desk."
    actual fun release() = Unit
    actual val held: Boolean get() = false
}

actual object LoginStart {
    actual fun set(on: Boolean): String? = if (on) "A campaign runs on the desk." else null
}

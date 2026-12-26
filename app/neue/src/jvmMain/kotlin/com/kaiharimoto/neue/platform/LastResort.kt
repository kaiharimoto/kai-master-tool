package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.neue.CLOSING_MS
import java.awt.Window

/**
 * The app's end where the close cannot come to its own (B1181): a data folder whose drive no longer answers holds whoever touches
 * it, the window's thread among them, and the window stood there for good. Begun with the close, by whichever way out, before
 * anything of it touches a file, on a thread that touches none. [PAST_MS] past the close's own limit the process ends, whatever is
 * stuck, with no hook asked: one of them writes the log. A close that is only slow is over by then.
 *
 * The windows are put away first: a thread the system itself cannot end, as on a drive that is frozen, keeps the process's hold on
 * the screen, and its last picture stood there after it.
 */
internal object LastResort {
    private const val PAST_MS = 3_000L

    /** What it does is written down as it begins, since the log may be what hangs. */
    val words = "closing: whatever still hangs in ${(CLOSING_MS + PAST_MS) / 1_000} seconds is left, and the app ends"

    @Volatile
    private var told: Thread? = null

    fun begin() = begin(CLOSING_MS + PAST_MS, { DiagnosticLog.event(words) }) {
        // On a thread of its own: whoever is stuck may hold what the window's own system asks for.
        Background.thread("the windows, put away") { Window.getWindows().forEach { runCatching { it.isVisible = false } } }.join(1_000)
        Runtime.getRuntime().halt(0)
    }

    @Synchronized
    internal fun begin(afterMs: Long, tell: () -> Unit, end: () -> Unit) {
        if (told != null) return
        Background.thread("the last resort") {
            Thread.sleep(afterMs)
            end()
        }
        told = Background.thread("the last resort's word") { runCatching { tell() } }
    }

    /** That word is in the log before the log's last line, where the disk answers. */
    fun toldFirst() {
        told?.join(300)
    }
}

package com.kaiharimoto.neue.platform

import com.kaiharimoto.neue.ai.UnreadableFile
import java.io.File

/**
 * What a file the app is about to write over holds (B430). One that is there and does not read is never taken for one that is
 * not there: whoever writes would put a new file in its place, and all it held would be gone.
 */
object FileToChange {
    private const val TRIES = 3
    private const val TRY_AGAIN_MS = 40L

    /**
     * [f] as [decode] makes it; null when it is not there. [UnreadableFile], which names it [name], when it is there and cannot be
     * read, asked a few times since another program may hold it for a moment (Windows, a cloud's folder), or when [decode] makes
     * nothing of it. Not on the frame thread: it may wait.
     */
    fun <T : Any> read(f: File, name: String, decode: (String) -> T?): T? {
        for (again in 1..TRIES) {
            if (!f.exists()) return null
            val text = runCatching { f.readText() }.getOrNull()
            if (text != null) return decode(text) ?: throw UnreadableFile(name, again = false)
            if (again < TRIES) Thread.sleep(TRY_AGAIN_MS)
        }
        throw UnreadableFile(name)
    }
}

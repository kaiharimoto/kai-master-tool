package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.files.isFileOfNothing
import java.io.File

/**
 * What a file the app is about to write over holds (B430). One that is there and does not read is never taken for one that is
 * not there: whoever writes would put a new file in its place, and all it held would be gone.
 */
object FileToChange {
    private const val TRIES = 3
    private const val TRY_AGAIN_MS = 40L

    /**
     * [f] as [decode] makes it; null when it is not there, or holds nothing at all ([isFileOfNothing]). [UnreadableFile], which names it [name], when it is there and cannot be
     * read, asked a few times since another program may hold it for a moment (Windows, a cloud's folder), or when [decode] makes
     * nothing of it. On the frame thread [tries] is 1, since it waits between them.
     */
    fun <T : Any> read(f: File, name: String, decode: (String) -> T?, tries: Int = TRIES): T? {
        for (again in 1..tries) {
            if (!f.exists()) return null
            val text = runCatching { f.readText() }.getOrNull()
            if (text != null && isFileOfNothing(text)) return null
            if (text != null) return decode(text) ?: throw UnreadableFile(name, again = false)
            if (again < tries) Thread.sleep(TRY_AGAIN_MS)
        }
        throw UnreadableFile(name)
    }
}

/**
 * A file that is there and could not be read, so that nothing was written: in words, for Ai and for the person. [again] false
 * for one that was read and says nothing this version knows, which asking again does not change. [said] in the place of both.
 */
open class UnreadableFile(path: String, val again: Boolean = true, said: String? = null) : java.io.IOException(
    said ?: if (again) "$path is there but could not be read just now, so nothing was written and it is as it was. Another program may be holding it: try again in a moment."
    else "$path is there but this version of Neue cannot read what it says, so nothing was written and it is as it was. A newer version may have written it: update Neue. If it is damaged, put it back from a backup.",
)

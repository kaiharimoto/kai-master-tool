package com.kaiharimoto.neue.platform

import java.io.File

/**
 * What an export is to write, kept while the system's own screen asks where (2026-12, B521). Android may end the app under
 * that screen and make it again for the answer, and by then the screen has made the file: with the words gone it stayed
 * empty, under the name the person chose, and nobody was told. [file] is the one they wait in; it is never a deck's own.
 */
class KeptExport(private val file: File) {
    /** [content] kept for whoever takes the answer. A folder that will not be written leaves it to this activity alone. */
    fun keep(content: String) {
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(content)
        }.onFailure { file.delete() }
    }

    /** What was kept, once: the answer has come, and nothing waits after it. Null when there is none. */
    fun take(): String? = runCatching { file.takeIf { it.isFile }?.readText() }.getOrNull().also { file.delete() }
}

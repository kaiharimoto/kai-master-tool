package com.kaiharimoto.neue.ai

import java.io.File
import java.nio.file.InvalidPathException

/**
 * A picture kept beside a conversation or a course, by the name written there. Such a file may have come from another device,
 * so its names are read here and nowhere else: a plain name inside the pictures' own folder, on its real path once every
 * link is followed. Any other is no picture.
 */
object PictureFiles {
    private const val CONVERSATIONS = "images/"

    /** [name], as a turn has it (`images/<session>/<sha1>.<ext>`), under Ai's folder [aiRoot]. */
    fun ofConversation(aiRoot: File, name: String): File? =
        name.takeIf { it.startsWith(CONVERSATIONS) }?.let { inside(File(aiRoot, CONVERSATIONS), it.removePrefix(CONVERSATIONS)) }

    /** [name] in [folder], when it is a file there. */
    fun inside(folder: File, name: String): File? {
        val plain = name.split('/').all { part -> part.isNotBlank() && part != "." && part != ".." && part.none { it == '\\' || it == ':' || it.isISOControl() } }
        if (!plain) return null
        return runCatching {
            File(folder, name).takeIf { it.isFile && real(it).startsWith(real(folder)) }
        }.getOrNull()
    }

    /** Where [file] really is. A system whose language cannot write a name has no path for it, and says it the older way. */
    private fun real(file: File): File = try {
        file.toPath().toRealPath().toFile()
    } catch (e: InvalidPathException) {
        file.canonicalFile
    }
}

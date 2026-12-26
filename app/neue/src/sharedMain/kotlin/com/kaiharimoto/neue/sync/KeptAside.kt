package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.files.WholeBatch
import com.kaiharimoto.neue.platform.Platform
import java.io.File

/**
 * What sync puts aside (B900): the older of two versions of a file that two devices changed, where it can be only one of them. On
 * the device that settled it alone, in `<data>/sync/kept`, under the path the file has in its own place.
 */
object KeptAside {
    const val FOLDER = "sync/kept"
    private val root get() = File(Platform.dataDir, FOLDER)

    /** [bytes], another version of [path], which [from] had. [print] tells two of them apart. */
    fun keep(path: String, bytes: ByteArray, from: String, print: String) {
        val name = path.substringAfterLast('/')
        val stem = if ('.' in name) name.substringBeforeLast('.') else name
        val end = name.substringAfterLast('.', "txt")
        val by = from.map { if (it.isLetterOrDigit() || it in " -_") it else '_' }.joinToString("")
        val at = File(File(root, path.substringBeforeLast('/', "")), "$stem (from $by) $print.$end")
        // Belt and braces: whatever the path said, the file stays inside the folder.
        require(at.canonicalPath.startsWith(root.canonicalPath + File.separator)) { "A path that leaves the folder: $path" }
        // On the disk, its name too, before the other version takes the file's place: a power cut else leaves neither of the two.
        WholeBatch().use {
            it.put(at, bytes)
            it.settle()
        }
    }

    /** Whose of [deck] is gone: a deck's files are named by its id, or lie in a folder that is. */
    fun forget(deck: String) {
        val id = AiMemory.safeId(deck)
        root.walkBottomUp().filter { it.isFile }.forEach { file ->
            val parts = file.relativeTo(root).invariantSeparatorsPath.split('/')
            if (parts.any { it == deck || it == id || it.startsWith("$id.") || it.startsWith("$id ") }) file.delete()
        }
    }
}

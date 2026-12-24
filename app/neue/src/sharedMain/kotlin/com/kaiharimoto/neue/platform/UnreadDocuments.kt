package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.data.Unread
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.ai.AiFiles
import java.io.File

/**
 * The person's stored documents that did not read (B643), each kept whole as a file in `<data>/backups/unread` before the app
 * goes on with an empty one: the webs, Prep, the settings, or what a deck carries beside its cards. A newer version's shape met
 * after going back to an older one is the likely cause. Nothing here is ever deleted or written over, and the same text is kept
 * once. [names] is what sync asks (`SyncMemory`): with a new one it meets its place afresh, so what is missing here is taken
 * from there, never deleted there.
 */
object UnreadDocuments : Unread {
    /** Beside the files, once the person was told of them: their names. */
    private const val TOLD = "told.txt"

    /** Where they are kept; a test puts them elsewhere. */
    internal var folder: () -> File = { File(Platform.dataDir, "backups/unread") }

    /** Whether one could not be kept since the app was opened: sync waits then, and nothing is written over it. */
    @Volatile
    var lost = false
        private set

    @Synchronized
    override fun keep(name: String, text: String): Boolean {
        val safe = name.map { if (it.isLetterOrDigit() || it == '.' || it == '-') it else '_' }.joinToString("").take(80)
        val bytes = text.encodeToByteArray()
        val file = File(folder(), "$safe-${Sha256.hex(bytes).take(12)}.json")
        val kept = runCatching {
            if (!file.isFile || !file.readBytes().contentEquals(bytes)) AiFiles(folder()).write(file.name, text)
            file.readBytes().contentEquals(bytes)
        }.getOrDefault(false)
        if (!kept) lost = true
        return kept
    }

    /** Every one ever kept and still there, by its file's name. */
    fun names(): List<String> = folder().listFiles { f -> f.isFile && f.extension == "json" }.orEmpty().map { it.name }.sorted()

    /** One the person was not told of; null when there is none. */
    fun untold(): File? {
        val told = runCatching { File(folder(), TOLD).readLines() }.getOrDefault(emptyList())
        return names().firstOrNull { it !in told }?.let { File(folder(), it) }
    }

    /** The person was told, of every one there is. */
    fun told() {
        runCatching { File(folder(), TOLD).writeText(names().joinToString("\n")) }
    }

    /** What is said of [file]. */
    fun words(file: File): String {
        val what = when (file.name.substringBeforeLast('-')) {
            WebLibrary.KEY -> "Your webs"
            PrepDoc.KEY -> "Your tournament prep"
            NeuePreferences.KEY, "deckbuilder.ui" -> "Your settings"
            else -> "A deck's groups and siding"
        }
        return "$what could not be read, so the app started again without them. Nothing was deleted: what was stored is kept in " +
            "${file.path}. If this device syncs, the next sync brings back what your other devices hold."
    }

    /** As the app is opened again, for a test. */
    internal fun reset() {
        lost = false
    }
}

package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.data.Unread
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.ai.AiFiles
import kotlinx.coroutines.flow.MutableStateFlow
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
    val lost: Boolean get() = losing.value

    /** [lost] as it changes: said to the person, for whom what is changed in such a deck's groups is not stored. */
    val losing = MutableStateFlow(false)

    @Synchronized
    override fun keep(name: String, text: String): Boolean {
        val safe = name.map { if (it.isLetterOrDigit() || it == '.' || it == '-') it else '_' }.joinToString("").take(80)
        val bytes = text.encodeToByteArray()
        val kept = runCatching {
            val file = File(folder(), "$safe-${Sha256.hex(bytes).take(12)}.json")
            if (!file.isFile || !file.readBytes().contentEquals(bytes)) AiFiles(folder()).write(file.name, text)
            file.readBytes().contentEquals(bytes)
        }.getOrDefault(false)
        if (!kept) losing.value = true
        return kept
    }

    /**
     * [file], which does not read, moved here byte for byte: whether it was, and is kept whole. One that [reads] by now stays. It is no document of the library's: its
     * name ends as none of [names] does, so sync goes on as it was.
     */
    fun setAside(file: File, reads: (String) -> Boolean): Boolean = runCatching {
        val bytes = file.readBytes()
        if (reads(bytes.decodeToString())) return false
        val kept = File(folder(), "duel-${Sha256.hex(bytes).take(12)}.txt")
        if (!kept.isFile || !kept.readBytes().contentEquals(bytes)) {
            folder().mkdirs()
            val half = File(folder(), ".${kept.name}.tmp")
            half.writeBytes(bytes)
            java.nio.file.Files.move(half.toPath(), kept.toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING)
        }
        kept.readBytes().contentEquals(bytes) && file.delete()
    }.getOrDefault(false)

    /** Every one ever kept and still there, by its file's name. */
    fun names(): List<String> = folder().listFiles { f -> f.isFile && f.extension == "json" }.orEmpty().map { it.name }.sorted()

    /** Those the person was not told of. */
    fun untold(): List<File> {
        val told = runCatching { File(folder(), TOLD).readLines() }.getOrDefault(emptyList())
        return names().filter { it !in told }.map { File(folder(), it) }
    }

    /** The person was told of [files]. */
    fun told(files: List<File>) {
        runCatching { File(folder(), TOLD).appendText(files.joinToString("") { it.name + "\n" }) }
    }

    /** What is said of [files]: what they are, that nothing is lost, where they lie, and how what is missing comes back. */
    fun words(files: List<File>): String {
        val kinds = files.map {
            when (it.name.substringBeforeLast('-')) {
                WebLibrary.KEY -> "your webs"
                PrepDoc.KEY -> "your tournament prep"
                NeuePreferences.KEY, PreferencesRepository.KEY -> SETTINGS
                else -> "a deck's groups and siding"
            }
        }
        val each = kinds.groupingBy { it }.eachCount().map { (kind, n) -> if (n > 1 && kind.startsWith("a deck")) "$n decks' groups and siding" else kind }
        // Where this device syncs is one of its settings.
        val back = if (SETTINGS in kinds) "Sync was set up in your settings: set it up again in Settings › Sync, and it brings back what your other devices hold."
            else "If this device syncs, the next sync brings back what your other devices hold."
        return "The app could not read ${each.joinToString(", ")}, and goes on without them. Nothing was deleted: what was stored is kept in ${folder().path}. $back"
    }

    /** Said where one could be neither read nor kept ([losing]). */
    const val NOT_KEPT = "Something in your library could not be read, and there was no room to set it aside. It is left as it is, so changes to it, " +
        "or to that deck's groups and siding, are not saved, and sync waits. Free some space, then open the app again."

    private const val SETTINGS = "your settings"

    /** As the app is opened again, for a test. */
    internal fun reset() {
        losing.value = false
    }
}

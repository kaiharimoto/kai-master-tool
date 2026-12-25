package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ydk.DeckFile
import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.Exported
import com.kaiharimoto.mastertool.ui.ImportedFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Deck files through the operating system's own dialogs.
 *
 * `FileDialog` rather than Swing's `JFileChooser`: it is the native dialog on
 * Windows and macOS — recent folders, the sidebar, everything a person already
 * knows — where the Swing one is a 1998 imitation of it. It is modal, so it
 * opens through [SystemDialogs].
 */
class NeueFileAccess : DeckFileAccess {

    override suspend fun importDeck(): ImportedFile? {
        // Windows ignores the filter; a pattern in the name field is what it reads.
        val file = SystemDialogs.open("Import deck", { name -> name.endsWith(".ydk", true) || name.endsWith(".ydkx", true) }, "*.ydk;*.ydkx")
            ?: return null
        return withContext(Dispatchers.IO) { runCatching { ImportedFile(file.name, DeckFile.text(file.readBytes())) }.getOrNull() }
    }

    override suspend fun exportDeck(suggestedName: String, content: String): Exported {
        val file = SystemDialogs.save("Export deck", suggestedName) ?: return Exported.PutAway
        return withContext(Dispatchers.IO) { exported(file, content) }
    }

    /** A desktop has no share sheet: write the file and show it in its folder. */
    override suspend fun shareDeck(suggestedName: String, content: String) {
        withContext(Dispatchers.IO) {
            val file = sharedFile(File(System.getProperty("java.io.tmpdir")), suggestedName)
            runCatching {
                file.writeText(content)
                Platform.open(file.parentFile)
            }
        }
    }
}

/** [content] written to [file], or why not. */
internal fun exported(file: File, content: String): Exported =
    runCatching { file.writeText(content) }.fold({ Exported.Written }) { Exported.Failed(it.message) }

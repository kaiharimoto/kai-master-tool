package com.kaiharimoto.neue.platform

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.awt.EventQueue
import java.awt.FileDialog
import java.awt.Frame
import java.io.File
import javax.swing.JFileChooser
import javax.swing.JOptionPane
import javax.swing.Timer

/**
 * The system's file dialogs, every one the desk opens (kai's crash on 1.2.15, Windows: Attach a picture in Ai's chat).
 *
 * A modal dialog runs an event loop of its own until it closes. Opened inside a coroutine that Compose's frame dispatcher
 * was running — a click's handler, `Platform.pick` — that loop drew frames, the frames ran the dispatcher again from
 * inside its own run, and it resumed a continuation it was still in the middle of:
 * `CoroutinesInternalError … CompletedContinuation cannot be cast to DispatchedContinuation`, and the app closed.
 *
 * So a dialog is opened here only: the caller's coroutine moves to the IO pool and asks the UI thread to show it as an
 * event of its own ([EventQueue.invokeAndWait]). The dialog's loop then runs inside that event — never inside a frame —
 * and the caller waits on the IO thread, not the UI thread. `SystemDialogsLawTest` holds every `FileDialog` and
 * `JFileChooser` in the desk's code to this file.
 */
internal object SystemDialogs {

    /** A file to open, or null when the dialog is closed. [pattern] is what Windows reads in the name field (it ignores [accept]). */
    suspend fun open(title: String, accept: (String) -> Boolean, pattern: String? = null): File? = shown {
        val dialog = FileDialog(null as Frame?, title, FileDialog.LOAD).apply {
            setFilenameFilter { _, name -> accept(name) }
            if (pattern != null) file = pattern
            isVisible = true
        }
        val name = dialog.file ?: return@shown null
        File(dialog.directory, name)
    }

    /** Words in a window of their own, before the app has one: until they are read, or for [ms] at the most. */
    fun say(title: String, words: String, ms: Int) {
        runCatching {
            EventQueue.invokeAndWait {
                val dialog = JOptionPane(words, JOptionPane.INFORMATION_MESSAGE).createDialog(title)
                Timer(ms) { dialog.dispose() }.apply { isRepeats = false }.start()
                dialog.isVisible = true
            }
        }
    }

    /** Where to save [name], or null when the dialog is closed. */
    suspend fun save(title: String, name: String): File? = shown {
        val dialog = FileDialog(null as Frame?, title, FileDialog.SAVE).apply {
            file = name
            isVisible = true
        }
        val chosen = dialog.file ?: return@shown null
        File(dialog.directory, chosen)
    }

    /**
     * [chosen] with the [kind] its name was typed without. The dialog asked about the name as it was typed, so one completed here
     * never falls on a file that is there: it takes a number (B88).
     */
    fun ofKind(chosen: File, kind: String): File =
        if (kind.isEmpty() || chosen.name.endsWith(".$kind", ignoreCase = true)) {
            chosen
        } else {
            generateSequence(1) { it + 1 }
                .map { n -> File(chosen.parentFile, if (n == 1) "${chosen.name}.$kind" else "${chosen.name} ($n).$kind") }
                .first { !it.exists() }
        }

    /**
     * A folder: on macOS the system's own, `FileDialog` asked for folders; elsewhere Swing's chooser set to folders, since
     * Windows' `FileDialog` cannot choose one.
     */
    suspend fun folder(title: String): File? = shown {
        val mac = System.getProperty("os.name").orEmpty().lowercase().contains("mac")
        if (mac) {
            System.setProperty("apple.awt.fileDialogForDirectories", "true")
            try {
                val dialog = FileDialog(null as Frame?, title, FileDialog.LOAD)
                dialog.isVisible = true
                val dir = dialog.directory ?: return@shown null
                val name = dialog.file ?: return@shown File(dir)
                File(dir, name)
            } finally {
                System.setProperty("apple.awt.fileDialogForDirectories", "false")
            }
        } else {
            val chooser = JFileChooser(System.getProperty("user.home")).apply {
                dialogTitle = title
                fileSelectionMode = JFileChooser.DIRECTORIES_ONLY
                isAcceptAllFileFilterUsed = false
            }
            if (chooser.showOpenDialog(null) == JFileChooser.APPROVE_OPTION) chooser.selectedFile else null
        }
    }

    /** [show] on the UI thread as an event of its own, the caller waiting off it. */
    private suspend fun <T> shown(show: () -> T): T = withContext(Dispatchers.IO) {
        var result: Result<T>? = null
        EventQueue.invokeAndWait { result = runCatching(show) }
        result!!.getOrThrow()
    }
}

package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * A system dialog opened inside a frame closed the app (kai's crash on 1.2.15: Attach a picture in Ai's chat): its modal
 * loop ran Compose's frame dispatcher again from inside its own run. Every `FileDialog` and `JFileChooser` lives in
 * `platform/SystemDialogs.kt`, which opens each as an event of its own with the caller waiting off the UI thread.
 */
class SystemDialogsLawTest {
    @Test
    fun everyDialogOpensThroughSystemDialogs() {
        val opens = Regex("""\b(FileDialog|JFileChooser|JDialog|JOptionPane)\s*\(|\bshow(Open|Save)?Dialog\s*\(|createSecondaryLoop""")
        val found = listOf("src/jvmMain", "src/sharedMain", "src/commonMain").flatMap { root ->
            File(root).walkTopDown().filter { it.isFile && it.extension == "kt" && it.name != "SystemDialogs.kt" }.flatMap { f ->
                f.readLines().withIndex().filter { (_, line) -> opens.containsMatchIn(line) }.map { (i, line) -> "${f.name}:${i + 1} ${line.trim()}" }
            }
        }
        assertTrue(found.isEmpty(), "a dialog opens outside SystemDialogs: $found")
    }
}

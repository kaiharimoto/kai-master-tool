package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * On Android a document the person picked is opened to be cut first (`"wt"`): opened plainly, some places keep what is longer in
 * the old file after the new one's end, and an exported deck then holds the old one's last cards (B509). Read from the source,
 * since no test here runs Android.
 */
class DocumentsWrittenWholeTest {
    @Test
    fun everyDocumentIsCutBeforeItIsWritten() {
        val android = listOf("../androidApp/src/main", "src/androidMain", "../builder/src/androidMain", "../table/src/androidMain").map(::File)
        val opened = android.flatMap { root -> root.walkTopDown().filter { it.extension == "kt" }.toList() }.flatMap { file ->
            file.readLines().map { it.substringBefore("//") }.filter { "openOutputStream(" in it }.map { file.name to it.trim() }
        }
        assertTrue(opened.size >= 2, "the export and the sync folder: $opened")
        assertEquals(emptyList(), opened.filterNot { "\"wt\")" in it.second }, "each asks for the old file to be cut")
    }
}

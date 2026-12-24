package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.KeptExport
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** An export's words outlive the activity that asked where to put them, and no longer than the answer (B521). */
class KeptExportTest {
    private val folder = Files.createTempDirectory("export").toFile()
    private val file = File(folder, "asked/export.txt")

    @Test
    fun anActivityMadeAgainWritesWhatTheOneBeforeItWasAskedTo() {
        KeptExport(file).keep("#main\n900000001\n")
        KeptExport(file).keep("#main\n900000002 é\n")
        assertEquals("#main\n900000002 é\n", KeptExport(file).take(), "the last asked for")
        assertNull(KeptExport(file).take(), "once")
    }

    @Test
    fun aFolderThatCannotBeWrittenKeepsNothingAndThrowsNothing() {
        File(folder, "asked").writeText("a file where the folder goes")
        KeptExport(file).keep("#main\n")
        assertNull(KeptExport(file).take())
    }
}

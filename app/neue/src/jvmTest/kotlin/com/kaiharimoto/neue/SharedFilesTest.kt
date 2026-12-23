package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.sharedFile
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals

/** The file a share sheet is handed (B505). */
class SharedFilesTest {
    private val folder: File = Files.createTempDirectory("shared").toFile()

    @Test
    fun aDeckWithASlashInItsNameIsWrittenToBeShared() {
        val file = sharedFile(File(folder, "shared"), "Fire/Water.ydkx")
        file.writeText("#main")
        assertEquals("Fire Water.ydkx", file.name)
        assertEquals(File(folder, "shared"), file.parentFile)
    }
}

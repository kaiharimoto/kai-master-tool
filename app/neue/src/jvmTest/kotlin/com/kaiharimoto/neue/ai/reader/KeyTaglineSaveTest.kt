package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.neue.ai.AiFiles
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.json.jsonObject

class KeyTaglineSaveTest {
    @Test
    fun anEditReopensAndMergesWithNewerChapterEditsButRefusesAConflictingCover() {
        val folder = Files.createTempDirectory("book-tagline").toFile()
        try {
            val files = AiFiles(folder)
            val path = GuideBook.path("test")
            val original = KeyTagline()
            val custom = KeyTagline(KeyTagline.CUSTOM, "Hands with an answer", "50%")
            val newerChapter = """{"title":"Test","chapters":[{"id":"first","title":"Newest chapter"}],"newField":{"schema":7}}"""
            files.write(path, newerChapter)
            saveKeyTagline(files, "test", original, custom)
            val saved = files.read(path)!!
            val reopened = GuideBook.read(saved)!!
            assertEquals(custom, reopened.keyTagline)
            assertEquals("Newest chapter", reopened.chapters.single().title)
            assertEquals(GuideBook.json.parseToJsonElement(newerChapter).jsonObject["newField"], GuideBook.json.parseToJsonElement(saved).jsonObject["newField"])
            assertTrue(reopened.updatedAt > 0)
            saveKeyTagline(files, "test", original, custom)
            assertEquals(saved, files.read(path))
            assertFailsWith<IllegalStateException> { saveKeyTagline(files, "test", original, KeyTagline(KeyTagline.NONE)) }
            assertEquals(saved, files.read(path))
        } finally {
            folder.deleteRecursively()
        }
    }
}

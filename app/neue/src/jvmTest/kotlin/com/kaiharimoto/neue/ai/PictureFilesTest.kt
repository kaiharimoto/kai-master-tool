package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import java.io.File
import java.nio.file.Files
import java.util.Base64
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PictureFilesTest {
    private val data = Files.createTempDirectory("pictures").toFile()
    private val root = File(data, "ai").apply { mkdirs() }
    private val files = AiFiles(root)

    @AfterTest
    fun clean() {
        data.deleteRecursively()
    }

    private fun put(path: String) = File(data, path).apply { parentFile.mkdirs(); writeText("not a picture") }

    private fun link(at: File, to: File): Boolean = runCatching { at.parentFile.mkdirs(); Files.createSymbolicLink(at.toPath(), to.toPath()) }.isSuccess

    private fun sent(name: String): String? =
        files.hydrate(listOf(ChatTurn.user("x").copy(parts = listOf(Part.Image(name, "image/png"))))).single().parts.filterIsInstance<Part.Image>().single().data

    @Test
    fun whatTheAppKeepsIsRead() {
        val bytes = byteArrayOf(1, 2, 3)
        for (mime in listOf("image/png", "image/jpeg", "image/webp", "image/gif")) {
            for (session in listOf("s-1", "course-made up/1", "..", "\u86c7")) {
                val kept = files.putImage(session, bytes, mime, 1, 1)
                assertContentEquals(bytes, files.imageBytes(kept.file), kept.file)
                assertEquals(Base64.getEncoder().encodeToString(bytes), sent(kept.file), kept.file)
            }
        }
    }

    @Test
    fun aNameThatLeadsElsewhereIsNoPicture() {
        val outside = put("kept.txt")
        put("ai/MEMORY.md")
        put("ai/sessions/s.json")
        put("ai/images-more/s/a.png")
        put("ai/images/s/a.png")
        val names = listOf(
            "../kept.txt", "images/../../kept.txt", "images/s/../../../kept.txt", "images/s/../s/a.png", "images/./s/a.png", "images//s/a.png",
            outside.absolutePath, "images/" + outside.absolutePath, "C:/kept.txt", "C:kept.txt", "images/C:/kept.txt", "images/s/a.png:more", "..\\kept.txt",
            "images\\..\\..\\kept.txt", "images/s\\a.png", "//made-up/kept.txt", "\\\\made-up\\kept.txt", "MEMORY.md", "sessions/s.json",
            "images-more/s/a.png", "images", "images/", "images/s", "images/s/", "", " ", "images/s/a.png\u0000", "images/s/none.png",
        )
        for (name in names) {
            assertNull(files.imageBytes(name), name)
            assertNull(sent(name), name)
        }
    }

    @Test
    fun aLinkThatLeadsOutIsNoPictureAndTheFolderMayBeOneItself() {
        val outside = put("kept.txt")
        // Where the system makes no links for a test, there is nothing to ask.
        if (!link(File(root, "images/s/a.png"), outside)) return
        link(File(root, "images/away"), data)
        assertNull(sent("images/s/a.png"))
        assertNull(sent("images/away/kept.txt"))
        put("ai/images/s/real.png")
        link(File(root, "images/s/near.png"), File(root, "images/s/real.png"))
        assertEquals(sent("images/s/real.png"), sent("images/s/near.png"))
        val moved = File(data, "moved")
        link(moved, root)
        assertContentEquals("not a picture".toByteArray(), AiFiles(moved).imageBytes("images/s/real.png"))
    }

    @Test
    fun aCoursesPictureIsReadInItsOwnFolder() {
        val folder = put("ai/courses/c/pictures/1/2.png").parentFile
        put("ai/courses/c/course.json")
        assertEquals("2.png", PictureFiles.inside(folder, "2.png")?.name)
        listOf("../../course.json", "../1/2.png", "", ".", "..", File(folder, "2.png").absolutePath).forEach { assertNull(PictureFiles.inside(folder, it), it) }
    }
}

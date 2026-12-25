package com.kaiharimoto.neue.platform

import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class FolderNamesTest {
    /**
     * B1064: a folder of many files renamed in its capitals alone elsewhere: each of its files is asked for by the new name while the old
     * one stands. The folder is looked at once, and again once one of its files is gone.
     */
    @Test
    fun aFolderOfManyFilesIsLookedAtOnce() {
        val root = Files.createTempDirectory("names").toFile()
        try {
            val old = (0 until 300).map { "files/notes/$it.md" }
            val new = (0 until 300).map { "files/Notes/$it.md" }
            root.resolve("files/notes/deep").mkdirs()
            old.forEach { root.resolve(it).writeText("made up") }
            val names = FolderNames(folds = true)
            repeat(3) { new.forEach { assertTrue(names.other(root, it, clear = true), it) } }
            assertTrue(names.listings < 12, "${names.listings}")
            // One gone at a time: what stands is looked at again, and is in nobody's way with the last.
            old.forEachIndexed { n, file ->
                assertFalse(names.other(root, file), "it is here by its own name")
                assertTrue(root.resolve(file).delete())
                names.gone(root, file)
                assertEquals(n < old.lastIndex, names.other(root, new[0]), file)
            }
            assertFalse(names.other(root, new[0], clear = true))
            assertEquals(listOf("Notes"), root.resolve("files").list().orEmpty().toList())
            val before = names.listings
            new.forEach {
                assertFalse(names.other(root, it, clear = true), it)
                root.resolve(it).writeText("made up")
                names.made(root, it)
            }
            assertTrue(names.listings - before < 6, "${names.listings - before}")
        } finally {
            root.deleteRecursively()
        }
    }
}

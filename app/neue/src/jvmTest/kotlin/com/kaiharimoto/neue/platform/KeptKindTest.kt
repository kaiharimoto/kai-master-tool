package com.kaiharimoto.neue.platform

import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals

/** The system's dialog asks before a file is written over, of the name as it was typed: one the app completes is its own to look at (B88). */
class KeptKindTest {
    @Test
    fun aNameTheAppCompletesNeverFallsOnAnotherFile() {
        val dir = Files.createTempDirectory("kept-kind").toFile()
        try {
            fun kept(name: String) = SystemDialogs.ofKind(File(dir, name), "png").name
            assertEquals("deck.png", kept("deck"))
            File(dir, "deck.png").writeText("mine")
            assertEquals("deck (2).png", kept("deck"))
            File(dir, "deck (2).png").writeText("mine too")
            assertEquals("deck (3).png", kept("deck"))
            assertEquals("deck.png", kept("deck.png"), "the dialog asked about this one")
            assertEquals("DECK.PNG", kept("DECK.PNG"))
            assertEquals("deck", SystemDialogs.ofKind(File(dir, "deck"), "").name)
        } finally {
            dir.deleteRecursively()
        }
    }
}

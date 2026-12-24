package com.kaiharimoto.neue.ai

import java.io.File
import java.io.IOException
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A phone's keys over a system that may not answer: what passes loses nothing, and what never passes is kept aside. */
class SealedKeysTest {
    private val folder: File = Files.createTempDirectory("sealed-keys").toFile()
    private val file = File(folder, "secrets/credentials.bin")

    /** Turns every byte over, and refuses to open for now ([busy]) or for good ([gone]). */
    private class Turned(var busy: Boolean = false, var gone: Boolean = false, var shuts: Boolean = true) : KeySeal {
        /** How often yet it says that it has nothing to open with, though it has. */
        var away = 0

        override fun shut(plain: ByteArray): ByteArray = if (shuts) turned(plain) else throw IOException("made-up-key-1 is not shut")
        override fun open(kept: ByteArray): ByteArray = when {
            busy -> throw IOException("made-up-key-1 is not opened")
            gone || away-- > 0 -> throw KeySeal.NeverOpened()
            else -> turned(kept)
        }
        private fun turned(of: ByteArray) = ByteArray(of.size) { of[it].toInt().inv().toByte() }
    }

    private val seal = Turned()
    private val keys = SealedKeys(file, seal)

    @AfterTest
    fun cleared() {
        folder.deleteRecursively()
    }

    @Test
    fun keysAreKeptShutAndReadAgain() {
        assertNull(keys.get("ai:one"))
        assertTrue(keys.put("ai:one", "made-up-key-1").isSuccess && keys.put("ai:two", "made-up-key-2").isSuccess)
        assertFalse(file.readBytes().decodeToString().contains("made-up"))
        val again = SealedKeys(file, seal)
        assertEquals("made-up-key-1", again.get("ai:one"))
        assertEquals(setOf("made-up-key-1", "made-up-key-2"), again.values().toSet())
        assertTrue(again.remove("ai:one").isSuccess)
        assertNull(keys.get("ai:one"))
    }

    @Test
    fun aSystemThatDoesNotAnswerNowLosesNoKey() {
        keys.put("ai:one", "made-up-key-1")
        val before = file.readBytes()
        seal.busy = true
        assertNull(keys.get("ai:one"))
        for (refused in listOf(keys.put("ai:two", "made-up-key-2"), keys.remove("ai:one"))) {
            assertFalse(refused.exceptionOrNull()?.message.orEmpty().contains("made-up"), "no key is in what is said")
            assertTrue(refused.isFailure)
        }
        assertContentEquals(before, file.readBytes())
        seal.busy = false
        seal.shuts = false
        assertTrue(keys.put("ai:two", "made-up-key-2").isFailure)
        assertContentEquals(before, file.readBytes())
        seal.shuts = true
        assertEquals("made-up-key-1", keys.get("ai:one"))
    }

    @Test
    fun aSystemThatSaysOnceThatItHasNoKeyIsAskedAgain() {
        keys.put("ai:one", "made-up-key-1")
        seal.away = 1
        assertTrue(keys.put("ai:two", "made-up-key-2").isSuccess)
        assertEquals(setOf("made-up-key-1", "made-up-key-2"), keys.values().toSet())
        assertEquals(listOf("credentials.bin"), file.parentFile.list()?.toList(), "nothing is set aside")
    }

    @Test
    fun keysThatNeverOpenAreKeptAsideAsTheNextIsSaved() {
        keys.put("ai:one", "made-up-key-1")
        val first = file.readBytes()
        seal.gone = true
        assertNull(keys.get("ai:one"))
        assertContentEquals(first, file.readBytes(), "a look moves nothing")
        assertTrue(keys.put("ai:two", "made-up-key-2").isSuccess)
        val second = file.readBytes()
        assertTrue(keys.put("ai:three", "made-up-key-3").isSuccess)
        assertContentEquals(first, File(folder, "secrets/credentials.bin.old-1").readBytes())
        assertContentEquals(second, File(folder, "secrets/credentials.bin.old-2").readBytes(), "over none kept before")
        seal.gone = false
        assertEquals(listOf("made-up-key-3"), keys.values().toList())
    }
}

package com.kaiharimoto.neue.platform

import java.io.InputStream
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B544: what another app hands over is read whole up to its limit, and not a byte further than it takes to know. */
class HandedFileTest {

    @Test
    fun aFileIsWholeUpToItsLimitAndRefusedPastIt() {
        val deck = ByteArray(200_000) { it.toByte() }
        assertContentEquals(deck, HandedFile.read(deck.inputStream(), 200_000))
        assertNull(HandedFile.read(deck.inputStream(), 199_999))
        assertEquals(0, assertNotNull(HandedFile.read(ByteArray(0).inputStream(), 0)).size)
    }

    @Test
    fun aFileWithNoEndIsLetGoOf() {
        var taken = 0L
        val endless = object : InputStream() {
            override fun read(): Int = 1.also { taken++ }
            override fun read(b: ByteArray, off: Int, len: Int): Int = len.also { taken += len }
        }
        assertNull(HandedFile.read(endless, 1_000_000))
        assertTrue(taken < 1_200_000, "$taken")
    }

    @Test
    fun aFileThisDeviceCannotHoldIsNotTakenForOnePastItsLimit() {
        val heavy = object : InputStream() {
            override fun read(): Int = throw OutOfMemoryError("made up")
            override fun read(b: ByteArray, off: Int, len: Int): Int = throw OutOfMemoryError("made up")
        }
        assertFailsWith<OutOfMemoryError> { HandedFile.read(heavy, HandedFile.PICTURE) }
    }

    /** The Rust app says the same (`limits.rs`). */
    @Test
    fun theLimitIsSaid() {
        assertEquals("That file is too large to open: 16 MB at most.", HandedFile.refused(HandedFile.DECK))
        assertEquals("That picture is too large to open: 64 MB at most.", HandedFile.refused(HandedFile.PICTURE))
        assertEquals("That file is too large for this device to open.", HandedFile.refused(HandedFile.ANY))
    }
}

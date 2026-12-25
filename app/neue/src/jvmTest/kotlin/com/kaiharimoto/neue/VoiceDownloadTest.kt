package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.Voice
import java.io.InputStream
import java.net.http.HttpClient
import java.nio.file.Files
import java.security.MessageDigest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A speech model as it comes: kept only when it is the file it should be, and never written on past its own size (B600). */
class VoiceDownloadTest {
    private val model = ByteArray(200_000) { (it % 251).toByte() }
    private val sha = MessageDigest.getInstance("SHA-256").digest(model).joinToString("") { "%02x".format(it) }

    /** What came of it, the last length told, and what is left on the disk. */
    private fun kept(from: InputStream): Triple<String?, Long, ByteArray?> {
        val folder = Files.createTempDirectory("voice").toFile()
        try {
            val part = folder.resolve("made-up.bin.part")
            var told = 0L
            val said = runCatching { Voice.keep(from, part, model.size.toLong(), sha, { true }) { told = it } }
            return Triple(said.exceptionOrNull()?.message, told, part.takeIf { it.exists() }?.readBytes())
        } finally {
            folder.deleteRecursively()
        }
    }

    @Test
    fun aModelThatIsWholeIsKept() {
        val (said, told, there) = kept(model.inputStream())
        assertEquals(null to model.size.toLong(), said to told)
        assertContentEquals(model, there)
    }

    @Test
    fun anAnswerThatIsTooLongIsStoppedAndDeleted() {
        var read = 0L
        val endless = object : InputStream() {
            override fun read(): Int = 7.also { read++ }
            override fun read(b: ByteArray, off: Int, len: Int): Int = len.also { b.fill(7, off, off + len); read += len }
        }
        val (said, told, there) = kept(endless)
        assertEquals("The download came out damaged; try again.", said)
        assertTrue(told <= model.size && read <= model.size + (1 shl 16), "it read $read bytes")
        assertEquals(null, there)
        // One byte more, and the right bytes before it.
        val (more, _, left) = kept((model + 1).inputStream())
        assertEquals("The download came out damaged; try again." to null, more to left)
    }

    @Test
    fun aModelCutShortIsDeleted() {
        val (said, _, there) = kept(model.copyOf(1_000).inputStream())
        assertEquals("The download came out damaged; try again." to null, said to there)
    }

    @Test
    fun nothingIsAskedForInTheClear() {
        assertEquals(HttpClient.Redirect.NORMAL, Voice.REDIRECTS, "https never leads to http")
    }

    /** B647: one of the right length that was damaged on the disk is not handed to the speech library, and is asked for again. */
    @Test
    fun aModelDamagedOnTheDiskIsNotReadAndIsNeededAgain() {
        val folder = Files.createTempDirectory("voice").toFile()
        try {
            val good = folder.resolve("good.bin").apply { writeBytes(model) }
            Voice.whole(good, sha)
            assertEquals(false, Voice.needs(good, model.size.toLong()))
            val bad = folder.resolve("bad.bin").apply { writeBytes(model.copyOf().also { it[100_000] = 9 }) }
            assertEquals(false, Voice.needs(bad, model.size.toLong()), "its length says nothing")
            assertEquals("The speech model is damaged. Download it again.", runCatching { Voice.whole(bad, sha) }.exceptionOrNull()?.message)
            assertEquals(true, Voice.needs(bad, model.size.toLong()))
        } finally {
            folder.deleteRecursively()
        }
    }
}

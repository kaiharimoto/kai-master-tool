package com.kaiharimoto.neue.seminar

import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecovery
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.present.record.Wav
import com.kaiharimoto.mastertool.core.present.record.WavReader
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.deckGone
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A seminar's files on the desk: one the app closed on is kept whole, and a deck's seminars go with it, sound and all. */
class SeminarFilesTest {
    @Test
    fun aSeminarTheAppClosedOnIsRecoveredWithItsSound() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "recover-deck"
        val id = "s1"
        val working = Seminar(id = id, deck = deck, durationMs = 90_000, events = listOf(SeminarEvent(80_000, SeminarEvent.MARK, "This matters")))
        val wf = File(Platform.dataDir, SeminarPaths.working(deck, id)).apply { parentFile.mkdirs(); writeText(SeminarCodec.write(working)) }
        // The synced file, written at the last pause, is older; the raw sound's header was never finished.
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        ai.write(SeminarPaths.path(deck, id), SeminarCodec.write(working.copy(durationMs = 30_000, events = emptyList())))
        val kept = File(Platform.dataDir, SeminarPaths.audio(deck, id))
        val raw = File(kept.parentFile, "$id.raw.wav")
        raw.writeBytes(Wav.header(48_000, 1, 0) + ByteArray(96_000))

        h.seminars.recover()

        val s = SeminarCodec.read(ai.read(SeminarPaths.path(deck, id)))!!
        assertEquals(90_000, s.durationMs)
        assertTrue(SeminarRecovery.interrupted(s))
        assertFalse(wf.exists(), "the working copy is gone once kept")
        assertTrue(kept.isFile && !raw.exists(), "the sound is kept at 16 kHz")

        // The deck deleted: its seminars go, text and sound.
        ai.deleteLearning(deck)
        assertFalse(ai.file(SeminarPaths.path(deck, id)).exists())
        assertFalse(File(Platform.dataDir, SeminarPaths.audioDir(deck)).exists())
    }

    @Test
    fun aSeminarLosesItsSoundAloneOrGoesAltogether() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "delete-deck"
        val s = Seminar(id = "s9", deck = deck, deckName = "Labrynth", startedAt = 5, durationMs = 1_000)
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        ai.write(SeminarPaths.path(deck, s.id), SeminarCodec.write(s))
        val sound = File(Platform.dataDir, SeminarPaths.audio(deck, s.id)).apply { parentFile.mkdirs(); writeBytes(Wav.header(16_000, 1, 32_000) + ByteArray(32_000)) }
        val duel = File(Platform.dataDir, SeminarPaths.duel(deck, s.id, "d1")).apply { parentFile.mkdirs(); writeText("{}") }
        val listed = h.seminars.readAll().single { it.seminar.id == s.id }
        assertTrue(listed.soundBytes > 0)
        assertEquals(listOf("d1"), listed.duels)

        h.seminars.deleteFiles(s, soundOnly = true)
        assertFalse(sound.exists())
        assertTrue(ai.file(SeminarPaths.path(deck, s.id)).exists() && duel.exists(), "the text and the duels stay")
        assertEquals(0L, h.seminars.readAll().single { it.seminar.id == s.id }.soundBytes)

        h.seminars.deleteFiles(s, soundOnly = false)
        assertFalse(ai.file(SeminarPaths.path(deck, s.id)).exists())
        assertFalse(duel.exists())
        assertTrue(h.seminars.readAll().none { it.seminar.id == s.id })
    }

    @Test
    fun aSeminarDeletedWhileItIsWrittenOutIsNotWrittenBack() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        val one = Seminar(id = "s20", deck = "gone-deck", durationMs = 1_000)
        val two = Seminar(id = "s21", deck = "kept-deck", durationMs = 1_000)
        listOf(one, two).forEach { ai.write(SeminarPaths.path(it.deck, it.id), SeminarCodec.write(it)) }
        assertTrue(h.seminars.saveIfKept(two))
        // The seminar deleted: a transcription's save does not bring it back.
        h.seminars.forget(one.deck, one.id)
        h.seminars.deleteFiles(one, soundOnly = false)
        assertFalse(h.seminars.saveIfKept(one))
        assertFalse(ai.file(SeminarPaths.path(one.deck, one.id)).exists())
        // Its deck deleted: the same, for every seminar of it.
        h.seminars.forgetDeck(two.deck)
        assertFalse(h.seminars.saveIfKept(two))
    }

    @Test
    fun aFileIsWrittenWholeOrNotAtAll() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val f = File(Platform.dataDir, SeminarPaths.duel("whole-deck", "s30", "d1"))
        h.seminars.writeWhole(f, "{\"first\":1}")
        h.seminars.writeWhole(f, "{\"second\":2}")
        assertEquals("{\"second\":2}", f.readText())
        assertTrue(f.parentFile.listFiles().orEmpty().none { it.name.endsWith(".tmp") }, "no temporary file is left behind")
    }

    private fun rawWav(f: File, seconds: Int = 1) {
        f.parentFile.mkdirs()
        f.writeBytes(Wav.header(48_000, 1, 0) + ByteArray(96_000 * seconds))
    }

    @Test
    fun aFailedWriteKeepsTheWorkingCopyToRecover() {
        // The review: a failed save deleted the only other copy. Here the synced file cannot be written (a folder stands there).
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "fail-deck"
        val s = Seminar(id = "s40", deck = deck, durationMs = 5_000)
        val wf = File(Platform.dataDir, SeminarPaths.working(deck, s.id)).apply { parentFile.mkdirs(); writeText(SeminarCodec.write(s)) }
        // A folder with something in it: a move cannot replace it.
        val blocked = File(File(Platform.dataDir, "ai"), SeminarPaths.path(deck, s.id)).apply { deleteRecursively(); mkdirs(); File(this, "in-the-way").writeText("x") }
        h.seminars.recover()
        assertTrue(wf.exists(), "kept for the next start")
        blocked.deleteRecursively()
        h.seminars.recover()
        assertFalse(wf.exists())
        assertTrue(File(File(Platform.dataDir, "ai"), SeminarPaths.path(deck, s.id)).isFile)
    }

    @Test
    fun aWorkingCopyCaughtAsItsTemporaryFileIsRecovered() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "tmp-deck"
        val s = Seminar(id = "s41", deck = deck, durationMs = 7_000)
        val tmp = File(Platform.dataDir, SeminarPaths.audioDir(deck) + "/.s41" + SeminarPaths.WORKING + ".tmp")
        tmp.parentFile.mkdirs()
        tmp.writeText(SeminarCodec.write(s))
        h.seminars.recover()
        assertFalse(tmp.exists())
        assertEquals(7_000, SeminarCodec.read(AiFiles(File(Platform.dataDir, "ai")).read(SeminarPaths.path(deck, s.id)))!!.durationMs)
    }

    @Test
    fun oneSoundIsConvertedOnceAtATime() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "convert-deck"
        val kept = File(Platform.dataDir, SeminarPaths.audio(deck, "s42"))
        rawWav(File(kept.parentFile, "s42.raw.wav"), seconds = 4)
        val threads = List(3) { Thread { h.seminars.convert(deck, "s42") } }
        threads.forEach { it.start() }
        threads.forEach { it.join() }
        WavReader.open(kept)!!.use { assertTrue(kotlin.math.abs(it.framesLeft - 64_000) <= 2, "${it.framesLeft}") }
        assertTrue(h.seminars.converting.isEmpty())
    }

    /** B345: Windows deletes no file that is open, so what is read or written as a sound is deleted is there after. */
    @Test
    fun aSoundDeletedAsItIsMadeSmallIsNotPutBack() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val s = Seminar(id = "s44", deck = "silent-deck", durationMs = 1_000)
        val kept = File(Platform.dataDir, SeminarPaths.audio(s.deck, s.id))
        val raw = File(kept.parentFile, "s44.raw.wav")
        fun left() = kept.parentFile.list().orEmpty().toList()
        h.seminars.deleteFiles(s, soundOnly = true)
        rawWav(raw)
        h.seminars.convert(s.deck, s.id)
        assertEquals(emptyList(), left())
        // With its deck: the one just stopped goes, whatever becomes of the deck since.
        rawWav(File(kept.parentFile, "s45.raw.wav"))
        h.seminars.forgetDeck(s.deck)
        h.seminars.convert(s.deck, "s45")
        assertEquals(emptyList(), left())
    }

    @Test
    fun soundAndDuelsWhoseSeminarIsGoneAreSwept() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "sweep-deck"
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        ai.write(SeminarPaths.path(deck, "kept"), SeminarCodec.write(Seminar(id = "kept", deck = deck)))
        val keptSound = File(Platform.dataDir, SeminarPaths.audio(deck, "kept")).apply { parentFile.mkdirs(); writeText("x") }
        val goneSound = File(Platform.dataDir, SeminarPaths.audio(deck, "gone")).apply { writeText("x") }
        val goneDuel = File(Platform.dataDir, SeminarPaths.duel(deck, "gone", "d1")).apply { parentFile.mkdirs(); writeText("{}") }
        val working = File(Platform.dataDir, SeminarPaths.working(deck, "live")).apply { writeText("{}") }
        val liveSound = File(Platform.dataDir, SeminarPaths.audio(deck, "live")).apply { writeText("x") }
        h.seminars.sweep()
        assertTrue(keptSound.exists() && liveSound.exists() && working.exists())
        assertFalse(goneSound.exists())
        assertFalse(goneDuel.parentFile.exists())
    }

    @Test
    fun aSoundHalfMadeSmallGoesWithItsSeminar() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        val s = Seminar(id = "half", deck = "part-deck")
        ai.write(SeminarPaths.path(s.deck, s.id), SeminarCodec.write(s))
        val part = File(Platform.dataDir, SeminarPaths.audio(s.deck, s.id) + ".part").apply { parentFile.mkdirs(); writeText("x") }
        h.seminars.sweep()
        assertTrue(part.exists(), "its seminar is kept")
        h.seminars.deleteFiles(s, soundOnly = true)
        assertFalse(part.exists())
        part.writeText("x")
        ai.delete(SeminarPaths.path(s.deck, s.id))
        h.seminars.sweep()
        assertFalse(part.exists())
    }

    @Test
    fun aFolderThatCannotBeReadCostsNoSound() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "unread-deck"
        val sound = File(Platform.dataDir, SeminarPaths.audio(deck, "s50")).apply { parentFile.mkdirs(); writeText("x") }
        // What stands there is no folder that can be listed.
        val texts = File(File(Platform.dataDir, "ai"), SeminarPaths.path(deck, "s50")).parentFile.apply { parentFile.mkdirs(); writeText("x") }
        h.seminars.sweep()
        assertTrue(sound.exists(), "what is in it is not known")
        texts.delete()
        h.seminars.sweep()
        assertFalse(sound.exists())
    }

    @Test
    fun aSeminarNeedsASavedDeckAndADeletedDeckWritesNothing() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        if (h.builder.deckId == null) {
            h.seminars.start()
            assertFalse(h.seminars.recording, "no seminar of an unsaved deck")
        }
        // A deck deleted: no write of a seminar of it, the first one included.
        val s = Seminar(id = "s43", deck = "deleted-deck")
        h.seminars.forgetDeck("deleted-deck")
        assertFalse(h.seminars.saveIfKept(s, mustExist = false))
        assertFalse(AiFiles(File(Platform.dataDir, "ai")).file(SeminarPaths.path(s.deck, s.id)).exists())
    }

    /** A deck deleted and brought back in the same run, by a backup or another device, is taught as any other (B344). */
    @Test
    fun aDeckThatCameBackIsTaughtAndNothingOfItIsLost() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default), fill = { decks, _ ->
            decks.save("back-deck", "Lanterns", Deck(main = listOf(CardId(1)), extra = emptyList(), side = emptyList()), null)
        })
        suspend fun until(what: String, so: () -> Boolean) = withTimeoutOrNull(20_000) { while (!withContext(Dispatchers.Main) { so() }) delay(5); true } ?: error("never: $what")
        withContext(Dispatchers.Main) { h.builder.load("back-deck") }
        until("the deck") { h.builder.deckId == "back-deck" }
        fun names(path: String) = File(Platform.dataDir, path).list().orEmpty().toList()
        withContext(Dispatchers.Main) {
            h.seminars.start()
            assertTrue(h.seminars.recording)
            // The only deck deleted, and there again.
            h.deps.deckRepository.delete("back-deck")
            h.deckGone("back-deck")
        }
        until("the new deck") { h.builder.deckId == null && h.builder.toast?.undo != null }
        assertFalse(h.seminars.recording)
        h.deps.deckRepository.save("back-deck", "Lanterns", Deck(main = listOf(CardId(1))), null)
        withContext(Dispatchers.Main) { h.builder.load("back-deck") }
        until("the deck again") { h.builder.deckId == "back-deck" }
        withContext(Dispatchers.Main) {
            h.seminars.start()
        }
        assertTrue(names(SeminarPaths.audioDir("back-deck")).any { it.endsWith(SeminarPaths.WORKING) }, "a working copy at once")
        delay(200)
        assertTrue(names(SeminarPaths.audioDir("back-deck")).any { it.endsWith(SeminarPaths.WORKING) }, "the one discarded takes nothing of it")
        withContext(Dispatchers.Main) { h.seminars.stop() }
        until("the word") { h.neue.note?.message.orEmpty().startsWith("Seminar kept: ") }
        assertEquals(1, names("ai/${SeminarPaths.FOLDER}/back-deck").size)
    }

    /** What a deck's deletion silenced stays so when the deck is back before the sound is small (B344, B345). */
    @Test
    fun aSoundLeftByADeletedDeckIsNotPutBackOnceTheDeckIs() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val deck = "returned-deck"
        val kept = File(Platform.dataDir, SeminarPaths.audio(deck, "s46"))
        rawWav(File(kept.parentFile, "s46.raw.wav"))
        h.seminars.forgetDeck(deck)
        h.seminars.comesBack(deck)
        h.seminars.convert(deck, "s46")
        assertEquals(emptyList(), kept.parentFile.list().orEmpty().toList())
    }

    /** A seminar back from a backup or another device is written out as any other; one still being deleted is not (B344). */
    @Test
    fun writingOutBringsBackOnlyWhatIsKeptAgain() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = AiFiles(File(Platform.dataDir, "ai"))
        val s = Seminar(id = "s47", deck = "again-deck", durationMs = 1_000)
        val path = SeminarPaths.path(s.deck, s.id)
        ai.write(path, SeminarCodec.write(s))
        withContext(Dispatchers.Main) {
            h.seminars.delete(s, soundOnly = false)
            h.seminars.transcribe(s.deck, s.id)
        }
        withTimeoutOrNull(20_000) { while (withContext(Dispatchers.Main) { h.neue.note?.message } != "Seminar deleted") delay(5); true } ?: error("never deleted")
        assertFalse(ai.file(path).exists())
        ai.write(path, SeminarCodec.write(s))
        assertFalse(h.seminars.saveIfKept(s), "a write under way when it was deleted")
        withContext(Dispatchers.Main) { h.seminars.transcribe(s.deck, s.id) }
        assertTrue(h.seminars.saveIfKept(s))
    }

    /** Deleted in the moment after Stop, a seminar is not said to be kept; and a new one never takes a deleted one's id (B344). */
    @Test
    fun aSeminarDeletedAsItEndsIsNotSaidToBeKept() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default), fill = { decks, _ ->
            decks.save("ended-deck", "Lanterns", Deck(main = listOf(CardId(1)), extra = emptyList(), side = emptyList()), null)
        })
        suspend fun until(what: String, so: () -> Boolean) = withTimeoutOrNull(20_000) { while (!withContext(Dispatchers.Main) { so() }) delay(5); true } ?: error("never: $what")
        withContext(Dispatchers.Main) { h.builder.load("ended-deck") }
        until("the deck") { h.builder.deckId == "ended-deck" }
        val now = System.currentTimeMillis()
        // Every id of the next half minute was a deleted seminar's.
        for (at in now..now + 30_000) h.seminars.deleteFiles(Seminar(id = SeminarPaths.id(at), deck = "ended-deck"), soundOnly = true)
        val sounds = File(Platform.dataDir, SeminarPaths.audioDir("ended-deck"))
        withContext(Dispatchers.Main) { h.seminars.start() }
        val id = sounds.list().orEmpty().single { it.endsWith(SeminarPaths.WORKING) }.removeSuffix(SeminarPaths.WORKING)
        assertTrue(id.endsWith("-1"), id)
        rawWav(File(sounds, "$id.raw.wav"), seconds = 60)
        withContext(Dispatchers.Main) {
            h.neue.note = null
            h.seminars.stop()
            val s = Seminar(id = id, deck = "ended-deck")
            h.seminars.forget(s.deck, s.id)
            h.seminars.deleteFiles(s, soundOnly = false)
        }
        until("the sound let go of") { h.seminars.converting.isEmpty() && sounds.list().orEmpty().isEmpty() }
        delay(300)
        assertFalse(withContext(Dispatchers.Main) { h.neue.note?.message }.orEmpty().startsWith("Seminar kept"))
    }

    /** A deck deleted as it is taught: the seminar recording goes, and nothing else that stands beside it. */
    @Test
    fun aDiscardedSeminarTakesNothingBesideIt() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default), fill = { decks, _ ->
            decks.save("beside-deck", "Lanterns", Deck(main = listOf(CardId(1)), extra = emptyList(), side = emptyList()), null)
        })
        suspend fun until(what: String, so: () -> Boolean) = withTimeoutOrNull(20_000) { while (!withContext(Dispatchers.Main) { so() }) delay(5); true } ?: error("never: $what")
        withContext(Dispatchers.Main) { h.builder.load("beside-deck") }
        until("the deck") { h.builder.deckId == "beside-deck" }
        val sounds = File(Platform.dataDir, SeminarPaths.audioDir("beside-deck"))
        val other = File(sounds, "s48.wav").apply { parentFile.mkdirs(); writeText("x") }
        fun working() = sounds.list().orEmpty().any { it.endsWith(SeminarPaths.WORKING) }
        withContext(Dispatchers.Main) {
            h.seminars.start()
            assertTrue(working())
            h.seminars.forgetDeck("beside-deck")
        }
        until("discarded") { !working() }
        delay(200)
        assertTrue(other.isFile)
    }

    /** B924: a first save is told by the cards that stood there, and never by a name many decks share. */
    @Test
    fun aFirstSaveIsTheSameCardsUnderAnId() {
        fun deck(vararg ids: Int) = Deck(main = ids.map(::CardId), extra = emptyList(), side = emptyList())
        assertTrue(Seminars.firstSaved(null to deck(1, 2), "a" to deck(1, 2)))
        assertFalse(Seminars.firstSaved(null to deck(1, 2), "a" to deck(1)), "a saved deck opened, whatever it is called")
        assertFalse(Seminars.firstSaved("b" to deck(1, 2), "a" to deck(1, 2)))
        assertFalse(Seminars.firstSaved(null to deck(), "a" to deck()), "nothing stood there")
        assertFalse(Seminars.firstSaved("b" to deck(1), null to deck(1)))
    }
}

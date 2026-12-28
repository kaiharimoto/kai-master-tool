package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWriteUp
import com.kaiharimoto.mastertool.core.shootout.bench.WriteUpEntry
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import java.io.File
import java.nio.file.Files
import java.util.UUID
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** A way back takes back what it says, whatever happened since, and never something newer (B1316, B1331, B1332). */
class WaysBackTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val a = "a-" + UUID.randomUUID()
    private val b = "b-" + UUID.randomUUID()
    private val pool = (1..60).map { Card(CardId(900_000_000 + it), "Made-up card $it", "Effect Monster", "effect") }

    @AfterTest
    fun finish() = scope.cancel()

    private fun deck(from: Int) = Deck(main = (0 until 10).flatMap { i -> List(3) { pool[from + i].id } } + (10 until 20).map { pool[from + it].id })

    private suspend fun until(what: String, done: suspend () -> Boolean) = try {
        withTimeout(30_000) { while (!done()) delay(10) }
    } catch (e: Exception) {
        throw AssertionError("$what never came", e)
    }

    /** Two saved decks, [a] on the builder. */
    private fun on(does: suspend (NeueHolders) -> Unit): Unit = runBlocking {
        val h = TestHolders.make(scope, cards = pool, fill = { decks, _ ->
            decks.save(a, "First", deck(0))
            decks.save(b, "Second", deck(20))
        })
        withContext(Dispatchers.Main) {
            until("the webs") { h.webs.loaded }
            h.builder.opened(a)
            does(h)
        }
    }

    private suspend fun saved(h: NeueHolders) = h.deps.deckRepository.byId(a)!!

    @Test
    fun undoBringsBackADeckThatCameMeanwhileAsItCame() = on { h ->
        h.builder.setCards(deck(1))
        assertTrue(h.builder.keepStanding())
        h.builder.newDeck()
        assertNull(h.builder.deckId)
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        val newer = SyncedDeck.of(saved(h)).copy(name = "First, longer")
        assertTrue(sync.apply(SyncedDeck.path(a), newer.bytes()))
        h.builder.undo()
        assertEquals(a to "First, longer", h.builder.deckId to h.builder.deckName)
        // The next save puts nothing older over it, and its steps from before are gone.
        assertTrue(h.builder.keepStanding())
        assertEquals("First, longer", saved(h).entry.name)
        assertFalse(h.builder.canUndo)
        h.builder.redo()
        assertNull(h.builder.deckId)
    }

    @Test
    fun aPlanWrittenSinceANewDeckWasBegunIsKeptWhenUndoBringsItsDeckBack() = on { h ->
        h.builder.newDeck()
        h.webs.saveSiding(a, DeckSiding(listOf(Matchup(id = "m", name = "Lantern"))), h.builder)
        until("the plan") { SidingCodec.read(saved(h).extended).matchups.isNotEmpty() }
        h.builder.undo()
        assertEquals(a, h.builder.deckId)
        assertTrue(h.builder.keepStanding())
        assertEquals(listOf("Lantern"), SidingCodec.read(saved(h).extended).matchups.map { it.name })
    }

    /** Whichever way it lies: another deck's steps, before and after it, stay, and Redo brings what came as Undo does (B1314). */
    @Test
    fun redoBringsBackADeckThatCameMeanwhileAndTheStepsOfAnotherStay() = on { h ->
        val b = h.builder
        b.newDeck()
        b.setCards(deck(5))
        assertTrue(b.keepStanding())
        b.adoptDeck(deck(1), "Taken in")
        b.setCards(deck(2))
        assertTrue(b.keepStanding())
        val id = b.deckId!!
        b.undo()
        b.undo()
        val new = b.deckId
        assertEquals(deck(5), b.deck)
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        val newer = SyncedDeck.of(h.deps.deckRepository.byId(id)!!).copy(name = "Taken in, longer")
        assertTrue(sync.apply(SyncedDeck.path(id), newer.bytes()))
        b.redo()
        assertEquals(Triple(id, "Taken in, longer", deck(2)), Triple(b.deckId, b.deckName, b.deck))
        assertFalse(b.canRedo)
        b.undo()
        assertEquals(new to deck(5), b.deckId to b.deck)
        b.undo()
        assertEquals(0, b.deck.totalCards)
        b.undo()
        assertEquals(a to deck(0), b.deckId to b.deck)
    }

    /** B1348: under its old id the next save would bring it back, here and on every other device. */
    @Test
    fun undoDoesNotBringBackADeletedDeckUnderItsId() {
        for (elsewhere in listOf(false, true)) on { h ->
            h.builder.newDeck()
            if (elsewhere) {
                val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
                assertTrue(sync.apply(SyncedDeck.path(a), null))
            } else {
                h.deps.deckRepository.delete(a)
                h.deckGone(a)
            }
            h.builder.undo()
            assertEquals(null to "First", h.builder.deckId to h.builder.deckName)
            assertEquals(deck(0), h.builder.deck)
            assertTrue(h.builder.unkept(), "it is not saved")
            assertTrue(h.builder.keepStanding())
            assertNull(h.deps.deckRepository.byId(a))
            assertTrue(h.builder.deckId != a)
        }
    }

    @Test
    fun theLastDeckDeletedComesBackByUndoAsOneNeverSaved() = on { h ->
        h.deps.deckRepository.delete(b)
        h.deps.deckRepository.delete(a)
        h.deckGone(a)
        assertTrue(h.builder.deck.isEmpty)
        h.builder.toast!!.undo!!()
        assertEquals(null to deck(0), h.builder.deckId to h.builder.deck)
    }

    /** What a scanned deck owes once it has an id, its covers, is its own: undone it is not the next deck's, and put back it is there. */
    @Test
    fun whatAScannedDeckOwesOnItsFirstSaveIsNoOtherDecks() = on { h ->
        val told = mutableListOf<String>()
        h.builder.importFrom("Scanned", JvmZlib, { id, _ -> told += id }) { "#main\n${pool[0].id.value}\n#extra\n!side\n" }
        until("the scanned deck") { h.builder.deckName == "Scanned" }
        h.deps.deckRepository.delete(a)
        h.deckGone(a)
        h.builder.undo()
        assertEquals("First", h.builder.deckName)
        assertTrue(h.builder.keepStanding())
        assertEquals(emptyList(), told)
        h.builder.redo()
        assertEquals("Scanned", h.builder.deckName)
        assertTrue(h.builder.keepStanding())
        assertEquals(listOf(h.builder.deckId!!), told)
    }

    @Test
    fun theUndoOfACutTakesBackThatCutAlone() = on { h ->
        val (whole, cut, more) = Triple(deck(0), deck(1), deck(2))
        h.builder.setCards(cut)
        h.builder.setCards(more)
        h.builder.putBack(a, whole, cut)
        assertEquals(more, h.builder.deck, "an edit made since stays")
        assertTrue("has changed since" in h.builder.toast?.message.orEmpty())
        h.builder.undo()
        h.builder.putBack(a, whole, cut)
        assertEquals(whole, h.builder.deck)
        // A cut that was itself an undo is put back, and no other step is taken with it.
        h.builder.setCards(cut)
        h.builder.setCards(more)
        h.builder.undo()
        h.builder.putBack(a, more, cut)
        assertEquals(more, h.builder.deck)
    }

    @Test
    fun aHandErasedGoesBackAmongItsOwnWhateverThePageIsOnByThen() = on { h ->
        val s = Shootouts(Files.createTempDirectory("shootout").toFile(), h)
        s.prepare(a, null)
        until("the bench") { !s.loading }
        s.start()
        until("a hand") { !s.thinking && s.proposal != null }
        if (s.proposal is Proposal.Rate) s.answer(Answer.LEAN_WIN) else s.prefer(true)
        until("the answer") { !s.thinking && s.sessionAnswers == 1 }
        val file = File(s.dataDir, ShootoutPaths.file(a, null))
        fun hands(of: File) = of.takeIf { it.isFile }?.let { ShootoutCodec.decode(it.readText()) }?.trials.orEmpty().map { it.id }
        val mine = hands(file).single()
        s.erase(s.log!!.trials.single())
        until("it erased") { hands(file).isEmpty() && h.neue.note?.message == "Hand erased." }
        val note = h.neue.note!!
        s.toSetup()
        s.prepare(b, null)
        until("the other deck") { !s.loading && s.log?.deck == b }
        note.onAction()
        until("it is back") { hands(file) == listOf(mine) }
        assertEquals(emptyList(), hands(File(s.dataDir, ShootoutPaths.file(b, null))))
        assertTrue(s.log!!.trials.isEmpty())
    }

    @Test
    fun linesTakenBackOutOfTheGuideLeaveWhatWasWrittenSince() = on { h ->
        val s = Shootouts(Files.createTempDirectory("shootout").toFile(), h)
        s.prepare(a, null)
        until("the bench") { !s.loading }
        val (guide, proofs) = AiMemory.path(MemoryKind.GUIDE, a) to Ledger.path(a)
        h.ai.files.write(guide, "# A guide\n\n- An older line.\n")
        val line = "Going first wins more. ${ShootoutWriteUp.mark(null)}"
        fun lines() = AiMemory.parse(h.ai.files.read(guide)!!).entries
        s.deckReading.keepWriteUp(listOf(WriteUpEntry(line, Proof(tool = ShootoutWriteUp.TOOL, input = "{}", excerpt = "made up"))))
        until("the line") { h.neue.note?.action == "Undo" }
        assertEquals(listOf("An older line.", line), lines())
        val note = h.neue.note!!
        h.ai.files.write(guide, h.ai.files.read(guide)!!.trimEnd() + "\n- A line written since.\n")
        note.onAction()
        until("the lines gone") { h.neue.note !== note }
        assertEquals(listOf("An older line.", "A line written since."), lines())
        assertEquals(emptyList(), Ledger.read(h.ai.files.read(proofs)))
        assertTrue("stays" in h.neue.note!!.message)
    }

    /** Lines written in the place of older ones: those come back, each with its proof, beside what was written since (B1316). */
    @Test
    fun linesTakenBackBringThoseTheyReplacedWithTheirProofs() = on { h ->
        val s = Shootouts(Files.createTempDirectory("shootout").toFile(), h)
        s.prepare(a, null)
        until("the bench") { !s.loading }
        val (guide, proofs) = AiMemory.path(MemoryKind.GUIDE, a) to Ledger.path(a)
        fun entry(words: String) = WriteUpEntry("$words ${ShootoutWriteUp.mark(null)}", Proof(tool = ShootoutWriteUp.TOOL, input = "{}", excerpt = words))
        val (first, second) = entry("Going first wins more.") to entry("Going second wins more.")
        fun lines() = AiMemory.parse(h.ai.files.read(guide)!!).entries
        s.deckReading.keepWriteUp(listOf(first))
        until("the first") { h.neue.note?.action == "Undo" }
        val was = h.neue.note!!
        s.deckReading.keepWriteUp(listOf(second))
        until("the second") { h.neue.note.let { it !== was && it?.action == "Undo" } }
        assertEquals(listOf(second.text), lines())
        val note = h.neue.note!!
        h.ai.files.write(guide, h.ai.files.read(guide)!!.trimEnd() + "\n- A line written since.\n")
        note.onAction()
        until("the lines gone") { h.neue.note !== note }
        assertEquals(setOf(first.text, "A line written since."), lines().toSet())
        assertEquals(listOf(first.text), Ledger.read(h.ai.files.read(proofs)).map { it.entry })
    }
}

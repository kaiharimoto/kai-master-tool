package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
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

/** A way back takes back what it says, whatever happened since, and never something newer (B1314, B1315, B1316). */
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
}

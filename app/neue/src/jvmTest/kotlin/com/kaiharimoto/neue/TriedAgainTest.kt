package com.kaiharimoto.neue

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.KeepTrying
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout

/** What the disk refused is said, and tried again until it is written (B501): it was lost with the window. */
class TriedAgainTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private lateinit var disk: JdbcSqliteDriver
    private val was = KeepTrying.everyMs

    @AfterTest
    fun finish() {
        KeepTrying.everyMs = was
        scope.cancel()
    }

    private fun made(): NeueHolders {
        KeepTrying.everyMs = 300
        val h = TestHolders.make(scope, opened = { disk = it })
        // Offline, the pool's own words come by themselves a moment after the start, and would take the place of a save's.
        until("the pool's words") { h.builder.toast?.message.orEmpty().startsWith("Couldn't reach the card database") }
        h.builder.consumeToast()
        return h
    }

    /** No write is taken, as of a full disk; [room] takes them again. */
    private fun full() = disk.execute(null, "PRAGMA query_only = ON", 0)

    private fun room() = disk.execute(null, "PRAGMA query_only = OFF", 0)

    private fun until(what: String, done: suspend () -> Boolean) = runBlocking {
        runCatching { withTimeout(10_000) { while (!done()) delay(10) } }.getOrElse { error("never $what") }
    }

    private fun cards(n: Int) = Deck(main = List(n) { CardId(14558127) })

    @Test
    fun aDeckTheDiskRefusedIsSaidOnceAndSavedWhenThereIsRoom() {
        val h = made()
        h.neue.update(persist = false) { it.copy(autoSave = true) }
        h.builder.savesByItself = { h.neue.prefs.autoSave }
        runBlocking { h.deps.deckRepository.save("a", "First", cards(3), null) }
        runBlocking { h.builder.opened("a") }
        h.builder.setCards(cards(2))
        full()
        var told = 0
        h.builder.save(quiet = true) { told++ }
        until("said") { h.builder.toast?.message.orEmpty().startsWith("The deck was not saved: ") }
        assertTrue(h.builder.toast?.message.orEmpty().endsWith("It will be tried again."), h.builder.toast?.message)
        h.builder.consumeToast()
        runBlocking { delay(1_000) }
        assertEquals(null, h.builder.toast, "said once")
        assertTrue(h.builder.dirty)
        // What is edited meanwhile goes in with it.
        h.builder.setCards(cards(1))
        room()
        until("saved") { runBlocking { h.deps.deckRepository.byId("a") }?.entry?.deck?.main?.size == 1 && !h.builder.dirty }
        until("told") { told == 1 }
    }

    /** B1370: tried again while a backup was put back, it lay over the deck just restored. */
    @Test
    fun aDeckTheDiskRefusedIsNotTriedAgainWhileABackupIsPutBack() {
        val h = made()
        h.builder.savesByItself = { true }
        runBlocking { h.deps.deckRepository.save("a", "First", cards(3), null) }
        runBlocking { h.builder.opened("a") }
        h.builder.setCards(cards(2))
        full()
        h.builder.save(quiet = true)
        until("said") { h.builder.toast?.message.orEmpty().startsWith("The deck was not saved: ") }
        h.builder.puttingBack = true
        room()
        runBlocking { delay(1_000) }
        assertEquals(3, runBlocking { h.deps.deckRepository.byId("a") }?.entry?.deck?.main?.size)
        h.builder.puttingBack = false
        until("saved") { runBlocking { h.deps.deckRepository.byId("a") }?.entry?.deck?.main?.size == 2 }
    }

    @Test
    fun oneAskedForByHandIsAnsweredEachTimeAndNotTriedUnasked() {
        val h = made()
        h.builder.savesByItself = { false }
        h.builder.setCards(cards(2))
        full()
        repeat(2) {
            h.builder.save()
            until("said") { h.builder.toast?.message.orEmpty().startsWith("The deck was not saved: ") }
            assertTrue(h.builder.toast?.message.orEmpty().endsWith("Save it again in a moment."), h.builder.toast?.message)
            h.builder.consumeToast()
        }
        room()
        runBlocking { delay(1_000) }
        assertEquals(null, h.builder.deckId, "nothing is written unasked while Auto save is off")
        h.builder.save()
        until("saved") { h.builder.deckId != null && !h.builder.dirty }
    }

    @Test
    fun settingsWebsAndPrepAreTriedAgain() {
        val h = made()
        val repository = h.deps.preferencesRepository
        full()
        h.neue.update { it.copy(foil = "one") }
        h.webs.restore(WebLibrary(listOf(DeckWeb("w", "Made up"))))
        h.prep.commit(PrepDoc(active = "made-up"))
        h.layout.update { it.copy(tallColumns = it.tallColumns + 1) }
        until("said") { KeepTrying.refused.value.size == 4 }
        assertTrue(KeepTrying.refused.value.values.all { "readonly" in it }, "${KeepTrying.refused.value}")
        // A newer one takes the older one's place, and only it is written.
        h.neue.update { it.copy(foil = "two") }
        h.webs.restore(WebLibrary(listOf(DeckWeb("v", "Another"))))
        room()
        until("written") { KeepTrying.refused.value.isEmpty() }
        until("the newest settings") { repository.loadNeue().foil == "two" }
        until("both webs") { repository.loadWebs().webs.map { it.id }.toSet() == setOf("w", "v") }
        assertEquals("made-up", runBlocking { repository.loadPrep() }.active)
        assertEquals(h.layout.preferences.tallColumns, runBlocking { repository.load() }.tallColumns)
    }

    @Test
    fun theWebsAreWrittenAsTheAppCloses() {
        val h = made()
        KeepTrying.everyMs = 60_000
        full()
        h.webs.restore(WebLibrary(listOf(DeckWeb("w", "Made up"))))
        until("refused") { KeepTrying.refused.value.isNotEmpty() }
        room()
        h.closing()
        assertEquals(listOf("w"), runBlocking { h.deps.preferencesRepository.loadWebs() }.webs.map { it.id })
    }
}

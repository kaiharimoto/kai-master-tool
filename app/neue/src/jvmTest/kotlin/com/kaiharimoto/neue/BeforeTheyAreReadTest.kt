package com.kaiharimoto.neue

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckLayoutState
import com.kaiharimoto.neue.web.Webs
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.newSingleThreadContext
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.util.Properties
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.coroutines.CoroutineContext
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/**
 * What is changed, and what is closed, before the stored settings are read: on a slow disk that takes longer than the window does to come
 * up, and what stands in memory until then is a new app's. None of it is ever written over what the person kept (B573).
 */
@OptIn(kotlinx.coroutines.DelicateCoroutinesApi::class, kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class BeforeTheyAreReadTest {
    /** A disk that answers nobody until it is let go. */
    private class Slow : CoroutineDispatcher() {
        private val waiting = ConcurrentLinkedQueue<Runnable>()
        @Volatile var held = true

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            if (held) waiting += block else Dispatchers.IO.dispatch(context, block)
        }

        fun answers() {
            held = false
            generateSequence(waiting::poll).forEach { Dispatchers.IO.dispatch(kotlin.coroutines.EmptyCoroutineContext, it) }
        }
    }

    private val window = newSingleThreadContext("a made-up window")
    private val scope = CoroutineScope(SupervisorJob() + window)
    private val database: MasterToolDatabase = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
        .let { driver -> DatabaseFactory.create { driver } }
    private val disk = PreferencesRepository(database, Dispatchers.IO)
    private val slow = Slow()
    private val slowly = PreferencesRepository(database, slow)

    private val kept = NeuePreferences.DEFAULT.copy(scale = 1.25f, deckZoom = 0.8f)

    @AfterTest fun ends() {
        scope.cancel()
        window.close()
    }

    private suspend fun until(what: String, holds: suspend () -> Boolean) = withTimeout(20_000) { while (!holds()) delay(10) }.also { check(holds()) { what } }

    @Test
    fun whatIsChangedBeforeTheyAreReadIsChangedInWhatWasKept() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        withContext(window) {
            neue.start()
            neue.update(debounce = true) { it.copy(window = WindowBounds(1f, 2f, 1200f, 800f, false)) }
            neue.update { it.copy(deckZoom = it.deckZoom / 2) }
        }
        // Longer than any of them waits to be written.
        delay(700)
        slow.answers()
        until("read") { neue.ready }
        until("written") { disk.loadNeue().window != null }
        val now = disk.loadNeue()
        assertEquals(1.25f, now.scale, "what nobody touched is as it was kept")
        assertEquals(0.4f, now.deckZoom, "a change is made to what was kept, not to a new app's")
        assertEquals(1200f, now.window?.width)
        assertEquals(now, neue.prefs)
    }

    @Test
    fun closedBeforeTheyAreReadTheyStayAsTheyWere() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        assertNull(withContext(window) { neue.start(); neue.flush() }, "nothing was changed")
        val write = withContext(window) { neue.update { it.copy(railPinned = !it.railPinned) }; neue.flush() }
        slow.answers()
        withTimeout(20_000) { write!!.join() }
        // A tablet's app goes on from there: what the close wrote is not turned over a second time.
        until("read") { neue.ready }
        withTimeout(20_000) { withContext(window) { neue.flush() }?.join() }
        assertEquals(kept.copy(railPinned = !kept.railPinned), disk.loadNeue())
        assertEquals(disk.loadNeue(), neue.prefs)
    }

    @Test
    fun aWindowThatWaitsOnItsLastWriteIsNotWaitedFor() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        // As `NeueHolders.closing` does it: on the window's own thread, which does nothing else meanwhile.
        withContext(window) {
            neue.start()
            neue.update { it.copy(deckZoom = it.deckZoom / 2) }
            val write = neue.flush()!!
            slow.answers()
            runBlocking { withTimeout(5_000) { write.join() } }
        }
        assertEquals(kept.copy(deckZoom = 0.4f), disk.loadNeue())
    }

    @Test
    fun whatIsChangedOnceTheyAreReadIsWrittenOnceAsBefore() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        slow.answers()
        withContext(window) { neue.start() }
        until("read") { neue.ready }
        assertNull(withContext(window) { neue.flush() }, "nothing is owed")
        val write = withContext(window) { neue.update(persist = false) { it.copy(deckZoom = 0.5f) }; neue.flush() }
        withTimeout(20_000) { write!!.join() }
        assertEquals(0.5f, disk.loadNeue().deckZoom, "a pinch let go of as the app closes")
        assertNull(withContext(window) { neue.flush() }, "and it is owed no more")
    }

    @Test
    fun theLayoutIsKeptTheSameWay() = runBlocking {
        disk.save(UiPreferences.DEFAULT.copy(format = Format.OCG, searchEffects = false))
        val layout = DeckLayoutState(slowly, scope)
        var read: UiPreferences? = null
        withContext(window) {
            layout.start { read = it }
            layout.update { it.copy(searchEffects = true) }
        }
        delay(200)
        slow.answers()
        until("read") { read != null }
        until("written") { disk.load().searchEffects }
        assertEquals(Format.OCG, disk.load().format)
        assertEquals(Format.OCG, read?.format)
    }

    @Test
    fun aWebMadeBeforeTheyAreReadIsPutWithThem() = runBlocking {
        slow.held = false
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default), library = slow, fill = { _, preferences ->
            preferences.saveWebs(WebLibrary(listOf(DeckWeb("one", "Made up"))))
        })
        slow.held = true
        val webs = Webs(h.deps, scope)
        withContext(window) { webs.load(); webs.create("Made early") }
        delay(200)
        slow.answers()
        until("read") { webs.loaded }
        until("written") { h.deps.preferencesRepository.loadWebs().webs.size == 2 }
        assertEquals(setOf("Made up", "Made early"), h.deps.preferencesRepository.loadWebs().webs.map { it.name }.toSet())
        assertEquals(2, webs.library.webs.size)
    }
}

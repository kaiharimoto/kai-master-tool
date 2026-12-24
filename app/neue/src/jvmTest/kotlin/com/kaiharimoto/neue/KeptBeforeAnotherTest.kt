package com.kaiharimoto.neue

import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.pages.DecksPage
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.versions.VersionsDialog
import java.util.UUID
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.withTimeout

/** What stands on the builder is saved before another deck takes its place (B162): nothing here waits for Auto save's own turn. */
@OptIn(ExperimentalTestApi::class)
class KeptBeforeAnotherTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    /** The decks' ids: a run's own, since every test of the process shares one data folder and the versions in it. */
    private val a = "a-" + UUID.randomUUID()
    private val b = "b-" + UUID.randomUUID()

    private fun cards(vararg ids: Int) = Deck(main = ids.map(::CardId))

    /** Two saved decks, [a] on the builder with a change not saved. */
    private fun changed(auto: Boolean): NeueHolders {
        val h = TestHolders.make(scope)
        h.neue.update(persist = false) { it.copy(autoSave = auto) }
        runBlocking {
            h.deps.deckRepository.save(a, "First", cards(LANTERN, MARSH), null)
            h.deps.deckRepository.save(b, "Second", cards(REED), null)
        }
        h.builder.load(a)
        until { h.builder.deckId == a && !h.builder.dirty }
        h.builder.setCards(cards(LANTERN))
        return h
    }

    private fun until(what: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!what()) delay(10) } }

    private fun stored(h: NeueHolders, id: String): StoredDeck? = runBlocking { h.deps.deckRepository.byId(id) }

    private fun main(h: NeueHolders, id: String) = stored(h, id)?.entry?.deck?.main?.size

    @Test
    fun aDeckOpenedKeepsWhatAutoSaveStillOwes() {
        val h = changed(auto = true)
        h.builder.load(b)
        until { h.builder.deckId == b }
        assertEquals(1, main(h, a))
        assertEquals(1, main(h, b))
    }

    @Test
    fun aNewDeckAndAnImportKeepItUnderItsOwnNameAndId() {
        val fresh = changed(auto = true)
        fresh.builder.newDeck()
        until { main(fresh, a) == 1 }
        assertEquals("First", stored(fresh, a)!!.entry.name)
        val import = changed(auto = true)
        import.builder.adoptDeck(cards(REED, REED), "Imported")
        until { main(import, a) == 1 }
        assertEquals("First", stored(import, a)!!.entry.name)
        assertEquals("Imported", import.builder.deckName)
        assertNull(import.builder.deckId)
    }

    @Test
    fun withAutoSaveOffNothingIsSavedUnasked() {
        val h = changed(auto = false)
        h.builder.load(b)
        until { h.builder.deckId == b }
        assertEquals(2, main(h, a))
    }

    @Test
    fun aDeletedDeckIsNotBroughtBack() {
        for (next in listOf(b, null)) {
            val h = changed(auto = true)
            runBlocking { h.deps.deckRepository.delete(a) }
            if (next != null) h.builder.load(next, KeepFirst.NEVER) else h.builder.newDeck(KeepFirst.NEVER)
            until { h.builder.deckId == next }
            runBlocking { delay(300) }
            assertNull(stored(h, a))
        }
    }

    @Test
    fun aVersionPutBackKeepsADeckNeverSavedWhateverAutoSaveSays() {
        for (auto in listOf(true, false)) inWindow {
            val h = changed(auto)
            for ((at, deck) in listOf(cards(REED, REED), cards(REED)).withIndex()) h.versions.record(b, deck, "Second", 1_000L * (at + 1), h.builder.index::byId)
            h.builder.newDeck()
            h.builder.rename("Never saved")
            h.builder.setCards(cards(LANTERN, MARSH, REED))
            setContent { NuTheme(NuLook.LIGHT) { VersionsDialog(h, b, "Second") {} } }
            waitUntil(timeoutMillis = 10_000) { onAllNodes(hasText(BACK)).fetchSemanticsNodes().isNotEmpty() }
            onAllNodesWithText(BACK).onFirst().performClick()
            waitUntil(timeoutMillis = 10_000) { h.builder.deckId == b }
            val kept = runBlocking { h.deps.deckRepository.all() }.single { it.entry.name == "Never saved" }
            assertEquals(3, kept.entry.deck.main.size, "auto save $auto")
        }
    }

    /**
     * A window whose effects come back on its own thread, as the app's do. The harness's own dispatcher lets one that read
     * a file end on the thread that read it, and a value set there while the window is being drawn may never be drawn.
     */
    private fun inWindow(block: suspend ComposeUiTest.() -> Unit) = runComposeUiTest(effectContext = StandardTestDispatcher(), block = block)

    private companion object {
        const val LANTERN = 900000001
        const val MARSH = 900000002
        const val REED = 900000003
        const val BACK = "Put it back on the builder"
    }

    /** B185: the deck already on the builder is not read again over its changes; its row only goes back to it. */
    @Test
    fun theOpenDeckPressedOnDecksOnlyGoesBackToIt() = inWindow {
        val h = changed(auto = false)
        h.neue.go(Page.DECKS)
        setContent {
            NuTheme(NuLook.LIGHT) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) }
        }
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("First").fetchSemanticsNodes().isNotEmpty() }
        onAllNodesWithText("First").onFirst().performClick()
        waitUntil(timeoutMillis = 10_000) { h.neue.page == Page.BUILDER }
        onAllNodesWithText("Discard", substring = true).assertCountEquals(0)
        waitForIdle()
        assertEquals(cards(LANTERN), h.builder.deck, "the change still stands")
        assertEquals(cards(LANTERN, MARSH), stored(h, a)?.entry?.deck, "and is not saved unasked")
    }
}

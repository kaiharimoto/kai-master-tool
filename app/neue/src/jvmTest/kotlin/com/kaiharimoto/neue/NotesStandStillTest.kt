package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/**
 * What is offered beside a note stays under the finger on its way to it: the copy of a deck nobody saved was offered at the start, the
 * word that the card database was not reached went from under it, and the press that was meant for *Open* fell on nothing.
 */
class NotesStandStillTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun done() = scope.cancel()

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun anActionStandsStillAsOtherNotesComeAndGo() = runDesktopComposeUiTest(width = 420, height = 900) {
        val h = TestHolders.make(scope)
        var opened = 0
        setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(420.dp, 900.dp)) { Toasts(h, Modifier.align(Alignment.BottomEnd)) } } }
        fun open() = onNodeWithText("Open").getUnclippedBoundsInRoot()
        runOnIdle { h.neue.note = Note("Your unsaved deck was kept as Lantern.ydkx in the recovered folder.", action = "Open", lastsMs = 60_000) { opened++ } }
        waitForIdle()
        val at = open()
        runOnIdle { h.builder.showToast("Couldn't reach the card database. No cards are cached yet.") }
        waitForIdle()
        assertEquals(at, open(), "as another comes")
        onNodeWithText("Couldn't reach", substring = true).assertExists()
        runOnIdle { h.updates.message = "Up to date." }
        waitForIdle()
        assertEquals(at, open(), "and a third")
        runOnIdle { h.builder.consumeToast(); h.updates.message = null }
        waitForIdle()
        assertEquals(at, open(), "as they go")
        // One that only says something stands over the builder's Undo, as before.
        runOnIdle { h.neue.note = Note("Copied."); h.builder.showToast("Removed Lantern.", undo = {}) }
        waitForIdle()
        assertTrue(onNodeWithText("Copied.").getUnclippedBoundsInRoot().bottom <= onNodeWithText("Undo").getUnclippedBoundsInRoot().top)
        assertEquals(0, opened)
    }

    /** The largest letters on a phone lying down, and a long word over the offer: the offer and its buttons have their room. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun anOfferHasItsRoomBesideALongWord() {
        val word = "Couldn't reach the card database. No cards are cached yet. The deck was not saved: another program holds the library. It will be tried again."
        for ((wide, tall) in listOf(640 to 320, 711 to 320, 838 to 411)) runDesktopComposeUiTest(width = wide, height = tall) {
            val h = TestHolders.make(scope)
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { Toasts(h, Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = 24.dp)) } }
                }
            }
            fun offer() = listOf("Your unsaved", "Dismiss", "Open").map { onNodeWithText(it, substring = true).getUnclippedBoundsInRoot() }
            runOnIdle { h.neue.note = Note("Your unsaved deck was kept as Lantern.ydkx in the recovered folder.", action = "Open", lastsMs = 60_000, onDismiss = {}) {} }
            waitForIdle()
            val alone = offer()
            assertTrue(alone.all { it.top >= 0.dp && it.bottom <= tall.dp }, "$wide x $tall: $alone")
            runOnIdle { h.builder.showToast(word) }
            waitForIdle()
            assertEquals(alone, offer(), "$wide x $tall")
            val over = onNodeWithText("Couldn't reach", substring = true).getUnclippedBoundsInRoot()
            assertTrue(over.top >= 0.dp && over.bottom <= alone[0].top, "$wide x $tall: $over over ${alone[0]}")
        }
    }

    /** An offer that comes back can be put away: *Dismiss* stands beside its action, clear of it, on a phone too. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun anOfferThatComesBackCanBePutAway() = runDesktopComposeUiTest(width = 360, height = 800) {
        val h = TestHolders.make(scope)
        val did = mutableListOf<String>()
        setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(360.dp, 800.dp)) { Toasts(h, Modifier.align(Alignment.BottomEnd)) } } }
        fun offer() = runOnIdle {
            h.neue.note = Note("Your unsaved deck was kept as Lantern 20261225-101010.ydkx in the recovered folder.", action = "Open", lastsMs = 60_000, onDismiss = { did += "away" }) { did += "open" }
        }
        offer()
        waitForIdle()
        val (away, open) = listOf("Dismiss", "Open").map { onNodeWithText(it).getUnclippedBoundsInRoot() }
        assertTrue(away.left >= 0.dp && away.right <= open.left && open.right <= 360.dp, "$away $open")
        onNodeWithText("Dismiss").performClick()
        runOnIdle { assertEquals(listOf("away"), did); assertEquals(null, h.neue.note) }
        offer()
        onNodeWithText("Open").performClick()
        runOnIdle { assertEquals(listOf("away", "open"), did) }
    }
}

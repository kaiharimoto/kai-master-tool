package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.percentOffset
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.neue.builder.BuilderPage
import com.kaiharimoto.neue.builder.PaneLayer
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * A builder pane out over the deck as a layer (LAYOUT.md §2) goes on a press outside it, on Esc and on Back, and stays on a
 * press on itself. Every narrow window depends on it: at 1280 × 800 on a tablet, and below 1080 on the desk, a pane is a
 * layer (the coordinator, 2026-12-08: "my word only is not enough").
 */
@OptIn(ExperimentalTestApi::class)
class PaneLayerTest {
    @Test
    fun aPressOutsideTheLayerPutsItAwayAndAPressOnItDoesNot() = runComposeUiTest {
        var out by mutableStateOf(true)
        setContent {
            Box(Modifier.size(800.dp, 600.dp)) {
                if (out) PaneLayer(Alignment.CenterStart, 224.dp, 24.dp, onDismiss = { out = false }) { Box(Modifier.fillMaxSize()) }
            }
        }
        // On the layer (it stands 272 dp wide at the left edge: 10 % of 800 is 80).
        onRoot().performTouchInput { click(percentOffset(0.10f, 0.5f)) }
        waitForIdle()
        assertTrue(out, "a press on the layer kept it out")
        // Outside it, over the deck.
        onRoot().performTouchInput { click(percentOffset(0.75f, 0.5f)) }
        waitForIdle()
        assertFalse(out, "a press outside the layer put it away")
    }

    /** Below 1,200 dp the pool is a layer. Its search, its filters and a list are asked for by their keys all the same (B575). */
    @Test
    fun whatIsAskedOfThePoolBringsItOutWhereTheWidthMadeItALayer() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        val h = TestHolders.make(scope)
        var wide by mutableStateOf(1_000)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(wide.dp).height(800.dp)) { BuilderPage(h.builder, h.neue, h.drag, {}) } }
            }
        }
        waitForIdle()
        for (action in listOf(DeskAction.FOCUS_SEARCH, DeskAction.TOGGLE_FILTERS, DeskAction.SHOW_LIST)) {
            for (hidden in listOf(false, true)) {
                runOnIdle {
                    h.neue.poolOut = false
                    h.neue.showList(null)
                    h.neue.update { it.copy(poolVisible = !hidden) }
                }
                waitForIdle()
                runOnIdle { h.run(action) }
                waitForIdle()
                assertTrue(h.neue.poolOut && h.neue.builderPanes?.poolLayer == true, "$action, hidden before: $hidden")
                if (action == DeskAction.FOCUS_SEARCH) assertTrue(h.neue.searchFocused, "the keys are the search's, hidden before: $hidden")
            }
        }
        // The keys that add and walk bring it before they do anything to a card nobody sees.
        runOnIdle { h.neue.showList(null) }
        val keys = listOf(DeskAction.POOL_ADD, DeskAction.POOL_ADD_TO_SIDE, DeskAction.POOL_NEXT, DeskAction.POOL_PREVIOUS, DeskAction.LIST_CARD)
        for (action in keys) for (from in listOf(Page.BUILDER, Page.DECKS)) {
            val before = runOnIdle {
                h.neue.go(from)
                h.neue.poolOut = false
                h.neue.selection = null
                h.neue.hovered = null
                h.neue.poolCursor = 1
                h.builder.deck to h.neue.prefs.cardLists
            }
            waitForIdle()
            runOnIdle { h.run(action) }
            waitForIdle()
            assertTrue(h.neue.poolOut && h.neue.searchFocused && h.neue.page == Page.BUILDER, "$action from $from")
            assertEquals(before to 1, (h.builder.deck to h.neue.prefs.cardLists) to h.neue.poolCursor, "$action from $from")
        }
        // Nor do the arrows walk on from a card chosen in it once it is away.
        waitUntil(timeoutMillis = 5_000) { h.builder.results.size > 2 }
        val chosen = runOnIdle { Selection.InPool(h.builder.results[1], 1).also { h.neue.selection = it; h.neue.poolOut = false } }
        waitForIdle()
        runOnIdle { h.run(DeskAction.POOL_NEXT) }
        waitForIdle()
        assertTrue(h.neue.poolOut)
        assertEquals<Any?>(chosen, h.neue.selection)
        runOnIdle { h.neue.selection = null }
        // The filters' key opens them with the pool however they were left, and turns them once it is there.
        for (left in listOf(true, false)) {
            runOnIdle {
                h.neue.poolOut = false
                h.neue.update { it.copy(filtersOpen = left) }
            }
            waitForIdle()
            runOnIdle { h.run(DeskAction.TOGGLE_FILTERS) }
            waitForIdle()
            assertTrue(h.neue.prefs.filtersOpen, "left open: $left")
            runOnIdle { h.run(DeskAction.TOGGLE_FILTERS) }
            waitForIdle()
            assertFalse(h.neue.prefs.filtersOpen)
        }
        // From another page they lead to the builder: no layer is out behind a page that has none.
        for (action in listOf(DeskAction.TOGGLE_FILTERS, DeskAction.SHOW_LIST)) {
            runOnIdle {
                h.neue.showList(null)
                h.neue.go(Page.DECKS)
                h.run(action)
            }
            assertEquals(Page.BUILDER, h.neue.page, "$action")
        }
        // Beside the deck there is nothing to bring out.
        runOnIdle { wide = 1_920 }
        waitForIdle()
        runOnIdle { h.run(DeskAction.FOCUS_SEARCH) }
        waitForIdle()
        assertFalse(h.neue.poolOut)
        scope.cancel()
    }

    @Test
    fun escAndBackPutALayerAwayBeforeAnythingUnderIt() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        withContext(Dispatchers.Main) {
            // Esc is DeskAction.DISMISS, which runs dismiss() (NeueKeys).
            h.neue.poolOut = true
            h.dismiss()
            assertFalse(h.neue.poolOut, "Esc put the pool's layer away")
            // Back (Android's, and the phone's gesture) asks canGoBack() first, then back().
            h.neue.columnOut = true
            assertTrue(h.canGoBack(), "Back has a layer to put away")
            assertTrue(h.back())
            assertFalse(h.neue.columnOut, "Back put the column's layer away")
        }
    }
}

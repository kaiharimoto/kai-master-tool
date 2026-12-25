package com.kaiharimoto.neue.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.settings.SettingsCatalog
import com.kaiharimoto.mastertool.core.settings.SettingsTopic
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Where the bar's title stands and what it says it does, and the places in Settings that words elsewhere send to. */
@OptIn(ExperimentalTestApi::class)
class BarPlaceTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    /** Pinned out, the index is still away in immersive mode: the title opens it there, and says so (B114). */
    @Test
    fun theTitleOpensAPinnedIndexThatImmersiveModePutAway() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.update { it.copy(railPinned = true) }
        h.neue.go(Page.DECKS)
        setContent { NuTheme(NuLook.LIGHT) { TitleBar(h.neue, null, {}) } }
        onNodeWithContentDescription("Decks: Go to the Builder").assertExists()
        runOnIdle { h.neue.immersive = true }
        onNodeWithContentDescription("Decks: Open the index").performClick()
        runOnIdle {
            assertEquals(Page.DECKS, h.neue.page)
            assertTrue(h.neue.railHeld)
        }
        onNodeWithContentDescription("Decks: Fold the index").performClick()
        runOnIdle { assertFalse(h.neue.railHeld) }
    }

    /** A tablet's index is its strip: the bar's subject starts after that, not after a whole index (B75). */
    @Test
    fun theSubjectOnATabletStartsAfterTheStrip() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.touchOverride = true
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f), LocalBarSlot provides remember { BarSlot() }) {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.width(1920.dp)) {
                        barClaim("A made-up subject", null)
                        TitleBar(h.neue, null, {})
                    }
                }
            }
        }
        waitForIdle()
        val left = onNodeWithText("A made-up subject").getUnclippedBoundsInRoot().left
        val edge = NuGrid.strip + NuGrid.margin + NuGrid.span(3) + NuGrid.pane
        assertTrue(left > edge - 3.dp && left < edge + 3.dp, "$left, not $edge")
    }

    /** Until the bar has been out over the page, its height is its own: a press on it is no press past it (B115). */
    @Test
    fun theBarIsAsTallAsItIsBeforeImmersiveModeIsUsed() {
        val bars = FoldedBars()
        assertEquals(48f, bars.topOr(48f))
        bars.top = 60
        assertEquals(60f, bars.topOr(48f))
    }

    /** What the setup, the World and the Lounge call a place in Settings is one there is (B112). */
    @Test
    fun thePlacesInSettingsThatAreNamedAreThere() {
        val root = File("src/sharedMain/kotlin/com/kaiharimoto/neue")
        val places = SettingsTopic.entries.flatMap { listOf(it.title, it.family.title) }.toSet()
        val named = listOf("start/StartScreen.kt", "world/Worlds.kt", "lounge/LoungeDesk.kt").flatMap { file ->
            val shown = File(root, file).readLines().filterNot { it.trimStart().startsWith("*") }.joinToString("\n")
            Regex("""Settings › ([^.;:"]+)""").findAll(shown).map { file to it.groupValues[1] }
        }
        assertTrue(named.size >= 4, "$named")
        for ((file, path) in named) {
            val parts = path.split(" › ")
            assertTrue(places.any { parts[0] == it || parts[0].startsWith("$it ") }, "$file sends to Settings › $path")
            parts.drop(1).forEach { assertTrue(isRow(it), "$file: no row in $path") }
        }
    }

    /** Whether it begins with a row's own words ("Seminars has the rest"). */
    private fun isRow(said: String) = said.split(' ').runningReduce { a, b -> "$a $b" }.any { words ->
        SettingsCatalog.search(words, SettingsTopic.entries.toSet()).any { it.row != null && it.label == words }
    }
}

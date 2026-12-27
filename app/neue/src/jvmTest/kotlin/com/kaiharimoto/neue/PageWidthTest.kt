package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.pages.BoardGroups
import com.kaiharimoto.neue.pages.DecksPage
import com.kaiharimoto.neue.pages.FormatPage
import com.kaiharimoto.neue.pages.SidingBoard
import com.kaiharimoto.neue.prep.PrepPage
import com.kaiharimoto.neue.prep.PrepTab
import com.kaiharimoto.neue.prep.RateDots
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.shell.TitleBar
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlin.math.abs
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a page kept out of reach in a window of some width, or behind a menu's end (B301, B302, B317). */
@OptIn(ExperimentalTestApi::class)
class PageWidthTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private fun ComposeUiTest.tab(words: String) =
        onNode(hasText(words) and SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Tab))

    @Test
    fun everyTabOfPrepIsThereToPressInAWindowOfAnyWidth() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.go(Page.PREP)
        h.prep.load()
        waitUntil(timeoutMillis = 5_000) { h.prep.loaded }
        h.prep.putEvent(PrepEvent(id = "ev", name = "The Made-up Winter Regional of the Northern Halls", date = "2027-01-05"))
        val width = mutableStateOf(1920.dp)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f), LocalBarSlot provides remember { BarSlot() }) {
                NuTheme(NuLook.LIGHT) {
                    Column(Modifier.width(width.value).height(1000.dp)) {
                        TitleBar(h.neue, null, {})
                        Box(Modifier.weight(1f).fillMaxSize()) { PrepPage(h.prep, h.webs, h.builder, h.neue, 0) }
                    }
                }
            }
        }
        waitForIdle()
        fun across(): List<Dp> = PrepTab.entries.map { tab(it.title).assertIsDisplayed().getUnclippedBoundsInRoot().width }
        val whole = across()
        for (dp in listOf(800, 900, 1000, 1100, 1200, 1300, 1400, 1500)) {
            runOnIdle { width.value = dp.dp }
            waitForIdle()
            val now = across()
            assertTrue(now.zip(whole).all { (a, b) -> a > b - 1.dp }, "$dp: $now, whole $whole")
            tab(PrepTab.DAY.title).performClick()
            runOnIdle {
                assertEquals(PrepTab.DAY, h.prep.tab, "$dp")
                h.prep.tab = PrepTab.PLAN
            }
        }
    }

    @Test
    fun whoARateIsAgainstIsNamedInAPageOfAnyWidth() = runComposeUiTest {
        val rate = TestStats.Rate(3, 5)
        val rows = listOf(TestStats.Row("m", "Marsh Choir", rate, rate, rate, rate, rate, null))
        val width = mutableStateOf(1200.dp)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(width.value)) { RateDots(rows, emptyMap(), phone = false) } }
            }
        }
        for (dp in listOf(400, 520, 600, 700, 900)) {
            runOnIdle { width.value = dp.dp }
            waitForIdle()
            val name = onNodeWithText("Marsh Choir").getUnclippedBoundsInRoot().width
            assertTrue(name > 60.dp, "$dp: $name")
        }
    }

    @Test
    fun everyDeckOfALargeLibraryCanBeBroughtIntoAWeb() = runComposeUiTest {
        val h = TestHolders.make(scope)
        runBlocking {
            for (i in 0 until 45) {
                h.deps.deckRepository.saveImported("deck$i", "Made-up deck $i", YdkDocument(Deck(main = listOf(CardId(1)))))
            }
        }
        // `make` has asked for them already: asked again, the answer may land over what is made below.
        waitUntil(timeoutMillis = 5_000) { h.webs.loaded }
        h.webs.create("A made-up web")
        setContent { NuTheme(NuLook.LIGHT) { FormatPage(h.deps, h.webs, h.builder, h.neue, 0) {} } }
        waitForIdle()
        waitUntil(timeoutMillis = 5_000) { onAllNodesWithText("Add from library", substring = true).fetchSemanticsNodes().isNotEmpty() }
        onNodeWithText("Add from library", substring = true).performClick()
        waitUntil(timeoutMillis = 5_000) { h.neue.menu != null }
        assertEquals(45, h.neue.menu!!.entries.count { it.label.startsWith("Made-up deck") })
    }

    /** A web past the window's foot could not be opened (B82). */
    @Test
    fun everyWebOfALongListCanBeOpened() = runComposeUiTest {
        val h = TestHolders.make(scope)
        // `make` has asked for them already: asked again, the answer may land over what is made below.
        waitUntil(timeoutMillis = 5_000) { h.webs.loaded }
        for (i in 0 until 40) h.webs.create("Made-up web $i.")
        val first = h.webs.library.webs.minBy { it.name.filter(Char::isDigit).toInt() }
        val last = h.webs.library.webs.last()
        h.webs.selectedId = h.webs.library.webs.first().id
        setContent { NuTheme(NuLook.LIGHT) { FormatPage(h.deps, h.webs, h.builder, h.neue, 0) {} } }
        waitForIdle()
        onNodeWithText(last.name).performScrollTo().performClick()
        runOnIdle { assertEquals(last.id, h.webs.selectedId, first.name) }
    }

    /** An empty library's one action, on a phone lying down (B313). */
    @Test
    fun anEmptyLibrarysNewDeckIsReachedOnAPhoneLyingDown() = runComposeUiTest {
        val h = TestHolders.make(scope)
        setContent {
            CompositionLocalProvider(LocalPhone provides true) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(640.dp).height(200.dp)) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) } }
            }
        }
        waitUntil(timeoutMillis = 5_000) { onAllNodesWithText("Nothing yet.").fetchSemanticsNodes().isNotEmpty() }
        onAllNodesWithText("New deck", substring = true).onLast().performScrollTo().assertIsDisplayed()
    }

    /** A row's actions under the pointer: all of them whole, or More where they have no room (B312). */
    @Test
    fun aRowsActionsAreWholeInAPageOfAnyWidthOrBehindMore() = runComposeUiTest {
        val h = TestHolders.make(scope)
        runBlocking { h.deps.deckRepository.saveImported("marsh", "Marsh Choir", YdkDocument(Deck(main = listOf(CardId(1))))) }
        val width = mutableStateOf(1024.dp)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(width.value).height(700.dp)) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) } }
            }
        }
        waitUntil(timeoutMillis = 5_000) { onAllNodesWithText("Marsh Choir").fetchSemanticsNodes().isNotEmpty() }
        for (dp in listOf(1024, 1216, 1408, 1440, 1920)) {
            runOnIdle { width.value = dp.dp }
            waitForIdle()
            onNodeWithText("Marsh Choir").performMouseInput { moveTo(center) }
            waitForIdle()
            val more = onAllNodesWithText("Duplicate").fetchSemanticsNodes().none { it.layoutInfo.isPlaced }
            assertEquals(dp < 1440, more, "$dp")
            for (words in if (more) listOf("More") else listOf("Open", "Duplicate", "Export", "Make default", "Versions", "Delete")) {
                val wide = onNodeWithText(words, substring = true).assertIsDisplayed().getUnclippedBoundsInRoot().width
                assertTrue(wide > 30.dp, "$dp: $words is $wide")
            }
        }
    }

    /** The board of a Side Deck that holds an Extra Deck card: its switches took the Side Deck's room (B311, mended with B525). */
    @Test
    fun theWholeSideDeckStandsBesideTheBoardAtAnyWidth() = runComposeUiTest {
        val h = TestHolders.make(scope)
        val deck = Deck(main = List(40) { CardId(14558127) }, extra = List(15) { CardId(86066372) }, side = List(14) { CardId(12580477) } + CardId(86066372))
        waitUntil(timeoutMillis = 5_000) { h.builder.index.byId(CardId(86066372)) != null }
        val groups = BoardGroups(DeckGroups(listOf(DeckGroup("g", "Starters", 0, 0)), mapOf(CardId(14558127) to "g")), false, GroupArrangement.FITTED, {}, {})
        val width = mutableStateOf(720.dp)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.wrapContentSize(Alignment.TopStart, unbounded = true).requiredSize(width.value, 560.dp)) { SidingBoard(deck, SidePlan(), Turn.FIRST, h.builder, false, {}, fit = true, grouping = groups) {} }
                }
            }
        }
        for (dp in 720..1600 step 40) {
            runOnIdle { width.value = dp.dp }
            waitForIdle()
            val cards = onAllNodes(hasContentDescription("Raigeki", substring = true)).fetchSemanticsNodes().map { it.positionInRoot.x to it.size.width }
            assertEquals(14, cards.size, "$dp")
            assertTrue(cards.all { (x, wide) -> abs(wide - cards[0].second) <= 2 && x + wide <= dp }, "$dp: $cards")
            assertTrue(onNodeWithText("Extra Deck 15").fetchSemanticsNode().size.width > 60, "$dp: the switch")
        }
    }

    /** On an upright tablet More stood on the tags, and neither could be read (B968). */
    @Test
    fun aTabletsMoreStandsBesideTheTags() = runComposeUiTest {
        val h = TestHolders.make(scope)
        // An Extra Deck of its own kinds, and nothing but monsters: tags of its own.
        runBlocking { h.deps.deckRepository.saveImported("marsh", "Marsh Choir", YdkDocument(Deck(main = List(40) { CardId(14558127) }, extra = List(15) { CardId(86066372) }))) }
        waitUntil(timeoutMillis = 5_000) { h.builder.index.size > 0 }
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f, 1.3f), LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(720.dp).height(1_000.dp)) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) } }
            }
        }
        waitUntil(timeoutMillis = 5_000) { onAllNodesWithText("Marsh Choir").fetchSemanticsNodes().isNotEmpty() }
        waitForIdle()
        val more = onNodeWithText("More", substring = true).getUnclippedBoundsInRoot()
        // The words themselves: the row is one thing to a screen reader.
        val tags = listOf("Monster-heavy", "Link").flatMap { tag ->
            val all = onAllNodesWithText(tag, useUnmergedTree = true)
            all.fetchSemanticsNodes().indices.map { all[it].getUnclippedBoundsInRoot() }
        }
        val inRow = tags.filter { it.top < more.bottom && it.bottom > more.top }
        assertTrue(inRow.isNotEmpty() && inRow.all { it.right <= more.left || it.left >= more.right }, "$inRow beside $more")
    }
}

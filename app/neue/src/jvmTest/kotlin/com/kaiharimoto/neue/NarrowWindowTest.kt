package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.builder.BuilderPage
import com.kaiharimoto.neue.duel.ReplayBar
import com.kaiharimoto.neue.duel.ReviewView
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.pages.EndsOrLines
import com.kaiharimoto.neue.pages.PageHeader
import com.kaiharimoto.neue.pages.BoardGroups
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.height
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.neue.shootout.HandCard
import com.kaiharimoto.neue.pages.TagWords
import com.kaiharimoto.neue.pages.SidingBoard
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.shell.TitleBar
import com.kaiharimoto.neue.shootout.barRoom
import com.kaiharimoto.neue.site.SiteSection
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Every control of a bar or a row that has many is whole in a small window, at the letters' own size and a third larger: as
 * wide as it is in a large one. What a fixed width decided did not know how large the letters are (B951 to B957).
 */
@OptIn(ExperimentalTestApi::class)
class NarrowWindowTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val wide = mutableIntStateOf(1920)
    private val letters = mutableFloatStateOf(1f)

    @AfterTest
    fun finish() = scope.cancel()

    /** [words] are as wide in windows from [from] dp up as in one of 1,920, and wider with larger letters. */
    private fun ComposeUiTest.whole(vararg words: String, from: Int = 1_000) {
        fun across(at: Int): List<Float> {
            runOnIdle { wide.intValue = at }
            waitForIdle()
            return words.map { onAllNodesWithText(it).onFirst().getUnclippedBoundsInRoot().width.value }
        }
        // At the letters' own size: with larger ones a large window may cut them too.
        val own = across(1_920)
        val cut = listOf(1f, 1.3f).flatMap { size ->
            runOnIdle { letters.floatValue = size }
            // What stands about the words is not all as large as the letters, and a glyph is the size it is.
            val large = own.mapIndexed { i, at -> if (words[i].length == 1) at else at * (1 + (size - 1) * 0.6f) }
            (from..1_920 step 60).flatMap { at ->
                across(at).mapIndexedNotNull { i, now -> "$at dp, letters $size: ${words[i]} is $now of ${large[i]}".takeIf { now < large[i] - 3f || now < 10f } }
            }
        }
        assertTrue(cut.isEmpty(), cut.joinToString("\n"))
    }

    private fun window(content: @androidx.compose.runtime.Composable () -> Unit): @androidx.compose.runtime.Composable () -> Unit = {
        CompositionLocalProvider(LocalDensity provides Density(0.5f, letters.floatValue), LocalBarSlot provides remember { BarSlot() }) {
            NuTheme(NuLook.LIGHT) { Box(Modifier.width(wide.intValue.dp).height(720.dp)) { content() } }
        }
    }

    @Test
    fun theSideColumnCanBeBroughtBackFromTheDecksRow() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.neue.update { it.copy(inspectorVisible = false, poolVisible = false) }
        waitUntil(timeoutMillis = 5_000) { h.builder.index.size > 0 }
        runOnIdle { h.builder.setCards(Deck(main = List(40) { CardId(14558127) }, extra = List(15) { CardId(86066372) }, side = List(15) { CardId(12580477) }), "A full deck") }
        setContent(window { BuilderPage(h.builder, h.neue, h.drag, {}) })
        whole("Show cards", "Show card")
    }

    @Test
    fun shootoutsResultsAndTheWindowsOwnControlAreInReach() = runComposeUiTest {
        val h = TestHolders.make(scope)
        setContent(window {
            Column {
                TitleBar(h.neue, null, {})
                Box(Modifier.weight(1f).fillMaxSize()) {
                    // Shootout's own, with a deck and an opponent chosen.
                    PageHeader(9, "Shootout", "Lantern Parade · Against Marsh Choir · 60 hands judged", barRoom = barRoom(h)) {
                        Action("Lantern Parade", {}, Modifier.width(220.dp), opens = true)
                        Action("Against Marsh Choir", {}, Modifier.width(240.dp), opens = true)
                        Action("Results", {})
                    }
                }
            }
        })
        whole("Results", "↗")
    }

    @Test
    fun aTokenCanBeMadeFromYourSitesSettings() = runComposeUiTest {
        val h = TestHolders.make(scope)
        // A row's control has from a quarter of the window to a half of it.
        setContent(window {
            Column(Modifier.width((wide.intValue / 4).dp)) { SiteSection(h.site) { _, _, _, control -> control() } }
        })
        whole("Save", "Make one")
    }

    @Test
    fun theLastOfARowsControlsIsWhole() = runComposeUiTest {
        setContent(window {
            Box(Modifier.width((wide.intValue / 4).dp)) {
                EndsOrLines(12.dp, start = { listOf("Picture", "Speak", "Talk").forEach { Action(it, {}) } }) { listOf("Queue", "Stop").forEach { Action(it, {}) } }
            }
        })
        whole("Picture", "Speak", "Talk", "Queue", "Stop")
    }

    /** Close was the last of a row that held too much: nothing else closes a replay (B237). */
    @Test
    fun everyControlOfAReplaysBarIsInReach() = runComposeUiTest {
        val h = TestHolders.make(scope)
        runOnIdle { h.duel.openGame("A hand kept to look at", DuelGame.start(DuelHeader(seed = 5))) }
        val review = ReviewView(emptyMap(), here = null, progress = null, reviewed = true, stale = false, start = {}, stop = {}, better = {})
        setContent(window { ReplayBar(h.duel, h.duel.replay!!, solve = {}, review = review) })
        whole("Pause".takeIf { h.duel.replay!!.playing > 0 } ?: "Play", "4×", "Note", "Cut step", "Play from here", "Review again", "Solve", "Keep", "Close")
    }

    /** The same on a phone, where Solve was the last of a row that held too much. */
    @Test
    fun everyControlOfAReplaysBarIsInReachOnAPhone() = runComposeUiTest {
        val h = TestHolders.make(scope)
        runOnIdle { h.duel.openGame("A hand kept to look at", DuelGame.start(DuelHeader(seed = 5))) }
        val review = ReviewView(emptyMap(), here = null, progress = null, reviewed = true, stale = false, start = {}, stop = {}, better = {})
        setContent(window { CompositionLocalProvider(LocalPhone provides true) { ReplayBar(h.duel, h.duel.replay!!, solve = {}, review = review) } })
        for (size in listOf(1f, 1.3f)) for (dp in listOf(360, 411)) {
            runOnIdle { letters.floatValue = size; wide.intValue = dp }
            waitForIdle()
            for (word in listOf("Note", "Cut step", "From here", "Review again", "Solve", "Keep", "Close")) {
                val at = onAllNodesWithText(word).onFirst().getUnclippedBoundsInRoot()
                assertTrue(at.width.value > 5f * word.length * size && at.right.value <= dp, "$dp dp, letters $size: $word at $at")
            }
        }
    }

    @Test
    fun aDecksLastTagIsWhole() = runComposeUiTest {
        val tags = listOf("Made-up archetype", "Made-up others", "Fusion", "Xyz", "Monster-heavy")
        // The tags' column of a row, in a window of any width.
        setContent(window { Box(Modifier.width(((wide.intValue - 400) / 2).dp)) { TagWords(tags, null) {} } })
        whole(*tags.toTypedArray())
    }

    @Test
    fun theSideDeckSaysHowManyItHasBesideTheBoard() = runComposeUiTest {
        val h = TestHolders.make(scope)
        val deck = Deck(main = List(40) { CardId(14558127) }, extra = List(15) { CardId(86066372) }, side = List(14) { CardId(12580477) } + CardId(86066372))
        waitUntil(timeoutMillis = 5_000) { h.builder.index.byId(CardId(86066372)) != null }
        val tall = mutableIntStateOf(560)
        // With the groups' switches, as on the page: they take all that the Main Deck's heading has.
        val groups = BoardGroups(DeckGroups(listOf(DeckGroup("g", "Starters", 0, 0)), mapOf(CardId(14558127) to "g")), false, GroupArrangement.FITTED, {}, {})
        setContent(window { Box(Modifier.height(tall.intValue.dp)) { SidingBoard(deck, SidePlan(), Turn.FIRST, h.builder, true, {}, fit = true, grouping = groups) {} } })
        for (size in listOf(1f, 1.3f)) for (high in listOf(220, 260, 300, 560)) for (dp in 580..1_300 step 24) {
            runOnIdle { letters.floatValue = size; tall.intValue = high; wide.intValue = dp }
            waitForIdle()
            val counts = onAllNodesWithText("15").fetchSemanticsNodes().map { it.size.width * 2 }
            assertTrue(counts.size == 2 && counts.all { it >= 11 * size }, "$dp by $high dp, letters $size: $counts")
        }
    }

    @Test
    fun aCardsGroupIsAsTallAsItsLetters() = runComposeUiTest {
        val h = TestHolders.make(scope)
        setContent(window { HandCard(h, 14558127, 88.dp, role = "Openers") })
        for (size in listOf(1f, 1.3f)) {
            runOnIdle { letters.floatValue = size }
            waitForIdle()
            val tall = onNodeWithText("Openers").getUnclippedBoundsInRoot().height.value
            assertTrue(tall >= 13.5f * size, "letters $size: $tall")
        }
    }
}

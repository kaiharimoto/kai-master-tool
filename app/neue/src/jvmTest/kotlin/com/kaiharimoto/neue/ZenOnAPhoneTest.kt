package com.kaiharimoto.neue

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.builder.BuilderPage
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.zen.LocalZen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.math.abs
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * B1187: deep zen on a phone kept the pool's dock on show, whose paper lay over the Extra and the Side Deck. The dock's words go as
 * the rest of the chrome does, and the whole deck floats, upright and lying down, whichever stop the dock is at and however large
 * the cards are.
 */
@OptIn(ExperimentalTestApi::class)
class ZenOnAPhoneTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun floats(wide: Int, high: Int, stop: PoolStop, cards: PhoneCardSize) = runSkikoComposeUiTest(Size(wide.toFloat(), high.toFloat()), Density(1f)) {
        mainClock.autoAdvance = false
        val at = "$wide by $high, $stop, $cards"
        val h = TestHolders.make(scope)
        h.builder.setCards(Deck(main = List(40) { CardId(14558127) }, extra = List(15) { CardId(86066372) }, side = List(15) { CardId(12580477) }))
        h.neue.form = FormFactor.PHONE
        h.neue.posture = if (high > wide) Posture.TALL else Posture.WIDE
        h.neue.touchOverride = true
        h.neue.immersive = true
        h.neue.update { it.copy(phoneDockStop = stop.name) }
        h.neue.phoneCardSize = cards
        val zen = h.zen
        zen.window = Size(wide.toFloat(), high.toFloat())
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f), LocalZen provides zen, LocalPhone provides true, LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.fillMaxSize().background(Nu.colors.paper)) { BuilderPage(h.builder, h.neue, h.drag, {}) }
                }
            }
        }
        mainClock.advanceTimeBy(2_000)
        waitForIdle()
        fun said(words: String) = onAllNodesWithText(words, useUnmergedTree = true).fetchSemanticsNodes().count { it.layoutInfo.isPlaced }
        val words = listOf("Cards", "Details") + if (high > wide) listOf("Deck", "Split", "Pool") else emptyList()
        words.forEach { assertTrue(said(it) > 0, "$it before, $at") }

        // Deep, as the clockwork has it: the cards are the pointer's at once, and then the fades run.
        runOnUiThread { zen.asleep = true }
        mainClock.advanceTimeBy(100)
        waitForIdle()
        runOnUiThread { zen.quiet = 1f; zen.deep = 1f }
        mainClock.advanceTimeBy(100)
        waitForIdle()
        words.forEach { assertEquals(0, said(it), "$it in zen, $at") }
        val deck = zen.deckInZen
        assertTrue(deck.width > 60f && deck.left >= 0f && deck.top >= 0f && deck.right <= wide && deck.bottom <= high, "$deck in the window, $at")
        val pixels = onRoot().captureToImage().toPixelMap()
        // From the top row to the last, all the way down: the paper between the sections is a small part of it.
        val rows = (0 until 40).count { i -> drawn(pixels, deck, (i + 0.5f) / 40) }
        assertTrue(rows >= 33, "$rows of 40 lines of the deck are drawn, $at")
        assertTrue(drawn(pixels, deck, 0.03f) && drawn(pixels, deck, 0.97f), "its first row and its last, $at")

        // On its way back its foot is over the dock as much as its head (B1058).
        runOnUiThread { zen.asleep = false; zen.deep = 0.7f }
        mainClock.advanceTimeBy(100)
        waitForIdle()
        // A deck that scrolls runs past the window on the way: what is in the window of it.
        val half = lerp(zen.deck, deck, 0.7f)
        val back = onRoot().captureToImage().toPixelMap()
        val lines = (0 until 40).map { (it + 0.5f) / 40 }.filter { half.top + half.height * it in 0f..high - 1f }
        val still = lines.count { drawn(back, half, it) }
        assertTrue(still >= lines.size * 0.8f, "$still of ${lines.size} lines of the deck are drawn as it comes back, $at")

        // With no place to come back to, under a dock at Pool, it goes as the pool comes: next to nothing of it is left to go at once.
        if (high > wide && stop == PoolStop.FULL) {
            fun page(): PixelMap = onRoot().captureToImage().toPixelMap()
            runOnUiThread { zen.quiet = 0f; zen.deep = 0.02f }
            mainClock.advanceTimeBy(100)
            waitForIdle()
            val last = page()
            runOnUiThread { zen.deep = 0f }
            mainClock.advanceTimeBy(100)
            waitForIdle()
            val rest = page()
            var moved = 0
            for (x in 0 until wide step 3) for (y in 0 until high step 3) {
                val (a, b) = last[x, y] to rest[x, y]
                if (maxOf(abs(a.red - b.red), abs(a.green - b.green), abs(a.blue - b.blue)) > 0.16f) moved++
            }
            assertTrue(moved < wide * high / 9 / 50, "$moved pixels at once, $at")
        }

        // And back, as it was.
        runOnUiThread { zen.asleep = false; zen.quiet = 0f; zen.deep = 0f }
        mainClock.advanceTimeBy(1_000)
        waitForIdle()
        words.forEach { assertTrue(said(it) > 0, "$it again, $at") }
    }

    /** Whether cards are drawn along the line [down] of the way through [deck]. */
    private fun drawn(pixels: PixelMap, deck: Rect, down: Float): Boolean {
        val y = (deck.top + deck.height * down).toInt()
        val paper = pixels[1, 1]
        return (1 until 200).count { i -> pixels[(deck.left + deck.width * i / 200).toInt(), y] != paper } > 20
    }

    @Test
    fun theWholeDeckFloatsOverThePoolsDock() = PoolStop.entries.forEach { floats(411, 914, it, PhoneCardSize.OVERVIEW) }

    @Test
    fun soItDoesWithLargerCards() = listOf(PhoneCardSize.COMPACT, PhoneCardSize.LARGE).forEach { cards -> listOf(PoolStop.HALF, PoolStop.FULL).forEach { floats(411, 914, it, cards) } }

    @Test
    fun andLyingDown() = listOf(PhoneCardSize.OVERVIEW, PhoneCardSize.STANDARD).forEach { floats(800, 360, PoolStop.HALF, it) }
}

package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.builder.TapSurface
import com.kaiharimoto.neue.builder.gapTaps
import com.kaiharimoto.neue.builder.surfaceTaps
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * A finger's double-tap whose second tap drifts into the gap between two cards is still the first card's (`gapTaps`; the
 * tablet's emulator walk of 2026-12-08, where the second tap landed in the 11 dp between columns eight and nine and no card
 * heard it). A mouse's clicks in a gap stay nothing.
 */
@OptIn(ExperimentalTestApi::class)
class GapTapTest {
    @Test
    fun aSecondTapInTheGapIsTheFirstCardsDoubleTap() = runComposeUiTest {
        var taps = 0
        var doubles = 0
        val surface = TapSurface(repeats = false)
        setContent {
            Box(Modifier.size(200.dp, 100.dp)) {
                Box(Modifier.size(200.dp, 100.dp).gapTaps(surface))
                // Two cards 40 dp wide with an 11 dp gap between them, as on the tablet's deck.
                Box(Modifier.size(40.dp, 60.dp).surfaceTaps(surface, onTap = { taps++ }, onDoubleTap = { doubles++ }))
                Box(Modifier.offset(51.dp, 0.dp).size(40.dp, 60.dp).surfaceTaps(surface, onTap = { taps++ }, onDoubleTap = { }))
            }
        }
        onRoot().performTouchInput {
            // The walk's own drift: 12 dp right and 4 down, from near the card's edge into the gap.
            click(Offset(34.dp.toPx(), 30.dp.toPx()))
            advanceEventTime(120)
            click(Offset(46.dp.toPx(), 34.dp.toPx()))
        }
        waitForIdle()
        assertEquals(1, taps, "the first tap did not read the card")
        assertEquals(1, doubles, "the second tap, in the gap, was not the first card's double-tap")
    }

    /**
     * Fitted and Separate (`DeckBands`, `GroupRows`): the gap between two groups' pieces is a gap like any other, here two
     * card-gaps wide. A tap there completes only the double-tap of the card tapped first, whichever piece it is in, and only
     * within the burst's reach (24 dp); it never acts on the card of the other piece.
     */
    @Test
    fun aTapInTheGapBetweenTwoPiecesNeverActsOnTheOtherPiece() = runComposeUiTest {
        val doubles = IntArray(2)
        val surface = TapSurface(repeats = false)
        setContent {
            Box(Modifier.size(200.dp, 100.dp)) {
                Box(Modifier.size(200.dp, 100.dp).gapTaps(surface))
                // Piece one's card, a 22 dp gap between the pieces, piece two's card.
                Box(Modifier.size(40.dp, 60.dp).surfaceTaps(surface, onTap = { }, onDoubleTap = { doubles[0]++ }))
                Box(Modifier.offset(62.dp, 0.dp).size(40.dp, 60.dp).surfaceTaps(surface, onTap = { }, onDoubleTap = { doubles[1]++ }))
            }
        }
        fun twice(first: Float, second: Float) {
            onRoot().performTouchInput {
                click(Offset(first.dp.toPx(), 30.dp.toPx()))
                advanceEventTime(120)
                click(Offset(second.dp.toPx(), 32.dp.toPx()))
                advanceEventTime(1_000)
            }
            waitForIdle()
        }
        twice(34f, 50f)
        assertEquals(listOf(1, 0), doubles.toList(), "piece one's card, then the gap: piece one's double-tap alone")
        twice(68f, 52f)
        assertEquals(listOf(1, 1), doubles.toList(), "piece two's card, then the gap: piece two's double-tap alone")
        twice(10f, 56f)
        assertEquals(listOf(1, 1), doubles.toList(), "a gap tap 46 dp from the first, past the reach: nothing")
    }

    /** A tap in a gap is nobody's, so one on a card after it is that card's first: it took the card out (B369). */
    @Test
    fun aTapOnACardAfterOneInTheGapIsASingleTap() = runComposeUiTest {
        val seen = IntArray(2)
        val surface = TapSurface(repeats = false)
        setContent {
            Box(Modifier.size(200.dp, 100.dp)) {
                Box(Modifier.size(200.dp, 100.dp).gapTaps(surface))
                Box(Modifier.size(40.dp, 60.dp).surfaceTaps(surface, onTap = { seen[0]++ }, onDoubleTap = { seen[1]++ }))
            }
        }
        onRoot().performTouchInput {
            click(Offset(46.dp.toPx(), 34.dp.toPx()))
            advanceEventTime(120)
            click(Offset(34.dp.toPx(), 30.dp.toPx()))
        }
        waitForIdle()
        assertEquals(listOf(1, 0), seen.toList(), "a tap, and no double-tap")
    }

    /** A section's gaps count with that section's taps only: a gap tap in the side deck completes no main-deck double-tap. */
    @Test
    fun aGapTapInAnotherSectionIsNothing() = runComposeUiTest {
        var doubles = 0
        val main = TapSurface(repeats = false)
        val side = TapSurface(repeats = false)
        setContent {
            Box(Modifier.size(200.dp, 160.dp)) {
                Box(Modifier.size(200.dp, 70.dp).gapTaps(main))
                Box(Modifier.size(40.dp, 60.dp).surfaceTaps(main, onTap = { }, onDoubleTap = { doubles++ }))
                Box(Modifier.offset(0.dp, 72.dp).size(200.dp, 70.dp).gapTaps(side))
            }
        }
        onRoot().performTouchInput {
            // The main deck's card near its foot, then 12 dp down into the side deck's gap.
            click(Offset(20.dp.toPx(), 58.dp.toPx()))
            advanceEventTime(120)
            click(Offset(22.dp.toPx(), 76.dp.toPx()))
        }
        waitForIdle()
        assertEquals(0, doubles, "a tap in the side deck's gap completed a main-deck card's double-tap")
    }

    @Test
    fun aMousesClicksInAGapAreNothing() = runComposeUiTest {
        var doubles = 0
        val surface = TapSurface(repeats = false)
        setContent {
            Box(Modifier.size(200.dp, 100.dp)) {
                Box(Modifier.size(200.dp, 100.dp).gapTaps(surface))
                Box(Modifier.size(40.dp, 60.dp).surfaceTaps(surface, onTap = { }, onDoubleTap = { doubles++ }))
            }
        }
        onRoot().performMouseInput {
            click(Offset(34.dp.toPx(), 30.dp.toPx()))
            advanceEventTime(120)
            click(Offset(46.dp.toPx(), 34.dp.toPx()))
        }
        waitForIdle()
        assertEquals(0, doubles, "a mouse's click in a gap made a double-click on the card")
    }
}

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

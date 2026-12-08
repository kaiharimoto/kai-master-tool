package com.kaiharimoto.neue

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.cards.NeueCard
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * A selected card stands up out of the page, a little larger than its neighbours and drawn above them; the picture grows,
 * the card's place does not. A finger's press just past its edge is the neighbour's (the tablet's drifting double-tap,
 * 2026-12-08: the second tap landed 2 px into the neighbour, on the selected card's raised hover listeners, and no card
 * heard it — `window press … spent=false` with no card's `down`).
 */
class SelectedCardHitTest {
    private class Heard { var selected = false; var neighbour = false }

    private fun pressAt(x: Float): Heard {
        val heard = Heard()
        val a = Card(CardId(1), "Starter", "Effect Monster", "effect", "")
        val b = Card(CardId(2), "Extender", "Effect Monster", "effect", "")
        val scene = ImageComposeScene(400, 300, Density(1f))
        scene.setContent {
            Row {
                // As the deck draws it: the selected card above its neighbours, its handler on the card's own place.
                Box(Modifier.size(100.dp, 146.dp).zIndex(1f)) {
                    NeueCard(
                        a,
                        Modifier.fillMaxSize().pointerInput(Unit) { awaitEachGesture { awaitFirstDown(); heard.selected = true } },
                        selected = true,
                        foil = "off",
                    )
                }
                Box(Modifier.size(100.dp, 146.dp)) {
                    NeueCard(
                        b,
                        Modifier.fillMaxSize().pointerInput(Unit) { awaitEachGesture { awaitFirstDown(); heard.neighbour = true } },
                        foil = "off",
                    )
                }
            }
        }
        var t = 0L
        fun frame() { scene.render(t * 1_000_000L) }
        // the raise has settled
        repeat(60) { t += 16; frame() }
        t += 16
        scene.sendPointerEvent(PointerEventType.Press, Offset(x, 70f), timeMillis = t, type = PointerType.Touch)
        frame()
        t += 60
        scene.sendPointerEvent(PointerEventType.Release, Offset(x, 70f), timeMillis = t, type = PointerType.Touch)
        frame()
        scene.close()
        return heard
    }

    @Test
    fun aPressJustPastASelectedCardIsTheNeighbours() {
        // 2 px past the selected card's edge: inside its 5 % raise (2.5 px a side at 100 px), outside its place.
        val heard = pressAt(102f)
        assertTrue(heard.neighbour, "the neighbour never heard a press 2 px inside it, beside a selected card")
        assertFalse(heard.selected, "the selected card took a press outside its own place")
    }

    @Test
    fun aPressOnASelectedCardIsStillItsOwn() {
        val heard = pressAt(50f)
        assertTrue(heard.selected)
        assertFalse(heard.neighbour)
    }
}

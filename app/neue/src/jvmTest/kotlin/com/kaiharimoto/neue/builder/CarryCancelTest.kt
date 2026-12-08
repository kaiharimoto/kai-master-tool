package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.MouseTarget
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/**
 * A carried card whose gesture ends without a release goes home (the loop audit after 1.2.20, `docs/PERFORMANCE.md` §2.2b).
 * The carried card's tilt (`CarryMotion`) and the deck's autoscroll ask for every frame while a card is held, so a carry left
 * in the air asks until the next carry. A card whose node leaves is sent a cancel by Compose first, and always went home; a
 * gesture restarted mid-carry (`cardPointer` is keyed) got no cancel, and on 1.2.20's code stayed in the air (this test
 * failed there).
 */
class CarryCancelTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** The card's node leaves the page mid-carry: Compose sends the gesture a cancel first, and the carry ends. */
    @Test
    fun aCarryWhoseCardLeavesGoesHome() = carry { shown, _ -> shown(false) }

    /**
     * The card's gesture is restarted mid-carry (`cardPointer` is keyed on whether it may be dragged and on its section): no
     * cancel comes, its coroutine just ends, and until the `finally` the card stayed in the air.
     */
    @Test
    fun aCarryWhoseGestureRestartsGoesHome() = carry { _, draggable -> draggable(false) }

    private fun carry(interrupt: (shown: (Boolean) -> Unit, draggable: (Boolean) -> Unit) -> Unit) = runBlocking(Dispatchers.Swing) {
        val h = TestHolders.make(scope)
        val card = Card(CardId(14558127), "Ash Blossom & Joyous Spring", "Effect Monster", "effect")
        var shown by mutableStateOf(true)
        var dragEnabled by mutableStateOf(true)
        var frame = 0L
        val scene = ImageComposeScene(300, 240, Density(1f), coroutineContext = coroutineContext) {
            Box(Modifier.fillMaxSize()) {
                if (shown) {
                    Box(
                        Modifier.size(100.dp, 140.dp)
                            .cardPointer(card, h.neue, h.drag, DeckSection.MAIN, 0, MouseTarget.DECK, Press(), onAction = { _, _ -> }, dragEnabled = dragEnabled),
                    )
                }
            }
        }
        fun frames(n: Int) = repeat(n) { scene.render(frame); frame += 16_666_667L }
        try {
            frames(2)
            val primary = PointerButtons(isPrimaryPressed = true)
            scene.sendPointerEvent(PointerEventType.Move, Offset(50f, 70f))
            scene.sendPointerEvent(PointerEventType.Press, Offset(50f, 70f), buttons = primary, button = PointerButton.Primary)
            frames(1)
            // Past the slop, before the hold: the card is carried.
            for (k in 1..6) {
                scene.sendPointerEvent(PointerEventType.Move, Offset(50f + k * 8f, 70f + k * 6f), buttons = primary)
                frames(1)
            }
            assertNotNull(h.drag.held, "the card was not picked up")
            // With the button still down, no release ever comes.
            interrupt({ shown = it }, { dragEnabled = it })
            frames(3)
            assertNull(h.drag.held, "a carry whose gesture was cancelled stayed in the air")
        } finally {
            scene.close()
        }
    }
}

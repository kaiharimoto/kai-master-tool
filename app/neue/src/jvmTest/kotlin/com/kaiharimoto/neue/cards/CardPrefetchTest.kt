package com.kaiharimoto.neue.cards

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.SubcomposeLayoutState
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Constraints
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.kit.LocalTouchFirst
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Android lazy grids yield between restartable groups. A child can run after its caller has continued. */
@OptIn(ExperimentalTestApi::class)
class CardPrefetchTest {
    @Test
    fun pausingWithinACardBeforeItsFirstMeasureIsSafe() = runComposeUiTest {
        val slots = SubcomposeLayoutState()
        setContent {
            CompositionLocalProvider(LocalTouchFirst provides true) {
                SubcomposeLayout(slots) { layout(120, 175) {} }
            }
        }
        runOnIdle {
            val card = Card(CardId(123), "Prefetched card", "Effect Monster", "effect", "")
            for ((index, style) in listOf(Foils.OFF, Foils.HOLO, Foils.HOLO).withIndex()) {
                val pending = slots.createPausedPrecomposition(index) {
                    NeueCard(card, Modifier.fillMaxSize(), selected = index == 2, foil = style)
                }
                var slices = 0
                while (!pending.isComplete && slices < 500) {
                    pending.resume { true }
                    slices++
                }
                assertTrue(pending.isComplete && slices > 1, "Expected paused composition for $style, got $slices slices")
                val slot = pending.apply()
                try {
                    assertEquals(1, slot.placeablesCount)
                    slot.premeasure(0, Constraints.fixed(120, 175))
                    assertEquals(120, slot.getSize(0).width)
                } finally {
                    slot.dispose()
                }
            }
        }
    }
}

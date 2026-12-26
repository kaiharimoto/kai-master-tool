package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.shell.FoldedBars
import com.kaiharimoto.neue.shell.windowPointer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals

/** Two fingers tapped together undo what is in sight, and a menu open as they came down is all they close (B1112). */
@OptIn(ExperimentalTestApi::class)
class TwoFingersTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    @Test
    fun aMenuTheyCloseIsAllTheyDo() = runSkikoComposeUiTest(Size(1280f, 800f), Density(1f)) {
        val h = TestHolders.make(scope)
        setContent {
            Box(
                Modifier.fillMaxSize().windowPointer(h, h.neue, h.builder, FoldedBars()).pointerInput(Unit) {
                    // A menu goes at a press beside it.
                    awaitPointerEventScope {
                        while (true) if (awaitPointerEvent().type == PointerEventType.Press) h.neue.menu = null
                    }
                },
            )
        }
        fun together() {
            onRoot().performTouchInput {
                down(0, Offset(300f, 400f))
                down(1, Offset(420f, 400f))
                advanceEventTime(60)
                up(0)
                up(1)
                advanceEventTime(1_000)
            }
            waitForIdle()
        }
        h.builder.addCard(Card(id = CardId(1), name = "Made-up Lantern", type = "Normal Monster", frameType = "normal"))
        assertEquals(1, h.builder.deck.main.size)
        h.neue.menu = MenuSpec(Offset.Zero, emptyList())
        together()
        assertEquals(1 to null, h.builder.deck.main.size to h.neue.menu, "under a menu")
        together()
        assertEquals(0, h.builder.deck.main.size, "in sight")
    }
}

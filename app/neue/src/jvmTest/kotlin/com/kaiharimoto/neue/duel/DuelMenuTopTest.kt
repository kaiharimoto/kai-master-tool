package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test

/** The menu beside a card, longer than its room, begins at its top whatever the last card's was scrolled to (B239). */
@OptIn(ExperimentalTestApi::class)
class DuelMenuTopTest {
    @Test
    fun anotherCardsMenuBeginsAtItsTop() = runDesktopComposeUiTest(900, 380) {
        val h = BareTable()
        val d = h.duel
        d.start(DuelHeader("menu", 3, listOf(SeatSetup("One", List(40) { 900000001 })), solo = true))
        val (a, b) = d.game!!.state.seats[0].hand.take(2)
        d.inspected = a
        d.verbStrip = true
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.requiredSize(900.dp, 380.dp)) { DuelPlayArea(h, d, d.shown!!, FormFactor.PHONE, phone = true) }
            }
        }
        waitForIdle()
        onNode(hasText("Summon") and hasClickAction()).assertIsDisplayed()
        onNodeWithText("Point at it").performScrollTo()
        waitForIdle()
        onNode(hasText("Summon") and hasClickAction()).assertIsNotDisplayed()
        runOnIdle { d.inspected = b }
        waitForIdle()
        onNode(hasText("Summon") and hasClickAction()).assertIsDisplayed()
    }
}

package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shootout.ShootoutPage
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.minutes
import kotlinx.coroutines.test.StandardTestDispatcher

/** B1054: every card of both hands is on an upright phone, whole, before the first answer and after it. */
class ShootoutPhoneTest {
    /** 800 by 360 and 915 by 412, less the window's own bar and its tabs. */
    @Test
    fun aSmallPhoneFoldsTheReasonsAwayAndShowsAllOfBothHands() = on(360, 688, folds = true)

    @Test
    fun aLargerPhoneIsAsItWas() = on(412, 803, folds = false)

    @OptIn(ExperimentalTestApi::class)
    private fun on(wide: Int, high: Int, folds: Boolean) = ShootoutScripts.held { h ->
        runDesktopComposeUiTest(width = wide, height = high, effectContext = StandardTestDispatcher(), testTimeout = 5.minutes) { Phone(h, this, wide, high).judges(folds) }
    }

    @OptIn(ExperimentalTestApi::class)
    private class Phone(h: NeueHolders, test: ComposeUiTest, private val wide1: Int, private val high: Int) : PageScript(h, test, PHONES) {
        override val wide get() = wide1

        private fun all(node: SemanticsNode) = Rect(node.layoutInfo.coordinates.positionInRoot(), node.size.toSize())

        fun judges(folds: Boolean) {
            h.neue.page = Page.SHOOTOUT
            val s = h.shootout
            val slot = BarSlot()
            test.setContent {
                Held(slot) {
                    Box(Modifier.requiredSize(wide.dp, high.dp)) {
                        ShootoutPage(h)
                        OverlayLayer(h.overlays)
                    }
                }
            }
            settled()
            test.runOnIdle { s.prepare("deck-0", "deck-2") }
            waits { !s.loading && s.bench != null }
            test.runOnIdle { s.start() }
            var rated = 0
            while (rated < 4) {
                waits { !s.thinking && s.proposal != null }
                val p = s.proposal
                if (s.asking != null) { test.runOnIdle { s.closeWhy(false) }; continue }
                if (p !is Proposal.Rate) { test.runOnIdle { s.prefer(true) }; continue }
                val (mine, theirs) = s.myShown(p) to s.theirShown(p)!!
                val held = listOf(mine, theirs).sumOf { it.opening.size + if (it.draw != null) 1 else 0 }
                // A card is a picture with its name on it, and in each only one is as large as the card.
                val cards = page.filter { it.picture() != null && it.size.width >= 24 && it.size.height >= 34 && it.boundsInRoot.size != Size.Zero }.map(::all).distinct()
                assertEquals(held, cards.size, "after $rated: ${words(page)}")
                val shown = page.filter { it.picture() != null }.map { it.boundsInRoot }
                cards.forEach { card -> assertTrue(card in shown && card.bottom <= high, "$card is cut") }
                val folded = words(page).any { it.startsWith("Why · ") || it == "Why" }
                assertNotEquals(folded, "Bricked" in words(page))
                assertEquals(folds, folded, "after $rated")
                if (folded) {
                    press(presses.first { own(it).first() == "Why" })
                    val rows = menu(1)
                    assertEquals(listOf("Tap the card that decided it", "Bricked", "Interrupted", "Out-resourced", "They bricked") + listOfNotNull("Note on the last hand…".takeIf { rated > 0 && h.ai.enabled }), rows)
                    settled()
                    assertEquals(listOf("bricked"), s.marks.tags)
                    assertTrue("Why · 1" in words(page))
                }
                test.runOnIdle { s.answer(Answer.entries[2]) }
                rated++
            }
            assertEquals(Shootouts.View.TRIAL, s.view)
        }

        private fun waits(there: () -> Boolean) {
            val until = System.currentTimeMillis() + 30_000
            settled()
            while (!there()) { check(System.currentTimeMillis() < until) { "still waiting on ${words(page)}" }; settled() }
        }
    }
}

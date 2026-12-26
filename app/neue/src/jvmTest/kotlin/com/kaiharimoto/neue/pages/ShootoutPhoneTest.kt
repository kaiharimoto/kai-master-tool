package com.kaiharimoto.neue.pages

import kotlin.test.assertNull
import kotlin.test.assertFalse
import com.kaiharimoto.neue.shootout.runShootout
import com.kaiharimoto.neue.kit.MenuLayer
import com.kaiharimoto.mastertool.core.shootout.bench.TrialMarks
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.input.DeskAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.click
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

    @Test
    fun aNoteHasASmallPhonesPage() = notes(360, 688, folds = true)

    @Test
    fun aNoteHasALargerPhonesPage() = notes(412, 803, folds = false)

    @OptIn(ExperimentalTestApi::class)
    private fun notes(wide: Int, high: Int, folds: Boolean) = ShootoutScripts.held { h ->
        runDesktopComposeUiTest(width = wide, height = high, effectContext = StandardTestDispatcher(), testTimeout = 5.minutes) { Phone(h, this, wide, high).notes(folds) }
    }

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

        /** A note, and Ai's question, have the page; the way to one is said; and the card that decided a hand is pressed with the menu open. */
        fun notes(folds: Boolean) {
            h.neue.page = Page.SHOOTOUT
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
            val s = h.shootout
            val slot = BarSlot()
            test.setContent {
                Held(slot) {
                    Box(Modifier.requiredSize(wide.dp, high.dp)) {
                        ShootoutPage(h)
                        MenuLayer(h.neue.menu) { h.neue.menu = null }
                    }
                }
            }
            settled()
            test.runOnIdle { s.prepare("deck-0", "deck-2") }
            waits { !s.loading && s.bench != null }
            test.runOnIdle { s.start() }
            fun next() { waits { !s.thinking && s.proposal != null }; if (s.asking != null) test.runOnIdle { s.closeWhy(false) }; settled() }
            fun says(part: String) = words(page).any { part in it }
            next()
            assertFalse(says("You answered"))
            if (folds) {
                press(presses.first { own(it).first() == "Why" })
                settled()
                val (box, card) = s.markable.values.minBy { (box, _) -> box.left }
                test.onRoot().performTouchInput { click(box.center) }
                settled()
                assertEquals(card, s.marks.decisive)
                assertNull(h.neue.menu)
            }
            test.runOnIdle { s.answer(Answer.entries[2]) }
            next()
            assertTrue(says("You answered: "), "${words(page)}")
            assertEquals(folds && s.proposal is Proposal.Rate, says("Note on the last hand is under Why."))
            // Nothing of the hand after it is asked while the note is open, and no key answers it.
            test.runOnIdle { s.teach.noteOnLast() }
            settled()
            assertTrue("A note on the hand you just answered" in words(page))
            assertTrue(says("Your hand"))
            assertFalse(says(ShootoutWords.question(false)) || says("Which would you rather"), "${words(page)}")
            assertFalse(says("Bricked") || says("Coin flip"))
            val kept = s.log!!.trials.size
            test.runOnIdle {
                listOf(DeskAction.SHOOTOUT_ANSWER_3, DeskAction.SHOOTOUT_LEFT, DeskAction.SHOOTOUT_TAG_BRICKED, DeskAction.SHOOTOUT_DECIDING).forEach { runShootout(h, it) }
                assertEquals(TrialMarks.NONE, s.marks)
                s.teach.draft = "Too slow"
                s.teach.sendNote()
            }
            next()
            assertEquals(kept, s.log!!.trials.size)
            assertTrue(says("Your note is kept with that hand."), "${words(page)}")
            // Two hands to choose from have no *Why*: the note's own way is there.
            var rounds = 0
            while (s.proposal !is Proposal.Compare && rounds++ < 40) {
                test.runOnIdle { s.answer(Answer.entries[rounds % 5]) }
                next()
            }
            assertTrue(s.proposal is Proposal.Compare, "two hands were asked about")
            assertTrue("Note on the last hand" in words(page), "${words(page)}")
        }

        private fun waits(there: () -> Boolean) {
            val until = System.currentTimeMillis() + 30_000
            settled()
            while (!there()) { check(System.currentTimeMillis() < until) { "still waiting on ${words(page)}" }; settled() }
        }
    }
}

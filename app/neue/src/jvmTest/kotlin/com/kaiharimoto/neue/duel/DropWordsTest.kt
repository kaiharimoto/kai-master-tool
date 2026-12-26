package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A direct attack as it is made: what letting go will do (B1076), and the arrow it leaves (B1077). */
@OptIn(ExperimentalTestApi::class)
class DropWordsTest {
    private class Screen(val w: Int, val h: Int, val form: FormFactor)

    /** A table with a monster of the near seat's in the middle, in its Battle Phase. */
    private fun battle(): Pair<BareTable, Int> {
        val h = BareTable()
        val d = h.duel
        d.start(DuelHeader("words", 3, List(2) { SeatSetup("Seat ${it + 1}", List(40) { 900000001 }) }))
        val mine = d.game!!.state.seats[0].hand.first()
        val put = DuelAction.Move(mine, Place.Zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK)
        assertTrue(d.act(listOf(put, DuelAction.Phase(DuelPhase.BATTLE)), 0), d.problem.orEmpty())
        return h to mine
    }

    /** B1076: read whole between the rails, clear of the card and of the finger that carries it. */
    @Test
    fun overTheirLifePointsTheWordsAreReadWhole() {
        for (at in listOf(Screen(1920, 1032, FormFactor.DESK), Screen(1280, 672, FormFactor.DESK), Screen(1280, 740, FormFactor.TABLET), Screen(411, 700, FormFactor.PHONE), Screen(360, 520, FormFactor.PHONE), Screen(914, 340, FormFactor.PHONE))) {
            runDesktopComposeUiTest(at.w, at.h) {
                val (h, mine) = battle()
                val d = h.duel
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.requiredSize(at.w.dp, at.h.dp)) { DuelPlayArea(h, d, d.shown!!, at.form, phone = at.form == FormFactor.PHONE) }
                    }
                }
                waitForIdle()
                val l = d.tableLayout!!
                fun Slot.middle() = Offset(centerX, centerY)
                val from = l.zone(Place.Zone(0, ZoneKind.MONSTER, 2))!!.middle()
                val to = l.score.getValue(1).middle()
                if (at.form == FormFactor.DESK) onRoot().performMouseInput {
                    moveTo(from)
                    press()
                    for (i in 1..8) moveTo(from + (to - from) * (i / 8f))
                } else onRoot().performTouchInput {
                    down(from)
                    for (i in 1..8) moveTo(from + (to - from) * (i / 8f))
                }
                waitForIdle()
                val words = onNodeWithText("Attack directly", useUnmergedTree = true).fetchSemanticsNode()
                val r = words.boundsInRoot
                // Held where it was picked up, by its middle.
                val card = Rect(to.x - l.card / 2f, to.y - l.cardHeight / 2f, to.x + l.card / 2f, to.y + l.cardHeight / 2f)
                val told = "${at.w} × ${at.h}: the words at $r, the card at $card"
                assertEquals(words.size.width.toFloat(), r.width, 0.5f, "cut: $told")
                assertTrue(r.left >= (l.inspector?.right ?: 0f) && r.right <= (l.log?.left ?: l.width) && r.top >= 0f && r.bottom <= l.height, "outside: $told")
                assertFalse(r.overlaps(card), "under the card $mine: $told")
                assertFalse(r.inflate(10f).contains(to), "under the finger: $told")
            }
        }
    }

    /** B1077: the arrow lies on the way to their life points until its damage is applied, and an Undo brings it back. */
    @Test
    fun theArrowGoesAsItsBattleIsApplied() = runDesktopComposeUiTest(1600, 932) {
        val (h, mine) = battle()
        val d = h.duel
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.requiredSize(1600.dp, 932.dp)) { DuelPlayArea(h, d, d.shown!!, FormFactor.DESK, phone = false) }
            }
        }
        fun way(): List<Int> {
            waitForIdle()
            val l = d.tableLayout!!
            val (from, to) = l.zone(Place.Zone(0, ZoneKind.MONSTER, 2))!! to l.score.getValue(1)
            val x = (from.centerX + (to.centerX - from.centerX) * 0.7f).toInt()
            val y = (from.centerY + (to.centerY - from.centerY) * 0.7f).toInt()
            val pixels = onRoot().captureToImage().toPixelMap()
            return (y - 30 until y + 30).flatMap { j -> (x - 30 until x + 30).map { i -> pixels[i, j].hashCode() } }
        }
        val clear = way()
        assertTrue(d.act(listOf(DuelAction.Attack(0, mine, null)), 0), d.problem.orEmpty())
        val arrow = way()
        assertTrue(arrow != clear, "the arrow is drawn")
        assertTrue(d.act(listOf(DuelAction.Lp(1, delta = -1800)), 0), d.problem.orEmpty())
        assertTrue(way() == clear, "it goes as the damage is applied")
        d.undo()
        assertTrue(way() == arrow, "taken back, it is still to come")
    }
}

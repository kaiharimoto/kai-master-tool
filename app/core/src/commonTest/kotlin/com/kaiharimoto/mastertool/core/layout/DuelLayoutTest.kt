package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DuelLayoutTest {
    private data class Case(val w: Float, val h: Float, val form: FormFactor)

    private val cases = listOf(
        Case(390f, 844f, FormFactor.PHONE),
        Case(844f, 390f, FormFactor.PHONE),
        Case(412f, 915f, FormFactor.PHONE),
        Case(1280f, 800f, FormFactor.TABLET),
        Case(800f, 1280f, FormFactor.TABLET),
        Case(1024f, 700f, FormFactor.DESK),
        Case(1366f, 720f, FormFactor.DESK),
        Case(1920f, 1032f, FormFactor.DESK),
        Case(2560f, 1392f, FormFactor.DESK),
        Case(3840f, 2112f, FormFactor.DESK),
    )

    private fun every(block: (Case, Boolean, Int, DuelLayout) -> Unit) {
        cases.forEach { c -> listOf(true, false).forEach { two -> listOf(0, 1).forEach { bottom ->
            block(c, two, bottom, DuelLayouter.solve(c.w, c.h, two, c.form, bottom))
        } } }
    }

    private fun overlaps(a: Slot, b: Slot) =
        a.left < b.right - 0.01f && b.left < a.right - 0.01f && a.top < b.bottom - 0.01f && b.top < a.bottom - 0.01f

    /** B1076: what letting go will do is read whole on every window, wherever the card held there is held by. */
    @Test
    fun theWordsOfADropAreClearOfTheCardAndTheHand() = every { c, two, bottom, l ->
        val from = l.inspector?.right ?: 0f
        val to = l.log?.left ?: l.width
        val h = 20f
        for (spot in l.spots.values + l.score.values) for (w in listOf(60f, 110f)) {
            // Over the spot, where nothing covers them.
            val alone = l.dropWords(spot, w, h, null, 0f, 0f)
            if (spot.left + w <= to && spot.top >= DuelLayouter.DROP_WORDS) assertEquals(Slot(spot.left, spot.top - DuelLayouter.DROP_WORDS, w, h), alone)
            for (gx in listOf(0.1f, 0.5f, 0.9f)) for (gy in listOf(0.1f, 0.5f, 0.9f)) {
                val held = Slot(spot.centerX - l.card * gx, spot.centerY - l.cardHeight * gy, l.card, l.cardHeight)
                val at = l.dropWords(spot, w, h, held, spot.centerX, spot.centerY)
                val told = "$c two=$two bottom=$bottom: $at for $spot, held at $held"
                assertTrue(at.left >= from && at.top >= 0f && at.right <= to + 0.01f && at.bottom <= l.height + 0.01f, "cut: $told")
                assertFalse(overlaps(at, held), "under the card: $told")
                assertFalse(at.contains(spot.centerX, spot.centerY), "under the finger: $told")
            }
        }
    }

    @Test
    fun nothingOverlapsAndEverythingIsInsideTheWindow() = every { c, two, bottom, l ->
        val all = l.spots.values + l.score.values + listOfNotNull(l.turn, l.phases, l.inspector, l.log)
        // The near hand stands a fifth of its card below the window's edge (1.0.94), the far hand a fifth above it (1.0.95);
        // everything else is inside.
        val hand = l.pile(bottom, PileKind.HAND)
        val farHand = if (two) l.pile(1 - bottom, PileKind.HAND) else null
        all.forEachIndexed { i, a ->
            val below = if (a == hand) a.height * DuelLayouter.HAND_CUT else 0f
            val above = if (a == farHand) a.height * DuelLayouter.HAND_CUT else 0f
            assertTrue(a.left >= -0.01f && a.top >= -above - 0.01f && a.right <= c.w + 0.01f && a.bottom <= c.h + below + 0.5f, "$c two=$two bottom=$bottom: $a outside")
            all.drop(i + 1).forEach { b -> assertFalse(overlaps(a, b), "$c two=$two: $a overlaps $b") }
        }
    }

    @Test
    fun theNearHandIsBiggerAndCutByTheWindowsEdgeWithoutShrinkingTheField() = every { c, two, bottom, l ->
        // kai, 1.0.94: "bigger … their bottom cut off by the edge of the screen by 20% … without affecting the field size".
        val hand = l.pile(bottom, PileKind.HAND)!!
        assertEquals(l.card * DuelLayouter.HAND_SCALE, l.handCard, 0.01f)
        assertEquals(l.handCard * DuelLayouter.CARD_RATIO, hand.height, 0.01f)
        // At most a fifth below the edge, and never over the field.
        assertTrue(hand.bottom <= c.h + hand.height * DuelLayouter.HAND_CUT + 0.01f, "$c two=$two: ${hand.bottom} vs ${c.h}")
        assertTrue(hand.top >= l.field.bottom + l.gap - 0.01f, "$c two=$two: the hand over the field")
        // What shows of it is the band the field was solved round: one field card's height.
        assertEquals(l.cardHeight, hand.height * (1f - DuelLayouter.HAND_CUT), 0.01f)
        // Their hand the same, turned round (1.0.95): bigger than their field's cards, a fifth above the top edge.
        l.pile(1 - bottom, PileKind.HAND)?.takeIf { two }?.let { far ->
            assertEquals(l.card * l.farScale * DuelLayouter.HAND_SCALE, l.farHandCard, 0.01f)
            assertEquals(l.farHandCard * DuelLayouter.CARD_RATIO, far.height, 0.01f)
            assertEquals(-far.height * DuelLayouter.HAND_CUT, far.top, 0.01f)
            assertTrue(far.bottom <= l.field.top - l.gap + 0.01f, "$c: their hand over the field")
        }
    }

    @Test
    fun theCardIsReadableAndCappedAndTheLaneIsATenth() = every { c, two, _, l ->
        assertTrue(l.fits, "$c two=$two: card ${l.card}")
        assertTrue(l.card <= DuelLayouter.capFor(c.form) + 0.01f)
        assertTrue(l.gap in 4f..14f)
        assertTrue(abs(l.gap - (l.card * 0.1f).coerceIn(4f, 14f)) < 0.01f)
    }

    @Test
    fun everyZoneAndPileHasASpot() = every { _, two, bottom, l ->
        val seats = if (two) listOf(0, 1) else listOf(bottom)
        seats.forEach { s ->
            (0 until 5).forEach { i ->
                assertNotNull(l.zone(Place.Zone(s, ZoneKind.MONSTER, i)))
                assertNotNull(l.zone(Place.Zone(s, ZoneKind.SPELL, i)))
            }
            assertNotNull(l.zone(Place.Zone(s, ZoneKind.FIELD, 0)))
            PileKind.entries.forEach { k ->
                // A folded far hand is a count by its name, not a spot.
                if (k == PileKind.HAND && l.farHandFolded && s != bottom) assertNull(l.pile(s, k))
                else assertNotNull(l.pile(s, k), "$k of $s")
            }
        }
        assertNotNull(l.zone(Place.Zone(1, ZoneKind.EMZ, 0)))
        assertNotNull(l[DuelSpot.Chain])
        if (!two) assertNull(l.zone(Place.Zone(1 - bottom, ZoneKind.MONSTER, 0)))
    }

    @Test
    fun theFarSideIsTheNearSideTurnedRound() = every { _, two, bottom, l ->
        if (!two) return@every
        val near = bottom
        val far = 1 - bottom
        (0 until 5).forEach { i ->
            val mine = l.zone(Place.Zone(near, ZoneKind.MONSTER, i))!!
            val theirs = l.zone(Place.Zone(far, ZoneKind.MONSTER, 4 - i))!!
            assertEquals(mine.centerX, theirs.centerX, 0.01f)
            assertTrue(theirs.bottom < mine.top)
        }
        // Their deck is on our left, ours on our right.
        assertTrue(l.pile(far, PileKind.DECK)!!.centerX < l.pile(near, PileKind.DECK)!!.centerX)
        // Their spells are further from the middle than their monsters.
        assertTrue(l.zone(Place.Zone(far, ZoneKind.SPELL, 2))!!.top < l.zone(Place.Zone(far, ZoneKind.MONSTER, 2))!!.top)
        // The Extra Monster Zones keep their sides as seat 0 sees them.
        val left = l.zone(Place.Zone(0, ZoneKind.EMZ, 0))!!.centerX
        val right = l.zone(Place.Zone(0, ZoneKind.EMZ, 1))!!.centerX
        if (bottom == 0) assertTrue(left < right) else assertTrue(left > right)
    }

    @Test
    fun aBigWindowGrowsTheRailsAndMarginsNotTheField() {
        val hd = DuelLayouter.solve(1920f, 1032f, true)
        val uhd = DuelLayouter.solve(3840f, 2112f, true)
        assertEquals(DuelLayouter.CAP_DESK, uhd.card, 0.01f)
        assertEquals(DuelLayouter.INSPECTOR_MAX, uhd.inspector!!.width, 0.01f)
        assertEquals(DuelLayouter.LOG_MAX, uhd.log!!.width, 0.01f)
        assertTrue(hd.inspector != null && hd.log != null)
        // The grid is centred between the rails.
        val leftRoom = uhd.field.left - uhd.inspector!!.right
        val rightRoom = uhd.log!!.left - (uhd.phases.right)
        assertEquals(leftRoom, rightRoom, 1f)
    }

    @Test
    fun narrowWindowsFoldTheRails() {
        assertTrue(DuelLayouter.solve(390f, 844f, true, FormFactor.PHONE).drawers)
        val mid = DuelLayouter.solve(1100f, 1032f, true)
        assertTrue(mid.logInInspector || mid.drawers || mid.log != null)
        val desk = DuelLayouter.solve(1920f, 1032f, true)
        assertFalse(desk.drawers)
    }

    @Test
    fun aShortWindowShrinksTheFarSideFirst() {
        // A phone lying down, under the bar and the tabs.
        val l = DuelLayouter.solve(844f, 340f, true, FormFactor.PHONE)
        assertTrue(l.farScale < 1f)
        assertTrue(l.fits)
        val roomy = DuelLayouter.solve(1920f, 1032f, true)
        assertEquals(1f, roomy.farScale)
        assertFalse(roomy.farHandFolded)
    }

    @Test
    fun theOnePlayerTableIsBiggerThanTheTwoPlayerOne() {
        val one = DuelLayouter.solve(1366f, 720f, false)
        val two = DuelLayouter.solve(1366f, 720f, true)
        assertTrue(one.card > two.card)
    }

    @Test
    fun aPointBetweenZonesStillFindsOne() {
        val l = DuelLayouter.solve(1920f, 1032f, true)
        val a = l.zone(Place.Zone(0, ZoneKind.MONSTER, 1))!!
        val between = a.right + l.gap / 3f
        assertEquals(DuelSpot.Zone(Place.Zone(0, ZoneKind.MONSTER, 1)), l.spotAt(between, a.centerY))
    }

    @Test
    fun theScoreColumnHoldsBothSeatsAndThePhasesBetween() = every { _, two, bottom, l ->
        val near = l.score.getValue(bottom)
        assertEquals(l.field.bottom, near.bottom, 0.01f)
        assertTrue(near.left > l.field.right)
        assertTrue(l.phases.top >= l.turn.bottom && l.phases.bottom <= near.top)
        if (two) {
            val far = l.score.getValue(1 - bottom)
            assertEquals(l.field.top, far.top, 0.01f)
            assertTrue(far.bottom <= l.turn.top)
        } else {
            assertNull(l.score[1 - bottom])
        }
    }

    @Test
    fun everyPhaseControlIsAFingersWidthTallAndInsideItsColumn() = every { c, two, _, l ->
        val boxes = l.phaseBoxes()
        val top = if (l.phasesCompact) l.turn.top else l.phases.top
        boxes.forEachIndexed { i, b ->
            assertTrue(b.slot.height >= DuelLayouter.PHASE_MIN - 0.01f, "$c two=$two: ${b.kind} ${b.phase} is ${b.slot.height} tall")
            assertTrue(b.slot.top >= top - 0.01f && b.slot.bottom <= l.phases.bottom + 0.01f, "$c two=$two: ${b.kind} outside the column")
            boxes.drop(i + 1).forEach { o -> assertFalse(overlaps(b.slot, o.slot), "$c two=$two: ${b.kind} overlaps ${o.kind}") }
        }
        if (l.phasesCompact) assertEquals(listOf(PhaseBox.Kind.NOW, PhaseBox.Kind.NEXT, PhaseBox.Kind.END), boxes.map { it.kind })
        else assertEquals(7, boxes.size)
    }

    @Test
    fun aPhoneLyingDownGetsOneLargeNextPhase() {
        // 915 × 412 under the phone's bar and tabs (1.0.86: each phase box was about 12 dp here).
        listOf(340f, 312f).forEach { h ->
            val l = DuelLayouter.solve(915f, h, true, FormFactor.PHONE)
            assertTrue(l.phasesCompact, "915×$h")
            val boxes = l.phaseBoxes().associateBy { it.kind }
            val next = boxes.getValue(PhaseBox.Kind.NEXT).slot
            assertTrue(boxes.values.all { it.slot.height >= DuelLayouter.PHASE_MIN - 0.01f }, "915×$h: ${boxes.values.map { it.slot.height }}")
            assertTrue(next.height >= boxes.getValue(PhaseBox.Kind.NOW).slot.height)
            // The turn is folded into the phase now: the column starts where the turn stood.
            assertEquals(l.turn.top, boxes.getValue(PhaseBox.Kind.NOW).slot.top, 0.01f)
        }
        // A desk keeps every phase a click away.
        val desk = DuelLayouter.solve(1366f, 720f, true)
        assertFalse(desk.phasesCompact)
        assertEquals(com.kaiharimoto.mastertool.core.board.DuelPhase.entries, desk.phaseBoxes().mapNotNull { it.phase })
    }

    @Test
    fun theHandsSitRightAgainstTheField() {
        val l = DuelLayouter.solve(1920f, 984f, true)
        // No seat bars between (1.0.78): a lane from the field to each hand, and the room left over shared alike either side
        // of the field, the hands on their edges (1.0.95).
        val nearGap = l.pile(l.near, PileKind.HAND)!!.top - l.field.bottom
        val farGap = l.field.top - l.pile(l.far, PileKind.HAND)!!.bottom
        assertTrue(nearGap >= l.gap - 0.01f && farGap >= l.gap - 0.01f)
        assertEquals(nearGap, farGap, 0.01f)
    }

    /** B338: the opening roll's panel lay over the card's words on a phone lying down. */
    @Test
    fun whatStandsOverTheTableStandsBetweenTheRails() {
        listOf(Triple(914f, 340f, FormFactor.PHONE), Triple(800f, 312f, FormFactor.PHONE), Triple(412f, 800f, FormFactor.PHONE), Triple(1366f, 720f, FormFactor.DESK)).forEach { (w, h, form) ->
            val l = DuelLayouter.solve(w, h, true, form)
            val (left, wide) = l.overTable(300f)
            assertTrue(left >= (l.inspector?.right ?: 0f) && left + wide <= (l.log?.left ?: l.width), "$w × $h: $left, $wide")
            assertEquals(300f, wide, 0.01f, "$w × $h has room for it")
        }
        // Where there is less room than it wants, it takes what there is.
        assertEquals(292f, DuelLayouter.solve(300f, 700f, true, FormFactor.PHONE).overTable(300f).second, 0.01f)
    }

    /** B883: on a phone lying down the log is beside the table or a tab, and there is no drawer for a button to open. */
    @Test
    fun theLogIsWhereTheLayoutPutsIt() {
        assertEquals(DuelLayout.LogPlace.TAB, DuelLayouter.solve(800f, 312f, true, FormFactor.PHONE).logPlace)
        assertEquals(DuelLayout.LogPlace.RAIL, DuelLayouter.solve(914f, 340f, true, FormFactor.PHONE).logPlace)
        assertEquals(DuelLayout.LogPlace.DRAWER, DuelLayouter.solve(412f, 800f, true, FormFactor.PHONE).logPlace)
        assertEquals(DuelLayout.LogPlace.RAIL, DuelLayouter.solve(1920f, 984f, true).logPlace)
    }

    /** B998: a phone lying down with one player's larger cards had no column for a question, and its sheet lay over the table. */
    @Test
    fun aColumnAskedForIsMadeOnTheSmallestPhoneLyingDown() {
        listOf(Triple(584f, 360f, false), Triple(584f, 360f, true), Triple(740f, 360f, false)).forEach { (w, h, two) ->
            val l = DuelLayouter.solve(w, h, two, FormFactor.PHONE, column = true)
            val room = l.inspector!!
            assertTrue(room.width >= DuelLayouter.COLUMN_MIN && room.right <= l.field.left, "$w × $h: $room")
            assertTrue(l.card >= DuelLayouter.MIN_CARD && l.field.right <= w, "$w × $h: ${l.card}")
        }
        // Upright it would leave no table.
        assertEquals(null, DuelLayouter.solve(360f, 640f, false, FormFactor.PHONE, column = true).inspector)
    }
}

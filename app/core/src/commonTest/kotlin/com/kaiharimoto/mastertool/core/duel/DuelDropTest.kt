package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.catalog
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.ok
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.uid
import com.kaiharimoto.mastertool.core.layout.CardLook
import com.kaiharimoto.mastertool.core.layout.DuelFrames
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class DuelDropTest {
    private val table = ok(DuelFixtures.bare(), DuelAction.Draw(0, 4))
    private val ash = uid(0, 0)
    private val droll = uid(0, 1)
    private val pot = uid(0, 2)
    private val zeus = uid(0, 40)
    private val m3 = Place.Zone(0, ZoneKind.MONSTER, 2)

    @Test
    fun whatTheHighlightSaysIsWhatTheDropDoes() {
        val summon = DuelDrop.intent(table, ash, DropSpot.Zone(m3), catalog)
        assertEquals("Summon to M3", summon.label)
        assertEquals(listOf(DuelAction.Move(ash, m3, CardPosition.FACE_UP_ATK, null)), summon.actions)
        val set = DuelDrop.intent(table, ash, DropSpot.Zone(m3), catalog, alt = true)
        assertEquals("Set in M3", set.label)
        assertEquals(CardPosition.FACE_DOWN_DEF, (set.actions.single() as DuelAction.Move).pos)
        val spell = DuelDrop.intent(table, pot, DropSpot.Zone(Place.Zone(0, ZoneKind.SPELL, 1)), catalog)
        assertEquals(listOf(DuelAction.Move(pot, Place.Zone(0, ZoneKind.SPELL, 1), CardPosition.FACE_UP_ATK, "activate"), DuelAction.ChainAdd(0, pot)), spell.actions)
    }

    /** kai, 2026-12-24: a Trap dragged from the hand to the Spell & Trap row is Set, as clicking it sets it. Traps alone. */
    @Test
    fun aTrapFromTheHandIsSetInTheSpellAndTrapRow() {
        val mirror = CommandFixtures.uid(0, 3)
        val s = CommandFixtures.ok(CommandFixtures.battle(), DuelAction.Move(mirror, Place.Pile(0, PileKind.HAND)))
        assertEquals(CardKind.TRAP, DuelVerbs.kindOf(s.cards.getValue(mirror), CommandFixtures.catalog))
        fun over(uid: Int, zone: Place.Zone, alt: Boolean = false, on: DuelState = s) = DuelDrop.intent(on, uid, DropSpot.Zone(zone), CommandFixtures.catalog, alt)
        val s3 = Place.Zone(0, ZoneKind.SPELL, 2)
        val set = over(mirror, s3)
        assertEquals("Set in S/T 3", set.label)
        assertEquals(listOf<DuelAction>(DuelAction.Move(mirror, s3, CardPosition.FACE_DOWN_ATK, "set")), set.actions)
        // What the verb of a right-click does there, and what Alt does.
        assertEquals(DuelVerbs.actions(s, 0, mirror, DuelVerb.DEFAULT, CommandFixtures.catalog, s3).actions, set.actions)
        assertEquals(set, over(mirror, s3, alt = true))
        // From anywhere else, and anywhere else, a Trap is as it was.
        assertEquals("Summon to M3", over(mirror, m3).label)
        val inGy = CommandFixtures.ok(s, DuelAction.Move(mirror, Place.Pile(0, PileKind.GY)))
        assertEquals("Activate in S/T 3", over(mirror, s3, on = inGy).label)
        // A Spell is as it was, and a monster only placed.
        s.seats[0].hand.filter { it != mirror }.forEach { u ->
            val monster = DuelVerbs.kindOf(s.cards.getValue(u), CommandFixtures.catalog) == CardKind.MONSTER
            assertEquals(if (monster) "Place in S/T 3" else "Activate in S/T 3", over(u, s3).label, "$u")
        }
    }

    /** Whoever carries a card they cannot see reads the same of a Trap, a Spell and a monster, wherever it is over. */
    @Test
    fun aCardItsCarrierCannotSeeIsNotToldByTheWords() {
        val mirror = CommandFixtures.uid(0, 3)
        val s = CommandFixtures.ok(CommandFixtures.battle(), DuelAction.Move(mirror, Place.Pile(0, PileKind.HAND)))
        val over = listOf(DropSpot.Chain, DropSpot.Pile(0, PileKind.EXTRA), DropSpot.Zone(Place.Zone(0, ZoneKind.MONSTER, 0)), DropSpot.Zone(m3)) +
            (1..4).map { DropSpot.Zone(Place.Zone(0, ZoneKind.SPELL, it)) }
        over.forEach { spot ->
            val said = s.seats[0].hand.map { DuelDrop.intent(s, it, spot, CommandFixtures.catalog, unseen = true).label }
            assertEquals(1, said.toSet().size, "$spot: $said")
        }
        // Nor where it was dealt: one of the Extra Deck, face-down on the field, lights that pile for whoever sees it alone.
        val zeus = CommandFixtures.uid(0, 40)
        val down = CommandFixtures.ok(s, DuelAction.Position(zeus, CardPosition.FACE_DOWN_DEF))
        val extra = DropSpot.Pile(0, PileKind.EXTRA)
        assertEquals("To the Extra Deck", DuelDrop.intent(down, zeus, extra, CommandFixtures.catalog).label)
        assertTrue(DuelDrop.intent(down, zeus, extra, CommandFixtures.catalog, unseen = true).none)
    }

    @Test
    fun aMonsterDroppedOnAMonsterGoesOnTopAndAnyOtherCardUnder() {
        // kai (1.0.87): "when I drag a monster atop another card, it should overlay on top of it instead of attaching itself".
        val s = ok(table, DuelAction.Move(zeus, m3))
        val i = DuelDrop.intent(s, ash, DropSpot.Zone(m3), catalog)
        assertTrue(i.label.startsWith("On top of"), i.label)
        assertEquals(listOf(DuelAction.Move(ash, m3, CardPosition.FACE_UP_ATK, "special", over = true)), i.actions)
        val after = DuelRules.applyAll(s, i.actions).first!!
        assertEquals(ash, after.at(m3))
        assertEquals(listOf(zeus), after.cards.getValue(ash).under)
        // A spell carried onto a monster still goes under it.
        val spell = DuelDrop.intent(s, pot, DropSpot.Zone(m3), catalog)
        assertTrue(spell.label.startsWith("Attach to"))
        assertEquals(listOf(DuelAction.Move(pot, Place.Under(zeus), how = "attach")), spell.actions)
    }

    @Test
    fun pilesTakeShiftAndAlt() {
        val bottom = DuelDrop.intent(table, ash, DropSpot.Pile(0, PileKind.DECK), catalog, shift = true)
        assertEquals(Place.Pile(0, PileKind.DECK, Place.BOTTOM), (bottom.actions.single() as DuelAction.Move).to)
        val down = DuelDrop.intent(table, ash, DropSpot.Pile(0, PileKind.BANISHED), catalog, alt = true)
        assertEquals("Banish face-down", down.label)
        // Every intent applies cleanly.
        listOf(bottom, down).forEach { assertNotNull(DuelRules.applyAll(table, it.actions).first) }
    }

    @Test
    fun reorderingTheHandCountsTheGapItLeaves() {
        val i = DuelDrop.intent(table, ash, DropSpot.Hand(0, 3), catalog)
        val s = DuelRules.applyAll(table, i.actions).first!!
        assertEquals(listOf(droll, pot, ash, uid(0, 3)), s.seats[0].hand)
        assertTrue(DuelDrop.intent(table, ash, DropSpot.Hand(0, 1), catalog).none)
    }

    @Test
    fun framesDrawTheHotSeatWithoutADecksOrder() {
        val l = DuelLayouter.solve(1920f, 1032f, true)
        val frames = DuelFrames.of(table, l, setOf(0, 1))
        assertTrue(frames.filter { it.uid in table.seats[0].hand }.all { it.look == CardLook.FACE })
        assertTrue(frames.filter { it.uid in table.seats[0].deck }.all { it.look == CardLook.BACK })
        val rivalEyes = DuelFrames.of(table, l, setOf(1))
        assertTrue(rivalEyes.filter { it.uid in table.seats[0].hand }.all { it.look == CardLook.BACK })
        // Only a pile's top card is shown, and the hit test finds the hand's card.
        assertEquals(1, frames.count { it.shown && it.uid in table.seats[0].deck })
        val first = frames.first { it.uid == ash }
        assertEquals(ash, DuelFrames.hit(frames, first.centerX, first.centerY)?.uid)
    }
}

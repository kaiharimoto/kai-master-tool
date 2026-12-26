package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * B1192: a person puts another Field Spell over their own, and the one there goes to its owner's GY, as the rules have it. The
 * app's own players and a match are refused as they were.
 */
class DuelFieldOverTest {
    private val catalog = DuelCatalog { code -> DuelCardInfo("Made-up $code", if (code == 1) CardKind.FIELD_SPELL else CardKind.SPELL) }
    private fun fz(seat: Int) = Place.Zone(seat, ZoneKind.FIELD, 0)

    /** Both seats' Field Zones taken, the first seat's hand of [code]. */
    private fun table(code: Int = 1): DuelGame {
        val g = DuelGame.start(DuelHeader("t", 7L, listOf(SeatSetup("A", List(40) { code }), SeatSetup("B", List(40) { 1 }))))
        val lay = (0..1).map { DuelAction.Move(g.state.seats[it].hand[4], fz(it), CardPosition.FACE_UP_ATK) }
        return g.act(lay, null).let { assertNull(it.problem); it.game }
    }

    /** [actions] made at once by the first seat: the new card there, the old in the GY, the other seat's as it was, one Undo. */
    private fun made(g: DuelGame, actions: List<DuelAction>, new: Int, up: Boolean, what: String) {
        val r = g.act(actions, 0)
        assertNull(r.problem, what)
        val s = r.game.state
        assertEquals(listOf(new, g.state.seats[1].field), s.seats.map { it.field }, what)
        assertEquals(up, s.cards.getValue(new).faceUp, what)
        assertEquals(g.state.seats[0].field, s.seats[0].gy.firstOrNull(), what)
        assertEquals(1, r.game.entries.drop(g.cursor).map { it.group }.distinct().size, what)
    }

    @Test
    fun aPersonPutsAFieldSpellOverTheirOwnByEveryWay() {
        val g = table()
        val new = g.state.seats[0].hand[0]
        listOf(DuelVerb.SET to false, DuelVerb.ACTIVATE to true, DuelVerb.PLACE to true, DuelVerb.DEFAULT to true).forEach { (verb, up) ->
            listOf(null, fz(0)).forEach { made(g, DuelVerbs.actions(g.state, 0, new, verb, catalog, it, over = true).actions, new, up, "$verb $it") }
        }
        listOf("e h1" to false, "a h1" to true, "place h1" to true, "e h1 fz" to false, "place h1 in fz" to true, "m h1 fz" to true, "h1 to fz" to true).forEach { (line, up) ->
            made(g, (DuelCommand.parse(line, g.state, 0, catalog) as DuelCommand.Parsed.Actions).actions, new, up, line)
        }
        listOf(false, true).forEach { alt -> made(g, DuelDrop.intent(g.state, new, DropSpot.Zone(fz(0)), catalog, alt = alt).actions, new, !alt, "dropped, alt $alt") }
        made(g, DuelDrop.intent(g.state, new, DropSpot.Chain, catalog).actions, new, true, "on the chain")
    }

    /** What a drop will do says that the old one goes, by its name while it lies face-up. */
    @Test
    fun aDropSaysThatTheOldOneGoes() {
        val g = table()
        val new = g.state.seats[0].hand[0]
        fun said(s: DuelState, spot: DropSpot, alt: Boolean = false) = DuelDrop.intent(s, new, spot, catalog, alt = alt).label
        assertEquals("Activate in the Field Zone, Made-up 1 to the GY", said(g.state, DropSpot.Zone(fz(0))))
        assertEquals("Set in the Field Zone, Made-up 1 to the GY", said(g.state, DropSpot.Zone(fz(0)), alt = true))
        assertEquals("Activate, Made-up 1 to the GY", said(g.state, DropSpot.Chain))
        val down = g.act(listOf(DuelAction.Position(g.state.seats[0].field!!, CardPosition.FACE_DOWN_ATK)), 0).game.state
        assertEquals("Set in the Field Zone, the Set card to the GY", said(down, DropSpot.Zone(fz(0)), alt = true))
        val empty = g.act(listOf(DuelVerbs.replaced(g.state, 0, fz(0))!!), 0).game.state
        assertEquals(listOf("Activate in the Field Zone", "Activate"), listOf(DropSpot.Zone(fz(0)), DropSpot.Chain).map { said(empty, it) })
    }

    @Test
    fun nothingElseGoesOverAFieldSpell() {
        val g = table()
        val new = g.state.seats[0].hand[0]
        assertTrue(DuelDrop.intent(g.state, new, DropSpot.Zone(fz(1)), catalog).none)
        assertTrue(DuelDrop.intent(g.state, new, DropSpot.Zone(fz(0)), catalog, unseen = true).none)
        val spell = table(2)
        assertTrue(DuelDrop.intent(spell.state, spell.state.seats[0].hand[0], DropSpot.Zone(fz(0)), catalog).none)
    }

    @Test
    fun theAppsPlayersAreRefusedAsTheyWere() {
        val g = table()
        val new = g.state.seats[0].hand[0]
        val plan = { over: Boolean -> ComboRunner.plan(g.state, 0, listOf("e h1"), catalog, over = over) }
        assertTrue("The Field Zone is taken" in assertNotNull(plan(false).problem))
        made(g, plan(true).steps.single().second, new, false, "Ai's own line")
        assertEquals("The Field Zone is taken", DuelVerbs.actions(g.state, 0, new, DuelVerb.SET, catalog).problem)
    }
}

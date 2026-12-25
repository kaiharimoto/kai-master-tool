package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** What an evening of any key on any card came upon (B234 to B236). */
class DuelVerbsByHandTest {
    private val catalog = DuelCatalog { code ->
        when (code) {
            MAIN -> DuelCardInfo("Pasture Pal", CardKind.MONSTER)
            PENDULUM -> DuelCardInfo("Pendulum Pal", CardKind.MONSTER, pendulum = true)
            EXTRA -> DuelCardInfo("Harbour Wyrm", CardKind.EXTRA_MONSTER)
            else -> null
        }
    }

    private fun game(): DuelGame {
        val seat = SeatSetup("One", main = List(5) { if (it == 0) PENDULUM else MAIN }, extra = listOf(EXTRA, EXTRA))
        return DuelGame.start(DuelHeader(seed = 3, seats = listOf(seat, seat)))
    }

    private fun uid(s: DuelState, code: Int) = s.cards.values.first { it.owner == 0 && it.code == code }.uid

    private fun DuelGame.with(actions: List<DuelAction>): DuelGame = act(actions, 0).also { assertEquals(null, it.problem) }.game

    @Test
    fun anExtraDeckMonsterGoesBackToTheExtraDeckAndNeverToAHandOrTheDeck() {
        val dealt = game()
        val wyrm = uid(dealt.state, EXTRA)
        val out = dealt.with(DuelVerbs.actions(dealt.state, 0, wyrm, DuelVerb.SUMMON, catalog).actions)
        val spots = listOf(DropSpot.Hand(0, 0), DropSpot.Hand(1, 0), DropSpot.Pile(0, PileKind.DECK, DeckPart.SHUFFLE), DropSpot.Pile(0, PileKind.HAND))
        val ways = listOf(DuelVerb.HAND, DuelVerb.DECK_TOP, DuelVerb.DECK_BOTTOM, DuelVerb.DECK_SHUFFLE).map { DuelVerbs.actions(out.state, 0, wyrm, it, catalog).actions } +
            spots.map { DuelDrop.intent(out.state, wyrm, it, catalog).actions }
        for (way in ways) {
            assertEquals(1, way.size, "$way")
            assertEquals(PileKind.EXTRA, (out.with(way).state.placeOf(wyrm) as Place.Pile).kind)
        }
        // Their rows would all be one: only the Extra Deck is offered, there and beneath another card.
        val under = out.with(listOf(DuelAction.Move(uid(out.state, MAIN), Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK))).let { g ->
            g.with(listOf(DuelAction.Move(wyrm, Place.Under(g.state.at(Place.Zone(0, ZoneKind.MONSTER, 0))!!))))
        }
        for (s in listOf(out.state, under.state)) {
            val rows = DuelVerbs.offered(s, 0, wyrm, catalog)
            assertTrue(DuelVerb.EXTRA in rows && rows.none { it in listOf(DuelVerb.HAND, DuelVerb.DECK_TOP, DuelVerb.DECK_BOTTOM, DuelVerb.DECK_SHUFFLE) }, "$rows")
        }
        // From the Extra Deck there is nowhere for it to go back to.
        assertFalse(DuelVerb.HAND in DuelVerbs.offered(dealt.state, 0, wyrm, catalog))
        assertNotNull(DuelVerbs.actions(dealt.state, 0, wyrm, DuelVerb.HAND, catalog).problem)
        assertTrue(DuelDrop.intent(dealt.state, wyrm, DropSpot.Hand(0, 0), catalog).none)
        // Who cannot see it is not told where it was dealt.
        assertEquals("To the hand", DuelDrop.intent(out.state, wyrm, DropSpot.Hand(0, 0), catalog, unseen = true).label)
    }

    @Test
    fun anExtraDeckMonsterAmongOthersTakesNoneOfTheirRows() {
        val dealt = game()
        val wyrm = uid(dealt.state, EXTRA)
        val pal = uid(dealt.state, MAIN)
        val out = dealt.with(DuelVerbs.actions(dealt.state, 0, wyrm, DuelVerb.SUMMON, catalog).actions).let { it.with(DuelVerbs.actions(it.state, 0, pal, DuelVerb.SUMMON, catalog).actions) }
        val rows = DuelSelection.verbs(out.state, listOf(wyrm, pal), catalog, { 0 })
        assertTrue(rows.containsAll(listOf(DuelVerb.HAND, DuelVerb.DECK_TOP, DuelVerb.DECK_BOTTOM, DuelVerb.DECK_SHUFFLE)), "$rows")
        val back = out.with(DuelSelection.actions(out.state, listOf(wyrm, pal), DuelVerb.HAND, catalog, 0).actions).state
        assertEquals(listOf(PileKind.EXTRA, PileKind.HAND), listOf(wyrm, pal).map { (back.placeOf(it) as Place.Pile).kind })
        val top = DuelSelection.actions(out.state, listOf(wyrm, pal), DuelVerb.DECK_TOP, catalog, 0)
        assertEquals(1 to listOf(wyrm), top.actions.size to top.skipped.map { it.first })
        // By themselves they are offered the Extra Deck, as one is.
        val two = dealt.state.cards.values.filter { it.owner == 0 && it.extraDeck }.map { it.uid }
        assertTrue(DuelSelection.verbs(dealt.state, two, catalog, { 0 }).none { it == DuelVerb.HAND || it == DuelVerb.DECK_TOP })
    }

    @Test
    fun aPendulumMonsterPutInItsZoneByNumberMakesNoChainLink() {
        val s = game().state
        val pal = uid(s, PENDULUM)
        val plain = DuelVerbs.actions(s, 0, pal, DuelVerb.ACTIVATE, catalog).actions
        assertEquals(1, plain.size)
        assertEquals(plain, DuelVerbs.actions(s, 0, pal, DuelVerb.ACTIVATE, catalog, Place.Zone(0, ZoneKind.SPELL, 0)).actions)
        assertEquals(plain, DuelDrop.intent(s, pal, DropSpot.Zone(Place.Zone(0, ZoneKind.SPELL, 0)), catalog).actions)
    }

    @Test
    fun aRowIsNotOfferedToAFaceDownMonsterThatRefusesIt() {
        val g = game()
        val pal = uid(g.state, MAIN)
        val set = g.with(DuelVerbs.actions(g.state, 0, pal, DuelVerb.SET, catalog).actions)
        assertFalse(DuelVerb.POSITION in DuelVerbs.offered(set.state, 0, pal, catalog))
        val up = set.with(DuelVerbs.actions(set.state, 0, pal, DuelVerb.SUMMON, catalog).actions)
        assertTrue(DuelVerb.POSITION in DuelVerbs.offered(up.state, 0, pal, catalog))
    }

    private companion object {
        const val MAIN = 9_000_001
        const val PENDULUM = 9_000_002
        const val EXTRA = 9_000_003
    }
}

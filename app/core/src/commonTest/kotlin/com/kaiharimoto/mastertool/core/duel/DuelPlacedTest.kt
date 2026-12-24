package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.CommandFixtures.battle
import com.kaiharimoto.mastertool.core.duel.CommandFixtures.catalog
import com.kaiharimoto.mastertool.core.duel.CommandFixtures.ok
import com.kaiharimoto.mastertool.core.duel.CommandFixtures.uid
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.text.DuelComplete
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * kai, 2026-12-24: a monster dropped in the Spell & Trap row "doesn't necessarily activate or start a chain", and "Monster can
 * never be in the field zone (for now)"; and a card whose face the person is not shown takes the same verbs whatever it is.
 */
class DuelPlacedTest {
    private val s = battle()
    private val s4 = Place.Zone(0, ZoneKind.SPELL, 3)
    private val fz = Place.Zone(0, ZoneKind.FIELD, 0)
    private fun kind(u: Int) = DuelVerbs.kindOf(s.cards.getValue(u), catalog)
    private val monster = s.seats[0].hand.first { kind(it) == CardKind.MONSTER }
    private val spell = s.seats[0].hand.first { kind(it) == CardKind.SPELL }

    private fun typed(line: String, on: DuelState = s) = DuelCommand.parse(line, on, 0, catalog)
    private fun h(u: Int) = "h${s.seats[0].hand.indexOf(u) + 1}"

    @Test
    fun aMonsterDroppedInTheSpellAndTrapRowIsOnlyPlaced() {
        val drop = DuelDrop.intent(s, monster, DropSpot.Zone(s4), catalog)
        assertEquals("Place in S/T 4", drop.label)
        assertEquals(listOf<DuelAction>(DuelAction.Move(monster, s4, CardPosition.FACE_UP_ATK, "place")), drop.actions)
        // The typed line and the verb make the same move.
        assertEquals(drop.actions, (typed("place ${h(monster)} s4") as DuelCommand.Parsed.Actions).actions)
        assertEquals(drop.actions, DuelVerbs.actions(s, 0, monster, DuelVerb.PLACE, catalog, s4).actions)
        assertEquals("Set in S/T 4", DuelDrop.intent(s, monster, DropSpot.Zone(s4), catalog, alt = true).label)
        // Activating it is a step of its own, and that starts the chain.
        val placed = ok(s, drop.actions.single())
        assertTrue(placed.chain.isEmpty())
        assertTrue(DuelVerb.ACTIVATE in DuelVerbs.offered(placed, 0, monster, catalog))
        val on = DuelRules.applyAll(placed, DuelVerbs.actions(placed, 0, monster, DuelVerb.ACTIVATE, catalog).actions).first!!
        assertEquals(listOf<Int?>(monster), on.chain.map { it.uid })
        // Recorded in a combo it is said as "place", and plays again as it was.
        val step = assertNotNull(ComboRecorder.command(s, drop.actions.single(), catalog))
        assertEquals(drop.actions, (DuelCommand.parse(step, s, 0, catalog, anyCopy = true) as DuelCommand.Parsed.Actions).actions, step)
    }

    @Test
    fun noMonsterGoesInTheFieldZoneByAnyWay() {
        val why = "A monster can't go in the Field Zone"
        val token = DuelRules.applyAll(s, listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 4), name = "Sheep"))).first!!
        val sheep = token.at(Place.Zone(0, ZoneKind.MONSTER, 4))!!
        listOf(s to monster, s to uid(0, 5), s to uid(0, 40), token to sheep).forEach { (on, u) ->
            assertTrue(DuelDrop.intent(on, u, DropSpot.Zone(fz), catalog).none)
            assertTrue(DuelDrop.intent(on, u, DropSpot.Zone(fz), catalog, alt = true).none)
            listOf(DuelVerb.PLACE, DuelVerb.MOVE, DuelVerb.SET, DuelVerb.SUMMON, DuelVerb.SPECIAL, DuelVerb.ACTIVATE, DuelVerb.DEFAULT).forEach { v ->
                val r = DuelVerbs.actions(on, 0, u, v, catalog, fz)
                assertTrue(r.actions.none { it is DuelAction.Move && it.to == fz }, "$v")
            }
            assertEquals(why, DuelVerbs.actions(on, 0, u, DuelVerb.MOVE, catalog, fz).problem)
        }
        listOf("place ${h(monster)} fz", "${h(monster)} to fz", "e ${h(monster)} fz", "move m1 to fz", "place ${h(monster)} in field zone").forEach {
            assertEquals(why, (typed(it) as? DuelCommand.Parsed.Problem)?.text, it)
        }
        // The line offers no such place.
        assertTrue("place ${h(monster)} f".let { DuelComplete.suggest(it, it.length, s, 0, catalog) }.none { it.insert == "fz" })
        // A Spell is as it was.
        assertFalse(DuelDrop.intent(s, spell, DropSpot.Zone(fz), catalog).none)
    }

    /** The rule stands where a move is asked for: a duel played before it, with a monster there, opens and plays on. */
    @Test
    fun aDuelPlayedBeforeTheRuleOpensAsItWas() {
        val header = DuelHeader("old", 7, listOf(SeatSetup("One", List(40) { CommandFixtures.SNAKE }), SeatSetup("Two", List(40) { CommandFixtures.SNAKE })))
        val old = DuelGame.start(header, 0L).let { g ->
            val u = g.state.seats[0].hand.first()
            g.act(listOf(DuelAction.Move(u, fz, CardPosition.FACE_UP_ATK, "place")), 0, 1L).also { assertNull(it.problem) }.game
        }
        val read = DuelGame.of(DuelCodec.decode(DuelCodec.encode(old.record("Old")))!!)
        val there = assertNotNull(read.state.at(fz))
        val out = DuelVerbs.actions(read.state, 0, there, DuelVerb.GRAVE, catalog)
        assertNull(read.act(out.actions, 0, 2L).problem)
    }

    /** A card the library does not know counts as a monster, and may be a Field Spell too new for it: it is as it was before the rules. */
    @Test
    fun aCardTheLibraryDoesNotKnowIsRefusedNothing() {
        val code = s.cards.getValue(monster).code
        val less = DuelCatalog { if (it == code) null else catalog.info(it) }
        val drop = DuelDrop.intent(s, monster, DropSpot.Zone(fz), less)
        assertEquals("Activate in the Field Zone", drop.label)
        assertTrue(drop.actions.any { it is DuelAction.Move && it.to == fz } && drop.actions.any { it is DuelAction.ChainAdd })
        assertNull(DuelVerbs.actions(s, 0, monster, DuelVerb.PLACE, less, fz).problem)
        assertTrue(DuelCommand.parse("place ${h(monster)} fz", s, 0, less) is DuelCommand.Parsed.Actions)
        val row = DuelDrop.intent(s, monster, DropSpot.Zone(s4), less)
        assertEquals("Activate in S/T 4", row.label)
        assertTrue(row.actions.any { it is DuelAction.ChainAdd })
        // Whoever carries it unseen reads it as any other card they cannot see.
        listOf(fz, s4).forEach { z ->
            assertEquals(DuelDrop.intent(s, monster, DropSpot.Zone(z), catalog, unseen = true), DuelDrop.intent(s, monster, DropSpot.Zone(z), less, unseen = true))
        }
    }

    /** Nobody sees a Deck, and its own player's keys act on its top card: by its place alone, whatever it is. */
    @Test
    fun aCardOfOnesOwnDeckIsOnesOwn() {
        val top = s.seats[0].deck.first()
        assertFalse(DuelSeats.shown(s, top, setOf(0)))
        assertTrue(DuelSeats.ownDeck(s, top, setOf(0)))
        assertFalse(DuelSeats.ownDeck(s, top, setOf(1)) || DuelSeats.ownDeck(s, monster, setOf(0)))
        s.seats[0].deck.forEach { u ->
            assertEquals(DuelVerb.HAND, DuelVerbs.default(s, 0, u, catalog))
            val mine = DuelVerbs.offeredTo(s, 0, u, catalog, null, shown = false, ownDeck = true)
            assertTrue(mine.containsAll(listOf(DuelVerb.REVEAL, DuelVerb.ATTACH, DuelVerb.HAND)))
            // Not the other's, whose card nobody at this seat turns up.
            assertTrue(DuelVerbs.offeredTo(s, 0, u, catalog, null, shown = false).none { it == DuelVerb.REVEAL || it == DuelVerb.ATTACH })
        }
    }

    @Test
    fun aCardNotShownTakesTheSameVerbsWhateverItIs() {
        val mirror = uid(0, 3)
        // Both Traps back in their hands, so that each holds more than monsters.
        val hand = ok(ok(s, DuelAction.Move(mirror, Place.Pile(0, PileKind.HAND))), DuelAction.Move(uid(1, 4), Place.Pile(1, PileKind.HAND)))
        val kinds = listOf(monster, spell, mirror)
        assertEquals(3, kinds.map { DuelVerbs.kindOf(hand.cards.getValue(it), catalog) }.toSet().size)
        assertEquals(1, kinds.map { DuelVerbs.offeredTo(hand, 0, it, catalog, null, shown = false) }.toSet().size)
        assertEquals(setOf(DuelVerb.TARGET), kinds.map { DuelVerbs.defaultTo(hand, 0, it, catalog, shown = false) }.toSet())
        assertEquals(DuelVerb.TARGET, DuelVerbs.offeredTo(hand, 0, monster, catalog, null, shown = false).first())
        // Asked of the other seat's hand in words, over the Field Zone too.
        val other = hand.seats[1].hand
        listOf("move oh%d to fz", "move oh%d to ofz", "place oh%d s4", "oh%d to s4", "oh%d to fz", "ss oh%d", "a oh%d").forEach { line ->
            val said = other.indices.map { (typed(line.replace("%d", "${it + 1}"), hand) as? DuelCommand.Parsed.Problem)?.text }.toSet()
            assertEquals(1, said.size, "$line: $said")
            assertFalse(said.single().orEmpty().contains("monster", ignoreCase = true), "$line: $said")
        }
    }

    /** One's own Deck, opened, is read card by card: its cards are shown, though nobody sees a Deck. */
    @Test
    fun aCardOfOnesOwnOpenPileIsShown() {
        val top = s.seats[0].deck.first()
        assertFalse(DuelSeats.shown(s, top, setOf(0)))
        assertTrue(DuelSeats.shown(s, top, setOf(0), 0 to PileKind.DECK))
        assertFalse(DuelSeats.shown(s, top, setOf(1), 0 to PileKind.DECK))
        assertFalse(DuelSeats.shown(s, s.seats[1].hand.first(), setOf(0), 1 to PileKind.HAND))
        assertTrue(DuelSeats.shown(s, top, emptySet()))
    }
}

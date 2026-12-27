package com.kaiharimoto.mastertool.core.duel.net

import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Opening
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A guest's own Deck laid open (B1095): they are told what is in it and never where, and take a card out of it by its name. */
class OpenDeckTest {
    private val names = mapOf(1 to "Zinc Lantern", 2 to "Amber Kite", 3 to "Moss Bell", 4 to "Coral Drum")
    private val catalog = DuelCatalog { code -> names[code]?.let { DuelCardInfo(it, CardKind.MONSTER) } }
    private val by = Provenance(by = Provenance.GUEST)

    /** Five of each of the four: a hand of five, and fifteen left in each Deck. */
    private fun table(): RoomTable {
        val deck = listOf(1, 2, 3, 4).flatMap { code -> List(5) { code } }
        return RoomTable.start(DuelHeader("t", 7L, listOf(SeatSetup("Rin", deck), SeatSetup("Sam", deck))), 0L)
    }

    /** The same table with [seat]'s Deck in the order [order] gives it. */
    private fun RoomTable.reordered(seat: Int, order: (List<Int>) -> List<Int>): RoomTable =
        copy(game = game.copy(state = game.state.let { s ->
            s.copy(seats = s.seats.mapIndexed { i, x -> if (i == seat) x.copy(deck = order(x.deck)) else x })
        }))

    private fun RoomTable.said(viewer: Viewer, open: Boolean = true, from: Int = game.cursor) =
        WireCodec.encode(update(viewer, from, catalog, open = open))

    private fun RoomTable.told(seat: Int) = assertNotNull(update(Viewer.Seat(seat), 0, catalog, open = true).deck)

    private fun name(seat: Int, told: List<Int>, code: Int) = DuelMirror.nameRef(seat, told.indexOf(code))

    private fun RoomTable.asks(seat: Int, vararg actions: DuelAction, deck: List<Int>? = told(seat)) =
        intent(seat, Wire.Intent(1, actions.toList(), deck = deck), 1L, by, catalog)

    private fun toHand(seat: Int, ref: Int) = DuelAction.Move(ref, Place.Pile(seat, PileKind.HAND))

    @Test
    fun whatIsInItIsToldByNameAndNothingOfItsOrder() {
        val t = table()
        val me = Viewer.Seat(1)
        val told = t.told(1)
        assertEquals(t.game.state.seats[1].deck.map { t.game.state.cards.getValue(it).code }.sortedBy { names.getValue(it) }, told)
        for (order in listOf<(List<Int>) -> List<Int>>({ it.reversed() }, { it.drop(3) + it.take(3) }, { it.sorted() })) {
            val other = t.reordered(1, order)
            assertEquals(t.said(me), other.said(me), "the same bytes, whatever the order")
            // And after a card was taken out of it: which copy it was is not to be read from anything sent since.
            val code = told[2]
            val (one, two) = listOf(t, other).map { it.asks(1, toHand(1, name(1, told, code))).also { m -> assertNull(m.refused) }.table }
            for (viewer in listOf(Viewer.Seat(0), me, Viewer.Watcher(publicOnly = true))) {
                assertEquals(one.said(viewer), two.said(viewer), "$viewer")
            }
            assertEquals(told.size - 1, one.told(1).size)
        }
    }

    @Test
    fun nobodyElseIsToldNorAnybodyBeforeTheRollOrAfterTheEnd() {
        val t = table()
        assertNull(t.update(Viewer.Seat(1), 0, catalog).deck, "not unless it lies open")
        assertNull(t.update(Viewer.Watcher(publicOnly = true), 0, catalog, open = true).deck)
        assertNull(t.update(Viewer.Watcher(publicOnly = false), 0, catalog, open = true).deck)
        fun at(change: (DuelState) -> DuelState) = t.copy(game = t.game.copy(state = change(t.game.state)))
        assertEquals(emptyList(), at { it.copy(opening = Opening()) }.told(1), "what is missing would tell the hand")
        assertEquals(emptyList(), at { it.copy(conceded = 0) }.told(1))
        // Nor is it to be found out by asking for a card by its name.
        val asked = at { it.copy(opening = Opening()) }.asks(1, toHand(1, DuelMirror.nameRef(1, 0)), deck = t.told(1))
        assertEquals("That card is no longer in the deck", asked.refused)
        assertEquals(asked.refused, at { it.copy(conceded = 0) }.asks(1, toHand(1, DuelMirror.nameRef(1, 0)), deck = t.told(1)).refused)
    }

    @Test
    fun aCardNamedIsTakenAndACardNotThereIsNot() {
        val gone = "That card is no longer in the deck"
        val t = table()
        val told = t.told(1)
        val code = told.first()
        val refs = List(told.count { it == code }) { DuelMirror.nameRef(1, it) }
        val all = t.asks(1, *refs.map { toHand(1, it) }.toTypedArray())
        assertNull(all.refused)
        assertEquals(0, all.table.told(1).count { it == code })
        // Gone since they were told of it, and never another in its place.
        assertEquals(gone, all.table.asks(1, toHand(1, refs[0]), deck = told).refused)
        assertEquals(gone, t.asks(1, toHand(1, DuelMirror.nameRef(1, 99))).refused)
        assertEquals(gone, t.asks(1, toHand(1, refs[0]), deck = null).refused, "nothing was told")
        assertEquals(gone, t.asks(1, toHand(1, DuelMirror.nameRef(0, 0))).refused, "not theirs")
    }

    /** Shown where it lies, a card would be sent with its place. */
    @Test
    fun aCardIsNotUsedWhereItLies() {
        val t = table()
        val ref = DuelMirror.nameRef(1, 0)
        for (a in listOf(
            DuelAction.Reveal(1, listOf(ref)), DuelAction.Target(1, null, listOf(ref)), DuelAction.Ping(1, uid = ref), DuelAction.ChainAdd(1, ref),
        )) assertEquals(DuelHost.TAKE_IT_OUT, t.asks(1, a).refused, "$a")
        assertNull(t.asks(1, toHand(1, ref), DuelAction.Reveal(1, listOf(ref))).refused, "out of it, it is a card as any other")
    }

    /** With a card named out of it, a Deck is touched nowhere else by the same message: the two would tell where the card lay. */
    @Test
    fun aMessageThatNamesACardDoesNothingElseInsideTheDeck() {
        val t = table()
        val takes = toHand(1, DuelMirror.nameRef(1, 4))
        val own = t.game.state.seats[1].hand[0]
        fun into(at: Int?) = DuelAction.Move(own, Place.Pile(1, PileKind.DECK, at))
        val gy = Place.Pile(1, PileKind.GY)
        for (other in listOf(into(5), into(1), into(99), DuelAction.Move(DuelMirror.deckRef(1, 3), gy), DuelAction.Reveal(1, listOf(DuelMirror.deckRef(1, 3))))) {
            assertEquals(DuelHost.ONE_AT_A_TIME, t.asks(1, takes, other).refused, "$other")
            assertEquals(DuelHost.ONE_AT_A_TIME, t.asks(1, other, takes).refused, "$other")
        }
        // Its top and its bottom stay what they are, whatever is taken from between.
        for (at in listOf(null, 0, -1)) for (pair in listOf(listOf(takes, into(at)), listOf(into(at), takes))) {
            val sent = listOf(t, t.reordered(1) { it.reversed() }).map { x -> x.asks(1, *pair.toTypedArray()).also { assertNull(it.refused) }.table.said(Viewer.Seat(1)) }
            assertEquals(sent[0], sent[1], "$pair")
        }
    }

    /** Numbers go by the decklist, which the guest wrote: before the roll, which of them lie in the Deck is their opening hand. */
    @Test
    fun aNumberBesideANamedCardSaysNothingOfWhereItLies() {
        val t = table()
        val told = t.told(1)
        val s = t.game.state
        val takes = toHand(1, DuelMirror.nameRef(1, 0))
        val before = t.copy(game = t.game.copy(state = s.copy(opening = Opening())))
        val own = s.cards.values.filter { it.owner == 1 }.map { it.uid }
        assertEquals(20, own.size)
        fun refusals(of: RoomTable, uids: List<Int>) = uids.flatMap { n ->
            val other = DuelAction.Move(n, Place.Pile(1, PileKind.GY))
            listOf(of.asks(1, takes, other, deck = told).refused, of.asks(1, other, takes, deck = told).refused)
        }.toSet()
        assertEquals(setOf<String?>("That card is no longer in the deck"), refusals(before, own))
        assertEquals(setOf<String?>("That card is not one you can see"), refusals(t, s.seats[1].deck), "and in the duel, as any card not theirs to see")
        // One they were shown there is known to them: that alone is said to be in the Deck.
        val top = s.seats[1].deck[0]
        val shown = t.copy(game = t.game.copy(state = s.copy(seen = s.seen + (top to setOf(1)))))
        assertEquals(setOf<String?>(DuelHost.ONE_AT_A_TIME), refusals(shown, listOf(top)))
    }

    /** A card known to lie among the others would move up when one above it is taken, and not when one below it is. */
    @Test
    fun aDeckWithACardKnownInItsMiddleIsShuffledFirst() {
        val t = table()
        fun knowing(at: Int) = t.copy(game = t.game.copy(state = t.game.state.let { s -> s.copy(seen = s.seen + (s.seats[1].deck[at] to setOf(0))) }))
        val last = t.told(1).size - 1
        fun shuffles(from: RoomTable, code: Int): Int = from.asks(1, toHand(1, name(1, from.told(1), code))).table.game.entries.drop(t.game.cursor)
            .count { it.action is DuelAction.Shuffle }
        val s = t.game.state
        val other = t.told(1).first { c -> listOf(0, 3, last).none { s.cards.getValue(s.seats[1].deck[it]).code == c } }
        assertEquals(listOf(0, 1, 0), listOf(0, 3, last).map { shuffles(knowing(it), other) })
        // The one nobody knows the place of is taken before the one somebody does.
        val top = s.seats[1].deck[0]
        val code = s.cards.getValue(top).code
        assertTrue(t.told(1).count { it == code } > 1)
        assertTrue(top in knowing(0).asks(1, toHand(1, name(1, t.told(1), code))).table.game.state.seats[1].deck)
    }

    @Test
    fun aLineTypedFindsACardInTheDeckOnceItIsTold() {
        val t = table()
        val sent = t.update(Viewer.Seat(1), 0, catalog, open = true)
        val told = assertNotNull(sent.deck)
        val header = DuelHeader(id = "remote")
        val shut = DuelMirror.game(sent.view, header)
        val open = DuelMirror.game(sent.view, header, told)
        fun read(g: DuelGame, line: String) = DuelCommand.parse(line, g.state, 1, catalog)
        val line = "add ${names.getValue(told.last())}"
        assertTrue(DuelMirror.asksOfDeck(read(shut, line), 1), "${read(shut, line)}")
        val made = read(open, line) as DuelCommand.Parsed.Actions
        assertNull(t.asks(1, *made.actions.toTypedArray()).refused)
        assertTrue(DuelMirror.asksOfDeck(made, 1), "the Deck is searched before the rest of the table")
        for (other in listOf("draw", "mill 2", "lp -500", "hand")) assertEquals(false, DuelMirror.asksOfDeck(read(shut, other), 1), other)
        // The top of it is not the first by name.
        for (top in listOf("mill 2", "look 2", "excavate 1")) assertEquals(DuelMirror.OPEN, (read(open, top) as DuelCommand.Parsed.Problem).text)
        // Told nothing, or of another Deck: backs, as many as there are.
        for (deck in listOf(null, emptyList(), told.drop(1))) assertEquals(shut.state, DuelMirror.game(sent.view, header, deck).state)
        assertEquals(shut.state.seats[1].deck.size, open.state.seats[1].deck.size)
        assertTrue(DuelRules.apply(open.state, made.actions.first(), 1) is Outcome.Ok, "and the page can show what it would do")
    }
}

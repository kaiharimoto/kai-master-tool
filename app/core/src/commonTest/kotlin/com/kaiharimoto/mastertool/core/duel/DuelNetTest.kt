package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.catalog
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.header
import com.kaiharimoto.mastertool.core.duel.net.Asked
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DuelNetTest {
    private val secret = 77L

    @Test
    fun aCodeCarriesTheTableAndSurvivesBeingReadAloud() {
        listOf(
            PairCode.Table("192.168.1.42", 47321, 513),
            PairCode.Table("10.0.0.2", 1, 65535),
            PairCode.Table("255.255.255.255", 65535, 0),
            PairCode.Table("0.0.0.0", 9, 7),
        ).forEach { t ->
            val code = PairCode.encode(t)!!
            assertEquals(15, code.length, code)
            assertEquals(t, PairCode.decode(code))
            assertEquals(t, PairCode.decode(code.lowercase().replace("-", " ").replace('1', 'l').replace('0', 'o')))
            assertEquals(t, PairCode.fromQr(PairCode.qr(code)))
        }
        assertNull(PairCode.decode("not a code"))
        assertNull(PairCode.encode(PairCode.Table("fe80::1", 1, 1)))
    }

    @Test
    fun messagesSurviveTheWire() {
        val g = DuelGame.start(header())
        val messages = listOf(
            Wire.Hello(name = "Rival", main = listOf(1, 2), secret = 5),
            Wire.Intent(3, listOf(DuelAction.Move(5, Place.Zone(1, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, "normal"), DuelAction.Draw(1))),
            DuelHost.update(g, 1, 0, secret, catalog),
            Wire.Refused(3, "No"),
            Wire.TakeBack(ask = false, yes = true),
            Wire.Bye,
        )
        messages.forEach { m -> assertEquals(m, WireCodec.decode(WireCodec.encode(m))) }
        assertNull(WireCodec.decode("{\"t\":\"nonsense\"}"))
    }

    @Test
    fun theGuestNeverHoldsWhatItCannotSee() {
        val g = DuelGame.start(header())
        val update = DuelHost.update(g, 1, 0, secret, catalog)
        val mirror = DuelMirror.state(update.view)
        // Seat 0's hand and deck arrive as backs with no passcode.
        mirror.seats[0].hand.forEach { assertEquals(0, mirror.cards.getValue(it).code) }
        mirror.seats[0].deck.forEach { assertEquals(0, mirror.cards.getValue(it).code) }
        assertTrue(mirror.seats[1].hand.all { mirror.cards.getValue(it).code != 0 })
        // The guest's log of the deal names its own draw and not the host's.
        assertTrue(update.lines.any { it.text.startsWith("Rival draws") }, update.lines.joinToString { it.text })
        val hostOnly = g.state.seats[0].hand.mapNotNull { catalog.info(g.state.cards.getValue(it).code)?.name }.filter { it != "Filler" }
        assertTrue(update.lines.none { l -> hostOnly.any { it in l.text } }, "$hostOnly in ${update.lines.joinToString { it.text }}")
    }

    @Test
    fun aTableIsDrawnWithTwoSeatsAndAsMuchOnItAsADuelHas() {
        val view = DuelView.of(DuelGame.start(header()).state, 1, secret)
        fun decks(vararg sizes: Int) = view.copy(seats = view.seats.mapIndexed { i, s -> s.copy(deck = sizes[i]) })
        listOf(view, decks(0, 0), decks(1_000, 1_000), decks(1_700, 300)).forEach { assertNull(DuelMirror.refusal(it)) }
        val card = view.seats[1].hand.first()
        val many = List(2_300) { card }
        fun seat(of: (SeatView) -> SeatView) = view.copy(seats = listOf(of(view.seats[0]), view.seats[1]))
        val piled = generateSequence(card) { it.copy(under = List(6) { _ -> it }) }.elementAt(5)
        listOf(
            decks(-1, 40), decks(1_201, 1_000), decks(Int.MAX_VALUE, Int.MAX_VALUE),
            view.copy(seats = emptyList()), view.copy(seats = view.seats.take(1)), view.copy(seats = view.seats + view.seats[0]),
            seat { it.copy(hand = many) }, seat { it.copy(extra = many) }, seat { it.copy(gy = many) }, seat { it.copy(banished = many) },
            seat { it.copy(monsters = many) }, seat { it.copy(spells = List(2_300) { null }) }, seat { it.copy(field = piled) },
            seat { it.copy(field = card.copy(counters = (1..2_300).associateBy { n -> "$n" })) },
            seat { it.copy(deck = 1, deckKnown = mapOf(0 to card, 1 to card)) }, seat { it.copy(deckKnown = mapOf(0 to piled)) },
            view.copy(emz = many), view.copy(resolved = List(2_300) { 1 }), view.copy(arrows = listOf(Arrow(0, to = List(2_300) { 1 }))),
            view.copy(chain = listOf(ChainLink(0, targets = List(2_300) { 1 }))),
        ).forEachIndexed { i, v -> assertEquals("The host sent a table that cannot be drawn.", DuelMirror.refusal(v), "$i") }
    }

    @Test
    fun theHostTurnsRefsBackIntoCardsAndRefusesWhatWasNeverShown() {
        var g = DuelGame.start(header())
        val hostHand = g.state.seats[0].hand
        // Seat 0 sets a card; the guest destroys it by its veil.
        g = g.act(DuelAction.Move(hostHand[0], Place.Zone(0, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, "set"), 0).game
        val view = DuelHost.update(g, 1, 0, secret, catalog).view
        val veil = view.seats[0].spells[0]!!.ref
        assertTrue(veil < 0)
        val (resolved, why) = DuelHost.resolve(g.state, 1, secret, listOf(DuelAction.Move(veil, Place.Pile(1, PileKind.GY))))
        assertNull(why)
        assertEquals(hostHand[0], (resolved!!.single() as DuelAction.Move).uid)
        // A uid of a card in the host's hand is refused: the guest was never shown it.
        val (_, refused) = DuelHost.resolve(g.state, 1, secret, listOf(DuelAction.Move(hostHand[1], Place.Pile(0, PileKind.GY))))
        assertNotNull(refused)
        // The guest's own deck by place: its top card to the GY.
        val (mill, _) = DuelHost.resolve(g.state, 1, secret, listOf(DuelAction.Move(DuelMirror.deckRef(1, 0), Place.Pile(1, PileKind.GY))))
        assertEquals(g.state.seats[1].deck[0], (mill!!.single() as DuelAction.Move).uid)
        // What a guest says is always its own seat's.
        val (said, _) = DuelHost.resolve(g.state, 1, secret, listOf(DuelAction.Chat(0, "I am the host")))
        assertEquals(1, (said!!.single() as DuelAction.Chat).seat)
    }

    @Test
    fun aResponseWindowHoldsTheOpenerUntilTheOtherPlayerAnswers() {
        var g = DuelGame.start(header())
        val windows = mapOf(0 to Windows.ACTIVATIONS, 1 to Windows.ACTIVATIONS)
        val card = g.state.seats[0].hand[0]
        g = DuelHost.act(g, 0, listOf(DuelAction.ChainAdd(0, card)), windows).game
        assertEquals(1, g.state.window?.responder)
        // The opener's next move waits…
        val held = DuelHost.act(g, 0, listOf(DuelAction.Draw(0)), windows)
        assertFalse(held.ok)
        // …talk does not…
        assertTrue(DuelHost.act(g, 0, listOf(DuelAction.Chat(0, "ok?")), windows).ok)
        // …Esc's force does, and so does the other player passing.
        assertTrue(DuelHost.act(g, 0, listOf(DuelAction.Draw(0)), windows, force = true).ok)
        g = DuelHost.act(g, 1, listOf(DuelAction.Answer(1, respond = false)), windows).game
        assertNull(g.state.window)
        assertTrue(DuelHost.act(g, 0, listOf(DuelAction.Draw(0)), windows).ok)
        // A summon opens nothing for a player who asked only for activations; everything for "always".
        val summon = listOf(DuelAction.Move(1, Place.Zone(0, ZoneKind.MONSTER, 0), how = "normal"))
        assertFalse(Windows.opens(summon, Windows.ACTIVATIONS))
        assertTrue(Windows.opens(summon, Windows.SUMMONS))
        assertFalse(Windows.opens(listOf(DuelAction.Chat(0, "hi")), Windows.ALWAYS))
    }

    /** B1258: with every move waiting, an answer is no move: a Pass asks nobody again, and whoever responds may go on to. */
    @Test
    fun anAnswerAsksNobodyAgain() {
        val every = mapOf(0 to Windows.ALWAYS, 1 to Windows.ALWAYS)
        val begun = DuelGame.start(header())
        val asked = DuelHost.act(begun, 0, listOf(DuelAction.Draw(0)), every).game
        assertEquals(1, asked.state.window?.responder)
        // Whoever holds a window passes, as one that passes by itself does.
        var g = asked
        var passes = 0
        while (passes < 20) {
            val holds = g.state.window?.responder ?: break
            g = DuelHost.act(g, holds, listOf(DuelAction.Answer(holds, respond = false)), every).game
            passes++
        }
        assertEquals(1, passes, "one Pass and it is over")
        // Who presses Respond makes their move, without waiting for the player they respond to.
        val responds = DuelHost.act(asked, 1, listOf(DuelAction.Answer(1, respond = true)), every).game
        assertNull(responds.state.window)
        val made = DuelHost.act(responds, 1, listOf(DuelAction.ChainAdd(1, begun.state.seats[1].hand[0])), every)
        assertTrue(made.ok, made.problem)
        assertEquals(0, made.game.state.window?.responder, "and that is a move, which is asked about")
        assertFalse(Windows.opens(listOf(DuelAction.Answer(1, true), DuelAction.Chat(1, "hm")), Windows.ALWAYS))
        assertTrue(Windows.opens(listOf(DuelAction.Answer(1, true), DuelAction.Draw(1)), Windows.ALWAYS))
    }

    /** The dice and who goes first are no moves of the duel: whoever has every move wait is asked nothing before it begins. */
    @Test
    fun theOpeningWaitsForNobody() {
        assertFalse(Windows.opens(listOf(DuelAction.OpeningRoll(0)), Windows.ALWAYS))
        assertFalse(Windows.opens(listOf(DuelAction.GoFirst(0, first = true)), Windows.ALWAYS))
        assertTrue(Windows.opens(listOf(DuelAction.GoFirst(0, first = true), DuelAction.Draw(0)), Windows.ALWAYS))
    }

    /** Over a slow line a Pass answers only a window its player saw, and a link goes once when both resolve it. */
    @Test
    fun aMoveMadeForATableThatMovedOnIsNotMadeAtThisOne() {
        val windows = mapOf(0 to Windows.ACTIVATIONS, 1 to Windows.ACTIVATIONS)
        fun DuelGame.does(seat: Int, a: DuelAction, force: Boolean = false) = DuelHost.act(this, seat, listOf(a), windows, force).also { assertTrue(it.ok, it.problem) }.game
        val one = DuelGame.start(header()).let { g -> g.does(0, DuelAction.ChainAdd(0, g.state.seats[0].hand[0])) }
        val pass = listOf(DuelAction.Answer(1, false))
        assertNull(DuelHost.late(one, 1, pass, one.cursor))
        val two = one.does(0, DuelAction.ChainAdd(0, one.state.seats[0].hand[1]), force = true)
        assertEquals(DuelHost.MOVED_ON, DuelHost.late(two, 1, pass, one.cursor))
        assertNull(DuelHost.late(two, 1, pass, two.cursor))
        // An app that does not say is asked nothing more than before.
        assertNull(DuelHost.late(two, 1, pass, null))
        // Nor one that has closed: they answered it, and a Pass pressed as well comes after.
        val answered = one.does(1, DuelAction.Answer(1, true))
        assertEquals(DuelHost.MOVED_ON, DuelHost.late(answered, 1, pass, one.cursor))
        val resolved = two.does(0, DuelAction.ChainResolve, force = true)
        assertEquals(DuelHost.MOVED_ON, DuelHost.late(resolved, 1, listOf(DuelAction.ChainResolve), two.cursor))
        // Words between change no chain.
        val said = resolved.does(0, DuelAction.Chat(0, "a word"))
        assertNull(DuelHost.late(said, 1, listOf(DuelAction.ChainResolve), resolved.cursor))
        assertNull(DuelHost.late(said, 1, listOf(DuelAction.Draw(1)), one.cursor), "a draw is a draw whenever it comes")
    }

    /** What is pressed again over a slow line is done once, whatever was pressed between: a move, an answer, the asking for a move back. */
    @Test
    fun whatIsAskedAgainAfterSomethingElseIsStillOnItsWay() {
        fun table(heard: Int?) = DuelHost.update(DuelGame.start(header()), 1, 0, secret, catalog).copy(heard = heard)
        val asked = Asked()
        fun ask(a: DuelAction) = asked.intent(listOf(a), force = false) != null
        asked.hears(table(0))
        assertTrue(ask(DuelAction.Draw(1)))
        assertTrue(ask(DuelAction.Phase(DuelPhase.STANDBY)))
        assertFalse(ask(DuelAction.Draw(1)))
        assertTrue(ask(DuelAction.Chat(1, "it is slow")))
        assertFalse(ask(DuelAction.Draw(1)))
        asked.hears(table(1))
        assertTrue(ask(DuelAction.Draw(1)), "that one was made")
        assertTrue(ask(DuelAction.Answer(1, true)))
        assertFalse(ask(DuelAction.Answer(1, false)), "answered already")
        assertTrue(asked.takesBack())
        assertFalse(asked.takesBack())
        asked.hears(Wire.Refused(0, "They would rather you did not"))
        assertTrue(asked.takesBack())
        // Given back, and another move made: the log is as long as it was, and it is another table.
        val at = table(3)
        for (cursor in listOf(at.cursor - 1, at.cursor)) asked.hears(at.copy(cursor = cursor))
        assertTrue(asked.takesBack())
        assertFalse(asked.takesBack())
    }

    /** A move refused is answered, whatever table is sent after it: the same may be asked again. */
    @Test
    fun aMoveThatWasRefusedMayBeAskedAgain() {
        val draw = listOf(DuelAction.Draw(1))
        fun table(heard: Int?) = DuelHost.update(DuelGame.start(header()), 1, 0, secret, catalog).copy(heard = heard)
        val asked = Asked()
        asked.hears(table(0))
        assertNotNull(asked.intent(draw, force = false))
        assertNull(asked.intent(draw, force = false), "it is on its way")
        asked.hears(Wire.Refused(1, "A moment: Ai is moving"))
        asked.hears(table(0))
        assertEquals(2, asked.intent(draw, force = false)?.seq)
        // A host that does not say what it heard is asked as often as the key is pressed.
        asked.hears(table(null))
        assertNotNull(asked.intent(draw, force = false))
        assertNotNull(asked.intent(draw, force = false))
    }

    /** What a guest asks of a card of its own Deck that the table would refuse stays as it was asked, whatever the card is. */
    @Test
    fun aCardOfOnesDeckIsPutWhereItBelongsOnlyWhereTheMoveWouldStand() {
        val taken = Place.Zone(0, ZoneKind.MONSTER, 2)
        val s = DuelFixtures.ok(DuelFixtures.bare(), DuelAction.Move(DuelFixtures.uid(0, 9), taken, CardPosition.FACE_DOWN_DEF, "set"))
        val deck = s.seats[0].deck.groupBy { DuelVerbs.kindOf(s.cards.getValue(it), catalog) == CardKind.MONSTER }
        for (uid in listOf(deck.getValue(true).first(), deck.getValue(false).first())) {
            for (to in listOf(taken, taken.copy(index = 9))) {
                val asked = listOf(DuelAction.Move(uid, to, CardPosition.FACE_DOWN_DEF, "set"))
                assertEquals(asked, DuelHost.settle(s, 0, asked, catalog))
            }
        }
        val free = listOf(DuelAction.Move(deck.getValue(false).first(), taken.copy(index = 3), CardPosition.FACE_DOWN_DEF, "set"))
        val put = DuelHost.settle(s, 0, free, catalog).single() as DuelAction.Move
        assertEquals(ZoneKind.SPELL, (put.to as Place.Zone).kind)
    }
}

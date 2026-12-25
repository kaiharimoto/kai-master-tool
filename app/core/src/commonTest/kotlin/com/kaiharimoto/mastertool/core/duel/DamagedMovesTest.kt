package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand.Parsed
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** A damaged move, a damaged table and a number past an Int are refused in words, never a crash. */
class DamagedMovesTest {
    private val s = DuelFixtures.bare()
    private fun zone(seat: Int, i: Int = 0, kind: ZoneKind = ZoneKind.MONSTER) = Place.Zone(seat, kind, i)

    @Test
    fun aTokenGoesOnlyToAZoneOfASeatThatIsThere() {
        for (seat in listOf(-1, 2, 7)) for (kind in listOf(ZoneKind.MONSTER, ZoneKind.SPELL, ZoneKind.EMZ)) {
            assertEquals("No such zone", DuelFixtures.refused(s, DuelAction.Token(0, zone(seat, 1, kind))))
        }
    }

    @Test
    fun aTokensNumberLeavesRoomForTheNext() {
        for (uid in listOf(Int.MAX_VALUE, Int.MAX_VALUE - 1)) {
            assertEquals("No token has that number", DuelFixtures.refused(s, DuelAction.Token(0, zone(0), uid = uid)))
        }
        // One struck out of the log counts for nothing: the next token is numbered as it would have been.
        val g = DuelGame.of(DuelRecord(DuelFixtures.header(), listOf(DuelEntry(0, seat = 0, action = DuelAction.Token(0, zone(0), uid = Int.MAX_VALUE - 1)))))
        val one = g.act(DuelAction.Token(0, zone(0)), 0)
        val two = one.game.act(DuelAction.Token(0, zone(0, 1)), 0)
        assertTrue(one.ok && two.ok, "${one.problem} ${two.problem}")
        assertEquals(DuelState.TOKEN_UIDS + 1, two.game.state.seats[0].monsters[1])
    }

    @Test
    fun aLocksNumberLeavesRoomForTheNext() {
        for (id in listOf(Int.MAX_VALUE, Int.MAX_VALUE - 1)) {
            assertEquals("No lock has that number", DuelFixtures.refused(s, DuelAction.Lock(0, "x", id = id)))
        }
        val g = DuelGame.of(DuelRecord(DuelFixtures.header(), listOf(DuelEntry(0, seat = 0, action = DuelAction.Lock(0, "x", id = Int.MAX_VALUE - 1)))))
        assertEquals(1, g.act(DuelAction.Lock(0, "y"), 0).game.state.locks.single().id)
    }

    @Test
    fun aGuestsTokenAndLockAreNumberedByTheHost() {
        val (out, why) = DuelHost.resolve(s, 1, 7L, listOf(DuelAction.Token(1, zone(1), uid = 5), DuelAction.Lock(1, "x", id = 9)))
        assertEquals(null, why)
        assertEquals(null, (out!![0] as DuelAction.Token).uid)
        assertEquals(null, (out[1] as DuelAction.Lock).id)
    }

    /** Starting tables no rule makes: a duel that begins from one is read as if it named none. */
    @Test
    fun aStartingTableTheRulesCouldNotHaveMadeIsNotPlayedFrom() {
        fun DuelState.with(uid: Int, f: (CardInst) -> CardInst) = copy(cards = cards + (uid to f(cards.getValue(uid))))
        fun DuelState.seat0(f: (SeatState) -> SeatState) = copy(seats = seats.mapIndexed { i, x -> if (i == 0) f(x) else x })
        val onField = DuelFixtures.ok(s, DuelAction.Move(1, zone(0)))
        val under = DuelFixtures.ok(onField, DuelAction.Move(2, Place.Under(1)))
        assertTrue(DuelSetup.sound(s) && DuelSetup.sound(onField) && DuelSetup.sound(under))
        val broken = mapOf(
            "its own material" to onField.with(1) { it.copy(under = listOf(1)) },
            "materials in a ring" to onField.seat0 { it.copy(deck = it.deck - 2) }.with(1) { it.copy(under = listOf(2)) }.with(2) { it.copy(under = listOf(1)) },
            "no owner" to s.with(1) { it.copy(owner = 5) },
            "no controller" to s.with(1) { it.copy(controller = -1) },
            "a place with no card" to s.seat0 { it.copy(deck = it.deck + 77) },
            "a material with no card" to onField.with(1) { it.copy(under = listOf(77)) },
            "a card in two places" to s.seat0 { it.copy(gy = listOf(1)) },
            "a card under another's number" to s.copy(cards = s.cards + (1 to s.cards.getValue(2))),
            "one seat" to s.copy(seats = s.seats.take(1)),
            "a seat with four zones" to s.seat0 { it.copy(monsters = it.monsters.drop(1)) },
            "one Extra Monster Zone" to s.copy(emz = listOf(null)),
            "a turn of no seat" to s.copy(active = 4),
            "no number left" to s.copy(nextUid = Int.MAX_VALUE),
            "no lock left" to s.copy(lastLock = Int.MAX_VALUE),
        )
        broken.forEach { (name, table) ->
            assertFalse(DuelSetup.sound(table), name)
            assertEquals(DuelSetup.initial(DuelFixtures.header()), DuelSetup.initial(DuelFixtures.header().copy(start = table)), name)
            // Folded, seen and played on: nothing throws.
            val g = DuelGame.of(DuelRecord(DuelFixtures.header().copy(start = table), listOf(DuelEntry(0, seat = 0, action = DuelAction.Move(1, Place.Pile(0, PileKind.GY))))))
            for (viewer in listOf(null, 0, 1)) DuelView.of(g.state, viewer)
        }
        assertEquals(under, DuelSetup.initial(DuelFixtures.header().copy(start = under)))
    }

    @Test
    fun aNumberPastAnIntIsRefusedInWords() {
        val t = DuelFixtures.ok(DuelFixtures.ok(s, DuelAction.Move(1, zone(0))), DuelAction.ChainAdd(0, 1))
        val big = "99999999999"
        fun said(line: String) = assertIs<Parsed.Problem>(DuelCommand.parse(line, t, 0, DuelFixtures.catalog), line).text
        assertEquals("There are not that many Chain Links", said("negate l$big"))
        assertEquals("There are not that many Chain Links", said("negate cl$big"))
        assertEquals("That is too many counters", said("counter m1 +$big"))
        assertEquals("That is too many counters", said("counter m1 -$big"))
        assertEquals("No card #$big you can see", said("send #$big"))
        for (line in listOf("l$big", "lp $big", "lp +$big", "token $big atk $big", "draw $big", "mill $big", "unlock $big", "m$big", "attack $big", "g gy$big", "random $big oh to gy", "resolve $big", "detach $big")) {
            DuelCommand.parse(line, t, 0, DuelFixtures.catalog)
            DuelCommand.preview(line, t, 0, DuelFixtures.catalog)
        }
    }
}

package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.header
import com.kaiharimoto.mastertool.core.duel.net.NetReplay
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The red team's R8: a networked duel is two people's while it goes on — the host's record holds the guest's hidden cards
 * and choices — so it is neither kept as a replay nor reviewed until it has ended. A table on one screen always may.
 */
class NetReplayTest {
    @Test
    fun aNetworkedDuelStillGoingIsNeitherKeptNorReviewed() {
        val live = DuelGame.start(header())
        assertEquals(NetReplay.REFUSED, NetReplay.keepRefusal(networked = true, live = live.state))
        assertEquals(NetReplay.REFUSED, NetReplay.reviewRefusal(networked = true, live = live, record = live.header))
    }

    @Test
    fun anEndedOrUnnetworkedDuelMayBe() {
        val live = DuelGame.start(header())
        assertNull(NetReplay.keepRefusal(networked = false, live = live.state), "a table on one screen")
        val conceded = live.state.copy(conceded = 1)
        assertNull(NetReplay.keepRefusal(networked = true, live = conceded), "conceded: the duel has ended")
        val down = live.state.copy(seats = live.state.seats.mapIndexed { i, s -> if (i == 0) s.copy(lp = 0) else s })
        assertNull(NetReplay.keepRefusal(networked = true, live = down), "at 0 LP: the duel has ended")
        assertNull(NetReplay.keepRefusal(networked = true, live = null), "no duel in play")
        // A replay of another duel is reviewed, whatever the networked one does.
        val other = header(seed = 7L).copy(id = "another")
        assertNull(NetReplay.reviewRefusal(networked = true, live = live, record = other))
        assertNull(NetReplay.reviewRefusal(networked = true, live = live.copy(state = conceded), record = live.header))
    }

    @Test
    fun aDuelSaysForItselfThatItWasPlayedOverANetwork() {
        val live = DuelGame.start(header())
        assertFalse(NetReplay.networked(live), "a table on one screen")
        // By its name, before anyone has moved.
        assertTrue(NetReplay.networked(live.copy(header = live.header.copy(id = NetReplay.id(1_790_000_000_000L)))))
        for (id in listOf("d1790000000000", "n1", "new", "lounge-1790000000000", "")) {
            assertFalse(NetReplay.networked(live.copy(header = live.header.copy(id = id))), id)
        }
        // And by who made its moves, whatever it is called.
        val moved = live.act(DuelAction.Lp(0, delta = -100), 0, by = Provenance(by = Provenance.PERSON, net = true)).game
        assertTrue(NetReplay.networked(moved))
        val here = live.act(DuelAction.Lp(0, delta = -100), 0, by = Provenance(by = Provenance.PERSON)).game
        assertFalse(NetReplay.networked(here))
        // Read back from its file it says the same.
        assertTrue(NetReplay.networked(DuelGame.of(DuelCodec.decode(DuelCodec.encode(moved.record()))!!)))
    }

    /** A duel that another takes the place of is kept once it was played (B172). */
    @Test
    fun aDuelThatWasPlayedIsKeptAsItIsLeft() {
        val dealt = DuelGame.start(header())
        val opened = dealt.act(DuelAction.Phase(DuelPhase.MAIN1), 0).game.act(DuelAction.Chat(0, "Good luck"), 0).game
        for (g in listOf(dealt, opened)) assertFalse(NetReplay.keepsLeft(g))
        val played = opened.act(DuelAction.Lp(0, delta = -100), 0).game
        assertTrue(NetReplay.keepsLeft(played))
        assertFalse(NetReplay.keepsLeft(played.undo()), "taken back")
        assertFalse(NetReplay.keepsLeft(played, from = played.cursor), "a what-if nobody has played on from")
        val theirs = played.copy(header = played.header.copy(id = NetReplay.id(1_790_000_000_000L)))
        assertFalse(NetReplay.keepsLeft(theirs), "two people's, still going")
        assertTrue(NetReplay.keepsLeft(theirs.act(DuelAction.Lp(0, delta = -100_000), 0).game), "ended")
    }
}

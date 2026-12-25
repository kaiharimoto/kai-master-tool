package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelFixtures.catalog
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.voice.DuelAloud
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** *Say the moves aloud* reads the other player's moves (B617): theirs alone, through the person's eyes, the last few of a run. */
class DuelAloudTest {
    private fun DuelGame.by(who: String, action: DuelAction): DuelGame =
        act(listOf(action), 1, by = Provenance(who, aiSeat = 1)).also { assertEquals(null, it.problem) }.game

    @Test
    fun onlyTheOtherPlayersMovesAndNeverAHiddenCard() {
        val g0 = DuelGame.of(DuelRecord(DuelFixtures.header())).by(Provenance.TABLE, DuelAction.Draw(0, 1)).by(Provenance.TABLE, DuelAction.Draw(1, 1))
        val card = g0.state.seat(1).hand.single()
        val set = DuelAction.Move(card, Place.Zone(1, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, how = "set")
        val g = g0.by(Provenance.AI, set).by(Provenance.AI, DuelAction.Chat(1, "Well played")).by(Provenance.PERSON, DuelAction.Lp(1, delta = -500)).by(Provenance.GUEST, DuelAction.Lp(1, delta = -700))
        val said = DuelAloud.moves(g, 0, 0, catalog)
        assertEquals(2, said.size, "$said")
        assertTrue("Filler" !in said[0] && "sets a card" in said[0], said[0])
        assertTrue("700" in said[1], said[1])
        assertEquals(1, DuelAloud.moves(g, g.cursor - 1, 0, catalog).size, "from where it was told")
        assertEquals(emptyList(), DuelAloud.moves(g, g.cursor + 9, 0, catalog))
    }

    @Test
    fun aGuestIsReadWhatItWasSent() {
        val lines = listOf(Line(3, "Before.", 0), Line(4, "Host summons a lantern.", 0), Line(5, "Mine.", 1), Line(6, "Hello", 0, chat = true), Line(7, "The table's."))
        assertEquals(listOf("Host summons a lantern."), DuelAloud.sent(lines, 4, 1))
    }

    @Test
    fun aRunIsShortenedToItsLastFew() {
        assertEquals("", DuelAloud.words(emptyList()))
        assertEquals("One. Two.", DuelAloud.words(listOf("One.", "Two")))
        assertEquals("One move before. B. C. D.", DuelAloud.words(listOf("A", "B", "C", "D")))
        assertEquals("2 moves before. C. D. E.", DuelAloud.words(listOf("A", "B", "C", "D", "E")))
    }
}

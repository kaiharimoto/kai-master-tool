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
        assertTrue("Filler" !in said[0].text && "sets a card" in said[0].text, said[0].text)
        assertTrue("700" in said[1].text, said[1].text)
        assertEquals(1, DuelAloud.moves(g, g.cursor - 1, 0, catalog).size, "from where it was told")
        assertEquals(emptyList(), DuelAloud.moves(g, g.cursor + 9, 0, catalog))
    }

    @Test
    fun aGuestIsReadWhatItWasSent() {
        val lines = listOf(Line(3, "Before.", 0), Line(4, "Host targets Paper Lantern.", 0), Line(5, "Mine.", 1), Line(6, "Hello", 0, chat = true), Line(7, "The table's."))
        val said = DuelAloud.sent(lines, 4, 1).map { it.text }
        assertEquals(listOf("Host targets Paper Lantern."), said)
        assertEquals("Host targets a card.", DuelAloud.Names(setOf("Paper", "Paper Lantern")).open(said[0]), "its own face-down card")
        val whole = DuelAloud.Names(setOf("Paper Lantern"), setOf("Paper Lantern Keeper"))
        assertEquals(
            "Host summons Paper Lantern Keeper, then points at a card.",
            whole.open("Host summons Paper Lantern Keeper, then points at Paper Lantern."),
        )
        assertEquals("a card, a card", (whole + DuelAloud.Names(setOf("Kite"))).open("Kite, Paper Lantern"), "what lay hidden before the move too")
    }

    /** What the host's own face-down card is called is theirs to see, and the friend in the room hears it. */
    @Test
    fun atATableOfTwoOnlyWhatBothMaySeeIsNamed() {
        val g0 = DuelGame.of(DuelRecord(DuelFixtures.header())).by(Provenance.TABLE, DuelAction.Draw(0, 1))
        val card = g0.state.seat(0).hand.single()
        val name = catalog.info(g0.state.cards.getValue(card).code)!!.name
        assertEquals(setOf(name), DuelAloud.names(g0.state, 0, catalog).hidden, "in the hand")
        val g = g0.by(Provenance.PERSON, DuelAction.Move(card, Place.Zone(0, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, how = "set"))
            .by(Provenance.GUEST, DuelAction.Target(1, to = listOf(card)))
        fun said(heard: Boolean) = DuelAloud.moves(g, 0, 0, catalog, heard = heard).last().text
        assertTrue(name in said(false), said(false))
        assertTrue(name !in said(true) && "target" in said(true), said(true))
        assertEquals(setOf(name), DuelAloud.names(g.state, 0, catalog).hidden, "on the field")
        // Taken back and made again it is not new; another in its place is.
        val known = HashMap<Int, Line>()
        fun fresh(of: DuelGame) = DuelAloud.fresh(DuelAloud.moves(of, 0, 0, catalog, heard = true), known).size
        assertEquals(1, fresh(g))
        val back = g.undo()!!
        assertEquals(0, fresh(back.redo()!!))
        assertEquals(1, fresh(back.by(Provenance.GUEST, DuelAction.Lp(1, delta = -300))))
    }

    @Test
    fun aRunIsShortenedToItsLastFew() {
        assertEquals("", DuelAloud.words(emptyList()))
        assertEquals("One. Two.", DuelAloud.words(listOf("One.", "Two")))
        assertEquals("One move before. B. C. D.", DuelAloud.words(listOf("A", "B", "C", "D")))
        assertEquals("2 moves before. C. D. E.", DuelAloud.words(listOf("A", "B", "C", "D", "E")))
    }
}

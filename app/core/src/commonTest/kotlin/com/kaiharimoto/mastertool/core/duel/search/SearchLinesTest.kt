package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Side
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The search reading its seat's playbook (wave 1, 2026-11), as a player: what a seat is handed ([Seen.lines], its own lines
 * its turn's hand can start), that hidden stays hidden with them, and that a match table hands each seat its own and no other.
 * The player that reads them ([SearchPlayer.lines]) is off everywhere until a gate that can measure it says otherwise.
 */
class SearchLinesTest {
    private val kit = GoldfishFixtures.kit(GoldfishFixtures.trust(FxRef.book.cards.mapNotNull { FxRef.book.script(it) }))

    /** [m] by [seat] made on [g], every choice the first and every "you can" a yes. */
    private fun commit(g: DuelGame, t: FxTable, seat: Int, m: FxMove): Pair<DuelGame, FxTable> {
        val p = FxEngine.play(t, seat, m) { d -> if (d is Decision.YesNo) listOf(1) else listOf(0) }
        check(p is FxPlay.Done) { "$m: $p" }
        val r = g.act(p.actions, seat, fx = p.tags)
        check(r.ok) { r.problem.orEmpty() }
        return r.game to FxTable(p.state, p.fx, t.book, t.facts, t.seed)
    }

    private val scoutLine = LineHint(listOf(FxRef.SCOUT), listOf(FxRef.SCOUT, FxRef.KNIGHT), sure = true)
    private val oathLine = LineHint(listOf(FxRef.OATH), listOf(FxRef.OATH, FxRef.KNIGHT))
    private val twoScouts = LineHint(listOf(FxRef.SCOUT, FxRef.SCOUT), listOf(FxRef.SCOUT))
    private val knightLine = LineHint(listOf(FxRef.KNIGHT), listOf(FxRef.KNIGHT))

    @Test
    fun aSeatIsHandedTheLinesItsTurnsHandCanStartAndKeepsThemAsTheLineGoesOn() {
        val (g0, t0) = FxRef.game(Side(hand = listOf(FxRef.SCOUT, FxRef.PAWN), deck = listOf(FxRef.KNIGHT, FxRef.PAWN)), Side(hand = listOf(FxRef.PAWN)), turn = 2)
        val all = listOf(scoutLine, oathLine, twoScouts, knightLine)
        val seen = Seen.of(g0, 0, kit, lines = all)
        assertEquals(listOf(scoutLine), seen.lines, "Oath is not in hand, nor two Scouts, nor Knight")
        // Scout summoned and its search resolved for Knight: Scout has left the hand, Knight has come in. The line it began is
        // still its line, and Knight's own is live now too.
        var (g, t) = commit(g0, t0, 0, FxMove.NormalSummon(FxRef.uid(t0, FxRef.SCOUT)))
        while (t.state.chain.isNotEmpty()) {
            val (g2, t2) = commit(g, t, FxEngine.next(t), FxMove.Pass)
            g = g2
            t = t2
        }
        val after = Seen.of(g, 0, kit, lines = all)
        assertTrue(FxRef.SCOUT !in PlaybookOrder.handOf(t, 0), "Scout left the hand")
        assertEquals(listOf(scoutLine) + (if (FxRef.KNIGHT in PlaybookOrder.handOf(t, 0)) listOf(knightLine) else emptyList()), after.lines)
        // The other seat's turn, or no lines handed: none.
        assertTrue(Seen.of(g0, 1, kit, lines = all).lines.isEmpty())
        assertTrue(Seen.of(g0, 0, kit).lines.isEmpty())
    }

    @Test
    fun twoDuelsThatDifferOnlyInWhatTheSeatCannotSeeAreSearchedTheSameWithItsLines() {
        // Hidden is hidden (E.md §3 rule 2), the lines beside it: they are the seat's own, read against its own hand.
        val (a, _) = FxRef.game(Side(hand = listOf(FxRef.SCOUT, FxRef.KNIGHT), deck = listOf(FxRef.PAWN)), Side(hand = listOf(FxRef.WARD, FxRef.PAWN)), turn = 1)
        val (b, _) = FxRef.game(Side(hand = listOf(FxRef.SCOUT, FxRef.KNIGHT), deck = listOf(FxRef.PAWN)), Side(hand = listOf(FxRef.VEIL, FxRef.PAWN)), turn = 1)
        val lines = listOf(scoutLine, knightLine)
        val sa = Seen.of(a, 0, kit, lines = lines)
        val sb = Seen.of(b, 0, kit, lines = lines)
        assertEquals(sa.lines, sb.lines)
        assertEquals(lines, sa.lines)
        val prior = Prior.Decklist(listOf(FxRef.WARD, FxRef.VEIL, FxRef.PAWN, FxRef.PAWN, FxRef.KNIGHT))
        val da = Regret.decide(sa, prior, kit, k = 4, budget = 8_000, order = PlaybookOrder.of(sa.lines, 0, kit::canonical))
        val db = Regret.decide(sb, prior, kit, k = 4, budget = 8_000, order = PlaybookOrder.of(sb.lines, 0, kit::canonical))
        assertEquals(da.all.map { it.root to it.regret }, db.all.map { it.root to it.regret })
        assertEquals(da.moves, db.moves)
    }

    @Test
    fun aMatchTableHandsEachSeatItsOwnLinesThroughItsDoorAndNoOther() {
        val (g, _) = FxRef.game(Side(hand = listOf(FxRef.SCOUT, FxRef.KNIGHT), deck = listOf(FxRef.PAWN)), Side(hand = listOf(FxRef.OATH)), turn = 1)
        val theirs = listOf(oathLine)
        val table = MatchTable(g, kit.catalog, MatchRules(), lines = { seat -> if (seat == 0) listOf(scoutLine, knightLine) else theirs })
        assertEquals(listOf(scoutLine, knightLine), table.door(0, CueKind.PLAY, kit).seen().lines)
        // The other seat is handed its own on its own turn only: never seat 0's, and none on seat 0's turn.
        assertTrue(table.door(1, CueKind.ANSWER, kit).seen().lines.isEmpty())
        assertTrue(MatchTable(g, kit.catalog, MatchRules()).door(0, CueKind.PLAY, kit).seen().lines.isEmpty())
    }
}

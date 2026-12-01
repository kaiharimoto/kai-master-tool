package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.ai.eval.PuzzleCards
import com.kaiharimoto.mastertool.core.ai.eval.Puzzles
import com.kaiharimoto.mastertool.core.ai.playbook.LineHints
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Side
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Slot
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.MapMoves
import com.kaiharimoto.mastertool.core.duel.mapper.MovePrior
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.GoalValue
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotSame
import kotlin.test.assertSame
import kotlin.test.assertTrue

/**
 * The search reads a move order and only reorders (wave 1, 2026-11): a turn searched to its end comes to the same value, and
 * every way on from its table to the same value, whatever order the moves are tried in — reversed, shuffled, or the playbook's
 * lines first ([PlaybookOrder]) — and a decision made across worlds within a budget that reaches every end goes the same way.
 * An order that is not the same moves is refused and changes nothing.
 */
class TurnSearchPriorTest {
    private val kit = GoldfishFixtures.kit(GoldfishFixtures.trust(FxRef.book.cards.mapNotNull { FxRef.book.script(it) }))

    /** Counts the tables where [inner]'s order differed from the engine's: proof the order was asked and used. */
    private class Counting(private val inner: MovePrior) : MovePrior {
        var moved = 0
        override fun order(t: FxTable, seat: Int, moves: List<FxMove>): List<FxMove> =
            inner.order(t, seat, moves).also { if (it != moves) moved++ }

        override fun order(t: FxTable, seat: Int, moves: List<FxMove>, step: Int): List<FxMove> =
            inner.order(t, seat, moves, step).also { if (it != moves) moved++ }

        override fun at(root: FxTable, seat: Int): MovePrior = Counting(inner.at(root, seat)).also { last = it }

        var last: Counting? = null
    }

    private val reversed = MovePrior { _, _, moves -> moves.reversed() }

    private fun shuffled(seed: Int) = MovePrior { _, _, moves -> moves.shuffled(Random(seed * 7_919 + moves.size)) }

    private val shuffles = (1..5).map(::shuffled)

    private fun game(you: Side, them: Side = Side(), turn: Int = 2, theirLp: Int = 8000): Pair<DuelGame, FxTable> {
        val (g0, _) = FxRef.game(you, them, turn = turn)
        val g = if (theirLp == 8000) g0 else g0.act(listOf(DuelAction.Lp(1, delta = theirLp - 8000)), null).game.let { it.copy(floor = it.cursor) }
        return g to FxTable(g.state, FxFold.fold(g.header, g.played, FxRef.book, FxRef.facts, g.state), FxRef.book, FxRef.facts, g.header.seed)
    }

    /** TurnSearchTest's tables, and two of a whole hand on the first turn where the order has many moves to choose among. */
    private val tables: List<FxTable> by lazy {
        listOf(
            game(Side(hand = listOf(FxRef.KNIGHT), field = listOf(Slot(FxRef.SCOUT, 0))), theirLp = 3000),
            game(Side(hand = listOf(FxRef.KNIGHT), field = listOf(Slot(FxRef.SCOUT, 0))), turn = 1, theirLp = 3000),
            game(Side(field = listOf(Slot(FxRef.KNIGHT, 0))), them = Side(field = listOf(Slot(FxRef.PAWN, 0)))),
            game(Side(field = listOf(Slot(FxRef.PAWN, 0))), them = Side(field = listOf(Slot(FxRef.KNIGHT, 0)))),
            game(Side(hand = listOf(FxRef.SCOUT, FxRef.CALL, FxRef.KNIGHT, FxRef.PAWN), deck = listOf(FxRef.SCOUT, FxRef.PAWN, FxRef.KNIGHT)), turn = 1),
            game(Side(hand = listOf(FxRef.SCOUT, FxRef.OATH, FxRef.LAMP, FxRef.BEACON), deck = listOf(FxRef.KNIGHT, FxRef.SCOUT, FxRef.PAWN)), them = Side(field = listOf(Slot(FxRef.PAWN, 0)))),
        ).map { it.second }
    }

    /** Lines of the seat's own: Call's search into Scout and Knight (proven), Beacon into Lamp (not). */
    private val hints = listOf(
        LineHint(listOf(FxRef.CALL), listOf(FxRef.CALL, FxRef.SCOUT, FxRef.KNIGHT), sure = true),
        LineHint(listOf(FxRef.BEACON), listOf(FxRef.BEACON, FxRef.LAMP)),
        LineHint(listOf(FxRef.SCOUT), listOf(FxRef.SCOUT, FxRef.KNIGHT)),
    )

    private fun orders(): List<Pair<String, MovePrior>> =
        listOf("reversed" to reversed) + shuffles.mapIndexed { i, p -> "shuffle ${i + 1}" to p } +
            ("playbook" to PlaybookOrder.lines(hints, 0, kit::canonical))

    private fun options(o: List<TurnOption>) = o.map { it.root to it.value }

    private fun words(steps: List<TurnStep>) = steps.map { s -> if (s is TurnStep.Attack) "attack ${s.step.attack}" else s.toString() }

    @Test
    fun aTurnSearchedToItsEndComesToTheSameValueInAnyOrder() {
        var compared = 0
        var moved = 0
        for ((i, t) in tables.withIndex()) {
            val base = TurnSearch(kit, budget = BUDGET).search(t, 0)
            val baseWays = TurnSearch(kit, budget = BUDGET).let { s -> s.options(t, 0, 0).takeIf { s.complete } }
            for ((name, p) in orders()) {
                val counting = Counting(p)
                val s = TurnSearch(kit, budget = BUDGET, prior = counting)
                val r = s.search(t, 0)
                assertEquals(0, s.priorRefused, "table $i, $name: the order is the same moves")
                moved += counting.last?.moved ?: 0
                if (base.complete && r.complete) {
                    assertEquals(base.value, r.value, "table $i, $name")
                    compared++
                }
                val ws = TurnSearch(kit, budget = BUDGET, prior = p)
                val ways = ws.options(t, 0, 0)
                if (baseWays != null && ws.complete) {
                    // Every way to the same value, given back in the engine's order whatever order it was tried in.
                    assertEquals(options(baseWays), options(ways), "table $i, $name")
                    compared++
                }
            }
        }
        println("TurnSearchPriorTest: ${tables.size} tables, ${orders().size} orders: $compared searches compared whole, $moved tables reordered")
        assertTrue(compared >= 40, "searches compared whole: $compared")
        assertTrue(moved > 0, "the orders were asked and moved something")
    }

    @Test
    fun theSetsPuzzlesSolveTheSameInAnyOrder() {
        val pk: GoldfishKit = PuzzleCards.kit
        var compared = 0
        for (p in Puzzles.all) {
            val pos = Puzzles.position(p)
            val g = pos.game()!!
            val fork = TurnSolve.fork(g, pos.seat, pos.knows)
            val t = FxTable(fork.state, FxFold.fold(g.header, g.played, pk.book, pk.facts, g.state), pk.book, pk.facts, fork.header.seed)
            fun solve(prior: MovePrior) = TurnSearch(pk, GoalValue(pos.goal), answers = true, prior = prior).let { s -> s.search(t, pos.seat) to s }
            val (base, _) = solve(MovePrior.NONE)
            // A line of the puzzle's own hand, first card to last: as a playbook would write it.
            val hand = PlaybookOrder.handOf(t, pos.seat)
            val own = PlaybookOrder.lines(listOf(LineHint(hand.take(1), hand, sure = true)), pos.seat)
            for ((name, prior) in listOf("reversed" to reversed, "shuffle" to shuffled(p.id.hashCode()), "playbook" to own)) {
                val (r, s) = solve(prior)
                assertEquals(0, s.priorRefused)
                if (base.complete && r.complete) {
                    assertEquals(base.value, r.value, "${p.id}, $name")
                    compared++
                }
            }
        }
        println("TurnSearchPriorTest: ${Puzzles.all.size} puzzles, 3 orders: $compared solves compared whole")
        assertTrue(compared >= 30, "puzzles compared whole: $compared")
    }

    @Test
    fun anOrderThatDropsOrAddsAMoveIsRefusedAndChangesNothing() {
        val drops = MovePrior { _, _, moves -> moves.drop(1) }
        val doubles = MovePrior { _, _, moves -> moves + moves.first() }
        var refused = 0
        for (t in tables) {
            // Within a small budget too: refused, the engine's order is the one searched, move for move.
            for (budget in listOf(BUDGET, 600)) {
                val base = TurnSearch(kit, budget = budget).let { s -> s.search(t, 0) to s.spentMoves }
                for (bad in listOf(drops, doubles)) {
                    val s = TurnSearch(kit, budget = budget, prior = bad)
                    val r = s.search(t, 0)
                    assertEquals(base.first.value, r.value)
                    assertEquals(words(base.first.steps), words(r.steps))
                    assertEquals(base.first.complete, r.complete)
                    assertEquals(base.second, s.spentMoves)
                    refused += s.priorRefused
                }
            }
        }
        // Asked wherever there were two moves to order, and refused there, counted.
        assertTrue(refused > 0)
    }

    @Test
    fun aDecisionAcrossWorldsWithinABudgetThatReachesEveryEndGoesTheSameWay() {
        val (g, _) = FxRef.game(Side(hand = listOf(FxRef.SCOUT, FxRef.KNIGHT, FxRef.CALL), deck = listOf(FxRef.PAWN, FxRef.SCOUT)), Side(hand = listOf(FxRef.PAWN)), turn = 1)
        val seen = Seen.of(g, 0, kit)
        val prior = Prior.Decklist(listOf(FxRef.WARD, FxRef.PAWN, FxRef.PAWN))
        val base = Regret.decide(seen, prior, kit, k = 3, budget = 600_000)
        assertTrue(base.complete, "the budget reaches every end")
        for ((name, order) in orders()) {
            val d = Regret.decide(seen, prior, kit, k = 3, budget = 600_000, order = order)
            assertTrue(d.complete, name)
            assertEquals(base.choice?.root, d.choice?.root, name)
            assertEquals(base.all.map { Triple(it.root, it.regret, it.worlds) }, d.all.map { Triple(it.root, it.regret, it.worlds) }, name)
        }
        // The order is the deciding seat's own: never handed to a decision on the other seat's turn.
        val theirs = Seen.of(g, 1, kit)
        val answer = Regret.decide(theirs, Prior.Decklist(listOf(FxRef.SCOUT, FxRef.KNIGHT)), kit, k = 2, budget = 40_000)
        val ordered = Regret.decide(theirs, Prior.Decklist(listOf(FxRef.SCOUT, FxRef.KNIGHT)), kit, k = 2, budget = 40_000, order = reversed)
        assertEquals(answer.all.map { it.root to it.regret }, ordered.all.map { it.root to it.regret })
        assertEquals(answer.moves, ordered.moves)
    }

    @Test
    fun thePlaybookPutsALiveLinesCardsFirstAndOnlyReorders() {
        val t = tables[5]
        val moves = MapMoves.distinct(t, 0, true)
        val order = PlaybookOrder.lines(hints, 0, kit::canonical).at(t, 0)
        val o = order.order(t, 0, moves, 0)
        assertEquals(moves.toSet(), o.toSet())
        assertEquals(moves.size, o.size)
        fun card(m: FxMove) = when (m) {
            is FxMove.Activate -> t.code(m.uid)
            is FxMove.NormalSummon -> t.code(m.uid)
            is FxMove.Procedure -> t.code(m.uid)
            else -> null
        }
        // Beacon's line is live (Beacon in hand), Call's is not: Beacon's and Lamp's moves first, then Scout's (its own line),
        // the rest in the engine's order.
        val lead = o.takeWhile { card(it) in setOf(FxRef.BEACON, FxRef.LAMP, FxRef.SCOUT) }.map(::card)
        assertTrue(lead.isNotEmpty(), "$o")
        assertTrue(FxRef.SCOUT in lead && FxRef.BEACON in lead, "$lead")
        val rest = o.drop(lead.size)
        assertEquals(moves.filter { it in rest }, rest, "the others keep their order")
        // Scout's line comes first for its first step (step 0, not sure) beside Beacon's (step 0, not sure): engine order between.
        // A proven line goes before a line no run proved.
        val proven = PlaybookOrder.of(listOf(LineHint(listOf(FxRef.LAMP), listOf(FxRef.LAMP), sure = true), LineHint(listOf(FxRef.SCOUT), listOf(FxRef.SCOUT))), 0)
        val p = proven.order(t, 0, moves, 0)
        val firstLamp = p.indexOfFirst { card(it) == FxRef.LAMP }
        val firstScout = p.indexOfFirst { card(it) == FxRef.SCOUT }
        assertTrue(firstLamp in 0 until firstScout, "$p")
        // Another seat's search, or no line the hand can start: the moves come back as they were, the same list.
        assertSame(moves, proven.order(t, 1, moves, 0))
        assertSame(MovePrior.NONE, PlaybookOrder.lines(hints, 0).at(t, 1))
        assertSame(MovePrior.NONE, PlaybookOrder.lines(listOf(LineHint(listOf(FxRef.CHIMERA), listOf(FxRef.CHIMERA))), 0).at(t, 0))
        assertSame(MovePrior.NONE, PlaybookOrder.of(emptyList(), 0))
        assertNotSame(moves, o)
        // A line that needs two copies is live only with two in hand.
        assertTrue(PlaybookOrder.live(listOf(LineHint(listOf(FxRef.SCOUT, FxRef.SCOUT), listOf(FxRef.SCOUT))), listOf(FxRef.SCOUT, FxRef.PAWN)).isEmpty())
        assertEquals(1, PlaybookOrder.live(listOf(LineHint(listOf(FxRef.SCOUT, FxRef.SCOUT), listOf(FxRef.SCOUT))), listOf(FxRef.SCOUT, FxRef.SCOUT)).size)
    }

    @Test
    fun aPlaybooksLinesAreReadByTheirPrintedNamesAndSureOnlyWhenARunProvedThem() {
        val names = mapOf("Example Call" to FxRef.CALL, "Example Scout" to FxRef.SCOUT, "Example Knight" to FxRef.KNIGHT)
        val proven = Play(
            "line-1", Play.Kind.LINE, "Call into Knight", needs = listOf("Example Call"),
            steps = listOf(Step("Example Call", "activate"), Step("Example Scout", "Normal Summon"), Step("Nobody", "x"), Step("Example Knight", "Normal Summon")),
            confidence = Play.Confidence.VERIFIED,
        ).let { it.copy(check = Check(Check.ENGINE, 1L, entry = LinePrint.of(it))) }
        // Said verified, but no run: read as not sure.
        val said = Play("line-2", Play.Kind.LINE, "Scout", needs = listOf("Example Scout"), steps = listOf(Step("Example Scout", "Normal Summon")), confidence = Play.Confidence.VERIFIED)
        // A need that is no card, a line of no step cards, a decision: left out.
        val unknown = Play("line-3", Play.Kind.LINE, "?", needs = listOf("Ash"), steps = listOf(Step("Example Scout", "Normal Summon")))
        val empty = Play("line-4", Play.Kind.LINE, "?", needs = listOf("Example Scout"), steps = listOf(Step("Nobody", "x")))
        val decision = Play("decision-5", Play.Kind.DECISION, "?", needs = listOf("Example Scout"), steps = listOf(Step("Example Scout", "x")))
        val book = Playbook("d1", listOf(proven, said, unknown, empty, decision))
        val got = LineHints.of(book, names::get)
        // Checked only: the proven line alone.
        assertEquals(listOf(got.first()), LineHints.of(book, names::get, checkedOnly = true))
        assertEquals(
            listOf(
                LineHint(listOf(FxRef.CALL), listOf(FxRef.CALL, FxRef.SCOUT, FxRef.KNIGHT), sure = true),
                LineHint(listOf(FxRef.SCOUT), listOf(FxRef.SCOUT), sure = false),
            ),
            got,
        )
    }

    private companion object {
        const val BUDGET = 200_000
    }
}

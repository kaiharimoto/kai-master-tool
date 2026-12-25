package com.kaiharimoto.mastertool.core.duel.mapper

import com.kaiharimoto.mastertool.core.ai.playbook.LineRead
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.FxWalk
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Proc
import com.kaiharimoto.mastertool.core.duel.effects.ProcKind
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCheck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSearch
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandEnd
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.LineStep
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Options
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TableKey
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.usedBy
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.FxState

/**
 * [this] deal's table with its blanks ([MapDeal.fodder]) at the bottom of the Deck instead of in the hand (wave 1, 2026-11, a
 * line check's second pass): the Deck the same from the top, so a line that draws draws the same cards, and nothing but the
 * needs in hand — what a blank counted without being chosen (a condition on the hand) no longer counts.
 */
internal fun MapDeal.bare(main: List<Int>, extra: List<Int>, kit: GoldfishKit): FxTable {
    val deck = hand + order(main).drop(dealt.size) + fodder
    val header = DuelHeader(
        id = "line-check-$seed", seed = seed, seats = listOf(SeatSetup(main = deck, extra = extra.sorted()), SeatSetup()),
        first = 0, solo = true, handSize = 0,
    )
    val moves = buildList {
        if (!first) add(DuelAction.EndTurn)
        if (hand.isNotEmpty()) add(DuelAction.Draw(0, hand.size))
        add(DuelAction.Phase(DuelPhase.MAIN1))
    }
    val done = DuelGame(header, emptyList(), 0, DuelSetup.initial(header), 0).act(moves, null)
    check(done.ok) { "the line check's deal was refused: ${done.problem}" }
    val g = done.game
    return FxTable(g.state, FxState.at(g.state), kit.book, kit.facts, g.header.seed)
}

/**
 * A playbook line followed on the written effects (wave 1, 2026-11, the engine bridge): from a table dealt with the line's
 * needs, the engine's moves are searched for a way that makes the line's steps **in order, by card** — a move advances step
 * i when it is that step's card's move (a summon of the kind its words name, when they name one), or when a resolution or
 * a trigger brings that card in — and then ends the turn on the board the line says. Nothing else is played: between two
 * steps only passes, resolutions and the triggers of cards no step is left to use (or of the step just made), at most
 * [MOST_FILLERS] in a row. After the last step what stands resolves and the End Phase is played (the goldfish's finish).
 *
 * The search is the mapper's (its tape over the engine's choices, a table reached again no deeper not searched again, keyed
 * here by the step it is at too), bounded by [budget] engine moves and [depth] a line. It never says a line cannot be made
 * unless it searched every way ([Outcome.complete]): a bound reached, a decision with more answers than it tries, or a
 * finish cut short leaves it undecided.
 */
internal class LineFollow(
    private val kit: GoldfishKit,
    private val steps: List<LineRead.StepRead>,
    /** The board's conditions the goldfish's check reads: every card on the field, in the GY, in hand or banished. */
    private val target: EndBoard,
    /** The board's cards that are set: checked here on the end board, since a goldfish condition counts set cards by number only. */
    private val sets: List<LineRead.BoardCard>,
    private val budget: Int = BUDGET,
    private val depth: Int = MapSearch.DEFAULT_DEPTH,
    private val ordered: Boolean = false,
    private val zonesMatter: Boolean = false,
    private val cancelled: () -> Boolean = { false },
    /** The uids of the cards dealt beside the needs, which do nothing ([MapDeal.fodderUids]). */
    private val fodder: Set<Int> = emptySet(),
) {
    /**
     * How it went. [line]: the engine's moves of a way that got there, when one did ([reached]). [warned]: the cards whose
     * scripts, carrying warnings the person has not accepted, the only ways found needed. [furthest]: the furthest step any
     * way made (steps.size: every step was made, and the board was not met). [complete]: every way was searched.
     */
    class Outcome(
        val reached: Boolean,
        val line: List<LineStep>,
        val used: Set<Int>,
        val warned: Set<Int>,
        val furthest: Int,
        val complete: Boolean,
        val moves: Int,
        /** Why it is not complete, in words, when it is not. */
        val cut: String? = null,
        /** The cards besides its needs the way spent where any card would do (a discard of "a card"), counted. */
        val spare: Int = 0,
        /**
         * A way got there, but only by spending a card besides its needs that an effect asked for by its kind ("discard 1
         * Pond card"): the blank dealt happened to be one, and a real hand may hold none. Never proof.
         */
        val leaned: Boolean = false,
    )

    private class Stop : RuntimeException()

    /** A card a move brought to the field: how it was summoned, when it was, and the card whose effect brought it. */
    private class Arrival(val card: Int, val kind: ProcKind?, val by: Int?)

    /** A way to make a move: the table after, the move, what was activated inside it and brought in, and what of the fodder it spent. */
    private class Leaf(
        val table: FxTable, val step: LineStep, val inside: List<Int>, val arrived: List<Arrival>,
        val leaned: Boolean = false, val spare: Set<Int> = emptySet(),
    )

    private var spent = 0
    private val options = Options(zonesMatter)
    private val seen = HashMap<Triple<TableKey.Key, Int, Int>, Int>()
    private val cutKeys = HashSet<Triple<TableKey.Key, Int, Int>>()
    private val finished = HashSet<TableKey.Key>()
    private val way = ArrayList<Leaf>()
    private var fodderCodes: Set<Int> = emptySet()
    private var leaned = false
    private var foundSpare = 0
    private var furthest = 0
    private var finishOpen = false
    private var found: List<LineStep>? = null
    private var foundUsed: Set<Int> = emptySet()
    private var warned: Set<Int>? = null

    fun follow(t: FxTable): Outcome {
        fodderCodes = fodder.mapNotNull { t.code(it) }.toSet()
        var stopped = false
        try {
            dfs(t, 0, 0, 0)
        } catch (_: Stop) {
            stopped = true
        }
        val line = found
        val why = when {
            line != null -> null
            stopped && cancelled() -> "it was stopped (the time allowed ran out)"
            stopped -> "it spent its ${budget} engine moves"
            cutKeys.isNotEmpty() -> "a way ran past ${depth} engine moves"
            options.truncated -> "a choice had more answers than it tries"
            finishOpen -> "the turn's end could not be searched to the end"
            else -> null
        }
        return Outcome(
            reached = line != null, line = line.orEmpty(), used = if (line != null) foundUsed else emptySet(), warned = warned.orEmpty(),
            furthest = furthest, complete = line != null || why == null, moves = spent, cut = why,
            spare = if (line != null) foundSpare else 0, leaned = line == null && leaned,
        )
    }

    private fun dfs(t: FxTable, i: Int, f: Int, d: Int): Boolean {
        if (cancelled()) throw Stop()
        if (i > furthest) furthest = i
        if (i == steps.size) return finish(t)
        val key = Triple(TableKey(t, ordered).key(), i, f)
        val before = seen[key]
        if (before != null && before <= d) return false
        seen[key] = d
        if (d >= depth) {
            cutKeys += key
            return false
        }
        cutKeys -= key
        val seat = FxEngine.next(t)
        val pending = t.fx.pending.map { it.uid to it.effect }.toSet()
        val want = steps[i].card
        for (m in MapMoves.distinct(t, seat, open = false, ordered = ordered)) {
            if (m is FxMove.Phase) continue
            val own = cardOf(t, m)
            // A card that Fusion or Ritual Summons is activated first, and its step is made as that resolves.
            val fill = f < MOST_FILLERS && (filler(t, m, i, pending) || (own == want && m is FxMove.Activate && steps[i].verb.let { it == LineRead.Verb.FUSION || it == LineRead.Verb.RITUAL }))
            // Only the step's own card moves, or what lets a step's move resolve: never a card the line does not play.
            if (!fill && own != want) continue
            for (leaf in leaves(t, seat, m)) {
                val k = advance(i, m, own, leaf, t)
                way += leaf
                if (k > i && dfs(leaf.table, k, 0, d + 1)) return true
                if (fill && dfs(leaf.table, i, f + 1, d + 1)) return true
                way.removeAt(way.size - 1)
            }
        }
        return false
    }

    /** Every step made on [t]: what stands resolves and the turn ends; whether the board then is the line's. */
    private fun finish(t: FxTable): Boolean {
        // The same table after the last step ends the same way, whichever way reached it.
        if (!finished.add(TableKey(t, ordered).key())) return false
        val end = GoldfishSearch(
            target, kit, budget = (budget - spent).coerceAtLeast(1), depth = FINISH_DEPTH, ordered = ordered, zonesMatter = zonesMatter,
            endTriggers = true, cancelled = cancelled, finishOnly = true,
        ).search(t)
        spent += end.moves
        when (end.end) {
            HandEnd.REACHED -> {}
            HandEnd.UNDECIDED -> {
                if (cancelled() || spent >= budget) throw Stop()
                finishOpen = true
                return false
            }
            else -> return false
        }
        val board = setNamed(end.board ?: return false) ?: return false
        if (!BoardCheck.meets(board, 0, target)) return false
        val line = way.map { it.step } + end.line
        // A card besides the needs spent where an effect asked for a kind of card is luck, never proof.
        val ended = spentAtEnd(t, end.line)
        if (way.any { it.leaned } || ended == null) {
            leaned = true
            return false
        }
        val used = line.flatMap { listOfNotNull(it.card) + it.effects }.toSet()
        val warns = used.filter { kit.trust.openWarnings(it).isNotEmpty() }.toSet()
        if (warns.isNotEmpty()) {
            // Not proof while a warning stands: kept to say so, and the search goes on for a way without them.
            if (warned == null) warned = warns
            return false
        }
        found = line
        foundUsed = used
        foundSpare = (way.flatMap { it.spare } + ended).toSet().size
        return true
    }

    /**
     * The cards besides the needs that the turn's end [line] spends from [t], where any card would do; null when one of them was
     * asked for by its kind. The goldfish's search says which blanks its moves moved, never why, so those are made again.
     */
    private fun spentAtEnd(t: FxTable, line: List<LineStep>): Set<Int>? {
        if (line.none { s -> s.touched.any { it in fodderCodes } }) return emptySet()
        val out = HashSet<Int>()
        var cur = t
        for (s in line) {
            val tape = Tape(cur, s.answers)
            val p = FxEngine.play(cur, s.seat, s.move, tape) as? FxPlay.Done ?: return null
            // Only the very same play tells: one that refused an answer, or asked more or less than was answered, is another.
            if (tape.leaned || tape.violated || tape.taken.size != s.answers.size) return null
            p.actions.mapNotNullTo(out) { a -> (a as? DuelAction.Move)?.uid?.takeIf { it in fodder } }
            cur = FxTable(p.state, p.fx, cur.book, cur.facts, cur.seed)
        }
        return out
    }

    /**
     * [t] with the board's set Spells and Traps Set from the hand at the turn's end, as a player would (a rule, as the
     * goldfish's [com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSearch] Sets), and every set card the board
     * names where it says; null when one is not.
     */
    private fun setNamed(t: FxTable): FxTable? {
        var cur = t
        for (s in sets) {
            val st = cur.state
            fun faceDown(uids: List<Int?>) = uids.filterNotNull().count { st.cards[it]?.faceUp == false && cur.code(it) == s.card }
            val monster = kit.facts[s.card]?.monster == true
            if (monster) {
                val mine = st.seats[0].monsters + st.emz.filter { u -> u != null && st.cards[u]?.controller == 0 }
                if (faceDown(mine) < s.n) return null
                continue
            }
            val need = s.n - faceDown(st.seats[0].spells)
            if (need <= 0) continue
            val inHand = st.seats[0].hand.filter { cur.code(it) == s.card }.take(need)
            val free = st.freeZones(0, ZoneKind.SPELL)
            if (inHand.size < need || free.size < need) return null
            val moves = inHand.mapIndexed { k, u -> DuelAction.Move(u, free[k], CardPosition.FACE_DOWN_DEF, "set") }
            val (state, _) = DuelRules.applyAll(st, moves, 0)
            cur = FxTable(state ?: return null, cur.fx.copy(setCards = cur.fx.setCards + inHand), cur.book, cur.facts, cur.seed)
        }
        return cur
    }

    /** Whether [m] may stand between two steps: a pass, a resolution, or a waiting trigger of a card no later step uses. */
    private fun filler(t: FxTable, m: FxMove, i: Int, pending: Set<Pair<Int, String>>): Boolean = when (m) {
        FxMove.Pass, FxMove.Resolve -> true
        is FxMove.Activate -> (m.uid to m.effect) in pending && t.code(m.uid).let { c ->
            c != null && (steps.subList(i, steps.size).none { it.card == c } || (i > 0 && steps[i - 1].card == c))
        }
        else -> false
    }

    /**
     * The step [leaf] brings the line to from step [i]: past step i when the move is its card's (of the kind its words name),
     * or a resolution or trigger brought its card in; and past each next step its card's effect was used for, or its card
     * brought in, inside the same move. [i] itself when the move is not step i's.
     */
    private fun advance(i: Int, m: FxMove, own: Int?, leaf: Leaf, t: FxTable): Int {
        val inside = leaf.inside.toMutableList()
        val arrived = leaf.arrived.toMutableList()
        val s = steps[i]
        fun ownMove(ok: Boolean): Boolean {
            // The card's own summon or activation is this step's: its arrival speaks for no later step.
            if (ok) arrived.spend(s.card, null)
            return ok
        }
        val made = when (s.verb) {
            null -> when {
                own == s.card && !(m is FxMove.NormalSummon && m.set) -> ownMove(true)
                inside.remove(s.card) -> true
                // Its own Set is no play of it, and nor is its coming to the field by that Set.
                own == s.card && m is FxMove.NormalSummon -> false
                else -> arrived.spend(s.card, null)
            }
            LineRead.Verb.NORMAL_SUMMON -> ownMove(m is FxMove.NormalSummon && !m.set && own == s.card)
            LineRead.Verb.SET -> ownMove(m is FxMove.NormalSummon && m.set && own == s.card)
            LineRead.Verb.LINK, LineRead.Verb.SYNCHRO, LineRead.Verb.XYZ -> ownMove(m is FxMove.Procedure && own == s.card && kind(t, m) == s.verb)
            LineRead.Verb.FUSION, LineRead.Verb.RITUAL -> arrived.spend(s.card, s.verb)
            // Its effect activated: its own activation, or one inside the move (a trigger on a summon) — never its arrival.
            LineRead.Verb.ACTIVATE -> if (own == s.card && m is FxMove.Activate) ownMove(true) else inside.remove(s.card)
        }
        if (!made) return i
        var k = i + 1
        while (k < steps.size) {
            val n = steps[k]
            val more = when (n.verb) {
                null -> inside.remove(n.card) || arrived.spend(n.card, null)
                LineRead.Verb.FUSION, LineRead.Verb.RITUAL -> arrived.spend(n.card, n.verb)
                LineRead.Verb.ACTIVATE -> inside.remove(n.card)
                else -> false
            }
            if (!more) break
            k++
        }
        return k
    }

    /**
     * [card]'s arrival taken from these, for a step that says no kind of summon; for one that says Fusion or Ritual [verb], the
     * arrival summoned so, of the card or made by its effect: a card that only reached the field was not Summoned that way.
     */
    private fun MutableList<Arrival>.spend(card: Int, verb: LineRead.Verb?): Boolean {
        val kind = when (verb) { LineRead.Verb.FUSION -> ProcKind.FUSION; LineRead.Verb.RITUAL -> ProcKind.RITUAL; else -> null }
        val at = indexOfFirst { if (kind == null) it.card == card else it.kind == kind && (it.card == card || it.by == card) }
        if (at >= 0) removeAt(at)
        return at >= 0
    }

    /** The summon a procedure move makes, as a step's verb. */
    private fun kind(t: FxTable, m: FxMove.Procedure): LineRead.Verb? = when (t.script(m.uid)?.summon?.procs?.getOrNull(m.proc)) {
        is Proc.Link -> LineRead.Verb.LINK
        is Proc.Synchro -> LineRead.Verb.SYNCHRO
        is Proc.Xyz -> LineRead.Verb.XYZ
        else -> null
    }

    private fun cardOf(t: FxTable, m: FxMove): Int? = when (m) {
        is FxMove.Activate -> t.code(m.uid)
        is FxMove.NormalSummon -> t.code(m.uid)
        is FxMove.Procedure -> t.code(m.uid)
        else -> null
    }

    /**
     * Every way [m] can be made on [t] (the mapper's tape: the engine run again with one more answer changed each time), one
     * per table it leads to, with the cards whose effects were activated inside it (its own activation aside) and the cards it
     * brought to the field. Charged to the budget a run at a time.
     */
    private fun leaves(t: FxTable, seat: Int, m: FxMove): List<Leaf> {
        val out = ArrayList<Leaf>()
        val keys = HashSet<TableKey.Key>()
        val stack = ArrayDeque<List<List<Int>>>()
        stack.addLast(emptyList())
        val here = BoardCheck.field(t, 0).toSet()
        while (stack.isNotEmpty()) {
            if (spent >= budget || cancelled()) throw Stop()
            val prefix = stack.removeLast()
            val tape = Tape(t, prefix)
            val p = FxEngine.play(t, seat, m, tape)
            spent++
            for (j in minOf(tape.taken.size - 1, tape.cut) downTo prefix.size) {
                val alts = tape.alts[j]
                for (a in alts.size - 1 downTo 1) stack.addLast(tape.taken.subList(0, j) + listOf(alts[a]))
            }
            if (p !is FxPlay.Done || tape.violated) continue
            val next = FxTable(p.state, p.fx, t.book, t.facts, t.seed)
            if (!keys.add(TableKey(next, ordered).key())) continue
            val acts = p.tags.filter { it.part == FxTag.ACTIVATE }.map { Triple(it.uid, it.effect, it.link) }.distinct().toMutableList()
            if (m is FxMove.Activate) acts.indexOfFirst { it.first == m.uid && it.second == m.effect }.takeIf { it >= 0 }?.let { acts.removeAt(it) }
            val inside = acts.mapNotNull { (uid, _, _) -> next.code(uid) ?: t.code(uid) }
            // The one whose effect summoned each card, by the engine's tags, one an action.
            val made = p.actions.zip(p.tags).mapNotNull { (a, tag) -> (a as? DuelAction.Move)?.let { it.uid to tag } }.toMap()
            val arrived = BoardCheck.field(next, 0).filter { it !in here }.mapNotNull { u ->
                next.code(u)?.let { Arrival(it, next.fx.summoned[u], made[u]?.takeIf { tag -> tag.part == FxTag.RESOLVE }?.let { tag -> next.code(tag.uid) ?: t.code(tag.uid) }) }
            }
            val step = LineStep(seat, m, tape.taken.toList(), cardOf(t, m), effects = usedBy(p, t, next, kit))
            val spare = p.actions.mapNotNull { a -> (a as? DuelAction.Move)?.uid?.takeIf { it in fodder } }.toSet()
            out += Leaf(next, step, inside, arrived, tape.leaned, spare)
        }
        return out
    }

    /** The mapper's tape: answers from [prefix], then each decision's first option, noting every decision's options. */
    private inner class Tape(private val t: FxTable, private val prefix: List<List<Int>>) : Chooser {
        val taken = ArrayList<List<Int>>()
        val alts = ArrayList<List<List<Int>>>()
        var violated = false
        var cut = Int.MAX_VALUE

        /** A choice took a fodder card that its effect asks for by kind. */
        var leaned = false
        private val key = TableKey(t, ordered)
        private val inert = { uid: Int -> kit.inertUid(uid, t) }

        private fun refuse(at: Int) {
            violated = true
            cut = minOf(cut, at)
        }

        private fun lean(d: Decision, answer: List<Int>) {
            if (d !is Decision.Cards) return
            answer.forEach { i ->
                val u = d.among.getOrNull(i) ?: return@forEach
                if (u in fodder && !anyCard(t, d, d.from.getOrNull(i))) leaned = true
            }
        }

        override fun choose(d: Decision): List<Int> {
            val i = taken.size
            val opts = options.of(key, d, inert)
            if (opts.isEmpty()) {
                refuse(i - 1)
                return Chooser.CANCEL
            }
            val a = if (i < prefix.size) prefix[i] else opts[0]
            alts += opts
            taken += a
            if (options.inertUse(d, a, inert)) refuse(i)
            lean(d, a)
            return a
        }

        override fun told(d: Decision, answer: List<Int>) {
            if (options.inertUse(d, answer, inert)) refuse(taken.size - 1)
            lean(d, answer)
        }
    }

    /**
     * Whether [d], taking a card from [from], would take any card there: every pick its card's script makes in that place asks
     * for "a card" (or "another card"), never a kind of card. A pick it cannot find is taken as asking for a kind.
     */
    private fun anyCard(t: FxTable, d: Decision.Cards, from: Place?): Boolean {
        val area = area(from) ?: return false
        val script = d.effect?.uid?.let { t.script(it) } ?: return false
        val picks = script.effects.flatMap { e -> e.targets + FxWalk.steps(e).flatMap { picks(it.op) } } +
            script.summon?.procs.orEmpty().filterIsInstance<Proc.Inherent>().flatMap { p -> FxWalk.steps(p.cost).flatMap { picks(it.op) } }
        val there = picks.filter { p -> p.ref == null && p.from.any { it.area == area && (it.rel == Rel.YOU || it.rel == Rel.ANY) } }
        return there.isNotEmpty() && there.all { anyFilter(it.where) }
    }

    private fun anyFilter(f: Filter): Boolean = f == Filter.Any || f == Filter.NotSelf || (f is Filter.All && f.all.all(::anyFilter))

    private fun area(p: Place?): Area? = when (p) {
        is Place.Pile -> when (p.kind) {
            PileKind.HAND -> Area.HAND
            PileKind.DECK -> Area.DECK
            PileKind.EXTRA -> Area.EXTRA
            PileKind.GY -> Area.GY
            PileKind.BANISHED -> Area.BANISHED
        }
        is Place.Zone -> when (p.kind) {
            ZoneKind.MONSTER, ZoneKind.EMZ -> Area.MONSTERS
            ZoneKind.SPELL -> Area.SPELLS
            ZoneKind.FIELD -> Area.FIELD
        }
        is Place.Under -> Area.MATERIALS
        else -> null
    }

    private fun picks(op: Op): List<Pick> = when (op) {
        is Op.Move -> listOf(op.pick)
        is Op.Add -> listOf(op.pick)
        is Op.Send -> listOf(op.pick)
        is Op.Discard -> listOf(op.pick)
        is Op.Destroy -> listOf(op.pick)
        is Op.Banish -> listOf(op.pick)
        is Op.Tribute -> listOf(op.pick)
        is Op.Return -> listOf(op.pick)
        is Op.Reveal -> listOf(op.pick)
        is Op.SpecialSummon -> listOf(op.pick)
        is Op.Attach -> listOf(op.pick)
        is Op.Counter -> listOf(op.pick)
        is Op.ChangeLevel -> listOf(op.pick)
        is Op.NegateEffects -> listOf(op.pick)
        else -> emptyList()
    }

    companion object {
        /** A line's engine moves spent at most, a deck order: the goldfish's budget for a hand. */
        const val BUDGET = GoldfishSearch.DEFAULT_BUDGET

        /**
         * Moves between two steps that are no step's: passes, resolutions, triggers. Four, not the design's three: a chain of
         * two links with a trigger on the way takes four to resolve.
         */
        const val MOST_FILLERS = 4

        /** What the turn's end may take after the last step: passes, resolutions, triggers and the End Phase. */
        const val FINISH_DEPTH = 20
    }
}

package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.match.SeatDoor
import com.kaiharimoto.mastertool.core.duel.mapper.MovePrior
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive

/**
 * A seat the app's own search plays (Phase E, E.3; `docs/phases/E.md` §4.4): no connection and no words. Each cue it is handed
 * its [SeatDoor], deals worlds from what its seat has seen and its [prior], and makes the way on with the least expected
 * regret ([Regret]) — on its turn deciding again after each move until the other seat is asked, as a player would be. A
 * cue to choose goes first; an ask to move on is accepted.
 *
 * Its [strength] is effort counted in engine moves and worlds, never time: the same table gives the same move on any device.
 */
class SearchPlayer(
    private val prior: (Seen) -> Prior,
    val strength: Strength = Strength.STRONG,
    private val cancelled: () -> Boolean = { false },
    /** Which search plays (E.5b): its weights, its hold, whether the other seat's answers are chance. The table's is the one in use. */
    val version: SearchVersion = SearchVersions.V0,
    /** Told each decision and the view it was made from (F.1: what the value of a turn's end comes to is fitted from these). */
    private val decided: (Regret.Decision, Seen) -> Unit = { _, _ -> },
    /**
     * It tries its own deck's playbook lines first on its own turn ([Seen.lines], [PlaybookOrder]; wave 1, 2026-11). Off
     * everywhere: under a budget it changes which way a seat goes, so it is a player of its own, and nothing plays it until a
     * gate that can measure it — a paired series on the person's own deck, against the same player without it — says so.
     */
    val lines: Boolean = false,
) : DoorPlayer {
    private val value = TurnValue(version.weights)

    /** The search's effort a decision (E.md §4.4): engine moves, shared across the worlds dealt. */
    enum class Strength(val moves: Int, val worlds: Int, val label: String) {
        FAST(5_000, 8, "Fast"),
        STRONG(25_000, 16, "Strong"),
        MAX(150_000, 32, "Max"),
        ;

        companion object {
            /** The table's strength setting (`DuelPrefs.aiStrength`) as the search's effort. */
            fun of(setting: String): Strength = when (setting) {
                DuelPrefs.FAST -> FAST
                DuelPrefs.MAX -> MAX
                else -> STRONG
            }
        }
    }

    override val engine: String = version.name

    /** The last decision made, for the person watching and the tests. */
    var last: Regret.Decision? = null
        private set

    override suspend fun cue(door: SeatDoor): CueResult {
        when (door.kind) {
            CueKind.CHOOSE -> door.ops("go first")
            CueKind.ANSWER -> door.ops("accept")
            // Its turn played on within the cue, a decision a move, until the other seat is asked or the turn is over: the
            // referee's cues are a model's breaths, and a turn that stops five times is ended for it.
            CueKind.PLAY -> {
                // An attack the other seat was asked about and passed on is fought first.
                door.settle()
                var made = 0
                while (made < MOVES_A_CUE) {
                    if (!decide(door, first = made == 0)) break
                    made++
                    val v = door.seen().view
                    if (door.waitsOnOther || v.chain.isNotEmpty() || v.active != door.seat || v.phase == DuelPhase.END) break
                }
            }
            else -> decide(door, first = true)
        }
        return CueResult()
    }

    /** One decision made through [door]; false when nothing was made. Only the cue's [first] may fall back on ending the turn. */
    private suspend fun decide(door: SeatDoor, first: Boolean): Boolean {
        // Stop reaches a search thinking on another thread: the match's coroutine cancelled is the search cancelled.
        val ctx = currentCoroutineContext()
        val stop = { cancelled() || !ctx.isActive }
        val seen = door.seen()
        val v = seen.view
        // A turn's plays begin in Main Phase 1: its Draw and Standby Phases are walked through first.
        if (door.kind == CueKind.PLAY && v.active == seen.seat && v.chain.isEmpty() && (v.phase == DuelPhase.DRAW || v.phase == DuelPhase.STANDBY)) {
            return !door.ops("m1").second
        }
        // Reading its playbook (wave 1, 2026-11): the lines its hand can start tried first, on its own turn only.
        val order = if (lines && v.active == seen.seat) PlaybookOrder.of(seen.lines, seen.seat, door.kit::canonical) else MovePrior.NONE
        val d = Regret.decide(seen, prior(seen), door.kit, strength.worlds, strength.moves, value, stop, chance = version.chance, hold = version.hold, order = order, canonical = version.ties == SearchVersions.CANONICAL)
        last = d
        decided(d, seen)
        val c = d.choice
        if (c == null) {
            if (first) fallback(door, seen)
            return false
        }
        // The world the choice is made in again: the heaviest that valued it, the first of those.
        val k = d.lines.keys.maxWithOrNull(compareBy<Int> { k -> d.worlds[k].weight }.thenByDescending { it })
        val world = k?.let { d.worlds[it] }
        val table = world?.let { FxTable(it.game.state, seen.fx, door.kit.book, door.kit.facts, seen.seed).current() }
        val made = make(door, c.root, table, k?.let { d.lines[it] }, seen.seat)
        if (!made && first) fallback(door, seen)
        return made
    }

    /** [root] made on the table through the door; false when the table refused it. */
    private suspend fun make(door: SeatDoor, root: Root, world: FxTable?, line: TurnOption?, seat: Int): Boolean = when (root) {
        is Root.Move -> when (val m = root.move) {
            is FxMove.Phase -> !door.ops(phaseOp(m.to)).second
            // On its own link, passed on by the other seat: the engine's pass resolves it, its effect's moves and all. On theirs,
            // the table's pass: their link is theirs to resolve.
            FxMove.Pass -> if (door.kind == CueKind.RESOLVE) door.engine(FxMove.Pass) { d, _ -> Deciders.first(d) } == null else !door.ops("pass").second
            else -> {
                val step = line?.steps?.firstOrNull() as? TurnStep.Move
                val carry = if (world != null && step != null && step.move == m) Carry.of(world, seat, step) else world?.let { Carry.none(it) }
                door.engine(m, object : SeatDoor.Choose {
                    override fun choose(d: Decision, cards: List<Int?>): List<Int> = carry?.choose(d, cards) ?: Deciders.first(d)
                    override fun rewind() { carry?.rewind() }
                }) == null
            }
        }
        is Root.End -> {
            var ok = true
            for (u in root.sets) {
                val at = world?.state?.let { coord(it, u, seat) } ?: continue
                if (door.ops("e $at").second) ok = false
            }
            !door.ops("end").second && ok
        }
        Root.Battle -> !door.ops("bp").second
        is Root.Attack -> {
            val s = world?.state
            val a = s?.let { coord(it, root.attacker, seat) }
            // A target whose place cannot be said is no attack at all, never a direct one.
            val t = if (root.target == null) "direct" else s?.let { coord(it, root.target, seat) }
            // Declared, then fought: the battle's damage and destruction are the attacker's own move, made once no
            // window waits on the other seat (else at its next cue).
            (a != null && t != null && !door.ops("a $a $t").second).also { ok -> if (ok && !door.waitsOnOther) door.settle() }
        }
        Root.LetGo -> !door.ops("pass").second
    }

    /** Nothing could be valued, or the table refused the choice: pass where a pass is asked, else end the turn. */
    private suspend fun fallback(door: SeatDoor, seen: Seen) {
        val turn = seen.view.active == seen.seat
        if (door.kind == CueKind.PLAY && turn) door.ops("end") else door.ops("pass")
    }

    /** [uid]'s coordinate as [seat] says it on a world's table: its own places are the table's, theirs by zone. */
    private fun coord(s: DuelState, uid: Int, seat: Int): String? = DuelNotation.coordOf(s, uid, seat)

    private fun phaseOp(to: DuelPhase): String = when (to) {
        DuelPhase.BATTLE -> "bp"
        DuelPhase.MAIN2 -> "m2"
        DuelPhase.END -> "end"
        else -> "next"
    }

    companion object {
        /**
         * v0's name, on its moves and its records. The version that plays at the table is the one in use
         * ([SearchVersions.inUse]), which replaces v0 only through the ladder's gate.
         */
        const val VERSION = "search-v0"

        /** A version's name: "search-v1". */
        fun name(version: Int): String = "search-v$version"

        /** The most moves one cue plays on: past it, the referee cues again. */
        const val MOVES_A_CUE = 40

        /** The cards a Main Deck is taken to hold when a card's copies are read as a chance per card in hand. */
        const val DECK = 40.0
    }
}

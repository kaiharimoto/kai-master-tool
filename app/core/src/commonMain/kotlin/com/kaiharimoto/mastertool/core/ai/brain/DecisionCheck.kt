package com.kaiharimoto.mastertool.core.ai.brain


import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.ai.DuelPosition
import com.kaiharimoto.mastertool.core.duel.coach.Decision
import com.kaiharimoto.mastertool.core.duel.coach.Decisions
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import kotlin.random.Random

/**
 * W.2b: a DECISION entry judged by the misplay finder at moments the app's code finds (`W.md` §4.2) — never moments Ai
 * picks. A moment is a decision the seat that played this deck made in a kept replay, where every card the entry names
 * stands in that seat's view, against the entry's opponent deck when it names one, going first or second as it says. At
 * each, the entry's choice is read as a typed move from that seat and weighed by `Review.judge` as if it had been played.
 */
object DecisionCheck {
    /** The most moments judged: each is a search. */
    const val MOST = 8

    /** Fewer moments than this, or fewer judged, and the entry cannot be checked. */
    const val FEWEST = 3

    /** One moment: where it was, and how the choice fared there. */
    data class Moment(val replay: String, val at: Int, val seat: Int)

    /** How the choice fared at a moment: within an inaccuracy, a miss on a complete search, or not judged (and why). */
    data class Outcome(val moment: Moment, val within: Boolean, val missed: Boolean, val why: String = "")

    data class Reading(val state: BrainState, val why: String, val found: Int, val judged: Int, val within: Int)

    /** "Always" or "never" asks every judged moment; anything else asks most. */
    fun always(p: Play): Boolean = Regex("\\b(always|never|every time)\\b", RegexOption.IGNORE_CASE).containsMatchIn(listOf(p.title, p.body, p.choice, p.why).joinToString(" "))

    /**
     * The moments in [records] for [p] on [deck], at most [MOST], chosen by [seed] when there are more — the same ones every
     * time for the same seed.
     */
    fun moments(p: Play, deck: String, records: List<Pair<String, DuelRecord>>, catalog: DuelCatalog, seed: Long): List<Moment> {
        val named = p.cards.map { it.trim().lowercase() }.filter { it.isNotEmpty() }
        val all = ArrayList<Moment>()
        for ((id, record) in records.sortedBy { it.first }) {
            val seats = record.header.seats
            val seat = seats.indexOfFirst { it.deckId == deck }.takeIf { it >= 0 } ?: continue
            if (record.header.solo) continue
            if (p.againstId.isNotBlank() && seats.getOrNull(1 - seat)?.deckId != p.againstId) continue
            val game = DuelGame.of(record)
            for (d in Decisions.of(game)) {
                if (d.seat != seat) continue
                val pos = DuelPosition.of(game.stateAt(d.at), seat, seat, catalog)
                when (p.going) {
                    Play.Going.FIRST -> if (pos.first != true) continue
                    Play.Going.SECOND -> if (pos.first != false) continue
                    else -> Unit
                }
                val seen = (pos.hand + pos.mine + pos.theirs).map { it.lowercase() }.toSet()
                if (named.all { it in seen }) all += Moment(id, d.at, seat)
            }
        }
        if (all.size <= MOST) return all
        return all.shuffled(Random(seed)).take(MOST).sortedWith(compareBy({ it.replay }, { it.at }))
    }

    /** The choice as the moves it would have made at [m], or null when it does not read as a move from that seat there. */
    fun choiceAt(p: Play, m: Moment, record: DuelRecord, catalog: DuelCatalog): Decision? {
        val game = DuelGame.of(record)
        val parsed = DuelCommand.parse(p.choice, game.stateAt(m.at), m.seat, catalog, secret = record.header.seed)
        val actions: List<DuelAction> = when (parsed) {
            is DuelCommand.Parsed.Actions -> parsed.actions
            is DuelCommand.Parsed.Many -> parsed.parts.flatMap { it.actions }
            else -> return null
        }
        if (actions.isEmpty()) return null
        return Decision(m.seat, m.at, m.at, null, actions, actions.map { null })
    }

    /** [j], the choice weighed at [m], as an outcome: a miss counts only on a complete search. */
    fun outcome(m: Moment, j: Judged?): Outcome = when {
        j == null -> Outcome(m, within = false, missed = false, why = "its choice is not a move there")
        !j.judged -> Outcome(m, within = false, missed = false, why = j.why.orEmpty())
        Mark.of(j.drop) == null -> Outcome(m, within = true, missed = false)
        j.complete -> Outcome(m, within = false, missed = true)
        else -> Outcome(m, within = false, missed = false, why = "the search was cut short there")
    }

    /** The entry's state from its [outcomes] over [found] moments. */
    fun verdict(always: Boolean, found: Int, outcomes: List<Outcome>): Reading {
        val judged = outcomes.filter { it.within || it.missed }
        val within = judged.count { it.within }
        val missed = judged.count { it.missed }
        fun r(state: BrainState, why: String) = Reading(state, why, found, judged.size, within)
        if (found < FEWEST) return r(BrainState.UNCHECKABLE, "$found moment${if (found == 1) "" else "s"} seen in your replays")
        if (judged.size < FEWEST) return r(BrainState.UNCHECKABLE, "${judged.size} of $found moments could be judged")
        val words = "within an inaccuracy at $within of ${judged.size} moments judged"
        return if (always) {
            if (missed == 0) r(BrainState.MEASURED, words) else r(BrainState.CONTRADICTED, "$words; it says always")
        } else {
            when {
                within * 2 > judged.size -> r(BrainState.MEASURED, words)
                missed * 2 >= judged.size -> r(BrainState.CONTRADICTED, "$words; most of the time it was not")
                else -> r(BrainState.UNCHECKABLE, words)
            }
        }
    }

    /**
     * The whole check: the moments, the choice at each, weighed by [judge] (`Review.judge` at the table's strength), and the
     * verdict. [records] are the kept replays by id.
     */
    fun run(p: Play, deck: String, records: List<Pair<String, DuelRecord>>, catalog: DuelCatalog, seed: Long, judge: (DuelGame, Decision) -> Judged, cancelled: () -> Boolean = { false }): Reading {
        val byId = records.toMap()
        val found = moments(p, deck, records, catalog, seed)
        val outcomes = ArrayList<Outcome>()
        for (m in found) {
            if (cancelled()) break
            val record = byId.getValue(m.replay)
            val d = choiceAt(p, m, record, catalog)
            outcomes += outcome(m, d?.let { judge(DuelGame.of(record), it) })
        }
        // Said only when every moment was looked at: a check that was stopped has not read the others (B103).
        if (found.isNotEmpty() && outcomes.size == found.size && outcomes.none { it.why != "its choice is not a move there" }) {
            return Reading(BrainState.UNCHECKABLE, "its choice does not read as a move at any moment (write it as a typed move, e.g. \"s h2 m3\")", found.size, 0, 0)
        }
        return verdict(always(p), found.size, outcomes)
    }
}

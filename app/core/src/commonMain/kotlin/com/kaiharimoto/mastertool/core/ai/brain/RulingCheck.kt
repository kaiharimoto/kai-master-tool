package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.Play

/**
 * W.2b: a RULING entry (`W.md` §4.2). Shown with its source when one is YGOrganization's (Konami's OCG Q&A, said with the
 * OCG caveat) or Yugipedia's; checked only by an engine position — its steps and end board, played on the effects engine
 * as a line's are ([LineReach]), reaching on every hand that decided, and at least half of its hands deciding, as a line is
 * asked ([LineReach.verdict]). A position that does not reach is never a
 * contradiction: the engine may not encode the ruling.
 */
object RulingCheck {
    data class Reading(val state: BrainState, val why: String)

    /** The entry's source that a ruling may rest on, and whether it is the OCG's. */
    fun source(p: Play): Pair<String, Boolean>? = p.sources.firstNotNullOfOrNull { s ->
        val r = s.ref.lowercase()
        when {
            "ygorganization" in r || "ygorg" in r -> s.ref to true
            "yugipedia" in r -> s.ref to false
            else -> null
        }
    }

    /** Whether the entry names a position to play: steps and an end board. */
    fun hasPosition(p: Play): Boolean = p.steps.isNotEmpty() && p.endBoard.isNotBlank()

    /** The entry's state, from its source and [ran], its position played (null when it names none). */
    fun read(p: Play, ran: LineReach.Reading?): Reading {
        val src = source(p)
        val sourced = src?.let { (ref, ocg) -> ref + if (ocg) " (Konami's OCG ruling: the TCG may differ)" else "" }
        val verdict = (ran as? LineReach.Reading.Ran)?.let { LineReach.verdict(it, conditional = false) }
        if (ran is LineReach.Reading.Ran && verdict == LineReach.Verdict.ALL) {
            return Reading(BrainState.CHECKED, "an engine position plays it (${ran.followed} of ${ran.decided} hands)" + (sourced?.let { "; $it" } ?: ""))
        }
        val engine = when (ran) {
            null -> ""
            is LineReach.Reading.Uncheckable -> "; its position cannot be played (${ran.why})"
            is LineReach.Reading.Ran -> if (verdict == LineReach.Verdict.TOO_FEW) "; too few hands of its position decided to say (${ran.decided} of ${ran.hands})"
            else "; its position did not play out on the engine (${ran.followed} of ${ran.decided}), which may not encode this ruling"
        }
        return if (sourced != null) Reading(BrainState.SHOWN, sourced + engine)
        else Reading(BrainState.SAID, "no YGOrganization or Yugipedia source" + engine)
    }
}

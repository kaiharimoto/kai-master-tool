package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.playbook.Playbook

/**
 * When a sleep is suggested (W.3e; `W.md` §8.1): the deck changed since the last sleep, about [NEW] entries are new or
 * changed since it, or a week has passed with anything learned since. A suggestion is a line the person reads beside the
 * deck's brain, never a sleep started alone (kai, 2026-11-30: suggested and started by hand, or on a rhythm the person
 * says yes to).
 */
object SleepSuggest {
    const val NEW = 30
    const val WEEK = 7 * SleepFind.DAY

    fun why(last: SleepRecord?, book: Playbook, deckPrint: String, now: Long): String? {
        if (last == null) return if (book.entries.size >= NEW) "${book.entries.size} entries and no sleep yet" else null
        val since = book.entries.count { it.updatedAt > last.at }
        return when {
            deckPrint.isNotEmpty() && last.deckPrint.isNotEmpty() && deckPrint != last.deckPrint -> "the deck changed since sleep ${last.n}"
            since >= NEW -> "$since entries new or changed since sleep ${last.n}"
            now - last.at >= WEEK && since > 0 -> "a week since sleep ${last.n}, with $since entries learned since"
            else -> null
        }
    }
}

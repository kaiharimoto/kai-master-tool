package com.kaiharimoto.mastertool.core.ai.crew

/**
 * What this desk does not know of a conversation's start (the review of G2, C, decided as (b) on 2026-12-08): it was not begun
 * here (before this build kept the mark, or on another device), or its file arrived from another device. A value of its own,
 * never one of [Taint]'s sources: crew review and Heavy Swarm read real outside reads alone, as on 1.2.20, and only Claude at
 * the desk — the envelope of Ai's messages, a turn's hold, the operator's Keep — reads this beside them, through [forClaude].
 * Kept in a conversation's `outside.json` by its [name], under the `@unknown` key.
 */
enum class Unwatched(val words: String) {
    NOT_BEGUN_HERE("unknown: not begun on this desk"),
    ARRIVED("unknown: it arrived from another device"),
    ;

    companion object {
        /** The one place the two meet: what Claude reads as a conversation's taint — its real [taint], then each unknown. */
        fun forClaude(taint: List<String>, unknown: Set<Unwatched>): List<String> =
            Taint.add(taint, entries.filter { it in unknown }.map { it.words })

        /** A stored [name] read back; a name a newer build wrote is not known here, and dropped. */
        fun named(name: String): Unwatched? = entries.firstOrNull { it.name == name }
    }
}

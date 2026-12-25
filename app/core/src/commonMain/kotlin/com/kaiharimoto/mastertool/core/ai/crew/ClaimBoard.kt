package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable

/**
 * What a task may write, or read, declared at its spawn (Phase O, O.4a; `O.md` §8.5): one writer a thing. A resource is
 * `deck:<id>`, `playbook:<deck>`, `guide:<deck>`, `notes:<deck>` (its notes file, O.4b), `brain:<deck>`, `web:<id>`, `world:<id>/<path>`, `effects:<card>`,
 * `prefs` or `ui`.
 */
@Serializable
data class Claim(val resource: String, val write: Boolean = false) {
    override fun toString(): String = (if (write) "write " else "read ") + resource

    companion object {
        private val KINDS = setOf("deck", "playbook", "guide", "notes", "brain", "web", "world", "effects")
        private val WHOLE = setOf("prefs", "ui")

        /** Whether [whole] is [part], or a thing it is inside of: a World and a file of it (B405). */
        fun covers(whole: String, part: String): Boolean = whole == part || part.startsWith("$whole/")

        /** Whether [resource] names a thing a claim can hold. */
        fun valid(resource: String): Boolean {
            if (resource in WHOLE) return true
            val kind = resource.substringBefore(':', "")
            val rest = resource.substringAfter(':', "")
            return kind in KINDS && rest.isNotBlank() && rest.none { it.isWhitespace() }
        }

        /** "write playbook:d1" or "playbook:d1" (a read); null when it names no resource. */
        fun parse(word: String): Claim? {
            val w = word.trim()
            val write = w.startsWith("write ")
            val r = w.removePrefix("write ").removePrefix("read ").trim()
            return if (valid(r)) Claim(r, write) else null
        }
    }
}

/**
 * Who holds which claims now, across every crew and the app's own learning jobs (O.4a): **one write claim a resource**;
 * a read never blocks and is never blocked. A second writer waits its turn or is refused, as its asker said. Holders are
 * named by the asker (`<crew>/<task>`, `sleep/<deck>#n`). Pure and shared; the app keeps one.
 *
 * Deadlocks closed (the review of deba05f8):
 * - **all or nothing**: a holder's claims are granted together or not at all, so two asking for {A, B} and {B, A} never
 *   each hold one and wait on the other;
 * - **a starter's claim is shared** with the task it started ([take]'s `shares`): one line of work, and the starter's
 *   report carries the child's writes — never a child waiting on the task that waits on it;
 * - **a leaked claim is let go**: a waiter looks again every [RECHECK_MS], and a holder no longer [alive] (ended, or in no
 *   crew) is released and said ([onLeak]).
 */
class ClaimBoard(
    private val alive: suspend (String) -> Boolean = { true },
    private val onLeak: suspend (String) -> Unit = {},
) {
    private val mutex = Mutex()
    private val held = LinkedHashMap<String, List<Claim>>()
    private val changed = MutableStateFlow(0)

    /** The first write in the way of [holder] taking [claims] — its resource and holder — ignoring [shares]. Under the lock. */
    private fun conflict(holder: String, claims: List<Claim>, shares: Set<String>): Pair<String, String>? {
        for (c in claims.filter { it.write }) {
            val other = held.entries.firstOrNull { (h, cs) -> h != holder && h !in shares && cs.any { it.write && (Claim.covers(it.resource, c.resource) || Claim.covers(c.resource, it.resource)) } }
            if (other != null) return c.resource to other.key
        }
        return null
    }

    /** What would stand in the way now — the resource and its holder — without taking anything. */
    suspend fun blocker(holder: String, claims: List<Claim>, shares: Set<String> = emptySet()): Pair<String, String>? =
        mutex.withLock { conflict(holder, claims, shares) }

    /**
     * Takes [claims] for [holder], all together: at once when free (a writer in [shares] is no obstacle); else, when [wait],
     * after [onWait] is told why, once the way is clear; else refused with why. Null when taken.
     */
    suspend fun take(holder: String, claims: List<Claim>, wait: Boolean, shares: Set<String> = emptySet(), onWait: suspend (String) -> Unit = {}): String? {
        var said = false
        while (true) {
            val seen = changed.value
            val (resource, by) = mutex.withLock {
                conflict(holder, claims, shares).also { if (it == null) held[holder] = claims }
            } ?: return null
            if (!alive(by)) {
                // Its holder ended without letting go, or belongs to no crew: released, and said.
                mutex.withLock { held.remove(by) }
                onLeak(by)
                changed.update { it + 1 }
                continue
            }
            val why = "$resource is being written by $by"
            if (!wait) return why
            if (!said) {
                onWait(why)
                said = true
            }
            withTimeoutOrNull(RECHECK_MS) { changed.first { it != seen } }
        }
    }

    suspend fun release(holder: String) {
        val had = mutex.withLock { held.remove(holder) != null }
        if (had) changed.update { it + 1 }
    }

    suspend fun holders(): Map<String, List<Claim>> = mutex.withLock { LinkedHashMap(held) }

    companion object {
        const val RECHECK_MS = 5_000L
    }
}

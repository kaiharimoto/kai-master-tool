package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable

/**
 * What a task may write, or read, declared at its spawn (Phase O, O.4a; `O.md` §8.5): one writer a thing. A resource is
 * `deck:<id>`, `playbook:<deck>`, `guide:<deck>`, `brain:<deck>`, `web:<id>`, `world:<id>/<path>`, `effects:<card>`,
 * `prefs` or `ui`.
 */
@Serializable
data class Claim(val resource: String, val write: Boolean = false) {
    override fun toString(): String = (if (write) "write " else "read ") + resource

    companion object {
        private val KINDS = setOf("deck", "playbook", "guide", "brain", "web", "world", "effects")
        private val WHOLE = setOf("prefs", "ui")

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
 * named by the asker (`<crew>/<task>`, `sleep/<deck>`). Pure and shared; the app keeps one.
 */
class ClaimBoard {
    private val mutex = Mutex()
    private val held = LinkedHashMap<String, List<Claim>>()
    private val changed = MutableStateFlow(0)

    /** What stands in the way of [holder] taking [claims], in words; null when nothing does. Under the lock. */
    private fun conflict(holder: String, claims: List<Claim>): String? {
        for (c in claims.filter { it.write }) {
            val other = held.entries.firstOrNull { (h, cs) -> h != holder && cs.any { it.write && it.resource == c.resource } }
            if (other != null) return "${c.resource} is being written by ${other.key}"
        }
        return null
    }

    /** What would stand in the way now, without taking anything. */
    suspend fun blocker(holder: String, claims: List<Claim>): String? = mutex.withLock { conflict(holder, claims) }

    /**
     * Takes [claims] for [holder]: at once when free; else, when [wait], after [onWait] is told why, once the way is clear;
     * else refused with why. Null when taken.
     */
    suspend fun take(holder: String, claims: List<Claim>, wait: Boolean, onWait: suspend (String) -> Unit = {}): String? {
        var said = false
        while (true) {
            val seen = changed.value
            val why = mutex.withLock {
                conflict(holder, claims).also { if (it == null) held[holder] = claims }
            } ?: return null
            if (!wait) return why
            if (!said) {
                onWait(why)
                said = true
            }
            changed.first { it != seen }
        }
    }

    suspend fun release(holder: String) {
        val had = mutex.withLock { held.remove(holder) != null }
        if (had) changed.update { it + 1 }
    }

    suspend fun holders(): Map<String, List<Claim>> = mutex.withLock { LinkedHashMap(held) }
}

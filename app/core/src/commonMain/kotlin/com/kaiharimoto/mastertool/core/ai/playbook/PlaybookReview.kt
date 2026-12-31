package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import kotlinx.serialization.json.Json

/**
 * What a session that teaches Ai wrote in a deck's playbook, for its review's Keep or Undo all: a [MemoryChange] of the
 * playbook's own file, each entry whole as the session left it and as it stood before. The playbook in words beside it is drawn
 * from the data, so an Undo of the words alone changed nothing Ai reads.
 *
 * A check the app ran on an entry, and the time it was written, are no change of the session's: only the entry's words are.
 */
object PlaybookReview {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    /** Whether [path] is a playbook's file. */
    fun isPath(path: String): Boolean = path.startsWith("${PlaybookPaths.DIR}/") && path.endsWith(".json")

    /** What the session made of [before]: null when it is [after] in every entry's words. */
    fun change(before: Playbook, after: Playbook): MemoryChange? {
        val was = before.entries.associateBy { it.id }
        val now = after.entries.associateBy { it.id }
        val moved = (was.keys + now.keys).filter { words(was[it]) != words(now[it]) }
        return of(before.deckId, moved.mapNotNull { now[it] }, moved.mapNotNull { was[it] })
    }

    /**
     * [changes], one after another, as one, and only what of it still stands in [now]: an entry somebody else changed since is
     * theirs, one written and taken out again is neither. Null where the playbook does not read just now: then all of it is listed.
     */
    fun net(deck: String, changes: List<MemoryChange>, now: Playbook?): MemoryChange? {
        val was = LinkedHashMap<String, Play?>()
        val left = LinkedHashMap<String, Play?>()
        for (c in changes) {
            val removed = c.removed.mapNotNull(::read).associateBy { it.id }
            val added = c.added.mapNotNull(::read).associateBy { it.id }
            for (id in removed.keys + added.keys) {
                if (id !in was) was[id] = removed[id]
                left[id] = added[id]
            }
        }
        val stands = was.keys.filter { words(was[it]) != words(left[it]) && (now == null || words(now.entry(it)) == words(left[it])) }
        return of(deck, stands.mapNotNull { left[it] }, stands.mapNotNull { was[it] })
    }

    /** A playbook with a session's writes taken back, and the entries left as they are because somebody changed them since. */
    data class Reverted(val book: Playbook, val left: List<Play>)

    /** [now] with [change] taken back, entry by entry: nothing else in it is touched. [at] stamps what was put back, so that it stands on every device. */
    fun revert(now: Playbook, change: MemoryChange, at: Long): Reverted {
        val was = change.removed.mapNotNull(::read).associateBy { it.id }
        val added = change.added.mapNotNull(::read).associateBy { it.id }
        val left = ArrayList<Play>()
        var entries = now.entries
        for (id in added.keys + was.keys) {
            val here = entries.firstOrNull { it.id == id }
            val before = was[id]?.copy(updatedAt = at)
            when {
                words(here) != words(added[id]) -> left += here ?: added.getValue(id)
                before == null -> entries = entries.filter { it.id != id }
                here == null -> entries = entries + before
                else -> entries = entries.map { if (it.id == id) before else it }
            }
        }
        return Reverted(now.copy(entries = entries, forwards = now.forwards - was.keys), left)
    }

    /** One of a change's entries as the review shows it. */
    fun line(entry: String): String = read(entry)?.let(PlaybookSearch::line) ?: entry

    private fun of(deck: String, added: List<Play>, removed: List<Play>): MemoryChange? =
        MemoryChange(PlaybookPaths.of(deck), added.map(::write), removed.map(::write)).takeUnless { it.isEmpty }

    /** What an entry says, its check and its time aside. */
    private fun words(p: Play?): Play? = p?.copy(check = null, updatedAt = 0)

    private fun write(p: Play): String = json.encodeToString(Play.serializer(), p)

    private fun read(entry: String): Play? = runCatching { json.decodeFromString(Play.serializer(), entry) }.getOrNull()
}

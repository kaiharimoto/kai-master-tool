package com.kaiharimoto.mastertool.core.sync

import kotlinx.serialization.Serializable

/** A thing as it was here when it was about to go: its content's hash, and when it was last changed. One put back since is another. */
@Serializable
data class Was(val hash: String, val at: Long) {
    companion object {
        fun of(item: LocalItem) = Was(item.hash, item.at)
    }
}

/**
 * One line of what came in a sync that has not ended (B551): the library it is of by its mark, what came or is about to go, and when the
 * state it is laid over was agreed. [was] is what was about to go, as it was (B1285). An app of before reads it as a [SyncState] and passes
 * over the rest.
 */
@Serializable
data class Taken(
    val device: String,
    val items: Map<String, Version> = emptyMap(),
    val lastSync: Long = 0,
    val was: Map<String, Was> = emptyMap(),
)

/** What came in a sync that ended early, laid over what was last agreed. The Rust app's is `neue_core::sync::taken`. */
object SyncTaken {
    /** A deletion that was written down before it was done, and may not have been. */
    class Undone(val was: Was, val said: Version, val before: Version?)

    class Over(val state: SyncState, val undone: Map<String, Undone>)

    /**
     * [taken] laid over [state], and which deletions of it may not have been done. The last word on a thing is what is here, though it be
     * the older: an older deletion, met while the list with the newer edit was away. One left behind once the state was written, or of an
     * app that did not say which it was laid over, says only what is newer.
     */
    fun over(state: SyncState, taken: List<Taken>): Over {
        val items = state.items.toMutableMap()
        val undone = LinkedHashMap<String, Undone>()
        for (line in taken) for ((path, version) in line.items) {
            val known = items[path]
            if (known != null && line.lastSync != state.lastSync && !version.newerThan(known)) continue
            val earlier = undone.remove(path)
            // Said twice of the very same, it was not done the first time either. One that does not say what was to go was done.
            line.was[path]?.let { undone[path] = Undone(it, version, if (earlier?.was == it) earlier.before else known) }
            items[path] = version
        }
        return Over(if (items == state.items) state else state.copy(items = items), undone)
    }

    /**
     * What was agreed, where of [undone] the very thing that was to go is here still. The app ended between the word and the deed: it is
     * as if it had not been said, and what is to become of it is asked again. One that is here as something else was made or put back
     * since, and stays.
     */
    fun stands(items: Map<String, Version>, undone: Map<String, Undone>, snapshot: Map<String, LocalItem>): Map<String, Version> {
        val again = undone.filter { (path, one) -> items[path] == one.said && snapshot[path]?.let(Was::of) == one.was }
        if (again.isEmpty()) return items
        val out = items.toMutableMap()
        again.forEach { (path, one) -> if (one.before != null) out[path] = one.before else out.remove(path) }
        return out
    }
}

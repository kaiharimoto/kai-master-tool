package com.kaiharimoto.mastertool.core.sync

import kotlinx.serialization.Serializable

/**
 * Two devices can publish independently from the same base before either sees the other's manifest.
 * [seen] records the last incorporated edit per writer. [bases] keeps a short list of recent blob hashes
 * for finding a common ancestor. A missing or older ancestor falls back to a conservative two-way merge.
 */
@Serializable
data class GuideHistory(
    val seen: Map<String, Long> = emptyMap(),
    val bases: List<String> = emptyList(),
) {
    fun includes(version: Version): Boolean = (seen[version.device] ?: Long.MIN_VALUE) >= version.at

    companion object {
        fun after(vararg parents: Version?): GuideHistory {
            val seen = mutableMapOf<String, Long>()
            fun record(device: String, at: Long) {
                if (at > (seen[device] ?: Long.MIN_VALUE)) seen[device] = at
            }
            val versions = parents.filterNotNull().distinct()
            for (v in versions) {
                record(v.device, v.at)
                v.guide?.seen?.forEach { (device, at) -> record(device, at) }
            }
            val hashes = versions.mapNotNull { it.content } + versions.flatMap { it.guide?.bases.orEmpty() }
            return GuideHistory(seen, hashes.distinct().take(16))
        }

        fun diverge(a: Version, b: Version): Boolean =
            a.guide != null && b.guide != null && a.content != b.content && !a.guide.includes(b) && !b.guide.includes(a)

        /** If the manifest write succeeded but saving the local state failed, our edit is already published.
         * Treating it as another device's change would merge it into a later edit a second time. */
        fun resume(state: Map<String, Version>, published: Manifest?, snapshot: Map<String, LocalItem>): Map<String, Version> {
            if (published == null) return state
            val out = state.toMutableMap()
            for ((path, version) in published.items) {
                val before = state[path] ?: continue
                val here = snapshot[path] ?: continue
                if (version.device != published.device || version.guide == null || InboundPath.guideDeck(path) == null) continue
                if (version.newerThan(before) && version.guide.includes(before) && here.hash != before.content) out[path] = version
            }
            return out
        }

        /** A second device's older, simultaneous publication can be hidden behind our own newer manifest. */
        fun peers(manifests: List<Manifest>, state: Map<String, Version>): Map<String, Version> {
            val latest = Sync.latest(manifests).toMutableMap()
            for ((path, ours) in state) {
                if (ours.guide == null || InboundPath.guideDeck(path) == null) continue
                val winner = latest[path] ?: continue
                if (winner != ours) {
                    // A stale listing after our last successful write must not roll the book back.
                    if (ours.guide.includes(winner)) latest[path] = ours
                    continue
                }
                val other = manifests.mapNotNull { it.items[path] }.filter { diverge(ours, it) }
                    .maxWithOrNull(compareBy<Version> { it.at }.thenBy { it.device })
                if (other != null) latest[path] = other
            }
            return latest
        }
    }
}

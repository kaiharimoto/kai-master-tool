package com.kaiharimoto.mastertool.core.sync

import kotlinx.serialization.Serializable

/**
 * Two devices can publish independently from the same base before either sees the other's manifest.
 * [seen] records the last incorporated edit per writer. [bases] keeps a short list of recent blob hashes
 * for finding a common ancestor. A missing or older ancestor falls back to a conservative two-way merge.
 *
 * A guide always had one. Everything else that travels has one since B900 (`docs/rust/BUGS.md`): until then the newer of two such
 * edits was taken whole and the other was gone. An app of before writes none for it, and what it made is read as it always was. It
 * hands on the ones it is sent.
 */
@Serializable
data class GuideHistory(
    val seen: Map<String, Long> = emptyMap(),
    val bases: List<String> = emptyList(),
) {
    fun includes(version: Version): Boolean = (seen[version.device] ?: Long.MIN_VALUE) >= version.at

    private val untold: Long get() = seen[UNTOLD] ?: Long.MIN_VALUE

    companion object {
        /** How much of a hash stands for it in what is no guide, of which there are thousands in a device's list. */
        private const val SHORT = 12

        /** How many ancestors a version names. */
        private const val BASES = 16

        /**
         * Where [seen] says when the last edit without a history was made that this one was made over. What was made before that
         * is not known: it may be in this one or not.
         */
        private const val UNTOLD = ""

        /** The history of an edit of [path] made over them. */
        fun of(path: String, vararg parents: Version?): GuideHistory {
            val out = after(*parents)
            if (InboundPath.guideDeck(path) != null) return out
            val untold = parents.filterNotNull().filter { it.guide == null }.maxOfOrNull { it.at }
            val seen = if (untold == null || untold <= out.untold) out.seen else out.seen + (UNTOLD to untold)
            return GuideHistory(seen, ancestors(path, parents.filterNotNull()))
        }

        /**
         * What an edit made over [parents] came from, each before what it was made of itself: the newest parent's own line, and each
         * other's laid into it. The first that two such lists share is then the last thing both had (B901).
         */
        private fun ancestors(path: String, parents: List<Version>): List<String> {
            val out = ArrayList<String>()
            for (v in parents.sortedWith(compareByDescending<Version> { it.at }.thenByDescending { it.device })) {
                var before = out.size
                // One that went back to an earlier content names it twice: the later of the two is where it stands.
                val line = (listOfNotNull(name(path, v)) + v.guide?.bases.orEmpty().map { it.take(SHORT) }).distinct()
                for (hash in line.asReversed()) {
                    val there = out.indexOf(hash)
                    if (there >= 0) before = there else out.add(before, hash)
                }
            }
            return out.take(BASES)
        }

        /**
         * Whether [ours], which this device agreed, and [theirs] were made without each other. Of what is no guide it is said only
         * where it is sure: neither was made over something without a history that may have held the other.
         */
        fun apart(path: String, ours: Version, theirs: Version): Boolean =
            diverge(ours, theirs) && (InboundPath.guideDeck(path) != null || theirs.at > ours.guide!!.untold && ours.at > theirs.guide!!.untold)

        /** What a version's content is called among the ancestors of [path]. */
        fun name(path: String, v: Version): String? = if (InboundPath.guideDeck(path) != null) v.content else v.content?.take(SHORT)

        /**
         * Whether [one], whose content [other] was made of, is that content made again: the other was made of something newer that
         * both came from too, so whoever made this went back to what stood before, and it is an edit like any.
         */
        fun goneBack(path: String, one: Version, other: Version): Boolean {
            val own = name(path, one)
            val ones = one.guide?.bases ?: return false
            return other.guide?.bases.orEmpty().takeWhile { it != own }.any { it in ones }
        }

        /**
         * The contents both were made of, the newest first, where the short lists still say. What is no guide may be the other's
         * ancestor itself, by its content, but not where it went back to that one: what it went back from is the newer of the two.
         */
        fun common(path: String, ours: Version, theirs: Version): List<String> {
            val own = InboundPath.guideDeck(path) == null
            fun line(v: Version) = listOfNotNull(name(path, v).takeIf { own }) + v.guide?.bases.orEmpty()
            val held = line(theirs)
            return line(ours).drop(if (own && goneBack(path, ours, theirs)) 1 else 0).filter { it in held }
        }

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
            return GuideHistory(seen, hashes.distinct().take(BASES))
        }

        fun diverge(a: Version, b: Version): Boolean =
            a.guide != null && b.guide != null && a.content != b.content && !a.guide.includes(b) && !b.guide.includes(a)

        /** If the manifest write succeeded but saving the local state failed, our edit is already published.
         * Treating it as another device's change would merge it into a later edit a second time. Only for a list [published] by a sync
         * that ended there ([SyncLocal.published]): a device put back to an older copy of itself finds a newer list of its own too, and
         * what it lacks of that was never taken out (r62-book's lost games). */
        fun resume(state: Map<String, Version>, published: Manifest?, snapshot: Map<String, LocalItem>): Map<String, Version> {
            if (published == null) return state
            val out = state.toMutableMap()
            for ((path, version) in published.items) {
                val before = state[path] ?: continue
                val here = snapshot[path] ?: continue
                if (version.device != published.device || version.guide == null) continue
                if (version.newerThan(before) && version.guide.includes(before) && here.hash != before.content) out[path] = version
            }
            return out
        }

        /**
         * A second device's older, simultaneous publication can be hidden behind our own newer manifest. [me] is this device: it
         * answers for what it made itself, and what it took from another is that one's to answer for. A guide's edits it answers
         * for whoever made them.
         */
        fun peers(manifests: List<Manifest>, state: Map<String, Version>, me: String = ""): Map<String, Version> {
            val latest = Sync.latest(manifests).toMutableMap()
            for ((path, ours) in state) {
                if (ours.guide == null) continue
                val winner = latest[path] ?: continue
                if (winner != ours) {
                    // A stale listing after our last successful write must not roll it back.
                    if (ours.guide.includes(winner)) latest[path] = ours
                    continue
                }
                if (InboundPath.guideDeck(path) == null && ours.device != me) continue
                val other = manifests.mapNotNull { it.items[path] }.filter { apart(path, ours, it) }
                    .maxWithOrNull(compareBy<Version> { it.at }.thenBy { it.device })
                if (other != null) latest[path] = other
            }
            return latest
        }
    }
}

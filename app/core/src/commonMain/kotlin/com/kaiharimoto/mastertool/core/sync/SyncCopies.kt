package com.kaiharimoto.mastertool.core.sync

/**
 * [place] as a sync sees it, without the broken copies of a device's list that a cloud's folder can leave beside it
 * ("d1f… (conflicted copy).json", "d1f… 2.json"; `docs/rust/BUGS.md`, B809). The engine stops at any list it cannot read, since one
 * still on its way is read a moment later. A copy that stays so would stop every sync for good, so after [TRIES] syncs, or an hour,
 * of the same bytes, sync goes on without it. It is never deleted.
 *
 * Nothing is lost by it. Only a copy is passed by, and only while the list it is a copy of is there and reads: a device's own list
 * that does not read still stops the sync. What a copy alone knew is as something that comes late, and a thing no list names is
 * never taken for deleted. Once its bytes are others it is looked at anew.
 *
 * One is made for each sync. [tried] is what the last one [keep]s, a line a copy: the tries, when the first was, the sum of what it
 * held, and its name. The Rust app reads the same lines (`neue-pages/src/sync/copies.rs`).
 */
class SyncCopies(
    private val place: SyncStore,
    private val now: Long,
    private val tried: String,
    private val keep: (String) -> Unit,
) : SyncStore by place {
    private data class Tried(val tries: Int, val first: Long, val sum: String, val name: String)

    /** The names passed by in this sync, once they are known: asked more than once, it is one try. */
    private var passed: Set<String>? = null

    /** The copies this sync is the first to go on without, to be said once. */
    var firstPassed: List<String> = emptyList()
        private set

    override suspend fun list(folder: String): List<String> {
        val names = place.list(folder)
        if (folder != Sync.DEVICES) return names
        val out = passed ?: pass(names).also { passed = it }
        return names.filter { it !in out }
    }

    /** Which of the lists [names] this sync goes on without, each unreadable one counted. */
    private suspend fun pass(names: List<String>): Set<String> {
        val was = tried.lines().mapNotNull(::kept)
        val now = mutableListOf<Tried>()
        val out = linkedSetOf<String>()
        for (name in names) {
            val own = names.filter { isCopyOf(name, it) }.ifEmpty { continue }
            // One that went away meanwhile is the engine's to meet.
            val held = place.read("${Sync.DEVICES}/$name")?.takeIf { SyncEngine.list(it) == null } ?: continue
            if (own.none { vouches(it) }) continue
            val sum = Sha256.hex(held)
            val known = was.firstOrNull { it.name == name && it.sum == sum } ?: Tried(0, this.now, sum, name)
            if (known.tries >= TRIES || this.now - known.first >= WAITS_MS) {
                if (known.tries <= TRIES) firstPassed += name
                out += name
                now += known.copy(tries = TRIES + 1)
            } else {
                now += known.copy(tries = known.tries + 1)
            }
        }
        if (now != was) keep(now.joinToString("") { "${it.tries} ${it.first} ${it.sum} ${it.name}\n" })
        return out
    }

    private fun kept(line: String): Tried? {
        val parts = line.split(' ', limit = 4)
        if (parts.size < 4) return null
        return Tried(parts[0].toIntOrNull() ?: return null, parts[1].toLongOrNull() ?: return null, parts[2], parts[3])
    }

    /** Whether [name] is that of the list [own] with more around it. A device's own name is one word, and never a short one. */
    private fun isCopyOf(name: String, own: String): Boolean {
        val device = own.removeSuffix(".json")
        return name != own && name.endsWith(".json") && own.endsWith(".json") && device.length > 8 &&
            device.all { it in 'a'..'z' || it in '0'..'9' || it == '-' } && device in name
    }

    /** Whether [own] is there, reads, and is the list of the device it is named after. */
    private suspend fun vouches(own: String): Boolean =
        place.read("${Sync.DEVICES}/$own")?.let(SyncEngine::list)?.device == own.removeSuffix(".json")

    companion object {
        /** How many syncs stop at one. */
        const val TRIES = 3

        /** How long they do at most. */
        const val WAITS_MS = 3_600_000L
    }
}

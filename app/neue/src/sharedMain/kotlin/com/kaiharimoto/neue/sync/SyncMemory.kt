package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.neue.ai.AiFiles
import java.io.File
import java.util.UUID

/**
 * What this device last agreed with the place it syncs to, in `<data>/sync` ([dir]): the state, and which place it was.
 *
 * What was agreed holds only for the library it was agreed with. Against another, each deck that one lacks would read as
 * deleted here, and would be deleted on every other device. Two things tell the library, each asked anew every time, so that
 * neither the app ending at the wrong moment nor a write that failed can leave the old agreement standing:
 *
 * - **A mark** (B183), random and new with each agreement, kept in the library and beside the state. A database that was
 *   deleted, or an older copy put in its place, has none or an old one.
 * - **The names of the libraries and documents set aside** as damaged (B519, B643): [aside] now, and those known then.
 *
 * Where either differs this device meets the place afresh: it takes what is there and deletes nothing. The Rust app keeps
 * the same files and the same row, by the same rule (`neue_pages::sync::memory`).
 */
internal class SyncMemory(private val dir: File, private val library: Library, private val aside: () -> List<String>) {
    /** Where the library keeps its mark; [SyncMark] for the app's own. */
    interface Library {
        suspend fun mark(): String?
        suspend fun mark(next: String)
    }

    private val stateFile = File(dir, "state.json")
    private val placeFile = File(dir, "place.txt")
    private val asideFile = File(dir, "aside.txt")
    private val markFile = File(dir, "library.txt")

    /** The state as `state.json` holds it, read or written last. */
    var onDisk: SyncState? = null
        private set

    /** The broken copies of a device's list that syncs stopped at or go on without, as `SyncCopies` wrote them last. */
    var copies: String
        get() = File(dir, COPIES).readTextOrNull().orEmpty()
        // One that cannot be written down is only tried again.
        set(value) { runCatching { AiFiles(dir).write(COPIES, value) } }

    /** The libraries set aside when the state was last [read]: one set aside since is not of the library that sync was made with. */
    private var known: List<String> = emptyList()

    /** The library's mark at that moment, for the same reason. */
    private var was: String = ""

    /** Whether what is on disk was agreed with [where], by the library that is here now. */
    suspend fun holds(where: String): Boolean =
        placeFile.readTextOrNull() == where && asideFile.readTextOrNull().orEmpty().lines().containsAll(aside()) && marked()

    /**
     * What an app before the mark agreed has none, and holds by the rest. A mark that cannot be read is no library's, and an
     * empty one in the library is the Rust app's word for one that was put back: it has agreed nothing.
     */
    private suspend fun marked(): Boolean {
        val own = library.mark()
        if (own == "") return false
        return !markFile.exists() || own != null && markFile.readTextOrNull() == own
    }

    /** Whether it [holds] and has its mark: nothing is to be written while nothing changed. */
    suspend fun settled(where: String): Boolean = markFile.exists() && holds(where)

    /** What was agreed with [where]; a device moved to another store has agreed nothing with it yet, and keeps its name. */
    suspend fun read(where: String, newDevice: () -> String): SyncState {
        known = aside()
        val holds = holds(where)
        // One with none is given one now: a library that is gone by the end has none either.
        was = library.mark()?.takeIf { it.isNotEmpty() } ?: newMark().also { library.mark(it) }
        val stored = runCatching { Sync.json.decodeFromString(SyncState.serializer(), stateFile.readText()) }.getOrNull()
        onDisk = stored
        return if (stored != null && stored.device.isNotBlank() && holds) stored
        else SyncState(stored?.device?.takeIf { it.isNotBlank() } ?: newDevice(), lastSync = 0)
    }

    suspend fun write(state: SyncState, where: String) {
        val files = AiFiles(dir)
        val next = newMark()
        // The place goes first and comes back last: cut short in between, the next sync meets it afresh.
        files.write(placeFile.name, "")
        files.write(stateFile.name, Sync.json.encodeToString(SyncState.serializer(), state))
        if (known.isNotEmpty()) files.write(asideFile.name, known.joinToString("\n"))
        files.write(markFile.name, next)
        // Another library than the sync was made with keeps its own mark, and so what was agreed is not its.
        if (library.mark() == was) library.mark(next)
        files.write(placeFile.name, where)
        onDisk = state
    }

    private fun newMark() = UUID.randomUUID().toString()

    private fun File.readTextOrNull() = runCatching { readText() }.getOrNull()

    private companion object {
        const val COPIES = "copies.txt"
    }
}

/** The mark's row in the app's database. */
internal class SyncMark(private val preferences: PreferencesRepository) : SyncMemory.Library {
    override suspend fun mark(): String? = preferences.syncMark()
    override suspend fun mark(next: String) = preferences.syncMark(next)
}

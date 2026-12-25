package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.neue.ai.AiFiles
import java.io.File

/**
 * What this device last agreed with the place it syncs to, in `<data>/sync` ([dir]): the state, and which place it was.
 *
 * What was agreed holds only for the library it was agreed with. One set aside as damaged (B519) took its decks along, and
 * against the old agreement each would read as deleted here, and would be deleted on every other device. So the names of
 * the libraries set aside ([aside]) are kept beside it, and while there is one it does not know, this device meets the place
 * afresh: it takes what is there and deletes nothing. That is asked of the files each time, so neither the app ending at the
 * wrong moment nor a write that failed can leave the old agreement standing.
 */
internal class SyncMemory(private val dir: File, private val aside: () -> List<String>) {
    private val stateFile = File(dir, "state.json")
    private val placeFile = File(dir, "place.txt")
    private val asideFile = File(dir, "aside.txt")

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

    /** Whether what is on disk was agreed with [where], by the library that is here now. */
    fun holds(where: String): Boolean =
        placeFile.readTextOrNull() == where && asideFile.readTextOrNull().orEmpty().lines().containsAll(aside())

    /** What was agreed with [where]; a device moved to another store has agreed nothing with it yet, and keeps its name. */
    fun read(where: String, newDevice: () -> String): SyncState {
        known = aside()
        val stored = runCatching { Sync.json.decodeFromString(SyncState.serializer(), stateFile.readText()) }.getOrNull()
        onDisk = stored
        return if (stored != null && stored.device.isNotBlank() && holds(where)) stored
        else SyncState(stored?.device?.takeIf { it.isNotBlank() } ?: newDevice(), lastSync = 0)
    }

    fun write(state: SyncState, where: String) {
        val files = AiFiles(dir)
        val moved = !holds(where)
        // The place goes first and comes back last: cut short in between, the next sync meets it afresh.
        if (moved) files.write(placeFile.name, "")
        files.write(stateFile.name, Sync.json.encodeToString(SyncState.serializer(), state))
        if (moved) {
            if (known.isNotEmpty()) files.write(asideFile.name, known.joinToString("\n"))
            files.write(placeFile.name, where)
        }
        onDisk = state
    }

    private fun File.readTextOrNull() = runCatching { readText() }.getOrNull()

    private companion object {
        const val COPIES = "copies.txt"
    }
}

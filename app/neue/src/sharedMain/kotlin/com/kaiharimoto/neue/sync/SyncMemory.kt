package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncTaken
import com.kaiharimoto.mastertool.core.sync.Taken
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.sync.Was
import com.kaiharimoto.neue.ai.AiFiles
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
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
internal class SyncMemory(
    private val dir: File,
    private val library: Library,
    /** The folders its files lie in, each with a mark of its own; null where a test has none. */
    private val stores: SyncStores? = null,
    private val aside: () -> List<String>,
) {
    /** Where the library keeps its mark; [SyncMark] for the app's own. */
    interface Library {
        suspend fun mark(): String?
        suspend fun mark(next: String)
    }

    private val stateFile = File(dir, "state.json")
    private val placeFile = File(dir, "place.txt")
    private val asideFile = File(dir, "aside.txt")
    private val markFile = File(dir, "library.txt")

    /** What came in a sync that has not ended, a line each: what [write] has not written yet (B551). */
    private val takenFile = File(dir, "taken.jsonl")

    /** The times of this device's lists put into the store since [write] last was: those of syncs that ended before it, and this one's. */
    private val listsFile = File(dir, "lists.txt")

    /** The state as `state.json` holds it, read or written last. */
    var onDisk: SyncState? = null
        private set

    /** The broken copies of a device's list that syncs stopped at or go on without, as `SyncCopies` wrote them last. */
    var copies: String
        get() = runCatching { File(dir, COPIES).readText() }.getOrDefault("")
        // One that cannot be written down is only tried again.
        set(value) { runCatching { AiFiles(dir).write(COPIES, value) } }

    /** The libraries set aside when the state was last [read]: one set aside since is not of the library that sync was made with. */
    private var known: List<String> = emptyList()

    /** The library's mark at that moment, for the same reason. */
    private var was: String = ""

    /** Whether the sync goes on from what was agreed, and does not meet its place afresh. */
    private var goesOn = false

    /** Whether what is on disk was agreed with [where], by the library that is here now. */
    suspend fun holds(where: String): Boolean =
        placeFile.heldText() == where && asideFile.heldText().orEmpty().lines().containsAll(aside()) && marked()

    /**
     * What an app before the mark agreed has none, and holds by the rest. A mark that cannot be read is no library's, and an
     * empty one in the library is the Rust app's word for one that was put back: it has agreed nothing.
     */
    private suspend fun marked(): Boolean {
        val own = library.mark()
        if (own == "") return false
        return !markFile.exists() || own != null && own in markFile.heldText().orEmpty().lines()
    }

    /** Whether it [holds] and has its mark, and one alone: nothing is to be written while nothing changed. */
    suspend fun settled(where: String): Boolean =
        finished() && holds(where) && stores?.settled(onDisk?.items.orEmpty()) != false

    /** What was agreed with [where]; a device moved to another store has agreed nothing with it yet, and keeps its name. */
    suspend fun read(where: String, newDevice: () -> String): SyncState {
        known = aside()
        val holds = holds(where)
        // One with none is given one now: a library that is gone by the end has none either.
        was = library.mark()?.takeIf { it.isNotEmpty() } ?: newMark().also { library.mark(it) }
        val stored = stateFile.heldText()?.let { runCatching { Sync.json.decodeFromString(SyncState.serializer(), it) }.getOrNull() }
        onDisk = stored
        goesOn = stored != null && stored.device.isNotBlank() && holds
        undone = emptyMap()
        val state = if (stored != null && goesOn) resumed(stored)
            else SyncState(stored?.device?.takeIf { it.isNotBlank() } ?: newDevice(), lastSync = 0)
        return if (stores == null) state else state.copy(items = stores.begin(state.items))
    }

    /**
     * Keeps what was agreed with [where]. The library is written down by its mark and by the one it is to have until everything is, the
     * folders' marks too: ended anywhere in between, what was agreed holds still, and the next sync sees that it is to be done again. Met
     * afresh, what was edited here since would give way to what the place has. It is marked before the state is written: one that takes no
     * write has not kept what came either, and goes by what was agreed before. Where nothing held, the place goes first and comes back
     * last, and until then it is met afresh.
     */
    suspend fun write(state: SyncState, where: String) {
        val files = AiFiles(dir)
        val next = newMark()
        // One agreed before there were marks is held too, by the mark [read] gave the library: its place stays where it is.
        val held = holds(where) && library.mark() == was
        val finished = finished()
        // Read before anything is written: one that another program holds ends the sync here.
        val came = if (held) lines(was) else emptyList()
        if (held) files.write(markFile.name, "$was\n$next") else files.write(placeFile.name, "")
        carryOver(came, next)
        // The names are waited for before each word that is built on them (B1266): these before the library is another, the state before
        // the mark that says it is this one's, and that before what tells of the rest is let go.
        WholeFiles.settle(dir)
        // Another library than the sync was made with keeps its own mark, and so what was agreed is not its.
        if (library.mark() == was) library.mark(next)
        files.write(stateFile.name, Sync.json.encodeToString(SyncState.serializer(), state))
        WholeFiles.settle(dir)
        if (known.isNotEmpty()) files.write(asideFile.name, known.joinToString("\n"))
        if (!held) {
            files.write(markFile.name, "$was\n$next")
            files.write(placeFile.name, where)
        }
        stores?.write(onDisk?.items.orEmpty(), state.items, every = !finished)
        files.write(markFile.name, next)
        onDisk = state
        WholeFiles.settle(dir)
        ended()
    }

    /** The sync ended, and what it agreed is written down whole. */
    fun ended() {
        takenFile.delete()
        listsFile.delete()
    }

    /** This device's list that says [at] is about to be put into the store. Where that cannot be written down, it is not put there. */
    fun publishes(at: Long) {
        AiFiles(dir).write(listsFile.name, "${listsFile.heldText().orEmpty()}$at\n")
        // Its name too: the list at the place would else be taken for that of a device put back to an older copy.
        WholeFiles.settle(dir)
    }

    /** Whether the list that says [at] was put there by a sync that ended before [write]. */
    fun published(at: Long): Boolean = at.toString() in listsFile.heldText().orEmpty().lines()

    /** The deletions that were written down and may not have been done, of what [read] read. */
    var undone: Map<String, SyncTaken.Undone> = emptyMap()
        private set

    /**
     * What came whole in syncs that ended early, laid over [stored]: agreed all the same. A line cut off in the middle is passed over,
     * and so are those of another agreement: each says which library's it is by the mark it had.
     */
    private fun resumed(stored: SyncState): SyncState = SyncTaken.over(stored, lines(was)).also { undone = it.undone }.state

    /** What came for the library marked [mark]. */
    private fun lines(mark: String): List<Taken> = takenFile.heldText().orEmpty().lines()
        .mapNotNull { line -> line.ifBlank { null }?.let { runCatching { Sync.json.decodeFromString(Taken.serializer(), it) }.getOrNull() } }
        .filter { it.device == mark }

    private fun line(taken: Taken) = "\n" + Sync.json.encodeToString(Taken.serializer(), taken) + "\n"

    /** That each of [came] is as its version says, laid over the state as it is kept; and [gone], as it is before it goes. */
    private fun line(came: Map<String, Version>, gone: Map<String, Was> = emptyMap()) = line(Taken(was, came, onDisk?.lastSync ?: 0, gone))

    /**
     * What [came] for the library marked [was] written down for the mark it is to have too, before it has it: ended with the one and
     * without the state, it is still known for what came. All of it at once and on the disk: an edit's line there without that of the
     * deletion after it would say that this device deleted it (B907).
     */
    private fun carryOver(came: List<Taken>, next: String) {
        if (came.isNotEmpty()) append(came.joinToString("") { line(it.copy(device = next)) })
    }

    /** Each of [came] came as its version in the sync that [read] began. Not before something was agreed with its place: until then it is met afresh. */
    fun took(came: Map<String, Version>) {
        if (!goesOn || came.isEmpty()) return
        // One that cannot be written down is only as it was before.
        runCatching { takenFile.appendText(line(came)) }
    }

    /** [lines] behind what is there, their bytes waited for. */
    private fun append(lines: String) = FileOutputStream(takenFile, true).use { out ->
        out.write(lines.encodeToByteArray())
        out.fd.sync()
    }

    /** [path], which is as [gone] says, is about to go, as [version] says: on the disk before it does (B907). */
    fun deletes(path: String, version: Version, gone: Was?) {
        if (!goesOn) return
        try {
            append(line(mapOf(path to version), listOfNotNull(gone?.let { path to it }).toMap()))
            // Its name too, where it is the first line there is.
            WholeFiles.settle(dir)
        } catch (e: IOException) {
            throw SyncException("What was synced could not be written down on this device: ${e.message}", e)
        }
    }

    /**
     * As the app opens, before the person can put anything back: of what was about to go as it ended, all that is not [here] any more did
     * go, and that is written down. What is found there after this was made or put back since, whatever its sum and its time (B1285).
     */
    suspend fun began(here: suspend (String) -> Boolean) {
        if (!takenFile.exists()) return
        val mark = library.mark()?.takeIf { it.isNotEmpty() } ?: return
        val stored = runCatching { Sync.json.decodeFromString(SyncState.serializer(), stateFile.readText()) }.getOrNull() ?: return
        val lines = runCatching { lines(mark) }.getOrNull() ?: return
        val gone = SyncTaken.over(stored, lines).undone.filterNot { here(it.key) }
        if (gone.isNotEmpty()) append(line(Taken(mark, gone.mapValues { it.value.said }, stored.lastSync)))
    }

    /** Whether what was agreed is written down to its end: the library has one mark. */
    private fun finished() = markFile.heldText()?.lines()?.size == 1

    private fun newMark() = UUID.randomUUID().toString()

    private companion object {
        const val COPIES = "copies.txt"
    }
}

/**
 * The versions this device and its place had last, by the files in [dir], what came in a sync that has not ended with them; null where it
 * never synced. To be looked at alone: what a sync goes by is [SyncMemory.read]'s.
 */
internal fun lastSynced(dir: File): SyncState? {
    val stored = runCatching { Sync.json.decodeFromString(SyncState.serializer(), File(dir, "state.json").readText()) }.getOrNull() ?: return null
    val taken = runCatching { File(dir, "taken.jsonl").readLines() }.getOrDefault(emptyList()).filter { it.isNotBlank() }
        .mapNotNull { runCatching { Sync.json.decodeFromString(Taken.serializer(), it) }.getOrNull() }
    return SyncTaken.over(stored, taken).state
}

/** The mark's row in the app's database. */
internal class SyncMark(private val preferences: PreferencesRepository) : SyncMemory.Library {
    override suspend fun mark(): String? = preferences.syncMark()
    override suspend fun mark(next: String) = preferences.syncMark(next)
}

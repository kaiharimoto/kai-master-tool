package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.neue.ai.AiFiles
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import java.io.File
import java.util.TreeMap
import java.util.UUID

/**
 * The folders whose files travel, each with a mark: what the library's mark is for its decks ([SyncMemory]), a hidden file in the
 * folder is for its files. A folder that is gone, that the app made anew and empty as it opened, or an older copy put in its
 * place has not the mark of what was last agreed; then its files are met afresh, taken from the place and never deleted there, nor
 * is what was written since undone.
 *
 * A mark is in each folder the app itself never removes: what the person deletes in it leaves the mark ([Sync.STORE_MARK]), and is
 * deleted everywhere. One file that is gone cannot be told from one that was deleted. `sync/folders.json` has each folder's mark as
 * it was agreed; a folder that is not in it was agreed before there were marks, and holds. The Rust app keeps the same files by the
 * same rule (`neue_pages::sync::stores`).
 */
internal class SyncStores(private val data: File, private val dir: File) {
    private val agreedFile = File(dir, "folders.json")

    /** Each folder that was there as the sync began, by its mark; null where it could be given none. */
    private var began: Map<String, String?> = emptyMap()

    /** Those that are not the ones that agreed. */
    private var lost: Set<String> = emptySet()

    private fun markOf(folder: String): String? =
        File(File(data, folder), Sync.STORE_MARK).heldText()?.takeIf { it.isNotEmpty() }

    /** Whether [mark] is in the folder now. */
    private fun putMark(folder: String, mark: String): Boolean =
        runCatching { AiFiles(File(data, folder)).write(Sync.STORE_MARK, mark) }.isSuccess

    private fun newMark() = UUID.randomUUID().toString()

    /** Whether [mark] is one of [marks]: a folder is written down by two while it is marked anew. */
    private fun knows(marks: String?, mark: String?) = marks != null && mark != null && mark in marks.split(' ')

    private fun isThere(folder: String) = File(data, folder).isDirectory

    /**
     * The marks as they were agreed: none where there were none yet, and null where the file is there and says nothing that reads
     * (B1100). One that another program holds stops the sync before it begins ([heldText]).
     */
    private fun known(): Map<String, String>? {
        val text = agreedFile.heldText() ?: return emptyMap()
        return runCatching { Sync.json.decodeFromString(MARKS, text) }.getOrNull()
    }

    /** The same for what comes after: what is not known then is only marked anew. */
    private fun agreed(): Map<String, String> = runCatching { known() }.getOrNull().orEmpty()

    private fun keep(marks: Map<String, String>) = AiFiles(dir).write(agreedFile.name, Sync.json.encodeToString(MARKS, TreeMap(marks)))

    /**
     * Looks at each folder before anything in them is, and gives one that has no mark yet a mark: a folder that is another by the end is
     * known by it. What was agreed ([items]) before there were marks is marked and written down now, so that a folder that goes while
     * this sync runs is known even if it never ends. Answers what still holds of [items].
     */
    fun begin(items: Map<String, Version>): Map<String, Version> {
        val known = known()
        val agreed = known.orEmpty()
        val gone = agreed.filter { (folder, marks) -> !knows(marks, markOf(folder)) }.keys.toMutableSet()
        // Where the marks do not read, a folder that has none of its own went, and may stand there made anew: it would pass for one that
        // was emptied. One that has its mark is the one that agreed, and what was changed in it since is told on.
        if (known == null) gone += held(items).filter { markOf(it) == null }
        val unmarked = held(items).filter { it !in agreed }
        // A folder that is not there at all is lost whatever was agreed; but Forget everything took those in Ai's away whole, and never
        // Ai's own.
        gone += unmarked.filter { !isThere(it) && !(it.startsWith("ai/") && isThere("ai")) }
        val there = ROOTS.values.filter(::isThere).flatMap { root ->
            val inside = if (root !in SEVERAL) emptyList() else File(data, root).listFiles { f -> f.isDirectory && !f.name.startsWith(".") }.orEmpty()
                .map { it.name }.filter { NeueSyncLocal.known("${prefixOf(root)}$it/x.json") }
            listOf(root) + inside.map { "$root/$it" }
        }
        began = there.associateWith { folder -> markOf(folder) ?: newMark().takeIf { putMark(folder, it) } }
        lost = gone
        val first = if (known == null) emptyList() else unmarked.mapNotNull { folder -> began[folder]?.let { folder to it } }
        if (first.isNotEmpty()) keep(agreed + first)
        return if (gone.isEmpty()) items else items.filterKeys { storeOf(it) !in gone }
    }

    /**
     * Whether each folder is still the one that was there. Asked once what is in them was listed: of a folder that went in between,
     * every file would be told as deleted in this very sync.
     */
    fun stand(): Boolean = began.all { (folder, mark) -> isThere(folder) && markOf(folder) == mark }

    /** Whether nothing was lost, and every folder that holds something of [items] has a mark that was agreed, and one alone. */
    fun settled(items: Map<String, Version>): Boolean {
        val agreed = agreed()
        return lost.isEmpty() && held(items).all { agreed[it]?.contains(' ') == false }
    }

    /**
     * Marks each folder in which something was agreed anew, [next] in place of [was], once the state is written. Each is written down by
     * the mark it has and by the one it is to have, then marked, then written down by its own alone: ended anywhere in between, or where a
     * mark cannot be put in it, a folder is known for what it is. Taken for another, what was edited in it since would give way to what
     * the place has. [every]: each is marked, since a sync that ended may have left any unmarked.
     */
    fun write(was: Map<String, Version>, next: Map<String, Version>, every: Boolean = false) {
        val before = agreed()
        val moved = (was.keys + next.keys).filter { was[it] != next[it] }.mapNotNullTo(mutableSetOf(), ::storeOf)
        // Each as it is to be written down at last, and those to be marked, by the mark they have.
        val all = mutableMapOf<String, String>()
        val anew = mutableMapOf<String, String?>()
        for (folder in held(next)) {
            val there = isThere(folder)
            val has = if (there) markOf(folder) else null
            // One that stood here as the sync began is still that one, or it is lost.
            val same = folder !in began || began[folder] == has
            when {
                // A mark no folder has.
                !there || !same -> all[folder] = newMark()
                // Made by this sync; or one that could not be marked before. Until it has a mark it is as one from before the marks.
                has == null -> anew[folder] = null
                else -> {
                    all[folder] = has
                    if (every || folder in moved || !knows(before[folder], has)) anew[folder] = has
                }
            }
        }
        if (anew.isNotEmpty()) {
            val marks = anew.mapValues { newMark() }
            keep(all + anew.mapNotNull { (folder, has) -> has?.let { folder to "$it ${marks[folder]}" } })
            for ((folder, mark) in marks) if (putMark(folder, mark)) all[folder] = mark
        }
        if (all != agreed()) keep(all)
        lost = emptySet()
    }

    companion object {
        private val MARKS = MapSerializer(String.serializer(), String.serializer())

        /** `neue_pages::sync::stores::HELD`. */
        const val HELD = "What was synced last could not be read on this device, so nothing was synced and nothing was changed. " +
            "Another program may be holding it. Sync again."

        /** Each folder of this device by what its files' paths begin with. */
        private val ROOTS = mapOf(
            "ai/" to "ai", "art/" to "custom-art", "present/" to "present", "duel/" to "duel", "world/" to "world",
            "${ShootoutPaths.FOLDER}/" to ShootoutPaths.FOLDER, "${DeckVersions.FOLDER}/" to DeckVersions.FOLDER, "${FxPaths.FOLDER}/" to FxPaths.FOLDER,
        )

        /**
         * The folders that hold several stores, each in a folder of a name of its own. Below any other a folder is a deck's or a
         * world's, and goes with it.
         */
        private val SEVERAL = setOf("ai", "duel", FxPaths.FOLDER)

        private fun prefixOf(root: String) = ROOTS.entries.first { it.value == root }.key

        /** The folder the item [path] belongs to; null for what lies in the library. */
        fun storeOf(path: String): String? {
            val (prefix, root) = ROOTS.entries.firstOrNull { path.startsWith(it.key) } ?: return null
            val rel = path.removePrefix(prefix)
            return if (root in SEVERAL && '/' in rel) "$root/${rel.substringBefore('/')}" else root
        }

        /** The folders something of [items] lies in, what was deleted left out. */
        private fun held(items: Map<String, Version>): Set<String> =
            items.filterValues { it.content != null }.keys.mapNotNullTo(sortedSetOf(), ::storeOf)

        /** Everything in [folder] gone but its mark, and the folder with it where it has none. */
        fun empty(folder: File) {
            folder.listFiles()?.filter { it.name != Sync.STORE_MARK }?.forEach { it.deleteRecursively() }
            folder.delete()
        }
    }
}

private const val TRIES = 3
private const val TRY_AGAIN_MS = 40L

/**
 * What a file the sync goes by says; null where it is not there. One that another program holds is asked for again, and then the sync ends
 * with [SyncStores.HELD]: taken for one that is not there, what was edited here since would give way to what the place has (B1417).
 */
internal fun File.heldText(): String? {
    for (again in 1..TRIES) {
        if (!exists()) return null
        runCatching { readText() }.getOrNull()?.let { return it }
        if (again < TRIES) Thread.sleep(TRY_AGAIN_MS)
    }
    throw SyncException(SyncStores.HELD)
}

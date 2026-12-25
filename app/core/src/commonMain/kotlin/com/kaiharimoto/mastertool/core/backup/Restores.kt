package com.kaiharimoto.mastertool.core.backup

import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

/** What of a backup is put back as it was, and what stays this device's (`BackupCenter.restore`). */
object Restores {
    /**
     * Of Ai's settings, what Ai may do by itself: the stricter of this device's word and the file's. A file never lets Ai do
     * more than it may here, and what the person turned off before is off on a new computer too.
     */
    val GUARDS = setOf("alwaysAllow", "tiers")

    /** Ai's settings a restore does not take from the file: those sync calls this device's, and the [GUARDS]. */
    val AI_KEPT: Set<String> = SyncedPrefs.AI_DEVICE + GUARDS

    /**
     * [restored] with this device's own parts kept from [here]: its sync and setup, what opens this computer or runs
     * programs on it, how it draws, the lab's budget, and of Ai's settings those sync calls a device's; the [GUARDS] are the stricter of both.
     */
    fun settings(restored: NeuePreferences, here: NeuePreferences): NeuePreferences = restored.copy(
        sync = here.sync, start = here.start, window = here.window, operator = here.operator,
        world = here.world, lounge = here.lounge, mapperTrain = here.mapperTrain, record = here.record, lab = here.lab,
        renderer = here.renderer, restGiveBack = here.restGiveBack,
        // Two gigabytes are asked about on each device: a file from another neither begins the download here nor stops it.
        hdArt = here.hdArt,
        ai = ai(restored.ai, here.ai),
    )

    private fun ai(restored: AiPrefs, here: AiPrefs): AiPrefs {
        fun fields(p: AiPrefs): JsonObject = Backups.json.encodeToJsonElement(AiPrefs.serializer(), p).jsonObject
        val from = fields(restored).filterKeys { it !in AI_KEPT }
        val kept = Backups.json.decodeFromJsonElement(AiPrefs.serializer(), JsonObject(from + fields(here).filterKeys { it in AI_KEPT }))
        val (a, b) = here.tiers to restored.tiers
        return kept.copy(
            alwaysAllow = here.alwaysAllow && restored.alwaysAllow,
            tiers = TierPrefs(TierCeiling.stricter(a.write, b.write), TierCeiling.stricter(a.outward, b.outward), TierCeiling.stricter(a.destructive, b.destructive)),
        )
    }

    /** What is said of the [decks] of a backup that were not put back (B1003). */
    fun without(decks: Int): String = when (decks) {
        0 -> ""
        1 -> ". One of its decks could not be read, and was left out"
        else -> ". $decks of its decks could not be read, and were left out"
    }

    /** What is said of the files that were not put back, by name: the [unnamed], which Windows has no files called, and the [unwritten]. */
    fun leftOut(unnamed: List<String>, unwritten: List<String>): String {
        val first = when (unnamed.size) {
            0 -> ""
            1 -> ". One file was left out: Windows has no files of its name (${names(unnamed)})"
            else -> ". ${unnamed.size} files were left out: Windows has no files of their names (${names(unnamed)})"
        }
        return first + when (unwritten.size) {
            0 -> ""
            1 -> ". One file could not be written, and was left out (${names(unwritten)})"
            else -> ". ${unwritten.size} files could not be written, and were left out (${names(unwritten)})"
        }
    }

    /** The first [NAMED] of [paths] by their own names, a long one clipped, and how many more there are. */
    private fun names(paths: List<String>): String {
        val said = paths.take(NAMED).joinToString(", ") { path ->
            val name = path.substringAfterLast('/')
            if (name.length <= NAME_CHARS) name else name.take(NAME_CHARS - 1).dropLastWhile { it.isHighSurrogate() } + "…"
        }
        return if (paths.size > NAMED) "$said and ${paths.size - NAMED} more" else said
    }

    private const val NAMED = 3
    private const val NAME_CHARS = 40

    /** What is said of a restore that the disk ran out of room for, [decks] of it put back: nothing after them would fit either. */
    fun full(decks: Int): String {
        val back = if (decks == 1) "1 deck is" else "$decks decks are"
        return "The disk is full, so the restore stopped before its end: $back back, and your settings stay as they were. Make room and restore it again"
    }

    /** Why a backup was not restored at all, when it does not read. */
    const val DAMAGED = "the file is damaged"

    /** Why one was not, when there is no room for it. */
    const val NO_ROOM = "the disk is full"

    /** Why one was not, when how things are now could not be kept first. */
    const val NOT_KEPT = "a backup of how things are now could not be made first"

    /** Why one stopped for what nothing else is said of. */
    const val WENT_WRONG = "something in it could not be put in place"

    /** Whether [restored] was made where Ai was connected and [here] it is not: the person connects it again. */
    fun toConnect(restored: NeuePreferences?, here: NeuePreferences): Boolean =
        restored != null && restored.ai.connections.isNotEmpty() && here.ai.connections.isEmpty()

    /** The file at [name] as it is put back: a course that was being studied waits, paused, for the person's Go on. */
    fun file(name: String, data: ByteArray): ByteArray {
        if (!name.startsWith("ai/courses/") || !name.endsWith("/course.json")) return data
        val course = CourseCodec.read(data.decodeToString())?.takeIf { it.state == Course.State.STUDYING } ?: return data
        return CourseCodec.write(course.copy(state = Course.State.PAUSED)).encodeToByteArray()
    }
}

/**
 * The room a backup has, counted as it is read, so a file is never more in memory than one of its size should be. The bounds
 * stand far above any real one: words pack to about a tenth and pictures hardly at all, so sixty times the file and
 * [SPARE] beside it is never met by one; a year of duels is some thousands of files, never [ENTRIES]; and the largest
 * thing in one, a picture or a guide, is some tens of megabytes, never [ENTRY].
 */
class BackupRoom(size: Long, private val entry: Long = ENTRY, private var entries: Int = ENTRIES, spare: Long = SPARE) {
    private var room = minOf(WHOLE, size.coerceAtLeast(0) * GROWS + spare)

    /** The most the next entry may hold: one byte more than it tells of one too many. */
    val next: Long get() = minOf(entry, room)

    /** An entry of [bytes] taken in; throws what to say when it does not fit. */
    fun take(bytes: Long) {
        entries--
        check(entries >= 0 && bytes <= next) { TOO_MUCH }
        room -= bytes
    }

    companion object {
        const val GROWS = 60L
        const val SPARE = 256L * 1024 * 1024
        const val ENTRY = 1024L * 1024 * 1024
        const val WHOLE = 8L * 1024 * 1024 * 1024
        const val ENTRIES = 500_000
        const val TOO_MUCH = "it holds far more than a file of its size should"
    }
}

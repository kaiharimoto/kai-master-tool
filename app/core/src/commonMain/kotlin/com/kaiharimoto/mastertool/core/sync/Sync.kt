package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Sync across devices (1.0.68, kai: "Sometimes I'm on the go and I want to have access to everything
 * on the laptop and computer … give users options to use any service they choose. Bring your cloud").
 *
 * Every device keeps its own copy and meets the others in a store anyone already has — a synced
 * folder, a WebDAV server, Google Drive ([SyncStore]). In it are two kinds of file,
 * and no device ever writes one another device writes:
 * - `blobs/<sha-256>`: one item's content at one moment. Named by its hash, so it never changes once
 *   written and the same bytes from two devices are one file.
 * - `devices/<device>.json`: that device's [Manifest] — which version of every item it holds.
 *
 * An item is anything that syncs, by a path of its own (`decks/<id>.json`, `prefs/neue.json`,
 * `ai/MEMORY.md`, `art/<passcode>/<file>`). The newest version of an item is the newest across every
 * device's manifest; each device remembers what it last agreed on ([SyncState]), so it can tell its own
 * edits from everyone else's and decide each item three ways ([SyncPlan]).
 */
@Serializable
data class Version(
    /** The content's SHA-256; empty for a deletion. */
    val hash: String = "",
    /** When it was made, by its device's clock. */
    val at: Long = 0,
    val device: String = "",
    val deleted: Boolean = false,
    /** Present on guide edits only. Null also reads manifests written before guides merged. */
    val guide: GuideHistory? = null,
) {
    /** Later first by time, then by device, so every device picks the same newest. */
    fun newerThan(o: Version): Boolean = at > o.at || (at == o.at && device > o.device)

    /** What it holds: its hash, or null when the item is gone. */
    val content: String? get() = hash.takeUnless { deleted || it.isEmpty() }
}

/** One device's view of every item, written by it alone as `devices/<device>.json`. */
@Serializable
data class Manifest(
    val device: String,
    /** What the person calls the device ("Kai's laptop"), for the copy a conflict keeps. */
    val name: String = "",
    val at: Long = 0,
    val items: Map<String, Version> = emptyMap(),
    val format: Int = FORMAT,
) {
    companion object {
        const val FORMAT = 1
    }
}

/** What this device last agreed with the store: kept on the device, never synced. */
@Serializable
data class SyncState(
    val device: String,
    val items: Map<String, Version> = emptyMap(),
    val lastSync: Long = 0,
)

/** An item as it is on this device now: its hash, when it last changed, and its bytes when asked. */
class LocalItem(val hash: String, val at: Long, val bytes: suspend () -> ByteArray) {
    companion object {
        fun of(bytes: ByteArray, at: Long) = LocalItem(Sha256.hex(bytes), at) { bytes }
    }
}

/**
 * Where the files meet. Names are relative (`devices/x.json`, `blobs/<hash>`); a store puts them under
 * its own folder. [list] gives the names directly in a folder, without the folder's own prefix.
 */
interface SyncStore {
    /** Shown to the person: "Nextcloud · kai", "~/Dropbox/Neue". */
    val label: String

    suspend fun list(folder: String): List<String>

    /**
     * A stamp for each file directly in [folder] that changes whenever its content does — a hash of the
     * content the service itself keeps — or null when the store has none it can promise. A file missing
     * from the map has no stamp. What a sync reads again only when its stamp moved ([ManifestCache]).
     */
    suspend fun stamps(folder: String): Map<String, String>? = null

    /**
     * How long each file directly in [folder] was as [list] last found it, or null when the store does not say; a file missing
     * from the map is not known. It asks nothing of the store. A write that was cut off can leave a file short, under the name
     * of a whole one: a content is sent again where this says so.
     */
    suspend fun lengths(folder: String): Map<String, Long>? = null

    suspend fun read(name: String): ByteArray?
    suspend fun write(name: String, bytes: ByteArray)

    /**
     * What is about to be written, by name, for a store on this computer to write beside its places and wait for together. Only a
     * help: each is still [write]'s to put in its place, and to say what went wrong.
     */
    suspend fun ahead(files: Map<String, ByteArray>) {}

    /** What was written so far is waited for by its names too, before this device's list tells of it. */
    suspend fun settle() {}

    /** Whether [ahead] is any help, and a file is read here at no cost: a folder on this computer. */
    val near: Boolean get() = false
    suspend fun delete(name: String)
}

/** A store's failure, worded for the person: what went wrong and what to do. */
class SyncException(message: String, cause: Throwable? = null, /** How long the server asked to be left alone. */ val waitMs: Long? = null) : Exception(message, cause)

/** How a disagreement over one item is settled. */
enum class ConflictRule {
    /** The newer edit wins; the other is kept as a copy beside it (a deck: "Labrynth (from phone)"). */
    KEEP_BOTH,

    /** A JSON document merged key by key against the version both started from; a key both changed goes to the newer. */
    MERGE,

    /** The newer edit wins. */
    NEWER,

    /**
     * A markdown memory file of Ai's merged entry by entry against the version both started from (1.0.98, the red team):
     * what either side added stays, what either removed goes, so learning on one device never erases another's.
     */
    ENTRIES,

    /** A deck's session reports, both sides' kept, one per moment filed (1.0.98). */
    REPORTS,

    /** Ai's predictions (Phase I, I.6): every one either side said, once each by id, a settled copy over an open one. */
    PREDICTIONS,

    /** A deck's playbook (Phase W, W.1a): entry by entry against the version both started from, by id ([SyncMerges.playbook]). */
    PLAYBOOK,

    /** A deck's evidence ledger (W.1a): by entry, every proof either side kept ([SyncMerges.ledger]). */
    LEDGER,

    /** Ai's standing schedules (O.2c): schedule by schedule, by id ([SyncMerges.schedules]). */
    SCHEDULES,

    /** Sleep's marks of a deck (2026-12): pins and cold marks each merged three ways, biased to keep ([SyncMerges.brainMarks]). */
    BRAIN_MARKS,

    /** Sleep's archive of a deck (2026-12): merged three ways by entry, an undo's removal kept ([SyncMerges.brainArchive]). */
    BRAIN_ARCHIVE,

    /** The person's one-tap feedback (AUTONOMY §3): every tap either side was given, once each by id ([SyncMerges.feedback]). */
    FEEDBACK,

    /**
     * A guide's Editor Suggestions (2026-12-08): three ways by suggestion, every answer and reply either side kept
     * ([SyncMerges.suggestions], `BookSuggestions.merge`).
     */
    SUGGESTIONS,

    /** A deck's judged hands (B681): hand by hand against the version both started from ([SyncMerges.shootout]). */
    SHOOTOUT,

    /** The editable guide and the reader's separate marks, each merged by stable id. */
    GUIDE_BOOK, GUIDE_NOTES,
}

/** This device's side of a sync: what it holds, and how it takes in what others changed. */
interface SyncLocal {
    /** Every item this device holds, by path. */
    suspend fun snapshot(): Map<String, LocalItem>

    /**
     * Whether this build has a place for [path], and can read [bytes] when they are given. It answers for exactly what
     * [snapshot] can show: anything else, once agreed, would look like the person's own deletion at the next sync (B198, B199).
     */
    fun takes(path: String, bytes: ByteArray? = null): Boolean = true

    /** Writes [bytes] as the item at [path], or deletes it when null. False when it was not placed, and so is not agreed. */
    suspend fun apply(path: String, bytes: ByteArray?): Boolean

    /**
     * What is about to be [apply]'d, by path, and which version each is: a help as [SyncStore.ahead] is. What is put in its place at once is
     * agreed from then on, as its version says: this sync may end before its turn (B909).
     */
    suspend fun coming(files: Map<String, ByteArray>, versions: Map<String, Version>) {}

    /** A guide may have changed while its remote blob was downloading. File owners check under their write lock. */
    suspend fun applyGuide(path: String, bytes: ByteArray?, expectedHash: String?): Boolean {
        if (snapshot()[path]?.hash != expectedHash) throw SyncException("The guide changed during sync. Sync again to include the edit.")
        return apply(path, bytes)
    }

    /** Make the artwork for the agreed books available before publishing this manifest. */
    suspend fun syncGuideArt(store: SyncStore, agreed: Map<String, Version>, knownBlobs: Set<String>? = null) {}

    /** Keeps the losing side of a conflict beside the winner, as a new item; false where there is no such thing. */
    suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean = false

    /**
     * [path] is here as [version], or gone, which another device published: agreed, whatever becomes of the rest of this sync (B551).
     * Taken for a change made here after a sync that ended early, it would be settled with what the other device made of it since.
     * A guide is not told of.
     */
    fun took(path: String, version: Version) {}

    /**
     * [path] is about to be deleted here, as [version] says, which another device published: [took], but on the disk before the file goes.
     * Gone with nothing said, it would be taken for deleted by this device, and what another made of it before with it (B907). Where it
     * cannot be written down it throws, and nothing is deleted. [was] is what is about to go. Once it is
     * gone [took] is told too.
     */
    suspend fun deletes(path: String, version: Version, was: Was?) = took(path, version)

    /**
     * What was agreed, [items], but for the deletions that [deletes] was told of and that a sync that ended there did not do: what was to go
     * is in [snapshot] as it was ([SyncTaken.stands], B1285).
     */
    fun undone(items: Map<String, Version>, snapshot: Map<String, LocalItem>): Map<String, Version> = items

    /**
     * What was placed so far, some files together, is waited for by its names too, and only then is what [took] was told written
     * down: written down first, a file whose name the disk lost would read as deleted here (B1266).
     */
    suspend fun settle() {}

    /**
     * This device's list is about to be put into the store, saying [at]. Written down, and let go once what was agreed is saved, it
     * tells a sync that ended in between from a device put back to an older copy of itself: [published] knows only the first.
     */
    fun publishes(at: Long) {}

    /** Whether this device's list that says [at] was put into the store by a sync that ended before it could save what it agreed. */
    fun published(at: Long): Boolean = false

    /**
     * The losing side of a file that is one thing whole, put where the person can find it; false where it is nothing a person
     * reads (B900).
     */
    suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean = false

    fun rule(path: String): ConflictRule = Sync.rule(path)
}

object Sync {
    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    const val DEVICES = "devices"

    /**
     * The file in a folder of this device's that says which folder sync last agreed with (`SyncStores`). It never travels, and
     * whoever empties the folder leaves it: one without it is taken for lost, and brought back.
     */
    const val STORE_MARK = ".agreed"
    const val BLOBS = "blobs"
    const val GUIDE_RECOVERY = "ai/guide-recovery"

    fun rule(path: String): ConflictRule = when {
        path.startsWith("decks/") -> ConflictRule.KEEP_BOTH
        path.startsWith("prefs/") -> ConflictRule.MERGE
        // Ai's memory: entries (USER.md, MEMORY.md, decks/, webs/, guides/); its voice and its skills stay whole.
        path.startsWith("ai/") && path.endsWith(".md") && !path.startsWith("ai/skills/") && path != "ai/SOUL.md" -> ConflictRule.ENTRIES
        path.startsWith("ai/reports/") && path.endsWith(".json") -> ConflictRule.REPORTS
        path == "ai/" + Predictions.PATH -> ConflictRule.PREDICTIONS
        path.startsWith("ai/playbooks/") && path.endsWith(".json") -> ConflictRule.PLAYBOOK
        path.startsWith("ai/evidence/") && path.endsWith(".json") -> ConflictRule.LEDGER
        path == "ai/" + Schedules.PATH -> ConflictRule.SCHEDULES
        path == "ai/" + Feedback.FILE -> ConflictRule.FEEDBACK
        path.endsWith(".book.json") && InboundPath.guideDeck(path) != null -> ConflictRule.GUIDE_BOOK
        path.endsWith(".notes.json") && InboundPath.guideDeck(path) != null -> ConflictRule.GUIDE_NOTES
        path.startsWith("ai/guides/") && path.endsWith(".suggestions.json") -> ConflictRule.SUGGESTIONS
        // The remote's letters and the desk's answers (2026-12): each file written by one device alone, so the newer is the one.
        path.startsWith("ai/mail/") -> ConflictRule.NEWER
        path.startsWith("${ShootoutPaths.FOLDER}/") && ShootoutPaths.isLog(path) -> ConflictRule.SHOOTOUT
        path.startsWith("ai/brain/") && path.endsWith("/items.json") -> ConflictRule.BRAIN_MARKS
        path.startsWith("ai/brain/") && path.endsWith("/archive.json") -> ConflictRule.BRAIN_ARCHIVE
        else -> ConflictRule.NEWER
    }

    /** The newest version of every item across every device's manifest. */
    fun latest(manifests: Collection<Manifest>): Map<String, Version> {
        val out = HashMap<String, Version>()
        manifests.forEach { m -> m.items.forEach { (path, v) -> if (out[path]?.let { v.newerThan(it) } != false) out[path] = v } }
        return out
    }
}

/** What one sync did, for the line under Sync now. */
data class SyncReport(
    val sent: Int = 0,
    val received: Int = 0,
    val merged: Int = 0,
    /** Items both sides changed; [copies] of them were kept beside the winner. */
    val conflicts: Int = 0,
    val copies: Int = 0,
    val at: Long = 0,
    /** The other devices that have synced, by name. */
    val devices: List<String> = emptyList(),
    /** Original files kept for reviewing a guide conflict, relative to the app's data directory. */
    val recoveries: List<String> = emptyList(),
    /** Other manifests already holding the agreed book, reader marks and suggestions, by full book path. */
    val guidePeers: Map<String, List<String>> = emptyMap(),
    /** A device has the whole presentation only when its JSON and every referenced file agree. */
    val presentationPeers: Map<String, Set<String>> = emptyMap(),
    val peerNames: Map<String, String> = emptyMap(),
    /** The files whose other version was put aside. */
    val aside: List<String> = emptyList(),
    /** What waits, for one of its sides does not read here. */
    val unread: List<String> = emptyList(),
) {
    val nothing: Boolean get() = sent + received + merged + conflicts == 0
}

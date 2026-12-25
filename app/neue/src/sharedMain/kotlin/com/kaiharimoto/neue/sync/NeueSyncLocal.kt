package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.GuideArtwork
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.FolderNames
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.mastertool.core.present.record.TakePaths
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.serializer
import java.io.File

/**
 * This device's side of a sync (1.0.68): everything that is the person's, as items —
 * - `decks/<id>.json`: every saved deck ([SyncedDeck]);
 * - `prefs/neue.json` and `prefs/format.json`: the settings that travel ([SyncedPrefs]);
 * - `webs/<id>.json`: each web of decks, `prefs/prep.json`: tournament prep;
 * - `ai/…`: Ai's memory, guides, books, reports, skills and conversations — never its keys,
 *   the CLIs' working folder (since 1.0.99 `secrets/` and `cli-run/`, outside `ai/` and never
 *   walked; their pre-1.0.99 places `ai/credentials.*` and `ai/run/` still left out) or its caches;
 * - `art/<passcode>/<file>`: the pictures the person gave cards.
 *
 * Card art downloaded from YGOPRODeck and the card pool are not items: every device fetches its own.
 * What comes in is applied where it lives and the screens that show it are told ([changed]).
 */
class NeueSyncLocal(
    private val h: NeueHolders,
    private val seen: SeenTimes,
    private val windows: Boolean = Platform.os == DesktopOs.WINDOWS,
    private val names: FolderNames = FolderNames(),
) : SyncLocal {
    private val ai get() = h.ai.files.root
    private val guides = GuideSyncFiles(h.ai.files, GuideArtwork.store)
    private val art = File(Platform.dataDir, "custom-art")

    /** Present's presentations and their pictures (1.0.70): files, the newer one kept. */
    private val present = File(Platform.dataDir, "present")

    /** Duel's replays (1.0.75) and combos (1.0.76): files, the newer one kept. The duel in play is this device's own. */
    private val duel = File(Platform.dataDir, "duel")

    /** Ai World's worlds (1.0.97): files, the newer one kept; the Python helper's folder is rewritten before every run. */
    private val world = File(Platform.dataDir, "world")

    /** Shootout's trials (1.1.2): one file per deck and target, the newer one kept. */
    private val shootout = File(Platform.dataDir, ShootoutPaths.FOLDER)

    /** Each deck's versions (Phase G, G.8): one immutable file a version, so the newer one kept is the same file. */
    private val versions = File(Platform.dataDir, DeckVersions.FOLDER)

    /**
     * The effects library (Phase D step 2): sources, compiled scripts and the person's reviews, the newer one kept. Its
     * verdicts (`fxcache/`) never travel: each device checks what arrives itself ([FxPaths.syncs], `InboundPath`).
     */
    private val effects = File(Platform.dataDir, FxPaths.FOLDER)

    /** What came in this sync, so the screens showing it can be told once at the end. */
    val changed = mutableSetOf<String>()
    var guideArt = GuideArtTransfers()
        private set

    /** What was set aside as not reading ([ready]): what was agreed is of the library that had these, and no more of them. */
    private var aside: List<String>? = null

    /**
     * Reads everything stored that may turn out not to read, before what was agreed is (`SyncMemory`): what the app shows in
     * its place is not the person's, and against the old agreement it would go out as their edit or their deletion (B643).
     */
    suspend fun ready() {
        h.deps.deckRepository.all()
        aside = UnreadDocuments.names()
        readable()
    }

    /** Stops the sync where something does not read and could not be kept, or was found since [ready]. */
    private fun readable() {
        if (UnreadDocuments.lost) throw SyncException("Something in your library does not read, and could not be set aside. Free some space, open the app again, then sync.")
        if (aside != null && aside != UnreadDocuments.names()) throw SyncException("Something in your library does not read, and was set aside. Sync again to bring it back.")
    }

    override suspend fun snapshot(): Map<String, LocalItem> {
        val out = HashMap<String, LocalItem>()
        h.deps.deckRepository.all().forEach { d ->
            out[SyncedDeck.path(d.entry.id)] = LocalItem.of(SyncedDeck.of(d).bytes(), d.entry.updatedAtEpochMs)
        }
        stood = out.mapValues { it.value.hash }
        fun noted(path: String, bytes: ByteArray) {
            out[path] = LocalItem(Sha256.hex(bytes), seen.at(path, Sha256.hex(bytes))) { bytes }
        }
        readable()
        noted(SyncedPrefs.PATH, SyncedPrefs.extract(h.neue.prefs))
        noted(SyncedPrefs.FORMAT_PATH, SyncedPrefs.extractFormat(h.layout.preferences))
        if (h.webs.loaded) h.webs.library.webs.forEach { w ->
            out[webPath(w.id)] = LocalItem.of(Sync.json.encodeToString(DeckWeb.serializer(), w).encodeToByteArray(), w.updatedAtEpochMs)
        }
        if (h.prep.loaded) noted(PREP, PrepCodec.encode(h.prep.doc).encodeToByteArray())
        withContext(Dispatchers.IO) {
            // A course study (Study a course) is this device's: its browser and login are here, and another device that
            // took its record up would study it logged out. What it learned travels in the deck's guide; the study is backed up.
            // A seat's conversation never travels (O.5c), by its mode as well as its path: one kept before `seat-` ids too.
            files(ai, "ai/") { rel -> !seatSession(rel) }.forEach { (path, f) ->
                out[path] = if (InboundPath.guideDeck(path) != null) guides.snapshot(path) else seen.file(path, f)
            }
            files(art, "art/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            // Takes (1.1.13) are this device's own: minutes of camera, never synced (`TakePaths.syncs`).
            files(present, "present/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            files(duel, "duel/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            files(world, "world/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            files(shootout, "${ShootoutPaths.FOLDER}/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            files(versions, "${DeckVersions.FOLDER}/").forEach { (path, f) -> out[path] = seen.file(path, f) }
            files(effects, "${FxPaths.FOLDER}/").forEach { (path, f) -> out[path] = seen.file(path, f) }
        }
        return out
    }

    override suspend fun applyGuide(path: String, bytes: ByteArray?, expectedHash: String?): Boolean {
        withContext(Dispatchers.IO) { guides.apply(path, bytes, expectedHash) }
        seen.forget(path)
        changed += "ai"
        changed += "guides"
        return true
    }

    override suspend fun syncGuideArt(store: SyncStore, agreed: Map<String, Version>, knownBlobs: Set<String>?) {
        guideArt = withContext(Dispatchers.IO) { guides.syncArt(store, agreed, knownBlobs) }
        if (guideArt.received > 0) {
            changed += "ai"
            changed += "guides"
        }
    }

    /** Each deck as this sync first found it, by its hash: one saved since is not what the sync decided by. */
    private var stood: Map<String, String>? = null

    /**
     * Deck [id] as another device last saved it put in the library ([d]; null deletes it), and on the builder with it where it
     * is open (B330). False where the person's own is newer than the sync knows, edits not saved yet or saved since it began:
     * it is offered again, and then both are kept.
     */
    private suspend fun put(id: String, path: String, d: SyncedDeck?): Boolean {
        if (editing(id)) return false
        val here = h.deps.deckRepository.byId(id)
        if (stood?.let { it[path] != here?.let { deck -> Sha256.hex(SyncedDeck.of(deck).bytes()) } } == true) return false
        // The library was read a moment ago, and the person may have gone on.
        if (editing(id)) return false
        val before = h.builder.stands()
        if (d == null) {
            h.deps.deckRepository.delete(id)
            // What another device deletes ends its study here too (B342).
            h.ai.courses.deckGone(id)
            if (h.playbookSeriesStarted) h.playbookSeries.deckGone(id)
            // A guide of it on this device's site is not taken down by a sync: the person is told that it is up (B678).
            h.site.deletedElsewhere(id)
            stood = stood?.minus(path)
            // A guide of it on this device's site is not taken down by a sync: the person is told that it is up (B678).
            h.site.deletedElsewhere(id)
            return true
        }
        val stored = h.deps.deckRepository.save(id, d.name, d.deck, d.extended, d.notes)
        stood = stood?.plus(path to Sha256.hex(SyncedDeck.of(stored).bytes()))
        h.webs.came(stored)
        if (h.builder.arrived(stored, before)) return true
        // Edited while it was written: the person's stays here, and what came is kept beside it.
        copy(d, "another device")
        if (!h.builder.dirty) h.builder.save(quiet = true)
        return true
    }

    /** [d] kept as a deck of its own beside the open one, and the person told. */
    private suspend fun copy(d: SyncedDeck, from: String) {
        val name = "${d.name} (from $from)"
        h.deps.deckRepository.save(h.deps.newDeckId(), name, d.deck, d.extended, d.notes)
        changed += "decks"
        h.neue.note = Note("“${d.name}” was changed on another device too. Both are kept: the other is “$name”.")
    }

    override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
        requireNotNull(InboundPath.safe(path)) { "A path this device does not take: $path" }
        require(InboundPath.guideDeck(path) == null) { "Use the checked guide writer for $path" }
        if (!takes(path, bytes)) return false
        // What is not here by this very name is not deleted, nor written over (B1064).
        if (isFile(path) && other(path, clear = bytes != null)) {
            if (bytes == null) seen.forget(path)
            return bytes == null
        }
        when {
            // Before the decks' branch, so no version is ever read as a deck.
            path.startsWith("${DeckVersions.FOLDER}/") -> {
                write(File(versions, path.removePrefix("${DeckVersions.FOLDER}/")), bytes)
                seen.forget(path)
                changed += "versions"
            }
            path.startsWith(SyncedDeck.FOLDER) -> {
                val id = SyncedDeck.idOf(path) ?: return false
                val d = bytes?.let { SyncedDeck.read(it) ?: return false }
                if (!withContext(Dispatchers.Main) { put(id, path, d) }) return false
                changed += "decks"
            }
            path == SyncedPrefs.PATH -> if (bytes != null) {
                withContext(Dispatchers.Main) { h.neue.update { SyncedPrefs.apply(it, bytes) } }
                seen.agree(path, SyncedPrefs.extract(h.neue.prefs))
            }
            path == SyncedPrefs.FORMAT_PATH -> if (bytes != null) {
                val next = SyncedPrefs.applyFormat(h.layout.preferences, bytes)
                withContext(Dispatchers.Main) {
                    if (next.format != h.layout.preferences.format) h.setFormat(next.format)
                    if (next.searchEffects != h.layout.preferences.searchEffects) h.setSearchEffects(next.searchEffects)
                }
                seen.agree(path, SyncedPrefs.extractFormat(h.layout.preferences))
            }
            path.startsWith(WEBS) -> {
                val id = path.removePrefix(WEBS).removeSuffix(".json")
                // Forgotten only when it was deleted, never because it does not read (B199).
                val web = bytes?.let { readWeb(path, it) ?: return false }
                withContext(Dispatchers.Main) { if (web != null) h.webs.adopt(web) else h.webs.forget(id) }
                changed += "webs"
            }
            path == PREP -> if (bytes != null) {
                val doc = PrepCodec.read(bytes.decodeToString()) ?: return false
                withContext(Dispatchers.Main) { h.prep.commit(doc) }
                // New games may move a matchup's measure (W.2a): the brain's cheap checks run again.
                changed += "prep"
                seen.agree(path, PrepCodec.encode(h.prep.doc).encodeToByteArray())
            }
            path.startsWith("ai/") -> {
                write(File(ai, path.removePrefix("ai/")), bytes)
                seen.forget(path)
                changed += "ai"
                // A conversation that arrived from another device: what it read there is not known here (the review of G2, C).
                val rel = path.removePrefix("ai/")
                if (bytes != null && rel.startsWith("sessions/") && rel.endsWith(".json") && '/' !in rel.removePrefix("sessions/") && h.ai.crews.here) {
                    runCatching { h.ai.crews.reviews.arrived(rel.removePrefix("sessions/").removeSuffix(".json")) }
                }
            }
            path.startsWith("art/") -> {
                write(File(art, path.removePrefix("art/")), bytes)
                seen.forget(path)
                changed += "art"
            }
            path.startsWith("present/") -> {
                write(File(present, path.removePrefix("present/")), bytes)
                seen.forget(path)
                changed += "present"
            }
            path.startsWith("world/") -> {
                write(File(world, path.removePrefix("world/")), bytes)
                seen.forget(path)
                changed += "world"
            }
            path.startsWith("${FxPaths.FOLDER}/") -> {
                write(File(effects, path.removePrefix("${FxPaths.FOLDER}/")), bytes)
                seen.forget(path)
                changed += "effects"
            }
            path.startsWith("${ShootoutPaths.FOLDER}/") -> {
                write(File(shootout, path.removePrefix("${ShootoutPaths.FOLDER}/")), bytes)
                seen.forget(path)
                changed += "shootout"
            }
            path.startsWith("duel/") -> {
                write(File(duel, path.removePrefix("duel/")), bytes)
                seen.forget(path)
                changed += "replays"
            }
            else -> return false
        }
        if (isFile(path)) place(path).let { (root, rel) -> if (bytes == null) names.gone(root, rel) else names.made(root, rel) }
        return true
    }

    private fun isFile(path: String) = !path.startsWith(SyncedDeck.FOLDER) && !path.startsWith(WEBS) && !path.startsWith("prefs/")

    /** The folder the item [path] is kept in here, and its name from there. */
    private fun place(path: String): Pair<File, String> {
        val rel = path.substringAfter('/')
        return when (path.substringBefore('/') + "/") {
            "ai/" -> ai to rel
            "art/" -> art to rel
            else -> Platform.dataDir to path
        }
    }

    private fun other(path: String, clear: Boolean = false): Boolean = place(path).let { (root, rel) -> names.other(root, rel, clear) }

    /** Whether deck [id] is open with edits not yet saved. */
    private fun editing(id: String) = id == h.builder.deckId && h.builder.dirty

    override fun takes(path: String, bytes: ByteArray?): Boolean {
        if (!known(path)) return false
        // One of a name this system has no files of stays where it is, and is no deletion here (B572). Decks and webs are no files.
        if (isFile(path) && !InboundPath.named(path, windows)) return false
        // Nor one whose name differs only in capitals from a file here, on a disk that has one file for both (B1064). One that was
        // here itself was given its new name here, and is gone by the old one.
        if (isFile(path) && !seen.knows(path) && other(path)) return false
        if (bytes == null) return true
        return when {
            // Offered again once the edits are saved, when both versions are kept, or let go.
            path.startsWith(SyncedDeck.FOLDER) -> !editing(requireNotNull(SyncedDeck.idOf(path))) && reads(path, bytes)
            path == SyncedPrefs.PATH -> SyncedPrefs.applied(h.neue.prefs, bytes) != null
            path == SyncedPrefs.FORMAT_PATH -> SyncedPrefs.appliedFormat(h.layout.preferences, bytes) != null
            else -> reads(path, bytes)
        }
    }

    /** A deck both devices changed: the one that lost is kept beside the other, "Labrynth (from Kai's phone)". */
    override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean {
        val id = SyncedDeck.idOf(path) ?: return false
        val d = SyncedDeck.read(bytes) ?: return false
        if (id == h.builder.deckId) {
            withContext(Dispatchers.Main) { copy(d, from) }
            return true
        }
        h.deps.deckRepository.save(h.deps.newDeckId(), "${d.name} (from $from)", d.deck, d.extended, d.notes)
        changed += "decks"
        return true
    }

    private suspend fun write(target: File, bytes: ByteArray?) = withContext(Dispatchers.IO) {
        // Belt and braces: whatever the path said, the file stays inside the data folder.
        require(target.canonicalPath.startsWith(Platform.dataDir.canonicalPath + File.separator)) { "A path that leaves the data folder: $target" }
        if (bytes == null) {
            target.delete()
            return@withContext
        }
        target.parentFile?.mkdirs()
        val temp = File(target.parentFile, ".${target.name}.tmp")
        temp.writeBytes(bytes)
        if (!temp.renameTo(target)) {
            target.delete()
            temp.renameTo(target)
        }
    }

    /** Every file under [root] as `prefix + relative path`, hidden and half-written ones left out. */
    /** Whether `ai/`[rel] is a seat's conversation, read by its stored mode; remembered by the file's time and size. */
    private fun seatSession(rel: String): Boolean {
        if (!rel.startsWith("sessions/") || !rel.endsWith(".json")) return false
        val f = File(ai, rel)
        val stamp = f.lastModified() to f.length()
        seats[rel]?.takeIf { it.first == stamp }?.let { return it.second }
        val seat = runCatching { AiSession.isSeatText(f.readText()) }.getOrDefault(false)
        seats[rel] = stamp to seat
        return seat
    }

    private val seats = java.util.concurrent.ConcurrentHashMap<String, Pair<Pair<Long, Long>, Boolean>>()

    private fun files(root: File, prefix: String, keep: (String) -> Boolean = { true }): List<Pair<String, File>> {
        if (!root.isDirectory) return emptyList()
        return root.walkTopDown()
            .onEnter { it == root || !it.name.startsWith(".") }
            // A folder that cannot be looked into is not an empty one: its files would read as deleted here.
            .onFail { f, _ -> throw SyncException("A folder on this device could not be read: ${f.name}. Sync again.") }
            .filter { it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }
            .map { it.relativeTo(root).invariantSeparatorsPath }
            .filter { known(prefix + it) && keep(it) }
            .map { prefix + it to File(root, it) }
            .toList()
    }

    companion object {
        const val WEBS = "webs/"
        const val PREP = "prefs/prep.json"

        fun webPath(id: String) = "$WEBS$id.json"

        /**
         * The one list of what this build has a place for: a snapshot shows nothing else, and nothing else is taken (B198).
         * A folder a newer version syncs is not here, so it is left in the store until this device is brought up to date.
         */
        fun known(path: String): Boolean {
            if (InboundPath.safe(path) == null || path.endsWith(".tmp")) return false
            val rel = path.substringAfter('/', "")
            return when (path.substringBefore('/') + "/") {
                "${DeckVersions.FOLDER}/" -> rel.endsWith(".json")
                SyncedDeck.FOLDER -> SyncedDeck.idOf(path) != null
                "prefs/" -> path == SyncedPrefs.PATH || path == SyncedPrefs.FORMAT_PATH || path == PREP
                WEBS -> rel.endsWith(".json") && rel != ".json" && '/' !in rel
                "ai/" -> rel.isNotEmpty() && !privateToDevice(rel) && !rel.startsWith(CoursePaths.ROOT + "/")
                "art/", "${ShootoutPaths.FOLDER}/" -> rel.isNotEmpty()
                "present/" -> rel.isNotEmpty() && TakePaths.syncs(rel)
                "world/" -> rel.isNotEmpty() && worldSyncs(rel)
                "${FxPaths.FOLDER}/" -> rel.isNotEmpty() && FxPaths.syncs(rel)
                "duel/" -> rel.isNotEmpty() && rel.substringAfterLast('/') !in listOf(Duels.CURRENT, Duels.LOGGED)
                else -> false
            }
        }

        /** Whether this build can read [bytes] as the item at [path]; a plain file always reads. */
        fun reads(path: String, bytes: ByteArray): Boolean = when {
            path.startsWith(SyncedDeck.FOLDER) -> SyncedDeck.read(bytes) != null
            path.startsWith(WEBS) -> readWeb(path, bytes) != null
            path == PREP -> PrepCodec.read(bytes.decodeToString()) != null
            path.startsWith("ai/sessions/") -> !AiSession.isSeatText(bytes.decodeToString())
            else -> true
        }

        /** The web [bytes] hold, when it is the one [path] names. */
        private fun readWeb(path: String, bytes: ByteArray): DeckWeb? =
            runCatching { Sync.json.decodeFromString(DeckWeb.serializer(), bytes.decodeToString()) }.getOrNull()?.takeIf { webPath(it.id) == path }

        /**
         * What in Ai's folder is this device's alone: its keys (encrypted to this device on Android, and
         * never to leave any device), the command-line apps' working folder, and caches fetched again.
         * Since 1.0.99 the keys and the working folder live outside Ai's folder (`secrets/`, `cli-run/`), which
         * neither a sync nor a backup walks; their old places here stay excluded, for a device not yet migrated.
         */
        fun privateToDevice(rel: String): Boolean = InboundPath.aiPrivate(rel)

        /**
         * What of a world travels (1.0.97), [rel] under `world/`: its record, log, files and pictures; never a half-written
         * file or the Python helper's folder, which every run writes afresh.
         */
        fun worldSyncs(rel: String): Boolean =
            !rel.endsWith(".tmp") && "/.py/" !in "/$rel" && rel.split('/').none { it == ".." }
    }
}

/**
 * When this device first saw each item as it is (1.0.68): what stands in for "last changed" where the
 * thing itself keeps no time (the settings, prep, Ai's files), and a file's hash kept with its size
 * and time so an unchanged file is not read again every sync. Kept on the device, in the sync folder.
 */
class SeenTimes(private val file: File, private val clock: () -> Long) {
    @kotlinx.serialization.Serializable
    data class Seen(val hash: String, val at: Long, val size: Long = -1, val modified: Long = -1)

    private val MAP = kotlinx.serialization.builtins.MapSerializer(String.serializer(), Seen.serializer())

    private val map: MutableMap<String, Seen> = runCatching {
        Sync.json.decodeFromString(MAP, file.readText()).toMutableMap()
    }.getOrDefault(HashMap())

    /** Whether [map] moved since it was last written: an unchanged one is not written again every sync (1.0.92). */
    private var dirty = false

    @Synchronized
    fun at(path: String, hash: String): Long {
        val s = map[path]
        if (s != null && s.hash == hash) return s.at
        val now = clock()
        map[path] = Seen(hash, now)
        dirty = true
        return now
    }

    /** What this device holds after taking another's version: seen as of now. */
    @Synchronized
    fun agree(path: String, bytes: ByteArray) {
        map[path] = Seen(Sha256.hex(bytes), clock())
        dirty = true
    }

    /** Whether [path] was here when this device last looked, by that very name. */
    @Synchronized
    fun knows(path: String): Boolean = path in map

    @Synchronized
    fun forget(path: String) {
        if (map.remove(path) != null) dirty = true
    }

    /** A file as an item: its hash read again only when its size or time moved. */
    @Synchronized
    fun file(path: String, f: File): LocalItem {
        val size = f.length()
        val modified = f.lastModified()
        val s = map[path]
        if (s != null && s.size == size && s.modified == modified) return LocalItem(s.hash, modified) { f.readBytes() }
        val bytes = f.readBytes()
        val hash = Sha256.hex(bytes)
        map[path] = Seen(hash, modified, size, modified)
        dirty = true
        return LocalItem(hash, modified) { bytes }
    }

    @Synchronized
    fun save() {
        if (!dirty && file.isFile) return
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(Sync.json.encodeToString(MAP, map))
            dirty = false
        }
    }
}

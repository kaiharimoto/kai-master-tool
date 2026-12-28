package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.files.NotReplaced
import com.kaiharimoto.mastertool.core.files.WholeBatch
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.SyncTaken
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.sync.Was
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.swarmLoses
import com.kaiharimoto.neue.ai.GuideArtwork
import com.kaiharimoto.neue.ai.losesDeck
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.FolderNames
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.mastertool.core.present.record.TakePaths
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.serializer
import java.io.File
import java.nio.file.Files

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
class NeueSyncLocal internal constructor(
    private val h: NeueHolders,
    private val seen: SeenTimes,
    private val stores: SyncStores? = null,
    private val memory: SyncMemory? = null,
    private val windows: Boolean = Platform.os == DesktopOs.WINDOWS,
    private val names: FolderNames = FolderNames(),
    /** What a conversation says; another in a test, for a read that fails. */
    private val words: (File) -> String = { it.readText() },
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
        fun noted(path: String, bytes: ByteArray) {
            out[path] = LocalItem(Sha256.hex(bytes), seen.at(path, Sha256.hex(bytes))) { bytes }
        }
        readable()
        noted(SyncedPrefs.PATH, SyncedPrefs.extract(h.neue.prefs))
        noted(SyncedPrefs.FORMAT_PATH, SyncedPrefs.extractFormat(h.layout.preferences))
        if (h.webs.loaded) h.webs.library.webs.forEach { w ->
            out[webPath(w.id)] = LocalItem.of(encoded(w), w.updatedAtEpochMs)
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
            if (stores?.stand() == false) throw SyncException("A folder on this device changed while it was read. Sync again.")
        }
        stood = out.mapValuesTo(HashMap()) { it.value.hash }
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

    /** Each item as this sync first found it, or put it here since, by its hash: one changed since is not what the sync decided by. */
    private var stood: MutableMap<String, String>? = null

    private fun stands(path: String, hash: String?) {
        stood?.let { if (hash == null) it -= path else it[path] = hash }
    }

    /** What [path] holds now, by its hash; null where there is none. Not of a deck, which [put] looks at itself. */
    private fun standsNow(path: String): String? = when {
        path == SyncedPrefs.PATH -> Sha256.hex(SyncedPrefs.extract(h.neue.prefs))
        path == SyncedPrefs.FORMAT_PATH -> Sha256.hex(SyncedPrefs.extractFormat(h.layout.preferences))
        path == PREP -> Sha256.hex(PrepCodec.encode(h.prep.doc).encodeToByteArray())
        path.startsWith(WEBS) -> h.webs.library.byId(path.removePrefix(WEBS).removeSuffix(".json"))?.let { Sha256.hex(encoded(it)) }
        else -> file(path)?.takeIf { it.isFile }?.let { Sha256.hex(it.readBytes()) }
    }

    /** Whether there is anything at [path] on this device, as its own disk says. */
    suspend fun isHere(path: String): Boolean = when {
        path.startsWith(SyncedDeck.FOLDER) -> SyncedDeck.idOf(path)?.let { h.deps.deckRepository.byId(it) } != null
        path.startsWith(WEBS) -> h.deps.preferencesRepository.loadWebs().webs.any { webPath(it.id) == path }
        else -> withContext(Dispatchers.IO) { file(path)?.exists() != false }
    }

    private fun encoded(web: DeckWeb) = Sync.json.encodeToString(DeckWeb.serializer(), web).encodeToByteArray()

    /** The file of the item at [path]; null for what lies in the library. */
    private fun file(path: String): File? = when (path.substringBefore('/') + "/") {
        "ai/" -> ai
        "art/" -> art
        "present/" -> present
        "duel/" -> duel
        "world/" -> world
        "${ShootoutPaths.FOLDER}/" -> shootout
        "${DeckVersions.FOLDER}/" -> versions
        "${FxPaths.FOLDER}/" -> effects
        else -> null
    }?.let { File(it, path.substringAfter('/')) }

    /**
     * [path] changed by [change], unless the person or the app has changed it since this sync found it (B144): then it stays, false is
     * answered, and it is offered again, to be settled as two edits are. Nothing comes between where both are on the window's thread.
     */
    private suspend fun replaced(path: String, change: suspend () -> Unit): Boolean {
        val found = stood
        if (found != null && found[path] != standsNow(path)) {
            // A file rewritten with the length and the time it had is read again by the next, or it would be refused for good.
            seen.forget(path)
            return false
        }
        change()
        if (found != null) stands(path, standsNow(path))
        return true
    }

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
            h.ai.losesDeck(id)
            h.ai.courses.deckGone(id)
            if (h.playbookSeriesStarted) h.playbookSeries.deckGone(id)
            h.swarmLoses(id)
            // A guide of it on this device's site is not taken down by a sync: the person is told that it is up (B678).
            h.site.deletedElsewhere(id)
            h.builder.goneBehind(id)
            // Open here, it stays: what the person sees is not taken from under them, and a change to it keeps it (B1038).
            // Said last: what is up on the site is said in Settings as well.
            if (h.builder.deckId == id) h.neue.note = Note("“${h.builder.deckName}” was deleted on another device. It is still open here: change it, and the deck is kept, though not its guide or its playbook.")
            stands(path, null)
            return true
        }
        val stored = h.deps.deckRepository.save(id, d.name, d.deck, d.extended, d.notes)
        stands(path, Sha256.hex(SyncedDeck.of(stored).bytes()))
        h.webs.came(stored)
        h.builder.cameElsewhere(stored)
        if (h.builder.arrived(stored, before)) return true
        // Edited while it was written: the person's stays here, and what came is kept beside it.
        copy(d, "another device")
        if (!h.builder.dirty) h.builder.save(quiet = true)
        return true
    }

    /** [d] kept as a deck of its own beside the open one, and the person told. */
    private suspend fun copy(d: SyncedDeck, from: String) {
        val name = kept(d, from)
        h.neue.note = Note("“${d.name}” was changed on another device too. Both are kept: the other is “$name”.")
    }

    /**
     * [d] kept beside another under the name this returns. Its id is made of what is in it: where two devices settle the same two
     * versions, each keeps the same copy and there is one of it (B900).
     */
    private suspend fun kept(d: SyncedDeck, from: String): String {
        val copy = d.copy(name = "${d.name} (from $from)")
        val id = "copy-" + Sha256.hex(copy.bytes()).take(32)
        val there = h.deps.deckRepository.byId(id)?.let { SyncedDeck.of(it).bytes() }
        // One the person has gone on with since is left as it is.
        if (there == null || !there.contentEquals(copy.bytes())) {
            h.deps.deckRepository.save(if (there == null) id else h.deps.newDeckId(), copy.name, copy.deck, copy.extended, copy.notes)
        }
        changed += "decks"
        return copy.name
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
            path.startsWith(SyncedDeck.FOLDER) -> {
                val id = SyncedDeck.idOf(path) ?: return false
                val d = bytes?.let { SyncedDeck.read(it) ?: return false }
                val placed = placed.remove(path)
                if ((placed == null || !placed.contentEquals(bytes)) && !withContext(Dispatchers.Main) { put(id, path, d) }) return false
                changed += "decks"
            }
            path == SyncedPrefs.PATH -> if (bytes != null) {
                if (!withContext(Dispatchers.Main) { replaced(path) { h.neue.update { SyncedPrefs.apply(it, bytes) } } }) return false
                seen.agree(path, SyncedPrefs.extract(h.neue.prefs))
            }
            path == SyncedPrefs.FORMAT_PATH -> if (bytes != null) {
                val placed = withContext(Dispatchers.Main) {
                    replaced(path) {
                        val next = SyncedPrefs.applyFormat(h.layout.preferences, bytes)
                        if (next.format != h.layout.preferences.format) h.setFormat(next.format)
                        if (next.searchEffects != h.layout.preferences.searchEffects) h.setSearchEffects(next.searchEffects)
                    }
                }
                if (!placed) return false
                seen.agree(path, SyncedPrefs.extractFormat(h.layout.preferences))
            }
            path.startsWith(WEBS) -> {
                val id = path.removePrefix(WEBS).removeSuffix(".json")
                // Forgotten only when it was deleted, never because it does not read (B199).
                val web = bytes?.let { readWeb(path, it) ?: return false }
                if (!withContext(Dispatchers.Main) { replaced(path) { if (web != null) h.webs.adopt(web) else h.webs.forget(id) } }) return false
                changed += "webs"
            }
            path == PREP -> if (bytes != null) {
                val doc = PrepCodec.read(bytes.decodeToString()) ?: return false
                if (!withContext(Dispatchers.Main) { replaced(path) { h.prep.commit(doc) } }) return false
                // New games may move a matchup's measure (W.2a): the brain's cheap checks run again.
                changed += "prep"
                seen.agree(path, PrepCodec.encode(h.prep.doc).encodeToByteArray())
            }
            else -> {
                val target = file(path) ?: return false
                var written = false
                val talk = conversation(path)
                val put = withContext(Dispatchers.IO) {
                    replaced(path) {
                        val free = bytes == null || !standsOpen(path) || withContext(Dispatchers.Main) { openHere(path, bytes) }
                        written = free && write(target, bytes)
                    }
                }
                if (!put || !written) return false
                seen.forget(path)
                changed += when (val folder = path.substringBefore('/')) {
                    DeckVersions.FOLDER -> "versions"
                    FxPaths.FOLDER -> "effects"
                    ShootoutPaths.FOLDER -> "shootout"
                    "duel" -> "replays"
                    else -> folder
                }
                // A conversation that arrived from another device: what it read there is not known here (the review of G2, C).
                if (bytes != null && talk != null && h.ai.crews.here && talk !in arrived) runCatching { h.ai.crews.reviews.arrived(talk) }
            }
        }
        // Taken once it is on the disk, as a file is.
        if (path.startsWith("prefs/") || path.startsWith(WEBS)) h.kept()
        if (isFile(path)) place(path).let { (root, rel) -> if (bytes == null) names.gone(root, rel) else names.made(root, rel) }
        return true
    }

    /** The name of the conversation [path] keeps, as its file has it; null for anything else. */
    private fun conversation(path: String): String? =
        path.removePrefix("ai/sessions/").takeIf { it != path && it.endsWith(".json") && '/' !in it }?.removeSuffix(".json")

    /** Whether [path] is of a kind that may stand open here: the screen holds what the file does, and writes all of it back. */
    private fun standsOpen(path: String) = conversation(path) != null || path.startsWith("present/") || path.startsWith(REPLAYS) || path.startsWith("world/")

    /**
     * What came for [path] put on screen where that is what is open there, so that the next change is made to it and not written over
     * it (B1380). False while the screen holds what its file does not: it is offered again.
     */
    private fun openHere(path: String, bytes: ByteArray): Boolean {
        val id = path.substringAfterLast('/').removeSuffix(".json")
        // A picture or a sound is nothing anybody writes in.
        val text = runCatching { bytes.decodeToString(throwOnInvalidSequence = true) }.getOrNull() ?: return true
        return when {
            conversation(path) != null -> h.ai.cameElsewhere(id, bytes)
            path == "present/$id.json" -> !h.presentStarted || h.present.cameElsewhere(id, text)
            path == "$REPLAYS$id.json" -> !h.duelStarted || h.duel.replayCame(id, text)
            path.startsWith("world/") -> !h.worldStarted || h.world.cameElsewhere(path.removePrefix("world/"), text)
            else -> true
        }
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
        kept(d, from)
        return true
    }

    /** What came since [settle] last was, and is not written down yet. */
    private val told = LinkedHashMap<String, Version>()

    override fun took(path: String, version: Version) { told[path] = version }

    override suspend fun settle() = withContext(Dispatchers.IO) {
        // The library's folder too: its journal is gone from it once the decks are there, and is played again where the disk still has it.
        if (changed.isNotEmpty() || told.isNotEmpty()) beside.named(File(Platform.dataDir, "kai_master_tool.db"))
        beside.settle()
        memory?.took(told.toMap())
        told.clear()
    }

    override suspend fun deletes(path: String, version: Version, was: Was?) {
        // What this sync took of it before is written down first: of two lines on a thing the last one stands (B907).
        if (path in told) settle()
        withContext(Dispatchers.IO) { memory?.deletes(path, version, was) }
    }

    override fun undone(items: Map<String, Version>, snapshot: Map<String, LocalItem>) = memory?.let { SyncTaken.stands(items, it.undone, snapshot) } ?: items

    override fun publishes(at: Long) { memory?.publishes(at) }

    override fun published(at: Long): Boolean = memory?.published(at) == true

    override suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean {
        // A letter to one device, a picture or a sound is nothing to read beside another.
        val text = runCatching { bytes.decodeToString(throwOnInvalidSequence = true) }.getOrNull()
        if (text == null || '\u0000' in text || path.startsWith("ai/mail/") || InboundPath.safe(path) == null) return false
        withContext(Dispatchers.IO) { KeptAside.keep(path, bytes, from, Sha256.hex(bytes).take(8)) }
        return true
    }

    private val beside = WholeBatch()

    override suspend fun coming(files: Map<String, ByteArray>): Set<String> {
        val here = placeDecks(files)
        beside.ahead(
            files.mapNotNull { (path, bytes) ->
                val target = file(path)?.takeIf { InboundPath.safe(path) != null && takes(path, bytes) } ?: return@mapNotNull null
                // What stands in its way, a folder of its name or a file of its folder's, is [write]'s to look at.
                (target to bytes).takeIf { !target.isDirectory && generateSequence(target.parentFile) { it.parentFile }.first { it.exists() }.isDirectory && target.canonicalPath.startsWith(Platform.dataDir.canonicalPath + File.separator) }
            }.toMap(),
        )
        // Conversations are marked as come from elsewhere before they are here, so that an end in between leaves none that is not.
        val talks = files.keys.filter { it.startsWith("ai/sessions/") && it.endsWith(".json") && it.count { c -> c == '/' } == 2 }.map { it.substringAfterLast('/').removeSuffix(".json") }
        if (talks.isNotEmpty() && h.ai.crews.here) arrived += h.ai.crews.reviews.arrived(talks)
        return here
    }

    /** Decks put in the library as they were [coming], each with what it was made of. */
    private val placed = HashMap<String, ByteArray>()

    /**
     * The decks of [files] put in the library in one step. The one on the builder, and one that is not what the sync found, are [put]'s to
     * look at, and so is each where the step fails. Answers the paths of those that are there.
     */
    private suspend fun placeDecks(files: Map<String, ByteArray>): Set<String> {
        val found = stood ?: return emptySet()
        val decks = files.mapNotNull { (path, bytes) ->
            val id = SyncedDeck.idOf(path)?.takeIf { it != h.builder.deckId && takes(path, bytes) } ?: return@mapNotNull null
            SyncedDeck.read(bytes)?.let { DeckRepository.ToSave(id, it.name, it.deck, it.extended, it.notes) }
        }
        if (decks.isEmpty()) return emptySet()
        val was = found.toMap()
        val saved = runCatching {
            h.deps.deckRepository.saveAll(decks) { d, here ->
                h.builder.deckId != d.id && was[SyncedDeck.path(d.id)] == here?.let { Sha256.hex(SyncedDeck.of(it).bytes()) }
            }
        }.onFailure { if (it is CancellationException) throw it }.getOrNull() ?: return emptySet()
        withContext(Dispatchers.Main) {
            for (deck in saved.filterNotNull()) {
                val path = SyncedDeck.path(deck.entry.id)
                stands(path, Sha256.hex(SyncedDeck.of(deck).bytes()))
                h.webs.came(deck)
                h.builder.cameElsewhere(deck)
                placed[path] = files.getValue(path)
                // Opened as it was written: the builder has what came, or, edited already, the two are kept beside each other.
                if (!h.builder.arrived(deck, h.builder.stands())) SyncedDeck.read(files.getValue(path))?.let { copy(it, "another device") }
            }
        }
        if (saved.any { it != null }) changed += "decks"
        return saved.filterNotNull().mapTo(HashSet()) { SyncedDeck.path(it.entry.id) }
    }

    /** Conversations of this sync that are marked as come from elsewhere already. */
    private val arrived = HashSet<String>()

    /** The sync is over, well or not: what was written ahead and never put in its place is taken away. */
    suspend fun close() {
        // One that ended early has put files here all the same.
        withContext(NonCancellable) { settle() }
        beside.close()
    }

    /**
     * [target] written with [bytes], or deleted. False where it could not be: another program holds it, a folder with files in it has
     * its name, or a file that of its folder (B1081). It is as it was then, and offered again; taken for written, what is here would
     * go out over it, or its absence as a deletion.
     */
    private suspend fun write(target: File, bytes: ByteArray?): Boolean = withContext(Dispatchers.IO) {
        // Belt and braces: whatever the path said, the file stays inside the data folder.
        require(target.canonicalPath.startsWith(Platform.dataDir.canonicalPath + File.separator)) { "A path that leaves the data folder: $target" }
        if (bytes == null) {
            beside.named(target)
            return@withContext target.delete() || !target.isFile
        }
        val folder = target.parentFile
        beside.make(folder)
        if (!folder.isDirectory) return@withContext false
        // A folder whose files are gone is in nobody's way: from the deepest up, none but an empty one is deleted. One that holds a
        // file, or a link that may lead out of the data folder, is not touched at all.
        if (target.isDirectory) {
            if (target.walkTopDown().any { !it.isDirectory || Files.isSymbolicLink(it.toPath()) }) return@withContext false
            target.walkBottomUp().filter { it.isDirectory }.forEach { it.delete() }
            if (target.exists()) return@withContext false
        }
        try {
            beside.put(target, bytes)
            true
        } catch (e: NotReplaced) {
            false
        }
    }

    /**
     * Whether `ai/`[rel] is a seat's conversation, read by its stored mode; remembered by the file's time and size. One that cannot be
     * read ends the sync (B1094): it may be a seat's, which never leaves this device, and left out it would be told as deleted.
     */
    private fun seatSession(rel: String): Boolean {
        if (!rel.startsWith("sessions/") || !rel.endsWith(".json")) return false
        val f = File(ai, rel)
        val stamp = f.lastModified() to f.length()
        seats[rel]?.takeIf { it.first == stamp }?.let { return it.second }
        val text = try {
            words(f)
        } catch (e: java.io.IOException) {
            throw SyncException("A conversation on this device could not be read: ${f.name}. Sync again.")
        }
        val seat = AiSession.isSeatText(text)
        seats[rel] = stamp to seat
        return seat
    }

    private val seats = java.util.concurrent.ConcurrentHashMap<String, Pair<Pair<Long, Long>, Boolean>>()

    /** Every file under [root] as `prefix + relative path`, hidden and half-written ones left out. */
    private fun files(root: File, prefix: String, keep: (String) -> Boolean = { true }): List<Pair<String, File>> {
        if (!root.isDirectory) return emptyList()
        return root.walkTopDown()
            .onEnter { it == root || !it.name.startsWith(".") }
            // A folder that cannot be looked into is not an empty one: its files would read as deleted here.
            .onFail { f, _ -> throw SyncException("A folder on this device could not be read: ${f.name}. Sync again.") }
            // What a sync or a restore that was ended left beside its places is nobody's.
            .onEach { if (it.name.endsWith(WholeBatch.LEFT)) it.delete() }
            .filter { it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }
            .map { it.relativeTo(root).invariantSeparatorsPath }
            .filter { known(prefix + it) && keep(it) }
            .map { prefix + it to File(root, it) }
            .toList()
    }

    companion object {
        const val WEBS = "webs/"
        const val REPLAYS = "duel/replays/"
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
            file.writeWhole(Sync.json.encodeToString(MAP, map))
            dirty = false
        }
    }
}

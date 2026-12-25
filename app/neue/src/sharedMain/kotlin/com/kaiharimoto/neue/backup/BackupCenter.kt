package com.kaiharimoto.neue.backup

import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.files.NotReplaced
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.neue.ai.swarm.SwarmFiles
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.neue.ai.bookChanged
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.backup.BackupDeck
import com.kaiharimoto.mastertool.core.backup.BackupManifest
import com.kaiharimoto.mastertool.core.backup.BackupRoom
import com.kaiharimoto.mastertool.core.backup.Backups
import com.kaiharimoto.mastertool.core.backup.Restores
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.FolderNames
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.present.record.TakePaths
import com.kaiharimoto.neue.platform.deliverFile
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SyncPlatform
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.text.Dates
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/**
 * Backups (1.0.69): made by themselves when a new version first opens — before it changes anything —
 * and once a week, kept in `<data>/backups` (the newest ten), exported as one file, restored from one.
 * What a backup holds is read through the app ([Backups]), so it restores into any later version.
 */
class BackupCenter(private val h: NeueHolders) {
    val dir = File(Platform.dataDir, "backups")
    private val marker = File(dir, "last-version.txt")

    /** The version a backup is owed from, for as long as one is: a first that could not be made, or was cut off. */
    private val owed = File(dir, "owed.txt")
    private val lock = Mutex()

    /** Whether files are named by Windows' rules here (`InboundPath.named`). */
    internal var windows = Platform.os == DesktopOs.WINDOWS

    /** The names the disk has, for one restore. */
    internal var names: () -> FolderNames = { FolderNames() }

    /** The backup last put back, by its name: the next one made does not let go of it (B1000). */
    private var cameFrom: String? = null
    private val scope = Background.scope("backups", Dispatchers.Default)

    var working by mutableStateOf<String?>(null)
        private set

    /** Bumped when the list changes, so Settings reads it again. */
    var revision by mutableStateOf(0)
        private set

    data class Entry(val file: File, val manifest: BackupManifest)

    fun list(): List<Entry> = files().map(::entry)

    /** The backups in [dir], newest first, unread. */
    private fun files(): List<File> = dir.listFiles { f -> f.isFile && f.extension == Backups.EXTENSION }.orEmpty()
        .sortedByDescending { it.name }

    /** What each backup file said about itself, by name, while its size and time are what they were. */
    private class Read(val length: Long, val modified: Long, val manifest: BackupManifest?)
    private val manifests = ConcurrentHashMap<String, Read>()

    private fun entry(f: File): Entry {
        val length = f.length()
        val modified = f.lastModified()
        val known = manifests[f.name]?.takeIf { it.length == length && it.modified == modified }
        val manifest = known?.manifest ?: readManifest(f).also { manifests[f.name] = Read(length, modified, it) }
        return Entry(f, manifest ?: BackupManifest(at = modified, reason = f.nameWithoutExtension.substringAfter(' ')))
    }

    /**
     * As the app opens: which version is here, and then a backup, when this is a new version over existing work, or a week has
     * passed. The version is written first and whatever comes of the backup: the Rust app's start tells by it whose data the
     * folder holds. What is owed is kept beside it, and tried again at the next opening (B116).
     */
    fun onOpen() {
        scope.launch {
            lock.withLock {
                fun said(file: File) = runCatching { file.readText().trim() }.getOrNull()
                val from = (said(owed) ?: said(marker))?.takeIf { it.isNotBlank() }
                dir.mkdirs()
                fun owes() { if (from != Platform.version) runCatching { owed.writeText(from.orEmpty()) } }
                owes()
                runCatching { marker.writeText(Platform.version) }.onFailure {
                    // The last room there was went to what is owed, and who is here matters more.
                    owed.delete()
                    runCatching { marker.writeText(Platform.version) }
                    owes()
                }
                runCatching {
                    val hasData = h.deps.deckRepository.hasAny() || File(h.ai.files.root, "MEMORY.md").isFile
                    // Only the newest is read: the others' manifests are not needed to decide.
                    val lastAt = files().firstOrNull()?.let(::entry)?.manifest?.at
                    Backups.due(from, Platform.version, lastAt, h.deps.now(), hasData)?.let { write(it) }
                }.onSuccess { owed.delete() }.onFailure { e ->
                    val why = e.message ?: e::class.simpleName
                    h.neue.note = Note("A backup could not be made: $why. Neue tries again when it next opens", lastsMs = 30_000)
                }
            }
        }
    }

    fun backUpNow() {
        scope.launch {
            lock.withLock {
                val made = runCatching { write("By hand") }
                h.neue.note = Note(if (made.isSuccess) "Backed up" else "The backup could not be made")
            }
        }
    }

    /** The newest backup, or a fresh one, handed to the person to keep elsewhere. */
    fun export() {
        scope.launch {
            val file = lock.withLock { runCatching { write("Export") }.getOrNull() }
            if (file == null) {
                h.neue.note = Note("The backup could not be made")
                return@launch
            }
            withContext(Dispatchers.Main) { deliverFile(file.name, "application/zip", file.readBytes())?.let { h.neue.note = Note(it) } }
        }
    }

    /**
     * What a restore does, said before one. What it puts back counts as changed now, so with sync on it goes to the other
     * devices over what they have, which a backup made here does not hold (B184).
     */
    val restores: String
        get() = RESTORES + if (h.neue.prefs.sync.service == SyncPrefs.OFF) "" else RESTORES_AND_SYNCS

    /** A backup file the person picks, restored. */
    fun restoreFromFile() {
        scope.launch {
            if (atATable()) return@launch
            val picked = withContext(Dispatchers.Main) { Platform.pick("Choose a backup to restore", setOf(Backups.EXTENSION, "zip")) } ?: return@launch
            restore(picked.name, picked.bytes)
        }
    }

    fun restore(entry: Entry) {
        scope.launch { restore(entry.file.name, entry.file.readBytes()) }
    }

    /**
     * Whether a duel is open to another device, which a backup would take off the table while the other plays on (2026-12,
     * B318). The person is told to leave it first.
     */
    private fun atATable(): Boolean {
        if (!h.duelStarted || h.duel.network.role == null) return false
        h.neue.note = Note(LEAVE_FIRST)
        return true
    }

    /**
     * Puts a backup's work back: every deck in it as it was there, its settings, webs, prep, Ai's notes
     * and pictures. Nothing made since is deleted — a deck made after the backup stays — and a backup of
     * how things are now is made first, so a restore can itself be undone; that one lets go of none, so whoever
     * looks for the good one, one restore after another, still has them all (B1000). [named] is the file's name.
     */
    private suspend fun restore(named: String, bytes: ByteArray) = lock.withLock {
        if (atATable()) return@withLock
        working = "Restoring"
        try {
            val entries = unzip(bytes)
            val manifest = entries[BackupManifest.NAME]?.let { readManifest(it) } ?: run {
                h.neue.note = Note("That file is not a Neue Master Tool backup")
                return@withLock
            }
            cameFrom = named
            write("Before restoring", trims = false)
            // The backup just made said it was done: the restore is not (I.4, the round trip found Settings saying nothing
            // was happening while the files went back).
            working = "Restoring"
            var decks = 0
            var unread = 0
            val restoredCampaigns = LinkedHashSet<String>()
            var unnamed = 0
            val folded = mutableListOf<String>()
            val held = mutableListOf<String>()
            // One another program has open stays as it is here, and the rest comes back (B1085).
            suspend fun put(target: File, data: ByteArray) = try {
                this@BackupCenter.put(target, data)
            } catch (e: NotReplaced) {
                held += target.relativeTo(Platform.dataDir).invariantSeparatorsPath
            }
            val names = names()
            entries.forEach { (name, data) ->
                val file = '/' in name && !name.startsWith("decks/") && InboundPath.restorable(name) != null
                val (root, rel) = if (name.startsWith("ai/")) h.ai.files.root to name.removePrefix("ai/") else Platform.dataDir to name
                when {
                    // A file this system has none of the name of is left out, and the rest comes back (B572).
                    file && !InboundPath.named(name, windows) -> unnamed++
                    // So is one whose name differs only in capitals from a file's, on a disk that has one file for both (B1064).
                    file && names.other(root, rel, clear = true) -> folded += name
                    // Before the decks' branch: a version is never restored as a deck (Phase G, G.8).
                    name.startsWith("${DeckVersions.FOLDER}/") && safe(name) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("decks/") -> runCatching { Backups.json.decodeFromString(BackupDeck.serializer(), data.decodeToString()) }.onFailure { unread++ }.getOrNull()?.let { d ->
                        val stored = h.deps.deckRepository.save(d.id, d.name, Deck(d.main.map(::CardId), d.extra.map(::CardId), d.side.map(::CardId)), d.extended, d.notes)
                        withContext(Dispatchers.Main) { h.webs.came(stored) }
                        decks++
                    }
                    name.startsWith("ai/") && safe(name) -> put(File(h.ai.files.root, name.removePrefix("ai/")), Restores.file(name, data))
                    // Heavy Swarm's record (Phase X, X.md §5.7): a campaign, its log, its journal and its gates, by name.
                    name.startsWith("ai/") && InboundPath.restorable(name) != null -> {
                        put(File(h.ai.files.root, name.removePrefix("ai/")), data)
                        SwarmPaths.campaignOfLog(name.removePrefix("ai/"))?.let { restoredCampaigns += it }
                    }
                    name.startsWith("custom-art/") && safe(name) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("present/") && safe(name) && TakePaths.syncs(name.removePrefix("present/")) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("duel/") && safe(name) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("world/") && safe(name) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("${ShootoutPaths.FOLDER}/") && safe(name) -> put(File(Platform.dataDir, name), data)
                    name.startsWith("${FxPaths.FOLDER}/") && safe(name) && FxPaths.syncs(name.removePrefix("${FxPaths.FOLDER}/")) -> put(File(Platform.dataDir, name), data)
                }
                if (file) names.made(root, rel)
            }
            // A campaign restored from a backup never runs from a file: it waits, paused, for the person's Go on (the X.2 review).
            // Through the campaigns' own lock when they are running here, so no two lines share a number.
            restoredCampaigns.forEach { id ->
                runCatching {
                    if (h.swarmStarted) h.swarm.campaigns.append(id) { n -> CampaignEntry(n, System.currentTimeMillis(), CampaignKinds.PAUSED, why = SwarmFiles.RESTORED) }
                    else SwarmFiles.pauseRestored(h.ai.files.root, id)
                }
            }
            val neue = entries[NEUE]?.let { runCatching { Backups.json.decodeFromString(NeuePreferences.serializer(), it.decodeToString()) }.getOrNull() }
            val ui = entries[LAYOUT]?.let { runCatching { Backups.json.decodeFromString(UiPreferences.serializer(), it.decodeToString()) }.getOrNull() }
            val webs = entries[WEBS]?.let { runCatching { Backups.json.decodeFromString(WebLibrary.serializer(), it.decodeToString()) }.getOrNull() }
            val prep = entries[PREP]?.let { PrepCodec.read(it.decodeToString()) }
            // What is in the backup and does not read is said: what is here stays, and nobody is told it came back.
            val left = listOf(NEUE to neue to "settings", LAYOUT to ui to "settings", WEBS to webs to "webs", PREP to prep to "events and games")
                .mapNotNull { (of, what) -> what.takeIf { of.first in entries && of.second == null } }.distinct()
            withContext(Dispatchers.Main) {
                // This device's own sync and setup stay: a backup from another device must not move them.
                // So does all that opens this computer, runs a program on it or says what Ai may do by itself (`Restores`).
                neue?.let { restored -> h.neue.update { Restores.settings(restored, it) } }
                ui?.let { restored ->
                    h.layout.update { restored }
                    h.setFormat(restored.format)
                    h.setSearchEffects(restored.searchEffects)
                }
                webs?.let { h.webs.restore(it) }
                prep?.let { h.prep.commit(it) }
                h.decksReload++
                h.builder.deckId?.let { id -> if (!h.builder.dirty) h.builder.load(id) }
                h.ai.bookChanged()
                h.customArt.reload()
                h.world.reload()
                h.versions.reload()
                if (h.shootoutStarted) h.shootout.reload()
                if (h.effectsStarted) h.effects.reload()
                if (h.mapperStarted) h.mapper.reload()
                h.present.reload()
                h.duel.reload()
                h.duel.reloadRulings()
                h.duel.reloadResults()
                val stays = if (left.isEmpty()) "" else ". Its ${left.joinToString(" and ")} could not be read, so yours stay as they were"
                val connect = if (Restores.toConnect(neue, h.neue.prefs)) ". Connect Ai again in Settings: a backup does not bring that" else ""
                val out = when (unnamed) {
                    0 -> ""
                    1 -> ". One file was left out: Windows has no files of its name"
                    else -> ". $unnamed files were left out: Windows has no files of their names"
                }
                val same = when (folded.size) {
                    0 -> ""
                    1 -> ". “${folded[0]}” was left out: a file here differs from it only in capitals"
                    else -> ". ${folded.size} files were left out, each differing from one here only in capitals: ${folded.take(3).joinToString()}" + if (folded.size > 3) " and ${folded.size - 3} more" else ""
                }
                val open = when (held.size) {
                    0 -> ""
                    1 -> ". “${held[0]}” could not be replaced, and is as it was: another program may have it open"
                    else -> ". ${held.size} files could not be replaced, and are as they were: ${held.take(3).joinToString()}" + if (held.size > 3) " and ${held.size - 3} more" else ""
                }
                h.neue.note = Note("Restored $decks decks from ${date(manifest.at)}${Restores.without(unread)}$out$same$open$stays$connect")
            }
        } catch (e: Exception) {
            h.neue.note = Note("The backup could not be restored: ${e.message ?: e::class.simpleName}")
        } finally {
            working = null
            revision++
        }
    }

    /** One backup written into [dir], and where it [trims] the oldest let go past ten; the file. */
    private suspend fun write(reason: String, trims: Boolean = true): File {
        working = "Backing up"
        try {
            val now = h.deps.now()
            dir.mkdirs()
            val named = Backups.fileName(STAMP.format(Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault())), reason)
            val target = File(dir, Backups.freeName(named, dir.listFiles { f -> f.isFile }.orEmpty().map { it.name }))
            val temp = File(dir, ".${target.name}.tmp")
            var decks = 0
            var files = 0
            // Prep's last typed change, written before the stored document is read.
            h.prep.settle()
            // Written straight to the temporary file — the same entries in the same order as when the
            // whole zip was built in memory first, without holding it (twice) as it was copied out.
            withContext(Dispatchers.IO) {
                try {
                    ZipOutputStream(temp.outputStream().buffered()).use { zip ->
                        fun add(name: String, data: ByteArray) {
                            zip.putNextEntry(ZipEntry(name))
                            zip.write(data)
                            zip.closeEntry()
                        }
                        h.deps.deckRepository.all().forEach { d ->
                            val e = d.entry
                            add(
                                "decks/${e.id}.json",
                                Backups.json.encodeToString(
                                    BackupDeck.serializer(),
                                    BackupDeck(e.id, e.name, e.deck.main.map { it.value }, e.deck.extra.map { it.value }, e.deck.side.map { it.value }, e.notes, d.extended, e.createdAtEpochMs, e.updatedAtEpochMs),
                                ).encodeToByteArray(),
                            )
                            decks++
                        }
                        // One this version cannot read goes in as it is stored: as this version has it, it would be the defaults, and
                        // a restore would put those over good ones elsewhere (B514).
                        val unread = h.deps.preferencesRepository::unread
                        add(NEUE, (unread(NeuePreferences.KEY) ?: Backups.json.encodeToString(NeuePreferences.serializer(), h.neue.prefs)).encodeToByteArray())
                        add(LAYOUT, (unread(PreferencesRepository.KEY) ?: Backups.json.encodeToString(UiPreferences.serializer(), h.layout.preferences)).encodeToByteArray())
                        add(WEBS, (unread(WebLibrary.KEY) ?: Backups.json.encodeToString(WebLibrary.serializer(), h.deps.preferencesRepository.loadWebs())).encodeToByteArray())
                        add(PREP, (unread(PrepDoc.KEY) ?: PrepCodec.encode(h.deps.preferencesRepository.loadPrep())).encodeToByteArray())
                        // Never the keys or the CLIs' folder: `secrets/` and `cli-run/` (1.0.99) are not walked, and
                        // their pre-1.0.99 places in Ai's folder are left out here for a device not yet migrated.
                        tree(h.ai.files.root).filter { !NeueSyncLocal.privateToDevice(it.first) || SwarmPaths.backedUp(it.first) }.forEach { (rel, f) -> add("ai/$rel", f.readBytes()); files++ }
                        tree(File(Platform.dataDir, "custom-art")).forEach { (rel, f) -> add("custom-art/$rel", f.readBytes()); files++ }
                        // Takes (1.1.13) never: minutes of camera each, and this device's own (`TakePaths.syncs`).
                        tree(File(Platform.dataDir, "present")).filter { !it.first.endsWith(".tmp") && TakePaths.syncs(it.first) }.forEach { (rel, f) -> add("present/$rel", f.readBytes()); files++ }
                        // The duel in play (1.0.74), and later its replays and combos.
                        tree(File(Platform.dataDir, "duel")).filter { !it.first.endsWith(".tmp") }.forEach { (rel, f) -> add("duel/$rel", f.readBytes()); files++ }
                        // Ai World's worlds (1.0.97): their files, boards and logs.
                        tree(File(Platform.dataDir, "world")).filter { NeueSyncLocal.worldSyncs(it.first) }.forEach { (rel, f) -> add("world/$rel", f.readBytes()); files++ }
                        // Shootout's trials (1.1.2): every deck's, alone and per matchup.
                        tree(File(Platform.dataDir, ShootoutPaths.FOLDER)).filter { !it.first.endsWith(".tmp") }.forEach { (rel, f) -> add("${ShootoutPaths.FOLDER}/$rel", f.readBytes()); files++ }
                        // Each deck's versions (Phase G, G.8).
                        tree(File(Platform.dataDir, DeckVersions.FOLDER)).filter { it.first.endsWith(".json") }.forEach { (rel, f) -> add("${DeckVersions.FOLDER}/$rel", f.readBytes()); files++ }
                        // The effects library (Phase D step 2); never `fxcache/`, which each device recomputes.
                        tree(File(Platform.dataDir, FxPaths.FOLDER)).filter { FxPaths.syncs(it.first) }.forEach { (rel, f) -> add("${FxPaths.FOLDER}/$rel", f.readBytes()); files++ }
                        add(
                            BackupManifest.NAME,
                            Backups.json.encodeToString(
                                BackupManifest.serializer(),
                                BackupManifest(version = Platform.version, at = now, reason = reason, device = SyncPlatform.deviceName, decks = decks, files = files),
                            ).encodeToByteArray(),
                        )
                    }
                } catch (e: Throwable) {
                    temp.delete()
                    throw e
                }
            }
            return withContext(Dispatchers.IO) {
                // A backup that never came to its place was not made, and a rename only says so by its answer.
                try {
                    WholeFiles.place(temp, target)
                } catch (e: IOException) {
                    temp.delete()
                    throw e
                }
                if (trims) {
                    // Neither the one just made, which goes by a name before the others' where a clock was ahead, nor the last put back.
                    val (stay, others) = dir.listFiles { f -> f.isFile && f.extension == Backups.EXTENSION }.orEmpty().map { it.name }.partition { it == target.name || it == cameFrom }
                    Backups.toDelete(others, Backups.KEEP - stay.size).forEach { File(dir, it).delete() }
                }
                revision++
                target
            }
        } finally {
            working = null
        }
    }

    private fun tree(root: File): List<Pair<String, File>> =
        if (!root.isDirectory) emptyList() else root.walkTopDown().onEnter { it == root || !it.name.startsWith(".") }
            .filter { it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }
            .map { it.relativeTo(root).invariantSeparatorsPath to it }.toList()

    /** What is left of the stream, [most] bytes of it at the most (`readNBytes` is not on every Android the APK runs on). */
    private fun InputStream.upTo(most: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val chunk = ByteArray(64 * 1024)
        while (out.size() < most) {
            val n = read(chunk, 0, minOf(chunk.size, most - out.size()))
            if (n < 0) break
            out.write(chunk, 0, n)
        }
        return out.toByteArray()
    }

    /** Every entry of a backup, within what one of its size may hold ([BackupRoom]). */
    private fun unzip(bytes: ByteArray): Map<String, ByteArray> = buildMap {
        val room = BackupRoom(bytes.size.toLong())
        ZipInputStream(bytes.inputStream()).use { zip ->
            while (true) {
                val e = zip.nextEntry ?: break
                val data = zip.upTo(room.next.toInt() + 1)
                room.take(data.size.toLong())
                if (!e.isDirectory) put(e.name, data)
            }
        }
    }

    /**
     * The manifest is a backup's last entry, so it is found through the zip's central directory —
     * one seek — rather than by inflating every entry before it; a file whose directory cannot be
     * read is walked as before.
     */
    private fun readManifest(f: File): BackupManifest? = runCatching {
        ZipFile(f).use { zip -> zip.getEntry(BackupManifest.NAME)?.let { e -> zip.getInputStream(e).use { readManifest(it.upTo(MANIFEST_MOST)) } } }
    }.getOrElse { walkManifest(f) }

    private fun walkManifest(f: File): BackupManifest? = runCatching {
        ZipInputStream(f.inputStream()).use { zip ->
            generateSequence { zip.nextEntry }.firstOrNull { it.name == BackupManifest.NAME }?.let { readManifest(zip.upTo(MANIFEST_MOST)) }
        }
    }.getOrNull()

    private fun readManifest(bytes: ByteArray): BackupManifest? = runCatching { Backups.json.decodeFromString(BackupManifest.serializer(), bytes.decodeToString()) }.getOrNull()

    private suspend fun put(target: File, data: ByteArray) = withContext(Dispatchers.IO) {
        if (!target.canonicalPath.startsWith(Platform.dataDir.canonicalPath + File.separator)) return@withContext
        target.writeWhole(data)
    }

    /** A name inside its own folder: nothing in a backup may write outside the app's. */
    private fun safe(name: String) = InboundPath.safe(name) != null

    companion object {
        /** A manifest is a few lines. */
        private const val MANIFEST_MOST = 1024 * 1024
        private const val LEAVE_FIRST = "Leave the table first: a backup is not put back while a duel is open to another device"
        private const val RESTORES = "Your decks, settings, webs, Prep, notes and pictures as they were. Nothing made since is deleted, and how things are now is backed up first."
        private const val RESTORES_AND_SYNCS = " Sync is on: your other devices get what is put back too, as your newest changes."
        private const val NEUE = "prefs/neue.ui.json"
        private const val LAYOUT = "prefs/deckbuilder.ui.json"
        private const val WEBS = "prefs/neue.webs.json"
        private const val PREP = "prefs/neue.prep.json"
        private val STAMP = DateTimeFormatter.ofPattern("yyyy-MM-dd HHmm")

        /** When a backup was made, as the family writes a moment (`Dates.short`): "3 Oct, 23:46", the year only when not this one. */
        fun date(at: Long): String =
            Dates.short(at, ZoneId.systemDefault().rules.getOffset(Instant.ofEpochMilli(at)).totalSeconds / 60, System.currentTimeMillis())
    }
}

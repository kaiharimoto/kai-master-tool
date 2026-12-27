package com.kaiharimoto.neue.sync

import com.kaiharimoto.neue.remote.remoteMailDesk
import com.kaiharimoto.neue.remote.remoteTells
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.ai.bookChanged
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.sync.Cloud
import com.kaiharimoto.mastertool.core.sync.CloudSignIn
import com.kaiharimoto.mastertool.core.sync.CloudTokens
import com.kaiharimoto.mastertool.core.sync.GoogleDriveStore
import com.kaiharimoto.mastertool.core.sync.ManifestCache
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncCopies
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncReport
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.map
import com.kaiharimoto.mastertool.core.sync.WebDavStore
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.platform.DamagedDatabase
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import com.kaiharimoto.mastertool.core.present.pictureNames
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import com.kaiharimoto.neue.ai.recheckMatchups
import kotlinx.coroutines.selects.select
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Sync, for the app's lifetime (1.0.68): where this device syncs to (`NeuePreferences.sync`, with any
 * password or token in `SecretStore`), one sync at a time, what the last one did, and the sign-in to the
 * clouds. Settings › Sync is its face; it runs by itself on opening, a little after anything is saved,
 * and on a change to another device's manifest while the app is open.
 */
class SyncCenter(private val h: NeueHolders) {
    private val dir = File(Platform.dataDir, "sync")
    private val stores = SyncStores(Platform.dataDir, dir)
    private val memory = SyncMemory(dir, SyncMark(h.deps.preferencesRepository), stores) { DamagedDatabase.names() + UnreadDocuments.names() }
    private val seen = SeenTimes(File(dir, "seen.json")) { h.deps.now() }
    private val queue = SyncQueue()
    private var checks = SyncChecks()
    private var activeGuide by mutableStateOf<String?>(null)
    private var checkedVersion by mutableStateOf(-1)
    private var checkedPlace by mutableStateOf<String?>(null)
    private var recoveryFiles by mutableStateOf(emptySet<String>())
    var guideArt by mutableStateOf(GuideArtTransfers())
        private set
    private val scope = Background.scope("sync", Dispatchers.Default)
    private val http by lazy { HttpClientFactory.create() }

    /** What the app was about to delete for another device as it ended is looked at: before any sync, and before a backup is put back. */
    val began: Job = scope.launch {
        runCatching {
            val files = NeueSyncLocal(h, seen, stores, memory)
            memory.began { files.isHere(it) }
        }.onFailure { if (it is CancellationException) throw it else DiagnosticLog.event("sync: what was being deleted could not be looked at: ${it::class.simpleName}") }
    }

    var running by mutableStateOf(false)
        private set
    var last by mutableStateOf<SyncReport?>(null)
        private set
    var problem by mutableStateOf<String?>(null)
        private set

    /** The cloud being signed in to, while the browser is out. */
    var signingIn by mutableStateOf<Cloud?>(null)
        private set

    val prefs: SyncPrefs get() = h.neue.prefs.sync
    val on: Boolean get() = prefs.service != SyncPrefs.OFF && configured(prefs)

    /** What Ai is called here, for Settings' words. */
    val aiName: String get() = h.neue.prefs.ai.name

    /** What the other devices call this one. */
    val deviceName: String get() = prefs.deviceName.ifBlank { SyncPlatform.deviceName }

    /** Whether [p] says enough to sync: a folder chosen, a server given, a cloud signed in. */
    fun configured(p: SyncPrefs): Boolean = when (p.service) {
        SyncPrefs.FOLDER -> !p.folder.isNullOrBlank()
        SyncPrefs.WEBDAV -> p.webdavUrl.isNotBlank() && SecretStore.get(WEBDAV_KEY) != null
        else -> Cloud.of(p.service)?.let { SecretStore.get(key(it)) != null } ?: false
    }

    fun update(change: (SyncPrefs) -> SyncPrefs) = h.neue.update { it.copy(sync = change(it.sync)) }

    private var checkedPresent = -1

    /** Whether the person was told, since the app was opened, that sync stopped for its server's address. */
    private var toldNotEncrypted = false

    /** A completed transfer is different from a second device seeing the document and every pinned file. */
    fun presentationStatus(p: com.kaiharimoto.mastertool.core.present.Presentation): String {
        if (h.presentStarted && h.present.saving) return h.present.saveProblem ?: "Saving here…"
        if (!on) return "On this device. Connect both devices in Settings › Sync or export a travel copy."
        if (running) return "Checking presentations…"
        problem?.let { return it }
        val report = last?.takeIf { checkedPlace == place(prefs) && checkedPresent == h.presentChanges.value }
            ?: return if (prefs.auto) "Waiting for sync." else "Saved here. Tap Sync now."
        val files = p.pictureNames().map { "present/media/$it" } + "present/${p.id}.json"
        if (files.any { it !in report.presentationPeers }) return "Some files have not synced. Check pictures and sync again."
        val peers = files.map { report.presentationPeers.getValue(it) }.reduce { a, b -> a intersect b }
        return if (peers.isEmpty()) "Synced ${clock(report.at)}. No other device has confirmed this copy yet."
            else "Matched ${peers.mapNotNull { report.peerNames[it] }.joinToString()} ${clock(report.at)}."
    }

    fun openGuide(deckId: String) {
        activeGuide = deckId
        if (prefs.auto) syncNow(quiet = true)
    }

    fun closeGuide(deckId: String) {
        if (activeGuide != deckId) return
        activeGuide = null
        if (prefs.auto && checkedVersion != h.ai.bookVersion) syncNow(quiet = true)
    }

    fun guideRecoveries(deckId: String): List<String> {
        val prefix = GuideBook.path(deckId).substringAfterLast('/').removeSuffix("book.json")
        return recoveryFiles.filter { path ->
            val leaf = path.substringBeforeLast('/').substringAfterLast('/')
            (leaf == "${prefix}book.json" || leaf == "${prefix}notes.json") &&
                path == "${Sync.GUIDE_RECOVERY}/$leaf/${path.substringAfterLast('/')}" &&
                path.substringAfterLast('/').matches(Regex("[a-f0-9]{64}\\.json"))
        }.sorted()
    }

    /** Sending a file and receiving a second device's acknowledgement are different states. */
    fun guideStatus(deckId: String): String {
        if (!on) return "On this device. Connect both devices in Settings › Sync."
        if (running) return "Checking this guide…"
        problem?.let { return "Saved here. $it" }
        val report = last?.takeIf { checkedPlace == place(prefs) }
            ?: return if (prefs.auto) "Waiting for the first sync." else "Automatic sync is off. Tap Sync now."
        val path = "ai/" + GuideBook.path(deckId)
        if (checkedVersion != h.ai.bookVersion) return if (prefs.auto) "Saved here. Waiting to sync…" else "Saved here. Tap Sync now."
        val peers = report.guidePeers[path] ?: return "Checked ${clock(report.at)}. No guide for this deck on the connected devices."
        val result = if (peers.isEmpty()) "Synced ${clock(report.at)}. Waiting for another device."
            else "Matched ${peers.joinToString()} ${clock(report.at)}."
        return if (guideArt.failed > 0) "$result Artwork pending." else result
    }

    suspend fun followDevices() {
        syncNow(quiet = true)
        // not ambient: the paired desk must hear a remote edit even while its window is idle.
        snapshotFlow { activeGuide != null || h.ai.remoteOpen }.collectLatest { reading ->
            val every = when {
                reading -> 10_000L
                prefs.service == SyncPrefs.GOOGLE_DRIVE -> 20_000L
                else -> 180_000L
            }
            // not ambient: polls the sync store while automatic sync is on, cancelled on phone background.
            while (true) {
                delay(every)
                request(SyncQueue.Request.CHECK)
            }
        }
    }

    fun syncNow(quiet: Boolean = false) =
        request(if (quiet) SyncQueue.Request.SAVE else SyncQueue.Request.MANUAL)

    private fun request(request: SyncQueue.Request) {
        if (prefs.service == SyncPrefs.OFF || !queue.offer(request)) return
        scope.launch {
            // A sync before the web and Prep loads could publish deletions of those files.
            snapshotFlow { h.neue.ready && h.webs.loaded && h.prep.loaded }.first { it }
            began.join()
            while (true) {
                val next = queue.next() ?: break
                run(next)
            }
        }
    }

    /**
     * A little after anything that travels changes — a deck saved, a setting, a web, prep, Ai's notes, a
     * picture — a quiet sync (1.0.68). The window runs this once everything is read. What is watched is
     * taken by reference on the main thread, and the settings' synced part and prep's hash worked out
     * off it (1.0.92): a pinch changes the settings on every event, and none of that travels.
     */
    suspend fun followChanges() {
        snapshotFlow { Watched(h.decksReload, h.neue.prefs, h.layout.preferences.format, h.webs.revision, h.prep.doc, h.ai.bookVersion, h.customArt.version, h.presentChanges.value) }
            .conflate()
            .map { w -> withContext(Dispatchers.Default) { w.key() } }
            .distinctUntilChanged()
            .drop(1)
            .collectLatest {
                delay(1_500)
                if (h.neue.prefs.sync.auto) syncNow(quiet = true)
            }
    }

    /** What [followChanges] watches, as read: compared by what [key] makes of it, never by itself. */
    private class Watched(
        val decks: Int,
        val prefs: NeuePreferences,
        val format: Any?,
        val webs: Int,
        val prep: PrepDoc,
        val book: Int,
        val art: Int,
        val presentations: Int,
    ) {
        fun key(): List<Any?> = listOf(decks, SyncedPrefs.extract(prefs).contentHashCode(), format, webs, prep.hashCode(), book, art, presentations)
    }

    /** The other devices' manifests as last read from [manifestsAt], for the app's lifetime: never stored. */
    private var manifests = ManifestCache()
    private var manifestsAt: String? = null

    private suspend fun run(request: SyncQueue.Request) {
        val quiet = request != SyncQueue.Request.MANUAL
        var local: NeueSyncLocal? = null
        var copies: SyncCopies? = null
        var folder: SyncStore? = null
        var reloaded = false
        try {
            val p = prefs
            if (!configured(p) || (quiet && !p.auto)) return
            val where = place(p)
            if (where != manifestsAt) {
                manifests = ManifestCache()
                manifestsAt = where
                checks = SyncChecks()
                last = null
                problem = null
                guideArt = GuideArtTransfers()
            }
            val now = h.deps.now()
            val store = store(p)?.also { folder = it } ?: return
            if (request == SyncQueue.Request.CHECK && !checks.ready(now)) return
            if (request == SyncQueue.Request.CHECK && store is GoogleDriveStore && checks.canProbe(now) && guideArt.failed == 0) {
                tellPhones(whole = phoneTook())
                if (!mailWaits()) {
                    val mine = memory.onDisk?.device + ".json"
                    if (checks.unchanged(store.deviceStamps()?.minus(mine))) return
                }
            }
            tellPhones(whole = true)
            running = true
            // "Sync that device again", another device says of a file the place lost.
            if (request == SyncQueue.Request.MANUAL) manifests.lookAgain()
            settleOpenDeck()
            val presentVersion = withContext(Dispatchers.Main) {
                h.flushPresent()
                if (h.presentStarted) h.present.saveProblem?.let { throw SyncException(it) }
                h.presentChanges.value
            }
            val files = NeueSyncLocal(h, seen, stores, memory)
            local = files
            files.ready()
            val state = memory.read(where, ::newDevice)
            val version = h.ai.bookVersion
            val lists = SyncCopies(store, now, memory.copies) { memory.copies = it }.also { copies = it }
            val (next, report) = SyncEngine(lists, files, state.device, deviceName, { h.deps.now() }, manifests).run(state)
            if (where != place(prefs)) return
            // The comparison excludes time alone to avoid rewriting the entire state on an idle desk.
            if (memory.onDisk?.copy(lastSync = 0) != next.copy(lastSync = 0) || !memory.settled(where)) {
                h.kept()
                memory.write(next, where)
            } else memory.ended()
            seen.save()
            val others = if (store is GoogleDriveStore) store.stamps(Sync.DEVICES)
                .filterKeys { it.endsWith(".json") && it != "${state.device}.json" } else null
            checks.complete(report.at, others)
            val originals = next.items.filter { (name, v) -> name.startsWith("${Sync.GUIDE_RECOVERY}/") && v.content != null }.keys + report.recoveries
            withContext(Dispatchers.Main) {
                val unedited = version == h.ai.bookVersion
                reloaded = true
                reload(files.changed)
                if (unedited) checkedVersion = h.ai.bookVersion
                checkedPresent = presentVersion
                checkedPlace = where
                recoveryFiles = originals
                guideArt = GuideArtTransfers(guideArt.sent + files.guideArt.sent, guideArt.received + files.guideArt.received, files.guideArt.failed)
                // Said in the log as one begins to wait, not at every look.
                (report.unread - last?.unread.orEmpty().toSet()).forEach { DiagnosticLog.note("sync", "$it cannot be read on one of its sides: it waits as it is") }
                last = report
                problem = null
                if (report.aside.isNotEmpty()) h.neue.note = Note(aside(report.aside))
            }
            runCatching { h.ai.remoteMailDesk() }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            checks.failed(h.deps.now(), (e as? SyncException)?.waitMs)
            problem = if (e is SyncException) e.message else "Sync could not finish: ${e.message ?: e::class.simpleName}"
            // It worked before the app was updated, and stops for good until the address is changed: said once, whoever asked (B665).
            val stopped = e is SyncException && e.message == WebDavStore.NOT_ENCRYPTED && !toldNotEncrypted
            if (stopped) toldNotEncrypted = true
            if (!quiet || stopped) h.neue.note = Note(problem ?: "Sync could not finish", lastsMs = if (stopped) 30_000 else 6_000)
        } finally {
            local?.close()
            (folder as? FileFolderStore)?.close()
            running = false
            // Said even where the sync then ended for something else: it is said this once.
            copies?.firstPassed?.firstOrNull()?.let { h.neue.note = Note(passedBy(it), lastsMs = 30_000) }
            // Files installed before an unrelated download failed are already readable.
            if (!reloaded) local?.let { withContext(Dispatchers.Main) { reload(it.changed) } }
        }
    }

    /** One that cannot be written is written after the next sync, or before the one after. */
    private suspend fun tellPhones(whole: Boolean) {
        try { h.ai.remoteTells(whole) } catch (e: CancellationException) { throw e } catch (e: Exception) { DiagnosticLog.note("remote", DiagnosticLog.fault(e)) }
    }

    /** Whether another device took what the phones were last shown, so that one is open: how far a crew has come is then sent as it goes. */
    private fun phoneTook(): Boolean = memory.onDisk?.let { on ->
        on.items["ai/${RemoteMail.FEED}"]?.content?.let { manifests.tookElsewhere(on.device, "ai/${RemoteMail.FEED}", it) }
    } ?: false

    /** Whether what the phones are shown is other than what the last sync left at the place. */
    private suspend fun mailWaits(): Boolean = withContext(Dispatchers.IO) {
        val ai = File(Platform.dataDir, "ai")
        val agreed = memory.onDisk?.items.orEmpty()
        File(ai, "mail/desk").walk().filter { it.isFile && it.name.endsWith(".json") && !it.name.startsWith(".") }.any { f ->
            agreed["ai/" + f.relativeTo(ai).invariantSeparatorsPath]?.content != runCatching { Sha256.hex(f.readBytes()) }.getOrNull()
        }
    }

    /** What a file that travels is to the person, by its path. */
    private fun called(path: String): String = when {
        path == "ai/SOUL.md" -> "Ai's voice"
        path.startsWith("ai/skills/") -> "Ai's skill “${path.removePrefix("ai/skills/").substringBefore('/')}”"
        path.startsWith("ai/sessions/") -> "A conversation with Ai"
        path.startsWith("present/") -> "A presentation"
        path.startsWith("duel/replays/") -> "A replay"
        path.startsWith("world/") -> "A file of Ai's World"
        path.startsWith("effects/") -> "A card's effect"
        else -> "“$path”"
    }

    /** What is said of the files changed on two devices, whose older version was put aside. */
    private fun aside(paths: List<String>): String {
        val what = called(paths[0]) + when (paths.size) {
            1 -> " was"
            2 -> " and one other file were"
            else -> " and ${paths.size - 1} other files were"
        }
        val rest = if (paths.size == 1) "The other is" else "The others are"
        // A phone has no folder to open.
        val place = if (h.neue.form == FormFactor.DESK) "in ${KeptAside.FOLDER} in the data folder" else "kept on this device"
        return "$what changed on two devices. The newer is in use. $rest $place."
    }

    /** The open deck's edits saved first, when the person saves automatically, so they travel too. */
    private suspend fun settleOpenDeck() {
        val b = h.builder
        if (!b.dirty || b.deckId == null || !h.neue.prefs.autoSave) return
        withContext(Dispatchers.Main) { b.save(quiet = true) }
        // not ambient: waits at most three seconds for the open deck's save before a sync
        repeat(30) { if (!b.dirty) return; delay(100) }
    }

    /** The screens that show what came in, told once. */
    private fun reload(changed: Set<String>) {
        if (changed.isEmpty()) return
        if ("decks" in changed) {
            h.decksReload++
        }
        if ("ai" in changed) h.ai.bookChanged()
        // What came in may move a check's reading (W.2a): the open deck's cheap checks — its matchups, by the games — run
        // again. A line's run stays the person's (brain_check) or Sleep's: it costs the engine.
        if (("ai" in changed || "prep" in changed) && h.neue.prefs.ai.enabled) h.builder.deckId?.let { deck -> h.ai.scope.launch { h.ai.recheckMatchups(deck) } }
        if ("art" in changed) h.customArt.reload()
        if ("present" in changed) h.present.reload()
        if ("replays" in changed) { h.duel.loadReplays(); h.duel.reloadRulings(); h.duel.reloadResults() }
        if ("replays" in changed && h.ladderStarted) h.ladder.reload()
        if ("replays" in changed && h.reviewsStarted) h.reviews.reload()
        if ("replays" in changed && h.puzzlesStarted) h.puzzles.reload()
        if ("replays" in changed && h.seriesStarted) h.series.reload()
        if ("world" in changed) h.world.reload()
        if ("versions" in changed) h.versions.reload()
        if ("shootout" in changed && h.shootoutStarted) h.shootout.reload()
        // A script synced in is compiled and checked again here; its verdict never came with it (Phase D step 2).
        if ("effects" in changed && h.effectsStarted) h.effects.reload()
        // The mapper's files travel with the effects: the open deck's are read again, and its library put together with ours.
        if ("effects" in changed && h.mapperStarted) h.mapper.reload()
    }

    /** What is said, once, of a broken copy of a device's list that sync goes on without (B809). */
    private fun passedBy(copy: String): String =
        "A damaged copy of a device's list is in your sync folder, and sync goes on without it. You can delete it: $copy, in NeueMasterTool/devices."

    /** The store [prefs] names, or null when there is none to sync with. */
    private suspend fun store(p: SyncPrefs = prefs): SyncStore? = when (p.service) {
        SyncPrefs.FOLDER -> p.folder?.takeIf { it.isNotBlank() }?.let { SyncPlatform.folderStore(it) }
        SyncPrefs.WEBDAV -> SecretStore.get(WEBDAV_KEY)?.let { WebDavStore(http, p.webdavUrl, p.webdavUser, it, label = "WebDAV · ${host(p.webdavUrl)}") }
        else -> Cloud.of(p.service)?.let { cloud ->
            val token: suspend (String?) -> String = { refused ->
                if (place(p) != place(prefs)) throw SyncException("The sync account changed. Sync again.")
                access(cloud, refused)
            }
            when (cloud) {
                Cloud.GOOGLE_DRIVE -> GoogleDriveStore(http, token, p.account)
            }
        }
    }

    /** A current access token for [cloud], refreshed and kept when it has run out, or is the one that was [refused]. */
    private suspend fun access(cloud: Cloud, refused: String? = null): String {
        val t = tokens(cloud) ?: throw SyncException("Sign in to ${cloud.label} in Settings › Sync.")
        if (t.access.isNotBlank() && t.expiresAt > h.deps.now() && t.access != refused) return t.access
        return keptIfSame(t, CloudSignIn.refresh(http, cloud, t, h.deps.now()), { tokens(cloud) }) {
            SecretStore.put(key(cloud), Sync.json.encodeToString(CloudTokens.serializer(), it))
        }
    }

    private fun tokens(cloud: Cloud): CloudTokens? = SecretStore.get(key(cloud))?.let { runCatching { Sync.json.decodeFromString(CloudTokens.serializer(), it) }.getOrNull() }

    // ---- choosing where -------------------------------------------------------------------------

    fun turnOff() = update { it.copy(service = SyncPrefs.OFF) }

    /** A folder chosen with the system's chooser, then synced with. */
    fun chooseFolder() {
        scope.launch {
            val folder = withContext(Dispatchers.Main) { SyncPlatform.pickFolder() } ?: return@launch
            withContext(Dispatchers.Main) { update { it.copy(service = SyncPrefs.FOLDER, folder = folder) } }
            problem = null
            syncNow()
        }
    }

    /** A WebDAV server, signed in to and read before it is kept; [done] hears the problem, or null. */
    fun connectWebDav(url: String, user: String, password: String, done: (String?) -> Unit) {
        scope.launch {
            val store = WebDavStore(http, url, user, password)
            val failed = runCatching { store.test() }.exceptionOrNull()
            withContext(Dispatchers.Main) {
                // A password that cannot be kept is no server set up: the place before it goes on (B1012).
                val why = if (failed != null) failed.message ?: "The server could not be reached." else SecretStore.keep(WEBDAV_KEY, password)
                if (why == null) {
                    update { it.copy(service = SyncPrefs.WEBDAV, webdavUrl = url.trim(), webdavUser = user.trim()) }
                    problem = null
                    syncNow()
                }
                done(why)
            }
        }
    }

    /**
     * Signing in to [cloud]: the browser opens on the service's own page, and the app waits on
     * `localhost` for it to come back. On a phone the page that says so has a button back to the app.
     */
    /** The browser's address, pasted while a sign-in waits (1.0.87): the way through when the listener never answered. */
    private var pasted: CompletableDeferred<String>? = null

    /**
     * Finishes the waiting sign-in with the address the browser shows (kai's phone: "connection timed out" on
     * `localhost:53682/?state=…&code=…`). False when nothing waits or it holds no answer from the service.
     */
    fun paste(address: String): Boolean {
        val query = address.trim().substringAfter('?', "").takeIf { "state=" in it && ("code=" in it || "error=" in it) } ?: return false
        val waiting = pasted ?: return false
        return waiting.complete(query)
    }

    fun signIn(cloud: Cloud) {
        if (!cloud.ready || signingIn != null) return
        signingIn = cloud
        // Out of sight while the browser is up: on Android the listener must not be frozen (kai, 1.0.87: "it just loads
        // endlessly forever").
        Platform.keepAwake(SIGN_IN, true, "Signing in to ${cloud.label}", "Waiting for the browser")
        scope.launch {
            try {
                val verifier = SyncPlatform.random(64)
                val state = SyncPlatform.random(24)
                val back = if (Platform.os == DesktopOs.ANDROID) RETURN else null
                val typed = CompletableDeferred<String>().also { pasted = it }
                val query = kotlinx.coroutines.coroutineScope {
                    val reply = async { Loopback.await(page = Loopback.page(cloud.label, back)) }
                    // The listener is up before the browser is sent anywhere.
                    delay(150)
                    withContext(Dispatchers.Main) { Platform.browse(CloudSignIn.authorizeUrl(cloud, verifier, state)) }
                    // Whichever comes first: the browser at the listener, or its address pasted into the app.
                    val q = select<String> {
                        reply.onAwait { it }
                        typed.onAwait { it }
                    }
                    reply.cancel()
                    q
                }
                val code = CloudSignIn.codeFrom(query, state).getOrThrow()
                val t = CloudSignIn.exchange(http, cloud, code, verifier, h.deps.now())
                val account = CloudSignIn.account(http, cloud, t.access)
                SecretStore.keep(key(cloud), Sync.json.encodeToString(CloudTokens.serializer(), t.copy(account = account)))?.let { throw SyncException(it) }
                withContext(Dispatchers.Main) { update { it.copy(service = cloud.id, account = account) } }
                problem = null
                syncNow()
            } catch (e: SyncException) {
                problem = e.message
            } catch (e: Exception) {
                problem = "Signing in to ${cloud.label} did not finish: ${e.message ?: e::class.simpleName}"
            } finally {
                signingIn = null
                pasted = null
                Platform.keepAwake(SIGN_IN, false, "", "")
            }
        }
    }

    /** Signs this device out of [cloud]: its token forgotten here; what is in the cloud stays. */
    fun signOut(cloud: Cloud) {
        SecretStore.remove(key(cloud))
        update { if (it.service == cloud.id) it.copy(service = SyncPrefs.OFF, account = "") else it }
    }

    // ---- this device's state ---------------------------------------------------------------------

    /** Where this device syncs, as one line: a different line is a different store. */
    private fun place(p: SyncPrefs) = when (p.service) {
        SyncPrefs.FOLDER -> "folder:${p.folder}"
        SyncPrefs.WEBDAV -> "webdav:${p.webdavUrl}|${p.webdavUser}"
        else -> "${p.service}:${p.account}"
    }

    private fun newDevice() = "d" + SyncPlatform.random(12).lowercase().filter { it.isLetterOrDigit() }.padEnd(8, '0')

    private fun host(url: String) = url.substringAfter("://").substringBefore('/')

    companion object {
        const val WEBDAV_KEY = "sync:webdav"

        /** Where a phone's browser hands back to the app once signed in (`MainActivity`'s intent filter). */
        const val RETURN = "neuemastertool://signed-in"
        private const val SIGN_IN = "sign-in"

        fun key(cloud: Cloud) = "sync:${cloud.id}"

        /**
         * [fresh], asked for with [was], kept only while [was]'s sign-in is still the one here (B701): the person may have
         * signed out, or in to another account, while it was on its way, and theirs is never written over or brought back.
         */
        internal fun keptIfSame(was: CloudTokens, fresh: CloudTokens, now: () -> CloudTokens?, keep: (CloudTokens) -> Unit): String {
            if (now()?.refresh != was.refresh) throw SyncException("The sync account changed. Sync again.")
            keep(fresh)
            return fresh.access
        }
    }
}

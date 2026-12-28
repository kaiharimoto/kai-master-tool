package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.neue.start.followArt
import com.kaiharimoto.mastertool.core.data.KeepTrying
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.perf.LiveFaces
import com.kaiharimoto.neue.perf.guardMemory
import com.kaiharimoto.neue.perf.sayWhatWasLeft
import com.kaiharimoto.neue.remote.RemoteDoor
import com.kaiharimoto.neue.platform.CrashScene
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.deck.DeckDependents
import com.kaiharimoto.mastertool.core.duel.effects.EngineWarmup
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.ai.cutBreaks
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.prep.withOpponentCards
import com.kaiharimoto.neue.versions.carryMeasurements
import com.kaiharimoto.neue.versions.keepVersion
import com.kaiharimoto.neue.versions.sweepVersions
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import com.kaiharimoto.neue.builder.legalityRules
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.input.DeskMenuBar
import com.kaiharimoto.mastertool.core.library.StartingDeck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.ui.configureImageLoader
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.carryLearning
import com.kaiharimoto.neue.ai.foldIntoWeb
import com.kaiharimoto.neue.ai.shutDown
import com.kaiharimoto.mastertool.core.data.databaseWaits
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import com.kaiharimoto.neue.platform.LoginStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * What lives as long as the app, not as long as a window: the database, the card
 * pool, the preferences, the update check, the art library, and the deck to open
 * with. Until 1.0.24 these were the window's, and on Windows every trip into or out
 * of immersive mode — a new window — stopped them all and started them again: the
 * image loader made afresh, so every card's picture was read again, the pool
 * reloaded, the art library restarted. That was much of the moment in which the
 * whole app went blank (kai: "the whole app disappears for a second").
 */
@Composable
fun NeueEffects(h: NeueHolders) {
    val neue = h.neue
    val state = h.builder
    // Ambient motion's rest (docs/PERFORMANCE.md §1): idle after a minute without input, whether or not Ai works (§2.2b).
    LaunchedEffect(Unit) { Ambient.watch() }
    // The memory guard (docs/PERFORMANCE.md §1): the desk only; Android ends an app for memory itself.
    LaunchedEffect(Unit) {
        if (Platform.os == DesktopOs.ANDROID) return@LaunchedEffect
        withContext(Dispatchers.Default) { h.guardMemory() }
    }
    // What the last run left to be said, a deck it kept a copy of among it (B996).
    LaunchedEffect(Unit) { h.sayWhatWasLeft(Platform.dataDir) }
    // Another program holding the library's file (B156): what is changed meanwhile waits to be written, which nobody would know.
    LaunchedEffect(Unit) {
        databaseWaits.collect { waits ->
            if (waits) neue.note = Note("Another program is using your library. What you change is saved once it lets go", lastsMs = 20_000)
        }
    }
    // What the disk refused, a full one say, is only in memory and is tried again (B501): said once, until all of it is written.
    LaunchedEffect(Unit) {
        var told = emptySet<String>()
        KeepTrying.refused.collect { refused ->
            val new = refused.keys - told
            told = if (refused.isEmpty()) emptySet() else told + new
            if (new.isNotEmpty()) neue.note = Note("Your ${new.joinToString(" and ")} could not be kept: ${refused[new.first()]}. They will be tried again.", lastsMs = 20_000)
        }
    }
    LaunchedEffect(Unit) {
        UnreadDocuments.losing.collect { losing -> if (losing) neue.note = Note(UnreadDocuments.NOT_KEPT, lastsMs = 30_000) }
    }
    // A document of the person's that did not read was set aside, whole (B643): said once, with where it is.
    LaunchedEffect(Unit) {
        snapshotFlow { neue.ready && h.webs.loaded && h.prep.loaded }.first { it }
        val files = withContext(Dispatchers.IO) {
            // Every deck read once, so that one whose groups do not read is among them.
            runCatching { h.deps.deckRepository.all() }
            UnreadDocuments.untold()
        }
        if (files.isNotEmpty()) {
            neue.note = Note(UnreadDocuments.words(files), lastsMs = 30_000)
            withContext(Dispatchers.IO) { UnreadDocuments.told(files) }
        }
    }
    // What the window shows, in the minute line beside its frames and memory (docs/PERFORMANCE.md §1).
    LaunchedEffect(Unit) {
        snapshotFlow { neue.page.title to LiveFaces.words() }.collect { (page, faces) ->
            DiagnosticLog.note("page", page)
            DiagnosticLog.note("live faces", faces)
        }
    }
    // Work in the background that fails is written down and said quietly, never the app's end (Phase H, H.1).
    LaunchedEffect(Unit) {
        DiagnosticLog.watchBackground()
        Background.failed.filterNotNull().collect { f ->
            neue.note = Note("Something in ${f.where} failed: ${f.what}. The app carries on, and it is written in the log.", lastsMs = 9000)
        }
    }
    // The crash journal's scene (Phase K, `K.md` §3½): what a crash's entry says the app was doing. Read on a thread of the
    // handler's own with a bound (`CrashScene`), so a reader that hangs costs the entry its scene, never the entry.
    DisposableEffect(Unit) {
        CrashScene.page = { neue.page.title }
        CrashScene.running = {
            buildList {
                addAll(DiagnosticLog.doingNow())
                if (neue.prefs.ai.enabled) {
                    h.ai.crews.shown.toMap().filterValues { it.active.isNotEmpty() }.forEach { (c, s) ->
                        add("swarm $c: " + s.active.joinToString { t -> "${t.id} (${t.role}) ${t.state.word}" })
                    }
                    if (h.ai.running) add("Ai is answering in the panel")
                }
                if (h.duelStarted && h.duel.game != null) add("a duel is on the table")
                if (h.swarmStarted) add("Heavy Swarm's holder is running")
            }
        }
        onDispose {
            CrashScene.page = { "" }
            CrashScene.running = { emptyList() }
        }
    }
    // Claude at your desk (Phase K): the operator's server and its door as the switches say, once the settings are read.
    // Its switches are this device's, set only from Settings; this only follows them.
    LaunchedEffect(neue.ready, neue.prefs.operator) {
        if (neue.ready) h.operator.apply()
    }
    // Ai turned off, however it was (the Settings switch, or a sync from another device), closes the remote's door
    // (the re-check of f3caf14a): its listener, its feed and any pairing window stop with it.
    LaunchedEffect(Unit) {
        snapshotFlow { neue.prefs.ai.enabled }.collect { on -> if (!on) RemoteDoor.close() }
    }
    // What a cut breaks (Phase G, G.9; A4): an edit that takes a card's last copy out names the combos, mapped boards and
    // playbook lines that used it, with Undo. Only an edit of the deck on the builder: opening another deck is no cut.
    LaunchedEffect(Unit) {
        var last: Pair<String?, Deck>? = null
        snapshotFlow { state.deckId to state.deck }.collect { (id, deck) ->
            val before = last
            last = id to deck
            if (before == null || before.first != id || id == null || before.second === deck) return@collect
            val broke = h.cutBreaks(id, before.second, deck)
            if (broke.isNotEmpty()) neue.note = Note(broke.joinToString(" · ") { DeckDependents.words(it) }, action = "Undo".takeIf { state.deck == deck }) { state.putBack(id, before.second, deck) }
        }
    }
    // The engine's first pass played before anyone waits on it (Phase I, I.1): once, on the desk, the first time a page that
    // searches opens. A search a moment long (a turn solved, a Search seat's answer) then runs at the steady rate, not the cold.
    LaunchedEffect(Unit) {
        if (Platform.os == DesktopOs.ANDROID) return@LaunchedEffect
        snapshotFlow { neue.page }.first { it == Page.DUEL || it == Page.MAPPER }
        withContext(Dispatchers.Default) { EngineWarmup.run(stop = { !isActive }) }
    }
    // Every deck with a version once the pool is read, since a print is by card (Phase G, G.8).
    LaunchedEffect(Unit) {
        snapshotFlow { state.index.cards.isNotEmpty() }.first { it }
        withContext(Dispatchers.IO) { runCatching { h.sweepVersions() } }
    }
    run {
        DisposableEffect(Unit) {
          // Once a set of holders (the APK composes this in each activity over one set): never the live state read again.
          if (!h.started) {
            h.started = true
            configureImageLoader(java.io.File(Platform.dataDir, "card-art").absolutePath)
            h.layout.start { prefs ->
                state.onFormatChange(prefs.format)
                state.onSearchEffectsChange(prefs.searchEffects)
            }
            neue.start()
            state.start()
            h.webs.load()
            h.prep.load()
            // A .ydkw opened through a deck's Import (or handed over by another app) is a web: to Format with it.
            state.onWebFile = { text ->
                h.webs.open(text, refused = { neue.note = Note(it) }) { made ->
                    if (made != null) {
                        neue.go(Page.FORMAT)
                        neue.note = Note("Opened “${made.name}”: ${made.entries.size} decks")
                    }
                }
            }
            h.updates.check(userInitiated = false)
            // Ai's notes follow a deck into a web, and go with a web that is deleted (1.0.43).
            h.webs.onJoined = { from, name, web -> if (neue.prefs.ai.enabled) h.ai.foldIntoWeb(from, name, web) }
            h.webs.onCopied = { from, to ->
                if (neue.prefs.ai.enabled) h.ai.carryLearning(from, to)
                h.carryMeasurements(from, to)
            }
            // Each deck's versions (Phase G, G.8): a save that changes the cards by card keeps one.
            state.afterEverySave = { id, name, deck -> h.keepVersion(id, name, deck) }
            // A game logged keeps its opponent's list, so a re-imported list still finds it (G.8).
            h.prep.stamp = { g -> h.withOpponentCards(g) }
            h.webs.onDeleted = { web -> h.ai.files.delete(AiMemory.path(MemoryKind.WEB, web)) }
          }
            // The art library's downloads run with what shows the art, started and stopped with it.
            h.art.start()
            onDispose {
                h.art.stop()
                h.layout.flush()
                neue.flush()
                h.webs.flush()
                h.prep.flush()
                h.flushDuel()
                h.flushWorld()
                h.flushPresent()
                h.flushSeminar()
            }
        }
    }

    run {
        // What the builder checks the deck against (1.1.1): a day's list, or Genesys, from the person's choice.
        val p = neue.prefs
        LaunchedEffect(p.legalAsOf, p.genesys, p.genesysCap, state.format, state.index) {
            state.rules = h.legalityRules(p, state.format)
        }
        // Genesys is TCG cards (1.1.8): however Genesys came on — the drawer, Ai, another device, a 1.1.1 build that
        // kept OCG beside it — the region settles to TCG, so the pool, the bar and the check say one thing.
        LaunchedEffect(p.genesys, state.format, neue.ready) {
            if (neue.ready) PlayChoice.settledFormat(state.format, p.genesys)?.let(h::setFormat)
        }
        // Where cards are printed, a second opinion (1.1.1): the pool alone called Trap Holic OCG-only a year after its
        // TCG print. Laid over the pool once read; a pool loaded later is built with it already.
        LaunchedEffect(Unit) {
            val regions = h.banlists.regions() ?: return@LaunchedEffect
            state.adoptIndex(h.deps.cardRepository.useRegions(regions.names()))
        }
    }

    run {
        // The deck to open with (kai, 1.0.14): the default, else the one saved last — and
        // only onto an empty builder, so an import made while the library was opening wins.
        LaunchedEffect(Unit) {
            snapshotFlow { neue.ready }.first { it }
            if (state.deckId != null || !state.deck.isEmpty) return@LaunchedEffect
            val id = StartingDeck.pick(h.deps.deckRepository.all().map { it.entry }, neue.prefs.defaultDeckId)
            if (id != null && state.deckId == null && state.deck.isEmpty) state.offer(id)
        }
        // The art library takes the pool in its own order, and what is on screen first.
        LaunchedEffect(state.index) { if (state.index.size > 0) h.art.catalogue(state.index.cards) }
        LaunchedEffect(state.deck, state.index) {
            h.art.want(DeckSection.entries.flatMap { state.deck[it] }.distinct().mapNotNull(state.index::byId))
        }
        LaunchedEffect(state.results) { h.art.want(state.results.take(48)) }
        // Ai off (Settings → Assistant): every trace gone — the menu's item, the key, and
        // anything running or listening (1.0.43).
        LaunchedEffect(neue.prefs.ai.enabled) {
            DeskMenuBar.aiShown = neue.prefs.ai.enabled
            if (!neue.prefs.ai.enabled) h.ai.shutDown()
        }
        // Python no longer allowed: what of it runs is stopped, and a script of the app's own goes on (B1336).
        LaunchedEffect(neue.prefs.world.python) {
            if (!neue.prefs.world.python && h.worldStarted) h.world.pythonOff()
        }
        LaunchedEffect(neue.prefs.ai.name) { DeskMenuBar.aiName = neue.prefs.ai.name }
        // Study a course: a study left going when the app closed goes on, and one finished meanwhile is offered for review.
        LaunchedEffect(neue.ready, neue.prefs.ai.enabled) {
            if (neue.ready && neue.prefs.ai.enabled && com.kaiharimoto.neue.ai.AiState.PHASE >= 3) h.ai.courses.reopen()
        }
        // Standing schedules (O.2c): this desk's clock, once the app is open with Ai on. A phone never runs them.
        LaunchedEffect(neue.ready, neue.prefs.ai.enabled) {
            if (neue.ready && neue.prefs.ai.enabled) h.ai.crews.schedules.start()
        }
        // Crews the app closed under (REDTEAM R2): taken up at launch, once, without anyone opening their conversations.
        LaunchedEffect(neue.ready, neue.prefs.ai.enabled) {
            if (neue.ready && neue.prefs.ai.enabled) h.ai.crews.reopen()
        }
        // Heavy Swarm (Phase X, X.md §11): a campaign left running is taken up as the app opens — only while the person's
        // switch is on; off, its holder is never built.
        // Taken up once a run of the app (`restore` keeps to that); either switch off ends what runs, built or not.
        LaunchedEffect(neue.ready, neue.prefs.ai.enabled, neue.prefs.ai.heavySwarm) {
            if (neue.ready && neue.prefs.ai.enabled && neue.prefs.ai.heavySwarm && h.ai.crews.here) h.swarm.campaigns.restore()
            else if (h.swarmStarted && (!neue.prefs.ai.enabled || !neue.prefs.ai.heavySwarm)) h.swarm.campaigns.switchedOff()
            // Never built this run, the start at login still goes with the switch (the independent review), off the frame thread.
            else if (!h.swarmStarted && neue.prefs.ai.swarmLoginStart && (!neue.prefs.ai.enabled || !neue.prefs.ai.heavySwarm)) {
                if (withContext(Dispatchers.IO) { LoginStart.set(false) } == null) neue.update { it.copy(ai = it.ai.copy(swarmLoginStart = false)) }
            }
        }
        LaunchedEffect(neue.inspected) { neue.inspected?.takeUnless(UnknownCard::holds)?.let(h.art::want) }
        // How long opening took (docs/PERFORMANCE.md §2): the settings read and the pool's cards on screen, said once.
        LaunchedEffect(Unit) {
            snapshotFlow { neue.ready && h.builder.index.size > 0 }.first { it }
            DiagnosticLog.event("the pool on screen (${h.builder.index.size} cards, the deck ${h.builder.deck.totalCards}), ${DiagnosticLog.sinceStartedMs()} ms after the log began")
        }
        // As the app opens (1.0.69): a backup first when this version is new here, then the setup still to do.
        LaunchedEffect(neue.ready) {
            if (!neue.ready) return@LaunchedEffect
            h.backups.onOpen()
            h.offerStart()
        }
        // Resume on a phone. A desk keeps listening for the phone even with the window in the background.
        val active = Platform.os != DesktopOs.ANDROID || androidx.compose.ui.platform.LocalWindowInfo.current.isWindowFocused
        val syncPrefs = neue.prefs.sync
        LaunchedEffect(neue.ready, syncPrefs, active) {
            if (!neue.ready || !syncPrefs.auto || syncPrefs.service == SyncPrefs.OFF || !active) return@LaunchedEffect
            snapshotFlow { h.webs.loaded && h.prep.loaded }.first { it }
            h.sync.followDevices()
        }
        // …and a little after anything that travels changes: a deck saved, a setting, a web, prep, Ai's notes.
        LaunchedEffect(neue.ready) {
            if (!neue.ready) return@LaunchedEffect
            h.sync.followChanges()
        }
        // The ~2 GB library: only once the person has agreed to it here, and on a phone or tablet over Wi-Fi.
        LaunchedEffect(Unit) { h.followArt() }
    }
}

package com.kaiharimoto.neue

import com.kaiharimoto.neue.ai.lab.Labs
import com.kaiharimoto.neue.ai.swarm.Swarms
import com.kaiharimoto.neue.duel.BrainPairsRunner
import com.kaiharimoto.neue.ai.PlaybookSeries
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import com.kaiharimoto.neue.field.FieldCache
import com.kaiharimoto.neue.versions.DeckVersionStore
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.neue.lounge.LoungeCenter
import com.kaiharimoto.neue.lounge.LoungeDoor
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.operator.OperatorCenter
import com.kaiharimoto.neue.tunnel.TunnelHolder
import com.kaiharimoto.neue.duel.NeueTableHost
import com.kaiharimoto.neue.duel.TableHost
import com.kaiharimoto.neue.mapper.MapperPuzzles
import com.kaiharimoto.neue.mapper.MapperTraining
import com.kaiharimoto.neue.mapper.Mappers
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.deck.PlayChoice
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.focus.FocusManager
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.input.ActionEcho
import com.kaiharimoto.mastertool.core.input.BackChain
import com.kaiharimoto.mastertool.core.input.BackFlags
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.Unwind
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.motion.ZenPhase
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.mastertool.core.start.StartSteps
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckLayoutState
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.AiCodeTools
import com.kaiharimoto.neue.art.ArtLibrary
import com.kaiharimoto.neue.art.CustomArt
import com.kaiharimoto.neue.backup.BackupCenter
import com.kaiharimoto.neue.builder.NeueDrag
import com.kaiharimoto.neue.site.SitePublisher
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.cursor.NeueCursor
import com.kaiharimoto.neue.mapper.dismissMapper
import com.kaiharimoto.neue.duel.DuelVoice
import com.kaiharimoto.neue.duel.Ladders
import com.kaiharimoto.neue.duel.Reviews
import com.kaiharimoto.neue.duel.Series
import com.kaiharimoto.neue.duel.DuelAiWatch
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.TurnSolver
import com.kaiharimoto.neue.duel.SearchSeat
import com.kaiharimoto.neue.duel.flushNow
import com.kaiharimoto.neue.duel.aiSitsAt
import com.kaiharimoto.neue.duel.duelContext
import com.kaiharimoto.neue.kit.Overlays
import com.kaiharimoto.neue.kit.TextFocus
import com.kaiharimoto.neue.platform.Diagnostics
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.prep.Prep
import com.kaiharimoto.neue.perf.Recovery
import com.kaiharimoto.neue.perf.keptAs
import com.kaiharimoto.neue.perf.leaveWord
import com.kaiharimoto.neue.perf.recovery
import com.kaiharimoto.neue.present.Presentations
import com.kaiharimoto.neue.shot.DeckShots
import com.kaiharimoto.neue.sync.SyncCenter
import com.kaiharimoto.neue.update.NeueUpdates
import com.kaiharimoto.neue.web.Webs
import com.kaiharimoto.neue.banlist.BanlistCenter
import com.kaiharimoto.neue.shootout.Shootouts
import com.kaiharimoto.mastertool.core.duel.Shortcuts
import com.kaiharimoto.neue.effects.Effects
import com.kaiharimoto.neue.seminar.Seminars
import com.kaiharimoto.neue.shootout.dismissShootout
import com.kaiharimoto.neue.world.WorldSnapshot
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.zen.ZenLayer
import kotlinx.coroutines.flow.first
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.LastClose
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/** How long the app closing waits for what it writes ([NeueHolders.closing]), in milliseconds: a moment, unless another program holds the library. */
internal const val CLOSING_MS = 5_000L

/** The window's state holders, remembered together so the key handler and the tree share them. */
class NeueHolders(
    val deps: AppDependencies,
    val builder: DeckBuilderState,
    val layout: DeckLayoutState,
    val neue: NeueState,
    val drag: NeueDrag,
    val updates: NeueUpdates,
    val art: ArtLibrary,
    val shots: DeckShots,
    /** The webs of decks, for Format and the builder's switcher (1.0.33). */
    val webs: Webs,
    /** Tournament prep (1.0.50): events, the test games log, drills. */
    val prep: Prep,
    /** Only the desktop preview has a parent. Its navigation, gestures and focus belong to its own window. */
    internal val desktop: NeueHolders? = null,
) {
    init {
        // A deck deleted by way of its web is deleted as any other is; the phone preview shares the desk's webs.
        if (desktop == null) webs.onDeckGone = { deckGone(it) }
        // What Auto save still owes is saved before another deck takes the builder's place (B162).
        builder.savesByItself = { neue.prefs.autoSave }
    }

    internal val phoneView: NeueHolders by lazy {
        check(desktop == null)
        NeueHolders(deps, builder, layout, neue.phoneState(), NeueDrag(builder), updates, art, shots, webs, prep, this)
    }
    internal val bookChanges: androidx.compose.runtime.MutableState<Int> = desktop?.bookChanges ?: mutableStateOf(0)
    /** Keys down now; the key handler itself is `NeueKeys.kt`. */
    internal val held = mutableSetOf<androidx.compose.ui.input.key.Key>()
    var focus: FocusManager? = null

    /**
     * Whether the app's lifetime has begun ([NeueEffects]' start): once a set of holders. The desk composes its effects
     * once; the APK composes them in each activity over one set, and must not load the preferences, the pool or the
     * webs again over the live ones.
     */
    internal var started = false

    /** When these holders were made: about when the app opened (desk_status's uptime). */
    val bornAt: Long = System.currentTimeMillis()

    /**
     * An activity of the APK is going (2026-12, the activity leak): what its window lent the holders — the focus manager, the
     * haptics, the takeover's picture of the window — is let go, so nothing of a finished window stays.
     */
    fun windowGone() {
        focus = null
        neue.feel = {}
        ai.takeovers.layer = null
        // Nor does the next window start as if typing, or with a menu or a layer the last one had open.
        neue.searchFocused = false
        builder.clearTextFieldFocus()
        neue.menu = null
        overlays.dismiss()
    }

    /** Zen's amounts and clock, shared with everything that fades or floats. */
    val zen = ZenLayer()

    /** Pictures the person added to cards themselves (1.0.18). */
    val customArt: CustomArt = (desktop?.customArt ?: CustomArt(java.io.File(Platform.dataDir, "custom-art"))).also { neue.customArt = it }

    /** Present (1.0.70): the presentations, the one open in the editor, and the one playing. */
    internal val presentChanges: androidx.compose.runtime.MutableState<Int> = desktop?.presentChanges ?: mutableStateOf(0)
    private val presentHolder = lazy {
        Presentations(java.io.File(Platform.dataDir, "present"), onSaved = { presentChanges.value++ },
            onFailure = { message -> neue.note = Note(message) })
    }
    val present: Presentations by presentHolder

    /** Whether Present's holder exists this run (`perf/AppWork`: a take recording keeps the app from restarting). */
    val presentStarted: Boolean get() = presentHolder.isInitialized()

    /** The presentation being made written now, when Present was opened: the app closing (the editor's audit, B12). Whether it is kept, as each of these says. */
    fun flushPresent(): Boolean = !presentHolder.isInitialized() || present.flushNow()

    /**
     * Seminars (kai, 2026-12): the one being recorded on this computer, its microphone and its hooks. Made with the holders, not
     * lazily: the bar on every page reads whether one records, and a holder made later would never be read again.
     */
    val seminars: Seminars = Seminars(this)

    /** Whether a seminar is recording. */
    val seminarRecording: Boolean get() = seminars.recording

    /** The seminar being recorded written now, when there is one: the app closing. */
    fun flushSeminar(): Boolean = seminars.flushNow()

    /** Duel (1.0.74): the duel in play, its table, its log; kept in `<data>/duel/`. */
    private val duelHolder = lazy {
        Duels(java.io.File(Platform.dataDir, "duel")).also { d ->
            // Only the table's own conversation, and only while it answers: never what else the panel is at.
            d.aiWatch.endAnswer = {
                searchSeat.stop()
                d.aiSession?.let { id -> if (ai.running && ai.session?.let { it.id == id && it.mode == AiSession.MODE_DUEL } == true) ai.stop() }
            }
            d.aiWatch.endSearch = { searchSeat.stop() }
            d.aiWatch.answering = { if (ai.running) DuelAiWatch.Answering(ai.runToken, ai.handed) else null }
            d.context = { duelContext(this) }
            d.aiSits = { deals -> aiSitsAt(this, deals) }
            // Shortcut at the table (Phase D §5½): the effects library's book and the pool's facts, rebuilt when the book
            // moves on (`Effects.revision`) or the pool changes; none written, nothing offered.
            var memo: Pair<Pair<Int, Any>, Shortcuts?>? = null
            // "Played by you" (Phase D step 4): a Shortcut the person made and kept marks its card; an undo takes it back.
            d.shortcutPart.onPlayed = { uses, kept -> effects.played(uses, kept) }
            // Cards that play themselves (Phase D §5½ 4, `DuelPrefs.autoEffects`): a script plays itself once trusted, with no
            // open warning, and played by you (`FxTrust.playsItself`); read again when the library or the marks move on.
            var trustMemo: Pair<Triple<Int, Any, Any>, (Int) -> Boolean>? = null
            d.autoPlays = {
                if (!neue.prefs.duel.autoEffects) null
                else {
                    val e = effects
                    val key = Triple(e.revision, e.played as Any, builder.index as Any)
                    trustMemo?.takeIf { it.first == key }?.second
                        ?: e.trust().let { t -> { code: Int -> t.playsItself(code) } }.also { trustMemo = key to it }
                }
            }
            d.writtenEffects = {
                val e = effects
                val key = e.revision to (builder.index as Any)
                memo?.takeIf { it.first == key }?.second
                    ?: (if (e.book.size == 0) null else Shortcuts.written(e.book, e.facts(), names = e.names()))
                        .also { memo = key to it }
            }
        }
    }
    val duel: Duels by duelHolder

    /** Whether the duel holder exists this run (Phase C stage 3: a World's fork reads the page's duel, else the one on disk). */
    val duelStarted: Boolean get() = duelHolder.isInitialized()

    /** Ai World (1.0.97): Ai's own computer — its files, runs and boards — in `<data>/world/`. */
    private val worldHolder = lazy {
        Worlds(java.io.File(Platform.dataDir, "world")).also { w ->
            w.host = { WorldSnapshot.of(this) }
            w.prefs = { neue.prefs.world }
            w.say = { words, action, does -> neue.note = Note(words, action = action, onAction = does) }
            w.comeForward = { if (neue.page != Page.WORLD) neue.go(Page.WORLD) }
            // What the person is doing as Ai arrives (DESKTOP.md §6.1): typing, or a menu, a dialog or the palette open.
            w.desk.person = {
                com.kaiharimoto.mastertool.core.world.desk.PersonState(
                    typing = textFocus.any,
                    overlay = neue.hasTop || overlays.isOpen || w.desk.launcherOpen || w.desk.dialog != null,
                    now = System.currentTimeMillis(),
                )
            }
            // The effects library, at lib/effects/ in every world (Phase D step 2).
            w.mounts += effects.mount
            // The deck's admitted code, read-only at lib/deck/ (W.4a).
            w.mounts += AiCodeTools.mount(this)
            w.load()
        }
    }
    val world: Worlds by worldHolder

    /** Whether Ai World has been opened this run: what only touches it when it exists asks this first. */
    val worldStarted: Boolean get() = worldHolder.isInitialized()

    /** Shootout (1.1.2, Phase S): hands judged, cards rated; its trials in `<data>/shootout/<deck>/`. */
    private val shootoutHolder = lazy { Shootouts(Platform.dataDir, this) }
    val shootout: Shootouts by shootoutHolder

    /** Whether Shootout has been opened this run. */
    val shootoutStarted: Boolean get() = shootoutHolder.isInitialized()

    /** Gameplay Mapper (Phase M): the open deck's board libraries, runs and starter tables in `<data>/effects/mapper/<deck>/`. */
    private val mapperHolder = lazy {
        // Its own runs order their maps by the deck's promoted network, when there is one this computer runs (I.10).
        Mappers(java.io.File(Platform.dataDir, FxPaths.FOLDER)).also { m -> m.priors = { deck, kit -> training.prior(deck, kit) } }
    }
    val mapper: Mappers by mapperHolder

    /** Whether the mapper has been opened this run. */
    val mapperStarted: Boolean get() = mapperHolder.isInitialized()

    /**
     * Heavy Swarm (Phase X, `docs/phases/X.md`): the desk's campaigns, their drafts and the advisor's Keep. Built only while
     * `AiPrefs.heavySwarm` is on — ask [swarmStarted] (or the switch) before touching it, so with it off nothing is built.
     */
    private val swarmHolder = lazy { Swarms(this).also { swarmBuilt = true } }
    val swarm: Swarms by swarmHolder

    /** Set as the holder is first built: snapshot state, so a dialog that returned early recomposes when it is (the off-path review). */
    private var swarmBuilt by mutableStateOf(false)

    /** Whether Heavy Swarm has been built this run; read in composition, it recomposes the reader once it is. */
    val swarmStarted: Boolean get() = swarmBuilt || swarmHolder.isInitialized()

    /** Gameplay Mapper's training (Phase I, I.10): the switch, the person's Python, the open deck's run and its network. */
    private val trainingHolder = lazy { MapperTraining(this) }
    val training: MapperTraining by trainingHolder

    /** Whether the training was opened this run. */
    val trainingStarted: Boolean get() = trainingHolder.isInitialized()

    /**
     * Effects as code (Phase D step 2): the library of written effects in `<data>/effects/`, compiled, checked, and the
     * book the engine and the table read; mounted in every world at `lib/effects/`. `<data>/fxcache/` is this device's alone.
     */
    private val effectsHolder = lazy {
        Effects.under(Platform.dataDir).also { e ->
            e.pool = { builder.index }
            e.onChange = { if (worldStarted) world.refreshListing() }
            e.load()
        }
    }
    val effects: Effects by effectsHolder

    /** Whether the effects library has been read this run: a sync or a restore reloads it only then. */
    val effectsStarted: Boolean get() = effectsHolder.isInitialized()

    /** Command mode's voice (1.0.87): hold M, or the microphone beside the command line, to speak a move. */
    val duelVoice: DuelVoice by lazy { DuelVoice(this) }
    /** The duel table's view of the app (`TableHost`): what the table reaches, here and in the Lounge's browser. */
    val table: TableHost by lazy { NeueTableHost(this) }
    /** The Lounge (`docs/LOUNGE.md`): friends duel from a browser on this computer. Opened from Settings › Lounge. */
    private val loungeHolder = lazy { LoungeCenter(this) }
    val lounge: LoungeCenter by loungeHolder

    /** kai's Cloudflare tunnel, one process while the Lounge's door or the operator's wants it (Phase K, `K.md` §1). */
    val tunnel: TunnelHolder by lazy {
        TunnelHolder(LoungeDoor::tunnel, LoungeDoor::stopTunnel) { SecretStore.get(LoungeCenter.TUNNEL) }
    }

    /** Claude at your desk (Phase K): the operator's server, its switches and what it was asked. The desk's alone. */
    val operator: OperatorCenter by lazy { desktop?.operator ?: OperatorCenter(this) }
    /** The person's guide on their own site (2026-12, `NEUE.md` §4φ): put up, updated and taken down by their click alone. */
    private val siteHolder = lazy { SitePublisher(this) }
    val site: SitePublisher by siteHolder

    /** Whether it was ever opened this run, which `restartBlockers` asks first. */
    val siteStarted: Boolean get() = siteHolder.isInitialized()

    /** The harness lab (`docs/harness/LAB.md`): trials of Ai's own harness on copies, started by Claude at the desk or kai; never by Ai. */
    private val labHolder = lazy { Labs(this) }
    val lab: Labs by labHolder

    /** Whether it was ever opened this run, which `restartBlockers` asks first. */
    val labStarted: Boolean get() = labHolder.isInitialized()

    /** A trial under way stopped, as Ai is turned off: whether there was one. */
    internal fun stopTrial(): Boolean = (labStarted && !lab.atRest).also { if (it) lab.stop() }

    /**
     * The settings, the webs and Prep on the disk as they are here; it throws where the disk refuses one. Sync asks before it writes down
     * that they were agreed: one agreed and only in memory is gone with the app, and the older one would then go out as an edit.
     */
    suspend fun kept() {
        layout.kept()
        neue.kept()
        webs.kept()
        prep.kept()
    }

    /**
     * Everything waiting on a debounce written now, without waiting: the APK leaving the screen (the red team,
     * 2026-10). Only the deck and the slides were; a preference, a Prep note or a duel's last move typed just
     * before switching apps was lost when the system killed the process out of sight.
     */
    fun flushOutOfSight() {
        layout.flush()
        neue.flush()
        webs.flush()
        prep.flush()
        if (duelHolder.isInitialized()) duel.flush()
        flushWorld()
        flushPresent()
        flushSeminar()
        keepUnsent()
    }

    /** What is half written to Ai, kept until the app is back (B790). */
    private fun keepUnsent(): Boolean = !aiHolder.isInitialized() || ai.keepUnsent()

    /**
     * What is unsaved, saved, the deck whatever Auto save says: before a tablet is put away and the app killed in the background,
     * and before an update, whose prompt only pauses the app and then ends it. Here and not the activity's, since [updates] holds
     * it for as long as the process lives.
     */
    fun keepAll() {
        if (builder.unkept()) builder.save(quiet = true)
        // A slide's last edit (B12), and every other debounced save.
        flushOutOfSight()
    }

    private val closingScope = Background.scope("closing", Dispatchers.IO)

    /** Where a deck nobody saved is copied as the app closes: the data folder, or a test's own. */
    internal var recoveryRoot: java.io.File
        get() = recoveryAt ?: Platform.dataDir
        set(value) { recoveryAt = value }
    private var recoveryAt: java.io.File? = null

    /** The deck copied last ([Recovery]), so the same one is copied once, however often the app is told to go. */
    @Volatile
    internal var copied: Recovery? = null

    /**
     * The app closing, by whichever way out (B702): everything that waits is written, the deck Auto save still owes with it,
     * and the writes are waited for, since the process ends right after. For [limitMs] at most: a library another program holds
     * never keeps the window open. On the window's own thread. Asked twice, the second finds nothing owed.
     *
     * A deck Auto save does not keep, or that could not be saved in time, is copied beside the library, and the next start
     * names it and offers it (B996). None of one the library has as it stands, changed and changed back or not.
     *
     * What became of it goes to the log's last line ([LastClose], B1127), and why it failed where it did.
     */
    fun closing(limitMs: Long = CLOSING_MS) {
        LastClose.app.begun()
        try {
            LastClose.app.done(close(limitMs))
        } catch (e: Throwable) {
            DiagnosticLog.event("closing: ${DiagnosticLog.fault(e)}")
            LastClose.app.failed()
            throw e
        }
    }

    /** What could not be written in [limitMs]. */
    private fun close(limitMs: Long): List<String> {
        val until = System.nanoTime() + limitMs * 1_000_000
        // False where one was still being written when the time was up, or could not be.
        fun waited(jobs: List<Job>, spareMs: Long = 0): Boolean {
            val left = (until - System.nanoTime()) / 1_000_000 - spareMs
            runBlocking { withTimeoutOrNull(left.coerceAtLeast(1)) { jobs.joinAll() } }
            return jobs.all { it.isCompleted && !it.isCancelled }
        }
        // The deck first: it costs a person most. The others beside it, off this thread: one that fails ends itself alone, and one
        // whose drive never answers is waited for no longer than the rest (B576).
        val deck = builder.owed()?.let { it to closingScope.launch { it.write() } }
        // Friends at this computer's tables are told, and what they played is kept, before the duel's files are asked for.
        if (loungeHolder.isInitialized()) runCatching { lounge.closeLounge() }.onFailure { DiagnosticLog.event("closing: the Lounge: ${DiagnosticLog.fault(it)}") }
        val beside = listOf(
            "the duel" to ::flushDuel, "the World's editor" to ::flushWorld, "the slides" to ::flushPresent,
            "the seminar" to ::flushSeminar, "the words typed to Ai" to ::keepUnsent,
        ).map { (what, flush) ->
            what to closingScope.async {
                runCatching(flush).onFailure { DiagnosticLog.event("closing: $what: ${DiagnosticLog.fault(it)}") }.getOrDefault(false)
            }
        }
        // Ai's last words, which its answer may have said a moment ago (B478), beside it too.
        val words = if (aiHolder.isInitialized()) ai.flushSaves(closingScope) else null
        deck?.let { (owed, written) ->
            // A quarter of the time is left for a copy.
            if (waited(listOf(written), limitMs / 4)) owed.told() else DiagnosticLog.event("closing: the deck was not saved in time")
        }
        val copy = copyUnsaved(limitMs / 2)
        // A quarter of the time is left for the settings. Its swarms' agents write their logs from threads of their own: asked for now, so that a line of a moment ago is in them.
        val said = waited(listOfNotNull(words, words?.let { ai.crews.written() }), limitMs / 4)
        // After the deck: a deck saved for the first time keeps its covers in the settings.
        return buildList {
            if (!said) add("what Ai did last")
            if (!waited(listOfNotNull(layout.flush(), neue.flush(), webs.flush(), prep.flush()))) add("the settings")
            if (copy != null && !(waited(listOf(copy)) && copy.getCompleted())) add("the unsaved deck")
            // By what each says of itself too: some tell the person of a write that failed, and end well (B576).
            beside.forEach { (what, kept) -> if (!waited(listOf(kept)) || !kept.getCompleted()) add(what) }
        }
    }

    /** The copy [closing] makes, begun: whether the deck is kept now. Null when nothing is unsaved. The library has [askMs] to say it has the deck, and is asked only where Auto save has not just failed on it. */
    private fun copyUnsaved(askMs: Long): Deferred<Boolean>? {
        if (!builder.unkept()) return null
        val recovery = recovery()
        if (recovery.isCopied(copied)) return null
        val asKept = builder.asKept().takeUnless { neue.prefs.autoSave }
        val data = recoveryRoot
        return closingScope.async {
            // Apart, since a library that is held cannot be told to stop.
            val asked = asKept?.let { closingScope.async { runCatching { it() }.getOrDefault(false) } }
            if (asked != null && withTimeoutOrNull(askMs) { asked.await() } == true) return@async true
            val file = recovery.write(data) ?: return@async false
            copied = recovery
            leaveWord(data, keptAs(file.name))
            true
        }
    }

    /** What is typed in the World's editor and not saved, written now (B324). */
    fun flushWorld(): Boolean = !worldStarted || world.flush()

    /** The duel in play written now, when there is one: the app closing (1.0.85; the last moves were lost in the save's debounce). */
    fun flushDuel(): Boolean = !duelHolder.isInitialized() || duel.flushNow()

    /**
     * Every Forbidden & Limited list by date (1.1.1): read from Yugipedia into `<data>/banlists/`, a cache this device
     * keeps for itself — for Ai's `banlist`, `validate_deck`'s `as_of` and a world's `ygo.banlist`.
     */
    val banlists: BanlistCenter by lazy { BanlistCenter(java.io.File(Platform.dataDir, "banlists"), banlistsFrom) }

    /** What answers for Yugipedia where the lists are asked for, set before they are first; null is the network (the tests' is none). */
    internal var banlistsFrom: (suspend (String) -> String)? = null

    /** Backups (1.0.69): made when a new version first opens and weekly; exported, restored. */
    val backups: BackupCenter by lazy { BackupCenter(this) }

    /** The diagnostics file (H.8): the log, a crash and Ai's run traces, one zip to send. */
    val diagnostics: Diagnostics by lazy { Diagnostics(this) }

    /** Solve this turn (Phase E, E.2): the best whole turn for the seat whose turn it is, searched off the frame thread. */
    val solver: TurnSolver by lazy { TurnSolver(this) }

    /** Search in Ai's seat at kai's own table (Phase E, E.3b). */
    val searchSeat: SearchSeat by lazy { SearchSeat(this) }

    /** The ladder (Phase E, E.4): the app's own players rated on the bench, `<data>/duel/ladder.json`. */
    private val ladderHolder = lazy { Ladders(java.io.File(Platform.dataDir, "duel")) }
    val ladder: Ladders by ladderHolder

    /** Whether the ladder was ever read this run (sync reads it again only then). */
    val ladderStarted: Boolean get() = ladderHolder.isInitialized()

    /** Reviews of replays (Phase F, F.1): the misplay finder's books, `<data>/duel/coach/`. */
    private val reviewsHolder = lazy { Reviews(this) }
    val reviews: Reviews by reviewsHolder

    /** Whether reviews were ever read this run (sync reads them again only then). */
    val reviewsStarted: Boolean get() = reviewsHolder.isInitialized()

    /** Puzzles of the person's own (Phase M, M4): positions with a goal, `<data>/duel/puzzles/`, solved by search. */
    private val puzzlesHolder = lazy { MapperPuzzles(this) }
    val puzzles: MapperPuzzles by puzzlesHolder

    /** Whether puzzles were ever read this run (sync reads them again only then). */
    val puzzlesStarted: Boolean get() = puzzlesHolder.isInitialized()

    /** Simulated series (Phase G part two, G2.1): versions of a deck compared by matches, `<data>/duel/series/`. */
    private val seriesHolder = lazy { Series(this) }
    val series: Series by seriesHolder

    /** Whether series were ever read this run (sync reads them again only then). */
    val seriesStarted: Boolean get() = seriesHolder.isInitialized()

    /** W.5d's gate on the person's own deck (`W.md` §9): the search with its checked lines against without, kai's to run. */
    private val playbookSeriesHolder = lazy { PlaybookSeries(this) }
    val playbookSeries: PlaybookSeries by playbookSeriesHolder

    /** Whether it was ever opened this run, which `restartBlockers` asks first. */
    val playbookSeriesStarted: Boolean get() = playbookSeriesHolder.isInitialized()

    /** W.6b's automatic series of Ai vs Ai pairs with the brain and without (2026-12), the person's Start alone. */
    private val brainPairsHolder = lazy { BrainPairsRunner(this) }
    val brainPairs: BrainPairsRunner by brainPairsHolder

    /** Whether it was ever opened this run, which `restartBlockers` asks first. */
    val brainPairsStarted: Boolean get() = brainPairsHolder.isInitialized()

    /** The field as last read (Phase G, G.5): `<data>/field/`, this device's cache of tournament lists. */
    val field: FieldCache by lazy { FieldCache(java.io.File(Platform.dataDir, "field"), this) }

    /** Every deck's versions (Phase G, G.8): `<data>/deckversions/<deck>/<print>.json`, synced and backed up. */
    val versions: DeckVersionStore by lazy { desktop?.versions ?: DeckVersionStore(java.io.File(Platform.dataDir, DeckVersions.FOLDER)) }

    /** Whether the library held a deck as the app opened: someone new has none (1.0.69, the setup). */
    var decksKnown = false

    /** Offers the setup: what is still to do since the version last opened here, or with [again] every step not done yet. */
    suspend fun offerStart(again: Boolean = false) {
        decksKnown = deps.deckRepository.hasAny()
        val state = com.kaiharimoto.neue.start.startState(this)
        val android = Platform.os == DesktopOs.ANDROID
        val steps = if (again) {
            StartSteps.pending(Platform.version, StartPrefs(), state, android)
        } else {
            StartSteps.pending(Platform.version, neue.prefs.start, state, android)
        }
        if (steps.isEmpty()) {
            if (neue.prefs.start.seen != Platform.version) neue.update { it.copy(start = it.start.copy(seen = StartSteps.seen(it.start.seen, Platform.version))) }
        } else {
            neue.startSteps = steps
        }
    }

    /** Sync across devices (1.0.68): where to, what the last sync did, signing in. */
    val sync: SyncCenter by lazy { desktop?.sync ?: SyncCenter(this) }

    /** The assistant (Ai, 1.0.43): the conversation, its model and its tools, for the app's lifetime. */
    private val aiHolder = lazy { AiState(this) }
    val ai: AiState by aiHolder

    /** The family pointer, Crop caption: one per window. */
    val cursor = NeueCursor()

    /** Anchored surfaces in the window's own layer (a select's list), under the cursor. */
    val overlays = Overlays()

    /** Bumped by the Z key: zen, now (`ZenClockwork` carries it out). */
    var zenRequest by mutableStateOf(0)
    var zenWaitsForLayout = false

    /**
     * The last Z carried out. Plain: the clockwork reads it when [zenRequest] moves.
     * A tree composed afresh — a window swapped in for immersive mode on Windows —
     * would otherwise read a Z pressed long ago as pressed now, and go straight to zen.
     */
    var zenHandled = 0

    /** When the person last did anything, in `System.nanoTime`. */
    var lastInput = System.nanoTime()

    /** Whether idleness deepens into zen by itself. The studio turns it off and sets the phase by hand. */
    var zenAuto = true

    /** Something happened: zen, if it had begun, ends. Returns the phase it woke from. */
    fun wake(): ZenPhase {
        lastInput = System.nanoTime()
        val was = neue.zen
        if (was != ZenPhase.AWAKE) neue.zen = ZenPhase.AWAKE
        if (was == ZenPhase.DEEP) zen.forget()
        return was
    }
    private val deckChanges: androidx.compose.runtime.MutableState<Int> = desktop?.deckChanges ?: mutableStateOf(0)
    var decksReload by deckChanges

    fun setFormat(format: Format) {
        builder.onFormatChange(format)
        layout.update { it.copy(format = format) }
    }

    /**
     * What the person plays (the 1.1.2 design review, finding 3): the bar's `TCG | OCG | Genesys`. Genesys turns the
     * Genesys switch on and keeps the stored region TCG, so an older build reads a valid TCG; TCG or OCG turns it off.
     */
    fun setPlay(choice: PlayChoice) {
        if (builder.format != choice.format) setFormat(choice.format)
        if (neue.prefs.genesys != choice.genesys) neue.update { it.copy(genesys = choice.genesys) }
    }

    /** What the bar shows now. */
    val play: PlayChoice get() = PlayChoice.of(builder.format, neue.prefs.genesys)

    fun setSearchEffects(on: Boolean) {
        builder.onSearchEffectsChange(on)
        layout.update { it.copy(searchEffects = on) }
    }

    /** Keys down for a held row (1.0.87), and the action each one started. */
    internal val holding = mutableMapOf<androidx.compose.ui.input.key.Key, DeskAction>()

    /** Every kit text field's focus, reported by the fields themselves (touch swarm, rec 6). */
    val textFocus = TextFocus().also { focus ->
        // On Android, every text field's focus taken or let go goes to the logcat with who moved it (the tablet walk of
        // d396821, 2026-12-09: the pool's search let go by itself with no input, and nothing said who). The walk keeps it.
        if (Platform.os == DesktopOs.ANDROID) focus.trace = { line -> println("NeueFocus $line") }
    }

    internal val echo = ActionEcho()

    /**
     * [id] on the builder, the deck there saved first (1.0.33: "saved as you
     * switch"): the web's switcher and the Format page's tiles both come here. A deck
     * never saved and holding cards is saved to the library rather than dropped.
     */
    fun openDeck(id: String) {
        val state = builder
        neue.go(Page.BUILDER)
        // Asked back to the one here: another still on its way does not come (B1143).
        if (id == state.deckId) return state.stay()
        val owed = state.dirty
        state.load(id, KeepFirst.ALWAYS) { if (owed) decksReload++ }
    }

    /** The deck [step] along in the web of the deck on the builder: `Alt ←`/`Alt →`, and the bar's ‹ ›. */
    fun stepWeb(step: Int) {
        val id = builder.deckId ?: return
        val next = webs.webOf(id)?.neighbour(id, step) ?: return
        openDeck(next)
    }

    /**
     * The Groups button (1.0.15): the Roles lens and the panel beside the deck,
     * together — on, the deck breaks into its groups and they can be edited; off,
     * it is the plain deck again, with no gaps and no colour.
     */
    fun setGroups(on: Boolean) {
        val state = builder
        if (on) {
            state.useLens(Lens.ROLES)
        } else {
            state.cancelGroupDraft()
            state.useLens(Lens.DECK)
        }
    }

    /** The foil on every card face, on or off (the shiny button beside Groups, 1.0.15). */
    fun toggleFoil() = neue.update { it.copy(foil = if (it.foil == Foils.OFF) Foils.HOLO else Foils.OFF) }

    /** What is open, as `BackChain` reads it (touch swarm, rec 2): Esc and Android's Back share one chain. */
    private fun backFlags() = BackFlags(
        updateDialog = updates.dialogOpen,
        overlay = overlays.isOpen,
        top = neue.hasTop || aiDirectoryBack != null || (neue.phoneAiGroups && builder.groupDraft == null),
        coverPicker = neue.coverPicking != null,
        goal = builder.editingGoal != null,
        draft = builder.groupDraft != null,
        focus = textFocus.any || builder.textInputFocused || neue.searchFocused,
        // Siding is a page of its own (1.0.40): Back leaves it as it leaves any page.
        siding = false,
        palettes = neue.groupPalettesOpen,
        isolation = builder.isolatedKey != null,
        selection = neue.selection != null,
        immersive = neue.immersive,
        offBuilder = neue.page != Page.BUILDER,
        settingsNavigation = neue.page == Page.SETTINGS && neue.settingsBack != null,
    )

    /** Esc unwinds one layer at a time, from the top: overlays, then modes, then focus, then selection. */
    internal fun dismiss() {
        // Chessy's takeover, over everything: Esc skips to Ai's question, then answers it as it was
        if (takeoverPlaying) { takeoverBack(); return }
        // Chessy's petting mode, over everything: she goes back to the chat box first
        if (amieOpen && ai.giftDrawer) { ai.giftDrawer = false; return }
        if (amieOpen) { ai.closeAmie(); return }
        // A dialog closes before the page under it (the red team, 2026-10), unless a menu or list opened over it.
        if (closesDialog()) return
        // Groups' shares and a builder pane out as a layer go first (LAYOUT.md §2, §3).
        if (neue.sharesAt != null) { neue.sharesAt = null; return }
        if (dismissAiDirectoryLayer()) return
        if (neue.poolOut || neue.columnOut) { neue.poolOut = false; neue.columnOut = false; return }
        if (com.kaiharimoto.neue.present.dismissPresent(this, esc = true)) return
        // The Spotlight closes first, its field with it (1.0.87).
        if (neue.page == Page.DUEL && duel.spotlight != null && com.kaiharimoto.neue.duel.dismissDuel(table)) return
        // On the Duel page Esc first lets go of the command line or the chat (1.0.78), so the keys go back to the table.
        if (neue.page == Page.DUEL && textFocus.any) { focus?.clearFocus(); return }
        if (com.kaiharimoto.neue.duel.dismissDuel(table)) return
        if (com.kaiharimoto.neue.world.dismissWorld(this)) return
        if (dismissShootout(this)) return
        if (dismissMapper(this)) return
        BackChain.esc(backFlags())?.let(::unwind)
    }

    /** Whether Back has anything to close; with nothing, the system's own back (and its predictive preview) is right. */
    /** Chessy's petting mode is open (read without making the assistant when it was never opened). */
    private val amieOpen: Boolean get() = neue.prefs.ai.persona == com.kaiharimoto.mastertool.core.prefs.AiPrefs.PERSONA_CHESSY && ai.amie != null

    /** Chessy's takeover is playing (read without making the assistant when it never played). */
    internal val takeoverPlaying: Boolean get() = neue.prefs.ai.enabled && ai.takeovers.run != null

    private fun takeoverBack() {
        if (ai.takeovers.now() < com.kaiharimoto.mastertool.core.ai.chessy.Takeover.AI_ON) ai.takeovers.skip() else ai.takeovers.dismiss()
    }

    /** The newest dialog on screen, closed, when no menu or anchored list stands over it. */
    private fun closesDialog(): Boolean = neue.menu == null && !overlays.isOpen && overlays.dismissDialog()

    private val aiDirectoryBack: (() -> Unit)?
        get() = if (neue.prefs.ai.enabled && neue.prefs.ai.panelOpen) ai.moreBack else null

    /** Unwind any overlay above More, then the directory itself, before its Builder column or phone sheet. */
    private fun dismissAiDirectoryLayer(): Boolean {
        if (aiDirectoryBack == null) return false
        val layer = BackChain.back(backFlags()) ?: return false
        unwind(layer)
        return true
    }

    fun canGoBack(): Boolean = neue.companionOpen || takeoverPlaying || amieOpen || overlays.dialogOpen || neue.sharesAt != null || neue.poolOut || neue.columnOut || present.playing != null || (neue.page == Page.PRESENT && present.open != null) || BackChain.back(backFlags()) != null

    /** Android's Back: one layer, as Esc — never focus or the selection. Returns false when there was nothing. */
    fun back(): Boolean {
        if (neue.companionOpen) {
            if (!closesDialog() && neue.companionBack?.invoke() != true) neue.companionOpen = false
            return true
        }
        wake()
        if (takeoverPlaying) { takeoverBack(); return true }
        if (amieOpen && ai.giftDrawer) { ai.giftDrawer = false; return true }
        if (amieOpen) { ai.closeAmie(); return true }
        if (closesDialog()) return true
        // Groups' shares and a builder pane out as a layer go first (LAYOUT.md §2, §3).
        if (neue.sharesAt != null) { neue.sharesAt = null; return true }
        if (dismissAiDirectoryLayer()) return true
        if (neue.poolOut || neue.columnOut) { neue.poolOut = false; neue.columnOut = false; return true }
        if (com.kaiharimoto.neue.present.dismissPresent(this, esc = false)) return true
        if (com.kaiharimoto.neue.duel.dismissDuel(table)) return true
        if (com.kaiharimoto.neue.world.dismissWorld(this)) return true
        if (dismissShootout(this)) return true
        if (dismissMapper(this)) return true
        val step = BackChain.back(backFlags()) ?: return false
        unwind(step)
        return true
    }

    private fun unwind(step: Unwind) {
        val state = builder
        when (step) {
            Unwind.UPDATE_DIALOG -> updates.dialogOpen = false
            Unwind.OVERLAY -> overlays.dismiss()
            Unwind.TOP -> neue.dismissTop(beforeAiPanel = aiDirectoryBack)
            Unwind.SETTINGS_NAVIGATION -> neue.settingsBack?.invoke()
            Unwind.COVER_PICKER -> neue.coverPicking = null
            Unwind.GOAL -> state.cancelGoal()
            Unwind.DRAFT -> state.cancelGroupDraft()
            Unwind.FOCUS -> focus?.clearFocus()
            Unwind.SIDING -> {
                webs.sidingDeckId = null
                webs.sidingAgainst = null
            }
            Unwind.PALETTES -> neue.groupPalettesOpen = false
            Unwind.ISOLATION -> state.isolatedKey?.let(state::toggleIsolation)
            Unwind.SELECTION -> neue.selection = null
            Unwind.IMMERSIVE -> run(DeskAction.IMMERSIVE)
            Unwind.TO_BUILDER -> neue.go(Page.BUILDER)
        }
    }
}

@Composable
fun rememberHolders(deps: AppDependencies, makeUpdates: (kotlinx.coroutines.CoroutineScope) -> NeueUpdates): NeueHolders {
    val scope = rememberCoroutineScope()
    return remember { makeHolders(deps, scope, makeUpdates) }
}

/**
 * The app's holders on [scope]: the desk's from its composition ([rememberHolders]); the APK's from the Application, once a
 * process, on a scope of the Application's own, so every activity reuses one set (2026-12, the activity leak: a set made
 * in each activity's composition kept that activity alive after it was destroyed, through Ai's app-lifetime work).
 */
fun makeHolders(deps: AppDependencies, scope: kotlinx.coroutines.CoroutineScope, makeUpdates: (kotlinx.coroutines.CoroutineScope) -> NeueUpdates): NeueHolders {
    val builder = DeckBuilderState(deps, scope)
    val art = ArtLibrary(java.io.File(Platform.dataDir, "card-art-hd"), scope)
    return NeueHolders(
        deps = deps,
        builder = builder,
        layout = DeckLayoutState(deps.preferencesRepository, scope),
        neue = NeueState(deps.preferencesRepository, scope),
        drag = NeueDrag(builder),
        updates = makeUpdates(scope),
        art = art,
        shots = DeckShots(art, scope),
        webs = Webs(deps, scope),
        prep = Prep(deps, scope),
    )
}

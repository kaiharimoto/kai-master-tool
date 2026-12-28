package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.layout.DuelLayout
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.OneAtATime
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.Attack
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelFolds
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelTally
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelSeats
import com.kaiharimoto.mastertool.core.duel.DuelSelection
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.HouseRuling
import com.kaiharimoto.mastertool.core.duel.HouseRulingBook
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.Shortcuts
import com.kaiharimoto.mastertool.core.duel.Tally
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers
import com.kaiharimoto.mastertool.core.duel.ai.Trigger
import com.kaiharimoto.mastertool.core.duel.ai.Watch
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.catalog
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.replay.ReplayUnit
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlin.concurrent.Volatile
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A saved replay, as the library lists it. */
data class ReplayInfo(val id: String, val name: String, val saved: Long, val entries: Int, val decks: String, val parent: String?, /** Every step of its log, the deal's own included: what a review counts. */ val steps: Int = entries, /** The print of those steps ([DuelCodec.print]). */ val print: String = "")

/**
 * A replay open on the table: its record, where it stands ([at] entries played), and whether it is
 * playing forwards (1), backwards (-1) or still (0), at [speed].
 */
data class Replay(
    val id: String,
    val record: DuelRecord,
    val at: Int,
    val playing: Int = 0,
    val speed: Float = 1f,
    /**
     * Whether it is in the library (`<data>/duel/replays/`): a game opened to watch — a goldfish hand (Phase D step 4) — is
     * not, and its edits stay on screen until the person keeps it ([DuelReplays.keepOpen]).
     */
    val kept: Boolean = true,
)

/** A card just put in a zone by a key or a click: for a moment a number moves it to another zone. */
data class Placed(val uid: Int, val kind: ZoneKind, val seat: Int, val until: Long)

/**
 * The duel on the Duel page (1.0.74), for the app's lifetime: the game (the log and the table it folds
 * to), who sits at the bottom, what is selected, hovered and open. Every change to the table goes
 * through [act], one group to the log, so undo, the log in words and — later — replays, Ai and the
 * network all see the same thing.
 *
 * The duel in play is kept in `<data>/duel/current.json` after every change, so closing the window
 * mid-duel, or a crash, loses nothing.
 */
class Duels(val store: DuelStore) {
    val scope = Background.scope("the duel", Dispatchers.Main)
    val io = OneAtATime()

    // The parts (each its own file beside this one). Every member they hold stays reachable here under its own name.
    /**
     * The network this table is played over, if any (1.0.77; [TableNet]): none on this screen alone, the local network's
     * on the desk and Android (Neue sets it), a Lounge room's in the browser and for kai's own window in a room.
     */
    var network: TableNet = OfflineNet { problem = it }
    val replayer = DuelReplays(this)
    val houseRulings = DuelRulings(this)
    val spot = DuelSpotlightState(this)
    val aiWatch = DuelAiWatch(this)
    val opener = DuelOpening(this)
    val picking = DuelPicking(this)
    /** The command line run on the table (1.0.87; H.3, a part of its own). */
    val line = DuelLine(this)
    val records = DuelRecords(this)
    /** Ai vs Ai on this table (Phase C §6; [LiveMatch]): Neue's `DuelMatches` on the desk and Android, none in the browser. */
    var match: LiveMatch = NoMatch
    /** Shortcut at the table (Phase D §5½, §5¾): public, as [match] is, so the studio and the tests drive the window. */
    val shortcutPart = DuelShortcuts(this)

    private var inPlay by mutableStateOf<DuelGame?>(null)
    /** The duel in play. A question in the Shortcut window goes with the table it was asked on (B614). */
    var game: DuelGame?
        get() = inPlay
        set(value) {
            inPlay = value
            shortcutPart.follow()
        }
    /** The seat drawn at the bottom of the table: the one acting, in a hot-seat. */
    var bottom by mutableStateOf(0)
    var selection by mutableStateOf<Set<Int>>(emptySet())
    /** The card under the pointer, which the keys act on. */
    var hovered by mutableStateOf<Int?>(null)
    /** The card the inspector reads: the last clicked, or the hovered. */
    var inspected by mutableStateOf<Int?>(null)
    /** The pile laid open over the field. */
    var strip: Pair<Int, PileKind>?
        get() = stripOpen
        set(v) { stripOpen = v; looksInDeck() }
    private var stripOpen by mutableStateOf<Pair<Int, PileKind>?>(null)
    /** A line being typed names a card that only the guest's own Deck may hold ([DuelLine.reads]). */
    var lineAsks = false
        set(v) { if (v != field) { field = v; looksInDeck() } }

    /** The host is told whether this guest's own Deck lies open, by its pile or for a line that names a card in it. */
    private fun looksInDeck() {
        val pile = stripOpen == network.mySeat to PileKind.DECK
        if (!network.looks(pile || lineAsks) && pile && !network.watching) problem = NOT_TOLD
    }
    /** The first row of a long open pile in view, when it scrolls. */
    var stripRow by mutableStateOf(0)
    /** A card is being carried across the table: the window's bars stay folded (1.0.78). */
    var carrying by mutableStateOf(false)
    /** A deck looked through and closed: "Shuffle Deck" stands by it until this time (ms), for this seat. */
    var offerShuffle by mutableStateOf<Pair<Int, Long>?>(null)
    /** Where the bar's Table menu opens, in the window. */
    var tableMenuAt = androidx.compose.ui.geometry.Offset(320f, 48f)
    /** A card waiting for the card it goes under (the O key, the inspector's Attach). */
    var attaching by mutableStateOf<Int?>(null)
    /** A monster waiting for what it attacks (1.0.86): the next click on their monster, or their life points. */
    var attacking by mutableStateOf<Int?>(null)
    /** The log as it stood when its last attack's battle was let go with the chip's cross. */
    var battleLetGo by mutableStateOf<DuelGame?>(null)
    var placed by mutableStateOf<Placed?>(null)
    /** What the table refused, said once. */
    var problem by mutableStateOf<String?>(null)
    var lpPad by mutableStateOf<Int?>(null)
    var chat by mutableStateOf("")
    /** Bumped to take the keyboard to the chat (the Spotlight has its own, [spotlightFocus]). */
    var chatFocus by mutableStateOf(0)
    var setupOpen by mutableStateOf(false)
    /** On a narrow window, the rail shown as a drawer: "card", "log" or null. */
    var drawer by mutableStateOf<String?>(null)
    /** Where the table as drawn has its log, and whether the log is the tab shown where it is one. */
    var logPlace by mutableStateOf(DuelLayout.LogPlace.RAIL)
    var logTab by mutableStateOf(false)

    /** Whether the log is on screen because it was asked for: in its drawer, or as its tab. */
    val logOpen: Boolean get() = if (logPlace == DuelLayout.LogPlace.TAB) logTab else drawer == "log"

    /** The card's words or the log brought up, wherever the table has them; beside it they are there already. */
    fun read(log: Boolean) {
        when (logPlace) {
            DuelLayout.LogPlace.TAB -> logTab = log
            DuelLayout.LogPlace.DRAWER -> drawer = if (log) "log" else "card"
            DuelLayout.LogPlace.RAIL -> Unit
        }
    }

    /** The bar's Log on a phone: up, or away again. */
    fun toggleLog() {
        if (!logOpen) read(log = true) else if (logPlace == DuelLayout.LogPlace.TAB) logTab = false else drawer = null
    }
    /** The card whose every verb is shown, held open (a long press). */
    var verbsOpen by mutableStateOf(false)
    /** The verb strip beside the selected card (1.0.78): shown for [inspected] while true. Shown or put away, its keyboard cursor goes. */
    var verbStrip: Boolean
        get() = verbStripShown
        set(v) { verbStripShown = v; verbCursor = null }
    private var verbStripShown by mutableStateOf(false)

    // ---- Command mode (1.0.87): a focus the arrows walk ------------------------------------------------

    /** What moved last, the keys or the pointer: the keys act on the focus after the one, on the hover after the other. */
    enum class Input { KEYS, POINTER }

    /** The focus the arrows walk, its card, and the keys' own state: a part of its own ([DuelFocusState]), forwarded. */
    val focusPart = DuelFocusState(this)
    /** Where the arrows stand on the table (`DuelFocus`), or nowhere yet. */
    val focus: DuelFocus.Slot? get() = focusPart.focus
    var lastInput by focusPart::lastInput
    var picked by focusPart::picked
    var pickedShown by focusPart::pickedShown
    /** Whether the person is shown [uid]'s face now ([DuelSeats.shown]): what a verb, a menu and a carried card's words go by. */
    fun shows(uid: Int): Boolean = shown?.state?.let { DuelSeats.shown(it, uid, eyes.viewers, strip) } ?: true

    /** [uid] by its name where the eyes at the table see it, and no more than what it is where they do not (B125). */
    fun nameShown(s: DuelState, uid: Int): String? = s.cards[uid]?.let { if (shows(uid)) catalog.nameOf(it) else "a face-down card" }
    /** Whether [uid]'s default is read as it is: a card shown, or one of their own Deck ([DuelSeats.ownDeck]), whose default is by its place. */
    fun reads(uid: Int): Boolean = shows(uid) || ownDeck(uid)
    fun ownDeck(uid: Int): Boolean = shown?.state?.let { DuelSeats.ownDeck(it, uid, eyes.viewers) } == true
    var verbCursor by focusPart::verbCursor
    var tableLayout by focusPart::tableLayout
    var eyes by focusPart::eyes
    val byKeys: Boolean get() = focusPart.byKeys
    fun focusShape(): DuelFocus.Shape = focusPart.focusShape()
    fun focusUid(): Int? = focusPart.focusUid()
    fun keyTarget(): Int? = focusPart.keyTarget()
    fun reading(): Int? = focusPart.reading()
    fun focusOn(slot: DuelFocus.Slot?) = focusPart.focusOn(slot)
    fun walk(dir: DuelFocus.Dir) = focusPart.walk(dir)
    fun walkRow(end: Boolean) = focusPart.walkRow(end)
    fun refocus() = focusPart.refocus()
    fun clearFocus() = focusPart.clearFocus()

    // ---- Ai in the log (1.0.80) ----------------------------------------------------------------------

    /** The duel's own conversation with Ai, so the log always talks into it. */
    var aiSession by mutableStateOf<String?>(null)
    /** How far into the log Ai has read: each cue carries what came after, then moves this on. */
    var aiRead: Int? = null
    /** The next cue starts a new conversation with Ai, not the one open (a new duel, or New topic). */
    var aiFresh = false
    /** The person said Respond: Ai waits until they say Done. */
    var aiResponding by mutableStateOf(false)
    /** Log lines picked (their entry numbers), for Insert here or Save as combo. */
    var logPick by mutableStateOf<List<Int>>(emptyList())
    /** The next move goes into the log after this entry, not at its end: acting in a phase gone by. */
    var insertAfter by mutableStateOf<Int?>(null)

    // ---- Shortcut at the table (Phase D §5½, §5¾): DuelShortcuts --------------------------------------------

    /** The written effects the table is handed: the `Effects` holder's library (null: none written, nothing offered). */
    var writtenEffects by shortcutPart::written
    /** The table's Shortcuts now, folded from the duel's log; null where none are written. */
    fun shortcuts(): Shortcuts? = shortcutPart.now()
    /**
     * Cards that play themselves (Phase D §5½ 4, `DuelPrefs.autoEffects`): which cards' scripts play themselves, by canonical
     * passcode (`FxTrust.playsItself`), while the switch is on; null while it is off. Set by the page.
     */
    var autoPlays: () -> ((Int) -> Boolean)? = { null }
    /** The verb a default gesture runs on [uid] for [seat]: its Shortcut where the card plays itself, else its default. */
    fun defaultVerb(uid: Int, seat: Int = seatFor(uid)): DuelVerb {
        val s = shown?.state ?: return DuelVerb.TARGET
        if (!shows(uid)) return DuelVerbs.defaultTo(s, seat, uid, catalog, reads(uid))
        val plays = autoPlays() ?: return DuelVerbs.default(s, seat, uid, catalog)
        return DuelVerbs.defaultWith(s, seat, uid, catalog, shortcuts(), plays)
    }
    /** The Shortcut window is open: its keys stand in for the duel's. */
    val choosing: Boolean get() = shortcutPart.open
    /** [uid]'s written effect used ([effect] by id or name; null asks which). */
    fun useShortcut(uid: Int, effect: String? = null): Boolean = shortcutPart.use(uid, effect)
    /** The chain resolved as written: its newest link, or the whole chain. */
    fun resolveByShortcut(all: Boolean): Boolean = shortcutPart.resolve(all)

    // ---- Ai's response triggers (1.0.85): DuelAiWatch -------------------------------------------------

    var watches by aiWatch::watches
    var fired by aiWatch::fired
    var held by aiWatch::held
    var aiAnswering by aiWatch::aiAnswering
    var watcher by aiWatch::watcher
    var queuedCue by aiWatch::queuedCue
    var aiActing by aiWatch::aiActing
    /** The engine making Ai's moves while it acts, when it is the app's own search (E.3b): stamped on them. */
    var aiEngine by aiWatch::aiEngine
    var stopAi by aiWatch::stopAi
    var watchSeat by aiWatch::watchSeat
    var aiTookBack by aiWatch::aiTookBack
    val waitingOnAi: Boolean get() = aiWatch.waitingOnAi
    fun watch(w: Watch): Watch = aiWatch.watch(w)
    fun unwatch(id: Int?): Int = aiWatch.unwatch(id)
    fun nextWatchId(): Int = aiWatch.nextWatchId()
    fun liveWatches(): List<Watch> = aiWatch.liveWatches()
    fun forgetTriggers(clearWatches: Boolean = true) = aiWatch.forgetTriggers(clearWatches)
    fun releaseHeld() = aiWatch.releaseHeld()
    fun dontWait() = aiWatch.dontWait()

    // ---- Command mode (1.0.87): the Spotlight, DuelSpotlightState --------------------------------------

    var spotlight by spot::spotlight
    val lineHistory: List<String> get() = spot.lineHistory
    var spotlightTyping by spot::spotlightTyping
    var spotlightFocus by spot::spotlightFocus
    var spotlightMarks by spot::spotlightMarks
    var spotlightLevels by spot::spotlightLevels
    var spotlightSeed by spot::spotlightSeed
    fun openSpotlight(
        text: String = "",
        mode: com.kaiharimoto.mastertool.core.duel.text.Spotlight.Mode = com.kaiharimoto.mastertool.core.duel.text.Spotlight.Mode.TYPING,
        swallow: Char? = text.lastOrNull(),
    ) = spot.openSpotlight(text, mode, swallow)
    fun typeIntoSpotlight(text: String) = spot.typeIntoSpotlight(text)
    fun closeSpotlight() = spot.closeSpotlight()
    fun rememberLine(line: String) = spot.rememberLine(line)

    /** Ai's cues typed or spoken on the Line (1.0.87, set by the page): false when no Ai sits at the table. */
    var cueAi: ((DuelCommand.Parsed.Ui) -> Boolean)? = null

    /** The Line's last answer to a question (1.0.87): `hand`, `their field`, `?m3` — through this seat's eyes. */
    var answer by mutableStateOf<String?>(null)

    /** What a line run from the Spotlight came to: a move made, a question answered, the chrome's words done, or refused. */
    sealed interface Ran {
        /** Everything the line asked was done. */
        val ok: Boolean get() = this !is Refused && this !is Partial

        data object Moved : Ran
        data class Answered(val text: String) : Ran
        data object Chrome : Ran
        data class Refused(val why: String) : Ran

        /**
         * A `;` line stopped after [made] of [total] steps: [rest] is the line still to make — waiting on Ai when
         * [waiting], else refused for [why].
         */
        data class Partial(val made: Int, val total: Int, val rest: String, val waiting: Boolean, val why: String?) : Ran {
            val words: String get() = "$made of $total made — " + if (waiting) "the rest waits on Ai" else "move ${made + 1}: ${why ?: "refused"}"
        }
    }

    /**
     * A phase change held for Ai: the moves, who made them, and the table it was made against — released only onto
     * that same table, unchanged ([cursor], the same [game]) with no chain open; [spent] are the once-watches it used;
     * [auto]: a step of a turn's opening, which goes on once it is made (1.0.86).
     */
    data class Held(
        val actions: List<DuelAction>,
        val seat: Int?,
        val cursor: Int,
        val game: DuelGame,
        val spent: List<Watch> = emptyList(),
        val auto: Boolean = false,
    )

    // ---- how a turn opens (1.0.86) and the opening roll (1.0.87): DuelOpening ---------------------------

    var autoDraw by opener::autoDraw
    val opening: Boolean get() = opener.opening
    fun resumeTurn() = opener.resumeTurn()
    var openingRoll by opener::openingRoll
    var diceCarry by opener::diceCarry
    var chanceCarry by opener::chanceCarry
    var chanceRolling by opener::chanceRolling
    fun throwChance(seat: Int, coin: Boolean, toss: Toss? = null) = opener.throwChance(seat, coin, toss)
    fun stowChance(seat: Int, coin: Boolean? = null) = opener.stowChance(seat, coin)
    var diceRolling by opener::diceRolling
    var aiOpeningSeat by opener::aiOpeningSeat
    fun mayRoll(seat: Int, playsBoth: Boolean): Boolean = opener.mayRoll(seat, playsBoth)
    fun throwDice(seat: Int, toss: DiceThrow? = null): Boolean = opener.throwDice(seat, toss)
    fun goFirst(seat: Int, first: Boolean): Boolean = opener.goFirst(seat, first)
    fun aiOpening(): Boolean = opener.aiOpening()

    /**
     * The duel already logged to Prep as a practice game, so it is logged once: kept beside the duel in play, so a game the
     * person took out of Prep is not put back when the app opens on that duel again (B140).
     */
    var loggedDuel: String?
        get() = loggedNow ?: (store.readNow(LOGGED)?.trim().orEmpty()).also { loggedNow = it }.ifEmpty { null }
        set(v) {
            if (v.orEmpty() == loggedDuel.orEmpty()) return
            loggedNow = v.orEmpty()
            scope.launch { io.withLock { runCatching { store.write(LOGGED, loggedNow.orEmpty()) } } }
        }

    /** [loggedDuel] once read, empty for none; null until then. */
    private var loggedNow: String? = null

    // ---- who moved (Phase C): every entry's provenance, and the results: DuelRecords --------------------------------

    /**
     * How the table is set now, as the app sees it (set by `NeueHolders`): the seat Ai holds and its knowledge when Ai
     * sits at the table, and the person's eyes. [provenance] adds who is moving.
     */
    var context: () -> Provenance = { Provenance() }

    /**
     * Who is making the move now and how the table is set, for the log ([DuelEntry.by], stamped on commit): Ai while it
     * acts, the table while a turn opens itself, else the person; [peek] marks one of Ai's peeks.
     */
    fun provenance(peek: Boolean = false): Provenance {
        val who = when {
            aiWatch.aiActing -> Provenance.AI
            opener.autoActing -> Provenance.TABLE
            else -> Provenance.PERSON
        }
        return context().copy(by = who, peek = peek, net = network.role != null, engine = if (aiWatch.aiActing) aiWatch.aiEngine else null)
    }

    /** Every finished duel's result, newest first (`<data>/duel/records/`). */
    val results: List<DuelResult> get() = records.results
    fun loadResults() = records.load()
    /** Every result, once read from disk (Ai's `duel_records`). */
    suspend fun readResults(): List<DuelResult> = records.read()
    fun reloadResults() = records.reload()
    /** A result made away from the duel in play (an Ai vs Ai match's), kept with the rest. */
    fun keepResult(r: DuelResult) = records.keep(r)
    /** The duel in play looked at again: its result written when it has ended, taken away when the end was undone. */
    val resultId: String? get() = game?.let { records.idOf(it) }
    fun noteResult() = records.note(game)

    /** A log line picked or let go; two at most, for a span. */
    fun pickLine(i: Int) {
        logPick = if (i in logPick) logPick - i else (logPick + i).takeLast(2)
        if (logPick.size != 1) insertAfter = null
    }

    /** A span of the log kept as one of a deck's combos. */
    fun saveSpan(deckId: String, name: String, needs: List<String>, steps: List<String>, refused: (String) -> Unit = {}, done: (String) -> Unit) {
        scope.launch {
            val combo = Combo("", name, deckId, needs, steps, created = now())
            if (changeCombos(deckId) { it.copy(combos = it.combos + it.fresh(combo)) } == null) refused(DuelCombos.HELD) else done(name)
        }
    }
    var catalog: DuelCatalog = DuelCatalog.NONE

    /**
     * What the table shows: an Ai vs Ai match being watched, the replay where it stands, the guest's view of the host's
     * duel, or the duel in play. A guest's own replay lies over the host's table too: moves go into what is seen (B173).
     */
    val shown: DuelGame?
        get() {
            val guest = network.role == NetRole.GUEST
            if (!guest) match.live?.let { return it }
            val r = replayer.replay ?: return if (guest) network.remote else game
            return replayer.shown(r)
        }

    /** The attack whose arrow stands on what is [shown] ([DuelBattle.arrow]): a guest has no log, and its table keeps it. */
    val attackShown: Attack?
        get() {
            val g = shown ?: return null
            return if (g === network.remote) network.attack else DuelBattle.arrow(g)
        }

    // ---- Ai vs Ai (`docs/phases/C.md` §6): DuelMatches ---------------------------------------------------------------

    /** An Ai vs Ai match is on the table: watched, never played into. One under way while this player sits at others' table is not. */
    val spectating: Boolean get() = match.live != null && network.role != NetRole.GUEST

    /** What is on the table is others' duel, a match of Ai's or a Lounge room's: read, and never played into. */
    val looksOn: Boolean get() = spectating || network.watching

    // ---- replays (1.0.75): DuelReplays -------------------------------------------------------------------

    var replay by replayer::replay
    var replays by replayer::replays
    var libraryOpen by replayer::libraryOpen
    fun refused(): Set<Int> = replayer.refused()
    fun loadReplays() = replayer.loadReplays()
    fun replayCame(id: String, text: String) = replayer.cameElsewhere(id, text)
    fun saveReplay(name: String) = replayer.saveReplay(name)
    val keepRefusal: String? get() = replayer.keepRefusal
    fun reviewRefusal(record: DuelRecord): String? = replayer.reviewRefusal(record)
    fun openReplay(id: String, at: Int? = null) = replayer.openReplay(id, at)
    fun openGame(name: String, game: DuelGame) = replayer.openGame(name, game)
    fun keepOpenReplay() = replayer.keepOpen()
    fun deleteReplay(id: String) = replayer.deleteReplay(id)
    fun closeReplay() = replayer.closeReplay()
    fun seek(at: Int) = replayer.seek(at)
    fun step(unit: ReplayUnit, dir: Int) = replayer.step(unit, dir)
    fun play(direction: Int) = replayer.play(direction)
    fun speed(s: Float) = replayer.speed(s)
    fun tick(): Boolean = replayer.tick()
    fun insertPast(at: Int, actions: List<DuelAction>, seat: Int?): Boolean = replayer.insertPast(at, actions, seat)
    fun deleteStep() = replayer.deleteStep()
    fun note(text: String) = replayer.note(text)
    fun branch() = replayer.branch()

    private var loaded = false

    /** Reads the duel left in play, once. */
    fun load() {
        houseRulings.loadRulings()
        records.load()
        if (loaded) return
        loaded = true
        scope.launch {
            val lines = runCatching { store.read(LINES)?.lines() }.getOrNull()
            if (lines != null) {
                // The lines read go before any made while they were read (the red team: those were dropped).
                val read = lines.mapNotNull { l ->
                    val tab = l.indexOf('\t')
                    val seat = if (tab > 0) l.substring(0, tab).toIntOrNull() else 0
                    val line = (if (tab > 0) l.substring(tab + 1) else l).trim()
                    if (seat == null || line.isEmpty()) null else seat to line
                }.groupBy({ it.first }, { it.second })
                val made = spot.lineHistories
                spot.lineHistories = (read.keys + made.keys).associateWith { seat ->
                    made[seat].orEmpty().fold(read[seat].orEmpty().takeLast(com.kaiharimoto.mastertool.core.duel.text.Spotlight.HISTORY)) { acc, l -> com.kaiharimoto.mastertool.core.duel.text.Spotlight.remember(acc, l) }
                }
                if (made.isNotEmpty()) spot.writeLines()
            }
        }
        scope.launch {
            val left = io.withLock { onDisk() }
            ours = ours || left is OnDisk.Is
            if (left == OnDisk.Unread) problem = UNREAD
            val (kept, record) = (left as? OnDisk.Is)?.it ?: return@launch
            if (game == null) {
                game = kept
                // A what-if keeps where it branched from across a restart (1.0.85).
                aiWatch.readBack()
                if (game != null) replayer.origin = record.parent?.let { it to (record.parentAt ?: 0) }
                network.readBack()
                sitsAcross()
            }
        }
    }

    /** Reads the duel in play again: a backup restored. */
    fun reload() {
        aiWatch.otherDuel()
        loaded = false
        ours = false
        saveJob?.cancel()
        owed = null
        game = null
        network.dealt()
        load()
    }

    /** A new duel, but not at a table of others. [byAi]: dealt by Ai's own answer, which goes on. */
    fun start(header: DuelHeader, byAi: Boolean = false) {
        // It would lie unseen under the table of others, and turn that one round.
        if (network.role == NetRole.GUEST) { problem = TableNet.OTHERS; return }
        replayer.keepLeft()
        aiWatch.otherDuel(byAi)
        // A finished Ai vs Ai match being read is put away for the new duel (a running one stays on the table).
        match.close()
        game = DuelGame.start(header, now())
        replayer.origin = null
        network.dealt()
        shortcutPart.close()
        shortcutPart.resolveStrip = false
        spot.closeSpotlight()
        replayer.closeReplay()
        bottom = 0
        // Across from Ai, where it deals for its own seat or plays there.
        sitsAcross(byAi)
        picking.clearSelection()
        chainMenu = null
        linkTarget = null
        strip = null
        attaching = null
        attacking = null
        placed = null
        problem = null
        inspected = null
        newTopic()
        logPick = emptyList()
        insertAfter = null
        save()
        // Turn 1 opens by itself too (1.0.86): Standby and Main 1, nothing drawn.
        opener.beginTurn()
    }

    /**
     * Ai's side of the log starts again (1.0.84): its lines leave the log and its next cue opens a new
     * conversation, reading the whole duel from the start. The table's moves and chat stay — they are
     * the duel. The old conversation is kept in Ai's history.
     */
    fun newTopic() {
        aiSession = null
        aiRead = null
        aiResponding = false
        aiFresh = true
    }

    /** The seat acting on [uid]: its controller on the field, its owner anywhere else. */
    fun seatFor(uid: Int): Int {
        val g = shown ?: return bottom
        val card = g.state.cards[uid] ?: return bottom
        return if (g.state.placeOf(uid) is Place.Zone) card.controller else card.owner
    }

    /**
     * Commits [actions] as one group by [seat]. False, and the reason said, when the table refuses. Who made it is
     * written with it ([provenance]); [peek] marks one of Ai's peeks.
     */
    fun act(actions: List<DuelAction>, seat: Int? = bottom, peek: Boolean = false, fx: List<FxTag?> = emptyList()): Boolean {
        val left = leaves(actions)
        val was = game
        val done = commit(actions, seat, peek, fx)
        // A change held for Ai has not been made: it is said as it is.
        if (done && left != null && game !== was) problem = left
        return done
    }

    /**
     * What is said as the person's [actions] leave the Battle Phase with its last attack's battle not applied (B1248): nothing
     * once it is applied, or let go with its cross.
     */
    private fun leaves(actions: List<DuelAction>): String? {
        if (aiWatch.aiActing || opener.autoActing || replayer.replay != null || spectating || insertAfter != null) return null
        if (actions.none { it == DuelAction.EndTurn || it is DuelAction.Phase && it.phase != DuelPhase.BATTLE }) return null
        val g = game?.takeIf { it !== battleLetGo } ?: return null
        val outcome = DuelBattle.pending(g, catalog) ?: return null
        // What it comes to, not the chip's words: those say to do it, and its time is past.
        val what = buildList {
            outcome.damaged?.takeIf { outcome.damage > 0 }?.let { add("${outcome.damage} damage to ${DuelWords.seatName(g.state, it)}") }
            outcome.destroyed.forEach { uid -> g.state.cards[uid]?.let { add("${catalog.nameOf(it)} destroyed") } }
        }
        return "The last attack’s battle was not applied: ${what.joinToString()}. Undo goes back to it."
    }

    private fun commit(actions: List<DuelAction>, seat: Int?, peek: Boolean, fx: List<FxTag?>): Boolean {
        // An Ai vs Ai match on the table is watched, never played into (`docs/phases/C.md` §6).
        if (spectating) { problem = LiveMatch.ON_THE_TABLE; return false }
        // A Shortcut's moves (Phase D §5½) are made on the live table on this device only, tagged: never into a replay or the
        // past, never over the network (refused there in words).
        if (fx.any { it != null }) {
            val why = when {
                replayer.replay != null -> "A replay is open: close it to use a Shortcut"
                insertAfter != null -> "Insert here takes moves made by hand"
                network.role != null -> DuelHost.NO_SHORTCUTS
                else -> null
            }
            if (why != null) { problem = why; return false }
        }
        if (replayer.replay != null) return replayer.insert(actions, seat)
        aiWatch.lateMove(actions)?.let { problem = it; return false }
        // Insert here takes the person's next move only — never a step of Ai's or a combo's play-out (1.0.85).
        insertAfter?.let { at -> if (network.role == null && !playing && !aiWatch.releasing && actions.any { !it.social }) { insertAfter = null; return replayer.insertPast(at, actions, seat) } }
        if (network.role == NetRole.GUEST) return network.ask(actions)
        if (network.role == NetRole.HOST) return network.hostAct(actions, seat ?: bottom)
        val g = game ?: return false
        if (actions.isEmpty()) return false
        // Ai's response triggers (1.0.85): the person's moves, checked against the watches Ai left.
        // Every table move not Ai's own is the person's (1.0.85: moving Ai's cards, logged as its seat, counted too).
        val w = aiWatch.watcher
        // A turn's opening is the incoming seat's own: Ai's draw and phases never wake Ai (1.0.86).
        val person = w?.let { 1 - it }
        val watched = w != null && !aiWatch.aiActing && !(opener.autoActing && seat == w) && actions.any { !it.social }
        if (watched && !aiWatch.releasing) {
            if (aiWatch.held != null) {
                problem = "Your phase change waits on Ai's answer."
                return false
            }
            if (aiWatch.aiAnswering || aiWatch.fired.isNotEmpty()) {
                problem = "Ai may respond — your move waits for it. Don't wait goes on without it."
                return false
            }
            if (actions.any { it is DuelAction.Phase || it is DuelAction.EndTurn }) {
                val live = aiWatch.liveWatches()
                if (live.any { Trigger.PHASE_LEAVE.key in it.on }) {
                    val leaving = DuelTriggers.happenings(
                        g.state, actions.map { DuelEntry(0, 0L, seat, 0, it) }, catalog, w!!, person,
                    ).filter { it.kind == Trigger.PHASE_LEAVE }
                    val hits = DuelTriggers.hits(live, leaving, w)
                    if (hits.isNotEmpty()) {
                        // Checked whole first, so a held change is one the table will take.
                        val check = g.act(actions, seat, now())
                        if (!check.ok) { problem = check.problem; return false }
                        problem = null
                        val spent = aiWatch.fire(hits)
                        aiWatch.held = Held(actions, seat, g.cursor, g, spent, opener.autoActing)
                        return true
                    }
                }
            }
        }
        val r = g.act(
            actions, seat, now(),
            join = opener.autoActing && opener.autoGroup != null && g.entries.getOrNull(g.cursor - 1)?.group == opener.autoGroup,
            by = provenance(peek),
            fx = fx,
        )
        if (!r.ok) {
            problem = r.problem
            return false
        }
        problem = null
        game = r.game
        // Whatever moves the table but Ai's seat is the person's; a word is no move.
        if (!aiWatch.aiActing && !opener.autoActing && actions.any { !it.social }) aiWatch.personMoved(g)
        if (opener.autoActing && opener.autoGroup == null) opener.autoGroup = r.game.entries.getOrNull(r.game.cursor - 1)?.group
        // Something moved: a pending Attach and the verbs beside the last card are done with (1.0.85).
        // An attack armed and never made ends with its phase (1.0.86, the red team).
        if (actions.any { it is DuelAction.Phase || it is DuelAction.EndTurn }) attacking = null
        if (actions.any { !it.social && it !is DuelAction.Counter }) {
            verbStrip = false
            if (actions.none { it is DuelAction.Move && it.to is Place.Under }) attaching = null
        }
        save()
        if (watched) {
            val live = aiWatch.liveWatches()
            if (live.isNotEmpty()) {
                val fresh = r.game.entries.subList(g.cursor, r.game.cursor)
                val seen = DuelTriggers.happenings(g.state, fresh, catalog, w!!, person)
                    .filter { !aiWatch.releasing || it.kind != Trigger.PHASE_LEAVE }
                aiWatch.fire(DuelTriggers.hits(live, seen, w, aiWatch.summonsThisTurn()))
            }
        }
        // The turn passed: the next one opens by itself (1.0.86), after what this move fired. So does turn 1, once the
        // opening roll's winner has chosen (1.0.87).
        if (DuelAction.EndTurn in actions || actions.any { it is DuelAction.GoFirst }) opener.beginTurn()
        return true
    }

    fun act(action: DuelAction, seat: Int? = bottom): Boolean = act(listOf(action), seat)

    /**
     * [verb] on [uid], or on the selection when [uid] is part of it. A verb that puts a card in a zone
     * remembers it for a moment, so the number keys can move it to the zone meant.
     */
    fun verb(uid: Int, verb: DuelVerb, zone: Place.Zone? = null, host: Int? = null, seat: Int? = null, direct: Boolean = false): Boolean {
        val g = shown ?: return false
        // Any verb puts a waiting attack away (1.0.86); an attack verb arms it again below.
        attacking = null
        // A card whose face the person is not shown takes the verbs that need not know it, and any other says the same whatever
        // it is; its default is to point at it. One of their own Deck is theirs to play, but its written effect is not told of. A
        // seat named by whoever asks plays what it sees itself.
        val blind = seat == null && !shows(uid) && (uid !in selection || selection.size < 2)
        val told = blind && verb !in DuelSelection.blindVerbs(g.state, uid)
        if (blind) {
            val own = ownDeck(uid)
            if (verb == DuelVerb.DEFAULT && zone == null && !own) return verb(uid, DuelVerb.TARGET, seat = bottom)
            if (told && (!own || verb == DuelVerb.SHORTCUT)) { problem = DuelVerbs.UNSEEN; return false }
        }
        val actor = seat ?: seatFor(uid)
        // Shortcut (Phase D §5½): the card's written effect, its choices asked in the Shortcut window — never a manual verb.
        if (verb == DuelVerb.SHORTCUT) return shortcutPart.use(uid)
        // Several at once (1.0.90, DuelSelection): one group, one undo; onto a Deck, in an order the person chooses first.
        if (uid in selection && selection.size > 1 && verb != DuelVerb.ATTACK) return picking.verbAll(verb, host)
        // A card that plays itself (§5½ 4): its default gesture uses its Shortcut, asked in the window like any other.
        if (!blind && verb == DuelVerb.DEFAULT && autoPlays() != null && defaultVerb(uid, actor) == DuelVerb.SHORTCUT) return shortcutPart.use(uid)
        val r = DuelVerbs.actions(g.state, actor, uid, verb, catalog, zone, host, direct, over = true)
        if (r.needsHost) {
            attaching = uid
            problem = null
            return false
        }
        if (r.needsTarget) {
            attacking = uid
            attaching = null
            inspected = uid
            verbStrip = false
            problem = null
            return false
        }
        // Why it cannot be done to a card nobody was shown would say what it is.
        r.problem?.let { problem = if (told) DuelVerbs.UNSEEN else it; return false }
        val ok = act(r.actions, actor)
        // A finger's select mode ends with the move it led to (2026-10, the red team): left on, the card just played stayed
        // picked, and the next double-tap ran its verb on that card too.
        if (ok && selecting) clearSelection()
        if (ok) {
            val now = game?.state?.placeOf(uid)
            placed = if (zone == null && now is Place.Zone && g.state.placeOf(uid) !is Place.Zone && now.kind != ZoneKind.FIELD) {
                Placed(uid, if (now.kind == ZoneKind.EMZ) ZoneKind.MONSTER else now.kind, now.seat, now() + PLACED_MS)
            } else null
        }
        return ok
    }

    data class Ordering(val order: List<Int>, val bottom: Boolean, val cursor: Int = 0)

    var selecting by picking::selecting
    var ordering by picking::ordering
    var selCursor by picking::selCursor
    fun clearSelection() = picking.clearSelection()
    fun toggleSelect(uid: Int) = picking.toggleSelect(uid)
    fun rangeSelect(uid: Int) = picking.rangeSelect(uid)
    fun selectFocused(): Boolean = picking.selectFocused()
    fun verbAll(verb: DuelVerb, host: Int? = null): Boolean = picking.verbAll(verb, host)
    fun orderCursor(delta: Int) = picking.orderCursor(delta)
    fun orderMove(delta: Int, from: Int? = null) = picking.orderMove(delta, from)
    fun orderTo(bottom: Boolean) = picking.orderTo(bottom)
    fun commitOrdering(): Boolean = picking.commitOrdering()
    fun orderRandom(): Boolean = picking.orderRandom()
    fun orderShuffle(): Boolean = picking.orderShuffle()

    // ---- The chain by keys (1.0.90, kai: "consider the chain system and how we can use it better with a keyboard") ------

    /** The link (0-based) whose menu Enter opened in the chain well, and the item ↑/↓ have chosen in it. */
    var chainMenu by mutableStateOf<Int?>(null)
    var chainCursor by mutableStateOf(0)
    /** The menu was opened by a finger's hold on the well (2026-10, the red team): it offers Clear the chain too. */
    var chainMenuByHold by mutableStateOf(false)
    /** A link's card waiting for what it targets: the next card clicked, or Enter on the focus, gets an arrow from it. */
    var linkTarget by mutableStateOf<Int?>(null)

    /** Shift Q: the whole chain, newest link first, as one group. */
    fun resolveAll(): Boolean {
        val s = shown?.state ?: return false
        if (s.chain.isEmpty()) { problem = "There is no chain to resolve"; return false }
        chainMenu = null
        // A written link stands (Phase D §5½ 3): By hand (Enter) or By Shortcut (U), on a strip of two.
        if (writtenLink(s)) { shortcutPart.resolveStrip = true; return false }
        return byHandAll()
    }

    /** Shift Q by hand, as it was before Shortcut: the whole chain, newest link first, as one group. */
    fun byHandAll(): Boolean {
        val s = shown?.state ?: return false
        shortcutPart.resolveStrip = false
        if (s.chain.isEmpty()) return false
        return act(DuelVerbs.resolveAll(s, catalog), bottom)
    }

    /** Whether some link of the chain was made by a Shortcut, so it may resolve as written. */
    fun writtenLink(s: DuelState): Boolean {
        val sc = shortcuts() ?: return false
        return (1..s.chain.size).any { sc.written(s, it) }
    }

    /** Chain Link [link] (1-based) negated: it stays and resolves doing nothing; an activated Spell or Trap goes to the GY. */
    fun negate(link: Int): Boolean {
        val s = shown?.state ?: return false
        val r = DuelVerbs.negate(s, bottom, link, catalog)
        r.problem?.let { problem = it; return false }
        chainMenu = null
        return act(r.actions, bottom)
    }

    /** The link's card's arrow to [uid] (Target with it, from the chain well's menu). */
    fun targetFromLink(uid: Int): Boolean {
        val from = linkTarget ?: return false
        linkTarget = null
        if (from == uid) return false
        return act(DuelAction.Target(bottom, from, listOf(uid)), bottom)
    }

    /** Y with no Ai at the table (1.0.90): No response — priority passed while a chain stands or a window waits. */
    fun pass(): Boolean {
        val s = shown?.state ?: return false
        if (s.chain.isEmpty() && s.window == null) { problem = "Nothing to pass on: no chain stands"; return false }
        return act(DuelAction.Answer(bottom, respond = false), bottom)
    }

    /** The waiting attack declared (1.0.86): on [target], or directly when it is null. */
    fun attack(target: Int?): Boolean {
        val a = attacking ?: return false
        attacking = null
        return verb(a, DuelVerb.ATTACK, host = target, direct = target == null).also { if (it) inspected = a }
    }

    /**
     * A number key just after a card was placed: the same placement, in the zone meant instead —
     * undone and done again, so the log keeps one entry.
     */
    fun replace(kind: ZoneKind, index: Int): Boolean {
        // The live table on this device only: never a networked one or a replay, nor under Ai's answer (1.0.85).
        if (network.role != null || replayer.replay != null || aiWatch.waitingOnAi || spectating) return false
        val p = placed?.takeIf { now() < it.until } ?: return false
        val g = game ?: return false
        val last = g.entries.getOrNull(g.cursor - 1) ?: return false
        val group = g.entries.filter { it.group == last.group }.map { it.action }
        // Only the placement itself (Phase C stage 3, the red team): with Ai's move logged since, the number key undid Ai's
        // group and wrote it again under its provenance — the person's key recorded as Ai's move.
        if (last.by?.byAi == true || group.none { it is DuelAction.Move && it.uid == p.uid && it.to is Place.Zone }) return false
        if (kind == ZoneKind.FIELD) g.state.cards[p.uid]?.let { DuelVerbs.fieldZone(it, catalog) }?.let { problem = it; return false }
        val zone = Place.Zone(p.seat, kind, index)
        val moved = group.map { a -> if (a is DuelAction.Move && a.uid == p.uid && a.to is Place.Zone) a.copy(to = zone) else a }
        val undone = g.undo()
        val r = undone.act(moved, last.seat, now(), by = last.by)
        if (!r.ok) { problem = r.problem; return false }
        game = r.game
        placed = p.copy(kind = if (kind == ZoneKind.EMZ) ZoneKind.MONSTER else kind, until = now() + PLACED_MS)
        save()
        return true
    }

    /** The command line's text, run for the seat at the bottom. */
    fun run(text: String): Boolean = runLine(text).ok

    /** A line run for the seat at the bottom, saying what it came to: [DuelLine.runLine]. */
    fun runLine(text: String, quiet: Boolean = false): Ran = line.runLine(text, quiet)

    fun say(text: String) {
        val t = text.trim()
        if (t.isEmpty()) return
        if (act(DuelAction.Chat(bottom, t), bottom)) chat = ""
    }

    fun undo() {
        // The Shortcut window open (§5¾.10): Ctrl Z is Esc there, one choice back; nothing was committed to undo.
        if (shortcutPart.open) { shortcutPart.back(); return }
        if (spectating) { problem = LiveMatch.ON_THE_TABLE; return }
        if (replayer.replay != null) { replayer.step(ReplayUnit.GROUP, -1); return }
        if (network.role != null) { network.askTakeBack(); return }
        // A phase change held for Ai is not on the table yet: undo takes it back first.
        if (aiWatch.held != null) { aiWatch.dropHeld(); opener.autoTurn = null; return }
        // Ai is answering the move just made: taking it back under its answer would leave the answer to nothing.
        if (aiWatch.aiAnswering || aiWatch.fired.isNotEmpty()) { problem = "Ai is answering your move — Don't wait first, then undo."; return }
        val g = game ?: return
        if (!g.canUndo) return
        opener.autoTurn = null
        // Talk stays (1.0.86): a word to Ai or a cue is never what Ctrl Z takes back; the move before it is.
        val next = g.undoMove()
        // Talk moved to before the move taken back: lines picked by number would now be other lines.
        if (next.entries !== g.entries) { logPick = emptyList(); insertAfter = null }
        // Ai's read mark goes back to where the logs part, and its next cue says moves were taken back (1.0.86, the
        // red team: with the talk kept, the cursor came back to the mark and Ai was told "nothing new").
        val was = g.played
        val now = next.played
        var k = 0
        while (k < was.size && k < now.size && was[k] == now[k]) k++
        aiRead?.let { if (k < it) { aiRead = k; aiWatch.aiTookBack = true } }
        game = next
        placed = null
        problem = null
        attacking = null
        // A Shortcut the person made, undone: it is no longer "played by you" (Phase D step 4).
        shortcutPart.settle()
        aiWatch.tablePutBack()
        save()
    }

    fun redo() {
        if (spectating) return
        if (replayer.replay != null) { replayer.step(ReplayUnit.GROUP, 1); return }
        if (network.role != null) return
        if (aiWatch.waitingOnAi) { problem = "Ai is answering your move — Don't wait first."; return }
        val g = game ?: return
        if (!g.canRedo) return
        game = g.redoMove()
        placed = null
        attacking = null
        shortcutPart.settle()
        aiWatch.tablePutBack()
        save()
    }

    /** Sit at the other seat (a hot-seat's turn of the table). */
    /** Ai is playing the other seat (set by the page): the person cannot sit there and see its hand (1.0.85). */
    var aiEngaged = false

    /** The seat Ai plays at this screen's own table, set by the app, or null; asked whether Ai deals a duel for its own seat now. */
    var aiSits: (deals: Boolean) -> Int? = { null }

    /**
     * The person never sits at the seat Ai plays, whichever way the duel came to the table, a new one or one played on, and
     * whenever Ai sat down to it: from there they would look into its hand.
     */
    fun sitsAcross(deals: Boolean = false) {
        if (network.role != null || spectating || aiSits(deals) != bottom) return
        spot.closeSpotlight()
        bottom = 1 - bottom
        strip = null
        attacking = null
    }

    fun swap() {
        if (networked || spectating) return
        val g = game ?: return
        if (g.state.solo) return
        if (aiSits(false)?.let { it != bottom } ?: aiEngaged) { problem = "Ai plays the other seat: sitting there would show you its hand."; return }
        attacking = null
        // What the box shows — an answer about a hand, a line typed — was the other seat's (the red team).
        spot.closeSpotlight()
        bottom = 1 - bottom
        strip = null
    }

    fun openPile(seat: Int, kind: PileKind) {
        if (strip == seat to kind) closeStrip() else {
            strip = seat to kind
            stripRow = 0
        }
    }

    /**
     * Closes the open pile (1.0.78: by its ✕, a press outside it, or a card carried out of it). A Deck
     * looked through leaves "Shuffle Deck" standing by it for a few seconds, as a player shuffles after
     * a search.
     */
    fun closeStrip() {
        val open = strip ?: return
        strip = null
        // A card focused in the pile: the focus goes back to the pile, shut (1.0.87).
        focusPart.pileShut()
        if (open.second == PileKind.DECK) offerShuffle = open.first to now() + SHUFFLE_OFFER_MS
    }

    private var saveJob: Job? = null

    /** The duel as it is to be written, until a write of it has gone well: one that failed is tried again by the next move, and as the app closes. */
    @Volatile
    private var owed: DuelGame? = null

    fun save() {
        val g = game ?: return
        owed = g
        saveJob?.cancel()
        saveJob = scope.launch {
            delay(300)
            write(g)
        }
    }

    /**
     * The duel's unsaved change, taken to be written now, or null when nothing waits: the app is closing, and the
     * caller writes it and waits ([saveNow]; the desk's `flushNow`). One whose write failed waits too.
     */
    fun takeUnsaved(): DuelGame? {
        val g = owed ?: return null
        saveJob?.cancel()
        return g
    }

    /** [g] written now, waited for. Whether it is in its file. */
    suspend fun saveNow(g: DuelGame): Boolean = write(g)

    /** What is on its way to a file of its own and not there yet, by its path: a finished duel's result, a replay kept. */
    @Volatile
    private var sending: Map<String, String> = emptyMap()

    /** [text] written to [path] in its turn, or by the app closing where that has not come ([saveSending]); [then], once it is there. */
    internal fun send(path: String, text: String, then: () -> Unit = {}) {
        sending = sending + (path to text)
        scope.launch {
            io.withLock { store.write(path, text) }
            sent(path, text)
            then()
        }
    }

    private fun sent(path: String, text: String) {
        if (sending[path] == text) sending = sending - path
    }

    /**
     * What is still on its way, written now and waited for: the app is closing, and holds the thread it would have gone by. One
     * that fails holds none of the others back. Whether all of it is there.
     */
    suspend fun saveSending(): Boolean {
        var all = true
        for ((path, text) in sending) {
            try {
                io.withLock { store.write(path, text) }
                sent(path, text)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                all = false
            }
        }
        return all
    }

    /** The duel written now: the window closing. */
    fun flush() {
        if (owed == null) return
        saveJob?.cancel()
        // As it stands once it is its turn: a later one may be in its file by then.
        scope.launch { owed?.let { write(it) } }
    }

    /** The duel in [text] and its record, or null for what is none to this version: one with no name and no move is no duel. */
    private fun leftInPlay(text: String): Pair<DuelGame, DuelRecord>? =
        DuelCodec.decode(text)?.takeIf { it.header.id.isNotBlank() || it.entries.isNotEmpty() }?.let { r -> runCatching { DuelGame.of(r) }.getOrNull()?.let { it to r } }

    /** What the file of the duel in play holds. One that does not read is set aside whole, and is then as none: that is said (B118). */
    private suspend fun onDisk(): OnDisk<Pair<DuelGame, DuelRecord>> {
        val there = store.held(CURRENT, ::leftInPlay)
        if (there != OnDisk.Unread) return there
        // Another program may have put one there since that does read.
        if (!store.setAside(CURRENT) { leftInPlay(it) != null }) return store.held(CURRENT, ::leftInPlay)
        problem = SET_ASIDE
        return OnDisk.None
    }

    /** The file of the duel in play was read or written by this table since the app was opened: it is this one's to write. */
    private var ours = false

    /** The duel this was last said of, as not kept. */
    private var unkept: String? = null

    /** [g] written, unless the file holds a duel that neither reads nor can be set aside, which is left as it is. Whether it was; that it was not is said once a duel. */
    private suspend fun write(g: DuelGame): Boolean =
        io.withLock {
            if (!ours) {
                val there = onDisk()
                if (there == OnDisk.Unread || there == OnDisk.Busy) {
                    notKept(g, if (there == OnDisk.Unread) NOT_KEPT else NOT_KEPT_NOW)
                    return@withLock false
                }
                ours = true
            }
            try {
                store.write(CURRENT, DuelCodec.encode(g.record(parent = replayer.origin?.first, parentAt = replayer.origin?.second)))
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                notKept(g, NOT_WRITTEN)
                return@withLock false
            }
            unkept = null
            if (owed === g) owed = null
            true
        }

    private fun notKept(g: DuelGame, why: String) {
        if (unkept != g.header.id) problem = why
        unkept = g.header.id
    }

    // ---- two players over the network (1.0.77): DuelNet ------------------------------------------------

    enum class NetRole { HOST, GUEST }

    // Read through [network] each time, never bound once: the network is set after the table is made, and changes.
    /** What is shown is two people's: a replay read while a table that was left lies under it is this screen's own. */
    val networked: Boolean get() = network.role != null && !(network.left && replayer.replay != null)
    var role: NetRole? get() = network.role; set(v) { network.role = v }
    var netStatus: String? get() = network.netStatus; set(v) { network.netStatus = v }
    var netCode: String? get() = network.netCode; set(v) { network.netCode = v }
    var peer: String? get() = network.peer; set(v) { network.peer = v }
    var remote: DuelGame? get() = network.remote; set(v) { network.remote = v }
    var remoteLines: List<Line> get() = network.remoteLines; set(v) { network.remoteLines = v }
    var remoteWaiting: Int? get() = network.remoteWaiting; set(v) { network.remoteWaiting = v }
    var takeBackAsked: Int? get() = network.takeBackAsked; set(v) { network.takeBackAsked = v }
    var forceNext: Boolean get() = network.forceNext; set(v) { network.forceNext = v }
    var myWindows: String get() = network.myWindows; set(v) { network.myWindows = v }
    val mySeat: Int get() = network.mySeat
    val waitingFor: Int? get() = network.waitingFor
    fun dragActor(): Int? = network.dragActor()
    fun host(mine: SeatSetup) = network.host(mine)
    fun join(code: String, mine: SeatSetup) = network.join(code, mine)
    /** Respond or Pass to a window at a networked table: to that table, whatever is on show over it (a replay). */
    fun answerWindow(respond: Boolean) {
        val answer = listOf(DuelAction.Answer(network.mySeat, respond))
        when (network.role) {
            NetRole.GUEST -> network.ask(answer)
            NetRole.HOST -> network.hostAct(answer, network.mySeat)
            null -> act(answer, network.mySeat)
        }
    }

    fun answerTakeBack(yes: Boolean) = network.answerTakeBack(yes)
    fun leave() = network.leave()

    // ---- combos and Ai (1.0.76) ----------------------------------------------------------------------

    /** Combos and moves played out a step at a time (1.0.76): a part of its own ([DuelCombos]), forwarded. */
    val combosPart = DuelCombos(this)
    var playing by combosPart::playing
    var stopRequested by combosPart::stopRequested
    var combosOpen by combosPart::combosOpen
    var aiAskedTurn by combosPart::aiAskedTurn
    fun deckOf(seat: Int): String? = combosPart.deckOf(seat)
    suspend fun combos(deckId: String): ComboBook = combosPart.combos(deckId)
    fun combosNow(deckId: String): ComboBook = combosPart.combosNow(deckId)
    suspend fun changeCombos(deckId: String, change: (ComboBook) -> ComboBook): ComboBook? = combosPart.changeCombos(deckId, change)
    suspend fun playOut(steps: List<String>, seat: Int, paceMs: Long, viewer: Int? = seat, guard: Boolean = false, over: Boolean = true): PlayReport =
        combosPart.playOut(steps, seat, paceMs, viewer, guard, over)

    /** What playing a batch out came to: each step's real effect, how many were played, whether any was. */
    data class PlayReport(val text: String, val done: Int, val played: Boolean) {
        override fun toString(): String = text
    }

    // ---- house rulings (1.0.79): DuelRulings, and the turn's tally ---------------------------------------

    val rulings: HouseRulingBook get() = houseRulings.rulings
    fun loadRulings() = houseRulings.loadRulings()
    fun reloadRulings() = houseRulings.reloadRulings()
    fun keepRuling(code: Int?, card: String?, text: String): HouseRuling = houseRulings.keepRuling(code, card, text)
    fun forgetRuling(id: String): Boolean = houseRulings.forgetRuling(id)
    suspend fun rulingsSettled() = houseRulings.settled()

    private var tallyOf: Triple<DuelGame, Int?, Tally>? = null

    /**
     * This turn's counts and locks, for the table shown, as [viewer] may read them (an activation of a card
     * they could not see is "a card"); read off the log, kept until it changes.
     */
    fun tally(viewer: Int? = null): Tally? {
        val g = shown ?: return null
        tallyOf?.let { (of, v, t) -> if (of === g && v == viewer) return t }
        // A guest has no log of its own: the locks it was sent, nothing counted.
        val t = if (network.role == NetRole.GUEST && replayer.replay == null) Tally(g.state.turn, listOf(0, 0), listOf(0, 0), listOf(emptyMap(), emptyMap()), g.state.locks)
        else DuelTally.of(g, catalog, viewer, folds(g))
        tallyOf = Triple(g, viewer, t)
        return t
    }

    private var folds: DuelFolds<Unit>? = null

    /**
     * The tables of [g]'s log, folded once and kept (1.0.86): the tally, Insert here and the lines sent to
     * a guest or read to Ai start from it, never from the deal again. One per duel; a new one for a new header.
     */
    fun folds(g: DuelGame): DuelFolds<Unit> =
        folds?.takeIf { it.header == g.header } ?: DuelFolds.states(g.header).also { folds = it }

    /**
     * The phase moved on, or the turn ended. At a hot-seat the turn player does it; at a networked table
     * the player whose turn it is not asks instead, and the turn player answers (1.0.79).
     */
    fun goPhase(phase: DuelPhase?, end: Boolean = false): Boolean {
        val s = shown?.state ?: return false
        val seat = if (network.role != null) network.mySeat else s.active
        return when {
            !s.solo && seat != s.active -> act(DuelAction.Propose(seat, phase, end), seat)
            end -> act(DuelAction.EndTurn, seat)
            phase != null -> act(DuelAction.Phase(phase), seat)
            else -> false
        }
    }

    /** The turn player's answer to an ask: yes moves the phase on, no says not yet. */
    fun answerProposal(yes: Boolean): Boolean {
        val s = shown?.state ?: return false
        val p = s.proposal ?: return false
        val seat = if (network.role != null) network.mySeat else s.active
        return if (!yes) act(DuelAction.Decline(seat), seat)
        else if (p.end) act(DuelAction.EndTurn, seat) else act(DuelAction.Phase(p.phase ?: s.phase), seat)
    }

    /** Resolves the newest chain link: a Normal Spell or Trap goes to the GY with it, unless [keep] (1.0.79). */
    fun resolveChain(keep: Boolean = false): Boolean {
        val s = shown?.state ?: return false
        if (s.chain.isEmpty()) return false
        return act(DuelVerbs.resolve(s, catalog, keep), bottom)
    }

    /** The pool the catalog was made from, and the catalog: one per pool, so asking again changes nothing (1.0.92). */
    private var indexed: Triple<CardIndex, Any?, DuelCatalog>? = null

    /** The pool the table reads its cards from, once [useIndex] has been given one. */
    val cardIndex: CardIndex? get() = indexed?.first

    /**
     * The duel reads its cards from [index]: the same catalog for the same pool, each card read off it once
     * ([DuelCatalog.cached]) — Ai's every tool call asks, and a new catalog each time made the log read itself again.
     * A card the pool does not hold is read off the written effects' facts (Phase D: the reserved range's samples), so a
     * new set of written effects is a new catalog too: a miss kept from before them would hide their names.
     */
    fun useIndex(index: CardIndex) {
        val base = shortcutPart.written()
        val made = indexed?.takeIf { it.first === index && it.second === base }
            ?: Triple(index, base as Any?, DuelCatalog.cached { code ->
                index.byId(CardId(code))?.let(DuelCardInfo::of) ?: base?.facts?.catalog()?.info(code)
            }).also { indexed = it }
        if (catalog !== made.third) catalog = made.third
    }

    /** What the knowledge setting lets the table show: both seats' eyes, or the bottom seat's alone. */
    fun viewers(prefs: DuelPrefs): Set<Int> = when {
        // The person watching Ai vs Ai is a spectator: both hands face-up, their view alone, never either session's.
        spectating -> setOf(0, 1)
        // A Lounge room watched (docs/LOUNGE.md): what the watcher chose to see of a table they were sent whole.
        network.watching -> network.watchSight
        // At a networked table each player sees through their own seat's eyes, whatever the hot-seat setting.
        networked -> setOf(network.mySeat)
        shown?.state?.solo == true -> setOf(0)
        prefs.knowledge == DuelPrefs.KNOW_SEAT -> setOf(bottom)
        else -> setOf(0, 1)
    }

    companion object {
        /** How long "Shuffle Deck" stands by a deck after it was looked through. */
        const val SHUFFLE_OFFER_MS = 6000L
        const val CURRENT = "current.json"
        private const val NOT_TOLD = "The other player's app is older and does not tell what is in your Deck. It will once it is updated."

        private const val SET_ASIDE = "The duel left in play could not be read, and the table goes on without it. Nothing was deleted: it is kept in backups/unread in the data folder. " +
            "If a newer version wrote it, update Neue and put it back as duel/$CURRENT."
        private const val UNREAD = "The duel left in play cannot be read by this version. The file is left as it is, in duel/$CURRENT. " +
            "A newer version may have written it: update Neue. If it is damaged, put it back from a backup."
        private const val NOT_KEPT = "This duel is not kept: duel/$CURRENT holds one this version cannot read, and is left as it is."
        private const val NOT_KEPT_NOW = "This duel is not kept just now: another program is holding duel/$CURRENT. The next move tries again."
        private const val NOT_WRITTEN = "This duel is not kept just now: duel/$CURRENT could not be written. The next move tries again."
        /** The Spotlight's history (1.0.87): one line made per line of text. */
        const val LINES = "lines.txt"

        /** The practice game last logged from the duel in play. */
        const val LOGGED = "logged.txt"
        const val PLACED_MS = 2500L
        @OptIn(kotlin.time.ExperimentalTime::class)
        fun now(): Long = kotlin.time.Clock.System.now().toEpochMilliseconds()
    }
}

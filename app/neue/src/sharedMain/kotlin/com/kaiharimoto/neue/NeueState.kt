package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.data.KeepTrying
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.haptics.DeskEvent
import com.kaiharimoto.mastertool.core.haptics.DeskFeel
import com.kaiharimoto.mastertool.core.haptics.Haptic
import com.kaiharimoto.mastertool.core.input.DeskTouch
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.layout.Revealed
import com.kaiharimoto.mastertool.core.layout.ScreenOrientation
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardArt
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.motion.ZenPhase
import com.kaiharimoto.mastertool.core.prefs.CardList
import com.kaiharimoto.mastertool.core.prefs.CardLists
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardLikeness
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.mastertool.core.start.StartSteps
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.ai.reader.NoteDrafts
import com.kaiharimoto.neue.ai.reader.SuggestionDrafts
import com.kaiharimoto.neue.start.artPutOff
import com.kaiharimoto.neue.art.ArtCropping
import com.kaiharimoto.neue.art.CustomArt
import com.kaiharimoto.neue.builder.BandCache
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.qr.QrShown
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlinx.coroutines.withContext
import java.io.File

/** The rail's pages, numbered the way the family numbers them. Settings sits below the rail's rule, unnumbered. */
enum class Page(val numeral: Int?, val title: String) {
    // The builder is home and first (1.0.89, kai: "have builder be 1 and decks to 2, default to the builder").
    BUILDER(1, "Builder"),
    DECKS(2, "Decks"),

    /**
     * Siding your decks against their web (1.0.40, kai: "3 should be Siding"): the editor
     * that stood inside Format, a page of its own. Odds and Stats are gone, on kai's word.
     */
    SIDING(3, "Siding"),

    /** The webs of decks (1.0.33): the fields you prepare for. */
    FORMAT(4, "Format"),

    /** Tournament prep (1.0.50): an event, its field, the practice, the drills and the decklist. */
    PREP(5, "Prep"),

    /** Present (1.0.70): deck profiles as slides — made, presented, and recorded. */
    PRESENT(6, "Present"),

    /** Duel (1.0.74): the duel simulator — a table, one seat or two, every card moved by hand. */
    DUEL(7, "Duel"),

    /** Ai World (1.0.97): Ai's own computer — its files, its runs, its reasoning, its boards — watched as it works. */
    WORLD(8, "World"),

    /** Shootout (1.1.2, Phase S): hands judged one at a time, and every card of the deck rated with its range. */
    SHOOTOUT(9, "Shootout"),

    /** Gameplay Mapper (Phase M): the end boards a deck can make, its starters, and the board library they are chosen from. */
    MAPPER(10, "Mapper"),
    SETTINGS(null, "Settings"),
}

enum class Drawer { ISSUES }

/** A toast the shell owns, with at most one action, and *Dismiss* beside it where [onDismiss] is there. */
data class Note(
    val message: String,
    val action: String? = null,
    val id: Long = System.nanoTime(),
    /** How long it stays: six seconds, longer for a note with something to read. */
    val lastsMs: Long = 6000,
    val onDismiss: (() -> Unit)? = null,
    val onAction: () -> Unit = {},
)

/** What is said where the system opened nothing at [file]; on Android its place is the app's own, and no use to anybody. */
internal fun notOpened(file: File, android: Boolean): Note {
    if (android) return Note(if (file.isDirectory) "No Files app on this device would show the data folder." else "Nothing on this device opens ${file.name}")
    val what = if (file.isDirectory) "The folder" else file.name
    return Note("$what could not be opened. It is at ${file.absolutePath}", action = "Copy", lastsMs = 12_000) { Platform.copy(file.absolutePath) }
}

/** A card picked out on the builder: a deck position, or a pool row. */
sealed interface Selection {
    val card: Card

    data class InDeck(override val card: Card, val section: DeckSection, val index: Int) : Selection
    data class InPool(override val card: Card, val row: Int) : Selection
}

/**
 * This card where [deck] has it now, after a drag, an Undo or a sort: its own place while it stands there, else the nearest copy
 * in its section, else the first in another; null where it is gone. Its place kept alone, another card was raised for it, and
 * Delete took that one out (B15).
 */
internal fun Selection.InDeck.followed(deck: Deck): Selection.InDeck? {
    fun mine(id: CardId) = id in card.passcodes
    if (deck[section].getOrNull(index)?.let(::mine) == true) return this
    return (listOf(section) + (DeckSection.entries - section)).firstNotNullOfOrNull { s ->
        val near = if (s == section) index else 0
        deck[s].indices.filter { mine(deck[s][it]) }.minByOrNull { abs(it - near) }?.let { copy(section = s, index = it) }
    }
}

/**
 * A card opened large in the middle of the window (a right-hold): where it was
 * opened from, so what the viewer offers is the menu for that place — a deck
 * position, or a pool row when [section] is null.
 */
data class Viewing(
    val card: Card,
    val section: DeckSection?,
    val index: Int,
    /** Context supplied by the opener, immediately after the printed text in either orientation. */
    val afterText: (@Composable () -> Unit)? = null,
)

/** The search pop-out, open (1.0.19). [listId] is the list it adds to, or null for the deck. */
/**
 * The search pop-out, open. [focus]: whether it takes the keyboard as it opens —
 * a key or the palette asked for it, so typing is next; a finger's tap on the
 * pool's button did not, and a soft keyboard over half the pop-out is not an
 * answer to a tap (touch swarm, rec 10).
 */
data class Studio(val listId: String? = null, val focus: Boolean = true)

/** What the search pop-out was searching when it closed, so reopening it carries on (touch swarm, rec 10). */
data class StudioMemory(
    val query: String,
    val filter: CardFilter,
    val onlyList: Boolean,
)

/**
 * Everything about the window that is not the deck: which page, what is open
 * on top, what the pointer is over, and the desktop's own settings.
 *
 * The deck itself lives in `:ui`'s `DeckBuilderState`, shared with the tablet
 * so the rules cannot drift between the two apps; this is only the shell.
 */
class NeueState(
    private val repository: PreferencesRepository,
    private val scope: CoroutineScope,
    private val desktop: NeueState? = null,
) {
    private var turned by mutableStateOf(Page.BUILDER)

    /** The page on show. What a finger does to a card is said of the builder's cards, and goes with them (B1280). */
    var page: Page
        get() = turned
        set(to) {
            turned = to
            if (to != Page.BUILDER && note?.message == DeskWords.TOUCH_INTRO) note = null
        }
    var phoneCardSize: PhoneCardSize
        get() = if (prefs.phoneOverview) PhoneCardSize.OVERVIEW else
            PhoneCardSize.entries.firstOrNull { it.name == prefs.phoneCardSize } ?: PhoneCardSize.STANDARD
        set(size) {
            if (phoneCardSize != size) update {
                if (size == PhoneCardSize.OVERVIEW) it.copy(phoneOverview = true)
                else it.copy(phoneOverview = false, phoneCardSize = size.name)
            }
        }

    val isPhonePreview: Boolean get() = desktop != null
    var preview by mutableStateOf<PhoneViewport?>(null)
    internal fun phoneState(): NeueState = NeueState(repository, scope, this).also {
        it.touchOverride = true
        it.formOverride = FormFactor.PHONE
        it.form = FormFactor.PHONE
    }
    var companionOpen by mutableStateOf(false)
    var companionLook by mutableStateOf<com.kaiharimoto.neue.theme.NuLook?>(null)
        internal set
    var companionBack: (() -> Boolean)? = null

    fun openCompanion() {
        menu = null
        paletteOpen = false
        companionOpen = true
    }

    private val settings: androidx.compose.runtime.MutableState<NeuePreferences> = desktop?.settings ?: mutableStateOf(NeuePreferences.DEFAULT)
    var prefs by settings
        private set

    var paletteOpen by mutableStateOf(false)

    /**
     * The groups' palettes, opened out under the Groups panel (1.0.24): they stay out
     * while palettes are tried one after another, and fold when a press lands off
     * the panel ([groupsPanel]), on `Esc`, or when the panel goes.
     */
    var groupPalettesOpen by mutableStateOf(false)

    /** Where the Groups panel is, in the window, while it is out: a press outside it folds the palettes. Plain. */
    var groupsPanel: androidx.compose.ui.geometry.Rect? = null
    var helpOpen by mutableStateOf(false)
    var drawer by mutableStateOf<Drawer?>(null)
    var menu by mutableStateOf<MenuSpec?>(null)

    /**
     * Groups' `Share of the deck…` (LAYOUT.md §3): the shares as words standing on `hold` where the More… menu was, until a
     * press outside. Null while shut.
     */
    var sharesAt by mutableStateOf<androidx.compose.ui.geometry.Offset?>(null)

    /**
     * A builder pane the width hid, brought out over the deck as a layer (LAYOUT.md §2) by its word on the deck's row or its
     * key; it goes on Esc, a press outside it, or the same word or key. Never re-fits the deck.
     */
    var poolOut by mutableStateOf(false)
    var columnOut by mutableStateOf(false)

    /** The two views share one Builder column and the same open Ai session. */
    var builderAiGroups by mutableStateOf(false)
        private set

    fun showBuilderAiGroups(show: Boolean) {
        builderAiGroups = show
        if (page == Page.BUILDER && aiDocked && builderPanes?.columnLayer == true) columnOut = true
        if (phoneAiGroups && posture.isTall && prefs.phoneDockStop == PoolStop.PEEK.name) {
            update { it.copy(phoneDockStop = PoolStop.HALF.name) }
        }
    }

    /** The builder's panes as last laid out: the deck's row reads which `Show …` words it offers. Null off the builder. */
    var builderPanes by mutableStateOf<com.kaiharimoto.mastertool.core.layout.PaneBudget.Panes?>(null)

    /** The card opened large, if one is. */
    var viewing by mutableStateOf<Viewing?>(null)

    /**
     * A card shown full screen, turning with the phone (kai, v1.3.6): over everything,
     * the viewer it was opened from waiting under it.
     */
    var showcase by mutableStateOf<Card?>(null)

    /** The showcase stands opaque over everything (faded all the way in): the cards under it need not follow the tilt. */
    var showcaseCovers by mutableStateOf(false)

    /** The frame meter in the window's corner (1.0.92), from the palette; for looking at the app, never stored. */
    var frameMeter by mutableStateOf(false)

    /** The set of groups being renamed (2026-10, `GroupSetRenameDialog`), while it is. */
    var renamingSet by mutableStateOf<String?>(null)

    /** A deck the user asked to delete, waiting on the confirmation dialog. */
    var confirmDelete by mutableStateOf<Pair<String, String>?>(null)

    /** The deck whose versions are shown (Phase G, G.8): its id and name. */
    var versionsOf by mutableStateOf<Pair<String, String>?>(null)

    /**
     * Removing a card's own picture asks first (touch swarm, rec 24): it deletes the
     * imported file, and nothing undoes that. The card, and which of its own it is (k).
     */
    var confirmRemoveArt by mutableStateOf<Pair<Card, Int>?>(null)

    /** The card whose own art is being cropped in, and the picture it came with (1.0.34, `ArtCropDialog`). */
    var cropping by mutableStateOf<ArtCropping?>(null)

    /** The main deck's bands of group blocks, and what keeps an edit from reshuffling them (1.0.37). */
    internal val bandCache = BandCache()

    /** A deck shown as a QR code for a phone or a tablet to scan (1.0.30), while it is. */
    var qr by mutableStateOf<QrShown?>(null)

    /** The card under the pointer, which the inspector shows. Hover is the desktop's cheapest question. */
    /** The window's haptics (touch swarm, rec 13): set by the window, nothing on the desk. */
    var feel: (Haptic) -> Unit = {}

    /** Whether the gesture being acted on is a finger's or a pen's: the only hands the tablet answers with a buzz or a ring. */
    var fingerActing = false
        private set

    /** Runs [block] as [finger]'s gesture: what it adds, drops or removes is felt and ringed only for a finger. */
    fun <T> actingBy(finger: Boolean, block: () -> T): T {
        val was = fingerActing
        fingerActing = finger
        try {
            return block()
        } finally {
            fingerActing = was
        }
    }

    /** Plays [event] for a finger's gesture; "no buzz" always means "not in the deck" (DeskFeel). */
    fun felt(event: DeskEvent?) {
        if (fingerActing && event != null) DeskFeel.of(event)?.let(feel)
    }

    /** The art library is on and waiting for a network that costs nothing (touch swarm, rec 27). */
    var waitingForWifi by mutableStateOf(false)

    var hovered by mutableStateOf<Card?>(null)

    /** The card clicked, which the inspector falls back to and `Delete` acts on. */
    var selection by mutableStateOf<Selection?>(null)

    /** How wide the main deck's cards are drawn: the pool draws its own that size by default. */
    var deckCardWidth by mutableStateOf(androidx.compose.ui.unit.Dp.Unspecified)

    /** How many cards a row of the pool holds as it is drawn now: the arrow keys' row. Plain. */
    var poolColumns: Int = 1

    /** The highlighted pool row, walked by ↑ and ↓. */
    var poolCursor by mutableStateOf(0)

    var searchFocused by mutableStateOf(false)

    /** Bumped to ask the pool's search field for focus. */
    var focusSearchTick by mutableStateOf(0)

    /**
     * Full screen, with the title bar, the builder's header and its footer
     * folded away until the pointer reaches for them. For the session only:
     * a window that opened full screen by surprise would be a worse surprise.
     */
    var immersive by mutableStateOf(false)

    /** How far into zen the builder is (immersive mode only): `ZenClock` decides, any input wakes it. */
    var zen by mutableStateOf(ZenPhase.AWAKE)

    /** Which folded bars the pointer has brought out (`EdgeReveal`). */
    var revealed by mutableStateOf(Revealed.NONE)

    /**
     * The index rail held out by a click on the logo (1.0.89, kai: "when you click the program logo it should open the
     * side bar"): out until a page is chosen, the logo is clicked again, or a press lands outside it.
     */
    var railHeld by mutableStateOf(false)

    /** Where the Export button is, in the window, so the keyboard opens its menu there too. Plain. */
    var exportAnchor: androidx.compose.ui.geometry.Offset = androidx.compose.ui.geometry.Offset(640f, 48f)

    /**
     * The setup offered on opening (1.0.69): the steps still to show, over the whole window, while there
     * are any. Esc and Back are "later": the steps stay undone, and Settings can show them again.
     */
    var startSteps by mutableStateOf<List<StartStep>>(emptyList())
    val starting: Boolean get() = startSteps.isNotEmpty()

    /** The setup put away for now: this version counts as seen, the steps not done, and nothing fetched that was not agreed to. */
    fun startLater() {
        startEnded()
        update { it.artPutOff().let { p -> p.copy(start = p.start.copy(seen = StartSteps.seen(p.start.seen, Platform.version))) } }
    }

    /**
     * A drawer asked for from inside the setup (1.1.8: "Check against a past list" opens Legality), opened once the
     * setup is put away — never under it, where Esc would close it unseen.
     */
    var afterStart: Drawer? = null

    /** The setup is over, finished or put away: what was asked for from inside it opens on the builder. */
    fun startEnded() {
        startSteps = emptyList()
        afterStart?.let {
            afterStart = null
            page = Page.BUILDER
            drawer = it
        }
    }

    /** The reader's guide open over the window, on this deck's book (1.0.67); Esc and Back close it. */
    var reading by mutableStateOf<String?>(null)

    /** The notes begun in each deck's guide, so leaving it loses none half written. */
    internal val noteDrafts = mutableMapOf<String, NoteDrafts>()

    /** The same of the words for suggestions. */
    internal val suggestionDrafts = mutableMapOf<String, SuggestionDrafts>()

    /** An inline reference takes one Back before the guide or its editing mode closes. */
    var guideBack: (() -> Boolean)? = null

    /** Editor Suggestions on the open reader's guide (2026-12-08): Back leaves the mode before it closes the reader. */
    var suggesting by mutableStateOf(false)

    /**
     * A suggestion the reader's outline brings into view once, by id (the studio's shot of a move far down the outline; a
     * jump to one later). The reader takes it and clears it; nothing is stored.
     */
    var suggestionShown by mutableStateOf<String?>(null)

    /** A line at the bottom right that is the app's rather than the deck's: "Saved", "Copied". */
    var note by mutableStateOf<Note?>(null)

    /** [of]'s action pressed: it goes first, so that what the action has to say stands in its place. */
    fun answer(of: Note) {
        note = null
        of.onAction()
    }

    /** [of] put away by the person. */
    fun dismiss(of: Note) {
        note = null
        of.onDismiss?.invoke()
    }

    /**
     * The search pop-out (1.0.19), when it is open: the window given over to
     * finding cards, adding to the deck or to a list.
     */
    var studio by mutableStateOf<Studio?>(null)

    /** Ai's panel on a phone: a sheet over the page, closed by Back like any other (1.0.43). */
    val aiSheet: Boolean get() = phone && prefs.ai.enabled && prefs.ai.panelOpen && !aiSetup && !phoneAiGroups

    /** On a phone, edit groups beside the actual deck so a tap can assign or remove a card. */
    val phoneAiGroups: Boolean get() = phone && page == Page.BUILDER && prefs.ai.enabled && prefs.ai.panelOpen && !aiSetup && builderAiGroups

    /**
     * Ai's first setup (1.0.45, kai: "it should take over the entire program's UI and focus
     * on it"): the whole window, while Ai is asked for and has no connection yet. Derived,
     * not kept — the first connection made ends it, and Ai docks beside the page.
     */
    val aiSetup: Boolean get() = prefs.ai.enabled && prefs.ai.panelOpen && prefs.ai.connection == null

    /**
     * Ai's panel down the right of the page (desk and tablet). On the builder it stands in
     * the inspector's place rather than beside it (1.0.45, kai: "it should replace the
     * sidebar inspector for UI space economy"): open, the inspector goes; closed, it is back.
     * Immersive mode too (1.0.46, kai: "Ai panel doesn't work in immersive mode"): it docks
     * there the same way, and zen waits while it is open.
     */
    val aiDocked: Boolean get() = prefs.ai.enabled && prefs.ai.panelOpen && !phone && !aiSetup

    /** A tucked-away Builder layer still remembers which panel it contains. Its launcher should say Open. */
    val aiPanelVisible: Boolean get() = prefs.ai.enabled && prefs.ai.panelOpen &&
        !(page == Page.BUILDER && aiDocked && builderPanes?.columnLayer == true && !columnOut)

    val overlayOpen: Boolean
        get() = aiSheet || aiSetup || starting || reading != null || showcase != null || paletteOpen || helpOpen || drawer != null || menu != null || viewing != null || confirmDelete != null || confirmRemoveArt != null || cropping != null || qr != null || studio != null

    /**
     * A touch screen first (Neue on a tablet): no hover to bring the rail out or
     * to read a card by, so the rail stays out and the inspector follows the
     * selection. A mouse plugged into the tablet still works as a mouse.
     */
    val touchFirst: Boolean get() = touchOverride ?: (Platform.os == DesktopOs.ANDROID)

    /** The studio's way to draw a tablet's touch idioms on the desk (`--touch=true`); null reads the platform. */
    var touchOverride by mutableStateOf<Boolean?>(null)

    /**
     * What the app is running on (the phone, v1.3.5): read off the window in physical dp
     * by `NeueWindowContent`. The desk is always [FormFactor.DESK].
     */
    var form by mutableStateOf(FormFactor.DESK)

    /** The studio's way to draw a phone on the desk (`--form=phone`); null reads the window. */
    var formOverride: FormFactor? = null

    /** The studio's way to show a part of Settings below its first screen (`--settings-scroll=N` pixels, a negative N from
     *  the end); null in the app. */
    var studioSettingsScroll: Int? = null

    /** Set while Settings has a search or topic to return to. Cleared when the page leaves composition. */
    var settingsBack: (() -> Unit)? = null

    /** Which way round the window is: on a phone, which builder is drawn. */
    var posture by mutableStateOf(Posture.WIDE)

    /** A phone: the tab bar, the slim bar and its overflow, the docked pool, no inspector. */
    val phone: Boolean get() = form == FormFactor.PHONE

    /** The deck's row width on a phone (`DeckFitter.phoneColumns`), set by the deck as it fits; null elsewhere. */
    var phoneColumns by mutableStateOf<Int?>(null)

    /** Which way the screen may turn, the stored choice or the device's default. */
    val orientation: ScreenOrientation
        get() = ScreenOrientation.resolve(prefs.orientation, form)

    /** The one-tap toggle: Portrait → Landscape → Auto (kai, v1.3.5). */
    fun rotate() {
        val next = orientation.next()
        update { it.copy(orientation = next.key) }
        note = Note("Screen: ${next.label}")
    }

    private var viewJob: Job? = null

    /**
     * On a phone a tap opens the card large (v1.3.5) — once the double-tap window has
     * passed, so a double-tap adds or removes and never opens the viewer under itself.
     */
    fun viewSoon(v: Viewing) {
        viewJob?.cancel()
        // A finger of a two- or three-finger tap schedules this right after the tap is
        // classified: skipped now, by the clock of the tap itself (1.0.32). Checked only
        // when the timer fired, a busy phone's late timer let the second finger's tap
        // outlive the mark and open the card after the undo.
        val sinceFingersNow = System.nanoTime() / 1_000_000 - fingersAt
        if (sinceFingersNow < DeskTouch.PHONE_VIEW_MS) {
            trace("skip ${v.card.id.value}@${v.index}, fingers ${sinceFingersNow}ms ago")
            viewJob = null
            return
        }
        trace("soon ${v.card.id.value}@${v.index}")
        viewJob = scope.launch {
            delay(DeskTouch.PHONE_VIEW_MS)
            // A two- or three-finger tap is undo or redo, and each finger is also a card's tap:
            // none of them opens the card.
            val sinceFingers = System.nanoTime() / 1_000_000 - fingersAt
            if (sinceFingers < DeskTouch.PHONE_VIEW_MS * 2) {
                trace("skip, fingers ${sinceFingers}ms ago")
                return@launch
            }
            trace("open ${v.card.id.value}@${v.index}")
            if (menu == null && studio == null) {
                viewing = v
                softOpened = v
                softOpenedAt = System.nanoTime() / 1_000_000
            }
        }
    }

    /** Whether [v] is the viewer a finger's tap opened by its timer, still unanswered (1.1.18, `LateTap`). Plain. */
    fun softlyOpened(v: Viewing): Boolean = softOpened === v

    /** How many double-tap windows after the viewer opened a late second tap still closes it. */
    private val LATE_SECOND_TAP = 4

    /** The viewer this timer opened, and when: a double-tap's second tap arriving late closes it (1.0.32). Plain. */
    private var softOpened: Viewing? = null
    private var softOpenedAt = 0L

    /**
     * The last few things the phone's tap-to-open did, for the emulator's walk to report
     * when it finds the viewer where it should not be. Plain, bounded.
     */
    var viewTrace: List<String> = emptyList()
        private set

    /** What opens a file or a folder for [show]: the system's. */
    internal var opens: suspend (File) -> Boolean = Platform::opens

    /**
     * [file], or a folder, opened by the system; where it opens nothing, that is said with its place, to be copied: it is the only
     * way a person has to some of them, and a press did nothing and said nothing (B1191).
     */
    fun show(file: File) {
        scope.launch(Dispatchers.Main) {
            if (!opens(file)) note = notOpened(file, Platform.os == DesktopOs.ANDROID)
        }
    }

    /** A card's gesture, as the actions saw it, into [viewTrace]. */
    fun noteAction(line: String) = trace(line)

    private fun trace(line: String) {
        viewTrace = (viewTrace + "${System.nanoTime() / 1_000_000 % 100_000} $line").takeLast(12)
    }

    /** When more than one finger was last down in the window, in ms of `System.nanoTime`. Plain. */
    var fingersAt = 0L

    /**
     * Whether more than one finger was down a moment ago: a two- or three-finger tap is undo or redo, and none of its
     * fingers is a card's tap or hold (H.7: a busy phone delivered the second finger's lift late, it read as a hold, and the
     * hold opened the card the tap path already refused to).
     */
    fun manyFingers(): Boolean = System.nanoTime() / 1_000_000 - fingersAt < DeskTouch.PHONE_VIEW_MS * 2

    /**
     * A double-tap (or any other gesture) arrived: the tap before it opens nothing.
     * [secondTap] is a double-tap's add or remove: on a phone busy enough to hand it
     * over after the timer has already opened the viewer (the emulator's walk, 1.0.32,
     * a second tap 180 ms after the first by its own clock but 550 ms later by the
     * main thread's), it closes the viewer the timer just opened.
     */
    fun cancelViewSoon(secondTap: Boolean = false) {
        if (viewJob?.isActive == true) trace("cancel")
        viewJob?.cancel()
        viewJob = null
        val opened = softOpened
        softOpened = null
        // The second tap is a double-tap by its own events' clock, so the viewer its first tap's timer opened is
        // closed however late a busy phone delivers it (1.1.15: the CI phone's second tap came 590 ms after the
        // open). Bounded all the same, so a tap long after is never taken for one.
        if (secondTap && opened != null && viewing === opened &&
            System.nanoTime() / 1_000_000 - softOpenedAt < DeskTouch.PHONE_VIEW_MS * LATE_SECOND_TAP
        ) {
            trace("close, a second tap")
            viewing = null
        }
    }

    /** The index rail stays out: pinned, or on a touch screen, where nothing can reach for it. */
    val railPinned: Boolean get() = prefs.railPinned || touchFirst

    /** Whether it stands there now: immersive mode puts even a pinned one away, to come out over the page. */
    val indexStands: Boolean get() = railPinned && !immersive

    /** What the inspector is showing: the hover, else the selection. */
    val inspected: Card? get() = hovered ?: selection?.card

    /** Whether the stored settings are being read, and what was changed meanwhile: done again over them once they are there (B573). */
    private var fetching = false
    private val early = mutableListOf<(NeuePreferences) -> NeuePreferences>()

    /** They are read once, off the window's thread, which waits on [flush] as the app closes: whoever writes makes the changes to these. */
    private var stored: Deferred<NeuePreferences>? = null

    /** What a close writes before they are read. The app may go on after it, as a tablet's does. */
    private var leaving: Job? = null

    /** Whether the stored settings have been read: what the builder waits on to know which deck to open. */
    private val loadedSettings: androidx.compose.runtime.MutableState<Boolean> = desktop?.loadedSettings ?: mutableStateOf(false)
    var ready by loadedSettings
        private set
    private var saveJob: Job? = null
    private val flushScope = Background.scope("the preferences")

    fun start() {
        if (ready || fetching) return
        fetching = true
        val reading = flushScope.async { repository.loadNeue() }
        stored = reading
        scope.launch {
            // Whatever the person changed while the database was opening is changed in what it holds; all else is as it was kept.
            val kept = reading.await()
            // An older write lands first, never over the next.
            do {
                val last = leaving
                last?.join()
            } while (leaving !== last)
            written = kept
            prefs = early.fold(kept) { now, change -> change(now).sanitised() }
            fetching = false
            ready = true
            if (early.isNotEmpty()) save(debounce = false)
            early.clear()
        }
    }

    fun update(debounce: Boolean = false, persist: Boolean = true, transform: (NeuePreferences) -> NeuePreferences) {
        if (desktop != null) {
            desktop.update(debounce, persist, transform)
            return
        }
        val wasOpen = prefs.ai.enabled && prefs.ai.panelOpen
        prefs = transform(prefs).sanitised()
        if (wasOpen && (!prefs.ai.panelOpen || !prefs.ai.enabled)) {
            builderAiGroups = false
            columnOut = false
        }
        // Not read yet, these are a new app's: written now they would stand in place of everything the person has set (B573).
        if (fetching) {
            early += transform
            return
        }
        // A pinch in flight re-fits the deck on every event, and is written once, on release (rec 21).
        if (persist) save(debounce)
    }

    /** The settings as the disk has them: at first a new app's, which nobody asked to be kept. */
    @Volatile private var written = prefs

    private suspend fun write(last: NeuePreferences) {
        repository.saveNeue(last)
        written = last
    }

    private fun save(debounce: Boolean) {
        saveJob?.cancel()
        saveJob = scope.launch {
            if (debounce) delay(400)
            KeepTrying.written("settings") { write(prefs) }
        }
    }

    /** What waits to be written, or was refused by the disk, written now; it throws where it is refused still. */
    suspend fun kept() {
        if (saveJob?.isActive != true) return
        // Changed meanwhile, it is written again: this one may have landed on the newer.
        do {
            val last = prefs
            write(last)
        } while (prefs !== last)
    }

    /**
     * The last write before the window closes is the one the user quit to keep; that write, for whoever waits on it. Nothing where
     * nothing was changed: closed before the stored settings are read, what stands here is a new app's (B573).
     */
    fun flush(): Job? {
        val reading = stored
        if (fetching && reading != null) {
            if (early.isEmpty()) return null
            val changes = early.toList()
            val before = leaving
            return flushScope.launch {
                before?.join()
                repository.saveNeue(changes.fold(reading.await()) { now, change -> change(now).sanitised() })
            }.also { leaving = it }
        }
        val last = prefs
        if (last === written) return null
        return flushScope.launch { write(last) }
    }

    /** Card [card]'s artwork, [by] along from the one showing, wrapping; its own art is stored as no choice. */
    fun stepArt(card: Card, by: Int) = update { p ->
        val all = artChoices(card)
        val at = all.indexOf(p.arts[card.id.value] ?: card.id.value).coerceAtLeast(0)
        val next = all[((at + by) % all.size + all.size) % all.size]
        p.copy(arts = if (next == card.id.value) p.arts - card.id.value else p.arts + (card.id.value to next))
    }

    /** Draws [card] with artwork [choice] from now on: a passcode, or `-k` for its k-th own picture. */
    fun chooseArt(card: Card, choice: Int) = update { p ->
        p.copy(arts = if (choice == card.id.value) p.arts - card.id.value else p.arts + (card.id.value to choice))
    }

    /** The pictures the person added to cards (1.0.18). Set by the window. */
    var customArt: CustomArt? = null

    /** Every artwork [card] can be drawn with: the pool's, then its own pictures. */
    fun artChoices(card: Card): List<Int> = customArt?.choices(card) ?: CardArt.arts(card).map { it.value }

    /** Light to Dark and back; from Material, to Light (the bar's word reads Light while Material is dark-ish). */
    fun toggleTheme() = update {
        if (it.look != null) it.copy(look = null, theme = NeueTheme.PAPER)
        else it.copy(theme = if (it.theme == NeueTheme.PAPER) NeueTheme.INK else NeueTheme.PAPER)
    }

    /** A keyboard is attached to the tablet (set by the activity); the desk always has one. */
    var hardwareKeyboard by mutableStateOf(false)

    /** The search pop-out's last search, kept while it is closed. */
    var studioMemory by mutableStateOf<StudioMemory?>(null)

    /** The Decks page's cover picker, here rather than in the page so Back can close it (touch swarm, rec 2). */
    var coverPicking by mutableStateOf<StoredDeck?>(null)

    /** Whether [dismissTop] has something to close. */
    val hasTop: Boolean
        get() = aiSheet || aiSetup || starting || reading != null || showcase != null || menu != null || viewing != null || paletteOpen || confirmDelete != null || confirmRemoveArt != null || cropping != null || qr != null || helpOpen || drawer != null || studio != null

    /** Closes the top-most thing. Returns false when nothing was open, so Esc can fall through. */
    fun dismissTop(beforeAiPanel: (() -> Unit)? = null): Boolean = when {
        showcase != null -> { showcase = null; true }
        cropping != null -> { cropping = null; true }
        menu != null -> { menu = null; true }
        viewing != null -> { viewing = null; true }
        paletteOpen -> { paletteOpen = false; true }
        confirmDelete != null -> { confirmDelete = null; true }
        confirmRemoveArt != null -> { confirmRemoveArt = null; true }
        qr != null -> { qr = null; true }
        helpOpen -> { helpOpen = false; true }
        drawer != null -> { drawer = null; true }
        studio != null -> { studio = null; true }
        reading != null && guideBack?.invoke() == true -> true
        reading != null && suggesting -> { suggesting = false; true }
        reading != null -> { reading = null; true }
        starting -> { startLater(); true }
        phoneAiGroups -> { showBuilderAiGroups(false); true }
        beforeAiPanel != null -> { beforeAiPanel(); true }
        aiSheet || aiSetup -> { update { it.copy(ai = it.ai.copy(panelOpen = false)) }; true }
        else -> false
    }

    // ---- lists of cards kept for consideration (1.0.19) ----------------------

    /**
     * "Like this" (Phase G, G.7): the cards most like a card or a group, shown in the pool by its `onlyIds` in the list's
     * place until put away. Never saved: a search, not a list.
     */
    var likeness by mutableStateOf<Likeness?>(null)

    data class Likeness(val label: String, val ids: List<Int>)

    /**
     * The cards of [state]'s pool most like [targets], read off the frame thread and shown in the pool: only those the rules
     * in force let into the deck, under the Genesys points left (the points of [freed], a copy being replaced, come back),
     * none already at its limit.
     */
    fun showLike(state: DeckBuilderState, targets: List<Card>, label: String, freed: Card? = null) {
        if (targets.isEmpty()) return
        val index = state.index
        val deck = state.deck
        val rules = state.rulesInForce
        val today = state.today
        scope.launch {
            val ids = withContext(Dispatchers.Default) {
                val held = (deck.main + deck.extra + deck.side).groupingBy { CardIdentity.canonical(it, index::byId) }.eachCount()
                val left = rules.points(deck, index::byId)?.let { it.cap - it.points + (freed?.genesysPoints ?: 0) }
                CardLikeness.similar(targets, index.cards, CardLikeness.Room(rules, today, left, held), limit = LIKE_LIMIT).map { it.card.id.value }
            }
            likeness = Likeness(label, ids)
            if (ids.isEmpty()) note = Note("Nothing like it that the rules in force let in")
        }
    }

    fun list(id: String?): CardList? = id?.let { wanted -> prefs.cardLists.firstOrNull { it.id == wanted } }

    /** The list a card goes onto: the one last used, else the one showing, else the first. */
    val activeList: CardList? get() = list(prefs.activeList) ?: list(prefs.poolList) ?: prefs.cardLists.firstOrNull()

    /** A new, empty list, made the active one; its id. */
    fun newList(name: String? = null): String {
        val id = CardLists.newId(prefs.cardLists)
        update { p -> p.copy(cardLists = p.cardLists + CardList(id, name ?: CardLists.newName(p.cardLists)), activeList = id) }
        return id
    }

    fun renameList(id: String, name: String) = update { p ->
        p.copy(cardLists = p.cardLists.map { if (it.id == id) it.copy(name = name.ifBlank { it.name }) else it })
    }

    fun deleteList(id: String) = update { p ->
        p.copy(
            cardLists = p.cardLists.filterNot { it.id == id },
            poolList = p.poolList?.takeIf { it != id },
            activeList = p.activeList?.takeIf { it != id },
        )
    }

    /** [card] onto list [id] — a new one when null — or off it; the list becomes the active one. */
    fun toggleOnList(card: Card, id: String? = activeList?.id) {
        val listId = id ?: newList()
        val before = list(listId) ?: return
        val on = card.id.value in before.ids
        update { p -> p.copy(cardLists = CardLists.replace(p.cardLists, CardLists.toggle(before, card.id.value)), activeList = listId) }
        note = Note(if (on) "Took ${card.name} off ${before.name}" else "Put ${card.name} on ${before.name}")
    }

    /** The pool showing list [id], or every card when null. */
    fun showList(id: String?) {
        likeness = null
        update { it.copy(poolList = id, activeList = id ?: it.activeList) }
    }

    fun go(to: Page) {
        dismissTop()
        page = to
        railHeld = false
    }

    fun focusSearch() {
        bringPool()
        focusSearchTick++
    }

    /** Whether the pool is out of sight: hidden, made a layer by the width and not out, or another page's behind (B575). */
    val poolAway: Boolean get() = page != Page.BUILDER || (!phone && (!prefs.poolVisible || (builderPanes?.poolLayer == true && !poolOut)))

    /**
     * The builder with its pool in sight, for what is asked of it: shown, and out over the deck where the width makes it a layer
     * (B575). Where it stands beside the deck the page takes the second back.
     */
    fun bringPool() {
        page = Page.BUILDER
        if (!prefs.poolVisible) update { it.copy(poolVisible = true) }
        poolOut = !phone
    }
}

/** Cards "Like this" shows at most (Phase G, G.7). */
const val LIKE_LIMIT = 30

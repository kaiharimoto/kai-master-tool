package com.kaiharimoto.mastertool.ui.deckbuilder

import com.kaiharimoto.mastertool.core.data.KeepTrying
import com.kaiharimoto.mastertool.core.deck.BanSource
import com.kaiharimoto.mastertool.core.deck.CardFailures
import com.kaiharimoto.mastertool.core.deck.CardMarks
import com.kaiharimoto.mastertool.core.deck.DeckRules
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.data.PoolCheck
import com.kaiharimoto.mastertool.core.data.PoolProgress
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.data.SyncResult
import com.kaiharimoto.mastertool.core.deck.DeckEdit
import com.kaiharimoto.mastertool.core.deck.DeckEditor
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckHistory
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.GroupSets
import com.kaiharimoto.mastertool.core.deck.DeckLenses
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.LensKeying
import com.kaiharimoto.mastertool.core.deck.DeckSorter
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.deck.DeckStatistics
import com.kaiharimoto.mastertool.core.deck.DeckValidation
import com.kaiharimoto.mastertool.core.deck.DeckValidator
import com.kaiharimoto.mastertool.core.deck.GroupDraft
import com.kaiharimoto.mastertool.core.deck.GroupDrafts
import com.kaiharimoto.mastertool.core.deck.GroupPresets
import com.kaiharimoto.mastertool.core.deck.RejectionReason
import com.kaiharimoto.mastertool.core.deck.SortMode
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.GoalOdds
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.hand.HandGoals
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.core.web.WebCodec
import com.kaiharimoto.mastertool.core.ydk.DeckCodes
import com.kaiharimoto.mastertool.core.ydk.DeckFile
import com.kaiharimoto.mastertool.core.ydk.DeckRead
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.ydk.YdkParseResult
import com.kaiharimoto.mastertool.core.ydk.Zlib
import com.kaiharimoto.mastertool.ui.AppDependencies
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.random.Random
import kotlinx.serialization.json.JsonObject

/** The group a draft's selection is drawn as, before it has been saved. */
internal const val DRAFT_GROUP_ID = "__draft"

/** A transient message shown in the snackbar, optionally with an undo action. */
data class Toast(
    val message: String,
    val undo: (() -> Unit)? = null,
    val id: Long = 0,
)

/**
 * Identifies one edit so its snackbar can only undo *that* edit.
 *
 * A snackbar outlives the action that raised it. Without this, removing a card,
 * adding three more and then pressing the still-visible "Undo" would undo the
 * last add — the stack has no idea which button the user thought they pressed.
 */
data class UndoToken(val serial: Long)

/**
 * State holder for the deck builder.
 *
 * A plain remembered holder rather than a ViewModel: the Android activity keeps
 * its own instance across a configuration change (`configChanges` in the
 * manifest lists orientation), so a rotation does not recreate it and there is
 * nothing here that needs to survive one. One fewer dependency whose API can
 * drift.
 */
class DeckBuilderState(
    private val deps: AppDependencies,
    private val scope: CoroutineScope,
) {
    private var indexState by mutableStateOf(CardIndex.EMPTY)

    var index: CardIndex
        get() = indexState
        private set(value) {
            indexState = value
            // A pool read later can name printings the groups could not resolve before.
            groupsState = groupsState.projectedOnto(deckIds(deckState), ::canonicalOf)
        }

    var query by mutableStateOf("")
        private set

    var filter by mutableStateOf(CardFilter.NONE)
        private set

    var results by mutableStateOf<List<Card>>(emptyList())
        private set

    /** How many cards matched in total, which is usually more than were drawn. */
    var matchCount by mutableStateOf(0)
        private set

    /** How many of [matchCount] were found by their text rather than their name. */
    var effectMatchCount by mutableStateOf(0)
        private set

    /**
     * Whether a query also reads the text printed under the name.
     *
     * Lives here rather than on the layout state because it changes what
     * [results] *is*, and every text hit ranks below every name hit — so
     * turning it on appends and turning it off truncates, and neither reorders
     * anything above the cut. Persisted by the toolbar, the way the format is.
     */
    var searchEffects by mutableStateOf(true)
        private set

    private var deckState by mutableStateOf(Deck.EMPTY)

    var deck: Deck
        get() = deckState
        private set(value) {
            deckState = value
            groupsState = groupsState.projectedOnto(deckIds(value), ::canonicalOf)
        }

    var deckName by mutableStateOf(UNTITLED)
        private set

    var deckId by mutableStateOf<String?>(null)
        private set

    var isSyncing by mutableStateOf(false)
        private set

    var syncMessage by mutableStateOf<String?>(null)
        private set

    /** How far an update of the pool has got, while one runs: for the progress bars in the title bar and Settings. */
    var poolProgress by mutableStateOf<PoolProgress?>(null)
        private set

    /** What the last check found — asked by hand in Settings, or implied by an update this session. Null until then. */
    var poolCheck by mutableStateOf<PoolCheck?>(null)
        private set

    var checkingPool by mutableStateOf(false)
        private set

    /**
     * The inspector opens onto a list, not a card.
     *
     * Opening a card from the search results and then flipping through the rest
     * of them is how you compare candidates for a slot; opening one card and
     * having to close it to see the next is how you stop bothering.
     */
    var inspection by mutableStateOf<Inspection?>(null)

    /**
     * The deck's functional breakdown — fully manual, drawn by the user.
     *
     * Travels with the deck: stored under its own key in the ydkx extended
     * payload, so a deck organised into groups opens organised, and a plain
     * `.ydk` round-trips without gaining a payload it never had.
     */
    private var groupsState by mutableStateOf(DeckGroups.EMPTY)

    /**
     * Always spread over every printing the deck holds ([DeckGroups.projectedOnto]): a card is assigned by its own
     * passcode and the deck may hold an alternate one, and every reader looks a cell up by the passcode it holds.
     */
    var groups: DeckGroups
        get() = groupsState
        private set(value) {
            groupsState = value.projectedOnto(deckIds(deckState), ::canonicalOf)
        }

    private fun deckIds(deck: Deck): List<CardId> = deck.main + deck.extra + deck.side

    private fun canonicalOf(id: CardId): CardId = CardIdentity.canonical(id, indexState::byId)

    /**
     * The deck's sets of groups (kai, 2026-10): other ways of breaking it into groups, one in
     * use at a time. The one in use is [groups]; switching keeps it in its set and puts the
     * chosen set's groups here. Undone like any change to the groups, and saved with the deck.
     */
    var groupSets by mutableStateOf(GroupSets.PLAIN)
        private set

    /**
     * Which lens the main deck is being read through.
     *
     * [Lens.DECK] is the quiet position — the plain mosaic. The other three are
     * partitions of the same grid, and the deck never moves between them: what
     * changes is which cards are drawn as one block, and in what colour.
     */
    var lens by mutableStateOf(Lens.DECK)
        private set

    /**
     * The key being looked at alone, if any.
     *
     * Tapping a key in the bar covers everything that is not in it. It answers
     * "where are my handtraps" in one gesture and without editing anything —
     * which is the question the breakdown exists for.
     */
    var isolatedKey by mutableStateOf<String?>(null)
        private set

    fun useLens(value: Lens) {
        if (value == lens) return
        lens = value
        isolatedKey = null
        // A draft is a Roles decision. Reading the deck another way is not
        // cancelling it, so it only closes when the lens can no longer show it.
        if (!value.isEditable) groupDraft = null
    }

    fun nextLens() = useLens(lens.next())

    fun previousLens() = useLens(lens.previous())

    fun toggleIsolation(keyId: String) {
        isolatedKey = if (isolatedKey == keyId) null else keyId
    }

    /**
     * How the main deck is cut up right now, draft included. Kept per section until what it
     * is worked out from changes (1.0.92): the builder asks for it several times a frame.
     * Every input is still read here, so a caller observing state sees each of them.
     */
    fun keying(section: DeckSection = DeckSection.MAIN): LensKeying {
        val lens = lens
        val ids = deck[section]
        val index = index
        val groups = groups
        val draft = groupDraft
        val format = format
        keyings[section.ordinal]?.let { if (it.matches(lens, ids, index, groups, draft, format)) return it.keying }
        val keying = DeckLenses.key(lens, ids, index::byId, groupsWithDraft, format)
        keyings[section.ordinal] = KeyingMemo(lens, ids, index, groups, draft, format, keying)
        return keying
    }

    /** The last [keying] of each section and what it was worked out from: immutable, so a reader on any thread sees one whole. */
    private class KeyingMemo(
        val lens: Lens,
        val ids: List<CardId>,
        val index: CardIndex,
        val groups: DeckGroups,
        val draft: GroupDraft?,
        val format: Format,
        val keying: LensKeying,
    ) {
        fun matches(lens: Lens, ids: List<CardId>, index: CardIndex, groups: DeckGroups, draft: GroupDraft?, format: Format): Boolean =
            lens == this.lens && format == this.format && index === this.index && groups === this.groups &&
                draft === this.draft && (ids === this.ids || ids == this.ids)
    }

    private val keyings = arrayOfNulls<KeyingMemo>(DeckSection.entries.size)

    /**
     * The groups plus the one being drawn up, so a selection is a block of the
     * deck while it is being made rather than only after it is saved.
     */
    val groupsWithDraft: DeckGroups
        get() {
            val draft = groupDraft ?: return groups
            val provisional = DeckGroup(
                id = DRAFT_GROUP_ID,
                name = draft.name.ifBlank { "New group" },
                color = draft.color,
                // Last, so drawing up a group never renumbers the ones that
                // are already there and the bar does not jump under the finger.
                order = Int.MAX_VALUE,
            )
            return draft.selection.fold(groups.upsert(provisional)) { acc, id ->
                acc.assign(id, DRAFT_GROUP_ID)
            }
        }

    /**
     * The group being drawn up right now, if any.
     *
     * Its presence is a mode: while it is open, tapping a card in the main deck
     * puts that card in the group instead of removing a copy. That is the only
     * modal gesture in the builder, and it is worth it — assignment is a
     * multi-card decision ("these six are my handtraps"), and making it one card
     * at a time through a menu is how the breakdown went unused.
     */
    var groupDraft by mutableStateOf<GroupDraft?>(null)
        private set

    var groupManagerVisible by mutableStateOf(false)

    /**
     * The questions this deck is being asked, stored with it.
     *
     * The maths was always exact; what evaporated was the question. Keeping it
     * next to the groups it is written in terms of is what turns "open the
     * calculator and describe your deck to it again" into a number that is
     * simply true on screen while you cut a card.
     */
    var goals by mutableStateOf(HandGoals.EMPTY)
        private set

    /**
     * The goal open in the editor, if any — a working copy.
     *
     * Edited in the sheet and committed on Save, exactly like a group draft:
     * half a question does not belong in the deck file or on the undo stack.
     */
    var editingGoal by mutableStateOf<HandGoal?>(null)
        private set

    /** The card currently held in the 3D inspect, if any. */
    var heldCard by mutableStateOf<Card?>(null)

    var filtersVisible by mutableStateOf(false)

    var statsVisible by mutableStateOf(false)

    var issuesVisible by mutableStateOf(false)

    var helpVisible by mutableStateOf(false)

    var eggVisible by mutableStateOf(false)

    /**
     * Whether any text field in the builder has the caret.
     *
     * A count rather than a flag because focus moving from one field to another
     * reports the two changes in whichever order it likes, and a flag would end
     * up clear when focus had simply moved next door.
     */
    private var focusedTextFields by mutableStateOf(0)

    val textInputFocused: Boolean get() = focusedTextFields > 0

    /** The window holding the fields is gone (2026-12, Android's activity leak): none of them has focus. */
    fun clearTextFieldFocus() {
        focusedTextFields = 0
    }

    fun onTextFieldFocusChanged(focused: Boolean) {
        focusedTextFields = (focusedTextFields + if (focused) 1 else -1).coerceAtLeast(0)
    }

    /** Which section the statistics panel is reporting on. */
    var statsSection by mutableStateOf(DeckSection.MAIN)

    var toast by mutableStateOf<Toast?>(null)
        private set

    var format by mutableStateOf(Format.TCG)
        private set

    /**
     * Set when an issue or a search result should be brought into view.
     *
     * Cleared by the pane once it has scrolled, so the same card can be
     * requested again later.
     */
    var revealRequest by mutableStateOf<RevealRequest?>(null)

    /** The `#ydkx-extended` payload of the loaded deck, preserved untouched. */
    private var extended: JsonObject? = null

    private val undoStack = ArrayDeque<HistoryEntry>()
    private val redoStack = ArrayDeque<HistoryEntry>()
    private var searchJob: Job? = null
    private var toastCounter = 0L
    private var editSerial = 0L

    /** Whether the deck has changed since it was last loaded or saved: what an autosave waits on. */
    var dirty by mutableStateOf(false)
        private set

    /**
     * Recomputed only when the deck, pool or format actually changes.
     *
     * As a plain `get()` this ran on every recomposition of anything that read
     * it — including every keystroke in the deck-name field, since that shares a
     * recomposition scope with the legality readout — and validation walks every
     * distinct card scanning all three sections.
     */
    val validation: DeckValidation by derivedStateOf {
        // Released by the day, too: an OCG-only card, or one not out yet, is no TCG card (Phase B); and the list of
        // that day, or Genesys, when the person chose one (1.1.1).
        rulesInForce.validate(deck, index::byId, today)
    }

    /**
     * Why the deck cannot be judged yet, in words; null once it can (B1014). With no pool every card of a good deck fails as
     * one nobody knows, which says nothing of the deck: the bar, the menu and Legality say this in place of [validation]'s
     * issues. A card a pool that is there does not have is an issue as before.
     */
    val unjudged: String? get() = unjudged(deck)

    /** Why [of] cannot be judged yet, as [unjudged] says it of the deck here. */
    fun unjudged(of: Deck): String? =
        if (index.size > 0 || of.totalCards == 0) null else if (isSyncing) "Fetching the card pool" else "No card pool yet"

    /** Today, `yyyy-MM-dd`, by the app's clock where the person is: the day a check with no day chosen is made on. */
    val today: String get() = deps.day()

    /** The person's own day at a moment, as [today] is. */
    fun day(at: Long): String = deps.day(at)

    /**
     * What the deck is checked against beyond its format (1.1.1): a day and its list, or Genesys. Set by the app from
     * the person's choice; its format is ignored, [format] stands.
     */
    private var rulesState by mutableStateOf(DeckRules())

    var rules: DeckRules
        get() = rulesState
        set(value) {
            if (value == rulesState) return
            rulesState = value
            // The ban chips read these rules: a search filtering by them is run again.
            if (filter.banStatuses.isNotEmpty()) runSearch(immediate = true)
        }

    /** [rules] in the builder's format: what [validation] checks, and the words for it ("TCG on 1 May 2025 …"). */
    val rulesInForce: DeckRules get() = rules.copy(format = format)

    /**
     * Where every copy limit comes from (the 1.1.2 design review, finding 1): the chosen rules', so Genesys takes three
     * of anything and a dated list limits by that day — adding, dropping, the remaining copies, the steppers, the
     * toast and the card marks alike. One instance while the rules stand, so a card handed it does not redraw.
     */
    val limits: BanSource by derivedStateOf { rulesInForce.banSource }

    /**
     * Every card's corner mark (the 1.1.2 design review, findings 5 and 8): the rules in force — Genesys points, else
     * the list's marks — and the deck's own failures, read off [validation] by card, so a card that fails wears `✕`.
     * One instance while the rules and the deck stand.
     */
    val marks: CardMarks by derivedStateOf { CardMarks(rulesInForce, CardFailures.of(validation, index::byId)) }

    val statistics: DeckStatistics by derivedStateOf {
        DeckStatistics.of(deck, index::byId, statsSection)
    }

    /** Main-deck statistics, which is what opening-hand odds are drawn from. */
    val mainStatistics: DeckStatistics by derivedStateOf {
        DeckStatistics.of(deck, index::byId, DeckSection.MAIN)
    }

    /**
     * Backed by observable state rather than read from the deques directly: a
     * plain `ArrayDeque` is invisible to snapshot observation, so the undo button
     * never noticed it had become enabled.
     */
    var canUndo by mutableStateOf(false)
        private set

    var canRedo by mutableStateOf(false)
        private set

    // ---- lifecycle ---------------------------------------------------------

    /**
     * Takes the repository's index again after something was laid over the pool (1.1.1, where cards are printed), as a
     * sync does; an empty one (the pool not read yet) is ignored, since the pool's own load brings the overlay with it.
     */
    fun adoptIndex(next: CardIndex) {
        if (next.size == 0) return
        index = next
        runSearch(immediate = true)
    }

    fun start() {
        scope.launch {
            index = deps.cardRepository.loadFromCache()
            runSearch(immediate = true)

            val status = deps.cardRepository.status()
            if (status.isEmpty) {
                refreshCardPool(force = true, silentWhenFresh = false)
            } else {
                refreshCardPool(force = false, silentWhenFresh = true)
            }
        }
    }

    /**
     * Asks YGOPRODeck whether the pool is current, without fetching it (kai: "before
     * they leave on a flight"). The answer stays in [poolCheck] for Settings to read.
     */
    fun checkCardPool() {
        if (checkingPool || isSyncing) return
        scope.launch {
            checkingPool = true
            try {
                poolCheck = deps.cardRepository.check()
            } finally {
                checkingPool = false
            }
        }
    }

    fun refreshCardPool(force: Boolean = true, silentWhenFresh: Boolean = false) {
        if (isSyncing) return
        scope.launch {
            isSyncing = true
            syncMessage = if (index.size == 0) "Downloading the card database…" else "Refreshing…"
            // The repository reports from whichever thread is working; the state is
            // written on the scope's, and only when the bar would move.
            var shown = -1
            val result = try {
                deps.cardRepository.sync(force = force) { step ->
                    val at = (step.fraction * 200).toInt()
                    if (at != shown) {
                        shown = at
                        scope.launch { if (isSyncing) poolProgress = step }
                    }
                }
            } finally {
                poolProgress = null
            }

            when (result) {
                is SyncResult.Updated -> {
                    index = deps.cardRepository.index.value
                    runSearch(immediate = true)
                    poolCheck = PoolCheck.Current(result.version, result.cardCount, deps.now())
                    showToast("Card database updated — ${result.cardCount} cards.")
                }
                is SyncResult.UpToDate -> {
                    if (!silentWhenFresh) showToast("Card database is up to date.")
                }
                is SyncResult.Failed -> {
                    val suffix = if (result.cachedCardCount > 0) {
                        " Using the ${result.cachedCardCount} cards already on this device."
                    } else {
                        " No cards are cached yet — connect to the internet and try again."
                    }
                    showToast("Couldn't reach the card database.$suffix")
                }
            }

            isSyncing = false
            syncMessage = null
            poolProgress = null
        }
    }

    // ---- search ------------------------------------------------------------

    fun onQueryChange(value: String) {
        query = value
        runSearch()
    }

    fun onFilterChange(value: CardFilter) {
        // The format is owned by the toolbar, not the filter sheet, so it is
        // stamped on here rather than left for whoever consumes the filter.
        filter = value.copy(format = format)
        runSearch(immediate = true)
    }

    fun clearFilters() = onFilterChange(CardFilter.NONE)

    fun onSearchEffectsChange(value: Boolean) {
        if (searchEffects == value) return
        searchEffects = value
        runSearch(immediate = true)
    }

    /**
     * [f] read by the rules in force (Phase G, R2): its ban chips by their list, Legal only by their standing on [today],
     * Genesys points under Genesys. The filter on screen carries the same, so the panel can say what it reads by.
     */
    fun withRules(f: CardFilter): CardFilter = f.copy(banSource = rulesInForce.banSource, rules = rulesInForce, today = today)

    private fun runSearch(immediate: Boolean = false) {
        searchJob?.cancel()
        val activeQuery = query
        // The ban chips read the rules in force: a chosen day's list, none under Genesys (red team, finding 8).
        val activeFilter = withRules(filter)
        val activeScope = if (searchEffects) SearchScope.ALL else SearchScope.NAMES
        searchJob = scope.launch {
            // Debounced so a fast typist scans the pool once, not once per key.
            if (!immediate) delay(SEARCH_DEBOUNCE_MS)
            // Scoring 13,000 names with a bounded Levenshtein is far too much
            // work for the frame thread, and `scope` is the composition's.
            val outcome = withContext(deps.computeDispatcher) {
                index.search(activeQuery, activeFilter, activeScope, limit = RESULT_LIMIT, cancelled = { !isActive })
            }
            results = outcome.cards
            matchCount = outcome.matchCount
            effectMatchCount = outcome.effectMatchCount
        }
    }

    // ---- editing -----------------------------------------------------------

    /** Whether the copy went in: what a finger's haptic and ring wait on (touch swarm, rec 13). */
    fun addCard(card: Card, section: DeckSection = card.requiredSection()): Boolean =
        applyEdit(DeckEditor.add(deck, card, section, format, limits), card)

    fun removeOne(card: Card, section: DeckSection) {
        when (val result = DeckEditor.remove(deck, card.id, section)) {
            is DeckEdit.Applied -> {
                val token = pushUndo(deck)
                deck = result.deck
                showToast("Removed ${card.name}.", undo = { undoIfCurrent(token) })
            }
            is DeckEdit.Rejected -> showToast(explain(result.reason, card))
        }
    }

    fun moveCard(card: Card, from: DeckSection, to: DeckSection) {
        applyEdit(DeckEditor.move(deck, card, from, to, format), card)
    }

    fun setCount(card: Card, section: DeckSection, count: Int) {
        applyEdit(DeckEditor.setCount(deck, card, section, count, format, limits), card)
    }

    // ---- drops -------------------------------------------------------------
    //
    // Every one of these goes through the same `applyEdit` as tapping does, so a
    // drop is undoable and a rejected drop explains itself in the same words.

    fun addCardAt(card: Card, section: DeckSection, index: Int): Boolean =
        applyEdit(DeckEditor.addAt(deck, card, section, index, format, limits), card)

    fun moveCardTo(
        card: Card,
        from: DeckSection,
        fromIndex: Int,
        to: DeckSection,
        insertBefore: Int,
    ): Boolean = applyEdit(DeckEditor.moveAt(deck, card, from, fromIndex, to, insertBefore, format), card)

    /**
     * A reorder by drag (1.0.39): [section] holds the same cards in [order], as one undo.
     * Anything but a reordering of what is there is refused.
     */
    fun reorderSection(section: DeckSection, order: List<CardId>): Boolean {
        val current = deck[section]
        if (order == current || order.size != current.size) return false
        if (order.groupingBy { it }.eachCount() != current.groupingBy { it }.eachCount()) return false
        pushUndo(deck)
        deck = deck.with(section, order)
        return true
    }

    /**
     * The order the groups stand in Fitted and Separate (1.0.39, `DeckGroups.fitted`): kept
     * apart from the deck's own, which is As is, and undone like any change to the groups.
     */
    fun setFittedOrder(order: List<CardId>) = updateGroups { it.copy(fitted = order) }

    /** Drag-out: the copy at [index] leaves the deck. */
    fun removeAt(card: Card, section: DeckSection, index: Int): Boolean =
        when (val result = DeckEditor.removeAt(deck, section, index)) {
            is DeckEdit.Applied -> {
                val token = pushUndo(deck)
                deck = result.deck
                showToast("Removed ${card.name}.", undo = { undoIfCurrent(token) })
                true
            }
            is DeckEdit.Rejected -> false
        }

    /**
     * Whether a drop would be accepted, for live feedback during a drag.
     *
     * [from] is null when the card is being dragged out of the search pane.
     */
    fun canDrop(card: Card, from: DeckSection?, to: DeckSection): Boolean {
        if (!DeckEditor.sectionAccepts(card, to)) return false
        // A move does not change how many copies the deck holds, so only a card
        // arriving from the pool can be stopped by the banlist.
        if (from == null && DeckEditor.remainingCopies(deck, card, format, limits) <= 0) return false
        // Reordering within a section needs no room; arriving in a new one does.
        if (from != to && deck[to].size >= to.maxSize) return false
        return true
    }

    /** Every copy of [card] out of [section], whatever picture it is in, as [copiesIn] counts them (B762). */
    fun removeAllCopies(card: Card, section: DeckSection) {
        val gone = canonicalOf(card.id)
        val remaining = deck[section].filterNot { canonicalOf(it) == gone }
        if (remaining.size == deck[section].size) return

        val token = pushUndo(deck)
        deck = deck.with(section, remaining)
        showToast(
            "Removed every copy of ${card.name} from ${section.displayName}.",
            undo = { undoIfCurrent(token) },
        )
    }

    /**
     * Reorders a section.
     *
     * An edit, not a view setting: the stored order is what gets written back to
     * `.ydk`, so sorting only the display would leave the file disagreeing with
     * the deck. Being an edit also means one press of undo puts it back.
     */
    fun sortSection(section: DeckSection, mode: SortMode) {
        val current = deck[section]
        val sorted = DeckSorter.sort(current, index::byId, mode, format)
        if (sorted == current) return

        val token = pushUndo(deck)
        deck = deck.with(section, sorted)
        showToast(
            "Sorted ${section.displayName} Deck by ${mode.displayName.lowercase()}.",
            undo = { undoIfCurrent(token) },
        )
    }

    /** Every section currently holding [id], for controls that act on a card. */
    fun sectionsHolding(id: CardId): List<DeckSection> =
        DeckSection.entries.filter { section -> deck[section].any { it == id } }

    /** Copies of [id]'s card in [section], every printing counted (Phase B). */
    fun copiesIn(id: CardId, section: DeckSection): Int {
        val card = canonicalOf(id)
        return deck[section].count { canonicalOf(it) == card }
    }

    private fun applyEdit(edit: DeckEdit, card: Card): Boolean =
        when (edit) {
            is DeckEdit.Applied -> {
                if (edit.deck != deck) {
                    pushUndo(deck)
                    deck = edit.deck
                }
                true
            }
            is DeckEdit.Rejected -> {
                showToast(explain(edit.reason, card))
                false
            }
        }

    private fun explain(reason: RejectionReason, card: Card): String = when (reason) {
        RejectionReason.SECTION_FULL -> "That section is full."
        RejectionReason.COPY_LIMIT -> {
            // In the rules chosen, not today's list: a dated list's status, or Genesys's three of anything (finding 1).
            val limit = DeckEditor.copyLimit(card, format, limits)
            val where = rulesInForce.let { if (it.genesys) "Genesys" else it.short() }
            if (limit == 0) {
                "${card.name} is Forbidden in $where."
            } else {
                "${card.name} is limited to $limit ${if (limit == 1) "copy" else "copies"} in $where."
            }
        }
        RejectionReason.WRONG_SECTION ->
            if (card.isExtraDeck) {
                "${card.name} belongs in the Extra Deck."
            } else {
                "${card.name} can't go in the Extra Deck."
            }
        RejectionReason.NOT_PLAYABLE -> "${card.name} can't be put in a deck."
        RejectionReason.NOT_PRESENT -> "That card isn't in this section."
    }

    // ---- history -----------------------------------------------------------

    /**
     * What the deck was, and — only when the edit replaced the whole deck —
     * who it was.
     *
     * A card edit stores no identity, so undoing one never reverts a rename
     * made after it (the bug that rule exists for). "New deck" and an import
     * change the name, the id and the ydkx payload as part of the edit itself,
     * and an undo that brought back the cards under the wrong name — ready to
     * be saved as a duplicate, with the ydkx metadata gone — was half an undo.
     */
    private data class DeckIdentity(
        val name: String,
        val id: String?,
        val extended: JsonObject?,
        /** What it still owes once it is first saved: its covers, and no other deck's. */
        val first: ((String) -> Unit)? = null,
    )

    private data class HistoryEntry(
        val deck: Deck,
        val identity: DeckIdentity?,
        /** Snapshotted only by edits that touch the breakdown, same rule as identity. */
        val groups: StoredGroups?,
    )

    private fun currentIdentity() = DeckIdentity(deckName, deckId, extended, afterFirstSave)

    private fun applyIdentity(identity: DeckIdentity) {
        deckName = identity.name
        asking = null
        deckId = identity.id
        extended = identity.extended
        afterFirstSave = identity.first
    }

    private fun currentStoredGroups() = StoredGroups(groups, lens, goals, groupSets)

    private fun applyStoredGroups(stored: StoredGroups) {
        groups = stored.groups
        groupSets = stored.sets
        lens = stored.lens
        goals = stored.goals.pruned(stored.groups, stored.sets)
        isolatedKey = null
        editingGoal = null
        // A draft is about the cards in front of you. Loading, importing or
        // starting a new deck replaces those, so it cannot mean anything now.
        groupDraft = null
    }

    private fun pushUndo(
        previous: Deck,
        identity: DeckIdentity? = null,
        groupsSnapshot: StoredGroups? = null,
    ): UndoToken {
        undoStack.addLast(HistoryEntry(previous, identity, groupsSnapshot))
        while (undoStack.size > UNDO_DEPTH) undoStack.removeFirst()
        // A new edit invalidates anything that was undone to reach this point.
        redoStack.clear()
        return stamp()
    }

    /**
     * The undo history in words, newest first (desktop's history menu): each step
     * the stack could take back, then each it could put back again. Read off the
     * decks either side of every entry, since the stack keeps decks, not edits.
     */
    fun history(): HistoryView {
        val name: (com.kaiharimoto.mastertool.core.model.CardId) -> String? = { index.byId(it)?.name }
        // Every change to the groups or the goals snapshots them, so the state after an
        // entry's is the next snapshot along, or now.
        fun goalsOnly(was: StoredGroups?, now: StoredGroups): Boolean =
            was != null && was.goals != now.goals && was.groups == now.groups
        val done = undoStack.mapIndexed { i, entry ->
            val after = undoStack.getOrNull(i + 1)?.deck ?: deck
            val afterGroups = undoStack.drop(i + 1).firstOrNull { it.groups != null }?.groups ?: currentStoredGroups()
            DeckHistory.describe(entry.deck, after, entry.groups != null, entry.identity != null, goalsOnly(entry.groups, afterGroups), name)
        }.asReversed()
        // The redo stack's last entry is the next redo; the deck before it is now.
        val redoOrder = redoStack.asReversed()
        val undone = redoOrder.mapIndexed { i, entry ->
            val before = if (i == 0) deck else redoOrder[i - 1].deck
            val beforeGroups = redoOrder.take(i).lastOrNull { it.groups != null }?.groups ?: currentStoredGroups()
            DeckHistory.describe(before, entry.deck, entry.groups != null, entry.identity != null, entry.groups?.let { goalsOnly(beforeGroups, it) } ?: false, name)
        }
        return HistoryView(done, undone)
    }

    /** Takes back [steps] edits at once, or puts back [steps] undone ones when negative. */
    fun travel(steps: Int) {
        if (steps > 0) repeat(steps) { undo() } else repeat(-steps) { redo() }
    }

    /**
     * The decks [steps] undos (or redos, [redo]) would leave open, one after each step, each with its deck's id — without
     * taking them: what a check made before the steps reads (the operator's 30-day law, the review of G2). Empty when there
     * is nothing to undo or redo.
     */
    fun peekHistory(redo: Boolean, steps: Int = 1): List<Pair<Deck, String?>> {
        val stack = if (redo) redoStack else undoStack
        var id = deckId
        return (0 until steps.coerceIn(0, stack.size)).map { i ->
            val e = stack[stack.size - 1 - i]
            e.identity?.let { id = it.id }
            e.deck to id
        }
    }

    fun undo() {
        val entry = undoStack.removeLastOrNull() ?: return
        // Symmetric: only an entry that restores identity or groups captures
        // them going the other way, so redo can put the new state back too.
        redoStack.addLast(
            HistoryEntry(
                deck,
                entry.identity?.let { currentIdentity() },
                entry.groups?.let { currentStoredGroups() },
            )
        )
        deck = entry.deck
        entry.identity?.let(::applyIdentity)
        entry.groups?.let(::applyStoredGroups)
        stamp()
    }

    fun redo() {
        val entry = redoStack.removeLastOrNull() ?: return
        undoStack.addLast(
            HistoryEntry(
                deck,
                entry.identity?.let { currentIdentity() },
                entry.groups?.let { currentStoredGroups() },
            )
        )
        deck = entry.deck
        entry.identity?.let(::applyIdentity)
        entry.groups?.let(::applyStoredGroups)
        stamp()
    }

    // ---- groups ------------------------------------------------------------

    /**
     * Every breakdown edit goes through here: undoable like a card edit, and a
     * no-op transform stays off the history.
     */
    fun updateGroups(transform: (DeckGroups) -> DeckGroups) {
        val next = transform(groups)
        if (next == groups) return
        pushUndo(deck, groupsSnapshot = currentStoredGroups())
        groups = next
        // An ask against a role that no longer exists would read as "at least
        // one of nothing" and report zero forever, with nothing on screen to
        // explain why.
        goals = goals.pruned(next, groupSets)
    }

    /** Deletes a group and frees its cards; the note's Undo brings it back, and takes back nothing edited since (B760). */
    fun deleteGroup(id: String) {
        val group = groups.byId(id) ?: return
        updateGroups { it.remove(id) }
        val token = UndoToken(editSerial)
        showToast("Deleted ${group.name.ifBlank { "the group" }}. Its cards stay in the deck", undo = { undoIfCurrent(token) })
    }

    // ---- the sets of groups ------------------------------------------------

    /**
     * A change to the sets, undoable as one step: [transform] gets the sets and the groups as
     * they stand and returns both. A set put in use brings the groups out, since choosing one
     * is asking to see it; a draft or an isolated group belonged to the set being left.
     */
    private fun updateSets(transform: (GroupSets, DeckGroups) -> Pair<GroupSets, DeckGroups>): UndoToken? {
        val (nextSets, nextGroups) = transform(groupSets, groups)
        if (nextSets == groupSets && nextGroups == groups) return null
        val token = pushUndo(deck, groupsSnapshot = currentStoredGroups())
        val switched = nextSets.current.id != groupSets.current.id
        groupSets = nextSets
        groups = nextGroups
        if (switched) {
            groupDraft = null
            isolatedKey = null
            lens = Lens.ROLES
        }
        return token
    }

    /** Puts the set [id] in use, keeping the groups as they stand in the set being left. */
    fun useGroupSet(id: String) {
        val name = groupSets.byId(id)?.name ?: return
        if (id == groupSets.current.id) {
            lens = Lens.ROLES
            return
        }
        updateSets { sets, live -> sets.switchTo(id, live) }
        showToast("$name.")
    }

    /** A new set, put in use: empty, or a copy of the groups as they stand when [copy]. */
    fun addGroupSet(copy: Boolean, name: String? = null) {
        updateSets { sets, live -> sets.add(live, copy, name) }
        showToast(if (copy) "${groupSets.current.name}: a copy to change." else "${groupSets.current.name}: no groups yet.")
    }

    fun renameGroupSet(id: String, name: String) {
        updateSets { sets, live -> sets.rename(id, name) to live }
    }

    /** Removes the set [id]; never the last. Undo brings it back. */
    fun deleteGroupSet(id: String) {
        val name = groupSets.byId(id)?.name ?: return
        if (groupSets.sets.size <= 1) return
        val token = updateSets { sets, live -> sets.remove(id, live) } ?: return
        showToast("Deleted $name.", undo = { undoIfCurrent(token) })
    }

    fun moveGroupSet(id: String, toIndex: Int) {
        updateSets { sets, live -> sets.move(id, toIndex) to live }
    }

    // ---- the questions -----------------------------------------------------

    /** Every goal edit is undoable, like a group edit and by the same path. */
    private fun updateGoals(transform: (HandGoals) -> HandGoals) {
        val next = transform(goals)
        if (next == goals) return
        pushUndo(deck, groupsSnapshot = currentStoredGroups())
        goals = next
    }

    fun newGoal() {
        editingGoal = HandGoal.blank(id = "q-${Random.nextLong().toString(16)}")
    }

    /** Opens a stored goal, or the first one, or a fresh one if there are none. */
    fun openGoal(id: String? = null) {
        editingGoal = id?.let(goals::byId) ?: goals.goals.firstOrNull()
        if (editingGoal == null) newGoal()
    }

    fun setGoalName(value: String) {
        editingGoal = editingGoal?.copy(name = value)
    }

    fun setGoalHandSize(value: Int) {
        editingGoal = editingGoal?.copy(handSize = value)
    }

    fun setGoalAsk(groupId: String, ask: Ask) {
        editingGoal = editingGoal?.with(groupId, ask)
    }

    fun clearGoalAsks() {
        editingGoal = editingGoal?.copy(asks = emptyMap(), condition = "")
    }

    /** The goal's condition in the instruments' grammar (Phase G): "Starters>=1 | Extenders>=2". */
    fun setGoalCondition(value: String) {
        editingGoal = editingGoal?.copy(condition = value)
    }

    /** The name a goal's condition reads a card by: its own, whatever printing the deck holds. */
    fun nameOf(id: CardId): String? = index.byId(id)?.name

    /** The card [id] is; where the card list does not know it and the deck holds it, what stands for its number (B923). */
    fun cardOf(id: CardId): Card? = index.byId(id) ?: sectionsHolding(id).let { held ->
        if (held.isEmpty()) null else UnknownCard.of(id, if (DeckSection.EXTRA in held) DeckSection.EXTRA else DeckSection.MAIN)
    }

    /** [card] as it is known now: what stood for a number is the card itself once a newer card list has it. */
    fun known(card: Card): Card = if (UnknownCard.holds(card)) index.byId(card.id) ?: card else card

    fun saveGoal() {
        val goal = editingGoal ?: return
        // A question that asks nothing is not a question; saving it would put a
        // chip on the bar reading 100% forever.
        if (!goal.isEmpty) {
            updateGoals { it.upsert(goal.copy(name = goal.name.trim())) }
        }
        editingGoal = null
    }

    fun deleteGoal() {
        val goal = editingGoal ?: return
        updateGoals { it.remove(goal.id) }
        editingGoal = null
    }

    fun cancelGoal() {
        editingGoal = null
    }

    /** What a stored goal currently comes out at, over the deck as it stands. */
    fun oddsOf(goal: HandGoal): Double = GoalOdds.probability(goal, deck.main, groups)

    /** [id]'s card into [groupId] (null: out of its group), every printing of it together. */
    fun assignCardToGroup(id: CardId, groupId: String?) =
        updateGroups { it.assignCard(id, groupId, deckIds(deck), ::canonicalOf) }

    // ---- the group draft ---------------------------------------------------
    //
    // Nothing here touches the breakdown until Save: a draft is a decision being
    // made, and half a decision does not belong in the deck file or on the undo
    // stack. Cancel therefore costs nothing and leaves nothing behind.

    /**
     * Opens an empty draft, optionally named by a [preset] and with [seed]
     * already picked.
     *
     * Drawing up a group is a Roles decision, so it switches to that lens: the
     * cards you are about to tap have to be the ones the colour is landing on.
     */
    fun startGroupDraft(seed: CardId? = null, preset: GroupPresets.Preset? = null) {
        lens = Lens.ROLES
        isolatedKey = null
        groupDraft = GroupDraft(
            name = preset?.name.orEmpty(),
            color = preset?.color ?: groups.nextColor(),
            selection = setOfNotNull(seed),
        )
    }

    /** Reopens an existing group with everything already in it selected. */
    fun editGroup(group: DeckGroup) {
        lens = Lens.ROLES
        isolatedKey = null
        // Every section: a group may hold extra- and side-deck cards too, and a draft
        // opened on the main deck alone dropped them from the group when it was saved.
        groupDraft = GroupDrafts.edit(groups, group, deck.main + deck.extra + deck.side)
    }

    fun setDraftName(value: String) {
        groupDraft = groupDraft?.copy(name = value)
    }

    fun setDraftColor(color: Int) {
        groupDraft = groupDraft?.copy(color = color)
    }

    /** [id]'s card picked or put back in the draft, every printing of it in the deck together. */
    fun toggleDraftSelection(id: CardId) {
        val draft = groupDraft ?: return
        val card = canonicalOf(id)
        val printings = (deckIds(deck) + id).filter { canonicalOf(it) == card }.toSet()
        groupDraft = if (printings.any { it in draft.selection }) draft.copy(selection = draft.selection - printings) else draft.copy(selection = draft.selection + printings)
    }

    fun cancelGroupDraft() {
        groupDraft = null
    }

    fun saveGroupDraft() {
        val draft = groupDraft ?: return
        val name = draft.name.trim()
        updateGroups { GroupDrafts.commit(it, draft, ::mintGroupId) }
        groupDraft = null
        showToast(
            if (name.isBlank()) {
                "Saved a group of ${draft.selection.size}."
            } else {
                "$name — ${draft.selection.size} card${if (draft.selection.size == 1) "" else "s"}."
            }
        )
    }

    /** Deletes the group the draft was opened on, freeing its cards. */
    fun deleteDraftGroup() {
        val id = groupDraft?.editingId ?: return
        val name = groups.byId(id)?.name
        updateGroups { it.remove(id) }
        groupDraft = null
        showToast("Deleted ${name ?: "the group"}.")
    }

    private fun mintGroupId(): String = "g-${Random.nextLong().toString(16)}"

    /** The loaded deck's extended payload as the next save will write it: groups and every other key. */
    fun extendedNow(): JsonObject? = extendedForWrite()

    /**
     * One key of the loaded deck's extended payload set from outside the builder —
     * the siding editor's (1.0.35), which writes the stored deck itself and hands
     * the builder the same key so its next save does not write the old one back.
     * Not an edit to the deck: nothing to undo, and nothing unsaved.
     */
    fun putExtended(key: String, value: kotlinx.serialization.json.JsonElement?) {
        val others = extended?.filterKeys { it != key }.orEmpty()
        val next = if (value == null) others else others + (key to value)
        extended = if (next.isEmpty()) null else JsonObject(next)
    }

    /**
     * [stored] was put in the library where the builder did not do it, by sync or from a backup. Where Undo or Redo would bring
     * that deck back, it is this one they bring, and not what it was, which the next save would put over it (B1331). Its steps
     * from before are of a deck that is no more.
     */
    fun cameElsewhere(stored: StoredDeck) {
        for (stack in listOf(undoStack, redoStack)) {
            if (stack.none { it.identity?.id == stored.entry.id }) continue
            val kept = ArrayDeque<HistoryEntry>()
            var its = false
            // The newest first: a step that brings a deck back stands over the steps made on it.
            for (entry in stack.asReversed()) {
                if (entry.identity != null) its = entry.identity.id == stored.entry.id
                when {
                    entry.identity == null -> if (!its) kept.addFirst(entry)
                    its -> kept.addFirst(HistoryEntry(stored.entry.deck, DeckIdentity(stored.entry.name, stored.entry.id, stored.extended), DeckGroupsCodec.read(stored.extended)))
                    else -> kept.addFirst(entry)
                }
            }
            stack.clear()
            stack.addAll(kept)
        }
        canUndo = undoStack.isNotEmpty()
        canRedo = redoStack.isNotEmpty()
    }

    /** What deck [id] holds beside its cards, changed the same in every step that would bring it back (B1331). */
    fun changeBehind(id: String, change: (JsonObject?) -> JsonObject?) {
        for (stack in listOf(undoStack, redoStack)) {
            stack.forEachIndexed { i, entry ->
                val who = entry.identity?.takeIf { it.id == id } ?: return@forEachIndexed
                stack[i] = entry.copy(identity = who.copy(extended = change(who.extended)))
            }
        }
    }

    /**
     * Deck [id] was deleted. Undo and Redo bring its cards back as a deck of its own, never saved, and not under the id of the
     * one that is gone, which the next save would bring back here and on every other device (B1348).
     */
    fun goneBehind(id: String) {
        for (stack in listOf(undoStack, redoStack)) {
            stack.forEachIndexed { i, entry ->
                val who = entry.identity?.takeIf { it.id == id } ?: return@forEachIndexed
                stack[i] = entry.copy(identity = who.copy(id = null))
            }
        }
    }

    /** The extended payload with the current breakdown written into it. */
    private fun extendedForWrite() =
        DeckGroupsCodec.write(extended, currentStoredGroups())

    /** Undoes an edit only while it is still the most recent one. */
    private fun undoIfCurrent(token: UndoToken) {
        if (editSerial == token.serial) undo()
    }

    private fun stamp(): UndoToken {
        editSerial++
        dirty = true
        canUndo = undoStack.isNotEmpty()
        canRedo = redoStack.isNotEmpty()
        return UndoToken(editSerial)
    }

    fun onFormatChange(value: Format) {
        format = value
        filter = filter.copy(format = value)
        runSearch(immediate = true)
    }

    /**
     * Renaming is not a deck edit and deliberately does not touch the undo
     * stack: it used to be restored alongside the deck, so undoing a card add
     * silently reverted a rename made after it. It does leave the deck to be saved
     * (2026-12, B157: a new name alone was lost), without a step of its own.
     */
    fun rename(value: String) {
        if (value == deckName) return
        deckName = value
        dirty = true
    }

    // ---- persistence -------------------------------------------------------

    /** Whether a changed deck is saved by itself after a moment (Neue's Auto save): a deck never saved is then saved before another comes, and not asked about. */
    var savesByItself: () -> Boolean = { false }

    /** A deck as it stands, taken at once, so what the builder does next is never written under its id. */
    private class Standing(val id: String, val name: String, val deck: Deck, val extended: JsonObject?, val serial: Long, val fresh: Boolean, val first: ((String) -> Unit)?)

    /**
     * Whether the deck here holds anything that is not saved. One never saved has nothing to lose until it has a card, or a
     * name somebody gave it (B983: two were named and gone).
     */
    fun unkept() = dirty && (deckId != null || deck.totalCards > 0 || (deckName.isNotBlank() && deckName != UNTITLED))

    /** Whether a backup is being put back over the library. */
    var puttingBack = false

    /** Why the deck here is not to be saved yet: it would lie over the one a backup just put back (B1370). One never saved lies over none. */
    fun heldForABackup(): String? =
        if (puttingBack && deckId != null) "A backup is being put back. “${deckName.ifBlank { UNTITLED }}” can be saved once that is done" else null

    /** The same, said to the person. */
    private fun waitsForABackup(): Boolean = heldForABackup()?.let { showToast(it) } != null

    /** The question of a deck never saved, while another waits to take its place; the app's dialog reads it (Neue's `KeepUnsaved`). */
    var asking: Asking? by mutableStateOf(null)
        private set

    /** [name] has never been saved, and [by] would replace it. */
    class Asking internal constructor(val name: String, val by: String, internal val then: () -> Unit)

    /** The question answered: the deck saved first, or let go; then the one that waited takes its place. */
    fun answer(save: Boolean) {
        val asked = asking ?: return
        asking = null
        val mine = Request().also { latest = it }
        // Saved since it was asked about (Ai may), it is no longer one to let go.
        if (save || deckId != null) mine.goes { if (keepStanding() && mine === latest) asked.then() } else asked.then()
    }

    /** The deck stays, and nothing takes its place: the question about it is put away, and a deck still on its way is let go. */
    fun stay() {
        latest = Request()
        asking = null
    }

    /** Another deck asked for here, and what of it is still under way: a save, a reading. */
    private class Request {
        var jobs = 0
    }

    /**
     * The one asked for last stands: one whose save or whose reading ends after a later one was asked for takes nobody's place
     * (B1099: a new deck stood where the deck opened after it was).
     */
    private var latest = Request()

    private fun Request.goes(does: suspend () -> Unit) {
        jobs++
        scope.launch {
            try {
                does()
            } finally {
                jobs--
            }
        }
    }

    /**
     * The one way another deck takes the builder's place (B162, B624): what is here and not saved is saved first, and a deck
     * never saved is asked about unless Auto save is on. [then] puts the other one here, at once when nothing is owed, and
     * never when the save fails or another was asked for meanwhile. Undo is no way back from it: the next deck opened clears it.
     */
    private fun replace(keep: KeepFirst, by: String, then: () -> Unit) {
        val mine = Request().also { latest = it }
        when {
            keep == KeepFirst.NEVER || !unkept() -> then()
            keep == KeepFirst.ASK && deckId == null && !savesByItself() -> asking = Asking(deckName.ifBlank { UNTITLED }, by, then)
            else -> mine.goes { if (keepStanding() && mine === latest) then() }
        }
    }

    /**
     * What stands here saved, whatever Auto save says, an edit made meanwhile included. False when it could not be, which is
     * said: then nothing may take its place. A deck that came while it was written is not the one asked for, and is never
     * saved unasked (B1143): false too, while that one holds anything unsaved. And so while a backup is put back
     * ([waitsForABackup]).
     */
    suspend fun keepStanding(): Boolean {
        var asked: String? = null
        while (unkept()) {
            if (waitsForABackup()) return false
            if (asked != null && deckId != asked) return false
            try {
                val kept = standing()
                asked = kept.id
                write(kept)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                showToast("The deck was not saved: ${e.message ?: "the library could not be written"}")
                return false
            }
        }
        return true
    }

    /** The deck as it stands, with an id from now on. */
    private fun standing(): Standing {
        val fresh = deckId == null
        val id = deckId ?: deps.newDeckId().also { deckId = it }
        return Standing(id, deckName.ifBlank { UNTITLED }, deck, extendedForWrite(), editSerial, fresh, afterFirstSave.takeIf { fresh })
    }

    /** [kept] written, whatever stands on the builder by the time it is: another deck there is never told of, nor let off its own save. */
    private suspend fun write(kept: Standing) {
        try {
            deps.deckRepository.save(kept.id, kept.name, kept.deck, kept.extended)
        } catch (e: Exception) {
            // A deck that is nowhere has no id.
            if (kept.fresh && deckId == kept.id) deckId = null
            throw e
        }
        written(kept)
    }

    /** [kept] is in the library: whoever waits on a save is told, and the deck here is saved if it is still that one. */
    private fun written(kept: Standing) {
        if (afterFirstSave === kept.first) afterFirstSave = null
        kept.first?.invoke(kept.id)
        afterEverySave?.invoke(kept.id, kept.name, kept.deck)
        // A new name is no step of its own, and is compared.
        if (editSerial == kept.serial && deckName.ifBlank { UNTITLED } == kept.name) dirty = false
    }

    /** What Auto save owes as the app closes: [write] puts it in the library, on any thread, and [told] is for the builder's own once it has. */
    class Owed internal constructor(val write: suspend () -> Unit, val told: () -> Unit)

    /**
     * The deck changed so lately that Auto save has not come to it, as it stands now (B702): null while Auto save is off, or
     * when nothing is unsaved. Apart from [save], whose own scope ends with the window.
     */
    fun owed(): Owed? {
        if (!savesByItself() || !unkept()) return null
        val kept = standing()
        return Owed({ deps.deckRepository.save(kept.id, kept.name, kept.deck, kept.extended) }, { written(kept) })
    }

    /** An empty deck begun; [keep] says what becomes of the changes not saved yet. */
    fun newDeck(keep: KeepFirst = KeepFirst.ASK) = replace(keep, "A new deck") {
        begin()
    }

    private fun begin() {
        asking = null
        val token = pushUndo(deck, currentIdentity(), currentStoredGroups())
        afterFirstSave = null
        deck = Deck.EMPTY
        deckName = UNTITLED
        deckId = null
        extended = null
        applyStoredGroups(StoredGroups.EMPTY)
        showToast("Started a new deck.", undo = { undoIfCurrent(token) })
    }

    /**
     * Told after every save, however it was asked for (a click, Auto save, Ai, the web's switch): the deck's id, name and
     * cards as written. Neue keeps the deck's versions from it (Phase G, G.8).
     */
    var afterEverySave: ((id: String, name: String, deck: Deck) -> Unit)? = null

    /** The next try of a save the library refused. */
    private var retry: Job? = null

    /** A save refused is said already: an autosave says it once until one goes through. */
    private var refused = false

    /**
     * Saves the deck; [quiet] is an autosave, which says nothing but that it was refused, and once. Refused while Auto save is on
     * it is tried again until it is written, the deck being only in memory till then (B501); with it off nothing is written
     * unasked, since what stands here by then may be more than was to be saved.
     */
    fun save(quiet: Boolean = false, onSaved: (String) -> Unit = {}) {
        if (!quiet && waitsForABackup()) return
        scope.launch {
            retry?.cancel()
            val kept = standing()
            try {
                write(kept)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val again = savesByItself()
                if (!quiet || !refused) {
                    showToast("The deck was not saved: ${KeepTrying.why(e)}. " + if (again) "It will be tried again." else "Save it again in a moment.")
                }
                refused = true
                if (again) {
                    retry = scope.launch {
                        // Not over a deck that is being put back from a backup.
                        do delay(KeepTrying.everyMs) while (puttingBack)
                        // Another deck here since is its own: this one was saved before it came, or let go.
                        val same = deckId == kept.id || (kept.fresh && deckId == null)
                        retry = null
                        if (same && savesByItself() && unkept()) save(quiet = true, onSaved)
                    }
                }
                return@launch
            }
            refused = false
            if (!quiet) showToast("Saved \"${kept.name}\".")
            onSaved(kept.id)
        }
    }

    /**
     * The saved deck [id] put on the builder, once what stands there is saved as [keep] says: a load leaves no undo.
     * [loaded] hears that it is there, and nothing when another was asked for before it was. What is edited while the library
     * is read is kept too.
     */
    fun load(id: String, keep: KeepFirst = KeepFirst.ASK, loaded: () -> Unit = {}) = replace(keep, "Opening another deck") {
        val (serial, named) = editSerial to deckName
        val mine = latest
        mine.goes {
            val stored = deps.deckRepository.byId(id) ?: return@goes
            if (mine !== latest) return@goes
            if (keep != KeepFirst.NEVER && (editSerial != serial || deckName != named) && unkept()) {
                // Edited while the library was read. The same deck, read again, is never put over its own edits; any other waits
                // until they are saved.
                if (deckId == id) {
                    loaded()
                    return@goes
                }
                if (!keepStanding() || mine !== latest) return@goes
            }
            show(stored)
            loaded()
        }
    }

    /**
     * The saved deck [id] put here by the app itself, as it opens or once a backup is restored: nobody asked for it, so it
     * gives way to a deck somebody did, before or since, and to anything here that is not saved.
     */
    fun offer(id: String) {
        if (latest.jobs > 0 || unkept()) return
        val (mine, stood) = latest to stands()
        scope.launch {
            val stored = deps.deckRepository.byId(id) ?: return@launch
            if (mine === latest && stands() == stood && !unkept()) show(stored)
        }
    }

    /**
     * [stored], the deck here as a backup had it, put in the place of edits made here while it was restored: they are a step of
     * Undo (B1357). False, and nothing done, where there are none, or another deck stands here.
     */
    fun restoredOver(stored: StoredDeck): Boolean {
        if (deckId != stored.entry.id || !unkept()) return false
        val was = HistoryEntry(deck, currentIdentity(), currentStoredGroups())
        show(stored)
        undoStack.addLast(was)
        canUndo = true
        return true
    }

    /** The deck here was deleted, and is never saved again: [next] takes its place, or an empty one until the deck somebody asked for has come. */
    fun gone(next: String?) = when {
        latest.jobs > 0 -> begin()
        next != null -> load(next, KeepFirst.NEVER)
        else -> newDeck(KeepFirst.NEVER)
    }

    private fun show(stored: StoredDeck) {
        asking = null
        afterFirstSave = null
        deck = stored.entry.deck
        deckName = stored.entry.name
        deckId = stored.entry.id
        extended = stored.extended
        applyStoredGroups(DeckGroupsCodec.read(stored.extended))
        undoStack.clear()
        redoStack.clear()
        stamp()
        dirty = false
    }

    /** Which deck stands here, and every edit to it: the same twice is a deck nothing was done to between. */
    fun stands(): Any = Triple(deckId, editSerial, deckName)

    /**
     * [stored], which another device's sync has just put in the library, on the builder at once where that deck is open: an edit
     * made before the sync has ended is then of it, and never saved over it (B330). False where the open deck was edited since it
     * [stood] so, or is not saved: then it stays, and what came is the caller's to keep.
     */
    fun arrived(stored: StoredDeck, stood: Any): Boolean {
        if (deckId != stored.entry.id) return true
        if (dirty || stands() != stood) return false
        show(stored)
        return true
    }

    /**
     * Where a `.ydkw` goes when it arrives through a deck's Import, or is handed over
     * by another app (1.0.33): it is a web of decks, not a deck, and Neue opens it in
     * Format. Unset, it is read as a deck file, which finds none of its decks.
     */
    var onWebFile: ((String) -> Unit)? = null

    fun importFromFile() {
        scope.launch {
            val file = deps.fileAccess.importDeck() ?: return@launch
            val web = onWebFile
            if (web != null && WebCodec.isWeb(file.content)) {
                web(file.content)
                return@launch
            }
            val read = YdkCodec.parse(file.content)
            read.document.deck.tooMany()?.let { return@launch showToast(it) }
            val refusal = DeckFile.refusal(file.name, read)
            if (refusal != null) showToast(refusal) else adopt(read, file.name.substringBeforeLast('.').ifBlank { "Imported Deck" })
        }
    }

    /**
     * A deck read from text rather than a file (v1.3.7): what a QR code held —
     * Neue's own code, the whole `.ydkx` with its name and covers ([DeckQr]), a
     * `ydke://` code, or a deck file's lines ([DeckCodes]). [read] fetches it (a
     * scan, which may take a while); null is a scan put away, and says nothing.
     * Like a file, it replaces the deck once that is kept ([replace]), with Undo on the toast. The name is the
     * code's, else [fallbackName]; [onFirstSave] hears the deck's id when it is
     * first saved, with what was read — the covers are kept by the deck's id.
     */
    fun importFrom(
        fallbackName: String,
        zlib: Zlib,
        onFirstSave: (id: String, read: DeckRead) -> Unit = { _, _ -> },
        read: suspend () -> String?,
    ) {
        scope.launch {
            val text = read() ?: return@launch
            val found = DeckCodes.read(text, zlib)
            found?.parsed?.document?.deck?.tooMany()?.let { return@launch showToast(it) }
            if (found == null) {
                showToast("That code holds no deck.")
            } else {
                adopt(found.parsed, found.name ?: fallbackName) { id -> onFirstSave(id, found) }
            }
        }
    }

    /**
     * The copy of a deck nobody had saved, made as the app closed ([text], its file's words), as a deck of its own called
     * [name]. One with a name and no card yet is taken too: it was somebody's.
     */
    fun importCopy(name: String, text: String) {
        val read = YdkCodec.parse(text)
        read.document.deck.tooMany()?.let { return showToast(it) }
        adopt(read, name)
    }

    /**
     * The deck's cards replaced by [next] as one step of undo, with the toast's Undo
     * (Ai's edits, 1.0.43: a request of many changes is taken back in one press).
     */
    fun setCards(next: Deck, message: String? = null) {
        if (next == deck) return
        val token = pushUndo(deck)
        deck = next
        message?.let { showToast(it, undo = { undoIfCurrent(token) }) }
    }

    /**
     * The one edit taken back that made [after] of [before], in deck [id], and nothing else (B1332): by undo where it is the
     * last step, and as a step of its own where it was itself an undo. An edit made since stays, and why is said.
     */
    fun putBack(id: String?, before: Deck, after: Deck) = when {
        deckId != id || deck != after -> showToast("The deck has changed since. Its History has every step.")
        undoStack.lastOrNull().let { it != null && it.identity == null && it.deck == before } -> undo()
        else -> setCards(before, "Put back.")
    }

    /**
     * A whole new deck, unsaved, as one step of undo — cards, name and payload, as an
     * import is (Ai's new deck, 1.0.43). Ai saves what stands here first ([keepStanding]), so nothing is asked in its place.
     */
    fun adoptDeck(next: Deck, name: String, extended: JsonObject? = null) =
        adopt(YdkParseResult(YdkDocument(next, extended = extended)), name)

    /** What a deck read from a code still owes once it has an id: its covers (1.0.31). */
    private var afterFirstSave: ((String) -> Unit)? = null

    private fun adopt(parsed: YdkParseResult, name: String, first: ((String) -> Unit)? = null) = replace(KeepFirst.ASK, "Importing a deck") {
        asking = null
        val token = pushUndo(deck, currentIdentity(), currentStoredGroups())
        afterFirstSave = first
        deck = parsed.document.deck
        deckName = name
        deckId = null
        extended = parsed.document.extended
        applyStoredGroups(DeckGroupsCodec.read(parsed.document.extended))

        val warning = parsed.warnings.size
            .takeIf { it > 0 }
            ?.let { " ($it line${if (it == 1) "" else "s"} skipped)" }
            .orEmpty()
        showToast("Imported ${deck.totalCards} cards$warning.", undo = { undoIfCurrent(token) })
    }

    fun exportToFile() {
        scope.launch {
            val payload = extendedForWrite()
            val text = YdkCodec.write(deck, createdBy = "kai's master tool", extended = payload)
            val extension = if (payload != null) "ydkx" else "ydk"
            val name = "${deckName.ifBlank { "deck" }}.$extension"
            deps.fileAccess.exportDeck(name, text).words(name)?.let { showToast("$it.") }
        }
    }

    /**
     * The deck to a file of the kind asked for: a plain `.ydk`, or a `.ydkx` with
     * the groups, goals and anything else the deck carries (desktop's Export menu).
     */
    fun exportFile(withGroups: Boolean) {
        scope.launch {
            val payload = if (withGroups) extendedForWrite() else null
            val text = YdkCodec.write(deck, createdBy = "kai's master tool", extended = payload)
            val name = "${deckName.ifBlank { "deck" }}.${if (withGroups) "ydkx" else "ydk"}"
            deps.fileAccess.exportDeck(name, text).words(name)?.let { showToast("$it.") }
        }
    }

    /** The deck as its `.ydkx` carries it: the cards, and the groups, goals and every other extended key (the QR code's, 1.0.31). */
    fun document(): YdkDocument = YdkDocument(deck, extended = extendedForWrite())

    fun shareDeck() {
        scope.launch {
            val payload = extendedForWrite()
            val text = YdkCodec.write(deck, createdBy = "kai's master tool", extended = payload)
            val extension = if (payload != null) "ydkx" else "ydk"
            deps.fileAccess.shareDeck("${deckName.ifBlank { "deck" }}.$extension", text)
        }
    }

    /**
     * Whether the library has the deck just as it stands here now: its cards, its name and what it holds beside them. A deck
     * changed and changed back is, though it is [dirty]. Taken at once, and asked of the library on any thread.
     */
    fun asKept(): suspend () -> Boolean {
        val id = deckId ?: return { false }
        val (name, cards, payload) = Triple(deckName.ifBlank { UNTITLED }, deck, extendedForWrite())
        return {
            // The payload as it is, or as this build would write it again.
            deps.deckRepository.byId(id)?.let { stored ->
                stored.entry.name == name && stored.entry.deck == cards &&
                    (stored.extended == payload || DeckGroupsCodec.write(stored.extended, DeckGroupsCodec.read(stored.extended)) == payload)
            } ?: false
        }
    }

    // ---- helpers -----------------------------------------------------------

    /** Opens the inspector on [index] of [cards], which it can then page through. */
    fun inspect(cards: List<Card>, index: Int) {
        if (cards.isEmpty()) return
        inspection = Inspection(cards, index.coerceIn(0, cards.lastIndex))
    }

    fun inspect(card: Card) = inspect(listOf(card), 0)

    /** Steps the inspector through the list it was opened on. */
    fun pageInspection(delta: Int) {
        val current = inspection ?: return
        val next = (current.index + delta).coerceIn(0, current.cards.lastIndex)
        if (next != current.index) inspection = current.copy(index = next)
    }

    /** Keeps the stored page in step when the inspector is swiped rather than keyed. */
    fun onInspectionPageChanged(index: Int) {
        val current = inspection ?: return
        if (current.index != index) inspection = current.copy(index = index)
    }

    /** Copies of the card [id] names, by any printing (Phase B: an alternate artwork is the same card). */
    fun copiesInDeck(id: CardId): Int = CardIdentity.copiesOf(deck, id, index::byId)

    fun remaining(card: Card): Int = DeckEditor.remainingCopies(deck, card, format, limits)

    /** Asks the owning pane to scroll [id] into view and flash it. */
    /** Asks the deck to ring the card at [position] in [section] (touch swarm, rec 15: an add a finger made, where it landed). */
    fun revealAt(section: DeckSection, position: Int) {
        val id = deck[section].getOrNull(position) ?: return
        revealRequest = RevealRequest(section, position, id, ++toastCounter)
    }

    fun reveal(section: DeckSection, id: CardId) {
        val position = deck[section].indexOfFirst { it == id }
        if (position < 0) return
        revealRequest = RevealRequest(section, position, id, ++toastCounter)
    }

    fun showToast(message: String, undo: (() -> Unit)? = null) {
        toast = Toast(message, undo, ++toastCounter)
    }

    fun consumeToast() {
        toast = null
    }

    private companion object {
        const val SEARCH_DEBOUNCE_MS = 130L
        const val RESULT_LIMIT = 150
        const val UNDO_DEPTH = 50

        /** What a deck is called until somebody names it. */
        const val UNTITLED = "Untitled Deck"
    }
}

/** What becomes of a deck's unsaved changes when another takes its place on the builder. */
enum class KeepFirst {
    /** Saved; a deck never saved is asked about first, unless Auto save is on. */
    ASK,

    /** Saved whatever Auto save says, a deck never saved included. */
    ALWAYS,

    /** Let go: the deck was deleted, and a save would bring it back. */
    NEVER,
}

/** What the inspector is showing, and what it can page to from there. */
data class Inspection(val cards: List<Card>, val index: Int)

/** A request to scroll a card into view, raised by the issues panel. */
data class RevealRequest(
    val section: DeckSection,
    val position: Int,
    val cardId: CardId,
    val id: Long,
)

/** The history menu's two lists, newest first: steps [done] (undo takes them back) and [undone] (redo puts them back). */
data class HistoryView(val done: List<String>, val undone: List<String>)

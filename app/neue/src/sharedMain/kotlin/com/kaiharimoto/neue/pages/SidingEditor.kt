package com.kaiharimoto.neue.pages

import androidx.compose.foundation.clickable
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.meta.FieldWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.hand.GoalCount
import com.kaiharimoto.mastertool.core.library.DeckCovers
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SideCoverage
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingMath
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.ai.playbook
import com.kaiharimoto.neue.art.LocalArt
import com.kaiharimoto.neue.art.LocalCustomArt
import com.kaiharimoto.neue.builder.pctBare
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.web.Webs
import kotlin.random.Random
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Siding (kai, 1.0.35: "siding patterns, can use other decks in the deck web as
 * a matchup and also write notes… patterns would differ for every matchup, going
 * first and second"). One of the web's decks — yours, usually — sided against
 * each of the others:
 *
 * - **Matchups** down the left, each with its two marks (`■` sided with a
 *   reason, `□` sided, `·` not yet), going first then second.
 * - **The plan**: a note on the matchup, and a column for each turn — the one
 *   being sided is inverted; a card in the deck below goes into it, out from
 *   the main and extra decks or in from the side, and a card in its lists
 *   comes back out with a click. Each turn has its own why.
 * - **How they side against you**, beside it (kai: "more visually intuitive"):
 *   the opponent's own plan against this deck, for the turn that answers the
 *   one being sided — you going first is them going second — as the cards
 *   they bring in, large, and the cards they take out, small and struck; with
 *   their deck by its groups under it.
 *
 * Every change is written as it is made ([Webs.saveSiding]), under the deck's
 * own `siding` key ([SidingCodec]), so the plan travels in its `.ydkx` and its
 * web's `.ydkw`.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SidingEditor(
    webs: Webs,
    /** The web [me] is sided in, or null for a deck sided on its own (1.0.42): its opponents are its matchups. */
    web: DeckWeb?,
    decks: List<StoredDeck>,
    me: StoredDeck,
    state: DeckBuilderState,
    neue: NeueState,
    /** Back to the web on Format; null where there is no web to go back to. */
    onBack: (() -> Unit)?,
    reload: Int = 0,
    /** The app's holders, for choosing a side deck for the field (G2.2); null where the page is drawn without them. */
    holders: NeueHolders? = null,
) {
    val phone = LocalPhone.current
    val myDeck = webs.deckOf(me, state)
    var choosing by remember { mutableStateOf(holders != null && webs.chooseSide) }
    LaunchedEffect(Unit) { webs.chooseSide = false }
    // The plans as they stand, never a copy of the page's own: another device's may come while it is open (B333).
    val opened = remember(me.entry.id) { webs.sidingOf(me, state) }
    val siding by remember(me.entry.id) { derivedStateOf { webs.plansOf(me.entry.id) ?: opened } }
    var turn by remember { mutableStateOf(Turn.FIRST) }
    val opponents = if (web == null) emptyList() else decks.filter { it.entry.id != me.entry.id }
    // Matchups against no deck of this web: a legacy plan, one the deck brought from elsewhere,
    // or — for a deck sided on its own — every one it has, made here by name (1.0.42).
    val loose = siding.matchups.filter { m -> opponents.none { siding.against(it.entry.id, it.entry.name) == m } }
    // Every deck of the library: a matchup made by name may be linked to one, whose list and plan it then shows.
    var library by remember { mutableStateOf<List<StoredDeck>>(emptyList()) }
    LaunchedEffect(me.entry.id, reload, webs.revision) { library = webs.libraryDecks() }
    fun linked(m: Matchup?): StoredDeck? = m?.deckId?.let { id -> decks.firstOrNull { it.entry.id == id } ?: library.firstOrNull { it.entry.id == id } }
    var chosen by remember(me.entry.id) {
        mutableStateOf(webs.sidingAgainst?.takeIf { a -> a == COVERAGE || opponents.any { it.entry.id == a } || loose.any { "m:${it.id}" == a } } ?: opponents.firstOrNull()?.entry?.id ?: loose.firstOrNull()?.let { "m:${it.id}" })
    }
    // What was chosen may be gone: a matchup Ai or another device took away left the page on nobody, and a card sided there
    // made a plan against a deck with no name (B770).
    val selected = chosen?.takeIf { a -> a == COVERAGE || opponents.any { it.entry.id == a } || siding.byId(a.removePrefix("m:")) != null }
        ?: opponents.firstOrNull()?.entry?.id ?: siding.matchups.firstOrNull()?.let { "m:${it.id}" }
    val opponent = opponents.firstOrNull { it.entry.id == selected }
    val matchup: Matchup? = opponent?.let { siding.against(it.entry.id, it.entry.name) } ?: siding.byId(selected?.removePrefix("m:"))
    val name = opponent?.entry?.name ?: matchup?.name ?: ""
    // The deck they play: the web's, or the one a matchup made here was linked to.
    val theirDeck = opponent ?: linked(matchup)

    fun save(next: DeckSiding) {
        webs.saveSiding(me.entry.id, next, state)
    }

    /** [change] to this matchup, made (and linked to the web deck) on its first edit. */
    fun edit(change: (Matchup) -> Matchup) {
        val base = matchup ?: Matchup("m-${Random.nextLong().toULong().toString(36)}", name)
        val linkedToWeb = if (opponent != null) base.copy(deckId = opponent.entry.id, name = opponent.entry.name) else base
        save(siding.put(change(linkedToWeb)))
    }

    fun plan(t: Turn) = matchup?.plan(t) ?: SidePlan()
    fun setPlan(t: Turn, p: SidePlan) = edit { it.withPlan(t, p) }

    // The Side Deck across the field (Phase G, G.6): every opponent with its share and its matchup, the web's then the rest.
    val coverage = remember(siding, myDeck, opponents, loose, web?.entries, state.index) {
        val field = opponents.map { o -> SideCoverage.Opponent(o.entry.name, web?.entry(o.entry.id)?.share ?: 0, siding.against(o.entry.id, o.entry.name)) } +
            loose.map { m -> SideCoverage.Opponent(m.name, 0, m) }
        SideCoverage.of(myDeck, field) { id -> state.index.byId(id)?.isExtraDeck }
    }
    // Each copy's note on the board (Phase G, G.6): Shootout's worth for the turn after siding, when its results on page 09
    // are this matchup's, and the playbook's cards it calls dead against this opponent.
    val holders = LocalEffectsHolders.current
    val dead by produceState(emptySet<String>(), me.entry.id, name) {
        value = withContext(Dispatchers.IO) {
            holders?.ai?.playbook(me.entry.id)?.entries.orEmpty()
                .filter { p -> (p.kind == Play.Kind.CARD || p.kind == Play.Kind.MATCHUP) && name.isNotBlank() &&
                    (p.against.contains(name, ignoreCase = true) || "${p.title} ${p.body}".contains(name, ignoreCase = true)) &&
                    Regex("""\bdead\b""", RegexOption.IGNORE_CASE).containsMatchIn("${p.title} ${p.body}") }
                .flatMap { it.cards }.map { it.trim().lowercase() }.toSet()
        }
    }
    val worth = holders?.takeIf { it.shootoutStarted }?.shootout?.let { sh ->
        sh.results?.takeIf { sh.readDeck == me.entry.id && sh.opponentId != null && sh.opponentId == opponent?.entry?.id }
    }
    val copyNote: (CardId) -> String? = { id ->
        val canonical = CardIdentity.canonical(id, state.index::byId).value
        val stratum = if (turn == Turn.FIRST) Stratum.SIDED_FIRST else Stratum.SIDED_SECOND
        val cell = worth?.cards?.firstOrNull { it.card == canonical }?.cells?.let { it[stratum] ?: it[if (turn == Turn.FIRST) Stratum.G1_FIRST else Stratum.G1_SECOND] }
        val points = cell?.takeIf { it.trials > 0 }?.let { ShootoutWords.points(it.estimate.value) }
        val isDead = state.index.byId(id)?.name?.lowercase()?.let { it in dead } == true
        listOfNotNull(points, "dead".takeIf { isDead }).joinToString(" · ").ifEmpty { null }
    }
    // What the plan does to the deck's questions, per turn (Phase G, G.6): the odds before and after siding.
    val questions = remember(me.entry.id, me.extended, state.deckId, state.goals, state.groups) {
        if (state.deckId == me.entry.id) state.goals to state.groups
        else DeckGroupsCodec.read(me.extended).let { it.goals to it.groups }
    }
    fun effect(t: Turn): String? {
        val p = plan(t)
        val (goals, groups) = questions
        if (!p.sided || goals.goals.isEmpty()) return null
        val after = SidingMath.postSide(myDeck, p) { state.index.byId(it)?.isExtraDeck == true }
        return goals.goals.take(2).mapNotNull { g ->
            val before = runCatching { GoalCount.odds(g, myDeck.main, groups, state::nameOf) }.getOrNull() ?: return@mapNotNull null
            val now = runCatching { GoalCount.odds(g, after.main, groups, state::nameOf) }.getOrNull() ?: return@mapNotNull null
            val (b, a) = if (t == Turn.FIRST) before.first to now.first else before.second to now.second
            "${g.name.ifBlank { "A question" }} ${pctBare(b)} → ${pctBare(a)}"
        }.joinToString(" · ").ifEmpty { null }
    }

    // Shootout's "Side it out" (Phase G, G.4): the turn the card was called in, one copy of it marked out there.
    LaunchedEffect(webs.sidingOut, selected) {
        webs.sidingOut?.let { (t, card) ->
            webs.sidingOut = null
            turn = t
            val p = plan(t)
            if (p.outCount(card) < myDeck.main.count { it == card }) setPlan(t, p.plusOut(card))
        }
    }

    // An opponent made or changed here (1.0.42): a name and three cards, its decklist linked later.
    var creating by remember { mutableStateOf(webs.newOpponent != null) }
    var changing by remember { mutableStateOf<Matchup?>(null) }
    fun remove(m: Matchup) {
        val at = siding.matchups.indexOfFirst { it.id == m.id }
        save(siding.remove(m.id))
        chosen = opponents.firstOrNull()?.entry?.id ?: siding.matchups.firstOrNull()?.let { "m:${it.id}" }
        neue.note = com.kaiharimoto.neue.Note("Removed “${m.name}”", action = "Undo") {
            // This one alone, where it stood: another device's plans may have come since (B333).
            val now = siding.matchups
            if (at >= 0 && now.none { it.id == m.id }) save(siding.copy(matchups = now.toMutableList().apply { add(at.coerceAtMost(now.size), m) }))
            chosen = "m:${m.id}"
        }
    }
    /** The library's decks to link a matchup made here to (1.0.49: a button, no longer inside a ⋯ menu). */
    fun linkMenu(m: Matchup, at: Offset) {
        val choices = library.filter { it.entry.id != me.entry.id }.sortedBy { it.entry.name.lowercase() }
        neue.menu = MenuSpec(at, if (choices.isEmpty()) {
            listOf(MenuEntry("No other decks in the library", enabled = false) {})
        } else {
            choices.map { d -> MenuEntry(d.entry.name, chosen = d.entry.id == m.deckId) { save(siding.put(m.copy(deckId = d.entry.id))) } }
        })
    }
    val art = neue.prefs.sidingView != NeuePreferences.SIDING_LIST

    Column(Modifier.fillMaxSize()) {
        val arts = LocalArt.current
        val custom = LocalCustomArt.current
        val scope = androidx.compose.runtime.rememberCoroutineScope()
        var making by remember { mutableStateOf(false) }
        // The guide reads every deck a matchup names: the web's, and any linked from the library.
        val named = decks + library.filter { lib -> decks.none { it.entry.id == lib.entry.id } && siding.matchups.any { it.deckId == lib.entry.id } }
        SidingBar(webs, web, decks, me, onBack, neue, making) {
            making = true
            scope.launch {
                try {
                    GuideExport.deliver(webs, web, named, me, state, neue, arts, custom)
                } finally {
                    making = false
                }
            }
        }
        Space(height = NuGrid.unit * 3)
        creating.takeIf { it }?.let {
            OpponentDialog(null, state, { creating = false; webs.newOpponent = null }, typed = webs.newOpponent.orEmpty()) { n, covers ->
                webs.newOpponent = null
                val made = Matchup("m-${Random.nextLong().toULong().toString(36)}", n, covers = covers)
                save(siding.put(made))
                chosen = "m:${made.id}"
                creating = false
            }
        }
        changing?.let { m ->
            OpponentDialog(m, state, { changing = null }) { n, covers ->
                // Its plans as they are now: Ai or another device may have changed them while this was open (B1311).
                save(siding.put((siding.byId(m.id) ?: m).copy(name = n, covers = covers)))
                changing = null
            }
        }
        if (opponents.isEmpty() && loose.isEmpty()) {
            EmptyState(
                "No matchups yet.",
                if (web == null) {
                    "Add the decks you expect to face: a name and three cards to know each by. Side against it here, and link its decklist later if you get one."
                } else {
                    "Add the decks you expect to face to ${web.name}, or add one here by its name and three cards."
                },
                Modifier.verticalScroll(rememberScrollState()),
            ) { Action("New opponent", { creating = true }, primary = true) }
            return@Column
        }
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val wide = maxWidth >= 1100.dp
            // A phone on its side is wide but short: the one scrolling column, or the board's cards came out 18 wide.
            val narrow = phone || maxWidth < 700.dp
            val theirs: @Composable (Modifier) -> Unit = { modifier ->
                TheirPlan(webs, theirDeck, me, turn, state, neue, web != null, art, modifier, unlinked = name.takeIf { theirDeck == null }) { webs.side(it, me.entry.id) }
            }
            val showExtra = neue.prefs.sidingExtra
            val onShowExtra: (Boolean) -> Unit = { v -> neue.update { it.copy(sidingExtra = v) } }
            val showTheirs = neue.prefs.sidingTheirs
            // The deck's own groups — the builder's, live, when it has the deck open — on the board as the builder shows them.
            val myGroups = if (state.deckId == me.entry.id) state.groups else remember(me.extended, me.entry.deck, state.index) {
                // Over every printing the deck holds (Phase B), as the builder's own groups are.
                val d = me.entry.deck
                DeckGroupsCodec.read(me.extended).groups.projectedOnto(d.main + d.extra + d.side) { CardIdentity.canonical(it, state.index::byId) }
            }
            val grouping = BoardGroups(
                myGroups,
                neue.prefs.sidingGroups,
                neue.prefs.sidingArranged,
                onToggle = { neue.update { it.copy(sidingGroups = !it.sidingGroups) } },
                // Chosen with the groups off, an arrangement brings them out, as the builder's does.
                onArrange = { a -> neue.update { it.copy(sidingArrangement = a.name, sidingGroups = true) } },
            )
            // Who, the note and the two turns' plans: above the deck to side from.
            val plans: @Composable () -> Unit = {
                if (narrow) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        opponents.forEach { o ->
                            val m = siding.against(o.entry.id, o.entry.name)
                            Tag(o.entry.name, selected == o.entry.id, { chosen = o.entry.id }, count = marks(m), caption = "Side")
                        }
                        loose.forEach { m -> Tag(m.name, selected == "m:${m.id}", { chosen = "m:${m.id}" }, count = marks(m), caption = "Side") }
                        Tag("+ Opponent", false, { creating = true }, caption = "New")
                        Tag("Coverage", selected == COVERAGE, { chosen = COVERAGE }, count = coverage.deadCopies.takeIf { it > 0 }?.let { "$it dead" }, caption = "Open")
                    }
                }
                val own = matchup?.takeIf { opponent == null }
                OpponentHeader(
                    theirDeck,
                    matchup?.covers.orEmpty(),
                    name,
                    state,
                    neue,
                    actions = own?.let { m ->
                        OpponentActions(
                            decklist = linked(m)?.entry?.name,
                            onEdit = { changing = m },
                            onLink = { at -> linkMenu(m, at) },
                            onUnlink = { save(siding.put(m.copy(deckId = null))) },
                            onRemove = { remove(m) },
                        )
                    },
                )
                PlanNote(matchup?.note.orEmpty(), { note -> edit { it.copy(note = note) } }, "The matchup: how it plays, what matters, what to hold.")
                if (narrow) {
                    Choice.row(turn, Turn.entries, { it.title }, { turn = it })
                    TurnColumn(turn, plan(turn), true, state, myDeck, art, { setPlan(turn, it) }, {}, effect = effect(turn))
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Turn.entries.forEach { t ->
                            TurnColumn(t, plan(t), t == turn, state, myDeck, art, { setPlan(t, it) }, { turn = t }, Modifier.weight(1f), effect = effect(t))
                        }
                    }
                }
            }
            // The Side Deck across the field (Phase G, G.6), in the matchup's place; on a phone under the matchups' tags.
            val coveragePanel: @Composable (Modifier) -> Unit = { modifier ->
                val write: (String) -> Unit = { n ->
                    chosen = opponents.firstOrNull { it.entry.name == n }?.entry?.id ?: loose.firstOrNull { it.name == n }?.let { "m:${it.id}" } ?: selected
                }
                if (narrow) {
                    CoveragePanel(
                        coverage, state, phone = true, onWrite = write, modifier = modifier, choose = holders?.let { { choosing = true } },
                        above = {
                            FlowRow(Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                opponents.forEach { o -> Tag(o.entry.name, false, { chosen = o.entry.id }, count = marks(siding.against(o.entry.id, o.entry.name)), caption = "Side") }
                                loose.forEach { m -> Tag(m.name, false, { chosen = "m:${m.id}" }, count = marks(m), caption = "Side") }
                                Tag("Coverage", true, {}, caption = "Open")
                            }
                        },
                    )
                } else {
                    CoveragePanel(coverage, state, phone = false, onWrite = write, modifier = modifier, choose = holders?.let { { choosing = true } })
                }
            }
            val matchupBody: @Composable (Modifier) -> Unit = { modifier ->
                if (narrow) {
                    // A phone: one page that scrolls, the deck's sections stacked under the plans.
                    val scroll = rememberScrollState()
                    Box(modifier) {
                        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 16.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                            plans()
                            CompositionLocalProvider(LocalCopyNote provides copyNote) {
                                SidingBoard(
                                    myDeck, plan(turn), turn, state, showExtra, onShowExtra, grouping = grouping,
                                    toBuilder = holders?.let { h -> { h.openDeck(me.entry.id) } },
                                ) { setPlan(turn, it) }
                            }
                            if (showTheirs) theirs(Modifier.fillMaxWidth())
                        }
                        ScrollbarFor(scroll)
                    }
                } else {
                    // The desk (1.0.51, kai: "have the main deck all fit in the screen without needing to
                    // scroll"): the plans take what they need, up to half the height, and scroll on their
                    // own past it; the deck to side from fills the rest, fitted whole, the Side Deck beside it.
                    BoxWithConstraints(modifier) {
                        val limit = maxHeight * 0.5f
                        Column(Modifier.fillMaxSize()) {
                            val scroll = rememberScrollState()
                            // The plans' own height, measured, so the board gets every pixel they leave (the
                            // scrollbar alone would stretch the box to its cap).
                            val density = androidx.compose.ui.platform.LocalDensity.current
                            var natural by remember { mutableStateOf(limit) }
                            Box(Modifier.fillMaxWidth().height(minOf(natural, limit))) {
                                Column(
                                    Modifier
                                        .fillMaxWidth()
                                        .verticalScroll(scroll)
                                        .onSizeChanged { natural = with(density) { it.height.toDp() } }
                                        .padding(start = 24.dp, end = 24.dp, top = 16.dp, bottom = 12.dp),
                                    verticalArrangement = Arrangement.spacedBy(16.dp),
                                ) {
                                    plans()
                                    if (!wide && showTheirs) theirs(Modifier.fillMaxWidth())
                                }
                                ScrollbarFor(scroll)
                            }
                            Space(height = NuGrid.unit * 3)
                            CompositionLocalProvider(LocalCopyNote provides copyNote) {
                                SidingBoard(
                                    myDeck, plan(turn), turn, state, showExtra, onShowExtra,
                                    Modifier.weight(1f).padding(start = 24.dp, end = 24.dp, top = 12.dp, bottom = 12.dp),
                                    fit = true,
                                    grouping = grouping,
                                ) { setPlan(turn, it) }
                            }
                        }
                    }
                }
            }
            val body: @Composable (Modifier) -> Unit = { modifier -> if (selected == COVERAGE) coveragePanel(modifier) else matchupBody(modifier) }
            if (narrow) {
                body(Modifier.fillMaxSize())
            } else {
                Row(Modifier.fillMaxSize()) {
                    MatchupList(opponents, loose, siding, selected, web != null, { chosen = it }, { creating = true }, Modifier.width(224.dp).fillMaxHeight(), coverage.deadCopies)
                    body(Modifier.weight(1f).fillMaxHeight())
                    if (wide && showTheirs && selected != COVERAGE) {
                        Space(width = NuGrid.pane)
                        val scroll = rememberScrollState()
                        Box(Modifier.width(320.dp).fillMaxHeight()) {
                            Column(Modifier.fillMaxSize().verticalScroll(scroll)) { theirs(Modifier.fillMaxWidth()) }
                            ScrollbarFor(scroll)
                        }
                    }
                }
            }
        }
    }
    // Over the page, as the last thing drawn (G2.2).
    if (choosing && holders != null) SideChoiceDialog(holders, me) { choosing = false }
}

/** A matchup's two marks, going first then second, in the family's own glyphs: • sided with a reason, · sided, – not yet. */
private fun marks(m: Matchup?): String = if (m == null) "– –" else "${markOf(m, Turn.FIRST)} ${markOf(m, Turn.SECOND)}"

/** A turn's mark as [Matchup.mark] reads it, in a glyph the family has: its squares are not in Instrument Sans. */
private fun markOf(m: Matchup, turn: Turn): Char {
    val p = m.plan(turn)
    return when {
        p.sided && p.note.isNotBlank() -> '•'
        p.sided -> '·'
        else -> '–'
    }
}

/** Back to the web, and which deck is being sided — or, for a deck sided on its own, its name. */
@Composable
private fun SidingBar(webs: Webs, web: DeckWeb?, decks: List<StoredDeck>, me: StoredDeck, onBack: (() -> Unit)?, neue: NeueState, making: Boolean, onGuide: () -> Unit) {
    val phone = LocalPhone.current
    var asAt by remember { mutableStateOf(Offset.Zero) }
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        if (web != null && onBack != null) Action("← ${web.name.ifBlank { "The web" }}", onBack)
        Label("Siding as")
        if (web != null) {
            val mine = web.entry(me.entry.id)?.mine == true
            Action(
                "${if (mine) "★ " else ""}${me.entry.name}",
                {
                    // Yours first: the decks you side as.
                    val ordered = decks.sortedByDescending { web.entry(it.entry.id)?.mine == true }
                    neue.menu = MenuSpec(asAt, ordered.map { d ->
                        val star = web.entry(d.entry.id)?.mine == true
                        MenuEntry("${if (star) "★ " else ""}${d.entry.name}", chosen = d.entry.id == me.entry.id) { webs.side(d.entry.id) }
                    })
                },
                Modifier.onGloballyPositioned { asAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) },
                // The other decks of the web are a press away (NEUE-UI §6.5 B).
                opens = true,
            )
        } else {
            // A deck on its own (1.0.42): the one in the builder, by name, in Medium ("this one").
            Words(me.entry.name, medium = true, maxLines = 1)
        }
        Choice.row(
            neue.prefs.sidingView,
            listOf(NeuePreferences.SIDING_ART, NeuePreferences.SIDING_LIST),
            { if (it == NeuePreferences.SIDING_LIST) "List" else "Art" },
            { v -> neue.update { it.copy(sidingView = v) } },
        )
        GuideButton(making, onGuide)
        // Their plan against you, on its own switch (2026-10, kai: "a toggled feature so we have
        // more space"): off, the deck to side from has its column.
        Tip(if (neue.prefs.sidingTheirs) "Hide their plan: more room for the deck" else "Show how the opponent sides against you, beside the deck") {
            Toggle(neue.prefs.sidingTheirs, { neue.update { it.copy(sidingTheirs = !it.sidingTheirs) } }, name = "How they side", bar = true)
        }
        if (!phone) {
            Words(if (LocalTouchFirst.current) "Tap a card in the deck to side it; tap it again to take it back."
                else "Pick a turn, then click a card in the deck below to side it out or in. Click it again to take it back.", quiet = true)
        }
    }
}

/** The guide as a PDF: every matchup, both turns and their plans, to print or send. */
@Composable
internal fun GuideButton(making: Boolean, onGuide: () -> Unit) {
    Action(
        if (making) "Making the guide…" else "Siding guide · PDF",
        onGuide,
        primary = true,
        enabled = !making,
        reason = "The guide is being made",
    )
}

/** Every opponent: the web's other decks, then the matchups made by name (1.0.42), and a way to make one. */
@Composable
private fun MatchupList(
    opponents: List<StoredDeck>,
    loose: List<Matchup>,
    siding: DeckSiding,
    selected: String?,
    inWeb: Boolean,
    onSelect: (String) -> Unit,
    onNew: () -> Unit,
    modifier: Modifier,
    deadCopies: Int = 0,
) {
    val scroll = rememberScrollState()
    Box(modifier) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 12.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            // The Side Deck across them all (Phase G, G.6).
            MatchupRow("Side Deck coverage", if (deadCopies > 0) "$deadCopies dead" else "", selected == COVERAGE) { onSelect(COVERAGE) }
            Label("Matchups", Modifier.padding(start = 8.dp, top = 12.dp, bottom = 8.dp))
            opponents.forEach { o ->
                MatchupRow(o.entry.name, marks(siding.against(o.entry.id, o.entry.name)), selected == o.entry.id) { onSelect(o.entry.id) }
            }
            if (loose.isNotEmpty()) {
                if (inWeb) Label("Not in this web", Modifier.padding(start = 8.dp, top = 12.dp, bottom = 6.dp), quiet = true)
                loose.forEach { m -> MatchupRow(m.name, marks(m), selected == "m:${m.id}") { onSelect("m:${m.id}") } }
            }
            Action("New opponent", onNew, Modifier.padding(top = 8.dp))
            Words("The marks: going first, then second. • sided with a reason, · sided, – not yet.", Modifier.padding(start = 8.dp, top = 12.dp, end = 8.dp), quiet = true)
        }
        ScrollbarFor(scroll)
    }
}

@Composable
private fun MatchupRow(name: String, marks: String, on: Boolean, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHotAsState()
    Row(
        Modifier
            .fillMaxWidth()
            .height(if (LocalTouchFirst.current) 44.dp else NuGrid.line + NuGrid.unit * 2)
            .hoverable(source)
            .cursorPointer(caption = if (on) null else "Side")
            .clickable(interactionSource = source, indication = null, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FocusMark(on, Modifier.padding(end = NuGrid.unit * 2))
        Words(name, Modifier.weight(1f), medium = on, maxLines = 1)
        Label(marks, quiet = !on)
    }
}

/** What a matchup made here can do (1.0.49, kai: buttons, not a ⋯ menu — "we have an abundance of UI space"). */
private class OpponentActions(
    val decklist: String?,
    val onEdit: () -> Unit,
    val onLink: (Offset) -> Unit,
    val onUnlink: () -> Unit,
    val onRemove: () -> Unit,
)

/**
 * Who this is against: their faces — their deck's, else the three cards the matchup was
 * made with — and their name; for a matchup made here (1.0.42), its actions as buttons.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OpponentHeader(opponent: StoredDeck?, covers: List<CardId>, name: String, state: DeckBuilderState, neue: NeueState, actions: OpponentActions?) {
    var at by remember { mutableStateOf(Offset.Zero) }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            val faces = if (opponent != null) remember(opponent.entry.deck, state.index) { faces(opponent, neue, state) } else covers.mapNotNull(state.index::byId)
            if (faces.isNotEmpty()) {
                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    faces.forEach { NeueCard(it, Modifier.size(34.dp, 50.dp), foil = "off") }
                }
            }
            Column(Modifier.weight(1f, fill = false)) {
                Title("vs $name", maxLines = 2)
                if (actions != null) Words(actions.decklist?.let { "Decklist: $it" } ?: "No decklist linked", quiet = true)
            }
        }
        if (actions != null) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Action("Name and cards", actions.onEdit, opens = true)
                Action(
                    if (actions.decklist == null) "Link a decklist" else "Change decklist",
                    { actions.onLink(at) },
                    Modifier.onGloballyPositioned { at = it.boundsInWindow().bottomLeft + Offset(0f, 4f) },
                    opens = true,
                )
                if (actions.decklist != null) Action("Unlink", actions.onUnlink)
                Action("Remove", actions.onRemove)
            }
        }
    }
}

/** A deck's faces: its chosen covers, else its three most-played main-deck cards. */
internal fun faces(stored: StoredDeck, neue: NeueState, state: DeckBuilderState): List<Card> {
    val deck = stored.entry.deck
    val covers = neue.prefs.covers[stored.entry.id].orEmpty()
    val ids = if (covers.isNotEmpty()) {
        DeckCovers.shown(covers, deck)
    } else {
        deck.main.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }.map { it.key }.take(DeckCovers.MAX)
    }
    return ids.mapNotNull(state.index::byId)
}

/** One turn: its balance, what goes out and what comes in, and why. */
@Composable
private fun TurnColumn(
    turn: Turn,
    plan: SidePlan,
    active: Boolean,
    state: DeckBuilderState,
    deck: Deck,
    art: Boolean,
    onPlan: (SidePlan) -> Unit,
    onPick: () -> Unit,
    modifier: Modifier = Modifier,
    /** What the plan does to the deck's questions this turn: "Opens 57 → 64" (Phase G, G.6). */
    effect: String? = null,
) {
    Column(modifier) {
        Row(
            Modifier
                .fillMaxWidth()
                .height(NuGrid.line + NuGrid.unit * 4)
                .cursorPointer(caption = if (active) null else "Side this turn")
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = onPick),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FocusMark(active, Modifier.padding(end = NuGrid.unit * 2))
            Words(turn.title, Modifier.weight(1f), medium = active, quiet = !active, maxLines = 1)
            Label("${plan.out.size} out · ${plan.into.size} in · ${SidingMath.balanceWords(plan)}", quiet = !active)
        }
        effect?.let { Words(it, Modifier.padding(top = NuGrid.unit), maxLines = 2) }
        Row(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit * 3), horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            if (art) {
                PlanArt("Out", SidingMath.counted(plan.out), state, deck, strong = false, Modifier.weight(1f)) { onPlan(plan.minusOut(it)) }
                PlanArt("In", SidingMath.counted(plan.into), state, deck, strong = true, Modifier.weight(1f)) { onPlan(plan.minusIn(it)) }
            } else {
                PlanList("Out", SidingMath.counted(plan.out), state, deck, strong = false, Modifier.weight(1f)) { onPlan(plan.minusOut(it)) }
                PlanList("In", SidingMath.counted(plan.into), state, deck, strong = true, Modifier.weight(1f)) { onPlan(plan.minusIn(it)) }
            }
        }
        Box(Modifier.padding(bottom = NuGrid.unit * 3)) {
            PlanNote(plan.note, { onPlan(plan.copy(note = it)) }, "Why: what this turn is afraid of, what it is for.")
        }
    }
}

/** A list of copies, a row a card: a click takes one copy back. */
@Composable
private fun PlanList(
    title: String,
    counted: List<Pair<CardId, Int>>,
    state: DeckBuilderState,
    deck: Deck,
    strong: Boolean,
    modifier: Modifier,
    onTakeBack: (CardId) -> Unit,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label(title)
        if (counted.isEmpty()) Words("Nothing yet", quiet = true)
        counted.forEach { (id, n) ->
            val card = state.index.byId(id)
            // A copy the deck no longer holds: the plan is older than the deck.
            val gone = if (strong) n > SidingMath.inOf(deck, id) else n > SidingMath.outOf(deck, id)
            val source = remember { MutableInteractionSource() }
            val hovered by source.collectIsHotAsState()
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = if (LocalTouchFirst.current) 40.dp else 30.dp)
                    .hoverable(source)
                    .cursorPointer(caption = "Take back")
                    .clickable(interactionSource = source, indication = null) { onTakeBack(id) }
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                // A copy the deck no longer holds is said, quiet, never struck through (NEUE-UI §1: no lines).
                Words(
                    (card?.name ?: "#${id.value}") + if (gone) " · no longer in the deck" else "",
                    Modifier.weight(1f),
                    quiet = gone,
                    maxLines = 2,
                )
                Label("×$n")
            }
        }
    }
}

/**
 * The same list as pictures (1.0.49, kai: "Art mode would only display cards per copy, not
 * using a quantity tag"): a card for every copy, five to a row, a click taking that copy back.
 * A copy the deck no longer holds is dimmed, and the head says how many.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PlanArt(
    title: String,
    counted: List<Pair<CardId, Int>>,
    state: DeckBuilderState,
    deck: Deck,
    strong: Boolean,
    modifier: Modifier,
    onTakeBack: (CardId) -> Unit,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // Copies the deck no longer holds: said in the head, in words, where a struck rule marked each one.
        val goneCopies = counted.sumOf { (id, n) -> (n - if (strong) SidingMath.inOf(deck, id) else SidingMath.outOf(deck, id)).coerceAtLeast(0) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Label(title)
            Label(counted.sumOf { it.second }.toString(), quiet = true)
            if (goneCopies > 0) Label("$goneCopies no longer in the deck", quiet = true)
        }
        if (counted.isEmpty()) Words("Nothing yet", quiet = true)
        else BoxWithConstraints(Modifier.fillMaxWidth()) {
            val gap = 4.dp
            val width = ((maxWidth - gap * 4) / 5).coerceAtMost(72.dp)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(gap), verticalArrangement = Arrangement.spacedBy(gap)) {
                counted.forEach { (id, n) ->
                    val held = if (strong) SidingMath.inOf(deck, id) else SidingMath.outOf(deck, id)
                    val card = state.index.byId(id)
                    repeat(n) { k ->
                        val gone = k >= held
                        // No frame: what comes in is the card as it is, what goes out and what is gone dimmed.
                        Box(
                            Modifier
                                .width(width)
                                .aspectRatio(CARD_RATIO)
                                .cursorPointer(caption = if (gone) "Take back · no longer in the deck" else "Take back")
                                .muClickable { onTakeBack(id) },
                        ) {
                            if (card != null) {
                                NeueCard(card, Modifier.fillMaxSize(), format = state.format, limits = state.limits, foil = "off", dimmed = gone || !strong)
                            } else {
                                Label("#${id.value}", Modifier.align(Alignment.Center), quiet = true)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A note, written where it is read. */
@Composable
private fun PlanNote(value: String, onChange: (String) -> Unit, placeholder: String) {
    NotesField(value, onChange, placeholder)
}

/**
 * How the opponent sides against this deck, from their own plan in the web:
 * for the turn that answers the one being sided. What they bring in is what
 * you will face, so it is large; what they take out is less to play around,
 * so it is small and struck.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TheirPlan(
    webs: Webs,
    opponent: StoredDeck?,
    me: StoredDeck,
    turn: Turn,
    state: DeckBuilderState,
    neue: NeueState,
    inWeb: Boolean,
    art: Boolean,
    modifier: Modifier,
    /** The matchup's name when it has no decklist: the field's lists of that name draft how it sides (Phase G, G.6). */
    unlinked: String? = null,
    onSideAs: (String) -> Unit,
) {
    Column(modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (opponent == null) {
            Label("How they side against you")
            Words(if (inWeb) "Only a deck of this web, or a matchup linked to a decklist, can show its own plan against you."
                else "Link this matchup to a decklist (Link a decklist, beside its name) to see how it sides against you.", quiet = true)
            // A draft from the field last read: what lists of that strategy keep in their Side Decks — not a plan against you.
            val field = LocalEffectsHolders.current?.field?.read
            val strategy = unlinked?.trim()?.takeIf { it.length >= 3 }?.let { n ->
                field?.profile?.strategies?.firstOrNull { it.name.equals(n, ignoreCase = true) }
                    ?: field?.profile?.strategies?.firstOrNull { it.name.contains(n, ignoreCase = true) || n.contains(it.name, ignoreCase = true) }
            }
            if (strategy != null && strategy.side.isNotEmpty()) {
                val drafted = strategy.side.take(6).map { it.card to kotlin.math.round(it.mean).toInt().coerceAtLeast(1) }
                CardGrid("They may bring in", "drafted from ${strategy.lists} ${strategy.name} lists' Side Decks", drafted, state, columns = 3, struck = false, art = art)
                Words(strategy.side.take(6).joinToString(" · ") { "${state.index.byId(it.card)?.name ?: "#${it.card.value}"} ${FieldWords.pct(it.share)}" } + ". A draft: what those lists side, not how they side against you.", quiet = true)
            }
        } else {
            val name = opponent.entry.name
            val theirs = webs.sidingOf(opponent, state)
            val plan = theirs.against(me.entry.id, me.entry.name)?.plan(turn.theirs)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Label("How $name sides against you")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words(if (turn == Turn.FIRST) "You go first" else "You go second", medium = true)
                    Words("→")
                    Words(if (turn.theirs == Turn.FIRST) "They go first" else "They go second")
                }
                Words("Follows the turn you are siding.", quiet = true)
            }
            if (plan == null || !plan.sided && plan.note.isBlank()) {
                Words("$name has no plan against you for this turn yet.", quiet = true)
                Action("Side as $name", { onSideAs(opponent.entry.id) })
            } else {
                CardGrid("They bring in", "what you will face", SidingMath.counted(plan.into), state, columns = 3, struck = false, art = art)
                CardGrid("They take out", "less to play around", SidingMath.counted(plan.out), state, columns = 4, struck = true, art = art)
                if (plan.note.isNotBlank()) {
                    Words("“${plan.note}”")
                }
            }
            // Their deck, by its groups: what they play, in the words they sorted it with.
            val groups = remember(opponent, state.deckId) { DeckGroupsCodec.read(webs.extendedOf(opponent, state)).groups }
            if (groups.groups.isNotEmpty()) {
                Space(height = NuGrid.unit * 3)
                Label("$name, by its groups")
                val deck = webs.deckOf(opponent, state)
                groups.ordered().forEach { g ->
                    // By card, whatever printing their list holds (Phase B).
                    val names = (deck.main + deck.extra).filter { (groups.groupOf(it) ?: groups.groupOf(CardIdentity.canonical(it, state.index::byId))) == g.id }
                        .mapNotNull { state.index.byId(it)?.name }.distinct()
                    // The group by its name: a list of names in words, no swatch (their colours are their builder's).
                    Words("${g.name} · ${names.joinToString(" · ").ifEmpty { "no cards" }}")
                }
            }
        }
    }
}

/**
 * Cards as pictures in a grid: what the opponent brings in or takes out. In list mode each
 * card once with its count and name; in art mode (1.0.49) a picture for every copy, and
 * neither — the picture is the name.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CardGrid(title: String, caption: String, grouped: List<Pair<CardId, Int>>, state: DeckBuilderState, columns: Int, struck: Boolean, art: Boolean) {
    val counted = if (art) grouped.flatMap { (id, n) -> List(n) { id to 1 } } else grouped
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // Its label above what it names, the caption under it (NEUE-UI §6.11).
        Column {
            Label(title)
            Words(caption, quiet = true)
        }
        if (counted.isEmpty()) Words("Nothing", quiet = true)
        counted.chunked(columns).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { (id, n) ->
                    val card = state.index.byId(id)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        // No frame and no badge: what they take out is dimmed and its words quiet; the count is words under it.
                        Box(Modifier.fillMaxWidth().aspectRatio(CARD_RATIO)) {
                            if (card != null) NeueCard(card, Modifier.fillMaxSize(), foil = "off", dimmed = struck)
                        }
                        if (!art) Label("×$n ${card?.name ?: "#${id.value}"}", quiet = struck, maxLines = 3)
                    }
                }
                repeat(columns - row.size) { Box(Modifier.weight(1f)) }
            }
        }
    }
}

/** The siding editor's selection for the Side Deck across the field (Phase G, G.6), beside the matchups' ids. */
private const val COVERAGE = "coverage"

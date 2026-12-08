package com.kaiharimoto.neue.prep

import androidx.compose.ui.text.style.TextAlign
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.cursor.cursorPointer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.key
import androidx.compose.ui.semantics.Role
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.shell.barClaim
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckValidator
import com.kaiharimoto.mastertool.core.deck.DeckRules
import androidx.compose.runtime.produceState
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.Backtest
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.mastertool.core.prep.Checklist
import com.kaiharimoto.mastertool.core.prep.Countdown
import com.kaiharimoto.mastertool.core.prep.DecklistSheet
import com.kaiharimoto.mastertool.core.prep.Decklists
import com.kaiharimoto.mastertool.core.prep.Drill
import com.kaiharimoto.mastertool.core.prep.EventCheck
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.Policy
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingMath
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.HRule
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MenuRow
import com.kaiharimoto.neue.kit.Meter
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuCheckbox
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.MuTabs
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.Stat
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.percent
import com.kaiharimoto.neue.pages.NotesField
import com.kaiharimoto.neue.pages.SidingBoard
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuType
import com.kaiharimoto.neue.web.Webs
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The Prep page's tabs, in the order an event is prepared for. */
enum class PrepTab(val title: String) {
    PLAN("Plan"),
    PRACTICE("Practice"),
    DRILLS("Drills"),
    DECKLIST("Decklist"),
    DAY("The day"),
}

/**
 * Tournament prep (1.0.50, `NEUE.md` §4l; kai: "do a research run and design the tournament
 * prep feature"). The page is shaped by the rules of the KDE-US Tournament Policy v2.5 that a
 * player prepares around: fifty-minute rounds where an unfinished match is a loss for both, the
 * loser of a duel choosing who goes first, siding card for card in under three minutes — and no
 * notes at the table, not even a siding plan, so the plans are drilled until they are known.
 *
 * - **Plan**: the event (date, tier, players, the web of the field, your deck, how the list is
 *   handed in), its countdown, what the policy means for it, and whether the deck is ready.
 * - **Practice**: test games logged in two clicks; the matchup table, the match win to expect
 *   against the field, the matchups at risk of time.
 * - **Drills**: a matchup and a turn, the plan hidden, side from memory against the clock.
 * - **Decklist**: our own sheet as a PDF, and the list as text to paste into registration.
 * - **The day**: what to bring, the rounds as they are played, and the record the cut needs.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PrepPage(prep: Prep, webs: Webs, state: DeckBuilderState, neue: NeueState, reload: Int, rulesOn: RulesOn? = null, mistakes: MistakeSource? = null) {
    val c = Mu.colors
    val phone = LocalPhone.current
    var library by remember { mutableStateOf<List<StoredDeck>>(emptyList()) }
    LaunchedEffect(reload, webs.revision) { library = webs.libraryDecks() }
    if (!prep.loaded) return
    val doc = prep.doc
    val event = prep.active
    if (event == null) {
        EmptyState(
            "No event yet.",
            "Add the event you are preparing for: its date, its size and the field you expect. Then practise against the field, drill your siding plans and print your decklist here.",
        ) { MuButton("New event", { newEvent(prep, webs, state) }, variant = BtnVariant.PRIMARY, icon = Icons.Plus) }
        return
    }
    val web = webs.library.byId(event.webId)
    val mine = library.firstOrNull { it.entry.id == event.deckId }
    // Board `08-prep`: on the desk the event's name is the bar's subject, its tabs stand after it and New event on the
    // right; the page starts with the event in one line.
    val inBar = !phone && barClaim(
        subject = event.name.ifBlank { "Untitled event" },
        actions = { Action("New event", { newEvent(prep, webs, state) }, opens = true, caption = "A new event, a fortnight out") },
        after = { Choice.row(prep.tab, PrepTab.entries, { it.title }, { prep.tab = it }, role = Role.Tab) },
    )
    Row(Modifier.fillMaxSize()) {
        if (!phone) {
            EventList(prep, event, { newEvent(prep, webs, state) }, inBar, Modifier.width(NuGrid.span(2) + NuGrid.margin).fillMaxHeight())
        }
        val scroll = rememberScrollState()
        Box(Modifier.weight(1f).fillMaxHeight()) {
            Column(
                Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (phone) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        doc.events.forEach { e -> Tag(e.name.ifBlank { "Untitled event" }, e.id == event.id, { prep.select(e.id) }, caption = "Open") }
                        Tag("+ Event", false, { newEvent(prep, webs, state) }, caption = "New")
                    }
                }
                EventHead(event, prep.today(), web, mine, inBar)
                // Five tabs run off a 360 dp phone: they scroll sideways (the red team, 2026-10).
                if (!inBar) Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
                    Choice.row(prep.tab, PrepTab.entries, { it.title }, { prep.tab = it }, role = Role.Tab)
                }
                when (prep.tab) {
                    PrepTab.PLAN -> PlanTab(prep, event, webs, web, mine, library, state, rulesOn)
                    PrepTab.PRACTICE -> PracticeTab(prep, event, webs, web, mine, library, state, neue)
                    PrepTab.DRILLS -> DrillsTab(prep, webs, mine, state, neue, mistakes)
                    PrepTab.DECKLIST -> DecklistTab(prep, event, webs, mine, state, neue)
                    PrepTab.DAY -> DayTab(prep, event, webs, web, library, state, neue)
                }
            }
            ScrollbarFor(scroll)
        }
    }
}

/** A new event, a fortnight out, on the web and deck in view: the likeliest start. */
private fun newEvent(prep: Prep, webs: Webs, state: DeckBuilderState) {
    val today = IsoDate.epochDay(prep.today()) ?: 0L
    val web = webs.selected
    val deck = web?.entries?.firstOrNull { it.mine }?.deckId ?: state.deckId
    prep.putEvent(PrepEvent(prep.newId("ev"), "New event", IsoDate.of(today + 14), webId = web?.id, deckId = deck))
    prep.tab = PrepTab.PLAN
}

@Composable
private fun EventList(prep: Prep, active: PrepEvent, onNew: () -> Unit, newInBar: Boolean, modifier: Modifier) {
    val scroll = rememberScrollState()
    Box(modifier) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(start = NuGrid.margin, top = NuGrid.margin)) {
            Label("Events")
            val today = prep.today()
            prep.doc.events.forEach { e ->
                key(e.id) {
                    val days = IsoDate.daysBetween(today, e.date)
                    val open = e.id == active.id
                    val name = e.name.ifBlank { "Untitled event" }
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = NuGrid.line)
                            .cursorPointer(caption = if (open) null else "Open", label = name)
                            .muClickable { prep.select(e.id) },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    ) {
                        Words(name, Modifier.weight(1f), quiet = !open, maxLines = 1)
                        days?.let { Label(if (it == 1L) "1 day" else if (it >= 0) "$it days" else "past", quiet = !open) }
                    }
                }
            }
            if (!newInBar) Action("New event", onNew, Modifier.padding(top = NuGrid.unit * 2), opens = true)
        }
        ScrollbarFor(scroll)
    }
}

@Composable
private fun EventHead(event: PrepEvent, today: String, web: DeckWeb?, mine: StoredDeck?, nameInBar: Boolean) {
    val days = IsoDate.daysBetween(today, event.date)
    Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
        if (!nameInBar) Title(event.name.ifBlank { "Untitled event" }, maxLines = 2)
        Label(
            listOfNotNull(
                event.date.takeIf { it.isNotBlank() },
                days?.let(IsoDate::words),
                "Tier ${event.tier}",
                event.attendance.takeIf { it > 0 }?.let { "$it players" },
                web?.name?.let { "field: $it" },
                mine?.entry?.name?.let { "deck: $it" },
            ).joinToString(" · "),
            maxLines = 2,
        )
    }
}

// ---------------------------------------------------------------- Plan

private val TIERS = listOf(1, 2, 3, 4)
private fun tierName(t: Int) = when (t) {
    1 -> "1 · Locals"
    2 -> "2 · Regional"
    3 -> "3 · YCS"
    else -> "4 · Worlds"
}
private val METHODS = listOf(PrepEvent.DECKLIST_PAPER, PrepEvent.DECKLIST_NEURON, PrepEvent.DECKLIST_ONLINE)
private fun methodName(m: String) = when (m) {
    PrepEvent.DECKLIST_NEURON -> "NEURON"
    PrepEvent.DECKLIST_ONLINE -> "Online"
    else -> "Paper"
}

@Composable
private fun PlanTab(prep: Prep, event: PrepEvent, webs: Webs, web: DeckWeb?, mine: StoredDeck?, library: List<StoredDeck>, state: DeckBuilderState, rulesOn: RulesOn?) {
    fun put(e: PrepEvent) = prep.putEvent(e, activate = false, typing = true)
    val ledger by rememberLedger(prep, web, mine)
    val odds by rememberEventOdds(ledger, event, web, mine)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 900.dp
        val form: @Composable (Modifier) -> Unit = { m -> EventForm(prep, event, webs, library, ::put, m) }
        val side: @Composable (Modifier) -> Unit = { m ->
            Column(m, verticalArrangement = Arrangement.spacedBy(20.dp)) {
                // Your odds beside the countdown (Phase G, G.5): what the days left are for.
                OddsBox(odds, event)
                // W.4e: a classifier of Ai's code, as a reading of its own — labelled, never folded into the odds above.
                CodeReadingsBox(mine?.entry?.id)
                CountdownBox(event, prep.today())
                PolicyBox(event)
                ReadyBox(event, webs, mine, state, rulesOn)
            }
        }
        if (wide) {
            Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                form(Modifier.weight(1f))
                side(Modifier.weight(1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(24.dp)) {
                form(Modifier.fillMaxWidth())
                side(Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun EventForm(prep: Prep, event: PrepEvent, webs: Webs, library: List<StoredDeck>, put: (PrepEvent) -> Unit, modifier: Modifier) {
    val c = Mu.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        FieldLabel("Event")
        MuInput(event.name, { put(event.copy(name = it)) }, Modifier.fillMaxWidth(), placeholder = "Regional, YCS, locals…")
        FieldLabel("Date", hint = IsoDate.daysBetween(prep.today(), event.date)?.let(IsoDate::words) ?: "yyyy-mm-dd")
        MuInput(event.date, { put(event.copy(date = it.trim())) }, Modifier.fillMaxWidth(), placeholder = "2026-10-17", mono = true)
        FieldLabel("Tier", hint = "Konami's")
        // Segments do not wrap: on a phone they scroll sideways rather than lose their last option (the red team, 2026-10).
        Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
            Choice.row(event.tier, TIERS, ::tierName, { put(event.copy(tier = it)) })
        }
        FieldLabel("Players", hint = "expected")
        MuInput(event.attendance.takeIf { it > 0 }?.toString().orEmpty(), { v -> put(event.copy(attendance = v.filter(Char::isDigit).take(5).toIntOrNull() ?: 0)) }, Modifier.fillMaxWidth(), placeholder = "64", mono = true)
        FieldLabel("The field", hint = "a web on Format")
        val webChoices = listOf<DeckWeb?>(null) + webs.library.webs
        MuSelect(webs.library.byId(event.webId), webChoices, { it?.name ?: "None" }, { w ->
            val deck = w?.entries?.firstOrNull { it.mine }?.deckId ?: event.deckId
            put(event.copy(webId = w?.id, deckId = deck))
        }, Modifier.fillMaxWidth())
        // The rest of the room (Phase G, G.5): what the web's decks do not stand for, at the person's own guess.
        FieldLabel("The rest of the room", hint = "the share no deck of the web stands for, and your match win against it")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            MuInput(event.otherShare.takeIf { it > 0 }?.toString().orEmpty(), { v -> put(event.copy(otherShare = v.filter(Char::isDigit).take(3).toIntOrNull()?.coerceIn(0, 100) ?: 0)) }, Modifier.width(96.dp), placeholder = "0", mono = true, dense = true)
            Small("% of the room, at", color = c.ink70)
            MuInput(event.otherWin.toString(), { v -> put(event.copy(otherWin = v.filter(Char::isDigit).take(3).toIntOrNull()?.coerceIn(0, 100) ?: 50)) }, Modifier.width(96.dp), placeholder = "50", mono = true, dense = true)
            Small("% match win", color = c.ink70)
        }
        FieldLabel("The clock", hint = "§V.B: an unfinished match is a loss for both")
        Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
            Choice.row(event.countTime, listOf(false, true), { if (it) "Count long matches as losses" else "Leave the clock out" }, { put(event.copy(countTime = it)) })
        }
        FieldLabel("Your deck")
        // The web's starred decks first, then the library.
        val web = webs.library.byId(event.webId)
        val starred = web?.entries?.filter { it.mine }?.map { it.deckId }.orEmpty()
        val decks = listOf<StoredDeck?>(null) + library.sortedWith(compareByDescending<StoredDeck> { it.entry.id in starred }.thenBy { it.entry.name.lowercase() })
        MuSelect(library.firstOrNull { it.entry.id == event.deckId }, decks, { d -> d?.let { (if (it.entry.id in starred) "★ " else "") + it.entry.name } ?: "None" }, { d ->
            put(event.copy(deckId = d?.entry?.id))
        }, Modifier.fillMaxWidth())
        FieldLabel("Decklist", hint = if (Policy.decklistRequired(event.tier)) "required" else "not required at Tier 1")
        Choice.row(event.decklist, METHODS, ::methodName, { put(event.copy(decklist = it)) })
        FieldLabel("Decklist due", hint = "as the organiser wrote it")
        MuInput(event.deadline.orEmpty(), { put(event.copy(deadline = it.trim().ifBlank { null })) }, Modifier.fillMaxWidth(), placeholder = "2026-10-15", mono = true)
        FieldLabel("Check-in")
        MuInput(event.checkIn.orEmpty(), { put(event.copy(checkIn = it.ifBlank { null })) }, Modifier.fillMaxWidth(), placeholder = "Saturday 9:00, closes 9:45")
        FieldLabel("Notes")
        NotesField(event.notes, { put(event.copy(notes = it)) }, "The venue, the prize support, who you are going with.")
        Row(Modifier.padding(top = NuGrid.unit * 2), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
            Action("Remove this event", { prep.removeEvent(event.id) })
            Words("Its games stay in the log.", quiet = true)
        }
    }
}

@Composable
private fun CountdownBox(event: PrepEvent, today: String) {
    val c = Mu.colors
    val milestones = Countdown.milestones(event, today)
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("Countdown")
        if (milestones.isEmpty()) Words("Give the event a date (yyyy-mm-dd) to count down to.", quiet = true)
        milestones.forEach { m ->
            val past = (m.days ?: 0) < 0
            // A value one can type into stands in Text on a line of its own under its Label (the form); a value one cannot
            // stands in a row, its figures in Label: what tells them apart at rest, in type and spacing alone (the
            // coordinator's ask, 2026-12-08; board `08-prep` sets them by place).
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Words(m.label, Modifier.weight(1f), quiet = past, maxLines = 1)
                Label(m.date, quiet = true)
                Label(m.days?.let(IsoDate::words).orEmpty(), Modifier.width(NuGrid.module), quiet = past, align = TextAlign.End)
            }
        }
    }
}

@Composable
private fun PolicyBox(event: PrepEvent) {
    val c = Mu.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("What the policy means for it")
        if (event.attendance > 0) {
            val swiss = Policy.swiss(event.tier, event.attendance)
            Words(
                buildString {
                    append("${swiss.rounds} rounds of Swiss")
                    if (swiss.twoDays) append(" (${swiss.day1} on Day 1, ${swiss.day2} on Day 2)")
                    if (swiss.topCut > 0) append(", then Top ${swiss.topCut}")
                    append(".")
                },
                medium = true,
            )
            Words(Policy.cutRecord(swiss, event.attendance) + ".")
        } else {
            Words("Say how many players to expect, and the rounds and the record the cut needs follow.", quiet = true)
        }
        Policy.rules.forEach { r -> Words(r) }
        Help("KDE-US Tournament Policy v2.5. The event's own documents outrank it.")
    }
}

/** The rules a deck is checked by on a day (`yyyy-MM-dd`): the builder's choice — Genesys or not — with that day's list. */
typealias RulesOn = suspend (String) -> DeckRules

@Composable
private fun ReadyBox(event: PrepEvent, webs: Webs, mine: StoredDeck?, state: DeckBuilderState, rulesOn: RulesOn?) {
    val c = Mu.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("Ready to register")
        if (mine == null) {
            Words("Choose your deck, and it is checked here: its legality on the day and every siding plan.", quiet = true)
        } else {
            ReadyItems(event, webs, mine, state, rulesOn)
        }
    }
}

@Composable
private fun ReadyItems(event: PrepEvent, webs: Webs, mine: StoredDeck, state: DeckBuilderState, rulesOn: RulesOn?) {
    val c = Mu.colors
    // As of the event's day (Phase B): a card out by then is legal there, one not yet out is not. And by the rules the
    // builder checks with (the 1.1.2 design review, finding 1): Genesys when chosen, else the list in force that day.
    val onTheDay = event.date.takeIf { IsoDate.epochDay(it) != null }
    val rules by produceState<DeckRules?>(null, onTheDay, state.rules, state.format) {
        value = if (onTheDay != null) rulesOn?.invoke(onTheDay) else null
    }
    val deck = webs.deckOf(mine, state)
    val items = remember(deck, state.index, state.format, webs.revision, event.tier, event.date, rules) {
        val validation = rules?.validate(deck, state.index::byId, onTheDay ?: state.today)
            ?: DeckValidator.validate(deck, state.index::byId, state.format, onTheDay)
        EventCheck.check(deck, validation, webs.sidingOf(mine, state), event.tier) { id -> state.index.byId(id)?.isExtraDeck }
    }
    // The Side Deck across the field (Phase G, G.6): one line, a warning, when copies come in against nothing.
    val coverage by produceState<EventCheck.Item?>(null, mine.entry.id, webs.revision, deck) {
        value = EventCheck.coverage(webs.coverage(mine, state)) { state.index.byId(it)?.name ?: "#${it.value}" }
    }
    (items + listOfNotNull(coverage)).forEach { item ->
        Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
            Label(if (!item.ok) "Not yet" else if (item.warning) "To do" else "Done", Modifier.width(NuGrid.unit * 16).padding(top = NuGrid.unit / 2))
            Column(Modifier.weight(1f)) {
                Words(item.title, medium = !item.ok)
                if (item.detail.isNotBlank()) Words(item.detail, quiet = true)
            }
        }
    }
    Help(rules?.let { "Checked in ${it.words()}." } ?: "Checked against the Forbidden & Limited List the card pool knows today; the list in force on the event's date may differ.")
}

// ---------------------------------------------------------------- Practice

private val REASONS = listOf(TestGame.REASON_BRICK, TestGame.REASON_INTERRUPTED, TestGame.REASON_OUTPLAYED, TestGame.REASON_TIME, TestGame.REASON_OTHER)
private fun reasonName(r: String) = when (r) {
    TestGame.REASON_BRICK -> "Bricked"
    TestGame.REASON_INTERRUPTED -> "Interrupted"
    TestGame.REASON_OUTPLAYED -> "Outplayed"
    TestGame.REASON_TIME -> "Time"
    else -> "Other"
}

/** An opponent to log against: a web deck by id, or a name. */
private data class Foe(val key: String, val name: String, val share: Int?)

private fun foes(web: DeckWeb?, library: List<StoredDeck>, mine: StoredDeck?): List<Foe> =
    web?.entries.orEmpty().filter { it.deckId != mine?.entry?.id }.mapNotNull { e ->
        library.firstOrNull { it.entry.id == e.deckId }?.let { Foe(e.deckId, it.entry.name, e.share) }
    }

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PracticeTab(prep: Prep, event: PrepEvent, webs: Webs, web: DeckWeb?, mine: StoredDeck?, library: List<StoredDeck>, state: DeckBuilderState, neue: NeueState) {
    val c = Mu.colors
    val field = foes(web, library, mine)
    val loose = mine?.let { m -> webs.sidingOf(m, state).matchups.filter { x -> field.none { it.key == x.deckId } }.map { Foe(it.name, it.name, null) } }.orEmpty()
    val foes = field + loose
    var foe by remember(event.id) { mutableStateOf<Foe?>(null) }
    var typed by remember { mutableStateOf("") }
    var turn by remember { mutableStateOf(TestGame.FIRST) }
    var game by remember { mutableStateOf(1) }
    var reason by remember { mutableStateOf<String?>(null) }
    var minutes by remember { mutableStateOf("") }
    // The cards that decided it (Phase G: record now, show later), picked off both decks as passcodes.
    var keys by remember { mutableStateOf(emptyList<Int>()) }
    var picking by remember { mutableStateOf(false) }
    val games = prep.doc.games.filter { it.round == null && (mine == null || it.deckId == mine.entry.id) }
    val phone = LocalPhone.current
    // The one ledger (Phase G, G.8): the people's games and the sources counted beside them, read by version.
    val ledger by rememberLedger(prep, web, mine)
    var version by remember(mine?.entry?.id) { mutableStateOf(ALL_VERSIONS) }
    val h = LocalEffectsHolders.current
    val versions by produceState(emptyList<DeckVersion>(), mine?.entry?.id, h?.versions?.revision) {
        val id = mine?.entry?.id ?: return@produceState
        value = withContext(Dispatchers.IO) { h?.versions?.of(id).orEmpty() }
    }
    val current = remember(mine?.entry?.deck, state.index) { mine?.entry?.deck?.let { DeckVersions.print(it, state.index::byId.takeIf { state.index.cards.isNotEmpty() }) } }
    val shown = ledger?.ofVersion(version)
    val counted = shown?.games?.filter { it.round == null } ?: games
    val odds by rememberEventOdds(shown, event, web, mine)
    // On a phone the answer comes first and the form waits behind "Log a game" (Phase G, G.5).
    var logging by remember(event.id) { mutableStateOf(false) }
    val logForm: @Composable () -> Unit = {
        Label("Log a game")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            foes.forEach { f -> Tag(f.name, foe == f, { foe = if (foe == f) null else f }, count = f.share?.let { "$it%" }, caption = "Against") }
        }
        MuInput(typed, { typed = it; if (it.isNotBlank()) foe = null }, Modifier.widthIn(max = 360.dp).fillMaxWidth(), placeholder = if (foes.isEmpty()) "Who against: a deck's name" else "Or another deck, by name")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            Segmented(turn, listOf(TestGame.FIRST, TestGame.SECOND), { if (it == TestGame.FIRST) "Going first" else "Going second" }, { turn = it }, small = true)
            Segmented(game, listOf(1, 2, 3), { "Game $it" }, { game = it }, small = true)
            MuInput(minutes, { minutes = it.filter(Char::isDigit).take(3) }, Modifier.width(96.dp), placeholder = "Minutes", mono = true, dense = true)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            REASONS.forEach { r -> Tag(reasonName(r), reason == r, { reason = if (reason == r) null else r }, caption = "Why") }
            Tag("Key cards", picking || keys.isNotEmpty(), { picking = !picking }, count = keys.size.takeIf { it > 0 }?.toString(), caption = "What decided it")
        }
        if (picking) {
            val theirs = foe?.key?.let { k -> library.firstOrNull { it.entry.id == k } }
            val yours = mine?.let { webs.deckOf(it, state) }
            val sides = remember(yours, theirs, state.index) {
                fun cards(d: Deck?) = d?.let { (it.main + it.extra + it.side).map { id -> CardIdentity.canonical(id, state.index::byId) }.distinct() }
                    ?.mapNotNull { id -> state.index.byId(id)?.let { id.value to it.name } }.orEmpty()
                listOf("Yours" to cards(yours), "Theirs" to cards(theirs?.entry?.deck)).filter { it.second.isNotEmpty() }
            }
            if (sides.isEmpty()) Small("Choose your deck for the event, and its cards are listed here to pick from.", color = c.ink45)
            sides.forEach { (label, cards) ->
                Label(label, quiet = true)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    cards.forEach { (id, name) -> Tag(name, id in keys, { keys = if (id in keys) keys - id else keys + id }, caption = "Decided it") }
                }
            }
        }
        val against = foe ?: typed.trim().takeIf { it.isNotEmpty() }?.let { Foe(it, it, null) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(TestGame.WIN to "Won", TestGame.LOSS to "Lost", TestGame.DRAW to "Draw").forEach { (result, label) ->
                MuButton(label, {
                    val a = against ?: return@MuButton
                    val played = mine?.let { webs.deckOf(it, state) }
                    val g = TestGame(
                        prep.newId("g"), System.currentTimeMillis(), mine?.entry?.id, a.key, a.name, turn, game, result, reason,
                        keyCards = keys,
                        minutes = minutes.toIntOrNull(),
                        deckPrint = played?.takeIf { it.main.isNotEmpty() }?.let { Ledger.fingerprint(it, state.index::byId) },
                        source = TestGame.SOURCE_PERSON,
                    )
                    prep.log(g)
                    reason = null
                    minutes = ""
                    keys = emptyList()
                    picking = false
                    neue.note = Note("Logged: ${label.lowercase()} against ${a.name}, ${if (turn == TestGame.FIRST) "going first" else "going second"}", action = "Undo") { prep.removeGame(g.id) }
                }, variant = if (result == TestGame.WIN) BtnVariant.PRIMARY else BtnVariant.SECONDARY, enabled = against != null, reason = "Choose who it was against")
            }
        }
    }
    val ledgerStrip: @Composable () -> Unit = { LedgerStrip(prep, ledger, versions, current, version) { version = it } }
    val decidedBy: @Composable () -> Unit = {
        WhatDecided(counted, mine, versions.firstOrNull { it.print == version } ?: versions.firstOrNull { it.print == current }, state, phone)
    }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (phone) {
            ledgerStrip()
            Summary(counted, field, mine, web, odds, phone)
            decidedBy()
            HRule()
            if (logging) logForm() else MuButton("Log a game", { logging = true }, variant = BtnVariant.PRIMARY, icon = Icons.Plus)
        } else {
            logForm()
            HRule()
            ledgerStrip()
            Summary(counted, field, mine, web, odds, phone)
            decidedBy()
        }
        HRule()
        RecentGames(prep, games)
    }
}

@Composable
private fun Summary(games: List<TestGame>, field: List<Foe>, mine: StoredDeck?, web: DeckWeb?, odds: EventOdds.Reading?, phone: Boolean) {
    val c = Mu.colors
    // The mirror's games under the deck's own id, whether logged by it or typed by name (TestStats.mirrored).
    val rows = remember(games, mine?.entry?.id, mine?.entry?.name) {
        TestStats.matrix(TestStats.mirrored(games, mine?.entry?.id, listOfNotNull(mine?.entry?.name)))
    }
    // The person's own deck stays in the field at its share, as the mirror (Phase B): never dropped and renormalised.
    val own = mine?.entry?.id?.let { id -> web?.entry(id)?.share?.takeIf { it > 0 }?.let { id to it } }
    val shares = field.mapNotNull { f -> f.share?.let { f.key to it } }.toMap() + listOfNotNull(own)
    val expected = TestStats.expected(rows, shares)
    val risk = TestStats.timeRisk(rows).toSet()
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(32.dp)) {
            // The point with its range and the games behind it (Phase G, G.5): never a bare number.
            Stat("Expected match win", odds?.interval?.let { "${percent(it.point)} (${percent(it.low)}–${percent(it.high)})" } ?: if (shares.isEmpty()) "--" else percent(expected))
            Stat("Games", games.size.toString())
            Stat(
                "Record",
                "${games.count { it.result == TestGame.WIN }}-${games.count { it.result == TestGame.LOSS }}-${games.count { it.result == TestGame.DRAW }}",
            )
        }
        Help(
            if (shares.isEmpty()) "Give the field's decks their shares on Format and the match win to expect against it follows."
            else "Best of three against the field by its shares: game 1's turn a coin flip at the Game 1 rates, then the loser of each duel going first at the sided ones. " +
                "Your own deck's share is the mirror, at its games or else even. Few games are pulled toward even.",
        )
        if (rows.isEmpty()) {
            Small("No games logged yet.", color = c.ink45)
            return@Column
        }
        odds?.next?.takeIf { it.gain >= 0.5 }?.let { Small("Practise next: ${PracticePlan.words(it)}: the games that narrow the range most.", color = c.ink) }
        Matrix(rows, shares, risk)
        if (risk.isNotEmpty()) {
            Small("At risk of time: ${rows.filter { it.opponent in risk }.joinToString(" · ") { it.name }}. Three games of these run past 50 minutes, and an unfinished match is a loss for both.", color = c.ink)
        }
        RateDots(rows.filter { it.all.games > 0 }.take(12), odds?.calls.orEmpty(), phone)
    }
}

/** The matchup table: on a narrow screen only the turns, the games and the minutes, which fit 360 dp. */
@Composable
private fun Matrix(rows: List<TestStats.Row>, shares: Map<String, Int>, risk: Set<String>) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    fun rate(r: TestStats.Rate) = if (r.games == 0) "--" else "${percent(r.pct)} (${r.games})"
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val narrow = maxWidth < 600.dp
        val columns: List<Triple<String, Float, (TestStats.Row) -> String>> = if (narrow) {
            listOf(
                Triple("First", 1.2f) { r -> rate(r.first) },
                Triple("Second", 1.2f) { r -> rate(r.second) },
                Triple("Min", 0.6f) { r -> r.avgMinutes?.let { "${it.toInt()}" } ?: "--" },
            )
        } else {
            listOf(
                Triple("Share", 0.8f) { r -> shares[r.opponent]?.let { "$it%" } ?: "--" },
                Triple("First", 1.2f) { r -> rate(r.first) },
                Triple("Second", 1.2f) { r -> rate(r.second) },
                Triple("Game 1", 1.2f) { r -> rate(r.preSide) },
                Triple("Games 2–3", 1.2f) { r -> rate(r.postSide) },
                Triple("Minutes", 0.9f) { r -> r.avgMinutes?.let { "${it.toInt()}" } ?: "--" },
            )
        }
        val nameWeight = if (narrow) 1.4f else 2.2f
        Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().background(c.ink06).padding(horizontal = 10.dp, vertical = 6.dp)) {
                Label("Against", Modifier.weight(nameWeight))
                columns.forEach { (h, w, _) -> Label(h, Modifier.weight(w)) }
            }
            rows.forEach { r ->
                HRule()
                Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                    MuText(r.name + if (r.opponent in risk) " · time" else "", Modifier.weight(nameWeight), style = MuType.body(f).copy(fontSize = 14.sp), color = c.ink, maxLines = 2)
                    columns.forEach { (_, w, value) -> Mono(value(r), Modifier.weight(w), color = c.ink) }
                }
            }
        }
    }
}

@Composable
private fun RecentGames(prep: Prep, games: List<TestGame>) {
    val c = Mu.colors
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label("Recent games")
        games.takeLast(12).reversed().forEach { g ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Mono(g.result, Modifier.width(22.dp), color = c.ink, size = 13.sp)
                Small(
                    listOfNotNull(
                        g.opponentName,
                        if (g.turn == TestGame.FIRST) "first" else "second",
                        "game ${g.game}",
                        g.reason?.let(::reasonName)?.lowercase(),
                        g.minutes?.let { "$it min" },
                    ).joinToString(" · "),
                    Modifier.weight(1f),
                    color = c.ink,
                )
                IconButton(Icons.X, { prep.removeGame(g.id) }, size = 28.dp, label = "Remove")
            }
        }
    }
}

// ---------------------------------------------------------------- Drills

/** One plan to drill: a matchup and a turn the deck is sided for. */
private data class DrillPlan(val key: String, val matchup: Matchup, val turn: Turn, val plan: SidePlan)

private fun drillPlans(siding: DeckSiding): List<DrillPlan> =
    siding.matchups.flatMap { m -> Turn.entries.map { t -> DrillPlan(Drill.key(m.id, t.name), m, t, m.plan(t)) } }.filter { it.plan.sided }

@Composable
private fun DrillsTab(prep: Prep, webs: Webs, mine: StoredDeck?, state: DeckBuilderState, neue: NeueState, mistakes: MistakeSource?) {
    // Drills from your own mistakes (F.3) beside the siding plans, once a review has found one.
    val n = mistakes?.items?.size ?: 0
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (n > 0) {
            Segmented(prep.drillMistakes, listOf(false, true), { if (it) "Your mistakes · $n" else "Siding plans" }, { prep.drillMistakes = it }, small = true)
        }
        if (n > 0 && prep.drillMistakes) MistakeDrill(prep, mistakes!!) else SidingDrills(prep, webs, mine, state, neue)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SidingDrills(prep: Prep, webs: Webs, mine: StoredDeck?, state: DeckBuilderState, neue: NeueState) {
    val c = Mu.colors
    if (mine == null) {
        Small("Choose your deck on Plan, and its siding plans are drilled here.", color = c.ink45)
        return
    }
    val deck = webs.deckOf(mine, state)
    val plans = drillPlans(webs.sidingOf(mine, state))
    if (plans.isEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Small("No siding plans to drill yet. Plan each matchup on the Siding page, going first and going second.", color = c.ink70)
            MuButton("Open Siding", { webs.side(mine.entry.id) }, variant = BtnVariant.SECONDARY, size = BtnSize.SM)
        }
        return
    }
    var current by remember(mine.entry.id) { mutableStateOf(Drill.next(plans.map { it.key }, prep.doc.drills, System.currentTimeMillis())) }
    val drill = plans.firstOrNull { it.key == current } ?: plans.first()
    var picked by remember(drill.key, current) { mutableStateOf(SidePlan()) }
    var score by remember(drill.key, current) { mutableStateOf<Drill.Score?>(null) }
    var left by remember(drill.key, current) { mutableStateOf(Policy.SIDING_MINUTES * 60) }
    LaunchedEffect(drill.key, current, score) {
        // not ambient: the siding drill's countdown, a second a step, until it is scored or reaches zero
        while (score == null && left > 0) {
            delay(1000)
            left--
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Help("No notes may be read at the table, not even between duels, so the plan has to be known. Side from memory, as you would across from them, then check.")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(Modifier.weight(1f)) {
                MuText("vs ${drill.matchup.name}", style = MuType.h2(LocalMuFonts.current), color = c.ink, maxLines = 1)
                Small("${drill.turn.title} · ${drill.plan.out.size} out, ${drill.plan.into.size} in", color = c.ink70)
            }
            // The clock is a number, not a motion (Master UI): three minutes, as the policy gives.
            Mono("${left / 60}:${(left % 60).toString().padStart(2, '0')}", color = if (left == 0) c.ink45 else c.ink, size = 28.sp)
        }
        if (score == null) {
            // The board fits the screen (Phase G, G.6): fitted to a height that leaves the clock and Check in view on the desk.
            if (neue.phone) {
                SidingBoard(deck, picked, drill.turn, state, neue.prefs.sidingExtra, { v -> neue.update { it.copy(sidingExtra = v) } }) { picked = it }
            } else {
                SidingBoard(deck, picked, drill.turn, state, neue.prefs.sidingExtra, { v -> neue.update { it.copy(sidingExtra = v) } }, Modifier.fillMaxWidth().height(DRILL_BOARD), fit = true) { picked = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuButton("Check", {
                    val s = Drill.score(drill.plan.out.map { it.value }, drill.plan.into.map { it.value }, picked.out.map { it.value }, picked.into.map { it.value })
                    score = s
                    prep.drilled(drill.key, s)
                }, variant = BtnVariant.PRIMARY)
                MuButton("Start over", { picked = SidePlan() }, variant = BtnVariant.GHOST)
            }
        } else {
            val s = score!!
            MuText(
                if (s.perfect) "Exactly the plan." else "${percent(s.fraction)} right",
                style = MuType.body(LocalMuFonts.current).copy(fontWeight = FontWeight.Bold, fontSize = 18.sp),
                color = c.ink,
            )
            if (!s.perfect) {
                Small(
                    listOfNotNull(
                        s.outMissed.takeIf { it > 0 }?.let { "$it to side out you kept" },
                        s.outWrong.takeIf { it > 0 }?.let { "$it sided out that the plan keeps" },
                        s.inMissed.takeIf { it > 0 }?.let { "$it to bring in you left" },
                        s.inWrong.takeIf { it > 0 }?.let { "$it brought in that the plan leaves" },
                    ).joinToString(" · "),
                    color = c.ink70,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                Copies("The plan: out", drill.plan.out, state, strong = false, Modifier.weight(1f))
                Copies("The plan: in", drill.plan.into, state, strong = true, Modifier.weight(1f))
            }
            if (drill.plan.note.isNotBlank()) Small("Why: ${drill.plan.note}", color = c.ink)
            MuButton("Next drill", {
                current = Drill.next(plans.map { it.key }, prep.doc.drills, System.currentTimeMillis())
                picked = SidePlan()
                score = null
                left = Policy.SIDING_MINUTES * 60
            }, variant = BtnVariant.PRIMARY, arrow = true)
        }
        HRule()
        Label("How each plan is going")
        val now = System.currentTimeMillis()
        val narrowRows = LocalPhone.current
        plans.forEach { p ->
            val stat = prep.doc.drills[p.key]
            val name = "${p.matchup.name}, ${p.turn.title.lowercase()}"
            // Its box and when it comes round again (Phase G, G.6): the Leitner boxes were kept and never shown.
            val standing: @Composable () -> Unit = {
                Mono("box ${stat?.box ?: 0} of ${Drill.TOP_BOX}", Modifier.width(80.dp), color = c.ink70)
                Meter(stat?.box ?: 0, Drill.TOP_BOX, Modifier.width(64.dp))
                Mono(stat?.let { "${it.correct}/${it.seen}" } ?: "new", Modifier.width(48.dp), color = c.ink70)
                Small(Drill.dueWords(stat, now), Modifier.width(110.dp), color = if (Drill.dueAt(stat) <= now) c.ink else c.ink45, maxLines = 1)
            }
            if (narrowRows) {
                // A phone: the fixed columns are wider than the row and left the name no width (the red team, 2026-10).
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Small(name, color = c.ink)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) { standing() }
                }
            } else {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Small(name, Modifier.weight(1f), color = c.ink)
                    standing()
                }
            }
        }
    }
}

/** A plan's copies as small pictures, a picture per copy. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Copies(title: String, ids: List<CardId>, state: DeckBuilderState, strong: Boolean, modifier: Modifier) {
    val c = Mu.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label(title)
        if (ids.isEmpty()) Small("Nothing", color = c.ink45)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            SidingMath.counted(ids).forEach { (id, n) ->
                val card = state.index.byId(id) ?: return@forEach
                repeat(n) {
                    Box(Modifier.width(56.dp).aspectRatio(CARD_RATIO).border(if (strong) 2.dp else 1.dp, if (strong) c.ink else c.ink45)) {
                        NeueCard(card, Modifier.fillMaxSize().padding(if (strong) 2.dp else 1.dp), foil = "off", dimmed = !strong)
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- Decklist

@Composable
private fun DecklistTab(prep: Prep, event: PrepEvent, webs: Webs, mine: StoredDeck?, state: DeckBuilderState, neue: NeueState) {
    val c = Mu.colors
    val profile = prep.doc.profile
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    var making by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Help("Our own sheet with every field a KDE-US decklist asks for, printed before the event: there are no printers there. Names are written out in full; an abbreviation on a list is a Deck Error waiting to happen.")
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f)) {
                FieldLabel("Your name", hint = "as on your ID")
                MuInput(profile.name, { prep.profile(profile.copy(name = it), typing = true) }, Modifier.fillMaxWidth())
            }
            Column(Modifier.weight(1f)) {
                FieldLabel("CARD GAME ID")
                MuInput(profile.cardGameId, { prep.profile(profile.copy(cardGameId = it.filter(Char::isDigit).take(12)), typing = true) }, Modifier.fillMaxWidth(), mono = true)
            }
            Column(Modifier.weight(0.6f)) {
                FieldLabel("Country")
                MuInput(profile.country, { prep.profile(profile.copy(country = it), typing = true) }, Modifier.fillMaxWidth())
            }
        }
        if (mine == null) {
            Small("Choose your deck on Plan to make its decklist.", color = c.ink45)
            return@Column
        }
        val deck = webs.deckOf(mine, state)
        val content = remember(deck, profile, event, state.index) { Decklists.content(deck, mine.entry.name, state.index::byId, profile, event) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MuButton(if (making) "Making the decklist…" else "Decklist · PDF", {
                making = true
                scope.launch {
                    try {
                        val bytes = DecklistPdf.write(content)
                        com.kaiharimoto.neue.platform.deliverFile("${mine.entry.name} · decklist.pdf", "application/pdf", bytes)?.let { neue.note = Note(it) }
                    } catch (e: Exception) {
                        neue.note = Note("The decklist could not be made")
                    } finally {
                        making = false
                    }
                }
            }, variant = BtnVariant.PRIMARY, icon = Icons.Export, enabled = !making, reason = "The decklist is being made")
            MuButton("Copy as text", {
                Platform.copy(DecklistSheet.plainText(content))
                neue.note = Note("The decklist is on the clipboard")
            }, variant = BtnVariant.SECONDARY, icon = Icons.Copy)
        }
        if (profile.name.isBlank() || profile.cardGameId.isBlank()) Small("Your name and CARD GAME ID are printed on the sheet: fill them in above, or write them in by hand.", color = c.ink45)
        DecklistPreview(content)
    }
}

@Composable
private fun DecklistPreview(content: DecklistSheet.Content) {
    val c = Mu.colors
    BoxWithConstraints(Modifier.fillMaxWidth().padding(16.dp)) {
        val columns = listOf(
            "Monster" to content.monsters,
            "Spell" to content.spells,
            "Trap" to content.traps,
            "Side Deck" to content.side,
            "Extra Deck" to content.extra,
        )
        val perRow = if (maxWidth >= 900.dp) 5 else if (maxWidth >= 520.dp) 3 else 2
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            MuText("${content.deckName} · Main Deck ${content.mainTotal}", style = MuType.body(LocalMuFonts.current).copy(fontWeight = FontWeight.Bold), color = c.ink)
            columns.chunked(perRow).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    row.forEach { (title, lines) ->
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Row { Label(title, Modifier.weight(1f)); Mono(lines.sumOf { it.count }.toString(), color = c.ink70) }
                            HRule(strong = true)
                            if (lines.isEmpty()) Small("None", color = c.ink45)
                            lines.forEach { l ->
                                Row {
                                    Mono(l.count.toString(), Modifier.width(16.dp), color = c.ink)
                                    Small(l.name, color = c.ink, maxLines = 2)
                                }
                            }
                        }
                    }
                    repeat(perRow - row.size) { Box(Modifier.weight(1f)) }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- The day

private val MATCH_RESULTS = listOf("2–0" to TestGame.WIN, "2–1" to TestGame.WIN, "1–2" to TestGame.LOSS, "0–2" to TestGame.LOSS, "Draw" to TestGame.DRAW, "Time" to TestGame.LOSS)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DayTab(prep: Prep, event: PrepEvent, webs: Webs, web: DeckWeb?, library: List<StoredDeck>, state: DeckBuilderState, neue: NeueState) {
    val c = Mu.colors
    val mine = library.firstOrNull { it.entry.id == event.deckId }
    val rounds = prep.doc.games.filter { it.eventId == event.id && it.round != null }.sortedBy { it.round }
    var against by remember { mutableStateOf("") }
    // Predictions scored (F.2): every round at every event against what the odds said before it, off the frame thread.
    val scored by produceState<Backtest.Score?>(null, prep.doc.games, prep.doc.sources) {
        value = withContext(Dispatchers.Default) { Backtest.score(MatchupLedger.select(prep.doc.games, prep.doc.sources)) }
    }
    val said = scored?.calls.orEmpty().filter { it.event == event.id }.associateBy { it.round }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 900.dp
        val list: @Composable (Modifier) -> Unit = { m ->
            Column(m, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Label("Bring and do")
                Checklist.of(event).forEach { item ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        MuCheckbox(item.id in event.checked, { prep.check(event, item.id, it) })
                        Small(item.label, color = if (item.id in event.checked) c.ink45 else c.ink)
                    }
                }
            }
        }
        val log: @Composable (Modifier) -> Unit = { m ->
            Column(m, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Label("Rounds")
                val wins = rounds.count { it.result == TestGame.WIN }
                val losses = rounds.count { it.result == TestGame.LOSS }
                val draws = rounds.count { it.result == TestGame.DRAW }
                Row(horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                    Stat("Record", "$wins-$losses" + if (draws > 0) "-$draws" else "")
                    if (event.attendance > 0) {
                        val swiss = Policy.swiss(event.tier, event.attendance)
                        Stat("Rounds", "${rounds.size} of ${swiss.rounds}")
                    }
                }
                if (event.attendance > 0) Small(Policy.cutRecord(Policy.swiss(event.tier, event.attendance), event.attendance) + ".", color = c.ink70)
                rounds.forEach { r ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Mono("R${r.round}", Modifier.width(36.dp), color = c.ink70)
                        Mono(r.result, Modifier.width(22.dp), color = c.ink)
                        Small(listOf(r.opponentName, r.note).filter { it.isNotBlank() }.joinToString(" · "), Modifier.weight(1f), color = c.ink)
                        said[r.round]?.let { call ->
                            Tip("What the odds said before this round: the match win from the ${call.before} ${if (call.before == 1) "game" else "games"} logged against them by then") {
                                Mono("said ${pct(call.said)}", color = c.ink45)
                            }
                        }
                        IconButton(Icons.X, { prep.removeGame(r.id) }, size = 28.dp, label = "Remove")
                    }
                }
                val next = (rounds.maxOfOrNull { it.round ?: 0 } ?: 0) + 1
                FieldLabel("Round $next", hint = "report it within ${Policy.REPORT_MINUTES} minutes")
                val field = foes(web, library, mine)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    field.forEach { f -> Tag(f.name, against == f.name, { against = if (against == f.name) "" else f.name }, caption = "Against") }
                }
                MuInput(against, { against = it }, Modifier.widthIn(max = 360.dp).fillMaxWidth(), placeholder = "Their deck")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    MATCH_RESULTS.forEach { (label, result) ->
                        MuButton(label, {
                            val key = field.firstOrNull { it.name == against }?.key ?: against.trim()
                            prep.log(
                                TestGame(
                                    prep.newId("r"), System.currentTimeMillis(), event.deckId, key, against.trim().ifBlank { "Unknown" }, "", game = 1,
                                    result = result, reason = if (label == "Time") TestGame.REASON_TIME else null, note = label, eventId = event.id, round = next,
                                    deckPrint = mine?.let { webs.deckOf(it, state) }?.takeIf { it.main.isNotEmpty() }?.let { Ledger.fingerprint(it, state.index::byId) },
                                    source = TestGame.SOURCE_PERSON,
                                ),
                            )
                            against = ""
                            neue.note = Note("Round $next: $label. Restore the deck to its registered list before the next.")
                        }, variant = BtnVariant.SECONDARY, size = BtnSize.SM)
                    }
                }
                Help("After each round, take the side cards back out: the deck must match its registered list at the start of every match.")
                scored?.let { PredictionsScored(it) }
            }
        }
        if (wide) {
            Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                list(Modifier.weight(1f))
                log(Modifier.weight(1f))
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(24.dp)) {
                list(Modifier.fillMaxWidth())
                log(Modifier.fillMaxWidth())
            }
        }
    }
}

/** The drill's board on the desk: fitted whole to this height, so the clock above and Check below stay in view. */
private val DRILL_BOARD = 520.dp

/**
 * Predictions scored (Phase F, F.2): every round logged at an event, against the match win the games logged before it said —
 * a Brier score against a coin's 0.25, each matchup's, and the calibration. Said, never judged, under ten rounds.
 */
@Composable
private fun PredictionsScored(s: Backtest.Score) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("What the odds said, scored")
        if (s.n == 0) Help("Once a round is logged, the match win the games before it said is scored against how it went.")
        else ScoredRows(s)
    }
}

@Composable
private fun ScoredRows(s: Backtest.Score) {
    val c = Mu.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(32.dp)) {
            Stat("Brier", dec3(s.brier))
            Stat("A coin's", "0.25")
            Stat("Rounds", "${s.n}")
        }
        Small(
            when {
                s.n < Backtest.ENOUGH -> "Too few rounds yet to say whether the odds beat a coin."
                s.skill > 0 -> "Better than a coin by ${pct(s.skill)}: lower is better, 0 is never wrong."
                else -> "No better than a coin yet: more games against the field sharpen it."
            },
            color = c.ink70,
        )
        s.matchups.take(MAX_MATCHUPS).forEach { m ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Small(m.name, Modifier.weight(1f), color = c.ink, maxLines = 1)
                Mono("${m.calls} ${if (m.calls == 1) "round" else "rounds"} · said ${pct(m.said)} · won ${pct(m.won)} · Brier ${dec3(m.brier)}", color = c.ink70)
            }
        }
        val filled = s.bins.filter { it.n > 0 }
        if (filled.size > 1) {
            Help("Calibration — " + filled.joinToString(" · ") { b -> "said ${pct(b.from)}–${pct(b.to)}: won ${pct(b.won)} of ${b.n}" })
        }
        if (s.undecided > 0) Help("${s.undecided} ${if (s.undecided == 1) "round" else "rounds"} drawn and not counted.")
    }
}

private const val MAX_MATCHUPS = 8

private fun pct(x: Double): String = "${kotlin.math.round(x * 100).toInt()}%"

private fun dec3(x: Double): String = "%.3f".format(x)

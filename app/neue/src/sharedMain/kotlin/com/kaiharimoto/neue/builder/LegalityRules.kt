package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.deck.Legality
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.text.Dates
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.launch

/**
 * The rules the builder checks a deck against (1.1.1, Phase B): the person's choice of day and of Genesys, turned into
 * [DeckRules] with the list in force that day from the banlist history. A day whose lists cannot be read is checked
 * on its release dates with the pool's list, and says so — never silently today's.
 */
suspend fun NeueHolders.legalityRules(p: NeuePreferences, format: Format): DeckRules {
    val day = p.legalAsOf.takeIf { Legality.isDate(it) }
    if (p.genesys) return DeckRules(format, day, genesysCap = p.genesysCap)
    if (day == null) return DeckRules(format)
    val got = banlists.ensure(format)
    val history = got.history
        ?: return DeckRules(format, day, note = "The ${format.name} lists could not be read, so copies are held to the pool's current list. ${got.problem.orEmpty()}".trim())
    val list = history.asOf(day)
        ?: return DeckRules(format, day, note = "No ${format.name} list was in force on ${Legality.readable(day)}, so copies are held to the pool's current list.")
    return DeckRules(format, day, list.match(builder.index::byName), list.title)
}

/** The event a day is most likely wanted for: the one being prepared for, else the next one, when its date is a day. */
fun eventForRules(events: List<PrepEvent>, active: PrepEvent?, today: String): PrepEvent? =
    (active ?: events.filter { it.date >= today }.minByOrNull { it.date })?.takeIf { Legality.isDate(it.date) }

/** The card [id] picked out in the deck and the drawer put away: what a Show beside a card's line does. */
internal fun showInDeck(state: DeckBuilderState, neue: NeueState, id: CardId, section: DeckSection? = null) {
    val at = section ?: DeckSection.entries.firstOrNull { id in state.deck[it] } ?: return
    val index = state.deck[at].indexOf(id)
    val card = state.cardOf(id)
    if (index >= 0 && card != null) neue.selection = Selection.InDeck(card, at, index)
    // On an upright phone whose pool covers the deck, the card shown would be under it (B1246).
    if (neue.phone && neue.posture.isTall && neue.prefs.phoneDockStop == PoolStop.FULL.name) neue.update { it.copy(phoneDockStop = PoolStop.HALF.name) }
    neue.drawer = null
}

private enum class DayMode { TODAY, DAY, EVENT }

/**
 * The top of the Legality drawer: what the deck is checked against. The Forbidden & Limited list as of a day — today,
 * a day typed, or the day of the event Prep is preparing for (the 1.1.2 design review, finding 6) — or Genesys under a
 * points cap, its points drawn as a bar with the dearest cards under it (finding 5). A day is kept only once it is a
 * whole date, so typing never checks a half-written one; it may be typed without dashes, which a phone's keyboard
 * keeps a page away.
 */
@Composable
internal fun RulesPicker(state: DeckBuilderState, neue: NeueState, event: PrepEvent? = null) {
    val p = neue.prefs
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Label("Check against")
        Choice.row(p.genesys, listOf(false, true), { if (it) "Genesys" else "Forbidden & Limited" }, { on ->
            neue.update { it.copy(genesys = on) }
        })
        if (p.genesys) {
            GenesysCapField(neue, Modifier.padding(top = 8.dp))
            GenesysPoints(state, neue)
        }
        DayPicker(state, neue, event)
    }
}

/** The Genesys points cap, typed: kept once it is a number in range. The drawer's, and the setup's "What do you play?". */
@Composable
internal fun GenesysCapField(neue: NeueState, modifier: Modifier = Modifier) {
    val p = neue.prefs
    var cap by remember { mutableStateOf(p.genesysCap.toString()) }
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Label("Points cap", Modifier.weight(1f))
        Label("100 unless the event sets another", quiet = true)
    }
    Field(cap, { v ->
        cap = v.filter(Char::isDigit).take(4)
        cap.toIntOrNull()?.takeIf { it in NeuePreferences.MIN_GENESYS_CAP..NeuePreferences.MAX_GENESYS_CAP }
            ?.let { n -> neue.update(debounce = true) { it.copy(genesysCap = n) } }
    }, Modifier.width(120.dp), placeholder = "100")
}

/** The deck's Genesys points against the cap, in words (NEUE-UI §6.15: a figure, never a bar), and the five cards that cost the most. */
@Composable
private fun GenesysPoints(state: DeckBuilderState, neue: NeueState) {
    val r = remember(state.deck, state.rules, state.index) { state.rulesInForce.points(state.deck, state.index::byId) } ?: return
    Column(Modifier.padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Points", Modifier.weight(1f))
            // Over the cap is what needs attention: Medium.
            Words("${r.points} / ${r.cap} · " + if (r.over > 0) "${r.over} over" else "${r.cap - r.points} left", medium = r.over > 0)
        }
        if (r.unknown.isNotEmpty()) {
            Words("${r.unknown.size} card${if (r.unknown.size == 1) "" else "s"} with no points known, counted as 0.", quiet = true)
        }
        val dearest = r.costs.take(5)
        if (dearest.isNotEmpty()) {
            Label("Costliest", Modifier.padding(top = 6.dp), quiet = true)
            dearest.forEach { cost ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(cost.name, Modifier.weight(1f))
                    // "3 × 20 = 60": what each copy costs and what they cost together, never one number for both.
                    Words(if (cost.copies > 1) "${cost.copies} × ${cost.each} = ${cost.total}" else "${cost.total}")
                    Action("Show", { showInDeck(state, neue, cost.id) }, goes = true)
                }
            }
        }
    }
}

/**
 * "Lists and cards as of": Today, A day, or the event's day. The field shows only for A day, with the day it read in
 * words under it, so the date is never in two shapes at opposite edges.
 */
@Composable
private fun DayPicker(state: DeckBuilderState, neue: NeueState, event: PrepEvent?) {
    val p = neue.prefs
    val eventDay = event?.date
    var picking by remember { mutableStateOf(false) }
    val mode = when {
        p.legalAsOf.isBlank() -> if (picking) DayMode.DAY else DayMode.TODAY
        eventDay != null && p.legalAsOf == eventDay && !picking -> DayMode.EVENT
        else -> DayMode.DAY
    }
    var typed by remember { mutableStateOf(p.legalAsOf.takeIf { mode == DayMode.DAY }.orEmpty()) }
    // Android picks a day with its own date picker (1.1.8, finding 6, kai's choice); the desk types it.
    val scope = rememberCoroutineScope()
    val dark = p.theme == NeueTheme.INK
    fun pickDay() {
        scope.launch {
            val day = Platform.pickDay(p.legalAsOf.ifBlank { null }, dark) ?: return@launch
            typed = day
            neue.update { it.copy(legalAsOf = day) }
        }
    }
    Label("Lists and cards as of", Modifier.padding(top = 8.dp))
    val modes = listOfNotNull(DayMode.TODAY, DayMode.DAY, DayMode.EVENT.takeIf { eventDay != null })
    Choice.row(mode, modes, { m ->
        when (m) {
            DayMode.TODAY -> "Today"
            DayMode.DAY -> "A day"
            DayMode.EVENT -> "Event · ${Dates.day(eventDay.orEmpty())}"
        }
    }, { m ->
        when (m) {
            DayMode.TODAY -> {
                picking = false
                neue.update { it.copy(legalAsOf = "") }
            }
            DayMode.DAY -> {
                picking = true
                typed = p.legalAsOf
                if (Platform.picksDays) pickDay()
            }
            DayMode.EVENT -> {
                picking = false
                neue.update { it.copy(legalAsOf = eventDay.orEmpty()) }
            }
        }
    })
    if (mode == DayMode.DAY && Platform.picksDays) {
        // The day in words, and the platform's picker to change it: never a field of dashes on a phone's keyboard.
        val read = Dates.parseDay(p.legalAsOf)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Words(read?.let(Dates::day) ?: "No day chosen yet.", quiet = read == null)
            Action(if (read != null) "Change" else "Choose a day", { pickDay() })
        }
    } else if (mode == DayMode.DAY) {
        Field(typed, { v ->
            typed = v.take(10)
            val day = Dates.parseDay(typed)
            if (day != null) neue.update(debounce = true) { it.copy(legalAsOf = day) }
        }, Modifier.width(160.dp), placeholder = "yyyy-mm-dd")
        val read = Dates.parseDay(typed)
        Words(
            when {
                read != null -> Dates.day(read)
                typed.isBlank() -> "Type a day: 2025-05-01, or 20250501."
                else -> "Not a day yet: 2025-05-01, or 20250501."
            },
            quiet = read == null,
        )
    }
    val rules = state.rulesInForce
    Words(when {
            rules.genesys -> "No Forbidden & Limited list; TCG cards released by then; no Link or Pendulum monsters."
            rules.listName != null -> "The ${rules.listName}, from Yugipedia (CC BY-SA), and the cards released by then."
            rules.asOf != null -> "The cards released by then."
            else -> "The current Forbidden & Limited List, and the cards released so far."
        }, quiet = true)
}

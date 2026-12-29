package com.kaiharimoto.neue.prep

import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Label
import androidx.compose.runtime.getValue
import java.io.File
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.whileWanted
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/*
 * Your odds at the event (Phase G, G.5; the red team's M1, M3, M4; mockup B): the expected match win with its range and the
 * games behind it, the chance of making the cut at that rate, the games to practise next, and each matchup's rates with
 * their ranges, in figures. One reading ([EventOdds]) feeds the plan, the practice tab and Format, so a number is the same wherever
 * it is shown.
 */

/**
 * The deck's games from the one ledger (Phase G, G.8: `MatchupLedger`, [ledger]), read off the frame thread whenever Prep's
 * document, the field, the deck or its versions change; null until then.
 */
@Composable
internal fun rememberLedger(prep: Prep, web: DeckWeb?, mine: StoredDeck?): State<LedgerRead?> {
    val h = LocalEffectsHolders.current
    val revision = h?.versions?.revision ?: 0
    // Keyed on what the ledger reads, never the whole document: a name typed on the plan is not a game.
    val doc = prep.doc
    return produceState<LedgerRead?>(null, doc.games, doc.sources, doc.earlier, web?.entries, mine?.entry?.id, revision) {
        value = if (h == null) {
            val games = doc.games.filter { mine == null || it.deckId == mine.entry.id }
            LedgerRead(MatchupLedger.select(games, doc.sources), games, MatchupLedger.bySource(games), null)
        } else {
            whileWanted { h.ledger(mine?.entry?.id, web, doc) }.getOrNull()
        }
    }
}

/** The event's reading from [ledger]'s games, made off the frame thread whenever they, the field or the event change. */
@Composable
internal fun rememberEventOdds(ledger: LedgerRead?, event: PrepEvent, web: DeckWeb?, mine: StoredDeck?, library: List<StoredDeck>): State<EventOdds.Reading?> {
    val names = remember(library, web?.entries) { library.filter { web?.entry(it.entry.id) != null }.associate { it.entry.id to it.entry.name } }
    return produceState<EventOdds.Reading?>(null, ledger, web?.entries, event, mine?.entry?.id, names) {
        val games = ledger?.games ?: return@produceState
        val entries = web?.entries.orEmpty()
        value = withContext(Dispatchers.Default) { EventOdds.read(games, entries, event, mine?.entry?.id, mine?.entry?.name, names = names) }
    }
}

/** "Your odds at this event", beside the countdown: the match win, the cut, and the next games. */
@Composable
internal fun OddsBox(r: EventOdds.Reading?, event: PrepEvent) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        // Board `08-prep`: the figure in Title, its range and games in words beside it, then what it means, line by line.
        Label("Your odds at this event")
        val i = r?.interval
        if (r == null || i == null) {
            Words("Give the field's decks their shares on Format, and the match win to expect against it stands here with its range.", quiet = true)
        } else {
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                Title(EventOdds.pct(i.point))
                Words("${EventOdds.pct(i.low)}–${EventOdds.pct(i.high)} · ${r.games} ${if (r.games == 1) "game" else "games"}", Modifier.padding(bottom = NuGrid.unit / 2))
            }
            val cut = r.cut
            when {
                cut != null -> Words("Top ${r.swiss?.topCut}: ${EventOdds.pct(cut)} at this rate. ${r.cutRecord}.")
                event.attendance == 0 -> Words("Give the expected players for the chance of making the cut.", quiet = true)
            }
            r.next?.takeIf { it.gain >= 0.5 }?.let { Words("Practise next: ${PracticePlan.words(it)}.") }
            r.other?.let { Words("${it.share}% of the room is decks the web does not hold, at ${EventOdds.pct(it.matchWin)}.", quiet = true) }
            if (event.countTime) Words("A match too long for the round counts as the loss it is.", quiet = true)
            Words("Rounds are read as independent at one rate, which pairing by record is not quite: a planning number.", quiet = true)
        }
    }
}

/**
 * A rate's range on 0–100 %, once a line and a square in ink: the range is said in figures beside it now, the guide's odds
 * form (NEUE-UI §6.19), so this keeps its place and draws nothing. A caller that says the range in words can let it go.
 */
@Composable
internal fun RangeLine(low: Double, point: Double, high: Double, modifier: Modifier, faint: Boolean = false) {
    Spacer(modifier)
}

/** Fewer games than this, and a rate is quiet: it says little yet. */
private const val FEW = 5

/**
 * Each matchup's rates by turn with their 95 % ranges in figures (the red team: Prep drew flat bars), the games beside each,
 * the cells under five games quiet, and the roll's call beside them.
 */
@Composable
internal fun RateDots(rows: List<TestStats.Row>, calls: Map<String, TestStats.TurnCall>, phone: Boolean) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // The whole columns leave the names no room in a narrow page (B302): there it stands as on a phone.
        val narrow = phone || maxWidth < RATES_WIDE * LocalDensity.current.fontScale
        Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Label("Against", Modifier.weight(1f), quiet = true)
                Label(if (narrow) "First" else "Going first", Modifier.width(if (narrow) 96.dp else 160.dp), quiet = true)
                Label(if (narrow) "Second" else "Going second", Modifier.width(if (narrow) 96.dp else 160.dp), quiet = true)
                if (!narrow) Label("Win the roll", Modifier.width(200.dp), quiet = true)
            }
            rows.forEach { r ->
                key(r.opponent) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Words(r.name, Modifier.weight(1f), maxLines = 1)
                            Cell(r.first, Modifier.width(if (narrow) 96.dp else 160.dp))
                            Cell(r.second, Modifier.width(if (narrow) 96.dp else 160.dp))
                            if (!narrow) Words(calls[r.opponent]?.let(EventOdds::callWords) ?: "", Modifier.width(200.dp), maxLines = 2)
                        }
                        if (narrow) calls[r.opponent]?.let { Words("Win the roll: ${EventOdds.callWords(it)}", quiet = true) }
                    }
                }
            }
            Words("Each rate with its games, and its 95% range under it; quiet under $FEW games. Only Game 1's turn is yours to choose: after it the loser chooses.", quiet = true)
        }
    }
}

/** The least the table of rates is wide with its columns whole, in dp at letters of their own size. */
private val RATES_WIDE = 720.dp

@Composable
private fun Cell(r: TestStats.Rate, modifier: Modifier) {
    Column(modifier) {
        Words(if (r.games == 0) "--" else "${EventOdds.pct(r.pct)} · ${r.games}", quiet = r.games < FEW, maxLines = 1)
        if (r.games > 0) {
            val (lo, hi) = r.wilson()
            Label("${EventOdds.pct(lo)}–${EventOdds.pct(hi)}", quiet = true)
        }
    }
}

/**
 * Readings of Ai's code for the event's deck (W.4e): a classifier's classes, each labelled Ai's code, beside the odds and
 * never part of them — `EventOdds` and `TestStats` never read these files.
 */
@Composable
internal fun CodeReadingsBox(deckId: String?) {
    val readings by produceState(emptyList<CodeReading>(), deckId) {
        value = if (deckId == null) emptyList() else withContext(Dispatchers.IO) {
            File(File(Platform.dataDir, "ai"), CodeReading.dir(deckId)).listFiles().orEmpty()
                .filter { it.isFile && it.name.endsWith(".json") }
                .mapNotNull { f -> runCatching { CodeReading.read(f.readText()) }.getOrNull() }
                .sortedBy { it.name }
        }
    }
    if (readings.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label("Readings of Ai's code · not part of your odds")
        readings.forEach { r -> Words(r.words()) }
    }
}

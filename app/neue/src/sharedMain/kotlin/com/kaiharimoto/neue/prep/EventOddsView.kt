package com.kaiharimoto.neue.prep

import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Label
import androidx.compose.runtime.getValue
import java.io.File
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.ai.code.CodeReading
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.RowText
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/*
 * Your odds at the event (Phase G, G.5; the red team's M1, M3, M4; mockup B): the expected match win with its range and the
 * games behind it, the chance of making the cut at that rate, the games to practise next, and each matchup's rates as dots
 * with their ranges. One reading ([EventOdds]) feeds the plan, the practice tab and Format, so a number is the same wherever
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
            runCatching { h.ledger(mine?.entry?.id, web, doc) }.getOrNull()
        }
    }
}

/** The event's reading from [ledger]'s games, made off the frame thread whenever they, the field or the event change. */
@Composable
internal fun rememberEventOdds(ledger: LedgerRead?, event: PrepEvent, web: DeckWeb?, mine: StoredDeck?): State<EventOdds.Reading?> =
    produceState<EventOdds.Reading?>(null, ledger, web?.entries, event, mine?.entry?.id) {
        val games = ledger?.games ?: return@produceState
        val entries = web?.entries.orEmpty()
        value = withContext(Dispatchers.Default) { EventOdds.read(games, entries, event, mine?.entry?.id, mine?.entry?.name) }
    }

/** "Your odds at this event", beside the countdown: the match win, the cut, and the next games. */
@Composable
internal fun OddsBox(r: EventOdds.Reading?, event: PrepEvent) {
    val c = Mu.colors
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

/** A rate's range on 0–100 % in ink: a faint rule at 50, the range a line, the point a square. */
@Composable
internal fun RangeLine(low: Double, point: Double, high: Double, modifier: Modifier, faint: Boolean = false) {
    val c = Mu.colors
    Box(
        modifier.drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = v.coerceIn(0.0, 1.0).toFloat() * w
            drawLine(c.ink12, Offset(0f, mid), Offset(w, mid), 1.dp.toPx())
            drawLine(c.ink25, Offset(x(0.5), 0f), Offset(x(0.5), size.height), 1.dp.toPx())
            val ink = if (faint) c.ink25 else c.ink
            drawLine(ink, Offset(x(low), mid), Offset(x(high), mid), 2.dp.toPx())
            val d = 6.dp.toPx()
            drawRect(ink, Offset(x(point) - d / 2, mid - d / 2), Size(d, d))
        },
    )
}

/** A rate as a dot with its Wilson range; hollow and faint under [FEW] games, a dash with none. */
@Composable
private fun RateDot(r: TestStats.Rate, modifier: Modifier) {
    val c = Mu.colors
    val few = r.games < FEW
    Box(
        modifier.drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = v.coerceIn(0.0, 1.0).toFloat() * w
            drawLine(c.ink25, Offset(x(0.5), 0f), Offset(x(0.5), size.height), 1.dp.toPx())
            if (r.games == 0) return@drawBehind
            val (lo, hi) = r.wilson()
            val ink = if (few) c.ink25 else c.ink
            drawLine(ink, Offset(x(lo), mid), Offset(x(hi), mid), 1.5.dp.toPx())
            val d = 6.dp.toPx()
            val at = Offset(x(r.pct) - d / 2, mid - d / 2)
            if (few) {
                drawRect(c.paper, at, Size(d, d))
                drawRect(c.ink45, at, Size(d, d), style = Stroke(1.dp.toPx()))
            } else {
                drawRect(ink, at, Size(d, d))
            }
        },
    )
}

/** Fewer games than this, and a rate is drawn faint: it says little yet. */
private const val FEW = 5

/**
 * Each matchup's rates by turn as dots with their 95 % ranges (the red team: Prep drew flat bars), the games under each, the
 * cells under five games faint, and the roll's call beside them.
 */
@Composable
internal fun RateDots(rows: List<TestStats.Row>, calls: Map<String, TestStats.TurnCall>, phone: Boolean) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("Against", Modifier.weight(1f), quiet = true)
            Label(if (phone) "First" else "Going first", Modifier.width(if (phone) 96.dp else 160.dp), quiet = true)
            Label(if (phone) "Second" else "Going second", Modifier.width(if (phone) 96.dp else 160.dp), quiet = true)
            if (!phone) Label("Win the roll", Modifier.width(200.dp), quiet = true)
        }
        rows.forEach { r ->
            key(r.opponent) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        RowText(r.name, Modifier.weight(1f), color = c.ink)
                        Cell(r.first, Modifier.width(if (phone) 96.dp else 160.dp))
                        Cell(r.second, Modifier.width(if (phone) 96.dp else 160.dp))
                        if (!phone) Small(calls[r.opponent]?.let(EventOdds::callWords) ?: "", Modifier.width(200.dp), color = c.ink70, maxLines = 2)
                    }
                    if (phone) calls[r.opponent]?.let { Help("Win the roll: ${EventOdds.callWords(it)}") }
                }
            }
        }
        Help("Each dot is the rate with its 95% range; faint under $FEW games. Only Game 1's turn is yours to choose: after it the loser chooses.")
    }
}

@Composable
private fun Cell(r: TestStats.Rate, modifier: Modifier) {
    val c = Mu.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        RateDot(r, Modifier.fillMaxWidth().height(10.dp))
        Mono(if (r.games == 0) "--" else "${EventOdds.pct(r.pct)} · ${r.games}", color = if (r.games < FEW) c.ink45 else c.ink70)
    }
}

/**
 * Readings of Ai's code for the event's deck (W.4e): a classifier's classes, each labelled Ai's code, beside the odds and
 * never part of them — `EventOdds` and `TestStats` never read these files.
 */
@Composable
internal fun CodeReadingsBox(deckId: String?) {
    val c = Mu.colors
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
        readings.forEach { r -> Small(r.words(), color = c.ink) }
    }
}

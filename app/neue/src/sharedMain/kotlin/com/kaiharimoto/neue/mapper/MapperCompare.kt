package com.kaiharimoto.neue.mapper

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHands
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishWords
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.Share
import com.kaiharimoto.mastertool.core.duel.mapper.StarterOdds
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Ablation
import com.kaiharimoto.mastertool.core.duel.mapper.compare.ChangedHand
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareAsk
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareWords
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CoverageGuard
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckChange
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckCoverage
import com.kaiharimoto.mastertool.core.duel.mapper.compare.HandAnswer
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Variants
import com.kaiharimoto.mastertool.core.duel.match.series.MatchSeries
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesDeck
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.effects.CoverageStrip
import com.kaiharimoto.neue.effects.WriteThese
import com.kaiharimoto.neue.effects.goldfishDeck
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid

/*
 * Phase G on page 10 (`docs/phases/G.md` §G.2, mockup D): the library led by board depth — how many hands end on at least
 * one, two, three interruptions, with their ranges — and what the engine can play beside it; "Compare with…", a change or
 * another deck on the same hands; on the Starters tab the exact chance of opening a mapped starter and each card's worth
 * without it.
 */

/** The ask a comparison or "without it" is put: at least [n] interruptions, or the filters on screen. */
internal fun askOf(n: Int, query: BoardPreset): CompareAsk =
    if (n == 0 && query.filters.isNotEmpty()) CompareAsk.of(query.copy(name = "the boards your filters ask for")) else CompareAsk.interruptions(n.coerceAtLeast(1))

/** Board depth, the coverage line, and Compare with…: over the library, once hands are counted. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DepthStrip(h: NeueHolders, phone: Boolean) {
    val m = h.mapper
    val run = m.counted
    val deck = h.builder.deck
    val coverage = remember(deck, h.effects.revision, h.effects.loaded) { DeckCoverage.of(h.goldfishDeck(), h.goldfishKit()) }
    Column(
        Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        val title = "Board depth ${if (m.first) "going first" else "going second"}"
        val actions: @Composable () -> Unit = {
            Action("Search the ratios", { m.searchingRatios = true }, opens = true, enabled = !m.busy || m.ratios != null, reason = "A run is going")
            Action("Compare with…", { m.comparing = true }, enabled = !m.busy, reason = "A run is going")
        }
        // On a phone the title has its own line: beside the two actions it was cut to "Board depth goin…" (slice 9's pass).
        if (phone) {
            Label(title)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) { actions() }
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Label(title, Modifier.weight(1f))
                actions()
            }
        }
        if (run != null) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(if (phone) 16.dp else 32.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                (1..3).forEach { n -> key(n) { DepthCell(n, run.share { it.interruptions >= n }) } }
            }
        } else {
            Words("Map hands to count how often a hand ends on one, two or three interruptions.")
        }
        CoverageStrip(h, coverage, "the cards the Mapper plays as inert in ${h.builder.deckName.ifBlank { "the deck" }}")
    }
    Space(height = NuGrid.line / 2)
}

/** One depth: its label, the share as the one figure, its range under it. */
@Composable
private fun DepthCell(n: Int, s: Share) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Label(if (n == 1) "At least 1 interruption" else "At least $n interruptions")
        Title(GoldfishWords.pct(s.share))
        Words("95 %: ${GoldfishWords.interval(s.hits, s.of)} · ${GoldfishWords.count(s.of)} hands", quiet = true)
    }
}

// ---- Compare with… ------------------------------------------------------------------------------------------------

private enum class Against(val words: String) { CHANGE("A change"), DECK("Another deck") }

/** "Compare with…": a change (cut, add, swap) or another saved deck, put to the deck as it is on the same hands. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CompareDialog(h: NeueHolders) {
    val m = h.mapper
    if (!m.comparing) return
    val phone = LocalPhone.current
    val index = h.builder.index
    fun name(code: Int) = index.byId(CardId(code))?.name ?: if (code == com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit.BLANK) "a blank card" else "#$code"
    var against by remember { mutableStateOf(if (m.presetDeck != null) Against.DECK else Against.CHANGE) }
    val presetDeck = remember { m.presetDeck }
    // A change asked for elsewhere (the inspector's 41st card) fills the dialog in, once.
    val preset = remember { m.preset }
    LaunchedEffect(Unit) { m.preset = null }
    var out by remember { mutableStateOf(preset?.out) }
    var into by remember { mutableStateOf(preset?.into) }
    var copies by remember { mutableStateOf(preset?.copies ?: 1) }
    var typed by remember { mutableStateOf("") }
    var other by remember { mutableStateOf<StoredDeck?>(null) }
    var depth by remember { mutableStateOf(1) }
    var editing by remember { mutableStateOf(m.compared == null) }
    // Measured by (G2.1): the same hands, or simulated matches against the field; a run playing is shown as it plays.
    var by by remember { mutableStateOf(if (m.presetMatches || h.series.running != null || h.series.showing != null) MeasuredBy.MATCHES else MeasuredBy.HANDS) }
    var shownRun by remember { mutableStateOf(h.series.running ?: h.series.showing) }
    LaunchedEffect(Unit) {
        m.presetMatches = false
        h.series.showing = null
    }
    val kit = remember(h.effects.revision, h.effects.loaded, index) { h.goldfishKit() }
    val a = remember(h.builder.deck, index) { h.goldfishDeck() }
    val deckCards = remember(a, kit) { (a.main + a.extra).map(kit::canonical).distinct().sortedBy { name(it) } }
    val library by produceState(emptyList<StoredDeck>(), m.comparing) { value = h.webs.libraryDecks().filter { it.entry.id != h.builder.deckId } }
    // Another deck asked for elsewhere (Ai's match_request) is chosen once the library is read.
    LaunchedEffect(library) {
        if (presetDeck != null && other == null) library.firstOrNull { it.entry.id == presetDeck }?.let { other = it }
        m.presetDeck = null
    }
    val found = remember(typed, index) { if (typed.trim().length < 2) emptyList() else index.search(typed.trim(), limit = 8).cards }
    val isExtra: (Int) -> Boolean = { code -> index.byId(CardId(code))?.isExtraDeck == true }
    // The variant and its words, as chosen.
    val variant: Pair<GoldfishDeck, String>? = remember(against, out, into, copies, other, a, index) {
        when (against) {
            Against.CHANGE -> {
                if (out == null && into == null) null
                else Variants.apply(a, listOf(DeckChange(out, into, copies)), isExtra)?.let { b ->
                    b to changeWords(out, into, copies) { name(it) }
                }
            }
            Against.DECK -> other?.let { s ->
                val d = s.entry.deck
                GoldfishDeck(d.main.map { it.value }, d.extra.map { it.value }, s.entry.id, Ledger.fingerprint(d, index::byId), s.entry.name) to s.entry.name
            }
        }
    }
    val guard = remember(variant, kit) { variant?.let { CoverageGuard.check(a, it.first, kit) } }
    // The two versions as a series plays them: the builder's deck as it is, and the change made to it or the other deck.
    val seriesA = remember(h.builder.deck) { SeriesDeck(h.builder.deckId ?: "deck", h.builder.deckName, h.builder.deck) }
    val seriesB: Pair<SeriesDeck, String?>? = remember(against, out, into, copies, other, seriesA, variant) {
        when (against) {
            Against.CHANGE -> if (out == null && into == null) null else MatchSeries.changed(
                seriesA.deck, DeckChange(out, into, copies), { index.byId(it)?.isExtraDeck == true }, kit::canonical,
            )?.let { SeriesDeck("${seriesA.id}+", variant?.second ?: "The change", it) to null }
            Against.DECK -> other?.let { s -> SeriesDeck(s.entry.id, s.entry.name, h.webs.deckOf(s, h.builder)) to s.entry.id }
        }
    }
    val ask = askOf(depth, m.query)
    NuDialog(
        "Compare with…",
        { m.closeCompare() },
        width = 720.dp,
        description = if (by == MeasuredBy.MATCHES) {
            "The deck as it is against a change or another deck, by best-of-three matches against the field of its web: both versions on the same seeds, so only what the change does can differ."
        } else {
            "The deck as it is against a change or another deck, ${if (m.first) "going first" else "going second"}, on the same hands: each hand dealt both ways, so only the hands the change touches can differ."
        },
        footer = {
            // Close first, the run last (board 04: the primary last, a verb and its object).
            Action("Close", { m.closeCompare() })
            if (by == MeasuredBy.MATCHES) {
                if (shownRun != null && h.series.running == null) Action("New comparison", { shownRun = null })
            } else if (editing || m.compared == null) {
                Action(
                    "Compare the two",
                    {
                        val v = variant ?: return@Action
                        if (m.startCompare(a, v.first, v.second, ask, kit) != null || m.compared?.result != null) editing = false
                    },
                    primary = true,
                    enabled = variant != null && guard?.ok == true && !m.busy,
                    reason = when {
                        m.busy -> "A run is going"
                        variant == null -> "Choose the change, or the deck"
                        else -> "The two versions cannot be compared fairly yet"
                    },
                )
            } else {
                Action("Change it", { editing = true }, enabled = !m.busy, reason = "Stop the comparison first")
            }
        },
    ) {
        val result = m.compared
        val run = shownRun
        when {
            by == MeasuredBy.MATCHES && run != null -> SeriesResultPanel(h, run)
            by == MeasuredBy.HANDS && !editing && result != null -> CompareResult(h, result, ::name)
            else -> Form {
                Labelled("Measured by") { Choice.row(by, MeasuredBy.entries, { it.words }, { by = it }, Modifier.flushStart()) }
                Labelled("Against") { Choice.row(against, Against.entries, { it.words }, { against = it }, Modifier.flushStart()) }
                when (against) {
                    Against.CHANGE -> {
                        // The cards to choose from, each a word that stays on while chosen (§6.5 A), flush on wrapping lines.
                        Labelled("Cut") {
                            FlowRow(Modifier.flushStart()) {
                                deckCards.forEach { code -> key(code) { Action(name(code), { out = if (out == code) null else code }, toggled = out == code, caption = "Cut") } }
                            }
                        }
                        Column {
                            Field(typed, { typed = it }, Modifier.widthIn(max = 360.dp).fillMaxWidth(), label = "Add", placeholder = "A card's name")
                            FlowRow(Modifier.flushStart()) {
                                into?.let { code -> Action(name(code), { into = null }, toggled = true, caption = "Remove") }
                                found.filter { it.id.value != into }.forEach { card -> key(card.id.value) { Action(card.name, { into = kit.canonical(card.id.value); typed = "" }, toggled = false, caption = "Add") } }
                            }
                        }
                        Labelled("Copies") {
                            Choice.row(copies, listOf(1, 2, 3), { it.toString() }, { copies = it }, Modifier.flushStart())
                            Words("Cut and add together swap them: each new copy is dealt where a cut one was.", quiet = true)
                        }
                    }
                    Against.DECK -> Labelled("The other deck") {
                        if (library.isEmpty()) Words("No other saved deck yet.", quiet = true)
                        FlowRow(Modifier.flushStart()) {
                            library.forEach { s -> key(s.entry.id) { Action(s.entry.name, { other = if (other?.entry?.id == s.entry.id) null else s }, toggled = other?.entry?.id == s.entry.id, caption = "Against") } }
                        }
                    }
                }
                if (by == MeasuredBy.MATCHES) {
                    val (b, bId) = seriesB ?: (null to null)
                    // A card the change brings in or cuts that is not written would play as a blank: refused, as on the same hands.
                    val unwritten = guard?.takeIf { it.unwritten.isNotEmpty() }?.let { CompareWords.refused(it, ::name) }
                    SeriesSetupPanel(h, seriesA, b, bId, variant?.second ?: b?.name.orEmpty(), kit, unwritten) { id -> shownRun = id }
                    if (unwritten != null) WriteThese(h, guard.unwritten, "the cards a comparison of ${h.builder.deckName} needs")
                } else {
                    Labelled("What a hand is asked") {
                        Choice.row(depth, listOfNotNull(1, 2, 3, 0.takeIf { m.query.filters.isNotEmpty() }), { if (it == 0) "Your filters" else if (it == 1) "≥ 1 interruption" else "≥ $it interruptions" }, { depth = it }, Modifier.flushStart())
                        variant?.let { (_, words) -> Words("$words. ${if (m.first) "Going first" else "Going second"}, from seed ${m.seed}.") }
                    }
                    guard?.let { g ->
                        // Why it cannot be compared yet, in Medium: no box (§6.11).
                        if (!g.ok) {
                            Column {
                                Words(CompareWords.refused(g, ::name), medium = true)
                                if (g.unwritten.isNotEmpty()) WriteThese(h, g.unwritten, "the cards a comparison of ${h.builder.deckName} needs")
                            }
                        }
                        g.questions.forEach { q -> Words(q) }
                    }
                }
            }
        }
    }
}

/** A comparison's answer: the headline, the verdict, the changed hands, each openable both ways. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CompareResult(h: NeueHolders, x: Mappers.Compared, name: (Int) -> String) {
    val m = h.mapper
    var all by remember(x) { mutableStateOf(false) }
    val r = x.result
    val refused = r?.guard?.takeIf { !it.ok }
    // One form; no `return@Column` out of its inline lambda (NonLocalReturnTest): the three states are a when.
    Form {
        Column {
            Words(x.label, medium = true, maxLines = 2)
            Words("Asked: ${x.ask}. ${if (x.first) "Going first" else "Going second"}, from seed ${x.seed}.", quiet = true)
        }
        when {
            r == null -> {
                val p = x.progress
                // Working, its figure the hands so far (§6.19: a meter is a figure); Stop beside it.
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    Working(
                        if (p == null) "Dealing the first hands both ways" else "Comparing",
                        p?.let { "${GoldfishWords.count(it.hands)} of ${GoldfishWords.count(it.most)} hands · ${PairedMath.points(it.paired.difference)} points (95 %: ${CompareWords.interval(it.paired.interval)})" },
                        Modifier.weight(1f, fill = false).padding(horizontal = NuGrid.unit),
                    )
                    Action("Stop", m::stop)
                }
                Words("It stops by itself once the answer is known: the interval clear of zero, or within a point either way.", quiet = true)
            }
            refused != null -> Column {
                Words(CompareWords.refused(refused, name), medium = true)
                if (refused.unwritten.isNotEmpty()) WriteThese(h, refused.unwritten, "the cards a comparison of ${h.builder.deckName} needs")
            }
            else -> {
                val p = r.paired
                Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.pane)) {
                    Column {
                        Label("As it is")
                        Title(GoldfishWords.pct(p.a))
                    }
                    Column {
                        Label("With the change")
                        Title(GoldfishWords.pct(p.b))
                    }
                    Column {
                        Label("Difference")
                        Title("${PairedMath.points(p.difference)} pts")
                        Words("95 %: ${CompareWords.interval(p.interval)}", quiet = true)
                    }
                }
                Column {
                    CompareWords.all(r, x.ask).drop(1).forEach { Words(it) }
                    Words(
                        "${GoldfishWords.count(p.hands)} hands dealt both ways · ${GoldfishWords.count(r.mappedA + r.mappedB)} maps searched, ${GoldfishWords.count(r.cachedA + r.cachedB)} already known" +
                            if (r.rechecked > 0) " · ${r.rechecked} undecided hands searched again with five times the room" else "",
                        quiet = true,
                    )
                }
                if (r.changed.isNotEmpty()) {
                    Labelled("The hands that changed") {
                        val shown = if (all) r.changed else r.changed.take(10)
                        shown.forEach { ch -> key(ch.k) { ChangedRow(h, x, ch, name) } }
                        if (r.changed.size > 10) Action(if (all) "Fewer" else "All ${r.changed.size}", { all = !all }, Modifier.flushStart())
                    }
                }
            }
        }
    }
}

/** "Cut 1 Ash Blossom, add 1 Droll": the change in a sentence that starts with its verb. */
private fun changeWords(out: Int?, into: Int?, copies: Int, name: (Int) -> String): String = when {
    out != null && into != null -> "Cut $copies ${name(out)}, add $copies ${name(into)}"
    out != null -> "Cut $copies ${name(out)}"
    into != null -> "Add $copies ${name(into)}"
    else -> ""
}

@Composable
private fun ChangedRow(h: NeueHolders, x: Mappers.Compared, ch: ChangedHand, name: (Int) -> String) {
    fun word(a: HandAnswer) = when (a) {
        HandAnswer.YES -> "reaches it"
        HandAnswer.NO -> "does not"
        HandAnswer.UNDECIDED -> "undecided"
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Label("#${ch.k + 1}", Modifier.width(48.dp), quiet = true)
        Column(Modifier.weight(1f)) {
            Words(ch.handB.joinToString(", ") { name(it) }, maxLines = 2)
            Words("As it is ${word(ch.a)}; with the change ${word(ch.b)}.")
        }
        Action("As it is", { openHand(h, x.a, x, ch.k, "as it is") })
        Action("With it", { openHand(h, x.b, x, ch.k, "with the change") })
    }
}

/** Hand [k] of [deck] in the comparison [x], opened on the Duel page as an unsaved replay. */
private fun openHand(h: NeueHolders, deck: GoldfishDeck, x: Mappers.Compared, k: Int, words: String) {
    val kit = h.goldfishKit()
    val main = deck.main.map(kit::canonical)
    val game = GoldfishHands.game(main, deck.extra.map(kit::canonical), x.seed, k, x.first, h.builder.deckName, keyAs = deck.keyAs?.map(kit::canonical))
    h.duel.openGame("Hand ${k + 1}, $words (${x.label})", game)
    h.mapper.comparing = false
    h.neue.go(Page.DUEL)
    h.neue.note = Note("Hand ${k + 1} $words, dealt as the comparison dealt it. Play it out; nothing is kept unless you keep it.")
}

// ---- the starters: exact odds, and each card without it -------------------------------------------------------------

/**
 * Over the starter table: the exact chance of opening a mapped starter that reaches the ask (singles and pairs only, so at
 * least this), what it says about the groups, and each card's worth without it.
 */
@Composable
internal fun StarterOddsLine(h: NeueHolders, rows: List<StarterTable.Row>, phone: Boolean) {
    val m = h.mapper
    val lib = m.side.library
    val kit = remember(h.effects.revision, h.effects.loaded, h.builder.index) { h.goldfishKit() }
    val main = remember(h.builder.deck, kit) { h.goldfishDeck().main.map(kit::canonical) }
    val ask = askOf(1, m.query)
    val odds = remember(rows, lib, main) { StarterOdds.of(rows, lib, main, ask.passes) }
    val groups = h.builder.groups
    val audit = remember(rows, lib, groups) {
        StarterOdds.audit(rows, lib, ask.passes, { code -> groups.groupOf(CardId(code))?.let { groups.byId(it)?.name } }) { code ->
            h.builder.index.byId(CardId(code))?.name ?: "#$code"
        }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (odds != null) {
            Words(
                "Opening a mapped starter that reaches ${ask.name}: ${GoldfishWords.pct(odds.first)} going first, ${GoldfishWords.pct(odds.second)} going second — " +
                    "counted exactly over every hand. Singles and pairs only, so at least this.",
            )
        }
        audit.take(4).forEach { Words(it) }
        val w = m.without
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Words(
                if (w == null) "Without it: each engine card's copies cut one at a time for a blank, the same hands dealt, and the hands that lose ${ask.name} counted."
                else "Without it: on ${GoldfishWords.count(w.hands)} hands each, ${w.ask}${if (w.first != m.first) " (the other side)" else ""}.",
                Modifier.weight(1f),
                quiet = true,
            )
            Action(
                if (w == null) "Measure each card" else "Measure again",
                { m.startWithout(h.goldfishDeck(), kit, ask, Ablation.Copies.ONE) },
                enabled = !m.busy,
                reason = "A run is going",
            )
        }
    }
}

/**
 * A starter's worth without one copy of it, "−4.2" points, or empty when it was not measured on this deck ([print]) and side.
 */
internal fun withoutWords(h: NeueHolders, row: StarterTable.Row, print: String): String {
    val m = h.mapper
    val w = m.without ?: return ""
    if (row.cards.size != 1 || w.first != m.first || w.print != print) return ""
    val r = w.rows[row.cards[0]] ?: return ""
    return PairedMath.points(-r.worth)
}

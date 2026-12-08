package com.kaiharimoto.neue.mapper

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishWords
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareAsk
import com.kaiharimoto.mastertool.core.duel.mapper.compare.FieldHold
import com.kaiharimoto.mastertool.core.duel.mapper.compare.RatioSearch
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.effects.goldfishDeck
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.NuGrid

/*
 * "Search the ratios" (Phase G part two, G2.4; `docs/phases/G2.md` §8): one more of an engine card for one fewer of another,
 * each swap compared with the deck as it is on the same hands, the field's interruptions in the other seat's hand at their
 * shares; called by Holm over the swaps, so the family is held to one false call in twenty. A swap worth keeping opens in
 * Compare — on the same hands, or played out by simulated matches.
 */

/** Hands a swap may be given. */
private val RATIO_HANDS = listOf(200, 400, 800)

/** The other seat's interruptions for the open deck: the suite's field cards at their shares, or null when it holds none. */
fun fieldHold(h: NeueHolders): FieldHold? {
    val kit = h.goldfishKit()
    val copies = h.field.read?.profile?.interaction()?.associate { it.card.value to it.mean }.orEmpty()
    return FieldHold.of(h.mapper.suite, written = { kit.book.has(it) }, copies = { code -> copies[code] })
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun RatioDialog(h: NeueHolders) {
    val m = h.mapper
    if (!m.searchingRatios) return
    val c = Mu.colors
    val index = h.builder.index
    fun name(code: Int) = index.byId(CardId(code))?.name ?: "#$code"
    val kit = remember(h.effects.revision, h.effects.loaded, index) { h.goldfishKit() }
    val deck = remember(h.builder.deck, index) { h.goldfishDeck() }
    val limits = h.builder.limits
    val swaps = remember(deck, kit, limits) {
        RatioSearch.swaps(deck, kit, allowed = { code -> index.byId(CardId(code))?.let { limits.statusOf(it).maxCopies } ?: 3 }, most = RatioSearch.CAP)
    }
    val held = remember(m.suite, kit, h.field.read) { fieldHold(h) }
    var chosen by remember(swaps) { mutableStateOf(swaps.take(RatioSearch.MOST).toSet()) }
    var depth by remember { mutableStateOf(1) }
    var hands by remember { mutableStateOf(RatioSearch.HANDS) }
    var useField by remember(held) { mutableStateOf(held != null && held.sets.isNotEmpty()) }
    val shown = m.ratios
    var editing by remember { mutableStateOf(shown == null) }
    val running = m.running?.kind == Mappers.Kind.RATIOS
    MuDialog(
        "Search the ratios",
        { m.closeRatios() },
        width = 720.dp,
        description = "One more copy of an engine card for one fewer of another, each swap set against the deck as it is on the same hands, " +
            "${if (m.first) "going first" else "going second"}. A swap is called better or worse only when it holds across every swap asked.",
        footer = {
            Action("Close", { m.closeRatios() })
            if (editing || shown == null) {
                Action(
                    "Search the swaps",
                    {
                        val ask = CompareAsk.interruptions(depth)
                        val list = swaps.filter { it in chosen }
                        if (m.startRatios(deck, kit, list, ask, held.takeIf { useField }, hands) != null) editing = false
                    },
                    primary = true, enabled = chosen.isNotEmpty() && !m.busy, reason = if (m.busy) "A run is going" else "Choose a swap",
                )
            } else if (running) {
                Action("Stop", m::stop)
            } else {
                Action("Search again", { editing = true }, enabled = !m.busy, reason = "A run is going")
            }
        },
    ) {
        if (!editing && shown != null) {
            RatioResult(h, shown, ::name)
        } else if (swaps.isEmpty()) {
            Words("No swap to ask: every engine card is at its limit, or the engine is one card. Write more of the deck's effects, or open Compare with… for a card it does not play.")
        } else {
            Form {
                // Each swap a word that stays on while it is asked (§6.5 A), flush on wrapping lines.
                Labelled("The swaps · ${chosen.size} of ${swaps.size}") {
                    FlowRow(Modifier.flushStart()) {
                        swaps.forEach { s ->
                            key(s) {
                                Action(RatioSearch.swapWords(s, ::name), { chosen = if (s in chosen) chosen - s else chosen + s }, toggled = s in chosen, caption = if (s in chosen) "Leave out" else "Ask")
                            }
                        }
                    }
                    Words("The third copy of one card against the second of another comes first. Each swap deals its new copy where the cut one was.", quiet = true)
                }
                Labelled("What a hand is asked") { Choice.row(depth, listOf(1, 2, 3), { if (it == 1) "≥ 1 interruption" else "≥ $it interruptions" }, { depth = it }, Modifier.flushStart()) }
                Labelled("Hands for each swap") { Choice.row(hands, RATIO_HANDS, { GoldfishWords.count(it) }, { hands = it }, Modifier.flushStart()) }
                Labelled("The other seat") {
                    if (held == null) {
                        Words("The stress suite holds none of the field's interruptions: add them on the Stress tab (From the field) to search against them. Until then the goldfish alone.", quiet = true)
                    } else {
                        Words("Holds the field's interruptions at their shares", quiet = true)
                        Toggle(useField && held.sets.isNotEmpty(), { useField = it && held.sets.isNotEmpty() }, Modifier.flushStart(), name = "The other seat holds the field's interruptions")
                        Words(RatioSearch.heldWords(held.takeIf { useField }, ::name))
                    }
                }
                Words(
                    "${chosen.size} swaps × ${GoldfishWords.count(hands)} hands, each hand mapped both ways" +
                        (if (useField && held != null) " and stress tested where an interruption is held" else "") +
                        ". Long: it runs off the frame thread, and Stop keeps what was compared.",
                    quiet = true,
                )
            }
        }
    }
}

/** A search on screen: its progress, then each swap with its call and numbers, and the ways to look further. */
@Composable
private fun RatioResult(h: NeueHolders, x: Mappers.Ratios, name: (Int) -> String) {
    val m = h.mapper
    val r = x.result
    Form {
        Words("Asked: ${x.ask}. ${if (x.first) "Going first" else "Going second"}, ${GoldfishWords.count(x.hands)} hands a swap. ${RatioSearch.heldWords(x.held, name)}", quiet = true)
        if (r == null) {
            Column {
                Working("Comparing", "${x.steps.size} of ${x.swaps.size} swaps")
                Words("Each is called once all are: Holm reads the family.", quiet = true)
            }
        } else {
            val better = r.better
            Column {
                Words(
                    if (better.isEmpty()) "No swap is called better: the ratios as they are hold up on these hands."
                    else "${better.size} ${if (better.size == 1) "swap is" else "swaps are"} called better: play ${if (better.size == 1) "it" else "them"} out before keeping any.",
                    medium = true,
                )
                if (r.stopped) Words("Stopped before the end: only what was compared whole is called, among all ${r.asked} swaps asked.")
            }
        }
        // Each swap a line: its call as a Label (a better one in ink, the rest quiet: no badge), its words and numbers.
        Column {
            x.steps.forEachIndexed { i, step ->
                key(step.swap) {
                    val call = r?.calls?.getOrNull(i)
                    Row(Modifier.fillMaxWidth().padding(vertical = NuGrid.unit), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                        Label(call?.let(RatioSearch::callWords) ?: "waiting", Modifier.width(72.dp), quiet = call != RatioSearch.Call.BETTER)
                        Column(Modifier.weight(1f)) {
                            Words(RatioSearch.swapWords(step.swap, name), maxLines = 1)
                            Words(RatioSearch.numbers(step), quiet = true, maxLines = 1)
                        }
                    if (step.complete && r != null) {
                        Action("Same hands", {
                            m.closeRatios()
                            m.compareChange(step.swap.change)
                        })
                        Action("Play it out", {
                            m.closeRatios()
                            m.preset = step.swap.change
                            m.presetMatches = true
                            m.comparing = true
                        }, primary = call == RatioSearch.Call.BETTER)
                    }
                }
            }
        }
        }
        Words("Points of hands that reach the ask, the swap against the deck as it is, with the 95 % range and the exact McNemar p. A range across zero is not a verdict.", quiet = true)
    }
}

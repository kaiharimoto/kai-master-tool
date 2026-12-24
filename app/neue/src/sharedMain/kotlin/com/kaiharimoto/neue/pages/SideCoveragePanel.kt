package com.kaiharimoto.neue.pages

import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.siding.SideCoverage
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.kit.ScrollbarFor

/**
 * The Side Deck across the field (Phase G, G.6; mockup E): each side card's share of the field it comes in against, going
 * first and second, the copies the plans ask for against the copies held, the dead slots, the cards moved against most of
 * the field (candidates to swap between Main and Side), the field with no plan, and any plan that leaves no legal deck.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CoveragePanel(
    coverage: SideCoverage,
    state: DeckBuilderState,
    phone: Boolean,
    onWrite: (String) -> Unit,
    modifier: Modifier,
    /** Opens "Choose for the field…" (G2.2); null where it cannot open. */
    choose: (() -> Unit)? = null,
    /** What stands over it and scrolls away with it: a phone's matchups, taller than one lying down (B531). */
    above: @Composable () -> Unit = {},
) {
    fun name(id: CardId) = state.index.byId(id)?.name ?: "#${id.value}"
    val scroll = rememberScrollState()
    BoxWithConstraints(modifier) {
        // Narrow by width too: in a 520 dp body the desk's columns left the side card's name none (the red team, 2026-10).
        val phone = phone || maxWidth < 640.dp
        Column(Modifier.fillMaxSize().verticalScroll(scroll)) {
            above()
            Column(
                Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Title("Side Deck coverage")
                choose?.let { Action("Choose for the field…", it) }
                Words(if (coverage.equalWeights) "No deck of the web has a share yet, so every matchup weighs alike. Give the decks their shares on Format."
                    else "By each opponent's share of the field: how much of the room each side card is brought in against, from every saved plan.", quiet = true)
                // The headline: dead copies, the field with no plan, and any plan that leaves no legal deck.
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    coverage.deadWords()?.let { Words("$it.") }
                    if (coverage.unplanned.isNotEmpty()) {
                        Words("No plan against ${coverage.unplanned.joinToString()}: ${SideCoverage.pct(coverage.unplannedFirst)} of the field going first, ${SideCoverage.pct(coverage.unplannedSecond)} going second.")
                    }
                    if (coverage.illegal.isEmpty()) Words("Every saved plan leaves a legal deck: card for card, the Main Deck 40 to 60 (§VII.C).")
                    // What needs attention in Medium, said in words where a cross stood (the family has none).
                    coverage.illegal.forEach { p -> Words("Not legal: ${p.opponent}, ${p.turn.title.lowercase()}: ${p.words}.", medium = true) }
                }
                // A row per side card: its face, held and asked for, and the share of the field it meets each turn.
                Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Label("Side card", Modifier.weight(1f), quiet = true)
                        Label(if (phone) "Held" else "Held · asked", Modifier.width(if (phone) 76.dp else 104.dp), quiet = true)
                        Label(if (phone) "1st" else "Going first", Modifier.width(if (phone) 64.dp else 140.dp), quiet = true)
                        Label(if (phone) "2nd" else "Going second", Modifier.width(if (phone) 64.dp else 140.dp), quiet = true)
                    }
                    coverage.cards.forEach { s ->
                        key(s.card.value) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    state.index.byId(s.card)?.let { NeueCard(it, Modifier.size(22.dp, 32.dp), foil = "off", dimmed = s.needed == 0) }
                                    Column(Modifier.weight(1f)) {
                                        Words(name(s.card), quiet = s.needed == 0, maxLines = 1)
                                        if (!phone && s.against.isNotEmpty()) Words(s.against.joinToString(" · "), quiet = true, maxLines = 1)
                                    }
                                }
                                Column(Modifier.width(if (phone) 76.dp else 104.dp)) {
                                    Words("${s.held} · ${s.needed}")
                                    when {
                                        s.short > 0 -> Words("${s.short} short")
                                        s.dead > 0 -> Words("${s.dead} dead", quiet = true)
                                    }
                                }
                                ShareBar(s.first, Modifier.width(if (phone) 64.dp else 140.dp))
                                ShareBar(s.second, Modifier.width(if (phone) 64.dp else 140.dp))
                            }
                        }
                    }
                }
                if (coverage.outAgainstMost.isNotEmpty() || coverage.inAgainstMost.isNotEmpty()) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Label("Moved against most of the field")
                        coverage.outAgainstMost.forEach { m ->
                            Words("Out ${m.turn.title.lowercase()} against ${SideCoverage.pct(m.share)}: ${name(m.card)} — a candidate for the Side Deck.")
                        }
                        coverage.inAgainstMost.forEach { m ->
                            Words("In ${m.turn.title.lowercase()} against ${SideCoverage.pct(m.share)}: ${name(m.card)} — a candidate for the Main Deck.")
                        }
                    }
                }
                if (coverage.unplanned.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        coverage.unplanned.take(4).forEach { n -> Action("Plan $n", { onWrite(n) }) }
                    }
                }
                Words("A card is \"asked\" for as many copies as any one plan brings in; copies past that come in against nothing. Turn: ${Turn.FIRST.title} and ${Turn.SECOND.title.lowercase()} are your turns in games 2 and 3.", quiet = true)
            }
        }
        ScrollbarFor(scroll)
    }
}

/** A share of the field, 0–100 %, as its number (NEUE-UI §1 law 9: words before graphics); none is quiet. */
@Composable
private fun ShareBar(share: Double, modifier: Modifier) {
    Words(if (share > 0) SideCoverage.pct(share) else "--", modifier, quiet = share <= 0, maxLines = 1)
}

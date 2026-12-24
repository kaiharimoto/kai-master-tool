package com.kaiharimoto.neue.versions

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckVersion
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.prep.LedgerRead
import com.kaiharimoto.neue.prep.ledger
import com.kaiharimoto.neue.prep.ledgerWords
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the dialog reads at once, off the main thread: the versions, the print now, the games, and the lineage's names. */
private class VersionsRead(
    val versions: List<DeckVersion>,
    val now: String?,
    val ledger: LedgerRead,
    val lineage: List<Pair<String, String>>,
    val names: Map<String, String>,
    val parents: Map<String, List<DeckVersion>>,
)

/**
 * A deck's versions (Phase G, G.8; the red team's L1), newest first: when each was saved, what changed from the one before
 * it by card, the people's games at it with their range, and what the change did to the rate. A version can be put back
 * on the builder — one step of undo. A duplicate says where it came from.
 */
@Composable
fun VersionsDialog(h: NeueHolders, deckId: String, name: String, onDismiss: () -> Unit) {
    val state = h.builder
    val doc = h.prep.doc
    val read by produceState<VersionsRead?>(null, deckId, h.versions.revision, doc.games, doc.sources, doc.earlier) {
        value = withContext(Dispatchers.IO) {
            val index = state.index
            val byId = index::byId.takeIf { index.cards.isNotEmpty() }
            val stored = h.deps.deckRepository.byId(deckId)
            stored?.let { h.versions.record(deckId, it.entry.deck, it.entry.name, it.entry.updatedAtEpochMs, byId) }
            val versions = h.versions.of(deckId)
            val web = h.webs.library.webs.firstOrNull { it.entry(deckId) != null }
            val lineage = h.versions.lineage(deckId)
            val all = h.deps.deckRepository.all().associate { it.entry.id to it.entry.name }
            VersionsRead(
                versions,
                stored?.entry?.deck?.let { DeckVersions.print(it, byId) },
                h.ledger(deckId, web),
                lineage,
                all,
                lineage.associate { (d, _) -> d to h.versions.of(d) },
            )
        }
    }
    NuDialog(
        title = "Versions of “$name”",
        onDismiss = onDismiss,
        width = 640.dp,
        description = "A version is kept each time a save changes the Main or Extra Deck by card. The games at each are the people's, as Prep counts them.",
        footer = { Action("Close", onDismiss) },
    ) {
        val r = read
        if (r == null) Words("Reading the versions…", quiet = true) else VersionList(h, deckId, r, onDismiss)
    }
}

@Composable
private fun VersionList(h: NeueHolders, deckId: String, r: VersionsRead, onDismiss: () -> Unit) {
    val state = h.builder
    val scope = rememberCoroutineScope()
    fun cardName(id: CardId) = state.index.byId(id)?.name ?: "#${id.value}"
    val numbered = DeckVersions.numbered(r.versions)
    val by = MatchupLedger.byVersion(r.ledger.games.filter { it.round == null }).associateBy { it.print }
    Form {
        Words(ledgerWords(r.ledger, h.prep.doc.sources))
        r.lineage.firstOrNull()?.let { (from, print) ->
            Words("Duplicated from “${r.names[from] ?: "a deck no longer kept"}” at its ${DeckVersions.nameOf(print, r.parents[from].orEmpty())}: its games at that list count here too.")
        }
        numbered.reversed().forEach { (n, v) ->
            key(v.print) {
                val parent = numbered.firstOrNull { it.second.print == v.parent }
                val games = by[v.print]
                // A version is its words on the grid, no box (NEUE-UI §3.1): its number and date in Label, the one in use Now in Medium.
                Column(Modifier.fillMaxWidth()) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Label("v$n")
                        Words(if (v.print == r.now) "Now" else v.label.ifBlank { "Saved" }, Modifier.weight(1f), medium = v.print == r.now, maxLines = 1)
                        Label(IsoDate.of(Math.floorDiv(v.at, 86_400_000L)), quiet = true)
                    }
                    Words(
                        parent?.let { (pn, p) -> "From v$pn: " + DeckVersions.words(DeckVersions.changes(p.deck, v.deck, state.index::byId), ::cardName, most = 5) }
                            ?: if (v.parentDeck != null) "The list it was duplicated as." else "The first version kept.",
                    )
                    Words(games?.let { "Games: " + MatchupLedger.rateWords(it.all) } ?: "No games at this version.", quiet = games == null)
                    parent?.second?.print?.let { by[it] }?.let { before ->
                        if (games != null) MatchupLedger.difference(before.all, games.all)?.let { d -> Words("Against v${parent.first}: ${MatchupLedger.differenceWords(d)}.") }
                    }
                    if (v.print != r.now) {
                        Action("Put it back on the builder", {
                            scope.launch {
                                if (state.deckId != deckId) {
                                    if (!state.keepStanding()) return@launch
                                    state.load(deckId)
                                    snapshotFlow { state.deckId }.first { it == deckId }
                                }
                                state.setCards(v.deck, "Put v$n back. Save to keep it.")
                                h.neue.go(Page.BUILDER)
                                onDismiss()
                            }
                        }, Modifier.flushStart())
                    }
                }
            }
        }
        val unknown = by.filterKeys { p -> p == null || r.versions.none { it.print == p } }.values
        if (unknown.isNotEmpty()) {
            val all = unknown.fold(TestStats.Rate.NONE) { a, b -> a + b.all }
            Words("Games from before versions were kept (${DeckVersions.UNKNOWN}): ${MatchupLedger.rateWords(all)}.", quiet = true)
        }
        Words(quiet = true, text = "Each version's games are its own, against whatever opponents came up: a difference says most when both were played against the same field.")
    }
}

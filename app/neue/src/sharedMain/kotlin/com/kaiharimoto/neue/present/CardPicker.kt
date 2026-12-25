package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * Cards for a slide (1.0.70): the presentation's deck first, any card by name or by what it
 * says, picked one or many, in the order picked.
 */
@Composable
internal fun CardPicker(h: NeueHolders) {
    val present = h.present
    val target = present.pickingCards ?: return
    val p = present.open ?: return
    val index = h.builder.index
    val existing = present.slide?.elements?.firstOrNull { it.id in present.selection && (it.type == Element.CARD || it.type == Element.CARDS) }
    var picked by remember(target) { mutableStateOf(if (target == PickTarget.REPLACE) existing?.cards.orEmpty() else emptyList()) }
    var query by remember { mutableStateOf("") }
    // A card held in two artworks stands once: the grid below keys its cards by their passcode, and two of one key close the app.
    val deckCards: List<Card> = remember(index, p.deck) { p.deck?.distinct.orEmpty().mapNotNull { index.byId(CardId(it)) }.distinctBy { it.id } }
    // The pool searched off the frame thread a moment after the last key, as the pool's own search is
    // (1.0.92); until the first answer the deck's cards stay.
    val found: List<Card>? by produceState<List<Card>?>(null, query, index) {
        if (query.trim().length < 2) {
            value = null
            return@produceState
        }
        delay(SEARCH_DEBOUNCE_MS)
        value = withContext(Dispatchers.Default) { index.search(query, limit = 90).cards }
    }
    val results: List<Card> = if (query.trim().length < 2) deckCards else found ?: deckCards
    val single = target == PickTarget.NEW && picked.size <= 1 || existing?.type == Element.CARD && target == PickTarget.REPLACE
    fun done() {
        val slide = present.slide ?: return
        when (target) {
            PickTarget.REPLACE -> if (existing != null) {
                val ids = if (existing.type == Element.CARD) picked.takeLast(1) else picked
                present.commit(PresentEdits.updateElements(p, slide.id, setOf(existing.id)) { it.copy(cards = ids) }, "Cards")
            }
            PickTarget.FOCUS -> slide.deck?.let { f ->
                present.commit(PresentEdits.updateSlide(p, slide.id) { it.copy(deck = f.copy(all = false, cards = (f.cards + picked).distinct())) }, "Focus")
            }
            else -> if (picked.isNotEmpty()) {
                val e = if (picked.size == 1 && target == PickTarget.NEW) {
                    Element(newElementId(), Element.CARD, 0f, 0f, 400f, 720f, cards = picked)
                } else {
                    Element(newElementId(), Element.CARDS, 0f, 0f, 1600f, 620f, cards = picked, cardLabels = true)
                }
                // On the stage, beside the camera (I5: the fourth card's name used to land under it).
                insertSized(h, e)
            }
        }
        present.pickingCards = null
    }
    NuDialog(
        if (target == PickTarget.REPLACE) "Choose the cards" else if (target == PickTarget.NEW) "Add a card" else "Add cards",
        { present.pickingCards = null },
        width = 860.dp,
        scrolls = false,
        description = if (single) "Pick one, or several for a row." else "Pick them in the order they should stand.",
        footer = {
            // A count is shown, never typed: Label, in its row (§6.11).
            Label(if (picked.isEmpty()) "None picked" else "${picked.size} picked", Modifier.align(Alignment.CenterVertically), quiet = picked.isEmpty())
            Action("Clear", { picked = emptyList() }, enabled = picked.isNotEmpty(), reason = "Nothing picked")
            Action(if (target == PickTarget.REPLACE) "Use these" else if (single) "Add the card" else "Add the cards", ::done, primary = true, enabled = picked.isNotEmpty(), reason = "Pick a card")
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
            Column {
                Field(query, { query = it }, Modifier.fillMaxWidth(), label = "Search the pool", placeholder = "A card's name, or text: what it says")
                if (results.isEmpty()) Words(if (query.isBlank()) "Type a card's name." else "No card matches.", quiet = true)
            }
            LazyVerticalGrid(GridCells.Adaptive(96.dp), Modifier.fillMaxWidth().height(420.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(results, key = { it.id.value }) { card ->
                    val at = picked.indexOf(card.id.value)
                    Box(
                        Modifier.fillMaxWidth().aspectRatio(CARD_RATIO)
                            .cursorPointer(label = card.name)
                            .muClickable {
                                picked = if (at >= 0) picked - card.id.value else picked + card.id.value
                            }
                            .graphicsLayer { alpha = if (at >= 0 || picked.isEmpty()) 1f else 0.8f },
                    ) {
                        NeueCard(card, Modifier.fillMaxSize(), format = h.builder.format, foil = "off", copies = if (at >= 0) at + 1 else 0)
                    }
                }
            }
        }
    }
}

/** How long after the last key a picker searches the pool: the pool's own wait. */
internal const val SEARCH_DEBOUNCE_MS = 130L

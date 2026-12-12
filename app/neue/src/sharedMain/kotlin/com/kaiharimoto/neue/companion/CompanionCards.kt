package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.cards.LocalArtSource
import com.kaiharimoto.neue.cards.LocalArts
import com.kaiharimoto.neue.cards.LocalCustomPictures
import com.kaiharimoto.neue.cards.LocalLimitMarks
import com.kaiharimoto.neue.cards.LocalNameStyle
import com.kaiharimoto.neue.cards.NameStyles
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTilt
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext

/** The companion hides the deck chooser for as long as a single card is being shown. */
internal class CompanionCardReader {
    var card by mutableStateOf<Card?>(null)
        private set

    val showing get() = card != null

    fun show(selected: Card) { card = selected }

    fun minimize(): Boolean {
        if (!showing) return false
        card = null
        return true
    }
}

internal data class CompanionGallery(val cards: List<Card>, val missing: Int = 0)

/** Resolve alternate printing IDs before discarding copies. Keep the deck's first-seen order. */
internal fun companionGallery(index: CardIndex, deck: Deck?): CompanionGallery {
    if (deck == null) return CompanionGallery(index.cards)
    val ids = deck.main + deck.extra + deck.side
    val unique = ids.distinct()
    val known = unique.mapNotNull(index::byId)
    return CompanionGallery(known.distinctBy { it.id }, unique.size - known.size)
}

/** Searches ignore the builder's filters and deck. A passcode, including an alternate art, takes priority. */
internal fun companionSearch(index: CardIndex, query: String, cancelled: () -> Boolean = { false }): List<Card> {
    val code = CardId.parseOrNull(query)?.let(index::byId)
    val hits = index.search(query, limit = index.size, cancelled = cancelled).cards
    return if (code == null) hits else listOf(code) + hits.filterNot { it.id == code.id }
}

@Composable
internal fun CompanionCards(
    h: NeueHolders,
    deck: Deck?,
    reader: CompanionCardReader,
    modifier: Modifier = Modifier,
    close: () -> Unit,
) {
    val index = h.builder.index
    var query by remember(deck) { mutableStateOf("") }
    val needle = query.trim()
    val gallery = remember(index, deck) { companionGallery(index, deck) }
    val scroll = key(index, deck, needle) { rememberLazyGridState() }
    var matches by remember(index, needle) { mutableStateOf<List<Card>?>(null) }
    LaunchedEffect(index, needle) {
        if (needle.isNotEmpty()) {
            delay(120)
            matches = withContext(Dispatchers.Default) { companionSearch(index, needle) { !isActive } }
        }
    }
    var foil by remember { mutableStateOf(h.neue.prefs.foil != Foils.OFF && h.neue.prefs.foilTilt) }
    // No custom replacements, alternate pictures, deck counts or ban marks on the English face.
    CompositionLocalProvider(
        LocalArts provides emptyMap(),
        LocalCustomPictures provides null,
        LocalArtSource provides h.art,
        LocalNameStyle provides NameStyles.PRINTED,
        LocalLimitMarks provides false,
        LocalTilt provides null,
    ) {
        val card = reader.card
        if (card != null) {
            // Remove the entire gallery, including its accessibility nodes, before showing an opponent a card.
            CompanionCardFace(h, card, modifier, foil, { foil = it }, { reader.minimize() }, close)
            return@CompositionLocalProvider
        }
        val focus = LocalFocusManager.current
        val margin = if (LocalPhone.current) 16.dp else 24.dp
        Column(modifier.hold().padding(horizontal = margin)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Field(
                    query, { query = it }, Modifier.weight(1f),
                    placeholder = "Search all cards by name or number",
                    imeAction = ImeAction.Search,
                    onImeSearch = { focus.clearFocus() },
                )
                if (query.isNotEmpty()) Action("Clear", { query = "" })
            }
            if (index.size == 0) {
                Words(h.builder.syncMessage ?: "Loading the English card catalog.", Modifier.padding(top = 24.dp))
                if (!h.builder.isSyncing) Action("Update cards", { h.builder.refreshCardPool() })
                return@Column
            }
            val cards = if (needle.isEmpty()) gallery.cards else matches
            val source = if (needle.isEmpty() && deck != null) "In this deck" else "All cards"
            val label = when {
                cards == null -> "Searching all cards…"
                needle.isNotEmpty() && cards.isEmpty() -> "No cards found"
                else -> source + " · " + cards.size
            }
            Label(label, Modifier.padding(top = 8.dp, bottom = 16.dp))
            if (needle.isEmpty() && gallery.missing > 0) {
                Words(if (gallery.missing == 1) "One card is missing from this catalog." else "${gallery.missing} cards are missing from this catalog.")
                if (!h.builder.isSyncing) Action("Update cards", { h.builder.refreshCardPool() })
            }
            if (cards.isNullOrEmpty()) {
                if (cards != null && needle.isNotEmpty()) Words("Try part of the English name or the card number.")
                if (cards != null && needle.isEmpty() && gallery.missing == 0) Words("This deck is empty. Search all cards above.")
                return@Column
            }
            LazyVerticalGrid(
                columns = GridCells.Adaptive(96.dp),
                modifier = Modifier.fillMaxSize(),
                state = scroll,
                horizontalArrangement = Arrangement.spacedBy(if (LocalPhone.current) 8.dp else 16.dp),
                verticalArrangement = Arrangement.spacedBy(24.dp),
                contentPadding = PaddingValues(bottom = 24.dp),
            ) {
                items(cards, key = { it.id.value }) { item ->
                    Column(
                        Modifier.fillMaxWidth().cursorPointer(caption = "Read", label = item.name, emphasis = true)
                            .muClickable(role = Role.Button) {
                                focus.clearFocus()
                                reader.show(item)
                            },
                    ) {
                        NeueCard(item, Modifier.fillMaxWidth().aspectRatio(CARD_RATIO), foil = Foils.OFF)
                        Label(item.name, Modifier.padding(top = 8.dp), maxLines = 2)
                    }
                }
            }
        }
    }
}

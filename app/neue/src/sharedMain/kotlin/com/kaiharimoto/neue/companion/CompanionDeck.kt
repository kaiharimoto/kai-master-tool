package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.whileWanted
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** Never substitute another same-name deck, or a builder revision, for a missing saved list. */
internal fun companionDeck(builder: Deck, entries: List<DeckEntry>, savedId: String?): Deck? =
    if (savedId == null) builder else entries.firstOrNull { it.id == savedId }?.deck

@Composable
internal fun CompanionDeck(h: NeueHolders, match: MatchState, reader: CompanionCardReader, home: () -> Unit) {
    var choosing by remember { mutableStateOf(false) }
    var attempt by remember { mutableStateOf(0) }
    val hidden = h.webs.library.deckIds
    val result by produceState<Result<List<DeckEntry>>?>(null, h.decksReload, hidden, attempt) {
        value = whileWanted {
            h.deps.deckRepository.all().map { it.entry }.filterNot { it.id in hidden }.sortedByDescending { it.updatedAtEpochMs }
        }
    }
    val entries = result?.getOrNull().orEmpty()
    val id = match.session.savedDeckId
    val deck = companionDeck(h.builder.deck, entries, id)
    val name = if (id == null) h.builder.deckName.ifBlank { "Builder" }
    else entries.firstOrNull { it.id == id }?.name?.ifBlank { "Untitled deck" }
    val trouble = when {
        result?.isFailure == true -> "Could not open saved decks."
        result != null && deck == null -> "This deck is no longer saved. Choose a deck or search all cards."
        else -> null
    }
    val margin = if (LocalPhone.current) 16.dp else 24.dp
    Box(Modifier.fillMaxSize().imePadding()) {
        Column(Modifier.fillMaxSize()) {
            if (!reader.showing) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = NuGrid.bar).padding(horizontal = margin),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Action("Back", home, Modifier.flushStart())
                    Words(name ?: if (result == null) "Opening deck…" else "All cards", Modifier.weight(1f), medium = true, maxLines = 1)
                    Action("Deck", { choosing = true }, opens = true, caption = "Choose a deck")
                }
                if (trouble != null) Words(trouble, Modifier.padding(horizontal = margin), quiet = true)
            }
            // Never flash a full catalogue while waiting for a saved list. Keep the gallery mounted across a card inspection.
            if (id == null || result != null || reader.showing) {
                CompanionCards(h, deck, reader, Modifier.weight(1f).fillMaxWidth(), home)
            }
        }
        if (choosing && !reader.showing) {
            var query by remember { mutableStateOf("") }
            val save = { chosen: String? ->
                match.edit { it.copy(savedDeckId = chosen) }
                choosing = false
            }
            NuDialog("Choose a deck", { choosing = false }, footer = { Action("Cancel", { choosing = false }) }) {
                if (entries.size > 6 || query.isNotEmpty()) {
                    Field(query, { query = it }, Modifier.fillMaxWidth(), placeholder = "Find a saved deck")
                }
                DeckChoice(
                    h.builder.deckName.ifBlank { "Untitled deck" }, "In builder · Main ${h.builder.deck.main.size}",
                    id == null,
                ) { save(null) }
                Label("Saved decks", Modifier.padding(top = 24.dp, bottom = 8.dp))
                val matching = entries.filter { it.name.contains(query.trim(), ignoreCase = true) }
                when {
                    result == null -> Words("Opening decks…", quiet = true)
                    result?.isFailure == true -> Action("Try again", { attempt++ }, Modifier.flushStart())
                    entries.isEmpty() -> Words("No saved decks.", quiet = true)
                    matching.isEmpty() -> Words("No matching decks.", quiet = true)
                }
                val format = remember { DateTimeFormatter.ofPattern("d MMM yyyy · HH:mm").withZone(ZoneId.systemDefault()) }
                val duplicates = entries.groupingBy { it.name }.eachCount()
                for (entry in matching) {
                    val stamp = format.format(Instant.ofEpochMilli(entry.updatedAtEpochMs))
                    val suffix = if ((duplicates[entry.name] ?: 0) > 1) " · ${entry.id.takeLast(6)}" else ""
                    DeckChoice(
                        entry.name.ifBlank { "Untitled deck" }, "Main ${entry.deck.main.size} · $stamp$suffix",
                        entry.id == id,
                    ) { save(entry.id) }
                }
            }
        }
    }
}

@Composable
private fun DeckChoice(name: String, detail: String, active: Boolean, choose: () -> Unit) {
    Column(
        Modifier.fillMaxWidth().heightIn(min = NuGrid.bar).semantics { selected = active }
            .cursorPointer(caption = "Use this deck", label = name)
            .muClickable(role = Role.Button, onClick = choose).padding(vertical = 8.dp),
    ) {
        Words(name, medium = active)
        Label(if (active) "Selected · $detail" else detail, quiet = true, maxLines = 2)
    }
}

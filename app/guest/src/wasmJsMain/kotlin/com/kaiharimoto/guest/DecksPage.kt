package com.kaiharimoto.guest

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeDecks
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.neue.builder.FilterPanel
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.lounge.LegalMark
import com.kaiharimoto.neue.lounge.LoungeClient
import kotlinx.coroutines.delay
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.flushStart

/**
 * A friend's decks, kept on kai's computer so they follow them to any browser (`docs/LOUNGE.md`): brought as a `.ydk`
 * or `.ydkx` file or a `ydke://` code, built or changed here with the same search Neue's builder uses, and saved back.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DecksPage(client: LoungeClient, cards: CardIndex, held: HeldDeck, modifier: Modifier = Modifier) {
    // What was refused elsewhere is not of a deck, unless one was sent and is not answered: then it may be the answer.
    LaunchedEffect(Unit) { if (held.editing?.sent == null) client.problem = null; client.ask(LoungeWire.Decks) }
    // A deck asked for (to edit or to save as a file) arrives as Deck; so does one just saved, which opens nothing.
    var exportNext by remember { mutableStateOf<String?>(null) }
    var editNext by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(client.openDeck) {
        val d = client.openDeck ?: return@LaunchedEffect
        client.openDeck = null
        val open = held.editing
        val sent = open?.sent
        if (open != null && sent != null && (open.id == null || open.id == d.id) && LoungeDecks.keptAs(sent.first, sent.second, d.name, d.text)) {
            // Kept. Changed again since it was sent, it stays to be saved again, as the deck it now is.
            open.id = d.id
            open.sent = null
            if (sent == open.name to open.text) held.editing = null
        } else if (exportNext == d.id) {
            exportNext = null
            saveText("${d.name}.ydk", d.text)
        } else if (editNext == d.id) {
            editNext = null
            val deck = LoungeDecks.read(d.text) ?: return@LaunchedEffect
            held.editing = Editing(d.id, d.name, deck)
        }
    }
    // Refused, in words: it may be sent again.
    LaunchedEffect(client.problem) { if (client.problem != null) held.editing?.sent = null }
    val e = held.editing
    if (e != null) {
        DeckEditor(e, cards, client, held.away, onSave = {
            client.problem = null
            val text = e.text
            e.sent = e.name to text
            client.ask(LoungeWire.DeckSave(e.id, e.name, text))
        }, onClose = { client.problem = null; held.editing = null }, modifier = modifier)
        return
    }
    Column(modifier.verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        // The page's head in words (NEUE-UI §6): a Title, what it is, then its presses; no rule under them.
        Title("Your decks")
        Words("Kept on kai's computer for this browser. For another one, save them as files." +
            (client.rules.takeIf { it.isNotEmpty() }?.let { " Legal marks a deck legal in $it, kai's rules." } ?: ""), quiet = true)
        Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Action("Upload .ydk", {
                chooseText(".ydk,.ydkx,.txt") { name, text ->
                    client.problem = null
                    if (held.away) client.problem = "$AWAY: bring $name again when it is back"
                    else client.ask(LoungeWire.DeckSave(null, name.substringBeforeLast('.'), text))
                }
            }, primary = true, opens = true)
            Action("New deck", { held.editing = Editing(null, "New deck", Deck(emptyList(), emptyList(), emptyList())) })
        }
        var code by remember { mutableStateOf("") }
        val why = if (held.away) AWAY else NO_CODE.takeIf { !code.trim().startsWith("ydke://") }
        fun add() {
            if (code.isBlank()) return
            client.problem = why
            // It stays, to be put right or sent once the line is back.
            if (why == null) { client.ask(LoungeWire.DeckSave(null, "Pasted deck", code.trim())); code = "" }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(code, { code = it }, Modifier.widthIn(max = 420.dp).weight(1f, fill = false), placeholder = "Paste a ydke:// code", dense = true, onSubmit = ::add)
            Action("Add", ::add, enabled = why == null, reason = why)
        }
        client.problem?.let { Words(it, medium = true) }
        if (client.decks.isEmpty()) Words("No decks yet.", quiet = true)
        client.decks.forEach { d ->
            val said: @Composable () -> Unit = {
                Words(d.name, medium = true, maxLines = 1)
                d.issues.firstOrNull()?.let { Words(it, quiet = true, maxLines = 1) }
            }
            val does: @Composable () -> Unit = {
                LegalMark(d, client.rules)
                Label("${d.main} · ${d.extra} · ${d.side}", quiet = true)
                Action("Edit", { editNext = d.id; client.ask(LoungeWire.DeckGet(d.id)) })
                Action("Save as file", { exportNext = d.id; client.ask(LoungeWire.DeckGet(d.id)) })
                // It is kept nowhere else, and there is no way back: a second press is the one that does it (B961).
                var sure by remember(d.id) { mutableStateOf(false) }
                LaunchedEffect(sure) { if (sure) { delay(5_000); sure = false } }
                Action(if (sure) "Delete it?" else "Delete", { if (sure) client.ask(LoungeWire.DeckDelete(d.id)) else sure = true }, primary = sure)
            }
            // A deck a line of words, no box (NEUE-UI §6.9): its name in Medium, its first problem quiet under it. On a phone what
            // can be done to it goes under its name, which had no width beside them (B962).
            BoxWithConstraints(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                if (maxWidth < NAMED) Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    said()
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), itemVerticalAlignment = Alignment.CenterVertically) { does() }
                } else Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f)) { said() }
                    does()
                }
            }
        }
    }
}

/** The least width, in dp, a deck's name has room in beside what can be done to it. */
private val NAMED = 480.dp

/** Said of anything else that is pasted. */
private const val NO_CODE = "Paste a code that starts ydke://"
private const val AWAY = "Not connected to kai's computer just now"

/** The deck being built, held by the page itself: a connection that goes, a passcode or a name asked for again, lose nothing of it. */
class HeldDeck {
    internal var editing by mutableStateOf<Editing?>(null)
    private var gone by mutableStateOf(false)

    /** The connection is gone: nothing sent now would arrive, and what was sent and not answered is to be sent again. */
    var away: Boolean
        get() = gone
        set(value) { gone = value; if (value) editing?.sent = null }
}

/** A deck being built: its id when it is one already kept, its name, its cards. */
internal class Editing(var id: String?, name: String, deck: Deck) {
    var name by mutableStateOf(name)
    val main = mutableStateListOf<CardId>().apply { addAll(deck.main) }
    val extra = mutableStateListOf<CardId>().apply { addAll(deck.extra) }
    val side = mutableStateListOf<CardId>().apply { addAll(deck.side) }

    /** Its name and text as they were last sent to be kept, until kai's computer has answered. */
    var sent by mutableStateOf<Pair<String, String>?>(null)

    val deck: Deck get() = Deck(main.toList(), extra.toList(), side.toList())
    val text: String get() = YdkCodec.write(YdkDocument(deck))
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DeckEditor(e: Editing, cards: CardIndex, client: LoungeClient, away: Boolean, onSave: () -> Unit, onClose: () -> Unit, modifier: Modifier) {
    val main = e.main
    val extra = e.extra
    val side = e.side
    var query by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf(CardFilter.NONE) }
    var filters by remember { mutableStateOf(false) }
    var toSide by remember { mutableStateOf(false) }
    // A name, words, or the filters alone: browsing by a facet needs no query.
    val browsing = query.length >= 2 || filter.activeFacetCount > 0
    val found = remember(query, filter, cards) { if (!browsing) emptyList() else cards.search(query.takeIf { it.length >= 2 }.orEmpty(), filter, limit = 120).cards }
    fun copies(id: CardId) = (main + extra + side).count { it == id }
    // The deck checked against kai's rules as it is built, a moment after each change.
    val deckNow = e.deck
    LaunchedEffect(deckNow) {
        delay(400)
        client.ask(LoungeWire.Check(YdkCodec.write(YdkDocument(deckNow))))
    }
    val head: @Composable () -> Unit = {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Field(e.name, { e.name = it.take(60) }, Modifier.widthIn(max = 360.dp).weight(1f, fill = false), dense = true)
            Action(
                if (e.sent != null) "Saving…" else "Save", onSave, primary = true,
                enabled = main.isNotEmpty() && !away && e.sent == null,
                reason = when { away -> AWAY; e.sent != null -> "Waiting for kai's computer"; else -> "An empty Main Deck" },
            )
            Action("Cancel", onClose)
        }
        // A Save refused is said beside Save, which on a phone is some screens over the deck.
        client.problem?.let { Words(it, medium = true) }
    }
    val theDeck: @Composable () -> Unit = {
        client.checked?.takeIf { client.rules.isNotEmpty() }?.let { ch ->
            // Legality in words, not marks the family lacks: quiet when legal, Medium when not, each problem a line.
            if (ch.issues.isEmpty()) Words("Legal in ${client.rules}", quiet = true)
            else Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Words("Not legal in ${client.rules}:", medium = true)
                ch.issues.take(6).forEach { Words("· $it") }
                if (ch.issues.size > 6) Words("and ${ch.issues.size - 6} more", quiet = true)
            }
        }
        Words(
            if (LocalTouchFirst.current) "Tap a card here to take one copy out; hold it to move it between the decks and the Side Deck."
            else "Click a card here to take one copy out; right-click moves it between the decks and the Side Deck.",
            quiet = true,
        )
        Section("Main deck", main, cards) { i -> side += main.removeAt(i) }
        Section("Extra deck", extra, cards) { i -> side += extra.removeAt(i) }
        Section("Side deck", side, cards) { i ->
            val id = side.removeAt(i)
            if (cards.byId(id)?.isExtraDeck == true) extra += id else main += id
        }
    }
    val find: @Composable (Boolean) -> Unit = { over ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("Find cards")
            // The deck lies under all that is found: a card added is seen here (B1144).
            if (over) Label("Main ${main.size} · Extra ${extra.size} · Side ${side.size}", quiet = true)
        }
        Field(query, { query = it }, Modifier.fillMaxWidth(), placeholder = "A name, or text: words it says", dense = true)
        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Action(if (filter.activeFacetCount > 0) "Filters · ${filter.activeFacetCount}" else "Filters", { filters = !filters }, toggled = filters)
            if (filter.activeFacetCount > 0) Action("Clear", { filter = CardFilter.NONE })
        }
        if (filters) FilterPanel(filter, { filter = it }, cards, Modifier.fillMaxWidth())
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label("Adds to", quiet = true)
            Choice.row(toSide, listOf(false, true), { if (it) "Side" else "Main / Extra" }, { toSide = it })
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            found.forEach { card ->
                val full = copies(card.id) >= 3
                Box(Modifier.size(66.dp, 96.dp).cursorPointer(caption = if (full) "Three already" else "Add").muClickable {
                    if (full) return@muClickable
                    when {
                        toSide -> side += card.id
                        card.isExtraDeck -> extra += card.id
                        else -> main += card.id
                    }
                }) { NeueCard(card, Modifier.fillMaxSize(), dimmed = full) }
            }
        }
    }
    BoxWithConstraints(modifier.fillMaxSize()) {
        // Beside each other where both have room; on a phone the search took it all, and the deck and its Save had none (B962).
        if (maxWidth < BESIDE) {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(24.dp)) {
                // Over all that is found, so that Save is in reach.
                head()
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) { find(true) }
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) { theDeck() }
            }
        } else Row(Modifier.fillMaxSize()) {
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                head()
                theDeck()
            }
            Column(Modifier.widthIn(min = 320.dp, max = 520.dp).verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) { find(false) }
        }
    }
}

/** The least width, in dp, a deck and the search stand beside each other in. */
private val BESIDE = 760.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Section(title: String, ids: MutableList<CardId>, cards: CardIndex, onMove: (Int) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(title)
            Label("${ids.size}", quiet = true)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            ids.forEachIndexed { i, id ->
                val card: Card? = cards.byId(id)
                Box(Modifier.size(54.dp, 79.dp).cursorPointer(caption = "Take out").onContextMenu { onMove(i) }.muClickable { ids.removeAt(i) }, contentAlignment = Alignment.Center) {
                    // A card this browser cannot draw keeps its slot and its passcode, quiet: no frame round it.
                    if (card != null) NeueCard(card, Modifier.fillMaxSize()) else Label("#${id.value}", quiet = true)
                }
            }
        }
    }
}

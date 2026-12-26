package com.kaiharimoto.neue.pages

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.library.DeckCovers
import com.kaiharimoto.mastertool.core.library.DeckSearch
import com.kaiharimoto.mastertool.core.library.DeckTags
import com.kaiharimoto.mastertool.core.ydk.DeckExportFormat
import com.kaiharimoto.mastertool.core.ydk.DeckText
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.ydk.YdkeCodec
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.reader.guideChapters
import com.kaiharimoto.neue.builder.CardActions
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.launch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * `02 Decks`: every saved deck as a ruled list, newest first. The deck on the
 * builder is the inverted row. Click opens; the delete asks first, because it
 * is the one thing here that cannot be undone.
 *
 * 1.0.18 (kai: "duplicate decks, export them, a tagging system based on the card
 * type in the deck, and … type the name of a card and it will filter decks by
 * those with the card in it"): each row can be duplicated and exported; each
 * deck carries tags read off its cards (`DeckTags`), which filter the list from
 * a strip under the header; and the search matches a deck's name, the name of
 * any card in it, or a tag (`DeckSearch`) — a row found by its cards says which.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DecksPage(
    deps: AppDependencies,
    state: DeckBuilderState,
    neue: NeueState,
    reload: Int,
    ai: AiState,
    hidden: Set<String> = emptySet(),
    onDuplicated: (String, String) -> Unit = { _, _ -> },
) {
    val scope = rememberCoroutineScope()
    var decks by remember { mutableStateOf<List<StoredDeck>?>(null) }
    var filter by remember { mutableStateOf("") }
    var tagFilter by remember { mutableStateOf<String?>(null) }
    var bump by remember { mutableStateOf(0) }
    // A web's decks are the web's (Format, 1.0.33): the library is your own.
    LaunchedEffect(reload, state.deckId, bump, hidden) {
        decks = deps.deckRepository.all().filter { it.entry.id !in hidden }.sortedByDescending { it.entry.updatedAtEpochMs }
    }
    val guides by produceState(emptyMap<String, Int>(), decks, ai.bookVersion) {
        val ids = decks.orEmpty().map { it.entry.id }
        value = withContext(Dispatchers.IO) { guideChapters(ai.files, ids) }
    }
    // Tags follow the card pool: until it has loaded, a deck's cards have no types.
    val tags = remember(decks, state.index) {
        decks.orEmpty().associate { it.entry.id to DeckTags.of(it.entry.deck, state.index::byId) }
    }
    val allTags = remember(tags) {
        tags.values.flatten().groupingBy { it }.eachCount().entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
    }
    val shown = remember(decks, tags, filter, tagFilter, state.index) {
        decks?.mapNotNull { stored ->
            val own = tags[stored.entry.id].orEmpty()
            if (tagFilter != null && tagFilter !in own) return@mapNotNull null
            DeckSearch.match(stored.entry.name, stored.entry.deck, own, filter, state.index::byId)?.let { stored to it }
        }
    }
    // The deck whose covers are being picked (kai, 1.0.15: click the thumbnails).

    /** A deck as it is kept now: Ai may have written its plans since the page read it (B938). */
    suspend fun now(shown: StoredDeck): StoredDeck = deps.deckRepository.byId(shown.entry.id) ?: shown

    fun duplicate(shown: StoredDeck) {
        scope.launch {
            val stored = now(shown)
            val id = deps.newDeckId()
            deps.deckRepository.save(id, "${stored.entry.name} copy", stored.entry.deck, stored.extended, stored.entry.notes)
            onDuplicated(stored.entry.id, id)
            neue.prefs.covers[stored.entry.id]?.let { own -> neue.update { it.copy(covers = it.covers + (id to own)) } }
            neue.note = com.kaiharimoto.neue.Note("Duplicated “${stored.entry.name}”")
            bump++
        }
    }

    fun export(shown: StoredDeck, format: DeckExportFormat) = scope.launch {
        val stored = now(shown)
        val deck = stored.entry.deck
        val name = stored.entry.name.ifBlank { "deck" }
        when (format) {
            DeckExportFormat.YDK, DeckExportFormat.YDKX -> {
                val groups = format == DeckExportFormat.YDKX
                val text = YdkCodec.write(deck, createdBy = "kai's master tool", extended = if (groups) stored.extended else null)
                val file = "$name.${if (groups) "ydkx" else "ydk"}"
                deps.fileAccess.exportDeck(file, text).words(file)?.let { neue.note = com.kaiharimoto.neue.Note(it) }
            }
            DeckExportFormat.YDKE -> {
                CardActions.copy(YdkeCodec.encode(deck))
                neue.note = com.kaiharimoto.neue.Note("YDKe code copied")
            }
            DeckExportFormat.TEXT -> {
                CardActions.copy(DeckText.write(deck) { state.index.byId(it)?.name })
                neue.note = com.kaiharimoto.neue.Note("Decklist copied as text")
            }
            // The live deck when it is the one on the builder, as the share does.
            DeckExportFormat.QR -> CardActions.showQr(
                if (stored.entry.id == state.deckId) state.deckName else stored.entry.name,
                if (stored.entry.id == state.deckId) state.document() else YdkDocument(deck, extended = stored.extended),
                neue.prefs.covers[stored.entry.id].orEmpty(),
                neue,
            )
        }
    }

    /**
     * Opening a deck replaces the one on the builder, and used to throw its unsaved edits away without a word (touch swarm,
     * rec 5): the builder saves them first, or asks. The one there already is never read again over changes not saved yet.
     */
    fun openDeck(id: String) {
        if (id == state.deckId) {
            state.stay()
            neue.go(Page.BUILDER)
        } else {
            state.load(id) { neue.go(Page.BUILDER) }
        }
    }

    fun exportMenu(stored: StoredDeck, at: Offset) {
        neue.menu = MenuSpec(
            at,
            DeckExportFormat.entries.map { format ->
                CardActions.exportEntry(format, empty = stored.entry.deck.isEmpty) { export(stored, format) }
            } + CardActions.shareEntries(
                code = { YdkeCodec.encode(if (stored.entry.id == state.deckId) state.deck else stored.entry.deck) },
                name = stored.entry.name,
                file = {
                    // The live deck when it is the one on the builder, else the stored one.
                    if (stored.entry.id == state.deckId) {
                        state.shareDeck()
                    } else {
                        scope.launch {
                            val kept = now(stored)
                            val text = YdkCodec.write(kept.entry.deck, createdBy = "kai's master tool", extended = kept.extended)
                            deps.fileAccess.shareDeck("${kept.entry.name.ifBlank { "deck" }}.${if (kept.extended != null) "ydkx" else "ydk"}", text)
                        }
                    }
                },
            ),
        )
    }

    /**
     * Everything a row can do, in one menu (touch swarm, rec 4): the row's hidden
     * buttons on a desk wait for a hover a finger cannot make, and were still there
     * to be tapped by accident — Delete included. On a tablet the row shows "More"
     * instead, and holding the row opens the same list.
     */
    fun rowMenu(stored: StoredDeck, at: Offset, default: Boolean, open: () -> Unit) {
        neue.menu = MenuSpec(
            at,
            listOf(
                MenuEntry("Open", onClick = open),
                MenuEntry("Player's guide") { neue.reading = stored.entry.id },
                MenuEntry("Duplicate") { duplicate(stored) },
                // Its versions and the games at each (Phase G, G.8).
                MenuEntry("Versions…") { neue.versionsOf = stored.entry.id to stored.entry.name },
                MenuEntry(if (default) "Not default" else "Make default") {
                    val id = stored.entry.id
                    neue.update { it.copy(defaultDeckId = if (it.defaultDeckId == id) null else id) }
                },
                MenuEntry("Choose covers…") { neue.coverPicking = stored },
                MenuEntry("Export…") { exportMenu(stored, at) },
                MenuEntry("Delete…", danger = true, separatorBefore = true) { neue.confirmDelete = stored.entry.id to stored.entry.name },
            ),
        )
    }


    Column(Modifier.fillMaxSize()) {
        PageHeader(
            numeral = 1,
            title = "Decks",
            // Board `02-decks`: `12 decks` on the edge; `New deck…  Import…` on the right of the bar.
            subtitle = decks?.let { if (it.size == 1) "1 deck" else "${it.size} decks" } ?: "Loading",
        ) {
            Action("New deck", { state.newDeck(); neue.go(Page.BUILDER) }, goes = true)
            // On a phone or a tablet Import is a menu: a file, or a deck's QR code (v1.3.7).
            var importAt by remember { mutableStateOf(Offset.Zero) }
            Action(
                "Import",
                {
                    if (neue.touchFirst) {
                        neue.menu = MenuSpec(importAt, CardActions.importMenu(state, neue))
                    } else {
                        CardActions.importFile(state, neue)
                    }
                },
                Modifier.onGloballyPositioned { importAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) },
                opens = true,
            )
        }
        // The page's first line: finding a deck (board `02-decks`), under the bar rather than in it.
        Field(
            filter,
            { filter = it },
            Modifier.fillMaxWidth().padding(horizontal = if (LocalPhone.current) NuGrid.phoneMargin else NuGrid.margin).padding(top = NuGrid.unit * 2),
            placeholder = "Find a deck, or a card in one",
            imeAction = androidx.compose.ui.text.input.ImeAction.Search,
        )
        // Every tag in the library, most used first: one click keeps the decks carrying it.
        if (allTags.isNotEmpty()) {
            val tags: @Composable () -> Unit = {
                Tag("All", tagFilter == null, { tagFilter = null }, caption = "Every deck")
                allTags.forEach { (tag, n) ->
                    Tag(tag, tagFilter == tag, { tagFilter = if (tagFilter == tag) null else tag }, count = "$n", caption = if (tagFilter == tag) "Clear" else "Filter")
                }
            }
            if (LocalPhone.current) {
                // One line that scrolls sideways: wrapped, forty tags took half an upright phone and all of one
                // lying down (the red team, 2026-10).
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(top = 8.dp, bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) { tags() }
            } else {
                FlowRow(
                    Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin).padding(bottom = NuGrid.unit * 2),
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    verticalArrangement = Arrangement.spacedBy(0.dp),
                ) { tags() }
            }
        }
        when {
            shown == null -> Unit
            decks?.isEmpty() == true -> EmptyState(
                "Nothing yet.",
                "Build a deck and save it, or import a .ydk file, and it is kept here.",
                // On a phone lying down its one action stood under the page's foot (B313).
                Modifier.verticalScroll(rememberScrollState()),
            ) { Action("New deck", { state.newDeck(); neue.go(Page.BUILDER) }, primary = true, goes = true) }
            shown.isEmpty() -> EmptyState("No matches.", "No saved deck has that in its name, in its cards or in its tags.")
            else -> Box(Modifier.fillMaxSize()) {
                val list = rememberLazyListState()
                val now = remember(decks) { System.currentTimeMillis() }
                val phone = LocalPhone.current
                LazyColumn(state = list, modifier = Modifier.imePadding()) {
                    // The columns' heads in Label (board `02-decks`), over the desk's rows; a phone's row says it all itself.
                    if (!phone) item(key = "heads") { DeckHeads() }
                    itemsIndexed(shown, key = { _, d -> d.first.entry.id }) { i, (stored, match) ->
                        DeckRow(
                            n = i + 1,
                            stored = stored,
                            state = state,
                            current = stored.entry.id == state.deckId,
                            default = stored.entry.id == neue.prefs.defaultDeckId,
                            covers = neue.prefs.covers[stored.entry.id].orEmpty(),
                            now = now,
                            tags = tags[stored.entry.id].orEmpty(),
                            tagFilter = tagFilter,
                            matched = match.cards.takeIf { filter.isNotBlank() }.orEmpty(),
                            onTag = { tag -> tagFilter = if (tagFilter == tag) null else tag },
                            onDefault = {
                                val id = stored.entry.id
                                neue.update { it.copy(defaultDeckId = if (it.defaultDeckId == id) null else id) }
                            },
                            onOpen = { openDeck(stored.entry.id) },
                            chapters = guides[stored.entry.id],
                            onGuide = { neue.reading = stored.entry.id },
                            onDelete = { neue.confirmDelete = stored.entry.id to stored.entry.name },
                            onCovers = { neue.coverPicking = stored },
                            onDuplicate = { duplicate(stored) },
                            onVersions = { neue.versionsOf = stored.entry.id to stored.entry.name },
                            onExport = { at -> exportMenu(stored, at) },
                            onMenu = { at ->
                                rowMenu(stored, at, stored.entry.id == neue.prefs.defaultDeckId) { openDeck(stored.entry.id) }
                            },
                        )
                    }
                }
                ScrollbarFor(list)
            }
        }
    }
    neue.coverPicking?.let { stored -> CoverPicker(stored, state, neue) { neue.coverPicking = null } }
}

/**
 * Picking a deck's covers (kai, 1.0.15: "select the 3 main cards … using a card
 * picker by clicking on the thumbnails"): every card in the deck once, main then
 * extra then side; a click puts it on the cover or takes it off, numbered in the
 * order it will stand. A fourth lets go of the first (`DeckCovers.toggle`).
 */
@Composable
private fun CoverPicker(stored: StoredDeck, state: DeckBuilderState, neue: NeueState, onDismiss: () -> Unit) {
    val id = stored.entry.id
    val deck = stored.entry.deck
    val cards = remember(deck) { (deck.main + deck.extra + deck.side).distinct() }
    val chosen = neue.prefs.covers[id].orEmpty()
    NuDialog(
        title = "Covers for “${stored.entry.name}”",
        onDismiss = onDismiss,
        width = 880.dp,
        scrolls = false,
        description = "Pick up to three, in the order they should stand. With none, the deck shows its most-played card.",
        footer = {
            Action("Clear", { neue.update { it.copy(covers = it.covers - id) } }, enabled = chosen.isNotEmpty(), reason = "No covers picked")
            Action("Done", onDismiss, primary = true)
        },
    ) {
        val grid = androidx.compose.foundation.lazy.grid.rememberLazyGridState()
        Box(Modifier.fillMaxWidth().height(460.dp)) {
            androidx.compose.foundation.lazy.grid.LazyVerticalGrid(
                columns = androidx.compose.foundation.lazy.grid.GridCells.Adaptive(96.dp),
                state = grid,
                modifier = Modifier.fillMaxSize().padding(end = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(cards.size) { i ->
                    val raw = cards[i]
                    val card = state.index.byId(raw)
                    val order = chosen.indexOf(raw.value)
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .aspectRatio(CARD_RATIO)
                            .cursorPointer(caption = if (order >= 0) "Take off" else "Cover")
                            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {
                                neue.update { p -> p.copy(covers = p.covers + (id to DeckCovers.toggle(p.covers[id].orEmpty(), raw.value))) }
                            },
                    ) {
                        // A cover's place in the order is the card's own count mark, as the card picker's is; no box of our own.
                        if (card != null) NeueCard(card, Modifier.fillMaxSize(), foil = "off", selected = order >= 0, copies = if (order >= 0) order + 1 else 0)
                    }
                }
            }
            ScrollbarFor(grid)
        }
    }
}

@Composable
private fun DeckRow(
    n: Int,
    stored: StoredDeck,
    state: DeckBuilderState,
    current: Boolean,
    default: Boolean,
    covers: List<Int>,
    now: Long,
    tags: List<String>,
    tagFilter: String?,
    /** The names of the cards the search found in this deck, when it found any. */
    matched: List<String>,
    onTag: (String) -> Unit,
    onDefault: () -> Unit,
    onOpen: () -> Unit,
    chapters: Int?,
    onGuide: () -> Unit,
    onDelete: () -> Unit,
    onCovers: () -> Unit,
    onDuplicate: () -> Unit,
    onVersions: () -> Unit,
    onExport: (Offset) -> Unit,
    onMenu: (Offset) -> Unit,
) {
    val touch = LocalTouchFirst.current
    // A phone's row (v1.3.5): one cover, the name and its line, and More — no numeral, no gaps to spare.
    val phone = LocalPhone.current
    var rowAt by remember { mutableStateOf(Offset.Zero) }
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHotAsState()
    val deck = stored.entry.deck
    // The deck's faces: up to three cards chosen for it, else its most-played main-deck
    // card (DeckCovers). Pictures, so they keep their colour (§17).
    val faces = remember(deck, covers, state.index) { DeckCovers.shown(covers, deck).mapNotNull(state.index::byId) }
    // Board `02-decks`: no inverted row, no rule between rows. The covers, the deck's name with what it is to the app under
    // it, its counts, its tags as words, its actions under the pointer, and when it changed.
    Row(
        Modifier
            .fillMaxWidth()
            .onGloballyPositioned { rowAt = it.boundsInWindow().topLeft }
            .hoverable(source)
            .cursorPointer(caption = "Open")
            // A hold, or a right-click on the desk, opens everything the row can do.
            .onContextMenu { local -> onMenu(rowAt + local) }
            .clickable(interactionSource = source, indication = null, onClick = onOpen)
            .padding(horizontal = if (phone) NuGrid.phoneMargin else NuGrid.margin, vertical = NuGrid.unit * 2),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(if (phone) 12.dp else NuGrid.gutter),
    ) {
        // Three places, flush like the deck's own mosaic, so every name starts on one line.
        // On a tablet the covers open the deck like the rest of the row; choosing them is in More.
        Row(
            Modifier
                .width(COVER_W * (if (phone) 1 else DeckCovers.MAX) + (if (phone) 0.dp else NuGrid.unit * 2 * (DeckCovers.MAX - 1)))
                .then(
                    if (touch) {
                        Modifier
                    } else {
                        Modifier
                            .cursorPointer(caption = "Covers")
                            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = onCovers)
                    },
                ),
            horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
        ) {
            faces.take(if (phone) 1 else DeckCovers.MAX).forEach { face -> NeueCard(face, Modifier.size(COVER_W, COVER_H), foil = "off") }
        }
        val counts = "${deck.main.size} · ${deck.extra.size} · ${deck.side.size}"
        val standing = listOfNotNull("On the builder".takeIf { current }, "Default · opens in the Builder".takeIf { default }).joinToString(" · ")
        Column(Modifier.weight(1f)) {
            Words(stored.entry.name, medium = current, maxLines = 1)
            if (standing.isNotEmpty()) Label(standing, quiet = !current)
            if (phone) {
                Label("$counts · ${ago(stored.entry.updatedAtEpochMs, now)}", quiet = true)
                if (tags.isNotEmpty()) TagWords(tags, tagFilter, null)
            }
            if (chapters != null) {
                Action(if (chapters == 1) "Guide · 1 chapter" else "Guide · $chapters chapters", onGuide, Modifier.flushStart(), goes = true)
            }
            // Found by a card in it rather than by its name: which ones.
            if (matched.isNotEmpty()) {
                Label("With " + matched.take(3).joinToString(", ") + if (matched.size > 3) " and ${matched.size - 3} more" else "", quiet = true, maxLines = 1)
            }
        }
        if (!phone) Words(counts, Modifier.width(DECK_COUNTS), maxLines = 1)
        // The tags' column; the row's actions stand at its end under the pointer (board `02-decks`), so the heads keep
        // their columns whether the actions are out or not.
        // A phone's row has no width for five actions, a mouse plugged in or not: More holds them.
        if (phone) {
            var moreAt by remember { mutableStateOf(Offset.Zero) }
            Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                Action("More", { onMenu(moreAt) }, opens = true)
            }
        } else if (touch) Row(Modifier.weight(1f)) {
            // A finger filters by tag from the page's own tag strip; here they are words. More holds the actions on a tablet too,
            // beside them: over them neither could be read (B968).
            Box(Modifier.weight(1f)) { TagWords(tags, tagFilter, null) }
            var moreAt by remember { mutableStateOf(Offset.Zero) }
            Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                Action("More", { onMenu(moreAt) }, opens = true)
            }
        } else Box(Modifier.weight(1f)) {
            TagWords(tags, tagFilter) { tag -> onTag(tag) }
            if (hovered) {
                // In a window with no room for all of them, More holds them, or the last had no width (B312).
                WholeOrElse(
                    Modifier.align(Alignment.TopEnd),
                    whole = {
                        Row(Modifier.hold()) {
                            Action("Open", onOpen, goes = true)
                            Action("Duplicate", onDuplicate)
                            var exportAt by remember { mutableStateOf(Offset.Zero) }
                            Box(Modifier.onGloballyPositioned { exportAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                                Action("Export", { onExport(exportAt) }, opens = true)
                            }
                            Action(if (default) "Not default" else "Make default", onDefault)
                            Action("Versions", onVersions, opens = true)
                            Action("Delete", onDelete, opens = true)
                        }
                    },
                    otherwise = {
                        var moreAt by remember { mutableStateOf(Offset.Zero) }
                        Box(Modifier.hold().onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                            Action("More", { onMenu(moreAt) }, opens = true)
                        }
                    },
                )
            }
        }
        if (!phone) Words(ago(stored.entry.updatedAtEpochMs, now), Modifier.width(DECK_CHANGED), maxLines = 1, align = TextAlign.End)
    }
}

/** [whole] where all of it has room, else [otherwise]: only one of them stands, to be seen and pressed. */
@Composable
private fun WholeOrElse(modifier: Modifier, whole: @Composable () -> Unit, otherwise: @Composable () -> Unit) {
    Layout(contents = listOf(whole, otherwise), modifier = modifier) { (all, less), room ->
        val fits = all.first().maxIntrinsicWidth(room.maxHeight) <= room.maxWidth
        val placed = (if (fits) all else less).first().measure(room.copy(minWidth = 0, minHeight = 0))
        layout(placed.width, placed.height) { placed.place(0, 0) }
    }
}

/** A deck's tags as words with `·` between them (board `02-decks`); the one filtered by in Medium, each a press that filters. */
@Composable
internal fun TagWords(tags: List<String>, filter: String?, onTag: ((String) -> Unit)?) {
    // On to a second line where one has no room for them: the last was cut to nothing (B958).
    FlowRow {
        tags.forEachIndexed { i, tag ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Words(
                    tag,
                    if (onTag == null) Modifier else Modifier.cursorPointer(caption = if (tag == filter) "Clear" else "Filter", showsWords = true).muClickable { onTag(tag) },
                    medium = tag == filter,
                    maxLines = 1,
                )
                if (i < tags.lastIndex) Words(" · ", quiet = true)
            }
        }
    }
}

/** The heads over the desk's rows, each over its column: `Deck  Main · Extra · Side  Tags  Changed`. */
@Composable
private fun DeckHeads() {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = NuGrid.margin).padding(top = NuGrid.unit * 3, bottom = NuGrid.unit),
        horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
    ) {
        Box(Modifier.width(COVER_W * DeckCovers.MAX + NuGrid.unit * 2 * (DeckCovers.MAX - 1)))
        Label("Deck", Modifier.weight(1f))
        Label("Main · Extra · Side", Modifier.width(DECK_COUNTS))
        Label("Tags", Modifier.weight(1f))
        Label("Changed", Modifier.width(DECK_CHANGED), align = TextAlign.End)
    }
}

/** The counts' column and the date's (board `02-decks`: `Main · Extra · Side`, `Changed`). */
private val DECK_COUNTS = 128.dp
private val DECK_CHANGED = 96.dp

/** One cover in a library row. */
private val COVER_W = 44.dp
private val COVER_H = 64.dp

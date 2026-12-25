package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.askTune
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.openGuideNotes
import com.kaiharimoto.neue.ai.writing
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookFreshness
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookMargin
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.FirstMention
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.frameStates
import com.kaiharimoto.mastertool.core.ai.report.book.hasGuideLayout
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.ai.text.Inline
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.GuideArtwork
import com.kaiharimoto.neue.ai.LocalCardLink
import com.kaiharimoto.neue.ai.styled
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.keepsTaps
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.decodePicture
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuMotion
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The player's guide uses a responsive [ReaderLayout] for chapters and the original grid for the cover.
 * [BookFlow] measures the text and card links together at their final size.
 *
 * Interactive where reading alone is not enough (H.6): a card opens large, a line's step shows the board after it, a
 * checklist ticks, a puzzle hand keeps its answer back, the odds switch between five cards and six — the controls are
 * words in 12 Medium, no boxes (§9). The contents stand beside the page on a wide window and slide in on a narrow one.
 *
 * [margin] is B's margin (`docs/guide/FORMAT.md` round one's slice 5): not in this release, and the reader draws nothing of it.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun BookReader(h: NeueHolders, deckId: String, modifier: Modifier = Modifier, @Suppress("UNUSED_PARAMETER") margin: BookMargin = BookMargin.None) {
    val version = h.ai.bookVersion
    val book = remember(deckId, version) { h.ai.files.read(GuideBook.path(deckId)).let(GuideBook::read)?.withIds() }
    val look = when (book?.readerTheme) {
        "light" -> NuLook.LIGHT
        "dark" -> NuLook.DARK
        else -> Nu.colors.look
    }
    NuTheme(look, high = Nu.colors.high) { ReaderPage(h, deckId, modifier, version, book) }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ReaderPage(h: NeueHolders, deckId: String, modifier: Modifier, version: Int, book: GuideBook?) {
    val ai = h.ai
    var more by remember(deckId) { mutableStateOf(false) }
    var reviewCenter by remember(deckId) { mutableStateOf(false) }
    var reviewing by remember(deckId) { mutableStateOf(false) }
    var writingPass by remember(deckId) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    var editing by remember(deckId) { mutableStateOf(false) }
    var editingText by remember(deckId) { mutableStateOf<GuideEdit?>(null) }
    var recovering by remember(deckId) { mutableStateOf(false) }
    val reviewCopies: () -> Unit = { recovering = true }
    var editingTagline by remember(deckId) { mutableStateOf<KeyTagline?>(null) }
    var editingHome by remember(deckId) { mutableStateOf<GuideHome?>(null) }
    var launchingGuide by remember(deckId) { mutableStateOf(false) }
    val faces by produceState<Faces?>(null) { value = Faces.of(AiDocs.bookType()) }
    val onBuilder = h.builder.deckId == deckId
    // The deck as it is now: the builder's while it is open there, else the saved one (1.0.99).
    val saved by produceState<StoredDeck?>(null, deckId, onBuilder, h.decksReload) {
        value = if (onBuilder) null else withContext(Dispatchers.IO) { runCatching { h.deps.deckRepository.byId(deckId) }.getOrNull() }
    }
    val current = if (onBuilder) h.builder.deck else saved?.entry?.deck
    // The numbers the pictures draw are worked out from that deck, never the one the book was written on.
    // An empty Main Deck is still a live deck. Only a missing deck falls back to the saved guide roles.
    val deck = remember(current, h.builder.index) { current?.main?.mapNotNull { h.builder.index.byId(it)?.name } }
    val openGuide: () -> Unit = {
        if (!launchingGuide && book != null) {
            launchingGuide = true
            scope.launch {
                try {
                    AiDocs.openGuideHome(h, deckId, book, deck)
                } catch (e: Exception) {
                    h.neue.note = Note(e.message ?: "The guide could not be opened.")
                } finally {
                    launchingGuide = false
                }
            }
        }
    }
    // The Extra and Side Decks the deck list shows after the roles (FORMAT.md §9, 4 Dec): drawn, never stored in the book.
    val extra = remember(current, h.builder.index) { current?.extra?.mapNotNull { h.builder.index.byId(it)?.name }?.takeIf { it.isNotEmpty() } }
    val side = remember(current, h.builder.index) { current?.side?.mapNotNull { h.builder.index.byId(it)?.name }?.takeIf { it.isNotEmpty() } }
    val pool = h.builder.index
    val wantsFitted = remember(book) {
        book?.chapters?.any { ch -> ch.sections.any { s -> s.blocks.any { it.usesBuilderGrid(hasGroups = true) } } } == true
    }
    val fitted = if (wantsFitted && current != null && current.totalCards > 0) {
        val groups = if (onBuilder) h.builder.groups else remember(saved, pool) {
            DeckGroupsCodec.read(saved?.extended).groups.projectedOnto(current.main + current.extra + current.side) {
                CardIdentity.canonical(it, pool::byId)
            }
        }
        remember(deckId, current, groups, pool, onBuilder, h.neue.bandCache.last) {
            val shown = if (onBuilder) h.neue.bandCache.fittedFor(deckId, current.main, groups) else null
            FittedGuideDeck(current, groups, shown) { pool.byId(it)?.name }
        }
    } else null
    val index = remember(book, pool, deck, extra, side) {
        book?.let { GuideCardIndex.build(it, deck, extra, side) { n -> pool.byName(n)?.id?.value } }
    }
    val cards: (String) -> Card? = remember(pool, index) {
        { name ->
            when (val id = index?.id(name)) {
                null -> pool.byName(name)
                else -> if (id > 0) pool.byId(CardId(id)) else null
            }
        }
    }
    val covers by produceState(emptyMap<String, String>(), deckId, h.decksReload) {
        value = withContext(Dispatchers.IO) { AiDocs.deckCovers(h) }
    }
    val marks = remember(cards, covers) {
        BookMarks(card = { n -> cards(n)?.name }, deck = { n -> covers[n.lowercase()] }, frame = { n -> cards(n)?.frameType }, stats = { n -> AiDocs.stats(cards(n), h.builder.limits) })
    }
    val write = {
        h.neue.reading = null
        ai.setOpen(true)
        ai.askTune(AiSession.MODE_WRITE)
    }
    // Out of date when the deck has changed since a chapter was written, or Ai's notes on it (BookFreshness).
    val print = remember(current, pool) { current?.let { Ledger.fingerprint(it, pool::byId) } }
    val notesHash = remember(deckId, version) {
        ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId))?.takeIf { it.isNotBlank() }?.let(ReaderGuide::hashOf)
    }
    val fresh = remember(book, notesHash, print) {
        val also = current?.let { setOf(Ledger.fingerprintV1(it)) }.orEmpty()
        book?.let { BookFreshness.of(it, print, notesHash, also) }
    }
    // The person's own marks (H.6): a block highlighted, a note under it, kept beside the book by the block's id.
    val notes = remember(deckId, version) { BookNotes.read(ai.files.read(BookNotes.path(deckId))) }
    val keep: (BookNotes) -> Boolean = { n ->
        val saved = runCatching { saveGuideMarks(ai.files, deckId, notes, n) }
        saved.exceptionOrNull()?.let { h.neue.note = Note(it.message ?: "Your note could not be saved. Try again.") }
        ai.bookChanged()
        saved.isSuccess
    }
    // Editor Suggestions (kai, 2026-12-08): the person marks the guide up in passes; nothing here changes the book or cues anyone.
    val suggestions = rememberSuggestions(h, deckId, book)
    val suggesting = h.neue.suggesting && book != null && book.chapters.isNotEmpty()
    // A suggestion asked to be shown: the outline's entry for it brings itself into view once.
    LaunchedEffect(h.neue.suggestionShown, suggesting) {
        val id = h.neue.suggestionShown
        if (suggesting && id != null) {
            suggestions.reveal = id
            h.neue.suggestionShown = null
        }
    }
    DisposableEffect(deckId) {
        h.sync.openGuide(deckId)
        onDispose {
            h.neue.suggesting = false
            h.sync.closeGuide(deckId)
        }
    }
    // Where each block is (its chapter and section): what a suggestion on it points at.
    val targets = remember(book) {
        book?.chapters?.flatMap { ch -> ch.sections.flatMap { sec -> sec.blocks.map { b -> b.id to BookSuggestions.Target(ch.id, sec.id, b.id) } } }?.toMap().orEmpty()
    }
    val stale = fresh?.stale == true
    val key = reminderKey(print, notesHash)
    var dismissed by remember(deckId, key) { mutableStateOf(ai.files.read(reminderPath(deckId)) == key) }
    var flagNumbers by remember(deckId, key) { mutableStateOf(false) }
    val updateLabel = if (stale && !dismissed) "Update (!)" else "Update"
    val older = remember(book, fresh, flagNumbers) {
        if (!flagNumbers) emptySet() else book?.chapters?.mapIndexedNotNull { i, ch ->
            i.takeIf { ch.id in fresh?.olderDeck.orEmpty() }
        }.orEmpty().toSet()
    }

    BoxWithConstraints(
        modifier
            // Its own page of paper over the app's (the pane's ground: a book is read on paper, NEUE-UI §11).
            .hold()
            // The page under it hears nothing while it is up.
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
            // a note's field, and its Keep and Cancel, stay over the soft keyboard (the red team, 2026-10)
            .imePadding()
            // Ctrl S saves the pass while suggesting: the reader's own key, never an action another hand could run.
            .savesPass(suggestions, suggesting),
    ) {
        val lay = remember(maxWidth) { ReaderLayout(maxWidth.value) }
        val wide = lay.desktop
        // The strip under the bar goes too, unless it is what is being written in.
        val stripped = maxHeight >= HEAD_ROOM + 48.dp || suggestions.namesPass
        val authoring = editing && !suggesting && book != null && book.chapters.isNotEmpty()
        val edit: ((GuideEdit) -> Unit)? = if (authoring) ({ editingText = it }) else null
        LaunchedEffect(suggesting) { if (suggesting) editing = false }
        // As on the site, the cover has the entire window. Chapters keep one measure throughout the transition.
        val flow = remember(faces, book, deck, extra, side, marks, lay) {
            val f = faces
            if (f != null && book != null) BookFlow.of(f, book, deck, AiDocs.kind(h), marks, grid = lay.grid, extra = extra, side = side, scroll = lay.scroll) else null
        }
        val coverRoom = maxWidth.value - if (suggesting) lay.rail + lay.gutter else 0f
        val coverGrid = when {
            book?.home?.enabled == true && coverRoom >= BookGrid.WIDE.width -> BookGrid.WIDE
            coverRoom >= BookGrid.DESK.width -> BookGrid.DESK
            else -> BookGrid.PHONE
        }
        val cover = remember(flow, coverGrid) {
            flow?.let { BookFlow(it.faces, it.book, it.facts, it.kind, it.copies, it.marks, coverGrid,
                extra = extra, side = side, main = deck, scroll = if (coverGrid == BookGrid.PHONE) BookFlow.Scroll.PHONE else BookFlow.Scroll.DESK) }
        }
        val orphans = remember(book, notes) { book?.let { notes.orphans(it) }.orEmpty() }
        val rows = remember(flow, cover, fitted, cards, orphans.isNotEmpty()) {
            val pages = if (flow != null && cover != null) rowsOf(flow, cover, fitted, cards) else emptyList()
            if (orphans.isNotEmpty()) pages + Row(ORPHANS, Int.MAX_VALUE, 3, null) else pages
        }
        val list = rememberLazyListState(initialFirstVisibleItemIndex = (ai.bookPlaces[deckId] ?: 0).coerceAtMost((rows.size - 1).coerceAtLeast(0)))
        val firstChapter = remember(rows) { rows.indexOfFirst { it.chapter == 0 } }
        val trail = remember(deckId) { GuideTrail() }
        val visit = trail.current
        val target = remember(rows, visit) { visit?.let { rows.getOrNull(rows.rowOf(it.id)) } }
        val previewing = target != null
        // A live edit may have removed the destination. Never strand the reader on a blank sheet.
        LaunchedEffect(visit, target) { if (visit != null && target == null) trail.close() }
        val reading by remember(list, firstChapter) {
            derivedStateOf { guideRailOpacity(list.guideRailTop(firstChapter), list.layoutInfo.viewportEndOffset) > 0f }
        }
        // Explicit choices last until returning to the cover. Suggestions always opens its own outline.
        val autoRail = wide && (suggesting || reading)
        var contents by remember(deckId, wide, suggesting, autoRail) { mutableStateOf(suggesting || autoRail) }
        val drawer = contents && !autoRail
        // How tall the running head stands over the scroll, in pixels: set where it is laid out. A row gone to (a landing, a
        // contents line, a reference) is put under it, never beneath it — a formula's top line was lost there (2026-12-08).
        var headPx by remember { mutableIntStateOf(-1) }
        fun under(at: Int): Int = rows.getOrNull(at)?.let { r -> if (r.chapter in 0 until (book?.chapters?.size ?: 0) && !r.opener) -headPx.coerceAtLeast(0) else 0 } ?: 0
        // The rows come once the faces are read: then go to the block asked for once, else the place kept for this deck.
        var placed by remember(deckId) { mutableStateOf(false) }
        LaunchedEffect(rows.isNotEmpty()) {
            if (rows.isNotEmpty() && !placed) {
                placed = true
                val asked = ai.bookLanding.remove(deckId)?.let { id -> rows.rowOf(id).takeIf { it >= 0 } }
                val at = (asked ?: ai.bookPlaces[deckId] ?: 0).coerceIn(0, rows.lastIndex)
                if (at > 0) {
                    snapshotFlow { headPx }.first { it >= 0 }
                    list.scrollToItem(at, under(at))
                }
            }
        }
        DisposableEffect(deckId) { onDispose { if (placed) ai.bookPlaces[deckId] = list.firstVisibleItemIndex } }
        // A section reached by a link can start just below the running head, with the previous row behind it.
        val place by remember(rows, list) {
            derivedStateOf {
                val end = !list.canScrollForward && list.canScrollBackward
                val at = list.layoutInfo.visibleItemsInfo.lastOrNull {
                    it.index in rows.indices && it.size > 0 && (end || it.offset <= headPx)
                }?.index ?: list.firstVisibleItemIndex
                val row = rows.getOrNull(at)
                (row?.chapter?.takeIf { it < Int.MAX_VALUE - 1 } ?: -1) to row?.section
            }
        }
        val chapter = place.first
        fun moveTo(at: Int) {
            if (at >= 0) scope.launch { list.scrollToItem(at, under(at)) }
            if (drawer) contents = false
        }
        val jump: (String) -> Unit = { id -> moveTo(rows.rowOf(id)) }
        val preview: (String) -> Unit = { id ->
            if (rows.rowOf(id) >= 0) trail.open(id)
        }
        fun follow(at: Int) {
            if (at !in rows.indices) return
            rows.getOrNull(list.firstVisibleItemIndex)?.let { here ->
                trail.follow(GuideTrail.Place(here.id, list.firstVisibleItemScrollOffset,
                    book?.chapters?.getOrNull(chapter)?.title ?: "previous page"))
            }
            moveTo(at)
        }
        fun returnToPlace(): Boolean {
            val savedPlace = trail.takePrevious() ?: return false
            val at = rows.rowOf(savedPlace.row)
            if (at >= 0) scope.launch { list.scrollToItem(at, savedPlace.offset) }
            return true
        }
        val readerBack by rememberUpdatedState<() -> Boolean> {
            when {
                drawer -> { contents = false; true }
                trail.back() -> true
                suggesting || authoring -> false
                else -> returnToPlace()
            }
        }
        val drafts = remember(h.neue, deckId) { h.neue.noteDrafts.getOrPut(deckId) { NoteDrafts() } }
        DisposableEffect(h.neue, deckId) {
            h.neue.guideBack = { readerBack() }
            onDispose { h.neue.guideBack = null }
        }
        // An open viewer survives a rotation or resize. Its links use the rows in the current layout.
        val currentJump by rememberUpdatedState<(GuidePassage, Int) -> Unit> { passage, cardId ->
            val at = rows.rowOf(passage.destination) { row ->
                index != null && row.pieces.any { piece -> piece.drawing.mentions(index, cardId) }
            }.takeIf { it >= 0 } ?: rows.rowOf(passage.group)
            frameOf(rows.getOrNull(at)?.item)?.let { (block, frame) -> StepperFrames.at[block.id] = frame }
            if (trail.current != null) follow(at) else moveTo(at)
        }
        val refs = remember(index, pool) {
            if (book != null && index != null) GuideReferences(book, index, pool, h.neue) { p, id -> currentJump(p, id) } else null
        }
        val open: (String) -> Unit = { name ->
            refs?.topic("card:" + name)?.let { refs.open(it) }
        }

        val hasPages = book != null && book.chapters.isNotEmpty()
        val room = guideBar(maxWidth.value, wordScale(), stale && !dismissed, trail.previous != null, authoring)
        val compact = room.compact
        val publishInBar = hasPages && !compact
        val short = room.short
        val style = {
            more = false
            val title = (if (onBuilder) h.builder.deckName else ai.deckNames[deckId]).orEmpty().ifBlank { "Player's guide" }
            editingText = (book ?: GuideBook(title)).editAt(GuidePlace(style = true))
                ?.copy(newGuideTitle = title.takeIf { book == null })
        }
        val editMode = {
            more = false
            editing = !authoring
            if (drawer) contents = false
        }
        val suggestMode = {
            more = false
            editing = false
            h.neue.suggesting = !h.neue.suggesting
        }
        // The site dialog confirms the destination before anything is published.
        val publish = { more = false; h.site.asking = deckId }
        val update = { more = false; reviewing = true }
        val behind = if (previewing) Modifier.clearAndSetSemantics {}.focusProperties { canFocus = false } else Modifier
        Column(Modifier.fillMaxSize().then(behind)) {
            Row(
                Modifier.fillMaxWidth().height(48.dp).padding(horizontal = if (short) 4.dp else 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (compact) 0.dp else 8.dp),
            ) {
                Glyph("×", { h.neue.reading = null }, label = "Close")
                if (hasPages && room.contents) Action("Contents", { contents = !contents }, toggled = contents)
                Column(Modifier.weight(1f)) {
                    if (!compact || !hasPages) {
                        Label(if (ai.writing && onBuilder) "${ai.name} is writing" else "Player's guide", quiet = true)
                        Words(book?.title ?: h.builder.deckName, medium = true, maxLines = 1)
                    }
                }
                if (hasPages && book != null) {
                    if (trail.previous == null && chapter in book.chapters.indices && room.count) {
                        Words("${two(chapter + 1)}/${two(book.chapters.size)}", quiet = true, maxLines = 1)
                    }
                    if (trail.previous != null && room.back) Action("Back", { returnToPlace() }, caption = "Back to ${trail.previous?.title}")
                    if (!suggesting && (!short || authoring)) Action(if (authoring) "Done" else "Edit", editMode,
                        toggled = authoring, caption = if (authoring) "Finish editing" else "Edit the guide")
                    if (!authoring && !compact) Action(if (suggesting) "Suggesting" else "Suggest", suggestMode, toggled = suggesting)
                    if (publishInBar) Action("Publish", publish, opens = true)
                    if (room.update) Action(updateLabel, update)
                }
                Action(if (!room.update && stale && !dismissed) "More (!)" else "More", { more = true }, opens = true)
            }
            if (authoring && stripped && book != null) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words("Choose a heading or passage to edit.", Modifier.weight(1f), quiet = true)
                    Action("Edit title", { editingText = book.editAt(GuidePlace()) }, opens = true)
                    if (!compact) Action("Writing style", style, opens = true)
                }
            }
            if (suggesting && stripped) SuggestionsStrip(suggestions, ai.name) { h.neue.suggesting = false }
            if (book == null || book.chapters.isEmpty()) {
                Empty(h, deckId, onBuilder, reviewCopies, write)
                return@Column
            }
            val f = flow ?: return@Column
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                val rail = contents && autoRail && !previewing
                val z = lay.scale
                val words = (f.width * z).dp
                val column = (lay.column * z).dp
                val shift = when {
                    previewing && wide -> lay.previewShift.dp
                    autoRail && !rail -> 0.dp
                    else -> lay.shift.dp
                }
                val coverScale = ((coverRoom - 2 * coverGrid.margin) / coverGrid.content).coerceIn(0.5f, 1f)
                val coverColumn = (coverGrid.content * coverScale).dp
                // The running head's height below: its line, then a line under it (the Box over the scroll).
                // None where a soft keyboard leaves the page too little for both.
                val headed = maxHeight >= HEAD_ROOM
                val headHeight = if (headed) with(LocalDensity.current) { ((f.grid.headLine + 2 * f.grid.line) * z).dp.roundToPx() } else 0
                SideEffect { headPx = headHeight }
                // The chapter whose head stands at the top: once its opener has gone under it (§8: an opener's head is its folio).
                val headOf by remember(rows) {
                    derivedStateOf {
                        val r = rows.getOrNull(list.firstVisibleItemIndex)
                        r?.chapter?.takeIf { it in f.book.chapters.indices && !r.opener }
                    }
                }
                Box(Modifier.fillMaxSize().clipToBounds(), contentAlignment = Alignment.TopCenter) {
                    CompositionLocalProvider(LocalCardLink provides open, LocalBookJump provides preview, LocalGuideReferences provides refs, LocalGuideEdit provides edit, LocalGuideRevision provides version, LocalNoteDrafts provides drafts) {
                        Box(Modifier.fillMaxSize()) {
                            LazyColumn(Modifier.fillMaxSize(), state = list, userScrollEnabled = !previewing, horizontalAlignment = Alignment.CenterHorizontally) {
                                items(rows, key = { it.id }) { row ->
                                    // A stepper shows one frame at a time (TEXTBOOK.md §3.6): the others take no room. Never a
                                    // return@ out of this lambda (CLAUDE.md, NonLocalReturnTest): an if keeps it whole.
                                    if (!hiddenFrame(row)) Box(
                                        Modifier.offset(x = if (row.cover && !suggesting) 0.dp else shift)
                                            .width(if (row.cover) coverColumn else column)
                                            .padding(top = if (row.cover) (row.before * BookGrid.LINE * coverScale).dp else (lay.gap(row.before) * z).dp),
                                    ) {
                                        val beside = row.item?.side
                                        val head = row.item?.let { item -> item.block?.takeIf { b -> item.id == b.id && b.id in targets } }
                                        val portrait = (head as? Block.Text)?.takeIf { wide && it.imageAsset.isNotBlank() }
                                        val marginSuggests = suggesting && head != null && beside == null && wide && portrait == null && row.item?.wide != true
                                        val sug = if (suggesting && !marginSuggests) suggestions else null
                                        when {
                                            row.id == SOURCES -> Pieces(sourcePieces(f, book), z, cards) {}
                                            // A block's suggestions in the wide desk's margin (the lead, 2026-12-08), on its first line.
                                            marginSuggests && head != null -> Row(horizontalArrangement = Arrangement.spacedBy(lay.gutter.dp)) {
                                                Box(Modifier.width(words)) { ItemView(f, row, z, cards, open, notes, keep, ai.name, row.chapter in older, null, null) }
                                                Box(Modifier.width(lay.side.dp)) { BlockSuggestions(suggestions, targets.getValue(head.id), head, 0f) }
                                            }
                                            row.id == ORPHANS -> Orphans(orphans) { gone -> keep(notes.remove(gone)) }
                                            row.cover && f.hierarchy && row.id == "cover" -> GuideHomeCover(cover ?: f, version, coverScale, cards, openGuide, coverGrid) { tag ->
                                                when {
                                                    tag.startsWith("chapter:") || tag.startsWith("link:") -> jump(tag.substringAfter(':'))
                                                    tag.startsWith("card:") -> open(tag.substringAfter(':'))
                                                }
                                            }
                                            row.cover -> Column {
                                                if (authoring && row.id == (if (f.hierarchy) "cover/head" else "cover/contents")) {
                                                    CoverActions(
                                                        if (f.hierarchy) openGuide else null, launchingGuide,
                                                        { editingHome = book.home }, { editingTagline = book.keyTagline },
                                                    )
                                                }
                                                if (row.id == "cover/contents") Box(Modifier.height(NuGrid.line))
                                                Pieces(row.pieces, coverScale, cards) { tag -> if (tag.startsWith("chapter:")) jump(chapterId(f, tag)) else open(tag.substringAfter(':')) }
                                            }
                                            // The wide desk's margin (board B): a callout or a formula's words beside the block, on its first line.
                                            beside != null -> Row(horizontalArrangement = Arrangement.spacedBy(lay.gutter.dp)) {
                                                Column(Modifier.width(words)) {
                                                    row.passages.ifEmpty { listOf(row) }.forEachIndexed { i, paragraph ->
                                                        if (i > 0) Box(Modifier.height(lay.gap(paragraph.before).dp))
                                                        ItemView(f, paragraph, z, cards, open, notes, keep, ai.name, row.chapter in older, sug, targets)
                                                    }
                                                }
                                                Box(Modifier.width(lay.side.dp)) {
                                                    ItemView(f.margin ?: f, Row(beside.id.ifBlank { "${row.id}/beside" }, row.chapter, 0, beside), z, cards, open, notes, keep, ai.name, false, sug, targets)
                                                }
                                            }
                                            portrait != null -> Row(horizontalArrangement = Arrangement.spacedBy(lay.gutter.dp)) {
                                                Box(Modifier.width(words)) {
                                                    ItemView(f, row, z, cards, open, notes, keep, ai.name, row.chapter in older, sug, targets, inlinePhoto = false)
                                                }
                                                Box(Modifier.width(lay.side.dp)) { TextPhoto(book.home, portrait, 0.dp) }
                                            }
                                            row.item != null -> ItemView(f, row, z, cards, open, notes, keep, ai.name, row.chapter in older, sug, targets)
                                            else -> Pieces(row.pieces, z, cards) { tag -> if (tag.startsWith("card:")) open(tag.substringAfter(':')) }
                                        }
                                        if (row.unwritten && onBuilder) {
                                            Box(Modifier.padding(start = (f.grid.col(2) * z).dp, top = (3 * BookGrid.LINE * z).dp)) {
                                                Action("Write it", write, Modifier.flushStart(), goes = true)
                                            }
                                        }
                                    }
                                }
                                item(key = "end") {
                                    Column(Modifier.offset(x = shift).width(column)) {
                                        if (suggesting) OrphanSuggestions(book, suggestions)
                                        Box(Modifier.height(80.dp))
                                    }
                                }
                            }
                        }
                        // The running head over the scroll, on the line 24 below its top, once the chapter's opener is gone.
                        headOf?.takeIf { headed }?.let { ci ->
                            val head = remember(f, ci) { f.runningHead(ci + 1, f.book.chapters[ci].title, "") }
                            Box(Modifier.offset(x = shift).width(column).hold().keepsTaps().padding(top = (f.grid.headLine * z).dp, bottom = (f.grid.line * z).dp), contentAlignment = Alignment.TopStart) {
                                DrawingView(head.drawing, z, cards)
                            }
                        }
                    }
                    if (rail) {
                        // Scroll the rail up with the first chapter. Reading offsets only in the layer keeps the
                        // chapter layout and the artwork out of every scroll frame.
                        Box(
                            Modifier.align(Alignment.TopStart).offset(x = lay.edge.dp)
                                .width(lay.rail.dp).fillMaxHeight().graphicsLayer {
                                    if (!suggesting) {
                                        val top = list.guideRailTop(firstChapter)
                                        translationY = top.toFloat()
                                        alpha = guideRailOpacity(top, list.layoutInfo.viewportEndOffset)
                                    }
                                }.padding(top = 12.dp, end = 12.dp),
                        ) {
                            if (suggesting) {
                                Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 24.dp)) {
                                    SuggestOutline(book, suggestions, wide)
                                }
                            } else {
                                // Expand the first chapter during the fade, before it reaches the running head.
                                val railChapter = if (chapter < 0 && list.firstVisibleItemIndex < firstChapter) 0 else chapter
                                GuideContents(book, f.refs.hasGlossary, railChapter, place.second, jump, f) { GuideSync(h, deckId, reviewCopies) }
                            }
                        }
                    }
                }
            }
        }
        if (flow != null && target != null && visit != null) {
            val close = { trail.close() }
            if (wide) Box(Modifier.fillMaxSize().recede(0.4f).muClickable { close() })
            CompositionLocalProvider(LocalCardLink provides open, LocalBookJump provides preview, LocalGuideReferences provides refs, LocalGuideRevision provides version, LocalNoteDrafts provides drafts) {
                PassagePreview(Modifier.align(Alignment.TopEnd), lay.previewWidth, flow, target, fitted, visit,
                    cards, open, notes, keep, ai.name, trail.nested, { trail.back() }, close,
                    { id -> follow(rows.rowOf(id).takeIf { it >= 0 } ?: rows.rowOf(visit.id)) })
            }
        }
        if (refs != null) GuideReferenceOverlay(refs)
        // The cover and narrow windows open the same index on demand, over the page.
        if (book != null && flow != null && drawer) {
            // The page recedes under the contents (the veil, §6.10); the contents stand on paper, no edge, no rule.
            Box(Modifier.fillMaxSize().padding(top = 48.dp).recede().muClickable { contents = false })
            Column(Modifier.padding(top = 48.dp).width(minOf(maxWidth - 24.dp, BookGrid.PHONE.width.dp)).fillMaxHeight().hold()) {
                // The drawer stands over the mode's strip, so it carries the strip itself: Save, Close and the passes in reach.
                if (suggesting && stripped) SuggestionsStrip(suggestions, ai.name) { h.neue.suggesting = false }
                if (suggesting) {
                    Box(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(24.dp)) {
                        SuggestOutline(book, suggestions, false)
                    }
                } else {
                    Box(Modifier.weight(1f).padding(start = 24.dp, top = 16.dp, end = 12.dp)) {
                        GuideContents(book, flow.refs.hasGlossary, chapter, place.second, jump, flow) { GuideSync(h, deckId, reviewCopies) }
                    }
                }
            }
        }
        if (more) NuDialog("Guide tools", { more = false }, footer = { Action("Close", { more = false }) }) {
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                Column {
                    Label("Writing", quiet = true)
                    FlowRow(Modifier.fillMaxWidth()) {
                        if (compact && hasPages) {
                            if (short && !authoring && !suggesting) Action("Edit", editMode)
                            if (!authoring) Action(if (suggesting) "Stop suggesting" else "Suggest", suggestMode)
                            if (!room.update) Action(updateLabel, update)
                        }
                        Action("Writing style", style, opens = true)
                        if (hasPages) Action("Review Center", { more = false; reviewCenter = true }, opens = true)
                        if (hasPages) Action("Writing pass", { more = false; writingPass = true }, opens = true, enabled = !ai.writing)
                        if (h.neue.prefs.ai.enabled) Action("Teaching notes", {
                            more = false
                            ai.openGuideNotes(deckId, book?.title)
                        }, opens = true)
                    }
                }
                if (book != null) {
                    Column {
                        Label("Cover", quiet = true)
                        CoverActions(openGuide, launchingGuide,
                            { more = false; editingHome = book.home }, { more = false; editingTagline = book.keyTagline })
                    }
                    Column {
                        Label(if (publishInBar) "Export" else "Export and publish", quiet = true)
                        // Off each time this opens: a guide saved for somebody else never carries them unasked.
                        var marks by remember { mutableStateOf(false) }
                        if (remember(book, notes) { AiDocs.hasMarks(h, deckId, book) }) ExportMarks(marks) { marks = it }
                        FlowRow(Modifier.fillMaxWidth()) {
                            Exports(h, deckId, book, deck, marks, scope)
                            if (hasPages) Action("Make a deck profile", {
                                more = false
                                h.present.flushNow()
                                if (h.present.saveProblem == null) {
                                    h.present.guideStart = deckId
                                    h.neue.reading = null
                                    h.neue.go(Page.PRESENT)
                                    h.present.creating = true
                                }
                            }, opens = true)
                            if (!publishInBar) Action("Publish", publish, opens = true)
                        }
                    }
                }
                GuideSync(h, deckId, { more = false; reviewCopies() })
            }
        }
        if (reviewCenter && book != null) ReviewCenter(
            h, deckId, book, notes, print, current, notesHash,
            visit = { id -> reviewCenter = false; jump(id) },
            close = { reviewCenter = false },
        )
        if (reviewing && book != null && fresh != null) GuideReview(
            h, deckId, book, fresh, chapter, print, dismissed,
            toggleReminder = {
                runCatching { ai.files.write(reminderPath(deckId), if (dismissed) "" else key) }
                    .onSuccess { dismissed = !dismissed }
                    .onFailure { h.neue.note = Note("Could not save the reminder setting.") }
            },
            showNumbers = flagNumbers,
            toggleNumbers = { flagNumbers = !flagNumbers; reviewing = false },
            jump = { reviewing = false; jump(it) },
            pass = { reviewing = false; writingPass = true },
            write = { reviewing = false; write() },
            close = { reviewing = false },
        )
        if (writingPass) ChapterWritingPass(h, deckId, book?.chapters?.getOrNull(chapter)?.id, book) { writingPass = false }
        if (recovering) GuideRecoveryDialog(h, deckId) { recovering = false }
        editingText?.let { original ->
            GuideTextEditor(h, deckId, book, original) { editingText = null }
        }
        editingTagline?.let { original ->
            if (flow != null) KeyTaglineEditor(ai, deckId, original, flow.facts) { editingTagline = null }
        }
        editingHome?.let { original ->
            if (book != null) GuideHomeEditor(h, deckId, book, deck, original, saved = {
                if (!suggesting) {
                    contents = false
                    scope.launch { list.scrollToItem(0) }
                }
            }) { editingHome = null }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CoverActions(openGuide: (() -> Unit)?, opening: Boolean, editHome: () -> Unit, editTagline: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        if (openGuide != null) {
            Action(if (opening) "Opening…" else "Open guide", openGuide, Modifier.flushStart(), primary = true, enabled = !opening)
        }
        Action("Guide design", editHome, Modifier.flushStart(), opens = true)
        Action("Edit key tagline", editTagline, Modifier.flushStart(), opens = true)
    }
}

private fun two(n: Int) = n.toString().padStart(2, '0')


private const val SOURCES = "sources"
private const val ORPHANS = "orphans"

/**
 * A row of the reader's list: [before] whole lines above it, then a flow [item] (with [part], its place among its block's
 * items) or loose [pieces] — the cover's, a chapter's head. [chapter] is the chapter it is in, for the bar's count.
 */
private data class Row(
    val id: String,
    val chapter: Int,
    val before: Int,
    val item: BookFlow.Item?,
    val pieces: List<BookFlow.Piece> = item?.pieces.orEmpty(),
    val part: Int = 0,
    val cover: Boolean = false,
    val unwritten: Boolean = false,
    /** Part of a chapter's opener: the running head waits until it has gone under it. */
    val opener: Boolean = false,
    /** Where a lesson provides the section's heading, or a single drawing holds all endnotes. */
    val aliases: Set<String> = emptySet(),
    /** The section a row belongs to, including later fragments of a block or stepper. */
    val section: String? = null,
    val fitted: FittedGuideDeck? = null,
    val passages: List<Row> = emptyList(),
)

/**
 * The row that shows [id]: its own, its block's, or the one a margin piece stands beside — on the wide desk a callout is not
 * a row of its own (board B), and a landing or a reference on it goes to the row it stands by.
 */
private fun List<Row>.rowOf(id: String, prefer: ((Row) -> Boolean)? = null): Int {
    var first = -1
    for ((i, r) in withIndex()) {
        if (r.id == id || r.item?.block?.id == id || id in r.aliases || r.item?.side?.let { s -> s.id == id || s.block?.id == id } == true) {
            if (prefer == null || prefer(r)) return i
            if (first < 0) first = i
        }
    }
    return first
}

/** Legacy fitted blocks replace all their printed rows. A grouped overview replaces only its first row. */
internal fun Block?.usesBuilderGrid(hasGroups: Boolean = false, part: Int = 0) =
    this is Block.Cells && ((layout == "fitted" && !hasGuideLayout) || (overview && hasGroups && part == 0))

/** The book as rows, spaced as the scroll spaces them (§2): whole lines from each section's start. */
private fun rowsOf(
    f: BookFlow, cover: BookFlow, fitted: FittedGuideDeck?, cards: (String) -> Card?, only: Int? = null,
): List<Row> = buildList {
    val g = cover.grid
    val prints = ReaderTextCards(f, cards)
    // The cover (§8): its head, its art and name, its figure, its contents.
    // The page's top (§2): the head on the line 24 below the scroll's edge.
    if (only == null && f.hierarchy) {
        add(Row("cover/head", -1, 1, null, cover = true))
        add(Row("cover", -1, 1, null, cover = true))
    } else if (only == null) {
        add(Row("cover/head", -1, 1, null, listOf(cover.coverHead()), cover = true))
        val top = cover.coverTop(BookPdf.hero(f.book))
        add(Row("cover", -1, 1, null, listOf(top), cover = true))
        var line = 1 + top.lines
        cover.coverFigure()?.let { fig ->
            val at = if (g == BookGrid.PHONE) maxOf(11, g.nextField(line + 1)) else line + 1
            add(Row("cover/figure", -1, at - line, null, listOf(fig), cover = true))
            line = at + fig.lines
        }
        add(Row("cover/contents", -1, 2, null, listOf(cover.contents(f.book.chapters, cover.back { "" }) { "" }), cover = true))
    }
    // A sheet typesets just its chapter at its own width. Original numbers and links still
    // come from the entire book, including references outside the preview.
    for (ci in f.book.chapters.indices) {
        if (only != null && ci != only) continue
        val ch = f.chapter(ci, f.book.chapters[ci])
        var line = 1
        var section: String? = null
        val seen = HashMap<Block, Int>()
        fun put(item: BookFlow.Item, idPrefix: String, k: Int, opener: Boolean = false) {
            val before = if (opener && k == 0) (if (f.hierarchy) 5 else 4) else f.gapLines(item.gap, line)
            val part = item.block?.let { b -> seen.getOrElse(b) { 0 }.also { seen[b] = it + 1 } } ?: 0
            // Keep every larger group and caption below the live deck, including in passage previews.
            val deck = fitted?.takeIf { item.block.usesBuilderGrid(it.hasGroups, part) }
            if (deck != null && part > 0) return
            // An item with no id of its own (a lookup's later parts) is named apart from every block's: "<section>/<k>" is the
            // shape `withIds` gives blocks, and the Cannons' "How to read it" took the visual's id after it, so a landing or a
            // reference on the visual went to that row (2026-12-08).
            val id = item.id.ifBlank { "$idPrefix/item-$k" }
            val shown = if (part == 0) prints.withCard(item) else item
            add(Row(if (any { it.id == id }) "$id/$k" else id, ci, before, shown, part = part, unwritten = !f.book.chapters[ci].written && k == 0, opener = opener, section = section, fitted = deck))
            line += before + shown.lines
        }
        ch.opener.forEachIndexed { k, item -> put(item, ch.id, k, opener = true) }
        ch.sections.forEachIndexed { si, s ->
            section = s.id
            line = 1
            val first = size
            s.items.forEachIndexed { k, item ->
                put(if (k == 0) BookFlow.Item(item.pieces, BookFlow.Gap.NONE, item.block, item.id.ifBlank { s.id }, item.wide, item.side) else item, s.id, k)
                if (item.id.endsWith("/notes")) {
                    val notes = f.book.chapters[ci].sections[si].blocks.filterIsInstance<Block.Note>()
                    this[lastIndex] = last().copy(aliases = notes.mapTo(mutableSetOf()) { it.id })
                }
            }
            if (f.margin != null) pairAnnotations(first, f)
            val before = if (si == 0 && f.book.chapters[ci].summary.isBlank()) 2 else 3
            if (first < size) this[first] = this[first].copy(before = before, aliases = this[first].aliases + s.id)
        }
    }
    // The glossary at the back (TEXTBOOK.md §3.9): four lines under the last chapter, an entry a line apart.
    if (only == null || only == Int.MAX_VALUE - 1) f.glossary().forEachIndexed { k, item ->
        add(Row(item.id.ifBlank { "${BookFlow.GLOSSARY}/$k" }, Int.MAX_VALUE - 1, if (k == 0) 4 else 1, item, section = BookFlow.GLOSSARY))
    }
    if ((only == null || only == Int.MAX_VALUE) && f.book.sources.isNotEmpty()) add(Row(SOURCES, Int.MAX_VALUE, 4, null))
}

/** The original list stays composed underneath. Following a second reference keeps the first sheet's list too. */
@Composable
private fun PassagePreview(
    modifier: Modifier, width: Float, source: BookFlow, target: Row, fitted: FittedGuideDeck?, visit: GuideTrail.Visit,
    cards: (String) -> Card?, open: (String) -> Unit, notes: BookNotes, keep: (BookNotes) -> Boolean,
    aiName: String, nested: Boolean, back: () -> Unit, close: () -> Unit, follow: (String) -> Unit,
) {
    val lay = remember(width) { ReaderLayout(width) }
    val f = remember(source, lay) {
        BookFlow(source.faces, source.book, source.facts, source.kind, source.copies, source.marks, lay.grid,
            extra = source.extra, side = source.side, main = source.main, scroll = lay.scroll)
    }
    val entries = remember(f, target, fitted, cards, visit) {
        val chapter = rowsOf(f, f, fitted, cards, only = target.chapter)
        val at = chapter.rowOf(visit.id)
        val rest = chapter.drop(at.coerceAtLeast(0))
        when {
            target.chapter == Int.MAX_VALUE - 1 -> rest.take(1)
            target.section != null -> rest.takeWhile { it.section == target.section }
            else -> rest
        }
    }
    val title = f.book.chapters.getOrNull(target.chapter)?.title ?: if (target.id == SOURCES) "Sources" else "Glossary"
    val firstAction = remember { FocusRequester() }
    LaunchedEffect(visit) { firstAction.requestFocus() }
    val z = lay.scale
    Column(modifier.width(width.dp).fillMaxHeight().hold().clipToBounds()
        .semantics { paneTitle = "Preview · $title" }
        .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}) {
        Row(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Action("Close", close, Modifier.focusRequester(firstAction), caption = "Return to your place")
            if (nested) Action("Back", back, caption = "Previous preview")
            Label(title, Modifier.weight(1f).padding(horizontal = 8.dp), quiet = true)
            Action("Continue here", {
                val current = entries.getOrNull(visit.list.firstVisibleItemIndex)
                follow(current?.id ?: visit.id)
            }, goes = true)
        }
        key(visit) {
            LazyColumn(Modifier.fillMaxWidth().weight(1f), state = visit.list, horizontalAlignment = Alignment.CenterHorizontally) {
                itemsIndexed(entries, key = { _, row -> row.id }) { i, row ->
                    if (!hiddenFrame(row)) Box(Modifier.width((lay.words * z).dp)
                            .padding(top = if (i == 0) 24.dp else (lay.gap(row.before) * z).dp)) {
                        if (row.id == SOURCES) Pieces(sourcePieces(f, f.book), z, cards) {}
                        else ItemView(f, row, z, cards, open, notes, keep, aiName, false)
                    }
                }
                item { Box(Modifier.height(64.dp)) }
            }
        }
    }
}

/**
 * A margin note spans the neighbouring paragraphs as one unit, so its illustration does not
 * push the next paragraph down. Keep every original row for editing, notes and card links.
 * A sequence of callouts, a photograph or a wide diagram keeps its own place.
 */
private fun MutableList<Row>.pairAnnotations(first: Int, flow: BookFlow) {
    fun paragraph(i: Int): Boolean {
        val text = getOrNull(i)?.item?.block as? Block.Text ?: return false
        return text.imageAsset.isBlank() && this[i].item?.side == null && this[i].passages.isEmpty()
    }
    var i = first
    while (i < size) {
        val note = this[i].item?.block as? Block.Callout
        if (note == null || getOrNull(i - 1)?.item?.block is Block.Callout || getOrNull(i + 1)?.item?.block is Block.Callout) {
            i++
            continue
        }
        var start = i
        var end = i + 1
        while (start > first && paragraph(start - 1)) start--
        while (end < size && paragraph(end)) end++
        val aside = if (end - start > 1) flow.annotation(note) else null
        if (aside == null) {
            i++
            continue
        }
        val group = subList(start, end)
        val body = group.filter { it.item?.block is Block.Text }
        val lead = body.first()
        val merged = lead.copy(
            item = lead.item?.beside(aside), before = group.first().before, passages = body,
            aliases = group.flatMapTo(mutableSetOf()) { it.aliases + it.id },
        )
        group.clear()
        add(start, merged)
        i = start + 1
    }
}

private fun chapterId(f: BookFlow, tag: String): String = tag.removePrefix("chapter:").let { id -> f.book.chapters.firstOrNull { it.id == id }?.id ?: id }

private fun sourcePieces(f: BookFlow, book: GuideBook): List<BookFlow.Piece> =
    listOf(f.labelPiece("Sources")) + book.sources.map { f.wordsPiece(it) }

/** Pieces one under another at [z] dp a point; a card opens, a contents line goes to its chapter. */
@Composable
private fun Pieces(pieces: List<BookFlow.Piece>, z: Float, cards: (String) -> Card?, onTag: (String) -> Unit) {
    Column { pieces.forEach { p -> DrawingView(p.drawing, z, cards, onTag = onTag) } }
}

private val LocalGuideEdit = staticCompositionLocalOf<((GuideEdit) -> Unit)?> { null }
private val LocalGuideRevision = compositionLocalOf { 0 }

/** The illustration belongs to the same immutable pack as the cover. Missing art leaves the prose intact. */
@Composable
private fun TextPhoto(home: GuideHome, b: Block.Text, indent: Dp) {
    val name = b.imageName ?: return
    if (!home.enabled || home.artwork != "custom" || home.assetId.isBlank() || home.problem() != null) return
    key(home.assetId, name) {
        val image by produceState<ImageBitmap?>(null, LocalGuideRevision.current) {
            // Retry a missing pack after sync without decoding an unchanged image again on each save.
            if (value == null) value = withContext(Dispatchers.IO) {
                runCatching { GuideArtwork.store.illustration(home.assetId, name)?.let(::decodePicture) }.getOrNull()
            }
        }
        image?.let {
            Image(it, b.imageAlt.takeIf(String::isNotBlank), Modifier.padding(start = indent, bottom = 20.dp)
                .widthIn(max = 390.dp).fillMaxWidth().aspectRatio(it.width.toFloat() / it.height))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TextLinks(b: Block.Text, indent: Dp) {
    val links = remember(b.links) { b.links.filter { it.safe } }
    if (links.isNotEmpty()) {
        FlowRow(Modifier.padding(start = indent, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            links.forEach { link ->
                val mark = link.youtubeMark
                if (mark == null) {
                    Action(link.label, { Platform.browse(link.url) }, Modifier.flushStart(), goes = true, caption = link.url)
                } else {
                    Row(
                        Modifier.flushStart().heightIn(min = if (LocalTouchFirst.current) 48.dp else NuGrid.line)
                            .cursorPointer(caption = link.url, label = link.label, showsWords = true)
                            .muClickable(role = Role.Button) { Platform.browse(link.url) }.padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        // The mark shares the label's tap target and has no separate accessibility node.
                        GuideLinkMark(mark, Modifier.size(16.dp, 12.dp))
                        Words(link.label, Modifier.padding(start = 6.dp), maxLines = 1)
                        if (!link.label.endsWith("→")) Words(" →", Modifier.clearAndSetSemantics {}, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** Each painted row offers only its own passages, including a section named by its first lesson. */
private fun editChoices(book: GuideBook, row: Row): List<GuideEdit> = buildList {
    val chapter = book.chapters.getOrNull(row.chapter) ?: return@buildList
    if (GuideBook.isView(chapter)) return@buildList
    if (row.id == chapter.id) book.editAt(GuidePlace(chapter.id))?.let(::add)
    val block = row.item?.block
    for (section in chapter.sections) {
        val at = GuidePlace(chapter.id, section.id)
        if (section.id == row.id || section.id in row.aliases) book.editAt(at)?.let(::add)
        for (b in section.blocks) {
            val where = at.copy(block = b.id)
            if (b is Block.Note && b.id in row.aliases) book.editAt(where)?.let(::add)
            if (b !== block) continue
            if (b is Block.CardNotes) {
                val cards = row.pieces.flatMap { it.drawing.flat() }.filterIsInstance<Drawing.Artwork>()
                for (card in cards) book.editAt(where.copy(card = card.name))?.let(::add)
            } else if (row.part == 0) book.editAt(where)?.let(::add)
        }
    }
}

@Composable
private fun EditableItem(item: BookFlow.Item, choices: List<GuideEdit>, z: Float, cards: (String) -> Card?, edit: (GuideEdit) -> Unit) {
    val single = choices.singleOrNull()
    val area = if (single == null) Modifier else {
        val name = "Edit ${single.title.lowercase()}"
        Modifier.cursorPointer(caption = name, label = name).muClickable { edit(single) }
    }
    Column(area.fillMaxWidth()) {
        item.pieces.forEach { DrawingView(it.drawing, z, cards) }
        if (single != null) {
            Label("Edit ${single.title.lowercase()}", Modifier.padding(top = 8.dp), quiet = true)
        } else {
            choices.forEachIndexed { i, part ->
                val label = when {
                    part.place.card.isNotBlank() -> part.place.card
                    part.title == "Endnote" -> "endnote ${i + 1}"
                    else -> part.title.lowercase()
                }
                Action("Edit $label", { edit(part) }, Modifier.flushStart(), opens = true)
            }
        }
    }
}

/**
 * One item of a block, with what reading it asks: a line's steps show the board after them, a checklist ticks, a puzzle hand
 * keeps its answer back, odds switch between five cards and six; and the person's marks — Highlighted above, their note
 * under it, in words.
 */
@Composable
private fun ItemView(
    f: BookFlow, row: Row, z: Float, cards: (String) -> Card?, open: (String) -> Unit,
    notes: BookNotes, keep: (BookNotes) -> Boolean, aiName: String, olderDeck: Boolean,
    suggestions: SuggestionsState? = null, targets: Map<String, BookSuggestions.Target>? = null,
    inlinePhoto: Boolean = true,
) {
    val item = row.item ?: return
    val b = item.block
    val edit = LocalGuideEdit.current
    if (edit != null) {
        val choices = remember(f, row) { editChoices(f.book, row) }
        if (choices.isNotEmpty()) {
            EditableItem(item, choices, z, cards, edit)
            return
        }
    }
    val jump = LocalBookJump.current
    val openTag: (String) -> Unit = { tag ->
        when {
            tag.startsWith("card:") -> open(tag.substringAfter(':'))
            // A reference in the words ("Figure 4.2", a note's number) goes where it names (TEXTBOOK.md §3.9).
            tag.startsWith("link:") -> jump(tag.substringAfter(':'))
        }
    }
    val head = b != null && item.id == b.id
    val mark = if (head) notes.of(b!!.id) else null
    PassedOver { passed ->
        if (mark?.highlight == true) DrawingView(remember(f) { f.labelPiece("Highlighted") }.drawing, z, cards)
        if (inlinePhoto && head && b is Block.Text && b.imageAsset.isNotBlank()) TextPhoto(f.book.home, b, (f.bodyX * z).dp)
        when {
            row.fitted != null -> FittedDeckView(row.fitted, cards, openTag, overview = b is Block.Cells && b.overview)
            b is Block.Checklist -> {
                val ticks = notes.of(b.id)?.ticks.orEmpty().toSet()
                val d = remember(f, b, ticks) { f.checklist(b, ticks).pieces.first().drawing }
                DrawingView(d, z, cards, onTag = { tag ->
                    val i = tag.takeIf { it.startsWith("check:") }?.substringAfter(':')?.toIntOrNull()
                    if (i != null) keep(notes.tick(b.id, i, i !in ticks, System.currentTimeMillis())) else openTag(tag)
                })
            }
            // What a reader can now do (TEXTBOOK.md §3.9), ticked as the checklist is: the person's marks, by block id.
            b is Block.Objectives -> {
                val ticks = notes.of(b.id)?.ticks.orEmpty().toSet()
                val d = remember(f, b, ticks) { f.objectives(b, ticks).pieces.first().drawing }
                DrawingView(d, z, cards, onTag = { tag ->
                    val i = tag.takeIf { it.startsWith("check:") }?.substringAfter(':')?.toIntOrNull()
                    if (i != null) keep(notes.tick(b.id, i, i !in ticks, System.currentTimeMillis())) else openTag(tag)
                })
            }
            b is Block.Hands && b.hands.isNotEmpty() -> {
                val hand = b.hands.getOrNull(row.part)
                if (hand != null) PuzzleHand(f, b, row.part, hand, z, cards, openTag, notes, keep) else Pieces(item.pieces, z, cards, openTag)
            }
            b is Block.Odds -> OddsView(f, b, z, cards, openTag)
            b is Block.Stepper -> StepperView(f, b, item, z, cards, openTag)
            b is Block.Line && f.hasBoard(b) && item.id == "${b.id}/board" -> LineBoard(f, b, z, cards, open)
            b is Block.Line -> Pieces(item.pieces, z, cards) { tag ->
                when (tag.substringBefore(':')) {
                    "step" -> tag.substringAfter(':').toIntOrNull()?.let { LineSteps.steps[b.id] = it }
                    else -> openTag(tag)
                }
            }
            else -> Pieces(item.pieces, z, cards, openTag)
        }
        if (head && b is Block.Text && b.links.isNotEmpty()) TextLinks(b, (f.bodyX * z).dp)
        if (head && olderDeck) TypedOnOlderDeck(f, b!!, aiName, z, cards)
        val target = if (head) targets?.get(b!!.id) else null
        when {
            // While suggesting, a block's suggestions stand where the person's marks would (under it; the margin on the wide desk).
            head && suggestions != null && target != null -> BlockSuggestions(suggestions, target, b!!, f.bodyX * z)
            head && targets == null || head && suggestions == null -> Marked(f, b!!.id, mark, z, cards, notes, passed, keep)
        }
    }
}

/** A block and the line its marks stand on: their words come out as the pointer passes any of it, not that line alone. */
@Composable
internal fun PassedOver(content: @Composable ColumnScope.(passed: Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    val passed by source.collectIsHotAsState()
    Column(Modifier.hoverable(source)) { content(passed) }
}

/** Where a reference in the book's words goes: the reader's jump to a row by its id, from any item. */
private val LocalBookJump = staticCompositionLocalOf<(String) -> Unit> { {} }

/** The least room the page has with a running head over it, or a strip over it. */
private val HEAD_ROOM = 240.dp

/** A note begun on a block and neither kept nor cancelled: its words so far, and what the note said when it was begun. */
internal data class NoteDraft(val text: String, val base: String)

/**
 * The notes begun in one deck's guide, by block. They are the app's and not the row's, whose own state goes as it scrolls out of
 * sight and as the reader closes: a note half written is there again until its own words end it.
 */
internal class NoteDrafts {
    val begun = mutableStateMapOf<String, NoteDraft>()
}

internal val LocalNoteDrafts = staticCompositionLocalOf { NoteDrafts() }

/** Which frame each stepper shows, by the stepper's id (TEXTBOOK.md §3.6): one at a time, Back a step and Next step under it. */
private object StepperFrames {
    val at = mutableStateMapOf<String, Int>()
}

/** The stepper and frame (from 0) a row draws, or null when it draws something else. */
private fun frameOf(item: BookFlow.Item?): Pair<Block.Stepper, Int>? {
    val b = item?.block as? Block.Stepper ?: return null
    val k = if (item.id == b.id) 0 else item.id.substringAfter("${b.id}/frame/", "").toIntOrNull()?.minus(1) ?: return null
    return b to k
}

/** Whether [row] is a stepper's frame other than the one it shows now. */
private fun hiddenFrame(row: Row): Boolean = frameOf(row.item)?.let { (b, k) -> k != (StepperFrames.at[b.id] ?: 0) } == true

/** A stepper's frame, the one shown: its pieces, then Back a step and Next step in the guide's words. */
@Composable
private fun StepperView(f: BookFlow, b: Block.Stepper, item: BookFlow.Item, z: Float, cards: (String) -> Card?, openTag: (String) -> Unit) {
    val (_, k) = frameOf(item) ?: return
    val of = remember(f, b) { f.stepperFrames(b).size }
    Column {
        Pieces(item.pieces, z, cards, openTag)
        if (of > 1) {
            Row(Modifier.padding(start = (f.bodyX * z).dp, top = (BookGrid.LINE * z).dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Word("Back a step", enabled = k > 0) { StepperFrames.at[b.id] = k - 1 }
                Word("Next step", enabled = k < of - 1) { StepperFrames.at[b.id] = k + 1 }
            }
        }
    }
}

/** Which step each line's board shows, by the line's id: a step tapped above it moves the board. */
private object LineSteps {
    val steps = mutableStateMapOf<String, Int>()
}

/** A line's board after the step chosen (the last by default), its cards sliding from where the last board had them. */
@Composable
private fun LineBoard(f: BookFlow, b: Block.Line, z: Float, cards: (String) -> Card?, open: (String) -> Unit) {
    val last = b.line.steps.lastIndex
    val step = (LineSteps.steps[b.id] ?: last).coerceIn(0, last)
    val d = remember(f, b, step) { f.lineBoard(b, step).pieces.first().drawing }
    val t = remember { Animatable(1f) }
    var from by remember { mutableStateOf<Map<String, androidx.compose.ui.geometry.Rect>?>(null) }
    var was by remember { mutableStateOf(d) }
    LaunchedEffect(d) {
        if (d == was) return@LaunchedEffect
        from = cardPlaces(was)
        was = d
        t.snapTo(0f)
        // Cards may move (kai): a play takes a little longer than the chrome's slowest, so the eye can follow it.
        t.animateTo(1f, tween(NuMotion.SLOW + NuMotion.BASE, easing = NuMotion.ease))
    }
    Column {
        DrawingView(d, z, cards, onTag = { tag -> if (tag.startsWith("card:")) open(tag.substringAfter(':')) }, from = from, t = { t.value })
        if (last > 0) {
            Row(Modifier.padding(start = (f.bodyX * z).dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Word("Back a step", enabled = step > 0) { LineSteps.steps[b.id] = step - 1 }
                Word("Next step", enabled = step < last) { LineSteps.steps[b.id] = step + 1 }
            }
        }
    }
}

/** A control in the guide's words (§9): 12 Medium (the kit's Label, the guide's own cut), ink, no box; quiet when it cannot be used. */
@Composable
internal fun Word(text: String, enabled: Boolean = true, onClick: () -> Unit) {
    Box(
        Modifier.heightIn(min = BookGrid.LINE.dp).then(if (enabled) Modifier.cursorPointer(caption = text).muClickable(onClick = onClick) else Modifier),
        contentAlignment = Alignment.CenterStart,
    ) {
        Label(text, quiet = !enabled)
    }
}

/**
 * A hand written out as a puzzle: its cards and the question first; its verdict and answer once asked for, and then the
 * person's own grade — had it, or missed it — kept in their marks, so Ai can see which hands to teach again.
 */
@Composable
private fun PuzzleHand(
    f: BookFlow, b: Block.Hands, i: Int, hand: Block.Hands.Hand, z: Float, cards: (String) -> Card?, onTag: (String) -> Unit,
    notes: BookNotes, keep: (BookNotes) -> Boolean,
) {
    val graded = notes.of(b.id)?.graded(i)
    val asks = hand.verdict.isNotBlank() || hand.answer.isNotBlank()
    var shown by remember(hand) { mutableStateOf(graded != null) }
    val answer = shown || !asks
    val d = remember(f, hand, answer) { f.puzzle(hand, answer).drawing }
    val grade: (Boolean?) -> Unit = { got -> keep(notes.grade(b.id, i, got, System.currentTimeMillis())) }
    Column {
        DrawingView(d, z, cards, onTag = onTag)
        if (asks) {
            Row(Modifier.padding(start = (f.bodyX * z).dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                when {
                    !shown -> Word("Show the answer") { shown = true }
                    graded == null -> {
                        Word("I had it") { grade(true) }
                        Word("I missed it") { grade(false) }
                    }
                    else -> {
                        Word(if (graded) "You had it" else "You missed it", enabled = false) {}
                        Word("Try again") { grade(null); shown = false }
                    }
                }
            }
        }
    }
}

/** The odds for five cards or six: the same rows worked out again by the app for either hand. */
@Composable
private fun OddsView(f: BookFlow, b: Block.Odds, z: Float, cards: (String) -> Card?, onTag: (String) -> Unit) {
    var hand by remember(b.id, b.hand) { mutableIntStateOf(b.hand) }
    val d = remember(f, b, hand) { f.block(b.copy(hand = hand)).first().pieces.first().drawing }
    Column {
        DrawingView(d, z, cards, onTag = onTag)
        if (b.hand == 5 || b.hand == 6) {
            Row(Modifier.padding(start = (f.bodyX * z).dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Word("Five cards", enabled = hand != 5) { hand = 5 }
                Word("Six cards", enabled = hand != 6) { hand = 6 }
            }
        }
    }
}

/**
 * The person's marks on a block (H.6), in words (§5): their note as "Your note" over it; Highlight and Note under a block as
 * the pointer passes it, always on a touch screen, and always once the block is marked.
 */
@Composable
internal fun Marked(f: BookFlow, block: String, mark: BookNotes.Mark?, z: Float, cards: (String) -> Card?, notes: BookNotes, hot: Boolean, keep: (BookNotes) -> Boolean) {
    val touch = LocalTouchFirst.current
    val drafts = LocalNoteDrafts.current.begun
    val note = mark?.note.orEmpty()
    // Opened, and nothing written in it yet: what the note said then.
    var opened by remember(block) { mutableStateOf<String?>(null) }
    val written = drafts[block]
    val editing = opened != null || written != null
    val draft = written?.text ?: opened.orEmpty()
    val base = written?.base ?: opened.orEmpty()
    val write = { words: String, from: String ->
        opened = from
        if (words == from) drafts.remove(block) else drafts[block] = NoteDraft(words, from)
    }
    val end = {
        drafts.remove(block)
        opened = null
    }
    val highlighted = mark?.highlight == true
    Column(Modifier.fillMaxWidth()) {
        if (editing) {
            Column(Modifier.fillMaxWidth().padding(start = (f.bodyX * z).dp, top = BookGrid.LINE.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Field(draft, { write(it.take(BookNotes.NOTE_MAX), base) }, Modifier.fillMaxWidth(), placeholder = "What to remember here", imeAction = androidx.compose.ui.text.input.ImeAction.Default)
                if (note != base) {
                    Words("Your note changed elsewhere. The saved text is below.", medium = true)
                    Words(note.ifBlank { "Note removed" })
                }
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    if (note != base) {
                        Word("Use saved") { write(note, note) }
                        Word("Keep draft") { write(draft, note) }
                    } else {
                        Word("Keep") { if (keep(notes.note(block, draft, System.currentTimeMillis()))) end() }
                        if (note.isNotBlank()) Word("Remove") { if (keep(notes.note(block, "", System.currentTimeMillis()))) end() }
                    }
                    Word("Cancel") { end() }
                }
            }
        } else if (note.isNotBlank()) {
            Box(Modifier.padding(top = BookGrid.LINE.dp)) {
                Pieces(remember(f, note) { listOf(f.labelPiece("Your note"), f.wordsPiece(note, body = true)) }, z, cards) {}
            }
        }
        Box(Modifier.heightIn(min = BookGrid.LINE.dp)) {
            if (hot || touch || mark != null) {
                Row(Modifier.padding(start = (f.bodyX * z).dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Word(if (highlighted) "Unhighlight" else "Highlight") { keep(notes.highlight(block, !highlighted, System.currentTimeMillis())) }
                    if (!editing) Word(if (note.isBlank()) "Note" else "Edit note") { opened = note }
                }
            }
        }
    }
}

/** Under a block of a chapter written on an older deck: the numbers Ai typed into it, said to be that deck's. */
@Composable
private fun TypedOnOlderDeck(f: BookFlow, block: Block, name: String, z: Float, cards: (String) -> Card?) {
    val typed = remember(block) { BookFreshness.typedNumbers(block) }
    if (typed.isEmpty()) return
    val words = "${typed.joinToString(", ")}, as $name typed ${if (typed.size == 1) "it" else "them"}, not worked out again."
    Box(Modifier.padding(top = BookGrid.LINE.dp)) { Pieces(remember(f, words) { listOf(f.labelPiece("From an older deck"), f.wordsPiece(words)) }, z, cards) {} }
}

/** Marks on parts a rewrite took out (H.6): the person's notes are never dropped by a rewrite; they go when the person says. */
@Composable
private fun Orphans(marks: List<BookNotes.Mark>, remove: (String) -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("Your notes on parts rewritten")
        Words("The guide was rewritten and these parts are gone. Your notes stay until you remove them.")
        marks.forEach { m ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Words(m.note.ifBlank { "A highlight" }, Modifier.weight(1f))
                Word("Remove") { remove(m.block) }
            }
        }
    }
}

/** Whether the PDF and the HTML carry the person's own highlights and notes. The other files never do. */
@Composable
internal fun ExportMarks(on: Boolean, set: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Words("Include my highlights and notes", Modifier.weight(1f))
        Toggle(on, set, name = "Include my highlights and notes")
    }
}

@Composable
private fun Exports(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?, marks: Boolean, scope: kotlinx.coroutines.CoroutineScope) {
    var making by remember { mutableStateOf<String?>(null) }
    @Composable
    fun file(label: String, caption: String, write: suspend () -> Unit) {
        Action(if (making == label) "$label…" else label, {
            if (making == null) {
                making = label
                scope.launch {
                    try { write() } finally { making = null }
                }
            }
        }, enabled = making == null, reason = making?.let { "Preparing $it" }, caption = caption)
    }
    file("PDF", "Printable guide") { AiDocs.deliverBook(h, deckId, book, deck, marks) }
    file("Slide PDF", "Fixed pages. For an editable presentation, choose Make a deck profile.") {
        AiDocs.deliverBookSlides(h, deckId, book, deck)
    }
    file("HTML", "Interactive guide for offline reading") { AiDocs.deliverBookHtml(h, deckId, book, deck, marks) }
    file("JSON", "Guide data") { AiDocs.deliverBookJson(h, book) }
}

@Composable
private fun GuideSync(h: NeueHolders, deckId: String, reviewCopies: () -> Unit, modifier: Modifier = Modifier) {
    val sync = h.sync
    val status = sync.guideStatus(deckId)
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val compact = maxWidth < 264.dp
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (compact) {
                Words(status, quiet = true)
                if (sync.on) Action("Sync now", { sync.syncNow() }, Modifier.flushStart(), enabled = !sync.running, reason = "Sync in progress")
            } else {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words(status, Modifier.weight(1f), quiet = true)
                    if (sync.on) Action("Sync now", { sync.syncNow() }, enabled = !sync.running, reason = "Sync in progress")
                }
            }
            if (sync.guideRecoveries(deckId).isNotEmpty()) Action("Review copies", reviewCopies, Modifier.flushStart(), opens = true)
        }
    }
}

@Composable
private fun Empty(h: NeueHolders, deckId: String, onBuilder: Boolean, reviewCopies: () -> Unit, write: () -> Unit) {
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 480.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Label("Player's guide", quiet = true)
            Title("No guide yet")
            GuideSync(h, deckId, reviewCopies)
            OtherDeckGuides(h, deckId)
            Words(
                "${h.ai.name} writes a book about this deck for you to read: what to remember, every line with the board after each play, " +
                    "where it breaks, each matchup and hands to solve — a chapter at a time, from what it knows of the deck.",
            )
            Action(
                "Write the player's guide", write, Modifier.flushStart(), primary = true, goes = true,
                enabled = onBuilder && h.ai.configured,
                reason = if (!onBuilder) "Open the deck in the builder first" else "Set up ${h.ai.name} first",
            )
        }
    }
}

package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.border
import androidx.compose.foundation.hoverable
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.askTune
import com.kaiharimoto.neue.ai.writing
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookArt
import com.kaiharimoto.mastertool.core.ai.report.book.BookFreshness
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookMargin
import com.kaiharimoto.mastertool.core.ai.report.book.BookMark
import com.kaiharimoto.mastertool.core.ai.report.book.BookMarks
import com.kaiharimoto.mastertool.core.ai.report.book.FirstMention
import com.kaiharimoto.mastertool.core.ai.text.Inline
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.platform.LocalDensity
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
import com.kaiharimoto.mastertool.core.ai.report.book.CHECK_BOX
import com.kaiharimoto.mastertool.core.ai.report.book.checkBoxTop
import com.kaiharimoto.mastertool.core.ai.report.book.BookPdf
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.LocalCardLink
import com.kaiharimoto.neue.ai.styled
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.HRule
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.IconButton
import com.kaiharimoto.neue.kit.Icons
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.MicroLink
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.kit.VRule
import com.kaiharimoto.neue.kit.collectIsHotAsState
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuMotion
import com.kaiharimoto.neue.theme.MuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The reader's guide, read in the app (1.0.67, kai: "In the full app ready, it's interactable/animated
 * would be really ambitious but also really good"). The book over the whole window: its cover with
 * the contents, a chapter's opening, each section with its kicker and headline, then its blocks —
 * words set by the app, pictures painted from the drawings the PDF is made of.
 *
 * The contents stand beside the page on a wide window and slide in on a narrow one; the place is
 * kept per deck while the app runs. A card anywhere opens large; a line's steps show the board after
 * each play, the cards sliding from zone to zone; checklists tick. PDF and JSON from the bar.
 *
 * [margin] is B's margin (`docs/guide/FORMAT.md` §5 step 5): each block's number, state and steer marks, filled by the Heavy
 * Swarm. Empty until its feed exists, and the reader draws nothing of it until then.
 */
@Composable
fun BookReader(h: NeueHolders, deckId: String, modifier: Modifier = Modifier, @Suppress("UNUSED_PARAMETER") margin: BookMargin = BookMargin.None) {
    val ai = h.ai
    val c = Mu.colors
    val phone = LocalPhone.current
    val scope = rememberCoroutineScope()
    val version = ai.bookVersion
    val book = remember(deckId, version) { ai.files.read(GuideBook.path(deckId)).let(GuideBook::read)?.withIds() }
    val fonts by produceState<Faces?>(null) { value = Faces.of(AiDocs.fonts()) }
    val onBuilder = h.builder.deckId == deckId
    // The deck as it is now: the builder's while it is open there, else the saved one (1.0.99).
    val saved by produceState<Deck?>(null, deckId, onBuilder) {
        value = if (onBuilder) null else withContext(Dispatchers.IO) { runCatching { h.deps.deckRepository.byId(deckId)?.entry?.deck }.getOrNull() }
    }
    val current = if (onBuilder) h.builder.deck else saved
    // The numbers the pictures draw are worked out from that deck, never the one the book was written on.
    val deck = remember(current, h.builder.index) { current?.main?.mapNotNull { h.builder.index.byId(it)?.name }?.takeIf { it.isNotEmpty() } }
    val cards: (String) -> Card? = remember(h.builder.index) { { name -> h.builder.index.byName(name) } }
    // Who the names in the words are (2026-12, `docs/guide/FORMAT.md` §3): a card the pool knows, a deck of the library by
    // its cover, else a term of the glossary — each a mark before its name.
    val covers by produceState(emptyMap<String, String>(), deckId) {
        value = withContext(Dispatchers.IO) { AiDocs.deckCovers(h) }
    }
    val marks = remember(cards, covers) { BookMarks(card = { n -> cards(n)?.name }, deck = { n -> covers[n.lowercase()] }) }
    val art = remember(fonts, book, deck, marks) {
        val f = fonts
        if (f != null && book != null) BookArt.of(f, book, deck, AiDocs.kind(h), marks) else null
    }
    val open: (String) -> Unit = { name -> cards(name)?.let { h.neue.viewing = Viewing(it, null, 0) } }
    val write = {
        h.neue.reading = null
        ai.setOpen(true)
        ai.askTune(AiSession.MODE_WRITE)
    }
    // Out of date when the deck has changed since a chapter was written, or Ai's notes on it (BookFreshness).
    val print = remember(current) { current?.let { Ledger.fingerprint(it, h.builder.index::byId) } }
    val fresh = remember(book, version, print) {
        val notes = ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckId)).orEmpty()
        val also = current?.let { setOf(Ledger.fingerprintV1(it)) }.orEmpty()
        book?.let { BookFreshness.of(it, print, notes.takeIf { n -> n.isNotBlank() }?.let(ReaderGuide::hashOf), also) }
    }
    // The person's own marks (H.6): a block highlighted, a note under it, kept beside the book by the block's id.
    var notes by remember(deckId) { mutableStateOf(BookNotes.read(ai.files.read(BookNotes.path(deckId)))) }
    val keep: (BookNotes) -> Unit = { n ->
        notes = n
        ai.files.write(BookNotes.path(deckId), BookNotes.write(n))
    }
    val stale = fresh?.stale == true
    val staleWords = remember(book, fresh, ai.name) { if (book != null && fresh != null) BookFreshness.words(book, fresh, ai.name) else emptyList() }
    val older = remember(book, fresh) { book?.chapters?.mapIndexedNotNull { i, ch -> i.takeIf { ch.id in fresh?.olderDeck.orEmpty() } }.orEmpty().toSet() }

    BoxWithConstraints(
        modifier
            .background(c.paper)
            // The page under it hears nothing while it is up.
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
            // a note's field, and its Keep and Cancel, stay over the soft keyboard (the red team, 2026-10)
            .imePadding(),
    ) {
        val wide = maxWidth >= 1000.dp
        var contents by remember { mutableStateOf(wide) }
        val orphans = remember(book, notes) { book?.let { notes.orphans(it) }.orEmpty() }
        val items = remember(book, orphans.isNotEmpty()) { book?.let(::itemsOf).orEmpty().let { if (orphans.isNotEmpty()) it + Item.Orphans else it } }
        val list = rememberLazyListState(initialFirstVisibleItemIndex = (ai.bookPlaces[deckId] ?: 0).coerceAtMost((items.size - 1).coerceAtLeast(0)))
        DisposableEffect(deckId) { onDispose { ai.bookPlaces[deckId] = list.firstVisibleItemIndex } }
        val chapter by remember(items) { derivedStateOf { items.getOrNull(list.firstVisibleItemIndex)?.chapter ?: -1 } }
        val jump: (String) -> Unit = { id ->
            val at = items.indexOfFirst { it.id == id }
            if (at >= 0) scope.launch { list.scrollToItem(at) }
            if (!wide) contents = false
        }

        Column(Modifier.fillMaxSize()) {
            Row(
                Modifier.fillMaxWidth().height(48.dp).padding(start = 8.dp, end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                IconButton(Icons.X, { h.neue.reading = null }, label = "Close")
                if (book != null) IconButton(Icons.PanelLeft, { contents = !contents }, toggled = contents, label = "Contents")
                Column(Modifier.weight(1f)) {
                    Micro(if (ai.writing && onBuilder) "${ai.name} is writing" else "Reader's guide", color = c.ink45)
                    MuText(book?.title ?: h.builder.deckName, style = MuType.row(LocalMuFonts.current).copy(fontWeight = FontWeight.Medium), color = c.ink, maxLines = 1)
                }
                if (book != null && book.chapters.isNotEmpty()) {
                    Figures("${two(chapter + 1)}/${two(book.chapters.size)}".takeIf { chapter >= 0 } ?: "––/${two(book.chapters.size)}", color = c.ink45)
                }
                if (book != null && !phone) Exports(h, deckId, book, deck)
                // With nothing written the page's own button says it; the bar's would repeat it.
                if (!phone && !ai.writing && book != null && book.chapters.isNotEmpty()) {
                    MuButton(
                        if (book.isEmpty) "Write it" else "Update",
                        write,
                        variant = BtnVariant.SECONDARY,
                        size = BtnSize.SM,
                        enabled = onBuilder && ai.configured,
                        reason = if (!onBuilder) "Open the deck in the builder first" else "Set up ${ai.name} first",
                    )
                }
            }
            HRule(color = c.ink)
            if (stale && !ai.writing) {
                Row(
                    Modifier.fillMaxWidth().background(c.ink06).padding(horizontal = 16.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        staleWords.forEach { Small(it, color = c.ink) }
                    }
                    if (onBuilder) MuButton("Update it", write, variant = BtnVariant.GHOST, size = BtnSize.SM)
                }
            }
            if (book == null || book.chapters.isEmpty()) {
                Empty(h, onBuilder, write)
                return@Column
            }
            Row(Modifier.weight(1f).fillMaxWidth()) {
                if (contents && wide) {
                    Box(Modifier.width(300.dp).fillMaxHeight()) {
                        CompositionLocalProvider(LocalBookMarks provides marks, LocalBookCards provides cards) { Contents(book, chapter, jump, Modifier.fillMaxSize(), older) }
                    }
                    VRule(color = c.ink12)
                }
                BoxWithConstraints(Modifier.weight(1f).fillMaxHeight()) {
                    // The grid (2026-12, `docs/guide/FORMAT.md`): the phone's column is the window less its margins; at a
                    // desk the reading column is six of twelve columns. A point is a dp, and the pictures are laid out at the
                    // column's width — never drawn for another and zoomed to fit.
                    val grid = if (phone) BookGrid.PHONE else BookGrid.DESK
                    val column = minOf(maxWidth - grid.margin.dp * 2, if (phone) maxWidth else BookGrid.DESK.span(6).dp)
                    val z = 1f
                    val width = column.value
                    CompositionLocalProvider(LocalCardLink provides open, LocalBookMarks provides marks, LocalBookCards provides cards) {
                        LazyColumn(Modifier.fillMaxSize(), state = list, horizontalAlignment = Alignment.CenterHorizontally) {
                            itemsIndexed(items, key = { _, it -> it.id }) { _, item ->
                                Box(Modifier.width(column)) {
                                    when (item) {
                                        is Item.Cover -> Cover(book, column, jump, cards)
                                        is Item.Opener -> Opener(book, item.chapter, jump, onBuilder, ai.name, write, olderDeck = item.chapter in older)
                                        is Item.Head -> Head(book, item.chapter, item.section)
                                        is Item.Piece -> if (art != null) {
                                            val block = item.block.id
                                            Marked(
                                                notes.of(block),
                                                onHighlight = { on -> keep(notes.highlight(block, on, System.currentTimeMillis())) },
                                                onNote = { text -> keep(notes.note(block, text, System.currentTimeMillis())) },
                                            ) {
                                                Column {
                                                    Piece(art, item.block, z, width, cards, open, notes, keep, item.head)
                                                    if (item.chapter in older) TypedOnOlderDeck(item.block, ai.name)
                                                }
                                            }
                                        }
                                        is Item.Sources -> Sources(book)
                                        is Item.Orphans -> Orphans(orphans) { gone -> keep(notes.remove(gone)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // A narrow window's contents: a drawer over the page, from the left.
        if (book != null && contents && !wide) {
            Box(Modifier.fillMaxSize().padding(top = 49.dp).background(c.ink.copy(alpha = 0.12f)).muClickable { contents = false })
            Column(Modifier.padding(top = 49.dp).width(minOf(maxWidth - 48.dp, 340.dp)).fillMaxHeight().background(c.paper)) {
                CompositionLocalProvider(LocalBookMarks provides marks, LocalBookCards provides cards) { Contents(book, chapter, jump, Modifier.weight(1f), older) }
                HRule()
                Row(Modifier.fillMaxWidth().padding(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Exports(h, deckId, book, deck)
                    if (!ai.writing) MuButton("Update", write, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = onBuilder && ai.configured, reason = "Open the deck in the builder first")
                }
            }
            Box(Modifier.padding(top = 48.dp).fillMaxWidth().height(1.dp).background(c.ink))
        }
    }
}

private fun two(n: Int) = n.toString().padStart(2, '0')

/** The book as the rows of a list: the cover, each chapter's opening, each section's head, each block. */
private sealed interface Item {
    val id: String
    val chapter: Int

    data object Cover : Item {
        override val id = "cover"
        override val chapter = -1
    }

    data class Opener(override val chapter: Int, override val id: String) : Item
    data class Head(override val chapter: Int, val section: Int, override val id: String) : Item
    data class Piece(override val chapter: Int, val block: Block, override val id: String, val head: String = "") : Item
    data object Sources : Item {
        override val id = "sources"
        override val chapter = Int.MAX_VALUE
    }

    /** The person's marks on blocks a rewrite took out (H.6): kept until they remove them. */
    data object Orphans : Item {
        override val id = "orphans"
        override val chapter = Int.MAX_VALUE
    }
}

/**
 * A block with the person's marks (H.6): highlighted, an ink bar in the margin beside it; a note, a box under it in their
 * words. Highlight and Note show under a block as the pointer passes it, always on a touch screen, and always once the
 * block is marked.
 */
@Composable
private fun Marked(mark: BookNotes.Mark?, onHighlight: (Boolean) -> Unit, onNote: (String) -> Unit, content: @Composable () -> Unit) {
    val c = Mu.colors
    val source = remember { MutableInteractionSource() }
    val hot by source.collectIsHotAsState()
    val touch = LocalTouchFirst.current
    var editing by remember { mutableStateOf(false) }
    var draft by remember(mark?.note) { mutableStateOf(mark?.note.orEmpty()) }
    val highlighted = mark?.highlight == true
    val ink = c.ink
    Column(
        Modifier.fillMaxWidth().hoverable(source).drawBehind {
            if (highlighted) drawRect(ink, Offset(-12.dp.toPx(), 8.dp.toPx()), Size(3.dp.toPx(), (size.height - 16.dp.toPx()).coerceAtLeast(0f)))
        },
    ) {
        content()
        val note = mark?.note.orEmpty()
        if (editing) {
            Column(Modifier.fillMaxWidth().border(1.dp, c.ink).padding(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Micro("Your note", color = c.ink45)
                MuInput(draft, { draft = it.take(BookNotes.NOTE_MAX) }, Modifier.fillMaxWidth(), placeholder = "What to remember here", imeAction = androidx.compose.ui.text.input.ImeAction.Default)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MuButton("Keep", { onNote(draft); editing = false }, variant = BtnVariant.PRIMARY, size = BtnSize.SM)
                    if (note.isNotBlank()) MuButton("Remove", { onNote(""); editing = false }, variant = BtnVariant.GHOST, size = BtnSize.SM)
                    MuButton("Cancel", { draft = note; editing = false }, variant = BtnVariant.GHOST, size = BtnSize.SM)
                }
            }
        } else if (note.isNotBlank()) {
            Column(Modifier.fillMaxWidth().border(1.dp, c.ink).padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Micro("Your note", color = c.ink45)
                Small(note, color = c.ink)
            }
        }
        if (hot || touch || mark != null || editing) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                MicroLink(if (highlighted) "Unhighlight" else "Highlight", { onHighlight(!highlighted) })
                if (!editing) MicroLink(if (note.isBlank()) "Note" else "Edit note", { editing = true })
            }
        }
    }
}

/** Marks on parts a rewrite took out (H.6): the person's notes are never dropped by a rewrite; they go when the person says. */
@Composable
private fun Orphans(marks: List<BookNotes.Mark>, remove: (String) -> Unit) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth().padding(vertical = 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        HRule()
        Micro("Your notes on parts rewritten", color = c.ink45)
        Help("The guide was rewritten and these parts are gone. Your notes stay until you remove them.", color = c.ink45)
        marks.forEach { m ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Small(m.note.ifBlank { "A highlight" }, Modifier.weight(1f), color = c.ink)
                MicroLink("Remove", { remove(m.block) })
            }
        }
    }
}

private fun itemsOf(book: GuideBook): List<Item> = buildList {
    add(Item.Cover)
    book.chapters.forEachIndexed { ci, ch ->
        add(Item.Opener(ci, ch.id))
        ch.sections.forEachIndexed { si, s ->
            add(Item.Head(ci, si, s.id))
            s.blocks.forEachIndexed { bi, b -> add(Item.Piece(ci, b, b.id.ifBlank { "${s.id}/${bi + 1}" }, s.title)) }
        }
    }
    if (book.sources.isNotEmpty()) add(Item.Sources)
}

@Composable
private fun Exports(h: NeueHolders, deckId: String, book: GuideBook, deck: List<String>?) {
    val scope = rememberCoroutineScope()
    var making by remember { mutableStateOf(false) }
    MuButton(if (making) "Making…" else "PDF", {
        making = true
        scope.launch {
            try {
                AiDocs.deliverBook(h, deckId, book, deck)
            } finally {
                making = false
            }
        }
    }, variant = BtnVariant.GHOST, size = BtnSize.SM, icon = Icons.Export, enabled = !making, reason = "The PDF is being made")
    // The slides (2026-12): kept chapters on 16 : 9 pages, to present from a desk.
    MuButton("Slides", {
        making = true
        scope.launch {
            try {
                AiDocs.deliverBookSlides(h, deckId, book, deck)
            } finally {
                making = false
            }
        }
    }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !making, reason = "A file is being made")
    MuButton("HTML", {
        making = true
        scope.launch {
            try {
                AiDocs.deliverBookHtml(h, deckId, book, deck)
            } finally {
                making = false
            }
        }
    }, variant = BtnVariant.GHOST, size = BtnSize.SM, enabled = !making, reason = "A file is being made")
    MuButton("JSON", { scope.launch { AiDocs.deliverBookJson(h, book) } }, variant = BtnVariant.GHOST, size = BtnSize.SM)
}

@Composable
private fun Empty(h: NeueHolders, onBuilder: Boolean, write: () -> Unit) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 480.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Micro("Reader's guide", color = c.ink45)
            MuText("No guide yet", style = MuType.h1(f).copy(fontWeight = FontWeight.Bold), color = c.ink)
            Small(
                "${h.ai.name} writes a book about this deck for you to read: what to remember, every line with the board after each play, " +
                    "where it breaks, each matchup and hands to solve — a chapter at a time, from what it knows of the deck.",
                color = c.ink70,
            )
            MuButton(
                "Write the reader's guide", write, variant = BtnVariant.PRIMARY, arrow = true,
                enabled = onBuilder && h.ai.configured,
                reason = if (!onBuilder) "Open the deck in the builder first" else "Set up ${h.ai.name} first",
            )
        }
    }
}

/** Every chapter numbered and its sections under it; the chapter being read marked with a bar. */
@Composable
private fun Contents(book: GuideBook, at: Int, jump: (String) -> Unit, modifier: Modifier = Modifier, older: Set<Int> = emptySet()) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    Column(modifier.verticalScroll(rememberScrollState()).padding(vertical = 16.dp)) {
        Micro("Contents", Modifier.padding(horizontal = 20.dp), color = c.ink45)
        Box(Modifier.height(10.dp))
        book.chapters.forEachIndexed { ci, ch ->
            val here = ci == at
            Row(
                Modifier
                    .fillMaxWidth()
                    .cursorPointer(caption = "Go")
                    .muClickable { jump(ch.id) }
                    .padding(horizontal = 20.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(Modifier.width(2.dp).height(18.dp).background(if (here) c.ink else c.paper))
                Figures(two(ci + 1), color = if (here) c.ink else c.ink45)
                MuText(
                    ch.title,
                    Modifier.weight(1f),
                    style = MuType.row(f).copy(fontWeight = if (here) FontWeight.Bold else FontWeight.Medium),
                    color = if (ch.written) c.ink else c.ink45,
                )
                if (!ch.written) Figures("planned", color = c.ink45)
                if (ci in older) Figures("older deck", color = c.ink)
            }
            if (here) {
                ch.sections.forEachIndexed { si, s ->
                    Row(
                        Modifier.fillMaxWidth().cursorPointer(caption = "Go").muClickable { jump(s.id) }.padding(start = 64.dp, end = 20.dp, top = 3.dp, bottom = 3.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Figures("${two(ci + 1)}.${si + 1}", color = c.ink45)
                        Titled(s.title, Modifier.weight(1f), MuType.row(f), c.ink70)
                    }
                }
                Box(Modifier.height(6.dp))
            }
        }
    }
}

/** The cover kai chose: the deck's hub as a picture, its name, the big idea, then the contents. */
@Composable
private fun Cover(book: GuideBook, column: Dp, jump: (String) -> Unit, cards: (String) -> Card?) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val phone = LocalPhone.current
    val t = BookGrid.PHONE.type
    Column(Modifier.fillMaxWidth().padding(top = if (phone) 16.dp else 32.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(0.dp)) {
        BookPdf.hero(book)?.let { hero ->
            Artwork(hero, column.value, column.value * 0.72f, cards)
            Box(Modifier.fillMaxWidth().height(4.dp).background(c.ink))
            Box(Modifier.height(20.dp))
        }
        Micro("A deck guide", color = c.ink45)
        Box(Modifier.height(8.dp))
        MuText(book.title, style = MuType.display(f).copy(fontSize = t.display.size.sp, lineHeight = t.display.lead.sp, letterSpacing = (-0.025).em), color = c.ink)
        if (book.subtitle.isNotBlank()) {
            Box(Modifier.height(8.dp))
            Figures(book.subtitle, color = c.ink45)
        }
        if (book.bigIdea.isNotBlank()) {
            Box(Modifier.height(16.dp))
            MuText(book.bigIdea, style = MuType.h2(f).copy(fontSize = t.head.size.sp, lineHeight = t.head.lead.sp, fontWeight = FontWeight.Medium), color = c.ink)
        }
        Box(Modifier.height(24.dp))
        HRule(color = c.ink)
        Box(Modifier.height(8.dp))
        Micro("Contents", color = c.ink45)
        Box(Modifier.height(8.dp))
        book.chapters.forEachIndexed { ci, ch ->
            Row(
                Modifier.fillMaxWidth().cursorPointer(caption = "Go").muClickable { jump(ch.id) }.padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Figures(two(ci + 1), color = c.ink, size = t.caption.size.sp)
                MuText(ch.title, Modifier.weight(1f), style = MuType.body(f).copy(fontSize = t.head.size.sp, lineHeight = t.head.lead.sp, fontWeight = FontWeight.Medium), color = if (ch.written) c.ink else c.ink45)
                Figures(if (ch.written) "${ch.sections.size} ${if (ch.sections.size == 1) "section" else "sections"}" else "planned", color = c.ink45)
            }
        }
    }
}

/** A chapter's opening: its number large, its title, what it holds, its sections to jump to. */
@Composable
private fun Opener(book: GuideBook, ci: Int, jump: (String) -> Unit, onBuilder: Boolean, name: String, write: () -> Unit, olderDeck: Boolean = false) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val ch = book.chapters[ci]
    val t = BookGrid.PHONE.type
    Column(Modifier.fillMaxWidth().padding(top = 56.dp, bottom = 16.dp)) {
        HRule(strong = true)
        Box(Modifier.height(16.dp))
        Micro("Chapter", color = c.ink45)
        MuText(two(ci + 1), style = MuType.body(f).copy(fontSize = t.display.size.sp, lineHeight = t.display.lead.sp, letterSpacing = (-0.035).em, fontFeatureSettings = "tnum"), color = c.ink)
        Box(Modifier.height(8.dp))
        MuText(ch.title, style = MuType.h1(f).copy(fontWeight = FontWeight.Bold, fontSize = t.chapter.size.sp, lineHeight = t.chapter.lead.sp, letterSpacing = (-0.02).em), color = c.ink)
        if (olderDeck) {
            Box(Modifier.height(10.dp))
            InkNote("Written on an older deck. The numbers $name typed here are from that deck; the pictures' are worked out from the deck as it is.")
        }
        if (ch.summary.isNotBlank()) {
            Box(Modifier.height(10.dp))
            MuText(ch.summary, style = MuType.body(f).copy(fontSize = t.head.size.sp, lineHeight = t.head.lead.sp, fontWeight = FontWeight.Medium), color = c.ink70)
        }
        Box(Modifier.height(16.dp))
        if (!ch.written) {
            Help("Not written yet: $name writes it in its next writing session.", color = c.ink45)
            if (onBuilder) {
                Box(Modifier.height(10.dp))
                MuButton("Write it", write, variant = BtnVariant.SECONDARY, size = BtnSize.SM, arrow = true)
            }
            return@Column
        }
        HRule(color = c.ink)
        Box(Modifier.height(8.dp))
        ch.sections.forEachIndexed { si, s ->
            Row(
                Modifier.fillMaxWidth().cursorPointer(caption = "Go").muClickable { jump(s.id) }.padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Figures("${two(ci + 1)}.${si + 1}", color = c.ink45)
                Titled(s.title, Modifier.weight(1f), MuType.body(f).copy(fontSize = t.caption.size.sp, lineHeight = t.caption.lead.sp), c.ink)
            }
        }
    }
}

/** A line in ink beside a rule in the margin: what the reader says of the deck the words were written on (1.0.99). */
@Composable
private fun InkNote(text: String) {
    val c = Mu.colors
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.width(2.dp).fillMaxHeight().background(c.ink))
        Small(text, Modifier.weight(1f), color = c.ink)
    }
}

/** Under a block of a chapter written on an older deck: the numbers Ai typed into it, said to be that deck's. */
@Composable
private fun TypedOnOlderDeck(block: Block, name: String) {
    val typed = remember(block) { BookFreshness.typedNumbers(block) }
    if (typed.isEmpty()) return
    Box(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
        InkNote("From an older deck: ${typed.joinToString(", ")}, as $name typed ${if (typed.size == 1) "it" else "them"}, not worked out again.")
    }
}

/** A section's head: the kicker, then the headline that makes a claim — or, for a lesson, its maxim below. */
@Composable
private fun Head(book: GuideBook, ci: Int, si: Int) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val ch = book.chapters[ci]
    val s = ch.sections[si]
    val head = BookGrid.PHONE.type.head
    Column(Modifier.fillMaxWidth().padding(top = 40.dp, bottom = 16.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Figures("${two(ci + 1)}.${si + 1}", color = c.ink)
            Micro("— ${ch.title}", color = c.ink45)
        }
        if (s.blocks.firstOrNull() !is Block.Lesson) {
            Box(Modifier.height(8.dp))
            Titled(s.title, Modifier, MuType.h1(f).copy(fontWeight = FontWeight.Bold, fontSize = head.size.sp, lineHeight = head.lead.sp, letterSpacing = (-0.01).em), c.ink)
        }
    }
}

/**
 * One block: words set by the app; a picture painted from its drawings; a line with its board after each play. The book is
 * interactive where reading alone is not enough (H.6): a checklist's ticks, a puzzle hand's answer kept back until asked for
 * and graded by the person, and the odds for going first or second — the ticks and grades kept in the person's marks.
 */
@Composable
private fun Piece(art: BookArt, b: Block, z: Float, width: Float, cards: (String) -> Card?, open: (String) -> Unit, notes: BookNotes, keep: (BookNotes) -> Unit, head: String = "") {
    val onTag: (String) -> Unit = { tag -> if (tag.startsWith("card:")) open(tag.substringAfter(':')) }
    Box(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        when (b) {
            is Block.Text -> Words(b)
            is Block.Line -> LineView(art, b, z, width, cards, open)
            is Block.Checklist -> {
                val d = remember(art, b, width) { art.drawings(b, width) }
                val ticks = notes.of(b.id)?.ticks.orEmpty()
                d.forEach { drawing ->
                    val tags = remember(drawing) { drawing.tags().filter { it.tag.startsWith("check:") } }
                    val ink = Mu.colors.ink
                    val paper = Mu.colors.paper
                    DrawingView(
                        drawing, z, cards,
                        onTag = { tag ->
                            val item = tag.takeIf { it.startsWith("check:") }?.substringAfter(':')?.toIntOrNull()
                            if (item != null) keep(notes.tick(b.id, item, item !in ticks, System.currentTimeMillis())) else onTag(tag)
                        },
                        overlay = { s ->
                            // The box where the drawing put it (`checklistBlock`), filled, a tick in paper.
                            val k = CHECK_BOX / 9f
                            tags.filter { it.tag.substringAfter(':').toIntOrNull() in ticks }.forEach { t ->
                                val top = t.top + checkBoxTop(BookGrid.PHONE.type.body.lead)
                                drawRect(ink, Offset(0f, top * s), Size(CHECK_BOX * s, CHECK_BOX * s))
                                val p = androidx.compose.ui.graphics.Path().apply {
                                    moveTo(2f * k * s, (top + 4.5f * k) * s)
                                    lineTo(4f * k * s, (top + 6.6f * k) * s)
                                    lineTo(7.2f * k * s, (top + 2f * k) * s)
                                }
                                drawPath(p, paper, style = Stroke(1.6f * s))
                            }
                        },
                    )
                }
            }
            is Block.Hands -> if (b.hands.isEmpty()) {
                Drawings(art, b, z, width, cards, onTag)
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    b.hands.forEachIndexed { i, hand ->
                        PuzzleHand(art, hand, z, width, cards, onTag, notes.of(b.id)?.graded(i)) { got -> keep(notes.grade(b.id, i, got, System.currentTimeMillis())) }
                    }
                }
            }
            is Block.Odds -> OddsView(art, b, z, width, cards, onTag)
            else -> Drawings(art, b, z, width, cards, onTag, head)
        }
    }
}

@Composable
private fun Drawings(art: BookArt, b: Block, z: Float, width: Float, cards: (String) -> Card?, onTag: (String) -> Unit, head: String = "") {
    // Under its section's head: a ledger under a head that names its matchup does not name it again.
    val d = remember(art, b, width, head) { art.drawings(b, width, head) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { d.forEach { DrawingView(it, z, cards, onTag = onTag) } }
}

/**
 * A hand written out as a puzzle: its cards and the question first; its verdict and answer once asked for, and then the
 * person's own grade — had it, or missed it — kept in their marks, so Ai can see which hands to teach again. A hand with no
 * answer written is shown whole.
 */
@Composable
private fun PuzzleHand(
    art: BookArt,
    hand: Block.Hands.Hand,
    z: Float,
    width: Float,
    cards: (String) -> Card?,
    onTag: (String) -> Unit,
    graded: Boolean?,
    grade: (Boolean?) -> Unit,
) {
    val c = Mu.colors
    val asks = hand.verdict.isNotBlank() || hand.answer.isNotBlank()
    var shown by remember(hand) { mutableStateOf(graded != null) }
    val answer = shown || !asks
    val d = remember(art, hand, width, answer) { art.puzzle(hand, width, answer) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        DrawingView(d, z, cards, onTag = onTag)
        if (asks) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                when {
                    !shown -> MicroLink("Show the answer", { shown = true })
                    graded == null -> {
                        Micro("Did you have it?", color = c.ink45)
                        MicroLink("I had it", { grade(true) })
                        MicroLink("I missed it", { grade(false) })
                    }
                    else -> {
                        Micro(if (graded) "You had it" else "You missed it", color = c.ink)
                        MicroLink("Try again", { grade(null); shown = false })
                    }
                }
            }
        }
    }
}

/** The odds, for going first (five cards) or second (six): the same rows worked out again by the app for either hand. */
@Composable
private fun OddsView(art: BookArt, b: Block.Odds, z: Float, width: Float, cards: (String) -> Card?, onTag: (String) -> Unit) {
    var hand by remember(b.id, b.hand) { mutableIntStateOf(b.hand) }
    val d = remember(art, b, width, hand) { art.drawings(b.copy(hand = hand), width) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (b.hand == 5 || b.hand == 6) {
            Segmented(hand, listOf(5, 6), { if (it == 5) "Going first · 5 cards" else "Going second · 6 cards" }, { hand = it }, small = true)
        }
        d.forEach { DrawingView(it, z, cards, onTag = onTag) }
    }
}

/**
 * Numbers, folios and counts in the book's one family (2026-12: no monospace in the book), with tabular figures so they
 * line up; the reader's stand-in for the kit's `Mono`.
 */
@Composable
private fun Figures(
    text: String,
    modifier: Modifier = Modifier,
    color: androidx.compose.ui.graphics.Color = Mu.colors.ink45,
    size: androidx.compose.ui.unit.TextUnit = BookGrid.PHONE.type.micro.size.sp,
) {
    MuText(text, modifier, style = MuType.body(LocalMuFonts.current).copy(fontSize = size, fontFeatureSettings = "tnum"), color = color, maxLines = 1)
}

/** Who the names in the reader's words are, and the pool their art comes from: given by [BookReader]. */
private val LocalBookMarks = compositionLocalOf { BookMarks.NONE }
private val LocalBookCards = compositionLocalOf<(String) -> Card?> { { null } }

/**
 * Words at the grid's body, 16/24, a paragraph at a line of the text; a label in micro caps over them, as the PDF sets it.
 * A card, deck or term named in `[[…]]` has its mark set in the line before its name (2026-12), drawn from the same
 * [BookMarks.drawing] the PDF and the HTML paint; a card's name still opens the card.
 */
@Composable
private fun Words(t: Block.Text) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val body = BookGrid.PHONE.type.body
    val style = MuType.body(f).copy(fontSize = body.size.sp, lineHeight = body.lead.sp)
    val paragraphs = remember(t.text) { t.text.split('\n').filter { it.isNotBlank() } }
    val marks = LocalBookMarks.current
    val cards = LocalBookCards.current
    val density = LocalDensity.current
    val h = BookMarks.height(body.size)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (t.label.isNotBlank()) Micro(t.label, color = c.ink)
        paragraphs.forEach { para -> MarkedParagraph(para, Modifier, style, c.ink, h, marks, cards, density) }
    }
}

/**
 * A section's head or a contents row (2026-12): a matchup it names with its deck's stack before the name
 * (`BookMarks.titled`), as the exports draw it; otherwise the title as it is.
 */
@Composable
private fun Titled(title: String, modifier: Modifier, style: androidx.compose.ui.text.TextStyle, color: androidx.compose.ui.graphics.Color) {
    val marks = LocalBookMarks.current
    val text = remember(title, marks) { marks.titled(title) }
    if ("[[" !in text) {
        MuText(title, modifier, style = style, color = color)
    } else {
        MarkedParagraph(text, modifier, style, color, BookMarks.height(style.fontSize.value), marks, LocalBookCards.current, LocalDensity.current)
    }
}

/** One paragraph of words with each named card, deck and term's mark set in the line before its name. */
@Composable
private fun MarkedParagraph(
    para: String, modifier: Modifier, style: androidx.compose.ui.text.TextStyle, color: androidx.compose.ui.graphics.Color, h: Float,
    marks: BookMarks, cards: (String) -> Card?, density: androidx.compose.ui.unit.Density,
) {
    val inlines = remember(para) { ChatMarkdown.inline(para) }
    val found = remember(inlines, marks) {
        inlines.filterIsInstance<Inline.Card>().map { it.name }.distinct().mapNotNull { n -> marks.resolve(n)?.let { n to it } }.toMap()
    }
    if (found.isEmpty()) {
        MuText(styled(inlines), modifier, style = style, color = color)
    } else {
        val text = markedText(inlines, found)
        // The mark's box in sp, as the words' size is; its drawing scaled to fill it whatever the font scale.
        val content = remember(found, density) {
            found.map { (name, m) ->
                val d = BookMarks.drawing(m, h)
                val gap = BookMarks.gap(h)
                "mk:$name" to InlineTextContent(Placeholder((d.width + gap).sp, d.height.sp, PlaceholderVerticalAlign.TextCenter)) {
                    val z = with(density) { h.sp.toDp().value } / h
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.CenterStart) { DrawingView(d, z, cards) }
                }
            }.toMap()
        }
        MuText(text, modifier, style = style, color = color, inlineContent = content)
    }

}

/** [styled]'s words with a mark's place before each name in [found]: a card's name a link that opens it, as [styled] has it. */
@Composable
private fun markedText(inlines: List<Inline>, found: Map<String, BookMark>): AnnotatedString {
    val plain = styled(inlines.map { if (it is Inline.Card && it.name in found) Inline.Text("\u0000") else it })
    val names = inlines.filterIsInstance<Inline.Card>().filter { it.name in found }.map { it.name }
    val link = LocalCardLink.current
    val card = SpanStyle(fontWeight = FontWeight.Medium, textDecoration = TextDecoration.Underline)
    var k = 0
    // A term's symbol on its first mention in the paragraph only; a card's and a deck's on every one (FORMAT.md §3).
    val terms = FirstMention()
    return buildAnnotatedString {
        // [styled] set every other piece; each stand-in becomes the mark and its name.
        var at = 0
        val raw = plain.text
        while (true) {
            val next = raw.indexOf('\u0000', at)
            if (next < 0) {
                append(plain.subSequence(at, raw.length))
                break
            }
            append(plain.subSequence(at, next))
            val name = names[k++]
            val m = found.getValue(name)
            if (terms.keep(m) != null) appendInlineContent("mk:$name", "▪")
            if (m is BookMark.Card && link != null) {
                withLink(LinkAnnotation.Clickable("card:${m.card}", TextLinkStyles(style = card, hoveredStyle = card.copy(fontWeight = FontWeight.Bold))) { link(m.card) }) { append(name) }
            } else {
                withStyle(SpanStyle(fontWeight = FontWeight.Medium)) { append(name) }
            }
            at = next + 1
        }
    }
}

/**
 * A line: its steps, each a row with where it can be stopped, then the board after each play — one
 * board, stepped through, its cards sliding to where the play puts them. A step's row, or its choke
 * point, shows the board after it; a finger drags across the board to step.
 */
@Composable
private fun LineView(art: BookArt, b: Block.Line, z: Float, width: Float, cards: (String) -> Card?, open: (String) -> Unit) {
    val c = Mu.colors
    val rows = remember(art, b, width) { art.drawings(b, width) }
    val frames = remember(art, b, width) { if (b.frames && b.line.steps.isNotEmpty()) art.frames(b.line, minOf(width, 360f)) else emptyList() }
    var step by remember(b.id) { mutableIntStateOf(0) }
    Column(Modifier.fillMaxWidth()) {
        rows.forEachIndexed { i, d ->
            DrawingView(
                d, z, cards,
                // The step the board shows: an ink bar in the margin, apart from the picture's own their-turn band.
                modifier = if (frames.isNotEmpty() && i == step) Modifier.drawBehind {
                    drawRect(c.ink, Offset(-10.dp.toPx(), 0f), Size(3.dp.toPx(), size.height))
                } else Modifier,
                onTag = { tag ->
                    when (tag.substringBefore(':')) {
                        "card" -> open(tag.substringAfter(':'))
                        "step", "choke" -> tag.substringAfter(':').toIntOrNull()?.let { step = it.coerceIn(0, (frames.size - 1).coerceAtLeast(0)) }
                    }
                },
            )
        }
        if (frames.isNotEmpty()) {
            Box(Modifier.height(16.dp))
            FramesPlayer(frames, step, { step = it }, z, cards, open)
        }
    }
}

/** The board after each play, one at a time: back, the count, forward, and play to watch it unfold. */
@Composable
private fun FramesPlayer(frames: List<BookArt.Frame>, step: Int, onStep: (Int) -> Unit, z: Float, cards: (String) -> Card?, open: (String) -> Unit) {
    val c = Mu.colors
    val t = remember { Animatable(1f) }
    var shown by remember { mutableIntStateOf(step) }
    var from by remember { mutableStateOf<Map<String, androidx.compose.ui.geometry.Rect>?>(null) }
    var playing by remember { mutableStateOf(false) }
    LaunchedEffect(step) {
        if (step == shown) return@LaunchedEffect
        from = cardPlaces(frames[shown.coerceIn(0, frames.lastIndex)].drawing)
        shown = step
        t.snapTo(0f)
        // Cards may move (kai): a play takes a little longer than the chrome's slowest, so the eye can follow it.
        t.animateTo(1f, tween(MuMotion.SLOW + MuMotion.BASE, easing = MuMotion.ease))
    }
    LaunchedEffect(playing) {
        if (!playing) return@LaunchedEffect
        if (step >= frames.lastIndex) onStep(0)
        while (playing) {
            delay(1500)
            val next = shown + 1
            if (next > frames.lastIndex) {
                playing = false
            } else {
                onStep(next)
            }
        }
    }
    val drag = remember { floatArrayOf(0f) }
    Column(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(1.5.dp).background(c.ink))
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Micro("The board after each play", Modifier.weight(1f), color = c.ink)
            IconButton(Icons.ChevronLeft, { playing = false; onStep((step - 1).coerceAtLeast(0)) }, enabled = step > 0, label = "Back a play")
            Figures("${two(step + 1)}/${two(frames.size)}", color = c.ink)
            IconButton(Icons.ChevronRight, { playing = false; onStep((step + 1).coerceAtMost(frames.lastIndex)) }, enabled = step < frames.lastIndex, label = "Next play")
            MuButton(if (playing) "Pause" else "Play", { playing = !playing }, variant = BtnVariant.GHOST, size = BtnSize.SM)
        }
        val frame = frames[shown.coerceIn(0, frames.lastIndex)]
        Box(
            Modifier.pointerInput(frames) {
                detectHorizontalDragGestures(onDragEnd = { drag[0] = 0f }) { change, dx ->
                    drag[0] += dx
                    val notch = 48.dp.toPx()
                    if (drag[0] <= -notch) { drag[0] = 0f; playing = false; onStep((shown + 1).coerceAtMost(frames.lastIndex)) }
                    if (drag[0] >= notch) { drag[0] = 0f; playing = false; onStep((shown - 1).coerceAtLeast(0)) }
                    change.consume()
                }
            },
        ) {
            DrawingView(frame.drawing, z, cards, onTag = { tag -> if (tag.startsWith("card:")) open(tag.substringAfter(':')) }, from = from, t = { t.value })
        }
    }
}

@Composable
private fun Sources(book: GuideBook) {
    val c = Mu.colors
    Column(Modifier.fillMaxWidth().padding(top = 56.dp, bottom = 80.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        HRule(color = c.ink)
        Micro("Sources", color = c.ink45)
        book.sources.forEach { Small(it, color = c.ink70) }
    }
}

package com.kaiharimoto.neue.world.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.library.LibraryCatalog
import com.kaiharimoto.mastertool.core.ai.library.LibraryDoc
import com.kaiharimoto.mastertool.core.ai.library.LibraryHit
import com.kaiharimoto.mastertool.core.ai.library.LibraryKind
import com.kaiharimoto.mastertool.core.ai.library.LibrarySections
import com.kaiharimoto.mastertool.core.ai.library.Shelf
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.MarkdownBlock
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.world.type.readingMeasure
import java.text.SimpleDateFormat
import java.util.Date
import kotlinx.coroutines.launch

/*
 * The Library (`docs/world/DESKTOP.md` §10; kai: "I don't want there to be a cap to the knowledge"): everything Ai knows,
 * browsable and searchable — the guide and its book, deck and web notes, Ai's lessons, its session reports, the evidence
 * ledger and Shootout's rubrics. Shelves on the left, the document in the middle at a 68-character measure, its contents on
 * the right for anything longer than a screen. Read-only: Edit opens Ai's brain on that file. In Neue UI's words
 * (NEUE-UI §6): the shelf and the document chosen in Medium, kinds and counts in quiet Label, space where the rules were.
 */

private val DAY = SimpleDateFormat("d MMM yyyy")

/** The Library's window body. */
@Composable
fun LibraryApp(h: NeueHolders, modifier: Modifier = Modifier) {
    val lib = h.world.library
    val phone = LocalPhone.current
    // The catalogue, read when the window opens and when Ai may have written one of them: a list of files, never their text.
    LaunchedEffect(h.ai.bookVersion, h.ai.running) {
        val decks = h.deps.deckRepository.all().associate { it.entry.id to it.entry.name }
        val webs = h.webs.library.webs.associate { it.id to it.name }
        if (lib.deck == null) {
            lib.deck = h.world.open?.scope?.takeIf { it.startsWith(World.SCOPE_DECK) }?.removePrefix(World.SCOPE_DECK) ?: h.builder.deckId
        }
        lib.refresh(decks, webs)
    }
    Column(modifier.fillMaxSize()) {
        SearchLine(h)
        BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
            val wide = maxWidth >= 640.dp && !phone
            val contents = maxWidth >= 980.dp && !phone
            when {
                lib.query.isNotBlank() && LibraryQueryReady(lib) -> Row(Modifier.fillMaxSize()) {
                    if (wide) Shelves(h, Modifier.width(240.dp).fillMaxHeight())
                    Hits(h, Modifier.weight(1f).fillMaxHeight())
                }
                wide -> Row(Modifier.fillMaxSize()) {
                    Shelves(h, Modifier.width(240.dp).fillMaxHeight())
                    Reader(h, Modifier.weight(1f).fillMaxHeight(), contents)
                }
                // A phone: the shelves, then the document, with its contents behind a button.
                lib.opened != null || lib.reading != null -> Reader(h, Modifier.fillMaxSize(), contents = false, back = { lib.close() })
                else -> Shelves(h, Modifier.fillMaxSize())
            }
        }
    }
}

/** Whether the query has something to look for (two characters at least). */
private fun LibraryQueryReady(lib: WorldLibrary): Boolean = com.kaiharimoto.mastertool.core.ai.library.LibraryQuery.parse(lib.query) != null

@Composable
private fun SearchLine(h: NeueHolders) {
    val lib = h.world.library
    Row(
        Modifier
            .fillMaxWidth()
            .height(48.dp)
            .padding(start = 16.dp, end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Field(lib.query, { lib.search(it) }, Modifier.weight(1f), placeholder = "Search everything ${h.ai.name} knows — a \"quoted run\" matches whole", dense = true)
        if (lib.searching) Label("Searching", quiet = true)
        if (lib.query.isNotEmpty()) Action("Clear", { lib.search("") })
        Label("${lib.catalog.docs.size} documents", quiet = true)
    }
}

// ---- The shelves --------------------------------------------------------------------------------------------------

@Composable
private fun Shelves(h: NeueHolders, modifier: Modifier) {
    val lib = h.world.library
    val docs = lib.shelved()
    val list = rememberLazyListState()
    Box(modifier) {
        LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 8.dp)) {
            item {
                Column(Modifier.padding(horizontal = 14.dp, vertical = 4.dp)) {
                    Shelf.entries.forEach { s ->
                        val n = lib.catalog.shelf(s, lib.deck).size
                        ShelfRow(s.title, n, s == lib.shelf) { lib.shelf = s }
                    }
                }
            }
            if (lib.shelf == Shelf.THIS_DECK && lib.decks.isNotEmpty()) {
                item {
                    val options = lib.decks.entries.sortedBy { it.value.lowercase() }.map { it.key to it.value }
                    val chosen = options.firstOrNull { it.first == lib.deck } ?: ("" to "Choose a deck")
                    Box(Modifier.padding(horizontal = 14.dp, vertical = 8.dp)) {
                        Choice.menu(chosen, listOf(chosen) + options.filter { it != chosen }, { it.second }, { lib.deck = it.first.ifEmpty { null } }, Modifier.fillMaxWidth(), name = "deck")
                    }
                }
            }
            item { Label(lib.shelf.title, Modifier.padding(start = 14.dp, top = 12.dp, bottom = 4.dp), quiet = true) }
            if (!lib.ready) item { Words("Reading the catalogue…", Modifier.padding(horizontal = 14.dp), quiet = true) }
            if (lib.ready && docs.isEmpty()) {
                item {
                    Words(
                        when (lib.shelf) {
                            Shelf.THIS_DECK -> if (lib.deck == null) "No deck chosen." else "${h.ai.name} knows nothing written down about this deck yet. Fine Tuning teaches it."
                            Shelf.WEBS -> "No notes on any web yet."
                            Shelf.AI -> "${h.ai.name} has written nothing to itself yet."
                            Shelf.EVERYTHING -> "Nothing yet."
                        },
                        Modifier.padding(horizontal = 14.dp),
                        quiet = true,
                    )
                }
            }
            items(docs, key = { it.path }) { d -> DocRow(h, d) }
        }
        ScrollbarFor(list)
    }
}

/** A shelf: its name, Medium when it is the one shown (NEUE-UI §6.14), and its count in quiet Label. */
@Composable
private fun ShelfRow(title: String, count: Int, on: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .cursorPointer(caption = if (on) null else "Show")
            .muClickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(title, Modifier.weight(1f), medium = on, maxLines = 1)
        Label(count.toString(), quiet = true)
    }
}

/** A document on a shelf: its title, Medium while it is open, its size and date quiet under it. */
@Composable
private fun DocRow(h: NeueHolders, d: LibraryDoc) {
    val lib = h.world.library
    val on = lib.opened?.doc?.path == d.path || lib.reading?.path == d.path
    Column(
        Modifier
            .fillMaxWidth()
            .cursorPointer(caption = "Read")
            .muClickable { lib.open(d) }
            .padding(horizontal = 14.dp, vertical = 6.dp),
    ) {
        Words(d.title, medium = on, maxLines = 2)
        Label("${size(d.bytes)} · ${DAY.format(Date(d.updated))}", quiet = true)
    }
}

private fun size(bytes: Long): String = when {
    bytes >= 1024 * 1024 -> "%.1f MB".format(bytes / (1024.0 * 1024.0))
    bytes >= 1024 -> "${bytes / 1024} KB"
    else -> "$bytes B"
}

// ---- Reading ------------------------------------------------------------------------------------------------------

@Composable
private fun Reader(h: NeueHolders, modifier: Modifier, contents: Boolean, back: (() -> Unit)? = null) {
    val lib = h.world.library
    val opened = lib.opened
    Column(modifier) {
        if (back != null) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp)) { Action("‹ The shelves", back) }
        }
        when {
            lib.reading != null -> Words("Reading ${lib.reading?.title}…", Modifier.padding(24.dp), quiet = true)
            opened == null -> EmptyState(
                "Everything ${h.ai.name} knows.",
                "Pick a document from a shelf: the guide and its book, notes on decks and webs, ${h.ai.name}'s lessons, its session reports, the evidence behind its numbers. Search reads all of it.",
            )
            else -> Document(h, opened, contents)
        }
    }
}

@Composable
private fun Document(h: NeueHolders, o: WorldLibrary.Opened, contents: Boolean) {
    val doc = o.doc
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    var showContents by remember(doc.path) { mutableStateOf(false) }
    // Markdown is a lazy column of blocks — never one Text — so a guide of any length opens without a stall.
    val markdown = doc.kind !in setOf(LibraryKind.BOOK, LibraryKind.REPORTS, LibraryKind.EVIDENCE)
    val rows = remember(o) { if (markdown) rowsOf(o.sections) else emptyList() }
    val lib = h.world.library
    LaunchedEffect(o, lib.jump) {
        val at = lib.jump ?: return@LaunchedEffect
        lib.jump = null
        val i = rows.indexOfLast { it.offset <= at }.coerceAtLeast(0)
        if (rows.isNotEmpty()) list.scrollToItem(i + 1)
    }
    Row(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxHeight()) {
            LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = if (LocalPhone.current) 16.dp else 32.dp, vertical = 20.dp)) {
                item {
                    Column(Modifier.widthIn(max = MEASURE).padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Label(doc.kind.title, quiet = true)
                        Title(doc.title, maxLines = 3)
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Label(o.count, quiet = true)
                            Label(doc.path, quiet = true)
                        }
                        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                            editable(doc)?.let { path ->
                                Action("Edit", { h.ai.memoryOpen = path }, opens = true)
                            }
                            if (!contents && markdown && o.sections.size > 1) Action("Contents", { showContents = !showContents }, toggled = showContents)
                            if (doc.kind == LibraryKind.BOOK) {
                                val deck = doc.scope.removePrefix(LibraryCatalog.DECK)
                                Action("Open the reader", { h.neue.reading = deck }, primary = true, goes = true)
                            }
                        }
                    }
                }
                if (showContents && !contents) {
                    item { Contents(o.sections, Modifier.widthIn(max = MEASURE).padding(bottom = 16.dp)) { at -> showContents = false; scope.launch { list.scrollToItem(rows.indexOfFirst { it.offset >= at }.coerceAtLeast(0) + 1) } } }
                }
                when (doc.kind) {
                    LibraryKind.BOOK -> item { BookOutline(o.text) }
                    LibraryKind.REPORTS -> item { Reports(o.text) }
                    LibraryKind.EVIDENCE -> item { Evidence(o.text) }
                    else -> items(rows.size) { i -> RowView(h, rows[i]) }
                }
            }
            ScrollbarFor(list)
        }
        if (contents && markdown && o.sections.size > 1) {
            // The contents a pane's gap from the document (NEUE-UI §6.13), where a rule stood.
            Contents(o.sections, Modifier.width(220.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(start = NuGrid.pane, top = 12.dp, end = 12.dp, bottom = 12.dp)) { at ->
                scope.launch { list.scrollToItem(rows.indexOfFirst { it.offset >= at }.coerceAtLeast(0) + 1) }
            }
        }
    }
}

/** The reading measure: 68 characters of body text. */
/** The document's column: the World's reading measure (READABILITY.md §2), measured in the body tier. */
private val MEASURE: androidx.compose.ui.unit.Dp
    @Composable get() = readingMeasure()

/** The memory file [doc] is, for Ai's brain (`MemoryDialog`), or null when it is not one the brain edits. */
private fun editable(doc: LibraryDoc): String? = when (doc.kind) {
    LibraryKind.GUIDE, LibraryKind.NOTES, LibraryKind.WEB, LibraryKind.LESSONS, LibraryKind.SOUL, LibraryKind.USER ->
        doc.path.removePrefix(LibraryCatalog.MEMORY + "/")
    else -> null
}

/** One row of a document as read: a heading, or a block of at most 4 KB. */
private data class DocRow(val offset: Int, val heading: String?, val level: Int, val text: String)

private fun rowsOf(sections: List<LibrarySections.Section>): List<DocRow> = buildList {
    sections.forEach { s ->
        if (s.title.isNotEmpty()) add(DocRow(s.offset, s.title, s.level, ""))
        s.blocks.forEach { b -> add(DocRow(b.offset, null, 0, b.text)) }
    }
}

@Composable
private fun RowView(h: NeueHolders, r: DocRow) {
    Box(Modifier.widthIn(max = MEASURE).padding(bottom = 10.dp)) {
        if (r.heading != null) {
            // A document's headings: Title for its chapters, Text Medium under them (NEUE-UI §3).
            if (r.level <= 2) Title(r.heading, Modifier.padding(top = 12.dp), maxLines = 3) else Words(r.heading, Modifier.padding(top = 12.dp), medium = true)
        } else {
            val blocks = remember(r.text) { ChatMarkdown.parse(r.text) }
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { blocks.forEach { MarkdownBlock(h.ai, it) } }
        }
    }
}

@Composable
private fun Contents(sections: List<LibrarySections.Section>, modifier: Modifier, go: (Int) -> Unit) {
    Column(modifier) {
        Label("Contents", quiet = true)
        sections.filter { it.title.isNotEmpty() }.take(200).forEach { s ->
            Box(Modifier.padding(start = ((s.level - 1).coerceAtLeast(0) * 10).dp)) {
                Action(s.title, { go(s.offset) }, Modifier.flushStart(), caption = "Go to it")
            }
        }
    }
}

/**
 * The reader's book (§10.2): its chapters listed, a line of space apart, each its numeral in quiet Label and its title in
 * Medium (NEUE-UI §6.13); the reader paints it.
 */
@Composable
private fun BookOutline(text: String) {
    val book = remember(text) { GuideBook.read(text) }
    Column(Modifier.widthIn(max = MEASURE), verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
        if (book == null) Words("The book would not read.", quiet = true)
        if (book != null && book.bigIdea.isNotBlank()) Words(book.bigIdea)
        book?.chapters.orEmpty().forEachIndexed { i, ch ->
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label((i + 1).toString().padStart(2, '0'), quiet = true)
                    Words(ch.title, medium = true)
                }
                if (ch.summary.isNotBlank()) Words(ch.summary, quiet = true)
                Label(if (ch.written) ch.sections.joinToString(" · ") { it.title } else "planned, not written yet", quiet = true, maxLines = 3)
            }
        }
    }
}

/**
 * Session reports (§10.2): scores with their why, what was learned, the questions asked — two lines of space apart where
 * each had a frame (NEUE-UI §6.13).
 */
@Composable
private fun Reports(text: String) {
    val reports = remember(text) { ReportLog.read(text).reversed() }
    Column(Modifier.widthIn(max = MEASURE), verticalArrangement = Arrangement.spacedBy(NuGrid.line * 2)) {
        if (reports.isEmpty()) Words("No reports would read.", quiet = true)
        reports.forEach { r ->
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Label("${DAY.format(Date(r.at))} · ${r.mode}" + (if (r.minutes > 0) " · ${r.minutes} min" else ""), quiet = true)
                Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    Score("Understanding", r.understanding)
                    Score("Playing", r.playing)
                    Score("Mirror", r.mirror)
                }
                if (r.summary.isNotBlank()) Words(r.summary)
                if (r.why.isNotBlank()) Words(r.why, quiet = true)
                if (r.learned.isNotEmpty()) {
                    Label("Learned", quiet = true)
                    r.learned.forEach { Words("– $it", quiet = true) }
                }
                if (r.questions.isNotEmpty()) {
                    Label("Asked", quiet = true)
                    r.questions.forEach { q -> Words("${q.question} — ${q.answer}", quiet = true) }
                }
            }
        }
    }
}

/** A score: its name in quiet Label, its figure under it (NEUE-UI §3.2, `Figure`). */
@Composable
private fun Score(label: String, n: Int) {
    Column {
        Label(label, quiet = true)
        Words("$n / 100", medium = true, maxLines = 1)
    }
}

/**
 * The evidence ledger (§10.2): the claim, its proof, when, and stale where the deck changed since — a table (NEUE-UI
 * §6.14): the header as Labels, rows a line apart, no rules, a status to notice in Medium.
 */
@Composable
private fun Evidence(text: String) {
    val rows = remember(text) { Ledger.read(text) }
    val stale = rows.count { it.status == Proven.Status.STALE || it.status == Proven.Status.CONTRADICTED }
    Column(Modifier.fillMaxWidth()) {
        Label("${rows.size} numbers" + if (stale > 0) ", $stale stale" else "", Modifier.padding(bottom = 8.dp), quiet = true)
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
            listOf("Claim" to 3f, "Proof" to 2f, "When" to 1f, "Status" to 1f).forEach { (t, w) ->
                Label(t, Modifier.weight(w).padding(horizontal = 8.dp))
            }
        }
        rows.forEach { p ->
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                Words(p.entry, Modifier.weight(3f).padding(horizontal = 8.dp), maxLines = 4)
                Words(
                    p.proofs.firstOrNull()?.let { pr -> if (pr.tool == Evidence.PERSON) "the person said" else if (pr.code.isNotEmpty()) Evidence.proofWords(pr) else "${pr.tool} ${pr.input.take(80)}" } ?: if (p.status == Proven.Status.ESTIMATE) "an estimate" else "—",
                    Modifier.weight(2f).padding(horizontal = 8.dp),
                    quiet = true,
                    maxLines = 3,
                )
                Label(if (p.checkedAt > 0) DAY.format(Date(p.checkedAt)) else "", Modifier.weight(1f).padding(horizontal = 8.dp), quiet = true)
                Words(
                    p.status.name.lowercase().replaceFirstChar(Char::titlecase),
                    Modifier.weight(1f).padding(horizontal = 8.dp),
                    medium = p.status != Proven.Status.CHECKED,
                    quiet = p.status == Proven.Status.CHECKED,
                    maxLines = 1,
                )
            }
        }
    }
}

// ---- Search -------------------------------------------------------------------------------------------------------

@Composable
private fun Hits(h: NeueHolders, modifier: Modifier) {
    val lib = h.world.library
    val groups = lib.grouped()
    val list = rememberLazyListState()
    Box(modifier) {
        LazyColumn(Modifier.fillMaxSize(), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 24.dp, vertical = 16.dp)) {
            item {
                Label(
                    when {
                        lib.searching && lib.hits.isEmpty() -> "Searching…"
                        lib.hits.isEmpty() -> "Nothing found."
                        else -> "${lib.hits.size}${if (lib.capped) "+" else ""} lines in ${groups.size} documents" + if (lib.searching) " so far" else ""
                    },
                    Modifier.padding(bottom = 8.dp),
                    quiet = true,
                )
            }
            groups.forEach { (doc, hits) ->
                item(key = "d:${doc.path}") {
                    Row(Modifier.fillMaxWidth().padding(top = 14.dp, bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Label(doc.title, Modifier.weight(1f))
                        Label(hits.size.toString(), quiet = true)
                    }
                }
                items(hits, key = { "h:${it.doc.path}:${it.offset}" }) { hit -> HitRow(h, hit) }
            }
            if (lib.capped && !lib.searching) item { Action("More", { lib.more() }, Modifier.padding(top = 12.dp).flushStart()) }
        }
        ScrollbarFor(list)
    }
}

@Composable
private fun HitRow(h: NeueHolders, hit: LibraryHit) {
    val lib = h.world.library
    val c = Nu.colors
    val f = LocalNuFonts.current
    val text = remember(hit, c.ink) { marked(hit, c.ink) }
    Box(
        Modifier
            .fillMaxWidth()
            .cursorPointer(caption = "Read")
            .muClickable {
                lib.open(hit.doc, hit.offset)
                lib.search("")
            }
            .padding(vertical = 5.dp),
    ) {
        NuText(text, style = NuType.text(f), color = c.quiet, maxLines = 3)
    }
}

/** A hit's line with each match in Medium ink, the rest quiet (§10.3; NEUE-UI §6.2: Medium is "this one"). */
private fun marked(hit: LibraryHit, ink: androidx.compose.ui.graphics.Color): AnnotatedString = buildAnnotatedString {
    val line = hit.line
    val ranges = hit.ranges.filter { it.first >= 0 && it.last < line.length }.sortedBy { it.first }
    var at = 0
    ranges.forEach { r ->
        if (r.first < at) return@forEach
        append(line.substring(at, r.first))
        withStyle(SpanStyle(color = ink, fontWeight = FontWeight.Medium)) { append(line.substring(r.first, r.last + 1)) }
        at = r.last + 1
    }
    if (at < line.length) append(line.substring(at))
}

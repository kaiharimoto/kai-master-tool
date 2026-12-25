package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.caption
import com.kaiharimoto.mastertool.core.ai.report.book.deckRows
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import com.kaiharimoto.mastertool.core.ai.report.book.hasGuideLayout
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable

/** The top of the first chapter travels up with the cover, then sticks to the top of the reading area. */
internal fun LazyListState.guideRailTop(first: Int): Int {
    val layout = layoutInfo
    if (first < 0 || !canScrollBackward) return layout.viewportEndOffset
    if (firstVisibleItemIndex >= first) return 0
    return layout.visibleItemsInfo.firstOrNull { it.index == first }?.offset ?: layout.viewportEndOffset
}

// The same interval as the published guide: fade in as the chapter passes 70% to 15% of the viewport.
internal fun guideRailOpacity(top: Int, height: Int): Float =
    if (height <= 0) 0f else ((.70f - top.toFloat() / height) / .55f).coerceIn(0f, 1f)

internal data class GuideTitle(
    val id: String, val text: String, val number: Int? = null, val section: Boolean = false, val match: Boolean = true,
    val part: String = "", val excerpt: String = "",
)

private val reference = Regex("""\[\[[#^][^\]]+]]""")
private val whitespace = Regex("""\s+""")

private fun String.readableText() = replace(reference, "").replace("[[", "").replace("]]", "").replace("**", "")
    .replace(whitespace, " ").trim()

/** Only reader-visible fields. In particular, never search JSON, author instructions, ids or visual design notes. */
private fun GuideBook.Section.searchText(deckWords: (Block.Cells) -> List<String>): String = buildList<String> {
    fun words(vararg values: String) { addAll(values) }
    fun line(value: ReaderGuide.Line) {
        words(value.name, value.note)
        value.steps.forEach { words(it.action, it.phase, it.ifStopped) }
    }
    for (b in blocks) {
        // Phone-only illustrations repeat the table's text and must not change desktop search excerpts.
        if (b !is Block.Cells && b !is Block.Table) addAll(b.cards())
        when (b) {
            is Block.Text -> words(b.label, b.text)
            is Block.Lesson -> words(b.label, b.maxim, b.number)
            is Block.Odds -> {
                add(b.title)
                b.rows.forEach { add(it.label) }
            }
            is Block.Cells -> addAll(deckWords(b))
            is Block.Engine -> b.edges.forEach { add(it.verb) }
            is Block.Line -> line(b.line)
            is Block.Lanes -> line(b.line)
            is Block.Board -> add(b.caption)
            is Block.Ledger -> words(b.side.matchup, b.side.why, b.side.plan)
            is Block.Hands -> b.hands.forEach { words(it.verdict, it.answer) }
            is Block.Checklist -> addAll(b.items + b.title)
            is Block.Table -> addAll(b.header + b.rows.flatten())
            is Block.CardNotes -> b.cards.forEach { add(it.note) }
            is Block.Callout -> words(b.kindLabel, b.text)
            is Block.Chart -> {
                words(b.title, b.x, b.unit)
                b.bars.forEach { add(it.label) }
                b.series.forEach { add(it.name) }
            }
            is Block.Formula -> words(b.math, b.words)
            is Block.Worked -> {
                add(b.title)
                b.steps.forEach { words(it.math, it.words) }
                b.result?.let { words(it.value, it.words) }
            }
            is Block.Matrix -> {
                words(b.title, b.rows.label, b.cols.label)
                addAll(b.rows.heads + b.cols.heads + b.cells.flatten())
            }
            is Block.Lookup -> add(b.title)
            is Block.Stepper -> {
                add(b.title)
                b.frames.forEach { words(it.words, it.math) }
            }
            is Block.Claim -> words(b.kindLabel, b.claim, b.mechanism, b.evidence, b.consequence)
            is Block.Choice -> words(b.why, b.count)
            is Block.Abstract -> add(b.text)
            is Block.Objectives -> addAll(b.items + b.title)
            is Block.Term -> addAll(b.also + b.term + b.definition)
            is Block.Caption -> add(b.text)
            is Block.Note -> words(b.text, b.source)
            is Block.Unknown, is Block.Visual -> Unit
        }
    }
}.joinToString(" ").readableText()

/** Build once on the first search, independent of the reading position and the current query. */
internal class GuideSearch(
    book: GuideBook, main: List<String>? = null, extra: List<String>? = null, side: List<String>? = null,
) {
    class Body(val text: String) {
        val folded = guideNameKey(text)
        fun excerpt(term: String): String {
            val at = folded.indexOf(term)
            val from = (at - 12).coerceIn(0, text.length)
            val to = (at + term.length + 40).coerceAtMost(text.length)
            return (if (from == 0) "" else "…") + text.substring(from, to).trim() + if (to == text.length) "" else "…"
        }
    }
    val sections by lazy {
        val deck = (main.orEmpty() + extra.orEmpty() + side.orEmpty()).distinct()
        val counts = main.orEmpty().groupingBy { it.lowercase() }.eachCount()
        fun words(cells: Block.Cells) = buildList {
            addAll(deck)
            if (cells.usesBuilderGrid() && deck.isNotEmpty()) return@buildList
            // Only the captions of rendered rows belong in search. A changed deck can retire a whole role.
            for ((label, cards) in cells.deckRows(book, { counts[it.lowercase()] ?: 0 }, extra, side, main)) {
                add(label)
                if (!cells.hasGuideLayout || main == null) addAll(cards.distinct())
                add(cells.caption(label))
            }
        }
        book.chapters.map { ch -> ch.sections.map { Body(it.searchText(::words)) } }
    }
}

/** Keep the chapter with its matching sections. A direct chapter hit takes precedence over an incidental mention. */
internal fun guideTitles(
    book: GuideBook, glossary: Boolean, chapter: Int, query: String, search: GuideSearch = GuideSearch(book),
): List<GuideTitle> {
    val terms = guideNameKey(query).split(whitespace).filter { it.isNotBlank() }
    val groups = book.chapters.mapIndexedNotNull { i, ch ->
        val parent = guideNameKey(ch.part + " " + ch.title)
        val remaining = terms.filterNot { it in parent }
        val direct = remaining.isEmpty()
        val summary = if (direct || ch.summary.isBlank()) null else GuideSearch.Body(ch.summary.readableText())
            .takeIf { body -> remaining.all { it in body.folded } }
        // “Mastery Arias” can match the part and a section. A part name alone should only show its chapters.
        val needed = if (direct) terms else remaining
        val sections = if (terms.isEmpty() && chapter != i) emptyList() else ch.sections.mapIndexedNotNull { j, s ->
            val title = GuideTitle(s.id, s.title, section = true)
            val label = guideNameKey(s.title)
            val missing = needed.filterNot { it in label }
            if (missing.isEmpty()) title
            else {
                val body = search.sections[i][j]
                if (missing.all { it in body.folded }) title.copy(excerpt = body.excerpt(missing.first())) else null
            }
        }
        if (!direct && summary == null && sections.isEmpty()) null else {
            val title = GuideTitle(ch.id, ch.title, i + 1, match = direct || summary != null, part = ch.part.trim(),
                excerpt = summary?.excerpt(remaining.first()).orEmpty())
            title to sections.sortedBy { it.excerpt.isNotEmpty() }
        }
    }.sortedBy { (title, sections) -> when {
        title.match && title.excerpt.isEmpty() -> 0
        title.match || sections.firstOrNull()?.excerpt.isNullOrEmpty() -> 1
        else -> 2
    } }
    return buildList {
        var lastPart = ""
        for ((title, sections) in groups) {
            add(if (title.part == lastPart) title.copy(part = "") else title)
            lastPart = title.part
            addAll(sections)
        }
        if (glossary && terms.all { it in "glossary" }) add(GuideTitle(BookFlow.GLOSSARY, "Glossary"))
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun GuideContents(
    book: GuideBook, glossary: Boolean, chapter: Int, section: String?, jump: (String) -> Unit,
    flow: BookFlow? = null, sync: @Composable () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val search = remember(book, flow?.main, flow?.extra, flow?.side) { GuideSearch(book, flow?.main, flow?.extra, flow?.side) }
    val entries = remember(book, glossary, chapter, query, search) { guideTitles(book, glossary, chapter, query, search) }
    val focus = LocalFocusManager.current
    // As wide as two figures need, however large the letters are.
    val number = 32.dp * wordScale().coerceAtLeast(1f)
    val scroll = rememberScrollState()
    val active = book.chapters.getOrNull(chapter)?.id
    val here = section ?: active
    val follow = remember { BringIntoViewRequester() }
    LaunchedEffect(if (query.isBlank()) here else null, query) {
        if (query.isNotBlank() || here == null) scroll.scrollTo(0)
        else {
            // Wait for the new chapter to expand before asking the rail to follow the reading position.
            withFrameNanos { }
            follow.bringIntoView()
        }
    }
    fun go(id: String) {
        query = ""
        focus.clearFocus()
        jump(id)
    }
    val submit = {
        if (query.isNotBlank()) entries.firstOrNull { it.match }?.let { go(it.id) }
        Unit
    }
    Column(Modifier.fillMaxSize().onPreviewKeyEvent { e ->
        if (e.type == KeyEventType.KeyDown && e.key == Key.Escape && query.isNotEmpty()) {
            query = ""
            true
        } else false
    }) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Field(
                query, { query = it }, Modifier.weight(1f).semantics { contentDescription = "Search guide text, titles and cards" },
                placeholder = "Search guide", onSubmit = submit, imeAction = ImeAction.Search, onImeSearch = submit,
            )
            if (query.isEmpty()) Action("Cover", { go("cover/head") }, goes = true)
            else Action("Clear", { query = "" })
        }
        Box(Modifier.weight(1f).fillMaxWidth().padding(top = 12.dp)) {
            Column(Modifier.fillMaxWidth().verticalScroll(scroll).padding(end = 12.dp, bottom = 24.dp)) {
                if (entries.isEmpty()) Words("No matches", quiet = true)
                entries.forEachIndexed { i, entry ->
                    key(entry.id) {
                        if (entry.part.isNotEmpty()) {
                            Words(entry.part, Modifier.padding(top = if (i == 0) 0.dp else 24.dp, bottom = 8.dp)
                                .semantics { heading() }, medium = true)
                        }
                        val isCurrent = entry.id == active || entry.id == here
                        val tracked = if (query.isBlank() && entry.id == here) Modifier.bringIntoViewRequester(follow) else Modifier
                        var focused by remember { mutableStateOf(false) }
                        Row(
                            Modifier.fillMaxWidth().then(tracked)
                                .onFocusChanged { focused = it.isFocused }
                                .cursorPointer().muClickable(role = Role.Button) { go(entry.id) }
                                .semantics { selected = isCurrent }
                                .heightIn(min = if (LocalTouchFirst.current) 48.dp else if (entry.section) 32.dp else 40.dp)
                                .padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.Start,
                        ) {
                            val medium = isCurrent || focused
                            val quiet = !medium && (entry.section || !entry.match)
                            Words(entry.number?.toString()?.padStart(2, '0').orEmpty(), Modifier.width(number), medium = medium, quiet = quiet)
                            Column(Modifier.weight(1f)) {
                                Words(entry.text, medium = medium, quiet = quiet && entry.excerpt.isEmpty())
                                if (entry.excerpt.isNotEmpty()) Words(entry.excerpt, quiet = true, maxLines = 2)
                            }
                        }
                    }
                }
                // Keep status and recovery controls together below the index, away from all navigation targets.
                Box(Modifier.fillMaxWidth().padding(top = 32.dp)) { sync() }
            }
            ScrollbarFor(scroll)
        }
    }
}

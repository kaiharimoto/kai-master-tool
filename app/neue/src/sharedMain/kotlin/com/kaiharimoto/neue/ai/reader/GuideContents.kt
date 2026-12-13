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
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable

/** Reserve the rail once per window size so an arriving or dismissed rail never reflows the chapters. */
internal fun guideRailRoom(width: Float): Float =
    if (width < 1000f) 0f else minOf(width - BookGrid.DESK.width, 320f)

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
)

/** Show the current chapter's sections while reading. A search reaches all sections, with their parent for context. */
internal fun guideTitles(book: GuideBook, glossary: Boolean, chapter: Int, query: String): List<GuideTitle> {
    val terms = query.trim().split(Regex("""\s+""")).filter { it.isNotBlank() }
    fun matches(title: String) = terms.all { title.contains(it, ignoreCase = true) }
    return buildList {
        book.chapters.forEachIndexed { i, ch ->
            val direct = matches(ch.title)
            val sections = when {
                terms.isNotEmpty() -> ch.sections.filter { section ->
                    // A query can qualify a section with its chapter, e.g. “second Arias”.
                    if (direct) matches(section.title) else terms.all {
                        ch.title.contains(it, ignoreCase = true) || section.title.contains(it, ignoreCase = true)
                    }
                }
                chapter == i -> ch.sections
                else -> emptyList()
            }
            if (direct || sections.isNotEmpty()) {
                add(GuideTitle(ch.id, ch.title, i + 1, match = direct))
                sections.forEach { add(GuideTitle(it.id, it.title, section = true)) }
            }
        }
        if (glossary && matches("Glossary")) add(GuideTitle(BookFlow.GLOSSARY, "Glossary"))
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun GuideContents(
    book: GuideBook, glossary: Boolean, chapter: Int, section: String?, jump: (String) -> Unit, sync: @Composable () -> Unit,
) {
    var query by remember { mutableStateOf("") }
    val entries = remember(book, glossary, chapter, query) { guideTitles(book, glossary, chapter, query) }
    val focus = LocalFocusManager.current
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
                query, { query = it }, Modifier.weight(1f).semantics { contentDescription = "Search chapter and section titles" },
                placeholder = "Find a title", onSubmit = submit, imeAction = ImeAction.Search, onImeSearch = submit,
            )
            if (query.isEmpty()) Action("Cover", { go("cover/head") }, goes = true)
            else Action("Clear", { query = "" })
        }
        Box(Modifier.weight(1f).fillMaxWidth().padding(top = 12.dp)) {
            Column(Modifier.fillMaxWidth().verticalScroll(scroll).padding(end = 12.dp, bottom = 24.dp)) {
                if (entries.isEmpty()) Words("No matching titles", quiet = true)
                entries.forEach { entry ->
                    key(entry.id) {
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
                            Words(entry.number?.toString()?.padStart(2, '0').orEmpty(), Modifier.width(32.dp), medium = medium, quiet = quiet)
                            Words(entry.text, Modifier.weight(1f), medium = medium, quiet = quiet)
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

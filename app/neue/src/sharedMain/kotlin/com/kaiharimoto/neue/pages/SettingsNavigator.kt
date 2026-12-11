package com.kaiharimoto.neue.pages

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.settings.SettingsCatalog
import com.kaiharimoto.mastertool.core.settings.SettingsFamily
import com.kaiharimoto.mastertool.core.settings.SettingsMatch
import com.kaiharimoto.mastertool.core.settings.SettingsTopic
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTextFocus
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid

private class RequestedRow(val label: String) {
    var mounted by mutableStateOf(false)
}

private val LocalRequestedRow = staticCompositionLocalOf<RequestedRow?> { null }

/** Only the requested row becomes a focus stop. Reaching it never invokes its nested controls. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.settingsRowAnchor(label: String): Modifier {
    val request = LocalRequestedRow.current ?: return this
    if (!SettingsCatalog.matchesRow(request.label, label)) return this
    val focus = remember { FocusRequester() }
    val position = remember { BringIntoViewRequester() }
    DisposableEffect(request) {
        request.mounted = true
        onDispose { request.mounted = false }
    }
    LaunchedEffect(request) {
        withFrameNanos { }
        focus.requestFocus()
        position.bringIntoView()
    }
    return this.bringIntoViewRequester(position).focusRequester(focus).cursor(CursorMode.DEFAULT, showsWords = true)
        .semantics { contentDescription = label }.focusable()
}

@Composable
fun SettingsNavigator(
    available: Set<SettingsTopic>,
    registerBack: (((() -> Unit)?) -> Unit)? = null,
    rowAvailable: (SettingsTopic, String) -> Boolean = { _, _ -> true },
    content: @Composable (SettingsTopic) -> Unit,
) {
    val topics = remember(available) { SettingsTopic.entries.filter { it in available } }
    if (topics.isEmpty()) {
        Words("No settings are available on this device.")
        return
    }
    var topicId by rememberSaveable { mutableStateOf(topics.first().name) }
    val topic = topics.firstOrNull { it.name == topicId } ?: topics.first()
    var familyId by rememberSaveable { mutableStateOf(topic.family.name) }
    var query by rememberSaveable { mutableStateOf("") }
    var pickingTopic by rememberSaveable { mutableStateOf(false) }
    var openedResult by rememberSaveable { mutableStateOf(false) }
    var resultRow by rememberSaveable { mutableStateOf<String?>(null) }
    var resultLabel by rememberSaveable { mutableStateOf("") }
    var focusResultAt by remember { mutableStateOf<Int?>(null) }
    var focusDetail by remember { mutableStateOf(true) }
    val searching = query.isNotBlank() && !openedResult
    val matches = remember(query, available) { SettingsCatalog.search(query, available) }
    val results = matches.filter { match -> match.row?.let { rowAvailable(match.topic, it) } ?: true }
    val resultScroll = key(query) { rememberLazyListState() }
    val searchFocus = remember { FocusRequester() }
    val typing = LocalTextFocus.current

    fun changeQuery(text: String) {
        query = text
        openedResult = false
        pickingTopic = false
        focusResultAt = null
        focusDetail = false
        resultRow = null
        resultLabel = ""
    }
    fun selectTopic(next: SettingsTopic) {
        changeQuery("")
        topicId = next.name
        familyId = next.family.name
        focusDetail = true
    }
    LaunchedEffect(topics, topicId) {
        if (topics.none { it.name == topicId }) selectTopic(topics.first())
    }
    fun selectResult(match: SettingsMatch) {
        topicId = match.topic.name
        familyId = match.topic.family.name
        resultLabel = match.label
        resultRow = match.row
        pickingTopic = false
        focusResultAt = null
        focusDetail = false
        openedResult = true
    }
    fun back() {
        when {
            pickingTopic -> pickingTopic = false
            openedResult -> {
                openedResult = false
                focusResultAt = results.indexOfFirst {
                    it.topic == topic && it.label == resultLabel && it.row == resultRow
                }.takeIf { it >= 0 }
            }
            else -> changeQuery("")
        }
    }
    val hasBack = pickingTopic || openedResult || searching
    val currentBack by rememberUpdatedState { back() }
    DisposableEffect(registerBack, hasBack) {
        if (hasBack) registerBack?.invoke { currentBack() }
        onDispose { if (hasBack) registerBack?.invoke(null) }
    }

    BoxWithConstraints(Modifier.fillMaxSize().onPreviewKeyEvent { e ->
        if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        val find = !e.isAltPressed && !e.isShiftPressed &&
            ((e.key == Key.F && (e.isCtrlPressed || e.isMetaPressed)) ||
                (e.key == Key.Slash && !e.isCtrlPressed && !e.isMetaPressed && typing?.any != true))
        when {
            find -> { searchFocus.requestFocus(); true }
            e.key == Key.Escape && hasBack -> { back(); true }
            else -> false
        }
    }) {
        val compact = LocalPhone.current || maxWidth < 800.dp
        LaunchedEffect(compact) { if (!compact) pickingTopic = false }
        val margin = if (compact) NuGrid.phoneMargin else NuGrid.margin
        // The two setting blocks in board 03. At 1920 the right numeral is at 936;
        // at a laptop width it moves onto the fifth module, leaving room for the choices.
        val navWidth = when {
            maxWidth >= 1680.dp -> NuGrid.span(8) - NuGrid.pane * 2
            maxWidth >= 1200.dp -> NuGrid.span(4) - NuGrid.gutter
            else -> NuGrid.span(2)
        }
        val wide = !compact && maxWidth >= 1200.dp
        val sectionInset = when {
            wide -> NuGrid.module + NuGrid.gutter
            compact -> (maxWidth - margin * 2 + NuGrid.unit * 2) / 6
            else -> NuGrid.pane
        }
        val navScroll = rememberScrollState()
        val searchField: @Composable () -> Unit = {
            Field(
                if (openedResult) "" else query, ::changeQuery,
                Modifier.fillMaxWidth().onPreviewKeyEvent { e ->
                    if (e.type == KeyEventType.KeyDown && e.key == Key.DirectionDown && searching &&
                        !pickingTopic && results.isNotEmpty()) {
                        focusResultAt = 0
                        true
                    } else false
                },
                label = "Find a setting", placeholder = "Name or task", focusRequester = searchFocus,
                onSubmit = { if (searching) results.firstOrNull()?.let(::selectResult) },
            )
        }
        val index: @Composable () -> Unit = {
            SettingsIndex(topics, familyId, topic, searching, wide,
                { familyId = it.name }, ::selectTopic)
        }
        val body: @Composable () -> Unit = {
            if (searching) {
                Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Title("Search results", Modifier.weight(1f).semantics { heading() })
                        Action("Clear", { changeQuery(""); searchFocus.requestFocus() })
                    }
                    val count = results.size
                    val noun = if (count == 1) "setting" else "settings"
                    Label(if (count == 0) "No settings match “$query”." else "$count matching $noun",
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite }, maxLines = 3)
                    if (count == 0) Words("Try a setting name or a task such as “restore”.", quiet = true)
                    SettingsResults(results, resultScroll, focusResultAt, { focusResultAt = null }, ::selectResult)
                }
            } else key(topic) {
                SettingsDetail(topic, openedResult, resultRow, resultLabel, query, sectionInset, wide, focusDetail,
                    { focusDetail = false }, ::back, content)
            }
        }
        val page = Modifier.fillMaxSize().padding(horizontal = margin, vertical = NuGrid.gutter)
        if (compact) {
            Column(page, verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                    Box(Modifier.weight(1f)) { searchField() }
                    Action(if (pickingTopic) "Done" else "Topics", { pickingTopic = !pickingTopic }, opens = !pickingTopic)
                }
                if (pickingTopic) Column(Modifier.weight(1f).verticalScroll(navScroll)) { index() }
                else Box(Modifier.weight(1f)) { body() }
            }
        } else {
            Row(page, horizontalArrangement = Arrangement.spacedBy(NuGrid.pane)) {
                Column(Modifier.width(navWidth), verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                    Box(Modifier.padding(start = if (wide) sectionInset else 0.dp).widthIn(max = NuGrid.span(2))) {
                        searchField()
                    }
                    Column(Modifier.weight(1f).verticalScroll(navScroll)) { index() }
                }
                Box(Modifier.weight(1f)) { body() }
            }
        }
    }
}

@Composable
private fun SettingsIndex(
    topics: List<SettingsTopic>, expanded: String, current: SettingsTopic, searching: Boolean, wide: Boolean,
    expand: (SettingsFamily) -> Unit, open: (SettingsTopic) -> Unit,
) {
    for (family in SettingsFamily.entries) {
        val children = topics.filter { it.family == family }
        if (children.isEmpty()) continue
        val chosen = expanded == family.name
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
            Label((family.ordinal + 1).toString().padStart(2, '0'),
                Modifier.width(if (wide) NuGrid.module else NuGrid.gutter), quiet = !chosen)
            Action(family.title, { expand(family) }, Modifier.flushStart(), toggled = chosen)
        }
        if (chosen) Column(Modifier.padding(start = if (wide) NuGrid.module + NuGrid.gutter else NuGrid.pane,
            bottom = NuGrid.gutter)) {
            children.forEach { next ->
                Action(next.title, { open(next) }, Modifier.flushStart(), toggled = !searching && next == current, goes = next != current)
            }
        }
    }
}

@Composable
private fun SettingsResults(
    matches: List<SettingsMatch>, scroll: LazyListState, focusAt: Int?,
    restored: () -> Unit, open: (SettingsMatch) -> Unit,
) {
    val touch = LocalTouchFirst.current
    LaunchedEffect(focusAt) {
        if (focusAt != null && focusAt in matches.indices) {
            withFrameNanos { }
            if (scroll.layoutInfo.visibleItemsInfo.none { it.index == focusAt }) scroll.scrollToItem(focusAt)
        }
    }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state = scroll, verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            itemsIndexed(matches) { i, match ->
                val focus = remember { FocusRequester() }
                if (focusAt == i) {
                    LaunchedEffect(match) { focus.requestFocus(); restored() }
                }
                Column(
                    Modifier.fillMaxWidth().heightIn(min = if (touch) 48.dp else NuGrid.line)
                        .focusRequester(focus).cursorPointer(caption = "Open " + match.label, showsWords = true)
                        .muClickable(role = Role.Button, onClick = { open(match) }),
                ) {
                    Words(match.label)
                    Label(match.topic.family.title + " · " + match.topic.title, quiet = true, maxLines = 2)
                }
            }
        }
        ScrollbarFor(scroll)
    }
}

@Composable
private fun SettingsDetail(
    topic: SettingsTopic, openedResult: Boolean, row: String?, label: String, query: String,
    sectionInset: Dp, wide: Boolean, focusDetail: Boolean,
    didFocus: () -> Unit, back: () -> Unit, content: @Composable (SettingsTopic) -> Unit,
) {
    val request = remember(openedResult, row) { row?.takeIf { openedResult }?.let(::RequestedRow) }
    val scroll = rememberScrollState()
    val headingFocus = remember { FocusRequester() }
    var laidOut by remember(request) { mutableStateOf(false) }
    LaunchedEffect(request, openedResult, focusDetail) {
        if (openedResult || focusDetail) {
            withFrameNanos { }
            laidOut = true
            if (request?.mounted != true) headingFocus.requestFocus()
            if (focusDetail) didFocus()
        }
    }
    Column(Modifier.fillMaxSize()) {
        if (openedResult) Action("Back to results", back, Modifier.flushStart(), caption = "Return to results for $query")
        Box(Modifier.weight(1f)) {
            Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(bottom = NuGrid.line * 2)) {
                Row {
                    Label((topic.family.ordinal + 1).toString().padStart(2, '0'), Modifier.width(sectionInset), quiet = true)
                    Column {
                        Label(topic.family.title)
                        Title(topic.title, Modifier.focusRequester(headingFocus).cursor(CursorMode.DEFAULT, showsWords = true)
                            .semantics { heading() }.focusable(), maxLines = 2)
                        if (laidOut && request != null && !request.mounted) {
                            Words("“$label” is unavailable with the current setup.", quiet = true,
                                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                        }
                    }
                }
                Column(Modifier.fillMaxWidth().padding(start = if (wide) sectionInset else 0.dp, top = NuGrid.line)) {
                    CompositionLocalProvider(LocalRequestedRow provides request) { content(topic) }
                }
            }
            ScrollbarFor(scroll)
        }
    }
}

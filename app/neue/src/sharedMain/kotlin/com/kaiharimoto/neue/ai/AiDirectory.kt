package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.Role as UiRole
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiModes
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import java.time.Instant
import java.time.ZoneId
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

internal enum class DirectoryScope(val label: String) { ALL("All"), TOOLS("Tools"), CONVERSATIONS("Conversations") }

internal class AiDirectoryState {
    var query by mutableStateOf("")
    var scope by mutableStateOf(DirectoryScope.ALL)
    var previewId by mutableStateOf<String?>(null)
    var selected by mutableStateOf(-1)

    fun reset() {
        query = ""
        scope = DirectoryScope.ALL
        previewId = null
        selected = -1
    }
}

internal data class DirectoryRow(
    val id: String,
    val section: String,
    val title: String,
    val detail: String,
    val aliases: String = "",
    val enabled: Boolean = true,
    val choose: () -> Unit,
)

internal class DirectoryQuery(text: String) {
    private val terms = text.trim().split(Regex("\\s+")).filter(String::isNotBlank)
    val empty get() = terms.isEmpty()

    fun matches(text: String): Boolean = terms.all { text.contains(it, ignoreCase = true) }
    fun matches(row: DirectoryRow): Boolean = matches("${row.title} ${row.detail} ${row.aliases} ${row.section}")

    fun excerpt(text: String): String {
        val at = terms.minOfOrNull { text.indexOf(it, ignoreCase = true).let { pos -> if (pos < 0) text.length else pos } } ?: 0
        val start = (at - 40).coerceAtLeast(0)
        return (if (start > 0) "…" else "") + text.drop(start).take(150).trim() + (if (text.length > start + 150) "…" else "")
    }
}

internal fun AiState.directoryTools(): List<DirectoryRow> = buildList {
    fun tool(name: String, section: String, detail: String, aliases: String = "", enabled: Boolean = true, action: () -> Unit) {
        add(DirectoryRow(name, section, name, detail, aliases, enabled, action))
    }
    if (wizardOpen) {
        tool("Back to the conversation", "Chat", "Return to the composer", "cancel setup") {
            wizardOpen = false
            leaveDirectory()
        }
    } else {
        tool("New conversation", "Chat", when {
            running -> "Available when the current answer is finished"
            !configured -> "Set up a connection first"
            else -> "Start a fresh chat with your current memory"
        }, "new chat start", enabled = configured && !running) { newChat() }
        if (crews.here && configured) {
            tool("Start a Swarm", "Run", "Agents working at once, within a budget you set", "crew parallel team workers budgets") { crewStartOpen = true }
        }
        if (h.seminars.canRecord) {
            val recording = h.seminarRecording
            tool(if (recording) "Stop seminar" else "Record a seminar", "Teach",
                if (recording) "Finish and keep this recording" else "Talk through the deck and play it",
                "teach record audio", action = { if (h.seminars.recording) h.seminars.stop() else h.seminars.asking = true })
        }
        if (configured && !tuning && AiState.PHASE >= 3) {
            tool("Teach this deck", "Teach", "Teach Ai the open deck or let it study", "training tuning tutor") { askTune() }
            tool("About you", "Teach", "Learn about you and keep your profile", "interview profile") { profileAsk = true }
        }
        tool("Read the deck guide", "Read", "Open the player’s guide for the current deck", "guide reader book handbook player's reader's reader’s") { openBook() }
        if (h.seminars.canRecord) {
            tool("Read past seminars", "Read", "Read the seminars you recorded", "recordings recorded lessons") { h.seminars.listOpen = true }
        }
        tool(if (memoryOpen == null) "Read ${name}’s memory" else "Close the brain", "Read", "What ${name} knows and how it thinks", "brain memory notes knowledge") {
            memoryOpen = if (memoryOpen == null) "USER.md" else null
        }
        if (configured) {
            tool("Model settings", "Connect", "Change the model, effort and connection settings", "provider quick settings") { quickOpen = true }
            if (session?.turns?.isNotEmpty() == true) {
                tool("Context", "Connect", "See what fills the model’s window", "token usage budget") { contextOpen = true }
            }
        }
        tool("Set up a connection", "Connect", "Connect ${name} to a model", "setup provider connection") { openWizard() }
    }
    tool("Close", "Panel", "Close the Ai panel", "dismiss hide") {
        leaveDirectory()
        setOpen(false)
    }
}

/** Match the speakers shown in the transcript without indexing tool payloads or the hidden deck context. */
private fun ChatTurn.directoryWords(): String = when {
    role == Role.ASSISTANT -> text
    by == OperatorWords.BY || OperatorWords.isLed(text) -> text.removePrefix(OperatorWords.LEAD)
    by == CrewCarryOn.BY -> text.removePrefix(CrewCarryOn.LEAD)
    by == Schedules.BY || by == AiCue.BY -> text
    else -> personText
}

private fun ChatTurn.speaker(aiName: String): String = when {
    role == Role.ASSISTANT -> aiName
    by == OperatorWords.BY || OperatorWords.isLed(text) -> "Claude"
    by == Schedules.BY -> "Scheduled"
    by == CrewCarryOn.BY || by == AiCue.BY -> "The app"
    else -> "You"
}

internal data class ConversationHit(val summary: SessionSummary, val excerpt: String? = null)

/** A blank query and a matching title need only the summary cache. Full text is read one local file at a time. */
internal suspend fun findConversations(
    summaries: List<SessionSummary>,
    query: DirectoryQuery,
    load: (String) -> AiSession?,
): List<ConversationHit> = buildList {
    for (s in summaries) {
        currentCoroutineContext().ensureActive()
        if (query.empty || query.matches(s.title.ifBlank { "Untitled" })) {
            add(ConversationHit(s))
        } else {
            val text = load(s.id)?.turns?.asSequence()?.map(ChatTurn::directoryWords)
                ?.firstOrNull { it.isNotBlank() && query.matches("${s.title} $it") }
            if (text != null) add(ConversationHit(s, query.excerpt(text)))
        }
    }
}

@Composable
internal fun AiDirectory(ai: AiState, modifier: Modifier = Modifier) {
    val directory = ai.directory
    DisposableEffect(ai) {
        val back = ai::backFromDirectory
        ai.moreBack = back
        onDispose { if (ai.moreBack === back) ai.moreBack = null }
    }
    val preview = directory.previewId
    Column(modifier.padding(horizontal = NuGrid.gutter), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Title("More...", Modifier.weight(1f))
            Action(when {
                preview != null -> "Back to results"
                ai.wizardOpen -> "Back to setup"
                else -> "Back to chat"
            }, ai::backFromDirectory)
        }
        if (preview != null) {
            ConversationPreview(ai, preview)
        } else {
            DirectoryList(ai)
        }
    }
}

@Composable
private fun DirectoryList(ai: AiState) {
    val directory = ai.directory
    val scope = directory.scope
    val query = remember(directory.query) { DirectoryQuery(directory.query) }
    val active = ai.session?.takeIf { it.turns.isNotEmpty() }
    val includeHistory = !ai.wizardOpen && scope != DirectoryScope.TOOLS
    var hits by remember(query, includeHistory, ai.sessionsRevision) { mutableStateOf<List<ConversationHit>?>(null) }
    LaunchedEffect(includeHistory, query, ai.sessionsRevision, active) {
        if (!includeHistory) return@LaunchedEffect
        if (!query.empty) delay(140)
        hits = withContext(Dispatchers.IO) {
            val disk = ai.files.summaries()
            val summaries = if (active == null) disk else
                (listOf(SessionSummary.of(active)) + disk.filter { it.id != active.id }).sortedByDescending { it.updatedAt }
            findConversations(summaries, query) { id -> active?.takeIf { it.id == id } ?: ai.files.loadSession(id) }
        }
    }
    val rows = buildList {
        if (scope != DirectoryScope.CONVERSATIONS) addAll(ai.directoryTools().filter(query::matches))
        if (includeHistory) for (hit in hits.orEmpty()) {
            val s = hit.summary
            val date = Instant.ofEpochMilli(s.updatedAt).atZone(ZoneId.systemDefault()).toLocalDate()
            val modeName = when (s.mode) {
                AiSession.MODE_TUNE -> "Fine Tuning"
                AiSession.MODE_MATCH -> "Ai vs Ai"
                else -> AiModes.of(s.mode).heading
            }
            val mode = modeName?.let { " · $it" }.orEmpty()
            val detail = hit.excerpt ?: "$date$mode · ${s.messages} messages"
            add(DirectoryRow("session/${s.id}", "Conversations", s.title.ifBlank { "Untitled" }, detail) { directory.previewId = s.id })
        }
    }
    // What agents of a conversation since deleted wrote, and waits for the person still.
    val left by produceState(emptyList<String>(), includeHistory, query, ai.sessionsRevision, ai.crews.reviews.revision) {
        value = if (includeHistory && query.empty) withContext(Dispatchers.IO) { ai.crews.reviews.leftBehind() } else emptyList()
    }
    val list = rememberLazyListState()
    val focus = remember { FocusRequester() }
    val keyboard = LocalHardwareKeyboard.current
    LaunchedEffect(Unit) { if (keyboard) focus.requestFocus() }
    LaunchedEffect(directory.selected, rows.size) {
        if (directory.selected in rows.indices) list.scrollToItem(directory.selected + left.size)
    }
    LaunchedEffect(query, scope) { if (directory.selected < 0 && list.firstVisibleItemIndex > 0) list.scrollToItem(0) }
    fun choose() {
        rows.getOrNull(directory.selected.coerceAtLeast(0))?.takeIf { it.enabled }?.choose?.invoke()
    }
    Field(directory.query, { directory.query = it; directory.selected = -1 },
        Modifier.fillMaxWidth().onPreviewKeyEvent { e ->
            if (e.type != KeyEventType.KeyDown || rows.isEmpty()) return@onPreviewKeyEvent false
            when (e.key) {
                Key.DirectionDown -> { directory.selected = (directory.selected + 1).coerceAtMost(rows.lastIndex); true }
                Key.DirectionUp -> { directory.selected = (directory.selected - 1).coerceAtLeast(0); true }
                Key.Enter, Key.NumPadEnter -> { choose(); true }
                else -> false
            }
        },
        placeholder = if (ai.wizardOpen) "Search tools" else "Search tools and conversations",
        focusRequester = focus, onSubmit = ::choose, imeAction = ImeAction.Search,
    )
    if (!ai.wizardOpen) Row(verticalAlignment = Alignment.CenterVertically) {
        DirectoryScope.entries.forEach { item ->
            Action(item.label, { directory.scope = item; directory.selected = -1 }, toggled = scope == item)
        }
    }
    if (rows.isEmpty()) {
        Words(when {
            includeHistory && hits == null -> "Looking for conversations…"
            query.empty && scope == DirectoryScope.CONVERSATIONS -> "No conversations yet."
            else -> "No results."
        }, quiet = true)
        if (!query.empty) Action("Clear search", { directory.query = ""; directory.selected = -1 })
    }
    LazyColumn(Modifier.fillMaxSize(), state = list) {
        items(left, key = { "left/$it" }) { conversation ->
            Label("From a deleted conversation", Modifier.padding(top = 8.dp), quiet = true)
            CrewReviewRows(ai, conversation)
        }
        itemsIndexed(rows, key = { _, row -> row.id }) { i, row ->
            if (i == 0 || rows[i - 1].section != row.section) Label(row.section, Modifier.padding(top = 8.dp), quiet = true)
            Column(
                Modifier.fillMaxWidth().cursorPointer(caption = row.title)
                    .muClickable(enabled = row.enabled, role = UiRole.Button) { directory.selected = i; row.choose() }
                    .padding(vertical = 6.dp),
            ) {
                Words(row.title, medium = i == directory.selected, quiet = !row.enabled)
                Words(row.detail, quiet = true)
            }
        }
    }
}

@Composable
private fun ConversationPreview(ai: AiState, id: String) {
    val active = ai.session?.takeIf { it.id == id }
    var session by remember(id) { mutableStateOf(active) }
    var loaded by remember(id) { mutableStateOf(false) }
    var confirming by remember(id) { mutableStateOf(false) }
    LaunchedEffect(id, active) {
        session = active ?: withContext(Dispatchers.IO) { ai.files.loadSession(id) }
        loaded = true
    }
    val s = session
    if (s == null) {
        Words(if (loaded) "This conversation is no longer available." else "Opening conversation…", quiet = true)
        return
    }
    Title(s.title.ifBlank { "Untitled" }, maxLines = 2)
    if (s.mode == AiSession.MODE_MATCH) {
        Words("Ai vs Ai. Sending a message starts a new conversation.", quiet = true)
    } else if (s.connection != ai.prefs.connection?.id) {
        Words("Saved on another connection. Sending here starts a new conversation.", quiet = true)
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (confirming) {
            Action("Keep", { confirming = false })
            Action("Delete", { ai.delete(id); ai.directory.previewId = null }, primary = true)
        } else {
            Action("Open conversation", { ai.open(id) }, enabled = !ai.running, reason = "Answering", primary = true)
            Action("Delete", { confirming = true }, enabled = !(active != null && ai.running), reason = "Answering", opens = true)
        }
    }
    val turns = remember(s.turns, ai.name) { s.turns.mapNotNull { t ->
        val words = t.directoryWords().ifBlank { if (t.images.isNotEmpty()) "Picture" else "" }
        if (words.isBlank()) null else t.speaker(ai.name) to words
    } }
    val query = remember(ai.directory.query) { DirectoryQuery(ai.directory.query) }
    val first = if (query.matches(s.title)) 0 else turns.indexOfFirst { query.matches("${s.title} ${it.second}") }.coerceAtLeast(0)
    val list = rememberLazyListState(initialFirstVisibleItemIndex = first)
    LazyColumn(Modifier.fillMaxSize(), state = list, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(turns) { (by, words) ->
            Column {
                Label(by, quiet = true)
                Words(words)
            }
        }
    }
}

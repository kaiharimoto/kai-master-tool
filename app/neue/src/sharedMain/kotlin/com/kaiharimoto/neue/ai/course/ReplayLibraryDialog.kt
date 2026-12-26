package com.kaiharimoto.neue.ai.course

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.course.ReplayReading
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.orSaid
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The replay library (1.1.51): every DuelingBook replay kept on this computer — the courses' and the person's own — found
 * by player, card or course, and read here turn by turn beside the study's notes, without opening DuelingBook. A replay
 * is added by its address. Ink only: the list on the left, the duel on the right; stacked on a phone.
 */
@Composable
fun ReplayLibraryDialog(ai: AiState, play: (ReplayLibrary.Entry, Int) -> Unit) {
    val shelf = ai.replays
    if (!shelf.open) return
    var query by remember { mutableStateOf("") }
    var address by remember { mutableStateOf("") }
    var chosen by remember { mutableStateOf<String?>(null) }
    // Read off the frame thread: the courses' records, and every replay parsed for a card search.
    val all by produceState(emptyList<ReplayLibrary.Entry>(), shelf.version) { value = withContext(Dispatchers.IO) { shelf.entries() } }
    val shown by produceState(all, all, query) { value = withContext(Dispatchers.IO) { shelf.search(all, query) } }
    val portrait = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.width.toDp() } < 720.dp
    NuDialog(
        title = "Replays",
        onDismiss = { shelf.open = false },
        width = 1180.dp,
        description = "Every DuelingBook replay kept on this computer: ${all.size}. Read here, never from DuelingBook again.",
        scrolls = false,
        // On an upright phone the shelf stands over the replay read.
        least = if (portrait) 600.dp else 300.dp,
        footer = { Action("Close", { shelf.open = false }) },
    ) {
        // Two fields with their labels (§6.11), the add beside its field at the foot of the line.
        val find: @Composable (Modifier) -> Unit = { m -> Field(query, { query = it }, m, label = "Find", placeholder = "A player, a card, a course") }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            // A narrow phone has no room for both boxes on a line.
            val stacks = maxWidth < 360.dp * LocalDensity.current.fontScale
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
                if (stacks) find(Modifier.fillMaxWidth())
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter), verticalAlignment = Alignment.Bottom) {
                    if (!stacks) find(Modifier.weight(1f))
                    Field(address, { address = it }, Modifier.weight(1f), label = "Add a replay", placeholder = "Its DuelingBook address", onSubmit = { shelf.add(address); address = "" })
                    Action(
                        if (shelf.adding != null) "Adding…" else "Add the replay", { shelf.add(address); address = "" },
                        enabled = address.isNotBlank() && shelf.adding == null && !ai.courses.running,
                        reason = if (ai.courses.running) "A course is being studied in the browser: pause it first" else "Paste a replay's address first",
                    )
                }
            }
        }
        shelf.said?.let { Words(it, Modifier.padding(top = NuGrid.unit * 2)) }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val wide = maxWidth >= 720.dp
            val pick = shown.firstOrNull { it.id == chosen } ?: all.firstOrNull { it.id == chosen }
            if (wide) {
                Row(Modifier.fillMaxWidth().padding(top = NuGrid.line).heightIn(max = 600.dp), horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter * 2)) {
                    Column(Modifier.weight(0.9f)) { Shelf(shown, chosen) { chosen = it } }
                    Column(Modifier.weight(1.6f)) { Reader(ai, pick, play) }
                }
            } else {
                Column(Modifier.fillMaxWidth().padding(top = NuGrid.line).heightIn(max = 900.dp), verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                    Column(Modifier.heightIn(max = 280.dp)) { Shelf(shown, chosen) { chosen = it } }
                    Column(Modifier.weight(1f, fill = false)) { Reader(ai, pick, play) }
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.Shelf(entries: List<ReplayLibrary.Entry>, chosen: String?, choose: (String) -> Unit) {
    if (entries.isEmpty()) {
        Words("No replay yet. A course's replays come in as its study reads them; add any other by its address above.", quiet = true)
        return
    }
    LazyColumn(Modifier.weight(1f, fill = false), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        items(entries, key = { it.id }) { e ->
            // A replay is its name and what it is; the one read in Medium (§6.14), no mark beside it.
            Column(
                Modifier.fillMaxWidth()
                    .cursorPointer(caption = if (e.id == chosen) null else "Read", label = e.label)
                    .muClickable(role = Role.Tab) { choose(e.id) }
                    .semantics { selected = e.id == chosen },
            ) {
                Words(e.label, medium = e.id == chosen, maxLines = 1)
                Words(
                    listOfNotNull(
                        e.games.takeIf { it > 0 }?.let { "$it game${if (it == 1) "" else "s"}" },
                        if (e.added) "added" + (if (e.note.isNotBlank()) " · ${e.note}" else "") else "${e.courseLabel} · replay ${e.n}, ch. ${e.chapter} · ${e.state}",
                        if (e.heldOut) "held out for Ai's exam" else null,
                    ).joinToString(" · "),
                    quiet = true,
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.Reader(ai: AiState, e: ReplayLibrary.Entry?, play: (ReplayLibrary.Entry, Int) -> Unit) {
    val shelf = ai.replays
    if (e == null) {
        Words("Choose a replay to read it: each game, turn by turn, with what the players said.", quiet = true)
        return
    }
    val reading by produceState<ReplayReading.Reading?>(null, e.id, shelf.version) { value = withContext(Dispatchers.IO) { shelf.replay(e)?.let { ReplayReading.of(it) } } }
    val notes by produceState<String?>(null, e.id, shelf.version) { value = withContext(Dispatchers.IO) { shelf.notes(e) } }
    var game by remember(e.id) { mutableIntStateOf(1) }
    var showNotes by remember(e.id) { mutableStateOf(false) }
    Label(e.label)
    val r = reading
    if (r == null) {
        Words("Reading it…", quiet = true)
        return
    }
    ReplayReading.results(r).takeIf { it.isNotEmpty() }?.let { Words(it.joinToString(" · ")) }
    r.cards.forEach { (player, played) ->
        if (played.isNotEmpty()) Words("$player played most: " + played.take(6).joinToString { (card, n) -> if (n > 1) "$card ×$n" else card })
    }
    // The games as words that stay on (§6.5 A), then what can be done with the one read; the first flush with the words.
    FlowRow(Modifier.flushStart().padding(top = NuGrid.unit * 2)) {
        r.games.forEach { g -> Action("Game ${g.n}", { game = g.n; showNotes = false }, toggled = !showNotes && game == g.n) }
        if (notes != null) Action("The study's notes", { showNotes = true }, toggled = showNotes)
        // The game on the Duel page's table, as our own replay (1.1.51): its place among the games where cards moved.
        val played = r.games.filter { g -> g.turns.any { t -> t.lines.any { !it.chat } } }
        val k = played.indexOfFirst { it.n == game }
        Action(
            if (played.size > 1 && k >= 0) "Play game ${k + 1} on the table" else "Play on the table", { play(e, k + 1) },
            // Never a held-out replay: branched into a what-if, Ai at the table would read the exam's duel (1.1.52).
            goes = true, enabled = !showNotes && k >= 0 && !e.heldOut,
            reason = if (e.heldOut) "Held out for Ai's exam: read it here, but it is not put on the table" else "Choose a game where cards were played",
        )
        Action("Open on DuelingBook", { Platform.browse(e.url) }, goes = true)
        if (e.added) Action("Remove", { ai.orSaid { shelf.remove(e) } })
    }
    if (showNotes) {
        LazyColumn(Modifier.weight(1f, fill = false)) { item { SelectionContainer { Words(notes.orEmpty()) } } }
        return
    }
    val turns = r.games.firstOrNull { it.n == game }?.turns.orEmpty()
    LazyColumn(Modifier.weight(1f, fill = false), verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
        items(turns) { t ->
            Column(Modifier.fillMaxWidth()) {
                Label(if (t.n == 0) "Before the first turn" else "Turn ${t.n} · ${t.player}", quiet = true)
                SelectionContainer {
                    Column {
                        t.lines.forEach { l ->
                            when {
                                l.chat -> Words("${l.who}: “${l.text}”")
                                l.phase -> Words(l.text, quiet = true)
                                else -> Words((if (l.who.isNotBlank() && l.who != t.player) "${l.who}: " else "") + l.text)
                            }
                        }
                    }
                }
            }
        }
    }
}

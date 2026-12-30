package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookReview
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepWords
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.shootout.lyingDown
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Ai's brain (1.0.54, kai: "I also want to be able to read Ai's brain (the MDs) and edit them in
 * app in the top bar … it'll be like looking into Ai"): every markdown file it thinks with — its
 * voice, what it knows about you, its own notes, each deck's guide and notes, each web's, the
 * skills it wrote — grouped down the left with how full each bounded one is, and on the right the
 * file read as a document or edited as text. The files are the memory: what is saved here is what
 * Ai reads next. Opened from the bar's Ai button, Settings, the palette, and each document.
 */
@Composable
fun MemoryDialog(ai: AiState) {
    val path = ai.memoryOpen ?: return
    val c = Nu.colors
    val stamp = remember { androidx.compose.runtime.mutableIntStateOf(0) }
    val groups = remember(stamp.intValue) { brainGroups(ai) }
    LaunchedEffect(Unit) { ai.deckNames = ai.h.webs.libraryDecks().associate { it.entry.id to it.entry.name } }
    // Read off the frame thread (1.1.11: a file has no cap, and a guide may be a megabyte): what was on disk when the file
    // was opened — a save is the person's change to it, never a copy over what Ai wrote since — parsed for reading.
    val file by androidx.compose.runtime.produceState<BrainFile?>(null, path, stamp.intValue) {
        value = withContext(Dispatchers.IO) { BrainFile.read(ai, path) }
    }
    // Never another file's text under this one's name while the new one is read.
    val loaded = file?.takeIf { it.path == path }
    var editing by remember(path) { mutableStateOf(false) }
    // Edit: the whole file, or — past [BrainFile.WHOLE] characters — one page of entries at a time.
    var page by remember(path) { mutableStateOf(0) }
    var text by remember(path, stamp.intValue, loaded, page) { mutableStateOf(loaded?.editText(page).orEmpty()) }
    var saved by remember(path, stamp.intValue, loaded, page) { mutableStateOf(true) }
    // Whether nothing typed is left to keep: what could not be saved stays on screen.
    fun save(): Boolean {
        val f = loaded ?: return true
        if (saved) return true
        ai.orSaid { ai.saveByHand(path, f.raw, f.withPage(page, text)) } ?: return false
        saved = true
        stamp.intValue++
        return true
    }
    // Leaving with words that could not be saved is stopped once, and said; pressed again, they are let go.
    var warned by remember(path, text) { mutableStateOf(false) }
    fun leaves(): Boolean = save() || warned.also { warned = true }
    // Moving to another file keeps what was typed: nothing is lost to a click.
    fun open(next: String) {
        if (leaves()) ai.memoryOpen = next
    }
    NuDialog(
        title = "${ai.name}'s brain",
        onDismiss = {
            if (leaves()) ai.memoryOpen = null
        },
        width = 1080.dp,
        scrolls = false,
        // On a phone held upright the files stand over the one read, and both need room; lying down they stand beside it.
        least = if (LocalPhone.current && !lyingDown(ai.h)) 300.dp else 180.dp,
        description = "The markdown ${ai.name} thinks with. Read it, or edit it: entries are the lines that start with a dash, and what you save is what it reads next.",
        footer = {
            if (path.startsWith("guides/")) {
                Action("View teaching notes", {
                    if (!leaves()) return@Action
                    val id = path.removePrefix("guides/").removeSuffix(".md")
                    ai.memoryOpen = null
                    ai.openGuideNotes(id, deckName(ai, id))
                }, opens = true)
            }
            if (path == "USER.md") {
                Action("Open as your profile", {
                    if (!leaves()) return@Action
                    ai.memoryOpen = null
                    ai.docOpen = LivingDoc.Profile
                }, opens = true)
            }
            Action("Close", { if (leaves()) ai.memoryOpen = null })
            Action(if (saved) "Saved" else "Save", { save() }, primary = true, enabled = !saved, reason = "Nothing changed")
        },
    ) {
        // A narrow or short window (a phone; the red team, 2026-10): the files stand above the file read, and the reader is
        // as tall as the window leaves it, never a fixed 460 dp that ran under the dialog's foot.
        BoxWithConstraints {
            // On a phone lying down they stand beside it: under them one line of the file was left to read (B1262).
            val lying = lyingDown(ai.h)
            val narrow = !lying && (LocalPhone.current || maxWidth < 600.dp)
            val listMax = if (narrow) minOf(maxHeight * .3f, 180.dp) else 520.dp
            // what stands over the reader: the files when stacked, the file's name and Read | Edit, a large file's page row
            val above = (if (narrow) listMax + 12.dp else 0.dp) + 58.dp + (if (editing && loaded?.paged == true) 42.dp else 0.dp)
            val pane = (maxHeight - above).coerceIn(if (lying) 48.dp else 140.dp, 460.dp)
            // The files, by what they are.
            val list: @Composable (Modifier) -> Unit = { m ->
                // The files by what they are: each group's name in Label, a line above it; the open file in Medium (§6.5 A).
                Column(m.verticalScroll(rememberScrollState())) {
                    groups.forEachIndexed { g, (group, files) ->
                        Label(group, Modifier.padding(top = if (g == 0) 0.dp else NuGrid.line), quiet = true)
                        files.forEach { file -> BrainRow(ai, file, file == path) { open(file) } }
                    }
                }
            }
            val reader: @Composable (Modifier) -> Unit = { m ->
                Column(m, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Column(Modifier.weight(1f)) {
                            Title(label(ai, path))
                            Label(path + (loaded?.let { fullness(path, it) }?.let { " · $it" } ?: ""), quiet = true)
                        }
                        if (!path.startsWith("$BRAIN/")) Choice.row(editing, listOf(false, true), { if (it) "Edit" else "Read" }, { editing = it })
                    }
                    when {
                        path.startsWith("$BRAIN/") -> BrainPane(ai, path.removePrefix("$BRAIN/"), pane, narrow || lying)
                        loaded == null -> Box(Modifier.fillMaxWidth().height(pane)) { Words("Reading…", quiet = true) }
                        editing -> {
                            if (loaded.paged) {
                                // A very large file is edited a page of entries at a time; reading shows it whole.
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    val (from, to) = loaded.pageRange(page)
                                    Label("Entries ${from + 1}–$to of ${loaded.entryCount}", Modifier.weight(1f))
                                    Action("Previous", { if (leaves()) page-- }, enabled = page > 0, reason = "This is the first page")
                                    Action("Next", { if (leaves()) page++ }, enabled = page < loaded.pages - 1, reason = "This is the last page")
                                }
                            }
                            val source = remember { MutableInteractionSource() }
                            val focused by source.collectIsFocusedAsState()
                            val style = NuType.text(LocalNuFonts.current).copy(color = c.ink)
                            // A multi-line field (§6.11): no box; the caret is its one mark, its text flush with the title above.
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .height(pane)
                                    .cursor(CursorMode.TEXT, fontSize = style.fontSize, singleLine = false, focused = focused)
                                    .verticalScroll(rememberScrollState()),
                            ) {
                                BasicTextField(
                                    value = text,
                                    onValueChange = { text = it; saved = false },
                                    textStyle = style,
                                    cursorBrush = SolidColor(c.ink),
                                    interactionSource = source,
                                    modifier = Modifier.fillMaxWidth().reportsTextFocus(),
                                )
                            }
                        }
                        else -> {
                            // Read: the file as a document, the way the chat draws Ai's answers — every entry its own row of a
                            // lazy list, so a guide of thousands of entries scrolls as lightly as one of ten.
                            LazyColumn(
                                Modifier.fillMaxWidth().height(pane),
                                contentPadding = PaddingValues(vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                if (loaded.blocks.isEmpty()) item { Words("Empty: ${ai.name} writes here as it learns, or switch to Edit and write it yourself.", quiet = true) }
                                items(loaded.blocks.size) { i -> MarkdownBlock(ai, loaded.blocks[i]) }
                            }
                        }
                    }
                }
            }
            if (narrow) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    list(Modifier.fillMaxWidth().heightIn(max = listMax))
                    reader(Modifier.fillMaxWidth())
                }
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    list(Modifier.width(if (lying) 200.dp else 260.dp).heightIn(max = listMax))
                    reader(Modifier.weight(1f))
                }
            }
        }
    }
}

/**
 * A brain file as the dialog shows it (1.1.11), read and parsed off the frame thread: its text, its entries, and its
 * blocks one entry each, for a lazy list. Past [WHOLE] characters a memory file is edited a page of entries at a time.
 */
private class BrainFile(
    val path: String,
    /** What is on disk, or null when the file is not there yet. */
    val raw: String?,
    val text: String,
    /** The file's entries and preamble, for a memory file; null for the voice and skills. */
    val doc: MemoryDoc?,
    val blocks: List<Block>,
) {
    val entryCount: Int get() = doc?.entries?.size ?: 0
    val paged: Boolean get() = doc != null && text.length > WHOLE && entryCount > PAGE
    val pages: Int get() = if (!paged) 1 else (entryCount + PAGE - 1) / PAGE

    /** Page [page]'s entries: where it starts, and where the next does. */
    fun pageRange(page: Int): Pair<Int, Int> {
        val from = (page.coerceIn(0, pages - 1)) * PAGE
        return from to minOf(entryCount, from + PAGE)
    }

    /** What the editor holds on [page]: the whole file, or that page's entries as `- ` lines. */
    fun editText(page: Int): String {
        if (!paged) return text
        val (from, to) = pageRange(page)
        return doc!!.entries.subList(from, to).joinToString("\n") { "- $it" } + "\n"
    }

    /** The whole file with [page] edited to [edited]: the other pages and the heading as they were read. */
    fun withPage(page: Int, edited: String): String {
        if (!paged) return edited
        val (from, to) = pageRange(page)
        val d = doc!!
        val mine = AiMemory.parse(edited).let { it.preamble.filter(String::isNotBlank) + it.entries }
        return d.copy(entries = d.entries.subList(0, from) + mine + d.entries.subList(to, d.entries.size)).render()
    }

    companion object {
        /** Past this many characters a memory file is edited a page at a time: one text field never holds a megabyte. */
        const val WHOLE = 60_000

        /** Entries on a page. */
        const val PAGE = 200

        fun read(ai: AiState, path: String): BrainFile {
            val raw = ai.files.read(path)
            val text = raw ?: if (path == Persona.FILE) ai.files.soul(ai.name) else ""
            val memory = path.endsWith(".md") && path != Persona.FILE && !path.startsWith("skills/")
            val doc = if (memory) AiMemory.parse(text) else null
            // One block an entry: a list item is a row of its own, so the list is lazy all the way down.
            val blocks = ChatMarkdown.parse(text).flatMap { b ->
                when (b) {
                    is Block.Bullets -> b.items.map { Block.Bullets(listOf(it)) }
                    is Block.Numbered -> b.items.mapIndexed { i, item -> Block.Numbered(listOf(item), b.start + i) }
                    else -> listOf(b)
                }
            }
            return BrainFile(path, raw, text, doc, blocks)
        }
    }
}

/** The brain's files, grouped: who it is, you, its notes, then each deck's, each web's, its skills. */
private fun brainGroups(ai: AiState): List<Pair<String, List<String>>> {
    val root = ai.files.root
    fun list(dir: String, pattern: (java.io.File) -> Boolean = { it.extension == "md" }) =
        java.io.File(root, dir).listFiles()?.filter(pattern)?.sortedBy { it.name }?.map { it.relativeTo(root).invariantSeparatorsPath }.orEmpty()
    val skills = java.io.File(root, "skills").listFiles { f -> f.isDirectory }?.map { java.io.File(it, "SKILL.md") }?.filter { it.isFile }
        ?.sortedBy { it.path }?.map { it.relativeTo(root).invariantSeparatorsPath }.orEmpty()
    return listOf(
        "Who it is" to listOf(Persona.FILE),
        "You" to listOf("USER.md"),
        "Its own notes" to listOf("MEMORY.md"),
        // What it knows of each deck and how (W.1b): computed from its playbook and guide, read-only.
        "What it knows, checked" to byDeck(ai, (list("playbooks") { it.extension == "json" } + list("guides")).map { "$BRAIN/" + it.substringAfter('/').substringBefore('.') }.distinct()),
        "Deck guides" to byDeck(ai, list("guides")),
        "Deck notes" to byDeck(ai, list("decks")),
        "Webs" to list("webs"),
        "Skills it wrote" to skills,
    ).filter { it.second.isNotEmpty() }
}

/** How full a memory file is: the profile against its cap; the files with none (1.1.11) by their entries and size. */
private fun fullness(path: String, file: BrainFile): String? {
    val kind = MemoryKind.entries.firstOrNull { k ->
        if (k.file.contains("%s")) path.startsWith(k.file.substringBefore("%s")) else path == k.file
    } ?: return null
    val doc = file.doc ?: return null
    val used = doc.used
    if (!kind.bounded) {
        val size = if (used >= 1000) "${used / 1000}k characters" else "$used characters"
        return "${doc.entries.size} ${if (doc.entries.size == 1) "entry" else "entries"} · $size · no cap"
    }
    return "${used * 100 / kind.limit}% full"
}

@Composable
private fun BrainRow(ai: AiState, file: String, on: Boolean, onClick: () -> Unit) {
    // A file is its name on a line; the open one in Medium (§6.5 A). No fill, nothing on hover.
    val name = label(ai, file)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = NuGrid.line)
            .cursorPointer(caption = if (on) null else "Open", label = name, showsWords = true)
            .muClickable(role = Role.Tab, onClick = onClick)
            .semantics { selected = on },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(name, Modifier.weight(1f), medium = on, maxLines = 1)
    }
}

/** A deck's name for a guide or notes file, from the library as the app last read it. */
private fun deckName(ai: AiState, id: String): String =
    if (id == ai.h.builder.deckId) ai.h.builder.deckName else ai.deckNames[id] ?: "Deleted deck · ${id.take(4)}"

private fun known(ai: AiState, id: String) = id == ai.h.builder.deckId || id in ai.deckNames

/** A deck's files by its name, the decks no longer in the library last. */
private fun byDeck(ai: AiState, paths: List<String>): List<String> {
    fun id(path: String) = path.substringAfter('/').removeSuffix(".md")
    return paths.sortedWith(compareBy({ !known(ai, id(it)) }, { deckName(ai, id(it)).lowercase() }))
}

/** The pseudo-folder of the brain's computed view of a deck (W.1b): never a file on disk. */
private const val BRAIN = "brain"

/**
 * What Ai knows of a deck, and how (Phase W, W.1b): every playbook and guide entry with its state in words — checked,
 * stale, contradicted, shown, said, uncheckable — computed from the stores when it opens, off the frame thread; never
 * edited here. Only checked is proven.
 */
@Composable
private fun BrainPane(ai: AiState, deck: String, height: Dp, narrow: Boolean) {
    val scope = rememberCoroutineScope()
    // Sleep (W.3a): the latest sleep, its changes reviewed in place of the items; a change kept or undone reads the brain again.
    var version by remember(deck) { mutableStateOf(0) }
    var reviewing by remember(deck) { mutableStateOf(false) }
    var sleeping by remember(deck) { mutableStateOf(false) }
    var note by remember(deck) { mutableStateOf<String?>(null) }
    var aiMinutes by remember(deck) { mutableStateOf(ai.prefs.sleep.minutes.toString()) }
    var deepSaid by remember(deck) { mutableStateOf<String?>(null) }
    val items by androidx.compose.runtime.produceState<List<BrainItem>?>(null, deck, version) { value = ai.brainItems(deck) ?: emptyList() }
    // A Deep sleep waiting for its batch is looked at again each time this opens (W.3d): finished once the batch has ended.
    val sleep by androidx.compose.runtime.produceState<SleepRecord?>(null, deck, version) {
        value = withContext(Dispatchers.IO) { ai.sleeps(deck).firstOrNull() }
        value = runCatching { ai.sleepResume(deck) }.getOrNull() ?: value
    }
    val list = items
    Column(Modifier.fillMaxWidth().height(height), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        when {
            list == null -> Words("Reading…", quiet = true)
            list.isEmpty() -> Words("Nothing learned about this deck yet.", quiet = true)
            else -> {
                val counts = BrainItems.count(list)
                val over: @Composable () -> Unit = {
                    // Counts are shown, never typed: Label, in their row (§6.11).
                    Label(BrainState.entries.filter { counts.of(it) > 0 }.joinToString(" · ") { "${counts.of(it)} ${it.word}" })
                    Words("Only checked is proven: a run of the app proved it on the deck as it is. Said is ${ai.name}'s or a source's word.", quiet = true)
                    // Sleep's actions, the first flush with the words above (board `04-dialog`).
                    val actions: @Composable () -> Unit = {
                        Action(if (sleeping) "Sleeping…" else "Sleep", {
                            sleeping = true
                            scope.launch {
                                note = ai.sleepLight(deck).fold({ r -> SleepWords.summary(r) }, { it.message })
                                sleeping = false
                                reviewing = true
                                version++
                            }
                        }, enabled = !sleeping, reason = "Sleeping")
                        // With Ai (W.3c): its merges and distils for your review, within the minutes you give it, priced in the review.
                        Action("Sleep with Ai", {
                            sleeping = true
                            scope.launch {
                                note = ai.sleepWithAi(deck, aiMinutes.toIntOrNull() ?: 10).fold({ r -> SleepWords.summary(r) }, { it.message })
                                sleeping = false
                                reviewing = true
                                version++
                            }
                        }, enabled = !sleeping && ai.sleepConnection(ai.prefs.sleep) != null, reason = if (sleeping) "Sleeping" else "No connection for Sleep")
                        Field(aiMinutes, { aiMinutes = it.filter(Char::isDigit).take(3) }, Modifier.width(56.dp), placeholder = "min", dense = true)
                        // Sleep's own profile (2026-12): its cap, connection, thinking and parts, set in Settings › Ai › Sleep.
                        Words(ai.prefs.sleep.copy(connection = ai.prefs.sleepConnection).words(ai.prefs.connections.firstOrNull { it.id == ai.prefs.sleepConnection }?.let { c -> c.label.ifBlank { c.provider } }.orEmpty()), maxLines = 2)
                        // Deep (W.3d): its cost said first; the person starts it.
                        Action(if (deepSaid == null) "Deep" else "Start Deep sleep", {
                            val said = deepSaid
                            if (said == null) {
                                scope.launch { deepSaid = ai.deepEstimate(deck) }
                            } else {
                                sleeping = true
                                deepSaid = null
                                scope.launch {
                                    note = ai.sleepDeep(deck, aiMinutes.toIntOrNull() ?: 10).fold({ r -> SleepWords.summary(r) }, { it.message })
                                    sleeping = false
                                    reviewing = true
                                    version++
                                }
                            }
                        }, opens = deepSaid == null, enabled = !sleeping && ai.sleepConnection(ai.prefs.sleep) != null, reason = if (sleeping) "Sleeping" else "No connection for Sleep")
                        sleep?.let { r ->
                            Action(if (reviewing) "Back to what it knows" else "Review sleep ${r.n}", { reviewing = !reviewing })
                        }
                    }
                    // Where they are too wide for one line they go on to another: a tablet's too, with letters a little larger.
                    FlowRow(Modifier.flushStart(), itemVerticalAlignment = Alignment.CenterVertically) { actions() }
                    Words(quiet = true, text = "Sleep tidies by code alone: what is said twice becomes one, and what others cover cools. It never loses a source, a number, a check, your own words or a refutation, and nothing changes until you keep it.")
                    // Suggested (W.3e): a line, never a sleep started alone.
                    val suggested by androidx.compose.runtime.produceState<String?>(null, deck, version) { value = withContext(Dispatchers.IO) { ai.sleepSuggestion(deck) } }
                    suggested?.let { Words("Sleep suggested: $it.") }
                    deepSaid?.let { Words(it) }
                    note?.let { Words(it) }
                    // Slice i (W.5a, behind the brain's insights): a hypothesis your later games supported, made an entry by your click.
                    if (ai.prefs.brainInsights) {
                        val hyps by androidx.compose.runtime.produceState(emptyList<Hypothesis>(), deck, version) { value = withContext(Dispatchers.IO) { ai.hypotheses(deck) } }
                        hyps.filter { it.status == Hypotheses.SUPPORTED }.forEach { hyp ->
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                Words("Supported by your games: ${hyp.statement}", Modifier.weight(1f), maxLines = 2)
                                if (hyp.promoted.isBlank()) {
                                    Action("Add to the playbook", {
                                        scope.launch {
                                            note = ai.promoteHypothesis(deck, hyp.id).fold({ it }, { it.message })
                                            version++
                                        }
                                    })
                                } else {
                                    Label("In the playbook as ${hyp.promoted}", quiet = true)
                                }
                            }
                        }
                    }
                }
                if (!narrow) over()
                val r = sleep
                LazyColumn(Modifier.fillMaxWidth().weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    // On a phone what stands over the list goes with it as it scrolls, or nothing of the list would be in sight.
                    if (narrow) item { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { over() } }
                    if (reviewing && r != null) {
                        item { Words(SleepWords.summary(r)) }
                        items(r.ops.size) { i ->
                            val op = r.ops[i]
                            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Label(SleepWords.status(op), quiet = op.status != SleepOp.KEPT)
                                    Words(SleepWords.op(op), Modifier.weight(1f), maxLines = 3)
                                }
                                if (op.status == SleepOp.REFUSED) Label(op.refused, quiet = true)
                                else Row(Modifier.flushStart()) {
                                    val keep = op.status != SleepOp.KEPT
                                    Action(if (keep) "Keep" else "Undo", {
                                        scope.launch {
                                            note = ai.sleepDecide(deck, r.n, op.n, keep).fold({ if (keep) "Kept." else "Undone." }, { it.message })
                                            version++
                                        }
                                    })
                                }
                            }
                        }
                    } else {
                        items(list.size) { i ->
                            val it = list[i]
                            Column {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Label(it.state.word, quiet = it.state != BrainState.CHECKED)
                                    Words(it.title, Modifier.weight(1f), maxLines = 2)
                                }
                                Label("${it.layer} · ${it.kind}" + (if (it.why.isNotBlank()) " · ${it.why}" else "") + (if (it.source.isNotBlank()) " · ${it.source}'s word" else ""), quiet = true)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** What a reader's guide ends in ([GuideBook.path]). */
private const val BOOK = ".book.json"

/** A memory file's name as a person reads it. */
internal fun label(ai: AiState, path: String): String = when {
    path == Persona.FILE -> "Voice"
    path == "USER.md" -> "About you (your profile)"
    path == "MEMORY.md" -> "Its own notes"
    path.startsWith("webs/") -> "Web: " + (ai.h.webs.library.byId(path.removePrefix("webs/").removeSuffix(".md"))?.name ?: path.removePrefix("webs/"))
    path.startsWith("decks/") -> deckName(ai, path.removePrefix("decks/").removeSuffix(".md"))
    // The guide a person reads, beside what Ai has noted of the same deck.
    path.startsWith("guides/") && path.endsWith(BOOK) -> deckName(ai, path.removePrefix("guides/").removeSuffix(BOOK)) + " · the player's guide"
    path.startsWith("guides/") -> deckName(ai, path.removePrefix("guides/").removeSuffix(".md"))
    path.startsWith("$BRAIN/") -> deckName(ai, path.removePrefix("$BRAIN/"))
    PlaybookReview.isPath(path) -> deckName(ai, path.removePrefix("${PlaybookPaths.DIR}/").removeSuffix(".json")) + " · its playbook"
    path.startsWith("skills/") -> path.removePrefix("skills/").substringBefore('/')
    path.endsWith(ShootoutPaths.RUBRIC) -> "Shootout rubric"
    else -> path
}

/**
 * What Fine Tuning taught Ai (phase 3), before it is kept: each memory file it wrote,
 * the entries added and the ones gone. Keep leaves them; Undo puts every file back as
 * it was when the interview began. Nothing is learned behind the person's back.
 */
@Composable
fun ReviewDialog(ai: AiState) {
    val report = ai.endReport
    val changes = ai.review
    if (report == null && changes == null) return
    // A deck that is not on the builder is called by its name in the library.
    LaunchedEffect(Unit) { ai.deckNames = ai.h.webs.libraryDecks().associate { it.entry.id to it.entry.name } }
    val n = changes?.let { MemoryReview.count(it) } ?: 0
    NuDialog(
        title = if (report != null) "Fine Tuning · ${report.deckName}" else "What ${ai.name} learned",
        onDismiss = { ai.keepReview() },
        width = if (report != null) 720.dp else 560.dp,
        description = when {
            report != null && changes != null -> "${com.kaiharimoto.mastertool.core.ai.report.SessionReport.modeWords(report.mode)}. " +
                "The report, then $n change${if (n == 1) "" else "s"} to ${ai.name}'s memory to keep or undo."
            report != null -> "${com.kaiharimoto.mastertool.core.ai.report.SessionReport.modeWords(report.mode)}: the session's report."
            else -> "$n change${if (n == 1) "" else "s"} to its memory. Keep them, or put its memory back as it was."
        },
        footer = {
            if (changes != null) Action("Undo all", { ai.undoReview() })
            Action(if (changes != null) "Keep" else "Done", { ai.keepReview() }, primary = true)
        },
    ) {
        // A form of the report and each file's changes; where a rule stood between them, the space doubles (§6.13).
        Form {
            if (report != null) EndReport(ai, report)
            if (report != null && changes != null) Space()
            changes?.forEach { change ->
                Column {
                    Label(label(ai, change.path))
                    // Keep or undo each change (W.1b): Undo on an entry puts that one back, nothing else in the file touched.
                    val one = entryWise(change.path)
                    val words: (String) -> String = if (PlaybookReview.isPath(change.path)) PlaybookReview::line else { e -> e }
                    change.added.forEach { e ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                            Words("+")
                            Words(words(e), Modifier.weight(1f))
                            if (one) Action("Undo", { ai.undoEntry(change.path, e, added = true) })
                        }
                    }
                    change.removed.forEach { e ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                            Words("−", quiet = true)
                            Words(words(e), Modifier.weight(1f), quiet = true)
                            if (one) Action("Undo", { ai.undoEntry(change.path, e, added = false) })
                        }
                    }
                }
            }
            if (ai.reviewSided.isNotEmpty()) Words(sidedWords(ai.reviewSided), quiet = true)
        }
    }
}

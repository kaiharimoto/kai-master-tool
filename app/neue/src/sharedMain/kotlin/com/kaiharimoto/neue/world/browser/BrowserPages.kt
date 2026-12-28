package com.kaiharimoto.neue.world.browser

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isTertiaryPressed
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.BoardKind
import com.kaiharimoto.mastertool.core.world.InstrumentForm
import com.kaiharimoto.mastertool.core.world.Instruments
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.WorldPaths
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Icon
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.mastertool.core.world.desk.WorldHome
import com.kaiharimoto.mastertool.core.world.desk.WorldIcons
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.world.BoardBody
import com.kaiharimoto.neue.world.desk.deskTarget
import java.text.SimpleDateFormat
import java.util.Date
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * The Browser's pages (`docs/world/DESKTOP.md` §4): a board, a file, a run, an instrument, the new-tab page, and the page
 * that says there is no such page. Each is a column at most 1,120 dp wide, centred: its kind in quiet Label, its title,
 * Ai's note, where it came from with links, and its body at the page's width. The board itself is the World's paint
 * (content); round it, Neue UI's words, with space where the rules and frames were (NEUE-UI §6.13).
 */

/** The widest a page's column is drawn. */
private val PAGE_MAX = 1120.dp

private val CLOCK = SimpleDateFormat("HH:mm")

/** The run that pinned board [id], newest first. */
internal fun runOf(h: NeueHolders, id: String): WorldEvent? =
    h.world.activity.lastOrNull { it.kind == WorldEvent.Kind.RUN && it.run?.boards?.contains(id) == true }

/** The run that ended at [t]: a page it pinned may be written down in the same millisecond, and is no run (B1268). */
internal fun runAt(h: NeueHolders, t: Long): WorldEvent? =
    h.world.activity.firstOrNull { it.t == t && it.kind == WorldEvent.Kind.RUN }

/** A tab's title: the page's own, in words. */
internal fun pageTitle(h: NeueHolders, a: WorldAddress): String = when (a) {
    is WorldAddress.Home -> if (a.q != null) "Pages · ${a.q}" else "Home"
    is WorldAddress.Board -> h.world.open?.board(a.id)?.title?.ifBlank { a.id } ?: "Taken down"
    is WorldAddress.File -> a.path.substringAfterLast('/')
    is WorldAddress.Run -> runAt(h, a.t)?.let { it.path ?: it.run?.path ?: it.text } ?: "A run"
    is WorldAddress.Instrument -> a.name.replace('_', ' ').replaceFirstChar(Char::titlecase)
    is WorldAddress.App -> h.world.apps.manifest(a.slug)?.title ?: a.slug
    is WorldAddress.Unknown -> "No such page"
}

/** A tab's glyph (§7.2): the page's kind. */
internal fun pageGlyph(h: NeueHolders, a: WorldAddress): Icon = when (a) {
    is WorldAddress.Home -> WorldIcons.PAGE_HOME
    is WorldAddress.Board -> WorldIcons.page(h.world.open?.board(a.id)?.type ?: BoardKind.MARKDOWN)
    is WorldAddress.File -> when (a.path.substringAfterLast('.', "").lowercase()) {
        "png", "jpg", "jpeg", "gif", "webp" -> WorldIcons.PAGE_IMAGE
        "csv", "tsv" -> WorldIcons.PAGE_TABLE
        "js", "py", "json" -> WorldIcons.EDITOR
        else -> WorldIcons.PAGE_MARKDOWN
    }
    is WorldAddress.Run -> WorldIcons.TERMINAL
    is WorldAddress.Instrument -> WorldIcons.INSTRUMENTS
    is WorldAddress.App -> WorldIcons.BROWSER
    is WorldAddress.Unknown -> WorldIcons.PAGE_MARKDOWN
}

/** The page at [a]. */
@Composable
internal fun PageAt(h: NeueHolders, a: WorldAddress) {
    when (a) {
        is WorldAddress.Home -> HomePage(h, a.q)
        is WorldAddress.Board -> BoardPage(h, a.id)
        is WorldAddress.File -> FilePage(h, a.path)
        is WorldAddress.Run -> RunPage(h, a.t)
        is WorldAddress.Instrument -> InstrumentPage(h, a.name)
        is WorldAddress.App -> NoPage(h, a.format(), "an app opens in its own window, never a tab")
        is WorldAddress.Unknown -> NoPage(h, a.raw, a.why)
    }
}

/** A page's column: centred, at most [PAGE_MAX] wide, its head over its body. */
@Composable
private fun PageColumn(content: @Composable ColumnScope.() -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.fillMaxSize().widthIn(max = PAGE_MAX).padding(horizontal = 24.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp), content = content)
    }
}

/** A page's head (§4): the kind in quiet Label, sentence case, the title in Title, Ai's note, and where it came from. */
@Composable
private fun PageHead(kind: String, title: String, note: String = "", modifier: Modifier = Modifier, from: @Composable (() -> Unit)? = null) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Label(kind, quiet = true)
        Title(title, maxLines = 2)
        if (note.isNotBlank()) Words(note, quiet = true, maxLines = 4)
        from?.invoke()
    }
}

// ---- A board ------------------------------------------------------------------------------------------------------

@Composable
private fun BoardPage(h: NeueHolders, id: String) {
    val world = h.world
    val w = world.open ?: return NoPage(h, WorldAddress.Board(id).format(), "no world is open")
    val b = w.board(id) ?: return NoPage(h, WorldAddress.Board(id).format(), "this page was taken down, or never pinned")
    val run = runOf(h, id)
    PageColumn {
        val head = if (LocalPagePreview.current) Modifier else Modifier.deskTarget(h, BuiltInApp.BROWSER.id, Anchor.HEAD)
        PageHead((b.type?.id ?: b.kind).replaceFirstChar(Char::titlecase), b.title.ifBlank { b.id }, b.note, head) {
            // Where it came from: the words quiet, each place a press that goes there (NEUE-UI §3.3).
            Row(verticalAlignment = Alignment.CenterVertically) {
                val src = b.source
                if (src != null) {
                    Words("from", quiet = true)
                    if (src.startsWith("apps/")) {
                        val slug = src.removePrefix("apps/").substringBefore('/')
                        Action(world.apps.manifest(slug)?.title ?: slug, { world.apps.windows.open(AppRef.Made(slug), WorldEvent.YOU) })
                    } else {
                        Action(src, { world.browser.go(WorldAddress.File(src).format()) })
                    }
                }
                if (run != null) {
                    if (src != null) Words("·", quiet = true)
                    Action("ran ${CLOCK.format(Date(run.t))}", { world.browser.go(WorldAddress.Run(run.t).format()) }, if (src == null) Modifier.flushStart() else Modifier)
                    run.run?.ms?.let { Words("· $it ms", quiet = true) }
                } else if (b.updated > 0) {
                    Words((if (src != null) "· " else "") + "pinned ${CLOCK.format(Date(b.updated))}", quiet = true)
                }
            }
        }
        Body(h, b, w.id)
    }
}

/** A board's body at the page's width: the room left under the head, or a tall enough page to scroll in a short window. */
@Composable
private fun ColumnScope.Body(h: NeueHolders, b: Board, worldId: String) {
    Box(Modifier.fillMaxWidth().weight(1f).padding(top = 8.dp)) {
        BoardBody(h, b, worldId, Modifier.fillMaxSize())
    }
}

// ---- A file -------------------------------------------------------------------------------------------------------

@Composable
private fun FilePage(h: NeueHolders, path: String) {
    val world = h.world
    val w = world.open ?: return NoPage(h, WorldAddress.File(path).format(), "no world is open")
    val ext = path.substringAfterLast('.', "").lowercase()
    // As the person reads it, which gives Ai no leave to write over what they changed ([Worlds.peek]).
    val text by produceState<String?>(null, w.id, path, world.files, world.wrote) { value = withContext(Dispatchers.IO) { world.peek(path) } }
    val exists = path in world.files || WorldPaths.lang(path) != null && text != null
    PageColumn {
        PageHead("File", path) {
            Row(Modifier.flushStart()) {
                Action("Open in the Editor", {
                    world.openHere(path)
                    world.apps.windows.open(BuiltInApp.EDITOR.ref, WorldEvent.YOU)
                }, goes = true)
                if (WorldPaths.lang(path) != null) Action("Run", {
                    world.openHere(path) { if (world.editorPath == path) world.runEditor() }
                })
            }
        }
        when {
            ext in setOf("png", "jpg", "jpeg", "gif", "webp") -> Body(h, Board("file", path, BoardKind.IMAGE.id, path), w.id)
            text == null && !exists -> Words("There is no $path in this world.", quiet = true)
            text == null -> Words("Reading…", quiet = true)
            ext == "md" || ext == "markdown" || ext == "txt" -> Body(h, Board("file", path, BoardKind.MARKDOWN.id, text.orEmpty()), w.id)
            ext == "csv" || ext == "tsv" -> Body(h, Board("file", path, BoardKind.TABLE.id, csvTable(text.orEmpty(), if (ext == "tsv") '\t' else ',')), w.id)
            ext == "json" -> Lines(prettyJson(text.orEmpty()))
            else -> Lines(text.orEmpty())
        }
    }
}

/**
 * A file's lines, numbered and drawn lazily, so a large file reads without a stall: words with tabular figures (NEUE-UI
 * §3), the numbers quiet, and no frame round them.
 */
@Composable
private fun ColumnScope.Lines(text: String) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val lines = remember(text) { text.lines() }
    val width = lines.size.toString().length
    val list = rememberLazyListState()
    Box(Modifier.fillMaxWidth().weight(1f).padding(top = 8.dp)) {
        LazyColumn(Modifier.fillMaxSize(), state = list) {
            itemsIndexed(lines) { i, l ->
                Row {
                    NuText((i + 1).toString().padStart(width), Modifier.padding(end = 12.dp), style = NuType.text(f).copy(textAlign = TextAlign.End), color = c.quiet)
                    NuText(l, style = NuType.text(f), color = c.ink)
                }
            }
        }
        ScrollbarFor(list)
    }
}

/** CSV as the World's table: the first row its columns, quoted fields read whole. At most [WorldTableRows] rows. */
internal fun csvTable(text: String, sep: Char = ','): String {
    fun fields(line: String): List<String> {
        val out = ArrayList<String>()
        val cur = StringBuilder()
        var quoted = false
        var i = 0
        while (i < line.length) {
            val ch = line[i]
            when {
                quoted && ch == '"' && i + 1 < line.length && line[i + 1] == '"' -> { cur.append('"'); i++ }
                ch == '"' -> quoted = !quoted
                ch == sep && !quoted -> { out += cur.toString(); cur.clear() }
                else -> cur.append(ch)
            }
            i++
        }
        out += cur.toString()
        return out
    }
    val rows = text.lineSequence().filter { it.isNotBlank() }.take(WorldTableRows + 1).map(::fields).toList()
    val head = rows.firstOrNull().orEmpty()
    val body = rows.drop(1)
    return JsonObject(
        mapOf(
            "columns" to JsonArray(head.map(::JsonPrimitive)),
            "rows" to JsonArray(body.map { r -> JsonArray(head.indices.map { JsonPrimitive(r.getOrElse(it) { "" }) }) }),
        ),
    ).toString()
}

private const val WorldTableRows = 300

private fun prettyJson(text: String): String = runCatching {
    kotlinx.serialization.json.Json { prettyPrint = true }.encodeToString(kotlinx.serialization.json.JsonElement.serializer(), WorldCodec.json.parseToJsonElement(text))
}.getOrDefault(text)

// ---- A run --------------------------------------------------------------------------------------------------------

@Composable
private fun RunPage(h: NeueHolders, t: Long) {
    val world = h.world
    val e = runAt(h, t)
        ?: return NoPage(h, WorldAddress.Run(t).format(), "no run at that time in what this world remembers")
    val r = e.run
    PageColumn {
        PageHead("Run", e.path ?: r?.path ?: e.text, "") {
            Words("${CLOCK.format(Date(e.t))} · ${if (e.by == WorldEvent.AI) h.ai.name else "you"}" + (r?.let { " · ${it.ms} ms · " + if (it.ok) "ok" else "failed" }.orEmpty()), quiet = true)
        }
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (r == null) {
                Words(e.text, quiet = true)
            } else {
                // What it printed and what went wrong, in words under their Labels (NEUE-UI §6.12): the error in Medium.
                if (r.out.isNotBlank()) {
                    Column {
                        Label("Output", quiet = true)
                        Words(r.out)
                    }
                    if (r.cut) Words("The output ran past what is kept: the whole of it is in out/, if it was written there.", quiet = true)
                }
                if (r.err.isNotBlank()) {
                    Column {
                        Label("Error", quiet = true)
                        Words(r.err, medium = true)
                    }
                }
                if (r.boards.isNotEmpty()) {
                    Column {
                        Label("Pages it pinned", quiet = true)
                        r.boards.forEach { id ->
                            val b = world.open?.board(id)
                            PageRow(h, WorldAddress.Board(id).format(), b?.title ?: "$id (taken down)", b?.type?.id ?: "")
                        }
                    }
                }
                r.path?.let { p -> if (r.lang != "instrument") Action("Open $p", { world.browser.go(WorldAddress.File(p).format()) }, Modifier.flushStart(), goes = true) }
            }
        }
    }
}

// ---- An instrument ------------------------------------------------------------------------------------------------

@Composable
private fun InstrumentPage(h: NeueHolders, name: String) {
    val spec = Instruments.ALL.firstOrNull { it.name == name } ?: return NoPage(h, WorldAddress.Instrument(name).format(), "there is no such instrument")
    val form = InstrumentForm.of(name)
    PageColumn {
        PageHead("Instrument", form?.question ?: spec.short, spec.summary)
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Label("Its arguments", quiet = true)
            form?.fields?.forEach { fl ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(fl.name, Modifier.widthIn(min = 120.dp), maxLines = 1)
                    Words(fl.label + (if (fl.hint.isNotBlank()) " — ${fl.hint}" else "") + (if (fl.default.isNotBlank()) " (default ${fl.default})" else ""), quiet = true)
                }
            } ?: Words(spec.args, quiet = true)
            Label("From code", quiet = true)
            Words("ygo.tools.run('$name', { … })   ·   world_tool $name", quiet = true)
            Action("Run it in Instruments", {
                h.world.apps.instrumentsPick = name
                h.world.apps.windows.open(BuiltInApp.INSTRUMENTS.ref, WorldEvent.YOU)
            }, Modifier.flushStart(), primary = true, goes = true)
        }
    }
}

// ---- Home and no page ---------------------------------------------------------------------------------------------

/** The new-tab page (§4): every page of the world, newest first, grouped by the run or turn that made it; files; apps. */
@Composable
internal fun HomePage(h: NeueHolders, q: String?) {
    val world = h.world
    val w = world.open
    var filter by remember(q) { mutableStateOf(q.orEmpty()) }
    if (w == null) {
        EmptyState("No world open.", "Open one from the world's name, or ask ${h.ai.name} to try something here.")
        return
    }
    val groups = remember(w.boards, world.activity, filter) { WorldHome.groups(w, world.activity, filter) }
    val needle = filter.trim().lowercase()
    val files = remember(world.files, filter) { world.files.filter { needle.isEmpty() || needle in it.lowercase() } }
    val apps = world.apps.list.filter { needle.isEmpty() || needle in it.title.lowercase() || needle in it.description.lowercase() }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        val list = rememberLazyListState()
        LazyColumn(Modifier.fillMaxSize().widthIn(max = PAGE_MAX), state = list, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 24.dp, vertical = 16.dp)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label("Home", quiet = true)
                    Title(w.title, maxLines = 2)
                    Words(WorldHome.summary(w.boards.size, world.files.size, world.apps.list.size).ifEmpty { "Nothing here yet" }, quiet = true)
                    Field(filter, { filter = it }, Modifier.fillMaxWidth().padding(top = 8.dp), placeholder = "Filter the pages, files and apps", dense = true)
                }
            }
            if (groups.isEmpty()) {
                item { Words(if (needle.isEmpty()) "No pages yet. What ${h.ai.name} shows you — charts, webs, tables, cards — opens here, a page a tab." else "No page matches.", Modifier.padding(top = 16.dp), quiet = true) }
            }
            groups.forEach { g ->
                item(key = "g:${g.title}:${g.at}") {
                    // A group's name in Label, a line of space over it (NEUE-UI §6.13); a run's name goes to the run.
                    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        val run = g.run
                        if (run != null) Action(g.title, { world.browser.go(WorldAddress.Run(run).format()) }, Modifier.flushStart(), goes = true) else Label(g.title)
                        Label(CLOCK.format(Date(g.at)), quiet = true)
                    }
                }
                items(g.boards, key = { "b:${it.id}" }) { b ->
                    PageRow(h, WorldAddress.Board(b.id).format(), b.title.ifBlank { b.id }, b.type?.id ?: b.kind, b.note)
                }
            }
            if (files.isNotEmpty()) {
                item { Label("Files", Modifier.padding(top = 24.dp, bottom = 4.dp)) }
                items(files, key = { "f:$it" }) { p -> PageRow(h, WorldAddress.File(p).format(), p, p.substringAfterLast('.', "")) }
            }
            if (apps.isNotEmpty()) {
                item { Label("Apps", Modifier.padding(top = 24.dp, bottom = 4.dp)) }
                items(apps, key = { "a:${it.slug}" }) { m ->
                    HomeAppRow(h, m.slug, m.title, m.description)
                }
            }
        }
        ScrollbarFor(list)
    }
}

/**
 * One page in a list: its title, its note, its kind in quiet Label; a click opens it here, a middle-click in a new tab.
 * Rows are a line apart, the cursor naming the one under it (NEUE-UI §6.14).
 */
@Composable
private fun PageRow(h: NeueHolders, address: String, title: String, kind: String, note: String = "") {
    Row(
        Modifier
            .fillMaxWidth()
            .cursorPointer(caption = "Open")
            .onPointer(PointerEventType.Press) { e -> if (e.buttons.isTertiaryPressed) h.world.browser.goNew(address) }
            .muClickable { h.world.browser.go(address) }
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Words(title, maxLines = 1)
            if (note.isNotBlank()) Words(note, quiet = true, maxLines = 1)
        }
        if (kind.isNotBlank()) Label(kind, quiet = true)
    }
}

@Composable
private fun HomeAppRow(h: NeueHolders, slug: String, title: String, description: String) {
    Row(
        Modifier
            .fillMaxWidth()
            .cursorPointer(caption = "Open")
            .muClickable { h.world.apps.windows.open(AppRef.Made(slug), WorldEvent.YOU) }
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Words(title, maxLines = 1)
            if (description.isNotBlank()) Words(description, quiet = true, maxLines = 1)
        }
        Label("by Ai", quiet = true)
    }
}

/** There is no such page (§4): why, and the nearest titles. */
@Composable
private fun NoPage(h: NeueHolders, raw: String, why: String) {
    val world = h.world
    val words = remember(raw) { raw.substringAfterLast('/').lowercase().split(Regex("[^a-z0-9]+")).filter { it.length >= 3 } }
    val near = remember(raw, world.open?.boards) {
        world.open?.boards.orEmpty().map { b -> b to words.count { it in b.title.lowercase() || it in b.id.lowercase() } }
            .filter { it.second > 0 }.sortedByDescending { it.second }.take(3).map { it.first }
    }
    PageColumn {
        PageHead("No such page", raw.ifBlank { "Nothing" }, "There is no page here: $why.")
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            near.forEach { b -> PageRow(h, WorldAddress.Board(b.id).format(), b.title.ifBlank { b.id }, b.type?.id ?: b.kind, "Did you mean this?") }
            Action("Every page of this world", { world.browser.go(WorldAddress.HOME) }, Modifier.padding(top = 8.dp).flushStart(), goes = true)
        }
    }
}

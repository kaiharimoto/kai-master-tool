package com.kaiharimoto.neue.world.desk

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Notice
import com.kaiharimoto.mastertool.core.world.desk.NoticeKind
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.mastertool.core.world.desk.WorldNotices
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.RequestFocusOnce
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.world.newWorld
import com.kaiharimoto.neue.world.system.openAddress
import com.kaiharimoto.neue.world.system.openFile
import kotlinx.coroutines.delay

/*
 * What stands over the desktop (`docs/world/DESKTOP.md` §2.4, §6.3, §9.1): the launcher (`Apps…`, `Alt 0`) — search, the
 * apps, the worlds, Ask Ai —; the strip of open windows while `Ctrl \`` is held; one toast at a time over the tray's
 * corner, and the tray; the desk's own dialogs. Esc closes each, never a window.
 *
 * Neue UI (NEUE-UI §6.9, §6.10, §12: the launcher is chrome): the launcher stands on the veil like the palette, its words on
 * the ground held for them, no box and no rule; apps are named, never drawn (their icons are the desktop's own); the strip,
 * the toast and the tray stand on the ground with no edge.
 */

@Composable
internal fun BoxScope.DeskOverlays(h: NeueHolders, finger: Boolean) {
    val desk = h.world.desk
    val bottom = taskbarHeight(finger)
    if (desk.launcherOpen) {
        // The veil behind the launcher, down to the taskbar; a press there closes it.
        Box(
            Modifier
                .fillMaxSize()
                .padding(bottom = bottom)
                .recede()
                .muClickable { desk.launcherOpen = false },
        )
        Box(
            Modifier
                .align(Alignment.BottomStart)
                .padding(start = 8.dp, bottom = bottom + 8.dp)
                .width(560.dp)
                .heightIn(max = 640.dp)
                .holdOver()
                .muClickable { },
        ) {
            LauncherContent(h, phone = false) { desk.launcherOpen = false }
        }
    }
    desk.switching?.let { s -> SwitchStrip(h, s) }
    if (desk.trayOpen) Tray(h, bottom)
    desk.notices.toast?.let { t -> Toast(h, t, bottom) }
    DeskDialogs(h)
}

/** One thing the launcher's search found. */
private data class Found(val kind: String, val title: String, val open: () -> Unit)

/** The launcher's panel, on the desk and full screen on a phone (§2.4, §2.5). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun LauncherContent(h: NeueHolders, phone: Boolean, close: () -> Unit) {
    val world = h.world
    val desk = world.desk
    var q by remember { mutableStateOf("") }
    var everyWorld by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    if (!phone) RequestFocusOnce(focus)
    fun go(f: () -> Unit) {
        close()
        f()
    }
    val found = remember(q, world.files, world.open, desk.apps, world.list) {
        val needle = q.trim().lowercase()
        if (needle.isEmpty()) emptyList() else buildList {
            BuiltInApp.entries.filter { needle in it.title.lowercase() }.forEach { b -> add(Found("App", b.title) { desk.open(b.ref) }) }
            desk.apps.filter { needle in it.title.lowercase() }.forEach { a -> add(Found("App", a.title) { desk.open(a.ref) }) }
            world.list.filter { needle in it.title.lowercase() }.forEach { w -> add(Found("World", w.title) { world.saveEditor(); world.openWorld(w.id) }) }
            world.open?.boards.orEmpty().filter { needle in it.title.lowercase() }.forEach { b -> add(Found("Page", b.title) { openAddress(h, WorldAddress.Board(b.id)) }) }
            world.files.filter { needle in it.lowercase() }.forEach { f -> add(Found("File", f) { openFile(h, f) }) }
        }.take(40)
    }
    Column(
        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(NuGrid.gutter),
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
    ) {
        Field(
            q,
            { q = it },
            Modifier.fillMaxWidth(),
            placeholder = "Find an app, a world, a page or a file",
            focusRequester = focus,
            onSubmit = { found.firstOrNull()?.let { go(it.open) } },
        )
        if (q.isNotBlank()) {
            if (found.isEmpty()) Words("Nothing here is called that.", quiet = true)
            Column { found.forEach { f -> FoundRow(f) { go(f.open) } } }
        } else {
            // The open windows first: the way between them when `Ctrl \`` is out of reach (§9.1).
            val open = desk.desk.recent
            if (open.isNotEmpty() && !phone) {
                Section("Open")
                Names(open.mapNotNull { w -> AppRef.parse(w.app) }, h) { ref -> go { desk.open(ref) } }
            }
            Section("Apps")
            Names(BuiltInApp.entries.map { it.ref }, h) { ref -> go { desk.open(ref) } }
            if (desk.apps.isNotEmpty()) {
                Section("Made by Ai")
                Column { desk.apps.forEach { a -> MadeRow(a.title, a.description) { go { desk.open(a.ref) } } } }
            }
            Section("Worlds")
            Column {
                (if (everyWorld) world.list else world.list.take(5)).forEach { w ->
                    WorldRow(w.title, if (w.id == world.open?.id) "open" else "${w.boards.size} pages", w.id == world.open?.id) {
                        go { world.saveEditor(); world.openWorld(w.id) }
                    }
                }
                Row {
                    if (world.list.size > 5 && !everyWorld) Action("All worlds", { everyWorld = true }, Modifier.flushStart())
                    Action("New world", { go { newWorld(h) } }, if (world.list.size > 5 && !everyWorld) Modifier else Modifier.flushStart())
                }
            }
            if (h.neue.prefs.ai.enabled) {
                Section("Ask Ai")
                AskLine(h)
            }
            Action("World settings: Python, typing, the avatar", { go { h.neue.go(Page.SETTINGS) } }, Modifier.flushStart(), goes = true)
        }
    }
}

/** A part of the launcher's name, in Label, with space above it where a rule stood (NEUE-UI §6.13). */
@Composable
private fun Section(title: String) {
    Label(title, Modifier.padding(top = NuGrid.unit * 2))
}

/** Apps by name, a line of words that wraps (the launcher's apps and open windows): each a press that opens it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Names(refs: List<AppRef>, h: NeueHolders, open: (AppRef) -> Unit) {
    val desk = h.world.desk
    FlowRow(Modifier.fillMaxWidth().flushStart()) {
        refs.forEach { ref -> Action(desk.title(ref.key), { open(ref) }, caption = "Open") }
    }
}

/** A row of the launcher that opens something: a line high, its words its name (§6.1). */
@Composable
private fun LauncherRow(caption: String?, onClick: () -> Unit, content: @Composable RowScope.() -> Unit) {
    val touch = LocalTouchFirst.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = if (touch) 48.dp else NuGrid.line)
            .cursorPointer(caption = caption)
            .muClickable(onClick = onClick)
            .padding(vertical = NuGrid.unit),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
    ) { content() }
}

@Composable
private fun MadeRow(title: String, description: String, onClick: () -> Unit) {
    LauncherRow("Open", onClick) {
        Column(Modifier.weight(1f)) {
            Words(title, maxLines = 1)
            if (description.isNotBlank()) Words(description, quiet = true, maxLines = 1)
        }
    }
}

@Composable
private fun WorldRow(title: String, hint: String, open: Boolean, onClick: () -> Unit) {
    LauncherRow(if (open) null else "Open", onClick) {
        Words(title, Modifier.weight(1f), medium = open, maxLines = 1)
        Label(hint, quiet = true)
    }
}

@Composable
private fun FoundRow(f: Found, onClick: () -> Unit) {
    LauncherRow("Open", onClick) {
        Label(f.kind, Modifier.width(56.dp), quiet = true)
        Words(f.title, Modifier.weight(1f), maxLines = 1)
    }
}

// ---- The switcher's strip ---------------------------------------------------------------------------------------

/** The open windows while `Ctrl \`` is held (§9.1): their names on the ground, the one the keys are on in Medium. */
@Composable
private fun BoxScope.SwitchStrip(h: NeueHolders, s: Switching) {
    var visible by remember(s.since) { mutableStateOf(false) }
    LaunchedEffect(s.since) {
        delay(WorldDeskState.STRIP_AFTER_MS)
        visible = true
    }
    if (visible) {
        val desk = h.world.desk
        Row(
            Modifier.align(Alignment.Center).holdOver().padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
        ) {
            s.order.forEachIndexed { i, app ->
                AppRef.parse(app)?.let {
                    val chosen = i == s.at
                    Row(
                        Modifier
                            .heightIn(min = NuGrid.line)
                            .cursorPointer(caption = "Show", label = desk.title(app), showsWords = true)
                            .muClickable {
                                desk.switching = s.copy(at = i)
                                desk.commitSwitch()
                            },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit),
                    ) {
                        FocusMark(chosen)
                        Words(desk.title(app), medium = chosen, maxLines = 1)
                    }
                }
            }
        }
    }
}

// ---- Notices ----------------------------------------------------------------------------------------------------

/** What a notice's one action does (§6.3). */
internal fun actOn(h: NeueHolders, n: Notice) {
    val desk = h.world.desk
    desk.noticesNow { it.acted(n.id) }
    desk.trayOpen = false
    when (n.kind) {
        NoticeKind.RUN_FINISHED, NoticeKind.RUN_FAILED -> desk.open(BuiltInApp.TERMINAL.ref)
        NoticeKind.WAITING -> desk.open(BuiltInApp.THOUGHTS.ref)
        NoticeKind.AI_IS_IN -> n.address?.let(AppRef::parse)?.let(desk::open)
        NoticeKind.APP_FAILED, NoticeKind.APP_MADE, NoticeKind.NEW_PAGES -> n.address?.let { openAddress(h, WorldAddress.parse(it)) }
        NoticeKind.WINDOW_CLOSED -> Unit
    }
}

/** One toast at a time over the tray's corner, for 5 s, held while the pointer is on it (§6.3): a note on the ground. */
@Composable
private fun BoxScope.Toast(h: NeueHolders, n: Notice, bottom: Dp) {
    val desk = h.world.desk
    val notices = desk.notices
    LaunchedEffect(n.id, notices.held, notices.toastSince) {
        if (!notices.held) {
            delay((notices.toastSince + WorldNotices.TOAST_MS - WorldDeskState.now()).coerceAtLeast(0L))
            desk.noticesNow { it.tick(WorldDeskState.now()) }
        }
    }
    Row(
        Modifier
            .align(Alignment.BottomEnd)
            // Over the tray's corner (§6.3): its right edge on the tray's, read in layout.
            .offset { IntOffset(-desk.trayEdge.floatValue.toInt().coerceAtLeast(12.dp.roundToPx()), -(bottom + 12.dp).roundToPx()) }
            .widthIn(max = 420.dp)
            .holdOver()
            .onPointer(PointerEventType.Enter) { desk.noticesNow { it.hold(true, WorldDeskState.now()) } }
            .onPointer(PointerEventType.Exit) { desk.noticesNow { it.hold(false, WorldDeskState.now()) } }
            .padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
    ) {
        // A notice with words beside its kind: the kind in Label, the words in Text. Without: its title is the words.
        if (n.text.isNotBlank()) {
            Label(n.title)
            Words(n.text, Modifier.weight(1f, fill = false), maxLines = 2)
        } else {
            Words(n.title, Modifier.weight(1f, fill = false), maxLines = 2)
        }
        if (n.kind != NoticeKind.WINDOW_CLOSED) Action(n.action, { actOn(h, n) }, primary = true)
    }
}

/** The tray: the last 50 notices, newest first, each with its action, and Clear (§6.3). */
@Composable
internal fun BoxScope.Tray(h: NeueHolders, bottom: Dp) {
    val desk = h.world.desk
    Column(
        Modifier
            .align(Alignment.BottomEnd)
            .padding(end = 8.dp, bottom = bottom + 8.dp)
            .padding(start = 8.dp)
            .widthIn(max = 380.dp)
            .fillMaxWidth()
            .heightIn(max = 520.dp)
            .holdOver()
            .muClickable { },
    ) {
        Row(Modifier.fillMaxWidth().padding(start = NuGrid.gutter, end = NuGrid.unit * 2, top = NuGrid.unit * 2), verticalAlignment = Alignment.CenterVertically) {
            Label("Notices", quiet = true)
            Spacer(Modifier.weight(1f))
            Action("Clear", { desk.noticesNow { it.clear() }; desk.trayOpen = false })
        }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = NuGrid.unit * 2)) {
            if (desk.notices.tray.isEmpty()) Words("Nothing new.", Modifier.padding(NuGrid.gutter), quiet = true)
            desk.notices.tray.forEach { n ->
                // Notices a half line apart: space parts them, where a rule did (NEUE-UI §6.13).
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(start = NuGrid.gutter, end = NuGrid.unit * 2, top = NuGrid.unit * 3),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
                ) {
                    Column(Modifier.weight(1f)) {
                        Words(n.title, maxLines = 1)
                        if (n.text.isNotBlank()) Words(n.text, quiet = true, maxLines = 2)
                    }
                    if (n.kind != NoticeKind.WINDOW_CLOSED) Action(n.action, { actOn(h, n) })
                }
            }
        }
    }
}

// ---- The desk's dialogs -----------------------------------------------------------------------------------------

@Composable
internal fun DeskDialogs(h: NeueHolders) {
    val world = h.world
    val desk = world.desk
    when (val d = desk.dialog) {
        null -> Unit
        DeskDialog.NewFile -> NameDialog(world, "New file", "A path in this world: notes.md, lib/hands.js", "", "Make") { name ->
            world.create(name).onSuccess { openFile(h, name.trim()) }
        }
        is DeskDialog.Rename -> NameDialog(world, "Rename ${d.path.substringAfterLast('/')}", "Its new path in this world", d.path, "Rename") { name -> world.rename(d.path, name) }
        is DeskDialog.Delete -> NuDialog(
            "Delete ${d.path.substringAfterLast('/')}?",
            onDismiss = { desk.dialog = null },
            description = "${d.path} goes from this world. Its runs and pages stay.",
            footer = {
                Action("Cancel", { desk.dialog = null })
                Action("Delete it", {
                    desk.dialog = null
                    world.launch { world.delete(d.path, WorldEvent.YOU) }
                }, primary = true)
            },
        ) {}
    }
}

@Composable
private fun NameDialog(world: Worlds, title: String, hint: String, start: String, action: String, done: suspend (String) -> Result<*>) {
    val desk = world.desk
    var name by remember(title) { mutableStateOf(start) }
    // Why the name was refused: the dialog stays, with what was typed, until it is another.
    var refused by remember(title) { mutableStateOf<String?>(null) }
    val focus = remember { FocusRequester() }
    RequestFocusOnce(focus)
    fun submit() {
        if (name.isBlank()) return
        world.launch {
            done(name.trim()).onSuccess { desk.dialog = null }.onFailure { refused = it.message ?: "That name was not taken." }
            Result.success(Unit)
        }
    }
    NuDialog(
        title,
        onDismiss = { desk.dialog = null },
        description = hint,
        footer = {
            Action("Cancel", { desk.dialog = null })
            Action(action, { submit() }, primary = true, enabled = name.isNotBlank(), reason = "Give it a name")
        },
    ) {
        // A path is words like any other field's (NEUE-UI §3, §6.11): the World's code face is gone from its chrome.
        Field(name, { name = it; refused = null }, Modifier.fillMaxWidth(), label = "Path", focusRequester = focus, onSubmit = { submit() })
        refused?.let { Words(it, Modifier.padding(top = 8.dp)) }
    }
}

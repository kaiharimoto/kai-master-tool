package com.kaiharimoto.neue.world.system

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.DeskRect
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/*
 * The Editor (`docs/world/DESKTOP.md` §3, `Alt 2`): one file at a time — 1.0.97's pane in a window. Its bar: Run, the
 * language, the file (a menu of the world's files), and the state — Ai typing with Skip and Take over, the person's edit
 * with Save, or Saved. Ai's caret is reported to the avatar, which rides 8 dp to its right as the code types in. A file
 * over [IN_PLACE] opens read-only, its lines drawn lazily, with Open as page.
 *
 * The code is set in Words (NEUE-UI §3): Instrument Sans with its tabular figures, as the rest of the chrome, since only a
 * file named for content may keep a code face. Its bar is words — Run the one to press, the file's name with `…` for the
 * world's other files, the state in quiet — with no rule under it.
 */

/** Up to this many characters edit in place (§11). */
internal const val IN_PLACE = 1_000_000

private fun kbd(action: DeskAction): String? = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd)

/** The Editor's title-bar tools: none; its own bar is inside the window, where Run is beside the code. */
@Composable
internal fun RowScope.EditorTools(h: NeueHolders) = Unit

/** The phone switcher's line: `openings.js · line 41`, and Ai at work. */
internal fun editorSummary(h: NeueHolders): String {
    val w = h.world
    val path = w.editorPath ?: return "No file open"
    val lines = w.editorText.count { it == '\n' } + 1
    return "$path · line $lines" + if (w.typing) " · Ai at work" else ""
}

@Composable
internal fun EditorApp(h: NeueHolders, modifier: Modifier, phone: Boolean) {
    val world = h.world
    Column(modifier) {
        EditorBar(h, phone)
        val path = world.editorPath
        when {
            path == null -> Words("No file open: pick one in Files, or ask Ai to write one.", Modifier.padding(12.dp), quiet = true)
            (world.sizeOf(path) ?: 0L) > IN_PLACE -> LargeFile(h, path)
            else -> CodeField(h)
        }
    }
}

@Composable
private fun EditorBar(h: NeueHolders, phone: Boolean) {
    val world = h.world
    val path = world.editorPath
    val at = remember { arrayOf(Offset.Zero) }
    Row(
        Modifier
            .fillMaxWidth()
            .height(if (phone) 44.dp else 36.dp)
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Tip("Run the file", kbd = kbd(DeskAction.WORLD_RUN)) {
            Action("Run", { world.runEditor() }, primary = true, enabled = world.runBlocked == null, reason = world.runBlocked)
        }
        if (path != null) Label(languageOf(path), quiet = true)
        if (path != null && !phone) {
            // The file's name is a menu of the world's files (§3).
            Box(Modifier.onGloballyPositioned { at[0] = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }) {
                Action(
                    path,
                    { h.neue.menu = MenuSpec(at[0], world.files.map { f -> MenuEntry(f, enabled = f != path, reason = "Open now") { openFile(h, f) } }) },
                    Modifier.widthIn(max = 260.dp),
                    opens = true,
                    caption = "Files",
                )
            }
        }
        Spacer(Modifier.weight(1f))
        when {
            world.typing -> Row(verticalAlignment = Alignment.CenterVertically) {
                Words(if (phone) "Typing" else "${h.ai.name} is typing", Modifier.padding(end = 4.dp), quiet = true, maxLines = 1)
                Tip("Finish the typing at once", kbd = kbd(DeskAction.WORLD_SKIP)) { Action("Skip", { world.skip() }) }
                if (!phone) Tip("The editor is yours: Ai's typing ends, and it may not overwrite your change") { Action("Take over", { world.takeOver() }) }
            }
            world.edited -> Row(verticalAlignment = Alignment.CenterVertically) {
                Words(if (world.refused) "Not saved" else "Edited", Modifier.padding(end = 4.dp), quiet = true, maxLines = 1)
                if (world.refused) Tip("Your edit goes, and the file is read again as it is") { Action(Worlds.LET_GO, { world.letGo() }) }
                Action("Save", { world.saveEditor() }, primary = true)
            }
            path != null -> Words(if (world.readOnly != null) "Read only" else "Saved", Modifier.padding(end = 8.dp), quiet = true, maxLines = 1)
        }
    }
}

/** The code, typed into by Ai or the person; the line numbers beside it; the caret reported to the avatar. */
@Composable
private fun CodeField(h: NeueHolders) {
    val world = h.world
    val c = Nu.colors
    val f = LocalNuFonts.current
    val style = NuType.text(f).copy(color = c.ink)
    val text = world.editorText
    val lines = remember(text) { text.count { it == '\n' } + 1 }
    val numbers = remember(lines) { (1..lines).joinToString("\n") }
    val gutter = (lines.toString().length * 8 + 26).dp
    val vertical = rememberScrollState()
    val horizontal = rememberScrollState()
    // While Ai types, the editor keeps the line being written in view.
    LaunchedEffect(world.typing, lines) { if (world.typing) vertical.scrollTo(vertical.maxValue) }
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    // The caret's place, reported from layout: the field's coordinates and its last text layout, plain.
    val laid = remember { arrayOfNulls<Any>(2) }
    fun reportCaret() {
        val coords = laid[0] as? LayoutCoordinates ?: return
        val layout = laid[1] as? TextLayoutResult ?: return
        if (!coords.isAttached) return
        val end = layout.layoutInput.text.length
        val r = layout.getCursorRect(end)
        val tl = coords.localToWindow(r.topLeft)
        val desk = world.desk
        val d = desk.density
        desk.avatar.report(
            BuiltInApp.EDITOR.id,
            Anchor.CARET,
            DeskRect(((tl.x - desk.origin.x) / d).toDouble(), ((tl.y - desk.origin.y) / d).toDouble(), 2.0, (r.height / d).toDouble()),
        )
    }
    Box(Modifier.fillMaxSize()) {
        BoxWithConstraints(Modifier.fillMaxSize().verticalScroll(vertical)) {
            val room = maxWidth
            Row(Modifier.padding(vertical = 10.dp)) {
                NuText(numbers, Modifier.width(gutter).padding(end = 14.dp), style = style.copy(color = c.quiet, textAlign = TextAlign.End))
                Box(Modifier.weight(1f).horizontalScroll(horizontal)) {
                    BasicTextField(
                        value = text,
                        onValueChange = { world.personEdited(it) },
                        readOnly = world.typing || world.readOnly != null,
                        textStyle = style,
                        cursorBrush = SolidColor(c.ink),
                        interactionSource = source,
                        onTextLayout = { laid[1] = it; reportCaret() },
                        modifier = Modifier
                            .widthIn(min = room - gutter - 8.dp)
                            .onGloballyPositioned { laid[0] = it; reportCaret() }
                            .cursor(CursorMode.TEXT, fontSize = style.fontSize, singleLine = false, focused = focused, reason = if (world.typing) "Ai is still typing" else world.readOnly)
                            .reportsTextFocus()
                            .onFocusChanged { if (!it.isFocused) world.saveEditor() }
                            .padding(end = 16.dp),
                    )
                }
            }
        }
        ScrollbarFor(vertical)
    }
}

/** A file too large to edit in place: its lines, read-only and drawn as they scroll into view, and Open as page. */
@Composable
private fun LargeFile(h: NeueHolders, path: String) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val lines = remember(h.world.editorText) { h.world.editorText.lines() }
    val code = NuType.text(f)
    val list = rememberLazyListState()
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Words("Over a megabyte: read-only here.", quiet = true, maxLines = 1)
            Action("Open as page", { openAddress(h, WorldAddress.File(path)) }, goes = true)
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            LazyColumn(Modifier.fillMaxSize(), state = list) {
                itemsIndexed(lines) { i, line ->
                    Row {
                        NuText((i + 1).toString(), Modifier.width(64.dp).padding(end = 14.dp), style = code.copy(color = c.quiet, textAlign = TextAlign.End), maxLines = 1)
                        NuText(line, style = code, color = c.ink, maxLines = 1)
                    }
                }
            }
            ScrollbarFor(list)
        }
    }
}

package com.kaiharimoto.neue.world.apps

import com.kaiharimoto.neue.world.CardChip
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.apps.AppLinks
import com.kaiharimoto.mastertool.core.world.apps.Tone
import com.kaiharimoto.mastertool.core.world.apps.UiEvent
import com.kaiharimoto.mastertool.core.world.apps.UiNode
import com.kaiharimoto.mastertool.core.world.apps.UiOption
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.ai.ChatCard
import com.kaiharimoto.neue.ai.MarkdownBlock
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.world.BoardBody
import com.kaiharimoto.neue.world.desk.deskTarget
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

/*
 * An app Ai made, drawn (`docs/world/DESKTOP.md` §8.4): its screen, the tree its `view` returned, read by `UiTree` and
 * drawn with Neue's own components, so an app looks like the app it lives in — since Neue UI (NEUE-UI §6, §14) its words,
 * Labels, actions and choices: no boxes, rules or fills. Nothing here takes a colour, a font, a size or a place from the
 * app: the widget list is the whole vocabulary. A node that would not read says why in its place; a widget from a newer
 * build says so; a call that threw is one line over the app, with its line in `main.js`.
 */

/** The spacing scale `s1`–`s6` (§8.4), in dp; 0 is none. */
private fun space(n: Int): Dp = when (n) {
    0 -> 0.dp
    1 -> 4.dp
    2 -> 8.dp
    3 -> 12.dp
    4 -> 16.dp
    5 -> 24.dp
    else -> 32.dp
}

/** A number as an event carries it: whole numbers as whole. */
private fun num(d: Double): JsonPrimitive = if (d == Math.floor(d) && kotlin.math.abs(d) < 1e15) JsonPrimitive(d.toLong()) else JsonPrimitive(d)

private fun fmt(d: Double): String = if (d == Math.floor(d) && kotlin.math.abs(d) < 1e15) d.toLong().toString() else "%.2f".format(d)

/** What a widget sends: the window's [send], with the widget's id. */
private class Sender(val app: String, val send: (id: String, type: String, value: JsonElement) -> Unit, val live: (id: String, value: JsonElement, done: Boolean) -> Unit, val waits: () -> Boolean)

/** The id a widget's events carry, for the avatar to walk to it (`world_app press`, §5.2). */
private fun idOf(n: UiNode): String? = when (n) {
    is UiNode.Button -> n.id.ifEmpty { null }
    is UiNode.Input -> n.id
    is UiNode.Stepper -> n.id
    is UiNode.Slider -> n.id
    is UiNode.Select -> n.id
    is UiNode.Segmented -> n.id
    is UiNode.Toggle -> n.id
    is UiNode.Checks -> n.id
    is UiNode.CardPicker -> n.id
    is UiNode.DeckPicker -> n.id
    is UiNode.Table -> n.id
    is UiNode.Cards -> n.id
    is UiNode.Card -> n.id
    else -> null
}

/**
 * The window of the app [slug] (§8): its screen, its state on disk, its errors and its versions. The desktop's frame
 * (title bar, tile, `by Ai`) stands round it; this is the body.
 */
@Composable
fun AppWindow(h: NeueHolders, slug: String, modifier: Modifier = Modifier) {
    val apps = h.world.apps
    val host = remember(slug, h.world.open?.id) { apps.host(slug) }
    LaunchedEffect(slug) { apps.opened(slug) }
    val sender = remember(host) {
        Sender(
            app = com.kaiharimoto.mastertool.core.world.desk.AppRef.Made(slug).key,
            send = { id, type, value -> apps.send(host, id, type, value) },
            live = { id, value, done -> apps.sendLive(host, id, value, done) },
            waits = { !host.idle },
        )
    }
    Column(modifier.fillMaxSize()) {
        // What went wrong, in words with its line, over the app: never a blank window. A line in the window's own words, in
        // Medium (NEUE-UI §6.12), where it stood in reversed ink.
        host.failure?.let { f ->
            Row(
                Modifier.fillMaxWidth().padding(start = 12.dp, end = 4.dp, top = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Words(f.words, Modifier.weight(1f), medium = true, maxLines = 3)
                Action("Show code", { showCode(h, slug, f.line) }, goes = true)
                if (host.offerFresh) Action("Start fresh", { apps.startFresh(slug) })
            }
        }
        host.note?.let { n ->
            Row(
                Modifier.fillMaxWidth().padding(start = 12.dp, end = 4.dp, top = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Words(n, Modifier.weight(1f), quiet = true)
                Action("Dismiss", { host.note = null })
            }
        }
        val tree = host.tree
        Box(Modifier.fillMaxWidth().weight(1f)) {
            when {
                host.missing -> EmptyState("No such app.", "It was deleted, or has not reached this device yet.")
                tree == null && host.failure == null -> Words("Starting…", Modifier.padding(16.dp), quiet = true)
                tree == null -> EmptyState("It did not start.", "Its first call failed: the line above says where. Ask ${h.ai.name} to fix it, or open its code.")
                else -> Column(
                    Modifier
                        .fillMaxSize()
                        .alpha(if (host.stale) 0.45f else 1f)
                        .verticalScroll(rememberScrollState())
                        .padding(16.dp),
                ) {
                    Node(h, tree.root, sender)
                }
            }
        }
    }
}

/** Opens the app's code in the Editor, at [line] where a call failed. */
internal fun showCode(h: NeueHolders, slug: String, line: Int? = null) {
    val world = h.world
    world.openHere(WorldApps.codePath(slug))
    world.apps.windows.open(com.kaiharimoto.mastertool.core.world.desk.BuiltInApp.EDITOR.ref, WorldEvent.YOU)
    if (line != null) h.neue.note = Note("The error is at line $line")
}

@Composable
private fun Node(h: NeueHolders, n: UiNode, s: Sender, inRow: Boolean = false) {
    // A widget with an id is a place the avatar can go: reported from layout, never composition (§5.2).
    val id = idOf(n)
    if (id != null) {
        Box(Modifier.deskTarget(h, s.app, com.kaiharimoto.mastertool.core.world.desk.Anchor.WIDGET, id)) { Widget(h, n, s, inRow) }
    } else {
        Widget(h, n, s, inRow)
    }
}

@Composable
private fun Widget(h: NeueHolders, n: UiNode, s: Sender, inRow: Boolean) {
    when (n) {
        is UiNode.Col -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space(n.gap))) {
            n.children.forEachIndexed { i, k -> key(i) { Node(h, k, s) } }
        }
        is UiNode.Row -> Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space(n.gap)), verticalAlignment = Alignment.Top) {
            // Every child shares the row by its weight, 1 when it names none (§8.4).
            n.children.forEachIndexed { i, k ->
                key(i) { Box(Modifier.weight((k.weight ?: 1).toFloat())) { Node(h, k, s, inRow = true) } }
            }
        }
        is UiNode.Grid -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space(n.gap))) {
            n.children.chunked(n.columns).forEachIndexed { r, row ->
                key(r) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space(n.gap))) {
                        row.forEach { k -> Box(Modifier.weight(1f)) { Node(h, k, s, inRow = true) } }
                        repeat(n.columns - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }
        // A section is its name in Label with space over it; a divider is space (NEUE-UI §6.13).
        is UiNode.Section -> Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(n.title)
            n.children.forEachIndexed { i, k -> key(i) { Node(h, k, s) } }
        }
        is UiNode.Divider -> Space(height = NuGrid.line / 2)
        is UiNode.Space -> Spacer(Modifier.height(space(n.size)))
        // An app's text is words: strong in Medium, muted in quiet; its own `mono` is words too (NEUE-UI §3).
        is UiNode.Text -> Words(n.text, medium = n.tone == Tone.STRONG, quiet = n.tone == Tone.MUTED)
        is UiNode.Kv -> Column(Modifier.fillMaxWidth()) {
            n.rows.forEach { (k, v) ->
                Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(k, Modifier.weight(1f), quiet = true, maxLines = 2)
                    Words(v, maxLines = 1)
                }
            }
        }
        // One figure in Title, its name in Medium under it, its note in quiet (NEUE-UI §3, `Figure`).
        is UiNode.Stat -> Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Title(n.value)
            if (n.label.isNotBlank()) Words(n.label, medium = true)
            if (n.note.isNotBlank()) Words(n.note, quiet = true)
        }
        is UiNode.Note -> Words(n.text, quiet = true)
        is UiNode.Markdown -> AppMarkdown(h, n.text)
        is UiNode.Button -> AppButton(h, n, s)
        is UiNode.Input -> AppInput(n, s)
        is UiNode.Stepper -> Part(n.label, n.hint) {
            // Whole steps on the kit's amount; a fractional one would need another control, and is shown as the value.
            val step = n.step.coerceAtLeast(1.0)
            Amount(
                n.value.toInt(),
                { v -> s.send(n.id, UiEvent.CHANGE, num((v.toDouble()).coerceIn(n.min, n.max))) },
                min = n.min.toInt(),
                max = n.max.toInt(),
                name = n.label.ifBlank { null },
            )
            if (step != 1.0) Words("steps of ${fmt(step)}", quiet = true)
        }
        is UiNode.Slider -> AppSlider(n, s)
        is UiNode.Select -> Part(n.label, null) {
            val none = UiOption("", "Choose")
            val opts = if (n.value == null) listOf(none) + n.options else n.options
            Choice.menu(opts.firstOrNull { it.value == n.value } ?: none, opts, { it.label }, { o -> if (o.value.isNotEmpty()) s.send(n.id, UiEvent.CHANGE, JsonPrimitive(o.value)) }, Modifier.fillMaxWidth(), name = n.label.ifBlank { null })
        }
        is UiNode.Segmented -> Part(n.label, null) {
            Choice.row(n.options.firstOrNull { it.value == n.value } ?: n.options.first(), n.options, { it.label }, { o -> s.send(n.id, UiEvent.CHANGE, JsonPrimitive(o.value)) }, Modifier.flushStart())
        }
        // A switch in a form is its name and two state words, `On  Off` (NEUE-UI §6.5).
        is UiNode.Toggle -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            if (n.label.isNotBlank()) Words(n.label)
            Toggle(n.value, { v -> s.send(n.id, UiEvent.CHANGE, JsonPrimitive(v)) }, name = n.label.ifBlank { null })
        }
        // Each option a word that stays on: Medium when it is checked, quiet when it is not.
        is UiNode.Checks -> Part(n.label, null) {
            Column(Modifier.flushStart()) {
                n.options.forEach { o ->
                    val on = o.value in n.values
                    Toggle(on, { v ->
                        val next = if (v) n.values + o.value else n.values - o.value
                        s.send(n.id, UiEvent.CHANGE, JsonArray(next.distinct().map(::JsonPrimitive)))
                    }, name = o.label, bar = true)
                }
            }
        }
        is UiNode.CardPicker -> CardPicker(h, n, s)
        is UiNode.DeckPicker -> DeckPicker(h, n, s)
        is UiNode.Table -> AppTable(h, n, s)
        is UiNode.Cards -> CardStrip(h, n, s)
        is UiNode.Card -> AppCard(h, n, s)
        is UiNode.Board -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (n.title.isNotBlank()) Label(n.title)
            // A chart in an app is the same chart as on a page: the boards' painter, at the window's width, known by what
            // it draws rather than by a frame (NEUE-UI §6.13).
            val board = remember(n) { Board("app", n.title, n.kind.id, n.payload) }
            BoardBody(h, board, h.world.open?.id.orEmpty(), Modifier.fillMaxWidth().height(260.dp))
        }
        // Progress in words and a figure (NEUE-UI §6.15).
        is UiNode.Progress -> Working(n.label.ifBlank { "Progress" }, "${(n.value.coerceIn(0.0, 1.0) * 100).toInt()}%")
        is UiNode.Empty -> Words(n.text, Modifier.padding(vertical = 16.dp), quiet = true)
        is UiNode.Broken -> BrokenLine("${n.kind}: ${n.why}")
        is UiNode.Unknown -> BrokenLine("“${n.kind}” is a widget from a newer version of the app: update to see it.")
    }
}

/** A part of the screen that would not draw, said in its place in the window's own words (NEUE-UI §6.12). */
@Composable
private fun BrokenLine(text: String) {
    Words(text, Modifier.fillMaxWidth().padding(vertical = 4.dp), medium = true, maxLines = 3)
}

/** A label over a control, with its hint under (NEUE-UI §6.11). */
@Composable
private fun Part(label: String, hint: String?, content: @Composable () -> Unit) {
    Column {
        if (label.isNotBlank()) Label(label)
        content()
        if (!hint.isNullOrBlank()) Words(hint, quiet = true)
    }
}

/** The chat's markdown; only `world://` addresses are links, under the words, and `[[Card]]` opens a card. */
@Composable
private fun AppMarkdown(h: NeueHolders, text: String) {
    val blocks = remember(text) { ChatMarkdown.parse(text) }
    val links = remember(text) { Regex("""world://[^\s)\]>"']+""").findAll(text).map { it.value }.filter(AppLinks::allowed).distinct().take(8).toList() }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        blocks.forEach { MarkdownBlock(h.ai, it) }
        if (links.isNotEmpty()) {
            Row(Modifier.flushStart()) {
                links.forEach { a -> Action(a.removePrefix("world://"), { h.world.browser.show(a) }, goes = true) }
            }
        }
    }
}

@Composable
private fun AppButton(h: NeueHolders, n: UiNode.Button, s: Sender) {
    Action(
        n.label.ifBlank { n.id.ifBlank { "Press" } },
        {
            // Done by the desktop on the person's press, never by the app's code (§8.4).
            n.copy?.let {
                Platform.copy(it)
                h.neue.note = Note("Copied")
            }
            n.open?.let { h.world.browser.show(it) }
            if (n.id.isNotEmpty()) s.send(n.id, UiEvent.PRESS, JsonPrimitive(true))
        },
        Modifier.flushStart(),
        primary = n.primary,
        enabled = !n.disabled,
        reason = "The app has it turned off",
    )
}

/** What an app's field says, and the app's own value it was last set against. */
private class Line(var seen: String) {
    var text by mutableStateOf(seen)

    /** The app's value taken; a number that is the one written stays as it is written ("1." on the way to "1.5"). */
    fun follow(n: UiNode.Input) {
        seen = n.value
        if (!n.number || n.value.toDoubleOrNull() != text.trim().toDoubleOrNull()) text = n.value
    }
}

/** A field committed with Enter or on leaving it; a [UiNode.Input.live] one sends as it is typed. Never a password. */
@Composable
private fun AppInput(n: UiNode.Input, s: Sender) {
    val line = remember(n.id) { Line(n.value) }
    // What the app makes of the line is the line's, once it has heard all of it: an answer to its first letters never takes
    // back the ones typed since (B339).
    if (n.value != line.seen && !(n.live && s.waits())) line.follow(n)
    var text by line::text
    fun value(t: String): JsonElement? = if (!n.number) JsonPrimitive(t) else t.trim().toDoubleOrNull()?.let { d ->
        num(d.coerceIn(n.min ?: Double.NEGATIVE_INFINITY, n.max ?: Double.POSITIVE_INFINITY))
    }
    fun commit() {
        if (text != n.value) value(text)?.let { s.send(n.id, UiEvent.CHANGE, it) }
    }
    Part(n.label, n.hint) {
        Field(
            text,
            { t ->
                text = t
                line.seen = n.value
                if (n.live) value(t)?.let { s.live(n.id, it, false) }
            },
            Modifier.fillMaxWidth(),
            placeholder = n.placeholder,
            onSubmit = { commit() },
            onFocusChange = { focused -> if (!focused) commit() },
        )
    }
}

/** A slider: let go, it sends; a live one also sends as it moves, at most eight a second, the last always delivered. */
@Composable
private fun AppSlider(n: UiNode.Slider, s: Sender) {
    var v by remember(n.id, n.value) { mutableStateOf(n.value.toFloat()) }
    val steps = if (n.step > 0) (((n.max - n.min) / n.step).toInt() - 1).coerceAtLeast(0) else 0
    // An amount, `−  0.4  +` (NEUE-UI §14): the glyphs step, a drag across the figure scrubs; let go, it sends.
    Part(n.label, n.hint) {
        Amount(
            v,
            { x ->
                v = x
                if (n.live) s.live(n.id, num(x.toDouble()), false)
            },
            Modifier
                .flushStart()
                .pointerInput(n.id) {
                    awaitPointerEventScope {
                        while (true) {
                            val e = awaitPointerEvent(PointerEventPass.Final)
                            if (e.type == PointerEventType.Release) s.live(n.id, num(v.toDouble()), true)
                        }
                    }
                },
            range = n.min.toFloat()..n.max.toFloat(),
            steps = steps,
            name = n.label.ifBlank { null },
            valueText = fmt(v.toDouble()),
        )
    }
}

/** The pool's own search: a name typed, the nearest cards offered; the app gets a passcode. */
@Composable
private fun CardPicker(h: NeueHolders, n: UiNode.CardPicker, s: Sender) {
    val index = h.builder.index
    val chosen = remember(n.value, index.size) { n.value?.let { index.byId(CardId(it))?.name } }
    var query by remember(n.id, n.value) { mutableStateOf(chosen.orEmpty()) }
    var open by remember { mutableStateOf(false) }
    val found = remember(query, open, index.size) {
        if (!open || query.trim().length < 2) emptyList() else index.search(query, scope = SearchScope.NAMES, limit = 6).cards
    }
    Part(n.label, null) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            // The card chosen, as its art: known by its picture before its name is read.
            if (chosen != null && !open) CardChip(h, chosen, 26.dp)
            Field(
                query,
                { t -> query = t; open = true },
                Modifier.weight(1f),
                placeholder = "Search the cards",
                onSubmit = { found.firstOrNull()?.let { card -> s.send(n.id, UiEvent.CHANGE, JsonPrimitive(card.id.value)); query = card.name; open = false } },
            )
        }
        // The nearest cards under the field, a line each, the row under the pointer named by the cursor (NEUE-UI §6.14).
        if (found.isNotEmpty()) {
            Column(Modifier.fillMaxWidth()) {
                found.forEach { card ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .cursorPointer(caption = "Choose")
                            .muClickable {
                                s.send(n.id, UiEvent.CHANGE, JsonPrimitive(card.id.value))
                                query = card.name
                                open = false
                            }
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        CardChip(h, card.name, 20.dp)
                        Words(card.name, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** The library's decks: the app gets a deck's id. */
@Composable
private fun DeckPicker(h: NeueHolders, n: UiNode.DeckPicker, s: Sender) {
    var decks by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    LaunchedEffect(Unit) {
        val open = h.builder.deckId?.let { listOf(it to "${h.builder.deckName} (open)") }.orEmpty()
        decks = open + h.deps.deckRepository.all().map { it.entry.id to it.entry.name }.filter { (id, _) -> open.none { it.first == id } }.sortedBy { it.second.lowercase() }
    }
    val none = "" to "Choose a deck"
    val options = listOf(none) + decks
    Part(n.label, null) {
        Choice.menu(options.firstOrNull { it.first == n.value } ?: none, options, { it.second }, { d -> if (d.first.isNotEmpty()) s.send(n.id, UiEvent.CHANGE, JsonPrimitive(d.first)) }, Modifier.fillMaxWidth(), name = "deck")
    }
}

/** The World's table, a page of rows at a time; a pickable row sends `pick` with its number, a row with an address opens it. */
@Composable
private fun AppTable(h: NeueHolders, n: UiNode.Table, s: Sender) {
    var page by remember(n.id, n.rows.size) { mutableStateOf(0) }
    val pages = ((n.rows.size + PAGE - 1) / PAGE).coerceAtLeast(1)
    val shown = n.rows.drop(page * PAGE).take(PAGE)
    // NEUE-UI §6.14: the header as Labels, rows on lines, no rules and no zebra; the row under the pointer is the cursor's.
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
            n.columns.forEach { col -> Label(col, Modifier.weight(1f).padding(horizontal = 8.dp)) }
        }
        shown.forEachIndexed { i, row ->
            val at = page * PAGE + i
            val address = n.open.getOrNull(at)
            val acts = n.pickable || address != null
            Row(
                Modifier
                    .fillMaxWidth()
                    .let { m ->
                        if (!acts) m else m.cursorPointer(caption = if (address != null) "Open" else "Pick").muClickable {
                            if (address != null) h.world.browser.show(address)
                            if (n.pickable) s.send(n.id ?: "table", UiEvent.PICK, JsonPrimitive(at))
                        }
                    }
                    .padding(vertical = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                n.columns.indices.forEach { col ->
                    val cell = row.getOrElse(col) { "" }
                    if (col in n.cardColumns && cell.isNotBlank()) {
                        // A column the app marked as cards: each card's art beside its name (never guessed from the words).
                        Row(Modifier.weight(1f).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            CardChip(h, cell, 20.dp)
                            Words(cell, maxLines = 2)
                        }
                    } else {
                        Words(cell, Modifier.weight(1f).padding(horizontal = 8.dp), maxLines = 2)
                    }
                }
            }
        }
        if (n.rows.isEmpty()) Words("No rows.", Modifier.padding(8.dp), quiet = true)
        if (pages > 1 || n.more > 0) {
            Row(Modifier.fillMaxWidth().padding(start = 8.dp, top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Label("${page * PAGE + 1}–${minOf(n.rows.size, (page + 1) * PAGE)} of ${n.rows.size + n.more}", quiet = true)
                Spacer(Modifier.weight(1f))
                Glyph("‹", { page-- }, label = "Previous page", enabled = page > 0, reason = "The first page")
                Glyph("›", { page++ }, label = "Next page", enabled = page < pages - 1, reason = "The last page")
            }
        }
    }
}

private const val PAGE = 50

/**
 * One card (`ui.card`): its art small beside its label, or [UiNode.Card.large] on its own a card a reader can study. The
 * pointer on it reads it in the inspector and a click opens it large (`ChatCard`); a pickable card sends `pick`.
 */
@Composable
private fun AppCard(h: NeueHolders, n: UiNode.Card, s: Sender) {
    val index = h.builder.index
    val name = remember(n.card, index.size) { n.card.toIntOrNull()?.let { index.byId(CardId(it))?.name } ?: n.card }
    val pick = Modifier.let { m ->
        if (!n.pickable) m else m.cursorPointer(caption = "Pick").pointerInput(n.card) {
            awaitPointerEventScope {
                while (true) {
                    val e = awaitPointerEvent(PointerEventPass.Initial)
                    if (e.type == PointerEventType.Release) s.send(n.id ?: "card", UiEvent.PICK, JsonPrimitive(n.card))
                }
            }
        }
    }
    if (n.large) {
        Column(pick, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            ChatCard(h.ai, name, 168.dp)
            if (n.label.isNotBlank()) Words(n.label, maxLines = 2)
        }
    } else {
        Row(pick, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            ChatCard(h.ai, name, 34.dp)
            // The card's own name first, whole where it can be: the label says what it is to the app, under it.
            Column {
                Words(name, maxLines = 2)
                if (n.label.isNotBlank() && n.label != name) Words(n.label, quiet = true, maxLines = 2)
            }
        }
    }
}

/** A strip of card art; a pickable card sends `pick` with what the app named it by. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CardStrip(h: NeueHolders, n: UiNode.Cards, s: Sender) {
    val index = h.builder.index
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        n.cards.forEachIndexed { i, raw ->
            val name = remember(raw, index.size) { raw.toIntOrNull()?.let { index.byId(CardId(it))?.name } ?: raw }
            key(i) {
                Box(
                    Modifier.let { m ->
                        if (!n.pickable) m else m.cursorPointer(caption = "Pick").pointerInput(raw) {
                            awaitPointerEventScope {
                                while (true) {
                                    val e = awaitPointerEvent(PointerEventPass.Initial)
                                    if (e.type == PointerEventType.Release) s.send(n.id ?: "cards", UiEvent.PICK, JsonPrimitive(raw))
                                }
                            }
                        }
                    },
                ) { ChatCard(h.ai, name, 72.dp) }
            }
        }
    }
}

/** Words a window's frame may show beside the name: the version. */
fun WorldApps.context(slug: String): String = manifest(slug)?.let { "v${it.version}" }.orEmpty()

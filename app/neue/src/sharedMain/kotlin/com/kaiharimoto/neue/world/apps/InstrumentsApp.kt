package com.kaiharimoto.neue.world.apps

import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.world.FieldKind
import com.kaiharimoto.mastertool.core.world.FormField
import com.kaiharimoto.mastertool.core.world.InstrumentForm
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date

/*
 * Instruments (`docs/world/DESKTOP.md` §3): the engineered studies as an app — their list on the left (name and question),
 * a form on the right made from the instrument's declared arguments (`InstrumentForm`), Run. Its lines go to the Terminal
 * and its boards open as pages; the last runs are listed under the form with Open pages. In Neue UI's words (NEUE-UI §6):
 * the chosen instrument in Medium, the form's labels above their fields, space where the rules were.
 */

private val CLOCK = SimpleDateFormat("HH:mm")

/** Instruments' window body. */
@Composable
fun InstrumentsApp(h: NeueHolders, modifier: Modifier = Modifier) {
    val apps = h.world.apps
    var chosen by remember { mutableStateOf(apps.instrumentsPick ?: InstrumentForm.ALL.first().instrument) }
    LaunchedEffect(apps.instrumentsPick) {
        apps.instrumentsPick?.let {
            chosen = it
            apps.instrumentsPick = null
        }
    }
    val phone = LocalPhone.current
    BoxWithConstraints(modifier.fillMaxSize()) {
        val wide = maxWidth >= 600.dp && !phone
        if (wide) {
            Row(Modifier.fillMaxSize()) {
                InstrumentList(Modifier.width(240.dp).fillMaxHeight(), chosen) { chosen = it }
                // Two panes a pane's gap apart (NEUE-UI §6.13): the list is known by what it holds.
                Box(Modifier.width(NuGrid.gutter))
                key(chosen) { InstrumentFormView(h, chosen, Modifier.weight(1f).fillMaxHeight()) }
            }
        } else {
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxWidth().padding(12.dp)) {
                    Choice.menu(InstrumentForm.of(chosen) ?: InstrumentForm.ALL.first(), InstrumentForm.ALL, { title(it.instrument) }, { chosen = it.instrument }, Modifier.fillMaxWidth(), name = "instrument")
                }
                key(chosen) { InstrumentFormView(h, chosen, Modifier.fillMaxWidth().weight(1f)) }
            }
        }
    }
}

private fun title(name: String) = name.replace('_', ' ').replaceFirstChar(Char::titlecase)

@Composable
private fun InstrumentList(modifier: Modifier, chosen: String, onPick: (String) -> Unit) {
    Column(modifier.verticalScroll(rememberScrollState()).padding(vertical = 8.dp)) {
        InstrumentForm.ALL.forEach { f ->
            // The chosen one in Medium (NEUE-UI §6.14), its question under it in quiet.
            val on = f.instrument == chosen
            Column(
                Modifier
                    .fillMaxWidth()
                    .cursorPointer(caption = if (on) null else "Choose")
                    .muClickable { onPick(f.instrument) }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Words(title(f.instrument), medium = on, maxLines = 1)
                Words(f.question, quiet = true, maxLines = 2)
            }
        }
    }
}

/** The form for [name]: a field per declared argument, filled with its default; Run; the last runs. */
@Composable
private fun InstrumentFormView(h: NeueHolders, name: String, modifier: Modifier) {
    val world = h.world
    val form = InstrumentForm.of(name) ?: return
    val values = remember(name) { mutableStateMapOf<String, String>().apply { form.fields.forEach { put(it.name, it.default) } } }
    var problem by remember(name) { mutableStateOf<String?>(null) }
    // The answer, here under its form (Phase G, G.3): the lines it printed, as well as in the Terminal.
    var answer by remember(name) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val blocked = when {
        world.open == null -> "Open a world first"
        world.running != null -> "Something is running"
        else -> null
    }
    val runs = world.activity.filter { it.kind == WorldEvent.Kind.RUN && it.run?.lang == "instrument" && it.run?.path == name }.takeLast(5).reversed()
    Column(modifier.verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Column {
            Label("Instrument", quiet = true)
            Title(form.question, maxLines = 3)
            Action("What it answers", { world.browser.show(WorldAddress.Instrument(name).format()) }, Modifier.flushStart(), goes = true)
        }
        form.fields.forEach { f -> key(f.name) { FormFieldView(h, f, values[f.name].orEmpty()) { values[f.name] = it } } }
        problem?.let { Words(it) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Action("Run", {
                form.args(values).fold({ args ->
                    problem = null
                    answer = null
                    scope.launch { world.tool(name, args, WorldEvent.YOU).onSuccess { answer = it.record.out }.onFailure { problem = it.message } }
                }, { problem = it.message })
            }, Modifier.flushStart(), primary = true, enabled = blocked == null, reason = blocked)
            Words("Its answer is here and in the Terminal; its boards open as pages.", quiet = true)
        }
        answer?.takeIf { it.isNotBlank() }?.let { out ->
            Column(Modifier.fillMaxWidth()) {
                Label("The answer")
                out.lines().filter { it.isNotBlank() }.take(40).forEach { line -> Words(line.trim()) }
            }
        }
        if (runs.isNotEmpty()) {
            Label("Last runs", Modifier.padding(top = 8.dp), quiet = true)
            runs.mapNotNull { e -> e.run?.let { e to it } }.forEach { (e, r) ->
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Label(CLOCK.format(Date(e.t)), quiet = true)
                    Words("${r.ms} ms · ${r.boards.size} page${if (r.boards.size == 1) "" else "s"}", Modifier.weight(1f), quiet = true, maxLines = 1)
                    if (r.boards.isNotEmpty()) Action("Open pages", {
                        r.boards.forEach { id -> world.browser.shown(id, raise = false, by = WorldEvent.YOU, group = "run@${e.t}") }
                        world.browser.show(WorldAddress.Board(r.boards.first()).format())
                    }, goes = true)
                    Action("The run", { world.browser.show(WorldAddress.Run(e.t).format()) }, goes = true)
                }
            }
        }
    }
}

/** One argument as its kind of field (§3): decks a select, conditions and cards lines, choices segments, a switch. */
@Composable
private fun FormFieldView(h: NeueHolders, f: FormField, value: String, onChange: (String) -> Unit) {
    // Its label above, the value on the line below (NEUE-UI §6.11).
    Column {
        Label(f.label)
        when (f.kind) {
            FieldKind.DECK -> DeckField(h, value, onChange)
            FieldKind.CONDITIONS, FieldKind.CARDS, FieldKind.JSON -> {
                Lines(value, onChange, f.hint)
                // Conditions built from the open deck's groups (Phase G, G.3): a chip adds its group, a line each.
                if (f.kind == FieldKind.CONDITIONS) GroupChips(h) { clause ->
                    onChange(if (value.isBlank()) clause else value.trimEnd() + "\n" + clause)
                }
            }
            FieldKind.CONDITION -> {
                Field(value, onChange, Modifier.fillMaxWidth(), placeholder = f.hint, dense = true)
                GroupChips(h) { clause -> onChange(if (value.isBlank()) clause else "${value.trimEnd()} & $clause") }
            }
            FieldKind.CHOICE -> if (f.options.size in 2..5) {
                Choice.row(value.ifEmpty { f.options.first() }, f.options, { it.replaceFirstChar(Char::titlecase) }, onChange, Modifier.flushStart())
            } else {
                Choice.menu(value.ifEmpty { f.options.firstOrNull().orEmpty() }, f.options, { it }, onChange, name = f.label)
            }
            // Each choice a word that stays on (NEUE-UI §6.5): Medium when it is in, quiet when it is out.
            FieldKind.CHOICES -> Row(Modifier.flushStart()) {
                val on = value.split(',').map { it.trim() }.filter { it.isNotEmpty() }
                f.options.forEach { o ->
                    Toggle(o in on, { v -> onChange((if (v) on + o else on - o).distinct().joinToString(", ")) }, name = o, bar = true)
                }
            }
            FieldKind.SWITCH -> Toggle(value.lowercase() in setOf("true", "yes", "on", "1"), { onChange(it.toString()) }, Modifier.flushStart(), name = f.label)
            FieldKind.NUMBER, FieldKind.NUMBERS -> Field(value, onChange, Modifier.width(200.dp), placeholder = f.default.ifEmpty { "${f.min}–${f.max}" }, dense = true)
            else -> Field(value, onChange, Modifier.fillMaxWidth(), placeholder = f.hint, dense = true)
        }
        if (f.hint.isNotBlank() && f.kind !in setOf(FieldKind.CONDITIONS, FieldKind.CARDS, FieldKind.JSON, FieldKind.CONDITION, FieldKind.CARD, FieldKind.GROUP)) Words(f.hint, quiet = true)
    }
}

/** The open deck's groups as words, each a press that hands back its clause, `"Starters">=1`; nothing when it has none. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun GroupChips(h: NeueHolders, add: (String) -> Unit) {
    val groups = h.builder.groups.ordered()
    if (groups.isEmpty()) return
    FlowRow(Modifier.flushStart()) {
        groups.forEach { g -> key(g.id) { Action("+ ${g.name}", { add("\"${g.name}\">=1") }, caption = "Add ${g.name}") } }
        Action("+ Ungrouped", { add("Ungrouped<=1") }, caption = "Add Ungrouped")
    }
}

/**
 * A field of several lines — conditions, cards, or JSON — growing by lines under its label (NEUE-UI §6.11): no box, the
 * placeholder in quiet while it is empty, the caret its one mark.
 */
@Composable
private fun Lines(value: String, onChange: (String) -> Unit, hint: String) {
    val c = Nu.colors
    val style = NuType.text(LocalMuFonts.current).copy(color = c.ink)
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp, max = 160.dp)
            .cursor(CursorMode.TEXT, fontSize = style.fontSize, singleLine = false, focused = focused)
            .padding(vertical = 4.dp),
    ) {
        if (value.isEmpty()) MuText(hint, style = style, color = c.quiet)
        BasicTextField(
            value,
            onChange,
            Modifier.fillMaxWidth().reportsTextFocus(),
            textStyle = style,
            cursorBrush = SolidColor(c.ink),
            interactionSource = source,
        )
    }
}

/** A deck by name: the open deck by default (blank), or one of the library's. */
@Composable
private fun DeckField(h: NeueHolders, value: String, onChange: (String) -> Unit) {
    var decks by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    LaunchedEffect(Unit) { decks = h.deps.deckRepository.all().map { it.entry.id to it.entry.name }.sortedBy { it.second.lowercase() } }
    val open = "" to (h.builder.deckName.takeIf { h.builder.deckId != null }?.let { "The open deck · $it" } ?: "The open deck")
    val options = listOf(open) + decks
    Choice.menu(options.firstOrNull { it.first == value } ?: open, options, { it.second }, { onChange(it.first) }, Modifier.fillMaxWidth(), name = "deck")
}

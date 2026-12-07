package com.kaiharimoto.mastertool.studio

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.areAnyPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.cursor.CursorIconBox
import com.kaiharimoto.neue.cursor.CursorLayer
import com.kaiharimoto.neue.cursor.LocalCursor
import com.kaiharimoto.neue.cursor.NeueCursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Badge
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Figure
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Kbd
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalOverlays
import com.kaiharimoto.neue.kit.Menu
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.Meter
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuCheckbox
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.MuSwitch
import com.kaiharimoto.neue.kit.Notice
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.kit.Overlays
import com.kaiharimoto.neue.kit.Progress
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.kit.hold
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import org.jetbrains.skia.EncodedImageFormat
import java.io.File

/**
 * `tools/shoot.sh --kit=specimen` (Neue UI, slice 2): every component of the kit on one page, on the grid, in the look
 * `--theme=` asks for — the new names and Master UI's old ones beside them, which now draw the same — to set beside the
 * `00-specimen` board. `--kit-point=x,y` puts the pointer there (fractions of the page) and draws the cursor as the
 * headless studio does; `--kit-press=true` holds the button; `--kit-dialog=true` opens a dialog over it.
 */
fun kitShot(map: Map<String, String>, out: File, name: String) {
    val width = map["width"]?.toInt() ?: 1920
    val height = map["height"]?.toInt() ?: 1080
    val density = map["density"]?.toFloat() ?: 1f
    val look = if (map["theme"] == "ink") NuLook.DARK else NuLook.LIGHT
    val cursor = NeueCursor().apply { drawsTriangle = true }
    val overlays = Overlays()
    runBlocking(Dispatchers.Swing) {
        val scene = ImageComposeScene(width, height, Density(density), coroutineContext = coroutineContext) {
            NuTheme(look) {
                CompositionLocalProvider(LocalCursor provides cursor, LocalOverlays provides overlays) {
                    CursorIconBox(
                        cursor,
                        Modifier.fillMaxSize().hold().pointerInput(Unit) {
                            awaitPointerEventScope {
                                while (true) {
                                    val e = awaitPointerEvent(PointerEventPass.Initial)
                                    cursor.moved(if (e.type == PointerEventType.Exit) null else e.changes.firstOrNull()?.position, e.buttons.areAnyPressed)
                                }
                            }
                        },
                    ) {
                        Specimen()
                        if (map["kit-dialog"] == "true") Dialog()
                        OverlayLayer(overlays)
                        CursorLayer(cursor)
                    }
                }
            }
        }
        try {
            var nanos = 0L
            fun frames(n: Int) = repeat(n) { scene.render(nanos); nanos += 16_666_667L }
            frames(30)
            map["kit-point"]?.let { spec ->
                val (fx, fy) = spec.split(",").map { it.toFloat() }
                val at = Offset(fx * width, fy * height)
                scene.sendPointerEvent(PointerEventType.Enter, at)
                scene.sendPointerEvent(PointerEventType.Move, at)
                frames(4)
                if (map["kit-press"] == "true") {
                    scene.sendPointerEvent(PointerEventType.Press, at, buttons = PointerButtons(isPrimaryPressed = true), button = PointerButton.Primary)
                    frames(4)
                }
            }
            val png = scene.render(nanos).encodeToData(EncodedImageFormat.PNG) ?: error("no encode")
            File(out, "$name.png").writeBytes(png.bytes)
            println("[neue-studio] kit: ${File(out, "$name.png")}  ${width}x$height @${density}x; cursor ${cursor.debugResolve()} pointer ${cursor.pointer}")
        } finally {
            scene.close()
        }
    }
}

/** A row of the specimen: its name in module 1 (Label), what it shows from module 3, as Settings' rows stand. */
@Composable
private fun Line(name: String, content: @Composable RowScope.() -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Label(name, Modifier.width(NuGrid.span(2) + NuGrid.gutter))
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2), content = content)
    }
}

@Composable
private fun Specimen() {
    var play by remember { mutableStateOf("TCG") }
    var arrangement by remember { mutableStateOf("Fitted") }
    var autoSave by remember { mutableStateOf(true) }
    var groups by remember { mutableStateOf(true) }
    var side by remember { mutableStateOf(false) }
    var share by remember { mutableStateOf(0.12f) }
    var copies by remember { mutableStateOf(3) }
    var nameText by remember { mutableStateOf("Snake-Eye Fire King") }
    var search by remember { mutableStateOf("") }
    var palette by remember { mutableStateOf("Prism") }
    Row(Modifier.padding(NuGrid.margin), horizontalArrangement = Arrangement.spacedBy(NuGrid.pane)) {
        Column(Modifier.width(NuGrid.span(9)), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label("Neue UI")
            Title("The kit, in words")
            Box(Modifier.padding(top = NuGrid.line))
            Line("Text 14 / 20") { Words("Everything you read, and every action") }
            Line("Medium") { Words("What is chosen, on, or the one to press", medium = true) }
            Line("Label 12 / 16") { Label("Labels above what they name: 150 of 14,709 · Ctrl K") }
            Line("Quiet") { Words("Off, not chosen, disabled, a placeholder", quiet = true) }
            Line("Title 20 / 28") { Title("lab · 8000 · 58%") }
            Box(Modifier.padding(top = NuGrid.line / 2))
            Line("Actions") {
                Action("Import", {}, opens = true)
                Tip("Export the deck", kbd = "Ctrl E") { Action("Export", {}, opens = true) }
                Action("Picture", {}, opens = true)
                Action("Undo", {})
                Action("Redo", {}, enabled = false, reason = "Nothing to redo")
                Action("All decks", {}, goes = true)
                Action("Save", {}, primary = true)
            }
            Line("Glyphs") {
                for ((g, l) in listOf("←" to "Move left", "↑" to "Move up", "→" to "Move right", "↓" to "Move down", "×" to "Close", "‹" to "Previous", "›" to "Next")) Glyph(g, {}, label = l)
            }
            Line("Choice.row") {
                Choice.row(play, listOf("TCG", "OCG", "Genesys"), { it }, { play = it })
                Box(Modifier.width(NuGrid.pane))
                Choice.row(arrangement, listOf("As is", "Fitted", "Separate"), { it }, { arrangement = it })
            }
            Line("Choice.menu") { Choice.menu(palette, listOf("Prism", "Ink", "Paper", "Garden", "Deep sea", "Sunset", "Dusk"), { it }, { palette = it }, name = "palette") }
            Line("Toggle") {
                Toggle(autoSave, { autoSave = it }, name = "Auto save")
                Box(Modifier.width(NuGrid.pane))
                Toggle(groups, { groups = it }, name = "Groups", bar = true)
                Toggle(side, { side = it }, name = "Side", bar = true)
            }
            Line("Amount") {
                Amount(share, { share = it }, range = 0f..1f, steps = 99, name = "share", valueText = "${(share * 100).toInt()}%")
                Box(Modifier.width(NuGrid.pane))
                Amount(copies, { copies = it })
            }
            Line("Field") {
                Field(nameText, { nameText = it }, Modifier.width(NuGrid.span(3)), label = "Name")
                Field(search, { search = it }, Modifier.width(NuGrid.span(3)), label = "Search", placeholder = "Search 14,709 cards")
            }
            Line("Keys, busy, figure") {
                Words("Search"); Keys("Ctrl K")
                Box(Modifier.width(NuGrid.pane))
                Working("Art", "13,880 of 14,709")
                Box(Modifier.width(NuGrid.pane))
                Figure("Opens", "99")
            }
            Box(Modifier.padding(top = NuGrid.line / 2))
            Label("Master UI's names, now drawing the same", quiet = true)
            Line("MuButton, Segmented") {
                MuButton("Export", {}, variant = BtnVariant.PRIMARY)
                MuButton("Cancel", {}, variant = BtnVariant.GHOST)
                Segmented(arrangement, listOf("As is", "Fitted", "Separate"), { it }, { arrangement = it })
            }
            Line("MuSwitch, MuCheckbox, Tag") {
                MuSwitch(autoSave, { autoSave = it }, label = "Auto save")
                MuCheckbox(side, { side = it }, label = "Side")
                Tag("Hand traps", selected = true, onClick = {}, count = "6")
                Tag("Breakers", selected = false, onClick = {}, count = "8")
            }
            Line("Badge, Kbd, Progress, Meter, MuSelect") {
                Badge("12")
                Kbd("Ctrl K")
                Progress(0.48f)
                Meter(3, 5)
                MuSelect(palette, listOf("Prism", "Ink", "Paper"), { it }, { palette = it })
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
            Label("A menu, on a ground")
            Menu(
                listOf(
                    MenuEntry("Open it large", hint = "Hold") {},
                    MenuEntry("Add a copy", hint = "Right-click the pool") {},
                    MenuEntry("Take a copy out", hint = "Right-click") {},
                    MenuEntry("Move to the Side Deck", separatorBefore = true) {},
                    MenuEntry("Put in a group", hint = "→") {},
                    MenuEntry("Artwork 1 / 2", hint = "A") {},
                    MenuEntry("Write its effect…", separatorBefore = true, enabled = false, reason = "Ask for it first") {},
                    MenuEntry("Take every copy out", separatorBefore = true) {},
                ),
                onDismiss = {},
            )
            Label("A note")
            Notice("Saved lab", "Undo", {})
        }
    }
}

@Composable
private fun Dialog() {
    var name by remember { mutableStateOf("Snake-Eye Fire King") }
    var share by remember { mutableStateOf(12) }
    var plays by remember { mutableStateOf("Often") }
    MuDialog(
        title = "New opponent",
        onDismiss = {},
        description = "A deck in no web is sided against opponents you make here. Link a library decklist to it later.",
        footer = {
            Action("Cancel", {})
            Action("Add the opponent", {}, primary = true)
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
            Field(name, { name = it }, label = "Name")
            Column {
                Label("Their share of the field")
                Amount(share, { share = it }, max = 100)
            }
            Column {
                Label("Plays first")
                Choice.row(plays, listOf("Often", "Sometimes", "Never"), { it }, { plays = it })
            }
        }
    }
}

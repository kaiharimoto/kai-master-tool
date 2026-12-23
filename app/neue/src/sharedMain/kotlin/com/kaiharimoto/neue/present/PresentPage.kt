package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.platform.Platform
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.neue.kit.Working
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.present.PresentPrefs
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideView
import com.kaiharimoto.neue.present.paint.StyleDiagram
import com.kaiharimoto.neue.present.paint.ThemeSwatch
import com.kaiharimoto.neue.present.paint.rememberSlideFonts
import com.kaiharimoto.neue.theme.NuGrid
import java.text.SimpleDateFormat
import java.util.Date

/** The drawing context for [p], from the window's holders: its cards, pictures, faces and foil. */
@Composable
fun rememberSlideContext(h: NeueHolders, p: Presentation): SlideContext {
    val fonts = rememberSlideFonts()
    val index = h.builder.index
    val format = h.builder.format
    val foil = h.neue.prefs.foil
    return remember(p, fonts, index, format, foil) {
        SlideContext(p, fonts, { id -> index.byId(CardId(id)) }, { name -> h.present.bitmap(name) }, format, foil)
    }
}

/**
 * Present (1.0.70, `06`, `NEUE.md` §4o; kai: "a slideshow presentation creator that's animated
 * and interactive" for deck profiles). The library of presentations, or the one open in the
 * editor; the New dialog and the presenter hang off the holder.
 */
@Composable
fun PresentPage(h: NeueHolders) {
    val present = h.present
    LaunchedEffect(Unit) { if (!present.loaded) present.load() }
    val open = present.open
    if (open == null) PresentLibrary(h) else PresentEditor(h, open)
    if (present.creating) NewPresentationDialog(h)
    if (open != null) present.cropping?.let { PictureDetailDialog(h, open, it) }
    if (present.reviewing && open != null) ProfileCheckDialog(h, open)
    if (present.composingProfile && open != null) ProfileSlideDialog(h, open)
    present.progress?.let { message ->
        NuDialog("Present", { present.transfer?.cancel() }, footer = {
            Action("Cancel", { present.transfer?.cancel() })
        }) { Working(message) }
    }
    present.transferError?.let { problem ->
        NuDialog("Check the profile", { present.transferError = null }, footer = {
            Action("Close", { present.transferError = null }, primary = true)
        }) { Words(problem) }
    }
    present.confirmDelete?.let { p ->
        NuDialog(
            "Delete ${p.name}?",
            { present.confirmDelete = null },
            description = "Its slides, notes and takes go. Its pictures stay until no presentation uses them.",
            footer = {
                Action("Keep it", { present.confirmDelete = null })
                Action("Delete it", { present.delete(p); present.confirmDelete = null }, primary = true)
            },
        ) {}
    }
}

@Composable
private fun PresentLibrary(h: NeueHolders) {
    val present = h.present
    if (!present.loaded) return
    val all = present.library
    var query by remember { mutableStateOf("") }
    val filtered = remember(all, query) {
        val words = query.trim()
        if (words.isBlank()) all else all.filter { item ->
            listOfNotNull(item.name, item.creator, item.deck?.name).any { it.contains(words, ignoreCase = true) } ||
                item.slides.any { it.title.contains(words, ignoreCase = true) || it.section.orEmpty().contains(words, ignoreCase = true) }
        }
    }
    if (all.isEmpty()) {
        EmptyState(
            "No presentations yet.",
            "Start with your saved groups, card counts and guide. Or import an assistant outline (.json or .zip) or an editable travel copy (.neuepresent).",
        ) {
            Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                Action("New deck profile", { present.creating = true }, primary = true, opens = true)
                Action("Import", { ProfileService(h).importFile() }, opens = true)
            }
        }
        return
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Title("Presentations")
                Words(if (all.size == 1) "1 presentation" else "${all.size} presentations", quiet = true)
            }
            Action("Import", { ProfileService(h).importFile() }, opens = true)
            Action("New deck profile", { present.creating = true }, primary = true, opens = true)
        }
        if (all.size > 3 || query.isNotEmpty()) {
            Field(query, { query = it }, Modifier.fillMaxWidth(), placeholder = "Find a presentation, deck, creator or slide")
        }
        if (filtered.isEmpty()) Words("No matching presentations.", quiet = true)
        LazyVerticalGrid(
            GridCells.Adaptive(318.dp),
            Modifier.fillMaxSize(),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            items(filtered, key = { it.id }) { p -> LibraryTile(h, p) }
        }
    }
}

@Composable
private fun LibraryTile(h: NeueHolders, p: Presentation) {
    val present = h.present
    val ctx = rememberSlideContext(h, p)
    val show = remember(p) { CompiledShow(p) }
    val first = p.slides.firstOrNull { !it.hidden } ?: p.slides.firstOrNull()
    val start = first?.let { p.slides.indexOf(it) } ?: 0
    val source = remember { MutableInteractionSource() }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(
            Modifier.fillMaxWidth().aspectRatio(16f / 9f).slideEdge()
                .hoverable(source)
                .cursorPointer(label = "Open ${p.name}")
                .muClickable(interactionSource = source) { present.openIt(p) },
        ) {
            if (first != null) {
                SlideView(ctx, first, show.zone(start), show.stage(start), Modifier.fillMaxSize(), deck = { show.deckFrame(start) }, deckKeys = emptyList())
            }
        }
        Words(p.name, medium = true, maxLines = 2)
        Words(
            listOfNotNull(
                if (p.slides.size == 1) "1 slide" else "${p.slides.size} slides",
                p.deck?.name?.takeIf { it.isNotBlank() && !p.name.contains(it, ignoreCase = true) },
                if (p.profile != null) "Guide profile" else Presentation.styleName(p.style),
                SimpleDateFormat("d MMM").format(Date(p.updatedAt)),
            ).joinToString(" · "),
            quiet = true,
            maxLines = 2,
        )
        var moreAt by remember { mutableStateOf(androidx.compose.ui.geometry.Offset.Zero) }
        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
            Action("Open", { present.openIt(p) })
            Action("Present", { present.openIt(p); present.present() })
            if (Platform.os != DesktopOs.ANDROID) {
                Action("OBS", { present.openIt(p); present.present(forObs = true) },
                    caption = "Start in a separate slides window with private speaker notes")
            }
            // Its foot, in pixels: a fixed 30 px fell inside the button on a dense phone (the red team, 2026-10).
            Box(Modifier.onGloballyPositioned { moreAt = it.boundsInWindow().bottomLeft }) {
                Action("More", {
                    h.neue.menu = MenuSpec(
                        androidx.compose.ui.geometry.Offset(moreAt.x, moreAt.y + 4f),
                        listOf(
                            MenuEntry("Export travel copy") { ProfileService(h).travel(p) },
                            MenuEntry("Duplicate") { present.duplicate(p) },
                            MenuEntry("Delete", danger = true, separatorBefore = true) { present.confirmDelete = p },
                        ),
                    )
                }, opens = true)
            }
        }
    }
}

/**
 * A new presentation: a deck profile of a saved deck — its style, theme and camera chosen up
 * front, its skeleton made from the deck's groups — or a blank one.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NewPresentationDialog(h: NeueHolders) {
    val present = h.present
    val neue = h.neue
    val prefs = neue.prefs.present
    val requested = remember { present.guideStart }
    androidx.compose.runtime.DisposableEffect(Unit) { onDispose { present.guideStart = null } }
    val service = remember(h) { ProfileService(h) }
    var stored by remember { mutableStateOf<List<StoredDeck>>(emptyList()) }
    LaunchedEffect(Unit) { stored = h.deps.deckRepository.all().sortedBy { it.entry.name.lowercase() } }
    // The builder's open deck too, saved or not (R8): Ai's create could use it, the dialog could not.
    val builder = h.builder
    val unsaved = (builder.deck.main.isNotEmpty() || builder.deck.extra.isNotEmpty()) && (builder.deckId == null || builder.dirty)
    val openDeck = if (unsaved) DeckChoice("${builder.deckName.ifBlank { "Untitled deck" }} · open in the builder, unsaved") else null
    val decks = listOfNotNull(openDeck) + stored.map { DeckChoice(it.entry.name, it) }
    var deck by remember { mutableStateOf<DeckChoice?>(null) }
    LaunchedEffect(decks.size) {
        if (deck == null) deck = if (requested != null) decks.firstOrNull { it.stored?.entry?.id == requested }
            else decks.firstOrNull { it.stored == null } ?: decks.firstOrNull { it.stored?.entry?.id == builder.deckId } ?: decks.firstOrNull()
    }
    var style by remember { mutableStateOf(prefs.style) }
    var profile by remember { mutableStateOf(requested != null || prefs.guideProfile) }
    var individual by remember { mutableStateOf(prefs.cardDetails) }
    val deckId = deck?.stored?.entry?.id ?: builder.deckId.takeIf { deck != null && deck?.stored == null } ?: requested
    var book by remember(deckId) { mutableStateOf<GuideBook?>(null) }
    var reading by remember(deckId) { mutableStateOf(deckId != null) }
    LaunchedEffect(deckId, h.ai.bookVersion) {
        reading = true
        book = service.book(deckId)
        reading = false
    }
    var tour by remember(deckId) { mutableStateOf(requested != null && deckId == requested) }
    var selected by remember(book) { mutableStateOf(book?.chapters?.map { it.id }?.toSet().orEmpty()) }
    var choosing by remember(deckId) { mutableStateOf(false) }
    // Keep explicit choices while new work starts in Neue.
    val appDark = neue.prefs.theme == NeueTheme.INK
    var theme by remember { mutableStateOf(prefs.startTheme(appDark)) }
    var themeChosen by remember { mutableStateOf(prefs.themeChosen) }
    var allThemes by remember { mutableStateOf(false) }
    var camera by remember { mutableStateOf(prefs.webcam) }
    var preset by remember { mutableStateOf(prefs.webcamPreset) }
    var creator by remember { mutableStateOf(prefs.creator) }
    var name by remember { mutableStateOf("") }

    fun create(blank: Boolean, withAi: Boolean = false) {
        val chosen = deck
        val now = System.currentTimeMillis()
        val snapshot = if (blank || chosen == null) null else {
            val from = chosen.stored
            val d = from?.entry?.deck ?: builder.deck
            val groups = if (from != null) DeckGroupsCodec.read(from.extended).groups else builder.groups
            val ids = (d.main + d.extra + d.side).map { it.value }.toSet()
            PresentEdits.snapshot(
                d, groups, from?.entry?.name ?: builder.deckName.ifBlank { "Untitled deck" }, from?.entry?.id ?: builder.deckId,
                neue.prefs.groupArrangement,
                neue.prefs.arts.filterKeys { it in ids },
                GroupMarkers.palettes.indexOfFirst { it.id == neue.prefs.groupPalette }.coerceAtLeast(0),
                now,
            )
        }
        // Until the camera is live, the zone shows the slide through it rather than a blank panel (I4).
        val webcam = WebcamZone(enabled = camera, preset = preset, fill = WebcamZone.FILL_NONE)
        val title = name.ifBlank { snapshot?.name?.let { "$it deck profile" } ?: "Untitled presentation" }
        val choices = PresentPrefs(style, theme, camera, preset, creator, themeChosen = themeChosen,
            guideProfile = profile, cardDetails = individual)
        if (snapshot != null && profile) {
            val ids = if (tour) book?.chapters.orEmpty().map { it.id }.filter { it in selected } else emptyList()
            val id = present.newId()
            service.task("Building the profile") {
                val data = service.sources(snapshot, book)
                val draft = withContext(Dispatchers.Default) {
                    val plan = GuideProfile.outline(data, title, creator, theme, if (camera) preset else ProfileInputs.OFF, individual, ids)
                    data.compile(plan, id, now)
                }
                val ready = service.attach(draft) { present.progress = it }
                neue.update { it.copy(present = choices.copy(open = id)) }
                service.openNew(ready, withAi)
            }
            return
        }
        val p = if (snapshot == null) {
            Presentation(present.newId(), title, now, now, style, null, theme, webcam = webcam, creator = creator, slides = listOf(SlideLayouts.slide(SlideLayouts.TITLE)))
        } else {
            PresentEdits.newProfile(present.newId(), title, snapshot, style, theme, webcam, creator, now)
        }
        neue.update { it.copy(present = choices.copy(open = p.id)) }
        present.creating = false
        present.create(p)
        if (withAi) present.briefing = true
    }

    NuDialog(
        "New deck profile",
        { present.creating = false },
        width = 720.dp,
        description = "The deck stays as saved. Every slide is editable.",
        footer = {
            Action("Blank presentation", { create(blank = true) })
            if (neue.prefs.ai.enabled) Action("Build with ${h.ai.name}", { create(blank = false, withAi = true) }, enabled = deck != null && (!profile || !reading), reason = if (reading) "Reading the guide" else "Build a deck first")
            Action("Make the profile", { create(blank = false) }, primary = true, enabled = deck != null && (!profile || !reading), reason = if (reading) "Reading the guide" else "Build a deck first")
        },
    ) {
        // One form (§6.13): the deck, its name, how it is told, its look, the webcam and your name, a line apart.
        Form {
            @Composable fun deckChoice() {
                Labelled("Deck") {
                    if (decks.isEmpty()) Words("Save a deck or start a blank presentation.", quiet = true)
                    else Choice.menu(deck, decks, { it?.name ?: "Choose a saved deck" }, { deck = it }, name = "Deck")
                    if (requested != null && stored.isNotEmpty() && stored.none { it.entry.id == requested }) {
                        Words("The guide’s deck is missing on this device. Sync it or choose another list.", quiet = true)
                    }
                }
            }
            @Composable fun profileName(modifier: Modifier) {
                Field(name, { name = it }, modifier, label = "Presentation title", placeholder = deck?.let { "${it.stored?.entry?.name ?: builder.deckName.ifBlank { "Untitled deck" }} deck profile" } ?: "Deck profile")
            }
            androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
                if (maxWidth >= 600.dp) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                        Column(Modifier.weight(1f)) { deckChoice() }
                        profileName(Modifier.weight(1.35f))
                    }
                } else {
                    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        deckChoice()
                        profileName(Modifier.fillMaxWidth())
                    }
                }
            }
            Labelled("Structure") {
                Choice.menu(profile, listOf(true, false), { if (it) "Guide profile" else "Animated deck" },
                    { profile = it }, name = "Structure")
                if (profile) {
                    val d = deck?.stored?.entry?.deck ?: builder.deck
                    val counts = listOf(d.main, d.extra, d.side)
                    val perPile = counts.sumOf { it.distinct().size }
                    if (perPile > 0) Words("${d.main.size} Main   ${d.extra.size} Extra   ${d.side.size} Side    ·    Saved groups and guide notes", quiet = true)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Words("One slide per card in each pile" + if (perPile > 0) "   ($perPile)" else "", Modifier.weight(1f))
                        Toggle(individual, { individual = it }, name = "Individual card slides")
                    }
                    val chapters = book?.chapters.orEmpty()
                    if (chapters.isNotEmpty()) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Words("Add a guide tour", Modifier.weight(1f))
                            if (tour) Action("${selected.size} of ${chapters.size} chapters", { choosing = !choosing })
                            Toggle(tour, { tour = it }, name = "Add a guide tour")
                        }
                        if (tour && choosing) {
                            Row {
                                Action("All", { selected = chapters.map { it.id }.toSet() })
                                Action("None", { selected = emptySet() })
                                Action("Done", { choosing = false })
                            }
                            chapters.forEachIndexed { i, chapter ->
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Words("${i + 1}    ${chapter.title}", Modifier.weight(1f))
                                    Toggle(chapter.id in selected, {
                                        selected = if (it) selected + chapter.id else selected - chapter.id
                                    }, name = chapter.title)
                                }
                            }
                        }
                    } else Words(if (reading) "Checking the guide…" else "No guide found. The profile will use just the deck.", quiet = true)
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                        Presentation.STYLES.forEach { st ->
                            StyleChoice(st, st == style, { style = st }, Modifier.weight(1f))
                        }
                    }
                }
            }
            Labelled("Look") {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    val mainThemes = setOf(Themes.NEUE, Themes.NEUE_INK, theme)
                    Themes.all.filter { allThemes || it.id in mainThemes }.forEach { t ->
                        val followsApp = t.id == (if (appDark) Themes.NEUE_INK else Themes.NEUE)
                        ThemeSwatch(
                            t, t.id == theme, {
                                theme = t.id
                                // Picking the default back is not a choice: the next profile follows the app again.
                                themeChosen = !followsApp
                            },
                            Modifier.width(96.dp),
                            caption = if (followsApp) "Default" else null,
                        )
                    }
                    Action(if (allThemes) "Fewer themes" else "All themes", { allThemes = !allThemes })
                }
                if (theme in setOf(Themes.NEUE, Themes.NEUE_INK)) Words("Instrument Sans, as in the player’s guide.", quiet = true)
            }
            Labelled("Webcam") {
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3)) {
                    Toggle(camera, { camera = it }, name = "Webcam")
                    if (camera) Choice.menu(preset, WebcamZone.PRESETS.filter { it != WebcamZone.CUSTOM }, WebcamZone::presetName, { preset = it }, name = "Where the camera stands")
                }
                Words("Reserve space for a video overlay. This leaves the camera and microphone off.", quiet = true)
            }
            Column {
                Field(creator, { creator = it }, Modifier.fillMaxWidth(), label = "Your name", placeholder = "Channel or handle")
                Words("The Theme tab lets you change this later.", quiet = true)
            }
        }
    }
}

/** A deck the New dialog can profile: a saved one, or ([stored] null) the builder's open deck as it stands. */
private class DeckChoice(val name: String, val stored: StoredDeck? = null) {
    override fun equals(other: Any?): Boolean = other is DeckChoice && other.name == name && other.stored?.entry?.id == stored?.entry?.id

    override fun hashCode(): Int = name.hashCode() * 31 + (stored?.entry?.id?.hashCode() ?: 0)
}

/** One of the three styles, drawn as a tiny diagram of what it does. */
@Composable
private fun StyleChoice(style: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier) {
    // Chosen is its name in Medium ink, the others' quiet (§6.5 A, as the wizard's Option): no frame round it.
    Column(
        modifier
            .cursorPointer(label = Presentation.styleName(style))
            .muClickable(role = Role.RadioButton, onClick = onClick)
            .semantics { this.selected = selected },
        verticalArrangement = Arrangement.spacedBy(NuGrid.unit),
    ) {
        StyleDiagram(style, Modifier.fillMaxWidth().aspectRatio(16f / 9f))
        Words(Presentation.styleName(style), medium = selected, quiet = !selected)
        Words(Presentation.styleLine(style), quiet = true, maxLines = 3)
    }
}


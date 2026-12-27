package com.kaiharimoto.neue.present

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.present.Anim
import com.kaiharimoto.mastertool.core.present.Chart
import com.kaiharimoto.mastertool.core.present.ChartSeries
import com.kaiharimoto.mastertool.core.present.DeckFocus
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.Geometry
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Placeholders
import com.kaiharimoto.mastertool.core.present.PresentIds
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.RunStyle
import com.kaiharimoto.mastertool.core.present.Shadow
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.SlideFonts
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.Stat
import com.kaiharimoto.mastertool.core.present.Stroke
import com.kaiharimoto.mastertool.core.present.Theme
import com.kaiharimoto.mastertool.core.present.ThemeOverride
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.Transition
import com.kaiharimoto.mastertool.core.present.edit.Align
import com.kaiharimoto.mastertool.core.present.edit.EditorEdits
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.stage.SlideCamera
import com.kaiharimoto.mastertool.core.present.stage.WebcamLayout
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.pages.NotesField
import com.kaiharimoto.neue.platform.PICTURE_EXTENSIONS
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.paint.ColorField
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.StyleDiagram
import com.kaiharimoto.neue.present.paint.ThemeSwatch
import com.kaiharimoto.neue.theme.NuGrid
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

/**
 * The right of the editor (1.0.70): the slide (layout, background, transition, camera), the
 * selected element (where, how it looks, its words), its builds in order, the deck's step on a
 * deck slide (what it talks about and the note), and the theme with the webcam's zone.
 *
 * A form (NEUE-UI §6.11, §6.13): each part its name in Label with what it holds under it, the parts a line apart, a
 * number that steps an [Amount], a switch its name and `On  Off`. The swatches and colour fields are the slides' own
 * colours shown to the person, drawn by `paint/` (content).
 */
@Composable
internal fun PropsPanel(h: NeueHolders, p: Presentation, slide: Slide, ctx: SlideContext, modifier: Modifier) {
    val present = h.present
    val scroll = rememberScrollState()
    val tabs = PropsTab.entries
    Column(modifier) {
        // The tabs scroll sideways where the panel is narrow (B11: on a phone Theme was off its edge).
        Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2)) {
            Choice.row(present.tab, tabs, { it.title }, { present.tab = it }, Modifier.flushStart(), role = Role.Tab)
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            Form(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2)) {
                when (present.tab) {
                    PropsTab.SLIDE -> SlideProps(h, p, slide, ctx)
                    PropsTab.ELEMENT -> ElementProps(h, p, slide, ctx)
                    PropsTab.ANIMATE -> AnimateProps(h, p, slide)
                    PropsTab.DECK -> DeckProps(h, p, slide, ctx)
                    PropsTab.THEME -> ThemeProps(h, p, ctx)
                }
            }
            ScrollbarFor(scroll)
        }
    }
}

private fun commitSlide(h: NeueHolders, slide: Slide, label: String, coalesce: String? = null, change: (Slide) -> Slide) {
    val p = h.present.open ?: return
    h.present.commit(PresentEdits.updateSlide(p, slide.id, change), label, coalesce)
}

private fun commitElements(h: NeueHolders, slide: Slide, ids: Set<String>, label: String, coalesce: String? = null, change: (Element) -> Element) {
    val p = h.present.open ?: return
    h.present.commit(PresentEdits.updateElements(p, slide.id, ids, change), label, coalesce)
}

// ---- the panel's parts -------------------------------------------------------------------

/**
 * A part of the panel (§6.11): its [name] in Label, what it is for after it in Label quiet ([hint]), what it holds under
 * it. The parts stand a line apart in the panel's form; nothing draws between them.
 */
@Composable
private fun PropPart(name: String, hint: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Label(name)
            if (hint != null) Label(hint, Modifier.weight(1f, fill = false), quiet = true)
        }
        content()
    }
}

/** A switch in the form (§6.5): its [name] in Text, `On  Off` after it, the one in force in Medium. */
@Composable
private fun PropSwitch(name: String, on: Boolean, onChange: (Boolean) -> Unit, help: String? = null) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Words(name)
            if (help != null) Words(help, quiet = true)
        }
        Toggle(on, onChange, name = name)
    }
}

/**
 * A number that steps (§14): its [name] in Label, `−  value  +` after it — the glyphs step by [step], a drag across the
 * figure scrubs, the arrow keys step it while focused. [shown] is the figure as people read it.
 */
@Composable
private fun PropAmount(name: String, value: Float, range: ClosedFloatingPointRange<Float>, step: Float, shown: String, onChange: (Float) -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = NuGrid.line), verticalAlignment = Alignment.CenterVertically) {
        Label(name, Modifier.weight(1f))
        Amount(value, onChange, range = range, steps = stepsOf(range, step), name = name, valueText = shown)
    }
}

/** The steps an [Amount] takes between its ends, so each press moves it by [step]. */
private fun stepsOf(range: ClosedFloatingPointRange<Float>, step: Float): Int =
    ((range.endInclusive - range.start) / step).roundToInt().coerceAtLeast(1) - 1

// ---- the slide ---------------------------------------------------------------------------

@Composable
private fun SlideProps(h: NeueHolders, p: Presentation, slide: Slide, ctx: SlideContext) {
    val scope = rememberCoroutineScope()
    slide.module?.let { ref ->
        Column(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Words("Made by ${com.kaiharimoto.mastertool.core.present.modules.Modules.name(ref.type).lowercase()}", Modifier.weight(1f))
                Action("Refresh", {
                    scope.launch {
                        val o = h.present.open ?: return@launch
                        val r = ModuleData.refreshed(h, o, slide)
                        val now = h.present.open ?: return@launch
                        when (r) {
                            is com.kaiharimoto.mastertool.core.present.modules.Modules.Refreshed.Made ->
                                h.present.commit(PresentEdits.updateSlide(now, slide.id) { r.slide }, "Refresh ${com.kaiharimoto.mastertool.core.present.modules.Modules.name(ref.type).lowercase()}")
                            is com.kaiharimoto.mastertool.core.present.modules.Modules.Refreshed.Gone -> h.neue.note = com.kaiharimoto.neue.Note(r.why)
                        }
                    }
                })
            }
            Words(ModuleData.refreshHelp(ref.type), quiet = true)
        }
    }
    PropPart("Title", hint = "for the list and the notes") {
        Field(slide.title, { t -> commitSlide(h, slide, "Title", "title-${slide.id}") { it.copy(title = t) } }, Modifier.fillMaxWidth(), dense = true, placeholder = "Untitled")
    }
    PropPart("Background") {
        val kinds = listOf("THEME", Fill.SOLID, Fill.LINEAR, Fill.RADIAL, "PICTURE")
        val current = slide.background
        val kind = when {
            current == null -> "THEME"
            current.media != null -> "PICTURE"
            else -> current.kind
        }
        Choice.menu(kind, kinds, { when (it) { "THEME" -> "The theme's"; Fill.SOLID -> "Colour"; Fill.LINEAR -> "Gradient"; Fill.RADIAL -> "Radial gradient"; else -> "Picture" } }, { k ->
            when (k) {
                "THEME" -> commitSlide(h, slide, "Background") { it.copy(background = null) }
                "PICTURE" -> scope.launch {
                    val picked = Platform.pick("Background picture", PICTURE_EXTENSIONS) ?: return@launch
                    val name = h.present.putMedia(picked.bytes, picked.extension)
                    commitSlide(h, slide, "Background") { it.copy(background = Fill(Fill.SOLID, "@bg", media = name, scrim = 0.35f)) }
                }
                else -> commitSlide(h, slide, "Background") { it.copy(background = Fill(k, "@bg", stops = if (k == Fill.SOLID) emptyList() else listOf("@bg", "@accent"))) }
            }
        }, Modifier.fillMaxWidth(), name = "Background")
        val bg = slide.background
        if (bg != null && bg.media == null) {
            if (bg.kind == Fill.SOLID) {
                ColorField(bg.color, ctx.theme, { v -> commitSlide(h, slide, "Background") { it.copy(background = bg.copy(color = v ?: "@bg")) } }, Modifier.fillMaxWidth())
            } else {
                val stops = bg.stops.ifEmpty { listOf("@bg", "@accent") }
                stops.forEachIndexed { i, stop ->
                    ColorField(stop, ctx.theme, { v -> commitSlide(h, slide, "Background") { it.copy(background = bg.copy(stops = stops.toMutableList().also { l -> l[i] = v ?: "@bg" })) } }, Modifier.fillMaxWidth(), label = "Stop ${i + 1}")
                }
                if (bg.kind == Fill.LINEAR) {
                    PropAmount("Angle", bg.angle, 0f..360f, 15f, "${bg.angle.roundToInt()}°") { a -> commitSlide(h, slide, "Background", "angle") { it.copy(background = bg.copy(angle = a)) } }
                }
            }
        }
        if (bg?.media != null) {
            PropAmount("Darken it", bg.scrim, 0f..0.9f, 0.05f, "${(bg.scrim * 100).roundToInt()}%") { v -> commitSlide(h, slide, "Background", "scrim") { it.copy(background = bg.copy(scrim = v)) } }
        }
    }
    PropPart("Transition", hint = "how this slide arrives") {
        // Morph drew a fade, so it is offered as what it is (M7); a slide that has it shows Fade.
        val arrives = slide.transition.kind.let { if (it in Transition.OFFERED) it else Transition.FADE }
        Choice.menu(arrives, Transition.OFFERED, Transition::kindName, { k -> commitSlide(h, slide, "Transition") { it.copy(transition = it.transition.copy(kind = k)) } }, Modifier.fillMaxWidth(), name = "Transition")
        if (p.slides.getOrNull(p.indexOf(slide.id) - 1)?.deck != null && slide.deck != null) {
            Words("Between two deck slides the deck itself glides, whatever the transition.", quiet = true)
        }
        if (slide.transition.kind == Transition.PUSH || slide.transition.kind == Transition.COVER) {
            Choice.row(slide.transition.direction, listOf(Transition.LEFT, Transition.RIGHT, Transition.UP, Transition.DOWN), { it.lowercase().replaceFirstChar(Char::uppercase) }, { d ->
                commitSlide(h, slide, "Transition") { it.copy(transition = it.transition.copy(direction = d)) }
            }, Modifier.flushStart())
        }
        PropAmount("Length", slide.transition.durationMs.toFloat(), 150f..1500f, 50f, "${slide.transition.durationMs} ms") { v ->
            commitSlide(h, slide, "Transition", "dur") { it.copy(transition = it.transition.copy(durationMs = v.roundToInt())) }
        }
        Action("Use on every slide", { val p2 = h.present.open ?: return@Action; h.present.commit(p2.copy(slides = p2.slides.map { it.copy(transition = slide.transition) }), "Transition everywhere") }, Modifier.flushStart())
    }
    SlideCameraField(h, p, slide)
    PropPart("Section", hint = "a heading in the list") {
        if (slide.section == null) {
            Action("Start a section here", {
                commitSlide(h, slide, "Section") { it.copy(section = "New section") }
                h.present.namingSection = slide.id
            }, Modifier.flushStart())
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Field(slide.section.orEmpty(), { v -> commitSlide(h, slide, "Name the section", "section-${slide.id}") { it.copy(section = v) } }, Modifier.weight(1f), dense = true, placeholder = "Section name")
                Glyph("×", { commitSlide(h, slide, "Section") { it.copy(section = null) } }, label = "End the section")
            }
        }
    }
    PropSwitch("Skip when presenting", slide.hidden, { v -> commitSlide(h, slide, "Hide slide") { it.copy(hidden = v) } })
    slide.durationMs?.let { d ->
        Row(verticalAlignment = Alignment.CenterVertically) {
            Words("Rehearsed: %d:%02d".format(d / 60000, d / 1000 % 60), Modifier.weight(1f))
            Action("Clear", { commitSlide(h, slide, "Timing") { it.copy(durationMs = null) } })
        }
    }
}

/** The camera's promise, said plainly until it can be kept (the audit's newcomer item 1). */
internal val CAMERA_NOTE: String
    get() = if (com.kaiharimoto.neue.platform.Capture.canRecord) {
        "Your camera stands here while you present, and in the video when you record a take (Ways to present… › Record a take)."
    } else {
        "Your camera stands here in a take recorded with the desktop app. Recording with OBS? Choose Green screen in the Theme tab."
    }

/** Where the camera stands on this slide: the presentation's place, hidden, a corner, or a box of its own (B6). */
@Composable
private fun SlideCameraField(h: NeueHolders, p: Presentation, slide: Slide) {
    PropPart("Camera on this slide") {
        if (!p.webcam.enabled) {
            Words("The webcam is off for this presentation.", quiet = true)
            Action("Turn the webcam on", { pickCamera(h) }, Modifier.flushStart())
        } else {
            CameraChoice(h, p, slide)
        }
    }
}

/** Where the camera stands on this slide, chosen, with how to move it by hand. */
@Composable
private fun CameraChoice(h: NeueHolders, p: Presentation, slide: Slide) {
    val options = listOf(Slide.CAMERA_DEFAULT, Slide.CAMERA_HIDDEN) + WebcamZone.PRESETS.filter { it != WebcamZone.CUSTOM } + Slide.CAMERA_CUSTOM
    Choice.menu(slide.camera, options, ::cameraName, { v ->
        if (v == Slide.CAMERA_CUSTOM) {
            // Its own box starts where the camera stands now, to be dragged from there.
            val now = SlideCamera.zone(p, slide) ?: SlideCamera.BIG
            commitSlide(h, slide, "Camera") { SlideCamera.moved(it, now) }
            h.present.cameraPicked = true
        } else {
            commitSlide(h, slide, "Camera") { it.copy(camera = v, cameraBox = null) }
        }
    }, Modifier.fillMaxWidth(), name = "Camera on this slide")
    Words("${if (LocalTouchFirst.current) "Tap" else "Click"} the camera on the slide to drag it where it should stand here; the rest of the slide makes room. $CAMERA_NOTE", quiet = true)
}

private fun cameraName(v: String): String = when (v) {
    Slide.CAMERA_DEFAULT -> "Where it always is"
    Slide.CAMERA_HIDDEN -> "Hidden"
    Slide.CAMERA_CUSTOM -> "A box of its own"
    else -> WebcamZone.presetName(v)
}

/** The camera picked on the slide: where it stands here, by numbers too. */
@Composable
private fun CameraProps(h: NeueHolders, p: Presentation, slide: Slide) {
    Title("Camera")
    val zone = SlideCamera.zone(p, slide)
    if (zone != null) key(slide.id) {
        PropPart("Where it stands", hint = "Enter sets it") {
            fun put(b: com.kaiharimoto.mastertool.core.present.stage.Box) = commitSlide(h, slide, "Move the camera") { SlideCamera.moved(it, b) }
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                NumberField("X", zone.x, Modifier.weight(1f)) { put(zone.copy(x = it)) }
                NumberField("Y", zone.y, Modifier.weight(1f)) { put(zone.copy(y = it)) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                NumberField("W", zone.w, Modifier.weight(1f), min = SlideCamera.MIN) { put(zone.copy(w = it)) }
                NumberField("H", zone.h, Modifier.weight(1f), min = SlideCamera.MIN) { put(zone.copy(h = it)) }
            }
        }
    }
    SlideCameraField(h, p, slide)
    Words("Moving it here moves it on this slide only; the Theme tab sets where it stands on every slide, its shape and its border.", quiet = true)
}

// ---- the element -------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ElementProps(h: NeueHolders, p: Presentation, slide: Slide, ctx: SlideContext) {
    val present = h.present
    val show = remember(p) { CompiledShow(p) }
    val sel = slide.elements.filter { it.id in present.selection }
    if (present.cameraPicked && sel.isEmpty()) {
        CameraProps(h, p, slide)
        return
    }
    if (sel.isEmpty()) {
        // Nothing selected (the audit's newcomer item 7): what is on the slide, each a tap away — a list of lines, no boxes.
        Words("Select something to change it: ${if (LocalTouchFirst.current) "tap it, or turn on Select several for more" else "click it, Shift-click for more, or drag a box round several"}. Or pick it here.", quiet = true)
        if (slide.elements.isNotEmpty()) Column(Modifier.fillMaxWidth()) {
            slide.elements.asReversed().forEach { el ->
                Row(
                    Modifier.fillMaxWidth().heightIn(min = NuGrid.line).cursorPointer(label = "Select it").muClickable { present.selection = present.groupOf(el.id); present.cameraPicked = false },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                ) {
                    Label(Element.typeName(el.type), Modifier.width(64.dp), quiet = true)
                    Words(el.plainText.ifBlank { el.stat?.value ?: el.cards.mapNotNull { ctx.cards(it)?.name }.firstOrNull() ?: "" }.take(40), Modifier.weight(1f), maxLines = 1)
                    if (Placeholders.untouched(el)) Label("Fill in")
                }
            }
        }
        if (p.webcam.enabled && show.zone(present.slideIndex) != null) {
            Action("The camera", { pickCamera(h) }, Modifier.flushStart())
        }
        if (slide.elements.isEmpty()) Words("This slide has nothing on it yet: Text, Shape, Picture, Card and Insert in the bar add something.", quiet = true)
        return
    }
    val ids = sel.map { it.id }.toSet()
    val e = sel.first()
    val stage = show.stage(present.slideIndex)
    val box = Geometry.box(e, stage)
    Column(Modifier.fillMaxWidth()) {
        Title(if (sel.size == 1) Element.typeName(e.type) else "${sel.size} selected")
        if (sel.any(Placeholders::untouched)) Words("This still shows a placeholder: fill it in before the slide goes out.", quiet = true)
    }

    if (e.type == Element.IMAGE && e.media != null &&
        (sel.size == 1 || sel.size == 2 && com.kaiharimoto.mastertool.core.present.PictureDetail.pair(slide, e)?.let {
            setOf(it.first.id, it.last.id) == ids
        } == true)
    ) {
        Action("Frame picture", { present.cropping = e.id }, Modifier.flushStart(), opens = true,
            enabled = sel.none { it.locked }, reason = "Unlock this picture first.",
            caption = "Crop the picture or reveal a detail on click")
    }

    if (sel.size == 1) key(e.id) {
        PropPart("Position and size", hint = "of 1920 × 1080; Enter sets it") {
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                NumberField("X", box.x, Modifier.weight(1f)) { v -> commitElements(h, slide, ids, "Move") { Geometry.place(it, box.copy(x = v), stage) } }
                NumberField("Y", box.y, Modifier.weight(1f)) { v -> commitElements(h, slide, ids, "Move") { Geometry.place(it, box.copy(y = v), stage) } }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                NumberField("W", box.w, Modifier.weight(1f), min = 12f) { v -> commitElements(h, slide, ids, "Resize") { Geometry.place(it, box.copy(w = v), stage) } }
                NumberField("H", box.h, Modifier.weight(1f), min = 12f) { v -> commitElements(h, slide, ids, "Resize") { Geometry.place(it, box.copy(h = v), stage) } }
                NumberField("°", e.rotation, Modifier.weight(1f)) { v -> commitElements(h, slide, ids, "Turn") { it.copy(rotation = ((v % 360f) + 360f) % 360f) } }
            }
        }
    }
    PropPart("Arrange") {
        FlowRow(Modifier.flushStart()) {
            listOf(Align.LEFT to "Left", Align.CENTER to "Centre", Align.RIGHT to "Right", Align.TOP to "Top", Align.MIDDLE to "Middle", Align.BOTTOM to "Bottom").forEach { (edge, word) ->
                Action(word, {
                    val boxes = sel.map { Geometry.box(it, stage) }
                    val to = if (sel.size == 1) com.kaiharimoto.mastertool.core.present.stage.Box.CANVAS else null
                    val aligned = Align.align(boxes, edge, to)
                    val byId = sel.mapIndexed { i, el -> el.id to aligned[i] }.toMap()
                    commitElements(h, slide, ids, "Align") { el -> byId[el.id]?.let { Geometry.place(el, it, stage) } ?: el }
                })
            }
            if (sel.size >= 3) {
                Action("Space across", { distribute(h, slide, sel, stage, true) })
                Action("Space down", { distribute(h, slide, sel, stage, false) })
            }
        }
        FlowRow(Modifier.flushStart()) {
            Action("Front", { reorder(h, PresentEdits.FRONT) })
            Action("Back", { reorder(h, PresentEdits.BACK) })
            Action(if (sel.any { it.group != null }) "Ungroup" else "Group", { group(h, sel.none { it.group != null }) }, enabled = sel.size > 1 || sel.any { it.group != null }, reason = "Select two or more")
            Action(if (e.locked) "Unlock" else "Lock", { setLocked(h, !e.locked) })
            Action("Delete", { deleteSelection(h) })
        }
    }
    // See-through, as it is read: more of it lets more of the slide through (the element's opacity, turned over).
    PropAmount("See-through", 1f - e.opacity, 0f..0.95f, 0.05f, "${((1f - e.opacity) * 100).roundToInt()}%") { v ->
        commitElements(h, slide, ids, "Opacity", "opacity") { it.copy(opacity = 1f - v) }
    }

    when (e.type) {
        Element.TEXT, Element.SHAPE -> {
            if (e.type == Element.SHAPE) ShapeProps(h, slide, ids, e, ctx)
            if (e.type == Element.TEXT || e.paras.isNotEmpty()) TextProps(h, slide, ids, e, ctx)
            if (e.type == Element.SHAPE && e.paras.isEmpty() && e.shape != Element.SHAPE_LINE && e.shape != Element.SHAPE_ARROW_LINE) {
                Action("Add words", { commitElements(h, slide, ids, "Words") { it.copy(paras = listOf(Para.of("Text", align = Para.ALIGN_CENTER)), vAlign = Element.V_MIDDLE) }; present.editingText = e.id }, Modifier.flushStart())
            }
        }
        Element.IMAGE -> {
            val scope = rememberCoroutineScope()
            PropPart("Picture") {
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    Action("Replace", { scope.launch {
                        val picked = Platform.pick("Replace the picture", PICTURE_EXTENSIONS) ?: return@launch
                        val name = present.putMedia(picked.bytes, picked.extension)
                        commitElements(h, slide, ids, "Picture") { it.copy(media = name) }
                    } }, opens = true)
                    Space(width = NuGrid.gutter)
                    Choice.row(e.imageFit, listOf(Element.FIT_COVER, Element.FIT_CONTAIN), { if (it == Element.FIT_COVER) "Fill" else "Fit" }, { v -> commitElements(h, slide, ids, "Fit") { it.copy(imageFit = v) } })
                }
            }
            PropPart("Shape") {
                Choice.menu(e.shape, listOf(Element.SHAPE_RECT, Element.SHAPE_ROUNDED, Element.SHAPE_ELLIPSE, Element.SHAPE_DIAMOND, Element.SHAPE_STAR), Element::shapeName, { v -> commitElements(h, slide, ids, "Mask") { it.copy(shape = v, corner = if (v == Element.SHAPE_ROUNDED) 32f else it.corner) } }, Modifier.fillMaxWidth(), name = "Shape")
            }
            BorderAndShadow(h, slide, ids, e, ctx)
            Words("A picture can be pasted (Ctrl V) or dropped on the slide too: it comes in as a new picture.", quiet = true)
        }
        Element.CARD, Element.CARDS -> {
            PropPart(if (e.type == Element.CARD) "Card" else "Cards") {
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    Action("Choose", { present.pickingCards = PickTarget.REPLACE }, opens = true)
                    if (e.type == Element.CARDS) {
                        Space(width = NuGrid.gutter)
                        Choice.row(e.cardLayout, listOf(Element.CARDS_ROW, Element.CARDS_FAN, Element.CARDS_GRID), { it.lowercase().replaceFirstChar(Char::uppercase) }, { v -> commitElements(h, slide, ids, "Layout") { it.copy(cardLayout = v) } })
                    }
                }
                Words(e.cards.mapNotNull { ctx.cards(it)?.name }.joinToString(", ").ifBlank { "No cards yet" }, quiet = true)
            }
            if (e.type == Element.CARDS) {
                PropSwitch("Names under the cards", e.cardLabels, { v -> commitElements(h, slide, ids, "Names") { it.copy(cardLabels = v) } })
            }
        }
        Element.STAT -> {
            val st = e.stat ?: Stat()
            Field(st.value, { v -> commitElements(h, slide, ids, "Number", "stat") { it.copy(stat = st.copy(value = v)) } }, Modifier.fillMaxWidth(), label = "Number", dense = true)
            PropPart("What it counts") {
                Field(st.label, { v -> commitElements(h, slide, ids, "Number", "stat") { it.copy(stat = st.copy(label = v)) } }, Modifier.fillMaxWidth(), dense = true)
                Field(st.sub, { v -> commitElements(h, slide, ids, "Number", "stat") { it.copy(stat = st.copy(sub = v)) } }, Modifier.fillMaxWidth(), dense = true, placeholder = "A line under it")
            }
        }
        Element.TABLE -> {
            PropPart("Rows", hint = "one a line, cells split by |") {
                NotesField(e.table.joinToString("\n") { it.joinToString(" | ") }, { v ->
                    commitElements(h, slide, ids, "Table", "table") { it.copy(table = v.lines().filter { l -> l.isNotBlank() }.map { l -> l.split("|").map(String::trim) }) }
                }, "Matchup | First | Second")
            }
        }
        Element.CHART -> {
            val ch = e.chart ?: Chart()
            PropPart("Chart") {
                Choice.menu(ch.kind, listOf(Chart.COLUMN, Chart.BAR, Chart.LINE, Chart.PIE, Chart.DONUT), { it.lowercase().replaceFirstChar(Char::uppercase) }, { v -> commitElements(h, slide, ids, "Chart") { it.copy(chart = ch.copy(kind = v)) } }, Modifier.fillMaxWidth(), name = "Chart")
            }
            PropPart("Labels", hint = "split by commas") {
                Field(ch.labels.joinToString(", "), { v -> commitElements(h, slide, ids, "Chart", "chart") { it.copy(chart = ch.copy(labels = v.split(",").map(String::trim).filter(String::isNotEmpty))) } }, Modifier.fillMaxWidth(), dense = true)
            }
            PropPart("Values", hint = "one series a line: name: 1, 2, 3") {
                NotesField(ch.series.joinToString("\n") { s -> "${s.name}: ${s.values.joinToString(", ") { v -> if (v == v.roundToInt().toFloat()) v.roundToInt().toString() else v.toString() }}" }, { v ->
                    val series = v.lines().filter { it.isNotBlank() }.map { line ->
                        val name = line.substringBefore(":", "").trim()
                        val nums = line.substringAfter(":").split(",").mapNotNull { it.trim().toFloatOrNull() }
                        ChartSeries(name, nums)
                    }
                    commitElements(h, slide, ids, "Chart", "chart") { it.copy(chart = ch.copy(series = series)) }
                }, "Win rate: 60, 45, 52")
            }
            PropSwitch("Percentages", ch.percent, { v -> commitElements(h, slide, ids, "Chart") { it.copy(chart = ch.copy(percent = v, max = if (v) 100f else null)) } })
        }
        Element.QR -> {
            Field(e.qr.orEmpty(), { v -> commitElements(h, slide, ids, "Code", "qr") { it.copy(qr = v) } }, Modifier.fillMaxWidth(), label = "What the code holds", dense = true)
        }
        Element.DECK -> {
            PropPart("Shows") {
                val f = e.focus ?: DeckFocus(all = true)
                Choice.row(f.sections.firstOrNull() ?: "ALL", listOf("ALL", "M", "E", "S"), { when (it) { "M" -> "Main"; "E" -> "Extra"; "S" -> "Side"; else -> "All" } }, { v ->
                    commitElements(h, slide, ids, "Deck") { it.copy(focus = f.copy(all = true, sections = if (v == "ALL") emptyList() else listOf(v))) }
                }, Modifier.flushStart())
            }
        }
    }
    if (sel.size == 1) {
        PropPart("When clicked while presenting") {
            val targets = listOf<String?>(null) + p.slides.map { it.id }
            Choice.menu(e.link, targets, { id -> id?.let { "Go to slide ${p.indexOf(it) + 1}" } ?: "Nothing" }, { v -> commitElements(h, slide, ids, "Link") { it.copy(link = v) } }, Modifier.fillMaxWidth(), name = "Link")
        }
    }
}

private fun distribute(h: NeueHolders, slide: Slide, sel: List<Element>, stage: com.kaiharimoto.mastertool.core.present.stage.Box, across: Boolean) {
    val boxes = sel.map { Geometry.box(it, stage) }
    val spread = Align.distribute(boxes, across)
    val byId = sel.mapIndexed { i, el -> el.id to spread[i] }.toMap()
    commitElements(h, slide, byId.keys, "Distribute") { el -> byId[el.id]?.let { Geometry.place(el, it, stage) } ?: el }
}

/**
 * A number typed (the editor's audit, B1): the words are the field's own while it has focus, and the
 * number is read once — on Enter, or as the field is let go — held within [min]..[max], one step of
 * Undo. Read on every key, typing 500 into W gave 1200: "5" was clamped to 12 at once, and the field
 * was rewritten under the typing.
 */
@Composable
internal fun NumberField(label: String, value: Float, modifier: Modifier, min: Float = -Float.MAX_VALUE, max: Float = Float.MAX_VALUE, onChange: (Float) -> Unit) {
    val shown = value.roundToInt().toString()
    var text by remember { mutableStateOf(shown) }
    var focused by remember { mutableStateOf(false) }
    // While it is not being typed in, it shows the value as it stands (a drag on the slide, an Undo).
    if (!focused && text != shown) text = shown
    fun commit() {
        val v = EditorEdits.number(text, min, max)
        if (v != null && v.roundToInt() != value.roundToInt()) onChange(v)
        text = (v ?: value).roundToInt().toString()
    }
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
        Label(label, quiet = true)
        Field(
            text, { v -> text = v }, Modifier.weight(1f), dense = true,
            keyboardType = androidx.compose.ui.text.input.KeyboardType.Number,
            onFocusChange = { f ->
                if (focused && !f) commit()
                focused = f
            },
            onSubmit = ::commit,
        )
    }
}

@Composable
private fun ShapeProps(h: NeueHolders, slide: Slide, ids: Set<String>, e: Element, ctx: SlideContext) {
    PropPart("Shape") {
        Choice.menu(e.shape, Element.SHAPES, Element::shapeName, { v -> commitElements(h, slide, ids, "Shape") { it.copy(shape = v) } }, Modifier.fillMaxWidth(), name = "Shape")
    }
    val line = e.shape == Element.SHAPE_LINE || e.shape == Element.SHAPE_ARROW_LINE
    if (!line) {
        PropPart("Fill") {
            val fill = e.fill
            val fillKind = fill?.kind ?: "NONE"
            Choice.row(fillKind, listOf("NONE", Fill.SOLID, Fill.LINEAR, Fill.RADIAL), { when (it) { "NONE" -> "None"; Fill.SOLID -> "Colour"; Fill.LINEAR -> "Gradient"; else -> "Radial" } }, { k ->
                commitElements(h, slide, ids, "Fill") { it.copy(fill = if (k == "NONE") null else Fill(k, fill?.color ?: "@accent", stops = if (k == Fill.SOLID) emptyList() else listOf("@accent", "@accent2"))) }
            }, Modifier.flushStart())
            if (fill != null) {
                if (fill.kind == Fill.SOLID) {
                    ColorField(fill.color, ctx.theme, { v -> commitElements(h, slide, ids, "Fill") { it.copy(fill = fill.copy(color = v ?: "@accent")) } }, Modifier.fillMaxWidth())
                } else {
                    val stops = fill.stops.ifEmpty { listOf("@accent", "@accent2") }
                    stops.forEachIndexed { i, stop ->
                        ColorField(stop, ctx.theme, { v -> commitElements(h, slide, ids, "Fill") { it.copy(fill = fill.copy(stops = stops.toMutableList().also { l -> l[i] = v ?: "@accent" })) } }, Modifier.fillMaxWidth(), label = "Stop ${i + 1}")
                    }
                    if (fill.kind == Fill.LINEAR) {
                        PropAmount("Angle", fill.angle, 0f..360f, 15f, "${fill.angle.roundToInt()}°") { a -> commitElements(h, slide, ids, "Fill", "angle") { it.copy(fill = fill.copy(angle = a)) } }
                    }
                }
            }
        }
        if (e.shape == Element.SHAPE_ROUNDED || e.shape == Element.SHAPE_CALLOUT) {
            PropAmount("Rounding", e.corner, 0f..200f, 4f, "${e.corner.roundToInt()}") { v -> commitElements(h, slide, ids, "Rounding", "corner") { it.copy(corner = v) } }
        }
    }
    BorderAndShadow(h, slide, ids, e, ctx, line)
}

@Composable
private fun BorderAndShadow(h: NeueHolders, slide: Slide, ids: Set<String>, e: Element, ctx: SlideContext, line: Boolean = false) {
    val st = e.stroke
    PropPart(if (line) "Line" else "Border") {
        if (!line) Toggle(st != null, { v -> commitElements(h, slide, ids, "Border") { it.copy(stroke = if (v) Stroke("@line", 4f) else null) } }, Modifier.flushStart(), name = "Border")
        if (st != null || line) {
            val s = st ?: Stroke("@line", 6f)
            ColorField(s.color, ctx.theme, { v -> commitElements(h, slide, ids, "Border") { it.copy(stroke = s.copy(color = v ?: "@line")) } }, Modifier.fillMaxWidth())
            PropAmount("Width", s.width, 1f..40f, 1f, "${s.width.roundToInt()}") { v -> commitElements(h, slide, ids, "Border", "stroke") { it.copy(stroke = s.copy(width = v)) } }
            Choice.row(s.dash, listOf(Stroke.DASH_SOLID, Stroke.DASH_DASHED, Stroke.DASH_DOTTED), { it.lowercase().replaceFirstChar(Char::uppercase) }, { v -> commitElements(h, slide, ids, "Border") { it.copy(stroke = s.copy(dash = v)) } }, Modifier.flushStart())
        }
    }
    if (!line) {
        PropSwitch("Shadow", e.shadow != null, { v -> commitElements(h, slide, ids, "Shadow") { it.copy(shadow = if (v) Shadow() else null) } })
        e.shadow?.let { sh ->
            PropAmount("Softness", sh.blur, 0f..80f, 2f, "${sh.blur.roundToInt()}") { v -> commitElements(h, slide, ids, "Shadow", "blur") { it.copy(shadow = sh.copy(blur = v)) } }
            PropAmount("Drop", sh.dy, -40f..60f, 2f, "${sh.dy.roundToInt()}") { v -> commitElements(h, slide, ids, "Shadow", "dy") { it.copy(shadow = sh.copy(dy = v)) } }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TextProps(h: NeueHolders, slide: Slide, ids: Set<String>, e: Element, ctx: SlideContext) {
    val first = e.paras.firstOrNull()?.runs?.firstOrNull()?.style ?: RunStyle()
    fun all(change: (RunStyle) -> RunStyle) = commitElements(h, slide, ids, "Text") { el ->
        el.copy(paras = el.paras.map { pa -> pa.copy(runs = pa.runs.map { r -> r.copy(style = change(r.style)) }) })
    }
    val look = com.kaiharimoto.neue.present.paint.roleLook(e.role, ctx.theme)
    val size = first.size ?: look.size
    PropPart("Words") {
        Choice.row(e.role, listOf(Element.ROLE_TITLE, Element.ROLE_SUBTITLE, Element.ROLE_BODY, Element.ROLE_CAPTION), { when (it) { Element.ROLE_TITLE -> "Title"; Element.ROLE_SUBTITLE -> "Sub"; Element.ROLE_CAPTION -> "Caption"; else -> "Body" } }, { v ->
            commitElements(h, slide, ids, "Text style") { it.copy(role = v) }
        }, Modifier.flushStart())
        Choice.menu(first.font, listOf<String?>(null) + SlideFonts.all, { it?.let(SlideFonts::name) ?: "The theme's" }, { v -> all { it.copy(font = v) } }, Modifier.fillMaxWidth(), name = "Face")
        PropAmount("Size", size, 14f..240f, 2f, "${size.roundToInt()}") { v -> commitElements(h, slide, ids, "Size", "size") { el -> el.copy(paras = el.paras.map { pa -> pa.copy(runs = pa.runs.map { r -> r.copy(style = r.style.copy(size = v)) }) }) } }
        // Each a word that stays on (§6.5): Medium while it is, quiet while not.
        FlowRow(Modifier.flushStart()) {
            Toggle((first.weight ?: look.weight) >= 700, { _ -> bold(h) }, name = "Bold", bar = true)
            Toggle(first.italic, { _ -> italic(h) }, name = "Italic", bar = true)
            Toggle(first.underline, { _ -> underline(h) }, name = "Underline", bar = true)
            Toggle(first.caps, { _ -> all { it.copy(caps = !first.caps) } }, name = "Capitals", bar = true)
        }
        ColorField(first.color ?: look.color, ctx.theme, { v -> all { it.copy(color = v) } }, Modifier.fillMaxWidth(), label = "Text colour")
        ColorField(first.highlight, ctx.theme, { v -> all { it.copy(highlight = v) } }, Modifier.fillMaxWidth(), none = true, label = "Highlight")
    }
    val para = e.paras.firstOrNull() ?: Para()
    PropPart("Lines") {
        Choice.row(para.align, listOf(Para.ALIGN_LEFT, Para.ALIGN_CENTER, Para.ALIGN_RIGHT), { when (it) { Para.ALIGN_CENTER -> "Centre"; Para.ALIGN_RIGHT -> "Right"; else -> "Left" } }, { v ->
            commitElements(h, slide, ids, "Align text") { el -> el.copy(paras = el.paras.map { it.copy(align = v) }) }
        }, Modifier.flushStart())
        Choice.row(e.vAlign, listOf(Element.V_TOP, Element.V_MIDDLE, Element.V_BOTTOM), { it.lowercase().replaceFirstChar(Char::uppercase) }, { v -> commitElements(h, slide, ids, "Align text") { it.copy(vAlign = v) } }, Modifier.flushStart())
        Choice.row(para.list, listOf(Para.LIST_NONE, Para.LIST_BULLET, Para.LIST_NUMBER), { when (it) { Para.LIST_BULLET -> "• List"; Para.LIST_NUMBER -> "1. List"; else -> "No list" } }, { v ->
            commitElements(h, slide, ids, "List") { el -> el.copy(paras = el.paras.map { it.copy(list = v) }) }
        }, Modifier.flushStart())
        PropAmount("Line height", para.lineHeight, 0.8f..2.2f, 0.05f, "%.2f".format(para.lineHeight)) { v -> commitElements(h, slide, ids, "Line height", "lh") { el -> el.copy(paras = el.paras.map { it.copy(lineHeight = v) }) } }
    }
    PropSwitch("Shrink to fit the box", e.fit == Element.FIT_SHRINK, { v -> commitElements(h, slide, ids, "Fit") { it.copy(fit = if (v) Element.FIT_SHRINK else Element.FIT_NONE) } })
    if (e.type == Element.TEXT) {
        PropPart("Box") {
            ColorField(e.fill?.color, ctx.theme, { v -> commitElements(h, slide, ids, "Box") { it.copy(fill = v?.let(Fill::solid)) } }, Modifier.fillMaxWidth(), none = true, label = "Box colour")
            PropAmount("Padding", e.padding, 0f..80f, 2f, "${e.padding.roundToInt()}") { v -> commitElements(h, slide, ids, "Padding", "pad") { it.copy(padding = v) } }
        }
    }
    Words("Double-click the words to edit them where they stand; select some and press Ctrl B, Ctrl U or Ctrl Alt I.", quiet = true)
}

// ---- builds ------------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AnimateProps(h: NeueHolders, p: Presentation, slide: Slide) {
    val present = h.present
    val sel = slide.elements.filter { it.id in present.selection }
    val all = slide.elements.flatMap { e -> e.animations.map { e to it } }.sortedWith(compareBy({ it.second.order }, { it.second.id }))
    PropPart("Add to the selection") {
        if (sel.isEmpty()) Words("Select something on the slide to make it come in, draw the eye, or go.", quiet = true)
        // Wrapped, so Go is never cut off by the panel's edge (B13).
        else FlowRow(Modifier.flushStart()) {
            listOf(Anim.ENTRANCE to "Come in", Anim.EMPHASIS to "Draw the eye", Anim.EXIT to "Go").forEach { (kind, word) ->
                Action(word, {
                    var order = (all.maxOfOrNull { it.second.order } ?: -1) + 1
                    val effect = when (kind) {
                        Anim.EMPHASIS -> Anim.PULSE
                        else -> Anim.RISE
                    }
                    commitElements(h, slide, sel.map { it.id }.toSet(), "Add build") { e ->
                        e.copy(animations = e.animations + Anim(PresentIds.next("a"), kind, if (kind == Anim.EXIT) Anim.FADE else effect, if (order == (all.maxOfOrNull { it.second.order } ?: -1) + 1) Anim.ON_CLICK else Anim.WITH_PREVIOUS, order = order++))
                    }
                })
            }
        }
    }
    PropPart("In order", hint = "${all.size}") {
        if (all.isEmpty()) Words("Nothing on this slide moves yet. Builds run on clicks, with the one before, or after it.", quiet = true)
    }
    // Each build a part of the form, a line from the next: its number, what it moves (Medium when selected), and its ways.
    all.forEachIndexed { i, (e, a) ->
        Column(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Label("${i + 1}", Modifier.width(20.dp), quiet = true)
                Words(
                    "${Element.typeName(e.type)}${e.plainText.take(18).takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""}",
                    Modifier.weight(1f).cursorPointer(label = "Select it").muClickable { present.selection = setOf(e.id) },
                    medium = e.id in present.selection,
                    maxLines = 1,
                )
                Glyph("↑", { moveBuild(h, slide, all, i, -1) }, label = "Earlier", enabled = i > 0, reason = "First already")
                Glyph("↓", { moveBuild(h, slide, all, i, 1) }, label = "Later", enabled = i < all.lastIndex, reason = "Last already")
                Glyph("×", { commitElements(h, slide, setOf(e.id), "Remove build") { el -> el.copy(animations = el.animations.filterNot { it.id == a.id }) } }, label = "Remove")
            }
            val effects = when (a.kind) {
                Anim.EMPHASIS -> Anim.EMPHASIS_EFFECTS
                Anim.EXIT -> Anim.EXIT_EFFECTS
                else -> Anim.ENTRANCE_EFFECTS
            }
            fun put(change: (Anim) -> Anim) = commitElements(h, slide, setOf(e.id), "Build", "build-${a.id}") { el -> el.copy(animations = el.animations.map { if (it.id == a.id) change(it) else it }) }
            Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                Choice.menu(a.effect, effects, Anim::effectName, { v -> put { it.copy(effect = v) } }, Modifier.weight(1f), name = "Effect")
                Choice.menu(a.trigger, listOf(Anim.ON_CLICK, Anim.WITH_PREVIOUS, Anim.AFTER_PREVIOUS), Anim::triggerName, { v -> put { it.copy(trigger = v) } }, Modifier.weight(1f), name = "When")
            }
            PropAmount("Length", a.durationMs.toFloat(), 100f..3000f, 50f, "${a.durationMs} ms") { v -> put { it.copy(durationMs = v.roundToInt()) } }
            PropAmount("Delay", a.delayMs.toFloat(), 0f..3000f, 50f, "${a.delayMs} ms") { v -> put { it.copy(delayMs = v.roundToInt()) } }
        }
    }
    if (all.isNotEmpty()) Action("Play this slide", { present.present(present.slideIndex) }, Modifier.flushStart(), goes = true)
}

private fun moveBuild(h: NeueHolders, slide: Slide, all: List<Pair<Element, Anim>>, i: Int, by: Int) {
    val j = i + by
    if (j !in all.indices) return
    val order = all.map { it.second.id }.toMutableList()
    val t = order[i]; order[i] = order[j]; order[j] = t
    val rank = order.withIndex().associate { (k, id) -> id to k }
    val p = h.present.open ?: return
    h.present.commit(PresentEdits.updateSlide(p, slide.id) { s ->
        s.copy(elements = s.elements.map { e -> e.copy(animations = e.animations.map { a -> a.copy(order = rank[a.id] ?: a.order) }) })
    }, "Reorder builds")
}

// ---- the deck ----------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DeckProps(h: NeueHolders, p: Presentation, slide: Slide, ctx: SlideContext) {
    val present = h.present
    val deck = p.deck
    PropPart("How the deck is told") {
        Column(verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Presentation.STYLES.forEach { st ->
                // Chosen is its name in Medium ink, the others' quiet (§6.5 A, as the New dialog's): no frame round it.
                val chosen = st == p.style
                Row(
                    Modifier.fillMaxWidth()
                        .cursorPointer(label = Presentation.styleName(st))
                        // The whole-deck step moves with the style: Build-up ends on it, the others open with it (I9).
                        .muClickable(role = Role.RadioButton) { present.commit(EditorEdits.retell(p, st), "Style") }
                        .semantics { selected = chosen },
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StyleDiagram(st, Modifier.width(64.dp).aspectRatio(16f / 9f))
                    Column(Modifier.weight(1f)) {
                        Words(Presentation.styleName(st), medium = chosen, quiet = !chosen)
                        Words(Presentation.styleLine(st), quiet = true, maxLines = 2)
                    }
                }
            }
        }
    }
    if (deck == null) {
        Words("This presentation has no deck. Start a deck profile from the library to tell one.", quiet = true)
        return
    }
    FlowRow(Modifier.flushStart()) {
        // It replaces every deck slide: asked first when they hold work of the person's (I9).
        Action("Slides from groups", {
            if (EditorEdits.deckSlidesHoldWork(p)) present.confirmFromGroups = true
            else present.commit(PresentEdits.stepsFromGroups(p), "Deck slides from groups")
        })
        Action("Add a deck slide", { addSlide(h, SlideLayouts.DECK) })
    }
    val focus = slide.deck
    if (focus == null) {
        Words("This is not a deck slide. Pick one in the list, or add one: its deck is told the way chosen above.", quiet = true)
        return
    }
    Field(focus.title, { t -> commitSlide(h, slide, "Step", "step-${slide.id}") { it.copy(title = t, deck = focus.copy(title = t)) } }, Modifier.fillMaxWidth(), label = "This step", dense = true, placeholder = "What this step is about")
    // Two kinds of note (the audit's newcomer item 5): this one is drawn on the slide; speaker notes are private.
    PropPart("On the slide", hint = "a note beside the deck, everyone sees it") {
        NotesField(focus.note, { t -> commitSlide(h, slide, "Note", "note-${slide.id}") { it.copy(deck = focus.copy(note = t)) } }, "Why these cards, in a sentence or two. What only you should see goes in the speaker notes under the slide.")
        Choice.row(focus.notePlace, listOf(DeckFocus.NOTE_AUTO, DeckFocus.NOTE_SIDE, DeckFocus.NOTE_BOTTOM, DeckFocus.NOTE_NONE), { when (it) { DeckFocus.NOTE_SIDE -> "Side"; DeckFocus.NOTE_BOTTOM -> "Under"; DeckFocus.NOTE_NONE -> "None"; else -> "Auto" } }, { v ->
            commitSlide(h, slide, "Note place") { it.copy(deck = focus.copy(notePlace = v)) }
        }, Modifier.flushStart())
    }
    PropPart("Talks about") {
        PropSwitch("The whole deck", focus.all, { v -> commitSlide(h, slide, "Focus") { it.copy(deck = focus.copy(all = v)) } })
        if (deck.groups.isNotEmpty()) {
            // Each group a word that stays on while it is talked about (§6.5): Medium on, quiet off.
            FlowRow(Modifier.flushStart()) {
                deck.ordered().forEach { g ->
                    Action(g.name, {
                        commitSlide(h, slide, "Focus") { it.copy(deck = focus.copy(all = false, groups = if (g.id in focus.groups) focus.groups - g.id else focus.groups + g.id)) }
                    }, toggled = g.id in focus.groups, caption = "Talk about")
                }
            }
        }
        Words(if (LocalTouchFirst.current) "Or tap cards on the slide with nothing selected, or below." else "Or click cards on the slide with nothing selected, or below.", quiet = true)
        // The cards talked about are whole, the rest faded: the card is content, so nothing frames it. No `return@forEach`
        // out of a composable loop (NonLocalReturnTest): the cards the slide knows, then each.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit), verticalArrangement = Arrangement.spacedBy(NuGrid.unit)) {
            deck.distinct.mapNotNull { id -> ctx.cards(id)?.let { id to it } }.forEach { (id, card) ->
                val on = id in focus.cards || deck.groupOf(id)?.let { it in focus.groups } == true
                Box(
                    Modifier.width(40.dp).aspectRatio(59f / 86f)
                        .graphicsLayer { alpha = if (on || focus.all) 1f else 0.45f }
                        .cursorPointer(label = card.name)
                        .muClickable { toggleFocusCard(h, slide, id) }
                        .semantics { selected = on },
                ) { NeueCard(card, Modifier.fillMaxSize(), format = ctx.format, foil = "off") }
            }
        }
    }
    PropPart("The deck", hint = deck.name) {
        Words("Kept as it was when the presentation was made, so a take never changes under you.", quiet = true)
        deck.deckId?.let { id ->
            val scope = rememberCoroutineScope()
            Action("Refresh from the saved deck", {
                scope.launch {
                    val stored = h.deps.deckRepository.byId(id) ?: return@launch
                    val groups = DeckGroupsCodec.read(stored.extended).groups
                    val snap = PresentEdits.snapshot(stored.entry.deck, groups, stored.entry.name, id, deck.arrangement, deck.arts, deck.palette, System.currentTimeMillis())
                    val o = present.open ?: return@launch
                    present.commit(o.copy(deck = snap), "Refresh the deck")
                }
            }, Modifier.flushStart())
        }
    }
}

// ---- the theme and the camera ------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ThemeProps(h: NeueHolders, p: Presentation, ctx: SlideContext) {
    val present = h.present
    PropPart("Theme", hint = "Neue uses Instrument Sans") {
        // The looks are the slides' own colours, shown to the person: swatches drawn by `paint/` (content).
        FlowRow(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2), verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Themes.all.forEach { t -> ThemeSwatch(t, t.id == p.theme, { present.applyTheme(t.id) }, Modifier.width(84.dp)) }
        }
        if (h.neue.prefs.ai.enabled) {
            Action("Restyle with ${h.ai.name}", { present.restyling = true }, Modifier.flushStart(), opens = true)
        }
    }
    val o = p.themeOverride ?: ThemeOverride()
    PropSwitch("Flat", ctx.theme.flat, { v -> present.commit(p.copy(themeOverride = o.copy(flat = v)), "Flat") }, help = "Square corners, no shadows or glows")
    PropPart("Its colours", hint = "change any") {
        Theme.TOKENS.forEach { token ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                Words(Theme.tokenName(token), Modifier.width(92.dp))
                ColorField(ctx.theme.color(token), Themes.of(p.theme), { v ->
                    present.commit(p.copy(themeOverride = o.copy(colors = if (v == null) o.colors - token else o.colors + (token to v))), "Theme colour")
                }, Modifier.weight(1f))
            }
        }
    }
    // Each face named for what it sets (I7).
    PropPart("Faces") {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Words("Headings", Modifier.width(72.dp))
            Choice.menu(ctx.theme.headingFont, SlideFonts.all, SlideFonts::name, { v -> present.commit(p.copy(themeOverride = o.copy(headingFont = v)), "Heading face") }, Modifier.weight(1f), name = "Heading face")
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            Words("Words", Modifier.width(72.dp))
            Choice.menu(ctx.theme.bodyFont, SlideFonts.all, SlideFonts::name, { v -> present.commit(p.copy(themeOverride = o.copy(bodyFont = v)), "Body face") }, Modifier.weight(1f), name = "Body face")
        }
    }
    PropAmount("Cards not talked about", ctx.theme.dim, 0.05f..0.8f, 0.05f, "${(ctx.theme.dim * 100).roundToInt()}% bright") { v -> present.commit(p.copy(themeOverride = o.copy(dim = v)), "Dimming", "dim") }

    val z = p.webcam
    fun put(next: WebcamZone) = present.commit(p.copy(webcam = next), "Camera", "camera")
    PropPart("Webcam", hint = "the slides make room for it") {
        Toggle(z.enabled, { put(z.copy(enabled = it)) }, Modifier.flushStart(), name = "Webcam")
        if (z.enabled) {
            Words("$CAMERA_NOTE A slide can move or hide it: its Slide tab, or drag it on the slide.", quiet = true)
            Choice.menu(z.preset, WebcamZone.PRESETS, WebcamZone::presetName, { v ->
                put(z.copy(preset = v, box = if (v == WebcamZone.CUSTOM) (WebcamLayout.zone(z) ?: z.box) else z.box))
            }, Modifier.fillMaxWidth(), name = "Where the camera stands")
            Choice.row(z.size, listOf(WebcamZone.SIZE_S, WebcamZone.SIZE_M, WebcamZone.SIZE_L), { when (it) { WebcamZone.SIZE_S -> "Small"; WebcamZone.SIZE_L -> "Large"; else -> "Medium" } }, { put(z.copy(size = it)) }, Modifier.flushStart())
            Choice.menu(z.shape, WebcamZone.SHAPES, WebcamZone::shapeName, { put(z.copy(shape = it)) }, Modifier.fillMaxWidth(), name = "The camera's shape")
            if (z.preset == WebcamZone.CUSTOM) {
                val b = z.box ?: WebcamLayout.zone(z.copy(preset = WebcamZone.BOTTOM_RIGHT))!!
                Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                    NumberField("X", b.x, Modifier.weight(1f)) { put(z.copy(box = b.copy(x = it))) }
                    NumberField("Y", b.y, Modifier.weight(1f)) { put(z.copy(box = b.copy(y = it))) }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                    NumberField("W", b.w, Modifier.weight(1f), min = SlideCamera.MIN) { put(z.copy(box = b.copy(w = it))) }
                    NumberField("H", b.h, Modifier.weight(1f), min = SlideCamera.MIN) { put(z.copy(box = b.copy(h = it))) }
                }
            }
        }
    }
    if (z.enabled) {
        PropPart("Border") {
            ColorField(z.border, ctx.theme, { put(z.copy(border = it)) }, Modifier.fillMaxWidth(), none = true)
            PropAmount("Border width", z.borderWidth, 0f..24f, 1f, "${z.borderWidth.roundToInt()}") { put(z.copy(borderWidth = it)) }
        }
        // Recording (1.1.13): the picture mirrored or not, and which camera.
        PropSwitch("Mirrored, as you see yourself", z.mirror, { put(z.copy(mirror = it)) })
        if (com.kaiharimoto.neue.platform.Capture.canRecord) {
            Action("Camera and microphone", { present.takes.settingUp = true }, Modifier.flushStart(), opens = true)
        }
        PropPart("Before the camera is live", hint = "in the editor and for your own recorder") {
            Choice.row(z.fill, listOf(WebcamZone.FILL_THEME, WebcamZone.FILL_CHROMA, WebcamZone.FILL_NONE), { when (it) { WebcamZone.FILL_CHROMA -> "Green screen"; WebcamZone.FILL_NONE -> "Clear"; else -> "Panel" } }, { put(z.copy(fill = it)) }, Modifier.flushStart())
            Words("Green screen fills the zone with keying green, so a recorder of your own (OBS) can put your camera there. Panel and Clear are for the editor only: while presenting and in exports the zone stays empty until the camera is live.", quiet = true)
        }
    }
    // Written onto the title and end slides where the old name stood (B4); words written by hand stay.
    PropPart("Your name", hint = "on the title slide") {
        Field(p.creator, { v -> present.commit(EditorEdits.setCreator(p, v), "Name", "creator") }, Modifier.fillMaxWidth(), dense = true, placeholder = "Channel or handle")
        Words("Changing it rewrites \"Deck profile · ${p.creator.ifBlank { "your name" }}\" on the title slide, and your old name wherever it stands on the title and end slides.", quiet = true)
    }
}

package com.kaiharimoto.neue.present.play

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.stage.WebcamLayout
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.art.LocalArt
import com.kaiharimoto.neue.art.LocalCustomArt
import com.kaiharimoto.neue.cards.LocalArtSource
import com.kaiharimoto.neue.cards.LocalArts
import com.kaiharimoto.neue.cards.LocalCustomPictures
import com.kaiharimoto.neue.cards.LocalLimitMarks
import com.kaiharimoto.neue.cards.LocalNameStyle
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.recede
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideView
import com.kaiharimoto.neue.present.paint.drawInk
import com.kaiharimoto.neue.present.slideEdge
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuType
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/**
 * The presenter view (1.0.70): with the slides on the other screen — or in a window of their own for a
 * recorder (1.1.x) — this window is the presenter's: the slide as it stands (the pen draws on it), what the
 * next click shows — the next slide, or this one's next build —, the speaker notes large enough to read from
 * a step back, the clocks, a jump to any slide, and the controls. The keys still move the show.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PresenterConsole(h: NeueHolders, ctx: SlideContext) {
    val present = h.present
    val pl = present.playing ?: return
    val show = pl.show
    val c = Nu.colors
    var tick by remember { mutableLongStateOf(0L) }
    // not ambient: the presenter's elapsed and slide times, real content, while presenting
    LaunchedEffect(pl) { while (true) { delay(500); tick = System.nanoTime() } }
    var notesSize by remember { androidx.compose.runtime.mutableFloatStateOf(26f) }
    val cursor = pl.cursor
    val slide = show.slides.getOrNull(cursor.slide) ?: return
    val nextCursor = show.next(cursor)
    val cues = show.cues[cursor.slide]
    val note = cues.at(cursor.step)
    val overview = pl.overview
    val frame = show.deckFrame(cursor.slide, overview = overview)
    val elapsed = (tick.coerceAtLeast(pl.startedAt) - pl.startedAt) / 1_000_000_000
    val onSlide = (tick.coerceAtLeast(pl.slideStartedAt) - pl.slideStartedAt) / 1_000_000_000
    // The console holds the whole window over the page (a pane's ground, §6.9); the slides in it are content.
    Column(Modifier.fillMaxSize().hold().padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Label(if (present.output.slidesWindow) "Presenter view · slides in a window" else "Presenter view", quiet = true)
            Label("Slide ${cursor.slide + 1} of ${show.slides.size} · click ${cursor.step + 1} of ${show.builds[cursor.slide].count}", Modifier.weight(1f))
            // The time spent is the one figure here, in Title (§3); the slide's own times beside it in Label quiet.
            Title("%d:%02d".format(elapsed / 60, elapsed % 60))
            Label("this slide %d:%02d".format(onSlide / 60, onSlide % 60), quiet = true)
            slide.durationMs?.let { d -> Label("rehearsed %d:%02d".format(d / 60000, d / 1000 % 60), quiet = true) }
        }
        // Recording a take (1.1.13): the bar lives here, on the presenter's screen, never the audience's.
        com.kaiharimoto.neue.present.record.RecordBar(present)
        com.kaiharimoto.neue.present.record.CountIn(present)
        Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
            Column(Modifier.weight(1.6f).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                // Fit inside the height left by the controls too. Laptop scaling can leave
                // much less room than a full-width slide would need.
                Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.TopStart) {
                    Box(
                        Modifier.aspectRatio(16f / 9f).slideEdge(chosen = true)
                            .then(if (pl.pen && !overview) Modifier.cursor(CursorMode.NATIVE) else Modifier)
                            .pointerInput(pl, pl.pen, overview, frame) {
                                if (overview) {
                                    detectTapGestures { pos ->
                                        val k = size.width / Presentation.WIDTH
                                        val hit = frame?.cards?.firstOrNull { it.box.contains(pos.x / k, pos.y / k) }
                                        val to = hit?.let { show.slideFor(it.key) }
                                        present.toggleOverview()
                                        if (to != null) present.goToSlide(to)
                                    }
                                    return@pointerInput
                                }
                                if (!pl.pen) return@pointerInput
                                // The pen on the presenter's copy draws on the audience's slide: the same strokes.
                                fun canvas(o: Offset): Pair<Float, Float> {
                                    val k = size.width / Presentation.WIDTH
                                    return o.x / k to o.y / k
                                }
                                detectDragGestures(
                                    onDragStart = { o -> pl.ink = pl.ink + listOf(listOf(canvas(o))) },
                                    onDrag = { change, _ ->
                                        change.consume()
                                        val strokes = pl.ink
                                        if (strokes.isNotEmpty()) pl.ink = strokes.dropLast(1) + listOf(strokes.last() + canvas(change.position))
                                    },
                                )
                            },
                    ) {
                        SlideView(
                            ctx, if (overview) Slide("overview") else slide, show.zone(cursor.slide),
                            if (overview) WebcamLayout.safe else show.stage(cursor.slide), Modifier.fillMaxSize(),
                            deck = if (frame != null) ({ frame }) else null,
                            deckKeys = frame?.cards?.map { it.key }.orEmpty(),
                            state = { e -> show.state(cursor, e, Long.MAX_VALUE / 4) },
                            camera = com.kaiharimoto.neue.present.record.liveCamera(present.takes.camera, show.presentation.webcam.mirror),
                        )
                        if (!overview) Canvas(Modifier.fillMaxSize()) { drawInk(ctx, pl.ink, size.width / Presentation.WIDTH) }
                        pl.blank?.let { b ->
                            // The presenter's copy recedes (the veil, §6.10) and says what the audience sees.
                            Box(Modifier.fillMaxSize().recede(), contentAlignment = Alignment.Center) {
                                Words(if (b == "W") "The audience sees a white screen" else "The audience sees a black screen", medium = true)
                            }
                        }
                    }
                }
                // Back and Next on a line of their own, Next the one to press and last (§6.2); the rest a row of words, the
                // screens, the laser and the pen staying on while they are (Medium on, quiet off).
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    Action("Back", { present.previous() })
                    Action("Next", { present.next() }, primary = true, goes = true)
                }
                FlowRow(Modifier.flushStart()) {
                    Action("Whole deck", { present.toggleOverview() }, toggled = pl.overview, enabled = show.presentation.deck != null, reason = "This presentation has no deck")
                    Action("Black screen", { present.blank("B") }, toggled = pl.blank == "B")
                    Action("White screen", { present.blank("W") }, toggled = pl.blank == "W")
                    Action("Laser", { present.toggleLaser() }, toggled = pl.laser)
                    Action("Pen", { present.togglePen() }, toggled = pl.pen)
                    if (pl.ink.isNotEmpty()) Action("Clear the pen", { present.clearInk() })
                    Action("End", { present.stop() })
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    if (show.sectionStarts.size > 1) {
                        val current = show.sectionStarts.lastOrNull { it <= cursor.slide } ?: -1
                        Choice.menu(
                            current, show.sectionStarts,
                            { i -> show.slides.getOrNull(i)?.section ?: "Chapter" },
                            { i -> present.goToSlide(i) }, Modifier.weight(1f), name = "Go to chapter",
                        )
                    }
                    Choice.menu(
                        cursor.slide, show.slides.indices.filter { !show.slides[it].hidden },
                        { i -> "${i + 1}. ${show.slides[i].title.ifBlank { "Untitled" }}" },
                        { i -> present.goToSlide(i) }, Modifier.weight(1f), name = "Go to slide",
                    )
                }
                if (overview) Words("Pick a card to open its slide.", quiet = true)
                else if (pl.pen) Words("Draw on the slide here: the audience sees the same strokes.", quiet = true)
            }
            Column(Modifier.weight(1f).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Label(
                    when {
                        nextCursor == null -> "Next"
                        nextCursor.slide == cursor.slide -> "Next click: this slide's next build"
                        else -> "Next: slide ${nextCursor.slide + 1}"
                    },
                )
                Box(Modifier.weight(0.88f).fillMaxWidth()) {
                    Box(Modifier.aspectRatio(16f / 9f).slideEdge()) {
                        if (nextCursor != null) {
                            // What the next click shows: the next slide as it arrives, or this slide with its next build
                            // done — never a blank box (the audit's I1).
                            val i = nextCursor.slide
                            val nextSlide = show.slides.getOrNull(i)
                            if (nextSlide != null) {
                                SlideView(
                                    ctx, nextSlide, show.zone(i), show.stage(i), Modifier.fillMaxSize(),
                                    deck = if (nextSlide.deck != null) ({ show.deckFrame(i) }) else null,
                                    deckKeys = show.deckFrame(i)?.cards?.map { it.key }.orEmpty(),
                                    state = { e -> show.state(nextCursor, e, Long.MAX_VALUE / 4) },
                                )
                            }
                        } else {
                            Words("The end.", Modifier.align(Alignment.Center), quiet = true)
                        }
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Label(if (cues.split) "Cue ${cursor.step + 1} / ${cues.count}" else "Notes", Modifier.weight(1f))
                    // The notes' size steps by two, read from a step back while presenting.
                    Amount(notesSize, { notesSize = it }, range = 16f..48f, steps = 15, name = "Text size", valueText = "${notesSize.roundToInt()}")
                }
                key(cursor.slide, if (cues.split) cursor.step else null) {
                    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        NuText(
                            note.ifBlank { "No notes on this slide." },
                            style = NuType.text(LocalNuFonts.current).copy(fontSize = notesSize.sp, lineHeight = (notesSize * 1.32f).sp),
                            color = if (note.isBlank()) c.quiet else c.ink,
                        )
                        if (nextCursor != null && (nextCursor.slide != cursor.slide || cues.split)) {
                            val next = show.cues[nextCursor.slide].at(nextCursor.step)
                            if (next.isNotBlank()) Words("Then   $next", quiet = true)
                        }
                    }
                }
            }
        }
    }
}

/**
 * The slides for the audience, in a window of their own on the other screen (the desktop's
 * presenter view): the window's art and theme provided as the main window provides them.
 */
@Composable
fun PresentAudience(h: NeueHolders, ctx: SlideContext) {
    val neue = h.neue
    CompositionLocalProvider(
        LocalArt provides h.art,
        LocalArtSource provides h.art,
        LocalArts provides neue.prefs.arts,
        LocalCustomArt provides h.customArt,
        LocalCustomPictures provides h.customArt,
        LocalNameStyle provides neue.prefs.foilNames,
        LocalLimitMarks provides neue.prefs.limitMarks,
    ) {
        NuTheme(if (neue.prefs.theme == NeueTheme.INK) NuLook.DARK else NuLook.LIGHT) {
            val pl = h.present.playing
            val camera = com.kaiharimoto.neue.present.record.liveCamera(h.present.takes.camera, pl?.show?.presentation?.webcam?.mirror ?: true)
            PresentStage(h.present, ctx, camera = camera, audience = true)
        }
    }
}

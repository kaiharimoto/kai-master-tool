package com.kaiharimoto.neue.present

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import com.kaiharimoto.mastertool.core.present.stage.SlideCamera
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.platform.Platform
import kotlin.math.roundToInt
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.rememberTextMeasurer
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.neue.present.paint.SlideTypeCheck
import kotlinx.coroutines.yield
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfileReview
import com.kaiharimoto.mastertool.core.present.ProfileReasons
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The audience never sees research, notes, connection state or checks. Jump to an item to fix it. */
@Composable
internal fun ProfileCheckDialog(h: NeueHolders, p: Presentation) {
    val present = h.present
    val service = remember(h) { ProfileService(h) }
    val ctx = rememberSlideContext(h, p)
    val measurer = rememberTextMeasurer(cacheSize = 32)
    var findings by remember(p) { mutableStateOf<List<ProfileReview.Finding>?>(null) }
    var live by remember(p) { mutableStateOf<ProfileInputs?>(null) }
    var missing by remember(p) { mutableStateOf(emptySet<String>()) }
    var filter by remember { mutableStateOf("") }
    var pane by remember { mutableStateOf("Review") }
    var edit by remember(p.id) { mutableStateOf<String?>(null) }
    var unanswered by remember(p.id) { mutableStateOf(false) }
    val choices = remember(p) { ProfileReasons.choices(p) }
    val editing = choices.firstOrNull { it.slide.id == edit }
    if (editing != null) {
        val next = choices.firstOrNull { it.index > editing.index && (!unanswered || it.empty) }
        CardReasonEditor(h, p, editing, next != null) { advance ->
            edit = if (advance) next?.slide?.id else null
        }
        return
    }
    val slide = present.slide
    val visible = p.slides.filterNot { it.hidden }
    val cards = remember(p) { p.pictureCards() }
    val custom = remember(p) { cards.filter { (p.deck?.arts?.get(it) ?: 0) < 0 } }
    var inspect by remember(p.id) { mutableStateOf(false) }
    LaunchedEffect(p, h.decksReload, h.ai.bookVersion, h.sync.last, present.progress) {
        findings = null
        try {
            val source = service.live(p)
            val absent = service.missing(p)
            missing = absent
            live = source
            val other = withContext(Dispatchers.Default) { ProfileReview.check(p, source, measuredText = true) { it !in absent } }
            val show = CompiledShow(p)
            val actual = ArrayList<ProfileReview.Finding>()
            for (i in p.slides.indices) {
                if (p.slides[i].hidden) continue
                if (i % 4 == 0) yield()
                actual.addAll(SlideTypeCheck.findings(SlideTypeCheck.measure(measurer, ctx, show, i), i))
            }
            findings = (other + actual).sortedBy { it.slide ?: -1 }
        } catch (interrupt: CancellationException) {
            throw interrupt
        } catch (error: Exception) {
            findings = listOf(ProfileReview.Finding(null, error.message ?: "Check could not finish."))
        }
    }

    fun close() { present.reviewing = false }
    fun move(i: Int) {
        val to = p.slides.getOrNull(i) ?: return
        present.selection = emptySet()
        present.slidesPicked = emptySet()
        present.editingText = null
        present.cameraPicked = false
        present.slideId = to.id
        close()
    }
    fun readChapter(id: String) {
        val deckId = p.deck?.deckId ?: return
        move(present.slideIndex)
        h.ai.bookLanding[deckId] = id
        h.neue.reading = deckId
    }

    val source = live
    val chapterIds = source?.chapters?.keys.orEmpty().toList()
    val chosen = slide?.source?.chapters?.firstOrNull { it in chapterIds } ?: chapterIds.firstOrNull()
    var current by remember(chosen) { mutableStateOf(chosen) }
    fun insert(data: ProfileInputs, chapter: String) {
        service.task("Adding chapter") {
            check(present.open === p) { "The presentation changed. Review the latest slide first." }
            val fresh = data.make(GuideProfile.chapter(data, chapter), p.webcam)
            val at = present.slideIndex
            val next = PresentEdits.addSlide(p, fresh, at)
            val origin = p.profile ?: data.origin(false)
            val updated = next.copy(profile = origin)
            present.commit(updated, "Add guide chapter")
            present.seal()
            present.slideId = fresh.id
            present.selection = emptySet()
            present.slidesPicked = emptySet()
            close()
        }
    }

    NuDialog("Presentation check", ::close, width = 760.dp,
        description = "${visible.size} visible slides · ${visible.count { it.notes.isNotBlank() }} with notes · " +
            if (p.webcam.enabled) "camera space reserved" else "no camera space",
        footer = { Action("Done", ::close, primary = true) },
    ) {
        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
            for (item in listOf("Review", "Outline", "Guide")) {
                Action(item, { pane = item }, toggled = item == pane)
            }
            if (choices.isNotEmpty()) Action("Card choices", { pane = "Card choices" }, toggled = pane == "Card choices")
        }
        when (pane) {
            "Card choices" -> ReasonList(choices, unanswered, { unanswered = it }, { edit = it })
            "Outline" -> {
                Field(filter, { filter = it }, Modifier.fillMaxWidth(), placeholder = "Find a slide, chapter or speaker cue")
                var section = ""
                val matches = p.slides.withIndex().filter { (_, s) ->
                    if (!s.section.isNullOrBlank()) section = s.section.orEmpty()
                    filter.isBlank() || listOf(section, s.title, s.notes, s.source?.credit.orEmpty(),
                        s.elements.joinToString(" ") { it.plainText }).any { it.contains(filter.trim(), ignoreCase = true) }
                }
                if (matches.isEmpty()) Words("No slides match.", quiet = true)
                matches.forEach { (i, s) ->
                    if (!s.section.isNullOrBlank()) Words(s.section.orEmpty(), Modifier.padding(top = 16.dp, bottom = 4.dp), medium = true)
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Action((i + 1).toString().padStart(2, '0'), { move(i) }, toggled = s.id == slide?.id,
                            caption = "Edit slide ${i + 1}")
                        Words(s.title.ifBlank { s.elements.firstOrNull { it.plainText.isNotBlank() }?.plainText ?: "Untitled" },
                            Modifier.weight(1f), quiet = s.hidden)
                        if (s.hidden) Words("Hidden", quiet = true)
                        else Action("Present", { move(i); present.present(i) })
                    }
                }
            }
            "Guide" -> {
                if (findings == null) Working("Checking sources")
                else if (source == null || chapterIds.isEmpty()) {
                    Words("No linked guide on this device. Sync the saved deck and guide to check the sources.")
                } else {
                    val ref = slide?.source
                    Words("Slide ${present.slideIndex + 1}    ${slide?.title.orEmpty()}", Modifier.padding(top = 12.dp), medium = true)
                    val linked = ref?.chapters.orEmpty().mapNotNull { source.chapters[it] }
                    if (linked.isEmpty()) Words("No chapter linked to this slide.", quiet = true)
                    for (chapter in linked) {
                        val topic = chapter.sections.firstOrNull { it.id == ref?.topic }
                        val label = listOfNotNull(chapter.title, topic?.title).joinToString("   /   ")
                        Action(label, { readChapter(topic?.id ?: chapter.id) }, Modifier.flushStart(), goes = true)
                        if (ref != null && (ref.chapterStamps[chapter.id] ?: p.profile?.chapterStamps?.get(chapter.id)) != source.stamps[chapter.id]) {
                            Words("The source has changed since this slide was written.", quiet = true)
                            Action("Mark this slide reviewed", {
                                val checked = ref.copy(chapterStamps = ref.chapterStamps + (chapter.id to source.stamps.getValue(chapter.id)))
                                present.commit(PresentEdits.updateSlide(p, slide.id) { it.copy(source = checked) }, "Review source")
                                present.seal()
                            }, Modifier.flushStart())
                        }
                    }
                    if (!ref?.credit.isNullOrBlank()) Words(ref.credit, quiet = true)
                    val id = current?.takeIf { it in chapterIds } ?: chapterIds.first()
                    Words("Player’s guide", Modifier.padding(top = 20.dp, bottom = 4.dp), medium = true)
                    Choice.menu(id, chapterIds, { source.chapters[it]?.title ?: it }, { current = it }, name = "Chapter")
                    val selected = source.chapters.getValue(id)
                    if (selected.summary.isNotBlank()) Words(selected.summary, quiet = true)
                    Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                        Action("Open chapter", { readChapter(id) }, goes = true)
                        Action("Insert after slide ${present.slideIndex + 1}", { insert(source, id) },
                            enabled = p.deck == source.deck || p.profile?.listStamp == source.listStamp || p.deck?.let {
                                it.main == source.deck.main && it.side == source.deck.side && it.extra == source.deck.extra
                            } == true, reason = "The builder and presentation have different lists.")
                    }
                }
            }
            else -> {
                val attached = cards.count { p.cardMedia[it]?.let { name -> name !in missing } == true }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Words("Recording", Modifier.padding(top = 12.dp), medium = true)
                    if (cards.isNotEmpty()) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Words("$attached of ${cards.size} card pictures attached", Modifier.weight(1f))
                            if (attached < cards.size) Action("Attach pictures", { service.repair(p) })
                        }
                    }
                    if (custom.isNotEmpty()) {
                        Action(if (inspect) "Hide custom pictures" else "Review custom pictures", { inspect = !inspect }, Modifier.flushStart())
                        if (inspect) {
                            Words("Use a default picture throughout this presentation. The Builder keeps your artwork.", quiet = true)
                            for (id in custom) {
                                val title = h.builder.index.byId(com.kaiharimoto.mastertool.core.model.CardId(id))?.name ?: id.toString()
                                val image = present.bitmap(p.cardMedia[id])
                                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                    if (image != null) Image(image, title, Modifier.size(70.dp, 102.dp))
                                    Words(title, Modifier.weight(1f))
                                    Action("Use default", { service.usePrint(p, id) }, caption = "Change $title in these slides only")
                                }
                            }
                        }
                    }
                    if (p.deck?.deckId != null && source == null && findings != null) {
                        Words("The saved deck is missing here. Only the embedded list can be checked.")
                    }
                    if (source?.book != null) {
                        val total = source.chapters.size
                        val cited = visible.flatMap { it.source?.chapters.orEmpty() }.distinct().count { it in source.chapters }
                        Words("$cited of $total guide chapters cited", quiet = true)
                    }
                    if (Platform.os != DesktopOs.ANDROID && visible.isNotEmpty()) {
                        Words("In OBS, capture Neue Master Tool · Slides. Notes stay in the presenter window.", quiet = true)
                        val zones = visible.map { SlideCamera.zone(p, it) }.distinct()
                        val zone = zones.singleOrNull()
                        if (zone != null) {
                            Words("Camera on a 1920 × 1080 canvas    ${zone.w.roundToInt()} × ${zone.h.roundToInt()} px    " +
                                "Left ${zone.x.roundToInt()}    Top ${zone.y.roundToInt()}", quiet = true)
                        } else if (zones.size > 1) {
                            Words("The camera area changes during this show. Check the overlay on each slide.")
                        }
                        Action("Present for OBS", { close(); present.present(forObs = true) },
                            Modifier.flushStart(), caption = "From the start with a private presenter window")
                    }
                }
                val blanks = choices.count { it.empty }
                if (blanks > 0) {
                    Action(if (blanks == 1) "Explain one card choice" else "Explain $blanks card choices",
                        { pane = "Card choices"; unanswered = true }, Modifier.flushStart(), goes = true)
                }
                Words("On another device", Modifier.padding(top = 20.dp, bottom = 4.dp), medium = true)
                Words(h.sync.presentationStatus(p))
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    if (h.sync.on) Action("Sync now", { h.sync.syncNow() }, enabled = !h.sync.running)
                    Action("Export travel copy", { service.travel(p) }, opens = true)
                }
                Words("Before presenting", Modifier.padding(top = 20.dp, bottom = 4.dp), medium = true)
                val issues = findings
                if (issues == null) Working("Checking slides")
                else if (issues.isEmpty()) Words("No issues found in the automatic checks. Review the strategy and rulings separately.")
                else for ((number, message) in issues) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        if (number != null) Action("Slide ${number + 1}", { move(number) })
                        Words(message, Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

package com.kaiharimoto.neue.present.record

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskScope
import com.kaiharimoto.mastertool.core.present.record.EncoderPick
import com.kaiharimoto.mastertool.core.present.record.RecordPrefs
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.present.record.TakeNames
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Capture
import com.kaiharimoto.neue.platform.LiveMic
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.text.SimpleDateFormat
import java.util.Date
import com.kaiharimoto.neue.kit.holdOver

/**
 * The takes of the open presentation (1.1.13, Ways to present… › Takes, Ctrl Alt R): each with its length and when it was
 * recorded, rendered into a video or not; Render (again), Play, Save a copy, Show in folder, the YouTube chapters
 * copied, Rename and Delete. A render runs here with its picture and the time left, and can be stopped.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TakesDialog(h: NeueHolders) {
    val takes = h.present.takes
    val p = h.present.open
    LaunchedEffect(p?.id) { p?.let { takes.load(it.id) } }
    NuDialog(
        "Takes${p?.let { " of ${it.name}" } ?: ""}",
        { takes.showing = false; takes.renaming = null; takes.confirmDelete = null },
        width = 720.dp,
        description = "A take is your show as you gave it: every click, your camera and your voice. Render one to make the video — " +
            "the slides are drawn again, to the pixel, with your camera in its zone. Takes stay on this ${here()}: they are never synced or backed up.",
        footer = {
            Action("Camera and microphone", { takes.settingUp = true }, opens = true)
            if (p != null) {
                Tip("Present from this slide and record", kbd = keyFor(DeskAction.PRESENT_RECORD, DeskScope.PRESENT_EDIT)) {
                    Action("Record a take", { takes.showing = false; takes.record(h) }, primary = true, enabled = Capture.canRecord, reason = Capture.whyNot)
                }
            }
        },
    ) {
        // One form (§6.13): why it cannot record, the render running, then the takes, a line apart; no boxes.
        Form {
            if (!Capture.canRecord) Words(Capture.whyNot.orEmpty(), quiet = true)
            takes.rendering?.let { RenderPanel(h, it) }
            val list = takes.takes.filter { it.presentationId == p?.id }
            if (list.isEmpty()) {
                Words("No takes yet. Record presents from this slide and counts you in; R pauses and carries on, M marks a chapter, Shift R stops and keeps the take, and Esc ends the show.", quiet = true)
            }
            list.forEach { t -> key(t.id) { TakeRow(h, t) } }
        }
    }
    takes.confirmDelete?.let { t ->
        NuDialog(
            "Delete ${t.name}?",
            { takes.confirmDelete = null },
            width = 420.dp,
            description = "Its camera, its sound and its video go from this ${here()}. The presentation stays.",
            footer = {
                Action("Keep it", { takes.confirmDelete = null })
                Action("Delete the take", { takes.delete(t); takes.confirmDelete = null }, primary = true)
            },
        ) {}
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TakeRow(h: NeueHolders, t: Take) {
    val takes = h.present.takes
    val video = remember(t.rendered, t.renderedAt) { takes.video(t) }
    val size by produceState(0L, t.id, t.renderedAt) { value = withContext(Dispatchers.IO) { takes.size(t) } }
    val rendering = takes.rendering?.take?.id == t.id
    // A take is its words and its actions, a part of the dialog's form: no box round it.
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
            if (takes.renaming == t.id) {
                var text by remember(t.id) { mutableStateOf(t.name) }
                Field(text, { text = it }, Modifier.weight(1f), label = "Its name", onSubmit = {
                    takes.rename(t, text)
                    takes.renaming = null
                })
                Action("Done", { takes.rename(t, text); takes.renaming = null })
            } else {
                Words(t.name, Modifier.weight(1f), medium = true, maxLines = 1)
                Label(TakeNames.length(t.durationMs))
            }
        }
        Words(listOfNotNull(
                SimpleDateFormat("d MMM yyyy, HH:mm").format(Date(t.startedAt)),
                if (t.camera != null) "camera" else "no camera",
                if (t.audio != null) "sound" else "no sound",
                "${t.events.count { it.kind == "GO" }} clicks",
                if (size > 0) TakeNames.size(size) else null,
                when {
                    rendering -> "rendering"
                    video != null -> "video: ${t.renderedCodec?.let(EncoderPick::describe) ?: video.extension}"
                    else -> "not rendered yet"
                },
            ).joinToString(" · "), quiet = true)
        TakeNames.told(t.events, t.durationMs).forEach { Words(it, quiet = true) }
        if (!t.finished) Words("The app closed while this take was recording: it renders up to the last moment it wrote down (every five seconds).", quiet = true)
        FlowRow(Modifier.flushStart()) {
            if (video != null) Action("Play", { takes.play(h, t) })
            Action(if (video != null) "Render again" else "Render", { takes.render(h, t) }, primary = video == null, enabled = takes.rendering == null && t.durationMs >= 1_000, reason = if (t.durationMs < 1_000) "Nothing of this take was kept" else "One take renders at a time")
            if (video != null) {
                Action(if (Platform.canShare) "Share" else "Save a copy…", { takes.saveCopy(h, t) })
            }
            Tip("The chapters for the video's description, from the slides' titles and sections and the chapters you marked") {
                Action("Copy chapters", { takes.copyChapters(h, t) })
            }
            if (Platform.os != DesktopOs.ANDROID) Action("Show in folder", { takes.showFolder(h, t) })
            Action("Rename", { takes.renaming = t.id })
            Action("Delete", { takes.confirmDelete = t }, opens = true)
        }
    }
}

/** The render running: the frame just made, how far, the time left, and Stop. */
@Composable
private fun RenderPanel(h: NeueHolders, task: RenderTask) {
    val pr = task.progress
    // The render as a part: its name in Medium, the frame just made beside how far it is — a figure, not a meter (§6.19).
    Column(Modifier.fillMaxWidth()) {
        Words("Rendering ${task.take.name}", medium = true)
        Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter), verticalAlignment = Alignment.CenterVertically) {
            // At most 240 wide, and under half the row on a phone, so the progress keeps its room at 360 dp. The frame is
            // content; until the first arrives its room says so in words, with no ground drawn for it.
            Box(Modifier.fillMaxWidth(0.45f).widthIn(max = 240.dp).aspectRatio(16f / 9f), contentAlignment = Alignment.Center) {
                val frame = pr?.preview
                if (frame != null) CameraPicture({ frame }, mirror = false) else Words("The first frame…", quiet = true)
            }
            Column(Modifier.weight(1f)) {
                val fraction = pr?.let { if (it.total > 0) it.done.toFloat() / it.total else null }
                Working(pr?.stage ?: "Getting the art and the camera ready", fraction?.let { "${(it * 100).toInt()} %" })
                if (pr != null && pr.total > 0 && pr.done > 30) {
                    val spent = System.currentTimeMillis() - task.startedAt
                    val left = spent * (pr.total - pr.done) / pr.done
                    Words("${pr.done} of ${pr.total} frames · about ${TakeNames.length(left)} left", quiet = true)
                }
            }
        }
        Action("Stop rendering", { h.present.takes.cancelRender() }, Modifier.flushStart())
    }
}

/**
 * Camera and microphone (1.1.13; Ways to present…, the Takes dialog, the start step): which of each, the camera's picture
 * live and the microphone's level, the count-in, the frame rate, and the camera shown while presenting. This
 * computer's own (`NeuePreferences.record`).
 */
@Composable
fun RecordSetupDialog(h: NeueHolders) {
    val takes = h.present.takes
    NuDialog(
        "Camera and microphone",
        { takes.settingUp = false },
        width = 560.dp,
        description = "For recording takes of a presentation. Your camera stands in each slide's camera zone, cropped to its shape.",
        footer = {
            Action("Done", {
                h.neue.update { it.copy(record = it.record.copy(chosen = true)) }
                takes.settingUp = false
            }, primary = true)
        },
    ) {
        RecordDevices(h, preview = true)
    }
}

/** The pickers, the preview and the meter: the setup dialog's and the start step's. */
@Composable
fun RecordDevices(h: NeueHolders, preview: Boolean) {
    val takes = h.present.takes
    val prefs = h.neue.prefs.record
    fun put(next: (RecordPrefs) -> RecordPrefs) = h.neue.update { it.copy(record = next(it.record)) }
    if (!Capture.canRecord) {
        Words(Capture.whyNot.orEmpty(), quiet = true)
        return
    }
    val cameras by produceState<List<String>?>(null) { value = Capture.cameras() }
    val mics by produceState<List<String>?>(null) { value = Capture.microphones() }
    // A form (§6.13): each device a part with its picker and words inside; then the count-in, the frame rate, the live camera.
    Form {
        Labelled("Camera") {
            when {
                cameras == null -> Words("Looking for cameras…", quiet = true)
                cameras.isNullOrEmpty() -> Words("No camera was found. A take still records the slides and your voice.", quiet = true)
                else -> {
                    val list = cameras.orEmpty()
                    val chosen = prefs.camera?.takeIf { it in list } ?: list.first()
                    Choice.menu(chosen, list, { it }, { v -> put { r -> r.copy(camera = v) } }, name = "Camera")
                }
            }
            if (preview && !cameras.isNullOrEmpty()) {
                DisposableEffect(prefs.camera) {
                    takes.wantCamera("setup", prefs.camera)
                    onDispose { takes.releaseCamera("setup") }
                }
                val mirror = h.present.open?.webcam?.mirror ?: true
                // The camera's picture is content; while it opens, its room says so in words. No frame, no ground under it.
                Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f)) {
                    val cam = takes.camera
                    if (cam != null) {
                        CameraPicture({ cam.picture.value }, mirror)
                        // Words over the picture stand on the ground held for them (§6.9).
                        cam.error.value?.let { Words(it, Modifier.align(Alignment.Center).holdOver().padding(8.dp)) }
                    } else {
                        Words(takes.cameraProblem ?: "Opening the camera…", Modifier.align(Alignment.Center).padding(16.dp), quiet = true)
                    }
                }
                if (Platform.os == DesktopOs.MAC) {
                    Words("The first time, macOS asks whether Neue Master Tool may use the camera and the microphone. Said no? System Settings › Privacy & Security › Camera, and Microphone.", quiet = true)
                }
                if (Platform.os == DesktopOs.ANDROID) {
                    Words("The first time, Android asks whether Neue Master Tool may use the camera, and the microphone as a take begins. Said no? Settings › Apps › Neue Master Tool › Permissions.", quiet = true)
                }
            }
        }
        Labelled("Microphone") {
            Toggle(!prefs.muted, { on -> put { r -> r.copy(muted = !on) } }, Modifier.flushStart(), name = "Microphone")
            if (!prefs.muted) {
                when {
                    mics == null -> Words("Looking for microphones…", quiet = true)
                    mics.isNullOrEmpty() -> Words("No microphone was found: takes record without sound.", quiet = true)
                    else -> {
                        val list = mics.orEmpty()
                        val chosen = prefs.microphone?.takeIf { it in list } ?: list.first()
                        Choice.menu(chosen, list, { it }, { v -> put { r -> r.copy(microphone = v) } }, name = "Microphone")
                        if (preview) MicLevel(prefs.microphone)
                    }
                }
            } else {
                Words("No sound: a take records the slides and your camera.", quiet = true)
            }
        }
        Labelled("Count-in") {
            Choice.row(prefs.countIn, listOf(0, 3, 5), { if (it == 0) "None" else "$it seconds" }, { v -> put { r -> r.copy(countdown = v) } }, Modifier.flushStart())
            Words("Before a take begins.", quiet = true)
        }
        Labelled("Frames a second") {
            Choice.row(prefs.renderFps, listOf(30, 60), { "$it" }, { v -> put { r -> r.copy(fps = v) } }, Modifier.flushStart())
            Words("Of the video. 30 is what most deck profiles need and renders twice as fast; 60 makes the cards glide smoother.", quiet = true)
        }
        Labelled("Your camera while presenting") {
            Toggle(prefs.liveCamera, { v -> put { r -> r.copy(liveCamera = v) } }, Modifier.flushStart(), name = "Your camera while presenting")
            Words("Shown in its zone, recording or not.", quiet = true)
        }
    }
}

/** Where takes stay, in the words of the device they are on. */
private fun here(): String = if (Platform.os == DesktopOs.ANDROID) "device" else "computer"

/** The microphone's level, live, so the person sees it hears them. */
@Composable
private fun MicLevel(name: String?) {
    var mic by remember { mutableStateOf<LiveMic?>(null) }
    LaunchedEffect(name) {
        mic?.let { m -> withContext(Dispatchers.IO) { m.close() } }
        mic = null
        // A moment, so a microphone let go of just now is free again.
        delay(150)
        mic = Capture.openMic(name)
    }
    DisposableEffect(Unit) { onDispose { mic?.close() } }
    val level = mic?.level?.value ?: 0f
    // The level is a figure that follows the voice (§6.19: a meter is a figure), its words quiet beside it.
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
        Label(if (mic == null) "Opening" else "${(level * 100).toInt()} %", Modifier.widthIn(min = 48.dp))
        Words(if (mic == null) "Opening the microphone" else "Speak: the figure follows your voice", quiet = true)
    }
}

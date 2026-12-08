package com.kaiharimoto.neue.seminar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.neue.ai.startTuning
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskScope
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.platform.SeminarSpeech
import com.kaiharimoto.neue.present.record.keyFor
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.zen.zenQuiet
import kotlinx.coroutines.delay

/**
 * The seminar's bar, on every page while one records (kai, 2026-12): `REC mm:ss`, Pause or Carry on, Mark and Stop — paper and
 * ink, a filled square for recording, an open one paused. It fades with the chrome in zen ([zenQuiet]).
 */
@Composable
fun SeminarBar(h: NeueHolders, modifier: Modifier = Modifier) {
    val s = h.seminars
    if (!s.recording) {
        s.listening?.let { ListeningBar(s, it, modifier) }
        return
    }
    val c = Mu.colors
    // The clock, read once a second while it records: nothing asks for frames otherwise.
    var shown by remember { mutableLongStateOf(s.elapsed) }
    LaunchedEffect(s.recorder) {
        // not ambient: a recording's clock, real content, while a seminar records; paused, the same value writes nothing
        while (true) {
            shown = s.elapsed
            delay(250)
        }
    }
    fun kbd(a: DeskAction) = keyFor(a, DeskScope.APP)
    Row(
        modifier.zenQuiet().background(c.paper).border(1.dp, c.ink).padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(12.dp).background(if (s.paused) c.paper else c.ink).border(2.dp, c.ink))
        Mono("REC ${Seminars.clock(shown)}", color = c.ink, size = 13.sp)
        val trouble = s.soundTrouble
        Micro(
            when {
                s.paused -> "Paused"
                trouble != null -> "Without your voice"
                else -> "Seminar"
            },
            color = if (trouble != null) c.ink else c.ink70,
        )
        Tip(if (s.paused) "Carry on recording" else "Pause: nothing is recorded until you carry on") {
            MuButton(if (s.paused) "Carry on" else "Pause", { if (s.paused) s.resume() else s.pause() }, size = BtnSize.SM, variant = BtnVariant.GHOST)
        }
        Tip("Mark this moment: it matters", kbd = kbd(DeskAction.SEMINAR_MARK)) {
            MuButton("Mark", { s.mark() }, size = BtnSize.SM, variant = BtnVariant.GHOST, enabled = !s.paused, reason = "Paused: nothing is stamped until you carry on")
        }
        Tip("Stop and keep the seminar", kbd = kbd(DeskAction.SEMINAR_RECORD)) {
            MuButton("Stop", { s.stop() }, size = BtnSize.SM, variant = BtnVariant.SECONDARY)
        }
    }
}

/** A seminar being written out: how far, and Stop (what it read is kept; it goes on from there next time). */
@Composable
private fun ListeningBar(s: Seminars, l: Seminars.Listening, modifier: Modifier) {
    val c = Mu.colors
    Row(
        modifier.zenQuiet().background(c.paper).border(1.dp, c.ink).padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Micro("Writing the seminar out", color = c.ink70)
        Mono("${Seminars.clock(l.doneMs)} of ${Seminars.clock(l.totalMs)}", color = c.ink, size = 13.sp)
        Tip("Stop: what is written out is kept, and it goes on from there next time") {
            MuButton("Stop", { s.stopTranscribing() }, size = BtnSize.SM, variant = BtnVariant.GHOST)
        }
    }
}

/** Before recording: what it keeps, where, and that the microphone is the seminar's while it records. */
@Composable
fun SeminarStartDialog(h: NeueHolders) {
    if (!h.seminarRecording && h.seminars.asking) {
        val s = h.seminars
        val deck = h.builder.deckName
        MuDialog(
            title = "Record a seminar",
            onDismiss = { s.asking = false },
            description = "Teach Ai this deck the way you would teach a friend: talk through your card choices in the builder, " +
                "then play test hands on the Duel page. Everything you do and say is stamped on one clock.",
            footer = {
                MuButton("Not now", { s.asking = false }, size = BtnSize.MD, variant = BtnVariant.GHOST)
                val saved = h.builder.deckId != null
                MuButton(
                    "Start recording", { s.start() }, size = BtnSize.MD, variant = BtnVariant.PRIMARY,
                    enabled = saved, reason = if (saved) null else "Save the deck first: a seminar belongs to a saved deck",
                )
            },
        ) {
            MuText("The deck: $deck")
            MuText(
                "What you do is written as text: the pages you open, every card added or taken out, the cards you open and " +
                    "select, your groups, and on the Duel page each deal, your opening hand, your moves and notes — in the duel " +
                    "log's own words, so nothing hidden is named.",
            )
            MuText(
                "Your voice is recorded on this computer and turned into text with the speech model here. The text travels with " +
                    "your decks; the sound stays on this computer, and you can delete it.",
            )
            MuText("While it records, the microphone is the seminar's: Ai's voice and the duel's push-to-talk wait until it stops.")
            MuText("Pause, Mark and Stop are on the bar at the top of the window.")
        }
    }
}

/**
 * The seminars kept (slice 4): each with its length, what was said and done, and whether it is written out; Read opens the
 * timeline, Write out runs Whisper on this computer, and each can lose its sound or go altogether. The desk's list.
 */
@Composable
fun SeminarsDialog(h: NeueHolders) {
    val s = h.seminars
    if (!s.listOpen) return
    LaunchedEffect(Unit) { s.refresh() }
    val reading = s.reading
    if (reading != null) {
        SeminarReader(h, reading)
        return
    }
    val c = Mu.colors
    MuDialog(
        title = "Seminars",
        onDismiss = { s.listOpen = false },
        width = 720.dp,
        description = "What you did and said, recorded for ${h.neue.prefs.ai.name} to learn from. The text travels with your decks; " +
            "the sound stays on this computer.",
        footer = {
            if (s.canRecord && !s.recording) MuButton("Record a seminar", { s.listOpen = false; s.asking = true }, size = BtnSize.MD, variant = BtnVariant.PRIMARY)
            MuButton("Close", { s.listOpen = false }, size = BtnSize.MD, variant = BtnVariant.GHOST)
        },
    ) {
        if (s.entries.isEmpty()) MuText("None yet. Record one from here, the palette, or ${h.neue.prefs.ai.name}'s panel.", color = c.ink70)
        s.entries.forEach { e -> SeminarRow(h, e) }
    }
}

@Composable
private fun SeminarRow(h: NeueHolders, e: Seminars.Entry) {
    val s = h.seminars
    val c = Mu.colors
    val sem = e.seminar
    var confirming by remember(sem.id) { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().border(1.dp, c.ink12).padding(10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            MuText(sem.title.ifBlank { sem.deckName.ifBlank { "A seminar" } }, color = c.ink)
            Mono(Seminars.clock(sem.durationMs), color = c.ink70, size = 12.sp)
            Micro(Seminars.day(sem.startedAt), color = c.ink70)
        }
        val l = s.listening?.takeIf { it.id == sem.id }
        Micro(
            when {
                l != null -> "Writing out · ${Seminars.clock(l.doneMs)} of ${Seminars.clock(l.totalMs)}"
                else -> Seminars.state(sem, e.soundBytes > 0)
            },
            color = c.ink70,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MuButton("Read", { s.reading = sem }, size = BtnSize.SM, variant = BtnVariant.SECONDARY)
            val done = sem.transcription.state == Transcription.DONE
            val partial = sem.transcription.state == Transcription.PARTIAL
            if (l != null) {
                MuButton("Stop", { s.stopTranscribing() }, size = BtnSize.SM, variant = BtnVariant.GHOST)
            } else if (e.soundBytes > 0 && SeminarSpeech.canTranscribe) {
                val busy = s.listening != null || s.recorder?.id == sem.id || "${sem.deck}/${sem.id}" in s.converting
                Tip(if (done) "Write it out again from the start, with the model and language set now" else "Write out what you said, on this computer") {
                    MuButton(
                        if (done) "Write out again" else if (partial) "Go on writing out" else "Write out",
                        { s.transcribe(sem.deck, sem.id, again = done) },
                        size = BtnSize.SM, variant = BtnVariant.GHOST, enabled = !busy,
                        reason = if (busy) "Its sound is being prepared, another seminar is being written out, or this one is still recording" else null,
                    )
                }
            }
            if (e.soundBytes > 0) {
                Tip("Delete the sound from this computer; the text is kept") {
                    MuButton("Delete sound", { s.delete(sem, soundOnly = true) }, size = BtnSize.SM, variant = BtnVariant.GHOST, enabled = l == null)
                }
            }
            if (confirming) {
                MuButton("Delete it for good", { s.delete(sem, soundOnly = false); confirming = false }, size = BtnSize.SM, variant = BtnVariant.SECONDARY)
                MuButton("Keep it", { confirming = false }, size = BtnSize.SM, variant = BtnVariant.GHOST)
            } else {
                MuButton("Delete", { confirming = true }, size = BtnSize.SM, variant = BtnVariant.GHOST, enabled = l == null && s.recorder?.id != sem.id)
            }
        }
    }
}

/** One seminar's timeline, as Ai reads it: what was said and done, in time order; its duels open as replays. */
@Composable
private fun SeminarReader(h: NeueHolders, sem: Seminar) {
    val s = h.seminars
    val c = Mu.colors
    val lines = remember(sem) { SeminarTimeline.lines(sem) }
    val duels = s.entries.firstOrNull { it.seminar.id == sem.id }?.duels.orEmpty()
    MuDialog(
        title = sem.title.ifBlank { sem.deckName.ifBlank { "A seminar" } },
        onDismiss = { s.reading = null },
        width = 760.dp,
        description = "${Seminars.clock(sem.durationMs)} · ${Seminars.day(sem.startedAt)} · ${Seminars.state(sem, true)}",
        scrolls = false,
        footer = {
            MuButton("Back", { s.reading = null }, size = BtnSize.MD, variant = BtnVariant.GHOST)
            // Learn from a seminar (kai, 2026-12): Fine Tuning on the seminar's own deck, which must be the one open.
            val ai = h.ai
            if (h.neue.prefs.ai.enabled) {
                val open = h.builder.deckId == sem.deck
                MuButton(
                    "Teach ${ai.name} from it",
                    { s.listOpen = false; s.reading = null; ai.setOpen(true); ai.startTuning(AiSession.MODE_SEMINAR, TuneIntensity.of(h.neue.prefs.ai.tuneIntensity), seminar = sem) },
                    size = BtnSize.MD, variant = BtnVariant.PRIMARY, enabled = open && ai.configured && sem.speech.isNotEmpty(),
                    reason = when {
                        !open -> "Open “${sem.deckName.ifBlank { "its deck" }}” in the builder first"
                        !ai.configured -> "Set up ${ai.name} first"
                        else -> "Write it out first: there is nothing said in it yet"
                    },
                )
            }
        },
    ) {
        if (duels.isNotEmpty()) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Micro("Its duels", color = c.ink70)
                duels.forEachIndexed { i, d ->
                    Tip("Open it on the Duel page as a replay; Keep puts it in the library") {
                        MuButton("Duel ${i + 1}", { s.openDuel(sem, d) }, size = BtnSize.SM, variant = BtnVariant.GHOST)
                    }
                }
            }
        }
        LazyColumn(Modifier.fillMaxWidth().heightIn(max = 520.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            items(lines.size) { i -> MuText(lines[i].text, color = c.ink) }
        }
    }
}

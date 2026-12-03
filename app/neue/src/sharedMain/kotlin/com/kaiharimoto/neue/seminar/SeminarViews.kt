package com.kaiharimoto.neue.seminar

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
                MuButton("Start recording", { s.start() }, size = BtnSize.MD, variant = BtnVariant.PRIMARY)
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

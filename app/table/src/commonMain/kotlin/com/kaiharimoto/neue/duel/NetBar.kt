package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.holdsKey
import com.kaiharimoto.neue.lounge.LoungeTableNet
import kotlinx.coroutines.delay

/**
 * A networked table's own row (1.0.77) — on a phone under the bar, elsewhere over the table's top edge while something waits (1.0.78): who it is with, and what the table waits on —
 * a Respond / Pass for this player when the other's move opened a window on them, a "waiting for them"
 * with Go on anyway when this player's did, a take-back to allow or refuse. Never a dialog: the table
 * stays live, and talk (chat, pings, Thinking) never waits. Neue's Duel page and the Lounge's browser table both show it:
 * a friend in a browser is asked as anyone is.
 */
@Composable
fun NetBar(h: TableHost, duels: Duels, overlay: Boolean = false) {
    val prefs = h.duelPrefs
    val waiting = duels.waitingFor
    val me = duels.mySeat
    // In a Lounge room the table is named for the room, and whoever asks is the other seat's player.
    val room = duels.network as? LoungeTableNet
    val peer = room?.let { duels.shown?.state?.seats?.getOrNull(1 - me)?.name } ?: duels.peer ?: "The other player"
    // Auto-pass, when this player asked for it: the window answers itself after so many seconds.
    LaunchedEffect(waiting, duels.network.window, prefs.autoPass) {
        if (waiting == me && prefs.autoPass > 0) {
            delay(prefs.autoPass * 1000L)
            // An answer of their own on its way over a slow line is the answer.
            // not ambient: only while an answer the player gave is on its way, and it draws nothing
            while (duels.network.asking) delay(250)
            if (duels.waitingFor == me) duels.answerWindow(respond = false)
        }
    }
    // Over the table (1.0.78), the row stands only while something waits; who it is with is in the bar.
    val waits = (duels.takeBackAsked != null && duels.takeBackAsked != me) || waiting != null || duels.network.absent != null
    val leaving = duels.network.leaving
    if (leaving != null) {
        // Asked of this player themselves, so before what the other waits on: the words on lines of their own, for a phone,
        // and the answer that keeps the duel last.
        Column(Modifier.fillMaxWidth().then(if (overlay) Modifier.holdOver() else Modifier).padding(start = 12.dp, end = 4.dp, top = 8.dp)) {
            Words(leaving, medium = true)
            Row(Modifier.flushStart()) {
                Action("Leave the duel", { duels.network.answerLeaving(true) })
                Action("Stay", { duels.network.answerLeaving(false) }, primary = true)
            }
        }
        return
    }
    if (overlay && !waits) return
    // Over the table on the ground held for it, with no edge (NEUE-UI §6.9); what waits on this player is in Medium, the
    // answer to give last.
    val asked = duels.takeBackAsked != null && duels.takeBackAsked != me
    LineOrTwo(
        Modifier.fillMaxWidth().heightIn(min = 40.dp).then(if (overlay) Modifier.holdOver() else Modifier).padding(start = 12.dp, end = 4.dp),
        gap = 10.dp,
        label = { if (duels.network.linked) Label("Online", quiet = waiting != me) },
        rest = { Words(duels.netStatus ?: "", maxLines = 1) },
        said = {
            duels.netCode?.takeIf { duels.role == Duels.NetRole.HOST && duels.peer == null }?.let { Words(it, Modifier.holdsKey(it), medium = true) }
            when {
                asked -> Words("$peer asks to take back their last move", medium = true)
                waiting == me -> Words("$peer waits: respond, or pass", medium = true)
                // Nobody responds who is not there.
                duels.network.absent != null -> Words(duels.network.absent.orEmpty())
                waiting != null -> Words("Waiting for $peer to respond")
            }
        },
    ) {
        when {
            asked -> {
                Action("No", { duels.answerTakeBack(false) })
                Action("Allow", { duels.answerTakeBack(true) }, primary = true)
            }
            waiting == me -> {
                Action("Respond", { duels.answerWindow(respond = true) })
                Action("Pass", { duels.answerWindow(respond = false) })
            }
            waiting != null -> Action("Go on anyway", { duels.forceNext = true; duels.problem = "Your next move goes ahead" })
        }
        if (!overlay && duels.network.canLeave) Action("Leave", { duels.leave() })
    }
}

/**
 * [label], [rest], [said] and [answers] across one line, [gap] apart, [rest] in what the others leave. Where they leave none,
 * the answers have a line of their own under what is asked, and [rest] is not said: on a phone the last of them had no width,
 * so nobody could answer (B960).
 */
@Composable
private fun LineOrTwo(
    modifier: Modifier,
    gap: Dp,
    label: @Composable () -> Unit,
    rest: @Composable () -> Unit,
    said: @Composable () -> Unit,
    answers: @Composable () -> Unit,
) {
    val parts = listOf(label, rest, said, answers).map<_, @Composable () -> Unit> { part ->
        { Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) { part() } }
    }
    Layout(contents = parts, modifier = modifier) { (first, second, third, last), room ->
        val apart = gap.roundToPx()
        val free = Constraints(maxWidth = room.maxWidth)
        val name = first.first().measure(free)
        val keys = last.first().measure(free)
        val asks = third.first().maxIntrinsicWidth(Constraints.Infinity)
        fun taken(width: Int) = if (width > 0) width + apart else 0
        val left = room.maxWidth - taken(name.width) - taken(asks) - taken(keys.width)
        val whole = left >= 0
        val words = third.first().measure(Constraints(maxWidth = if (whole) asks else (room.maxWidth - taken(name.width)).coerceAtLeast(0)))
        val what = second.first().measure(Constraints(maxWidth = left.coerceAtLeast(0)))
        val line = maxOf(name.height, words.height, if (whole) maxOf(what.height, keys.height) else 0)
        val tall = maxOf(room.minHeight, if (whole) line else line + keys.height)
        layout(room.maxWidth, tall) {
            val top = (tall - if (whole) line else line + keys.height) / 2
            fun put(it: Placeable, x: Int, y: Int = top, among: Int = line) = it.place(x, y + Alignment.CenterVertically.align(it.height, among))
            put(name, 0)
            if (whole) {
                put(what, taken(name.width))
                put(words, room.maxWidth - taken(keys.width) - words.width)
                put(keys, room.maxWidth - keys.width)
            } else {
                put(words, taken(name.width))
                put(keys, room.maxWidth - keys.width, top + line, keys.height)
            }
        }
    }
}

package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

internal enum class MatchPanel { OPTIONS, TIMER, HISTORY, NEXT_GAME, NEW_MATCH, MY_LIFE, THEIR_LIFE }

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MatchBoard(match: MatchState, go: (CompanionPage) -> Unit, close: () -> Unit) {
    var panel by remember { mutableStateOf<MatchPanel?>(null) }
    val show: (MatchPanel) -> Unit = { panel = it }
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        val split = maxWidth >= 736.dp
        val inset = if (maxWidth < 600.dp) NuGrid.phoneMargin else NuGrid.margin
        val measure = if (split) NuGrid.span(8) else NuGrid.span(5)
        Column(Modifier.widthIn(max = measure + inset * 2).fillMaxSize().padding(horizontal = inset)) {
            Row(Modifier.fillMaxWidth().heightIn(min = NuGrid.bar), verticalAlignment = Alignment.CenterVertically) {
                Glyph("×", close, "Close Duel companion", Modifier.flushStart())
                Words("Duel companion", Modifier.weight(1f), medium = true, maxLines = 1)
                Action("Standby", { go(CompanionPage.STANDBY) }, caption = "Hide controls until tapped")
                Action("More", { show(MatchPanel.OPTIONS) }, opens = true)
            }
            match.problem?.let { Words(it, quiet = true) }
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                val gap = if (maxHeight >= 520.dp) NuGrid.line * 2 else NuGrid.line
                val area = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = maxHeight)
                    .padding(vertical = NuGrid.line)
                if (split) {
                    Row(
                        area, horizontalArrangement = Arrangement.spacedBy(NuGrid.pane),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(3f), verticalArrangement = Arrangement.spacedBy(gap)) {
                            RoundClock(match) { show(MatchPanel.TIMER) }
                            RecentChanges(match) { show(MatchPanel.HISTORY) }
                        }
                        LifePoints(match, Modifier.weight(4f), show)
                    }
                } else {
                    Column(area, verticalArrangement = Arrangement.spacedBy(gap, Alignment.CenterVertically)) {
                        RoundClock(match) { show(MatchPanel.TIMER) }
                        LifePoints(match, Modifier.fillMaxWidth(), show)
                        RecentChanges(match) { show(MatchPanel.HISTORY) }
                    }
                }
            }
            FlowRow(
                Modifier.fillMaxWidth().heightIn(min = NuGrid.bar),
                horizontalArrangement = Arrangement.SpaceBetween,
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                Action("Cards", { go(CompanionPage.CARDS) }, Modifier.flushStart(), goes = true)
                Action("Notes", { go(CompanionPage.NOTES) }, goes = true)
                Action("Next game", { show(MatchPanel.NEXT_GAME) }, opens = true)
            }
        }
    }
    panel?.let { MatchDialog(it, match) { next -> panel = next } }
}

/** Only this slot reads the changing second. A delayed frame never costs the player any time. */
@Composable
private fun RoundClock(match: MatchState, configure: () -> Unit) {
    val timer = match.session.timer
    val visible = Platform.os != DesktopOs.ANDROID || LocalWindowInfo.current.isWindowFocused
    val seconds by key(timer, visible) {
        produceState(timer.secondsAt(RoundInstant.now())) {
            // not ambient: the player's running match clock, stopped on pause, background or leaving the table.
            while (timer.running && visible && isActive) {
                val now = RoundInstant.now()
                value = timer.secondsAt(now)
                delay(1000L - timer.elapsedAt(now) % 1000L)
            }
        }
    }
    val operation = when {
        timer.running -> "Pause"
        timer.bankedMs > 0L -> "Resume"
        else -> "Start"
    }
    val time = roundTime(seconds)
    Column(Modifier.fillMaxWidth()) {
        val extra = if (timer.extension > 0) " · +${timer.extension} min" else ""
        Label((if (seconds < 0) "Over time" else "Round timer") + extra)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.weight(1f).heightIn(min = NuGrid.bar)
                    .cursorPointer(caption = "$operation timer", label = "$operation timer, $time")
                    .muClickable(role = Role.Button) { match.edit { it.copy(timer = it.timer.toggle(RoundInstant.now())) } },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Title(time)
                Words(operation, medium = true)
            }
            Action("+1 min", {
                match.edit { it.copy(timer = it.timer.copy(extension = it.timer.extension + 1)) }
            }, caption = "Extend this round by one minute")
            Action("Time", configure, opens = true, caption = "Set or reset the round timer")
        }
    }
}

@Composable
private fun LifePoints(match: MatchState, modifier: Modifier, show: (MatchPanel) -> Unit) {
    val totals = match.session.totals
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for (who in Player.entries) {
            val lp = totals[who]
            fun change(how: LifeChange, amount: Int) {
                match.edit { it.change(who, how, amount, RoundInstant.now()) }
            }
            Column(Modifier.weight(1f)) {
                Column(
                    Modifier.fillMaxWidth().heightIn(min = NuGrid.line * 3)
                        .cursorPointer(caption = "Change life points", label = "${who.label}, $lp life points")
                        .muClickable(role = Role.Button) {
                            show(if (who == Player.ME) MatchPanel.MY_LIFE else MatchPanel.THEIR_LIFE)
                        },
                ) {
                    Label(who.label)
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Title(lp.toString())
                        if (lp < 100000) Words("Change…", Modifier.weight(1f), quiet = true, maxLines = 1, align = TextAlign.End)
                    }
                }
                Row(Modifier.fillMaxWidth()) {
                    QuickChange("−500", who, Modifier.weight(1f)) { change(LifeChange.SUBTRACT, 500) }
                    QuickChange("−1000", who, Modifier.weight(1f)) { change(LifeChange.SUBTRACT, 1000) }
                }
                Row(Modifier.fillMaxWidth()) {
                    QuickChange("+500", who, Modifier.weight(1f)) { change(LifeChange.ADD, 500) }
                    QuickChange("Half", who, Modifier.weight(1f)) { change(LifeChange.HALF, 0) }
                }
            }
        }
    }
}

@Composable
private fun QuickChange(label: String, who: Player, modifier: Modifier, change: () -> Unit) {
    val action = "${who.label} · $label LP"
    Row(
        modifier.heightIn(min = NuGrid.bar).cursorPointer(caption = action, label = action)
            .muClickable(role = Role.Button, onClick = change),
        verticalAlignment = Alignment.CenterVertically,
    ) { Words(label) }
}

@Composable
private fun RecentChanges(match: MatchState, history: () -> Unit) {
    val session = match.session
    val changed = session.history.isNotEmpty()
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Label("Game ${session.totals.game}", Modifier.weight(1f))
            Action("History", history, opens = true, enabled = changed, reason = "No changes yet")
            Action("Undo", { match.edit { it.undo() } }, enabled = changed, reason = "No changes yet")
        }
        Column(Modifier.fillMaxWidth().heightIn(min = NuGrid.line * 2)) {
            if (!changed) Words("Tap a total to change life points.", quiet = true)
            for (i in session.history.lastIndex downTo maxOf(session.history.size - 2, 0)) {
                HistoryLine(session, i)
            }
        }
    }
}

@Composable
internal fun HistoryLine(session: CompanionSession, i: Int) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = NuGrid.line), horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(roundTime(session.history[i].seconds), quiet = true)
        Words(session.description(i), Modifier.weight(1f), quiet = i != session.history.lastIndex)
    }
}

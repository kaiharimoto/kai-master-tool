package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid

@Composable
internal fun MatchDialog(panel: MatchPanel, match: MatchState, show: (MatchPanel?) -> Unit) {
    val session = match.session
    val close = { show(null) }
    when (panel) {
        MatchPanel.OPTIONS -> MatchOptions(match, close, show)
        MatchPanel.TIMER -> SetTime(match, close)
        MatchPanel.MY_LIFE -> LifePad(match, Player.ME, close)
        MatchPanel.THEIR_LIFE -> LifePad(match, Player.OTHER, close)
        MatchPanel.HISTORY -> NuDialog(
            "Life point history", close,
            footer = {
                Action("Undo", { match.edit { it.undo() } }, enabled = session.history.isNotEmpty(), reason = "No changes yet")
                Action("Done", close)
            },
        ) {
            for (i in session.history.indices.reversed()) HistoryLine(session, i)
            Words("Game 1 · Both at 8000", quiet = true)
        }
        MatchPanel.NEXT_GAME -> NuDialog(
            "Next game?", close,
            description = "Both players return to 8000 LP. The timer, notes and history stay in place.",
            footer = {
                Action("Cancel", close)
                Action("Next game", {
                    match.edit { it.nextGame(RoundInstant.now()) }
                    close()
                }, primary = true)
            },
        ) {}
        MatchPanel.NEW_MATCH -> NuDialog(
            "Start a new match?", close,
            description = "Reset the timer to ${session.timer.minutes} minutes, restore both players to 8000 LP and clear the history. Your notes stay on this device.",
            footer = {
                Action("Cancel", close)
                Action("New match", {
                    match.edit { it.newMatch() }
                    close()
                }, primary = true)
            },
        ) {}
    }
}

@Composable
private fun MatchOptions(match: MatchState, close: () -> Unit, show: (MatchPanel) -> Unit) {
    val look = match.session.look
    val pinnable = remember { canPinCompanion() }
    var status by remember { mutableStateOf<String?>(null) }
    NuDialog("Duel companion", close, footer = { Action("Done", close) }) {
        Label("Appearance for this screen")
        Choice.row(
            look,
            listOf(null, NeuePreferences.LOOK_LIGHT, NeuePreferences.LOOK_DARK, NeuePreferences.LOOK_MATERIAL),
            { word ->
                when (word) {
                    NeuePreferences.LOOK_MATERIAL -> "Material"
                    NeuePreferences.LOOK_DARK -> "Dark"
                    NeuePreferences.LOOK_LIGHT -> "Light"
                    else -> "App"
                }
            },
            { word -> match.edit { it.copy(look = word) } }, Modifier.flushStart(),
        )
        Label("Match", Modifier.padding(top = 24.dp))
        Action("Set timer", { show(MatchPanel.TIMER) }, Modifier.flushStart(), opens = true)
        Action("New match", { show(MatchPanel.NEW_MATCH) }, Modifier.flushStart(), opens = true)
        if (pinnable) {
            Label("Home screen", Modifier.padding(top = 24.dp))
            Action("Add shortcut", {
                status = if (pinCompanion()) "Confirm the shortcut when your launcher asks."
                else "Your launcher could not add the shortcut."
            }, Modifier.flushStart(), opens = true)
            status?.let { Words(it, quiet = true) }
        }
    }
}

@Composable
private fun SetTime(match: MatchState, close: () -> Unit) {
    val timer = match.session.timer
    var field by remember { mutableStateOf(timer.minutes.toString()) }
    val minutes = field.toIntOrNull()?.takeIf { it in 1..999 }
    val submit = {
        if (minutes != null) {
            match.edit { it.copy(timer = RoundTimer(minutes)) }
            close()
        }
    }
    NuDialog(
        "Round timer", close,
        footer = {
            Action("Cancel", close)
            Action(if (timer.fresh) "Save" else "Reset timer", submit, primary = true, enabled = minutes != null, reason = "Enter 1 to 999 minutes")
        },
    ) {
        Field(
            field, { if (it.length <= 3 && it.all { c -> c in '0'..'9' }) field = it },
            Modifier.fillMaxWidth(), label = "Minutes", keyboardType = KeyboardType.Number,
        )
        Choice.row(minutes ?: 0, listOf(40, 45, 50, 60), { it.toString() }, { field = it.toString() }, Modifier.fillMaxWidth(), fill = true)
        if (minutes == null) Words("Enter 1 to 999 minutes.")
        if (timer.extension > 0) {
            Action("Remove 1 added minute", {
                match.edit { it.copy(timer = it.timer.copy(extension = (it.timer.extension - 1).coerceAtLeast(0))) }
                close()
            }, Modifier.flushStart(), caption = "Keep elapsed time and reduce the extension by one minute")
        }
        if (!timer.fresh) Words("Reset stops the timer and clears elapsed time and added minutes.", quiet = true)
        Words("New matches use this duration. The timer keeps counting below zero.", quiet = true)
    }
}

@Composable
private fun LifePad(match: MatchState, player: Player, close: () -> Unit) {
    val before = match.session.totals[player]
    var operation by remember { mutableStateOf(LifeChange.SUBTRACT) }
    var digits by remember { mutableStateOf("") }
    val amount = digits.toIntOrNull()
    val after = amount?.let { operation.result(before, it) }
    val changed = after != null && after != before
    val save = {
        if (amount != null && changed) {
            match.edit { it.change(player, operation, amount, RoundInstant.now()) }
            close()
        }
    }
    NuDialog(
        "${player.label} · Life points", close, width = NuGrid.span(3),
        footer = {
            Action("Cancel", close)
            Action("Apply", save, primary = true, enabled = changed, reason = "Enter a change to life points")
        },
    ) {
        Title(if (after == null) "$before LP" else "$before → $after LP", maxLines = 2)
        Choice.row(
            operation, listOf(LifeChange.SUBTRACT, LifeChange.ADD, LifeChange.SET), { it.label },
            { operation = it }, Modifier.fillMaxWidth(), fill = true,
        )
        Field(
            digits, { if (it.length <= 10 && it.all { c -> c in '0'..'9' }) digits = it },
            Modifier.fillMaxWidth(), placeholder = "Amount", keyboardType = KeyboardType.Number, onSubmit = save,
        )
        if (digits.isNotEmpty() && amount == null) Words("Amount too large.")
        for (keys in listOf(listOf("1", "2", "3"), listOf("4", "5", "6"), listOf("7", "8", "9"), listOf("Delete", "0", "00"))) {
            Row(Modifier.fillMaxWidth()) {
                for (key in keys) Action(
                    key, {
                        if (key == "Delete") digits = digits.dropLast(1)
                        else if (digits.length + key.length <= 10) digits += key
                    }, Modifier.weight(1f).heightIn(min = NuGrid.bar),
                )
            }
        }
    }
}

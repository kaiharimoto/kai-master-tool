package com.kaiharimoto.neue.ai.lab

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.MuSwitch
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/**
 * Settings › The harness lab (`docs/harness/LAB.md`): what the lab is doing, its budget — kai's alone, changed here and nowhere
 * else (never by Ai, never by Claude at the desk) — and the trials whose books wait for kai's pick. The desk's alone.
 */
@Composable
fun LabSection(labs: Labs, prefs: LabPrefs, row: @Composable (label: String, help: String, onToggle: (() -> Unit)?, control: @Composable () -> Unit) -> Unit) {
    val c = Mu.colors
    var picking by remember { mutableStateOf<String?>(null) }

    row(
        "The harness lab",
        "Trials of how Ai works: the same task done two ways on copies of a deck's guide, read side by side. Claude starts them " +
            "through Claude at your desk; Ai never starts, reads or grades one. Your deck's own guide, book and notes are never written.",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Small(labs.running?.let { "Running ${it.first}, run ${it.second}" } ?: "Nothing running", color = c.ink)
            if (labs.said.isNotBlank()) Small(labs.said, color = c.ink70)
            if (labs.busyRunning) MuButton("Stop", { labs.stop() }, variant = BtnVariant.SUBTLE, size = BtnSize.SM)
        }
    }

    var runM by remember(prefs.runTokens) { mutableStateOf((prefs.runTokens / 1_000_000).toString()) }
    var runD by remember(prefs.runCents) { mutableStateOf(dollars(prefs.runCents)) }
    var dayM by remember(prefs.dayTokens) { mutableStateOf((prefs.dayTokens / 1_000_000).toString()) }
    var dayD by remember(prefs.dayCents) { mutableStateOf(dollars(prefs.dayCents)) }
    var allD by remember(prefs.totalCents) { mutableStateOf(dollars(prefs.totalCents)) }
    val keep = {
        labs.setBudget(
            LabPrefs(
                runTokens = (runM.toLongOrNull() ?: (prefs.runTokens / 1_000_000)) * 1_000_000,
                runCents = cents(runD) ?: prefs.runCents,
                dayTokens = (dayM.toLongOrNull() ?: (prefs.dayTokens / 1_000_000)) * 1_000_000,
                dayCents = cents(dayD) ?: prefs.dayCents,
                allowed = prefs.allowed,
                totalCents = cents(allD) ?: prefs.totalCents,
            ),
        )
    }
    // kai's yes: no trial runs on this computer until it is on (the orchestrator, 2026-12-08). Claude at the desk cannot set it.
    row(
        "Allow trials",
        "Lets the lab run trials on this computer, within the budget below. Off, nothing runs, whoever asks.",
        { labs.setBudget(prefs.copy(allowed = !prefs.allowed)) },
    ) {
        MuSwitch(prefs.allowed, { on -> labs.setBudget(prefs.copy(allowed = on)) })
    }
    row(
        "Its budget",
        "The most one run, one day and all the trials together may spend: millions of tokens of every kind (cached ones count), " +
            "and dollars at list price where the app knows the model's. A run is stopped at its budget; a day's and the total are " +
            "checked before each run, a whole run at a time.",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Small("A run", color = c.ink70)
                MuInput(runM, { runM = it.filter(Char::isDigit).take(4) }, Modifier.widthIn(min = 40.dp, max = 64.dp), mono = true, dense = true, onSubmit = keep, onFocusChange = { if (!it) keep() })
                Small("M tokens, dollars", color = c.ink70)
                MuInput(runD, { runD = it.filter { ch -> ch.isDigit() || ch == '.' }.take(7) }, Modifier.widthIn(min = 48.dp, max = 72.dp), mono = true, dense = true, onSubmit = keep, onFocusChange = { if (!it) keep() })
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Small("A day", color = c.ink70)
                MuInput(dayM, { dayM = it.filter(Char::isDigit).take(5) }, Modifier.widthIn(min = 40.dp, max = 64.dp), mono = true, dense = true, onSubmit = keep, onFocusChange = { if (!it) keep() })
                Small("M tokens, dollars", color = c.ink70)
                MuInput(dayD, { dayD = it.filter { ch -> ch.isDigit() || ch == '.' }.take(7) }, Modifier.widthIn(min = 48.dp, max = 72.dp), mono = true, dense = true, onSubmit = keep, onFocusChange = { if (!it) keep() })
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Small("In all, dollars", color = c.ink70)
                MuInput(allD, { allD = it.filter { ch -> ch.isDigit() || ch == '.' }.take(7) }, Modifier.widthIn(min = 48.dp, max = 72.dp), mono = true, dense = true, onSubmit = keep, onFocusChange = { if (!it) keep() })
            }
            val d = labs.day()
            Small("Spent today: ${d.tokens / 1_000_000.0} M tokens, " + dollars(d.cents.toInt()) + " dollars", color = c.ink70)
            Small("Spent in all: " + dollars(d.allCents.toInt()) + " of " + dollars(prefs.totalCents) + " dollars", color = c.ink70)
        }
    }

    labs.trials().forEach { t ->
        val open = labs.toPick(t.id).size
        if (open > 0) {
            row("Trial ${t.id}", "${t.arms.joinToString(" and ")}: $open pairs of books for you to compare. ${t.why}".trim(), null) {
                MuButton("Compare", { picking = t.id }, size = BtnSize.SM, arrow = true)
            }
        }
    }

    picking?.let { id -> LabPickDialog(labs, id) { picking = null } }
}

private fun dollars(cents: Int): String = "${cents / 100}.${(cents % 100).toString().padStart(2, '0')}"

private fun cents(text: String): Int? = text.toDoubleOrNull()?.let { kotlin.math.round(it * 100).toInt() }

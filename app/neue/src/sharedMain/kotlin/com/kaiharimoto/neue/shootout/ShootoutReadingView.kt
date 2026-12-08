package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.shootout.bench.Bench
import com.kaiharimoto.mastertool.core.shootout.bench.WriteUpEntry
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.readProblem
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuGrid

/*
 * Ai reads the deck first, and the results go into the guide (Phase S, S4.3; `docs/phases/S.md` §6 1, §6 4).
 */

/**
 * Ai's reading of the deck, on the setup (S4.3): asked for once, then every line the person's — each role's lean stepped
 * down or up or turned off, each pair turned off — and put away whole. Where the ratings start, and only that.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AiReadingBlock(h: NeueHolders) {
    val s = h.shootout
    val r = s.deckReading
    val bench = s.bench ?: return
    val p = r.priors
    if (!h.ai.enabled && p == null) return
    val ai = h.ai.name
    Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Label("$ai's reading of the deck")
        if (p == null || p.isEmpty) {
            Words(
                "Before the first hand, $ai can read the cards and say which of the deck's ${if (bench.roleNames == listOf(Bench.ALL_CARDS)) "cards' roles" else "groups"} likely help a hand, and which cards likely work together. " +
                    "It only sets where the ratings start: your answers move them from there.",
            )
            ReadButton(h, "Ask $ai to read the deck")
        } else {
            if (p.summary.isNotBlank()) Words(p.summary)
            if (bench.aiRoles) {
                val counts = p.roles.groupBy { it.role }.map { (role, cs) -> "$role ${cs.size}" }
                Words("The deck has no groups, so $ai sorted its cards: ${counts.joinToString(", ")}.")
            }
            // Each lean and pair on its line, no rules between them; one turned off is quiet (§4).
            Column {
                bench.roleNames.forEach { role ->
                    key(role) {
                        val lean = p.leans.firstOrNull { it.role.equals(role, ignoreCase = true) }
                        LeanRow(h, role, lean?.step ?: 0, lean?.why.orEmpty(), lean?.on ?: true, has = lean != null)
                    }
                }
                p.pairs.forEach { pair ->
                    key(pair.a, pair.b) {
                        FlowRow(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                            Words("${s.card(pair.a)?.name ?: pair.a} + ${s.card(pair.b)?.name ?: pair.b}", quiet = !pair.on, maxLines = 2)
                            if (pair.why.isNotBlank()) Words(pair.why, quiet = true)
                            Action(if (pair.on) "Turn off" else "Turn on", { r.togglePair(pair.a, pair.b) })
                        }
                    }
                }
            }
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                ReadButton(h, "Read it again")
                Action("Put it away", { r.clear() })
            }
            Words("Where the ratings start, and only that: your answers move every number from there, and a lean that is wrong is answered away. A pair is fitted first; it still has to earn its place.", quiet = true)
        }
    }
}

@Composable
private fun ReadButton(h: NeueHolders, label: String) {
    val r = h.shootout.deckReading
    if (r.asking) {
        Working("${h.ai.name} is reading the deck")
        return
    }
    val why = h.ai.readProblem()
    Action(label, { r.ask() }, enabled = why == null, reason = why)
}

/** One role's lean: the step down and up in words, why, and on or off. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LeanRow(h: NeueHolders, role: String, step: Int, why: String, on: Boolean, has: Boolean) {
    val r = h.shootout.deckReading
    FlowRow(Modifier.fillMaxWidth().padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(160.dp)) { Words(role, quiet = !on, maxLines = 1) }
        // `−  lean  +`: the glyphs step it, as an amount's do.
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Glyph("−", { r.setStep(role, step - 1) }, label = "Lean less", enabled = step > ShootoutPriors.STEPS.first, reason = "The least it can lean")
            Box(Modifier.width(96.dp), contentAlignment = Alignment.Center) { Words(if (on) ShootoutPriors.stepWords(step) else "off", quiet = !on, maxLines = 1) }
            Glyph("+", { r.setStep(role, step + 1) }, label = "Lean more", enabled = step < ShootoutPriors.STEPS.last, reason = "The most it can lean")
        }
        if (why.isNotBlank()) Words(why, Modifier.widthIn(max = 320.dp), quiet = true)
        if (has) Action(if (on) "Turn off" else "Turn on", { r.toggleLean(role) })
    }
}

/**
 * The write-up offered (S4.3): every line the results would write into the deck's guide, each ticked to keep, and where its
 * numbers come from. Written from the computed numbers only, each kept with its proof; the lines this target wrote before
 * are replaced, never piled up.
 */
@Composable
internal fun WriteUpDialog(h: NeueHolders, lines: List<WriteUpEntry>) {
    val s = h.shootout
    var chosen by remember(lines) { mutableStateOf(lines.indices.toSet()) }
    NuDialog(
        "Into the guide of ${s.deckName}", { s.deckReading.writeUp = null }, width = 760.dp,
        description = "What the hands have called, each line written from the results with its proof kept beside the guide. A change to the deck marks them stale; writing again replaces these lines.",
        footer = {
            Action("Cancel", { s.deckReading.writeUp = null })
            Action(
                "Write ${chosen.size} line${if (chosen.size == 1) "" else "s"}", { s.deckReading.keepWriteUp(lines.filterIndexed { i, _ -> i in chosen }) },
                primary = true, enabled = chosen.isNotEmpty(), reason = "Turn on a line to write",
            )
        },
    ) {
        // Each line a part (§6.13): the word that stays on while it will be written, flush, then the line and its proof.
        Form {
            lines.forEachIndexed { i, line ->
                key(i) {
                    Row(Modifier.fillMaxWidth().flushStart(), horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2), verticalAlignment = Alignment.Top) {
                        Toggle(i in chosen, { on -> chosen = if (on) chosen + i else chosen - i }, name = "Write", bar = true)
                        Column(Modifier.weight(1f)) {
                            Words(line.text)
                            Words("Proof: Shootout · ${line.proof.excerpt}", quiet = true)
                        }
                    }
                }
            }
        }
    }
}

/** The results' way into the guide: offered once there is a saved deck and results to write. */
@Composable
internal fun WriteUpButton(h: NeueHolders) {
    val r = h.shootout.deckReading
    val why = r.writeUpProblem()
    Action("Write into the guide", { r.offerWriteUp() }, opens = true, enabled = why == null, reason = why)
}

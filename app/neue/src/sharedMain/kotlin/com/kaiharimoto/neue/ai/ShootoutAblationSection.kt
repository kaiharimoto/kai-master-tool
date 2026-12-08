package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.NuGrid

/**
 * Test scores' Shootout section (Phase S, S4.4; `docs/phases/S.md` §6¾ "Is it better?"): what each thing Ai is handed with a
 * hand is worth, on the deck and target Shootout is on — your newest blind answers held out, Ai judging each with everything
 * and without each piece, on the connection in use. Asks what it will spend before it runs; its answers are never trials.
 */
@Composable
internal fun ShootoutAblationSection(ai: AiState, n: Int) {
    val c = Mu.colors
    val f = LocalMuFonts.current
    val s = ai.h.shootout
    val a = s.ablation
    var asking by remember { mutableStateOf(false) }
    Column(Modifier.padding(top = NuGrid.line * 2).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label(n.toString().padStart(2, '0'), quiet = true)
            Title("What helps ${ai.name} judge your Shootout hands", Modifier.weight(1f), maxLines = 2)
        }
        val bench = s.bench
        if (bench == null) {
            Words("Open Shootout on a saved deck: this is measured on its hands.")
        } else {
            Words(
                "${s.deckName} · ${bench.opponentName?.let { "against $it" } ?: "the deck alone"}: your ${JudgeAblation.HANDS} newest blind answers held out, " +
                    "each judged by ${ai.name} with everything it is handed and without each piece, on the connection in use.",
            )
            val scores = a.latest()
            if (scores.isEmpty()) {
                Words("Not run yet.", quiet = true)
            } else {
                a.log?.runs?.lastOrNull()?.let { run ->
                    Words("${run.model?.ifBlank { null } ?: run.connection ?: "A connection"}, ${run.hands.size} hands" + (if (run.failed > 0) ", ${run.failed} answers failed" else ""), quiet = true)
                }
                scores.forEach { score ->
                    key(score.variant) { Words(JudgeAblation.words(score), medium = score.variant == JudgeAblation.Variant.FULL) }
                }
            }
            val done = a.done
            when {
                done != null -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Working("Judging", "${done.first} of ${done.second} answers")
                    Action("Stop", { a.stop() })
                }
                asking -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Words("${JudgeAblation.HANDS * JudgeAblation.Variant.entries.size} judged hands, about ${a.tokens() / 1000}k tokens.")
                    Action("Run it", { asking = false; a.run() }, primary = true)
                    Action("Cancel", { asking = false })
                }
                else -> {
                    val why = a.problem()
                    Action("Run", { asking = true }, enabled = why == null, reason = why)
                }
            }
            a.trouble?.let { Words(it, quiet = true) }
            Words("Only when you press Run. Its answers are kept apart from your trials: they move no rating and no trust. A piece is worth keeping where leaving it out loses hands, and the p says how likely that split is by chance.", quiet = true)
        }
    }
}

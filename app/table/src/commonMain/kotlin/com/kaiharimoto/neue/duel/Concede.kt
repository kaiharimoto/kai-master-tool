package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver

/**
 * Whether the person can concede the duel shown (kai, after 1.1.49: "it's not very clear how to surrender"): a two-seat
 * duel still going, at a seat of their own — not a replay, not watching Ai vs Ai or a Lounge room from the rail.
 */
val Duels.canConcede: Boolean
    get() {
        val s = shown?.state ?: return false
        return !s.solo && replay == null && !spectating && !network.watching && !network.left && s.conceded == null && DuelResults.ending(s) == null
    }

/**
 * Concede, asked once more before it is done: the duel ends, the other seat winning. The same in the life-point pad, a
 * friend's page and wherever else the table offers it; typed, it is `concede` (or `surrender`).
 */
@Composable
fun ConcedeButton(duels: Duels) {
    if (!duels.canConcede) return
    var sure by remember(duels.shown?.header?.id) { mutableStateOf(false) }
    if (!sure) {
        Action("Concede", { sure = true }, Modifier.flushStart(), opens = true)
        return
    }
    // Asked on its own line, the verb last and in Medium (NEUE-UI §6.2).
    Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
        Words("Concede the duel?", Modifier.padding(start = 8.dp, end = 8.dp), maxLines = 1)
        Action("Keep playing", { sure = false })
        Action("Concede", { sure = false; duels.run("concede") }, primary = true)
    }
}

/** The words for a duel that has ended ([end]: the winner, or null for a draw, and how), for its bar and its tests. */
fun duelOverWords(s: DuelState, end: Pair<Int?, String>): String {
    val (winner, how) = end
    fun name(seat: Int) = DuelWords.seatName(s, seat)
    return when {
        how == DuelResult.CONCEDE && winner != null -> "${name(1 - winner)} conceded: ${name(winner)} wins the duel."
        winner != null -> "${name(winner)} wins the duel: ${name(1 - winner)}'s life points are 0."
        else -> "A draw: both players' life points are 0."
    }
}

/** Over the table's top edge once the duel has ended: who won and how, and what the host says comes next. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DuelOverBar(h: TableHost, s: DuelState, end: Pair<Int?, String>) {
    // Over the table's top edge on the ground held for it, with no edge (NEUE-UI §6.9).
    // One sentence under the other where they do not fit side by side: on a phone the second had a few dp, a letter a line, and
    // the bar's ground covered the whole table (B334).
    FlowRow(
        Modifier.holdOver().padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Words(duelOverWords(s, end), medium = true)
        h.afterDuel?.let { Words(it, quiet = true) }
    }
}

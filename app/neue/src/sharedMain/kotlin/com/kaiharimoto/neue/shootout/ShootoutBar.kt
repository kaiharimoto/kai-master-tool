package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.theme.NuGrid

// While a session runs, the page header gives its room to the cards (design review, 1.1.6; NEUE §3 "every pixel of
// chrome is a pixel off every card"): what it carried stands in the window's bar, as Duel's row does — the deck and the
// target, locked for the session, then Results, Trust and Stop, each with its key.

/** The session's items in the window's bar, on the desk. */
@Composable
fun RowScope.ShootoutBarItems(h: NeueHolders, narrow: Boolean) {
    val s = h.shootout
    Label(subtitle(s), Modifier.weight(1f), quiet = true)
    SessionActions(h, keys = true, short = narrow)
}

/** A phone's session row, under its bar: the same actions, no keys (a phone has none to press). */
@Composable
internal fun PhoneSessionRow(h: NeueHolders) {
    val s = h.shootout
    // The row ends in space, not a rule (§6.13): the trial under it starts a gutter lower.
    Row(
        Modifier
            .fillMaxWidth()
            .height(44.dp)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Label(s.bench?.opponentName?.let { "Against $it" } ?: "The deck alone", Modifier.weight(1f), quiet = true)
        SessionActions(h, keys = false, short = true)
    }
}

@Composable
private fun SessionActions(h: NeueHolders, keys: Boolean, short: Boolean) {
    val s = h.shootout
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Action("Results", s::toggleResults)
        if (keys) KeyCap(keyOf(DeskAction.SHOOTOUT_RESULTS, "R"))
    }
    if (h.ai.enabled && s.teachShown) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Action("Trust", s.teach::openTrust, opens = true)
            if (keys) KeyCap(keyOf(DeskAction.SHOOTOUT_TRUST, "T"))
        }
    }
    // Stop stands a gutter apart from the rest, where a rule stood.
    if (keys) Space(width = NuGrid.gutter)
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Action(if (short) "Stop" else "Stop the session", s::stop)
        if (keys) KeyCap("Esc")
    }
}

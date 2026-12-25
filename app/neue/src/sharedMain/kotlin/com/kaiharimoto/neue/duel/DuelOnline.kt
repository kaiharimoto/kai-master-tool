package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdsKey
import com.kaiharimoto.neue.qr.QrMatrix
import com.kaiharimoto.neue.qr.QrPicture
import com.kaiharimoto.neue.theme.NuGrid

/** The words for each response-window setting. */
internal fun windowsLabel(w: String) = when (w) {
    Windows.OFF -> "Never wait for me"
    Windows.ACTIVATIONS -> "Their activations wait"
    Windows.SUMMONS -> "Activations and summons wait"
    else -> "Every move waits"
}

/**
 * Hosting and joining, in the New duel dialog: the host opens the table and shares its code (or the
 * QR); the guest types the code. Both bring their own deck — the host never sees the guest's order,
 * and the guest's app is only ever told what its seat may see.
 */
@Composable
internal fun OnlineSetup(h: NeueHolders, duels: Duels, hosting: Boolean, mine: () -> SeatSetup) {
    val prefs = h.neue.prefs.duel
    var code by remember { mutableStateOf("") }
    // Parts of New duel's form, a line apart: no column of their own.
    Labelled("Response windows") {
        Choice.row(prefs.windows, Windows.ALL, ::windowsLabel, { v -> h.neue.update { it.copy(duel = it.duel.copy(windows = v)) } }, Modifier.flushStart())
        Words("When the other player's move opens a window, the table holds for your Respond or Pass. Chat, pings and Thinking never wait.", quiet = true)
    }
    Labelled("Pass by myself after") { Choice.row(prefs.autoPass, listOf(0, 5, 10, 20), { if (it == 0) "Never" else "$it s" }, { v -> h.neue.update { it.copy(duel = it.duel.copy(autoPass = v)) } }, Modifier.flushStart()) }
    if (hosting) {
        val shared = duels.netCode
        if (duels.role == Duels.NetRole.HOST && shared != null) {
            Labelled("The table's code") {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
                    // The code is one figure (§6.19); the QR is content, black on white, with no frame of its own.
                    val matrix = remember(shared) { QrMatrix.of(PairCode.qr(shared)) }
                    if (matrix != null) QrPicture(matrix, Modifier.size(120.dp).holdsKey(shared))
                    Column {
                        Title(shared, Modifier.holdsKey(shared))
                        Words("Read it out, or show the QR. The other player joins from New duel › Join, on the same Wi-Fi.", quiet = true)
                        duels.netStatus?.let { Words(it) }
                    }
                }
            }
        } else {
            Column {
                Words("Opens this device to the local network for one other player. Your deck sits at your seat; theirs comes with them.", quiet = true)
                Action("Open the table", { duels.host(mine()) }, Modifier.flushStart(), primary = true)
            }
        }
    } else {
        Column {
            Field(code, { code = it }, Modifier.fillMaxWidth(), label = "The table's code", placeholder = "K7Q2-M9XA-3FBCP", onSubmit = { duels.join(code, mine()) }, holdsKey = true)
            Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                Action("Join the table", { duels.join(code, mine()) }, primary = true, enabled = PairCode.decode(code) != null, reason = "Type the code the host shows")
                duels.netStatus.takeIf { duels.role == Duels.NetRole.GUEST }?.let { Words(it, Modifier.padding(horizontal = NuGrid.unit)) }
            }
        }
    }
}

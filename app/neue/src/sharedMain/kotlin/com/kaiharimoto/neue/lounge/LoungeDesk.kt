package com.kaiharimoto.neue.lounge

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.duel.DuelHosting
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuGrid

/**
 * kai's way into the Lounge from the Duel page (`docs/LOUNGE.md`): opening it, and the lobby friends see — rooms, seats,
 * who is here — with kai's library decks brought in. Sitting at a room whose duel is on closes it: the Duel page then
 * draws that room's table.
 */
@Composable
internal fun LoungeDialog(h: NeueHolders) {
    val lounge = h.lounge
    val close = { lounge.dialogOpen = false }
    val client = lounge.client
    if (!lounge.open || client == null) {
        NuDialog(
            "The Lounge",
            close,
            description = "Friends duel at your tables from a browser, with a passcode you give them: rooms to sit or watch in, " +
                "their decks kept on this computer. Open while Neue is.",
            footer = {
                Action("Close", close)
                Action("Open the Lounge", lounge::openLounge, primary = true, enabled = lounge.hasPasscode && !lounge.closing,
                    reason = if (lounge.closing) "The Lounge is closing" else "Set a passcode first")
            },
        ) {
            Form {
                lounge.problem?.let { Words(it, medium = true) }
                if (!lounge.hasPasscode) {
                    Column {
                        Words("A passcode, the address and Cloudflare's tunnel are set in Settings › Lounge hosting.", quiet = true)
                        Action("Settings", { close(); h.neue.go(Page.SETTINGS) }, Modifier.flushStart(), goes = true)
                    }
                }
            }
        }
        return
    }
    // In a room whose duel is on: the table is the page's.
    LaunchedEffect(client.seated?.room, client.room?.playing) {
        if (client.seated?.room != null && client.room?.playing == true) close()
    }
    NuDialog(
        "The Lounge",
        close,
        width = 760.dp,
        scrolls = false,
        footer = {
            Action("Close the Lounge", { lounge.closeLounge(); close() })
            Box(Modifier.weight(1f))
            Action("Done", close, primary = true)
        },
    ) {
        // One form (§6.13): the address and its tunnel, a deck to bring, the results, then the lobby itself.
        Form {
            Labelled("The address") {
                val toShare = lounge.prefs.toShare(remember(lounge.prefs.lan) { DuelHosting.lanAddress() })
                Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
                    Words(toShare ?: "http://localhost:${lounge.prefs.port}", Modifier.padding(horizontal = NuGrid.unit), maxLines = 1)
                    toShare?.let { Action("Copy", { Platform.copy(it) }) }
                }
                lounge.tunnel?.let { Words(it, quiet = true, maxLines = 2) }
            }
            BringDeck(h, client)
            Results(h)
            Box(Modifier.fillMaxWidth().height(480.dp)) {
                LoungeLobby(client, Modifier.fillMaxWidth(), onTable = close, cardOf = { id -> h.builder.index.byId(CardId(id)) })
            }
        }
    }
}

/** One of kai's library decks, brought into the Lounge to sit down with. */
@Composable
private fun BringDeck(h: NeueHolders, client: LoungeClient) {
    var library by remember { mutableStateOf<List<StoredDeck>>(emptyList()) }
    LaunchedEffect(Unit) { library = h.deps.deckRepository.all().sortedByDescending { it.entry.updatedAtEpochMs } }
    var chosen by remember(library) { mutableStateOf(library.firstOrNull { it.entry.id == h.builder.deckId } ?: library.firstOrNull()) }
    var brought by remember { mutableStateOf<String?>(null) }
    val pick = chosen ?: return
    Labelled("Bring a deck") {
        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically) {
            Choice.menu(pick, library, { it.entry.name }, { chosen = it; brought = null }, name = "Bring a deck")
            Action("Bring it", {
                // Its library id goes with it: Ai playing it reads its guide, combos and playbook.
                client.ask(LoungeWire.DeckSave(null, pick.entry.name, YdkCodec.write(YdkDocument(pick.entry.deck)), library = pick.entry.id))
                brought = "${pick.entry.name} is in your Lounge decks"
            })
        }
        brought?.let { Words(it, quiet = true) }
    }
}

/** Who has met whom in the Lounge, and how it went: "kai 7 – 4 Mika". */
@Composable
private fun Results(h: NeueHolders) {
    var pairings by remember { mutableStateOf<List<DuelResults.Pairing>>(emptyList()) }
    LaunchedEffect(Unit) { pairings = DuelResults.lounge(h.duel.readResults()) }
    if (pairings.isEmpty()) return
    Labelled("Results here") {
        Words(
            pairings.take(RESULTS_SHOWN).joinToString(" · ") { p ->
                "${p.names[0]} ${p.wins[0]} – ${p.wins[1]} ${p.names[1]}" + if (p.draws > 0) " (${p.draws} drawn)" else ""
            },
            maxLines = 2,
        )
    }
}

/** The pairings the dialog names, most played first. */
private const val RESULTS_SHOWN = 5

package com.kaiharimoto.neue.lounge

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.neue.duel.DuelPlayArea
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.NetBar
import com.kaiharimoto.neue.duel.TableHost

/**
 * A Lounge room's table as a friend's browser draws it (`docs/LOUNGE.md`): the app's own, and what it waits on this player for
 * asked as the app asks it, on a phone in a row over the table.
 */
@Composable
fun RoomTableArea(host: TableHost, duels: Duels, game: DuelGame, form: FormFactor) {
    val phone = form.isPhone
    Column(Modifier.fillMaxSize()) {
        // Its way out is the page's own Lobby, so the row stands only while something waits.
        if (duels.role != null && phone) NetBar(host, duels, overlay = true)
        DuelPlayArea(host, duels, game, form, phone, Modifier.weight(1f).fillMaxWidth())
    }
}

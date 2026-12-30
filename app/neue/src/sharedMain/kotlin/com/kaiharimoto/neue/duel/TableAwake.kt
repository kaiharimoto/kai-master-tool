package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page

/**
 * Whether a table with another device needs this screen on (B1340): a phone put to sleep by its own timeout, while the other
 * player thinks or has yet to come, lets go of the table for both. Not once the game has ended, or the table was left.
 */
internal val Duels.holdsTheScreen: Boolean
    get() {
        val open = when (role) {
            Duels.NetRole.HOST -> network.canLeave
            Duels.NetRole.GUEST -> network.linked
            null -> false
        }
        // A table still waited at has the duel before it lying under it.
        val state = (if (role == Duels.NetRole.GUEST) remote else game)?.state
        return open && (peer == null || network.left || state == null || DuelResults.ending(state) == null)
    }

/** The same, for the activity: read from the Duel page on, which makes the holder where nothing had. */
val NeueHolders.tableHoldsTheScreen: Boolean
    get() = (neue.page == Page.DUEL || duelStarted) && duel.holdsTheScreen

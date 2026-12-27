package com.kaiharimoto.neue.lounge

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.lounge.DeckInfo
import com.kaiharimoto.mastertool.core.duel.lounge.Lounge
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.TalkEntry
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.RoomLine
import com.kaiharimoto.neue.duel.TableNet

/**
 * One member's side of the Lounge (`docs/LOUNGE.md`): who they are, the Lounge as kai's computer last sent it, where
 * they sit, their decks, what was said. A friend's browser has one over its WebSocket; kai's own window has one
 * talking to the Lounge in-process. [send] carries what the member asks for; [hear] is given what comes back.
 *
 * Sitting or watching at a room puts a [LoungeTableNet] on the member's [duels], so the table they see is that room's;
 * leaving it puts back what was there ([away]).
 */
class LoungeClient(
    private val duels: Duels,
    private val send: (LoungeWire) -> Unit,
    /** The network the member's table goes back to out of a room: none in the browser, the local network's on the desk. */
    private val away: () -> TableNet,
) {
    var me by mutableStateOf<String?>(null)
    var token by mutableStateOf<String?>(null)
    var lounge by mutableStateOf(Lounge())
    var seated by mutableStateOf<LoungeWire.Seated?>(null)
    var decks by mutableStateOf<List<DeckInfo>>(emptyList())
    var openDeck by mutableStateOf<LoungeWire.Deck?>(null)
    /** kai's rules decks are checked by ("TCG", "Genesys, 100 points"), and the last check of a deck being edited. */
    var rules by mutableStateOf("")
    var checked by mutableStateOf<LoungeWire.Checked?>(null)
    /** Between a match's games: the deck to side from, until the member has sided (or the match is over). */
    var siding by mutableStateOf<LoungeWire.Siding?>(null)
    /** What was said where this member is — their room, or the lobby — oldest first. */
    var said by mutableStateOf<List<LoungeWire.Said>>(emptyList())
    var problem by mutableStateOf<String?>(null)
    /** Turned away for good: the page says why and offers to try again. */
    var rejected by mutableStateOf<String?>(null)
    /** The room's conversation with Ai as this member may read it (L5), and whether Ai is answering in it. */
    var talk by mutableStateOf<List<TalkEntry>>(emptyList())
    var aiThinking by mutableStateOf(false)
    /** Ai's answer as far as it has written it, while it writes. */
    var aiStreaming by mutableStateOf("")
    /** What is typed to Ai goes to this member alone, answered with their seat's eyes. */
    var askPrivately by mutableStateOf(false)
    /** Ai in the log of the room's table: the room's conversation. */
    val tableAi: LoungeTableAi by lazy { LoungeTableAi(this) }

    /** The room's table this member sits or watches at, while they do. */
    var tableNet by mutableStateOf<LoungeTableNet?>(null)
        private set

    /** Whether the lobby has asked if the duel is left, and is not answered ([com.kaiharimoto.mastertool.core.duel.lounge.Room.leaving]). */
    var leaving by mutableStateOf(false)

    val member get() = me?.let(lounge::member)
    val room get() = lounge.room(member?.room)

    /** The duel at the room's table is over, and no game of a match is to follow: nothing is lost by leaving it. */
    private val over: Boolean
        get() = room?.match?.let { it.bestOf > 1 && !it.over } != true && tableNet?.remote?.state?.let(DuelResults::ending) != null

    /** What this member is asked before they leave the duel they are in. */
    val asksFirst: String? get() = me?.let { room?.leaving(it) }?.takeIf { !over }

    fun ask(w: LoungeWire) = send(w)

    /** What is said in the member's room, as the duel's log sets it among the moves (`TableHost.roomChat`). */
    val roomLines: List<RoomLine>
        get() = if (member?.room == null) emptyList() else said.map { RoomLine(it.nick, it.text, it.at) }

    /** Why Ai is not at this room's table, for the log to say; null when it is, or out of a room. */
    val aiHint: String?
        get() {
            val r = room ?: return null
            return when {
                !r.ai -> "Ai is not in this room: kai can let it in from the room's page"
                lounge.aiOff != null -> "Ai cannot play now: ${lounge.aiOff}"
                else -> null
            }
        }

    /** What comes after a room's duel has ended: its End, in the room's page, for its players to press. */
    val afterDuel: String?
        get() = room?.takeIf { tableNet?.watching != true }?.let { r -> if (r.match?.let { it.bestOf > 1 && !it.over } == true) null else "End it in the room's page (Lobby) to play again." }

    /** Words to the room (a watcher's, who has no seat to chat from). */
    fun roomSay(text: String): Boolean {
        val t = text.trim()
        if (t.isEmpty() || member?.room == null) return false
        send(LoungeWire.Say(t))
        return true
    }

    fun hear(w: LoungeWire) {
        when (w) {
            is LoungeWire.Welcome -> { me = w.you; token = w.token; rejected = null }
            is LoungeWire.State -> {
                lounge = w.lounge
                tableNet?.peer = room?.name
                tableNet?.roomChanged()
                if (asksFirst == null) leaving = false
                // Sided, or the match over or given up: nothing left to side.
                val m = room?.match
                val seat = room?.seated(me.orEmpty())
                if (siding != null && (m?.siding != true || seat == null || m.sided[seat] || siding?.room != room?.id)) siding = null
            }
            is LoungeWire.Siding -> siding = w
            is LoungeWire.Checked -> { checked = w; rules = w.rules }
            is LoungeWire.Seated -> sitAt(w)
            is LoungeWire.Table -> tableNet?.hear(w.wire)
            is LoungeWire.Refused -> problem = w.reason
            is LoungeWire.Rejected -> rejected = w.reason
            // What is said where this member is: a room's lines, or the lobby's.
            is LoungeWire.Said -> if (w.room == member?.room) said = (said + w).takeLast(SAID)
            is LoungeWire.Chat -> said = w.lines.takeLast(SAID)
            is LoungeWire.DeckList -> { decks = w.decks; rules = w.rules }
            is LoungeWire.Deck -> openDeck = w
            is LoungeWire.Talk -> if (w.room == member?.room) { talk = w.entries; aiThinking = w.thinking; aiStreaming = w.streaming.orEmpty() }
            else -> Unit
        }
    }

    private fun sitAt(w: LoungeWire.Seated) {
        val was = seated
        seated = w
        // Another room, another conversation.
        if (was?.room != w.room) { talk = emptyList(); aiThinking = false; aiStreaming = "" }
        if (w.room == null) {
            goesHome()
            return
        }
        if (was != null && was.room == w.room && was.seat == w.seat && tableNet != null) { tableNet?.again(); return }
        val net = LoungeTableNet(duels, w.seat, send, { asksFirst }) {
            // By the name of whoever holds the seat now: seats are swapped, and taken, in a duel dealt to others.
            me?.let { id -> room?.absent(id)?.takeIf { !over }?.let { (at, why) ->
                val nobody = if (room?.seated(id) == null) "A player" else "The other player"
                "${lounge.member(room?.seats?.get(at)?.member.orEmpty())?.nick ?: nobody} $why"
            } }
        }
        net.peer = room?.name
        if (tableNet == null) home = duels.bottom
        tableNet = net
        duels.network = net
        duels.closeReplay()
        letsGo()
        // Your own seat at the bottom; a watcher starts with the room's first seat there, and can turn the table.
        duels.bottom = w.seat ?: 0
    }

    /** The connection went: the table is let go, and the member is no one until welcomed again. */
    fun lost() {
        goesHome()
        seated = null
    }

    /** The seat had at the member's own table, before a room's. */
    private var home = 0

    /** The member's own table again, seen from the seat they had there: the room's may have been the other. */
    private fun goesHome() {
        if (tableNet == null) return
        tableNet = null
        duels.network = away()
        duels.bottom = home
        letsGo()
        duels.network.readBack()
        duels.sitsAcross()
    }

    /** What was picked, laid open or begun was on the table before, or another seat's. */
    private fun letsGo() {
        // And a line that waited was typed there (B1279).
        duels.line.left()
        duels.strip = null
        duels.lpPad = null
        duels.clearSelection()
        duels.attacking = null
        duels.attaching = null
        duels.linkTarget = null
    }

    companion object {
        /** The lobby's and a room's words kept on screen. */
        const val SAID = 200
    }
}

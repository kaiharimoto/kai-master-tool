package com.kaiharimoto.neue.lounge

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.Attack
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.net.Asked
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.Duels.NetRole
import com.kaiharimoto.neue.duel.OpenDeck
import com.kaiharimoto.neue.duel.TableNet

/**
 * A Lounge room's table, as one member's [Duels] plays it (`docs/LOUNGE.md`): kai's computer holds the duel
 * ([com.kaiharimoto.mastertool.core.duel.lounge.RoomTable]); this side is only ever sent its own view and asks for
 * its moves, as a guest at a networked table always has (1.0.77). The same in a friend's browser and in kai's own
 * window — kai is a guest of the room too. Watching ([seat] null): the table drawn whole, every move refused.
 */
class LoungeTableNet(
    private val d: Duels,
    /** The seat, or null watching. */
    val seat: Int?,
    private val send: (LoungeWire) -> Unit,
    /** What this player is asked before they leave a duel ([com.kaiharimoto.mastertool.core.duel.lounge.Room.leaving]). */
    private val asks: () -> String? = { null },
    /** Whose seat stands without them, and what became of them ([com.kaiharimoto.mastertool.core.duel.lounge.Room.absent]). */
    private val gone: () -> String? = { null },
) : TableNet {
    override var role by mutableStateOf<NetRole?>(NetRole.GUEST)
    override var netStatus by mutableStateOf<String?>(null)
    override var netCode by mutableStateOf<String?>(null)
    override var peer by mutableStateOf<String?>(null)
    override var remote by mutableStateOf<DuelGame?>(null)
    override var remoteLines by mutableStateOf<List<Line>>(emptyList())
    override var remoteWaiting by mutableStateOf<Int?>(null)
    override var window by mutableStateOf(0)
        private set
    override val asking: Boolean get() = asked.waiting
    override var takeBackAsked by mutableStateOf<Int?>(null)
    override var forceNext = false
    override var myWindows: String = Windows.ACTIVATIONS
        set(v) {
            field = v
            if (v != toldWindows && seat != null) {
                toldWindows = v
                send(LoungeWire.Table(Wire.SetWindows(v)))
            }
        }
    /** What the room was told of [myWindows]: nothing until it is, as one sits down, though it is the usual (B1289). */
    private var toldWindows: String? = null
    private val asked = Asked()
    private val deck = OpenDeck(DuelHeader(id = "lounge"), { remote = it }) { send(LoungeWire.Table(Wire.Look(it))) }
    override val closed: DuelGame? get() = deck.closed
    override val deckTold: Boolean get() = deck.names != null
    override val attack: Attack? get() = deck.attack
    override fun looks(open: Boolean): Boolean = (seat != null).also { if (it) deck.looks(open) }

    /** The host has forgotten this page's side of the table: a connection that came back. */
    fun again() {
        asked.back()
        deck.again()
        toldWindows?.let { send(LoungeWire.Table(Wire.SetWindows(it))) }
    }

    override val mySeat: Int get() = seat ?: 0
    override val watching: Boolean get() = seat == null
    /** Nothing waits on someone watching, and nobody asks them. */
    override val waitingFor: Int? get() = remoteWaiting.takeIf { seat != null }

    /** A watcher's choice: both hands, one seat's, or neither ([com.kaiharimoto.mastertool.core.duel.lounge.Viewer.PUBLIC]). */
    override var watchSight by mutableStateOf(setOf(0, 1))
    override fun dragActor(): Int? = seat

    /** What the room's table sent: the view, new lines, a refusal. */
    fun hear(w: Wire) {
        asked.hears(w)
        asked.lost()?.let { d.problem = it }
        when (w) {
            is Wire.Update -> {
                DuelMirror.refusal(w.view)?.let { d.problem = it; return }
                deck.hears(w)
                val first = w.lines.firstOrNull()?.i ?: w.cursor
                remoteLines = remoteLines.filter { it.i < first && it.i < w.cursor } + w.lines
                if (w.waitingFor != remoteWaiting || w.lines.any { !it.chat && it.seat != seat }) window++
                remoteWaiting = w.waitingFor
                takeBackAsked = w.takeBackFrom?.takeIf { seat != null && it != seat }
                d.line.deckCame()
            }
            is Wire.Refused -> {
                // A line that waited to be told goes with it: it would be made in the next duel.
                if (w.seq == 0 && deck.notTold()) d.line.left()
                d.problem = w.reason
            }
            is Wire.Rejected -> d.problem = w.reason
            else -> Unit
        }
    }

    override fun ask(actions: List<DuelAction>): Boolean {
        if (seat == null) { d.problem = TableNet.WATCHING; return false }
        val intent = asked.intent(actions, forceNext, deck.names) ?: run { d.problem = Asked.ON_ITS_WAY; return false }
        send(LoungeWire.Table(intent))
        forceNext = false
        return true
    }

    override fun hostAct(actions: List<DuelAction>, seat: Int): Boolean = ask(actions)

    override fun askTakeBack() {
        if (seat == null) return
        if (asked.takesBack()) send(LoungeWire.Table(Wire.TakeBack(ask = true)))
        d.problem = "Asked the other player to let you take it back"
    }

    override fun answerTakeBack(yes: Boolean) {
        if (takeBackAsked == null) return
        takeBackAsked = null
        send(LoungeWire.Table(Wire.TakeBack(ask = false, yes = yes)))
    }

    override fun host(mine: SeatSetup) { d.problem = "This table is a Lounge room's: tables are opened in the lobby" }
    override fun join(code: String, mine: SeatSetup) { d.problem = "This table is a Lounge room's: rooms are joined in the lobby" }
    /** Leaving the table is leaving the room, for the lobby, and with it the seat: a player in a duel is asked first. */
    override fun leave() {
        if (asks() != null) askedToLeave = true else send(LoungeWire.Enter(null))
    }

    private var askedToLeave by mutableStateOf(false)
    override val leaving: String? get() = if (askedToLeave) asks() else null

    override val absent: String?
        get() = gone()

    /** The room changed: a question about a duel that is over is not asked of the next one. */
    fun roomChanged() {
        if (asks() == null) askedToLeave = false
    }

    override fun answerLeaving(yes: Boolean) {
        askedToLeave = false
        if (yes) send(LoungeWire.Enter(null))
    }
}

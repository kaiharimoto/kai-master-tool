package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.neue.duel.Duels.NetRole

/**
 * A table played over a network, as [Duels] sees it: hosting one, or sitting at someone else's. The local network's is
 * Neue's (`DuelNet`, sockets: 1.0.77); a Lounge room's goes over a WebSocket to kai's computer, where everyone —
 * kai's own window too — is a guest of the room (`docs/LOUNGE.md`). [Duels] forwards each member under its own name.
 */
interface TableNet {
    var role: NetRole?
    var netStatus: String?
    var netCode: String?
    var peer: String?
    /** The guest's table: the host's duel as its seat sees it, rebuilt from every update. */
    var remote: DuelGame?
    var remoteLines: List<Line>
    /** Who a response window waits on, as the guest was told. */
    var remoteWaiting: Int?
    /** A seat asking to take back its last move, for the other player to answer. */
    var takeBackAsked: Int?
    /** The next move goes ahead though a response window waits ("Go on anyway"). */
    var forceNext: Boolean
    /** This player's own response windows, set by the page from its settings. */
    var myWindows: String

    /** This player's seat at the table. */
    val mySeat: Int

    /** Whose answer the table waits on now, if anyone's. */
    val waitingFor: Int?

    /** Another number for another window that waits: its time to be answered is its own. */
    val window: Int get() = 0

    /** Something this player asked of the host has not been answered. */
    val asking: Boolean get() = false

    /** Watching a room's duel, not playing in it: every move refused, the table drawn whole (the Lounge). */
    val watching: Boolean get() = false

    /**
     * What a watcher has chosen to see of what they are sent (kai: "everything, but they can choose what they want to see
     * or hide"): the seats whose hidden cards are shown — both, one, or [com.kaiharimoto.mastertool.core.duel.lounge.Viewer.PUBLIC]
     * for neither, only what is face-up.
     */
    val watchSight: Set<Int> get() = setOf(0, 1)

    /** The duel on the table was played over a network and that table was left: it stays as this seat saw it, and no move is made. */
    val left: Boolean get() = false

    /** Whether there is a table to leave: not one that was left, unless another is open and waits for someone. */
    val canLeave: Boolean get() = !left

    /** Whether the other player's device is there. */
    val linked: Boolean get() = true

    /** Another duel was put on the table by this player. */
    fun dealt() = Unit

    /** The duel on the table was read from its file. */
    fun readBack() = Unit

    /** Where the person's drag acts as another seat than the card's: a guest. */
    fun dragActor(): Int?

    fun host(mine: SeatSetup)
    fun join(code: String, mine: SeatSetup)
    fun answerTakeBack(yes: Boolean)
    fun leave()

    /** A player who is not at their seat, by the name the table has for them, and what became of them; null when all are there. */
    val absent: String? get() = null

    /** What this player is asked before the table is left, once [leave] was pressed and until it is answered; null when nothing is. */
    val leaving: String? get() = null

    /** The answer to [leaving]: left, or stayed at. */
    fun answerLeaving(yes: Boolean) = Unit

    /** The guest's table with its own Deck shut, its cards backs whatever lies open on this screen; null where this is no guest. */
    val closed: DuelGame? get() = null

    /** What is in the guest's own Deck was told, and is on [remote]. */
    val deckTold: Boolean get() = false

    /** The attack whose arrow stands on the guest's table ([com.kaiharimoto.mastertool.core.duel.DuelBattle.arrow]): it has no log to read it from. */
    val attack: com.kaiharimoto.mastertool.core.duel.Attack? get() = null

    /** This player's own Deck lies open on their screen, or does no more. Whether the table tells what is in it. */
    fun looks(open: Boolean): Boolean = true

    /** A guest's moves, sent to the host; false when they could not be. */
    fun ask(actions: List<DuelAction>): Boolean

    /** The host's own moves at a networked table. */
    fun hostAct(actions: List<DuelAction>, seat: Int): Boolean

    /** Asks the other player to let this one take back its last move. */
    fun askTakeBack()

    companion object {
        /** What whoever only watches a room is told, as they press what is a player's. */
        const val WATCHING = "You are watching: sit down to play"

        /** Said as a duel of one's own is dealt, or played on from a replay, while sitting at a table of others. */
        const val OTHERS = "You are at a table with other people. Leave it first, in the Table menu, and then deal your own."

        /** Why a guest keeps no replay: the duel's log is with whoever holds the table. */
        const val THEIRS_TO_KEEP = "This duel's log is with whoever hosts the table: it is kept there, not here."
    }
}

/** No network: a table on this screen alone (and the browser's, until it sits at a Lounge room). */
class OfflineNet(private val problem: (String) -> Unit = {}) : TableNet {
    override var role by mutableStateOf<NetRole?>(null)
    override var netStatus by mutableStateOf<String?>(null)
    override var netCode by mutableStateOf<String?>(null)
    override var peer by mutableStateOf<String?>(null)
    override var remote by mutableStateOf<DuelGame?>(null)
    override var remoteLines by mutableStateOf<List<Line>>(emptyList())
    override var remoteWaiting by mutableStateOf<Int?>(null)
    override var takeBackAsked by mutableStateOf<Int?>(null)
    override var forceNext = false
    override var myWindows: String = Windows.ACTIVATIONS
    override val mySeat: Int get() = 0
    override val waitingFor: Int? get() = null
    override fun dragActor(): Int? = null
    override fun host(mine: SeatSetup) = problem("There is no network here to open a table on")
    override fun join(code: String, mine: SeatSetup) = problem("There is no network here to join a table on")
    override fun answerTakeBack(yes: Boolean) = Unit
    override fun leave() = Unit
    override fun ask(actions: List<DuelAction>): Boolean = false
    override fun hostAct(actions: List<DuelAction>, seat: Int): Boolean = false
    override fun askTakeBack() = Unit
}

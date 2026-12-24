package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.HelloGate
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.NetReplay
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.neue.duel.Duels.NetRole
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * Two players over the network (1.0.77), a part of [Duels]: hosting or joining a table, what each side hears, take-backs
 * and leaving. The socket and the code are `DuelNet.kt`'s ([DuelHosting], [DuelLink]). [Duels] forwards every member
 * under its own name.
 */
internal class DuelNet(private val d: Duels) : TableNet {
    override var role by mutableStateOf<NetRole?>(null)
    override var netStatus by mutableStateOf<String?>(null)
    override var netCode by mutableStateOf<String?>(null)
    override var peer by mutableStateOf<String?>(null)
    /** The guest's table: the host's duel as its seat sees it, rebuilt from every update. */
    override var remote by mutableStateOf<DuelGame?>(null)
    override var remoteLines by mutableStateOf<List<Line>>(emptyList())
    /** Who a response window waits on, as the guest was told. */
    override var remoteWaiting by mutableStateOf<Int?>(null)
    /** A seat asking to take back its last move, for the other player to answer. */
    override var takeBackAsked by mutableStateOf<Int?>(null)
    /** The next move goes ahead though a response window waits ("Go on anyway"). */
    override var forceNext = false
    /** This player's own response windows, set by the page from its settings. */
    override var myWindows: String = Windows.ACTIVATIONS
    private var guestWindows: String = Windows.ACTIVATIONS
    private var hosting by mutableStateOf<DuelHosting?>(null)
    private var link by mutableStateOf<DuelLink?>(null)
    private var hostSeat: SeatSetup? = null
    private var guestToken: String? = null
    /** The duel [guestToken] sits in: a token is never a seat at another duel (1.0.85). */
    private var guestDuel by mutableStateOf<String?>(null)
    /** The guest's own duel is being dealt: not another one put in its place. */
    private var dealing = false
    private var token: String? = null
    private var joinedSecret: Int? = null

    /**
     * The guest's seat token, kept on disk per table (1.0.85): an app that restarts mid-duel comes back by it, so the
     * host never has to let anyone back in by name alone.
     */
    private fun tokenPath(secret: Int) = "net/seat-$secret.txt"
    private var sentTo = 0
    private var seq = 0
    /** This player's seat at a networked table: the host sits at 0, the guest at 1. */
    override val mySeat: Int get() = if (role == NetRole.GUEST) 1 else 0

    override val linked: Boolean get() = link != null

    override val left: Boolean get() = role == NetRole.HOST && playedOver()?.let { it.header.id != guestDuel } == true

    /** A table opened after one was left waits for a guest over the old duel: it can be left too. */
    override val canLeave: Boolean get() = !left || hosting != null

    /** The duel on the table, when it was played over a network and is no what-if of one. */
    private fun playedOver(): DuelGame? = d.game?.takeIf { d.replayer.origin == null && NetReplay.networked(it) }

    /**
     * A duel played over a network stays at the host's seat when its table is left, and when it is read back from its file: it
     * holds the other player's hidden cards, and this screen alone would turn them face-up.
     */
    override fun readBack() {
        if (role != null) return
        val g = playedOver() ?: return
        role = NetRole.HOST
        d.bottom = 0
        peer = g.header.seats.getOrNull(1)?.name
        netStatus = "You left this table"
    }

    /** Another duel on the table: the one a guest sat in is left, and they are told. One still waited for goes on waiting. */
    override fun dealt() {
        if (!dealing && role == NetRole.HOST && (guestDuel != null || hosting == null)) leave()
    }

    /** Whose answer the table waits on now, if anyone's. */
    override val waitingFor: Int?
        get() = when (role) {
            NetRole.GUEST -> remoteWaiting
            NetRole.HOST -> if (left) null else d.game?.state?.window?.responder
            null -> null
        }

    /** Where the person's drag acts as another seat than the card's: a guest. */
    override fun dragActor(): Int? = if (role == NetRole.GUEST) mySeat else null

    /** Opens a table on the local network with [mine] at the host's seat; the code to share comes back in [netCode]. */
    override fun host(mine: SeatSetup) {
        leave()
        role = NetRole.HOST
        peer = null
        hostSeat = mine
        d.bottom = 0
        netStatus = "Opening the table…"
        val h = DuelHosting(onGuest = ::guestArrived, onProblem = { d.problem = it })
        hosting = h
        d.scope.launch {
            val code = runCatching { h.open() }.getOrNull()
            if (code == null) {
                d.problem = "No local network to open a table on. Join the same Wi-Fi as the other player."
                leave()
            } else {
                netCode = code
                netStatus = "Waiting for someone to join"
            }
        }
    }

    /** Wrong codes per address (the red team, 2026-10): kept for the app's lifetime, so opening a new table resets nothing. */
    private val helloGate = HelloGate()
    /** The address of the device on [link], which [helloGate] counts its codes under. */
    private var linkFrom = ""

    private fun guestArrived(socket: java.net.Socket) {
        if (link != null) { runCatching { socket.close() }; return }
        linkFrom = socket.inetAddress?.hostAddress.orEmpty()
        greeted = false
        val l = DuelLink(socket, ::hostHears) { _ ->
            link = null
            if (greeted) says("${peer ?: "The other player"} left. They can join again with the same code.")
            greeted = false
        }
        link = l
        l.start()
        // The one seat is not held by a device that never says who it is.
        d.scope.launch {
            delay(HELLO_MS)
            if (link === l && !greeted) turnAway("The table heard nothing. Join again with its code.")
        }
    }

    /** The other player is gone: said on the page too, since the table's own row is not on a desk's. */
    private fun says(words: String) {
        netStatus = words
        d.problem = words
    }

    /** Whoever is on [link] gave the table's code: until then nothing is sent there, and nothing it asks is done. */
    private var greeted = false

    private fun turnAway(why: String) {
        link?.run { send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(why)); close() }
        link = null
        greeted = false
    }

    /** Whether the duel on the table is the one the guest sits in: no other of the host's is the guest's to see or to move in. */
    private fun guests(g: DuelGame): Boolean = greeted && g.header.id == guestDuel

    private fun hostHears(w: com.kaiharimoto.mastertool.core.duel.net.Wire) {
        val l = link ?: return
        val h = hosting ?: return
        if (!greeted && w !is com.kaiharimoto.mastertool.core.duel.net.Wire.Hello) { turnAway("The code is not this table's."); return }
        when (w) {
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Hello -> {
                helloGate.judge(w, h.secret, linkFrom, Duels.now())?.let { why ->
                    l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(why)); l.close(); link = null; return
                }
                // A guest who sat down before comes back to the duel in play — by its token, or, when its app
                // restarted and lost it, by its name. Never a new deal over a duel a guest is in (1.0.85).
                val seated = guestToken != null && d.game != null && d.game?.header?.id == guestDuel && role == NetRole.HOST
                val back = seated && w.token != null && w.token == guestToken
                if (seated && !back) {
                    l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected("A duel is in play at this table.")); l.close(); link = null; return
                }
                greeted = true
                guestWindows = w.windows
                if (!back) {
                    val mine = hostSeat ?: return
                    guestToken = java.util.UUID.randomUUID().toString()
                    dealing = true
                    d.start(
                        DuelHeader(
                            id = NetReplay.id(Duels.now()),
                            seed = java.security.SecureRandom().nextLong(),
                            seats = listOf(mine, DuelHost.guestSeat(w)),
                            created = Duels.now(),
                            // The dice decide who goes first over the network too (1.0.87): each player throws their own.
                            openingRoll = d.opener.openingRoll,
                        ),
                    )
                    dealing = false
                    role = NetRole.HOST
                    guestDuel = d.game?.header?.id
                }
                peer = DuelHost.guestSeat(w).name
                netStatus = "Playing ${peer} over the network"
                d.setupOpen = false
                sentTo = 0
                l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Welcome(1, guestToken!!, hostSeat?.name.orEmpty()))
                sendUpdate()
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Intent -> {
                val g = d.game ?: return
                if (!guests(g)) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, "The host has put another duel on the table")); return }
                val (resolved, why) = DuelHost.resolve(g.state, 1, g.header.seed, w.actions)
                if (resolved == null) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, why ?: "No")); return }
                // The guest's own move, written as the guest's (Phase C): the host's log keeps whose seat was whose.
                val r = DuelHost.act(g, 1, resolved, windows(), w.force, Duels.now(), by = d.provenance().copy(by = Provenance.GUEST))
                if (!r.ok) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, r.problem ?: "No")); return }
                d.game = r.game
                d.save()
                sendUpdate()
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.TakeBack -> if (w.ask) {
                takeBackAsked = 1
            } else if (w.yes) {
                // Honoured only as the answer to the host's own ask (1.0.85: before, any yes undid the host).
                if (hostAskedTakeBack) { hostAskedTakeBack = false; takeBack(0) }
            } else {
                hostAskedTakeBack = false
                d.problem = "${peer ?: "They"} would rather you did not take it back"
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.SetWindows -> guestWindows = w.windows
            com.kaiharimoto.mastertool.core.duel.net.Wire.Bye -> { says("${peer ?: "The other player"} left the table."); link?.close(); link = null }
            else -> Unit
        }
    }

    private fun windows(): Map<Int, String> = mapOf(0 to myWindows, 1 to guestWindows)

    override fun hostAct(actions: List<DuelAction>, seat: Int, aside: Boolean): Boolean {
        val g = d.game ?: return false
        if (left) { d.problem = NetReplay.LEFT; return false }
        val r = DuelHost.act(g, seat, actions, windows(), forceNext, Duels.now(), by = d.provenance(), aside = aside)
        if (!aside) forceNext = false
        // A move made after asking to take back the last one: the ask is over.
        if (!aside && actions.any { !it.social }) hostAskedTakeBack = false
        if (!r.ok) { d.problem = r.problem; return false }
        d.game = r.game
        d.problem = null
        d.save()
        sendUpdate()
        return true
    }

    private fun sendUpdate(takeBackFrom: Int? = null) {
        val g = d.game?.takeIf(::guests) ?: return
        val l = link ?: return
        sentTo = minOf(sentTo, g.cursor)
        l.send(DuelHost.update(g, 1, sentTo, g.header.seed, d.catalog, takeBackFrom, folds = d.folds(g)))
        sentTo = g.cursor
    }

    /** Joins the table [code] names, with [mine] as this player's deck. */
    override fun join(code: String, mine: SeatSetup) {
        val table = PairCode.decode(code) ?: run { d.problem = "That is not a table's code"; return }
        leave()
        role = NetRole.GUEST
        peer = null
        d.bottom = 1
        netStatus = "Joining…"
        d.scope.launch {
            val socket = runCatching { dial(table) }.getOrElse {
                d.problem = "Could not reach the table at ${table.host}. Both of you need to be on the same network."
                leave()
                return@launch
            }
            val l = DuelLink(socket, ::guestHears) { _ ->
                link = null
                says("The table closed. Join again with the same code to sit back down.")
            }
            link = l
            l.start()
            joinedSecret = table.secret
            if (token == null) token = runCatching { d.store.read(tokenPath(table.secret))?.trim() }.getOrNull()
            l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Hello(name = mine.name, main = mine.main, extra = mine.extra, deckName = mine.deckName, secret = table.secret, token = token, windows = myWindows))
        }
    }

    private fun guestHears(w: com.kaiharimoto.mastertool.core.duel.net.Wire) {
        when (w) {
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Welcome -> {
                token = w.token
                joinedSecret?.let { secret ->
                    val t = w.token
                    d.scope.launch { runCatching { d.store.write(tokenPath(secret), t) } }
                }
                peer = w.hostName.ifBlank { "Host" }
                netStatus = "Playing $peer over the network"
                d.setupOpen = false
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Update -> {
                remote = DuelMirror.game(w.view, DuelHeader(id = "remote"))
                val first = w.lines.firstOrNull()?.i ?: w.cursor
                remoteLines = remoteLines.filter { it.i < first && it.i < w.cursor } + w.lines
                remoteWaiting = w.waitingFor
                takeBackAsked = w.takeBackFrom
            }
            // The host left, or put another duel there: this seat's table stays as it was last sent.
            com.kaiharimoto.mastertool.core.duel.net.Wire.Bye -> { says("${peer ?: "The host"} left the table."); link?.close(); link = null }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Refused -> d.problem = w.reason
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected -> { d.problem = w.reason; leave() }
            else -> Unit
        }
    }

    override fun ask(actions: List<DuelAction>): Boolean {
        val l = link ?: run { d.problem = "Not connected to the table"; return false }
        l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Intent(++seq, actions, forceNext))
        forceNext = false
        return true
    }

    private var hostAskedTakeBack = false

    /** Asks the other player to let this one take back its last move. */
    override fun askTakeBack() {
        if (left) { d.problem = NetReplay.LEFT; return }
        when (role) {
            NetRole.GUEST -> link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.TakeBack(ask = true))
            NetRole.HOST -> { hostAskedTakeBack = true; sendUpdate(takeBackFrom = 0) }
            null -> Unit
        }
        d.problem = "Asked ${peer ?: "the other player"} to let you take it back"
    }

    /** The answer to a take-back request shown to this player. */
    override fun answerTakeBack(yes: Boolean) {
        val asker = takeBackAsked ?: return
        takeBackAsked = null
        when (role) {
            NetRole.HOST -> if (yes) takeBack(asker) else link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(0, "${hostSeat?.name ?: "The host"} would rather you did not take it back"))
            NetRole.GUEST -> link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.TakeBack(ask = false, yes = yes))
            null -> Unit
        }
    }

    /** [seat]'s last move undone on the host's table, when it is that seat's. */
    private fun takeBack(seat: Int) {
        val g = d.game ?: return
        // The shuffle after the host's look is nobody's move: the one before it is what was asked about.
        var at = g
        while (DuelHost.looked(at)) at = at.undoMove()
        if (at.lastMove?.seat != seat) {
            // Whoever asked hears why, as a guest of the Lounge does.
            val why = "The last move is not theirs to take back"
            if (seat == 0) d.problem = why else link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(0, why))
            return
        }
        // Words said since the move stay, before it now: the guest is sent the log from there again.
        var next = at.undoMove()
        // And the Deck's order, which the host saw, does not come back with it.
        if (at !== g) next = DuelHost.act(next, 0, listOf(DuelAction.Shuffle(0, PileKind.DECK)), windows(), at = Duels.now(), by = d.provenance(), aside = true).game
        d.game = next
        sentTo = minOf(sentTo, next.sharedWith(g))
        d.save()
        sendUpdate()
    }

    /** Leaves the networked table; the duel stays on this device, as this seat saw it ([readBack]). */
    override fun leave() {
        link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Bye)
        link?.close()
        link = null
        hosting?.close()
        hosting = null
        if (role == NetRole.GUEST) { remote = null; remoteLines = emptyList(); d.bottom = 0 }
        role = null
        netCode = null
        netStatus = null
        peer = null
        remoteWaiting = null
        takeBackAsked = null
        // The guest seat and its token belong to that table only (1.0.85: a second hosted game refused every guest).
        guestToken = null
        guestDuel = null
        d.attacking = null
        hostAskedTakeBack = false
        d.aiWatch.forgetTriggers(clearWatches = false)
        readBack()
    }

    companion object {
        /** How long a device that found the table has to give its code. */
        const val HELLO_MS = 10_000L
    }
}

package com.kaiharimoto.neue.duel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.duel.Attack
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.net.Asked
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.HelloGate
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.NetReplay
import com.kaiharimoto.mastertool.core.duel.net.PairCode
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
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
    private var windowNo by mutableStateOf(0)
    override val window: Int get() = if (role == NetRole.GUEST) windowNo else d.game?.state?.window?.entry ?: 0
    override val asking: Boolean get() = role == NetRole.GUEST && asked.waiting
    /** A seat asking to take back its last move, for the other player to answer. */
    override var takeBackAsked by mutableStateOf<Int?>(null)
    /** The next move goes ahead though a response window waits ("Go on anyway"). */
    override var forceNext = false
    /** This player's own response windows, set by the page from its settings. */
    override var myWindows: String = Windows.ACTIVATIONS
        set(value) { field = value; tellWindows() }
    /** What the host was last told of [myWindows]. */
    private var toldWindows: String? = null
    private var guestWindows: String = Windows.ACTIVATIONS
    private var hosting by mutableStateOf<DuelHosting?>(null)
    private var link by mutableStateOf<DuelLink?>(null)
    private var hostSeat: SeatSetup? = null
    /** The table being looked for: what is found once it was left, or another is, is let go of unheard (B153). */
    private var lookedFor: Any? = null
    private var guestToken: String? = null
    /** The duel [guestToken] sits in: a token is never a seat at another duel (1.0.85). */
    private var guestDuel by mutableStateOf<String?>(null)
    /** The guest's own duel is being dealt: not another one put in its place. */
    private var dealing = false
    /** The seat given at the table [joinedSecret] names, and at no other: another host is never handed it (B173). */
    private var token: String? = null
    private var joinedSecret: Int? = null
    /** The guest has just taken its seat, and has not seen the table yet. */
    private var arrived = false

    /**
     * The guest's seat token, kept on disk per table (1.0.85): an app that restarts mid-duel comes back by it, so the
     * host never has to let anyone back in by name alone.
     */
    private fun tokenPath(secret: Int) = "net/seat-$secret.txt"
    private var sentTo = 0
    private val asked = Asked()
    /** The guest's last move that was answered, made or refused, on this link. */
    private var guestHeard = 0
    /** The guest has its own Deck open on its screen, and is told what is in it. */
    private var guestLooks = false
    private val deck = OpenDeck(DuelHeader(id = "remote"), { remote = it }) { link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Look(it)) }
    /** The host at the table joined says that it tells what is in a Deck laid open: an older app does not. */
    private var tells = false
    override val closed: DuelGame? get() = deck.closed.takeIf { role == NetRole.GUEST }
    override val deckTold: Boolean get() = deck.names != null
    override val attack: Attack? get() = deck.attack
    override fun looks(open: Boolean): Boolean {
        if (role != NetRole.GUEST) return true
        if (tells) deck.looks(open)
        return tells || !open
    }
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
            if (hosting !== h) { h.close(); return@launch }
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

    /** Somebody at the door while [link] is taken, and its address: heard no further than what it says first ([atTheDoor]). */
    private class Door(val link: DuelLink, val from: String)
    private var door: Door? = null

    private fun guestArrived(socket: java.net.Socket) {
        // One at the table and one at its door; whoever else comes is let go of.
        if (link != null && door != null) { runCatching { socket.close() }; return }
        val from = socket.inetAddress?.hostAddress.orEmpty()
        lateinit var l: DuelLink
        l = DuelLink(socket, { w -> if (link === l) hostHears(w) else if (door?.link === l) atTheDoor(w) }) { _ ->
            if (door?.link === l) door = null
            if (link !== l) return@DuelLink
            link = null
            if (greeted) says("${peer ?: "The other player"} left. They can join again with the same code.")
            greeted = false
        }
        if (link == null) sits(l, from) else door = Door(l, from)
        l.start()
        // The one seat, and the place at the door, are not held by a device that never says who it is.
        d.scope.launch {
            delay(HELLO_MS)
            if (link === l && !greeted) turnAway(SILENT)
            if (door?.link === l) { door = null; l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(SILENT)); l.close() }
        }
    }

    private fun sits(l: DuelLink, from: String) {
        link = l
        linkFrom = from
        greeted = false
    }

    /**
     * What the device at the door says first (B712). The guest itself comes back this way while its old link still stands: it
     * joined again before its goodbye was heard, or its network ended with none. The seat is its token's, so the old link is let
     * go of. A link that has not given the code holds no seat, and gives way to one that has. Nobody else is let in.
     */
    private fun atTheDoor(w: com.kaiharimoto.mastertool.core.duel.net.Wire) {
        val (l, from) = door?.let { it.link to it.from } ?: return
        val h = hosting ?: return
        door = null
        val why = if (w !is com.kaiharimoto.mastertool.core.duel.net.Wire.Hello) "The code is not this table's."
        else helloGate.judge(w, h.secret, from, Duels.now()) ?: TAKEN.takeUnless { link == null || !greeted || isTheGuest(w) }
        if (why != null) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(why)); l.close(); return }
        turnAway("This seat was taken up again from elsewhere.")
        sits(l, from)
        hostHears(w)
    }

    /** Whether [w] holds the token of the seat at the duel in play here. */
    private fun isTheGuest(w: com.kaiharimoto.mastertool.core.duel.net.Wire.Hello): Boolean =
        guestToken != null && w.token == guestToken && d.game != null && d.game?.header?.id == guestDuel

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
                val back = seated && isTheGuest(w)
                if (seated && !back) {
                    l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(TAKEN)); l.close(); link = null; return
                }
                // Its duel would be dealt under the room's that this screen sits at: whoever comes now comes again later.
                if (!back && d.network !== this) {
                    l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected(ELSEWHERE)); l.close(); link = null; return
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
                guestHeard = 0
                guestLooks = false
                l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Welcome(1, guestToken!!, hostSeat?.name.orEmpty(), looks = true))
                sendUpdate()
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Intent -> {
                guestHeard = w.seq
                val g = d.game ?: return
                if (!guests(g)) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, "The host has put another duel on the table")); return }
                val (resolved, why) = DuelHost.resolve(g.state, 1, g.header.seed, w.actions, w.deck)
                if (resolved == null) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, why ?: "No")); return }
                DuelHost.late(g, 1, resolved, w.seen)?.let { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, it)); return }
                // The guest's own move, written as the guest's (Phase C): the host's log keeps whose seat was whose.
                val r = DuelHost.act(g, 1, DuelHost.settle(g.state, 1, resolved, d.catalog), windows(), w.force, Duels.now(), by = d.provenance().copy(by = Provenance.GUEST))
                if (!r.ok) { l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(w.seq, r.problem ?: "No")); return }
                d.game = r.game
                d.save()
                sendUpdate()
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.TakeBack -> if (w.ask) {
                if (d.game?.let(::guests) == true) takeBackAsked = 1
            } else if (w.yes) {
                // Honoured only as the answer to the host's own ask (1.0.85: before, any yes undid the host).
                if (hostAskedTakeBack) { hostAskedTakeBack = false; takeBack(0) }
            } else {
                hostAskedTakeBack = false
                d.problem = "${peer ?: "They"} would rather you did not take it back"
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.SetWindows -> guestWindows = w.windows
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Look -> if (w.open != guestLooks) { guestLooks = w.open; sendUpdate(takeBackFrom = if (hostAskedTakeBack) 0 else null) }
            com.kaiharimoto.mastertool.core.duel.net.Wire.Bye -> { says("${peer ?: "The other player"} left the table."); link?.close(); link = null }
            else -> Unit
        }
    }

    private fun windows(): Map<Int, String> = mapOf(0 to myWindows, 1 to guestWindows)

    override fun hostAct(actions: List<DuelAction>, seat: Int): Boolean {
        val g = d.game ?: return false
        if (left) { d.problem = NetReplay.LEFT; return false }
        val r = DuelHost.act(g, seat, actions, windows(), forceNext, Duels.now(), by = d.provenance())
        forceNext = false
        // A move made after asking to take back the last one: the ask is over.
        if (actions.any { !it.social }) hostAskedTakeBack = false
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
        l.send(DuelHost.update(g, 1, sentTo, g.header.seed, d.catalog, takeBackFrom, folds = d.folds(g), open = guestLooks).copy(heard = guestHeard))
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
        val looks = Any()
        lookedFor = looks
        d.scope.launch {
            val found = runCatching { dial(table) }
            if (lookedFor !== looks) { found.onSuccess { runCatching { it.close() } }; return@launch }
            lookedFor = null
            val socket = found.getOrElse {
                d.problem = "Could not reach the table at ${table.host}. Both of you need to be on the same network."
                leave()
                return@launch
            }
            val l = DuelLink(socket, ::guestHears) { _ ->
                link = null
                says("The table closed. Join again with the same code to sit back down." + if (asked.waiting) Asked.MAY_BE_LOST else "")
            }
            link = l
            asked.again()
            l.start()
            if (joinedSecret != table.secret) token = null
            joinedSecret = table.secret
            if (token == null) token = runCatching { d.store.read(tokenPath(table.secret))?.trim() }.getOrNull()
            toldWindows = myWindows
            l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Hello(name = mine.name, main = mine.main, extra = mine.extra, deckName = mine.deckName, secret = table.secret, token = token, windows = myWindows))
        }
    }

    private fun guestHears(w: com.kaiharimoto.mastertool.core.duel.net.Wire) {
        asked.hears(w)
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
                arrived = true
                tells = w.looks
                deck.again()
                tellWindows()
            }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Update -> {
                DuelMirror.refusal(w.view)?.let { d.problem = it; return }
                deck.hears(w)
                val first = w.lines.firstOrNull()?.i ?: w.cursor
                remoteLines = remoteLines.filter { it.i < first && it.i < w.cursor } + w.lines
                if (w.waitingFor != remoteWaiting || w.lines.any { !it.chat && it.seat != mySeat }) windowNo++
                remoteWaiting = w.waitingFor
                takeBackAsked = w.takeBackFrom
                d.line.deckCame()
                // The code of a game that has ended still leads to it, and looks as if nothing had been done (B187).
                if (arrived && remote?.state?.let(DuelResults::ending) != null) d.problem = OVER
                arrived = false
            }
            // The host left, or put another duel there: this seat's table stays as it was last sent.
            com.kaiharimoto.mastertool.core.duel.net.Wire.Bye -> { says("${peer ?: "The host"} left the table."); link?.close(); link = null }
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Refused -> d.problem = w.reason
            is com.kaiharimoto.mastertool.core.duel.net.Wire.Rejected -> { d.problem = w.reason; leave() }
            else -> Unit
        }
    }

    /** The host is told when this guest changes what waits for it (B173): once it has its seat, since nothing is heard before. */
    private fun tellWindows() {
        val l = link?.takeIf { role == NetRole.GUEST && peer != null } ?: return
        if (toldWindows == myWindows) return
        toldWindows = myWindows
        l.send(com.kaiharimoto.mastertool.core.duel.net.Wire.SetWindows(myWindows))
    }

    override fun ask(actions: List<DuelAction>): Boolean {
        val l = link ?: run { d.problem = "Not connected to the table"; return false }
        val intent = asked.intent(actions, forceNext, deck.names) ?: run { d.problem = Asked.ON_ITS_WAY; return false }
        l.send(intent)
        forceNext = false
        return true
    }

    private var hostAskedTakeBack = false

    /** Asks the other player to let this one take back its last move. */
    override fun askTakeBack() {
        if (left) { d.problem = NetReplay.LEFT; return }
        when (role) {
            NetRole.GUEST -> if (asked.takesBack()) link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.TakeBack(ask = true))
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
        val next = g.takenBack(seat)
        if (next == null) {
            // Whoever asked hears why, as a guest of the Lounge does.
            val why = "The last move is not theirs to take back"
            if (seat == 0) d.problem = why else link?.send(com.kaiharimoto.mastertool.core.duel.net.Wire.Refused(0, why))
            return
        }
        // Words said since the move stay, before it now: the guest is sent the log from there again.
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
        door?.link?.close()
        door = null
        hosting?.close()
        hosting = null
        lookedFor = null
        if (role == NetRole.GUEST) { deck.forget(); remote = null; remoteLines = emptyList(); d.bottom = 0 }
        role = null
        d.line.left()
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
        private const val SILENT = "The table heard nothing. Join again with its code."
        private const val OVER = "You are back at the same table, and this game is over. For another, the host leaves it and opens a new one."
        private const val ELSEWHERE = "The host is at another table just now. Join again in a while."
        private const val TAKEN = "A duel is in play at this table."
    }
}

package com.kaiharimoto.neue.lounge

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.Lounge
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAsk
import com.kaiharimoto.mastertool.core.duel.lounge.DeckInfo
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeDecks
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeResult
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeRules
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeTalk
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWords
import com.kaiharimoto.mastertool.core.duel.lounge.Room
import com.kaiharimoto.mastertool.core.duel.lounge.RoomAiMemo
import com.kaiharimoto.mastertool.core.duel.lounge.RoomAiTurn
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Seat
import com.kaiharimoto.mastertool.core.duel.lounge.TalkEntry
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchPrompt
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.files.FreeId
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.FileToChange
import com.kaiharimoto.neue.platform.UnreadableFile
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import java.io.File
import java.security.SecureRandom

/**
 * The Lounge on kai's computer (`docs/LOUNGE.md`): who is here, the rooms, every room's duel, and what each member is
 * sent. Pure rules come from `:core` ([LoungeRules], [RoomTable]); this keeps their state, the members' tokens and
 * decks on disk under [dir] (`<data>/lounge/`), and the connections. Everything runs on the main thread — a handful of
 * friends, a message at a time — so the window's own Lounge screen reads the same state the server changes.
 *
 * A connection is a [Session]: whatever carries it (the server's WebSocket, kai's own window in-process) hands it what
 * arrives and closes it when it goes.
 */
class LoungeHost(
    private val dir: File,
    /** The pool's names and kinds, for the log's words. */
    private val catalog: () -> DuelCatalog,
    /** A duel finished in a room, kept with kai's replays. */
    private val keep: (name: String, game: DuelGame) -> Unit = { _, _ -> },
    private val now: () -> Long = { Duels.now() },
    /** A finished duel's record, kept with kai's (kind `lounge`). */
    private val record: (DuelResult) -> Unit = {},
    /** Something kai alone is told, at this computer. */
    private val tell: (String) -> Unit = {},
    /** Ai's players, on kai's connection (L5); null while Ai is off on kai's computer. */
    private val ai: () -> LoungeAiPlayers? = { null },
    /** kai's rules for a legal deck (the builder's), or null when nothing is checked. */
    private val legality: () -> LoungeLegality? = { null },
    /** A printing as its card, for the print of the deck a duel was played with: the same deck as at kai's own table (B106). */
    private val cards: () -> ((CardId) -> Card?)? = { null },
    /** How long a game's end stands, in ms, before it counts: a slip of the life points can be taken back until then (B211). */
    private val endStands: Long = ENDS_MS,
) {
    private val scope = Background.scope("the Lounge's door", Dispatchers.Main)
    private val random = SecureRandom()

    var lounge by mutableStateOf(Lounge())
        private set
    private val tables = HashMap<String, RoomTable>()
    private val sessions = LinkedHashMap<String, Session>()
    private val seen = HashMap<String, LoungeWire.Seated>()
    private val sentTo = HashMap<String, Int>()
    /**
     * How much waits for each member, as their page says when they sit down: theirs at whatever seat they are, and kept while they
     * are away. None for whoever has said nothing: they are asked as everybody is.
     */
    private val chosen = HashMap<String, String>()
    /** The last move each member asked for that was answered: kept while they are away, so that their page knows what was lost. */
    private val heard = HashMap<String, Int>()
    /** Why that move was not made, where it was refused: the answer goes with a line that dies. */
    private val unmade = HashMap<String, String>()
    /** When this computer was last known to be awake, and when it last woke. */
    private var awake: Long? = null
    private var woke: Long? = null
    /** Whoever has their own Deck open on their screen: the duel and the seat it is open at, and nothing at any other. */
    private val looks = HashMap<String, Pair<String, Int>>()
    private val dirty = HashSet<String>()
    private var members: List<KeptMember> = emptyList()
    /** Who has no connection any more, and since when: after [AWAY_MS] they leave, and their place and name are free. */
    private val away = HashMap<String, Long>()
    /** When each guest never seen before was let in, for as long as an hour. */
    private val newLately = ArrayDeque<Long>()
    private var ticker: Job? = null
    private var roomCount = 0

    /** One connection: a member once it has said hi. */
    inner class Session(private val out: (LoungeWire) -> Unit, private val close: () -> Unit) {
        var member: String? = null
            internal set

        fun send(w: LoungeWire) = runCatching { out(w) }.let { }

        /** What the connection carried in. */
        fun hear(w: LoungeWire) = handle(this, w)

        /** The connection went. */
        fun gone() = dropped(this)

        fun shut() = runCatching { close() }.let { }
    }

    fun open(out: (LoungeWire) -> Unit, close: () -> Unit = {}): Session {
        if (ticker == null) {
            val kept = readMembers()
            membersHeld = kept == null
            members = kept.orEmpty()
            ticker = scope.launch {
                // not ambient: off the frame thread: the Lounge's quarter-minute tick to its guests while the door is open
                while (isActive) {
                    delay(15_000)
                    tick()
                }
            }
        }
        return Session(out, close)
    }

    /** Time went by: seats held too long are let go of, and whoever has been away as long leaves. */
    internal fun tick() {
        wakes()
        change(LoungeAsk.Tick(now()))
        // Someone whose seat is still held is not gone yet.
        away.filter { (id, since) -> now() - since >= AWAY_MS && lounge.seatOf(id) == null }.keys.forEach {
            away.remove(it)
            chosen.remove(it)
            heard.remove(it)
            unmade.remove(it)
            change(LoungeAsk.Leave(it))
        }
        push()
    }

    /**
     * This computer slept, its lid shut: nobody could come back meanwhile, and the line through the tunnel is only now being laid
     * again. Whoever was away is away from now on, their seat held as long as any, and a game's end stands anew.
     */
    private fun wakes() {
        val at = now()
        val slept = awake?.let { at - it >= SLEPT_MS } == true
        awake = at
        if (!slept) return
        woke = at
        away.keys.toList().forEach { away[it] = at; change(LoungeAsk.Drop(it, at)) }
    }

    /** The Lounge closed: everyone told, every room's duel kept. */
    fun shutdown() {
        tables.keys.toList().forEach(::stopAi)
        (talks.keys + talkers.keys.map { it.first }).toSet().forEach(::stopTalk)
        tables.keys.toList().forEach { noteEnded(it, moveOn = false, atOnce = true) }
        // Opened anew, by another passcode perhaps, it counts from nothing.
        newLately.clear()
        tables.forEach { (room, t) -> keepGame(room, t) }
        tables.clear()
        ended.clear()
        chats.clear()
        sessions.values.toList().forEach { it.send(LoungeWire.Rejected("kai closed the Lounge")); it.shut() }
        sessions.clear()
        lounge = Lounge()
        seen.clear()
        away.clear()
        chosen.clear()
        heard.clear()
        unmade.clear()
        awake = null
        woke = null
        told.clear()
        ticker?.cancel()
        ticker = null
    }

    // ---- what arrives -------------------------------------------------------------------------------------

    private fun handle(s: Session, w: LoungeWire) {
        wakes()
        val me = s.member
        if (w is LoungeWire.Hi) { hi(s, w); push(); return }
        if (me == null) { s.send(LoungeWire.Refused("Say hi first")); return }
        // What was still in a line its page has left for another: that page is told that it never came, so it may not come late.
        if (sessions[me] !== s) return
        if (w == LoungeWire.Beat) return s.send(w)
        when (w) {
            is LoungeWire.Create -> act(s, LoungeAsk.Create(me, "r${++roomCount}-${(random.nextInt() ushr 8).toString(36)}", w.name))
            is LoungeWire.Enter -> act(s, LoungeAsk.Enter(me, w.room))
            is LoungeWire.Sit -> {
                fun at() = lounge.seatOf(me)?.let { (room, seat) -> room.id to seat }
                val was = at()
                // Their page says it as they sit down; an older one only where it is not the usual.
                if (act(s, LoungeAsk.Sit(me, w.seat, now(), w.room)) && at() != was) chosen.remove(me)
            }
            LoungeWire.Stand -> act(s, LoungeAsk.Stand(me))
            is LoungeWire.Ready -> ready(s, me, w.deck)
            is LoungeWire.Swap -> act(s, w.yes?.let { LoungeAsk.AnswerSwap(me, it) } ?: LoungeAsk.AskSwap(me))
            is LoungeWire.AiSeat -> seatAi(s, me, w)
            is LoungeWire.RoomSet -> act(s, LoungeAsk.SetRoom(me, w.room, w.ai, w.publicOnly, w.bestOf, w.legalOnly, w.aiStrength))
            is LoungeWire.Side -> side(s, me, w)
            is LoungeWire.Close -> if (act(s, LoungeAsk.Close(me, w.room))) { stopAi(w.room); noteEnded(w.room, moveOn = false, atOnce = true); forgetMatch(w.room); stopTalk(w.room); chats.remove(w.room); tables.remove(w.room)?.let { keepGame(w.room, it) } }
            is LoungeWire.Kick -> kick(s, me, w.who)
            is LoungeWire.Say -> say(me, w.text)
            LoungeWire.Decks -> s.send(LoungeWire.DeckList(deckList(me), rulesWords()))
            is LoungeWire.Check -> check(s, w.text)
            is LoungeWire.DeckGet -> readDeck(me, w.id)?.let { s.send(LoungeWire.Deck(w.id, it.name, it.text)) } ?: s.send(LoungeWire.Refused("That deck is gone"))
            is LoungeWire.DeckSave -> saveDeck(s, me, w)
            is LoungeWire.DeckDelete -> { deckFile(me, w.id)?.let { it.delete(); told.remove(it) }; s.send(LoungeWire.DeckList(deckList(me), rulesWords())) }
            LoungeWire.End -> end(s, me)
            is LoungeWire.AskAi -> askAi(s, me, w)
            is LoungeWire.Table -> if (w.wire is Wire.Look || w.wire is Wire.SetWindows) { ownTable(s, me, w.wire); return } else table(s, me, w.wire)
            LoungeWire.Bye -> dropped(s)
            else -> Unit
        }
        push()
    }

    private fun hi(s: Session, w: LoungeWire.Hi) {
        if (w.proto != LoungeWire.PROTO) {
            s.send(LoungeWire.Rejected("This page is another version of the Lounge (${w.proto}, kai's ${LoungeWire.PROTO}). Reload it."))
            s.shut()
            return
        }
        val known = w.token?.let { t -> members.firstOrNull { it.token == Sha256.hex(t) } }
        val id = known?.id ?: "m" + (random.nextLong() ushr 1).toString(36)
        val token = w.token?.takeIf { known != null } ?: ((random.nextLong() ushr 1).toString(36) + (random.nextLong() ushr 1).toString(36))
        val nick = w.nick.ifBlank { known?.nick.orEmpty() }.let { if (known != null) LoungeRules.again(lounge, id, it) else it }
        // A seat whose time ran out this moment is let go before anyone is back in it.
        change(LoungeAsk.Tick(now()))
        while (newLately.firstOrNull()?.let { now() - it >= HOUR_MS } == true) newLately.removeFirst()
        if (known == null && newLately.size >= NEW) { s.send(LoungeWire.Refused("Many new guests came within the hour: try again later. Whoever was here before comes in as ever.")); return }
        // Full, whoever holds no seat and has been away for longer than a line blinks makes room: one who keeps no deck here first,
        // then the longest away.
        if (lounge.member(id) == null && lounge.members.size >= LoungeRules.MAX_MEMBERS) {
            away.filter { (them, since) -> now() - since >= GONE_MS && lounge.seatOf(them) == null }.entries.sortedBy { it.value }.map { it.key }
                .let { gone -> gone.firstOrNull { deckDir(it).list().isNullOrEmpty() } ?: gone.firstOrNull() }
                ?.let { away.remove(it); chosen.remove(it); heard.remove(it); unmade.remove(it); change(LoungeAsk.Leave(it)) }
        }
        when (val r = LoungeRules.apply(lounge, LoungeAsk.Join(id, nick))) {
            is LoungeResult.No -> { s.send(LoungeWire.Refused(r.why)); return }
            is LoungeResult.Ok -> lounge = r.lounge
        }
        // The same connection as someone else: whoever it was is away now (B214), unless they are here on another.
        s.member?.takeIf { it != id && sessions[it] === s }?.let { leaves(it) }
        // One connection a member: an older one (another tab) is let go.
        sessions.remove(id)?.takeIf { it !== s }?.let { it.send(LoungeWire.Rejected("You joined again elsewhere")); it.shut() }
        s.member = id
        sessions[id] = s
        away.remove(id)
        if (known == null) newLately += now()
        seen.remove(id)
        val kept = KeptMember(id, lounge.member(id)?.nick ?: nick, Sha256.hex(token))
        members = members.filter { it.id != id } + kept
        writeMembers()
        s.send(LoungeWire.Welcome(id, token))
    }

    /** kai's own window joins as the host, in-process, with no token or passcode: it is kai's computer. */
    fun hostJoin(s: Session, nick: String) {
        when (val r = LoungeRules.apply(lounge, LoungeAsk.Join(HOST, nick.ifBlank { "kai" }, host = true))) {
            is LoungeResult.No -> { s.send(LoungeWire.Refused(r.why)); return }
            is LoungeResult.Ok -> lounge = r.lounge
        }
        s.member = HOST
        sessions[HOST] = s
        away.remove(HOST)
        seen.remove(HOST)
        s.send(LoungeWire.Welcome(HOST, ""))
        push()
    }

    private fun dropped(s: Session) {
        val id = s.member ?: return
        if (sessions[id] !== s) return
        wakes()
        leaves(id)
        push()
    }

    /** [id] has no connection from now on: away, their seat and their name held a while. */
    private fun leaves(id: String) {
        sessions.remove(id)
        seen.remove(id)
        away[id] = now()
        change(LoungeAsk.Drop(id, now()))
    }

    /** [ask] made if the rules allow it; else the asker is told why. */
    private fun act(s: Session, ask: LoungeAsk): Boolean = when (val r = LoungeRules.apply(lounge, ask)) {
        is LoungeResult.Ok -> { lounge = r.lounge; true }
        is LoungeResult.No -> { s.send(LoungeWire.Refused(r.why)); false }
    }

    private fun change(ask: LoungeAsk) {
        (LoungeRules.apply(lounge, ask) as? LoungeResult.Ok)?.let { lounge = it.lounge }
    }

    private fun kick(s: Session, me: String, who: String) {
        if (!act(s, LoungeAsk.Kick(me, who))) return
        sessions.remove(who)?.let { it.send(LoungeWire.Rejected("kai asked you to leave")); it.shut() }
        seen.remove(who)
        away.remove(who)
        chosen.remove(who)
        heard.remove(who)
        unmade.remove(who)
        members = members.filter { it.id != who }
        if (membersHeld) kicked += who
        writeMembers()
    }

    private fun say(me: String, text: String) {
        val t = LoungeWords.plain(text).take(MAX_SAY)
        if (t.isEmpty()) return
        val m = lounge.member(me) ?: return
        post(LoungeWire.Said(me, m.nick, t, m.room, now()))
    }

    /** What was said lately in each room and in the lobby (""), for whoever arrives. */
    private val chats = HashMap<String, ArrayDeque<LoungeWire.Said>>()

    /** [said] to everyone where it was said, and kept for whoever comes after. */
    private fun post(said: LoungeWire.Said) {
        val kept = chats.getOrPut(said.room.orEmpty()) { ArrayDeque() }
        kept += said
        while (kept.size > CHAT_KEEP) kept.removeFirst()
        lounge.members.filter { it.room == said.room }.forEach { sessions[it.id]?.send(said) }
    }

    // ---- the rooms' duels -----------------------------------------------------------------------------------

    private fun ready(s: Session, me: String, deckId: String) {
        val kept = readDeck(me, deckId) ?: run { s.send(LoungeWire.Refused("That deck is gone")); return }
        val deck = LoungeDecks.read(kept.text) ?: run { s.send(LoungeWire.Refused("That deck could not be read")); return }
        if (deck.main.isEmpty()) { s.send(LoungeWire.Refused("Bring a deck with a Main Deck")); return }
        LoungeDecks.tooLarge(deck)?.let { s.send(LoungeWire.Refused(it)); return }
        notLegalHere(me, deck)?.let { s.send(LoungeWire.Refused(it)); return }
        if (!act(s, LoungeAsk.Ready(me, deckId, kept.name))) return
        val (room, _) = lounge.seatOf(me) ?: return
        if (room.canStart) start(room.id)
    }

    private fun start(roomId: String) {
        val room = lounge.room(roomId) ?: return
        val players = ai()
        // A match's later games deal the decks as sided, the loser's choice going first; game one reads the kept decks.
        val match = room.match?.takeIf { LoungeMatch.ready(it) }
        val decks = room.seats.mapIndexed { i, seat ->
            match?.let { sidedDecks[roomId]?.getOrNull(i) ?: registered[roomId]?.getOrNull(i) } ?: run {
                // Ai plays the deck of whoever sat it down.
                val m = seat.member ?: seat.aiDeckOf?.takeIf { seat.ai } ?: return
                val kept = seat.deck?.let { readDeck(m, it) } ?: return
                LoungeDecks.read(kept.text)?.takeIf { LoungeDecks.tooLarge(it) == null } ?: return
            }
        }
        // The room's rule once more, on the very decks to be dealt: a deck may be another since it was readied, or the rule newer.
        // Its player keeps the seat, and is told alone which deck and why; Ai stands up from one it may not play.
        if (match == null && room.legalOnly) {
            val not = decks.map { issues(it).firstOrNull() }
            if (not.any { it != null }) {
                room.seats.forEachIndexed { i, seat ->
                    val why = not[i] ?: return@forEachIndexed
                    (seat.member ?: seat.aiDeckOf)?.let { sessions[it] }?.send(LoungeWire.Refused("${seat.deckName}: ${onlyLegal(room, why)}"))
                }
                val seats = room.seats.mapIndexed { i, seat -> if (not[i] == null) seat else if (seat.ai) Seat() else seat.copy(ready = false) }
                lounge = lounge.copy(rooms = lounge.rooms.map { if (it.id == roomId) it.copy(seats = seats) else it })
                roomSay(roomId, "Not dealt: a deck is not one this room takes. Its player knows which.")
                return
            }
        }
        val seats = room.seats.mapIndexed { i, seat ->
            val m = seat.member ?: seat.aiDeckOf ?: ""
            val name = if (seat.ai) players?.name ?: "Ai" else lounge.member(m)?.nick ?: "Player"
            // kai's own deck says which of the library's it is, so the game counts for it; no one else has a library here.
            val library = seat.deck?.takeIf { seat.member == HOST }?.let { readDeck(HOST, it)?.library }
            SeatSetup(name, decks[i].main.map { it.value }, decks[i].extra.map { it.value }, library, seat.deckName)
        }
        if (room.seats.any { it.ai }) {
            val why = players?.unavailable() ?: if (players == null) AI_OFF else null
            if (why != null) { roomSay(roomId, "Ai cannot sit down to play: $why"); return }
        }
        val at = now()
        // Its record is a file of this name: two rooms dealt in one millisecond have one each (B1271).
        val id = FreeId.at(at, { own -> tables.values.any { it.game.header.id == own } }) { "lounge-$it" }
        val header = if (match != null) DuelHeader(id = id, seed = random.nextLong(), seats = seats, created = at, first = LoungeMatch.firstNext(match))
        else DuelHeader(id = id, seed = random.nextLong(), seats = seats, created = at, openingRoll = true)
        tables[roomId] = RoomTable.start(header, at)
        asksAsChosen()
        ended.remove(roomId)?.second?.cancel()
        if (match != null) {
            change(LoungeAsk.Match(roomId, match.copy(siding = false, sided = listOf(false, false))))
            roomSay(roomId, "Game ${match.games + 1}: ${seats[header.first].name} goes first")
        } else {
            // The decks registered for the match: what each player sides from.
            registered[roomId] = decks
            sidedDecks.remove(roomId)
        }
        change(LoungeAsk.Playing(roomId, true))
        lounge.members.filter { it.room == roomId }.forEach { sentTo.remove(it.id) }
        dirty += roomId
    }

    private fun end(s: Session, me: String) {
        val m = lounge.member(me) ?: return
        val room = lounge.room(m.room) ?: run { s.send(LoungeWire.Refused("Go into a room first")); return }
        // Ai against Ai has no player to end it: anyone watching may.
        val people = room.seats.any { it.member != null }
        if (room.seated(me) == null && !m.host && people) { s.send(LoungeWire.Refused("Only a player at the table, or kai, ends the duel")); return }
        stopAi(room.id)
        noteEnded(room.id, moveOn = false, atOnce = true)
        tables.remove(room.id)?.let { keepGame(room.id, it) }
        // Ending is ending the match too, mid-game or between games.
        val inMatch = room.siding || room.match?.let { it.bestOf > 1 && !it.over } == true
        change(LoungeAsk.Playing(room.id, false))
        change(LoungeAsk.Match(room.id, null))
        forgetMatch(room.id)
        post(LoungeWire.Said(me, m.nick, if (inMatch) "ended the match" else "ended the duel", room.id, now()))
    }

    /** kai's library deck Ai plays at [room]'s [seat], when it is one (a deck kai brought), else null. */
    private fun libraryOf(room: Room, seat: Int): String? {
        val s = room.seats.getOrNull(seat)?.takeIf { it.ai } ?: return null
        return s.aiDeckOf?.let { m -> s.deck?.let { readDeck(m, it)?.library } }
    }

    // ---- legal decks -------------------------------------------------------------------------------------------

    private fun rulesWords(): String = legality()?.words.orEmpty()

    /** What is wrong with [deck] under kai's rules; empty when it is legal, or when nothing is checked. */
    private fun issues(deck: Deck): List<String> = legality()?.let { l -> runCatching { l.check(deck) }.getOrDefault(emptyList()) }.orEmpty()

    /** Why [deck] cannot be readied in the room [member] is in, when that room takes only legal decks. */
    private fun notLegalHere(member: String, deck: Deck): String? {
        val room = lounge.room(lounge.member(member)?.room)?.takeIf { it.legalOnly } ?: return null
        val first = issues(deck).firstOrNull() ?: return null
        return onlyLegal(room, first)
    }

    private fun onlyLegal(room: Room, why: String): String =
        "${room.name} takes only decks legal in ${rulesWords().ifEmpty { "kai's rules" }}: $why"

    private fun check(s: Session, text: String) {
        val deck = LoungeDecks.read(text) ?: run { s.send(LoungeWire.Checked(listOf("This is not a deck yet"), rulesWords())); return }
        // One too large for the table is told that alone: its thousands of cards are not gone through on the window's thread.
        s.send(LoungeWire.Checked(LoungeDecks.tooLarge(deck)?.let(::listOf) ?: issues(deck), rulesWords()))
    }

    // ---- a match's games, and siding between them -------------------------------------------------------------

    /** The decks each seat registered for its room's match (game one's), and the decks as last sided. */
    private val registered = HashMap<String, List<Deck>>()
    private val sidedDecks = HashMap<String, MutableList<Deck?>>()

    private fun forgetMatch(roomId: String) {
        registered.remove(roomId)
        sidedDecks.remove(roomId)
    }

    /**
     * [roomId]'s game has ended ([winner], null for a draw): the match's score moves on, and unless that settles it the
     * table is put away and the players side for the next game, the loser choosing who goes first.
     */
    private fun gameOver(roomId: String, g: DuelGame, winner: Int?) {
        val room = lounge.room(roomId) ?: return
        val m = room.match ?: return
        if (m.bestOf <= 1 || m.over) return
        val after = LoungeMatch.after(m, winner, DuelResults.firstSeat(g.header, g.state))
        change(LoungeAsk.Match(roomId, after))
        val names = g.header.seats.map { it.name }
        if (!after.siding) {
            roomSay(roomId, LoungeMatch.words(after, names))
            return
        }
        stopAi(roomId)
        tables.remove(roomId)?.let { keepGame(roomId, it) }
        change(LoungeAsk.Playing(roomId, false))
        change(LoungeAsk.AiSided(roomId))
        val chooser = after.chooser?.let { names.getOrNull(it) }
        roomSay(roomId, "${LoungeMatch.words(after, names)}. Side your decks; ${chooser ?: "the loser"} chooses who goes first.")
        room.seats.forEachIndexed { i, seat -> seat.member?.let { sessions[it] }?.let { sidingFor(roomId, i)?.let(it::send) } }
        // Ai against Ai, or both seats sided already: the next game deals at once.
        lounge.room(roomId)?.match?.takeIf { LoungeMatch.ready(it) }?.let { start(roomId) }
    }

    /** What [seat] sides from for [roomId]'s next game, or null when it is not siding (or has). */
    private fun sidingFor(roomId: String, seat: Int): LoungeWire.Siding? {
        val m = lounge.room(roomId)?.match?.takeIf { it.siding && !it.sided[seat] } ?: return null
        val deck = sidedDecks[roomId]?.getOrNull(seat) ?: registered[roomId]?.getOrNull(seat) ?: return null
        return LoungeWire.Siding(roomId, m.game, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, choose = m.chooser == seat)
    }

    private fun side(s: Session, me: String, w: LoungeWire.Side) {
        val (room, seat) = lounge.seatOf(me) ?: run { s.send(LoungeWire.Refused("Sit down first")); return }
        if (!room.siding) { s.send(LoungeWire.Refused("Siding is between the games of a match")); return }
        val kept = registered[room.id]?.getOrNull(seat) ?: run { s.send(LoungeWire.Refused("This match's decks are gone: end it and start again")); return }
        val proposed = Deck(w.main.map(::CardId), w.extra.map(::CardId), w.side.map(::CardId))
        val cat = catalog()
        LoungeMatch.check(kept, proposed) { id -> cat.info(id.value)?.let { it.kind == CardKind.EXTRA_MONSTER } }?.let { why ->
            s.send(LoungeWire.Refused(why))
            return
        }
        if (!act(s, LoungeAsk.Sided(me, w.first))) return
        sidedDecks.getOrPut(room.id) { MutableList(2) { null } }[seat] = proposed
        if (lounge.room(room.id)?.match?.let(LoungeMatch::ready) == true) start(room.id)
    }

    /** Duels already recorded, by id. */
    private val recorded = HashSet<String>()

    /** The duel at each room whose end stands to be taken back, and what counts it when its time is up. */
    private val ended = HashMap<String, Pair<String, Job>>()

    /**
     * [roomId]'s duel recorded as a Lounge result once it has ended: once its end has stood [endStands], since a slip of the life
     * points is an end too and can be taken back (B211), or [atOnce] when somebody puts the table away.
     */
    private fun noteEnded(roomId: String, moveOn: Boolean = true, atOnce: Boolean = false) {
        val g = tables[roomId]?.game
        val id = g?.header?.id
        val standing = ended[roomId]
        val r = g?.takeIf { it.header.id !in recorded }?.let { DuelResults.of(it, now(), cards = cards()) }
        if (g == null || id == null || r == null) {
            // Taken back, put away, or not over yet.
            ended.remove(roomId)?.second?.cancel()
            return
        }
        if (!atOnce) {
            if (standing?.first == id) return
            standing?.second?.cancel()
            ended[roomId] = id to scope.launch {
                delay(endStands)
                wakes()
                // Slept through, it stands once more: nobody could have taken it back.
                // not ambient: an end that stands a while before it is written down, one sleep a wake, bounded by `endStands`; it draws nothing
                while (true) { val left = woke?.let { it + endStands - now() } ?: 0; if (left > 0) delay(left) else break }
                ended.remove(roomId)
                noteEnded(roomId, atOnce = true)
                push()
            }
            roomSay(roomId, "The game is over. If that was a slip, take it back within ${endStands / 1000} seconds: Ctrl Z, or /undo in the log.")
            return
        }
        ended.remove(roomId)?.second?.cancel()
        recorded += id
        if (keeps(id)) runCatching { record(r.copy(kind = DuelResult.LOUNGE)) }
        if (moveOn) gameOver(roomId, g, r.winner)
    }

    /** The duels kept within the hour, each with when: no more than [KEEPS] of them are, however fast they are dealt and ended. */
    private val keptLately = ArrayDeque<Pair<Long, String>>()
    private var keepsNone = false

    /** Whether the duel [id] is kept, as a record and as a replay: both or neither. */
    private fun keeps(id: String): Boolean {
        val at = now()
        if (keptLately.any { it.second == id }) return true
        while (keptLately.firstOrNull()?.let { at - it.first >= HOUR_MS } == true) keptLately.removeFirst()
        if (keptLately.size < KEEPS) {
            keptLately += at to id
            keepsNone = false
            return true
        }
        if (!keepsNone) tell("More than $KEEPS duels were played in the Lounge within an hour: the rest of them are not kept among your replays and records.")
        keepsNone = true
        return false
    }

    private fun keepGame(roomId: String, t: RoomTable) {
        if (t.game.cursor <= t.game.floor) return
        if (!keeps(t.game.header.id)) { roomSay(roomId, "This duel is not kept: more than $KEEPS were played here within an hour."); return }
        val names = t.game.header.seats.joinToString(" v ") { it.name }
        runCatching { keep("Lounge · ${lounge.room(roomId)?.name ?: "room"} · $names", t.game) }
    }

    /** Every seat of a duel is asked about as much as whoever sits there chose: a seat may be another's since. */
    private fun asksAsChosen() = tables.keys.toList().forEach { roomId ->
        val room = lounge.room(roomId) ?: return@forEach
        val t = tables.getValue(roomId)
        val now = room.seats.withIndex().fold(t) { of, (seat, s) -> of.setWindows(seat, s.member?.let(chosen::get) ?: Windows.ACTIVATIONS) }
        if (now.windows != t.windows) tables[roomId] = now
    }

    /**
     * What a player sets for their own screen alone: how much waits for them, which nobody is sent, and their own Deck laid open or
     * shut, which they are answered. Said again, it is nothing: nobody has the table worked out for them by it.
     */
    private fun ownTable(s: Session, me: String, w: Wire) {
        // Said as they sit down, before there is a duel (B1289).
        if (w is Wire.SetWindows) {
            if (w.windows in Windows.ALL) chosen[me] = w.windows
            asksAsChosen()
            return
        }
        // A Deck shut where no duel is on is nothing to refuse.
        val shut = (w as? Wire.Look)?.open == false
        val at = lounge.seatOf(me)
        if (shut && (at == null || at.first.id !in tables)) { looks.remove(me); return }
        val (room, seat) = at ?: run { s.send(LoungeWire.Table(Wire.Refused(0, "Sit down to play"))); return }
        val t = tables[room.id] ?: run { s.send(LoungeWire.Table(Wire.Refused(0, "No duel is on at this table yet: both players get ready"))); return }
        val look = (t.game.header.id to seat).takeIf { (w as? Wire.Look)?.open == true }
        if (looks[me] == look) return
        if (look != null) looks[me] = look else looks.remove(me)
        sendTable(room, t, me, s)
    }

    /** The table as [member] may see it, with the lines they have not had. */
    private fun sendTable(room: Room, t: RoomTable, member: String, s: Session) {
        val seat = room.seated(member)
        val viewer = seat?.let { Viewer.Seat(it) } ?: Viewer.Watcher(room.publicOnly)
        val open = seat != null && looks[member] == t.game.header.id to seat
        s.send(LoungeWire.Table(t.update(viewer, sentTo[member] ?: 0, catalog(), open = open).copy(heard = heard[member] ?: 0, unmade = unmade[member])))
        sentTo[member] = t.game.cursor
    }

    private fun table(s: Session, me: String, w: Wire) {
        // Answered, whichever way: a move refused here can be asked again.
        val asked = (w as? Wire.Intent)?.seq ?: 0
        if (asked > 0) { heard[me] = asked; unmade.remove(me) }
        fun no(why: String) { if (asked > 0) unmade[me] = why; s.send(LoungeWire.Table(Wire.Refused(asked, why))) }
        val (room, seat) = lounge.seatOf(me) ?: return no("Sit down to play")
        val t = tables[room.id] ?: return no("No duel is on at this table yet: both players get ready")
        // Ai's move is being made on this table this moment: a person's waits for it, so neither is lost.
        if (room.id in aiMoving) return no("A moment: ${ai()?.name ?: "Ai"} is moving")
        when (w) {
            is Wire.Intent -> {
                val made = t.intent(seat, w, now(), Provenance(by = Provenance.GUEST), catalog())
                made.refused?.let(::no)
                tables[room.id] = made.table
                if (t.game.cursor < RoomTable.NEARLY && made.table.game.cursor >= RoomTable.NEARLY) roomSay(room.id, RoomTable.NEARLY_WORDS)
            }
            is Wire.TakeBack -> if (w.ask) tables[room.id] = t.askTakeBack(seat) else {
                val asker = t.takeBackFrom
                val made = t.answerTakeBack(seat, w.yes)
                tables[room.id] = made.table
                // Words said since the move stand before it now: everyone is sent the log from there again.
                val same = made.table.game.sharedWith(t.game)
                lounge.members.filter { it.room == room.id }.forEach { m -> sentTo[m.id]?.let { sentTo[m.id] = minOf(it, same) } }
                // The one who asked hears the no (or why it could not be done); the one answering knows already.
                val askerMember = asker?.let { room.seats.getOrNull(it)?.member }
                made.refused?.let { why -> askerMember?.let { sessions[it] }?.send(LoungeWire.Table(Wire.Refused(0, why))) }
            }
            else -> return
        }
        dirty += room.id
    }

    // ---- Ai at the tables (L5) ------------------------------------------------------------------------------

    private val aiJobs = HashMap<String, Job>()
    private val aiMemo = HashMap<String, RoomAiMemo>()
    private val aiPlayers = HashMap<Pair<String, Int>, MatchPlayer>()
    /** Rooms where Ai's move is being made on the table this moment (a tool call, not its thinking). */
    private val aiMoving = HashSet<String>()
    /** Why Ai stopped at a room, said once in its log. */
    private val aiStopped = HashMap<String, String>()
    private var aiCues = 0

    private fun seatAi(s: Session, me: String, w: LoungeWire.AiSeat) {
        if (w.on) {
            val players = ai() ?: run { s.send(LoungeWire.Refused(AI_OFF)); return }
            players.unavailable()?.let { s.send(LoungeWire.Refused(it)); return }
            if (lounge.room(lounge.member(me)?.room)?.ai != true) { s.send(LoungeWire.Refused("Ai is not on in this room: kai turns it on")); return }
            val id = w.deck ?: run { s.send(LoungeWire.Refused("Choose the deck Ai plays")); return }
            val kept = readDeck(me, id) ?: run { s.send(LoungeWire.Refused("That deck is gone")); return }
            val deck = LoungeDecks.read(kept.text)?.takeIf { it.main.isNotEmpty() } ?: run { s.send(LoungeWire.Refused("Bring a deck with a Main Deck")); return }
            LoungeDecks.tooLarge(deck)?.let { s.send(LoungeWire.Refused(it)); return }
            notLegalHere(me, deck)?.let { s.send(LoungeWire.Refused(it)); return }
            if (!act(s, LoungeAsk.SeatAi(me, w.seat, true, id, kept.name))) return
        } else if (!act(s, LoungeAsk.SeatAi(me, w.seat, false))) return
        val room = lounge.room(lounge.member(me)?.room) ?: return
        if (room.canStart) start(room.id)
    }

    /** Ai plays its seats at [roomId] while it is owed a move: one loop a room, cue after cue, until a person's turn. */
    private fun driveAi(roomId: String) {
        if (aiJobs[roomId]?.isActive == true) return
        if (tables[roomId] == null) return
        aiJobs[roomId] = scope.launch {
            // Let go (the duel ended, the next game dealt, the room closed) is not a failure: nothing to say at the table,
            // which by then may be the next game's.
            runCatching { aiLoop(roomId) }.onFailure { e -> if (e !is CancellationException) { DiagnosticLog.event("Ai stopped in a Lounge room: ${e::class.simpleName}"); aiStop(roomId, "Ai stopped: something went wrong.") } }
        }
    }

    private suspend fun aiLoop(roomId: String) {
        // not ambient: off the frame thread: Ai's seats move in a Lounge room until none is owed a move
        while (true) {
            val room = lounge.room(roomId) ?: return
            val t = tables[roomId] ?: return
            val seats = room.seats.indices.filter { room.seats[it].ai }.toSet()
            if (seats.isEmpty() || !room.ai) return
            val players = ai() ?: run {
                // Whoever sits across is told why nothing more comes of it, while there is a duel to go on with.
                if (DuelResults.ending(t.game.state) == null) aiStop(roomId, "Ai stops here: $AI_OFF")
                return
            }
            val rules = players.rules
            val memo = aiMemo[roomId] ?: RoomAiMemo()
            when (val next = RoomAiTurn.next(t.game, seats, memo, rules)) {
                RoomAiTurn.Next.Wait, is RoomAiTurn.Next.Over -> return
                is RoomAiTurn.Next.Table -> {
                    if (!aiTable(roomId, next)) return
                    delay(players.paceMs)
                }
                is RoomAiTurn.Next.Cue -> {
                    players.unavailable()?.let { why -> aiStop(roomId, "${players.name} stops here: $why"); return }
                    if (!aiCue(roomId, next, players, memo)) return
                }
            }
        }
    }

    /** The table's own move for Ai's seat (its dice, its draw, a turn ended or a pass made for it), its note first. */
    private fun aiTable(roomId: String, n: RoomAiTurn.Next.Table): Boolean {
        val t = tables[roomId] ?: return false
        var g = t.game
        n.note?.let { note -> g.act(listOf(DuelAction.Note(note)), null, now(), by = Provenance(Provenance.TABLE)).takeIf { it.ok }?.let { g = it.game } }
        if (n.actions.isNotEmpty()) {
            val r = g.act(n.actions, n.seat, now(), by = Provenance(Provenance.TABLE))
            if (!r.ok) { aiStop(roomId, "The table could not move for ${ai()?.name ?: "Ai"}."); return false }
            g = r.game
        }
        tables[roomId] = t.copy(game = g)
        dirty += roomId
        push()
        return true
    }

    /** One cue; false where Ai cannot go on. */
    private suspend fun aiCue(roomId: String, cue: RoomAiTurn.Next.Cue, players: LoungeAiPlayers, memo: RoomAiMemo): Boolean {
        val room = lounge.room(roomId) ?: return false
        val start = tables[roomId] ?: return false
        val seat = cue.seat
        val player = aiPlayers[roomId to seat] ?: run {
            val across = room.seats.getOrNull(1 - seat)
            val against = across?.member?.let { lounge.member(it)?.nick }
            runCatching {
                players.player(seat, start.game.header.seats.getOrNull(seat)?.name ?: players.name, room.seats[seat].deckName, against, libraryOf(room, seat), room.aiStrength)
            }.getOrElse { e ->
                val why = "Ai stopped: its connection cannot be used now."
                if (aiStopped[roomId] != why) tell("Ai could not play in the Lounge: ${e.message ?: e::class.simpleName}")
                aiStop(roomId, why)
                return false
            }.also { aiPlayers[roomId to seat] = it }
        }
        val rules = players.rules
        // What Ai studied of kai's library deck at this seat, and only this seat's: never the other's.
        val library = libraryOf(room, seat)
        val table = MatchTable(
            start.game, catalog(), rules, cardText = players::cardText, now = now,
            knowledge = { s, tool, input -> if (s == seat && library != null) players.knowledge(library, start.game.header.seats[s], tool, input) else null },
            playbook = { s -> if (s == seat && library != null) players.playbook(library, start.game.header.seats[s]) else null },
            seatWindows = { tables[roomId]?.windows?.get(it) ?: Windows.ACTIVATIONS },
        )
        table.onMove = { g ->
            tables[roomId]?.let { tables[roomId] = it.copy(game = g) }
            dirty += roomId
            push()
            delay(players.paceMs)
        }
        // Each tool call starts from the table as it is now — a person may have moved while Ai thought — and while it
        // runs, a person's move waits.
        val runner = table.runner(seat)
        val tools = ToolRunner { call ->
            tables[roomId]?.let { table.adopt(it.game) }
            aiMoving += roomId
            try { runner.run(call) } finally { aiMoving -= roomId }
        }
        table.beginCue(seat, cue.kind)
        val from = start.game.cursor
        val text = MatchPrompt.cue(table, seat, cue.kind, ++aiCues, memo.read[seat])
        val came = withTimeoutOrNull(rules.cueMillis) { player.cue(text, tools) }
        if (HeldBackend.ends(came?.failed)) {
            // Its model may be asked no more, which is no failure of the seat's: it sits down anew, on what the person has now.
            table.endCue()
            aiPlayers.remove(roomId to seat)?.let { players.release(it) }
            return true
        }
        val result = came?.let { it.copy(failed = it.failed?.let(LoungeMeter::whyNot)) }
            // What it spent before its time ran out is its own to count.
            ?: player.spentInCue.let { CueResult(it.read + it.output, "no answer in ${rules.cueMillis / 1000} s") }
        table.endCue()
        val now = tables[roomId] ?: return false
        val after = RoomAiTurn.after(start.game, now.game, RoomAiTurn.Cued(seat, cue.kind, table.movesSince(from, seat), result.failed, result.tokens), memo, rules)
        aiMemo[roomId] = after.memo
        after.table?.let { aiTable(roomId, it) }
        return true
    }

    /** Ai stops at [roomId], saying [why] in its log once. */
    private fun aiStop(roomId: String, why: String) {
        if (aiStopped[roomId] == why) return
        aiStopped[roomId] = why
        tables[roomId]?.let { t ->
            t.game.act(listOf(DuelAction.Note(why)), null, now(), by = Provenance(Provenance.TABLE)).takeIf { it.ok }?.let { tables[roomId] = t.copy(game = it.game) }
            dirty += roomId
        }
        // Told at once. The room's loop, which this is said from, is still going, so nothing begins it again.
        push()
    }

    /** Ai let go at [roomId]: its loop, its players, what it remembered. */
    private fun stopAi(roomId: String) {
        aiJobs.remove(roomId)?.cancel()
        aiMemo.remove(roomId)
        aiStopped.remove(roomId)
        aiMoving.remove(roomId)
        val players = ai()
        aiPlayers.keys.filter { it.first == roomId }.forEach { k -> aiPlayers.remove(k)?.let { p -> players?.release(p) } }
    }

    // ---- the rooms' conversations with Ai (L5) ---------------------------------------------------------

    private val talks = HashMap<String, MutableList<TalkEntry>>()
    /** Each room's conversation, and each private one by its member. */
    private val talkers = HashMap<Pair<String, String?>, LoungeTalker>()
    private val answering = HashSet<Pair<String, String?>>()

    private fun askAi(s: Session, me: String, w: LoungeWire.AskAi) {
        val m = lounge.member(me) ?: return
        val room = lounge.room(m.room) ?: run { s.send(LoungeWire.Refused("Go into a room first")); return }
        if (!room.ai) { s.send(LoungeWire.Refused("Ai is not on in this room: kai turns it on")); return }
        val players = ai() ?: run { s.send(LoungeWire.Refused(AI_OFF)); return }
        players.unavailable()?.let { s.send(LoungeWire.Refused(it)); return }
        val text = w.text.trim().take(LoungeTalk.MAX_ASK)
        if (text.isEmpty()) return
        val seat = room.seated(me)
        // Alone only from a seat, whose eyes it is answered with; and never made the room's to hear.
        if (w.private && seat == null) { s.send(LoungeWire.Refused("Only a player at the table asks for themselves alone")); return }
        val to = me.takeIf { w.private }
        val key = room.id to to
        if (key in answering) { s.send(LoungeWire.Refused("${players.name} is answering: ask again in a moment")); return }
        addTalk(room.id, TalkEntry(now(), m.nick, ai = false, text = text, to = to))
        answering += key
        sendTalk(room.id)
        scope.launch {
            val answer = runCatching {
                val talker = talkers[key] ?: runCatching { players.talker(room.name, if (to != null) m.nick else null, room.aiStrength) }.getOrElse { e ->
                    tell("Ai could not answer in the Lounge: ${e.message ?: e::class.simpleName}")
                    return@runCatching "(No answer: its connection cannot be used now.)"
                }.also { talkers[key] = it }
                val sight = if (to != null && seat != null) seat else Viewer.PUBLIC
                val cue = LoungeTalk.cue(m.nick, text, tables[room.id]?.game, sight, catalog())
                val duel = tables[room.id]?.game?.header?.id
                // A seat's eyes are its player's alone, in the duel they asked in: past either, what everyone sees.
                val tools = ToolRunner { call ->
                    val holds = to != null && lounge.room(room.id)?.seated(to) == seat && tables[room.id]?.game?.header?.id == duel
                    talkTool(room.id, if (holds) sight else Viewer.PUBLIC, players, call)
                }
                val came = withTimeoutOrNull(players.rules.cueMillis) { talker.ask(cue, tools) { words -> stream(key, words) } }
                // Asked no more, whoever asks next is answered on what the person has now.
                if (HeldBackend.ends(came?.second?.failed)) talkers.remove(key)?.let { players.release(it) }
                val why = if (came == null) "no answer in time" else came.second.failed?.let(LoungeMeter::whyNot) ?: "it said nothing"
                came?.first?.trim()?.takeIf { it.isNotEmpty() } ?: "(No answer: $why.)"
            }.getOrElse { e -> if (e is CancellationException) throw e else "(No answer: something went wrong.)" }
            answering -= key
            streams.remove(key)
            addTalk(room.id, TalkEntry(now(), players.name, ai = true, text = answer, to = to))
            sendTalk(room.id)
        }
    }

    /** A room conversation's tools: the table as its reader may see it, and a card's printed text. Nothing else. */
    private fun talkTool(roomId: String, sight: Int, players: LoungeAiPlayers, call: Part.ToolUse): Part.ToolResult =
        when (call.name.removePrefix("mcp__neue__")) {
            "duel_state" -> Part.ToolResult(call.id, call.name, tables[roomId]?.game?.let { LoungeTalk.table(it, sight, catalog()) } ?: "No duel is on at this room's table.")
            "card_info" -> {
                val asked = ToolArgs.strings(call.input, "cards").take(8)
                Part.ToolResult(call.id, call.name, if (asked.isEmpty()) "Name the cards to read." else asked.joinToString("\n\n") { n ->
                    val name = n.trim().removePrefix("[[").removeSuffix("]]")
                    players.cardText(name)?.let { "$name\n$it" } ?: "No card named “$name”."
                })
            }
            else -> Part.ToolResult(call.id, call.name, "Only duel_state and card_info are answered in a room's conversation.", isError = true)
        }

    private fun addTalk(roomId: String, e: TalkEntry) {
        val list = talks.getOrPut(roomId) { mutableListOf() }
        list += e
        while (list.size > LoungeTalk.KEEP) list.removeAt(0)
    }

    /** The room's conversation as [member] may read it: everyone's, and their own private asks. */
    private fun talkFor(member: String, roomId: String): LoungeWire.Talk =
        LoungeWire.Talk(
            roomId,
            LoungeTalk.visible(talks[roomId].orEmpty(), member),
            thinking = answering.any { (r, to) -> r == roomId && (to == null || to == member) },
            // What Ai is writing now, to whoever may read it: the room's answer, or this member's own.
            streaming = (streams[roomId to member] ?: streams[roomId to null])?.takeIf { it.isNotBlank() },
        )

    /** Each answer's words so far, by its conversation, and when the room was last sent them. */
    private val streams = HashMap<Pair<String, String?>, String>()
    private val streamSent = HashMap<Pair<String, String?>, Long>()

    /** [words] of the answer being written in [key]'s conversation: sent to its readers a few times a second, not every word. */
    private fun stream(key: Pair<String, String?>, words: String) {
        streams[key] = words
        val at = now()
        if (at - (streamSent[key] ?: 0L) < STREAM_MS) return
        streamSent[key] = at
        val (roomId, to) = key
        lounge.members.filter { it.room == roomId && it.online && (to == null || it.id == to) }.forEach { m -> sessions[m.id]?.send(talkFor(m.id, roomId)) }
    }

    private fun sendTalk(roomId: String) {
        lounge.members.filter { it.room == roomId && it.online }.forEach { m -> sessions[m.id]?.send(talkFor(m.id, roomId)) }
    }

    /** A room's conversations let go. */
    private fun stopTalk(roomId: String) {
        talks.remove(roomId)
        val players = ai()
        talkers.keys.filter { it.first == roomId }.forEach { k -> talkers.remove(k)?.let { t -> players?.release(t) } }
        answering.removeAll { it.first == roomId }
        streams.keys.removeAll { it.first == roomId }
    }

    /** A line from the table to everyone in [roomId]. */
    private fun roomSay(roomId: String, text: String) {
        post(LoungeWire.Said(TABLE, LoungeWords.TABLE, text, roomId, now()))
    }

    // ---- what goes out -----------------------------------------------------------------------------------

    /**
     * Everyone sent what changed: the Lounge, each member's place at the table, and each room's duel as each member there
     * may see it — the whole log to someone who just sat down or came back, only the new lines to everyone else.
     */
    private fun push() {
        asksAsChosen()
        // Whether Ai can play here at all, said to everyone: a room that allows it is no use if kai's computer cannot.
        val players = ai()
        val aiOff = if (players == null) AI_OFF else runCatching { players.unavailable() }.getOrNull()
        val state = LoungeWire.State(lounge.copy(aiOff = aiOff))
        sessions.values.forEach { it.send(state) }
        lounge.members.filter { it.online }.forEach { m ->
            val s = sessions[m.id] ?: return@forEach
            val room = lounge.room(m.room)
            val seated = LoungeWire.Seated(room?.id, room?.seated(m.id), room?.publicOnly == true)
            if (seen[m.id] != seated) {
                seen[m.id] = seated
                s.send(seated)
                room?.id?.let { talkFor(m.id, it) }?.let(s::send)
                room?.let { r -> r.seated(m.id)?.let { seat -> sidingFor(r.id, seat) } }?.let(s::send)
                // What was said here lately, so no one walks into a silent room.
                s.send(LoungeWire.Chat(room?.id, chats[room?.id.orEmpty()]?.toList().orEmpty()))
                sentTo.remove(m.id)
                looks.remove(m.id)
                room?.id?.let { dirty += it }
            }
        }
        // A duel the table has ended is recorded once, whether or not anyone presses End.
        dirty.toList().forEach { noteEnded(it) }
        // Ai's seats, wherever one is owed a move.
        lounge.rooms.filter { it.playing && it.seats.any { s -> s.ai } }.forEach { driveAi(it.id) }
        dirty.forEach { roomId ->
            val t = tables[roomId] ?: return@forEach
            val room = lounge.room(roomId) ?: return@forEach
            lounge.members.filter { it.room == roomId && it.online }.forEach { m ->
                sendTable(room, t, m.id, sessions[m.id] ?: return@forEach)
            }
        }
        dirty.clear()
    }

    // ---- the members' decks, on disk ---------------------------------------------------------------------

    private fun deckDir(member: String) = File(dir, "decks/${member.filter { it.isLetterOrDigit() }}")
    private fun deckFile(member: String, id: String): File? = id.takeIf { it.isNotEmpty() && it.all { c -> c.isLetterOrDigit() } }?.let { File(deckDir(member), "$it.json") }

    private fun readDeck(member: String, id: String): LoungeDecks.Kept? =
        deckFile(member, id)?.takeIf { it.isFile }?.let { f -> runCatching { json.decodeFromString(LoungeDecks.Kept.serializer(), f.readText()) }.getOrNull() }

    /** A kept deck as its member's list says it, for as long as neither its file nor the rules are others. */
    private class Told(val at: Long, val size: Long, val mark: Any?, val info: DeckInfo)

    /** By the deck's file: a list asked for again reads and checks no deck again, however often it is asked for. */
    private val told = HashMap<File, Told>()

    private fun deckList(member: String): List<DeckInfo> {
        val mark = legality()?.mark
        return deckDir(member).listFiles { f -> f.name.endsWith(".json") }.orEmpty()
            .map { f -> Triple(f, f.lastModified(), f.length()) }
            .sortedByDescending { it.second }
            .mapNotNull { (f, at, size) ->
                val was = told[f]?.takeIf { it.at == at && it.size == size && it.mark == mark }
                was?.info ?: deckInfo(f)?.also { told[f] = Told(at, size, mark, it) }
            }
    }

    private fun deckInfo(f: File): DeckInfo? {
        val kept = runCatching { json.decodeFromString(LoungeDecks.Kept.serializer(), f.readText()) }.getOrNull() ?: return null
        val deck = LoungeDecks.read(kept.text) ?: return null
        return LoungeDecks.info(f.name.removeSuffix(".json"), kept.name, deck, issues(deck))
    }

    private fun saveDeck(s: Session, me: String, w: LoungeWire.DeckSave) {
        val deck = LoungeDecks.read(w.text) ?: run { s.send(LoungeWire.Refused("That is not a deck: a .ydk file, a .ydkx, or a ydke:// code")); return }
        LoungeDecks.tooLarge(deck)?.let { s.send(LoungeWire.Refused(it)); return }
        val existing = deckDir(me).listFiles { f -> f.name.endsWith(".json") }.orEmpty()
        val id = w.id?.takeIf { deckFile(me, it)?.isFile == true } ?: run {
            if (existing.size >= LoungeDecks.MAX_DECKS) { s.send(LoungeWire.Refused("You keep ${LoungeDecks.MAX_DECKS} decks here: delete one first")); return }
            "d" + (random.nextLong() ushr 1).toString(36)
        }
        val f = deckFile(me, id) ?: return
        // Only kai's own saves name a library deck; a deck edited here keeps the one it came from.
        val library = w.library?.takeIf { me == HOST } ?: readDeck(me, id)?.library
        runCatching { f.writeWhole(json.encodeToString(LoungeDecks.Kept.serializer(), LoungeDecks.Kept(LoungeDecks.name(w.name), LoungeDecks.text(w.text, deck), library))) }
            .onFailure { s.send(LoungeWire.Refused("The deck could not be kept: ${it.message}")); return }
        told.remove(f)
        s.send(LoungeWire.DeckList(deckList(me), rulesWords()))
        s.send(LoungeWire.Deck(id, LoungeDecks.name(w.name), f.readText().let { json.decodeFromString(LoungeDecks.Kept.serializer(), it).text }))
    }

    // ---- members kept across visits (their tokens as hashes) ---------------------------------------------

    @Serializable
    private data class KeptMember(val id: String, val nick: String, val token: String)

    private val membersFile get() = File(dir, "members.json")

    /** The members' file was there and not read as the door opened: [members] was begun without it (B430). */
    private var membersHeld = false

    /** Who was asked to leave while it was: not to be let back in by it. */
    private val kicked = HashSet<String>()

    /**
     * Null when the file is there and cannot be read. One that is read and says nothing this version knows starts afresh: it only
     * spares a friend from giving their name again.
     */
    private fun readMembers(): List<KeptMember>? = try {
        FileToChange.read(membersFile, membersFile.name, { runCatching { json.decodeFromString(ListSerializer(KeptMember.serializer()), it) }.getOrDefault(emptyList()) }, tries = 1).orEmpty()
    } catch (e: UnreadableFile) {
        null
    }

    private fun writeMembers() {
        if (membersHeld) {
            // Still not to be read: left as it is, and the next visitor asks again.
            val kept = readMembers() ?: return
            members = kept.filter { k -> k.id !in kicked && members.none { it.id == k.id } } + members
            membersHeld = false
            kicked.clear()
        }
        runCatching {
            membersFile.writeWhole(json.encodeToString(ListSerializer(KeptMember.serializer()), members))
        }
    }

    companion object {
        /** kai's own member id: the computer the Lounge runs on. */
        const val HOST = "host"
        /** Why no room has Ai: it is off altogether. */
        private const val AI_OFF = "Ai is off on kai's computer"
        /** How long someone with no connection keeps their place and their name: as long as a seat is held. */
        const val AWAY_MS = 3 * 60_000L
        /** How long somebody is away before their place is given to another in a full Lounge: a page whose line blinked is back by then. */
        const val GONE_MS = 60_000L
        /** How long a game's end stands before it counts. */
        const val ENDS_MS = 10_000L
        /** How long without a tick of the door's clock (every quarter-minute) is this computer asleep. */
        const val SLEPT_MS = 30_000L
        /** The longest line said, and how many lines a room keeps for whoever arrives. */
        const val MAX_SAY = 500
        const val HOUR_MS = 60 * 60_000L
        /** The most duels kept of an hour, and the most guests never seen before let in in one. */
        const val KEEPS = 60
        const val NEW = 20
        const val CHAT_KEEP = 60
        /** The least time between two sends of an answer being written: four a second. */
        const val STREAM_MS = 250L
        /** Who the table's own lines in a room are from. */
        const val TABLE = "table"
        private val json = Json { ignoreUnknownKeys = true }
    }
}

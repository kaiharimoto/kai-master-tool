package com.kaiharimoto.neue.lounge

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.lounge.DeckInfo
import com.kaiharimoto.mastertool.core.duel.lounge.Lounge
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeRules
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.Member
import com.kaiharimoto.mastertool.core.duel.lounge.Room
import com.kaiharimoto.mastertool.core.duel.lounge.Seat
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Labelled
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.flushStart

/**
 * The Lounge's lobby (`docs/LOUNGE.md`; kai: "a nickname and room system that lets us swap around and play or
 * spectate as we choose"): who is here, every room with its two seats and its watchers, and — in a room — sitting,
 * standing, swapping, getting ready with a deck, and the room's duel ending. The same in a friend's browser and in
 * kai's own window; kai, the host, also keeps a room's watchers to the public table, closes it and
 * sends people away.
 *
 * [onDecks] opens where the member's decks are kept (the browser's deck page, the desk's library); [onTable] goes to the
 * room's table; [cardOf] is a card by its passcode, for siding between a match's games.
 */
@Composable
fun LoungeLobby(
    client: LoungeClient,
    modifier: Modifier = Modifier,
    onDecks: (() -> Unit)? = null,
    onTable: (() -> Unit)? = null,
    cardOf: (Int) -> Card? = { null },
) {
    val lounge = client.lounge
    val me = client.member
    val room = client.room
    Column(modifier.verticalScroll(rememberScrollState()).padding(24.dp), verticalArrangement = Arrangement.spacedBy(24.dp)) {
        // The lobby's head in words (NEUE-UI §6): a Label, since the page's bar or kai's dialog already says the Lounge in
        // its own title; who is here, and the way to the member's decks.
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Label("The Lounge")
            Label("${lounge.members.count { it.online }} here", quiet = true)
            Box(Modifier.weight(1f))
            if (onDecks != null) Action("Your decks", onDecks, goes = true)
        }
        client.problem?.let { why ->
            // What went wrong, in Medium, with the press that puts it away: no box.
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Words(why, Modifier.weight(1f), medium = true)
                Action("OK", { client.problem = null })
            }
        }
        if (room != null && me != null) RoomPanel(client, lounge, room, me, onTable, cardOf)
        else Rooms(client, lounge, me)
        if (me != null) ChatStrip(client, if (room != null) "Said in ${room.name}" else "Said in the lobby")
        People(client, lounge, me)
    }
}

@Composable
private fun Rooms(client: LoungeClient, lounge: Lounge, me: Member?) {
    Column {
        Label("Rooms")
        if (lounge.rooms.isEmpty()) Words("No rooms yet. Make one, and the others can sit down or watch.", quiet = true)
        lounge.rooms.forEach { r ->
            // A room a line of words, its press at the line's end (NEUE-UI §6.1): no box round it.
            Row(
                Modifier.fillMaxWidth().padding(vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(Modifier.weight(1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Words(r.name, medium = true, maxLines = 1)
                        if (r.playing) Label("Dueling")
                        if (r.siding) Label("Siding")
                        if (r.bestOf > 1) Label("Best of ${r.bestOf}", quiet = true)
                        if (r.legalOnly) Label("Legal decks", quiet = true)
                        if (r.ai && lounge.aiOff == null) Label("Ai", quiet = true)
                    }
                    Words(r.seats.joinToString("  v  ") { seatName(lounge, it) } + watchersLine(lounge, r), quiet = true, maxLines = 1)
                    // Said before anyone goes in: going in is seeing both hands.
                    if (me != null && r.open(me.id) != null) Words(Room.EMPTY, quiet = true)
                }
                me?.let { r.open(it.id) }?.let { seat -> Action("Take the seat", { client.ask(LoungeWire.Sit(seat, r.id)) }) }
                Action(if (r.seats.any { it.empty } && !r.playing) "Go in" else "Watch", { client.ask(LoungeWire.Enter(r.id)) }, goes = true)
            }
        }
        if (me != null) {
            var name by remember { mutableStateOf("") }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field(name, { name = it.take(30) }, Modifier.widthIn(max = 280.dp).weight(1f, fill = false), placeholder = "A room's name", dense = true, onSubmit = {
                    if (name.isNotBlank()) { client.ask(LoungeWire.Create(name)); name = "" }
                })
                Action("Make a room", { if (name.isNotBlank()) { client.ask(LoungeWire.Create(name)); name = "" } }, primary = true, enabled = name.isNotBlank(), reason = "Name the room first")
            }
        }
    }
}

@Composable
private fun RoomPanel(client: LoungeClient, lounge: Lounge, room: Room, me: Member, onTable: (() -> Unit)?, cardOf: (Int) -> Card?) {
    val mine = room.seated(me.id)
    // The seat Ai is being sat down at, while its deck is chosen.
    var aiAt by remember(room.id) { mutableStateOf<Int?>(null) }
    // Asked before a duel is left: it cannot be undone.
    val leaving = client.asksFirst
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Glyph("←", { if (leaving != null) client.leaving = true else client.ask(LoungeWire.Enter(null)) }, label = "Back to the lobby")
            Words(room.name, Modifier.weight(1f), medium = true, maxLines = 1)
            if (room.playing && onTable != null) Action(if (mine != null) "To the table" else "Watch the duel", onTable, primary = true, goes = true)
        }
        if (client.leaving && leaving != null) Column {
            Words(leaving, medium = true)
            Row(Modifier.flushStart()) {
                Action("Leave the duel", { client.leaving = false; client.ask(LoungeWire.Enter(null)) })
                Action("Stay", { client.leaving = false }, primary = true)
            }
        }
        MatchRow(client, lounge, room, me)
        AiRow(client, lounge, room, me)
        room.seats.forEachIndexed { i, seat ->
            SeatRow(client, lounge, room, i, seat, me, mine, onAi = { aiAt = if (aiAt == i) null else i })
            if (aiAt == i && seat.empty && !room.playing) AiDeckRow(client) { deck -> client.ask(LoungeWire.AiSeat(i, deck = deck)); aiAt = null }
        }
        // Asked to swap: the other player answers.
        room.swapAsk?.let { asker ->
            if (asker == me.id) Words("Asked ${lounge.member(room.seats.firstOrNull { it.member != me.id }?.member ?: "")?.nick ?: "them"} to swap seats…", quiet = true)
            else if (mine != null) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                // An ask waiting on this player: in Medium, the yes last.
                Words("${lounge.member(asker)?.nick ?: "Someone"} asks to swap seats", Modifier.weight(1f), medium = true)
                Action("No", { client.ask(LoungeWire.Swap(yes = false)) })
                Action("Swap", { client.ask(LoungeWire.Swap(yes = true)) }, primary = true)
            }
        }
        val siding = client.siding?.takeIf { it.room == room.id && room.siding }
        when {
            mine != null && siding != null -> SidingStrip(client, siding, cardOf)
            room.siding -> Words(
                "Siding for game ${room.match?.game}. " + room.seats.mapIndexed { i, s ->
                    "${seatName(lounge, s)} " + if (room.match?.sided?.getOrNull(i) == true) "is ready" else "is siding"
                }.joinToString(", ") + ".",
                quiet = true,
            )
            mine != null && !room.playing -> ReadyRow(client, room.seats[mine], room.legalOnly)
        }
        if ((room.playing || room.siding) && (mine != null || me.host)) {
            val match = room.siding || room.match?.let { it.bestOf > 1 && !it.over } == true
            Row(Modifier.flushStart()) {
                if (mine != null && room.playing) Action("Ask to swap seats", { client.ask(LoungeWire.Swap()) })
                Action(if (match) "End the match" else "End the duel", { client.ask(LoungeWire.End) })
            }
        }
        Words("Watching: " + lounge.members.filter { it.room == room.id && room.seated(it.id) == null }.joinToString(", ") { it.nick }.ifEmpty { "no one" }, quiet = true)
        if (me.host) HostRoom(client, room)
    }
}

@Composable
private fun SeatRow(client: LoungeClient, lounge: Lounge, room: Room, i: Int, seat: Seat, me: Member, mine: Int?, onAi: () -> Unit) {
    // A seat a line of words: its number in Label, who sits there (Medium for the member's own seat) and what they are
    // doing, its presses at the line's end. No box.
    Row(
        Modifier.fillMaxWidth().padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Label("Seat ${i + 1}", Modifier.width(56.dp), quiet = true)
        Column(Modifier.weight(1f)) {
            Words(seatName(lounge, seat), medium = i == mine, maxLines = 1)
            val state = when {
                seat.heldUntil != null -> "Away: the seat waits for them"
                room.siding -> if (room.match?.sided?.getOrNull(i) == true) "Ready for game ${room.match?.game}" else "Siding for game ${room.match?.game}"
                seat.ai -> "Ai, on kai's connection · plays ${seat.deckName}"
                seat.ready -> "Ready with ${seat.deckName}"
                seat.member != null && !room.playing -> "Choosing a deck"
                else -> null
            }
            state?.let { Words(it, quiet = true) }
            // The seat says why it is not theirs, before it is pressed and after.
            if (seat.empty && mine == null && room.barred(me.id)) Words(Room.SEEN, quiet = true)
        }
        when {
            i == mine && !room.playing && !room.siding -> Action("Stand", { client.ask(LoungeWire.Stand) })
            seat.empty && mine == null -> Action(if (room.playing) "Take the seat" else "Sit", { client.ask(LoungeWire.Sit(i)) }, primary = true,
                enabled = !room.barred(me.id), reason = if (room.barred(me.id)) Room.SEEN else null)
            seat.empty && mine != null && !room.playing -> Action("Move here", { client.ask(LoungeWire.Sit(i)) })
            seat.ai && !room.playing -> Action("Stand Ai up", { client.ask(LoungeWire.AiSeat(i, on = false)) })
        }
        // Ai across the table, or at both seats for the room to watch: where kai allows it.
        if (seat.empty && room.ai && !room.playing) Action("Ai sits here", onAi, opens = true, enabled = lounge.aiOff == null, reason = lounge.aiOff)
    }
}

/** The deck Ai plays, chosen from the member's own: Ai sits down with it, ready. */
@Composable
private fun AiDeckRow(client: LoungeClient, choose: (String) -> Unit) {
    Labelled("The deck Ai plays", Modifier.fillMaxWidth().padding(start = 68.dp)) {
        if (client.decks.isEmpty()) Words("No decks here yet: bring one in Your decks, and Ai can play it.", quiet = true)
        client.decks.forEach { d ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Words(d.name, Modifier.weight(1f), maxLines = 1)
                Label("${d.main} · ${d.extra} · ${d.side}", quiet = true)
                Action("Ai plays this", { choose(d.id) }, enabled = d.main > 0, reason = "An empty Main Deck")
            }
        }
    }
}

/**
 * Ai in this room, said where everyone looks (kai, after 1.1.49: "I don't see how to use Ai"): whether it is here, how
 * to use it, and why not when it cannot be — kai's switch for it is here too, not at the panel's foot.
 */
@Composable
private fun AiRow(client: LoungeClient, lounge: Lounge, room: Room, me: Member) {
    val name = client.tableAi.name
    val why = lounge.aiOff
    // Ai in words where everyone looks, kai's switch at the line's end (NEUE-UI §6.5: a Toggle, no box).
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Label("Ai", Modifier.width(56.dp), quiet = true)
        Words(
            when {
                !room.ai && me.host -> "Let $name into this room: anyone here can then sit it across from them, or ask it things in the duel's log. It runs on your connection, within today's budget."
                !room.ai -> "$name is not in this room. kai can let it in."
                why != null -> "$name is allowed here, but cannot play now: $why."
                else -> "$name is here. Ask it anything in the duel's log (to everyone, or just you from a seat), or press $name sits here on an empty seat to play against it."
            },
            Modifier.weight(1f),
            quiet = !room.ai || why != null,
        )
        if (me.host) Toggle(room.ai, { on -> client.ask(LoungeWire.RoomSet(room.id, ai = on)) }, name = "Ai in this room")
    }
}

/** One game or the best of three (the room's maker or kai chooses, between matches), and the match's score. */
@Composable
private fun MatchRow(client: LoungeClient, lounge: Lounge, room: Room, me: Member) {
    val names = room.seats.map { seatName(lounge, it) }
    val chooses = (me.host || room.by == me.id) && !room.playing && !room.siding
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (chooses) Choice.row(room.bestOf, LoungeMatch.BEST_OF, { if (it == 1) "One game" else "Best of $it" },
            { n -> client.ask(LoungeWire.RoomSet(room.id, bestOf = n)) }, Modifier.flushStart())
        else Label(if (room.bestOf == 1) "One game" else "Best of ${room.bestOf}", quiet = true)
        room.match?.takeIf { it.games > 0 || it.bestOf > 1 }?.let { Words(LoungeMatch.words(it, names)) }
        if (room.legalOnly) Words("Only decks legal in ${client.rules.ifEmpty { "kai's rules" }}", quiet = true)
    }
}

/** Getting ready: one of the member's own decks, chosen — each marked legal or not under kai's rules. */
@Composable
private fun ReadyRow(client: LoungeClient, seat: Seat, legalOnly: Boolean) {
    val decks: List<DeckInfo> = client.decks
    Column {
        Label(if (seat.ready) "Ready with ${seat.deckName}. Choose again to change." else "Choose your deck")
        if (decks.isEmpty()) Words("No decks here yet: bring one in Your decks.", quiet = true)
        decks.forEach { d ->
            // A deck a line of words, the chosen one in Medium; its press at the line's end, Ready once chosen.
            val chosen = seat.ready && seat.deck == d.id
            Row(
                Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(Modifier.weight(1f)) {
                    Words(d.name, medium = chosen, maxLines = 1)
                    d.issues.firstOrNull()?.let { Words(it, quiet = true, maxLines = 1) }
                }
                LegalMark(d, client.rules)
                Label("${d.main} · ${d.extra} · ${d.side}", quiet = true)
                Action(if (chosen) "Ready" else "Use", { client.ask(LoungeWire.Ready(d.id)) }, primary = chosen,
                    enabled = d.main > 0 && (d.legal || !legalOnly),
                    reason = if (!d.legal && legalOnly) "This room takes only legal decks" else "An empty Main Deck")
            }
        }
    }
}

/** kai's settings for a room: Ai allowed, watchers kept to the public table, closing it. */
@Composable
private fun HostRoom(client: LoungeClient, room: Room) {
    // kai's own settings, a form (NEUE-UI §6.19): each a line of words with its control at the end.
    Labelled("Your settings for this room") {
        if (room.ai) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Words("How hard Ai thinks here: a stronger Ai is slower, and reads more of your budget", Modifier.weight(1f))
            Choice.row(room.aiStrength, LoungeRules.STRENGTHS, { when (it) { DuelPrefs.FAST -> "Fast"; DuelPrefs.MAX -> "Max"; else -> "Strong" } },
                { s -> client.ask(LoungeWire.RoomSet(room.id, aiStrength = s)) })
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Words("Watchers see only what is face-up", Modifier.weight(1f))
            Toggle(room.publicOnly, { on -> client.ask(LoungeWire.RoomSet(room.id, publicOnly = on)) }, name = "Watchers see only what is face-up")
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Words("Only decks legal in ${client.rules.ifEmpty { "your builder's rules" }}", Modifier.weight(1f))
            Toggle(room.legalOnly, { on -> client.ask(LoungeWire.RoomSet(room.id, legalOnly = on)) }, name = "Only legal decks")
        }
        Action("Close the room", { client.ask(LoungeWire.Close(room.id)) }, Modifier.flushStart())
    }
}

/** What is said where the member is — the room, or the lobby — and a line to say. */
@Composable
private fun ChatStrip(client: LoungeClient, title: String) {
    var line by remember { mutableStateOf("") }
    val send = {
        val t = line.trim()
        if (t.isNotEmpty()) { client.ask(LoungeWire.Say(t)); line = "" }
    }
    Column {
        Label(title)
        val lines = client.said.takeLast(CHAT_SHOWN)
        if (lines.isEmpty()) Words("Nothing yet.", quiet = true)
        lines.forEach { s ->
            // Who said it in Label (quiet for the others, as a log's other seat is), then the words.
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(s.nick, quiet = s.from != client.me)
                Words(s.text, Modifier.weight(1f))
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Field(line, { line = it.take(MAX_LINE) }, Modifier.widthIn(max = 420.dp).weight(1f, fill = false), placeholder = "Say something", dense = true, onSubmit = send)
            Action("Say", send, enabled = line.isNotBlank(), reason = "Nothing to say yet")
        }
    }
}

/** The lines the lobby's strip shows, and the longest line sent (the host keeps 500). */
private const val CHAT_SHOWN = 12
private const val MAX_LINE = 500

@Composable
private fun People(client: LoungeClient, lounge: Lounge, me: Member?) {
    Column {
        Label("Here")
        lounge.members.forEach { m ->
            // Who is here: in ink while online, quiet when away (no dot), where they are after.
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Words(m.nick + if (m.host) " (host)" else "", quiet = !m.online, maxLines = 1)
                Words(lounge.room(m.room)?.let { r -> if (r.seated(m.id) != null) "at ${r.name}" else "watching ${r.name}" } ?: "in the lobby", Modifier.weight(1f), quiet = true, maxLines = 1)
                if (me?.host == true && !m.host) Action("Send away", { client.ask(LoungeWire.Kick(m.id)) })
            }
        }
    }
}

/** "Legal" for a deck legal under kai's [rules], "Not legal" in Medium for one that is not, its problems in the tip. */
@Composable
fun LegalMark(d: DeckInfo, rules: String) {
    if (rules.isEmpty()) return
    Tip(if (d.legal) "Legal in $rules" else "Not legal in $rules: " + d.issues.joinToString("; ")) {
        Label(if (d.legal) "Legal" else "Not legal", quiet = d.legal)
    }
}

private fun seatName(lounge: Lounge, s: Seat): String = when {
    s.ai -> "Ai"
    s.member != null -> s.member?.let(lounge::member)?.nick ?: "Someone"
    else -> "Empty"
}

private fun watchersLine(lounge: Lounge, r: Room): String {
    val n = lounge.members.count { it.room == r.id && r.seated(it.id) == null }
    return if (n == 0) "" else " · $n watching"
}

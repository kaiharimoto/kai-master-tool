package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.match.AiMatch
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.duel.match.MatchTable
import com.kaiharimoto.mastertool.core.duel.match.SeatDoor
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.search.Deciders
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.SearchVersions
import com.kaiharimoto.mastertool.core.duel.search.Worlds
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.GreedyPlayer
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import kotlinx.coroutines.runBlocking
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Seeded duels to their end, over decks dealt from every reference card: by the app's search, by the ladder's greedy player
 * and by a wanderer that makes any move it is offered, with any answer. A duel ends, a move offered is a move made, a link is
 * settled, and no card is lost or doubled. `neue-lanes/src/duel_evening/` is the same evening in Rust: each writes a line a duel,
 * and the lines are the same. The lane `duel-evening` holds a few of them.
 *
 * `NEUE_EVENING=1-1000 NEUE_EVENING_OUT=<file>` for a long one, whose prints `fixtures/duel-evening/prints.txt` keeps for
 * `cargo run --release -p xtask -- duel-gate`.
 */
class DuelEveningTest {
    @Test
    fun everyDuelEndsAndEveryMoveOfferedIsMade() {
        val range = System.getenv("NEUE_EVENING")?.split("-")?.map(String::toInt)
        val seeds = if (range == null) SEEDS else (range[0]..range[1]).toList()
        val out = System.getenv("NEUE_EVENING_OUT")?.let(::File)
        val pool = Executors.newFixedThreadPool(3)
        val lines = seeds.map { n -> pool.submit<String> { Evening.line(n).also { l -> out?.let { f -> synchronized(f) { f.appendText("$l\n") } } } } }
        val played = lines.map { it.get() }
        pool.shutdown()
        pool.awaitTermination(1, TimeUnit.MINUTES)
        // What a duel may never come to, whoever plays it. That a seat is refused a move is written on its line and no more.
        val bad = Regex("\\|threw| limit |lost \\[|left standing|another duel|another engine|room:|offered (?!phase)")
        assertEquals(emptyList(), played.filter(bad::containsMatchIn))
    }

    /** `NEUE_HANDS=1-1000 NEUE_HANDS_OUT=<file>` for a long one, whose prints `fixtures/duel-evening/hands.txt` keeps. */
    @Test
    fun nothingAHandCanDoLosesACardOrIsNotTakenBack() {
        val range = System.getenv("NEUE_HANDS")?.split("-")?.map(String::toInt) ?: listOf(1, 40)
        val lines = (range[0]..range[1]).map(HandsEvening::line)
        System.getenv("NEUE_HANDS_OUT")?.let { File(it).writeText(lines.joinToString("") { l -> "$l\n" }) }
        // What no hand may come to; a verb refused in words is written on its line and no more.
        val bad = Regex("lost \\[|another|by an|stuck|not read back|not ready|that cannot|than was|sided and")
        assertEquals(emptyList(), lines.filter { bad.containsMatchIn(it.substringAfterLast("| ")) })
    }

    private companion object {
        /** A few of each pair of players, and each setting of the other seat's windows. */
        val SEEDS = listOf(1, 2, 3, 6, 7, 11, 14, 15, 17, 19, 22, 23, 24, 31)
    }
}

/** SplitMix64: the same numbers in both apps. */
internal class Dice(private var state: Long) {
    fun below(n: Int): Int {
        state += -7046029254386353131L
        var z = state
        z = (z xor (z ushr 30)) * -4658895280553007687L
        z = (z xor (z ushr 27)) * -7723592293110705685L
        z = z xor (z ushr 31)
        return ((z ushr 1) % n).toInt()
    }

    fun <T> shuffled(all: List<T>): List<T> {
        val left = all.toMutableList()
        return List(all.size) { left.removeAt(below(left.size)) }
    }
}

private class Answers(private val dice: Dice) {
    fun of(d: Decision): List<Int> = when (d) {
        is Decision.Cards -> {
            val most = d.max.coerceAtMost(d.among.size)
            if (most < d.min) Deciders.first(d) else dice.shuffled(d.among.indices.toList()).take(d.min + dice.below(most - d.min + 1))
        }
        is Decision.Zone -> one(d.among.size)
        is Decision.Position -> one(d.among.size)
        is Decision.Order -> dice.shuffled(d.triggers.indices.toList())
        is Decision.YesNo -> one(2)
        is Decision.Option -> one(d.among.size)
        is Decision.Declare -> one(d.among.size)
    }

    private fun one(n: Int) = listOf(if (n == 0) 0 else dice.below(n))
}

/** Any move it is offered, any attack, any answer. */
private class Wanderer(private val dice: Dice) : DoorPlayer {
    override val engine = "wanderer"

    override suspend fun cue(door: SeatDoor): CueResult {
        when (door.kind) {
            CueKind.CHOOSE -> door.ops(if (dice.below(2) == 0) "go first" else "go second")
            CueKind.ANSWER -> door.ops("accept")
            // Its own link: a pass resolves it, or the next link while a chain resolves.
            CueKind.RESOLVE -> make(door, Evening.table(door)?.let { FxEngine.moves(it, door.seat) }.orEmpty().firstOrNull { it == FxMove.Resolve } ?: FxMove.Pass)
            CueKind.PLAY -> play(door)
            else -> answer(door)
        }
        return CueResult()
    }

    private suspend fun make(door: SeatDoor, m: FxMove) {
        val a = Answers(dice)
        door.engine(m) { d, _ -> a.of(d) }
    }

    private suspend fun answer(door: SeatDoor) {
        val offered = Evening.table(door)?.let { FxEngine.moves(it, door.seat) }.orEmpty().filterIsInstance<FxMove.Activate>()
        if (offered.isNotEmpty() && dice.below(3) > 0) make(door, offered[dice.below(offered.size)]) else door.ops("pass")
    }

    private suspend fun play(door: SeatDoor) {
        door.settle()
        repeat(8) {
            val t = Evening.table(door) ?: return
            val s = t.state
            if (s.active != door.seat || door.waitsOnOther || s.chain.isNotEmpty()) return
            val offered = FxEngine.moves(t, door.seat).filter { it is FxMove.Activate || it is FxMove.NormalSummon || it is FxMove.Procedure }
            when {
                s.phase == DuelPhase.DRAW || s.phase == DuelPhase.STANDBY -> door.ops("m1")
                s.phase == DuelPhase.BATTLE && dice.below(6) > 0 -> attack(door, s)
                (s.phase == DuelPhase.MAIN1 || s.phase == DuelPhase.MAIN2) && sets(door, s) -> Unit
                offered.isNotEmpty() && dice.below(7) > 0 -> make(door, offered[dice.below(offered.size)])
                s.phase == DuelPhase.MAIN1 && s.turn > 1 && dice.below(4) > 0 -> door.ops("bp")
                s.phase == DuelPhase.BATTLE && dice.below(2) == 0 -> door.ops("m2")
                else -> {
                    door.ops("end")
                    return
                }
            }
        }
    }

    /** A Spell or Trap of its hand Set, now and then: without one no Trap is ever used. */
    private suspend fun sets(door: SeatDoor, s: DuelState): Boolean {
        val hand = s.seats[door.seat].hand
        val some = hand.indices.filter { i -> Evening.kit.facts[s.cards.getValue(hand[i]).code]?.let { !it.monster } == true }
        if (some.isEmpty() || s.freeZones(door.seat, ZoneKind.SPELL).isEmpty() || dice.below(3) > 0) return false
        door.ops("e h${some[dice.below(some.size)] + 1}")
        return true
    }

    private suspend fun attack(door: SeatDoor, s: DuelState) {
        val seat = door.seat
        fun monsters(of: Int) = s.seats[of].monsters.filterNotNull() + s.emz.filterNotNull().filter { s.cards[it]?.controller == of }
        val fought = s.attacks.map { it.attacker }
        val mine = monsters(seat).filter { u -> u !in fought && s.cards[u]?.let { it.faceUp && !it.defense } == true }
        if (mine.isEmpty()) {
            door.ops(if (dice.below(2) == 0) "m2" else "end")
            return
        }
        val from = DuelNotation.coordOf(s, mine[dice.below(mine.size)], seat) ?: return
        val theirs = monsters(1 - seat)
        val to = if (theirs.isEmpty()) "direct" else DuelNotation.coordOf(s, theirs[dice.below(theirs.size)], seat) ?: return
        door.ops("a $from $to")
        if (!door.waitsOnOther) door.settle()
    }
}

/** A player watched at its door: what it is offered is tried, and what it is refused is written down. */
private class Watched(private val player: DoorPlayer, private val heard: (String) -> Unit) : DoorPlayer {
    override val engine get() = player.engine

    override suspend fun cue(door: SeatDoor): CueResult {
        Evening.table(door)?.let { t ->
            for (m in FxEngine.moves(t, door.seat)) {
                val p = FxEngine.play(t, door.seat, m, Chooser { d -> Deciders.first(d) })
                if (p is FxPlay.Done) continue
                // The first answer may be a wrong pick of materials: a move is offered in vain when no answer makes it.
                val any = Answers(Dice(1))
                if ((0 until 400).none { FxEngine.play(t, door.seat, m, Chooser { d -> any.of(d) }) is FxPlay.Done }) heard("offered ${Evening.words(t, m)}: ${(p as? FxPlay.Refused)?.why ?: "cancelled"}")
            }
        }
        return player.cue(At(door))
    }

    private inner class At(private val door: SeatDoor) : SeatDoor by door {
        override suspend fun engine(move: FxMove, choose: SeatDoor.Choose): String? {
            // Refused, the table is as it was.
            return door.engine(move, choose)?.also { why -> heard("made ${Evening.table(door)?.let { Evening.words(it, move) }}: $why") }
        }

        override suspend fun ops(vararg ops: String): Pair<String, Boolean> =
            door.ops(*ops).also { r -> if (r.second) heard("typed ${ops.joinToString()}: ${r.first.lines().firstOrNull { it.startsWith("✗") }}") }
    }
}

internal object Evening {
    val kit get() = Bench.kit

    fun table(door: SeatDoor): FxTable? = runCatching {
        val seen = door.seen()
        val w = Worlds.deal(seen, Prior.Blank, 1, door.kit).first()
        FxTable(w.game.state, seen.fx, door.kit.book, door.kit.facts, seen.seed).current()
    }.getOrNull()

    fun words(t: FxTable, m: FxMove): String {
        fun card(u: Int) = "$u/${t.state.cards[u]?.code}"
        return when (m) {
            is FxMove.Activate -> "${m.effect} of ${card(m.uid)}"
            is FxMove.NormalSummon -> "${if (m.set) "set" else "summon"} ${card(m.uid)}"
            is FxMove.Procedure -> "procedure ${m.proc} of ${card(m.uid)}"
            is FxMove.Phase -> "phase ${m.to.name}"
            FxMove.Pass -> "pass"
            FxMove.Resolve -> "resolve"
        }
    }

    /** Every dealt card in one place, once. */
    fun lost(s: DuelState): List<Int> {
        val at = HashMap<Int, Int>()
        fun put(us: Iterable<Int?>) = us.forEach { u -> if (u != null) at[u] = (at[u] ?: 0) + 1 }
        s.seats.forEach { x -> listOf(x.hand, x.deck, x.extra, x.gy, x.banished, x.monsters, x.spells, listOf(x.field)).forEach(::put) }
        put(s.emz)
        s.cards.values.forEach { put(it.under) }
        // What lies under a card that has left the field has gone with nobody.
        s.cards.values.filter { s.placeOf(it.uid) !is Place.Zone }.forEach { put(it.under) }
        return s.cards.values.filter { !it.token && at[it.uid] != 1 }.map { it.uid }.sorted()
    }

    /** Two Main Decks, each with its Extra Deck, dealt from every reference card. */
    fun decks(dice: Dice): List<Pair<List<Int>, List<Int>>> {
        val all = FxRef.cards.map { it.id.value }
        fun extra(c: Int) = kit.facts[c]?.extraDeck == true
        return List(2) {
            val main = dice.shuffled(all.filter { !extra(it) }.flatMap { c -> List(3) { c } }).take(40)
            val side = dice.shuffled(all.filter(::extra).flatMap { c -> List(3) { c } }).take(15)
            main to side
        }
    }

    fun line(n: Int): String {
        val dice = Dice(n * 1_000_003L)
        val decks = decks(dice)
        val names = listOf("SG", "GS", "SS", "WW", "WS", "SW", "WG", "WW")[n % 8]
        val heard = LinkedHashSet<String>()
        val prior = Prior.Field(decks.map { Prior.Strategy(0.5, listOf(it.first)) })
        val players = names.map { k ->
            val p: DoorPlayer = when (k) {
                'S' -> SearchPlayer({ prior }, SearchPlayer.Strength.FAST, version = SearchVersions.V0)
                'G' -> GreedyPlayer()
                else -> Wanderer(Dice(dice.below(1_000_000).toLong()))
            }
            Watched(p) { heard += it }
        }
        val seats = decks.mapIndexed { i, d -> MatchSeat(MatchTable.seatName(i), null, "Example deck", d.first, d.second) }
        val windows = listOf(Windows.ACTIVATIONS, Windows.FULL, Windows.SUMMONS)[n / 8 % 3]
        val rules = MatchRules(turnCap = 120, cueMillis = 24L * 60 * 60 * 1000, paceMs = 0, maxCues = 20_000, windows = windows)
        val table = MatchTable(DuelGame.start(MatchTable.header("evening-$n", n * 7_919L, seats, 0L)), kit.catalog, rules)
        table.onMove = { g -> lost(g.state).takeIf { it.isNotEmpty() }?.let { heard += "lost $it" } }
        val match = AiMatch(table, players, List(2) { DuelResults.Engine("", "") }, kit = kit)
        val end = runCatching { runBlocking { match.run() } }.getOrElse { return "$n|$names|threw ${it::class.simpleName}| " }
        val g = table.game
        g.played.filter { it.by?.by == Provenance.TABLE }.mapNotNull { (it.action as? DuelAction.Note)?.text }.forEach { t ->
            if (listOf("did not", "could not", "failed", "made no move", "stopped", "cues").any { it in t }) heard += "table: $t"
        }
        // A cost can take a player's last life points, and the duel is over with the chain as it stands.
        if (g.state.chain.isNotEmpty() && g.state.seats.all { it.lp > 0 }) heard += "a chain of ${g.state.chain.size} left standing"
        val record = g.record()
        val read = DuelGame.of(DuelCodec.decode(DuelCodec.encode(record))!!)
        // What is being waited for is the table's own, and no log holds it.
        if (read.state.copy(window = null) != g.state.copy(window = null)) heard += "the log tells another duel"
        fun engine(of: DuelGame) = FxFold.fold(of.header, of.played, kit.book, kit.facts, of.state)
        if (engine(read) != engine(g)) heard += "the log tells another engine"
        val room = RoomEvening(record.header, kit.catalog, Dice(n.toLong())) { heard += it }.again(record)
        val r = end.result
        return "$n|$names|$windows ${r?.winner} ${r?.how} ${g.state.turn} ${match.memo.cues} ${g.cursor} ${DuelCodec.print(record)} $room| ${heard.joinToString(";; ")}"
    }
}

/**
 * An evening's duel played again at a room's table ([RoomTable]), a move at a time, each seat naming its cards as its own
 * screen has them. Now and then a move is taken back and made again, and a player or a watcher joins again in the middle. The
 * table comes to the same cards; nobody is sent a card they may not see; and whoever joins again reads the same log.
 */
private class RoomEvening(header: DuelHeader, private val catalog: DuelCatalog, private val dice: Dice, private val heard: (String) -> Unit) {
    private class Screen(val viewer: Viewer, var lines: List<String>, var game: DuelGame)

    private var table = RoomTable.start(header, 0L)

    /** The same moves made by nobody's screen. */
    private var plain = table.game
    private val screens = listOf(Viewer.Seat(0), Viewer.Seat(1), Viewer.Watcher(publicOnly = false), Viewer.Watcher(publicOnly = true))
        .map { v -> Screen(v, table.update(v, 0, catalog).lines.map { it.text }, table.game) }
    /** Every card's name at this table. */
    private val names = table.game.state.cards.values.map(catalog::nameOf).distinct().sorted()
    private var backs = 0
    private var joins = 0

    fun again(record: DuelRecord): String {
        record.entries.drop(table.game.cursor).forEach { step(it.seat, it.action) }
        screens.forEach { send(it, again = true) }
        return "$backs back $joins again ${table.game.cursor}"
    }

    /** All a table says but for whom it waits on, which no log keeps. */
    private fun told(g: DuelGame) = g.state.copy(window = null)

    private fun kind(a: DuelAction) = a::class.simpleName

    /** A card as [seat]'s screen names it. */
    private fun named(s: DuelState, seat: Int, uid: Int): Int {
        if (DuelSight.sees(s, uid, seat)) return uid
        val p = s.placeOf(uid)
        if (p is Place.Pile && p.kind == PileKind.DECK) return DuelMirror.deckRef(p.seat, s.seats[p.seat].deck.indexOf(uid))
        return DuelView.veil(table.secret, uid, s.epoch[uid] ?: 0)
    }

    private fun asSeen(s: DuelState, seat: Int, a: DuelAction): DuelAction {
        fun name(u: Int) = named(s, seat, u)
        return when (a) {
            is DuelAction.Move -> a.copy(uid = name(a.uid), to = a.to.let { if (it is Place.Under) it.copy(host = name(it.host)) else it })
            is DuelAction.Position -> a.copy(uid = name(a.uid))
            is DuelAction.Counter -> a.copy(uid = name(a.uid))
            is DuelAction.Keep -> a.copy(uid = name(a.uid))
            is DuelAction.ChainAdd -> a.copy(uid = a.uid?.let(::name), targets = a.targets.map(::name))
            is DuelAction.Target -> a.copy(from = a.from?.let(::name), to = a.to.map(::name))
            is DuelAction.Reveal -> a.copy(uids = a.uids.map(::name))
            is DuelAction.Attack -> a.copy(attacker = name(a.attacker), target = a.target?.let(::name))
            is DuelAction.Pick -> a.copy(among = a.among.map(::name))
            else -> a
        }
    }

    /** Whose hand makes a move at a room's table: the engine makes the other player's part of an effect with the mover's own. */
    private fun hand(seat: Int, a: DuelAction): Int = when (a) {
        is DuelAction.Draw -> a.seat
        is DuelAction.Shuffle -> a.seat
        is DuelAction.Token -> a.seat
        is DuelAction.ChainAdd -> a.seat
        is DuelAction.Target -> a.seat
        is DuelAction.Reveal -> a.seat
        is DuelAction.Answer -> a.seat
        else -> seat
    }

    private fun intent(seat: Int, a: DuelAction): String? {
        val w = Wire.Intent(0, listOf(asSeen(table.game.state, seat, a)), seen = table.game.cursor)
        val made = table.intent(seat, w, 0L, Provenance(), catalog)
        if (made.refused == null) table = made.table
        return made.refused
    }

    private fun plainly(seat: Int?, a: DuelAction) {
        val made = plain.act(a, seat)
        made.problem?.let { heard("room: not a move at all, ${kind(a)}: $it") }
        plain = made.game
    }

    /** One move of the evening, by its player. */
    private fun step(by: Int?, a: DuelAction) {
        if (by == null) {
            table = table.copy(game = table.game.act(a, null).game)
            plainly(null, a)
            return sync()
        }
        val seat = hand(by, a)
        table.game.state.window?.takeIf { it.opener == seat && !a.social }?.let { w ->
            val pass = DuelAction.Answer(w.responder, respond = false)
            intent(w.responder, pass)?.let { heard("room: a pass refused: $it") }
            plainly(w.responder, pass)
            sync()
        }
        val before = table.game
        intent(seat, a)?.let {
            heard("room: ${kind(a)} refused: $it")
            table = table.copy(game = table.game.act(a, seat).game)
        }
        plainly(seat, a)
        sync()
        if (told(table.game) != told(plain)) heard("room: ${kind(a)} came to another table")
        if (!DuelGame.isTalk(a) && dice.below(12) == 0) back(seat, a, before)
    }

    /** The move just made taken back with the other's word, and made again. */
    private fun back(seat: Int, a: DuelAction, before: DuelGame) {
        val after = told(table.game)
        val made = table.askTakeBack(seat).answerTakeBack(1 - seat, yes = true)
        // The deal is nobody's to take back.
        made.refused?.let { return heard("room: ${kind(a)} not taken back: $it") }
        backs++
        table = made.table
        sync()
        if (told(table.game) != told(before)) heard("room: ${kind(a)} taken back leaves another table")
        if (intent(seat, a) != null) table = table.copy(game = table.game.act(a, seat).game)
        sync()
        if (told(table.game) != after) heard("room: ${kind(a)} made again comes to another table")
    }

    /** Everyone is sent what is new to them; now and then one of them joins again and is sent it all. */
    private fun sync() = screens.forEach { send(it, again = dice.below(40) == 0) }

    private fun send(screen: Screen, again: Boolean) {
        val from = table.game.sharedWith(screen.game)
        val u = table.update(screen.viewer, from, catalog)
        if (u.cursor != table.game.cursor || u.lines.size != table.game.cursor - from) heard("room: ${screen.viewer} was sent too few lines")
        u.lines.forEachIndexed { i, l -> told(screen.viewer, from + i, l.text) }
        screen.lines = screen.lines.take(from) + u.lines.map { it.text }
        screen.game = table.game
        seen(screen.viewer, u.view)
        if (again) {
            joins++
            if (table.update(screen.viewer, 0, catalog).lines.map { it.text } != screen.lines) heard("room: ${screen.viewer} joined again and reads another log")
        }
    }

    /** A line names no card that lies hidden from who reads it, before the move and after, unless a copy lies open to them or the move shows it to them. */
    private fun told(viewer: Viewer, k: Int, text: String) {
        val eyes = viewer.sight ?: return
        for (name in names.filter { says(text, it) }) {
            val tables = listOf(table.game.stateAt(k), table.game.stateAt(k + 1))
            val open = tables.any { s -> s.cards.values.any { catalog.nameOf(it) == name && DuelSight.sees(s, it.uid, eyes) } }
            // A card shown is named to those it is shown to, for that moment.
            val shown = (table.game.entries[k].action as? DuelAction.Reveal)?.takeIf { it.to == null || it.to == eyes }?.uids.orEmpty().any { u -> tables[0].cards[u]?.let(catalog::nameOf) == name }
            if (!open && !shown) heard("room: $viewer was told of $name: $text")
        }
    }

    /** Whether a line says a name, and not one that only begins with it. */
    private fun says(text: String, name: String): Boolean =
        generateSequence(text.indexOf(name)) { text.indexOf(name, it + 1) }.takeWhile { it >= 0 }.any { text.getOrNull(it + name.length)?.isLetter() != true }

    /** What is sent can be drawn, holds as many cards as the table, and names none its viewer may not see. */
    private fun seen(viewer: Viewer, v: DuelView) {
        val s = table.game.state
        val mirror = DuelMirror.state(v)
        if (mirror.cards.size != s.cards.values.count { s.placeOf(it.uid) != null }) heard("room: $viewer was sent another number of cards")
        mirror.cards.values.filter { it.code != 0 }.forEach { c ->
            if (c.uid <= 0 || !DuelSight.sees(s, c.uid, viewer.sight) || s.cards[c.uid]?.code != c.code) heard("room: $viewer was sent a card it may not see")
        }
    }
}

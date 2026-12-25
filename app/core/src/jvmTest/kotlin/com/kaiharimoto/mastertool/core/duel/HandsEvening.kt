package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.replay.ReplayUnit
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.duel.search.Deciders
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck

/**
 * What a person does at a table that the app's players do not. Any row of the verbs on any card in reach, by either seat, with
 * the moves of no card between them; each move undone and made again, and all of them at the end. The replay of it is stepped
 * both ways, cut and branched, and its record read back. Then a match of three, the two Decks sided between the games.
 * `neue-lanes/src/duel_evening/hands.rs` is the same in Rust.
 */
internal class HandsEvening private constructor(private val dice: Dice, private val heard: (String) -> Unit) {
    private val catalog = Evening.kit.catalog

    private fun <T> pick(all: List<T>): T? = if (all.isEmpty()) null else all[dice.below(all.size)]

    private fun extra(id: CardId) = Evening.kit.facts[id.value]?.extraDeck == true

    /** All a table says but for whom it waits on, which no log keeps. */
    private fun told(g: DuelState) = g.copy(window = null)

    /** The cards within reach of a seat, those in its hand first, then as they lie. */
    private fun reached(s: DuelState, seat: Int): List<Int> {
        val mine = s.seats[seat]
        val field = s.seats.flatMap { x -> (x.monsters + x.spells).filterNotNull() + listOfNotNull(x.field) } + s.emz.filterNotNull()
        return mine.hand + mine.gy + mine.banished + mine.extra + mine.deck.take(2) + field.flatMap { s.cards[it]?.under.orEmpty() } + field
    }

    /** A move of no card: the phases, the turn, the chain, and what a hand does beside. */
    private fun beside(game: DuelGame, seat: Int, s: DuelState = game.state): List<DuelAction> = when (dice.below(20)) {
        0, 1 -> listOf(DuelAction.Phase(PHASES[dice.below(6)]))
        2 -> listOf(DuelAction.EndTurn)
        3 -> listOf(DuelAction.Draw(seat, 1 + dice.below(2)))
        4 -> listOf(DuelAction.Shuffle(seat, if (dice.below(2) == 0) PileKind.DECK else PileKind.HAND))
        5 -> listOf(DuelAction.Lp(1 - seat, delta = -100 * dice.below(9)))
        6 -> listOf(DuelAction.Lp(seat, set = 500 + 100 * dice.below(40)))
        7 -> DuelVerbs.nearestFree(s, seat, ZoneKind.MONSTER)?.let { listOf(DuelAction.Token(seat, it, name = "Example Token", atk = 300)) }.orEmpty()
        8 -> listOf(DuelAction.Lock(seat, "no Special Summons"))
        9 -> DuelVerbs.negate(s, seat, 1 + dice.below(3), catalog).actions
        10 -> DuelVerbs.resolve(s, catalog, keep = dice.below(4) == 0)
        11 -> DuelVerbs.resolveAll(s, catalog)
        12 -> listOf(DuelAction.Coin(seat))
        13 -> listOf(DuelAction.Dice(seat))
        14 -> (if (dice.below(3) == 0) null else PHASES[dice.below(6)]).let { listOf(DuelAction.Propose(1 - s.active, it, end = it == null)) }
        15 -> listOf(DuelAction.Decline(seat))
        16 -> DuelBattle.owed(game, catalog)?.let { DuelBattle.actions(s, it) } ?: listOf(DuelAction.Phase(DuelPhase.BATTLE))
        17 -> listOf(DuelAction.Pick(seat, Place.Pile(seat, PileKind.GY), Place.Pile(seat, PileKind.HAND)))
        18 -> listOf(DuelAction.Stow(seat))
        else -> listOfNotNull(s.locks.firstOrNull()?.let { DuelAction.Unlock(it.id) })
    }

    /** A row of a card's verbs pressed: what it comes to, or null with why not written down. */
    private fun row(s: DuelState, seat: Int): Pair<DuelVerb, List<DuelAction>>? {
        if (s.phase == DuelPhase.BATTLE && dice.below(3) == 0) return attack(s, seat)
        val hand = s.seats[seat].hand
        val uid = pick(if (dice.below(2) == 0 && hand.isNotEmpty()) hand else reached(s, seat)) ?: return null
        val rows = DuelVerbs.offered(s, seat, uid, catalog)
        val verb = pick(if (dice.below(3) == 0) DuelVerb.entries else rows) ?: return null
        val free = DuelVerbs.zoneKind(s, seat, uid, verb, catalog)?.let { s.freeZones(seat, it) }.orEmpty()
        val zone = if (dice.below(3) == 0) pick(free) else null
        val field = s.seats.flatMap { it.monsters.filterNotNull() }.filter { it != uid }
        val host = if (verb == DuelVerb.ATTACH || verb == DuelVerb.ATTACK || verb == DuelVerb.DEFAULT) pick(field) else null
        return made(s, seat, uid, verb, zone, host, direct = verb == DuelVerb.ATTACK && host == null)
    }

    private fun made(s: DuelState, seat: Int, uid: Int, verb: DuelVerb, zone: Place.Zone?, host: Int?, direct: Boolean): Pair<DuelVerb, List<DuelAction>>? {
        val made = DuelVerbs.actions(s, seat, uid, verb, catalog, zone, host, direct, chooser = Chooser { Deciders.first(it) })
        val why = made.problem ?: return verb to made.actions
        val place = when (val p = s.placeOf(uid)) {
            is Place.Zone -> p.kind.name
            is Place.Pile -> p.kind.name
            else -> "UNDER"
        }
        heard("${verb.name} of a ${DuelVerbs.kindOf(s.cards.getValue(uid), catalog).name} in $place: $why")
        return null
    }

    /** One of the seat's monsters sent at one of the other's, or at the other player. */
    private fun attack(s: DuelState, seat: Int): Pair<DuelVerb, List<DuelAction>>? {
        val uid = pick(s.seats[seat].monsters.filterNotNull()) ?: return null
        val host = pick(s.seats[1 - seat].monsters.filterNotNull())
        return made(s, seat, uid, DuelVerb.ATTACK, null, host, direct = host == null)
    }

    /** A duel by hand, each move undone and made again. */
    private fun played(header: DuelHeader, steps: Int): DuelGame {
        var game = DuelGame.start(header)
        val stood = mutableListOf(told(game.state))
        repeat(steps) {
            val s = game.state
            val seat = if (header.solo || dice.below(5) > 0) s.active else 1 - s.active
            val (name, actions) = if (dice.below(4) == 0) BESIDE to beside(game, seat) else (row(s, seat) ?: return@repeat).let { it.first.name to it.second }
            if (actions.isEmpty()) return@repeat
            val made = game.act(actions, seat)
            made.problem?.let {
                if (name != BESIDE) heard("$name made and refused: $it")
                return@repeat
            }
            val after = told(made.game.state)
            Evening.lost(made.game.state).takeIf { it.isNotEmpty() }?.let { heard("$name lost $it") }
            val back = made.game.undo()
            if (told(back.state) != stood.last()) heard("$name undone leaves another table")
            game = back.redo()
            if (told(game.state) != after) heard("$name made again comes to another table")
            stood += after
        }
        unwound(game, stood)
        return game
    }

    /** Undone to the start and forward again, a move at a time. */
    private fun unwound(game: DuelGame, stood: List<DuelState>) {
        var g = game
        for (at in stood.dropLast(1).asReversed()) {
            g = g.undo()
            if (told(g.state) != at) return heard("undone to the start by another way")
        }
        if (g.canUndo) heard("more to undo than was done")
        for (at in stood.drop(1)) {
            g = g.redo()
            if (told(g.state) != at) return heard("forward again by another way")
        }
    }

    /** The replay opened, stepped both ways by each unit, a gesture cut from it, and a branch taken and played on: what the cut left. */
    private fun replayed(game: DuelGame): String {
        val r = DuelCodec.decode(DuelCodec.encode(game.record("Example")))!!
        val line = Replays.timeline(r)
        fun at(k: Int) = told(line.at(k).first)
        val end = r.entries.size
        if (at(end) != told(game.state)) heard("the replay ends at another table")
        for ((unit, name) in listOf(ReplayUnit.GROUP to "gesture", ReplayUnit.PHASE to "phase", ReplayUnit.TURN to "turn")) {
            val on = mutableListOf(0)
            while (on.last() < end) {
                val next = Replays.next(r.entries, on.last(), unit)
                if (next <= on.last()) {
                    heard("stuck on the way forward by $name")
                    break
                }
                on += next
            }
            val back = mutableListOf(end)
            while (back.last() > 0) {
                val before = Replays.previous(r.entries, back.last(), unit)
                if (before >= back.last()) {
                    heard("stuck on the way back by $name")
                    break
                }
                back += before
            }
            if (unit == ReplayUnit.GROUP && on != back.reversed()) heard("a gesture forward is not a gesture back")
        }
        val i = game.floor + dice.below((end - game.floor).coerceAtLeast(1))
        val cut = Replays.deleteGroup(r, i)
        val refused = Replays.refused(cut).size
        Evening.lost(DuelGame.of(cut).state).takeIf { it.isNotEmpty() }?.let { heard("a cut lost $it") }
        if (DuelCodec.decode(DuelCodec.encode(cut))?.entries?.size != cut.entries.size) heard("a cut with $refused refused does not read back")
        val branch = Replays.branch(r, i)
        if (told(branch.state) != at(i)) heard("a branch from another table")
        val seat = branch.state.active
        if (branch.act(DuelAction.Lp(seat, delta = -100), seat).problem != null) heard("a branch that cannot be played on")
        return "$i cut, ${cut.entries.size} left, $refused refused"
    }

    /** A game given up or drawn, and its record read back: who won, and who went first. */
    private fun recorded(game: DuelGame): Pair<Int?, Int> {
        val loser = dice.below(3)
        val g = if (DuelResults.ending(game.state) != null || loser == 2) game else game.act(DuelAction.Concede(loser), loser).game
        val r = DuelResults.of(g, 9L, "r", end = null to DuelResult.LIMIT)!!
        val text = DuelResultCodec.encode(r)
        if (DuelResultCodec.decode(text)?.let(DuelResultCodec::encode) != text) heard("a record that does not read back")
        return r.winner to DuelResults.firstSeat(g.header, g.state)
    }

    /** Some cards of the Main Deck for as many of the Side Deck's that may stand there. */
    private fun sided(d: Deck): Deck {
        val main = d.main.toMutableList()
        val side = d.side.toMutableList()
        repeat(dice.below(5)) {
            val out = dice.below(main.size)
            val into = dice.below(side.size)
            if (!extra(side[into])) main[out] = side.set(into, main[out])
        }
        return d.copy(main = main, side = side)
    }

    private fun series(n: Int, registered: List<Deck>): String {
        val names = listOf("Seat 1", "Seat 2")
        var score = LoungeMatch.start(3)
        val decks = registered.toMutableList()
        var first = 0
        val said = mutableListOf<String>()
        while (!score.over && score.games < 6) {
            val game = played(header("hands-$n-${score.games}", n * 31L + score.games, decks, first, solo = false), 40)
            val (winner, went) = recorded(game)
            if (went != first) heard("another seat went first than was chosen")
            score = LoungeMatch.after(score, winner, went)
            said += LoungeMatch.words(score, names)
            if (score.siding) {
                registered.forEachIndexed { seat, kept ->
                    decks[seat] = sided(decks[seat])
                    LoungeMatch.check(kept, decks[seat], ::extra)?.let { heard("sided and refused: $it") }
                    score = LoungeMatch.sided(score, seat, if (dice.below(3) == 0) null else dice.below(2) == 0)
                }
                if (!LoungeMatch.ready(score)) heard("both sided and not ready")
                first = LoungeMatch.firstNext(score)
            }
        }
        return said.joinToString(" / ")
    }

    companion object {
        private const val BESIDE = "BESIDE"
        private val PHASES = listOf(DuelPhase.DRAW, DuelPhase.STANDBY, DuelPhase.MAIN1, DuelPhase.BATTLE, DuelPhase.MAIN2, DuelPhase.END)

        private fun header(id: String, seed: Long, decks: List<Deck>, first: Int, solo: Boolean) = DuelHeader(
            id = id, seed = seed, first = first, solo = solo,
            seats = decks.mapIndexed { i, d -> SeatSetup("Seat ${i + 1}", main = d.main.map { it.value }, extra = d.extra.map { it.value }) },
        )

        /** A duel by hand and a match of three, in a line. */
        fun line(n: Int): String {
            val dice = Dice(n * 77_003L)
            val dealt = Evening.decks(dice)
            val sides = Evening.decks(dice)
            val registered = dealt.zip(sides) { d, s -> Deck(main = d.first.map(::CardId), extra = d.second.map(::CardId), side = s.first.take(15).map(::CardId)) }
            val heard = LinkedHashSet<String>()
            val hands = HandsEvening(dice) { heard += it }
            val game = hands.played(header("hands-$n", n * 101L, registered, n % 2, solo = n % 5 == 0), 160)
            val replay = hands.replayed(game)
            hands.recorded(game)
            val print = DuelCodec.print(game.record())
            val said = hands.series(n, registered)
            return "$n|${game.cursor} ${game.state.turn} $print|$replay|$said| ${heard.joinToString(";; ")}"
        }
    }
}

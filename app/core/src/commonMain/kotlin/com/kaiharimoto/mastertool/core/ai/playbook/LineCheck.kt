package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxStatus
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCond
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHands
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSearch
import com.kaiharimoto.mastertool.core.duel.mapper.LineFollow
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapPlan
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.duel.mapper.bare

/**
 * A playbook line checked on the effects engine (wave 1, 2026-11, the engine bridge's first step): the first thing that sets
 * [Play.check], so the first way an entry can read as verified. The line's needs are dealt as the whole hand but for cards
 * that do nothing (the deck's own blanks, `StarterTable.fodder` — never a real card, so a lucky extra card can never make a
 * line work), going first unless it says second, and the engine's moves are searched for a way that makes its steps in
 * order, card by card, and ends the turn on its board ([LineFollow]). When a script reads the Deck's order, every one of
 * [SEEDS] orders must follow.
 *
 * **What verified means is said in the check's note**: the line followed on the scripts as written — and a script Ai wrote
 * is untested ([FxStatus.UNTESTED]), so the note names them. A script with a warning the person has not accepted proves
 * nothing ([Verdict.Warned]); a card with no script the engine trusts makes the line undecidable, never wrong
 * ([Verdict.NotDecidable]); and a search cut short proves nothing either way ([Verdict.Undecided]).
 */
object LineCheck {
    /** Entries one call checks at most, and the seconds it may take (the tool's bound). */
    const val MOST = 5
    const val SECONDS = 60

    /** Deck orders a line must follow on when a script reads the Deck's order. */
    const val SEEDS = 3

    /** Engine moves a deck order may spend: the goldfish's budget for a hand. */
    const val BUDGET = GoldfishSearch.DEFAULT_BUDGET

    sealed interface Verdict {
        /** Every step followed in order, the board met, every clause read, no script with an open warning used. */
        data class Verified(
            val seeds: List<Long>,
            val first: Boolean,
            val steps: Int,
            /** The cards whose scripts the line used, and of those, the ones no test has checked. */
            val used: List<Int>,
            val untested: List<Int>,
            /** `FxTrust.library` over the cards it used and named: a script changed since is a re-check. */
            val library: String,
            val moves: Int,
            /** Cards besides its needs it spent where any card would do ("discard 1 card"): said in the note. */
            val spare: Int = 0,
            /** Cards whose effects it used though no step names them (a trigger on the way): said in the note. */
            val extra: List<Int> = emptyList(),
        ) : Verdict

        /**
         * Every way was searched and none made step [at] (0-based; -1 the hand itself; the steps' count: every step made, the
         * board not met). [why] in words.
         */
        data class Stopped(val at: Int, val why: String) : Verdict

        /** The search was cut short at step [at] at the furthest: nothing is proven either way. */
        data class Undecided(val at: Int, val why: String) : Verdict

        /** Cards the line needs, plays or ends on that no script the engine trusts plays: it cannot be decided until they are written. */
        data class NotDecidable(val cards: List<Int>) : Verdict

        /** What the entry says that could not be read: a name, a clause of its board. */
        data class Unread(val words: List<String>) : Verdict

        /** It follows only through scripts with warnings the person has not accepted: these cards'. */
        data class Warned(val cards: List<Int>) : Verdict

        /**
         * It follows only by spending a card besides its needs that an effect asks for by kind ("discard 1 Pond card"): the
         * blanks dealt beside the needs happened to be such cards, and a real hand may hold none. Never proof.
         */
        data class Leans(val why: String) : Verdict
    }

    /**
     * [play] checked on [deck] with [kit]'s trusted scripts. [byName]: a card's passcode by its exact name (the pool), for
     * names the deck does not hold. [seed]: the deck order (and the first of [SEEDS] when the order matters). [cancelled] is
     * asked between engine moves (the caller's time limit): it ends the check undecided.
     */
    fun run(
        play: Play,
        deck: GoldfishDeck,
        kit: GoldfishKit,
        byName: (String) -> Int?,
        seed: Long = 1L,
        budget: Int = BUDGET,
        cancelled: () -> Boolean = { false },
    ): Verdict {
        if (play.kind != Play.Kind.LINE) return Verdict.Unread(listOf("${play.id} is a ${play.kind.word}: only a line is followed on the engine"))
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val names = (main + extra).distinct().associateWith { kit.name(it) }
        val read = LineRead.read(play, names, { n -> byName(n)?.let(kit::canonical) }, { kit.facts[it]?.monster == true })
        // A card the deck does not run first: the board's words about it are unread only for that reason.
        if (read.outside.isNotEmpty()) {
            return Verdict.Stopped(-1, "this deck holds no " + read.outside.joinToString("; ") { (n, at) -> "$n ($at)" })
        }
        val unread = read.unread + listOfNotNull(
            "no steps".takeIf { play.steps.isEmpty() },
            "no end board to reach".takeIf { read.board.isEmpty() && read.unread.isEmpty() },
        )
        if (unread.isNotEmpty()) return Verdict.Unread(unread)
        val inert = (read.needs + read.steps.map { it.card } + read.board.map { it.card }).distinct().filter(kit::inert)
        if (inert.isNotEmpty()) return Verdict.NotDecidable(inert)
        val first = play.going != Play.Going.SECOND
        // The hand must be dealable: its needs in the Main Deck, as many copies as it holds, and no more than a hand.
        val held = main.groupingBy { it }.eachCount()
        read.needs.groupingBy { it }.eachCount().forEach { (c, n) ->
            if ((held[c] ?: 0) < n) {
                val why = if (c in extra) "the hand cannot be dealt: ${kit.name(c)} is an Extra Deck card, which no hand holds"
                else "the hand cannot be dealt: it needs $n ${kit.name(c)}, and the Main Deck holds ${held[c] ?: 0}"
                return Verdict.Stopped(-1, why)
            }
        }
        val room = GoldfishHands.size(first)
        if (read.needs.size > room) return Verdict.Stopped(-1, "the hand cannot be dealt: it needs ${read.needs.size} cards, and a hand going ${if (first) "first" else "second"} holds $room")
        val plan = MapPlan(main, extra, kit)
        val target = EndBoard(
            "line-check", play.title, deck.id.orEmpty(),
            read.board.mapNotNull { b ->
                val f = Filter.Name(b.card)
                when (b.where) {
                    LineRead.Where.FIELD -> BoardCond.Controls(f, b.n)
                    LineRead.Where.GY -> BoardCond.InGy(f, b.n)
                    LineRead.Where.HAND -> BoardCond.Holds(f, b.n)
                    LineRead.Where.BANISHED -> BoardCond.Banished(f, b.n)
                    LineRead.Where.SET -> null
                }
            },
        )
        val sets = read.board.filter { it.where == LineRead.Where.SET }
        val fodder = StarterTable.fodder(read.needs, main, kit, first)
        val seeds = if (plan.ordered) (0 until SEEDS).map { seed + it } else listOf(seed)
        val used = LinkedHashSet<Int>()
        var moves = 0
        var spare = 0
        for (s in seeds) {
            val deal = MapDeal(read.needs, first, s, fodder)
            val table = deal.table(main, extra, kit)
            val out = LineFollow(kit, read.steps, target, sets, budget, MapSearch.DEFAULT_DEPTH, plan.ordered, plan.zones, cancelled, deal.fodderUids(table))
                .follow(table)
            moves += out.moves
            val on = if (seeds.size > 1) " (deck order $s: this deck's scripts read the Deck's order, so every one of ${seeds.size} orders must follow)" else ""
            if (!out.reached) {
                return when {
                    out.warned.isNotEmpty() -> Verdict.Warned(out.warned.sorted())
                    out.leaned -> Verdict.Leans(
                        "it gets there only by spending a card besides its needs that an effect asks for by its kind — the cards dealt " +
                            "beside the needs happened to be such cards, and a real hand may hold none$on",
                    )
                    !out.complete -> Verdict.Undecided(out.furthest, (out.cut ?: "the search was cut short") + on)
                    out.furthest >= read.steps.size -> Verdict.Stopped(read.steps.size, "every step was made, but no way of making them ended on the board it says$on")
                    else -> Verdict.Stopped(out.furthest, "no way of making the steps before it lets it be made$on")
                }
            }
            // A blank can count without being chosen: a condition on the cards in hand, a number counted there. A way that
            // spent none must get there with none dealt (they wait at the Deck's bottom), or it leaned on them. One that spent
            // one cannot be asked that, and is taken on the choices' own rule (LineFollow).
            if (out.spare == 0 && fodder.isNotEmpty()) {
                val alone = LineFollow(kit, read.steps, target, sets, budget, MapSearch.DEFAULT_DEPTH, plan.ordered, plan.zones, cancelled)
                    .follow(deal.bare(main, extra, kit))
                moves += alone.moves
                if (!alone.reached) {
                    return if (!alone.complete && alone.warned.isEmpty() && !alone.leaned) {
                        Verdict.Undecided(alone.furthest, (alone.cut ?: "the search was cut short") + " with only its needs in hand$on")
                    } else {
                        Verdict.Leans("it gets there only with other cards in hand beside its needs — an effect counts the hand or asks it for " +
                            "a kind of card, and the cards dealt beside the needs happened to be enough; with its needs alone it does not$on")
                    }
                }
            }
            used += out.used
            spare = maxOf(spare, out.spare)
        }
        val all = used + read.needs + read.steps.map { it.card } + read.board.map { it.card }
        val untested = used.filter { kit.book.has(it) && kit.trust.status(it) != FxStatus.VERIFIED }.sorted()
        val named = read.steps.map { it.card }.toSet()
        val extraUsed = used.filter { it !in named && kit.book.has(it) }.sorted()
        return Verdict.Verified(seeds, first, play.steps.size, used.sorted(), untested, kit.trust.library(all), moves, spare, extraUsed)
    }

    /** What a verified check proves, in words: the check's note. */
    fun note(v: Verdict.Verified, name: (Int) -> String): String = buildString {
        append("Followed its ${v.steps} step${if (v.steps == 1) "" else "s"} in order, card by card, on the written effects ")
        append("(going ${if (v.first) "first" else "second"}, ")
        append(if (v.seeds.size == 1) "seed ${v.seeds.single()})" else "deck orders ${v.seeds.first()}–${v.seeds.last()})")
        append(": the hand held its needs and only cards that do nothing, and the turn ended on its board.")
        if (v.spare > 0) append(" It spent ${v.spare} card${if (v.spare == 1) "" else "s"} besides its needs where any card would do (a cost such as “discard 1 card”).")
        if (v.extra.isNotEmpty()) append(" It also used ${v.extra.joinToString { name(it) }}, which no step names (a trigger on the way).")
        if (v.untested.isNotEmpty()) {
            append(" Untested scripts: ${v.untested.joinToString { name(it) }} — the line works as they are written; no test has checked them.")
        }
    }

    /** The check a verified run sets on [play]: [deck] is the deck's print (`Ledger.fingerprint`), [at] when. */
    fun check(play: Play, v: Verdict.Verified, deck: String, at: Long, name: (Int) -> String): Check =
        Check(Check.ENGINE, at, v.seeds.first(), note(v, name), LinePrint.of(play), deck, v.library, v.first, cards = v.used.distinct())

    /** [v] for [play] in words, for the answer. */
    fun words(play: Play, v: Verdict, name: (Int) -> String): String {
        val head = "${play.id} “${play.title.take(80)}”"
        fun step(at: Int): String {
            val s = play.steps.getOrNull(at) ?: return "the board"
            val verb = LineRead.verb(s.action)?.let { ", read as its ${it.words}" } ?: ""
            return "step ${at + 1} (${s.card}: ${s.action.take(80)}$verb)"
        }
        return when (v) {
            is Verdict.Verified -> "$head: verified. " + note(v, name)
            is Verdict.Stopped -> when {
                v.at < 0 -> "$head: not verified — ${v.why}."
                v.at >= play.steps.size -> "$head: not verified — ${v.why}. The end board as read: ${play.endBoard.take(200)}."
                else -> "$head: not verified — it stops at ${step(v.at)}: ${v.why}. Every way was searched, with only its needs and " +
                    "cards that do nothing in hand."
            }
            is Verdict.Undecided -> "$head: undecided — ${v.why}; the furthest it had got was ${if (v.at >= play.steps.size) "every step made" else step(v.at)}. " +
                "Nothing is proven either way."
            is Verdict.NotDecidable -> "$head: cannot be decided — ${v.cards.joinToString { name(it) }} ${if (v.cards.size == 1) "has" else "have"} no written effect the engine " +
                "trusts, so ${if (v.cards.size == 1) "it plays" else "they play"} as cards that do nothing. fx_request offers them to the person to have them written."
            is Verdict.Unread -> "$head: not read — ${v.words.joinToString("; ")}. Write the steps with card names as printed, and the end board as cards and " +
                "where they end, e.g. “Card A, Card B on the field; Card C in GY; set Card D; Card E in hand; Card F banished”."
            is Verdict.Warned -> "$head: it follows, but only through scripts with warnings the person has not accepted: " +
                "${v.cards.joinToString { name(it) }}. Not verified until they accept or fix them in the Effects app."
            is Verdict.Leans -> "$head: not verified — ${v.why}. Name the card it spends in needs, then check it again."
        }
    }

    /** What [apply] did: the playbook after, what to say, and whether it changed. */
    class Applied(val book: Playbook, val words: String, val changed: Boolean)

    /**
     * [verdict] kept on entry [id] of [book], read again after the run: only when its print is still [ran] (an entry edited
     * while it ran is not the entry that was run). Verified sets [check] and raises its confidence to verified; a run that
     * found it does not follow (stopped, not decidable, unread, warned, leans) lets an earlier engine check go; undecided changes
     * nothing — a cut-short search proves nothing.
     */
    fun apply(book: Playbook, id: String, ran: String, verdict: Verdict, check: Check?, now: Long = check?.at ?: 0L): Applied {
        val e = book.entry(id) ?: return Applied(book, "$id is gone: nothing kept.", false)
        if (LinePrint.of(e) != ran) return Applied(book, "$id changed while it was checked: nothing kept — check it again.", false)
        return when (verdict) {
            is Verdict.Verified -> {
                val c = check ?: return Applied(book, "", false)
                // A line the Mapper made and kept (`MapperLines`) is proven by its own moves played again: that proof stays.
                if (e.checked && e.check?.tool != Check.ENGINE) return Applied(book, "$id is already proven by the ${e.check?.tool}: its proof is kept.", false)
                // Stamped with the run (`updatedAt`): sync merges an entry changed on two devices by it, and a proof is a change. Always later than it was, though this clock be behind.
                Applied(book.with(e.copy(check = c, confidence = Play.Confidence.VERIFIED, updatedAt = maxOf(e.updatedAt + 1, now))), "Kept on $id: verified by the engine.", true)
            }
            is Verdict.Undecided -> Applied(book, "", false)
            else -> when {
                e.check?.tool == Check.ENGINE ->
                    Applied(book.with(e.copy(check = null, updatedAt = maxOf(e.updatedAt + 1, now))), "Its earlier engine check no longer stands and is removed: $id is no longer verified.", true)
                // The Mapper's proof is its own moves played again, not a reading of the entry's words: it stands.
                e.checked -> Applied(book, "$id stays proven by the ${e.check?.tool}, which played its own moves again; this check followed its words.", false)
                else -> Applied(book, "", false)
            }
        }
    }
}

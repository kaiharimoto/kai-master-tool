package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.Serializable

/**
 * A pattern the app found by counting (Phase W, W.5a; `W.md` §6.1): its words, its counts and what it was read from. A
 * candidate is **the app's finding, not a check of any entry**: it never makes an entry checked, never stands behind a
 * number in the guide (that is `Evidence.judge`'s alone), and becomes knowledge only through a hypothesis tested after it
 * is registered.
 */
@Serializable
data class Candidate(
    /** Stable for the same pattern on the same data: "loss:<card>", "contradicted:<item>". */
    val id: String,
    val miner: String,
    val words: String,
    /** The pattern's count and its base: k of n. */
    val k: Int = 0,
    val n: Int = 0,
    /** The card it is about, by passcode; 0 for none. */
    val card: Int = 0,
    /** What it was read from, for the person: game ids, brain items. */
    val refs: List<String> = emptyList(),
)

/**
 * The miners (W.5a): pure counting over what the person logged and what the brain holds. **No miner reads an exam sitting,
 * a held-out replay or the Mapper's gate set** (`InsightLawTest`), and Ai's own logged games are never counted (L8: Ai's
 * play would teach Ai). Each yields candidates; none decides anything.
 */
object Miners {
    const val LOSSES = "losses by card"
    const val CONTRADICTED = "disagreements"
    const val MISPLAYS = "misplays"
    const val DEAD_ENDS = "dead ends"
    const val SHOOTOUT = "Shootout"

    /** At least this many games with a card before its loss rate is a pattern. */
    const val MIN_GAMES = 5

    /** A card's loss rate must exceed the deck's by at least this much to be a pattern. */
    const val MARGIN = 0.15

    /** The person's games of [deck] that count: against people, never one Ai logged, never a draw. */
    fun counted(games: List<TestGame>, deck: String): List<TestGame> =
        games.filter { it.deckId == deck && MatchupLedger.people(it) && it.by != TestGame.BY_AI && (it.result == TestGame.WIN || it.result == TestGame.LOSS) }

    /** The cards of a game, as it was opened or decided: the opening hand where the Duel page kept one, else its key cards. */
    fun cardsOf(g: TestGame): Set<Int> = (g.opening ?: g.keyCards).toSet()

    /**
     * Cards whose games were lost more often than the deck's: "Games where Fallen of Albaz was in hand were lost 7 of 9
     * (the deck: 40 %)". The person's games only.
     */
    fun lossesByCard(games: List<TestGame>, deck: String, name: (Int) -> String): List<Candidate> {
        val mine = counted(games, deck)
        if (mine.isEmpty()) return emptyList()
        val base = mine.count { it.result == TestGame.LOSS }.toDouble() / mine.size
        val cards = mine.flatMap { cardsOf(it) }.toSet()
        return cards.mapNotNull { c ->
            val with = mine.filter { c in cardsOf(it) }
            if (with.size < MIN_GAMES) return@mapNotNull null
            val lost = with.count { it.result == TestGame.LOSS }
            if (lost.toDouble() / with.size < base + MARGIN) return@mapNotNull null
            Candidate(
                "loss:$c", LOSSES,
                "Games with ${name(c)} were lost $lost of ${with.size} (the deck: ${pct(base)} of ${mine.size}), in your games.",
                lost, with.size, c, with.map { it.id },
            )
        }.sortedByDescending { it.k.toDouble() / it.n }
    }

    /** Entries a run contradicts, said as disagreements to look into: "Line 4 is contradicted by a run". */
    fun disagreements(items: List<BrainItem>): List<Candidate> =
        items.filter { it.state == BrainState.CONTRADICTED }.map { i ->
            Candidate("contradicted:${i.id}", CONTRADICTED, "“${i.title}” (${i.id}) is contradicted: ${i.why}.", refs = listOf(i.id))
        }

    /**
     * One of the person's judged decisions (W.5a's misplays, 2026-12; `W.md` §6.1): its phase, the opponent's deck, and its
     * mark — null when the search found it fine. Only the person's own decisions, judged, from their reviews; never an exam's.
     */
    data class Decision(val phase: String, val against: String, val mark: String?, val ref: String)

    /** At least this many misplays in a cluster before it is a pattern. */
    const val MIN_MISPLAYS = 5

    /**
     * Where the person's mistakes and blunders cluster (W.md §6.1): by phase and by opponent, each cluster's rate of misplays
     * among its judged decisions at least [MARGIN] over the overall rate, with [MIN_MISPLAYS] at least. An inaccuracy is not
     * counted. "Mistakes cluster in the Battle Phase against Snake-Eye: 5 of 12 judged decisions (overall 15 %)".
     */
    fun misplays(decisions: List<Decision>): List<Candidate> {
        if (decisions.isEmpty()) return emptyList()
        fun bad(d: Decision) = d.mark == "MISTAKE" || d.mark == "BLUNDER"
        val base = decisions.count(::bad).toDouble() / decisions.size
        val clusters = decisions.groupBy { it.phase to it.against }.filterKeys { (p, a) -> p.isNotBlank() && a.isNotBlank() }
        return clusters.mapNotNull { (key, ds) ->
            val k = ds.count(::bad)
            if (k < MIN_MISPLAYS || k.toDouble() / ds.size < base + MARGIN) return@mapNotNull null
            val (phase, against) = key
            Candidate(
                "misplay:${slug(phase)}:${slug(against)}", MISPLAYS,
                "Mistakes cluster in the ${phase.trim()} against ${against.trim()}: $k of ${ds.size} judged decisions (overall ${pct(base)} of ${decisions.size}), in your reviewed duels.",
                k, ds.size, refs = ds.filter(::bad).map { it.ref }.distinct().take(20),
            )
        }.sortedByDescending { it.k.toDouble() / it.n }
    }

    /** One goldfish hand: its cards, and whether its search found no line to the target. */
    data class Hand(val cards: List<Int>, val noLine: Boolean, val ref: String)

    /**
     * Cards whose hands reach no board more often than the deck's (W.md §6.1's dead ends): from the goldfish runs the person
     * kept, a card in at least [MIN_GAMES] hands whose no-line rate is [MARGIN] over all hands'. "Hands with S:P Little Knight
     * reached no board in 7 of 9 (all hands: 20 % of 400)". A hand the search could not decide is not counted either way.
     */
    fun deadEnds(hands: List<Hand>, name: (Int) -> String): List<Candidate> {
        if (hands.isEmpty()) return emptyList()
        val base = hands.count { it.noLine }.toDouble() / hands.size
        return hands.flatMap { it.cards.toSet() }.toSet().mapNotNull { c ->
            val with = hands.filter { c in it.cards }
            if (with.size < MIN_GAMES) return@mapNotNull null
            val dead = with.count { it.noLine }
            if (dead.toDouble() / with.size < base + MARGIN) return@mapNotNull null
            Candidate(
                "deadend:$c", DEAD_ENDS,
                "Hands with ${name(c)} reached no board in $dead of ${with.size} (all hands: ${pct(base)} of ${hands.size}), in the goldfish runs you kept.",
                dead, with.size, c, with.filter { it.noLine }.map { it.ref }.distinct().take(20),
            )
        }.sortedByDescending { it.k.toDouble() / it.n }
    }

    /** A Shootout opening pattern its fit called (Holm at 95 %), with its line in words and its lift in points. */
    data class Lift(val key: String, val stratum: String, val words: String, val points: Double, val trials: Int)

    /**
     * Shootout's called lifts (W.md §6.1): an opening pattern the person's own rated hands call clear of its situation — read
     * as a pattern to look into, never a rating's input and never a check. Biggest first.
     */
    fun shootout(lifts: List<Lift>): List<Candidate> = lifts.sortedByDescending { kotlin.math.abs(it.points) }.map { l ->
        Candidate("shootout:${slug(l.key)}:${slug(l.stratum)}", SHOOTOUT, l.words + " (called by Shootout's fit over your rated hands).", n = l.trials, refs = listOf(l.key))
    }

    private fun slug(s: String) = s.trim().lowercase().map { if (it.isLetterOrDigit()) it else '-' }.joinToString("").trim('-').take(40)

    private fun pct(x: Double) = "${(x * 100).toInt()} %"
}

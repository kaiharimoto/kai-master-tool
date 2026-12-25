package com.kaiharimoto.mastertool.core.shootout.bench

import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.model.CardPair
import com.kaiharimoto.mastertool.core.shootout.model.Compared
import com.kaiharimoto.mastertool.core.shootout.model.DeckList
import com.kaiharimoto.mastertool.core.shootout.model.Decks
import com.kaiharimoto.mastertool.core.shootout.model.Hand
import com.kaiharimoto.mastertool.core.shootout.model.ModelSpec
import com.kaiharimoto.mastertool.core.shootout.model.OldPlan
import com.kaiharimoto.mastertool.core.shootout.model.Priors
import com.kaiharimoto.mastertool.core.shootout.model.Rated
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.model.Trial
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.select.Reason
import com.kaiharimoto.mastertool.core.shootout.store.PlanPrint
import com.kaiharimoto.mastertool.core.shootout.store.AiVerdict
import com.kaiharimoto.mastertool.core.shootout.store.PlanPrints
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.shootout.teach.HandKind
import com.kaiharimoto.mastertool.core.shootout.teach.HandKinds
import com.kaiharimoto.mastertool.core.shootout.teach.Situation

/** The other deck of a matchup, as it stands: its id (the log's file), its name and its cards. */
data class Opponent(val id: String, val name: String, val deck: Deck)

/**
 * What a Shootout is built from (Phase S §1½): the deck as it stands, its groups, the card pool's lookup (so an
 * alternate artwork is the same card), the opponent for a matchup, and both decks' siding plans against each other.
 *
 * [mine] is your plan by your turn; [theirs] is their plan by **their** turn, so going first you meet their
 * going-second plan (Siding's "how they side against you"). The trials already kept join the numbering, so a card cut
 * since is still the card that was in the hand.
 */
class BenchInput(
    val deck: Deck,
    val cards: (CardId) -> Card?,
    val groups: DeckGroups = DeckGroups.EMPTY,
    val opponent: Opponent? = null,
    val mine: Map<Turn, SidePlan> = emptyMap(),
    val theirs: Map<Turn, SidePlan> = emptyMap(),
    val trials: List<StoredTrial> = emptyList(),
    /**
     * Card against card (2026-10, kai): a card of the main deck and the card put in every copy's place. The bench then
     * numbers both, deals the deck either way ([Bench.swap]), names a pair for each with every other card, and deals game 1
     * only — a siding plan may cut the card being compared.
     */
    val swap: CardSwap? = null,
    /**
     * Ai's reading of the deck before any hand (S4.3, [ShootoutPriors]): the roles for a deck with no groups, each role's
     * lean and the pairs fitted first. Where the ratings start, never an answer; null starts every role level.
     */
    val priors: ShootoutPriors? = null,
)

/** A card of the main deck ([card]) and the card compared against it ([substitute]), as passcodes. */
data class CardSwap(val card: CardId, val substitute: CardId)

/**
 * Card against card on a bench (2026-10): [card] and [substitute] as the model numbers them, and the decks dealt with the
 * substitute in every copy of the card's place — the same deck but for that one card.
 */
class Swap(val card: Int, val substitute: Int, val decks: Decks) {
    /** [hand] (dealt from the deck as built) with every copy of the card given up for the substitute: its twin. */
    fun twin(hand: Hand): Hand {
        var h = hand
        while (h.has(card)) h = h.swap(card, substitute)
        return h
    }
}

/**
 * The deck (and, for a matchup, the opponent) as the model sees it (Phase S stage 2): cards numbered by their
 * canonical passcode ([CardIdentity]), roles from the deck's groups, the strata that can be dealt and the ones
 * waiting for a siding plan, the decks each stratum deals from, and the conversion between kept trials and the
 * model's.
 *
 * Only the main deck is dealt from: the Extra Deck never opens in a hand. A sided deck is the main deck less the plan's
 * outs, plus its ins that are not Extra Deck cards. **A sided stratum needs both plans** — yours for your turn and
 * theirs for the answering one — and without them it is [waiting], never filled with game-one hands (S.md §1½).
 */
class Bench private constructor(
    val spec: ModelSpec,
    val decks: Decks,
    /** The numbering: card `i` of the model is `own[i]`, a canonical passcode. */
    val own: List<Int>,
    /** The opponent's numbering, likewise; empty for the deck alone. */
    val theirs: List<Int>,
    /** Each role's name, by the role's number. */
    val roleNames: List<String>,
    /** The strata that can be dealt, in [ALONE] or [MATCHUP] order. */
    val strata: List<Stratum>,
    /** The strata that cannot be dealt yet, and why, in words. */
    val waiting: Map<Stratum, String>,
    /** The plans each sided stratum is dealt under. */
    val prints: Map<Stratum, PlanPrints>,
    /** The opponent's name, or null for the deck alone. */
    val opponentName: String?,
    /** Any passcode to its card's canonical one: a kept trial may name a printing. */
    private val canon: (Int) -> Int,
    /** Sorts hands into kinds for Ai's confidence score (stage 3): starters yours, interaction theirs. */
    val kinds: HandKinds = HandKinds(emptySet(), emptySet()),
    /**
     * The decks as they stand, as a short name (stage 3): both main decks and both plans. Kept on each of Ai's answers,
     * so a change to either deck re-earns every kind of hand (S.md §6½ "Audits keep the gate honest").
     */
    val print: String = "",
    /** Card against card (2026-10): the two cards and the deck with the substitute; null for an ordinary Shootout. */
    val swap: Swap? = null,
    /** Your deck's print (`Ledger.fingerprint`, by card), stamped on every trial kept (Phase G: record now, show later). */
    val deckPrint: String? = null,
    /** Whether the roles are Ai's ([ShootoutPriors.roles]) because the deck has no groups of its own (S4.3). */
    val aiRoles: Boolean = false,
    /** Each older plan a sided stratum's kept trials were dealt under, by its stratum and prints: its index in the model (S4.5). */
    private val oldPlans: Map<Pair<Stratum, PlanPrints>, Int> = emptyMap(),
) {
    private val ownAt: Map<Int, Int> = own.withIndex().associate { it.value to it.index }
    private val theirAt: Map<Int, Int> = theirs.withIndex().associate { it.value to it.index }

    /** Any passcode as the card's canonical one: an alternate artwork kept in a trial is the same card ([CardIdentity]). */
    fun canonical(passcode: Int): Int = canon(passcode)

    /** Whether this is the deck on its own. */
    val alone: Boolean get() = opponentName == null

    /** The role of card [card] (a canonical passcode), or null when it is not in the numbering. */
    fun roleOf(card: Int): String? = ownAt[card]?.let { roleNames[spec.roles[it]] }

    /** Copies of [card] the deck deals in [stratum]. */
    fun copies(card: Int, stratum: Stratum): Int = ownAt[card]?.let { decks.own(stratum)[it] } ?: 0

    /** A hand kept as passcodes, over the numbering, [draw] (a passcode of it) its turn's draw; null when one is not in it. */
    fun hand(ids: List<Int>, draw: Int? = null): Hand? = counts(ids.map(canon), ownAt, own.size)?.let { h ->
        val d = draw?.let { ownAt[canon(it)] }
        if (d != null && h.has(d)) h.withDraw(d) else h
    }

    /** The opponent's hand kept as passcodes, over theirs; null when one is not in it. */
    fun opponentHand(ids: List<Int>): Hand? = counts(ids.map(canon), theirAt, theirs.size)

    /** A hand as passcodes, one per copy, in the numbering's order. */
    fun ids(hand: Hand): List<Int> = hand.cards.flatMap { c -> List(hand[c]) { own[c] } }

    /** The opponent's hand as passcodes. */
    fun opponentIds(hand: Hand): List<Int> = hand.cards.flatMap { c -> List(hand[c]) { theirs[c] } }

    /** The passcode of [hand]'s turn's draw, or null when it names none. */
    fun drawId(hand: Hand): Int? = hand.draw.takeIf { it != Hand.NONE }?.let { own[it] }

    /** What the example bank compares [p] by (stage 3): your hand (a comparison's left) and its draw, the right hand, theirs. */
    fun situation(p: Proposal): Situation = when (p) {
        is Proposal.Rate -> Situation(p.stratum, ids(p.hand), p.opponent?.let(::opponentIds), drawId(p.hand))
        is Proposal.Compare -> Situation(p.stratum, ids(p.left), p.opponent?.let(::opponentIds), drawId(p.left), ids(p.right), drawId(p.right))
    }

    /** [hand] as it is shown: the five, then the turn's draw ([TrialDraws]); a hand naming no draw shows none. */
    fun shown(hand: Hand): TrialDraws.Ordered {
        val ids = ids(hand)
        val d = drawId(hand) ?: return TrialDraws.Ordered(ids, null)
        return TrialDraws.Ordered(ids.toMutableList().also { it.remove(d) }, d)
    }

    /** Their hand as it is shown, likewise; one naming no draw has it chosen by [seed], as 1.1.5 did. */
    fun theirShown(hand: Hand, seed: Long): TrialDraws.Ordered {
        val ids = opponentIds(hand)
        val d = hand.draw.takeIf { it != Hand.NONE }?.let { theirs[it] } ?: return TrialDraws.ordered(ids, seed)
        return TrialDraws.Ordered(ids.toMutableList().also { it.remove(d) }, d)
    }

    /**
     * Your deck in [stratum] after [hand], one passcode a copy: what a draw by an effect comes from (1.1.5); with
     * [substituted], the deck with the substitute in the card's place ([swap]).
     */
    fun restIds(stratum: Stratum, hand: Hand, substituted: Boolean = false): List<Int> {
        val deck = if (substituted) swap?.decks?.own(stratum) ?: decks.own(stratum) else decks.own(stratum)
        val rest = deck.rest(hand)
        return rest.indices.flatMap { c -> List(rest[c]) { own[c] } }
    }

    /** Their deck in [stratum] after [hand], one passcode a copy; empty for the deck alone. */
    fun theirRestIds(stratum: Stratum, hand: Hand?): List<Int> {
        val deck = decks.theirs(stratum) ?: return emptyList()
        val rest = if (hand == null) IntArray(deck.universe) { deck[it] } else deck.rest(hand)
        return rest.indices.flatMap { c -> List(rest[c]) { theirs[c] } }
    }

    /**
     * A kept trial as the model reads it, or null when this model does not read it: another stratum, one waiting now,
     * or a shape no build knows. Each kind of answer is its own judge (stage 3, S.md §6½, Dawid–Skene): the person's
     * blind answers are [PERSON], the reference; Ai's are [AI]; the person's after seeing Ai's are [SEEN] — each with its
     * own fitted noise and lean, so Ai's count only as much as they have shown they deserve.
     */
    fun trial(t: StoredTrial): Trial? = read(t, t.answer, t.prefer, judgeOf(t))

    /**
     * Every answer a kept trial holds: its own, and Ai's verdict when a 1.1.2 log kept one on the person's trial (an
     * observation of Ai's on the same hand). With [withAi] false, Ai's are left out — what the ratings would be without
     * them (the trust panel's "what Ai's answers moved").
     */
    fun observations(t: StoredTrial, withAi: Boolean = true): List<Trial> {
        val own = if (!withAi && judgeOf(t) == AI) null else trial(t)
        val kept = t.ai?.takeIf { withAi && t.judge == StoredTrial.PERSON }?.let { v -> read(t, v.answer, v.prefer, AI) }
        return listOfNotNull(own, kept)
    }

    /** The model's judge for a kept trial. */
    fun judgeOf(t: StoredTrial): Int = when {
        t.judge == StoredTrial.AI -> AI
        t.sawAi -> SEEN
        else -> PERSON
    }

    private fun read(t: StoredTrial, answerName: String?, prefer: String?, judge: Int): Trial? {
        val stratum = Stratum.entries.firstOrNull { it.name == t.stratum }?.takeIf { it in spec.strata } ?: return null
        val opp = if (alone) null else (t.opponent ?: return null).let { opponentHand(it) ?: return null }
        // A sided hand dealt under an older plan is read as that plan's (S4.5); one kept before plans were stamped is today's.
        val plan = if (stratum.sided) t.plans?.let { oldPlans[stratum to it] } ?: -1 else -1
        return when (t.kind) {
            StoredTrial.RATE -> {
                val answer = Answer.entries.firstOrNull { it.name == answerName } ?: return null
                val hand = hand(t.hand, sixthOf(t))?.takeIf { it.size > 0 } ?: return null
                Rated(hand, opp, stratum, answer, judge = judge, plain = t.reason == PLAIN && judge == PERSON, plan = plan)
            }
            StoredTrial.COMPARE -> {
                val left = hand(t.left, t.leftSixth)?.takeIf { it.size > 0 } ?: return null
                val right = hand(t.right, t.rightSixth)?.takeIf { it.size > 0 } ?: return null
                val p = prefer ?: return null
                Compared(left, right, opp, stratum, leftPreferred = p == StoredTrial.LEFT, judge = judge, plan = plan)
            }
            else -> null
        }
    }

    /**
     * A rating's turn's draw: [StoredTrial.sixth] from 2026-10; before it, read off what 1.1.5–1.1.7 kept of the marked
     * sixth ([StoredTrial.turnDraw], [StoredTrial.drew]) when that says which card it was, else null — read as unknown.
     */
    private fun sixthOf(t: StoredTrial): Int? {
        t.sixth?.let { return it }
        if (t.hand.size != Hand.OPENING + 1) return null
        val turn = t.turnDraw ?: return null
        if (t.drew.isEmpty()) return turn.takeIf { it in t.hand }
        // 1.1.7 took the marked sixth as the first draw by an effect and the turn's draw from under it; 1.1.5–1.1.6
        // drew from under the sixth and kept the sixth as the turn's draw. Only one of the two is in the hand, unless both are.
        val first = t.drew.first()
        return when {
            turn !in t.hand && first in t.hand -> first
            turn in t.hand && first !in t.hand -> turn
            else -> null
        }
    }

    /** The kind of hand a proposal shows (a comparison's left hand). */
    fun kindOf(p: Proposal): HandKind {
        // Their sixth as it is shown for this situation: not in hand on your turn when you go first.
        val theirDraw = p.opponent?.let { theirShown(it, TrialDraws.seed(p, TrialDraws.THEIRS)).draw }
        return when (p) {
            is Proposal.Rate -> kinds.of(p.stratum, ids(p.hand), p.opponent?.let(::opponentIds), theirDraw)
            is Proposal.Compare -> kinds.of(p.stratum, ids(p.left), p.opponent?.let(::opponentIds), theirDraw)
        }
    }

    /** The kind of hand a kept trial shows, or null when its stratum is not one this build knows. */
    fun kindOf(t: StoredTrial): HandKind? {
        val stratum = Stratum.entries.firstOrNull { it.name == t.stratum } ?: return null
        val hand = (if (t.kind == StoredTrial.COMPARE) t.left else t.hand).map(canon)
        // Their marked sixth: the first card an effect drew for them, else the turn's draw kept.
        val theirDraw = (t.theyDrew.firstOrNull() ?: t.theirTurnDraw)?.let(canon)
        return kinds.of(stratum, hand, t.opponent?.map(canon), theirDraw)
    }

    /** A kept trial as a proposal again, to show it (an audit, the calibration set's exam); null if it will not read. */
    fun proposal(t: StoredTrial): Proposal? = when (val m = read(t, t.answer ?: Answer.COIN_FLIP.name, t.prefer ?: StoredTrial.LEFT, PERSON)) {
        is Rated -> Proposal.Rate(m.hand, m.opponent, m.stratum, if (t.reason == PLAIN) Reason.PLAIN else Reason.CHOSEN)
        is Compared -> Proposal.Compare(m.left, m.right, m.opponent, m.stratum)
        null -> null
    }

    /** Ai's answer to a rating or a comparison, ready to keep as a trial of its own (stage 3). */
    fun aiAnswer(p: Proposal, verdict: AiVerdict, id: String, at: Long, of: String?, mode: String, session: String?): StoredTrial = StoredTrial(
        id = id,
        at = at,
        stratum = p.stratum.name,
        kind = if (p is Proposal.Compare) StoredTrial.COMPARE else StoredTrial.RATE,
        hand = (p as? Proposal.Rate)?.let { ids(it.hand) }.orEmpty(),
        left = (p as? Proposal.Compare)?.let { ids(it.left) }.orEmpty(),
        right = (p as? Proposal.Compare)?.let { ids(it.right) }.orEmpty(),
        sixth = (p as? Proposal.Rate)?.let { drawId(it.hand) },
        leftSixth = (p as? Proposal.Compare)?.let { drawId(it.left) },
        rightSixth = (p as? Proposal.Compare)?.let { drawId(it.right) },
        opponent = p.opponent?.let(::opponentIds),
        answer = verdict.answer.takeIf { p is Proposal.Rate },
        prefer = verdict.prefer.takeIf { p is Proposal.Compare },
        judge = StoredTrial.AI,
        ai = verdict,
        reason = reasonWord(p.reason),
        plans = prints[p.stratum],
        session = session,
        of = of,
        mode = mode,
        deckPrint = deckPrint,
    )

    /**
     * A rating answered by the person, ready to keep: blind unless [sawAi] (they were shown Ai's answer first), given in
     * teaching [mode] when one is under way.
     */
    fun rated(
        p: Proposal.Rate, answer: Answer, id: String, at: Long, ms: Long?, session: String?,
        sawAi: Boolean = false, mode: String? = null, draws: SeenDraws = SeenDraws.NONE,
        marks: TrialMarks = TrialMarks.NONE, surprised: Double? = null,
    ): StoredTrial = StoredTrial(
        id = id,
        at = at,
        stratum = p.stratum.name,
        kind = StoredTrial.RATE,
        sixth = drawId(p.hand),
        turnDraw = draws.turnDraw,
        theirTurnDraw = draws.theirTurnDraw,
        drew = draws.drew,
        theyDrew = draws.theyDrew,
        hand = ids(p.hand),
        opponent = p.opponent?.let(::opponentIds),
        answer = answer.name,
        reason = reasonWord(p.reason),
        plans = prints[p.stratum],
        ms = ms,
        session = session,
        sawAi = sawAi,
        mode = mode,
        deckPrint = deckPrint,
        tags = Reasons.clean(marks.tags),
        decisive = marks.decisive?.let { d -> canonical(d).takeIf { it in ids(p.hand) } },
        surprised = surprised,
    )

    /** A comparison answered by the person, ready to keep, blind unless [sawAi]. */
    fun compared(
        p: Proposal.Compare, leftPreferred: Boolean, id: String, at: Long, ms: Long?, session: String?,
        sawAi: Boolean = false, mode: String? = null, draws: SeenDraws = SeenDraws.NONE,
        marks: TrialMarks = TrialMarks.NONE, surprised: Double? = null,
    ): StoredTrial = StoredTrial(
        id = id,
        at = at,
        stratum = p.stratum.name,
        kind = StoredTrial.COMPARE,
        theirTurnDraw = draws.theirTurnDraw,
        theyDrew = draws.theyDrew,
        left = ids(p.left),
        right = ids(p.right),
        leftSixth = drawId(p.left),
        rightSixth = drawId(p.right),
        opponent = p.opponent?.let(::opponentIds),
        prefer = if (leftPreferred) StoredTrial.LEFT else StoredTrial.RIGHT,
        reason = reasonWord(p.reason),
        plans = prints[p.stratum],
        ms = ms,
        session = session,
        sawAi = sawAi,
        mode = mode,
        deckPrint = deckPrint,
        tags = Reasons.clean(marks.tags),
        decisive = marks.decisive?.let { d -> canonical(d).takeIf { it in ids(p.left) || it in ids(p.right) } },
        surprised = surprised,
    )

    /**
     * Whether a kept sided trial was dealt under plans other than today's: kept, labelled, and read as its own plan's for the
     * cards that plan changed (S.md §1½, S4.5).
     */
    fun underOlderPlan(t: StoredTrial): Boolean {
        val stratum = Stratum.entries.firstOrNull { it.name == t.stratum } ?: return false
        if (!stratum.sided) return false
        val now = prints[stratum] ?: return t.plans != null
        return t.plans != null && t.plans != now
    }

    companion object {
        /** The deck alone's strata. */
        val ALONE: List<Stratum> = listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND)

        /** A matchup's four strata, in the order they stand side by side (S.md §5). */
        val MATCHUP: List<Stratum> = listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND)

        /**
         * How many pairs are named for the model: the pairs most often drawn together, until Ai's reading of the cards
         * names better ones (S.md §6). The simulation tuned the pair prior for twelve.
         */
        const val PAIRS = 12

        /** The smallest deck a hand of six can be dealt from. */
        const val SMALLEST = 6

        /** The model's judges (stage 3, S.md §6½): the person blind (the reference), Ai, the person after seeing Ai. */
        const val PERSON = 0
        const val AI = 1
        const val SEEN = 2
        const val JUDGES = 3

        private const val PLAIN = "plain"

        /** The words for a role with no group, and for the one role of a deck with none. */
        const val UNGROUPED = "Ungrouped"

        /** A card Ai's roles left out, for a deck with no groups (S4.3). */
        const val OTHER = "Other"
        const val ALL_CARDS = "Cards"

        fun reasonWord(r: Reason): String = r.name.lowercase()

        /** Why [input] cannot be run yet, in words, or null when it can. */
        fun problem(input: BenchInput): String? {
            if (input.deck.main.size < SMALLEST) return "The main deck needs at least $SMALLEST cards to deal a hand from."
            val o = input.opponent
            if (o != null && o.deck.main.size < SMALLEST) return "${o.name}'s main deck needs at least $SMALLEST cards to deal a hand from."
            val swap = input.swap ?: return null
            val canon: (CardId) -> CardId = { CardIdentity.canonical(it, input.cards) }
            val card = canon(swap.card)
            val name = input.cards(swap.card)?.name ?: "That card"
            if (input.deck.main.none { canon(it) == card }) return "$name is not in the main deck."
            if (canon(swap.substitute) == card) return "Choose a different card to compare it with."
            if (input.cards(swap.substitute)?.isExtraDeck == true) return "An Extra Deck card never opens in a hand."
            return null
        }

        /** The bench for [input]; [problem] must be null. */
        fun of(input: BenchInput): Bench {
            require(problem(input) == null) { problem(input).orEmpty() }
            val canon: (CardId) -> CardId = { CardIdentity.canonical(it, input.cards) }
            fun isExtra(id: CardId) = input.cards(id)?.isExtraDeck == true

            // The numbering: the main deck's cards in deck order, then cards a plan brings in, then cards only kept trials hold.
            val own = LinkedHashSet<Int>()
            input.deck.main.forEach { own += canon(it).value }
            val opponent = input.opponent
            val theirs = LinkedHashSet<Int>()
            opponent?.deck?.main?.forEach { theirs += canon(it).value }

            // The plans that make each sided stratum, mine for my turn and theirs for the answering one.
            // Card against card: the substitute is numbered next, so a hand of either deck reads over one numbering.
            val swapped = input.swap?.let { canon(it.card).value to canon(it.substitute).value }
            swapped?.let { own += it.second }
            val waiting = LinkedHashMap<Stratum, String>()
            val sidedDecks = HashMap<Stratum, Pair<List<Int>, List<Int>>>()
            val prints = HashMap<Stratum, PlanPrints>()
            if (opponent != null && swapped == null) {
                for (turn in Turn.entries) {
                    val stratum = if (turn == Turn.FIRST) Stratum.SIDED_FIRST else Stratum.SIDED_SECOND
                    val mine = input.mine[turn]?.takeIf { !it.isEmpty }
                    val theirsPlan = input.theirs[turn.theirs]?.takeIf { !it.isEmpty }
                    when {
                        mine == null && theirsPlan == null -> waiting[stratum] = "No siding plan for this turn yet, yours or ${opponent.name}'s."
                        mine == null -> waiting[stratum] = "Waiting for your plan ${turnWords(turn)}."
                        theirsPlan == null -> waiting[stratum] = "Waiting for ${opponent.name}'s plan ${turnWords(turn.theirs)}."
                        else -> {
                            val me = sided(input.deck.main, mine, canon, ::isExtra)
                            val them = sided(opponent.deck.main, theirsPlan, canon, ::isExtra)
                            if (me.size < SMALLEST || them.size < SMALLEST) {
                                waiting[stratum] = "A plan leaves a main deck under $SMALLEST cards."
                            } else {
                                me.forEach { own += it }
                                them.forEach { theirs += it }
                                sidedDecks[stratum] = me to them
                                prints[stratum] = PlanPrints(PlanPrint.of(mine, canon), PlanPrint.of(theirsPlan, canon))
                            }
                        }
                    }
                }
            }
            input.trials.forEach { t ->
                t.hands.forEach { h -> h.forEach { own += canon(CardId(it)).value } }
                if (opponent != null) t.opponent?.forEach { theirs += canon(CardId(it)).value }
            }
            val ownList = own.toList()
            val theirList = theirs.toList()

            fun listOf(cards: List<Int>, numbering: List<Int>): DeckList {
                val at = numbering.withIndex().associate { it.value to it.index }
                val copies = IntArray(numbering.size)
                cards.forEach { copies[at.getValue(it)]++ }
                return DeckList(copies)
            }
            val main = input.deck.main.map { canon(it).value }
            val mainList = listOf(main, ownList)

            val strata: List<Stratum>
            val decks: Decks
            var swap: Swap? = null
            if (swapped != null) {
                val (card, substitute) = swapped
                val other = listOf(main.map { if (it == card) substitute else it }, ownList)
                val theirMain = opponent?.let { listOf(it.deck.main.map { c -> canon(c).value }, theirList) }
                strata = if (opponent == null) ALONE else MATCHUP.filter { !it.sided }
                decks = if (theirMain == null) Decks.alone(mainList) else Decks.matchup(mainList, theirMain)
                val at = ownList.withIndex().associate { it.value to it.index }
                swap = Swap(at.getValue(card), at.getValue(substitute), if (theirMain == null) Decks.alone(other) else Decks.matchup(other, theirMain))
            } else if (opponent == null) {
                strata = ALONE
                decks = Decks.alone(mainList)
            } else {
                val theirMain = listOf(opponent.deck.main.map { canon(it).value }, theirList)
                val mineBy = HashMap<Stratum, DeckList>()
                val theirsBy = HashMap<Stratum, DeckList>()
                mineBy[Stratum.G1_FIRST] = mainList; mineBy[Stratum.G1_SECOND] = mainList
                theirsBy[Stratum.G1_FIRST] = theirMain; theirsBy[Stratum.G1_SECOND] = theirMain
                sidedDecks.forEach { (s, pair) ->
                    mineBy[s] = listOf(pair.first, ownList)
                    theirsBy[s] = listOf(pair.second, theirList)
                }
                strata = MATCHUP.filter { it in mineBy }
                decks = Decks(mineBy, theirsBy)
            }

            // Roles from the deck's groups, in their order; a card no group holds is Ungrouped; no groups, one role.
            val groupOf = HashMap<Int, String>()
            input.groups.assignments.forEach { (id, g) -> if (input.groups.byId(g) != null) groupOf.getOrPut(canon(id).value) { g } }
            // A substitute no group holds stands in the card's group: it is played in that slot.
            swapped?.let { (card, substitute) -> if (substitute !in groupOf) groupOf[card]?.let { groupOf[substitute] = it } }
            val used = input.groups.ordered().filter { g -> ownList.any { groupOf[it] == g.id } }
            // A deck with no groups takes Ai's roles when it read the deck (S4.3): the deck's own groups always win.
            val aiRole = if (used.isEmpty() && swapped == null) {
                input.priors?.roles.orEmpty().associate { canon(CardId(it.card)).value to it.role.trim() }.filterValues { it.isNotEmpty() }
            } else {
                emptyMap()
            }
            val names: MutableList<String>
            val roles: IntArray
            if (aiRole.isNotEmpty()) {
                names = ownList.mapNotNull { aiRole[it] }.distinct().toMutableList()
                roles = IntArray(ownList.size) { i -> aiRole[ownList[i]]?.let(names::indexOf) ?: -1 }
                if (roles.any { it < 0 }) {
                    names += OTHER
                    for (i in roles.indices) if (roles[i] < 0) roles[i] = names.lastIndex
                }
            } else {
                names = used.map { it.name }.toMutableList()
                val roleAt = used.withIndex().associate { it.value.id to it.index }
                roles = IntArray(ownList.size) { i -> roleAt[groupOf[ownList[i]]] ?: -1 }
                if (roles.any { it < 0 }) {
                    names += if (used.isEmpty()) ALL_CARDS else UNGROUPED
                    for (i in roles.indices) if (roles[i] < 0) roles[i] = names.lastIndex
                }
            }
            // Each role's lean, where Ai's reading or the person put one (S4.3): where the ratings start, never an answer.
            val leans = input.priors?.leans.orEmpty().filter { it.on }
            val roleMeans = names.map { n ->
                (leans.firstOrNull { it.role.trim().equals(n, ignoreCase = true) }?.step ?: 0).coerceIn(ShootoutPriors.STEPS) * ShootoutPriors.STEP
            }
            // The pairs Ai named come first, then the commonest: each still has to earn its place (S.md §2).
            val at = ownList.withIndex().associate { it.value to it.index }
            val named = input.priors?.pairs.orEmpty().filter { it.on }.mapNotNull { pick ->
                val a = at[canon(CardId(pick.a)).value] ?: return@mapNotNull null
                val b = at[canon(CardId(pick.b)).value] ?: return@mapNotNull null
                if (a == b || mainList[a] == 0 || mainList[b] == 0) null else CardPair(minOf(a, b), maxOf(a, b))
            }.distinct()

            // The older plans the sided trials were dealt under (S4.5): each read apart for the cards it changed.
            val olderPlans = ArrayList<OldPlan>()
            val oldAt = HashMap<Pair<Stratum, PlanPrints>, Int>()
            input.trials.forEach { t ->
                val st = Stratum.entries.firstOrNull { it.name == t.stratum }?.takeIf { it.sided && it in strata } ?: return@forEach
                val now = prints[st] ?: return@forEach
                val was = t.plans ?: return@forEach
                if (was == now || (st to was) in oldAt) return@forEach
                val then = PlanPrint.delta(was.mine)
                val today = PlanPrint.delta(now.mine)
                val changed = (then.keys + today.keys).filter { (then[it] ?: 0) != (today[it] ?: 0) }
                    .mapNotNull { at[canon(CardId(it)).value] }.distinct().sorted()
                oldAt[st to was] = olderPlans.size
                olderPlans += OldPlan(st, changed.toIntArray(), was.mine)
            }
            val spec = ModelSpec(
                cards = ownList.size,
                strata = strata,
                roles = roles,
                opponentCards = if (opponent == null) 0 else theirList.size,
                pairs = swap?.let { swapPairs(it, mainList) } ?: pairs(mainList, named),
                judges = if (swap != null) 1 else JUDGES,
                priors = if (roleMeans.any { it != 0.0 }) Priors(roleMeans = roleMeans) else Priors(),
                plans = olderPlans,
            )
            // The kinds of hand Ai's agreement is counted by (stage 3): your starters, their interaction.
            val roleByCard = ownList.withIndex().associate { it.value to names[roles[it.index]] }
            val lookup: (Int) -> Card? = { input.cards(CardId(it)) }
            val theirMainIds = opponent?.deck?.main?.map { canon(it).value }.orEmpty()
            // Every card either deck can deal, sided-in cards too: a Droll sided in is interaction (the red team, 2026-10).
            val kinds = HandKinds(
                HandKinds.starters(ownList, roleByCard::get, lookup),
                HandKinds.interaction(theirList, lookup),
            )
            val print = fingerprint(main.sorted().joinToString(",") + "|" + theirMainIds.sorted().joinToString(",") + "|" + prints.entries.sortedBy { it.key }.joinToString(";") { "${it.key}:${it.value.mine}/${it.value.theirs}" } + (swapped?.let { "|${it.first}>${it.second}" } ?: ""))
            return Bench(spec, decks, ownList, theirList, names, strata, waiting, prints, opponent?.name, { canon(CardId(it)).value }, kinds, print, swap, Ledger.fingerprint(input.deck, input.cards), aiRoles = aiRole.isNotEmpty(), oldPlans = oldAt)
        }

        /** A short stable name for [text] (FNV-1a, 48 bits in hexadecimal). */
        private fun fingerprint(text: String): String {
            var h = -0x340d631b7bdddcdbL
            for (ch in text) {
                h = h xor ch.code.toLong()
                h *= 0x100000001b3L
            }
            return h.toULong().toString(16).padStart(16, '0').take(12)
        }

        /**
         * The [PAIRS] pairs fitted: [named] first (Ai's reading, S4.3), then the pairs most often in an opening hand together, by
         * the deck's real odds.
         */
        private fun pairs(deck: DeckList, named: List<CardPair> = emptyList()): List<CardPair> {
            val held = (0 until deck.universe).filter { deck[it] > 0 }
            val all = ArrayList<Pair<CardPair, Double>>()
            for (i in held.indices) for (j in i + 1 until held.size) {
                all += CardPair(held[i], held[j]) to deck.bothShare(held[i], held[j], 5)
            }
            val first = named.take(PAIRS)
            val common = all.sortedWith(compareByDescending<Pair<CardPair, Double>> { it.second }.thenBy { it.first.a }.thenBy { it.first.b })
                .map { it.first }.filter { it !in first }
            return (first + common).take(PAIRS).sortedWith(compareBy({ it.a }, { it.b }))
        }

        /**
         * Card against card's pairs: the card and the substitute each with every other card of the deck, so "which is
         * better beside this card" has a number of its own for every card it could be held with (2026-10, kai).
         */
        private fun swapPairs(swap: Swap, deck: DeckList): List<CardPair> {
            val others = (0 until deck.universe).filter { deck[it] > 0 && it != swap.card && it != swap.substitute }
            return others.flatMap { c -> listOf(swap.card, swap.substitute).map { s -> CardPair(minOf(c, s), maxOf(c, s)) } }
                .distinct().sortedWith(compareBy({ it.a }, { it.b }))
        }

        /** A main deck after [plan]: its outs taken out where it holds them, its Main Deck ins put in. */
        private fun sided(main: List<CardId>, plan: SidePlan, canon: (CardId) -> CardId, isExtra: (CardId) -> Boolean): List<Int> {
            val cards = main.map { canon(it).value }.toMutableList()
            plan.out.forEach { out -> cards.remove(canon(out).value) }
            plan.into.filterNot(isExtra).forEach { cards += canon(it).value }
            return cards
        }

        private fun turnWords(turn: Turn) = if (turn == Turn.FIRST) "going first" else "going second"

        private fun counts(ids: List<Int>, at: Map<Int, Int>, size: Int): Hand? {
            val c = IntArray(size)
            for (id in ids) c[at[id] ?: return null]++
            return Hand(c)
        }
    }
}

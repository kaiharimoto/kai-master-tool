package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.Behind
import com.kaiharimoto.mastertool.core.shootout.bench.Bench
import com.kaiharimoto.mastertool.core.shootout.bench.BenchInput
import com.kaiharimoto.mastertool.core.shootout.bench.Call
import com.kaiharimoto.mastertool.core.shootout.bench.CardCell
import com.kaiharimoto.mastertool.core.shootout.bench.CardSwap
import com.kaiharimoto.mastertool.core.shootout.bench.Fatigue
import com.kaiharimoto.mastertool.core.shootout.bench.HandPattern
import com.kaiharimoto.mastertool.core.shootout.bench.Opponent
import com.kaiharimoto.mastertool.core.shootout.bench.PatternCell
import com.kaiharimoto.mastertool.core.shootout.bench.PatternFamily
import com.kaiharimoto.mastertool.core.shootout.bench.PatternRow
import com.kaiharimoto.mastertool.core.shootout.bench.PatternSorter
import com.kaiharimoto.mastertool.core.shootout.bench.PatternWords
import com.kaiharimoto.mastertool.core.shootout.bench.PlanResult
import com.kaiharimoto.mastertool.core.shootout.bench.ReasonCounts
import com.kaiharimoto.mastertool.core.shootout.bench.Reasons
import com.kaiharimoto.mastertool.core.shootout.bench.SeenDraws
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutPatterns
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutPin
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutResults
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutResultsWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutRun
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutTrust
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutTrustWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWriteUp
import com.kaiharimoto.mastertool.core.shootout.bench.Moved
import com.kaiharimoto.mastertool.core.shootout.bench.Surprise
import com.kaiharimoto.mastertool.core.shootout.bench.TrustReport
import com.kaiharimoto.mastertool.core.shootout.bench.TrialDraws
import com.kaiharimoto.mastertool.core.shootout.bench.TrialMarks
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.model.Compared
import com.kaiharimoto.mastertool.core.shootout.model.Decks
import com.kaiharimoto.mastertool.core.shootout.model.Estimate
import com.kaiharimoto.mastertool.core.shootout.model.Fit
import com.kaiharimoto.mastertool.core.shootout.model.Fitter
import com.kaiharimoto.mastertool.core.shootout.model.Hand
import com.kaiharimoto.mastertool.core.shootout.model.ModelSpec
import com.kaiharimoto.mastertool.core.shootout.model.CardRating
import com.kaiharimoto.mastertool.core.shootout.model.Pool
import com.kaiharimoto.mastertool.core.shootout.model.Ratings
import com.kaiharimoto.mastertool.core.shootout.model.Rated
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.model.Trial
import com.kaiharimoto.mastertool.core.shootout.select.Picker
import com.kaiharimoto.mastertool.core.shootout.select.PickerSettings
import com.kaiharimoto.mastertool.core.shootout.select.Proposal
import com.kaiharimoto.mastertool.core.shootout.select.RealWorld
import com.kaiharimoto.mastertool.core.shootout.select.Reason
import com.kaiharimoto.mastertool.core.shootout.select.StopRule
import com.kaiharimoto.mastertool.core.shootout.sim.SimJudge
import com.kaiharimoto.mastertool.core.shootout.sim.Study
import com.kaiharimoto.mastertool.core.shootout.sim.SyntheticDeck
import com.kaiharimoto.mastertool.core.shootout.sim.TrustStudy
import com.kaiharimoto.mastertool.core.shootout.store.AiVerdict
import com.kaiharimoto.mastertool.core.shootout.store.PairPick
import com.kaiharimoto.mastertool.core.shootout.store.PlanPrints
import com.kaiharimoto.mastertool.core.shootout.store.RoleLean
import com.kaiharimoto.mastertool.core.shootout.store.RolePick
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriors
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPriorsCodec
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.store.TrialNote
import com.kaiharimoto.mastertool.core.shootout.store.TrustSettings
import com.kaiharimoto.mastertool.core.shootout.teach.Calibration
import com.kaiharimoto.mastertool.core.shootout.teach.CalibrationSet
import com.kaiharimoto.mastertool.core.shootout.teach.Example
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeBrief
import com.kaiharimoto.mastertool.core.shootout.teach.Prediction
import com.kaiharimoto.mastertool.core.shootout.teach.KindTrust
import com.kaiharimoto.mastertool.core.shootout.teach.PriorsBrief
import com.kaiharimoto.mastertool.core.shootout.teach.TrustState
import com.kaiharimoto.mastertool.core.shootout.teach.SoloHands
import com.kaiharimoto.mastertool.core.shootout.teach.TeachSteps
import com.kaiharimoto.mastertool.core.shootout.versus.VersusPartner
import com.kaiharimoto.mastertool.core.shootout.versus.VersusResults
import com.kaiharimoto.mastertool.core.shootout.versus.VersusRun
import com.kaiharimoto.mastertool.core.shootout.versus.VersusSide
import com.kaiharimoto.mastertool.core.shootout.versus.VersusWords
import com.kaiharimoto.mastertool.core.siding.SideWorth
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.Turn
import kotlinx.serialization.SerializationStrategy
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.floor

/*
 * R7.4a, Shootout from the app's own decks. `shootout-bench`: the decks as the model numbers them, kept trials read back,
 * the hands as they are shown and what Ai is handed with one. `shootout-run`: sessions dealt, answered and fitted.
 * `shootout-results`: every number, call, pattern and word a log gives. `shootout-versus`: card against card.
 * `shootout-words`: the words round given numbers. `shootout-sim`: the made-up matchup and its judges.
 *
 * A number a fit is under is written `near`; a hand dealt, an order, a call or a word exactly. Two hands may teach the
 * same but for rounding (two cards alike in everything), and then the picker's choice hangs on the last place of a
 * logarithm: every session here is asked again of fits moved by more than the tolerance, and is written only as far as
 * they choose the same ([steady]). Every card and name is made up.
 */
internal object ParityShootoutBench {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("shootout-bench", "com.kaiharimoto.mastertool.core.shootout.bench.Bench", benches()),
        ParityLane("shootout-run", "com.kaiharimoto.mastertool.core.shootout.bench.ShootoutRun", runs()),
        ParityLane("shootout-results", "com.kaiharimoto.mastertool.core.shootout.bench.ShootoutResults", results()),
        ParityLane("shootout-versus", "com.kaiharimoto.mastertool.core.shootout.versus", versus() + telling()),
        ParityLane("shootout-words", "com.kaiharimoto.mastertool.core.shootout.bench.ShootoutWords", words()),
        ParityLane("shootout-sim", "com.kaiharimoto.mastertool.core.shootout.sim", sims()),
    )

    private const val BASE = 900_000_000
    private val json = ShootoutCodec.json

    private fun bits(x: Double): JsonObject = ParityJson.double(x)
    private fun near(x: Double): JsonObject = if (x.isNaN()) bits(x) else buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }
    private fun nearOrNull(x: Double?): JsonElement = x?.let(::near) ?: JsonNull
    private fun strings(xs: Collection<String?>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun ints(xs: Collection<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun <T> list(xs: Iterable<T>, each: (T) -> JsonElement): JsonArray = buildJsonArray { xs.forEach { add(each(it)) } }
    private fun case(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); input() }, expect)
    private fun text(t: String?): JsonObject = buildJsonObject { put("text", t) }

    private fun c(n: Int) = BASE + n
    private fun cs(vararg n: Int) = n.map(::c)
    private fun ids(vararg n: Int) = n.map { CardId(c(it)) }
    private fun copies(vararg n: Pair<Int, Int>) = n.flatMap { (id, k) -> List(k) { CardId(c(id)) } }
    private fun name(card: Int) = "Made-up ${card - BASE}"
    /** A document as the app's own words write it, since a fixture holds no bare fraction. */
    private fun <T> doc(serializer: SerializationStrategy<T>, value: T): JsonElement = JsonPrimitive(json.encodeToString(serializer, value))
    private fun logJson(l: ShootoutLog): JsonElement = doc(ShootoutLog.serializer(), l)

    /** A kept trial, its surprise apart since a fit is under it. */
    private fun kept(t: StoredTrial): JsonElement = buildJsonObject {
        put("trial", doc(StoredTrial.serializer(), t.copy(surprised = null))); put("surprised", nearOrNull(t.surprised))
    }

    private fun tell(p: Proposal): String = when (p) {
        is Proposal.Rate -> "rate ${p.stratum} ${p.hand} vs ${p.opponent} ${Bench.reasonWord(p.reason)}"
        is Proposal.Compare -> "compare ${p.stratum} ${p.left} or ${p.right} vs ${p.opponent} ${Bench.reasonWord(p.reason)}"
    }

    private fun tell(t: Trial): String = when (t) {
        is Rated -> "rated ${t.stratum} ${t.hand} vs ${t.opponent} ${t.answer} judge ${t.judge} plain ${t.plain} plan ${t.plan}"
        is Compared -> "compared ${t.stratum} ${t.left} or ${t.right} vs ${t.opponent} left ${t.leftPreferred} judge ${t.judge} plan ${t.plan}"
    }

    private fun est(e: Estimate?): JsonElement = if (e == null) JsonNull else {
        clear(e)
        buildJsonArray { add(near(e.value)); add(near(e.sd)) }
    }

    /** Each end of the ranges clear of zero, and each number written clear of the half its rounding turns on. */
    private fun clear(e: Estimate) {
        fun away(x: Double, line: Double) = require(x == line || abs(x - line) > 1e-7) { "$x lies within the tolerance of $line" }
        for (x in listOf(e.range95.start, e.range95.endInclusive, e.range80.start, e.range80.endInclusive)) if (e.sd != 0.0) away(x, 0.0)
        for (x in listOf(e.value, e.range95.start, e.range95.endInclusive, e.halfWidth95)) for (scale in listOf(1.0, 10.0)) if (x != 0.0) away(x * scale, floor(x * scale) + 0.5)
    }

    /** Values sorted by are apart, or one: an order between two alike is no order a fit gives. */
    private fun apart(xs: List<Double>): Boolean = xs.sorted().zipWithNext().all { (a, b) -> b - a > 1e-7 }

    // ---- the decks --------------------------------------------------------------------------------------------------

    private const val SEARCH = "When this card is Normal Summoned: You can add 1 \"Made-up\" monster from your Deck to your hand."
    private const val TRAP = "When a monster effect is activated (Quick Effect): You can discard this card; negate that effect."

    private val POOL: List<Card> = (1..32).map { n -> Card(CardId(c(n)), name(c(n)), "Effect Monster", "effect", if (n <= 3) SEARCH else if (n == 9) "" else "A made-up line\nof number $n.", alternateIds = if (n == 1) ids(1, 101) else emptyList()) } +
        (41..72).map { n -> Card(CardId(c(n)), name(c(n)), if (n % 2 == 0) "Spell Card" else "Effect Monster", if (n % 2 == 0) "spell" else "effect", if (n == 41 || n == 43) TRAP else "Theirs, number $n.", alternateIds = if (n == 41) ids(41, 141) else emptyList()) } +
        Card(CardId(c(90)), "Made-up Link", "Link Effect Monster", "link")

    private fun find(id: CardId): Card? = POOL.firstOrNull { it.id == id || id in it.alternateIds }

    private val POOL_JSON: JsonElement = list(POOL) { p -> buildJsonObject {
        put("id", p.id.value); put("name", p.name); put("type", p.type); put("frame", p.frameType); put("text", p.description); put("alternates", ints(p.alternateIds.map { it.value }))
    } }

    private class Setup(
        val name: String, val deck: Deck, val groups: DeckGroups = DeckGroups.EMPTY, val theirs: Deck? = null, val mine: Map<Turn, SidePlan> = emptyMap(), val answer: Map<Turn, SidePlan> = emptyMap(),
        val swap: CardSwap? = null, val priors: ShootoutPriors? = null, val trials: List<StoredTrial> = emptyList(),
    ) {
        val input = BenchInput(deck, ::find, groups, theirs?.let { Opponent("o-2", "Made-up Two", it) }, mine, answer, trials, swap, priors)
        val bench: Bench by lazy { Bench.of(input) }
        fun with(trials: List<StoredTrial>) = Setup(name, deck, groups, theirs, mine, answer, swap, priors, trials)

        /** [whole] with its trials, which a run's own log writes already. */
        fun json(whole: Boolean = true): JsonObject = buildJsonObject {
            put("deck", deckJson(deck)); put("cards", POOL_JSON)
            put("groups", list(groups.groups) { g -> buildJsonArray { add(g.id); add(g.name); add(g.color); add(g.order) } })
            put("assigned", list(groups.assignments.entries) { (k, v) -> buildJsonArray { add(k.value); add(v) } })
            put("theirs", theirs?.let(::deckJson) ?: JsonNull); put("mine", plans(mine)); put("answer", plans(answer))
            put("swap", swap?.let { ints(listOf(it.card.value, it.substitute.value)) } ?: JsonNull)
            put("priors", priors?.let { doc(ShootoutPriors.serializer(), it) } ?: JsonNull)
            put("log", if (whole) logJson(ShootoutLog(deck = "d", trials = trials)) else JsonNull)
        }

        private fun plans(p: Map<Turn, SidePlan>) = list(Turn.entries) { t -> p[t]?.let { s -> buildJsonArray { add(ints(s.out.map { it.value })); add(ints(s.into.map { it.value })); add(s.note) } } ?: JsonNull }
        private fun deckJson(d: Deck) = buildJsonObject { put("main", ints(d.main.map { it.value })); put("extra", ints(d.extra.map { it.value })); put("side", ints(d.side.map { it.value })) }
    }

    private val MINE = Deck(ids(1, 1, 101) + copies(2 to 3, 3 to 2, 4 to 3, 5 to 3, 6 to 3, 7 to 2, 8 to 2, 9 to 1, 10 to 1, 11 to 1, 12 to 1, 13 to 2), ids(90), copies(21 to 2, 22 to 1, 23 to 3))
    private val THEIRS = Deck(ids(41, 141) + copies(42 to 3, 43 to 2, 44 to 3, 45 to 3, 46 to 2, 47 to 1, 48 to 3, 49 to 1), emptyList(), copies(61 to 2, 62 to 1))
    private val GROUPS = DeckGroups(
        listOf(DeckGroup("g-t", "Traps", 2, 1), DeckGroup("g-s", "Starters", 3, 0), DeckGroup("g-e", "Empty", 1, 2), DeckGroup("g-x", "Extenders", 4, 3)),
        mapOf(CardId(c(101)) to "g-s", CardId(c(2)) to "g-s", CardId(c(4)) to "g-t", CardId(c(5)) to "g-t", CardId(c(6)) to "g-x", CardId(c(7)) to "g-x", CardId(c(8)) to "g-gone", CardId(c(31)) to "g-e"),
    )
    private val FIRST = SidePlan(copies(4 to 2, 9 to 1), copies(21 to 2, 22 to 1), "why")
    private val SECOND = SidePlan(ids(101, 5), copies(23 to 2, 90 to 1))
    private val THEIR_FIRST = SidePlan(copies(42 to 1), copies(61 to 1))
    private val THEIR_SECOND = SidePlan(ids(141) + copies(44 to 2), copies(61 to 2, 62 to 1))
    private val READING = ShootoutPriors(
        roles = listOf(RolePick(c(101), " Starters "), RolePick(c(2), "Starters"), RolePick(c(4), "Traps"), RolePick(c(5), "Traps"), RolePick(c(6), "Bricks"), RolePick(c(7), "  ")),
        leans = listOf(RoleLean("starters", 2, "they start"), RoleLean("Bricks", -9), RoleLean("Traps", 1, on = false), RoleLean("Traps", -1), RoleLean("Nobody", 1)),
        pairs = listOf(PairPick(c(9), c(2), "a line"), PairPick(c(2), c(9)), PairPick(c(10), c(11), on = false), PairPick(c(1), c(101)), PairPick(c(10), c(77)), PairPick(c(12), c(101))), summary = "wins by lines",
    )
    private val BOTH = Setup("both plans", MINE, GROUPS, THEIRS, mapOf(Turn.FIRST to FIRST, Turn.SECOND to SECOND), mapOf(Turn.FIRST to THEIR_FIRST, Turn.SECOND to THEIR_SECOND))

    private val STARTERS = Setup("starters", MINE, GROUPS.copy(assignments = MINE.main.distinct().filter { it != CardId(c(13)) }.associateWith { "g-s" }))

    private val SETUPS = listOf(
        Setup("alone", MINE), Setup("alone in groups", MINE, GROUPS), Setup("alone, read by Ai", MINE, priors = READING), Setup("in groups, read by Ai", MINE, GROUPS, priors = READING.copy(roles = READING.roles.take(2))),
        Setup("every card a role", Deck(copies(1 to 3, 2 to 3)), priors = ShootoutPriors(roles = listOf(RolePick(c(2), "B"), RolePick(c(1), "A"), RolePick(c(2), "C")))),
        Setup("no plans", MINE, GROUPS, THEIRS), Setup("my plan alone", MINE, GROUPS, THEIRS, mapOf(Turn.FIRST to FIRST)), Setup("their plan alone", MINE, GROUPS, THEIRS, answer = mapOf(Turn.FIRST to THEIR_FIRST, Turn.SECOND to SidePlan(note = "none"))),
        Setup("one turn", MINE, theirs = THEIRS, mine = mapOf(Turn.FIRST to FIRST, Turn.SECOND to SidePlan()), answer = mapOf(Turn.SECOND to THEIR_SECOND)), BOTH,
        Setup("a plan too deep", Deck(copies(1 to 3, 2 to 3, 3 to 1)), theirs = Deck(copies(41 to 3, 42 to 3)), mine = mapOf(Turn.FIRST to SidePlan(copies(1 to 2)), Turn.SECOND to SidePlan(copies(1 to 1))), answer = mapOf(Turn.SECOND to SidePlan(emptyList(), copies(61 to 1)), Turn.FIRST to SidePlan(copies(41 to 1)))),
        Setup("swap alone", MINE, GROUPS, swap = CardSwap(CardId(c(101)), CardId(c(21))), priors = READING), Setup("swap against", MINE, GROUPS, THEIRS, mapOf(Turn.FIRST to FIRST), mapOf(Turn.SECOND to THEIR_SECOND), CardSwap(CardId(c(8)), CardId(c(2)))),
        Setup("few cards", Deck(copies(1 to 3, 2 to 3)), theirs = Deck(copies(41 to 3, 42 to 3))),
        Setup("five cards", Deck(copies(1 to 3, 2 to 2))), Setup("their five", MINE, theirs = Deck(copies(41 to 3, 42 to 2))), Setup("swap not held", MINE, swap = CardSwap(CardId(c(30)), CardId(c(2)))), Setup("swap unknown", MINE, swap = CardSwap(CardId(c(199)), CardId(c(2)))),
        Setup("swap itself", MINE, swap = CardSwap(CardId(c(1)), CardId(c(101)))), Setup("swap extra", MINE, swap = CardSwap(CardId(c(1)), CardId(c(90)))),
        // Two pictures of one card in two groups, one group gone, a substitute with a group of its own, Ai's roles where no group is.
        Setup("two groups", MINE, GROUPS.copy(assignments = mapOf(CardId(c(101)) to "g-t", CardId(c(1)) to "g-s", CardId(c(2)) to "g-s"))), Setup("a group gone", MINE, GROUPS.copy(assignments = mapOf(CardId(c(101)) to "g-gone", CardId(c(1)) to "g-s", CardId(c(4)) to "g-t"))),
        Setup("a common pair named", MINE, priors = ShootoutPriors(leans = listOf(RoleLean(" cards ", 1), RoleLean(" all cards ", 2)), pairs = listOf(PairPick(c(4), c(5)), PairPick(c(1), c(2))))), Setup("many pairs named", MINE, priors = ShootoutPriors(pairs = (2..13).map { PairPick(c(1), c(it)) } + (4..6).map { PairPick(c(3), c(it)) })),
        Setup("swap between groups", MINE, GROUPS, swap = CardSwap(CardId(c(4)), CardId(c(2)))), Setup("swap read by Ai", MINE, swap = CardSwap(CardId(c(4)), CardId(c(21))), priors = READING),
    )

    /** Trials as a log may hold them: whole, half, of another day, or not this deck's at all. */
    private fun odd(alone: Boolean): List<StoredTrial> {
        val (first, second) = if (alone) Stratum.ALONE_FIRST to Stratum.ALONE_SECOND else Stratum.G1_FIRST to Stratum.G1_SECOND
        val six = if (alone) null else cs(41, 42, 43, 44, 45, 46)
        val five = if (alone) null else cs(141, 42, 42, 44, 45)
        fun t(id: String, st: Stratum = first, hand: List<Int> = cs(101, 2, 2, 4, 5), o: List<Int>? = if (st.goingFirst) six else five, answer: String? = "LEAN_WIN") = StoredTrial(id, 100, st.name, hand = hand, opponent = o, answer = answer)
        val six6 = cs(1, 2, 3, 4, 5, 6)
        val c0 = StoredTrial("c", 100, second.name, kind = "compare", left = six6, right = cs(1, 2, 3, 4, 5, 7), opponent = five, prefer = "right")
        return listOf(
            t("plain").copy(reason = "plain"), t("seen").copy(sawAi = true), t("ai").copy(judge = "ai", ai = AiVerdict("CLEAR_LOSS")), t("beside").copy(ai = AiVerdict("CLEAR_LOSS", sure = 0.7)), t("plain ai").copy(reason = "plain", judge = "ai"),
            t("no answer", answer = null), t("odd answer", answer = "MAYBE"), t("elsewhere", if (alone) Stratum.G1_FIRST else Stratum.ALONE_FIRST), t("never").copy(stratum = "NEVER"), t("empty", hand = emptyList()), t("a new card", hand = cs(1, 2, 3, 30, 31)), t("no opponent", o = null), t("kind").copy(kind = "triple"),
            t("sixth", second, six6).copy(sixth = c(3)), t("sixth unheld", second, six6).copy(sixth = c(9)), t("sixth by alternate", second, cs(101, 2, 3, 4, 5, 6)).copy(sixth = c(1)), t("turn draw", second, six6).copy(turnDraw = c(4)), t("turn draw unheld", second, six6).copy(turnDraw = c(9)),
            t("drew first", second, six6).copy(turnDraw = c(9), drew = cs(5, 1)), t("drew other", second, six6).copy(turnDraw = c(5), drew = cs(9)), t("drew both", second, six6).copy(turnDraw = c(5), drew = cs(4)), t("drew neither", second, six6).copy(turnDraw = c(11), drew = cs(9)), t("five and a draw", second, cs(1, 2, 3, 4, 5)).copy(turnDraw = c(4)),
            c0, c0.copy(id = "c drawn", leftSixth = c(6), rightSixth = c(7)), c0.copy(id = "c left", prefer = "left", ai = AiVerdict(prefer = "right")), c0.copy(id = "c odd", prefer = "both"), c0.copy(id = "c none", prefer = null), c0.copy(id = "c half", right = emptyList()),
            t("their draw").copy(theirTurnDraw = c(43)), t("they drew").copy(theirTurnDraw = c(42), theyDrew = cs(141, 43)),
            t("their new card", o = cs(41, 42, 43, 44, 45, 72)), t("they drew the one", o = cs(41, 42, 44, 45, 46, 47)).copy(theirTurnDraw = c(42), theyDrew = cs(141)),
            t("their turn's draw the one", o = cs(41, 42, 44, 45, 46, 47)).copy(theirTurnDraw = c(141)), t("they drew the one first", o = cs(41, 42, 44, 45, 46, 47)).copy(theyDrew = cs(141, 42)),
            t("sided", Stratum.SIDED_FIRST).copy(plans = PlanPrints("-${c(4)}x2 -${c(9)} +${c(21)}x2 +${c(22)}", "-${c(41)} -${c(44)}x2 +${c(61)}x2 +${c(62)}")), t("sided before", Stratum.SIDED_FIRST).copy(plans = PlanPrints("-${c(4)} +${c(22)}", "=")),
            t("sided before again", Stratum.SIDED_FIRST, cs(4, 4, 5, 21, 22)).copy(plans = PlanPrints("-${c(4)} +${c(22)}", "=")), t("sided otherwise", Stratum.SIDED_FIRST).copy(plans = PlanPrints("-${c(101)} +${c(22)}", "=")), t("sided unstamped", Stratum.SIDED_FIRST), t("sided second", Stratum.SIDED_SECOND).copy(plans = PlanPrints("=", "=")), t("unsided stamped").copy(plans = PlanPrints("=", "=")),
        )
    }

    private fun decksJson(d: Decks, strata: List<Stratum>, own: Int, theirs: Int): JsonElement = list(strata) { s -> buildJsonArray {
        add(ints((0 until own).map { d.own(s)[it] })); add(d.theirs(s)?.let { t -> ints((0 until theirs).map { t[it] }) } ?: JsonNull)
    } }

    private fun benches(): List<ParityCase> = buildList {
        for (plainSetup in SETUPS) {
            val s = plainSetup.with(if (plainSetup.name in listOf("few cards", "a plan too deep")) emptyList() else odd(plainSetup.theirs == null))
            val problem = Bench.problem(s.input)
            if (problem != null) { add(case("problem/${s.name}", "bench", { put("setup", s.json()) }, buildJsonObject { put("problem", problem) })); continue }
            val b = s.bench
            add(case("bench/${s.name}", "bench", { put("setup", s.json()) }, buildJsonObject {
                put("problem", problem); put("own", ints(b.own)); put("theirs", ints(b.theirs)); put("roles", strings(b.roleNames)); put("strata", strings(b.strata.map { it.name })); put("alone", b.alone)
                put("waiting", list(b.waiting.entries) { (k, v) -> strings(listOf(k.name, v)) }); put("prints", list(b.prints.entries.sortedBy { it.key }) { (k, v) -> strings(listOf(k.name, v.mine, v.theirs)) })
                put("starters", ints(b.kinds.starters.sorted())); put("interaction", ints(b.kinds.interaction.sorted())); put("print", b.print); put("deckPrint", b.deckPrint); put("aiRoles", b.aiRoles); put("ownRoles", PriorsBrief.ownRoles(b))
                put("decks", decksJson(b.decks, b.strata, b.own.size, b.theirs.size))
                put("swap", b.swap?.let { w -> buildJsonObject { put("card", w.card); put("substitute", w.substitute); put("decks", decksJson(w.decks, b.strata, b.own.size, b.theirs.size)) } } ?: JsonNull)
                put("spec", buildJsonObject {
                    put("cards", b.spec.cards); put("opponentCards", b.spec.opponentCards); put("roles", ints(b.spec.roles.toList())); put("pairs", strings(b.spec.pairs.map { "${it.a}-${it.b}" })); put("judges", b.spec.judges)
                    put("means", list(b.spec.priors.roleMeans, ::bits)); put("plans", list(b.spec.plans) { p -> strings(listOf(p.stratum.name, p.label) + p.cards.map { it.toString() }) })
                })
                put("roleOf", strings((b.own + c(199)).map(b::roleOf))); put("copies", list(b.strata) { st -> ints((b.own + c(199)).map { b.copies(it, st) }) }); put("canonical", ints(cs(1, 101, 141, 90, 199).map(b::canonical)))
                put("trials", list(s.trials) { t -> buildJsonObject {
                    put("read", b.trial(t)?.let(::tell)); put("all", strings(b.observations(t).map(::tell))); put("person", strings(b.observations(t, false).map(::tell))); put("kind", b.kindOf(t)?.key); put("again", b.proposal(t)?.let(::tell)); put("older", b.underOlderPlan(t))
                } })
                put("reading", PriorsBrief.text(b, "Made-up Deck", ::name) { id -> find(CardId(id))?.description })
            }))
            val shown = s.trials.mapNotNull { t -> b.proposal(t)?.let { t.id to it } }.filter { it.first in listOf("plain", "sixth", "c", "c drawn", "turn draw", "sided", "a new card") }
            if (s.name in listOf("alone in groups", "no plans", "both plans", "swap alone", "swap against")) for ((id, p) in shown) add(proposalCase("${s.name}/$id", s, id, p))
        }
        val reads = listOf(
            "{}", """{"roles":[{"card":"Made-up 1","role":"Starters"},{"card":"900000002","role":" bricks "},{"card":"made-up 1 ","role":"Again"}],"leans":[{"role":"STARTERS","step":2,"why":" they start "},{"role":"starters","step":1},{"role":"bricks","step":-2}],"pairs":[{"a":"Made-up 2","b":"Made-up 1","why":"w"},{"a":"1","b":"Made-up 1"}],"summary":" s "}""",
            """{"roles":[{"card":"Made-up 1","role":"Starters"},{"card":"900000101","role":"x"},{"card":"900000002","role":" bricks "}],"leans":[{"role":"STARTERS","step":2,"why":" they start "},{"role":"starters","step":1},{"role":"bricks","step":"-2"}],"pairs":[{"a":"Made-up 2","b":"Made-up 1","why":"w"},{"a":"Made-up 1","b":"Made-up 2"},{"a":"900000101","b":"Made-up 5"}],"summary":" s "}""",
            """{"roles":[{"card":"Nobody","role":"x"}]}""", """{"roles":[{"role":"x"}]}""", """{"roles":[{"card":"Made-up 1","role":" "}]}""", """{"roles":[{"card":"Made-up 1","role":"Starters"},{"card":"Made-up 2","role":"starters"}]}""",
            """{"roles":[${(1..9).joinToString { """{"card":"Made-up $it","role":"r$it"}""" }}]}""", """{"roles":[{"card":"Made-up 90","role":"x"}]}""", """{"roles":[{"card":"Made-up 1","role":"${"long ".repeat(9)}"},{"card":"Made-up 2","role":"B"}],"summary":"${"s".repeat(500)}"}""",
            """{"leans":[{"role":"starters","step":1},{"role":"UNGROUPED","step":0}]}""", """{"leans":[{"role":"Nobody","step":1}]}""", """{"leans":[{"step":1}]}""", """{"leans":[{"role":"Traps"}]}""", """{"leans":[{"role":"Traps","step":3}]}""", """{"leans":[{"role":"Traps","step":-3}]}""",
            """{"pairs":[{"a":"Made-up 1","b":"Made-up 1"}]}""", """{"pairs":[{"a":"Made-up 1","b":"900000101"}]}""", """{"pairs":[{"a":"No","b":"Made-up 1"}]}""", """{"pairs":[{"a":"Made-up 1","b":"No"}]}""", """{"pairs":[{"b":"Made-up 1"}]}""", """{"pairs":[{"a":"Made-up 21","b":"Made-up 1"}]}""",
            """{"pairs":[${(2..13).joinToString { """{"a":"Made-up 1","b":"Made-up $it"}""" }}]}""", """{"pairs":[${((2..13).map { 1 to it } + (3..4).map { 2 to it }).joinToString { (a, b) -> """{"a":"Made-up $a","b":"Made-up $b"}""" }}]}""", """{"pairs":[{"a":"Made-up 1","b":"Made-up 2","why":"${"w".repeat(300)}"}]}""",
        )
        for (s in listOf(SETUPS[0], SETUPS[1], SETUPS[5])) reads.forEachIndexed { i, r -> add(case("reading/${s.name}/$i", "reading", { put("setup", s.json()); put("answer", r); put("model", if (i % 2 == 0) "m" else null) }, when (val out = PriorsBrief.read(Json.parseToJsonElement(r).jsonObject, s.bench, ::name, if (i % 2 == 0) "m" else null, 77)) {
            is PriorsBrief.Read.Done -> buildJsonObject { put("done", ShootoutPriorsCodec.encode(out.priors)) }
            is PriorsBrief.Read.Problem -> buildJsonObject { put("problem", out.message) }
        })) }
        for (s in listOf(SETUPS[1], SETUPS[5], BOTH)) {
            val doubt = { p: Proposal.Rate -> p.hand.cards.sumOf { it * p.hand[it] } % 7.0 }
            for (size in if (s === BOTH) listOf(3, 99) else listOf(32)) add(case("calibration/${s.name}/$size", "calibration", { put("setup", s.json()); put("size", size) }, buildJsonObject {
                put("pick", strings(CalibrationSet.pick(s.bench, size).map(::tell)))
                put("doubted", strings(CalibrationSet.pick(s.bench, size, uncertainty = doubt).map(::tell)))
                put("short", strings(CalibrationSet.short(s.bench, uncertainty = doubt).map(::tell)))
                put("one", strings(CalibrationSet.pick(s.bench, size, strata = s.bench.strata.takeLast(1)).map(::tell))); put("elsewhere", strings(CalibrationSet.pick(s.bench, size, strata = listOf(if (s.bench.alone) Stratum.G1_FIRST else Stratum.ALONE_FIRST)).map(::tell)))
            }))
        }
    }

    private val VERDICT = AiVerdict("LEAN_LOSS", "left", 0.75, "a line", "m", listOf("x"), "r", 0.5, "k", "p", 5, "Is it?", 4)
    private val DRAWS = SeenDraws(c(2), c(43), cs(5), cs(44, 45))

    /** One hand shown, kept each way, and the brief Ai gets with it. */
    private fun proposalCase(name: String, s: Setup, trial: String, p: Proposal): ParityCase {
        val b = s.bench
        val hands = when (p) { is Proposal.Rate -> listOf(p.hand); is Proposal.Compare -> listOf(p.left, p.right) }
        val whats = listOf(TrialDraws.MINE, TrialDraws.THEIRS, TrialDraws.MY_DRAWS, TrialDraws.THEIR_DRAWS)
        val marks = TrialMarks(listOf("tired", "bricked"), c(101))
        fun ordered(o: TrialDraws.Ordered) = strings(o.opening.map { it.toString() } + "|" + o.draw?.toString())
        return case("shown/$name", "shown", { put("setup", s.json()); put("trial", trial) }, buildJsonObject {
            put("told", tell(p)); put("offered", SoloHands.offered(p)); put("seeds", strings(whats.map { TrialDraws.seed(p, it).toString() })); put("trialSeed", TrialDraws.seed(trial, TrialDraws.MINE).toString())
            val at = b.situation(p)
            put("situation", buildJsonArray { add(at.stratum.name); add(ints(at.hand)); add(at.opponent?.let(::ints) ?: JsonNull); add(at.draw); add(at.other?.let(::ints) ?: JsonNull); add(at.otherDraw) })
            put("kind", b.kindOf(p).key)
            put("hands", list(hands) { h ->
                val rest = b.restIds(p.stratum, h)
                buildJsonObject {
                    put("ids", ints(b.ids(h))); put("draw", b.drawId(h)); put("shown", ordered(b.shown(h))); put("rest", ints(rest)); put("size", TrialDraws.deckSize(b.shown(h), rest)); put("swapped", if (b.swap != null) ints(b.restIds(p.stratum, h, substituted = true)) else JsonNull)
                    put("after", list(listOf(-1, 0, 1, 3, 99)) { n -> TrialDraws.shown(b.shown(h), rest, n, 5).let { x -> strings(x.opening.map { it.toString() } + "|" + x.drawn.map { it.toString() } + "|" + x.draw?.toString() + x.shifted.toString()) } })
                    put("drawn", list(listOf(-1, 0, 2, 99)) { n -> ints(TrialDraws.drawn(rest, n, 6)) }); put("twin", b.swap?.twin(h)?.toString())
                }
            })
            put("theirs", p.opponent?.let { o -> buildJsonObject { put("ids", ints(b.opponentIds(o))); put("shown", ordered(b.theirShown(o, 9))); put("marked", ordered(b.theirShown(o.withDraw(o.cards.last()), 9))); put("rest", ints(b.theirRestIds(p.stratum, o))) } } ?: JsonNull)
            put("theirDeck", ints(b.theirRestIds(p.stratum, null))); put("ordered", ordered(TrialDraws.ordered(cs(1, 2, 3, 4, 5, 6), 11)))
            put("ai", kept(b.aiAnswer(p, VERDICT, "a", 7, "p", "exam", "s"))); put("bare", kept(b.aiAnswer(p, AiVerdict(), "a", 7, null, "solo", null)))
            put("kept", kept(when (p) { is Proposal.Rate -> b.rated(p, Answer.CLEAR_WIN, "x", 8, 900, "s", true, "audit", DRAWS, marks, 0.05); is Proposal.Compare -> b.compared(p, true, "x", 8, 900, "s", true, "audit", DRAWS, marks, 0.05) }))
            put("plain", kept(when (p) { is Proposal.Rate -> b.rated(p, Answer.CLEAR_LOSS, "x", 8, null, null, marks = TrialMarks(decisive = c(30))); is Proposal.Compare -> b.compared(p, false, "x", 8, null, null, marks = TrialMarks(decisive = c(7))) }))
            val examples = s.trials.filter { it.id in listOf("plain", "seen", "c", "never", "odd answer") }.mapIndexed { i, t -> Example(if (i == 1) t.copy(tags = listOf("bricked", "tired"), decisive = c(2)) else t, 0.5, if (i == 0) listOf(TrialNote("plain", "n".repeat(250)), TrialNote("plain", "two")) else emptyList()) }
            val rating = p is Proposal.Rate
            val briefs = listOf(
                JudgeBrief.of(b, p, null, null, emptyList(), "Made-up Deck", ::name, 50, 0),
                JudgeBrief.of(b, p, Prediction(0.625, 0.9, if (rating) Answer.LEAN_WIN else null, emptyList(), if (rating) null else true), "- One rule.\n- Two.", examples, "Made-up Deck", ::name, 50, 12, { id -> find(CardId(id))?.description }, 40),
                JudgeBrief.of(b, p, Prediction(0.375, 0.8, if (rating) Answer.CLEAR_LOSS else null, emptyList(), if (rating) null else false), " ", examples.take(1), "Made-up Deck", ::name, 50, 1, { "x\n".repeat(400) }, 40),
            )
            put("briefs", list(briefs) { j -> buildJsonObject {
                put("text", j.text); put("examples", strings(j.examples)); put("rubric", j.rubric); put("predicted", j.predicted?.let(::bits) ?: JsonNull); put("kind", j.kind.key); put("print", j.print); put("asked", j.asked); put("alone", j.alone); put("compare", j.compare); put("rubricAt", j.rubricAt)
                put("verdicts", list(listOf(j.verdict(Answer.COIN_FLIP, null, 1.5, " because ", "m", " "), j.verdict(null, false, -0.5, "w".repeat(300), null, "q".repeat(300)), j.verdict(null, true, null, null, null))) { v -> doc(AiVerdict.serializer(), v) })
            } })
        })
    }

    // ---- sessions ---------------------------------------------------------------------------------------------------

    private fun digest(f: Fit): JsonElement {
        var sum = 0.0
        var weighted = 0.0
        f.theta.forEachIndexed { i, x -> sum += x; weighted += x * (i + 1) }
        return buildJsonArray { add(near(sum)); add(near(weighted)); add(near((0 until f.theta.size).sumOf { f.covariance[it, it] })) }
    }

    /** The fit, each number moved by some ten times what a platform's maths may move it. */
    private fun moved(f: Fit, mix: SplitMix): Fit = Fit(f.spec, DoubleArray(f.theta.size) { f.theta[it] + (mix.below(2001) - 1000) * 1e-11 }, f.covariance, f.logDensity, f.iterations, f.converged, f.trials, f.noiseSd)

    /** Pickers dealing beside a session from fits moved a little: [agrees] is whether each chose what it did. */
    private class Shadows(spec: ModelSpec, decks: Decks, settings: PickerSettings, seed: Long) {
        private val mix = SplitMix(seed xor 0x51AD0L)
        private val pickers = List(3) { Picker(spec, decks, settings, seed) }
        fun agrees(trials: List<Trial>, fit: Fit, chosen: Proposal): Boolean = pickers.map { it.next(trials, moved(fit, mix)) }.all { it == chosen }
    }

    /** A person of a kind: likes some cards, dislikes others, and answers by the hand's sum and a little chance. */
    private fun opinion(b: Bench, h: Hand, o: Hand?, mix: SplitMix): Double =
        b.ids(h).sumOf { when (it - BASE) { 1 -> 0.9; 2 -> 0.6; 4 -> 0.5; 6 -> -0.9; 8 -> -0.6; 13 -> -0.8; 21 -> 0.8; else -> 0.0 } } - (o?.let { b.opponentIds(it).count { id -> id == c(41) || id == c(43) } * 0.7 } ?: 0.0) + (mix.below(200) - 100) / 100.0

    private fun answerOf(x: Double): Answer = Answer.entries[when { x < -1.0 -> 0; x < -0.2 -> 1; x < 0.5 -> 2; x < 1.3 -> 3; else -> 4 }.let { if (Answer.entries.first() == Answer.CLEAR_LOSS) it else 4 - it }]

    /** A log of [n] hands dealt in turn from every situation, answered by [opinion], some by Ai too. */
    private fun logOf(s: Setup, seed: Long, n: Int, ai: Boolean = false, older: Boolean = false, against: Boolean = false): ShootoutLog {
        val b = s.bench
        val mix = SplitMix(seed)
        val out = ArrayList<StoredTrial>()
        val pools = b.strata.associateWith { Pool.deal(b.decks, it, 2 * n + 2, seed + it.ordinal) }
        val notes = ArrayList<TrialNote>()
        for (i in 0 until n) {
            val st = b.strata[i % b.strata.size]
            val pool = pools.getValue(st)
            val (hand, o) = pool.hands[2 * i] to pool.opponents[2 * i]
            val said = opinion(b, hand, o, mix)
            var t = if (i % 9 == 7) b.compared(Proposal.Compare(hand, pool.hands[2 * i + 1], o, st), said >= opinion(b, pool.hands[2 * i + 1], o, mix), "t$i", 1000L + 10 * i, 4000, "s${i / 30}")
            else b.rated(Proposal.Rate(hand, o, st, if (i % 3 == 0) Reason.PLAIN else Reason.CHOSEN), answerOf(said), "t$i", 1000L + 10 * i, 3000L + mix.below(4000), "s${i / 30}")
            if (mix.below(3) == 0) t = t.copy(tags = if (said < 0) listOf("bricked") else if (mix.below(2) == 0) listOf("interrupted", "out-resourced") else listOf("opponent-bricked"), decisive = t.hands.first()[mix.below(5)])
            // Some with a reason alone, some with a card alone, some bricked and more.
            if (i % 7 == 2) t = t.copy(decisive = null) else if (i % 7 == 4) t = t.copy(tags = emptyList()) else if (i % 7 == 5 && "bricked" in t.tags) t = t.copy(tags = listOf("bricked", "out-resourced"))
            if (older && st.sided && i % 2 == 0) t = t.copy(plans = PlanPrints("-${c(4)} +${c(22)}", "="))
            if (ai && i % 11 == 3) t = t.copy(sawAi = true)
            out += t
            if (ai && (against || i % 2 == 0)) {
                val v = AiVerdict(t.answer?.let { a -> Answer.entries[Answer.entries.indexOfFirst { it.name == a }.let { if (against) 4 - it else (it + (if (i % 4 == 0) 1 else 0)).coerceAtMost(4) }].name }, t.prefer, listOf(0.6, 0.85, 0.95)[mix.below(3)], print = if (against && i % 3 == 0) "then" else b.print, asked = t.at - 5, kind = b.kindOf(t)?.key)
                out += t.copy(id = "a$i", at = t.at + 1, judge = "ai", of = t.id, sawAi = false, ai = v, answer = v.answer, mode = if (against && i < 40) "exam" else if (i % 8 == 0) "audit" else "apprentice", tags = emptyList(), decisive = null)
                if (against && i < 40) out[out.size - 2] = t.copy(mode = "calibration") else if (i % 8 == 0) out[out.size - 2] = t.copy(mode = "audit")
            }
            if (i % 10 == 4) notes += TrialNote("t$i", "a made-up note $i", 2000)
        }
        return ShootoutLog(deck = "d", opponent = if (b.alone) null else "o-2", trials = out, notes = notes, trust = if (ai) TrustSettings(0.8, 0.8, true) else null)
    }

    private fun predicted(p: Prediction): JsonElement = buildJsonObject {
        put("win", near(p.win)); put("sd", near(p.sd)); put("likeliest", p.likeliest?.name); put("chances", list(p.chances, ::near)); put("left", p.prefersLeft)
    }

    private fun runs(): List<ParityCase> = buildList {
        class Session(val setup: Setup, val from: Int, val steps: Int, val seed: Long, val pin: Stratum? = null, val withAi: Boolean = true, val ai: Boolean = false)
        val sessions = listOf(
            Session(SETUPS[1], 0, 4, 7), Session(SETUPS[1], 24, 6, 3), Session(SETUPS[2], 14, 3, 5, Stratum.SIDED_SECOND), Session(SETUPS[5], 16, 3, 21, ai = true),
            Session(BOTH, 24, 3, 13, withAi = false, ai = true), Session(SETUPS[13], 12, 7, 17),
        )
        sessions.forEachIndexed { n, x ->
            val log = logOf(x.setup, 0x5E55L + n, x.from, x.ai)
            val s = x.setup.with(log.trials)
            val b = s.bench
            val run = ShootoutRun(b, log, x.pin, x.seed, x.withAi)
            val shadows = Shadows(b.spec, b.decks, PickerSettings(pinned = run.pinned), x.seed)
            val mix = SplitMix(x.seed)
            val answers = ArrayList<Int>()
            var steps = 0
            val each = buildJsonArray {
                for (i in 0 until x.steps) {
                    val trials = run.modelTrials().filter { it.judge == Bench.PERSON }
                    val fit = run.fit
                    val p = run.next()
                    if (!shadows.agrees(trials, fit, p)) break
                    val before = run.predict(p)
                    val surer = run.predict(p, 1.0)
                    val seen = i % 5 == 4
                    // Now and then the last answer the model would look for.
                    val a = if (i % 3 == 1) (if (before.win > 0.5) 0 else 4) else mix.below(5)
                    answers += a
                    val t = when (p) {
                        is Proposal.Rate -> run.answer(p, Answer.entries[a], "n$i", 9000L + i, 700, "s", seen, if (seen) "supervised" else null)
                        is Proposal.Compare -> run.prefer(p, a % 2 == 0, "n$i", 9000L + i, 700, "s", seen, if (seen) "supervised" else null)
                    }
                    add(buildJsonObject { put("dealt", tell(p)); put("before", predicted(before)); put("surer", predicted(surer)); put("kept", kept(t)); put("fit", digest(run.fit)) })
                    steps++
                }
            }
            require(steps >= 3) { "session $n is steady for $steps hands only" }
            add(case("session/$n", "session", { put("setup", s.json(whole = false)); put("log", logJson(log)); put("pin", x.pin?.name); put("seed", x.seed); put("withAi", x.withAi); put("answers", ints(answers)) }, buildJsonObject {
                put("pinned", run.pinned?.name); put("steps", each); put("read", run.trialsRead); put("fitted", run.fitted); put("inPlay", strings(run.strataInPlay().map { it.name })); put("noise", near(run.noise))
                put("judges", list(0..2) { j -> buildJsonArray { add(near(run.noiseOf(j))); add(near(run.weightOf(j))); add(near(run.leanOf(j))); add(run.answersOf(j)) } })
                val settled = run.settled()
                put("settled", settled.toString()); put("enough", settled.enough)
                run.mark("n0", listOf("bricked"), run.log.trials.last { it.id == "n0" }.hands.first().first()); run.mark("none", listOf("bricked"), null)
                run.amend { it.copy(trials = emptyList(), opponentName = "Made-up Renamed", notes = listOf(TrialNote("n0", "n", 1))) }
                put("amended", logJson(run.log.copy(trials = run.log.trials.map { it.copy(surprised = null) }))); put("same", digest(run.fit))
                run.recordAll(emptyList()); run.recordAll(listOf(StoredTrial("junk", stratum = "NEVER"), run.log.trials.first { it.judge == "person" }.copy(id = "again")))
                put("recorded", digest(run.fit)); put("readThen", run.trialsRead)
                run.rewrite { it.erased(setOf("n1", "t0", "again")).log }
                put("rewritten", digest(run.fit)); put("readLast", run.trialsRead); put("ids", strings(run.log.trials.map { it.id }))
            }))
        }
        // An answer the model gave little chance, blind and after Ai's; and with too few blind answers before it.
        val thirty = logOf(SETUPS[1], 0x5E99L, 30)
        val fewBlind = thirty.copy(trials = thirty.trials.mapIndexed { i, t -> if (i < 14) t else t.copy(sawAi = true) })
        val beside = thirty.copy(trials = thirty.trials.mapIndexed { i, t -> if (i % 3 == 0) t.copy(ai = AiVerdict("CLEAR_LOSS", "left", 0.7)) else t })
        for ((name, log) in listOf("thirty" to thirty, "few blind" to fewBlind, "beside" to beside)) {
            val s = SETUPS[1].with(log.trials)
            fun run() = ShootoutRun(s.bench, log, null, 5)
            val asked = run()
            val (trial, given) = log.trials.filter { it.kind == StoredTrial.RATE }.firstNotNullOf { t ->
                val p = s.bench.proposal(t)!!
                Answer.entries.firstOrNull { a -> (Surprise.of(listOf(-1.0, 0.0, 1.0).map { asked.predict(p, it) }, a.name, 30) ?: 1.0) < 0.06 }?.let { t to it }
            }
            for (seen in listOf(false, true)) add(case("asked/$name/$seen", "asked", { put("setup", s.json(whole = false)); put("log", logJson(log)); put("trial", trial.id); put("given", given.name); put("seen", seen) }, buildJsonObject {
                val r = run()
                put("read", r.trialsRead); put("kept", kept(r.answer(s.bench.proposal(trial)!! as Proposal.Rate, given, "n", 9000, 700, "s", seen, null)))
            }))
        }
        // The rule on ratings made up: what a pinned session reads, and the line it stops at.
        val rated = (0 until 8).flatMap { k -> listOf(Stratum.G1_FIRST, Stratum.G1_SECOND).map { st -> CardRating(k, st, Estimate(1.0, if (k < 6 && st == Stratum.G1_FIRST) 1.0 else 2.0 + k), if (k == 7 && st == Stratum.G1_FIRST) 0.0 else 0.25) } }
        for (share in listOf(0.5, 0.75, 0.875, 1.0)) for (half in listOf(1.0, 3.0, 5.0, 20.0)) for (strata in listOf(listOf(Stratum.G1_FIRST), listOf(Stratum.G1_FIRST, Stratum.G1_SECOND), listOf(Stratum.SIDED_FIRST))) add(case("stop/$share/$half/${strata.joinToString("+")}", "stop", {
            put("ratings", list(rated) { r -> buildJsonArray { add(r.card); add(r.stratum.name); add(bits(r.estimate.value)); add(bits(r.estimate.sd)); add(bits(r.drawShare)) } }); put("share", bits(share)); put("half", bits(half)); put("strata", strings(strata.map { it.name }))
        }, StopRule(half, share).read(Ratings(rated, emptyList(), emptyMap()), strata).let { x -> buildJsonObject { put("words", x.toString()); put("enough", x.enough) } }))
    }

    // ---- results ----------------------------------------------------------------------------------------------------

    private fun cell(k: Stratum, c: CardCell): JsonElement = buildJsonArray { add(k.name); add(est(c.estimate)); add(bits(c.drawShare)); add(c.trials) }

    private fun rows(rows: List<PatternRow>): JsonElement = list(rows) { r -> buildJsonObject {
        put("key", r.pattern.key); put("family", r.pattern.family.name); put("words", r.pattern.words); put("cells", list(r.cells.entries) { (k, v) -> buildJsonArray { add(k.name); add(est(v.rate)); add(est(v.lift)); add(bits(v.share)); add(v.trials) } })
        put("shares", list(r.shares.entries) { (k, v) -> buildJsonArray { add(k.name); add(bits(v)) } })
    } }

    private fun results(): List<ParityCase> = buildList {
        class Read(val setup: Setup, val n: Int, val seed: Long, val pin: Stratum? = null, val ai: Boolean = false, val older: Boolean = false, val classes: Boolean = false, val against: Boolean = false)
        val reads = listOf(
            Read(SETUPS[1], 0, 1), Read(SETUPS[1], 90, 2, classes = true), Read(SETUPS[0], 40, 3, Stratum.ALONE_FIRST), Read(SETUPS[5], 100, 4, ai = true), Read(BOTH, 120, 5, older = true, classes = true), Read(SETUPS[8], 60, 7, ai = true),
            // Nearly every hand with a starter; and an Ai that answers everything the other way about.
            // Ten hands rated, and nine: whether the person is steady is said from ten.
            Read(SETUPS[0], 11, 11), Read(SETUPS[0], 10, 12),
            Read(STARTERS, 30, 8), Read(SETUPS[1], 80, 9, ai = true, against = true),
        )
        fun read(n: String, x: Read) {
            val log = logOf(x.setup, 0xE5A1L * x.seed, x.n, x.ai, x.older, x.against)
            val s = x.setup.with(log.trials)
            val b = s.bench
            val run = ShootoutRun(b, log, x.pin)
            val asked = ShootoutPatterns.handsToClassify(run, log.trials)
            val classes = if (!x.classes) emptyMap() else asked.keys.withIndex().filter { it.index % 5 != 4 && it.index < 300 }.associate { (i, k) -> k to listOf("One: card", "Two card", " ", "One: card", "Three")[(k.hashCode() and 0xFFFF) % 5].ifBlank { "Two card" } }
            val r = run.results(classes)
            val against = if (b.alone) null else "Made-up Two"
            val called = ShootoutPatterns.called(r.patterns)
            val trust = ShootoutTrust.read(run)
            require(apart(trust.moved.map { abs(it.change) })) { "read $n: Ai's answers moved two cards alike" }
            for (c in r.checks.values) if (!c.residual.isNaN()) clear(Estimate(c.residual, 1.0))
            val first = b.strata.first()
            val counts = ReasonCounts.of(log.trials, b::canonical)
            val behind: List<Pair<JsonObject, Behind>> = buildList {
                fun of(kind: String, b: Behind, more: JsonObjectBuilder.() -> Unit = {}) = add(buildJsonObject { put("kind", kind); put("stratum", b.stratum?.name); more() } to b)
                for (st in b.strata) for (card in cs(1, 4)) { of("card", Behind.Card(card, st)) { put("card", card) }; of("drawn", Behind.Drawn(card, st)) { put("card", card) }; of("deciding", Behind.Deciding(card, st)) { put("card", card) } }
                of("pair", Behind.Pair(c(1), c(2), first)) { put("a", c(1)); put("b", c(2)) }; of("win", Behind.WinRate(first)); of("all", Behind.All); of("ai", Behind.Ai)
                of("tagged", Behind.Tagged("bricked", first)) { put("tag", "bricked") }; for (h in listOf(true, false)) of("tagged", Behind.Tagged("bricked", first, c(6), h)) { put("tag", "bricked"); put("card", c(6)); put("holding", h) }
                for (row in (r.patterns.take(3) + r.classPatterns.take(1))) of("pattern", Behind.Pattern(row.pattern.key, first)) { put("key", row.pattern.key) }
                for (p in r.plans) { of("plan", Behind.Plan(p.stratum, p.yourCards, false)) { put("cards", ints(p.yourCards.sorted())); put("theirs", false) }; of("plan", Behind.Plan(p.stratum, p.theirCards, true)) { put("cards", ints(p.theirCards.sorted())); put("theirs", true) } }
                for (k in trust.state.kinds.filter { it.pairs > 0 }.take(2)) for (a in listOf(true, false)) of("kind", Behind.Kind(k.kind.key, a)) { put("key", k.kind.key); put("audits", a) }
            }
            val kindOf = { t: StoredTrial -> b.kindOf(t)?.key }
            val sorter = PatternSorter(b, classes)
            add(case("results/$n", "results", {
                put("setup", s.json(whole = false)); put("log", logJson(log)); put("pin", x.pin?.name); put("classes", list(classes.entries) { (k, v) -> strings(listOf(k, v)) }); put("behind", list(behind) { it.first })
            }, buildJsonObject {
                put("strata", strings(r.strata.map { it.name })); put("waiting", list(r.waiting.entries) { (k, v) -> strings(listOf(k.name, v)) }); put("inPlay", strings(r.inPlay.map { it.name }))
                put("cards", list(r.cards) { c -> buildJsonObject {
                    put("card", c.card); put("role", c.role); put("copies", c.copies); put("cells", list(c.cells.entries) { (k, v) -> cell(k, v) }); put("drawn", list(c.drawn.entries) { (k, v) -> cell(k, v) }); put("next", list(c.next.entries) { (k, v) -> buildJsonArray { add(k.name); add(est(v)) } })
                } })
                put("pairs", list(r.pairs) { p -> buildJsonArray { add(p.a); add(p.b); add(p.stratum.name); add(est(p.estimate)); add(p.trials) } }); put("winRates", list(r.winRates.entries) { (k, v) -> buildJsonArray { add(k.name); add(est(v)) } })
                put("checks", list(r.checks.values) { k -> buildJsonArray { add(k.stratum.name); add(near(k.modelScore)); add(near(k.residual)); add(near(k.residualSd)); add(k.plainTrials); add(near(k.corrected)); add(ShootoutWords.randomCheck(k)) } })
                put("worth", list(SideWorth.fromShootout(r, "them")) { w -> buildJsonArray { add(w.card); add(w.opponent); add(near(w.points)); add(near(w.low)); add(near(w.high)); add(w.source); add(w.n); add(w.first) } })
                put("counts", list(r.counts.entries) { (k, v) -> strings(listOf(k.name, "$v")) }); put("tallies", ints(listOf(r.kept, r.fitted, r.olderPlans))); put("settled", r.settled.toString()); put("noise", near(r.noise)); put("steadiness", nearOrNull(r.steadiness))
                put("patterns", rows(r.patterns)); put("classPatterns", rows(r.classPatterns))
                put("plans", list(r.plans) { p -> buildJsonObject { put("stratum", p.stratum.name); put("yours", est(p.yours)); put("theirs", est(p.theirs)); put("yourCards", ints(p.yourCards.sorted())); put("theirCards", ints(p.theirCards.sorted())); put("trials", ints(listOf(p.yourTrials, p.theirTrials))) } })
                for (alpha in listOf(0.05, 0.4)) put("calls$alpha", list(r.calls(alpha)) { k -> strings(listOf("${k.card}", k.stratum.name, "${k.gains}", ShootoutWords.call(name(k.card), k, true), ShootoutWords.call(name(k.card), k, false))) })
                put("called", strings(called.map { (k, st) -> "$k $st" }.sorted())); put("roll", r.roll()?.let { o -> clear(Estimate(o.difference, o.sd)); buildJsonArray { add(o.first.name); add(o.second.name); add(near(o.difference)); add(near(o.half95)); add(o.choice); add(ShootoutWords.roll(o)) } } ?: JsonNull); put("toSettle", r.handsToSettle())
                put("described", ShootoutResultsWords.describe(r, "Made-up Deck", against, ::name)); put("patternWords", PatternWords.describe(r.patterns, r.plans, r.strata, b.alone, against))
                put("whatIf", list(listOf(1 to 4, 4 to null, null to 101, 1 to 101, 199 to 1, 1 to 21, null to null)) { (from, to) -> run.whatIf(from?.let(::c), to?.let(::c))?.let { by -> buildJsonObject { put("by", list(by.entries) { (k, v) -> buildJsonArray { add(k.name); add(est(v)) } }); put("words", ShootoutResultsWords.whatIf("a change", by)) } } ?: JsonNull })
                put("writeUp", list(ShootoutWriteUp.entries(r, against, ::name, "d", if (b.alone) null else "o-2", "print", 88)) { e -> strings(listOf(e.text, e.proof.tool, e.proof.input, e.proof.excerpt, e.proof.deck, "${e.proof.at}", "${ShootoutWriteUp.isOurs(e.text, against)}", e.proven(5).status.name, "${e.proven(5).checkedAt}", "${e.proven(5).proofs.size}")) })
                // The siding plans again, each a hundred times as sure, so that they are called.
                val sharp = { e: Estimate? -> e?.let { Estimate(it.value, it.sd / 100) } }
                val plans = r.plans.map { PlanResult(it.stratum, sharp(it.yours), sharp(it.theirs), it.yourCards, it.theirCards, it.yourTrials, it.theirTrials) }
                val sure = ShootoutResults(r.strata, r.waiting, r.cards, r.pairs, r.winRates, r.checks, r.counts, r.kept, r.fitted, r.olderPlans, r.settled, r.noise, r.steadiness, r.inPlay, r.patterns, plans)
                put("writeUpSure", list(ShootoutWriteUp.entries(sure, against, ::name, "d", if (b.alone) null else "o-2", "print", 88)) { e -> strings(listOf(e.text, e.proof.input, e.proof.excerpt)) })
                put("reasons", buildJsonObject { put("any", counts.any); put("words", counts.words(::name)); put("named", list(b.strata) { st -> ints(cs(1, 2, 4, 6).map { counts.named(it, st) }) }); put("bricks", list(b.strata) { st -> list(cs(1, 2, 6)) { k -> counts.bricks(k, st)?.let { q -> buildJsonArray { add(ints(listOf(q.with, q.withOf, q.without, q.withoutOf))); add(bits(q.withShare)); add(bits(q.withoutShare)) } } ?: JsonNull } }) })
                put("behind", list(behind) { (_, q) -> strings(ShootoutResults.trialsBehind(log.trials, q, kindOf, b::canonical, sorter).map { it.id }) })
                put("toClassify", buildJsonObject {
                    val hands = asked.entries.toList()
                    put("count", hands.size); put("sum", hands.withIndex().sumOf { (i, h) -> (i + 1L) * h.value.sumOf { (it - BASE).toLong() } }); put("hands", list(hands.take(30) + hands.takeLast(5)) { (k, v) -> buildJsonArray { add(k); add(ints(v)) } })
                }); put("sorter", buildJsonObject { put("roleful", sorter.roleful); put("kinds", strings(sorter.kinds())); put("counts", strings(sorter.roleCounts())); put("classes", strings(sorter.classKeys())) })
                put("keys", list(log.trials.take(12)) { t -> strings(sorter.keysOf(t).sorted()) })
                put("trust", buildJsonObject {
                    put("share", bits(trust.aiShare)); put("weighted", near(trust.aiWeighted)); put("weight", near(trust.aiWeight)); put("lean", near(trust.aiLean)); put("noise", near(trust.aiNoise)); put("seenWeight", nearOrNull(trust.seenWeight)); put("seenLean", nearOrNull(trust.seenLean))
                    put("moved", list(trust.moved) { m -> buildJsonArray { add(m.card); add(m.stratum.name); add(est(m.with)); add(est(m.without)) } }); put("flagged", strings(trust.flagged.map { "${it.card} ${it.stratum}" }))
                    put("words", ShootoutTrustWords.shareWords(trust, "Ai")); put("said", ShootoutTrustWords.share(trust)); put("described", ShootoutTrustWords.describe("Made-up Deck", b, log, "- One rule.", trust, ::name))
                    // Numbers made up: eight cards moved past the line, one on it and two short of it.
                    val made = listOf(9.0, -8.0, 7.0, 6.0, -5.0, 4.0, 3.0, 2.5, 2.0, 1.9, 0.0).mapIndexed { k, by -> Moved(c(k + 1), b.strata.first(), Estimate(1.0 + by, 1.0), Estimate(1.0, if (k == 7) 3.0 else 1.0)) }
                    // And a state made up: how many kinds are open, and what the rest still need.
                    fun kind(k: KindTrust, open: Boolean, sure: Double) = KindTrust(k.kind, k.agree, k.pairs, k.range, k.sureAgree, sure, k.sureRange, k.current, k.stale, open, k.why, k.audits, k.misses, k.closedAt, k.solo)
                    fun state(closed: Int, sure: Double, solo: Boolean) = trust.state.let { s -> TrustState(TrustSettings(0.8, 0.8, solo), s.kinds.mapIndexed { i, k -> kind(k, i >= closed, sure) }, Calibration(60, 0.1, 0.05, emptyList()), s.audits, s.seen, s.pairs, s.counted, s.solo, s.aiAnswers, 0.75, 12) }
                    put("headlines", list(listOf(0, 1, 2, trust.state.kinds.size)) { n -> strings(listOf(3.0, 9.5, 12.0).flatMap { x -> listOf(true, false).map { ShootoutTrustWords.headline(state(n, x, it), "Ai") } }) })
                    val much = TrustReport(state(1, 3.0, true), trust.aiShare, trust.aiWeighted, trust.aiWeight, trust.aiLean, trust.aiNoise, trust.seenWeight, trust.seenLean, made)
                    put("muchFlagged", ints(much.flagged.map { it.card })); put("muchDescribed", ShootoutTrustWords.describe("Made-up Deck", b, log, null, much, ::name))
                })
                // The same with what a long log would say made up: enough known, and both plans of both turns worth something.
                fun later(settled: StopRule.Settled) = ShootoutResults(
                    listOf(Stratum.SIDED_FIRST, Stratum.SIDED_SECOND), emptyMap(), r.cards, r.pairs, linkedMapOf(Stratum.SIDED_FIRST to Estimate(55.25, 3.0), Stratum.SIDED_SECOND to Estimate(44.125, 3.0)), emptyMap(), emptyMap(), 90, 80, 0, settled, r.noise, r.steadiness, r.strata,
                    listOf(9.25, -12.25, 6.25, 0.25).mapIndexed { i, x -> PatternRow(HandPattern("k$i", PatternFamily.ROLE, "pattern $i"), listOf(Stratum.SIDED_FIRST, Stratum.SIDED_SECOND).take(1 + i % 2).associateWith { st -> PatternCell(Estimate(50 + x, 1.0), Estimate(if (st == Stratum.SIDED_FIRST) x else 0.25, 1.0), 0.25, 3) }) },
                    listOf(PlanResult(Stratum.SIDED_FIRST, Estimate(8.25, 2.0), Estimate(-7.25, 2.0), emptySet(), emptySet(), 9, 9), PlanResult(Stratum.SIDED_SECOND, Estimate(-9.25, 2.0), Estimate(6.25, 2.0), emptySet(), emptySet(), 9, 9), PlanResult(Stratum.SIDED_SECOND, Estimate(1.0, 2.0), null, emptySet(), emptySet(), 9, 9)),
                )
                put("later", list(listOf(StopRule.Settled(22, 24, 5.0, true), StopRule.Settled(3, 24, 1000.0, false))) { x -> later(x).let { l -> buildJsonObject {
                    put("toSettle", l.handsToSettle()); put("roll", l.roll()?.let(ShootoutWords::roll)); put("described", ShootoutResultsWords.describe(l, "Made-up Deck", against, ::name))
                    put("writeUp", strings(ShootoutWriteUp.entries(l, against, ::name, "d", null, "print", 88).flatMap { listOf(it.text, it.proof.input) }))
                } } })
                put("steps", list(TeachSteps.of(b, log, "Ai").steps) { t -> strings(listOf("${t.number}", t.name, t.state.name, t.status, t.words, t.action.name, t.label)) })
            }))
        }
        reads.forEachIndexed { n, x -> read("$n", x) }
        // A reading is a fit, some seconds of Kotlin's time, so one in ten of those asked for.
        ParityStir.made("results", 10) { i, r ->
            read("random $i", Read(SETUPS[r.below(SETUPS.size)], 2 + r.below(70), 100 + r.below(1_000_000).toLong(), ai = r.below(2) == 0, older = r.below(4) == 0, classes = r.below(4) == 0, against = r.below(8) == 0))
            emptyList<ParityCase>()
        }
    }

    // ---- card against card ------------------------------------------------------------------------------------------

    private fun versus(): List<ParityCase> = buildList {
        val swaps = listOf(
            Triple(SETUPS[11], 40, null), Triple(SETUPS[12], 50, null), Triple(SETUPS[11], 0, null), Triple(SETUPS[12], 26, Stratum.G1_SECOND), Triple(Setup("swap in", MINE, GROUPS, swap = CardSwap(CardId(c(2)), CardId(c(23)))), 30, Stratum.SIDED_FIRST),
            Triple(SETUPS[12], 24, null),
        )
        fun one(name: String, n: Int, setup: Setup, from: Int, pin: Stratum?, both: Boolean = true) {
            // Hands of both decks, so the two cards have each been judged; or of one, so the next is dealt from the other.
            val b0 = setup.bench
            val swap = b0.swap!!
            val mix = SplitMix(0x5A9L + n)
            // The last session was all of one stratum, and nearly all of the deck as built.
            val trials = (0 until from).map { i ->
                val st = b0.strata[if (n == 5) 0 else i % b0.strata.size]
                val pool = Pool.deal(if (i % 4 < 2 || !both || n == 5) b0.decks else swap.decks, st, 1, 100L * n + i)
                b0.rated(Proposal.Rate(pool.hands[0], pool.opponents[0], st, Reason.CHOSEN), answerOf(opinion(b0, pool.hands[0], pool.opponents[0], mix) + 1.5 * pool.hands[0][swap.substitute]), "t$i", 10L * i, null, "s")
            } + listOf(StoredTrial("junk", stratum = "NEVER"))
            val s = setup.with(trials)
            val b = s.bench
            val run = VersusRun(b, ShootoutLog(deck = "d", trials = trials), pin, 31L + n)
            fun side(r: VersusResults): JsonElement = buildJsonObject {
                put("cards", ints(listOf(r.card, r.substitute, r.withCard, r.withSubstitute, r.answered))); put("alone", est(r.alone)); put("overall", est(r.overall))
                put("sides", list(r.sides) { x ->
                    val telling = x.partners.map { abs(it.synergy.value) / (it.synergy.sd + 1e-9) }
                    val sorted = apart(telling)
                    buildJsonObject {
                        put("stratum", x.stratum.name); put("alone", est(x.alone)); put("aloneHands", x.aloneHands); put("drawn", est(x.drawn)); put("drawnHands", x.drawnHands); put("overall", est(x.overall)); put("withCard", est(x.withCard)); put("withSubstitute", est(x.withSubstitute)); put("held", bits(x.heldShare))
                        put("sorted", sorted); put("partners", list(if (sorted) x.partners else x.partners.sortedBy { it.partner }) { p -> buildJsonArray { add(p.partner); add(est(p.both)); add(est(p.synergy)); add(p.hands); add(p.shown); add(VersusWords.partner(p, "A", "B", name(p.partner))) } })
                    }
                })
                put("telling", strings(r.telling.map { (st, p) -> "$st ${p.partner}" })); put("verdict", VersusWords.verdict(r.alone, "A", "B")); put("overallWords", VersusWords.verdict(r.overall, "A", "B"))
            }
            val answers = List(14) { mix.below(5) }
            add(case("versus/$name", "versus", { put("setup", s.json(whole = false)); put("log", logJson(ShootoutLog(deck = "d", trials = trials))); put("pin", pin?.name); put("seed", 31L + n); put("answers", ints(answers)) }, buildJsonObject {
                put("pinned", run.pinned?.name); put("strata", strings(run.strata.map { it.name })); put("fitted", run.fitted); put("held", ints(run.held().toList())); put("before", side(run.progress()))
                // A session pinned to what its decks cannot deal keeps that stratum all the same, and fails at its first hand.
                put("steps", list(if (run.strata.all { it in b.strata }) answers.withIndex() else emptyList()) { (i, a) ->
                    val d = run.next()
                    val t = run.answer(d, Answer.entries[a], "n$i", 9000L + i, 60, "s", SeenDraws(turnDraw = c(2)))
                    buildJsonObject { put("dealt", tell(d.proposal)); put("substituted", d.substituted); put("kept", kept(t)); put("fit", digest(run.fit)) }
                })
                put("thrown", if (run.strata.all { it in b.strata }) null else runCatching { run.next() }.exceptionOrNull()?.let { "${it::class.simpleName}: ${it.message}" })
                put("heldThen", ints(run.held().toList())); if (n < 2) put("after", side(run.results(1200)))
                run.rewrite { it.erased(setOf("n0", "t1")).log }
                put("rewritten", digest(run.fit)); put("count", run.log.trials.size); put("fittedThen", run.fitted)
            }))
        }
        swaps.forEachIndexed { n, (setup, from, pin) -> one("$n", n, setup, from, pin) }
        ParityStir.made("versus", 10) { i, r ->
            one("random $i", 2 + r.below(1_000_000), SETUPS[11 + r.below(2)], r.below(60), if (r.below(3) == 0) Stratum.entries[r.below(Stratum.entries.size)] else null, r.below(2) == 0)
            emptyList<ParityCase>()
        }
    }

    /** The partners that tell two cards apart, the most telling first whichever of the two they stand for. */
    private fun telling(): List<ParityCase> = listOf(listOf(3.0, -9.0, 5.0, -4.0, 0.5), listOf(-9.0, -3.0, -5.0, 4.0, 8.0)).mapIndexed { n, xs ->
        val none = Estimate(0.0, 1.0)
        val sides = listOf(Stratum.G1_FIRST, Stratum.G1_SECOND).mapIndexed { i, st -> VersusSide(st, none, 0, null, 0, xs.mapIndexed { k, x -> VersusPartner(c(k + 1), none, Estimate(x + i / 4.0, 1.0), 3) }, none, none, none, 0.5) }
        case("telling/$n", "telling", { put("synergy", list(xs, ::bits)) }, strings(VersusResults(c(1), c(2), sides, none, none, 0, 0, 0).telling.map { (st, p) -> "$st ${p.partner}" }))
    }

    // ---- words round given numbers ----------------------------------------------------------------------------------

    private fun estimates() = listOf(0.0 to 0.0, 6.25 to 2.0, -6.25 to 2.0, 0.04 to 0.01, -0.04 to 3.0, 12.5 to 6.0, 1.0 to 0.4, 1.5 to 0.5, 2.5 to 1.5, -0.75 to 0.6, 33.349 to 20.0, 0.5 to 1.0, 0.45 to 8.0, 9.96 to 0.1, -100.0 to 1.0, 3.0 to 2.0, 0.5 to 8.0, -0.5 to 8.0, 0.49 to 8.0).map { (a, b) -> Estimate(a, b) }

    private fun words(): List<ParityCase> = buildList {
        // The numbers and words themselves, some of which only a screen reads.
        add(case("constants", "constants", {}, buildJsonObject {
            put("deck_bench.PAIRS", Bench.PAIRS)
            put("deck_bench.SMALLEST", Bench.SMALLEST)
            put("deck_bench.PERSON", Bench.PERSON)
            put("deck_bench.AI", Bench.AI)
            put("deck_bench.SEEN", Bench.SEEN)
            put("deck_bench.JUDGES", Bench.JUDGES)
            put("deck_bench.UNGROUPED", Bench.UNGROUPED)
            put("deck_bench.OTHER", Bench.OTHER)
            put("deck_bench.ALL_CARDS", Bench.ALL_CARDS)
            put("deck_bench.ALONE", strings(Bench.ALONE.map { it.name }))
            put("deck_bench.MATCHUP", strings(Bench.MATCHUP.map { it.name }))
            put("shootout_patterns.POOL", ShootoutPatterns.POOL)
            put("shootout_patterns.MIXES", ShootoutPatterns.MIXES)
            put("shootout_patterns.MIN_SHARE", bits(ShootoutPatterns.MIN_SHARE))
            put("shootout_patterns.MIN_LIFT", bits(ShootoutPatterns.MIN_LIFT))
            put("shootout_reasons.BRICKED", Reasons.BRICKED)
            put("shootout_reasons.INTERRUPTED", Reasons.INTERRUPTED)
            put("shootout_reasons.OUT_RESOURCED", Reasons.OUT_RESOURCED)
            put("shootout_reasons.THEY_BRICKED", Reasons.THEY_BRICKED)
            put("shootout_reasons.SURPRISE_CHANCE", bits(Surprise.CHANCE))
            put("shootout_reasons.SURPRISE_SURE", bits(Surprise.SURE))
            put("shootout_reasons.SURPRISE_MIN_ANSWERS", Surprise.MIN_ANSWERS)
            put("shootout_reasons.SURPRISE_EVERY", Surprise.EVERY)
            put("shootout_reasons.NOTE_MAX", Surprise.NOTE_MAX)
            put("shootout_reasons.FATIGUE_MIN_ANSWERS", Fatigue.MIN_ANSWERS)
            put("shootout_reasons.WARM_UP", Fatigue.WARM_UP)
            put("shootout_reasons.SPAN", Fatigue.SPAN)
            put("shootout_reasons.PAUSE_MS", Fatigue.PAUSE_MS)
            put("shootout_reasons.RECENT", Fatigue.RECENT)
            put("shootout_reasons.SURPRISES", Fatigue.SURPRISES)
            put("shootout_reasons.SLOWER", bits(Fatigue.SLOWER))
            put("shootout_reasons.FASTER", bits(Fatigue.FASTER))
            put("shootout_reasons.MIN_HANDS", ReasonCounts.MIN_HANDS)
            put("shootout_run.SESSION_MS", ShootoutRun.SESSION_MS)
            put("shootout_run.REPORT_POOL", ShootoutRun.REPORT_POOL)
            put("shootout_run.REPORT_SEED", ShootoutRun.REPORT_SEED)
            put("shootout_run.STOP", strings(listOf("${ShootoutRun.STOP.halfWidth}", "${ShootoutRun.STOP.share}")))
            put("shootout_trust.FLAG_POINTS", bits(ShootoutTrust.FLAG_POINTS))
            put("shootout_words.SWIPE_LEAN", ShootoutWords.SWIPE_LEAN.toRawBits())
            put("shootout_words.SWIPE_CLEAR", ShootoutWords.SWIPE_CLEAR.toRawBits())
            put("shootout_write_up.TOOL", ShootoutWriteUp.TOOL)
            put("shootout_write_up.CARDS", ShootoutWriteUp.CARDS)
            put("trial_draws.OPENING", TrialDraws.OPENING)
            put("trial_draws.MINE", TrialDraws.MINE)
            put("trial_draws.THEIRS", TrialDraws.THEIRS)
            put("trial_draws.MY_DRAWS", TrialDraws.MY_DRAWS)
            put("trial_draws.THEIR_DRAWS", TrialDraws.THEIR_DRAWS)
            put("versus_results.POOL", VersusResults.POOL)
            put("versus_results.QUICK_POOL", VersusResults.QUICK_POOL)
            put("versus_results.MIN_PARTNER_HANDS", VersusResults.MIN_PARTNER_HANDS)
            put("versus_run.BALANCE", VersusRun.BALANCE)
            put("versus_run.MAX_TRIES", VersusRun.MAX_TRIES)
            put("versus_run.SESSION_MS", VersusRun.SESSION_MS)
            put("versus_run.FOCUS", bits(VersusRun.FOCUS))
            put("versus_words.EVEN_POINTS", bits(VersusWords.EVEN_POINTS))
            put("calibration_set.MIN", CalibrationSet.MIN)
            put("calibration_set.MAX", CalibrationSet.MAX)
            put("calibration_set.SIZE", CalibrationSet.SIZE)
            put("calibration_set.SHORT_PER_KIND", CalibrationSet.SHORT_PER_KIND)
            put("calibration_set.DEALT", CalibrationSet.DEALT)
            put("judge_brief.CARD_TEXT", JudgeBrief.CARD_TEXT)
            put("judge_brief.WHY", JudgeBrief.WHY)
            put("priors_brief.ROLE_NAME", PriorsBrief.ROLE_NAME)
            put("priors_brief.MAX_ROLES", PriorsBrief.MAX_ROLES)
            put("priors_brief.WHY", PriorsBrief.WHY)
            put("synthetic_deck.COPIES", ints(SyntheticDeck.COPIES.toList()))
            put("synthetic_deck.OPPONENT_COPIES", ints(SyntheticDeck.OPPONENT_COPIES.toList()))
            put("synthetic_deck.ROLES", ints(SyntheticDeck.ROLES.toList()))
            put("synthetic_deck.ROLE_MEANS", buildJsonArray { SyntheticDeck.ROLE_MEANS.forEach { add(bits(it)) } })
            put("synthetic_deck.PAIR_EFFECTS", buildJsonArray { SyntheticDeck.PAIR_EFFECTS.forEach { add(bits(it)) } })
            put("trust_study.PRINT", TrustStudy.PRINT)
            put("synthetic_deck.PAIRS", strings(SyntheticDeck.PAIRS.map { "(${it.a}, ${it.b})" }))
        }))
        add(case("fixed", "fixed", {}, buildJsonObject {
            for (alone in listOf(true, false)) { put("labels$alone", strings(ShootoutWords.SCALE.map { ShootoutWords.label(it, alone) })); put("question$alone", ShootoutWords.question(alone)) }
            put("bands", strings(ShootoutWords.SCALE.map(ShootoutWords::band))); put("keys", strings((-1..6).map { ShootoutWords.byKey(it)?.name })); put("keyOf", ints(Answer.entries.map(ShootoutWords::keyOf)))
            put("strata", list(Stratum.entries) { strings(listOf(ShootoutWords.stratum(it), ShootoutWords.situation(it, null), ShootoutWords.where(it))) })
        }))
        for (n in listOf(0, 1, 2, 19, 20, 21, 24, 25, 199, 200, 201, 224, 225, 1010)) add(case("count/$n", "count", { put("n", n) }, buildJsonObject { put("hands", ShootoutWords.hands(n)); put("round", ShootoutWords.roundHands(n)) }))
        for (x in listOf(-0.5, 0.0, 0.004, 0.005, 0.0149, 0.049, 0.05, 0.25, 0.35, 0.45, 0.5, 0.59, 0.6, 0.79, 0.8, 0.995, 1.0, 1.2, 2.5, -2.45, 12.349, -0.04, 99.96, 1e9)) add(case("number/$x", "number", { put("x", bits(x)) }, strings(listOf(ShootoutWords.certainty(x), ShootoutWords.inTen(x), ShootoutWords.steadiness(x), ShootoutWords.points(x), ShootoutWords.percent(x), ShootoutWords.chance(x), Surprise.words(x), VersusWords.points(abs(x))))))
        estimates().forEachIndexed { i, e -> add(case("estimate/$i", "estimate", { put("value", bits(e.value)); put("sd", bits(e.sd)) }, buildJsonObject {
            put("range", ShootoutWords.range(e)); put("next", strings(listOf(ShootoutWords.nextCopy(e, 0), ShootoutWords.nextCopy(e, 3), ShootoutWords.nextCopy(null, 3))))
            put("call", strings(listOf(true, false).map { ShootoutWords.call("Made-up", Call(c(1), Stratum.G1_SECOND, e), it) })); val roll = ShootoutResults.Roll(Stratum.G1_FIRST, Stratum.G1_SECOND, e.value, e.sd)
            put("roll", ShootoutWords.roll(roll)); put("choice", roll.choice); put("half", bits(roll.half95)); put("p", near(ShootoutResults.pValue(e)))
            put("versus", strings(listOf(VersusWords.call(e).name, VersusWords.verdict(e, "A", "B"), VersusWords.range(e), VersusWords.percent(e), VersusWords.known(e), VersusWords.partner(VersusPartner(c(1), e, e, 30), "A", "B", "C"))))
            val cells = listOf(PatternCell(Estimate(50 + e.value, 2.0), e, 0.125, 7))
            put("cell", strings(cells.flatMap { x -> listOf(true, false).flatMap { listOf(PatternWords.cell(HandPattern("k", PatternFamily.KIND, "with a starter"), x, it), PatternWords.lift(x, it)) } }))
            for (st in listOf(Stratum.SIDED_FIRST, Stratum.SIDED_SECOND)) put("plan$st", strings(PatternWords.plan(PlanResult(st, e, null, emptySet(), emptySet(), 0, 0), "Made-up Two") + PatternWords.plan(PlanResult(st, null, e, emptySet(), emptySet(), 0, 0), "Made-up Two")))
        })) }
        val lifts = listOf(0.0, 4.0, 9.0, -8.0, 9.0, -8.0, 2.9, -3.0)
        val rows = lifts.mapIndexed { i, l -> PatternRow(HandPattern("k$i", PatternFamily.ROLE, "pattern $i"), mapOf(Stratum.G1_FIRST to PatternCell(Estimate(50 + l, 1.0), Estimate(l, 1.0), 0.2, 3)) + if (i % 2 == 0) mapOf(Stratum.G1_SECOND to PatternCell(Estimate(40.0, 1.0), Estimate(-l, 4.0), 0.2, 3)) else emptyMap()) }
        for (alpha in listOf(0.05, 1e-9, 0.9)) add(case("called/$alpha", "called", { put("lifts", list(lifts, ::bits)); put("alpha", bits(alpha)) }, buildJsonObject {
            val called = ShootoutPatterns.called(rows, alpha)
            put("called", strings(called.map { (k, s) -> "$k $s" }.sorted())); put("headlines", strings(Stratum.entries.flatMap { st -> listOf(true, false).map { PatternWords.headline(rows, st, called, it) } })); put("described", PatternWords.describe(rows, emptyList(), Stratum.entries, false, null))
        }))
        for (known in listOf(0, 20, 21, 24)) for (more in listOf(null, -5, 0, 7, 33, 333)) add(case("early/$known/$more", "early", { put("known", known); put("more", more) }, buildJsonObject { val s = StopRule.Settled(known, 24, 5.0, known >= 21); put("words", ShootoutWords.tooEarly(s, more)); put("said", s.toString()) }))
        for ((r, sd) in listOf(0.0 to 1.0, 3.0 to 1.0, -3.0 to 1.0, 2.0 to 1.0, 3.0 to Double.NaN, -0.04 to Double.NaN, -7.25 to 0.5, 0.06 to 0.01)) for (n in listOf(1, 12)) add(case("check/$r/$sd/$n", "check", { put("residual", bits(r)); put("sd", bits(sd)); put("n", n) }, buildJsonObject { val k = RealWorld.Check(Stratum.G1_FIRST, 50.0, r, sd, n); put("words", ShootoutWords.randomCheck(k)); put("corrected", bits(k.corrected)) }))
        for ((x, y) in listOf(0f to 0f, 0.119f to 0f, 0.12f to 0f, 0.319f to 0f, 0.32f to 0.1f, -0.12f to 0f, -0.32f to 0f, -0.2f to 0.1f, 0f to -0.12f, 0f to -0.13f, 0f to 0.5f, 0.2f to -0.29f, 0.2f to -0.31f, 0.2f to -0.2f, 0.5f to -0.51f)) add(case("swipe/$x/$y", "swipe", { put("x", x.toRawBits()); put("y", y.toRawBits()) }, text(ShootoutWords.swipe(x, y)?.name)))
        for (pin in listOf(null) + Stratum.entries) for ((i, strata) in listOf(Bench.ALONE, Bench.MATCHUP, Bench.MATCHUP.take(2), listOf(Stratum.SIDED_SECOND, Stratum.G1_SECOND), listOf(Stratum.SIDED_FIRST), emptyList()).withIndex()) for (waits in listOf(true, false)) add(case("pin/$pin/$i/$waits", "pin", { put("pin", pin?.name); put("strata", strings(strata.map { it.name })); put("waits", waits) }, ShootoutPin.carry(pin, strata, if (waits) mapOf(Stratum.SIDED_FIRST to "Waiting.") else emptyMap(), "Made-up Two").let { strings(listOf(it.pin?.name, it.said)) }))
        for (o in listOf(null, "Made-up Two")) for (e in listOf("x (Shootout, the deck alone)", "x (Shootout, against Made-up Two) \n", "x (Shootout, against Made-up Two).", "(Shootout, against Made-up Tw)")) add(case("ours/$o/${e.trim()}/${e.length}", "ours", { put("opponent", o); put("entry", e) }, buildJsonObject { put("mark", ShootoutWriteUp.mark(o)); put("ours", ShootoutWriteUp.isOurs(e, o)) }))
        // Surprise: a rating's chances at three readings, or a comparison's.
        fun reading(win: Double, sd: Double, chances: List<Double>) = Prediction(win, sd, null, chances, null)
        val even = listOf(0.05, 0.079, 0.08, 0.3, 0.491)
        for (sd in listOf(1.5, 1.51)) for (given in Answer.entries.map { it.name } + listOf("left", "right", "MAYBE")) for (answers in listOf(14, 15)) add(case("surprise/$sd/$given/$answers", "surprise", { put("sd", bits(sd)); put("given", given); put("answers", answers) }, buildJsonObject {
            val all = listOf(reading(0.95, 0.1, even), reading(0.93, sd, even.map { it * 1.005 }), reading(0.99, 0.2, even.reversed().map { it / 7 }))
            put("chance", Surprise.of(all, given, answers)?.let(::bits) ?: JsonNull); put("low", Surprise.of(listOf(reading(0.03, 0.1, even), reading(0.06, 0.2, even), reading(0.01, 0.1, even)), given, answers)?.let(::bits) ?: JsonNull); put("none", Surprise.of(emptyList(), given, answers)?.let(::bits) ?: JsonNull); put("short", Surprise.of(listOf(reading(0.5, 0.1, emptyList())), given, answers)?.let(::bits) ?: JsonNull)
        }))
        for (n in listOf(null, 0, 4, 5, 6)) add(case("may-ask/$n", "may-ask", { put("since", n) }, buildJsonObject { put("ask", Surprise.mayAsk(n)) }))
        fun tired(name: String, ms: List<Long?>, surprised: List<Boolean>) = add(case("tired/$name", "tired", { put("ms", buildJsonArray { ms.forEach { add(it) } }); put("surprised", buildJsonArray { surprised.forEach { add(it) } }) }, Fatigue.read(ms, surprised).let { r -> strings(listOf(r?.kind?.name, r?.words)) }))
        val calm = List(24) { false }
        fun pace(from: Long, to: Long, n: Int = 24) = List(n) { (if (it < n / 2) from else to) + it % 3 }
        // Times all apart, so the middle one is one of them, an even count's two and an odd one's one.
        for (n in listOf(20, 21, 24, 27)) for (more in listOf(2100, 2600, 3300)) tired("apart $n $more", List(n) { 4000L + (it * 137) % 700 + if (it < n / 2) 0 else more }, List(n) { false })
        tired("steady", pace(4000, 4000), calm); tired("slowed", pace(4000, 6400), calm); tired("just slower", pace(4000, 6300), calm); tired("rushed", pace(8000, 3999), calm); tired("just faster", pace(8000, 4010), calm); tired("few", pace(4000, 9000, 19), calm); tired("twenty", pace(4000, 9000, 20), calm)
        tired("paused", pace(4000, 120_000).mapIndexed { i, t -> if (i > 15) 120_001L else t }, calm); tired("no times", List(24) { null }, calm); tired("zero", List(24) { if (it < 12) 0L else 5L }, calm); tired("late times", List(24) { if (it < 14) null else 5000L }, calm); tired("odd many", pace(4000, 6400, 25).mapIndexed { i, t -> if (i == 5) null else t }, calm)
        for ((early, late) in listOf(0 to 2, 0 to 3, 1 to 3, 2 to 4, 3 to 12, 0 to 12)) for (n in listOf(19, 20, 30)) tired("surprised $early $late of $n", pace(4000, 4000), List(n) { it < early || it >= n - late })
    }

    // ---- the made-up matchup ----------------------------------------------------------------------------------------

    private fun sims(): List<ParityCase> = buildList {
        fun strataOf(alone: Boolean) = if (alone) listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND) else listOf(Stratum.G1_FIRST, Stratum.G1_SECOND)
        for ((n, seed) in listOf(1L, 2L, 77L).withIndex()) add(case("matchup/$seed", "matchup", { put("seed", seed); put("win", bits(0.5 + 0.05 * n)) }, buildJsonObject {
            val w = SyntheticDeck.matchup(seed, winRate = 0.5 + 0.05 * n)
            put("truth", list(w.truth.toList(), ::near)); put("real", w.realPairs.size)
        }))
        class Asked(val seed: Long, val trials: Int, val every: Int, val settings: PickerSettings, val judge: (SyntheticDeck, Long) -> SimJudge, val how: Int)
        val how: List<(SyntheticDeck, Long) -> SimJudge> = listOf({ w, s -> SimJudge(w, s) }, { w, s -> SimJudge(w, s, 0.2, 0.1, 0.4, 0.9, 0.5, 20, 0.6, mapOf(0 to 1.5, 9 to -1.0), 0) })
        val asked = listOf(
            Asked(1, 24, 8, PickerSettings(), how[0], 0), Asked(2, 18, 5, PickerSettings(plainShare = 0.1, repeatShare = 0.3, repeatAge = 3, compareShare = 0.4, handCandidates = 30, compareCandidates = 25, climb = 2, pairWeight = 0.5, winRateWeight = 1.0, targetPool = 60, skipCertainty = 0.5, skipSd = 1.2, balanceSlack = 0), how[1], 1),
            Asked(3, 30, 10, Study.PLAIN, how[1], 1), // Twelve hands: the fourteenth is two hands worth the same, whose order is a last digit's.
            Asked(4, 12, 4, PickerSettings(plainShare = 0.0, repeatShare = 0.0, compareShare = 1.0, climb = 0, targetPool = 60), how[0], 0), Asked(6, 8, 8, PickerSettings(plainShare = 0.0, repeatShare = 0.0, pairWeight = 0.0, winRateWeight = 0.0), how[0], 0),
            // Hands passed over as near certain, rated and compared.
            Asked(8, 6, 6, PickerSettings(plainShare = 0.0, repeatShare = 0.0, handCandidates = 12, climb = 0, targetPool = 60, skipCertainty = 0.42, skipSd = 9.0), how[0], 0), Asked(9, 6, 6, PickerSettings(plainShare = 0.0, repeatShare = 0.0, compareShare = 1.0, compareCandidates = 20, climb = 0, targetPool = 60, skipCertainty = 0.3, skipSd = 9.0), how[0], 0), Asked(5, 14, 7, PickerSettings(plainShare = 0.0, repeatShare = 0.0, compareCandidates = 0, handCandidates = 12, pinned = Stratum.G1_SECOND), how[0], 0),
        )
        for ((n, x) in asked.withIndex()) {
            val w = SyntheticDeck.matchup(x.seed)
            // The study again beside pickers whose fits are moved a little: as many hands as they all agree on.
            val shadows = Shadows(w.spec, w.decks, x.settings, x.seed * 17 + 5)
            val whole = Study.run(w, x.settings, x.trials, x.seed, x.every, x.judge(w, x.seed * 101 + 3), 60)
            var last = Fitter.fit(w.spec, emptyList())
            var steady = 0
            for (i in 0 until x.trials) {
                if (!shadows.agrees(whole.trials.take(i), last, whole.proposals[i])) break
                last = Fitter.fit(w.spec, whole.trials.take(i + 1), last.theta)
                steady++
            }
            require(steady >= 6) { "study $n is steady for $steady hands only" }
            val r = if (steady == x.trials) whole else Study.run(w, x.settings, steady, x.seed, x.every, x.judge(w, x.seed * 101 + 3), 60)
            add(case("study/$n", "study", { put("seed", x.seed); put("trials", steady); put("every", x.every); put("judge", x.how); put("settings", settings(x.settings)) }, buildJsonObject {
                val picker = Picker(w.spec, w.decks, x.settings, 1)
                put("plain", x.settings == Study.PLAIN); put("strata", strings(picker.strata.map { it.name })); put("lagging", list(listOf(1, 3, 9, r.trials.size)) { k -> strings(picker.lagging(r.trials.take(k)).map { it.name }) })
                put("shown", strings(r.proposals.map(::tell))); put("answers", strings(r.trials.map(::tell)))
                put("checks", list(r.checkpoints) { k -> buildJsonArray { add(k.trials); add(near(k.cardError)); add(bits(k.covered80)); add(bits(k.covered95)); add(near(k.noise)) } }); put("fit", digest(r.fit))
                put("to", list(listOf(1.0, 15.0, 100.0)) { t -> buildJsonObject { put("at", r.trialsTo(t)) } }); put("pairs", strings(r.pairCalls(w.realPairs).map { "${it.real} ${it.shown}" }))
                put("rates", list(r.winRates()) { k -> list(listOf(k.truth, k.model, k.sd, k.naive, k.residual), ::near) })
            }))
        }
        // One judge asked hand after hand, long past where its tiring stops, of hands holding a favoured card once and more.
        for (seed in listOf(3L, 4L)) add(case("judge/$seed", "judge", { put("seed", seed) }, buildJsonObject {
            val w = SyntheticDeck.matchup(seed)
            val judge = how[1](w, seed)
            val pool = Pool.deal(w.decks, Stratum.G1_SECOND, 80, seed)
            require(pool.hands.any { it[0] > 1 || it[9] > 1 }) { "no hand holds a favoured card twice" }
            put("asked", list(0 until 40) { i ->
                val (a, b) = pool.hands[2 * i] to pool.hands[2 * i + 1]
                val p = if (i % 2 == 0) Proposal.Compare(a, b, pool.opponents[2 * i], Stratum.G1_SECOND) else Proposal.Rate(a, pool.opponents[2 * i], Stratum.G1_SECOND, Reason.CHOSEN)
                val t = judge.answer(p, i * 7)
                buildJsonArray { add(tell(t)); add(near(judge.lastRead)) }
            })
        }))
        for ((n, set) in listOf(TrustSettings(solo = true), TrustSettings(0.5, 0.7, true), TrustSettings(0.5, 0.7)).withIndex()) for (alike in listOf(true, false)) {
            val w = SyntheticDeck.matchup(40L + n)
            val quiet = { s: Long, judge: Int, offset: Double -> SimJudge(w, s, 0.05, 0.05, 0.0, 0.0, 0.0, 300, offset, judge = judge) }
            val study = TrustStudy(w, quiet(5, 0, 0.0), quiet(6, 1, 0.0), 9L + n, set)
            study.apprentice(70)
            study.solo(50)
            if (!alike) study.ai = quiet(7, 1, 3.0)
            study.solo(60, 9)
            add(case("trust/$n/$alike", "trust", { put("seed", 40L + n); put("n", n); put("alike", alike); put("settings", doc(TrustSettings.serializer(), set)) }, buildJsonObject {
                put("kept", list(study.stored) { t -> strings(listOf(t.id, "${t.at}", t.stratum, t.hand.joinToString(","), t.opponent?.joinToString(","), t.answer, t.judge, t.of, t.mode, t.reason, t.ai?.kind, t.ai?.answer, "${t.ai?.asked}")) })
                put("sure", list(study.stored.mapNotNull { it.ai?.sure }, ::near)); put("solos", study.solos); put("audits", study.audits); put("closed", list(study.closed.entries) { (k, v) -> strings(listOf(k, "$v")) }); put("read", strings(study.model.map(::tell)))
                put("open", strings(study.trust().open.map { it.kind.key }))
            }))
        }
    }

    private fun settings(p: PickerSettings): JsonElement = buildJsonObject {
        put("plain", bits(p.plainShare)); put("repeat", bits(p.repeatShare)); put("age", p.repeatAge); put("compare", bits(p.compareShare)); put("hands", p.handCandidates); put("compares", p.compareCandidates); put("climb", p.climb); put("pairWeight", bits(p.pairWeight)); put("drawnWeight", bits(p.drawnWeight)); put("winRateWeight", bits(p.winRateWeight))
        put("pool", p.targetPool); put("certainty", bits(p.skipCertainty)); put("sd", bits(p.skipSd)); put("slack", p.balanceSlack); put("pinned", p.pinned?.name)
    }
}

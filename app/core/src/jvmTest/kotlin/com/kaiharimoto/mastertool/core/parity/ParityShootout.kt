package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.shootout.math.Cholesky
import com.kaiharimoto.mastertool.core.shootout.math.Logistic
import com.kaiharimoto.mastertool.core.shootout.math.Matrix
import com.kaiharimoto.mastertool.core.shootout.math.Normal
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.model.CardRating
import com.kaiharimoto.mastertool.core.shootout.model.CardPair
import com.kaiharimoto.mastertool.core.shootout.model.Compared
import com.kaiharimoto.mastertool.core.shootout.model.Contrast
import com.kaiharimoto.mastertool.core.shootout.model.DeckList
import com.kaiharimoto.mastertool.core.shootout.model.Decks
import com.kaiharimoto.mastertool.core.shootout.model.Estimate
import com.kaiharimoto.mastertool.core.shootout.model.Fit
import com.kaiharimoto.mastertool.core.shootout.model.Fitter
import com.kaiharimoto.mastertool.core.shootout.model.Hand
import com.kaiharimoto.mastertool.core.shootout.model.HandRates
import com.kaiharimoto.mastertool.core.shootout.model.HandValue
import com.kaiharimoto.mastertool.core.shootout.model.Layout
import com.kaiharimoto.mastertool.core.shootout.model.Likelihood
import com.kaiharimoto.mastertool.core.shootout.model.ModelSpec
import com.kaiharimoto.mastertool.core.shootout.model.OldPlan
import com.kaiharimoto.mastertool.core.shootout.model.Pool
import com.kaiharimoto.mastertool.core.shootout.model.Posterior
import com.kaiharimoto.mastertool.core.shootout.model.Prior
import com.kaiharimoto.mastertool.core.shootout.model.Priors
import com.kaiharimoto.mastertool.core.shootout.model.Rated
import com.kaiharimoto.mastertool.core.shootout.model.Reporter
import com.kaiharimoto.mastertool.core.shootout.model.Sparse
import com.kaiharimoto.mastertool.core.shootout.model.Stratum
import com.kaiharimoto.mastertool.core.shootout.model.Target
import com.kaiharimoto.mastertool.core.shootout.model.Trial
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.floor

/*
 * R4, Shootout's fit (docs/rust/R4.md): its maths (`shootout-math`), its hands, decks, model and value
 * (`shootout-hands`), the likelihood, the posterior and the fit (`shootout-fit`), and the numbers a person is shown
 * (`shootout-report`). Every deck is made-up copies over cards numbered from 0, every number drawn from `SplitMix` or
 * written here; hands come from the app's own `Pool.deal` on a seed.
 *
 * A double held exactly is written as its bits (`ParityJson.double`). One that passed through `exp`, `ln` or `pow` is
 * written `near` (`{"near": <bits>}`), and the runner declares the tolerance it is held to; whatever is decided from
 * such a value is written exactly, and no case is written whose deciding value lies within that tolerance of the line
 * it is judged against (`clear`).
 */
internal object ParityShootout {
    fun lanes(): List<ParityLane> = listOf(math(), hands(), fit(), report())

    // ---------------------------------------------------------------------------------------------------------
    // How values are written, and the tolerance the exporter keeps its cases clear of.
    // ---------------------------------------------------------------------------------------------------------

    /** The tolerance R4 starts from, which the runners declare: no deciding value may lie within it of its line. */
    private const val REL = 1e-9
    private const val ABS = 1e-12

    private fun bits(x: Double): JsonObject = ParityJson.double(x)

    /** A double that passed through `exp`, `ln` or `pow`, held within the runner's tolerance. */
    private fun near(x: Double): JsonObject = buildJsonObject {
        put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0'))
    }

    private fun bitsAll(xs: DoubleArray): JsonArray = buildJsonArray { xs.forEach { add(bits(it)) } }
    private fun nearAll(xs: DoubleArray): JsonArray = buildJsonArray { xs.forEach { add(near(it)) } }
    private fun valued(xs: DoubleArray, exact: Boolean): JsonArray = if (exact) bitsAll(xs) else nearAll(xs)
    private fun valued(x: Double, exact: Boolean): JsonObject = if (exact) bits(x) else near(x)
    private fun ints(xs: IntArray): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun ints(xs: List<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun strings(xs: List<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    /**
     * A value decided on, [a] less [b], is clear of the [line] it is judged against: each of the two is held within the
     * tolerance (relative [REL], absolute [floor]), so their difference may drift by both, and is kept twice that from
     * the line. Equal operands are the same on every system, and so is their difference, an exact 0.
     */
    private fun clearDifference(a: Double, b: Double, line: Double, what: String, floor: Double = TAIL) {
        if (a == b) return
        val drift = 2 * (REL * (abs(a) + abs(b)) + 2 * floor)
        require(abs(a - b - line) > drift) { "$what: $a less $b lies within the tolerance of $line" }
    }

    /** The floor of the tolerance a runner declares for the logistic curve's own values, whose tails keep their digits. */
    private const val TAIL = 1e-300

    /**
     * An estimate's words and its range's side of zero are decided from two values held within the tolerance: each end
     * of the 95 % range clear of zero, and each number written clear of the half a rounding to a tenth turns on. An
     * exact zero is only ever both sides' (no hand held, a hand against itself), and is clear.
     */
    private fun clearEstimate(e: Estimate, what: String) {
        val v = e.value
        val sd = e.sd
        val drift = 2 * (ABS + REL * abs(v) + Normal.Z95 * (ABS + REL * sd))
        for (end in listOf(v - Normal.Z95 * sd, v + Normal.Z95 * sd)) {
            require(end == 0.0 || abs(end) > drift) { "$what: the range's end $end lies within the tolerance of 0" }
        }
        for ((x, scale) in listOf(v to 1.0, e.halfWidth95 to Normal.Z95)) {
            if (x == 0.0) continue
            val tenths = x * 10
            val half = floor(tenths) + 0.5
            val room = 2 * 10 * (ABS + REL * abs(x)) * scale
            require(abs(tenths - half) > room && abs(tenths) > room) { "$what: $x lies within the tolerance of a rounding" }
        }
    }

    /** What [after] changed of [before], entry by entry: `[index, value]` where the bits differ. */
    private fun changes(before: DoubleArray, after: DoubleArray, exact: Boolean): JsonArray = buildJsonArray {
        for (i in before.indices) if (before[i].toBits() != after[i].toBits()) add(buildJsonArray { add(i); add(valued(after[i], exact)) })
    }

    /** A matrix's entries that are not zero, `[row, column, value]`, row by row. */
    private fun entries(m: Matrix): JsonArray = buildJsonArray {
        for (i in 0 until m.n) for (j in 0 until m.n) if (m[i, j] != 0.0 || 1.0 / m[i, j] < 0) add(buildJsonArray { add(i); add(j); add(bits(m[i, j])) })
    }

    /** A long gradient in two numbers held within the tolerance: its sum, and its entries weighted by their place from 1. */
    private fun digest(g: DoubleArray): JsonObject {
        var sum = 0.0
        var weighted = 0.0
        for (i in g.indices) {
            sum += g[i]
            weighted += g[i] * (i + 1)
        }
        return buildJsonObject { put("sum", near(sum)); put("weighted", near(weighted)) }
    }

    /** A covariance made of a diagonal and one outer product, `d[i] (on the diagonal) + u[i] u[j]`: positive definite. */
    private fun covariance(n: Int, mix: SplitMix, scale: Double): Pair<Matrix, JsonObject> {
        val d = DoubleArray(n) { scale * mix.between(0.5, 1.5) }
        val u = DoubleArray(n) { scale * mix.between(-1.0, 1.0) }
        val m = Matrix(n)
        for (i in 0 until n) for (j in 0 until n) m[i, j] = (if (i == j) d[i] else 0.0) + u[i] * u[j]
        return m to buildJsonObject { put("diagonal", bitsAll(d)); put("outer", bitsAll(u)) }
    }

    private fun SplitMix.unit(): Double = (next() ushr 11).toDouble() / (1L shl 53).toDouble()

    private fun SplitMix.between(low: Double, high: Double): Double = low + (high - low) * unit()

    // ---------------------------------------------------------------------------------------------------------
    // The model's inputs, written so the runner builds the same.
    // ---------------------------------------------------------------------------------------------------------

    private fun handJson(h: Hand): JsonObject = buildJsonObject {
        put("counts", ints(h.toCounts()))
        put("draw", h.draw)
    }

    private fun handOrNull(h: Hand?): JsonElement = h?.let(::handJson) ?: JsonNull

    private fun priorsJson(p: Priors): JsonObject = buildJsonObject {
        put("roleMeans", bitsAll(p.roleMeans.toDoubleArray()))
        put("roleSd", bits(p.roleSd)); put("cardSd", bits(p.cardSd)); put("deviationSd", bits(p.deviationSd))
        put("pairSd", bits(p.pairSd)); put("opponentSd", bits(p.opponentSd)); put("interceptSd", bits(p.interceptSd))
        put("planSd", bits(p.planSd)); put("cutSd", bits(p.cutSd)); put("judgeCardSd", bits(p.judgeCardSd))
        put("precisionLog", bits(p.precisionLog)); put("precisionLogSd", bits(p.precisionLogSd))
        put("comparePrecisionLog", bits(p.comparePrecisionLog)); put("comparePrecisionLogSd", bits(p.comparePrecisionLogSd))
        put("otherPrecisionDrop", bits(p.otherPrecisionDrop))
    }

    /** Priors written as plain numbers, so a prior built from them is exact: the defaults' three logs replaced. */
    private fun givenPriors(roleMeans: List<Double> = emptyList()): Priors = Priors(
        roleMeans = roleMeans, precisionLog = 0.40625, comparePrecisionLog = 0.1875, otherPrecisionDrop = 0.6875,
    )

    private class SpecIn(
        val cards: Int,
        val strata: List<Stratum>,
        val roles: IntArray? = null,
        val opponentCards: Int = 0,
        val pairs: List<Pair<Int, Int>> = emptyList(),
        val judges: Int = 1,
        val priors: Priors? = null,
        val copyDecay: Double = 0.5,
        val lapse: Double = 0.0,
        val plans: List<OldPlan> = emptyList(),
    ) {
        fun build(): ModelSpec = ModelSpec(
            cards, strata, roles ?: IntArray(cards), opponentCards, pairs.map { CardPair(it.first, it.second) }, judges,
            priors ?: Priors(), copyDecay, lapse, plans,
        )
    }

    private fun specJson(s: SpecIn): JsonObject = buildJsonObject {
        put("cards", s.cards)
        put("strata", strings(s.strata.map { it.name }))
        put("roles", s.roles?.let(::ints) ?: JsonNull)
        put("opponentCards", s.opponentCards)
        put("pairs", buildJsonArray { s.pairs.forEach { add(buildJsonArray { add(it.first); add(it.second) }) } })
        put("judges", s.judges)
        put("priors", s.priors?.let(::priorsJson) ?: JsonNull)
        put("copyDecay", bits(s.copyDecay))
        put("lapse", bits(s.lapse))
        put("plans", buildJsonArray {
            s.plans.forEach { p -> add(buildJsonObject { put("stratum", p.stratum.name); put("cards", ints(p.cards)); put("label", p.label) }) }
        })
    }

    private class DecksIn(val own: IntArray, val theirs: IntArray? = null, val sided: IntArray? = null, val theirsSided: IntArray? = null) {
        fun build(): Decks = if (theirs == null) Decks.alone(DeckList(own)) else
            Decks.matchup(DeckList(own), DeckList(theirs), sided?.let(::DeckList), theirsSided?.let(::DeckList))
    }

    private fun decksJson(d: DecksIn): JsonObject = buildJsonObject {
        put("own", ints(d.own))
        put("theirs", d.theirs?.let(::ints) ?: JsonNull)
        put("sided", d.sided?.let(::ints) ?: JsonNull)
        put("theirsSided", d.theirsSided?.let(::ints) ?: JsonNull)
    }

    private fun trialJson(t: Trial): JsonObject = when (t) {
        is Rated -> buildJsonObject {
            put("kind", "rated"); put("hand", handJson(t.hand)); put("opponent", handOrNull(t.opponent))
            put("stratum", t.stratum.name); put("answer", t.answer.name); put("judge", t.judge); put("plain", t.plain); put("plan", t.plan)
        }
        is Compared -> buildJsonObject {
            put("kind", "compared"); put("left", handJson(t.left)); put("right", handJson(t.right)); put("opponent", handOrNull(t.opponent))
            put("stratum", t.stratum.name); put("leftPreferred", t.leftPreferred); put("judge", t.judge); put("plan", t.plan)
        }
    }

    private fun matrixOf(n: Int, mix: SplitMix, spd: Boolean, scale: Double = 1.0): Matrix {
        if (!spd) return Matrix(n, DoubleArray(n * n) { mix.between(-1.0, 1.0) * scale })
        val b = DoubleArray(n * n) { mix.between(-1.0, 1.0) }
        val m = Matrix(n)
        for (i in 0 until n) for (j in 0 until n) {
            var s = 0.0
            for (k in 0 until n) s += b[i * n + k] * b[j * n + k]
            m[i, j] = scale * (s / n + if (i == j) 0.25 else 0.0)
        }
        return m
    }

    // ---------------------------------------------------------------------------------------------------------
    // shootout-math
    // ---------------------------------------------------------------------------------------------------------

    private fun math(): ParityLane = ParityLane(
        "shootout-math", "com.kaiharimoto.mastertool.core.shootout.math",
        logisticCases() + normalCase() + matrixCases() + choleskyCases(),
    )

    private fun logisticCases(): List<ParityCase> {
        val xs = mutableListOf(
            0.0, -0.0, 1e-300, -1e-300, 1e-17, -1e-17, 0.2, 0.4, 0.5, 0.6, 0.8, 1.0, -1.0, 0.75, 1.5, -2.5, 3.0, 10.0, -10.0,
            20.0, -20.0, 30.0, -30.0, 36.75, -36.75, 40.0, -40.0, 100.0, -100.0, 700.0, -700.0, 709.5, -709.5, 710.0, -710.0,
            740.0, -740.0, 745.0, -745.0, 800.0, -800.0, 0.999999, 1e-9, 1 - 1e-16, 2.0, -0.5,
            Double.MAX_VALUE, -Double.MAX_VALUE, Double.MIN_VALUE, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN,
        )
        val mix = SplitMix(0x5107L)
        repeat(30) { xs += mix.between(-12.0, 12.0) }
        return xs.mapIndexed { i, x ->
            ParityCase(
                "logistic/$i", buildJsonObject { put("op", "logistic"); put("x", bits(x)) },
                buildJsonObject {
                    put("of", near(Logistic.of(x))); put("slope", near(Logistic.slope(x)))
                    put("logOf", near(Logistic.logOf(x))); put("logit", near(Logistic.logit(x)))
                },
                note = "$x",
            )
        }
    }

    private fun normalCase(): List<ParityCase> = listOf(
        ParityCase("normal", buildJsonObject { put("op", "normal") }, buildJsonObject { put("z80", bits(Normal.Z80)); put("z95", bits(Normal.Z95)) }),
    )

    private fun matrixAnswer(n: Int, data: DoubleArray, sets: List<Triple<Int, Int, Double>>, adds: List<Triple<Int, Int, Double>>, v: DoubleArray, index: IntArray, value: DoubleArray): JsonObject =
        ParityJson.outcome {
            val m = Matrix(n, data.copyOf())
            sets.forEach { (i, j, x) -> m[i, j] = x }
            adds.forEach { (i, j, x) -> m.add(i, j, x) }
            buildJsonObject {
                put("entries", buildJsonArray { for (i in 0 until n) for (j in 0 until n) add(bits(m[i, j])) })
                put("data", bitsAll(m.data))
                put("times", bitsAll(m.times(v)))
                put("quadratic", bits(m.quadratic(v)))
                put("sparse", bits(m.sparseQuadratic(index, value)))
                put("maxDiagonal", bits(m.maxDiagonal()))
            }
        }

    private fun matrixCases(): List<ParityCase> = buildList {
        val mix = SplitMix(0x3A7L)
        fun case(name: String, n: Int, data: DoubleArray, sets: List<Triple<Int, Int, Double>> = emptyList(), adds: List<Triple<Int, Int, Double>> = emptyList(),
                 v: DoubleArray = DoubleArray(maxOf(n, 0)) { mix.between(-2.0, 2.0) }, index: IntArray = IntArray(0), value: DoubleArray = DoubleArray(0)) {
            add(ParityCase(
                "matrix/$name",
                buildJsonObject {
                    put("op", "matrix"); put("n", n); put("data", bitsAll(data))
                    put("sets", buildJsonArray { sets.forEach { (i, j, x) -> add(buildJsonArray { add(i); add(j); add(bits(x)) }) } })
                    put("adds", buildJsonArray { adds.forEach { (i, j, x) -> add(buildJsonArray { add(i); add(j); add(bits(x)) }) } })
                    put("v", bitsAll(v)); put("index", ints(index)); put("value", bitsAll(value))
                },
                matrixAnswer(n, data, sets, adds, v, index, value),
            ))
        }
        for (n in listOf(1, 2, 3, 5, 8)) {
            val data = DoubleArray(n * n) { mix.between(-3.0, 3.0) }
            val idx = IntArray(minOf(n, 3)) { (it * 2 + 1) % n }
            case("random-$n", n, data, index = idx, value = DoubleArray(idx.size) { mix.between(-1.0, 1.0) })
        }
        case("empty", 0, DoubleArray(0), v = DoubleArray(0))
        case("wrong-size", 2, DoubleArray(3) { 1.0 }, v = DoubleArray(2))
        case("too-many", 2, DoubleArray(5) { 1.0 }, v = DoubleArray(2))
        // A zero in v skips its row: with an infinity in that row, skipping it is all that keeps the sum finite.
        case("zero-skips-row", 3, doubleArrayOf(1.0, 2.0, 3.0, Double.POSITIVE_INFINITY, 5.0, 6.0, 7.0, 8.0, 9.0), v = doubleArrayOf(1.5, 0.0, -2.0),
            index = intArrayOf(0, 2), value = doubleArrayOf(0.5, -0.25))
        case("negative-zero-skips-row", 3, doubleArrayOf(1.0, 2.0, 3.0, Double.NaN, 5.0, 6.0, 7.0, 8.0, 9.0), v = doubleArrayOf(1.5, -0.0, -2.0))
        // The largest diagonal entry by size, a NaN winning, and -0.0 against 0.0.
        case("diagonal-negative", 3, doubleArrayOf(-7.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, -3.0))
        case("diagonal-nan", 2, doubleArrayOf(1.0, 0.0, 0.0, Double.NaN))
        case("diagonal-nan-first", 2, doubleArrayOf(Double.NaN, 0.0, 0.0, 5.0))
        case("diagonal-zeroes", 2, doubleArrayOf(-0.0, 1.0, 1.0, -0.0))
        // Sets and adds, in that order, one on top of another and on the same entry.
        case("sets-adds", 3, DoubleArray(9) { it.toDouble() },
            sets = listOf(Triple(0, 0, 4.5), Triple(1, 2, -1.25), Triple(2, 1, 0.1)),
            adds = listOf(Triple(0, 0, 0.1), Triple(0, 0, 0.2), Triple(2, 2, -8.0), Triple(1, 2, 1.25)),
            index = intArrayOf(2, 0, 2), value = doubleArrayOf(0.3, -0.7, 0.1))
        // The sum's order: values that round differently summed one way or the other.
        case("order", 4, doubleArrayOf(1e16, 1.0, -1e16, 1.0, 0.1, 0.2, 0.3, 1e-17, 3.0, -1e16, 1e16, 7.0, 0.5, 0.25, 0.125, 1e20),
            v = doubleArrayOf(1.0, 1.0, 1.0, 3.0), index = intArrayOf(0, 1, 2, 3), value = doubleArrayOf(1.0, 0.1, 1e-3, 1e5))
    }

    private fun factorJson(c: Cholesky, b: DoubleArray): JsonObject = buildJsonObject {
        put("n", c.n)
        put("jitter", bits(c.jitter))
        put("solve", bitsAll(c.solve(b)))
        put("inverse", bitsAll(c.inverse().data))
    }

    private fun choleskyCases(): List<ParityCase> = buildList {
        val mix = SplitMix(0xC401L)
        fun case(name: String, m: Matrix, jitter: Double = 0.0) {
            val b = DoubleArray(m.n) { mix.between(-2.0, 2.0) }
            add(ParityCase(
                "cholesky/$name",
                buildJsonObject { put("op", "cholesky"); put("n", m.n); put("data", bitsAll(m.data)); put("jitter", bits(jitter)); put("b", bitsAll(b)) },
                buildJsonObject {
                    put("of", Cholesky.of(m, jitter)?.let { factorJson(it, b) } ?: JsonNull)
                    put("robust", ParityJson.outcome { factorJson(Cholesky.robust(m), b) })
                },
            ))
        }
        for (n in listOf(1, 2, 3, 4, 6, 9)) case("spd-$n", matrixOf(n, mix, spd = true))
        case("spd-jittered", matrixOf(4, mix, spd = true), jitter = 0.5)
        case("spd-scaled", matrixOf(5, mix, spd = true, scale = 1e6))
        case("spd-small", matrixOf(3, mix, spd = true, scale = 1e-9))
        case("identity", Matrix(3, doubleArrayOf(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)))
        case("empty", Matrix(0))
        case("one-negative", Matrix(1, doubleArrayOf(-2.0)))
        case("one-zero", Matrix(1, doubleArrayOf(0.0)))
        case("zero", Matrix(3))
        case("negative-diagonal", Matrix(3, doubleArrayOf(2.0, 0.5, 0.0, 0.5, -1.0, 0.25, 0.0, 0.25, 3.0)))
        case("indefinite", Matrix(2, doubleArrayOf(1.0, 2.0, 2.0, 1.0)))
        case("singular", Matrix(3, doubleArrayOf(1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0)))
        case("nearly-singular", Matrix(2, doubleArrayOf(1.0, 1.0, 1.0, 1.0 + 1e-15)))
        case("tiny-diagonal", Matrix(2, doubleArrayOf(1e-14, 0.0, 0.0, -1e-14)))
        case("needs-much", Matrix(3, doubleArrayOf(-50.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)))
        // Only the lower triangle is read: the upper one is anything.
        case("lower-only", Matrix(3, doubleArrayOf(4.0, 99.0, -99.0, 1.0, 3.0, Double.NaN, 0.5, 0.25, 2.0)))
        case("nan-diagonal", Matrix(2, doubleArrayOf(1.0, 0.0, 0.0, Double.NaN)))
        case("nan-below", Matrix(2, doubleArrayOf(1.0, 0.0, Double.NaN, 1.0)))
        case("infinite-diagonal", Matrix(2, doubleArrayOf(Double.POSITIVE_INFINITY, 0.0, 0.0, 1.0)))
        // The jitter is measured against the largest diagonal entry, not the largest entry: off the diagonal a matrix
        // can need more than that gives (B36), or only the last of those tries.
        case("off-diagonal-dominant", Matrix(2, doubleArrayOf(1e-10, 1.0, 1.0, 1e-10)))
        case("off-diagonal-three", Matrix(3, doubleArrayOf(0.0, 0.0, 0.0, -2e9, 0.0, Double.NaN, 3.0, 7e12, 0.0)))
        case("off-diagonal-upper-anything", Matrix(2, doubleArrayOf(0.0, Double.NaN, 4.0, 0.0)))
        case("infinite-below", Matrix(2, doubleArrayOf(1.0, 0.0, Double.POSITIVE_INFINITY, 1.0)))
        case("last-try", Matrix(2, doubleArrayOf(1e-3, 5.0, 5.0, 1e-3)))
        case("negative-jitter", matrixOf(3, mix, spd = true), jitter = -0.1)
        case("nan-jitter", matrixOf(2, mix, spd = true), jitter = Double.NaN)
    }

    // ---------------------------------------------------------------------------------------------------------
    // shootout-hands
    // ---------------------------------------------------------------------------------------------------------

    private fun hands(): ParityLane = ParityLane(
        "shootout-hands", "com.kaiharimoto.mastertool.core.shootout.model",
        enumCases() + handCases() + deckCases() + poolCases() + decksCases() + pairCases() + priorsCases() + specCases() + priorCases() + valueCases(),
    )

    private fun enumCases(): List<ParityCase> = listOf(
        ParityCase("strata", buildJsonObject { put("op", "strata") }, buildJsonArray {
            Stratum.entries.forEach { s ->
                add(buildJsonObject {
                    put("name", s.name); put("ordinal", s.ordinal); put("goingFirst", s.goingFirst); put("sided", s.sided); put("alone", s.alone)
                    put("handSize", s.handSize); put("opponentHandSize", s.opponentHandSize)
                })
            }
        }),
        ParityCase("answers", buildJsonObject { put("op", "answers") }, buildJsonArray {
            Answer.entries.forEach { a -> add(buildJsonObject { put("name", a.name); put("ordinal", a.ordinal); put("score", bits(a.score)) }) }
        }),
        ParityCase("hand-constants", buildJsonObject { put("op", "hand-constants") }, buildJsonObject { put("none", Hand.NONE); put("opening", Hand.OPENING) }),
    )

    private fun handAnswer(h: Hand): JsonObject = buildJsonObject {
        val u = h.universe
        put("universe", u); put("size", h.size); put("cards", ints(h.cards)); put("draw", h.draw)
        put("get", ints(IntArray(u) { h[it] })); put("has", buildJsonArray { for (c in 0 until u) add(h.has(c)) })
        put("opened", ints(IntArray(u) { h.opened(it) })); put("toCounts", ints(h.toCounts()))
        put("hashCode", h.hashCode()); put("text", h.toString())
        put("swap", buildJsonArray {
            for (out in 0 until u) for (into in 0 until u) add(ParityJson.outcome { handJson(h.swap(out, into)) })
        })
        put("swapDraw", buildJsonArray { for (into in 0 until u) add(ParityJson.outcome { handJson(h.swapDraw(into)) }) })
        put("withDraw", buildJsonArray {
            for (card in listOf(Hand.NONE, -2) + (0..u)) add(ParityJson.outcome { val w = h.withDraw(card); buildJsonObject { put("hand", handJson(w)); put("equal", w == h); put("sameHash", w.hashCode() == h.hashCode()) } })
        })
    }

    private fun handCases(): List<ParityCase> = buildList {
        fun case(name: String, counts: IntArray, draw: Int) = add(ParityCase(
            "hand/$name",
            buildJsonObject { put("op", "hand"); put("counts", ints(counts)); put("draw", draw) },
            ParityJson.outcome { handAnswer(Hand(counts, draw)) },
        ))
        case("five", intArrayOf(1, 0, 2, 1, 1), Hand.NONE)
        case("six-drawn", intArrayOf(1, 0, 2, 1, 1, 1), 2)
        case("six-drawn-single", intArrayOf(2, 1, 0, 2, 1), 4)
        case("six-undrawn", intArrayOf(3, 0, 2, 1), Hand.NONE)
        case("only-drawn", intArrayOf(0, 1, 0, 4), 1)
        case("empty", intArrayOf(0, 0, 0), Hand.NONE)
        case("no-cards", IntArray(0), Hand.NONE)
        case("large", intArrayOf(7, 0, 0, 12, 1, 0, 3), 6)
        case("negative", intArrayOf(1, -1, 2), Hand.NONE)
        case("draw-not-held", intArrayOf(1, 0, 2), 1)
        case("draw-past-end", intArrayOf(1, 0, 2), 3)
        case("draw-negative", intArrayOf(1, 0, 2), -2)
        add(ParityCase("hand-of/three", buildJsonObject { put("op", "hand-of"); put("universe", 4); put("cards", ints(intArrayOf(2, 0, 2))) },
            ParityJson.outcome { handJson(Hand.of(4, 2, 0, 2)) }))
        add(ParityCase("hand-of/none", buildJsonObject { put("op", "hand-of"); put("universe", 2); put("cards", ints(IntArray(0))) },
            ParityJson.outcome { handJson(Hand.of(2)) }))
        add(ParityCase("hand-of/past-end", buildJsonObject { put("op", "hand-of"); put("universe", 2); put("cards", ints(intArrayOf(0, 2))) },
            ParityJson.outcome { handJson(Hand.of(2, 0, 2)) }))
    }

    private fun deckCases(): List<ParityCase> = buildList {
        fun case(name: String, copies: IntArray, hands: List<IntArray>, pairs: List<Pair<Int, Int>>) {
            val deck = DeckList(copies)
            add(ParityCase(
                "deck/$name",
                buildJsonObject {
                    put("op", "deck"); put("copies", ints(copies))
                    put("hands", buildJsonArray { hands.forEach { add(ints(it)) } })
                    put("pairs", buildJsonArray { pairs.forEach { add(buildJsonArray { add(it.first); add(it.second) }) } })
                },
                buildJsonObject {
                    put("universe", deck.universe); put("size", deck.size)
                    put("get", ints(IntArray(deck.universe) { deck[it] }))
                    put("drawnShare", bitsAll(deck.drawnShare()))
                    put("drawShare", buildJsonArray { for (n in -1..9) add(bitsAll(deck.drawShare(n))) })
                    put("bothShare", buildJsonArray { pairs.forEach { (a, b) -> add(buildJsonArray { for (n in 0..7) add(bits(deck.bothShare(a, b, n))) }) } })
                    put("rest", buildJsonArray { hands.forEach { add(ints(deck.rest(Hand(it)))) } })
                },
            ))
        }
        case("forty", intArrayOf(3, 3, 3, 2, 2, 1, 1, 3, 3, 3, 2, 1, 3, 3, 3, 3), listOf(intArrayOf(1, 0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0), IntArray(16)),
            listOf(0 to 1, 3 to 5, 5 to 11, 0 to 15))
        case("twenty", intArrayOf(3, 3, 3, 2, 2, 1, 3, 3), listOf(intArrayOf(4, 0, 0, 0, 0, 2, 0, 0), intArrayOf(1, 1, 1, 1, 1, 1, 0, 0)), listOf(0 to 7, 4 to 5))
        case("small", intArrayOf(2, 1, 0, 3), listOf(intArrayOf(2, 1, 0, 3)), listOf(0 to 1, 1 to 2))
        case("one-card", intArrayOf(5), listOf(intArrayOf(3)), emptyList())
        case("empty", intArrayOf(0, 0), listOf(intArrayOf(1, 0)), listOf(0 to 1))
        case("no-cards", IntArray(0), emptyList(), emptyList())
    }

    private fun poolJson(p: Pool): JsonObject = buildJsonObject {
        put("stratum", p.stratum.name); put("size", p.size)
        put("hands", buildJsonArray { p.hands.forEach { add(handJson(it)) } })
        put("opponents", buildJsonArray { p.opponents.forEach { add(handOrNull(it)) } })
    }

    private val ALONE_DECK = intArrayOf(3, 3, 3, 2, 2, 1, 3, 3)
    private val THEIR_DECK = intArrayOf(3, 3, 3, 3, 3)

    private fun poolCases(): List<ParityCase> = buildList {
        fun case(name: String, decks: DecksIn, stratum: Stratum, size: Int, seed: Long) = add(ParityCase(
            "pool/$name",
            buildJsonObject { put("op", "pool"); put("decks", decksJson(decks)); put("stratum", stratum.name); put("size", size); put("seed", seed) },
            ParityJson.outcome { poolJson(Pool.deal(decks.build(), stratum, size, seed)) },
        ))
        val alone = DecksIn(ALONE_DECK)
        val matchup = DecksIn(ALONE_DECK, THEIR_DECK, intArrayOf(3, 3, 2, 3, 1, 1, 3, 3), intArrayOf(2, 3, 3, 3, 3, 1))
        for ((i, seed) in listOf(1L, 2L, 0L, -1L, 31L, Long.MAX_VALUE, Long.MIN_VALUE, 0x123456789L).withIndex()) {
            case("alone-first-$i", alone, Stratum.ALONE_FIRST, 12, seed)
            case("alone-second-$i", alone, Stratum.ALONE_SECOND, 12, seed)
        }
        for (s in listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND)) case("matchup-${s.name.lowercase()}", matchup, s, 10, 7L)
        case("none", alone, Stratum.ALONE_FIRST, 0, 5L)
        case("no-deck", alone, Stratum.G1_FIRST, 3, 5L)
        case("whole-deck", DecksIn(intArrayOf(2, 1, 2, 1)), Stratum.ALONE_SECOND, 4, 9L)
        case("deck-too-small", DecksIn(intArrayOf(2, 1, 1)), Stratum.ALONE_FIRST, 2, 9L)
        case("their-deck-too-small", DecksIn(ALONE_DECK, intArrayOf(1, 2, 1)), Stratum.G1_FIRST, 2, 9L)
        case("large-forty", DecksIn(intArrayOf(3, 3, 3, 2, 2, 1, 1, 3, 3, 3, 2, 1, 3, 3, 3, 3)), Stratum.ALONE_SECOND, 40, 1L * 31 + 1)
    }

    private fun decksCases(): List<ParityCase> = buildList {
        fun case(name: String, d: DecksIn) {
            val decks = d.build()
            add(ParityCase(
                "decks/$name",
                buildJsonObject { put("op", "decks"); put("decks", decksJson(d)) },
                buildJsonArray {
                    Stratum.entries.forEach { s ->
                        add(buildJsonObject {
                            put("own", ParityJson.outcome { val deck = decks.own(s); ints(IntArray(deck.universe) { deck[it] }) })
                            put("theirs", decks.theirs(s)?.let { deck -> ints(IntArray(deck.universe) { deck[it] }) } ?: JsonNull)
                        })
                    }
                },
            ))
        }
        case("alone", DecksIn(ALONE_DECK))
        case("matchup", DecksIn(ALONE_DECK, THEIR_DECK))
        case("matchup-sided", DecksIn(ALONE_DECK, THEIR_DECK, intArrayOf(1, 2, 3), intArrayOf(3, 2)))
        case("matchup-only-own-sided", DecksIn(ALONE_DECK, THEIR_DECK, intArrayOf(1, 2, 3), null))
        case("matchup-only-their-sided", DecksIn(ALONE_DECK, THEIR_DECK, null, intArrayOf(3, 2)))
    }

    private fun pairCases(): List<ParityCase> = listOf(0 to 1, 1 to 0, 2 to 2, -1 to 3, 5 to 9).map { (a, b) ->
        ParityCase("pair/$a-$b", buildJsonObject { put("op", "pair"); put("a", a); put("b", b) },
            ParityJson.outcome { val p = CardPair(a, b); buildJsonArray { add(p.a); add(p.b) } })
    }

    private fun priorsAnswer(p: Priors, exact: Boolean): JsonObject = buildJsonObject {
        put("given", priorsJson(p).let { all -> if (exact) all else JsonObject(all + mapOf(
            "precisionLog" to near(p.precisionLog), "comparePrecisionLog" to near(p.comparePrecisionLog), "otherPrecisionDrop" to near(p.otherPrecisionDrop))) })
        put("precisionMean", buildJsonArray { for (j in -1..3) add(valued(p.precisionMean(j), exact)) })
        put("comparePrecisionMean", buildJsonArray { for (j in -1..3) add(valued(p.comparePrecisionMean(j), exact)) })
    }

    private fun priorsCases(): List<ParityCase> = listOf(
        ParityCase("priors/default", buildJsonObject { put("op", "priors"); put("priors", JsonNull) }, priorsAnswer(Priors(), exact = false)),
        ParityCase("priors/given", buildJsonObject { put("op", "priors"); put("priors", priorsJson(givenPriors(listOf(0.5, -0.25)))) }, priorsAnswer(givenPriors(listOf(0.5, -0.25)), exact = true)),
    )

    private fun layoutJson(l: Layout, spec: ModelSpec): JsonObject = buildJsonObject {
        put("size", l.size); put("deviationsPerCard", l.deviationsPerCard); put("drawnPerCard", l.drawnPerCard); put("roles", l.roles)
        put("cardBase", l.cardBase); put("deviationBase", l.deviationBase); put("drawnBase", l.drawnBase); put("drawnRoleBase", l.drawnRoleBase)
        put("pairBase", l.pairBase); put("opponentMean", l.opponentMean); put("opponentBase", l.opponentBase); put("interceptBase", l.interceptBase)
        put("judgeBase", l.judgeBase)
        put("role", ints(IntArray(spec.roleCount) { l.role(it) }))
        put("card", ints(IntArray(spec.cards) { l.card(it) }))
        put("deviation", buildJsonArray { for (c in 0 until spec.cards) add(ints(IntArray(spec.strata.size) { l.deviation(c, it) })) })
        put("drawn", ints(IntArray(spec.cards) { l.drawn(it) }))
        put("drawnRole", ints(IntArray(spec.roleCount) { l.drawnRole(it) }))
        put("pair", ints(IntArray(spec.pairs.size) { l.pair(it) }))
        put("opponent", ints(IntArray(maxOf(spec.opponentCards, 0)) { l.opponent(it) }))
        put("intercept", ints(IntArray(spec.strata.size) { l.intercept(it) }))
        put("precision", ints(IntArray(spec.judges) { l.precision(it) }))
        put("comparePrecision", ints(IntArray(spec.judges) { l.comparePrecision(it) }))
        put("cut", buildJsonArray { for (j in 0 until spec.judges) add(ints(IntArray(4) { l.cut(j, it) })) })
        put("judgeCard", buildJsonArray { for (j in 0 until spec.judges) add(ints(IntArray(spec.cards) { l.judgeCard(j, it) })) })
        put("planIntercept", ints(IntArray(spec.plans.size) { l.planIntercept(it) }))
        put("planCard", buildJsonArray { for (p in spec.plans.indices) add(ints(IntArray(spec.cards + 1) { l.planCard(p, it - 1) })) })
    }

    private fun specCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, nearCopies: Boolean = false) = add(ParityCase(
            "spec/$name",
            buildJsonObject { put("op", "spec"); put("spec", specJson(s)); put("nearCopies", nearCopies) },
            ParityJson.outcome {
                val spec = s.build()
                buildJsonObject {
                    put("roleCount", spec.roleCount)
                    put("copies", valued(DoubleArray(8) { spec.copies(it - 1) }, exact = !nearCopies))
                    put("stratumIndex", ints(Stratum.entries.map { spec.stratumIndex(it) }))
                    put("layout", layoutJson(spec.layout, spec))
                    put("cuts", buildJsonArray {
                        val theta = DoubleArray(spec.layout.size) { 0.125 * (it % 7) - 0.25 }
                        for (j in 0 until spec.judges) add(nearAll(spec.layout.cuts(theta, j)))
                    })
                }
            },
        ))
        val alone = listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND)
        val g1 = listOf(Stratum.G1_FIRST, Stratum.G1_SECOND)
        val all = listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND)
        case("alone", SpecIn(8, alone, intArrayOf(0, 0, 1, 1, 2, 2, 0, 1), pairs = listOf(0 to 1, 3 to 6), copyDecay = 1.0))
        case("alone-first-only", SpecIn(4, listOf(Stratum.ALONE_FIRST), copyDecay = 0.0))
        case("alone-second-only", SpecIn(4, listOf(Stratum.ALONE_SECOND), intArrayOf(1, 0, 1, 0), copyDecay = 1.0))
        case("matchup", SpecIn(5, all, opponentCards = 4, judges = 3, pairs = listOf(1 to 4), copyDecay = 0.0,
            plans = listOf(OldPlan(Stratum.SIDED_FIRST, intArrayOf(3, 1), "a"), OldPlan(Stratum.G1_SECOND, intArrayOf(0, 4, 0), "twice"))))
        case("g1-two-judges", SpecIn(6, g1, IntArray(6) { it % 3 }, opponentCards = 2, judges = 2, copyDecay = 1.0))
        // Kotlin requires nothing of the opponent's count: a negative one moves the starting points down.
        case("opponent-negative", SpecIn(6, g1, IntArray(6) { it % 3 }, opponentCards = -2, judges = 2, copyDecay = 1.0))
        case("decay-half", SpecIn(3, alone), nearCopies = true)
        case("decay-sixth", SpecIn(3, alone, copyDecay = 0.6), nearCopies = true)
        case("decay-quarter", SpecIn(3, alone, copyDecay = 0.25), nearCopies = true)
        // What Kotlin refuses.
        case("no-cards", SpecIn(0, alone))
        case("negative-cards", SpecIn(-1, alone))
        case("roles-short", SpecIn(3, alone, intArrayOf(0, 1)))
        case("no-strata", SpecIn(3, emptyList()))
        case("strata-twice", SpecIn(3, listOf(Stratum.ALONE_FIRST, Stratum.ALONE_FIRST)))
        case("strata-mixed", SpecIn(3, listOf(Stratum.ALONE_FIRST, Stratum.G1_FIRST)))
        case("pair-past-cards", SpecIn(3, alone, pairs = listOf(0 to 3)))
        case("pair-twice", SpecIn(3, alone, pairs = listOf(0 to 1, 0 to 1)))
        case("pair-backwards", SpecIn(3, alone, pairs = listOf(2 to 1)))
        case("no-judges", SpecIn(3, alone, judges = 0))
        case("decay-above-one", SpecIn(3, alone, copyDecay = 1.5))
        case("decay-nan", SpecIn(3, alone, copyDecay = Double.NaN))
        case("lapse-above-half", SpecIn(3, alone, lapse = 0.6))
        case("lapse-half", SpecIn(3, alone, lapse = 0.5, copyDecay = 1.0))
        case("plan-other-stratum", SpecIn(3, alone, plans = listOf(OldPlan(Stratum.G1_FIRST, intArrayOf(0)))))
        case("plan-past-cards", SpecIn(3, alone, plans = listOf(OldPlan(Stratum.ALONE_FIRST, intArrayOf(3)))))
    }

    private fun priorCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, exact: Boolean) {
            val spec = s.build()
            val prior = Prior(spec)
            val mix = SplitMix(name.length.toLong() * 977)
            val theta = DoubleArray(spec.layout.size) { mix.between(-1.5, 1.5) }
            val gradient = DoubleArray(spec.layout.size) { mix.between(-0.5, 0.5) }
            val start = gradient.copyOf()
            prior.addGradient(theta, gradient)
            add(ParityCase(
                "prior/$name",
                buildJsonObject { put("op", "prior"); put("spec", specJson(s)); put("theta", bitsAll(theta)); put("gradient", bitsAll(start)); put("exact", exact) },
                buildJsonObject {
                    put("precision", entries(prior.precision))
                    put("shift", valued(prior.shift, exact)); put("start", valued(prior.start, exact))
                    put("logDensity", valued(prior.logDensity(theta), exact)); put("gradient", valued(gradient, exact))
                },
            ))
        }
        val alone = listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND)
        case("alone", SpecIn(6, alone, intArrayOf(0, 1, 2, 0, 1, 2), pairs = listOf(0 to 1), priors = givenPriors(listOf(0.5, -0.75, 1.25))), exact = true)
        case("first-only", SpecIn(4, listOf(Stratum.ALONE_FIRST), priors = givenPriors()), exact = true)
        case("matchup", SpecIn(5, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_SECOND), intArrayOf(0, 0, 1, 1, 0), opponentCards = 3, judges = 3,
            pairs = listOf(0 to 2, 3 to 4), priors = givenPriors(listOf(0.25)),
            plans = listOf(OldPlan(Stratum.SIDED_SECOND, intArrayOf(2, 4)), OldPlan(Stratum.G1_FIRST, intArrayOf(1, 1)))), exact = true)
        case("default-priors", SpecIn(4, listOf(Stratum.ALONE_SECOND), intArrayOf(0, 1, 0, 1), judges = 2), exact = false)
    }

    private fun sparseJson(x: Sparse, exact: Boolean): JsonObject = buildJsonObject { put("index", ints(x.index)); put("value", valued(x.value, exact)) }

    private fun valueCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, decks: DecksIn, seed: Long, judges: List<Int>, plans: List<Int>, exact: Boolean) {
            val spec = s.build()
            val value = HandValue(spec)
            val mix = SplitMix(seed)
            val theta = DoubleArray(spec.layout.size) { mix.between(-1.0, 1.0) }
            val built = decks.build()
            val inputs = mutableListOf<JsonElement>()
            val items = buildJsonArray {
                spec.strata.forEachIndexed { si, stratum ->
                    val pool = Pool.deal(built, stratum, 4, seed + si)
                    for (i in 0 until pool.size) {
                        val hand = pool.hands[i]
                        val opp = pool.opponents[i]
                        val other = hand.swap(hand.cards.first(), (hand.cards.first() + 1 + i) % spec.cards)
                        val undrawn = if (hand.draw != Hand.NONE && i % 2 == 0) hand.withDraw(Hand.NONE) else hand
                        val base = value.of(theta, si, undrawn, opp)
                        val scale = mix.between(-2.0, 2.0)
                        val target = DoubleArray(spec.layout.size) { mix.between(-0.5, 0.5) }
                        val swapTarget = target.copyOf()
                        val fromTarget = target.copyOf()
                        value.addFeatures(target, scale, si, undrawn, opp)
                        value.addSwapFeatures(swapTarget, scale, si, undrawn, other)
                        val judge = judges[i % judges.size]
                        val plan = plans[i % plans.size]
                        val features = value.features(si, undrawn, opp, judge, plan)
                        val otherFeatures = value.features(si, other, opp, judge, plan)
                        inputs += buildJsonObject {
                            put("stratum", si); put("hand", handJson(undrawn)); put("opponent", handOrNull(opp)); put("other", handJson(other))
                            put("scale", bits(scale)); put("target", bitsAll(fromTarget)); put("judge", judge); put("plan", plan)
                        }
                        add(buildJsonObject {
                            put("of", valued(base, exact))
                            put("addFeatures", changes(fromTarget, target, exact))
                            put("swapped", valued(value.swapped(theta, si, undrawn, base, other), exact))
                            put("swappedSame", valued(value.swapped(theta, si, undrawn, base, undrawn.withDraw(undrawn.draw)), exact))
                            put("addSwapFeatures", changes(fromTarget, swapTarget, exact))
                            put("features", sparseJson(features, exact))
                            put("dot", valued(features.dot(theta), exact))
                            put("minus", sparseJson(features.minus(otherFeatures), exact))
                            put("minusSelf", sparseJson(features.minus(features), exact))
                        })
                    }
                }
            }
            // One case a hand, so a changed answer is looked for in a small one.
            inputs.forEachIndexed { k, item ->
                add(ParityCase(
                    "value/$name/$k",
                    buildJsonObject { put("op", "value"); put("spec", specJson(s)); put("theta", bitsAll(theta)); put("exact", exact); put("item", item) },
                    items[k],
                ))
            }
        }
        val alone = listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND)
        val decks = DecksIn(ALONE_DECK)
        val matchup = DecksIn(ALONE_DECK, THEIR_DECK, intArrayOf(3, 3, 2, 3, 1, 1, 3, 3), intArrayOf(2, 3, 3, 3, 3))
        case("alone-linear", SpecIn(8, alone, intArrayOf(0, 0, 1, 1, 2, 2, 0, 1), pairs = listOf(0 to 1, 2 to 6, 5 to 7), copyDecay = 1.0), decks, 11L, listOf(0), listOf(-1), exact = true)
        case("alone-flat", SpecIn(8, alone, pairs = listOf(1 to 2), copyDecay = 0.0, judges = 2), decks, 12L, listOf(0, 1), listOf(-1), exact = true)
        case("second-only", SpecIn(8, listOf(Stratum.ALONE_SECOND), IntArray(8) { it % 2 }, pairs = listOf(0 to 7), copyDecay = 1.0, judges = 3,
            plans = listOf(OldPlan(Stratum.ALONE_SECOND, intArrayOf(0, 3, 6)))), decks, 13L, listOf(2, 0, 1), listOf(0, -1), exact = true)
        case("matchup", SpecIn(8, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND), IntArray(8) { it % 3 }, opponentCards = 5,
            pairs = listOf(3 to 4), copyDecay = 1.0, judges = 2, plans = listOf(OldPlan(Stratum.SIDED_FIRST, intArrayOf(5)), OldPlan(Stratum.G1_SECOND, intArrayOf(1, 2)))),
            matchup, 14L, listOf(0, 1), listOf(-1, 1, 0), exact = true)
        case("decay-half", SpecIn(8, alone, IntArray(8) { it % 2 }, opponentCards = 0, pairs = listOf(0 to 1)), decks, 15L, listOf(0), listOf(-1), exact = false)
        case("matchup-decay-half", SpecIn(8, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND), IntArray(8) { it % 3 }, opponentCards = 5, judges = 2), matchup, 16L, listOf(1, 0), listOf(-1), exact = false)
    }

    // ---------------------------------------------------------------------------------------------------------
    // shootout-fit
    // ---------------------------------------------------------------------------------------------------------

    private fun fit(): ParityLane = ParityLane(
        "shootout-fit", "com.kaiharimoto.mastertool.core.shootout.model.Fitter",
        ordinalCases() + comparedCases() + lapseCases() + chanceCases() + posteriorCases() + fitCases(),
    )

    private fun ordinalCases(): List<ParityCase> = buildList {
        val inf = Double.POSITIVE_INFINITY
        val mix = SplitMix(0x0D1L)
        val grid = mutableListOf(
            doubleArrayOf(0.0, -inf, -1.386, 0.405), doubleArrayOf(0.0, 1.386, inf, 0.405), doubleArrayOf(0.3, -0.405, 0.405, 0.0),
            doubleArrayOf(-2.0, -1.386, -0.405, 1.2), doubleArrayOf(5.0, -0.405, 0.405, 2.0), doubleArrayOf(-5.0, -0.405, 0.405, 2.0),
            doubleArrayOf(40.0, -0.405, 0.405, 1.0), doubleArrayOf(-40.0, -0.405, 0.405, 1.0), doubleArrayOf(0.0, 0.405, -0.405, 0.0),
            doubleArrayOf(0.0, 0.5, 0.5, 0.0), doubleArrayOf(0.0, -inf, inf, 0.0), doubleArrayOf(800.0, -inf, -1.0, 0.0),
            doubleArrayOf(-800.0, 1.0, inf, 0.0), doubleArrayOf(1.0, 0.9, 1.1, -3.0), doubleArrayOf(0.25, -inf, 0.3, -0.5),
            doubleArrayOf(0.25, 0.2, inf, 3.0), doubleArrayOf(200.0, -0.405, 0.405, 2.5), doubleArrayOf(Double.NaN, -0.405, 0.405, 0.0),
        )
        repeat(25) {
            val lo = mix.between(-3.0, 2.0)
            grid += doubleArrayOf(mix.between(-4.0, 4.0), lo, lo + mix.between(0.05, 2.0), mix.between(-1.0, 1.5))
        }
        grid.forEachIndexed { i, (eta, lower, upper, lp) ->
            // The floor on a band's probability is a line its value is judged against.
            val hasUpper = upper != inf
            val hasLower = lower != -inf
            if (hasUpper && hasLower && upper > lower && !eta.isNaN()) {
                val lam = kotlin.math.exp(lp)
                val a = lam * (upper - eta)
                val b = lam * (lower - eta)
                if (b >= 0) clearDifference(Logistic.of(-b), Logistic.of(-a), 1e-300, "ordinal/$i's band")
                else clearDifference(Logistic.of(a), Logistic.of(b), 1e-300, "ordinal/$i's band")
            }
            val d = DoubleArray(4) { 9.0 }
            val h = DoubleArray(16) { 9.0 }
            val ll = Likelihood.ordinal(eta, lower, upper, lp, d, h)
            add(ParityCase(
                "ordinal/$i",
                buildJsonObject {
                    put("op", "ordinal"); put("eta", bits(eta)); put("lower", bits(lower)); put("upper", bits(upper)); put("logPrecision", bits(lp)); put("fill", bits(9.0))
                },
                buildJsonObject { put("logL", near(ll)); put("d", nearAll(d)); put("h", nearAll(h)) },
            ))
        }
    }

    private fun comparedCases(): List<ParityCase> = buildList {
        val mix = SplitMix(0xC0L)
        val grid = mutableListOf(0.0 to 0.0, 1.0 to 0.0, -1.0 to 0.5, 40.0 to 1.0, -40.0 to 1.0, 800.0 to 0.0, -800.0 to 0.0, 0.3 to -2.0)
        repeat(12) { grid += mix.between(-5.0, 5.0) to mix.between(-1.0, 1.0) }
        grid.forEachIndexed { i, (difference, lp) ->
            for (left in listOf(true, false)) {
                val d = DoubleArray(4) { 7.0 }
                val h = DoubleArray(16) { 7.0 }
                val ll = Likelihood.compared(difference, left, lp, d, h)
                add(ParityCase(
                    "compared/$i-$left",
                    buildJsonObject { put("op", "compared"); put("difference", bits(difference)); put("leftPreferred", left); put("logPrecision", bits(lp)); put("fill", bits(7.0)) },
                    buildJsonObject { put("logL", near(ll)); put("d", nearAll(d)); put("h", nearAll(h)) },
                ))
            }
        }
    }

    private fun lapseCases(): List<ParityCase> = buildList {
        val mix = SplitMix(0x1A75EL)
        val grid = listOf(
            Triple(-1.2, 0.2, 0.05), Triple(-0.3, 0.5, 0.1), Triple(-1.2, 0.2, 0.0), Triple(Double.NEGATIVE_INFINITY, 0.2, 0.1),
            Triple(-50.0, 0.2, 0.5), Triple(0.0, 0.5, 0.25), Triple(-700.0, 0.2, 0.01),
        )
        grid.forEachIndexed { i, (logL, chance, lapse) ->
            for (m in listOf(2, 4)) {
                val d = DoubleArray(4) { mix.between(-2.0, 2.0) }
                val h = DoubleArray(16) { mix.between(-2.0, 2.0) }
                val din = d.copyOf()
                val hin = h.copyOf()
                val out = Likelihood.withLapse(logL, chance, lapse, d, h, m)
                add(ParityCase(
                    "lapse/$i-$m",
                    buildJsonObject {
                        put("op", "lapse"); put("logL", bits(logL)); put("chance", bits(chance)); put("lapse", bits(lapse)); put("m", m)
                        put("d", bitsAll(din)); put("h", bitsAll(hin))
                    },
                    buildJsonObject { put("logL", near(out)); put("d", nearAll(d)); put("h", nearAll(h)) },
                ))
            }
        }
    }

    private fun chanceCases(): List<ParityCase> = buildList {
        val nominal = ModelSpec.NOMINAL_CUTS
        add(ParityCase("nominal-cuts", buildJsonObject { put("op", "nominal-cuts") }, nearAll(nominal)))
        val mix = SplitMix(0xCA5EL)
        val cutsList = listOf(nominal, doubleArrayOf(-1.0, -0.2, 0.3, 1.1), doubleArrayOf(-0.5, 0.5, 0.2, 0.9), doubleArrayOf(0.0, 0.0, 0.0, 0.0))
        val etas = listOf(0.0, 0.7, -1.3, 2.5, -2.5, Double.NaN) + List(5) { mix.between(-3.0, 3.0) }
        cutsList.forEachIndexed { ci, cuts ->
            etas.forEachIndexed { ei, eta ->
                for (lp in listOf(0.0, 0.405, -0.8)) {
                    // The answers' bands below 1e-12 are left out of the information, and one below the last cut-off is
                    // none: each band clear of both lines.
                    val lam = kotlin.math.exp(lp)
                    var prev = 0.0
                    var below = 0.0
                    for (k in 0..4) {
                        if (eta.isNaN()) break
                        val f = if (k < 4) Logistic.of(lam * (cuts[k] - eta)) else 1.0
                        clearDifference(f, prev, 1e-12, "chances/$ci-$ei")
                        clearDifference(f, below, 0.0, "chances/$ci-$ei")
                        prev = f
                        below = maxOf(below, f)
                    }
                    add(ParityCase(
                        "chances/$ci-$ei-$lp",
                        buildJsonObject { put("op", "chances"); put("eta", bits(eta)); put("cuts", bitsAll(cuts)); put("logPrecision", bits(lp)) },
                        buildJsonObject {
                            put("chances", nearAll(Likelihood.answerChances(eta, cuts, lp)))
                            put("ordinalInformation", near(Likelihood.ordinalInformation(eta, cuts, lp)))
                            put("compareInformation", near(Likelihood.compareInformation(eta, lp)))
                        },
                    ))
                }
            }
        }
    }

    /** Trials over [decks] for [spec]: hands from the app's own pool, answers from a made-up truth and [mix]. */
    private fun trialsOf(spec: ModelSpec, decks: Decks, n: Int, seed: Long, compared: Int = 0, judges: Int = 1, plans: List<Int> = listOf(-1), only: Answer? = null): List<Trial> {
        val mix = SplitMix(seed)
        val worth = DoubleArray(spec.cards) { mix.between(-1.0, 1.0) }
        val out = ArrayList<Trial>()
        var at = 0
        while (out.size < n) {
            val stratum = spec.strata[at % spec.strata.size]
            val pool = Pool.deal(decks, stratum, 2, seed * 101 + at)
            val hand = pool.hands[0]
            val opp = pool.opponents[0]
            val judge = at % judges
            val plan = plans[at % plans.size].takeIf { p -> p < 0 || spec.plans[p].stratum == stratum } ?: -1
            if (at % (compared + 1) == 1 && compared > 0) {
                val other = pool.hands[1]
                val l = hand.cards.sumOf { worth[it] * hand[it] }
                val r = other.cards.sumOf { worth[it] * other[it] }
                out += Compared(hand, other, opp, stratum, l + mix.between(-1.0, 1.0) > r, judge, plan)
            } else {
                val v = hand.cards.sumOf { worth[it] * hand[it] } + mix.between(-1.5, 1.5)
                val answer = only ?: Answer.entries[((v + 2.5) * 1.0).toInt().coerceIn(0, 4)]
                out += Rated(hand, opp, stratum, answer, judge, at % 5 == 0, plan)
            }
            at++
        }
        return out
    }

    private fun posteriorCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, decks: DecksIn, trials: (ModelSpec, Decks) -> List<Trial>, seed: Long) {
            val spec = s.build()
            val built = decks.build()
            val ts = trials(spec, built)
            val mix = SplitMix(seed)
            val prior = Prior(spec).start
            val theta = DoubleArray(prior.size) { prior[it] + mix.between(-0.4, 0.4) }
            val (cov, covJson) = covariance(spec.layout.size, mix, 0.05)
            val answer = ParityJson.outcome {
                val posterior = Posterior(spec, ts)
                val start = posterior.start
                val eval = posterior.evaluate(theta)
                val precisions = (0 until spec.judges).flatMap { listOf(spec.layout.precision(it), spec.layout.comparePrecision(it)) }
                buildJsonObject {
                    put("trialsRead", buildJsonArray { ts.forEach { t -> add(buildJsonArray { add(t.stratum.name); add(t.judge); add(t.plan); add(t.opponent != null) }) } })
                    put("start", nearAll(start))
                    put("logDensity", near(posterior.logDensity(theta)))
                    put("logDensityAtStart", near(posterior.logDensity(start)))
                    put("eval", buildJsonObject {
                        put("logDensity", near(eval.logDensity)); put("gradient", nearAll(eval.gradient)); put("negHessian", nearAll(eval.negHessian.data))
                    })
                    put("count", ints(precisions.map { posterior.count(it) }))
                    put("expected", buildJsonArray {
                        for (i in precisions) {
                            val e = posterior.expectedLogLikelihood(theta, cov, i)
                            add(nearAll(doubleArrayOf(-1.0, 0.0, 0.4, 1.5).map { e(it) }.toDoubleArray()))
                        }
                    })
                }
            }
            add(ParityCase(
                "posterior/$name",
                buildJsonObject {
                    put("op", "posterior"); put("spec", specJson(s)); put("trials", buildJsonArray { ts.forEach { add(trialJson(it)) } })
                    put("theta", bitsAll(theta)); put("covariance", covJson)
                },
                answer,
            ))
        }
        val small = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3))
        val alone2 = listOf(Stratum.ALONE_SECOND)
        case("second", SpecIn(6, alone2, intArrayOf(0, 1, 0, 1, 0, 1), pairs = listOf(0 to 1)), small, { s, d -> trialsOf(s, d, 14, 3L, compared = 3) }, 21L)
        case("two-judges", SpecIn(6, listOf(Stratum.ALONE_FIRST), judges = 2), small, { s, d -> trialsOf(s, d, 16, 4L, compared = 2, judges = 2) }, 22L)
        case("lapse", SpecIn(6, alone2, lapse = 0.05, copyDecay = 0.6), small, { s, d -> trialsOf(s, d, 10, 5L, compared = 1) }, 23L)
        case("matchup", SpecIn(4, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND), intArrayOf(0, 0, 1, 1), opponentCards = 3, pairs = listOf(2 to 3),
            plans = listOf(OldPlan(Stratum.G1_SECOND, intArrayOf(1, 3)))), DecksIn(intArrayOf(3, 3, 2, 3), intArrayOf(3, 3, 3)),
            { s, d -> trialsOf(s, d, 12, 6L, compared = 3, plans = listOf(-1, 0)) }, 24L)
        case("none", SpecIn(4, alone2), DecksIn(intArrayOf(3, 3, 3, 3)), { _, _ -> emptyList() }, 25L)
        case("stratum-not-held", SpecIn(4, alone2), DecksIn(intArrayOf(3, 3, 3, 3)),
            { s, d -> listOf(Rated(Hand.of(4, 0, 1, 2, 3, 0), null, Stratum.ALONE_FIRST, Answer.COIN_FLIP)) }, 26L)
        case("judge-not-held", SpecIn(4, alone2), DecksIn(intArrayOf(3, 3, 3, 3)),
            { s, d -> listOf(Rated(Hand.of(4, 0, 1, 2, 3, 0), null, Stratum.ALONE_SECOND, Answer.COIN_FLIP, judge = 1)) }, 27L)
        case("judge-negative", SpecIn(4, alone2), DecksIn(intArrayOf(3, 3, 3, 3)),
            { s, d -> listOf(Compared(Hand.of(4, 0, 1, 2, 3, 0), Hand.of(4, 1, 1, 2, 3, 0), null, Stratum.ALONE_SECOND, true, judge = -1)) }, 28L)
    }

    private fun fitJson(f: Fit, full: Boolean): JsonObject = buildJsonObject {
        put("theta", nearAll(f.theta))
        val n = f.covariance.n
        if (full) put("covariance", nearAll(f.covariance.data)) else {
            put("covarianceDiagonal", nearAll(DoubleArray(n) { f.covariance[it, it] }))
            put("covarianceRow", nearAll(DoubleArray(n) { f.covariance[n / 2, it] }))
            put("covarianceSum", near(f.covariance.quadratic(DoubleArray(n) { 1.0 })))
        }
        put("logDensity", near(f.logDensity)); put("iterations", f.iterations); put("converged", f.converged); put("trials", f.trials)
        put("noiseSd", nearAll(f.noiseSd))
    }

    private fun fitCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, ts: List<Trial>, start: DoubleArray? = null, maxIterations: Int = 60, noiseRounds: Int = 4, full: Boolean = true) = add(ParityCase(
            "fit/$name",
            buildJsonObject {
                put("op", "fit"); put("spec", specJson(s)); put("trials", buildJsonArray { ts.forEach { add(trialJson(it)) } })
                put("start", start?.let(::bitsAll) ?: JsonNull); put("maxIterations", maxIterations); put("noiseRounds", noiseRounds); put("full", full)
            },
            ParityJson.outcome { fitJson(Fitter.fit(s.build(), ts, start, maxIterations, noiseRounds), full) },
        ))
        val small = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3))
        val second = SpecIn(6, listOf(Stratum.ALONE_SECOND), intArrayOf(0, 1, 0, 1, 0, 1), pairs = listOf(0 to 1))
        val secondSpec = second.build()
        val secondTrials = trialsOf(secondSpec, small.build(), 24, 31L, compared = 3)
        // The ladder: Newton's first steps, then the noise's first round, then the whole fit.
        for (k in listOf(0, 1, 2, 3)) case("second-steps-$k", second, secondTrials, maxIterations = k, noiseRounds = 0, full = false)
        for (r in listOf(1, 2)) case("second-rounds-$r", second, secondTrials, noiseRounds = r, full = false)
        case("second", second, secondTrials)
        case("second-negative-rounds", second, secondTrials, noiseRounds = -1, full = false)
        val warm = Fitter.fit(secondSpec, secondTrials).theta
        case("second-warm", second, secondTrials + trialsOf(secondSpec, small.build(), 3, 32L), start = warm, full = false)
        case("second-start-wrong-size", second, secondTrials, start = DoubleArray(3), full = false)
        case("second-start-nan", second, secondTrials, start = DoubleArray(warm.size) { if (it == 2) Double.NaN else warm[it] }, full = false)
        case("none", second, emptyList())
        case("one", second, secondTrials.take(1), full = false)
        case("all-clear-wins", second, trialsOf(secondSpec, small.build(), 12, 33L, only = Answer.CLEAR_WIN), full = false)
        case("all-coin-flips", second, trialsOf(secondSpec, small.build(), 12, 34L, only = Answer.COIN_FLIP), full = false)
        val twoJudges = SpecIn(6, listOf(Stratum.ALONE_FIRST), intArrayOf(0, 0, 1, 1, 2, 2), judges = 2)
        val twoSpec = twoJudges.build()
        val twoTrials = trialsOf(twoSpec, small.build(), 30, 35L, compared = 4, judges = 2)
        case("two-judges", twoJudges, twoTrials)
        case("two-judges-steps-2", twoJudges, twoTrials, maxIterations = 2, noiseRounds = 0, full = false)
        val badCuts = DoubleArray(twoSpec.layout.size).also { it[twoSpec.layout.cut(1, 0)] = 2.0 }
        case("two-judges-cuts-out-of-order", twoJudges, twoTrials, start = badCuts, full = false)
        val lapse = SpecIn(6, listOf(Stratum.ALONE_SECOND), lapse = 0.05, copyDecay = 1.0)
        case("lapse", lapse, trialsOf(lapse.build(), small.build(), 20, 36L, compared = 2), full = false)
        val alone = SpecIn(8, listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND), intArrayOf(0, 0, 1, 1, 2, 2, 0, 1), pairs = listOf(0 to 1, 3 to 6))
        val aloneDecks = DecksIn(ALONE_DECK)
        case("alone", alone, trialsOf(alone.build(), aloneDecks.build(), 40, 37L, compared = 4), full = false)
        val matchup = SpecIn(6, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND), intArrayOf(0, 0, 1, 1, 2, 2),
            opponentCards = 5, pairs = listOf(2 to 3), plans = listOf(OldPlan(Stratum.SIDED_SECOND, intArrayOf(1, 4))))
        val matchupDecks = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3), THEIR_DECK, intArrayOf(2, 3, 3, 3, 1, 3), intArrayOf(3, 2, 3, 3, 3))
        case("matchup", matchup, trialsOf(matchup.build(), matchupDecks.build(), 32, 38L, compared = 3, plans = listOf(-1, 0)), full = false)
        case("not-held", second, listOf(Rated(Hand.of(6, 0, 1, 2, 3, 4), null, Stratum.G1_FIRST, Answer.COIN_FLIP)))
        // The roles held tight far from zero: their gradient's last place is above 1e-6 at the mode, so only a step
        // under 1e-7 says the fit has converged.
        for ((i, sd) in listOf(1e-5, 3e-6, 1e-6).withIndex()) {
            val tight = SpecIn(6, listOf(Stratum.ALONE_SECOND), intArrayOf(0, 1, 0, 1, 2, 2), pairs = listOf(0 to 1),
                priors = Priors(roleMeans = listOf(3.0, -2.0, 4.5), roleSd = sd))
            case("tight-roles-$i", tight, trialsOf(tight.build(), small.build(), 24, 39L + i, compared = 3), full = false)
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // shootout-report
    // ---------------------------------------------------------------------------------------------------------

    private fun report(): ParityLane = ParityLane(
        "shootout-report", "com.kaiharimoto.mastertool.core.shootout.model.Reporter",
        estimateCases() + reporterCases() + rateCases() +
            ParityCase("rates-constants", buildJsonObject { put("op", "rates-constants") }, buildJsonObject { put("all", HandRates.ALL) }),
    )

    private fun estimateJson(e: Estimate, exact: Boolean, what: String): JsonObject {
        if (!exact) clearEstimate(e, what)
        return buildJsonObject {
            put("value", valued(e.value, exact)); put("sd", valued(e.sd, exact))
            if (exact) {
                put("range80", bitsAll(doubleArrayOf(e.range80.start, e.range80.endInclusive)))
                put("range95", bitsAll(doubleArrayOf(e.range95.start, e.range95.endInclusive)))
                put("halfWidth95", bits(e.halfWidth95))
            }
            put("excludesZero", e.excludesZero); put("text", e.toString())
        }
    }

    private fun estimateCases(): List<ParityCase> = buildList {
        val grid = listOf(
            0.0 to 0.0, 1.0 to 0.25, -1.0 to 0.25, 1.0 to 0.6, 0.05 to 0.0, -0.05 to 0.0, 0.15 to 1.0, 0.25 to 0.1, 0.35 to 0.1, -0.25 to 0.0,
            12.34 to 3.21, -7.65 to 4.0, 1e-3 to 1e-4, 123456.75 to 0.5, 1e8 to 1.0, -0.0 to 0.0, Double.NaN to 1.0, 1.0 to Double.NaN,
            Double.POSITIVE_INFINITY to 1.0, 0.0 to -1.0, 2.0 to 1.0204081632653061,
        )
        grid.forEachIndexed { i, (v, sd) ->
            add(ParityCase(
                "estimate/$i",
                buildJsonObject { put("op", "estimate"); put("value", bits(v)); put("sd", bits(sd)) },
                estimateJson(Estimate(v, sd), exact = true, what = "estimate/$i"),
                note = "$v, $sd",
            ))
        }
    }

    private fun targetJson(t: Target): JsonObject = buildJsonObject {
        when (t) {
            is Target.Card -> { put("kind", "card"); put("card", t.card) }
            is Target.Drawn -> { put("kind", "drawn"); put("card", t.card) }
            is Target.Pair -> { put("kind", "pair"); put("pair", t.pair) }
            is Target.WinRate -> put("kind", "win-rate")
            is Target.Next -> { put("kind", "next"); put("card", t.card) }
            is Target.Variant -> { put("kind", "variant"); put("from", t.from ?: -1); put("to", t.to ?: -1) }
        }
        put("stratum", t.stratum.name)
    }

    private fun contrastsJson(cs: List<Contrast>, fit: Fit, whole: Boolean): JsonArray = buildJsonArray {
        cs.forEach { c ->
            add(buildJsonObject {
                put("target", targetJson(c.target)); put("value", near(c.value)); put("sd", near(c.sd(fit)))
                put("gradient", if (whole) nearAll(c.gradient) else digest(c.gradient))
            })
        }
    }

    private fun ratingJson(r: CardRating, what: String): JsonObject = buildJsonObject {
        put("card", r.card); put("stratum", r.stratum.name); put("estimate", estimateJson(r.estimate, exact = false, what = what)); put("drawShare", bits(r.drawShare))
    }

    private fun reporterCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, decks: DecksIn, poolSize: Int, seed: Long, trials: List<Trial>, changes: List<Reporter.Change>, mixSeed: Long, pools: Boolean = true, whole: Boolean = false) {
            val mix = SplitMix(mixSeed)
            val spec = s.build()
            val theta = DoubleArray(spec.layout.size) { mix.between(-0.8, 0.8) }
            val (cov, covJson) = covariance(spec.layout.size, mix, 0.1)
            val fit = Fit(spec, theta, cov, 0.0, 0, true, trials.size)
            // One case a part of the answer, so a changed answer is looked for in a small one.
            val made = runCatching { Reporter(spec, decks.build(), poolSize, seed) }.isSuccess
            val parts = when {
                !made -> listOf("shares")
                pools -> listOf("pools", "shares", "contrasts", "next-copy", "variants", "variants-first", "ratings")
                else -> listOf("shares", "contrasts", "next-copy", "variants", "variants-first", "ratings")
            }
            for (part in parts) add(ParityCase(
                "reporter/$name/$part",
                buildJsonObject {
                    put("op", "reporter"); put("part", part); put("spec", specJson(s)); put("decks", decksJson(decks)); put("poolSize", poolSize); put("seed", seed)
                    put("theta", bitsAll(theta)); put("covariance", covJson); put("trials", buildJsonArray { trials.forEach { add(trialJson(it)) } })
                    put("changes", buildJsonArray { changes.forEach { add(buildJsonArray { add(it.from ?: -1); add(it.to ?: -1) }) } })
                    put("whole", whole)
                },
                ParityJson.outcome {
                    val r = Reporter(spec, decks.build(), poolSize, seed)
                    when (part) {
                        "pools" -> buildJsonArray { r.pools.forEach { (_, p) -> add(poolJson(p)) } }
                        "shares" -> buildJsonArray {
                            spec.strata.forEach { st ->
                                add(buildJsonObject {
                                    put("stratum", st.name)
                                    put("drawShare", ParityJson.outcome { bitsAll(r.drawShare(st)) })
                                    put("drawnShare", ParityJson.outcome { bitsAll(r.drawnShare(st)) })
                                    put("bothShare", ParityJson.outcome { buildJsonArray { spec.pairs.indices.forEach { add(bits(r.bothShare(st, it))) } } })
                                })
                            }
                        }
                        "contrasts" -> contrastsJson(r.contrasts(theta), fit, whole)
                        "next-copy" -> contrastsJson(r.nextCopy(theta, spec.strata.last()), fit, whole)
                        "variants" -> contrastsJson(r.variants(theta, spec.strata.last(), changes), fit, whole)
                        "variants-first" -> contrastsJson(r.variants(theta, spec.strata.first(), changes), fit, whole)
                        else -> {
                            val ratings = r.ratings(fit, trials)
                            buildJsonObject {
                                put("cards", buildJsonArray { ratings.cards.forEachIndexed { i, c -> add(ratingJson(c, "$name card $i")) } })
                                put("drawn", buildJsonArray { ratings.drawn.forEachIndexed { i, c -> add(ratingJson(c, "$name drawn $i")) } })
                                put("pairs", buildJsonArray {
                                    ratings.pairs.forEachIndexed { i, p ->
                                        add(buildJsonObject {
                                            put("pair", buildJsonArray { add(p.pair.a); add(p.pair.b) }); put("stratum", p.stratum.name)
                                            put("estimate", estimateJson(p.estimate, exact = false, what = "$name pair $i")); put("backedBy", p.backedBy); put("shown", p.shown)
                                        })
                                    }
                                })
                                put("winRates", buildJsonArray {
                                    ratings.winRates.forEach { (st, e) -> add(buildJsonObject { put("stratum", st.name); put("estimate", estimateJson(e, exact = false, what = "$name rate")) }) }
                                })
                                put("cardsIn", buildJsonArray { Stratum.entries.forEach { st -> add(ints(ratings.cards(st).map { it.card })) } })
                                put("drawnIn", buildJsonArray { Stratum.entries.forEach { st -> add(ints(ratings.drawn(st).map { it.card })) } })
                                put("shownPairs", buildJsonArray { ratings.shownPairs.forEach { add(buildJsonArray { add(it.pair.a); add(it.pair.b); add(it.stratum.name) }) } })
                            }
                        }
                    }
                },
            ))
        }
        val small = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3))
        val alone = SpecIn(6, listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND), intArrayOf(0, 1, 0, 1, 0, 1), pairs = listOf(0 to 1, 2 to 5))
        val aloneTrials = trialsOf(alone.build(), small.build(), 10, 41L, compared = 2)
        val changes = listOf(Reporter.Change(0, 1), Reporter.Change(2, 2), Reporter.Change(null, 3), Reporter.Change(4, null), Reporter.Change(null, null), Reporter.Change(5, 0))
        case("alone", alone, small, 24, 1L, aloneTrials, changes, 51L)
        case("alone-seeded", alone, small, 16, Long.MAX_VALUE / 3, aloneTrials, changes, 52L)
        case("alone-linear", SpecIn(6, listOf(Stratum.ALONE_SECOND), pairs = listOf(1 to 2), copyDecay = 1.0), small, 20, 3L, emptyList(), changes, 53L, whole = true)
        val matchup = SpecIn(6, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND, Stratum.SIDED_FIRST, Stratum.SIDED_SECOND), intArrayOf(0, 0, 1, 1, 2, 2),
            opponentCards = 5, pairs = listOf(2 to 3), judges = 2)
        val matchupDecks = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3), THEIR_DECK, intArrayOf(2, 3, 3, 3, 0, 3), intArrayOf(3, 2, 3, 3, 3))
        case("matchup", matchup, matchupDecks, 12, 4L, trialsOf(matchup.build(), matchupDecks.build(), 12, 42L, compared = 3, judges = 2),
            changes + Reporter.Change(4, 1), 54L)
        case("whole-deck", SpecIn(4, listOf(Stratum.ALONE_SECOND)), DecksIn(intArrayOf(2, 1, 2, 1)), 6, 5L, emptyList(), listOf(Reporter.Change(0, 1)), 55L)
        case("no-hands", alone, small, 0, 6L, emptyList(), changes, 56L)
        case("default-pool", alone, small, 400, 1L, aloneTrials, changes, 57L, pools = false)
        case("deck-too-small", alone, DecksIn(intArrayOf(1, 1, 1, 1, 0, 1)), 4, 7L, emptyList(), changes, 58L)
        case("no-deck", SpecIn(6, listOf(Stratum.G1_FIRST)), small, 4, 8L, emptyList(), changes, 59L)
    }

    private fun rateJson(r: HandRates.Rate, fit: Fit, what: String, whole: Boolean): JsonObject = buildJsonObject {
        put("hands", r.hands); put("value", near(r.value)); put("sum", near(r.sum)); put("sumSq", near(r.sumSq)); put("sampling", near(r.sampling))
        put("gradient", if (whole) nearAll(r.gradient) else digest(r.gradient))
        put("meanGradient", if (whole) nearAll(r.meanGradient()) else digest(r.meanGradient()))
        put("estimate", estimateJson(r.estimate(fit), exact = false, what = what))
    }

    /** The made-up patterns a hand is sorted into: a label and the count of some cards, its own or the opponent's. */
    private class Rule(val label: String, val cards: IntArray, val theirs: Boolean = false)

    private fun classify(rules: List<Rule>): (Hand, Hand?) -> Collection<String> = { hand, opp ->
        rules.map { rule ->
            val of = if (rule.theirs) opp else hand
            if (rule.cards.isEmpty()) rule.label else rule.label + rule.cards.sumOf { c -> of?.get(c) ?: 0 }
        }
    }

    private fun rateCases(): List<ParityCase> = buildList {
        fun case(name: String, s: SpecIn, decks: DecksIn, stratum: Stratum, size: Int, seed: Long, rules: List<Rule>, mixSeed: Long, given: List<Pair<String, String>>? = null, whole: Boolean = false) {
            val mix = SplitMix(mixSeed)
            val spec = s.build()
            val theta = DoubleArray(spec.layout.size) { mix.between(-0.8, 0.8) }
            val (cov, covJson) = covariance(spec.layout.size, mix, 0.1)
            val fit = Fit(spec, theta, cov, 0.0, 0, true, 0)
            // Two patterns' rates set against each other: a few of the patterns the hands fall in, unless given.
            val keys = runCatching { HandRates(spec).sorted(theta, stratum, Pool.deal(decks.build(), stratum, size, seed), classify(rules)).keys.toList() }.getOrDefault(emptyList())
            val pairs = given ?: if (keys.size < 3) emptyList() else listOf(keys[1] to "", keys[2] to keys[1], keys.last() to "", keys[keys.size / 2] to keys[1])
            add(ParityCase(
                "rates/$name",
                buildJsonObject {
                    put("op", "rates"); put("spec", specJson(s)); put("decks", decksJson(decks)); put("stratum", stratum.name); put("size", size); put("seed", seed)
                    put("theta", bitsAll(theta)); put("covariance", covJson); put("whole", whole)
                    put("rules", buildJsonArray { rules.forEach { r -> add(buildJsonObject { put("label", r.label); put("cards", ints(r.cards)); put("theirs", r.theirs) }) } })
                    put("pairs", buildJsonArray { pairs.forEach { (a, b) -> add(buildJsonArray { add(a); add(b) }) } })
                },
                ParityJson.outcome {
                    val pool = Pool.deal(decks.build(), stratum, size, seed)
                    val rates = HandRates(spec)
                    val sorted = rates.sorted(theta, stratum, pool, classify(rules))
                    buildJsonObject {
                        put("sorted", buildJsonArray { sorted.forEach { (k, r) -> add(buildJsonArray { add(k); add(rateJson(r, fit, "$name $k", whole)) }) } })
                        put("all", ParityJson.outcome { rateJson(rates.all(theta, stratum, pool), fit, "$name all", whole) })
                        put("differences", buildJsonArray {
                            pairs.forEach { (a, b) ->
                                val ra = sorted.getValue(a)
                                val rb = sorted.getValue(b)
                                add(buildJsonObject {
                                    put("apart", estimateJson(HandRates.difference(ra, rb, fit), exact = false, what = "$name $a-$b"))
                                    put("nested", estimateJson(HandRates.difference(ra, rb, fit, nested = true), exact = false, what = "$name $a<$b"))
                                    val rest = rb.minus(ra)
                                    put("minus", buildJsonObject { put("hands", rest.hands); put("sum", near(rest.sum)); put("sumSq", near(rest.sumSq)); put("gradient", if (whole) nearAll(rest.gradient) else digest(rest.gradient)) })
                                })
                            }
                        })
                    }
                },
            ))
        }
        val small = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3))
        val alone = SpecIn(6, listOf(Stratum.ALONE_FIRST, Stratum.ALONE_SECOND), intArrayOf(0, 1, 0, 1, 0, 1), pairs = listOf(0 to 1))
        val many = listOf(
            Rule("starters ", intArrayOf(0, 1)), Rule("bricks ", intArrayOf(4)), Rule("x", IntArray(0)), Rule("", IntArray(0)),
            Rule("a", intArrayOf(2)), Rule("a", intArrayOf(2)), Rule("b", intArrayOf(3, 5)), Rule("c", intArrayOf(0, 2, 4)), Rule("d", intArrayOf(1, 3, 5)),
            Rule("Aa", intArrayOf(5)), Rule("BB", intArrayOf(5)),
        )
        case("alone", alone, small, Stratum.ALONE_SECOND, 30, 61L, many, 71L)
        case("first", alone, small, Stratum.ALONE_FIRST, 20, 62L, many.take(5), 72L)
        case("missing-pattern", alone, small, Stratum.ALONE_FIRST, 5, 68L, many.take(3), 78L, listOf("x" to "", "nowhere" to ""))
        val matchup = SpecIn(6, listOf(Stratum.G1_FIRST, Stratum.G1_SECOND), intArrayOf(0, 0, 1, 1, 2, 2), opponentCards = 5, judges = 2)
        val matchupDecks = DecksIn(intArrayOf(3, 3, 2, 3, 2, 3), THEIR_DECK)
        case("matchup", matchup, matchupDecks, Stratum.G1_FIRST, 24, 63L,
            many + listOf(Rule("theirs ", intArrayOf(0, 1), theirs = true), Rule("o", intArrayOf(4), theirs = true)), 73L)
        case("one-hand", alone, small, Stratum.ALONE_SECOND, 1, 64L, many.take(3), 74L, listOf("x" to "", "x" to "x"), whole = true)
        case("no-hands", alone, small, Stratum.ALONE_SECOND, 0, 65L, many, 75L)
        case("not-held", alone, DecksIn(intArrayOf(3, 3, 2, 3, 2, 3), THEIR_DECK), Stratum.G1_FIRST, 3, 66L, many, 76L)
        case("not-held-empty", alone, DecksIn(intArrayOf(3, 3, 2, 3, 2, 3), THEIR_DECK), Stratum.G1_FIRST, 0, 67L, many, 77L)
        // Nine names of one hashCode ("Aa" and "BB" are one): the ninth in one bucket of a table under 64 doubles it, which
        // moves "x" from before that bucket to after it.
        val colliding = listOf("Aa", "BB").let { two -> two.flatMap { a -> two.flatMap { b -> two.flatMap { c -> two.map { d -> a + b + c + d } } } } }.take(9)
        require(colliding.map { it.hashCode() }.toSet().size == 1)
        case("one-bucket", alone, small, Stratum.ALONE_FIRST, 3, 69L, colliding.map { Rule(it, IntArray(0)) } + Rule("x", IntArray(0)), 79L)
    }
}

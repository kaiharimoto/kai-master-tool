package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlin.math.pow
import kotlin.math.sqrt

/**
 * A candidate worded by Ai and **fixed before it is tested** (W.5a; `W.md` §6.2): its statement, what would show it, its
 * experiment, how many games each side and its share of the deck's error — all kept before any game counts. The test reads
 * only the person's games logged **after** it was registered, so the data that suggested it never confirms it.
 */
@Serializable
data class Hypothesis(
    val id: String,
    val candidate: String,
    val statement: String,
    val shows: String,
    val experiment: String = Hypotheses.LEDGER_RATE,
    /** The card the pattern is about. */
    val card: Int,
    val registeredAt: Long,
    /** Its share of the deck's 5 %, spent when it was registered: the family is every hypothesis on the deck. */
    val alpha: Double,
    /** Games needed on each side — with the card and without — before a verdict. */
    val need: Int = Hypotheses.NEED,
    val status: String = Hypotheses.REGISTERED,
    val withLost: Int = 0,
    val withGames: Int = 0,
    val withoutLost: Int = 0,
    val withoutGames: Int = 0,
    val p: Double? = null,
    val decidedAt: Long? = null,
    /** The playbook entry the person made of it once supported (slice i), by id; empty until then, and never twice. */
    val promoted: String = "",
)

object Hypotheses {
    /** The experiment: the loss rate with the card in hand against without it, on the person's games after registration. */
    const val LEDGER_RATE = "ledger-rate"

    const val REGISTERED = "registered"
    const val SUPPORTED = "supported"
    const val REFUTED = "refuted"
    const val INCONCLUSIVE = "inconclusive"

    /** The deck's whole error over every hypothesis it will ever have. */
    const val FAMILY_ALPHA = 0.05

    const val NEED = 20

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true }
    private val ser = ListSerializer(Hypothesis.serializer())

    /** This device's: under `brain/`, beside the brain's own checks. */
    fun path(deck: String) = "brain/${AiMemory.safeId(deck)}/hypotheses.json"

    fun read(text: String?): List<Hypothesis> = readOrNull(text).orEmpty()

    /** [read], telling a file that does not read (null) from an empty one: for whoever writes it back. */
    fun readOrNull(text: String?): List<Hypothesis>? = if (text.isNullOrBlank()) emptyList() else runCatching { json.decodeFromString(ser, text) }.getOrNull()

    fun write(all: List<Hypothesis>): String = json.encodeToString(ser, all)

    /**
     * The k-th hypothesis of a deck spends FAMILY_ALPHA / 2^(k+1) — a running correction whose shares never add past 5 %,
     * however many are registered, one at a time or together: registering one by one never escapes it.
     */
    fun alphaFor(k: Int): Double = FAMILY_ALPHA / 2.0.pow(k + 1)

    /**
     * [all] with [c] registered as [statement], or why not: a candidate is needed (none is tested blind), and one already
     * open or found false is not tested again.
     */
    fun register(all: List<Hypothesis>, c: Candidate?, statement: String, shows: String, now: Long): Result<List<Hypothesis>> = runCatching {
        requireNotNull(c) { "A hypothesis starts from a candidate the miners found (brain_candidates): none is tested blind." }
        require(c.miner == Miners.LOSSES && c.card != 0) { "Only a card's games can be tested yet (the ledger's rate); “${c.miner}” is to look into, not to test." }
        require(statement.isNotBlank() && shows.isNotBlank()) { "Say the statement, and what would show it." }
        all.firstOrNull { it.candidate == c.id && it.status in setOf(REGISTERED, SUPPORTED) }?.let { error("It is already ${it.status}: ${it.id}.") }
        all.firstOrNull { it.candidate == c.id && it.status == REFUTED }?.let { error("It was tested and found false (${it.id}): not tested again.") }
        all + Hypothesis("h${all.size + 1}", c.id, statement.trim().take(600), shows.trim().take(600), card = c.card, registeredAt = now, alpha = alphaFor(all.size))
    }

    /**
     * Each registered hypothesis read on the person's [games] of [deck] logged after it: counts kept, and once both sides
     * hold [Hypothesis.need] games, the verdict — supported (lost more often with the card, at its alpha), refuted (lost
     * less often, at its alpha), else inconclusive — and never judged again.
     */
    fun judge(all: List<Hypothesis>, games: List<TestGame>, deck: String, now: Long): List<Hypothesis> = all.map { h ->
        if (h.status != REGISTERED) return@map h
        val after = Miners.counted(games, deck).filter { it.at > h.registeredAt }
        val with = after.filter { h.card in Miners.cardsOf(it) }
        val without = after.filter { h.card !in Miners.cardsOf(it) }
        val counted = h.copy(
            withLost = with.count { it.result == TestGame.LOSS }, withGames = with.size,
            withoutLost = without.count { it.result == TestGame.LOSS }, withoutGames = without.size,
        )
        if (with.size < h.need || without.size < h.need) return@map counted
        val z = z(counted.withLost, counted.withGames, counted.withoutLost, counted.withoutGames)
        val more = 1 - WorldStats.normalCdf(z)
        val less = WorldStats.normalCdf(z)
        val status = when {
            more < h.alpha -> SUPPORTED
            less < h.alpha -> REFUTED
            else -> INCONCLUSIVE
        }
        counted.copy(status = status, p = minOf(more, less), decidedAt = now)
    }

    /** The two-proportion z of loss rates, with the pooled standard error. */
    fun z(k1: Int, n1: Int, k2: Int, n2: Int): Double {
        val p1 = k1.toDouble() / n1
        val p2 = k2.toDouble() / n2
        val pooled = (k1 + k2).toDouble() / (n1 + n2)
        val se = sqrt(pooled * (1 - pooled) * (1.0 / n1 + 1.0 / n2))
        return if (se == 0.0) 0.0 else (p1 - p2) / se
    }

    /** In words, for the person and Ai: "the app found this pattern", never "checked". */
    fun words(h: Hypothesis, name: (Int) -> String): String = buildString {
        append("${h.id} (${h.status}): ${h.statement}")
        append(" — with ${name(h.card)}: lost ${h.withLost} of ${h.withGames}; without: ${h.withoutLost} of ${h.withoutGames}")
        append(", games since it was registered, ${h.need} needed each side")
        if (h.status == SUPPORTED) append(". The app found this pattern in your games; it is not a check of any entry")
    }
}

package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One step of a role's failover order (Phase X, `X.md` §9): this desk's connection, and a pinned model or a family, or
 * neither (the connection's own model). Device-only, like `routeConnections`: another desk's connections are not here.
 */
@Serializable
data class RouteStep(val connection: String, val family: String = "", val model: String = "", val effort: String = "")

/** The field's effects a campaign may have written (`X.md` §13, P4): a day's cards, the whole, and about what it costs. */
@Serializable
data class EffectsBudget(val perDay: Int = 60, val total: Int = 0, val dollars: Double = 0.0)

/** Model lanes per connection and the engine's lane (`X.md` §6): how many units run at once. */
@Serializable
data class Lanes(val perConnection: Int = 2, val cpu: Int = 1) {
    fun sanitised() = Lanes(perConnection.coerceIn(1, 8), cpu.coerceIn(1, 4))
}

/** Hours of the day (local, 0–23) with no model units: from [from] up to [to], across midnight when [to] is smaller. */
@Serializable
data class QuietHours(val from: Int, val to: Int) {
    fun quiet(hour: Int): Boolean = if (from <= to) hour in from until to else hour >= from || hour < to
}

/**
 * A Heavy Swarm campaign (Phase X, `X.md` §6): a deck and its web studied until the person stops it, kept on the desk at
 * `<data>/ai/swarm/<id>/campaign.json`. Its profile is saved on the desk with destructive Off; its units run under it as
 * ordinary crews with resume off. **The daily line only warns** (D8): nothing stops on it.
 */
@Serializable
data class Campaign(
    val id: String,
    val name: String = "",
    val deck: String,
    val web: String = "",
    val made: Long = 0,
    /** The desk that runs it: runs are the desk's (D4). */
    val desk: String = "",
    val profile: RunProfile = RunProfile(),
    /** Each role's failover order, best first. */
    val failover: Map<String, List<RouteStep>> = emptyMap(),
    /**
     * The person set the orders on the start card (the provider mix, 2026-12): the advisor is chosen from the `keeper` order
     * alone, never from a connection it leaves out — else a writer's connection could end up deciding. False for a campaign
     * made before, whose advisor may come from any connection after its order, as then.
     */
    val ordersSet: Boolean = false,
    /** D8, P5: a day's dollars past which the progress chapter and the phone warn, once a day. */
    val warnAt: Double = DEFAULT_WARN,
    val quiet: QuietHours? = null,
    val effects: EffectsBudget = EffectsBudget(),
    val lanes: Lanes = Lanes(),
    /** Drafts waiting for the advisor past which no writing unit starts (§5.4). */
    val keepBacklog: Int = 40,
    /** Spot checks offered each time the journal opens (§5.8, P3). */
    val spotCheck: Int = 5,
    /** The calibration bar (§5.8, P3). */
    val bar: Double = 0.85,
    /** A cycle's length (§7.6). */
    val cycleHours: Int = 6,
    val state: String = RUNNING,
) {
    fun sanitised(): Campaign = copy(
        name = name.trim().take(80),
        profile = profile.sanitised().let { p -> p.copy(tiers = p.tiers.copy(destructive = TierPrefs.OFF), resume = false) },
        warnAt = warnAt.takeIf { it.isFinite() && it > 0 }?.coerceAtMost(100_000.0) ?: DEFAULT_WARN,
        lanes = lanes.sanitised(),
        keepBacklog = keepBacklog.coerceIn(1, 1_000),
        spotCheck = spotCheck.coerceIn(0, 50),
        bar = bar.coerceIn(0.5, 0.99),
        cycleHours = cycleHours.coerceIn(1, 48),
        state = state.takeIf { it in STATES } ?: PAUSED,
    )

    /** The words the start card shows, and the person says yes to (`X.md` §6). */
    val startWords: String get() = START_WORDS

    companion object {
        const val RUNNING = "running"
        const val PAUSED = "paused"
        const val STOPPED = "stopped"
        val STATES = setOf(RUNNING, PAUSED, STOPPED)
        const val DEFAULT_WARN = 150.0
        const val START_WORDS = "The advisor keeps or undoes what the swarm writes without asking you. Every decision is saved for you to review and reverse."
    }
}

object CampaignCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true }

    fun read(text: String?): Campaign? = text?.let { runCatching { json.decodeFromString(Campaign.serializer(), it) }.getOrNull() }?.sanitised()

    fun write(c: Campaign): String = json.encodeToString(Campaign.serializer(), c)
}

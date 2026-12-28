package com.kaiharimoto.mastertool.core.ai.swarm

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One line of a campaign's log (Phase X, `X.md` §6): `<data>/ai/swarm/<id>/log.jsonl`, append-only, folded by
 * [CampaignFold] as a crew's log is folded. One flat shape for every kind, each field defaulted, so an older desk reads a
 * newer log and a kind it does not know is skipped by the fold.
 */
@Serializable
data class CampaignEntry(
    val n: Int,
    val at: Long,
    val kind: String,
    val unit: String = "",
    val unitKind: String = "",
    val part: String = "",
    val target: String = "",
    val connection: String = "",
    val provider: String = "",
    val model: String = "",
    val why: String = "",
    /** A model round's list-price cost; null when it could not be priced (said, never guessed). */
    val dollars: Double? = null,
    val plan: Boolean = false,
    val drafts: List<String> = emptyList(),
    val cycle: Int = 0,
    /** The crew conversation a unit runs in. */
    val crew: String = "",
    /** The crew's task the unit is. */
    val task: String = "",
    /** The unit's draft. */
    val draft: String = "",
    /** X.4: how long a unit worked, and how far its part's rating (its low end) rose: what [rate.Yield] reads. */
    val hours: Double? = null,
    val gain: Double? = null,
)

/** The kinds of [CampaignEntry] (`X.md` §6). */
object CampaignKinds {
    const val MADE = "made"
    const val CYCLE_BEGAN = "cycle-began"
    const val BOARD = "board"
    const val PARTS = "parts"
    const val PLANNED = "planned"
    const val ADMITTED = "admitted"
    const val REFUSED = "refused"
    const val UNIT_QUEUED = "unit-queued"
    const val UNIT_BEGAN = "unit-began"
    const val UNIT_ENDED = "unit-ended"
    const val REQUEUED = "requeued"
    const val HANDOVER = "handover"
    const val GATE_DECLARED = "gate-declared"
    const val GATE_VERDICT = "gate-verdict"
    const val EXAM_SAT = "exam-sat"
    const val STEER = "steer"
    const val PAUSED = "paused"
    const val RESUMED = "resumed"
    const val STOPPED = "stopped"
    const val SPENT = "spent"
    const val WARNED = "warned"
    const val RATED = "rated"

    /** A step of the campaign's loop failed (the X.2 review): said, and the loop backs off; nothing else is changed. */
    const val FAILED = "failed"

    /** The day's spot check as first drawn (the X.4 review): `target` the day, `drafts` the entries' numbers. Fixed for the day. */
    const val SPOT = "spot"

    /** It begins to wait for the person's review, and goes on ([ForReview]). Neither changes its state. */
    const val REVIEW_WAITS = "review-waits"
    const val REVIEW_OVER = "review-over"

    /** A part that only goes round in circles rests ([Rests]; `target` is the deck and its field then), and is taken up again. */
    const val RESTS = "rests"
    const val WAKES = "wakes"
}

object CampaignLog {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun read(text: String?): List<CampaignEntry> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(CampaignEntry.serializer(), it) }.getOrNull() }.toList()

    fun line(e: CampaignEntry): String = json.encodeToString(CampaignEntry.serializer(), e) + "\n"

    fun next(all: List<CampaignEntry>): Int = (all.maxOfOrNull { it.n } ?: 0) + 1
}

/** A unit as the log leaves it. */
data class UnitView(
    val unit: String,
    val kind: String,
    val part: String = "",
    val target: String = "",
    val state: String,
    val connection: String = "",
    val crew: String = "",
    val drafts: List<String> = emptyList(),
    /** How many times it moved to another connection (§9). */
    val handovers: Int = 0,
    val queuedAt: Long = 0,
    val endedWhy: String = "",
    val task: String = "",
    val draft: String = "",
) {
    companion object {
        const val QUEUED = "queued"
        const val RUNNING = "running"
        const val ENDED = "ended"
        const val CANCELLED = "cancelled"
    }
}

/** A campaign as its log leaves it. */
data class CampaignView(
    val state: String = Campaign.RUNNING,
    val cycle: Int = 0,
    val units: List<UnitView> = emptyList(),
    /** Each day (`yyyy-MM-dd`, the desk's) to its priced dollars, and the connections with calls it could not price. */
    val spent: Map<String, Double> = emptyMap(),
    val unpriced: Map<String, Set<String>> = emptyMap(),
    val warned: Set<String> = emptySet(),
) {
    val queued: List<UnitView> get() = units.filter { it.state == UnitView.QUEUED }
    val running: List<UnitView> get() = units.filter { it.state == UnitView.RUNNING }
    val ended: List<UnitView> get() = units.filter { it.state == UnitView.ENDED || it.state == UnitView.CANCELLED }
}

/**
 * A campaign's log folded (`X.md` §6), as `CrewFold` folds a crew's: pure, so a restart reads the same campaign. [day]
 * names the desk's day of a moment, for the warning line.
 */
object CampaignFold {
    fun fold(entries: List<CampaignEntry>, day: (Long) -> String): CampaignView {
        var state = Campaign.RUNNING
        var cycle = 0
        val units = LinkedHashMap<String, UnitView>()
        val spent = HashMap<String, Double>()
        val unpriced = HashMap<String, MutableSet<String>>()
        val warned = HashSet<String>()
        for (e in entries.sortedBy { it.n }) {
            when (e.kind) {
                CampaignKinds.CYCLE_BEGAN -> cycle = maxOf(cycle, e.cycle)
                CampaignKinds.UNIT_QUEUED -> units[e.unit] = UnitView(e.unit, e.unitKind, e.part, e.target, UnitView.QUEUED, queuedAt = e.at, draft = e.draft)
                CampaignKinds.UNIT_BEGAN -> units[e.unit]?.let { units[e.unit] = it.copy(state = UnitView.RUNNING, connection = e.connection, crew = e.crew, task = e.task) }
                CampaignKinds.UNIT_ENDED -> units[e.unit]?.let { units[e.unit] = it.copy(state = UnitView.ENDED, drafts = (it.drafts + e.drafts).distinct(), endedWhy = e.why) }
                // A unit moved off its connection, or stopped by a restart that could not take it up: back in the queue, once.
                CampaignKinds.REQUEUED -> units[e.unit]?.let { units[e.unit] = it.copy(state = UnitView.QUEUED, crew = "", drafts = (it.drafts + e.drafts).distinct()) }
                CampaignKinds.HANDOVER -> units[e.unit]?.let { units[e.unit] = it.copy(handovers = it.handovers + 1) }
                CampaignKinds.PAUSED -> if (state != Campaign.STOPPED) state = Campaign.PAUSED
                CampaignKinds.RESUMED -> if (state != Campaign.STOPPED) state = Campaign.RUNNING
                CampaignKinds.STOPPED -> {
                    state = Campaign.STOPPED
                    units.keys.toList().forEach { k -> units.getValue(k).let { u -> if (u.state != UnitView.ENDED) units[k] = u.copy(state = UnitView.CANCELLED) } }
                }
                CampaignKinds.SPENT -> {
                    val d = day(e.at)
                    if (e.dollars != null) spent[d] = (spent[d] ?: 0.0) + e.dollars
                    else if (!e.plan) unpriced.getOrPut(d) { HashSet() } += e.connection
                }
                CampaignKinds.WARNED -> warned += day(e.at)
            }
        }
        return CampaignView(state, cycle, units.values.toList(), spent, unpriced, warned)
    }
}

package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import kotlinx.serialization.json.JsonObject

/**
 * The planner (Phase X, `X.md` §8): one look-only task a cycle proposes work through `swarm_propose`, and **admission is
 * code's**. A proposal is admitted only if its kind may be the planner's (never a gate, an exam, a teach-back, effects or
 * another plan), its deck and opponent are the campaign's, its target resolves, and it duplicates nothing queued. Admitted
 * items go to the allocation at its own gain × 1.5, at most a third of the lanes. Ratings the planner gives are accepted
 * only for parts nothing measures, as an estimate under `Competency`'s caps.
 */
object PlanAdmit {
    const val TOOL = "swarm_propose"
    const val MOST = 12

    /** The unit kinds a planner may propose. */
    val PROPOSABLE = setOf("study-line", "study-decision", "opponent-read", "matchup-study", "chapter", "check", "map", "seminar-read")

    /** What the planner may never start: gates, exams, the teach-back, spending and planning. */
    val NEVER = setOf("series", "exam", "teach-back", "effects", "plan", "league")

    val SPEC = ToolSpec(
        TOOL,
        "Propose this cycle's work, and estimate parts nothing has measured. One call; the app admits or refuses each item.",
        schema {
            objects("items", "At most $MOST pieces of work", required = true) {
                string("kind", "One of: ${PROPOSABLE.sorted().joinToString()}", required = true)
                string("part", "The part's id, from the board", required = true)
                string("target", "What it works on: an entry, a card, a board, a matchup — an id from the board or the deck", required = true)
                string("why", "Why now, in a sentence the person will read", required = true)
            }
            objects("ratings", "Estimates for parts with no measured reading only") {
                string("part", "The part's id", required = true)
                number("value", "0 to 1", required = true)
                string("why", "Why", required = true)
            }
        },
        ToolGroup.META,
        phase = 3,
    )

    data class Item(val kind: String, val part: String, val target: String, val why: String)
    data class Refused(val item: Item, val why: String)
    data class Estimate(val part: String, val value: Double, val why: String)
    data class Admission(val admitted: List<Item>, val refused: List<Refused>, val estimates: List<Estimate>, val estimatesRefused: List<Pair<String, String>>)

    /**
     * [calls] (every call of [TOOL], in order; only the first is read) admitted against the [parts] of the campaign, the
     * [targets] that resolve (ids of items, cards, boards and matchups), what is [queued] (kind to part), and the [ratings].
     */
    fun admit(calls: List<JsonObject>, parts: List<Part>, targets: Set<String>, queued: Set<Pair<String, String>>, ratings: Map<String, Rating>): Admission {
        val c = calls.firstOrNull() ?: return Admission(emptyList(), emptyList(), emptyList(), emptyList())
        val ids = parts.map { it.id }.toSet()
        val items = ToolArgs.objects(c, "items").take(MOST).map { o ->
            Item(ToolArgs.string(o, "kind").orEmpty().trim(), ToolArgs.string(o, "part").orEmpty().trim(), ToolArgs.string(o, "target").orEmpty().trim(), ToolArgs.string(o, "why").orEmpty().trim().take(300))
        }
        val admitted = ArrayList<Item>()
        val refused = ArrayList<Refused>()
        val seen = HashSet(queued)
        items.forEach { i ->
            val why = when {
                i.kind in NEVER -> "a planner never starts ${i.kind}: gates, exams and spending are the app's"
                i.kind !in PROPOSABLE -> "${i.kind} is not a kind of unit"
                i.part !in ids -> "${i.part} is not a part of this campaign"
                i.target !in targets -> "${i.target} is not a real item, card, board or matchup"
                (i.kind to i.part) in seen -> "it is already queued"
                else -> null
            }
            if (why == null) {
                admitted += i
                seen += i.kind to i.part
            } else {
                refused += Refused(i, why)
            }
        }
        val estimates = ArrayList<Estimate>()
        val estRefused = ArrayList<Pair<String, String>>()
        ToolArgs.objects(c, "ratings").forEach { o ->
            val part = ToolArgs.string(o, "part").orEmpty().trim()
            val v = ToolArgs.double(o, "value")
            when {
                part !in ids -> estRefused += part to "not a part"
                v == null || v.isNaN() -> estRefused += part to "no value"
                ratings[part]?.kind == Rating.MEASURED -> estRefused += part to "it is measured: an estimate never outweighs a measurement"
                else -> estimates += Estimate(part, v.coerceIn(0.0, 1.0), ToolArgs.string(o, "why").orEmpty().take(300))
            }
        }
        return Admission(admitted, refused, estimates, estRefused)
    }

    /** The admitted items as the allocation weighs them. */
    fun planned(a: Admission): List<Allocation.Planned> = a.admitted.map { Allocation.Planned(it.part, it.kind, it.target) }

    val SYSTEM = """
        You plan one cycle of a standing study of a Yu-Gi-Oh! deck. The board below is the app's: each part of the deck and its
        field with how well it is known, measured by the app. Propose the work most likely to make the guide teach the owner to
        win a regional, with one call of $TOOL. The app admits or refuses each item; refused items come back next cycle with
        why. You may estimate a part only where nothing has measured it. Never propose gates, exams or effects.
    """.trimIndent()
}

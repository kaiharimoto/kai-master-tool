package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

/** The advisor's answer on one draft (Phase X, `X.md` §5.5). */
enum class Outcome(val word: String) { KEEP("keep"), UNDO("undo"), HOLD("hold") }

/**
 * One keeper's verdict as code read it: what it said, and — when it was read as a Hold whatever it said — why ([void]).
 * [reasons] are shown to the person and stored, and never put in any prompt.
 */
@Serializable
data class Verdict(
    val outcome: Outcome,
    val sure: Int = 0,
    val reasons: List<String> = emptyList(),
    val relied: List<String> = emptyList(),
    /** Each conflict candidate's id to whether the keeper said the draft contradicts it. */
    val contradicts: Map<String, Boolean> = emptyMap(),
    val void: String = "",
    val keeper: Who = Who(),
    /** A three-way pick (`X.md` §15): the label it kept, `NONE`, or "" when the brief held one draft. */
    val pick: String = "",
)

/**
 * `swarm_verdict` (Phase X, `X.md` §5.5): the keeper's one tool, accepted once per draft, of a fixed shape. Anything else —
 * no call, a second call, an unknown id, a missing answer — is a Hold, and nothing in free text is ever parsed for a verdict.
 */
object KeeperVerdict {
    const val TOOL = "swarm_verdict"
    const val UNREAD = "the advisor's answer could not be read"
    /** Why a single maker's Keep of an outside-sourced draft waits, and what lets drafts through. */
    const val ONE_MAKER = "It read from outside the app, and every advisor here is of one maker: an outside-sourced draft needs two advisors of different makers to keep it. None is marked so while Reaching outside the app is Off in Settings › Ai"
    const val MOST_REASONS = 4
    const val REASON_CHARS = 300

    val SPEC = ToolSpec(
        TOOL,
        "Your verdict on the draft in the brief: keep it, undo it, or hold it for the person. One call; nothing else is yours to do.",
        schema {
            string("draft", "The draft's id, as the brief gives it", required = true)
            enum("verdict", "keep, undo or hold", listOf("keep", "undo", "hold"), required = true)
            integer("sure", "How sure you are, 1 (a guess) to 5 (certain)", required = true, min = 1, max = 5)
            strings("reasons", "Up to $MOST_REASONS reasons, each a sentence the person will read", required = true)
            strings("relied", "The run and proof ids from the brief your verdict rests on")
            objects("contradicts", "One answer for every item the brief lists under 'May contradict the person'") {
                string("id", "The item's id", required = true)
                enum("answer", "yes if the draft contradicts it, else no", listOf("yes", "no"), required = true)
            }
            enum("pick", "Only when the brief shows three drafts: the one to keep, or none", listOf("A", "B", "C", "none"))
        },
        ToolGroup.META,
        phase = 3,
    )

    /** What code checks a verdict against: the brief it was given. */
    data class Facts(
        val draft: String,
        /** The run refs (`run-N`) and proof ids the brief listed: [Verdict.relied] must name only these. */
        val refs: Set<String>,
        /** The conflict candidates' ids: every one answered, or the verdict is void. */
        val candidates: Set<String>,
        /** Whether a passing run on the draft settles a contradiction (H1). */
        val settled: Boolean,
    )

    /** The verdict [calls] (every call the keeper made to [TOOL], in order) come to under [facts]. */
    fun read(calls: List<JsonObject>, facts: Facts, keeper: Who = Who()): Verdict {
        fun hold(why: String) = Verdict(Outcome.HOLD, void = why, keeper = keeper)
        if (calls.isEmpty()) return hold(UNREAD)
        if (calls.size > 1) return hold("$UNREAD: it answered more than once")
        val c = calls.single()
        if (ToolArgs.string(c, "draft")?.trim() != facts.draft) return hold("$UNREAD: it named another draft")
        val outcome = when (ToolArgs.string(c, "verdict")?.trim()?.lowercase()) {
            "keep" -> Outcome.KEEP
            "undo" -> Outcome.UNDO
            "hold" -> Outcome.HOLD
            else -> return hold("$UNREAD: no verdict")
        }
        val sure = ToolArgs.int(c, "sure")?.takeIf { it in 1..5 } ?: return hold("$UNREAD: no sureness from 1 to 5")
        val reasons = ToolArgs.strings(c, "reasons").map { it.trim().take(REASON_CHARS) }.filter { it.isNotEmpty() }.take(MOST_REASONS)
        val relied = ToolArgs.strings(c, "relied").map { it.trim() }.filter { it.isNotEmpty() }
        val pick = ToolArgs.string(c, "pick")?.trim()?.uppercase().orEmpty()
        val said = Verdict(outcome, sure, reasons, relied, keeper = keeper, pick = pick)
        relied.firstOrNull { it !in facts.refs }?.let { return said.copy(outcome = Outcome.HOLD, void = "it relied on $it, which is not this draft's") }
        val answers = HashMap<String, Boolean>()
        ToolArgs.objects(c, "contradicts").forEach { o ->
            val id = ToolArgs.string(o, "id")?.trim() ?: return@forEach
            when (ToolArgs.string(o, "answer")?.trim()?.lowercase()) {
                "yes" -> answers[id] = true
                "no" -> answers[id] = false
            }
        }
        val answered = said.copy(contradicts = answers.filterKeys { it in facts.candidates })
        facts.candidates.firstOrNull { it !in answers }?.let { return answered.copy(outcome = Outcome.HOLD, void = "it did not say whether the draft contradicts $it") }
        // H1: a contradiction of the person's own words that no run settles is theirs to decide. No run of this version settles
        // one (`KeeperBrief` says so), so any "yes" holds — a keep or an undo alike: the person reads the conflict.
        if (answered.contradicts.values.any { it } && !facts.settled) {
            return answered.copy(outcome = Outcome.HOLD, void = "it contradicts the person's own words and no run settles it")
        }
        // A keep it is not sure of is a hold: its only way to be unsure.
        if (outcome == Outcome.KEEP && sure <= 2) return answered.copy(outcome = Outcome.HOLD, void = "a keep at sureness $sure is read as a hold")
        return answered
    }

    /**
     * Two keepers' verdicts on an outside-sourced draft (§5.4): both must keep; a split is a Hold (H2); any Hold holds; both
     * undo, it is undone. One keeper's verdict is itself, but for a Keep of a draft that read from [outside] the app: that takes
     * two of different makers ([KeeperPick]), and waits for the person where only one is set up.
     */
    fun combine(verdicts: List<Verdict>, outside: Boolean = false): Pair<Outcome, String> {
        if (verdicts.isEmpty()) return Outcome.HOLD to UNREAD
        if (verdicts.size == 1) return verdicts.single().let { if (outside && it.outcome == Outcome.KEEP) Outcome.HOLD to ONE_MAKER else it.outcome to it.void }
        val outcomes = verdicts.map { it.outcome }.toSet()
        return when {
            Outcome.HOLD in outcomes -> Outcome.HOLD to (verdicts.firstOrNull { it.void.isNotBlank() }?.void ?: "an advisor held it")
            outcomes.size > 1 -> Outcome.HOLD to "the two advisors split"
            else -> outcomes.single() to ""
        }
    }
}

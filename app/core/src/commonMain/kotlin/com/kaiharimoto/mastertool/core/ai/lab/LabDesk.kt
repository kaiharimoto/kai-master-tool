package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull

/**
 * `desk_lab` (`docs/harness/LAB.md` §8): the operator's one door into the harness lab — Claude's at kai's desk, never Ai's
 * (`AiTools` holds no such name, `LabLawTest`). The spec and the reading of its input are here, pure; the answers are the
 * operator's, over `Labs`.
 *
 * What it never does: pick for kai (kai's pick is kai's tap in Settings), change the budget (kai's, in Settings), judge as
 * anyone but "operator", show an arm's name before that pair's verdict is kept, or reach a deck's real stores.
 */
object LabDesk {
    const val NAME = "desk_lab"

    const val STATUS = "status"
    const val VARIANTS = "variants"
    const val WRITE_VARIANT = "write_variant"
    const val TRIALS = "trials"
    const val MAKE = "make"
    const val START = "start"
    const val STOP = "stop"
    const val RESULTS = "results"
    const val JUDGE_NEXT = "judge_next"
    const val JUDGE = "judge"
    const val DECIDE = "decide"

    val OPS = listOf(STATUS, VARIANTS, WRITE_VARIANT, TRIALS, MAKE, START, STOP, RESULTS, JUDGE_NEXT, JUDGE, DECIDE)

    /** What a verdict's side may be: the book shown Left or Right, or neither. */
    val SIDES = listOf("left", "right", "tie")

    val spec = ToolSpec(
        NAME,
        "The harness lab (A/B trials of Ai's own harness on kai's computer; docs/harness/LAB.md). op status: what runs, the day's " +
            "spend against kai's budget. variants: every variant, baseline first. write_variant: a variant from `text` (its JSON); " +
            "refused if invalid. trials: every trial with its runs. make: a trial (`trial` id, `deck`, `connection`, `arms` two " +
            "variant ids A then B, optional `repeats`, `intensity`, `judge`, `brief`, `focus_card`, `why`); its snapshot is taken " +
            "now. start / stop: a trial's runs, one trial at a time, never beside a crew, study or campaign, and never before kai " +
            "allows trials in Settings. results: a trial's paired reading and its runs; reading them ends your blind judging of that " +
            "trial, so while your readings are owed it needs unblind: true. judge_next: the next pair for you to judge blind, as two " +
            "books Left and Right (offset pages it); judge: your verdict on " +
            "it (`pair`, `ask`, `teaches` and `reads` each left, right or tie, `why`), kept once and never changed. decide: " +
            "adopt, reject or revert a variant on a named trial (`variant`, `decision`, `trial`, `evidence`); refused without kai's " +
            "pick for it. kai's pick and the budget are kai's alone, in Settings.",
        schema {
            enum("op", "What to do.", OPS, required = true)
            string("trial", "The trial's id (lower-case letters, digits and dashes).")
            string("text", "write_variant: the variant's JSON.")
            string("deck", "make: the deck's id.")
            string("connection", "make: the API connection the runs use (never a command-line app's).")
            strings("arms", "make: two variant ids, A then B.")
            integer("repeats", "make: pairs of runs (default 5).", min = 1, max = TrialPlan.MAX_REPEATS)
            enum("intensity", "make: the write run's intensity (default quick).", TuneIntensity.entries.map { it.id })
            string("judge", "make: the API connection that judges blind, or empty for none.")
            enum("brief", "make: what both arms are asked for (default the shipped brief).", LabBriefs.ALL)
            string("focus_card", "make, textbook brief: the card taught from zero; empty lets the writer choose.")
            strings("chapters", "make: the chapter each pair writes, by title (pair k writes the k-th, cycling): a trial of the guide's real chapters. Empty: the whole brief.")
            enum("start_from", "make: book (a read-only copy of the deck's own guide book, the default) or empty.", LabStart.ALL)
            string("why", "make: the gap it tests (docs/harness/AI-HARNESS.md). judge: your reason, a sentence or two.")
            boolean("unblind", "results: read the measures although your blind readings of this trial are still owed, giving them up.")
            integer("offset", "results, judge_next: where the next page starts, from the last page's footer.", min = 0)
            integer("pair", "judge: the pair judge_next gave.", min = 0)
            integer("ask", "judge: 1 or 2, as judge_next gave (each pair is asked twice, the sides swapped).", min = 1, max = 2)
            enum("teaches", "judge: which teaches better.", SIDES)
            enum("reads", "judge: which reads better.", SIDES)
            string("variant", "decide: the variant's id.")
            enum("decision", "decide: adopt, reject or revert.", listOf(VariantDecision.ADOPT, VariantDecision.REJECT, VariantDecision.REVERT))
            string("evidence", "decide: the reading's numbers and kai's pick, in a line.")
        },
        ToolGroup.APP, destructive = true,
    )

    sealed interface Command {
        data object Status : Command
        data object Variants : Command
        data class WriteVariant(val text: String) : Command
        data object Trials : Command
        data class Make(val plan: TrialPlan) : Command
        data class Start(val trial: String) : Command
        data object Stop : Command
        data class Results(val trial: String, val unblind: Boolean = false, val offset: Int = 0) : Command
        data class JudgeNext(val trial: String, val offset: Int = 0) : Command
        data class Judge(val trial: String, val pair: Int, val ask: Int, val teaches: String, val reads: String, val why: String) : Command
        data class Decide(val trial: String, val variant: String, val decision: String, val evidence: String) : Command
    }

    /** The input as a command, or why it is not one, in words. A plan is checked whole ([TrialPlan.problems]) before it is made. */
    fun read(input: JsonObject): Result<Command> = runCatching {
        fun str(k: String) = ToolArgs.string(input, k)?.trim().orEmpty()
        fun need(k: String): String = str(k).ifEmpty { throw IllegalArgumentException("$k is needed.") }
        fun int(k: String): Int? = (input[k] as? JsonPrimitive)?.longOrNull?.toInt()
        fun trial(): String = need("trial").also { require(TrialPlan.ID.matches(it)) { "trial: lower-case letters, digits and dashes." } }
        when (val op = str("op")) {
            STATUS -> Command.Status
            VARIANTS -> Command.Variants
            WRITE_VARIANT -> Command.WriteVariant(need("text"))
            TRIALS -> Command.Trials
            MAKE -> {
                val arms = ToolArgs.strings(input, "arms")
                val plan = TrialPlan(
                    id = trial(),
                    deckId = need("deck"),
                    connection = need("connection"),
                    intensity = str("intensity").ifEmpty { TuneIntensity.QUICK.id },
                    arms = arms,
                    repeats = int("repeats") ?: 5,
                    judge = str("judge"),
                    brief = str("brief").ifEmpty { LabBriefs.BASELINE },
                    focusCard = str("focus_card"),
                    why = need("why"),
                    startFrom = str("start_from").ifEmpty { LabStart.BOOK },
                    chapters = ToolArgs.strings(input, "chapters").map { it.trim() }.filter { it.isNotEmpty() },
                )
                val problems = plan.problems()
                require(problems.isEmpty()) { problems.joinToString(" ") }
                Command.Make(plan)
            }
            START -> Command.Start(trial())
            STOP -> Command.Stop
            RESULTS -> Command.Results(trial(), ToolArgs.bool(input, "unblind") == true, (int("offset") ?: 0).coerceAtLeast(0))
            JUDGE_NEXT -> Command.JudgeNext(trial(), (int("offset") ?: 0).coerceAtLeast(0))
            JUDGE -> {
                val pair = int("pair") ?: throw IllegalArgumentException("pair is needed.")
                val ask = int("ask") ?: throw IllegalArgumentException("ask is needed.")
                require(pair >= 0) { "pair: 0 or more." }
                require(ask in 1..2) { "ask: 1 or 2." }
                val teaches = need("teaches").also { require(it in SIDES) { "teaches: left, right or tie." } }
                val reads = need("reads").also { require(it in SIDES) { "reads: left, right or tie." } }
                Command.Judge(trial(), pair, ask, teaches, reads, str("why").take(LabJudge.WHY_MAX))
            }
            DECIDE -> {
                val decision = need("decision")
                require(decision in listOf(VariantDecision.ADOPT, VariantDecision.REJECT, VariantDecision.REVERT)) { "decision: adopt, reject or revert." }
                Command.Decide(trial(), need("variant"), decision, need("evidence"))
            }
            "" -> throw IllegalArgumentException("op is needed: one of ${OPS.joinToString()}.")
            else -> throw IllegalArgumentException("No op $op: one of ${OPS.joinToString()}.")
        }
    }

    /** Who a decision written through here is by: Claude, writing it down for kai (`VariantDecision.by`). */
    const val BY = "claude for kai"

    /** The lab's log line that Claude at the desk has read a trial's measures: its blind judging of that trial is over. */
    const val SEEN = "results-read"

    /** Why Claude may no longer judge [trial] blind, or null: it read the trial's measures ([SEEN] in [events]). */
    fun blindRefusal(events: List<LabEvent>, trial: String): String? =
        if (events.any { it.kind == SEEN && it.trial == trial }) "You read trial $trial's measures: a verdict now would not be blind. Its books wait for kai's pick and the API judge." else null

    /** How a lab op stands under the operator's lock: reads open, a stop narrows, the rest change things (and spend). */
    fun reads(op: String?): Boolean = op in setOf(STATUS, VARIANTS, TRIALS, RESULTS, JUDGE_NEXT)
}

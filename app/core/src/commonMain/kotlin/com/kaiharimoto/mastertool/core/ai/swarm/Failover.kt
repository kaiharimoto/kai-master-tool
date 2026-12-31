package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.web.Untrusted

/**
 * Provider handoff (Phase X, `X.md` §9): which step of a role's order a new unit starts on, and when a lane's connection is
 * out. **What moves is the unit, not the task**: a running task ends at its part boundary, its crew is cancelled, and the
 * unit starts again on the next step as a new crew with a handover brief built from durable state ([Handover]).
 */
object Failover {
    /** How long a limit is waited out before the lane moves on (`StudyRetry`'s waits past this). */
    const val PATIENCE_MS = 20L * 60_000L

    /** Why a connection is out. */
    enum class Out(val words: String) {
        LIMIT("its limit was waited out past ${PATIENCE_MS / 60_000} minutes"),
        SPENT("its budget reads spent"),
        KEY("its key was refused"),
        PERSON("you moved the order"),
        REFUSED("it refused what a unit asks of it");

        /** Whether only the person can end it: waiting mends neither a key nor an empty account. */
        val lasts: Boolean get() = this == KEY || this == SPENT
    }

    /** What a campaign's log says, once a cycle, of units that wait for the connections [out], by their names. */
    fun waits(out: List<Pair<String, Out>>): String = "units wait for a connection that is out: " + each(out)

    /** Why a unit is given up: [refused] would not do it, and each other one is [out] until the person sees to it. */
    fun nobody(refused: List<String>, out: List<Pair<String, Out>>): String =
        "$NOBODY. ${refused.joinToString(" and ")} refused it; " + each(out)

    /** How a unit's end begins that was given up so. */
    private const val NOBODY = "failed: no connection can do it now"

    /** Whether a unit that ended with [why] was given up for want of a connection: that says nothing of its part, though it may have been paid for. */
    fun gaveUp(why: String): Boolean = why.startsWith(NOBODY)

    /** Whether waiting alone brings none of [out], every connection a campaign has, back to its work: one of them needs the person. */
    fun stands(out: List<Out>): Boolean = out.any { it.lasts } && out.all { it.lasts || it == Out.REFUSED }

    /** What the person is told of [campaign] then, once a cycle. */
    fun standsNote(campaign: String, out: List<Pair<String, Out>>): String =
        "$campaign stands still, since no connection can do its work now: ${each(out)}. It goes on by itself once one can."

    private fun each(out: List<Pair<String, Out>>) = out.joinToString("; ") { (name, why) -> "$name, ${why.words}" }

    /** Whether a connection that has waited [waitedMs] on a limit, or whose budget or key failed, is out — and why. */
    fun out(waitedMs: Long, spent: Boolean, keyRefused: Boolean, person: Boolean = false): Out? = when {
        person -> Out.PERSON
        keyRefused -> Out.KEY
        spent -> Out.SPENT
        waitedMs >= PATIENCE_MS -> Out.LIMIT
        else -> null
    }

    /** One of this desk's connections as the order weighs it. */
    data class Conn(val id: String, val provider: String, val model: String)

    sealed interface Choice {
        /** Start on [step] (its index in the order), its connection [conn]; [skipped] says what was passed over and why. */
        data class On(val index: Int, val step: RouteStep, val conn: Conn, val skipped: List<String>) : Choice

        /** No step can run it now: the unit waits, and [why] is said. */
        data class Wait(val why: String, val skipped: List<String>) : Choice
    }

    /**
     * The first step of [order] a unit can start on: its connection set up here ([connections]), not [out], allowed what the
     * unit needs under the stricter of the route's and the panel's ceiling ([allows]), and never Codex for [blind] work.
     * "Coming back": with a higher step answering again, a new unit starts there — the order is always read from the top.
     */
    fun choose(order: List<RouteStep>, connections: List<Conn>, out: Set<String>, blind: Boolean, allows: (Conn) -> Boolean = { true }): Choice {
        val skipped = ArrayList<String>()
        order.forEachIndexed { i, step ->
            val c = connections.firstOrNull { it.id == step.connection }
            when {
                c == null -> skipped += "step ${i + 1}: its connection is not set up on this desk"
                c.id in out -> skipped += "step ${i + 1}: ${c.id} is out"
                blind && BlindWork.refusal(c.provider, "x") != null -> skipped += "step ${i + 1}: blind work never runs on Codex"
                !allows(c) -> skipped += "step ${i + 1}: its ceiling does not allow what the unit needs"
                else -> return Choice.On(i, step, if (step.model.isNotBlank()) c.copy(model = step.model) else c, skipped)
            }
        }
        return Choice.Wait(if (order.isEmpty()) "no failover order is set for this role" else "every step of the order is out or not allowed", skipped)
    }
}

/**
 * The handover brief (`X.md` §9): **code's**, built from durable state alone — the unit's own brief, the drafts it saved
 * (ids and titles), the checks that ran and their results, and what the unit kind still requires. No transcript, and no
 * summary by the old model: a unit keeps its work as drafts as it goes, or loses it.
 */
object Handover {
    fun brief(unitBrief: String, drafts: List<Draft>, required: String, from: String, why: String): String = buildString {
        append(unitBrief.trim()).append("\n\n")
        append("## Taken over\n")
        append("This unit began on another connection ($from) and moved here because $why. Go on from what it saved; ")
        append("nothing else of its work exists.\n")
        val ops = drafts.flatMap { d -> d.ops.map { d to it } }
        if (ops.isEmpty()) {
            append("It saved no drafts.\n")
        } else {
            append("\n### Drafts it saved\n")
            // Their titles are a model's words: one line each, inside the envelope (the X.2 review).
            val lines = ops.joinToString("\n") { (d, op) ->
                val title = DraftCodec.play(op.after)?.title.orEmpty().replace('\n', ' ').replace('\r', ' ').take(120)
                val ran = d.runs.filter { it.key == op.id }
                val runs = if (ran.isEmpty()) "not checked" else ran.joinToString { "${it.kind} ${if (it.ok) "passed" else "failed"}" }
                "- ${op.id}: $title — $runs"
            }
            append(Untrusted.wrap("the drafts this unit saved", lines)).append("\n")
        }
        if (required.isNotBlank()) append("\n### Still required\n").append(required.trim()).append("\n")
    }
}

/**
 * The advisor's backlog (`X.md` §5.4): drafts waiting for a keeper. Past the campaign's [Campaign.keepBacklog] no writing
 * unit starts, and the lanes go to engine units, which need no model. **Nothing is ever kept by time or by count**: a
 * waiting draft is only ever settled by a keeper or the person.
 */
object Backlog {
    fun waiting(drafts: List<Draft>): Int =
        drafts.count { it.state == DraftState.WAITING || it.state == DraftState.AWAITING_KEEPER }

    /** Whether a writing unit may start now. */
    fun writingAllowed(waiting: Int, campaign: Campaign): Boolean = waiting < campaign.keepBacklog

    /** The words the progress chapter says while the advisor is out. */
    fun words(waiting: Int, connection: String): String = "the advisor is waiting on $connection; $waiting draft${if (waiting == 1) "" else "s"} wait"
}

/**
 * The drafts held for the person (`X.md` §5.4). Once [MOST] of them wait, whatever held each, it is told, once a spell, and the
 * campaign goes on meanwhile (kai, 28 December 2026): nothing is held back by it, and **nothing is ever kept or thrown away for
 * it**. What keeps a night from writing the same thing again is [Rests].
 */
object ForReview {
    const val MOST = 20

    fun held(drafts: List<Draft>): Int = drafts.count { it.state == DraftState.HELD }

    fun full(held: Int): Boolean = held >= MOST

    /** What a campaign in [state] says beside it; empty while fewer wait, or it is paused or stopped. */
    fun words(state: String, held: Int): String = if (state == Campaign.RUNNING && full(held)) "Waiting for you: $held drafts to review" else ""

    /** The line its log takes now: it begins to wait, or goes on; null when that is said already, so it is told once a spell. */
    fun turn(log: List<CampaignEntry>, held: Int): String? {
        val waits = log.lastOrNull { it.kind == CampaignKinds.REVIEW_WAITS || it.kind == CampaignKinds.REVIEW_OVER }?.kind == CampaignKinds.REVIEW_WAITS
        return if (full(held) == waits) null else if (waits) CampaignKinds.REVIEW_OVER else CampaignKinds.REVIEW_WAITS
    }
}

/**
 * The daily line (D8, `X.md` §6): a reading of a day's spend that **only warns** — nothing in it pauses or stops a campaign.
 * A call that could not be priced is said as "plus unpriced calls on <connection>", never guessed.
 */
object WarnLine {
    data class Reading(val day: String, val dollars: Double, val line: Double, val unpriced: Set<String>) {
        val over: Boolean get() = dollars > line
    }

    fun read(view: CampaignView, day: String, line: Double): Reading = Reading(day, view.spent[day] ?: 0.0, line, view.unpriced[day].orEmpty())

    fun words(r: Reading): String {
        val d = "$" + ((r.dollars * 100).toLong() / 100.0).let { if (it == it.toLong().toDouble()) it.toLong().toString() else it.toString() }
        val l = "$" + r.line.toLong()
        val head = if (r.over) "Today: $d, over your $l line" else "Today: $d of your $l line"
        return head + if (r.unpriced.isNotEmpty()) ", plus unpriced calls on ${r.unpriced.sorted().joinToString()}" else ""
    }

    /** Whether to send the day's one notice: over the line and not yet said today. */
    fun notify(r: Reading, view: CampaignView): Boolean = r.over && r.day !in view.warned
}

/**
 * At launch (`X.md` §9, §11): each unit the log leaves running either goes on where it was — its own crew, on its own
 * connection, still set up — or is cancelled and queued again. **A unit never runs twice**: only this decides, and only
 * `Swarms.restore` calls `Crews.resume`.
 */
object SwarmRestore {
    enum class Decision { RESUME, REQUEUE }

    fun decide(unit: UnitView, campaign: CampaignView, connections: Set<String>, crewResumable: Boolean): Decision = when {
        campaign.state != Campaign.RUNNING -> Decision.REQUEUE
        unit.state != UnitView.RUNNING -> Decision.REQUEUE
        unit.connection !in connections -> Decision.REQUEUE
        !crewResumable -> Decision.REQUEUE
        else -> Decision.RESUME
    }
}

package com.kaiharimoto.mastertool.core.ai.swarm.measure

import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import kotlinx.serialization.json.JsonObject

/**
 * Three-way drafting (Phase X, `X.md` §15): for a target the person marked DEEPER or PRIORITY, every matchup study of a
 * field deck above a tenth of the field, and any draft a single keeper held — three writers on three steps of the failover
 * order, each its own crew, none seeing another's draft. Each goes through the gates alone; the survivors reach the keeper
 * in one brief, labelled A, B, C in an order code shuffles, writers' names withheld. A merge is not a verdict: `none` with
 * reasons queues one worker to write a merged draft, which enters the pipeline as new.
 */
object ThreeWay {
    /**
     * **Switched off this release** (the X.5 review): built, but its pick never reached the advisor as one draft, and its
     * brief skipped the safeguards of a single draft's. Off, every unit is the ordinary single unit judged by `judgeNow`;
     * fixed and switched on in the next patch. Every entry reads it ([wanted], and the desk's own entries).
     */
    const val ENABLED = false

    const val SHARE = 0.10
    val LABELS = listOf("A", "B", "C")

    /** Whether a unit on [part] goes three ways: never while [ENABLED] is off. */
    fun wanted(mark: String?, matchupShare: Double?, heldBySingle: Boolean, enabled: Boolean = ENABLED): Boolean =
        enabled && (mark == "DEEPER" || mark == "PRIORITY" || (matchupShare != null && matchupShare > SHARE) || heldBySingle)

    /** [drafts] labelled in an order [seed] shuffles. */
    fun labelled(drafts: List<Draft>, seed: Long): List<Pair<String, Draft>> {
        var s = if (seed == 0L) 1L else seed
        val a = drafts.take(LABELS.size).toMutableList()
        for (i in a.indices.reversed()) {
            s = s xor (s shl 13); s = s xor (s ushr 7); s = s xor (s shl 17)
            val j = ((s ushr 1) % (i + 1)).toInt()
            val t = a[i]; a[i] = a[j]; a[j] = t
        }
        return a.mapIndexed { i, d -> LABELS[i] to d }
    }

    /** The keeper's brief for a three-way pick: each draft by its label, its ops and runs, its writer never named. */
    fun brief(labelled: List<Pair<String, Draft>>, unitBrief: String): String = buildString {
        append("# Three drafts of one piece of work\n")
        append("The unit's job (the app's words): $unitBrief\n")
        append("Three writers drafted it apart; their names are withheld. Pick the one to keep, or none.\n\n")
        labelled.forEach { (label, d) ->
            append("## Draft $label\n")
            d.ops.forEach { op -> DraftCodec.play(op.after)?.let { append(PlaybookSearch.render(it)).append("\n\n") } }
            append("Runs: ").append(if (d.runs.isEmpty()) "none" else d.runs.joinToString { "${it.ref} ${if (it.ok) "passed" else "failed"}" }).append("\n\n")
        }
        append("Answer with one call of ${KeeperVerdict.TOOL}, naming the draft as `pick`.\n")
    }

    /** What the keeper picked: a label among [labelled], `none`, or null (unreadable: a Hold). */
    fun pick(call: JsonObject?, labelled: List<Pair<String, Draft>>): String? {
        val p = call?.let { ToolArgs.string(it, "pick") }?.trim()?.uppercase() ?: return null
        return if (p == "NONE" || labelled.any { it.first == p }) p else null
    }

    /** The writers never saw each other: no draft read another's ids, and each is its own unit. */
    fun apart(drafts: List<Draft>): Boolean {
        fun own(d: Draft) = d.ops.map { "p:${it.id}" }.toSet() + d.id
        return drafts.map { it.unit }.toSet().size == drafts.size &&
            drafts.all { d -> drafts.filter { it !== d }.none { other -> d.read.any { it in own(other) } } }
    }
}

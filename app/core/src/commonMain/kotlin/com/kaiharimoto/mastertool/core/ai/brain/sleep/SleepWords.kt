package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.providers.Prices

/** A sleep in words, for its review (W.3a): what it measured before and after, and each change. */
object SleepWords {
    fun summary(r: SleepRecord): String {
        val passing = r.ops.count { it.status != SleepOp.REFUSED }
        val refused = r.ops.count { it.status == SleepOp.REFUSED }
        return buildString {
            append("Sleep ${r.n}: ")
            if (r.ops.isEmpty()) append("nothing to tidy. ")
            else append("$passing change${if (passing == 1) "" else "s"} to review" + (if (refused > 0) ", $refused refused by the checks" else "") + ". ")
            append("With every one kept: recall at the table ${r.after.table} of ${r.probes.table.size} (before ${r.before.table}), ")
            append("in chat ${r.after.chat} of ${r.probes.chat.size} (before ${r.before.chat}); ")
            append("entries ${r.before.entries} → ${r.after.entries}, in view ${r.before.warm} → ${r.after.warm}.")
            if (r.level == SleepRecord.STANDARD) {
                append(" ${r.aiShown} shown to Ai" + (if (r.notReached > 0) ", ${r.notReached} not reached in its minutes" else "") + "; ")
                append(if (r.costUnknown) "its cost is not known at list prices." else "Ai's part cost ≈ ${Prices.dollars(r.spent)} at list prices.")
            }
            if (r.level == SleepRecord.DEEP) {
                val a = r.answers
                append(" ")
                append(
                    when {
                        a != null -> SleepAnswers.words(a)
                        r.batch.isNotEmpty() -> "Waiting for the batch of ${SleepAnswers.calls(r.questions.size)} answers (up to a day); Ai's ops wait with it."
                        else -> "The answers did not come back."
                    },
                )
                r.estimate?.let { append(" Said before it began: ≈ ${Prices.dollars(it)}.") }
            }
            if (r.examBefore.isNotEmpty()) append(" The deck's exam when it began: ${r.examBefore}.")
            if (r.rechecked.isNotEmpty()) append(" Ran ${r.rechecked.size} stale item${if (r.rechecked.size == 1) "" else "s"} again" + (if (r.recheckLeft > 0) "; ${r.recheckLeft} lines wait for the next sleep." else "."))
        }
    }

    fun op(op: SleepOp): String = when (op.kind) {
        SleepOp.MERGE -> (if (op.by == SleepOp.AI) "Ai: " else "") + "One entry: ${op.ids.joinToString(", ") { it.removePrefix("p:") }} — ${op.why}" +
            (op.content?.let { "\nAs: ${it.title}" + if (it.body.isNotBlank()) " — ${it.body.take(300)}" else "" } ?: "")
        SleepOp.REWORD -> "Ai: reword ${op.ids.joinToString { it.removePrefix("p:") }} — ${op.why}\nAs: ${op.content?.title.orEmpty()}"
        SleepOp.DISTIL -> "Ai: ${op.guideBefore.size} guide entries as ${op.guideAfter.size} — ${op.why}\n" + op.guideAfter.joinToString("\n") { "• " + it.take(200) }
        SleepOp.RESTATE -> "Ran ${op.ids.joinToString { it.removePrefix("p:") }} (${op.before.firstOrNull()?.title ?: ""}) again — ${op.why}"
        SleepOp.COOL -> "Cool ${op.ids.joinToString { it.removePrefix("p:") }} (${op.before.firstOrNull()?.title ?: ""}) — ${op.why}"
        else -> op.why
    }

    fun status(op: SleepOp): String = when (op.status) {
        SleepOp.KEPT -> "kept"
        SleepOp.UNDONE -> "undone"
        SleepOp.REFUSED -> "refused"
        else -> "to review"
    }
}

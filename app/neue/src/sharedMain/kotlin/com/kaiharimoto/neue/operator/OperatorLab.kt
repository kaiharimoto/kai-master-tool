package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabDesk
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.VariantDecision
import com.kaiharimoto.mastertool.core.operator.OperatorPaging
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.lab.Labs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import java.time.Instant
import java.time.ZoneId

/**
 * `desk_lab` (`docs/harness/LAB.md` §8): Claude at the desk's one door into the harness lab, over the app's own [Labs]. What it
 * never does is the lab's law and is not here to do: kai's pick (kai's tap in Settings), the budget and kai's yes to trials
 * (Settings alone; `desk_set_prefs` refuses `lab`), or a verdict that is not blind — the arms of a pair are named only once
 * Claude's verdict on it is kept, and once Claude has read a trial's measures it judges that trial no more.
 */
internal class OperatorLab(
    private val h: NeueHolders,
    private val labsOf: () -> Labs = { h.lab },
    private val onMain: suspend (suspend () -> Operated) -> Operated,
) {
    private val labs: Labs get() = labsOf()

    suspend fun run(input: JsonObject): Operated {
        if (!OperatorPlatform.available) return Operated("The harness lab is the desk's alone.", true)
        val command = LabDesk.read(input).getOrElse { return Operated(it.message ?: "Not read.", true) }
        return when (command) {
            LabDesk.Command.Status -> Operated(status())
            LabDesk.Command.Variants -> Operated(
                labs.variants().joinToString("\n") { v ->
                    "${v.id}${v.gap.takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""}${if (v.isBaseline) " · the shipped harness" else ""}" +
                        v.note.takeIf { it.isNotBlank() }?.let { "\n  $it" }.orEmpty()
                },
            )
            is LabDesk.Command.WriteVariant -> labs.saveVariant(command.text).fold(
                { Operated("Kept variant ${it.id}.") },
                { Operated("Not kept: ${it.message}", true) },
            )
            LabDesk.Command.Trials -> Operated(trials().ifBlank { "No trials yet." })
            is LabDesk.Command.Make -> onMain {
                labs.make(command.plan).fold(
                    { p ->
                        Operated(
                            "Made trial ${p.id}: ${p.arms.joinToString(" against ")}, ${p.repeats} pairs, ${p.intensity}, brief ${p.brief}, " +
                                "on ${p.connection} (${p.model}); its snapshot of “${p.deckName}” is taken. " +
                                if (h.neue.prefs.lab.allowed) "start runs it." else "It runs once kai allows trials in Settings › The harness lab.",
                        )
                    },
                    { Operated("Not made: ${it.message}", true) },
                )
            }
            is LabDesk.Command.Start -> onMain {
                labs.start(command.trial)?.let { Operated(it, true) } ?: Operated("Started trial ${command.trial}: its runs go one at a time, in the background. status says where it is.")
            }
            LabDesk.Command.Stop -> onMain {
                if (!labs.busyRunning) Operated("Nothing of the lab is running.")
                else { labs.stop(); Operated("Stopped: the run under way is kept as stopped, and the trial carries on from its next run when started again.") }
            }
            is LabDesk.Command.Results -> results(command)
            is LabDesk.Command.JudgeNext -> judgeNext(command)
            is LabDesk.Command.Judge -> judge(command)
            is LabDesk.Command.Decide -> {
                val refused = withContext(Dispatchers.IO) {
                    labs.decide(VariantDecision(0, command.variant, command.decision, command.trial, command.evidence, LabDesk.BY))
                }
                refused?.let { Operated("Not written: $it", true) }
                    ?: Operated("Written down for kai: ${command.decision} ${command.variant}, on trial ${command.trial}. Shipping it is a change to the app's code, with its own tests and release, never a variant file loaded.")
            }
        }
    }

    private fun status(): String = buildString {
        appendLine(labs.status())
        append(if (h.neue.prefs.lab.allowed) "kai allows trials on this computer." else LabBudget.NOT_ALLOWED)
    }

    private fun trials(): String = labs.trials().joinToString("\n") { t ->
        val runs = labs.runs(t.id)
        val made = if (t.created > 0) Instant.ofEpochMilli(t.created).atZone(ZoneId.systemDefault()).toLocalDate().toString() else "?"
        "${t.id} · ${t.arms.joinToString(" against ")} · ${t.repeats} pairs · ${t.intensity} · brief ${t.brief} · made $made · " +
            "${runs.count { it.first.counts }} of ${t.repeats * 2} runs counted · ${labs.toPick(t.id).size} pairs for kai · ${t.why}"
    }

    /** A trial's reading and its runs. Read while Claude's blind readings are owed only with unblind, which ends them. */
    private suspend fun results(c: LabDesk.Command.Results): Operated = withContext(Dispatchers.IO) {
        labs.trial(c.trial) ?: return@withContext Operated("No trial ${c.trial}.", true)
        val owed = LabDesk.blindRefusal(labs.events(), c.trial) == null && labs.operatorNext(c.trial) != null
        if (owed && !c.unblind) {
            return@withContext Operated(
                "Your blind readings of trial ${c.trial} are still owed: judge them first (judge_next), or pass unblind: true to read the " +
                    "measures now and give up judging this trial.",
                true,
            )
        }
        labs.seen(c.trial)
        val reading = labs.reading(c.trial)
        val text = buildString {
            reading?.words()?.forEach { appendLine(it) } ?: appendLine("No reading yet: no pair has both its runs.")
            appendLine()
            appendLine("Runs:")
            labs.runs(c.trial).forEach { (r, m) ->
                appendLine(
                    "${r.seq.toString().padStart(2, '0')} ${r.arm} (pair ${r.pair}): ${r.end}${r.why.takeIf { it.isNotBlank() }?.let { " — $it" } ?: ""} · " +
                        "${r.rounds} rounds · ${LabBudget.tokens(r.usage)} tokens · ${r.cents?.let { "%.2f".format(it / 100) } ?: "?"} dollars · " +
                        "first chapter in round ${r.firstChapterRound.takeIf { it > 0 } ?: "—"} · ${m?.chaptersWritten ?: 0} chapters",
                )
            }
        }.trim()
        Operated(OperatorPaging.page(text, c.offset, more = "offset"))
    }

    /** The next pair owed, as two books by side alone; the arms stay withheld until the verdict is kept. */
    private suspend fun judgeNext(c: LabDesk.Command.JudgeNext): Operated = withContext(Dispatchers.IO) {
        labs.trial(c.trial) ?: return@withContext Operated("No trial ${c.trial}.", true)
        LabDesk.blindRefusal(labs.events(), c.trial)?.let { return@withContext Operated(it, true) }
        val ask = labs.operatorNext(c.trial) ?: return@withContext Operated("Nothing owed on trial ${c.trial}: every counted pair has both your readings, or no pair has both its runs yet.")
        val text = buildString {
            appendLine("Trial ${c.trial}, pair ${ask.pair}, reading ${ask.ask} of 2. Which book teaches better, and which reads better? Answer with judge (pair ${ask.pair}, ask ${ask.ask}, teaches and reads each left, right or tie, and why). Sides only: which arm wrote which is said once your verdict is kept.")
            appendLine()
            appendLine(LabJudge.INSTRUCTIONS.substringBefore("Answer with one line"))
            appendLine("The deck — Main: ${ask.deck.main.joinToString()}")
            if (ask.deck.extra.isNotEmpty()) appendLine("Extra: ${ask.deck.extra.joinToString()}")
            if (ask.deck.side.isNotEmpty()) appendLine("Side: ${ask.deck.side.joinToString()}")
            appendLine()
            appendLine("===== LEFT =====")
            appendLine(ask.left)
            appendLine()
            appendLine("===== RIGHT =====")
            append(ask.right)
        }
        Operated(OperatorPaging.page(text, c.offset, more = "offset"))
    }

    private suspend fun judge(c: LabDesk.Command.Judge): Operated = withContext(Dispatchers.IO) {
        LabDesk.blindRefusal(labs.events(), c.trial)?.let { return@withContext Operated(it, true) }
        val owed = labs.operatorNext(c.trial)
        if (owed == null || owed.pair != c.pair || owed.ask != c.ask) {
            return@withContext Operated("The reading owed is ${owed?.let { "pair ${it.pair}, ask ${it.ask}" } ?: "none"}: judge what judge_next handed over, in its order.", true)
        }
        labs.operatorVerdict(c.trial, c.pair, c.ask, c.teaches, c.reads, c.why)?.let { return@withContext Operated(it, true) }
        val kept = labs.operatorVerdicts(c.trial).last { it.pair == c.pair && it.ask == c.ask }
        Operated("Kept, never to change. Left was ${kept.left.substringAfter('-')}, Right was ${kept.right.substringAfter('-')}.")
    }
}

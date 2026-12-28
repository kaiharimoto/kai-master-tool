package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.lab.HarnessVariant
import com.kaiharimoto.mastertool.core.ai.lab.LabBriefs
import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabFacts
import com.kaiharimoto.mastertool.core.ai.lab.LabHistory
import com.kaiharimoto.mastertool.core.ai.lab.LabWire
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.LabPrompt
import com.kaiharimoto.mastertool.core.ai.lab.LabSnapshot
import com.kaiharimoto.mastertool.core.ai.lab.LabTools
import com.kaiharimoto.mastertool.core.ai.lab.LabVerify
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.tracedFor
import kotlinx.coroutines.CancellationException

/**
 * One run of one arm (`docs/harness/LAB.md` §4): the shipped write run rebuilt from the trial's snapshot, with the arm's
 * variant applied only here — the prompt's sections, the skills' words, the tools, the loop's numbers and the lab's named
 * behaviours — on a backend of its own, closed after, answered by [LabHost], traced (`tracedFor`, mode "lab"). It stops at the
 * run's budget, and is void when another of Ai's runs starts beside it ([stillAlone]).
 */
internal class LabRun(
    private val h: NeueHolders,
    private val plan: TrialPlan,
    private val snap: LabSnapshot,
    private val variant: HarnessVariant,
    private val connection: AiConnection,
    private val pair: Int,
    private val seq: Int,
    /** Writes the run's book and notes to its folder as they change. */
    private val save: suspend (GuideBook, String) -> Unit,
    /** Why the run must stop now because something else of Ai's started, or null. */
    private val stillAlone: () -> String?,
    /** A backend for the connection: `newBackend` in the app, a scripted model in a test. */
    private val make: (AiConnection, Boolean) -> ModelBackend,
    private val close: (ModelBackend) -> Unit,
) {
    /** The run's own turns, for its record and its transcript. */
    val turns = mutableListOf<ChatTurn>()
    lateinit var host: LabHost
        private set

    private class Stop(val end: String, val why: String) : Exception(why)

    suspend fun run(): RunRecord {
        val started = System.currentTimeMillis()
        val intensity = TuneIntensity.of(variant.loop.intensity ?: plan.intensity)
        val shippedSkills = snap.skills.map { it.skill() }
        val skills = LabPrompt.skills(variant, shippedSkills)
        val system = LabPrompt.apply(variant, snap.shippedPrompt(Skills.index(shippedSkills)), skills)
        val startBook = snap.book?.let(GuideBook::read) ?: GuideBook(snap.deckName)
        val facts = if (variant.loop.factsUpFront) LabFacts.lines(snap.main) else ""
        // The trial's brief (the shipped one, or the textbook kai asked for), the same for both arms; an arm may add words after it.
        // A trial of chapters (kai, 2026-12-08): this pair writes its one chapter of the guide; else the trial's whole brief.
        val brief = (plan.chapterOf(pair)?.let { LabBriefs.chapter(it, snap.deckName, snap.book?.let(GuideBook::read)) }
            ?: LabBriefs.of(plan.brief, snap.deckName, intensity, snap.book?.let(GuideBook::read), plan.focusCard)) + (variant.brief?.let { "\n\n$it" } ?: "")
        turns += ChatTurn.user(brief, snap.context() + if (facts.isEmpty()) "" else "\n\n$facts", started)
        host = LabHost(h, snap, skills, variant.loop.partialChapters, listOfNotNull(facts.takeIf { it.isNotEmpty() }), { turns.toList() }, save, startBook)
        val shipped = snap.tools.mapNotNull(AiTools::named)
        val tools = LabTools.offered(shipped, variant) { n -> AiTools.named(n)?.takeIf { ToolTiers.offered(listOf(it), h.ai.prefs, connection).isNotEmpty() } }
        val steps = (variant.loop.maxSteps ?: (intensity.steps * 2)).coerceIn(1, LabBudget.MAX_ROUNDS)
        val effort = variant.loop.effort ?: intensity.effort
        val runId = "lab-${plan.id}-${seq.toString().padStart(2, '0')}-${variant.id}"
        var usage = Usage()
        var served = ""
        var end = ""
        var why = ""
        var verified = false
        var firstChapter = 0
        // H10: an arm's own effort reaches DeepSeek in a lab run; the baseline sends what a shipped run sends.
        val model = make(connection, LabWire.sendsEffort(connection.baseUrl, variant.loop.effort))
        try {
            suspend fun loop(history: List<ChatTurn>, used: Int) {
                // Called once at the top of each round: H3's clearing, then H13's count of the rounds left.
                var step = used
                val edit: (List<ChatTurn>) -> List<ChatTurn> = { t ->
                    val left = steps - step++
                    val cleared = if (variant.loop.clearWritten) LabHistory.clearWritten(t) else t
                    if (left <= variant.loop.stepsLeft) LabHistory.stepsLeft(cleared, left) else cleared
                }
                val shorten = edit.takeIf { variant.loop.clearWritten || variant.loop.stepsLeft > 0 }
                val loop = AgentLoop(
                    model, host, maxSteps = (steps - used).coerceAtLeast(1), now = System::currentTimeMillis, budget = snap.window,
                    resultCap = variant.loop.resultCap ?: Compaction.RESULT_CAP,
                    pruneAt = variant.loop.pruneAt ?: AgentLoop.PRUNE_AT,
                    pruneKeep = variant.loop.pruneKeep ?: AgentLoop.PRUNE_KEEP,
                    pruneTo = variant.loop.pruneTo ?: Compaction.PRUNED,
                    shorten = shorten,
                )
                loop.run(TurnRequest(system, history, tools, connection.model, effort))
                    .tracedFor(h.ai, "lab", runId, connection)
                    .collect { e ->
                        when (e) {
                            is AgentEvent.Appended -> turns += e.turn
                            is AgentEvent.Round -> {
                                usage += e.usage
                                rounds++
                                if (e.served.isNotBlank()) served = e.served
                                // What it may spend is read anew: the person may have lowered it since, or allowed no more trials (B1336).
                                val now = h.neue.prefs.lab
                                (LabBudget.stopRefusal(now, usage, cents(usage, served)) ?: LabBudget.NOT_ALLOWED.takeIf { !now.allowed })?.let { throw Stop(RunRecord.BUDGET, it) }
                                stillAlone()?.let { throw Stop(RunRecord.VOID, it) }
                            }
                            // The round the first chapter was kept in: how long the run read before it wrote.
                            is AgentEvent.ToolDone -> if (firstChapter == 0 && !e.result.isError && e.result.content.startsWith("Kept ") &&
                                host.calls[e.result.id]?.action == "write_chapter"
                            ) firstChapter = rounds
                            is AgentEvent.Done -> {
                                if (e.served.isNotBlank()) served = e.served
                                end = if (e.outOfSteps) RunRecord.OUT_OF_STEPS else RunRecord.DONE
                            }
                            is AgentEvent.Failed -> {
                                // Asked no more is not failed: the run is made again when its model may be asked.
                                end = if (HeldBackend.ends(e.message)) RunRecord.VOID else RunRecord.FAILED
                                why = e.message.take(300)
                            }
                            else -> Unit
                        }
                    }
            }
            loop(turns.toList(), 0)
            // H6: once, when it would end, what the book still lacks — the app's checklist, as the next message.
            if (end == RunRecord.DONE && variant.loop.verify && rounds < steps) {
                LabVerify.checklist(host.book, snap.deck, snap.field, intensity.id)?.let { list ->
                    verified = true
                    turns += ChatTurn.user(list, at = System.currentTimeMillis())
                    loop(turns.toList(), rounds)
                }
            }
        } catch (s: Stop) {
            end = s.end
            why = s.why
        } catch (c: CancellationException) {
            end = RunRecord.STOPPED
            why = "stopped"
            throw c
        } finally {
            close(model)
            record = RunRecord(
                trial = plan.id, arm = variant.id, pair = pair, seq = seq, connection = connection.id, model = connection.model, served = served,
                started = started, ended = System.currentTimeMillis(), end = end.ifEmpty { RunRecord.FAILED }, why = why,
                usage = usage, rounds = rounds, cents = cents(usage, served), calls = host.calls.values.toList(), deckPrint = snap.deckPrint,
                verified = verified, cacheShare = if (usage.read > 0) usage.cacheRead.toDouble() / usage.read else 0.0,
                firstChapterRound = firstChapter,
            )
        }
        return record
    }

    /** Rounds made so far. */
    private var rounds = 0

    /** The run's record once it has ended, however it ended (a Stop included). */
    lateinit var record: RunRecord
        private set

    private fun cents(u: Usage, served: String): Double? =
        (Prices.of(connection, served.ifBlank { connection.model }) ?: Prices.of(connection))?.let { Prices.cost(it, u) * 100 }

    companion object {
        /**
         * The blind judge's reading of two books, in the order given: for each question the arm whose book it chose (or "tie"), its
         * words, what it spent. A backend of its own, no tools, one round, traced (mode "lab-judge").
         */
        suspend fun judge(
            h: NeueHolders,
            judge: AiConnection,
            snap: LabSnapshot,
            first: Pair<String, GuideBook>,
            second: Pair<String, GuideBook>,
            session: String,
            make: (AiConnection, Boolean) -> ModelBackend,
            close: (ModelBackend) -> Unit,
        ): JudgeAnswer {
            val model = make(judge, false)
            var said = ""
            var spent = Usage()
            var gone: String? = null
            try {
                AgentLoop(model, ToolRunner { c -> Part.ToolResult(c.id, c.name, "No tools here.", isError = true) }, maxSteps = 1, now = System::currentTimeMillis)
                    .run(TurnRequest(LabJudge.INSTRUCTIONS, listOf(ChatTurn.user(LabJudge.brief(snap.deck, first.second, second.second))), emptyList(), judge.model))
                    .tracedFor(h.ai, "lab-judge", session, judge)
                    .collect { e ->
                        when (e) {
                            is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                            is AgentEvent.Done -> spent = e.usage
                            is AgentEvent.Failed -> if (HeldBackend.ends(e.message)) gone = e.message
                            else -> Unit
                        }
                    }
            } finally {
                close(model)
            }
            return JudgeAnswer(
                LabJudge.winner(LabJudge.verdict(said, "teaches"), first.first, second.first),
                LabJudge.winner(LabJudge.verdict(said, "reads"), first.first, second.first),
                said.take(600),
                spent,
                gone,
            )
        }

        /** A judge's reading of one order: the arm that teaches better and the one that reads better (or "tie"; null: unsaid). [gone]: why it may be asked no more. */
        data class JudgeAnswer(val teaches: String?, val reads: String?, val why: String, val usage: Usage, val gone: String? = null)
    }
}

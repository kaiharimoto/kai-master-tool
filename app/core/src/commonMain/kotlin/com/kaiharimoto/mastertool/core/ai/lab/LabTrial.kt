package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * A trial (`docs/harness/LAB.md` §4): two arms of the same task, on the same copy of the deck, the same connection and model,
 * under the same budget, [repeats] runs an arm, interleaved A B B A so a drift over the hours (the provider's load, its
 * cache) falls on both arms alike. Pair k is the k-th run of each arm.
 */
@Serializable
data class TrialPlan(
    val id: String,
    /** The task measured: "guide" (writing the reader's guide) for now. */
    val task: String = GUIDE,
    val deckId: String,
    val deckName: String = "",
    /** The connection's id and model, as the panel had them when the trial was made. */
    val connection: String,
    val model: String = "",
    val intensity: String = TuneIntensity.QUICK.id,
    /** The two variants' ids: A first. */
    val arms: List<String>,
    val repeats: Int = 5,
    val created: Long = 0,
    /** For the sides kai's pick shows and the judge's order: fixed when the trial is made. */
    val seed: Long = 0,
    /**
     * The connection that reads the books blind, or empty for none. The writer's own connection may judge too (kai has one API
     * connection): its verdicts are then marked weak ([judgeWeak]) and read apart. Claude at the desk judges as "operator".
     */
    val judge: String = "",
    /** What the writer is asked for: [LabBriefs.BASELINE] (the shipped write brief) or [LabBriefs.TEXTBOOK]. */
    val brief: String = LabBriefs.BASELINE,
    /** The textbook brief's card taught from zero; empty lets the writer choose the deck's hardest to use well. Kept on the desk. */
    val focusCard: String = "",
    /** What the deck's fingerprint was when the trial was made: a run on another is void. */
    val deckPrint: String = "",
    /** Why this trial: the gap it tests (AUTONOMY A8). */
    val why: String = "",
    /** Where its runs start: [LabStart.BOOK], a read-only copy of the deck's own book (kai: trials write what the guide can use), or [LabStart.EMPTY]. */
    val startFrom: String = LabStart.BOOK,
    /**
     * The chapter each pair writes (kai, 2026-12-08: every trial's task is a chapter the guide needs): pair k writes
     * `chapters[k % size]`, both arms the same, with [LabBriefs.chapter]. Empty: the whole [brief].
     */
    val chapters: List<String> = emptyList(),
) {
    /** The chapter pair [pair] writes, or null for the whole brief. */
    fun chapterOf(pair: Int): String? = chapters.takeIf { it.isNotEmpty() }?.let { it[pair % it.size] }

    /** The runs in the order they are made: (pair, arm), A B, B A, A B, … */
    fun order(): List<Pair<Int, String>> = (0 until repeats).flatMap { k ->
        val (a, b) = arms[0] to arms[1]
        if (k % 2 == 0) listOf(k to a, k to b) else listOf(k to b, k to a)
    }

    /** Why it cannot run, in words; empty when it can. */
    fun problems(): List<String> = buildList {
        if (!ID.matches(id)) add("id: lower-case letters, digits and dashes.")
        if (task != GUIDE) add("task: only \"$GUIDE\" is measured in this version.")
        if (arms.size != 2) add("arms: exactly two variants.")
        if (arms.size == 2 && arms[0] == arms[1]) add("arms: two different variants (an A/A trial runs the baseline beside a copy under another id).")
        if (repeats !in 1..MAX_REPEATS) add("repeats: 1 to $MAX_REPEATS.")
        if (TuneIntensity.entries.none { it.id == intensity }) add("intensity: one of ${TuneIntensity.entries.joinToString { it.id }}.")
        if (deckId.isBlank()) add("deckId: the deck the guide is written for.")
        if (startFrom !in LabStart.ALL) add("startFrom: ${LabStart.ALL.joinToString(" or ")}.")
        if (chapters.any { it.isBlank() || it.length > 80 }) add("chapters: each a chapter's title, at most 80 characters.")
        if (connection.isBlank()) add("connection: the connection the runs use.")
        if (brief !in LabBriefs.ALL) add("brief: one of ${LabBriefs.ALL.joinToString()}.")
    }

    /** The judge is the writer's own connection: its reading of its own books is weak, and said so. */
    val judgeWeak: Boolean get() = judge.isNotEmpty() && judge == connection

    companion object {
        const val GUIDE = "guide"
        const val MAX_REPEATS = 20
        val ID = Regex("[a-z0-9][a-z0-9-]{0,59}")
    }
}

/**
 * One run of one arm, as the lab writes it down (`runs/<seq>-<arm>/run.json`): never a word of what was written — the book
 * is beside it — only what it cost and how it went.
 */
@Serializable
data class RunRecord(
    val trial: String,
    val arm: String,
    val pair: Int,
    /** Its place in the trial's order, from 0. */
    val seq: Int,
    val connection: String = "",
    val model: String = "",
    /** The model the provider said answered; empty when it never said. */
    val served: String = "",
    val started: Long = 0,
    val ended: Long = 0,
    /** How it ended: [DONE], [OUT_OF_STEPS], [BUDGET], [FAILED], [STOPPED], or [VOID]. */
    val end: String = "",
    /** Why, when it did not simply finish: the provider's words cut short, the budget, what made it void. */
    val why: String = "",
    val usage: Usage = Usage(),
    val rounds: Int = 0,
    /** At list price, in US cents; null when the app does not know the model's price. */
    val cents: Double? = null,
    val calls: List<Call> = emptyList(),
    val deckPrint: String = "",
    /** The app's checklist was handed back once (H6). */
    val verified: Boolean = false,
    /** Rounds whose prompt the provider read from its cache, and what share of the prompt it was over the run. */
    val cacheShare: Double = 0.0,
    /**
     * The round in which the first chapter was kept, from 1; 0 when none was. On 1.2.20 two guide crews spent all 24 rounds
     * reading and wrote nothing (kai's desk, 2026-12-08): how long a run reads before it writes is measured.
     */
    val firstChapterRound: Int = 0,
) {
    @Serializable
    data class Call(
        val name: String,
        /** reader_guide's action. */
        val action: String = "",
        val error: Boolean = false,
        /** Not answered in a lab run ([LabTools.NOT_HERE]). */
        val notHere: Boolean = false,
        /** A book write refused: [LabBook.NUMBERS] or [LabBook.CHECK]. */
        val refused: String = "",
        val ms: Long = 0,
        val chars: Int = 0,
    )

    /** It counts in a reading: it ran to an end of its own, on the trial's deck. */
    val counts: Boolean get() = end in setOf(DONE, OUT_OF_STEPS, BUDGET, FAILED)
    val ms: Long get() = (ended - started).coerceAtLeast(0)

    companion object {
        const val DONE = "done"
        const val OUT_OF_STEPS = "out of steps"
        const val BUDGET = "budget"
        const val FAILED = "failed"
        /** kai's or Claude's Stop: not the arm's doing, so it does not count. */
        const val STOPPED = "stopped"
        /** The deck changed under it, or another of Ai's runs started beside it: not counted, made again. */
        const val VOID = "void"
    }
}

/** The lab's files, under the data folder's `lab/` (`InboundPath.DEVICE_FOLDERS`: never synced, backed up or restored). */
object LabPaths {
    const val FOLDER = "lab"
    const val LOG = "log.jsonl"
    const val DECISIONS = "decisions.jsonl"
    const val SPEND = "spend.json"
    /** The trials' chapters kai kept in the guide, and undid ([LabKept]). */
    const val KEPT = "kept.jsonl"

    fun variant(id: String) = "variants/$id.json"
    fun trial(id: String) = "trials/$id"
    fun plan(id: String) = "trials/$id/trial.json"
    fun snapshot(id: String) = "trials/$id/snapshot"
    fun run(trial: String, seq: Int, arm: String) = "trials/$trial/runs/${seq.toString().padStart(2, '0')}-$arm"
    fun judged(trial: String) = "trials/$trial/judge.json"
    fun picks(trial: String) = "trials/$trial/picks.json"
    fun reading(trial: String) = "trials/$trial/reading.json"

    val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true; explicitNulls = false }
}

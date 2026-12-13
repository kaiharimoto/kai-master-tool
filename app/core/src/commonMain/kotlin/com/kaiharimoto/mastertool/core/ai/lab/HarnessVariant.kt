package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/*
 * The harness lab (kai, 2026-12-08, `docs/harness/LAB.md`): Ai's own harness improved by measured A/B trials, run inside the
 * app on kai's computer and started and read by Claude through the operator. Nothing here is read by a normal run of Ai: the
 * shipped path (`PromptBuilder`, `AiRun`, `AiHost`) never names a variant, and `LabLawTest` holds it so.
 */

/**
 * One arm of a trial, as data (not a build): what differs from the shipped harness. Every field's default is the shipped
 * harness, so `HarnessVariant()` — id [BASELINE] — is the harness as it ships, byte for byte (`LabPromptTest`).
 *
 * A variant can choose only among what the lab already does: the shipped prompt's sections edited, skills' words changed, the
 * offered tools narrowed (or widened only within what a lab run answers, [LabTools.ANSWERED]), the loop's numbers, and a few
 * named lab behaviours, each off by default. It never names a budget: budgets are kai's ([LabBudget]), never an arm's (A5, A6).
 */
@Serializable
data class HarnessVariant(
    val id: String = BASELINE,
    /** What it changes, in a line, and the problem it names (AUTONOMY A8). */
    val note: String = "",
    /** The gap it tests in `docs/harness/AI-HARNESS.md` ("H1"…); empty for the baseline. */
    val gap: String = "",
    /** Edits of the shipped system prompt, applied in order ([LabPrompt]). */
    val prompt: List<PromptEdit> = emptyList(),
    /** Skills whose whole text is written into the system prompt, as the duel's prompt does its skill: no skill_view round. */
    val skillsInPrompt: List<String> = emptyList(),
    /** Edits of skills' words, as skill_view and [skillsInPrompt] read them. */
    val skills: List<SkillEdit> = emptyList(),
    val tools: ToolEdits = ToolEdits(),
    val loop: LoopOptions = LoopOptions(),
    /** Words added after the shipped first message (the write brief); null for none. */
    val brief: String? = null,
) {
    val isBaseline: Boolean get() = this == HarnessVariant(id = id, note = note, gap = gap)

    companion object {
        const val BASELINE = "baseline"

        /** The longest variant file read: a variant is edits, not a book. */
        const val MAX_CHARS = 200_000

        val ID = Regex("[a-z0-9][a-z0-9-]{0,39}")

        val json = Json { ignoreUnknownKeys = false; encodeDefaults = false; prettyPrint = true; explicitNulls = false }

        /** A variant's file read; a field this build does not know is refused, never ignored — an arm must mean what it says. */
        fun read(text: String): Result<HarnessVariant> = runCatching {
            require(text.length <= MAX_CHARS) { "A variant is at most $MAX_CHARS characters." }
            json.decodeFromString(serializer(), text)
        }

        fun write(v: HarnessVariant): String = json.encodeToString(serializer(), v)
    }
}

/**
 * One edit of the shipped system prompt. Sections are the prompt's `## ` headings, named exactly as written ("" names the
 * part before the first heading). [op]: `replace_section` (its body, the heading kept), `remove_section`, `add_section`
 * ([heading] and [text], after [section], or at the end when [section] is empty), `replace_text` ([old] → [text], [old]
 * written exactly once in the prompt as it stands), `append` ([text] at the end).
 */
@Serializable
data class PromptEdit(
    val op: String,
    val section: String = "",
    val heading: String = "",
    val text: String = "",
    val old: String = "",
) {
    companion object {
        const val REPLACE_SECTION = "replace_section"
        const val REMOVE_SECTION = "remove_section"
        const val ADD_SECTION = "add_section"
        const val REPLACE_TEXT = "replace_text"
        const val APPEND = "append"
        val OPS = setOf(REPLACE_SECTION, REMOVE_SECTION, ADD_SECTION, REPLACE_TEXT, APPEND)
    }
}

/** A skill's words changed: the whole [text], or [old] → [new] (written once in the skill). */
@Serializable
data class SkillEdit(
    val name: String,
    val text: String? = null,
    val old: String = "",
    val new: String = "",
)

/**
 * The offered tools: [only] (null: the shipped mode's own list), less [remove], plus [add] — only ever names in
 * [LabTools.ANSWERED] — and [describe] for a tool's description in other words.
 */
@Serializable
data class ToolEdits(
    val only: List<String>? = null,
    val remove: List<String> = emptyList(),
    val add: List<String> = emptyList(),
    val describe: Map<String, String> = emptyMap(),
)

/**
 * The loop's numbers and the lab's named behaviours. Null and false are the shipped harness.
 */
@Serializable
data class LoopOptions(
    /** The most rounds: null is the shipped write run's (its intensity's steps × 2); at most [LabBudget.MAX_ROUNDS]. */
    val maxSteps: Int? = null,
    /** Any one tool result's characters before it joins the history (`Compaction.RESULT_CAP`). */
    val resultCap: Int? = null,
    /** The share of the window past which old tool results are shortened (`AgentLoop`, shipped 0.8). */
    val pruneAt: Double? = null,
    /** How many newest turns pruning leaves whole (shipped 6). */
    val pruneKeep: Int? = null,
    /** The characters an old tool result is cut to (shipped `Compaction.PRUNED`). */
    val pruneTo: Int? = null,
    /** The model's effort; null is the intensity's. On a DeepSeek connection a lab run sends it ([LabWire]); the shipped wire never does. */
    val effort: String? = null,
    /** The intensity the run is told and sized by (`TuneIntensity` id); null is the trial's. */
    val intensity: String? = null,
    /** The share of the model's window the guide's notes may take in the first message (`MemoryBudget`); null is shipped. */
    val notesShare: Double? = null,
    /** H3: a chapter written is kept in the history as a line, its words on disk (read_chapter), once [CLEAR_AFTER] newer turns stand after it. */
    @SerialName("clear_written") val clearWritten: Boolean = false,
    /** H5: write_chapter keeps the sections that pass and names what to fix in the rest, instead of refusing the whole chapter. */
    @SerialName("partial_chapters") val partialChapters: Boolean = false,
    /** H6: once, when the run would end, the app's own checklist of what the book still lacks is handed back. */
    val verify: Boolean = false,
    /** H7: the deck's facts (reader_guide facts on the snapshot's roles) are in the first message. */
    @SerialName("facts_up_front") val factsUpFront: Boolean = false,
    /** H13: in a run's last this many rounds, the newest tool result ends with the rounds left ([LabHistory.stepsLeft]); 0 is off. */
    @SerialName("steps_left") val stepsLeft: Int = 0,
) {
    companion object {
        const val CLEAR_AFTER = 4

        /** The most rounds [stepsLeft] may count down: past this it is a nag, not a warning. */
        const val STEPS_LEFT_MAX = 10
    }
}

/** Why a variant may not be used, in words; empty when it may. [sections]: the shipped prompt's headings; [skills]: known skill names. */
fun HarnessVariant.problems(sections: List<String>, skills: Set<String>, shippedTools: Set<String>): List<String> = buildList {
    if (!HarnessVariant.ID.matches(id)) add("id: lower-case letters, digits and dashes, at most 40, starting with a letter or digit.")
    if (id == HarnessVariant.BASELINE && !isBaseline) add("\"baseline\" is the shipped harness: a variant that changes anything needs its own id.")
    if (id != HarnessVariant.BASELINE && note.isBlank()) add("note: say what it changes and the problem it names (AUTONOMY A8).")
    if (loop.stepsLeft !in 0..LoopOptions.STEPS_LEFT_MAX) add("loop.steps_left: 0 (off) to ${LoopOptions.STEPS_LEFT_MAX}.")
    prompt.forEachIndexed { i, stored ->
        val e = LabPrompt.resolve(stored, sections)
        val at = "prompt[$i]"
        if (e.op !in PromptEdit.OPS) add("$at: op is one of ${PromptEdit.OPS.joinToString()}.")
        when (e.op) {
            PromptEdit.REPLACE_SECTION, PromptEdit.REMOVE_SECTION -> {
                val n = sections.count { it == e.section }
                if (n == 0) add("$at: no section \"${e.section}\" in the shipped prompt (its sections: ${sections.joinToString { "\"$it\"" }}).")
                if (n > 1) add("$at: \"${e.section}\" is a heading ${n} times: name a heading written once.")
            }
            PromptEdit.ADD_SECTION -> {
                if (e.heading.isBlank()) add("$at: add_section needs a heading.")
                if (e.section.isNotEmpty() && sections.count { it == e.section } != 1) add("$at: add after \"${e.section}\", a heading written once.")
            }
            PromptEdit.REPLACE_TEXT -> if (e.old.isEmpty()) add("$at: replace_text needs old, the words as written.")
        }
    }
    (skillsInPrompt + this@problems.skills.map { it.name }).filter { it !in skills }.distinct().forEach { add("No skill \"$it\".") }
    this@problems.skills.forEachIndexed { i, s ->
        if (s.text == null && s.old.isEmpty()) add("skills[$i]: give text (the whole skill) or old and new.")
    }
    val named = tools.only.orEmpty() + tools.add + tools.remove + tools.describe.keys
    named.filter { it !in LabTools.ANSWERED && it !in shippedTools }.distinct().forEach { add("tools: no tool \"$it\" in this harness.") }
    // Never wider than a lab run answers (A5): a tool the lab does not answer is offered only as the shipped mode offers it.
    (tools.only.orEmpty() + tools.add).filter { it !in LabTools.ANSWERED }.distinct()
        .forEach { add("tools: \"$it\" is not answered in a lab run; a variant offers only ${LabTools.ANSWERED.sorted().joinToString()}.") }
    loop.maxSteps?.let { if (it !in 1..LabBudget.MAX_ROUNDS) add("loop.maxSteps: 1 to ${LabBudget.MAX_ROUNDS}.") }
    loop.resultCap?.let { if (it !in 1_000..64_000) add("loop.resultCap: 1,000 to 64,000 characters.") }
    loop.pruneAt?.let { if (it < 0.3 || it > 0.95) add("loop.pruneAt: 0.3 to 0.95.") }
    loop.pruneKeep?.let { if (it !in 2..40) add("loop.pruneKeep: 2 to 40 turns.") }
    loop.pruneTo?.let { if (it !in 200..8_000) add("loop.pruneTo: 200 to 8,000 characters.") }
    loop.notesShare?.let { if (it <= 0.0 || it > 0.5) add("loop.notesShare: above 0 and at most 0.5.") }
    loop.intensity?.let { id -> if (TuneIntensity.entries.none { it.id == id }) add("loop.intensity: one of ${TuneIntensity.entries.joinToString { it.id }}.") }
    loop.effort?.let { if (it !in LabTools.EFFORTS && it !in LabWire.DEEPSEEK_EFFORTS) add("loop.effort: one of ${(LabTools.EFFORTS + LabWire.DEEPSEEK_EFFORTS).joinToString()}.") }
}

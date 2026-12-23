package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import kotlinx.serialization.json.JsonObject

/**
 * Which writes of a crew the person reviews, tool by tool: a [REVIEWED] tool's file and how its change is kept ([target]),
 * and for every other changing tool why it is not ([UNREVIEWED]). `CrewReviewTest` holds every tool `ScopeTargets` declares
 * to being one or the other, so a new one cannot write past the review unseen.
 */
object ReviewTargets {
    val REVIEWED: Set<String> = setOf("memory", "playbook_write", "playbook_check", "code_propose", "reader_guide", "session_report", "skill_manage")

    private const val PERSONS = "refused under a swarm: it is the person's"
    private const val ASKS = "an ask or a proposal: nothing changes until the person acts on it"
    private const val WORKED_OUT = "what it keeps is worked out by the app's own code"
    private const val LOOKS = "it opens or reads: nothing of the person's changes"
    private const val STUDY = "a course study's own notes, kept with the course"
    private const val TABLE = "the duel table's own log keeps it and takes it back"
    private const val GATED = "judged by the package's own gates on this device"
    private const val WORLD = "Ai's own computer: files the person sees there"

    /** Kept in one of the app's own stores and not in a file of Ai's: no row and no undo here. */
    const val NONE_YET = "no review yet: kept in one of the app's own stores"

    private fun all(why: String, vararg tools: String) = tools.associateWith { why }

    /** Every other changing tool, with why its writes make no row. */
    val UNREVIEWED: Map<String, String> =
        all(PERSONS, "edit_deck", "undo", "run_action") +
            all(ASKS, "deck_propose", "value_propose", "fx_request", "match_request", "schedule_run") +
            all(
                WORKED_OUT, "mapper_starters", "mapper_map", "mapper_stress", "mapper_ablate", "mapper_solve", "deck_compare", "deck_ratios",
                "train_start", "train_gate", "train_pause", "train_tune", "brain_check", "fx_check", "course_replays",
            ) +
            all(
                LOOKS, "open_deck", "export_deck", "course_state", "course_chapters", "course_read", "course_frames", "course_pictures", "course_cards",
                "notes_coverage", "browser_open", "browser_read", "browser_elements", "browser_click", "browser_scroll", "browser_screenshot",
                "replay_read", "replay_library",
            ) +
            all(STUDY, "course_notes", "course_page_save", "replay_notes") +
            all(TABLE, "duel_act", "duel_peek", "duel_setup", "duel_watch", "duel_opponent") +
            all(GATED, "code_admit", "code_apply") +
            all(WORLD, "world_new", "world_write", "world_run", "world_tool", "world_show", "world_app", "world_open") +
            all(
                NONE_YET, "set_groups", "rename_deck", "save_deck", "delete_deck", "set_siding_plan", "new_deck", "import_deck", "import_ygopro_deck",
                "create_web", "add_deck_to_web", "set_web_entry", "set_web_notes", "remove_from_web", "delete_web", "set_setting", "set_event",
                "log_game", "drill", "present_edit", "duel_combo", "duel_ruling", "mapper_preset", "fx_target", "brain_hypothesis",
                "shootout_judge", "shootout_rubric", "shootout_priors",
            )

    /**
     * Of those with no review yet, the ones that delete or change how the app behaves (the lead, 2026-12-23): refused to a task
     * that read outside the app, under a profile ([outsideRefusal]), since they can neither wait for a Keep nor be taken back.
     * `CrewReviewTest` holds every tool of [NONE_YET] that deletes to being here.
     */
    val NOT_AFTER_OUTSIDE: Set<String> = setOf("delete_deck", "delete_web", "remove_from_web", "set_setting")

    /** Why [tool] is refused to a task that read [outside] the app, or null; judged as the tool is about to run. */
    fun outsideRefusal(tool: String, outside: List<String>): String? =
        if (outside.isEmpty() || tool !in NOT_AFTER_OUTSIDE) null
        else "Not done: this task ${Taint.words(outside)}, and what $tool does can neither wait for the person's Keep nor be taken back. " +
            "Write in your report what should change and why, for the person to do."

    /** What a write by [tool] on [resource] changes, as the review keeps it: the file under `<data>/ai/` and its kind; null for one not reviewed. */
    fun target(tool: String, resource: String): Pair<String, String>? {
        val kind = resource.substringBefore(':')
        val id = resource.substringAfter(':', "")
        return when (tool) {
            "memory" -> when (kind) {
                "guide" -> AiMemory.path(MemoryKind.GUIDE, id) to CrewWrite.MEMORY
                "notes" -> AiMemory.path(MemoryKind.DECK, id) to CrewWrite.MEMORY
                "web" -> AiMemory.path(MemoryKind.WEB, id) to CrewWrite.MEMORY
                ScopeTargets.USER -> AiMemory.path(MemoryKind.USER, null) to CrewWrite.MEMORY
                ScopeTargets.AGENT -> AiMemory.path(MemoryKind.AGENT, null) to CrewWrite.MEMORY
                else -> null
            }
            "playbook_write", "playbook_check" -> if (kind == "playbook") PlaybookPaths.of(id) to CrewWrite.PLAYBOOK else null
            "code_propose" -> if (kind == "brain") CodePaths.manifest(id) to CrewWrite.FILE else null
            "reader_guide" -> if (kind == "deck" && id.isNotBlank()) GuideBook.path(id) to CrewWrite.BOOK else null
            "session_report" -> if (kind == "deck" && id.isNotBlank()) ReportLog.path(id) to CrewWrite.FILE else null
            "skill_manage" -> if (kind == "skill" && id.isNotBlank()) Skills.path(id) to CrewWrite.FILE else null
            else -> null
        }
    }

    /**
     * What the root's write by [tool] with [input] is reviewed on: [claimed], what an agent would claim for it, and the two
     * writes no agent may make — Ai's notes on the person and on itself, and its skills.
     */
    fun resources(tool: String, input: JsonObject, claimed: List<String>?): List<String> = when (tool) {
        "memory" -> when (ToolArgs.string(input, "scope")?.trim()) {
            "deck", "guide", "web" -> claimed.orEmpty()
            "agent" -> listOf(ScopeTargets.AGENT)
            else -> listOf(ScopeTargets.USER)
        }
        "skill_manage" -> listOf("skill:" + Skills.slug(ToolArgs.string(input, "name").orEmpty()))
        else -> claimed.orEmpty()
    }
}

package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import kotlinx.serialization.json.JsonObject

/**
 * What a change touches, declared tool by tool (Phase O, O.2a's review): the targets a crew's scope is held to. Never
 * guessed from an input's keys — a write that names nothing is not "the open deck" by default. A change of a tool with
 * no declaration here touches what no scope names, and is refused under every scope but "*"; `ScopeTargetsTest` holds
 * every changing tool in the catalogue to a declaration, so a new one cannot slip through.
 *
 * Targets are words: `deck:<id>`, `web:<id>`, and areas — [USER], [AGENT], [SKILLS], [SETTINGS], [DECKS_NEW], [WEBS_NEW],
 * [PREP], [PRESENT], [DUEL], [WORLD], [EFFECTS], [ENGINE], [SHOOTOUT], [COURSE], [FILES].
 */
object ScopeTargets {
    const val USER = "user"
    const val AGENT = "agent"
    const val SKILLS = "skills"
    const val SETTINGS = "settings"
    const val DECKS_NEW = "decks:new"
    const val WEBS_NEW = "webs:new"
    const val PREP = "prep"
    const val PRESENT = "present"
    const val DUEL = "duel"
    const val WORLD = "world"
    const val EFFECTS = "effects"
    const val ENGINE = "engine"
    const val SHOOTOUT = "shootout"
    const val COURSE = "course"

    /** h2: one course's study, the target a study crew's profile names ("course:<id>"), never every course. */
    fun course(id: String): String = "$COURSE:$id"
    const val FILES = "files"
    const val SCHEDULES = "schedules"

    /**
     * The notes kept in web [webId]'s file — a deck in a web keeps its notes there (`MemoryScope`). Its own target, apart
     * from `web:<id>`: Study on such a deck writes them, never the web's decks, shares or plans.
     */
    fun notes(webId: String): String = "notes:web:$webId"

    /** About one deck: the one its `deck_id` names, else the deck open in the builder. */
    private val DECK = setOf(
        "open_deck", "edit_deck", "set_groups", "rename_deck", "save_deck", "undo", "delete_deck", "deck_propose",
        "set_siding_plan", "playbook_write", "playbook_check", "session_report", "reader_guide",
        "mapper_starters", "mapper_map", "mapper_stress", "mapper_ablate", "deck_compare", "deck_ratios", "match_request",
        "train_start", "train_gate", "fx_target", "brain_check", "code_propose", "code_admit", "code_apply", "brain_hypothesis",
    )

    /** About one web: the one its `web_id` names, else the web in view. */
    private val WEB = setOf("add_deck_to_web", "set_web_entry", "set_web_notes", "remove_from_web", "delete_web", "import_ygopro_deck")

    /** About an area of the app, whatever their input says. */
    private val AREA: Map<String, String> = mapOf(
        "export_deck" to FILES,
        "schedule_run" to SCHEDULES,
        "new_deck" to DECKS_NEW,
        "import_deck" to DECKS_NEW,
        "create_web" to WEBS_NEW,
        "run_action" to SETTINGS,
        "set_setting" to SETTINGS,
        "skill_manage" to SKILLS,
        "set_event" to PREP,
        "log_game" to PREP,
        "drill" to PREP,
        "present_edit" to PRESENT,
        "duel_opponent" to DUEL,
        "duel_act" to DUEL,
        "duel_peek" to DUEL,
        "duel_setup" to DUEL,
        "duel_combo" to DUEL,
        "duel_ruling" to DUEL,
        "duel_watch" to DUEL,
        "value_propose" to ENGINE,
        "mapper_preset" to ENGINE,
        "mapper_solve" to ENGINE,
        "train_pause" to ENGINE,
        "train_tune" to ENGINE,
        "world_new" to WORLD,
        "world_write" to WORLD,
        "world_run" to WORLD,
        "world_tool" to WORLD,
        "world_show" to WORLD,
        "world_app" to WORLD,
        "world_open" to WORLD,
        "shootout_judge" to SHOOTOUT,
        "shootout_rubric" to SHOOTOUT,
        "shootout_priors" to SHOOTOUT,
        "fx_check" to EFFECTS,
        "fx_request" to EFFECTS,
        "course_state" to COURSE,
        "course_chapters" to COURSE,
        "course_read" to COURSE,
        "course_frames" to COURSE,
        "course_pictures" to COURSE,
        "course_notes" to COURSE,
        "course_page_save" to COURSE,
        "browser_open" to COURSE,
        "browser_read" to COURSE,
        "browser_elements" to COURSE,
        "browser_click" to COURSE,
        "browser_scroll" to COURSE,
        "browser_screenshot" to COURSE,
        "replay_read" to COURSE,
        "replay_notes" to COURSE,
        "course_replays" to COURSE,
        "course_cards" to COURSE,
        "notes_coverage" to COURSE,
        "replay_library" to COURSE,
    )

    /** Every tool with a declaration: the law test holds every changing tool to being one of them. */
    val DECLARED: Set<String> = DECK + WEB + AREA.keys + "memory"

    /**
     * What [name] called with [input] touches, given the deck open in the builder and the web in view; null when the tool
     * has no declaration. A deck or web it cannot name (none open, none in view) is an empty target, refused by any scope.
     */
    fun of(name: String, input: JsonObject, openDeck: String?, webInView: String?): List<String>? {
        fun deck(): String = "deck:" + (ToolArgs.string(input, "deck_id")?.trim()?.takeIf { it.isNotEmpty() && it != "open" } ?: openDeck.orEmpty())
        fun web(): String = "web:" + (ToolArgs.string(input, "web_id")?.trim()?.takeIf { it.isNotEmpty() } ?: webInView.orEmpty())
        return when (name) {
            in DECK -> listOf(deck())
            in WEB -> listOf(web())
            // The memory tool writes "the one in scope": the deck's notes and guide are the open deck's, a web's the web's.
            "memory" -> when (ToolArgs.string(input, "scope")?.trim()) {
                "deck", "guide" -> listOf("deck:" + openDeck.orEmpty())
                "web" -> listOf("web:" + webInView.orEmpty())
                "agent" -> listOf(AGENT)
                else -> listOf(USER)
            }
            else -> AREA[name]?.let { listOf(it) }
        }
    }
}

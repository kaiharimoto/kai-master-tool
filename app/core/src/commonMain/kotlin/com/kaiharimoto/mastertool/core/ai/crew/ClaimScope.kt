package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import kotlinx.serialization.json.JsonObject

/**
 * Where a task's claims meet what it writes (Phase O, O.4b; `O.md` §14.12): **a claim only inside the crew's scope**, and
 * **a worker writes only inside its claims** — the host checks both, so a brief that names more than it claims changes
 * nothing. `ui` is the conversation's alone: a task is headless, and a change to a deck's cards under a crew is a
 * `deck_propose` for the person's Apply (G.9), the conversation's own included.
 */
object ClaimScope {
    /** The scope target a claim's resource is about: what the profile's scope must name. Null for `ui`, never a task's. */
    fun target(resource: String): String? {
        val kind = resource.substringBefore(':')
        val rest = resource.substringAfter(':', "")
        return when {
            resource == "ui" -> null
            resource == "prefs" -> ScopeTargets.SETTINGS
            kind in setOf("deck", "playbook", "guide", "notes", "brain") -> "deck:$rest"
            kind == "web" -> "web:$rest"
            kind == "world" -> ScopeTargets.WORLD
            kind == "effects" -> ScopeTargets.EFFECTS
            else -> null
        }
    }

    /**
     * Why [claims] may not be granted to a task of a crew under [profile] (null for no profile: the panel's own crews, which
     * hold no writes — `CrewEngine` refuses claims to a crew with no board): `ui` never, and every write's target inside
     * the scope. Reads are never refused: they block nothing.
     */
    fun spawnRefusal(claims: List<Claim>, profile: RunProfile?): String? {
        if (claims.any { it.resource == "ui" }) return "The screen is the conversation's alone: an agent works headless, and never claims ui."
        if (profile == null) return null
        for (c in claims.filter { it.write }) {
            val t = target(c.resource) ?: return "“${c.resource}” is not a thing a task can write."
            profile.scopeRefusal(listOf(t))?.let { return "Not claimed: ${c.resource}. $it" }
        }
        return null
    }

    /** Tools a task never calls: they drive the screen, which is the conversation's (a deck is read through the library). */
    val HEADLESS: Set<String> = setOf("open_deck", "save_deck", "undo", "run_action", "navigate", "show_in_pool", "world_open", "world_show")

    /**
     * The input key the host puts on an agent's `memory` write (the review of 7e31419e): the resource its claim and scope
     * were judged on (`guide:<deck>`, `notes:<deck>`, `web:<id>`), so the write lands there whatever deck is open by the time
     * it runs. Never in a tool's schema, so a model cannot send it (`ToolArgs.problem` refuses unknown keys); put on after that check.
     */
    const val PINNED = "_target"

    /** Writes that take a `deck_id`: given none or "open", the host puts in the deck the claims are judged on (the red team). */
    val DECK_WRITES: Set<String> = setOf("playbook_write", "playbook_check", "brain_check", "code_propose", "code_admit", "code_apply", "deck_propose", "brain_hypothesis")

    /** Changes to a deck's cards: under a crew they are the person's to apply, proposed with `deck_propose` (G.9). */
    val DECK_CARDS: Set<String> = setOf("edit_deck")

    /** What under a crew stays the person's whole (the red team): undo and redo, and the app's actions, which move cards too. */
    val PERSONS_UNDER_A_CREW: Set<String> = setOf("undo", "run_action")

    const val PROPOSE = "Under a swarm a change to a deck's cards is the person's: propose it with deck_propose, and say it in your report. " +
        "The person applies proposals in order."

    /**
     * What a write by [name] needs a write claim on: the resources, an empty list for one that needs none (a proposal,
     * which changes nothing until the person applies it), or null when no claim can hold it — a worker may not make it.
     */
    fun needed(name: String, input: JsonObject, openDeck: String?, webInView: String?, world: String?): List<String>? {
        val deck = (ToolArgs.string(input, "deck_id")?.trim()?.takeIf { it.isNotEmpty() && it != "open" } ?: openDeck)?.takeIf { it.isNotBlank() }
        val web = (ToolArgs.string(input, "web_id")?.trim()?.takeIf { it.isNotEmpty() } ?: webInView)?.takeIf { it.isNotBlank() }
        fun on(kind: String, id: String?) = id?.let { listOf("$kind:$it") }
        return when (name) {
            // An ask, not a write (O.4e): its cards reach the asked list only within the profile's effects budget.
            "deck_propose", "brain_propose", "value_propose", "fx_request" -> emptyList()
            "playbook_write", "playbook_check" -> on("playbook", deck)
            "brain_check", "code_propose", "code_admit", "code_apply", "brain_hypothesis" -> on("brain", deck)
            "memory" -> when (ToolArgs.string(input, "scope")?.trim()) {
                "deck" -> on("notes", openDeck?.takeIf { it.isNotBlank() })
                "guide" -> on("guide", openDeck?.takeIf { it.isNotBlank() })
                "web" -> on("web", webInView?.takeIf { it.isNotBlank() })
                else -> null
            }
            "set_setting" -> listOf("prefs")
            "world_write" -> world?.let { w -> listOf("world:$w/" + ToolArgs.string(input, "path").orEmpty().trim().trimStart('/')) }
            "world_new", "world_run", "world_tool", "world_show" -> on("world", world)
            else -> when (ScopeTargets.of(name, input, openDeck, webInView)?.singleOrNull()?.substringBefore(':')) {
                "deck" -> on("deck", deck)
                "web" -> on("web", web)
                else -> null
            }
        }
    }

    /** Why [claims] (the task's own and its starter's) do not hold [needed]; null when each is under a write claim. */
    fun writeRefusal(name: String, needed: List<String>?, claims: List<Claim>): String? {
        if (needed == null) return "$name changes what no claim can hold: an agent may not make it. Say it in your report instead."
        val missing = needed.firstOrNull { n -> claims.none { it.write && (it.resource == n || n.startsWith(it.resource + "/")) } } ?: return null
        return "$name writes $missing, which this agent did not claim: it writes only what it claimed at its start (write $missing)."
    }
}

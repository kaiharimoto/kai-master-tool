package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.providers.Providers

/**
 * The tools of a lab run (`docs/harness/LAB.md` §3). A lab run is answered by its own host, deny by default, never by the
 * panel's (`AiHost.run` reads the panel's conversation, its face and its crews):
 *
 * - [LAB_OWN] the lab answers itself, on the run's own copies (the book, the guide's notes, the plan);
 * - [PASS_THROUGH] only read the app's state, and are answered by the app's own handlers exactly as a shipped run is
 *   (`LabToolsTest` holds each to `AiTools.readOnly` and never outward);
 * - anything else the shipped mode offers is offered as it ships (its specs are part of what a round costs) and answered
 *   [NOT_HERE], counted as a lab refusal.
 */
object LabTools {
    val LAB_OWN: Set<String> = setOf("reader_guide", "memory_read", "memory", "skill_view", "todo_write")

    // Not `banlist` or `validate_deck`: a list by date may be fetched from Yugipedia (ToolTiers.OUTWARD), and a lab run never
    // reaches outside the app — what it reads must be the same for every arm.
    val PASS_THROUGH: Set<String> = setOf(
        "get_deck", "list_webs", "get_web", "get_siding",
        "search_cards", "card_info", "resolve_cards",
        "calculate", "hand_odds",
        "playbook_search", "playbook_read",
    )

    /** What a lab run answers: all a variant may offer. */
    val ANSWERED: Set<String> = LAB_OWN + PASS_THROUGH

    /** What a tool the lab does not answer says: plain, and never that the run is a trial (a run is told nothing of the lab). */
    const val NOT_HERE = "This tool is not available in this conversation."

    /** Every effort a provider takes. */
    val EFFORTS: Set<String> by lazy { Providers.all.flatMap { it.efforts }.toSet() }

    /**
     * The tools an arm is offered: [shipped] (the shipped mode's own list, as the person's tiers leave it) narrowed or widened
     * by [variant] — widened only within [ANSWERED], from [catalogue] — each with its description as the variant words it.
     * Kept in the shipped order, added ones after, so a baseline arm sends exactly the shipped list.
     */
    fun offered(shipped: List<ToolSpec>, variant: HarnessVariant, catalogue: (String) -> ToolSpec?): List<ToolSpec> {
        val e = variant.tools
        val base = e.only?.let { only -> shipped.filter { it.name in only } + only.filter { n -> shipped.none { it.name == n } }.mapNotNull(catalogue) } ?: shipped
        val added = e.add.filter { n -> base.none { it.name == n } }.mapNotNull(catalogue)
        return (base + added)
            .filter { it.name !in e.remove }
            .filter { it.name in ANSWERED || shipped.any { s -> s.name == it.name } }
            .map { t -> e.describe[t.name]?.let { t.copy(description = it) } ?: t }
    }
}

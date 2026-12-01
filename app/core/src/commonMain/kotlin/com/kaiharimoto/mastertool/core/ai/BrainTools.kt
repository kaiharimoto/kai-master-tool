package com.kaiharimoto.mastertool.core.ai

/**
 * The deck's brain, read (Phase W, W.1b; `docs/phases/W.md`): what Ai learned about a deck — its playbook entries and its
 * guide's entries — each with how it is known, read from the stores and never the model's word: checked by a run, stale,
 * contradicted, shown by a source, said, or uncheckable for cards not written. Reading only.
 */
object BrainTools {
    private const val DECK = "A deck's id, or 'open' for the builder's deck (the default)"

    val state = ToolSpec(
        "brain_state",
        "What you know of a deck, counted: its playbook and guide entries by how each is known — checked (a run of the " +
            "app proved it on the deck as it is), stale (proved once, changed since), contradicted (a check says otherwise), " +
            "shown (a source shows it), said (nothing checked it) and uncheckable (it needs cards whose effects are not " +
            "written yet, named). Read it before you rely on what you wrote: only checked is proven.",
        schema { string("deck_id", DECK) },
        ToolGroup.LOOK,
        phase = 3,
    )

    val search = ToolSpec(
        "brain_search",
        "The deck's brain searched: playbook and guide entries matching words or a card, each with its id, how it is known " +
            "and why. Filter by layer ('playbook' or 'guide') and state ('checked', 'stale', 'contradicted', 'shown', 'said', " +
            "'uncheckable') — 'said' finds what still needs a check, 'uncheckable' what needs cards written first.",
        schema {
            string("deck_id", DECK)
            string("query", "Words or a card's name; omit for every entry")
            enum("layer", "Only the playbook or only the guide", listOf("playbook", "guide"))
            enum("state", "Only entries known so", listOf("checked", "stale", "contradicted", "shown", "said", "uncheckable"))
            string("card", "Only entries naming this card")
            integer("from", "Start at this match (paged by 30); default 1", min = 1)
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    val read = ToolSpec(
        "brain_read",
        "Brain entries read whole by id (brain_search's ids: p:… a playbook entry, g:… a guide entry), each with how it is " +
            "known and why.",
        schema {
            string("deck_id", DECK)
            strings("ids", "Up to 20 ids", required = true)
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(state, search, read)

    val names: Set<String> = all.map { it.name }.toSet()
}

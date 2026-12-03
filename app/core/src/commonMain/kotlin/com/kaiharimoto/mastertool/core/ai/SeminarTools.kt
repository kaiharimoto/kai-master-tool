package com.kaiharimoto.mastertool.core.ai

/**
 * Seminars, read by Ai (kai, 2026-12): what the person did and said while teaching a deck, as text on one clock. Both only
 * read; what the person said in one counts as the person's own words (`Evidence.sources`), cited `seminar:<id>@mm:ss`.
 * Never in a run from the card text alone (`AiTools.FIRST_PRINCIPLES_BARRED`): a seminar is the person's play, not the text.
 */
object SeminarTools {
    val seminarSearch = ToolSpec(
        "seminar_search",
        "Searches the seminars the person recorded — what they said while teaching a deck, and what they did in the builder and " +
            "at the duel table — and lists each line found with its seminar and moment (cite it as seminar:<id>@mm:ss). With no " +
            "query, lists the seminars kept for the deck, newest first. Read around a hit with seminar_read.",
        schema {
            string("query", "Words to find (a card, a situation, a reason)")
            integer("limit", "How many hits (default 20)", min = 1, max = 40)
            string("deck_id", "Another deck's seminars (default: the deck in view; \"all\" for every deck)")
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    val seminarRead = ToolSpec(
        "seminar_read",
        "Reads one seminar's timeline a part at a time: each line `[mm:ss] You: \"…\"` (what the person said, from its start to its " +
            "end) or `[mm:ss] Builder · …` / `Duel · …` (what they did), in time order. Give part to go on (the answer says how many " +
            "there are), or from/to (mm:ss) for a stretch. The person's words are theirs: cite each thing learned as " +
            "seminar:<id>@mm:ss.",
        schema {
            string("id", "The seminar's id, from seminar_search", required = true)
            integer("part", "Which part, from 1 (default 1)", min = 1)
            string("from", "Read from this moment (mm:ss), instead of a part")
            string("to", "Read up to this moment (mm:ss)")
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(seminarSearch, seminarRead)

    val names: Set<String> = all.map { it.name }.toSet()
}

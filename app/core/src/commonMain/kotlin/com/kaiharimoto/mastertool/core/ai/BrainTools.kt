package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach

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
            "app proved it on the deck as it is), measured (a run found how often it holds, short of always), stale (proved once, changed since), contradicted (a check says otherwise), " +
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
            enum("state", "Only entries known so", listOf("checked", "measured", "stale", "contradicted", "shown", "said", "uncheckable"))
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

    val check = ToolSpec(
        "brain_check",
        "Check brain entries by running them (W.2a): a line is followed on the engine on its needs alone, and on ${'$'}{LineReach.HANDS} real " +
            "hands holding its needs, dealt from the deck by the app's own seeds (the same entry on the same deck deals the same " +
            "hands). It reads back checked (every hand), measured (how often), contradicted (under half, naming no condition), " +
            "or uncheckable (a card whose effect isn't written — never counted against it). Lines only in this version.",
        schema {
            string("deck_id", DECK)
            strings("ids", "Up to ${'$'}{LineCheck.MOST} ids from brain_search (p:…), lines", required = true)
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    /** W.5a: what the miners find by counting — patterns to look into, never checks; off unless the person turns insights on. */
    val candidates = ToolSpec(
        "brain_candidates",
        "Patterns the app finds by counting the person's own games and the brain (W.5a): cards whose games are lost more often, " +
            "entries a run contradicts — each with its counts. A pattern is the app's finding, not a check of any entry and never " +
            "a number for the guide; and with brain_hypothesis, the hypotheses already registered and their verdicts. Off unless " +
            "the person has turned the brain's insights on.",
        schema { string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)") },
        ToolGroup.LOOK,
        phase = 3,
    )

    val hypothesis = ToolSpec(
        "brain_hypothesis",
        "Registers a candidate as a hypothesis, fixed before it is tested (W.5a): your statement and what would show it. The app " +
            "tests it on the person's games logged after now — never the ones that suggested it — and says supported, refuted or " +
            "inconclusive by code, each hypothesis spending its share of the deck's 5 %. A refuted one is never tested again.",
        schema {
            string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)")
            string("candidate", "The candidate's id (brain_candidates)", required = true)
            string("statement", "What you claim, in a sentence", required = true)
            string("shows", "What would show it: the counts that would support it", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    /** W.6a: does the brain make Ai play better — the measures that exist, each with what it rests on. */
    val measure = ToolSpec(
        "brain_measure",
        "Whether the deck's brain makes you play better, as far as it is measured (W.6a): the exam against its control (the same " +
            "positions with nothing learned), your predictions split by how much of the brain stood checked, and your last " +
            "report's scores beside them as your own estimate. What has too little behind it says \"not measured\".",
        schema { string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)") },
        ToolGroup.LOOK,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(state, search, read, check, candidates, hypothesis, measure)

    val names: Set<String> = all.map { it.name }.toSet()

    /** The reading tools: everything but the check, which writes a proof (the same tier as `playbook_check`). */
    val reading: Set<String> = setOf(state.name, search.name, read.name, candidates.name, measure.name)
}

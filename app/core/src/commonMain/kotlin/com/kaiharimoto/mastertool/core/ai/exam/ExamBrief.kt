package com.kaiharimoto.mastertool.core.ai.exam

import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema

/** What Ai is told when it sits the exam ([AuthorExam]), and the one tool it answers with. */
object ExamBrief {
    val answer = ToolSpec(
        "exam_answer",
        "Your answer, once: the plays you would make this turn, in order — each the card's exact name and what you do with it " +
            "— and why, in a few lines. Name only the cards you would play: the cards you keep in hand count too. Graded by the " +
            "app against the plays the author made.",
        schema {
            objects("plays", "Your plays this turn, in order", required = true) {
                string("card", "The card's exact name", required = true)
                string("action", "What you do with it: Normal Summon, activate its first effect, set, attack…")
            }
            string("why", "Why, in a few lines")
        },
        ToolGroup.LOOK,
        phase = 3,
    )

    /**
     * The tools an exam position may use besides [answer]: what Ai learned, the cards and the rules — never a table, and
     * never the course itself (1.1.47): a chapter that walks through the very replay asked would hand over the answer.
     */
    val tools: Set<String> = setOf("playbook_search", "playbook_read", "card_info", "rulings")

    /**
     * The control's tools (wave 1, 2026-11): the cards and the rules alone — nothing learned of the deck, so the same
     * positions sat with it say what the playbook and the guide add.
     */
    val controlTools: Set<String> = setOf("card_info", "rulings")

    /** The tools a sitting may use besides [answer]: [controlTools] for the control, else [tools]. */
    fun toolsFor(control: Boolean): Set<String> = if (control) controlTools else tools

    /**
     * What Ai is told as it sits. The control ([control]) is told nothing learned and given no guide, whatever [guide] holds;
     * its soul stays, so the two sittings differ in what was learned alone.
     */
    fun system(name: String, soul: String, deckName: String, guide: String, control: Boolean = false): String = buildString {
        append(soul.trim()).append("\n\n")
        append("You are $name, sitting an exam on how to play ${deckName.ifBlank { "the deck" }}. Each position is from a real duel ")
        append("the guide's author played — one of the replays held out of your study, so you have never seen it. Say what you ")
        append("would play this turn: what the author, who knows the deck best, would play.\n\n")
        if (control) {
            append("This sitting is the exam's control: you play it with nothing learned of the deck — no guide, no playbook — ")
            append("from each card's text (card_info) and the rules (rulings) alone, as a strong player new to this deck would. ")
        } else {
            append("Use what you learned: your playbook (playbook_search, then playbook_read for the entries that fit) and your guide ")
            append("below, each card's text (card_info) and the rules (rulings) — not the course itself, which you studied already. ")
        }
        append("Each position ends with the table as the author saw it: your hand as far as the record shows it (cards it never ")
        append("shows are counted, never named — you cannot know them), both fields, the graveyards and the life points. ")
        append("Think it through as at the table: what you hold and what is on both fields, what this hand can do, what ")
        append("the other player can do about it, then choose.\n\n")
        append("Answer once with exam_answer: your plays in order, card by card, and why — only the cards you would play, not ")
        append("your whole hand. You are graded by the app on your first play above all, then on the order of your plays and on ")
        append("the cards you keep in hand, against the author's. No one is watching; say nothing else.")
        if (!control && guide.isNotBlank()) append("\n\n## Your guide\n").append(guide.trim())
    }

    fun ask(point: AuthorExam.Point): String =
        "Position (replay ${point.replay}, game ${point.game}, turn ${point.turn}). The duel so far, as you saw it:\n\n${point.context}"
}

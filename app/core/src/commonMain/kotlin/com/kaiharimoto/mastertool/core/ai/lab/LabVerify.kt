package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook

/**
 * The app's own check of a book before a run ends (gap H6): what the book still lacks against the deck, the field and the
 * intensity, counted by code — the linter a leading harness runs before it says "done". Handed back once, as the next
 * message, when the run would end; null when nothing is missing.
 */
object LabVerify {
    fun checklist(book: GuideBook, deck: GuideMeasures.Deck, field: List<String>, intensity: String): String? {
        val lacks = buildList {
            val planned = book.chapters.filter { !it.written }.map { it.title }
            if (planned.isNotEmpty()) add("Planned and not written: ${planned.joinToString()}.")
            val target = GuideMeasures.target(intensity)
            val written = book.chapters.count { it.written }
            if (written < target) add("$written chapters written; this intensity asks for $target.")
            val inRoles = book.roles.flatMap { r -> r.cards.map { it.card.lowercase() } }.toSet()
            val noRole = deck.main.distinct().filter { it.lowercase() !in inRoles }
            if (book.roles.isNotEmpty() && noRole.isNotEmpty()) add("In the Main Deck but in no role: ${noRole.joinToString()}.")
            if (book.roles.isEmpty()) add("No roles yet: set_front with every Main Deck card in one role.")
            val named = book.cards().map { it.lowercase() }.toSet()
            val unnamed = (deck.main + deck.extra + deck.side).distinct().filter { it.lowercase() !in named }
            if (unnamed.isNotEmpty()) add("Never named in the book: ${unnamed.joinToString()}.")
            val blocks = book.chapters.flatMap { c -> c.sections.flatMap { it.blocks } }
            val bare = blocks.filterIsInstance<Block.Line>().filter { b -> b.line.steps.none { it.stoppedBy.isNotEmpty() } }.map { it.line.name }
            if (bare.isNotEmpty()) add("Lines with no step that says what stops it: ${bare.joinToString()}.")
            val sided = blocks.filterIsInstance<Block.Ledger>().map { it.side.matchup.lowercase() }.toSet()
            val open = field.filter { it.isNotBlank() && it.lowercase() !in sided }
            if (open.isNotEmpty()) add("Decks of the field with no siding ledger: ${open.joinToString()}.")
        }
        if (lacks.isEmpty()) return null
        return "Before you finish, the app checked the book against the deck and the field. What it still lacks:\n" +
            lacks.joinToString("\n") { "- $it" } +
            "\nWrite what you can of it now, within this run; then say what is written and what is left."
    }
}

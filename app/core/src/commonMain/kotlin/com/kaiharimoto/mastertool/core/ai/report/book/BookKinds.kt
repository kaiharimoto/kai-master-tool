package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide

/** Which kind of card a name is, when the guide draws a field: M, S or T; null when unknown. */
typealias CardKind = (String) -> Char?

/** The field after one step of a line: what is face up, what is set, what resolves, what changed. */
data class FrameState(val up: List<String>, val down: List<String>, val active: List<String>, val changed: Set<String>)

/** The field after each step of [line]: what is face up, what is set, what resolves, what changed. */
fun frameStates(line: ReaderGuide.Line, kind: CardKind): List<FrameState> {
    val up = mutableListOf<String>()
    val down = mutableListOf<String>()
    var before = emptySet<String>()
    return line.steps.mapIndexed { i, s ->
        val trap = kind(s.card).let { it == 'T' || it == 'S' }
        var active = emptyList<String>()
        if (trap) {
            if (s.card in down) {
                down.remove(s.card)
                active = listOf(s.card)
            } else {
                down += s.card
            }
        } else if (s.card.isNotBlank() && s.card !in up) {
            up += s.card
        }
        val last = i == line.steps.lastIndex
        val showUp = if (last && line.endBoard.isNotEmpty()) up.filter { it in line.endBoard } + line.endBoard.filter { it !in up } else up.toList()
        val showDown = if (last && line.endSet.isNotEmpty()) down.filter { it in line.endSet } + line.endSet.filter { it !in down } else down.toList()
        val now = (showUp + showDown).toSet()
        val changed = (now - before).ifEmpty { setOf(s.card) }
        before = now
        FrameState(showUp, showDown, if (last) emptyList() else active, changed)
    }
}

/** Without the card pool: a set card, or a card in a role named for traps, is a trap; the rest monsters. */
fun guessKind(book: GuideBook): CardKind {
    val sets = book.chapters.flatMap { c -> c.sections.flatMap { s -> s.blocks.filterIsInstance<Block.Line>().flatMap { it.line.endSet } } }.toSet()
    val traps = sets + book.roles.filter { it.name.contains("trap", ignoreCase = true) }.flatMap { r -> r.cards.map { it.card } }
    return { name -> if (name in traps || name.contains("Welcome")) 'T' else 'M' }
}

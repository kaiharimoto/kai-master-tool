package com.kaiharimoto.mastertool.core.duel.mapper

import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step

/**
 * A board the Mapper found, taught to Ai as a line (wave 1, 2026-11; the red team: what the engine discovers never reached
 * the playbook). The person picks the board — never a ranking made in advance (M.md's decision) — and the line written is the
 * engine's own: the starter it needs, each move in the Mapper's words, the board it ends on. It carries its proof: the engine
 * made it, on the effects as written, from that deal ([check]); a line Ai wrote itself never has one.
 */
object MapperLines {
    /** What a taught board is known by: the same board taught twice is the same source, never a second entry. */
    fun ref(key: String, first: Boolean): String = "mapper:${if (first) "1st" else "2nd"}:$key"

    /**
     * [line] of [entry] as a playbook line ([name] reads a passcode), or null when it cannot be taught: a stale board (the deck
     * or its effects changed since a run reached it) or a line of no moves.
     */
    fun draft(entry: BoardEntry, line: MapLine, name: (Int) -> String): PlaybookEdits.Draft? {
        if (entry.stale) return null
        val moves = line.steps.filter { it.kind != "x" && it.kind != "r" && it.kind != "f" && it.card != null }
        if (moves.isEmpty()) return null
        val needs = line.starter.map(name).distinct()
        val board = MapperWords.cards(entry.cards, name)
        return PlaybookEdits.Draft(
            kind = Play.Kind.LINE,
            title = "From ${needs.joinToString(" + ")}: ${board.substringAfter("Field: ").substringBefore(" ·").take(80)}",
            body = "Found by the Gameplay Mapper on the written effects, going ${if (line.deal.first) "first" else "second"}. " +
                MapperWords.traits(entry.traits, name).replaceFirstChar { it.uppercase() } + ".",
            needs = needs,
            steps = moves.map { s -> Step(name(s.card!!), MapperWords.step(s, name).substringBefore(' ').let { verb -> actionOf(s, verb) }) },
            endBoard = board,
            going = if (line.deal.first) Play.Going.FIRST else Play.Going.SECOND,
            sources = listOf(Source(ref(entry.key, line.deal.first), "Gameplay Mapper, run ${entry.run}")),
            confidence = Play.Confidence.VERIFIED,
        )
    }

    /**
     * The proof a taught line carries: the engine made it from [line]'s deal, on [library]'s scripts, when [at] — on [deck], the
     * deck's print as it is when the line was played again (never the print the Mapper found it on: the playbook lets go of a
     * check on another version of the deck).
     */
    fun check(play: Play, line: MapLine, library: String, at: Long, deck: String = line.deck): Check = Check(
        tool = Check.MAPPER,
        at = at,
        seed = line.deal.seed,
        note = "made by the engine from this hand on the written effects (untested scripts count as written)",
        entry = LinePrint.of(play),
        deck = deck,
        library = library,
        first = line.deal.first,
    )

    private fun actionOf(s: MapStep, verb: String): String = when (s.kind) {
        "a" -> "activate its effect"
        "n" -> "Normal Summon"
        "s" -> "Set"
        "p" -> "Summon it by its procedure"
        else -> verb
    }
}

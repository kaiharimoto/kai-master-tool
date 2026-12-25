package com.kaiharimoto.neue.builder

import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.model.DeckSection

/**
 * What the builder says of the deck and how its groups stand, one edit after another: the questions and what they come out at,
 * History's menu, and the Main Deck's bands, which hold their shapes from one edit to the next.
 */
internal class BuilderWords : Part {
    override val steps = 45

    private val edits = BuilderEdits()

    /** The room the Main Deck has, the gaps between its blocks, and the columns a phone fixes. */
    private var room = listOf(900f, 620f, 10f, 10f)
    private var columns: Int? = null

    /** Mostly one with groups. */
    override fun on(d: Draw): Int = if (d.rarely(5)) super.on(d) else d.below(2)

    override fun begin(app: Played) {
        app.h.neue.form = FormFactor.DESK
        // A deck nobody has takes the place of the last script's, and its memory goes.
        app.h.neue.bandCache.layout("none", emptyList(), emptyList(), emptyList(), 40f to 40f, 0, 0f to 0f, emptyList(), separate = true)
    }

    override fun next(d: Draw, app: Played): Step = when (d.below(12)) {
        0 -> listOf("room", 300f + d.below(12) * 95f, 200f + d.below(12) * 65f, d.of(listOf(0f, 6.5f, 10f, 24f)), d.of(listOf(0f, 6.5f, 10f, 24f)), if (d.rarely(4)) d.of(listOf(5, 8, 10)) else null)
        1, 2 -> listOf("stand", d.of(GroupArrangement.entries).name)
        3 -> listOf("shown", !d.rarely(3), !d.rarely(3))
        4, 5 -> listOf("groups", !d.rarely(4))
        6, 7, 8 -> listOf("add", BuilderScripts.a(d).id.value, "MAIN")
        else -> edits.next(d, app)
    }

    @Suppress("UNCHECKED_CAST")
    override fun play(step: Step, app: Played): Any? {
        val neue = app.h.neue
        when (step[0]) {
            "room" -> { room = step.subList(1, 5) as List<Float>; columns = step[5] as Int?; neue.form = if (columns == null) FormFactor.DESK else FormFactor.PHONE }
            "stand" -> neue.update(persist = false) { it.copy(groupArrangement = step[1] as String) }
            "shown" -> neue.update(persist = false) { it.copy(extraVisible = step[1] as Boolean, sideVisible = step[2] as Boolean) }
            else -> return edits.play(step, app)
        }
        return null
    }

    override fun left(app: Played): Map<String, Any?> {
        // What is made is named as it is met.
        app.stands()
        val s = app.state
        val (width, height, gapX, gapY) = room
        val bands = mainBands(s, app.h.neue, columns, width, height, gapX, gapY)
        val rests = bands?.pieces()?.let { pieces ->
            val placer = PiecePlacer(bands.columns, 53.5f, 78f, gapX, pieces, 1f, pieces, labelRoom = 21f, gapY = gapY)
            s.deck.main.indices.joinToString(" ") { p -> placer.rest(p).let { "${it.x.toRawBits().toString(16)},${it.y.toRawBits().toString(16)}" } }
        }
        return mapOf(
            "main" to s.deck.main.map { it.value },
            "headline" to headline(s),
            "questions" to goalOdds(s).map { (goal, odds) -> listOf(goal.name, odds?.let(::pair), odds?.first?.let(::bits), odds?.second?.let(::bits)) },
            "history" to historyMenu(s).map { listOf(it.label, it.hint, it.enabled, it.enabled && it.onClick != null, it.separatorBefore) },
            "history to a finger" to historyMenu(s, touch = true).take(2).map { listOf(it.label, it.hint, it.enabled, it.enabled && it.onClick != null, it.separatorBefore) },
            "bands" to bands?.let { b -> listOf(b.columns, b.rows, b.row, b.col, b.block, b.blocks.map { it.key?.let(app::named) }) },
            "rests" to rests,
            "columns" to DeckSection.entries.map(::columnsOf),
        )
    }

    private fun bits(x: Double) = x.toRawBits().toString(16)
}

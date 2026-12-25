package com.kaiharimoto.neue.builder

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntSize
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst

/**
 * A card carried and let go through `NeueDrag`, over sections laid out as the deck's are: an even grid, one whose pieces stand
 * apart, and bands of groups. Everything is at a half of a pixel or a quarter, so what is written is what was asked.
 */
internal class BuilderDrops : Part {
    override val steps = 40

    /** What is asked next, once a carry has begun. */
    private val waits = ArrayDeque<(Draw, Played) -> Step>()

    private var laid: Map<DeckSection, GridGeometry> = emptyMap()
    private var pool: Rect = Rect.Zero

    override fun next(d: Draw, app: Played): Step {
        waits.removeFirstOrNull()?.let { return it(d, app) }
        waits += ::pick
        repeat(1 + d.below(4)) { waits += { more, _ -> listOf("to", point(more)) } }
        if (d.rarely(7)) waits += ::meanwhile
        waits += { more, _ -> listOf(if (more.rarely(9)) "cancel" else "drop") }
        return lay(d, app)
    }

    private fun lay(d: Draw, app: Played): Step {
        val s = app.state
        val wide = d.of(listOf(40f, 57.5f, 118f))
        val tall = wide * 1.5f
        val gap = d.of(listOf(0f, 2f))
        val pieces = d.below(3)
        var top = 60f
        val sections = DeckSection.entries.filter { it == DeckSection.MAIN || !d.rarely(6) }.map { section ->
            val ids = s.deck[section].map { it.value }
            val columns = if (section == DeckSection.MAIN) 10 else 15
            // Bands are the Main Deck's alone, each group's cards together.
            val bands = pieces == 2 && section == DeckSection.MAIN && ids.isNotEmpty()
            val keys = ids.map { s.groups.groupOf(CardId(it)) }
            val order = if (bands) ids.indices.sortedBy { keys[it] ?: "~" } else ids.indices.toList()
            val rests = MutableList(ids.size) { listOf(0f, 0f) }
            order.forEachIndexed { at, p ->
                val (row, column) = at / columns to at % columns
                // A piece stands a gap to the right of the one before it, and its row a little lower.
                val apart = if (pieces == 0) 0f else (column / 4) * 6f
                rests[p] = listOf(column * (wide + gap) + apart, row * (tall + gap) + if (pieces == 0) 0f else row * 4.5f)
            }
            val rows = maxOf(1, (ids.size + columns - 1) / columns)
            val foot = top + rows * (tall + gap) + 30f
            val sets = if (bands) (s.groups.fitted.map { it.value }.filter { it in ids } + order.map { ids[it] }).distinct() else null
            listOf(section.name, listOf(300f, top - 20f, 300f + 16 * wide, foot), listOf(310f, top), wide, tall, rests, ids, if (bands) keys.map { it?.let(app::named) } else null, sets).also { top = foot + 10f }
        }
        val pane = if (d.rarely(5)) null else listOf(0f, 60f, 250f, 900f)
        return listOf("lay", sections, pane, d.of(listOf(1f, 2f)))
    }

    /** Somewhere over the page: a card's box more often than not, about its middle or near an edge of it. */
    private fun point(d: Draw): List<Float> {
        val boxes = laid.values.flatMap { it.boxes() }
        if (d.rarely(5) || boxes.isEmpty()) return listOf(d.below(3_000) / 2f, d.below(2_400) / 2f)
        if (d.rarely(6)) return listOf(d.below(500) / 2f, 60f + d.below(1_600) / 2f)
        val box = d.of(boxes)
        return listOf(quarter(box.left + (box.right - box.left) * d.below(21) / 20f), quarter(box.top + (box.bottom - box.top) * d.below(21) / 20f))
    }

    private fun quarter(x: Float) = Math.round(x * 4f) / 4f

    private fun pick(d: Draw, app: Played): Step {
        val held = laid.entries.filter { it.value.count > 0 && it.key != d.section() }.let { if (it.isEmpty()) null else d.of(it) }
        val size = listOf(40 + d.below(80), 60 + d.below(100))
        val finger = d.rarely(3)
        if (held == null || d.rarely(3)) return listOf("carry", null, BuilderScripts.a(d).id.value, d.below(60), size, finger, point(d))
        val at = d.below(held.value.count)
        val box = held.value.boxes()[at]
        return listOf("carry", held.key.name, held.value.ids[at], at, size, finger, listOf(quarter((box.left + box.right) / 2f), quarter((box.top + box.bottom) / 2f)))
    }

    /** What may happen to the deck while a card is in the air: Ai, a key, a sync. */
    private fun meanwhile(d: Draw, app: Played): Step = when (d.below(5)) {
        0 -> listOf("undo")
        1 -> listOf("new")
        2 -> listOf("groups", app.state.lens.name != "ROLES")
        3 -> listOf("ai edits", BuilderScripts.someCodes(d, 8).map { it.value })
        else -> listOf("add", d.of(BuilderScripts.pool).id.value)
    }

    @Suppress("UNCHECKED_CAST")
    private fun rect(of: Any?) = (of as List<Float>).let { (l, t, r, b) -> Rect(l, t, r, b) }

    @Suppress("UNCHECKED_CAST")
    private fun offset(of: Any?) = (of as List<Float>).let { (x, y) -> Offset(x, y) }

    private var density = 1f

    @Suppress("UNCHECKED_CAST")
    override fun play(step: Step, app: Played): Any? {
        val (s, drag) = app.state to app.h.drag
        return when (step[0]) {
            "lay" -> {
                drag.cancel()
                density = step[3] as Float
                laid = (step[1] as List<List<Any?>>).associate { g ->
                    val ids = g[6] as List<Int>
                    val section = DeckSection.valueOf(g[0] as String)
                    val keys = (g[7] as List<*>?)?.let { ids.map { id -> s.groups.groupOf(CardId(id)) } }
                    section to GridGeometry(
                        bounds = rect(g[1]), origin = offset(g[2]), columns = if (section == DeckSection.MAIN) 10 else 15, cardWidth = g[3] as Float, cardHeight = g[4] as Float,
                        spacing = 0f, count = ids.size, placed = (g[5] as List<*>).map(::offset), ids = ids, bandKeys = keys, bandSets = g[8] as List<Int>?,
                    )
                }
                pool = step[2]?.let(::rect) ?: Rect.Zero
                DeckSection.entries.forEach(drag::unregister)
                laid.forEach(drag::register)
                drag.registerPool(pool)
                null
            }
            "carry" -> s.index.byId(CardId(step[2] as Int))?.let { card ->
                val (w, h) = step[4] as List<Int>
                drag.start(Held(card, (step[1] as String?)?.let(DeckSection::valueOf), step[3] as Int, IntSize(w, h), step[5] as Boolean, density), offset(step[6]))
                null
            }
            "to" -> drag.moveTo(offset(step[1]))
            "drop" -> {
                s.revealRequest = null
                val finger = drag.held?.finger == true
                val said = drag.drop()?.name
                if (finger) listOf(said, s.revealRequest?.let { listOf(it.section.name, it.position) }) else said
            }
            "cancel" -> { drag.cancel(); null }
            "undo" -> { s.undo(); null }
            "new" -> { s.newDeck(KeepFirst.NEVER); null }
            "groups" -> { app.h.setGroups(step[1] as Boolean); null }
            "ai edits" -> { s.setCards(s.deck.copy(main = s.deck.main.drop(2) + (step[1] as List<Int>).map(::CardId)), "Ai: changed"); null }
            "add" -> { CardActions.add(s, s.index.byId(CardId(step[1] as Int))!!); null }
            else -> error("no such step: $step")
        }
    }

    override fun left(app: Played): Map<String, Any?> {
        val drag = app.h.drag
        val deck = app.stands().filterKeys { it in setOf("main", "extra", "side", "payload", "undo", "redo", "unsaved") }
        return deck + mapOf(
            "held" to drag.held?.let { it.card.id.value },
            "lands" to drag.hover?.let { listOf(it.section?.name, it.index, it.accepted) },
            "preview" to when (val p = drag.preview) {
                null -> null
                is NeueDrag.Cells -> listOf("cells", p.section.name, p.order)
                is NeueDrag.Sets -> listOf("sets", p.section.name, p.sets)
            },
            "mark" to drag.mark?.let { listOf(it.first, it.second) },
            "words" to drag.destination(),
            "leaves" to drag.overPool,
            "refused" to drag.refused,
        )
    }
}

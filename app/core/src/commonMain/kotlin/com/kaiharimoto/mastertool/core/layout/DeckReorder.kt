package com.kaiharimoto.mastertool.core.layout

/**
 * Reordering by drag (1.0.39, kai: "dragging and dropping cards to adjust card order is
 * finnicky"). Keep the original targets still, mark the insertion edge and apply the
 * indicated order once, on release. A preview must never become the next hit map.
 *
 * Two shapes of it:
 *
 * - **Cells** (the deck As is, or with no groups): the grid's cells stay where they are
 *   and the cards move through them, one copy at a time. An order is the deck's positions
 *   in the order they will be drawn.
 * - **Sets** (Fitted and Separate): a copy set moves as one, within its group's block
 *   only (kai's choice), and what changes is the Fitted order (`DeckGroups.fitted`), never
 *   the deck's own. An order is card passcodes, each once.
 */
object DeckReorder {
    /** The insertion edge is on the original target card. A null order means no edit. */
    data class Landing(
        val index: Int,
        val order: List<Int>? = null,
        val edge: Pair<Int, Boolean>? = null,
        val accepted: Boolean = true,
    )

    /**
     * A single drag in section-local pixels. The origin may move as the pane scrolls. The boxes, groups
     * and starting order stay fixed. Crossing a gutter retains the last decision, including a refusal.
     */
    class Session(
        private val boxes: List<ItemBox>,
        private val source: Int,
        private val ids: List<Int> = emptyList(),
        private val groups: List<String?>? = null,
        sets: List<Int>? = null,
    ) {
        val grouped = groups != null && sets != null
        private val original = if (grouped) sets.orEmpty() else boxes.indices.toList()
        private val carried = if (grouped) ids.getOrNull(source) else source
        private val home = carried?.let(original::indexOf) ?: -1
        private var last = -1
        private var current = Landing(home, accepted = home >= 0)

        fun leave() {
            last = -1
            current = Landing(home, accepted = home >= 0)
        }

        fun at(x: Float, y: Float): Landing {
            if (home < 0 || carried == null || boxes.isEmpty()) return current
            val target = hit(boxes, x, y) ?: if (!grouped && pastEnd(boxes, x, y)) boxes.lastIndex else return current
            if (last == target) return current
            last = target
            val id = if (grouped) ids.getOrNull(target) else target
            val slot = id?.let(original::indexOf) ?: -1
            current = when {
                id == null || slot < 0 || groups?.getOrNull(target) != groups?.getOrNull(source) -> Landing(home, accepted = false)
                slot == home -> Landing(home)
                else -> {
                    val after = slot > home
                    // In a band the whole set moves. Anchor the bar to the first or last visible copy,
                    // including a double stacked vertically and sets wrapping onto the next row.
                    val by = if (grouped) {
                        val copies = boxes.filter { ids.getOrNull(it.index) == id }.sortedWith(compareBy({ it.top }, { it.left }))
                        (if (after) copies.last() else copies.first()).index
                    } else target
                    val order = if (grouped) moveSet(original, carried, id) else moveCell(original, source, slot)
                    Landing(slot, order, by to after)
                }
            }
            return current
        }
    }

    /**
     * The box [x], [y] is over, shrunk by [inset] of its size on every side, or null —
     * the inset is the hysteresis: a pointer on the line between two cards moves nothing.
     */
    fun hit(boxes: List<ItemBox>, x: Float, y: Float, inset: Float = 0.12f): Int? = boxes.firstOrNull { b ->
        val dx = (b.right - b.left) * inset
        val dy = (b.bottom - b.top) * inset
        x >= b.left + dx && x <= b.right - dx && y >= b.top + dy && y <= b.bottom - dy
    }?.index

    /**
     * Whether [x], [y] is past the last of [boxes] as they are read: below the last row, or
     * beside the last card in it — where a card goes to the end of the section.
     */
    fun pastEnd(boxes: List<ItemBox>, x: Float, y: Float): Boolean {
        val last = boxes.maxWithOrNull(compareBy({ it.top }, { it.left })) ?: return false
        return y > last.bottom || (y >= last.top && x > last.right)
    }

    /** [order] (positions, as drawn) with [held] moved into [slot]. */
    fun moveCell(order: List<Int>, held: Int, slot: Int): List<Int> {
        val rest = order - held
        return rest.toMutableList().apply { add(slot.coerceIn(0, rest.size), held) }
    }

    /**
     * [sets] (passcodes, each once) with [held] taking [target]'s place: after it when it
     * was before it, before it when it was after — the cards between close up.
     */
    fun moveSet(sets: List<Int>, held: Int, target: Int): List<Int> {
        val from = sets.indexOf(held)
        val to = sets.indexOf(target)
        if (from < 0 || to < 0 || from == to) return sets
        val rest = sets - held
        val at = rest.indexOf(target) + if (from < to) 1 else 0
        return rest.toMutableList().apply { add(at, held) }
    }
}

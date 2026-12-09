package com.kaiharimoto.mastertool.core.layout

/**
 * How the builder's page is shared between the pool, the deck and the side column: kai's layout 2, One side column
 * (`docs/neue-ui/LAYOUT.md`, 2026-12-08), on the grid of `NEUE-UI.md` — margins of 24, modules of 104 with gutters of 16
 * (a pane of n modules is `120n − 16`), panes 32 apart.
 *
 * At full width the pool is 3 modules at the left margin, the column 3 at the right (4 with Ai docked, which replaces both
 * of its parts), and the deck everything between. **The deck keeps [DECK_FLOOR]**: below it these give way, in this order,
 * each only while the deck still needs it — (1) the pool narrows to 2 modules; (2) the column narrows: Ai to 3 modules,
 * Groups and the card to Groups alone at 2 (the card part goes: reading a card is then the viewer's); the card alone does
 * not narrow; (3) the pool becomes a layer; (4) the column becomes a layer. A step depends on the width alone, and between
 * steps the panes keep whole modules while the deck takes every pixel of change. A layer comes out over the deck when it is
 * asked for and never re-fits it. A pane the person hid stays hidden at any width, and the steps skip it.
 *
 * Every width here is **physical**: dp at an interface scale of one. The screen divides by the scale when it lays them out,
 * so the interface scale grows what is inside the panes and never the panes themselves. `LayoutWidthsTest` holds it to the
 * spec's table.
 *
 * A phone upright is `TallBuilder`'s; a phone lying down keeps its own arithmetic ([phone]).
 */
object PaneBudget {
    const val MARGIN = 24
    const val PANE_GAP = 32

    /** A pane of [n] modules: 2 → 224, 3 → 344, 4 → 464. */
    fun modules(n: Int): Int = 120 * n - 16

    val POOL = modules(3)
    val POOL_NARROW = modules(2)
    val COLUMN = modules(3)
    val AI = modules(4)
    val AI_NARROW = modules(3)
    val GROUPS_ALONE = modules(2)

    /** The least the deck keeps beside the panes. */
    const val DECK_FLOOR = 520

    /** The deck's row over it: a line and a gap on the desk, a touch row and a gap on a tablet. */
    const val ROW = 24 + 8
    const val TOUCH_ROW = 48 + 8

    /** Paper kept under the deck's last section. */
    const val FOOT = 24

    /** What the side column holds. */
    enum class Holds {
        /** Groups on top and the card being read under it: the default with groups on. */
        GROUPS_AND_CARD,

        /** Groups alone, the card part given up to the deck's floor (step 2). */
        GROUPS,

        /** The card alone: groups off. */
        CARD,

        /** Ai, docked, in place of both parts. */
        AI,

        /** Nothing: the person hid it. */
        NONE,
    }

    data class Panes(
        /** The pool's width beside the deck; zero when hidden or a layer. */
        val pool: Int,
        /** The width hid the pool: it comes out over the deck as a layer when asked for. */
        val poolLayer: Boolean,
        /** The side column's width beside the deck; zero when hidden or a layer. */
        val column: Int,
        /** The width hid the column: it comes out over the deck as a layer when asked for. */
        val columnLayer: Boolean,
        val holds: Holds,
        /** The deck's box: its width between the panes, and its height under its row and over the foot. */
        val deck: Int,
        val deckHeight: Int,
        /** The last of §2's steps the width took, 0 to 4. */
        val step: Int,
    ) {
        /** How wide the pool stands when it comes out as a layer. */
        val poolLayerWidth: Int get() = POOL

        /** How wide the column stands when it comes out as a layer. */
        val columnLayerWidth: Int get() = if (holds == Holds.AI) AI else COLUMN
    }

    /**
     * The panes for a page [width] × [height] dp (the window under its bar). [groupsOn] is the builder's Groups; [aiDocked]
     * puts Ai in the column; [poolHidden] and [columnHidden] are the person's own Hide (Ctrl B, Ctrl J).
     */
    fun solve(
        width: Int,
        height: Int,
        touch: Boolean,
        groupsOn: Boolean,
        aiDocked: Boolean,
        poolHidden: Boolean,
        columnHidden: Boolean,
    ): Panes {
        var holds = when {
            aiDocked -> Holds.AI
            columnHidden -> Holds.NONE
            groupsOn -> Holds.GROUPS_AND_CARD
            else -> Holds.CARD
        }
        var pool = if (poolHidden) 0 else POOL
        var column = when (holds) {
            Holds.AI -> AI
            Holds.NONE -> 0
            else -> COLUMN
        }
        var poolLayer = false
        var columnLayer = false
        var step = 0
        fun deck() = width - 2 * MARGIN - pool - column - PANE_GAP * ((if (pool > 0) 1 else 0) + (if (column > 0) 1 else 0))
        if (deck() < DECK_FLOOR && pool == POOL) {
            pool = POOL_NARROW
            step = 1
        }
        if (deck() < DECK_FLOOR) {
            when (holds) {
                Holds.AI -> if (column == AI) {
                    column = AI_NARROW
                    step = 2
                }
                Holds.GROUPS_AND_CARD -> {
                    holds = Holds.GROUPS
                    column = GROUPS_ALONE
                    step = 2
                }
                else -> Unit
            }
        }
        if (deck() < DECK_FLOOR && pool > 0) {
            pool = 0
            poolLayer = true
            step = 3
        }
        if (deck() < DECK_FLOOR && column > 0) {
            column = 0
            columnLayer = true
            step = 4
        }
        val deckHeight = height - (if (touch) TOUCH_ROW else ROW) - FOOT
        return Panes(pool, poolLayer, column, columnLayer, holds, deck().coerceAtLeast(0), deckHeight.coerceAtLeast(0), step)
    }

    /** A phone lying down: the index strip, the pool and the deck. */
    data class PhonePanes(val rail: Float, val pool: Float, val deck: Float)

    const val TOUCH_RAIL = 56f
    const val RULE = 7f

    /** A phone lying down (v1.3.5): the pool's share of the width, and its least. */
    const val PHONE_POOL_SHARE = 0.4f
    const val PHONE_POOL_MIN = 240f

    /** The least a phone's deck keeps: under it the pool gives way, since a deck is the point. */
    const val PHONE_DECK_MIN = 280f

    /**
     * A phone lying down (v1.3.5): the index strip, the pool at [PHONE_POOL_SHARE] of the width, and the deck the rest.
     * No column — a tap opens the card large — and the groups a tab of the pool's. There is no [DECK_FLOOR]; a phone is
     * narrower than it. The pool gives way before the deck falls under [PHONE_DECK_MIN].
     */
    fun phone(window: Float, railOut: Boolean, poolVisible: Boolean): PhonePanes {
        val rail = if (railOut) TOUCH_RAIL else 0f
        val room = (window - rail).coerceAtLeast(0f)
        val pool = if (!poolVisible) {
            0f
        } else {
            (room * PHONE_POOL_SHARE).coerceAtLeast(PHONE_POOL_MIN)
                .coerceAtMost((room - RULE - PHONE_DECK_MIN).coerceAtLeast(0f))
        }
        val deck = (room - pool - (if (pool > 0f) RULE else 0f)).coerceAtLeast(0f)
        return PhonePanes(rail, pool, deck)
    }

    /** A phone upright (board 09): the deck at the width less two margins of 16, held to half the height its row leaves. */
    data class TallPanes(val deck: Int, val deckHeight: Int)

    const val PHONE_MARGIN = 16
    const val PHONE_BAR = 48
    const val PHONE_TABS = 56

    /** The deck of a phone upright [width] × [height] dp (the whole window): the dock under it keeps the other half. */
    fun tall(width: Int, height: Int): TallPanes =
        TallPanes(width - 2 * PHONE_MARGIN, (height - PHONE_BAR - ROW - PHONE_TABS) / 2)
}

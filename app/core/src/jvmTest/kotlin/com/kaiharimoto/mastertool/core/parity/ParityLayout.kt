package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.layout.BandLayout
import com.kaiharimoto.mastertool.core.layout.BandMemory
import com.kaiharimoto.mastertool.core.layout.BandSolves
import com.kaiharimoto.mastertool.core.layout.DeckBox
import com.kaiharimoto.mastertool.core.layout.DeckFit
import com.kaiharimoto.mastertool.core.layout.DeckFitter
import com.kaiharimoto.mastertool.core.layout.DeckLabels
import com.kaiharimoto.mastertool.core.layout.DeckList
import com.kaiharimoto.mastertool.core.layout.DeckReorder
import com.kaiharimoto.mastertool.core.layout.DeckZoom
import com.kaiharimoto.mastertool.core.layout.EdgeReveal
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.layout.GroupBands
import com.kaiharimoto.mastertool.core.layout.GroupPieces
import com.kaiharimoto.mastertool.core.layout.GroupRows
import com.kaiharimoto.mastertool.core.layout.PaneBudget
import com.kaiharimoto.mastertool.core.layout.PieceLayout
import com.kaiharimoto.mastertool.core.layout.ScreenOrientation
import com.kaiharimoto.mastertool.core.layout.ToolFold
import com.kaiharimoto.mastertool.core.layout.SectionFit
import com.kaiharimoto.mastertool.core.layout.SectionFitRequest
import com.kaiharimoto.mastertool.core.layout.GridDropResolver
import com.kaiharimoto.mastertool.core.layout.GridFitter
import com.kaiharimoto.mastertool.core.layout.GridRegion
import com.kaiharimoto.mastertool.core.layout.GridStep
import com.kaiharimoto.mastertool.core.layout.ItemBox
import com.kaiharimoto.mastertool.core.layout.Revealed
import com.kaiharimoto.mastertool.core.layout.StepDirection
import com.kaiharimoto.mastertool.core.layout.StragglerSlide
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * How the builder lays the deck out (R3, `core/layout/`): the deck fitted to its column, its groups as pieces, Fitted's
 * bands and Separate's rows, reordering by drag, the wheel's zoom, the decklist picture's arithmetic, the grid the drops
 * and the arrow keys run on, the window's folded bars and the panes' widths. The Rust port places every card where these
 * answers do.
 *
 * Floats go in and come out as `Float.toString()`'s text, which reads back as the same float (`toFloatOrNull` on both
 * sides) and writes every NaN alike. Cards are made-up passcodes from 900000001 up.
 */
internal object ParityLayout {
    // Six lanes, not one a Kotlin file: every lane costs each run of the negative controls a copy of the whole folder.
    fun lanes(): List<ParityLane> = listOf(
        ParityLane(
            "deck-fit", "com.kaiharimoto.mastertool.core.layout: DeckFitter (plan, stack, phoneColumns), DeckLabels (place, stack), DeckBox (plain, fitted), DeckZoom (wheel, approach, centring), DeckList (stacks, kindOf, split)",
            deckFit() + deckZoom() + deckList(),
        ),
        deckReorder(),
        grid(),
        ParityLane("group-bands", "com.kaiharimoto.mastertool.core.layout: GroupBands.layout (and BandSolves), BandLayout (memory, setOrder, pieces), BandMemory, GroupArrangement, GroupRows.layout", groupBands() + groupRows()),
        groupPieces(),
        ParityLane("panes", "com.kaiharimoto.mastertool.core.layout: EdgeReveal (next, onTap; Revealed), PaneBudget (solve, phone, tall, modules; Holds), FormFactor, ScreenOrientation, ToolFold", edgeReveal() + paneBudget() + toolFold()),
    )

    // ---------------------------------------------------------------------------------------------------------
    // Floats and the shapes the lanes share.
    // ---------------------------------------------------------------------------------------------------------

    private fun text(f: Float): String = f.toString()

    private fun floats(xs: List<Float>): JsonArray = buildJsonArray { xs.forEach { add(text(it)) } }

    private fun ints(xs: List<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun nullableInts(xs: List<Int?>): JsonArray = buildJsonArray { xs.forEach { add(it?.let(::JsonPrimitive) ?: JsonNull) } }

    private fun strings(xs: List<String?>): JsonArray = buildJsonArray { xs.forEach { add(it?.let(::JsonPrimitive) ?: JsonNull) } }

    /**
     * A sweep as one line of text, each item as Kotlin writes it (a float by `Float.toString`) and a null as a dash. One
     * value where a list would be many: the negative controls change every value of an answer in turn.
     */
    private fun line(xs: List<Any?>, by: String = ","): String = xs.joinToString(by) { it?.toString() ?: "-" }

    private fun up(f: Float): Float = Math.nextUp(f)

    private fun down(f: Float): Float = Math.nextDown(f)

    // ---------------------------------------------------------------------------------------------------------
    // ToolFold (core/layout/ToolFold.kt): a bar of tools that folds into More as its width runs out.
    // ---------------------------------------------------------------------------------------------------------

    /** Each bar at every width that changes what fits: its own sums, a hair either side, and none. */
    private fun toolFold(): List<ParityCase> {
        val bars = listOf(
            listOf(),
            listOf(48f to 0),
            listOf(48f to 0, 61.5f to 2, 61.5f to 2, 90f to 1, 40f to 2, 52f to 3, 58.25f to 3, 44f to 3, 60f to 2, 70f to 3, 60f to 1, 50f to 2, 120f to 4),
            listOf(30f to 1, 30f to 1, 30f to 1, 30f to 0, 30f to 1),
            listOf(100f to 5, 1f to 1, 100f to 5, 0f to 9, 33.3f to -1),
        )
        return bars.flatMapIndexed { b, bar ->
            listOf(0f to 0f, 4f to 60f, 0.1f to 33.3f).map { (gap, more) ->
                val tools = bar.map { (width, rank) -> ToolFold.Tool(width, rank) }
                val sums = (0..bar.size).flatMap { n ->
                    val sum = bar.take(n).sumOf { it.first.toDouble() }.toFloat() + gap * n
                    listOf(sum, sum - gap, sum + more).flatMap { listOf(down(it), it, up(it)) }
                }
                val widths = sums + listOf(-1f, 10_000f, Float.NaN)
                ParityCase(
                    "fold: bar ${b + 1}, gap $gap, more $more",
                    buildJsonObject {
                        put("op", "fold"); put("tools", buildJsonArray { bar.forEach { (width, rank) -> add(buildJsonArray { add(text(width)); add(rank) }) } })
                        put("gap", text(gap)); put("more", text(more)); put("widths", floats(widths))
                    },
                    buildJsonObject {
                        put("fits", line(widths.map { w -> val fit = ToolFold.fit(tools, w, gap, more); "${line(fit.shown.sorted(), "")}/${line(fit.folded, "")}/${fit.overflows}" }, " "))
                    },
                )
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // EdgeReveal (core/layout/EdgeReveal.kt): the window's folded bars.
    // ---------------------------------------------------------------------------------------------------------

    /** A state as three letters: L for the rail, T for the top bars, B for the footer, a dash where one is folded. */
    private fun revealed(r: Revealed): String = (if (r.left) "L" else "-") + (if (r.top) "T" else "-") + (if (r.bottom) "B" else "-")

    private fun revealedOf(word: String): Revealed = Revealed(left = word[0] == 'L', top = word[1] == 'T', bottom = word[2] == 'B')

    private val states = listOf("---", "L--", "-T-", "--B", "LT-", "L-B", "-TB", "LTB")

    private fun edgeReveal(): List<ParityCase> {
        // A window 800 high, the rail 40 wide, the top bars 48 high and the footer 40: every edge exactly, either side.
        val height = 800f
        val rail = 40f
        val topBars = 48f
        val footer = 40f
        val pointers: List<Pair<Float?, Float?>> = listOf(
            null to 400f, 400f to null, null to null,
            0f to 400f, EdgeReveal.EDGE to 400f, up(EdgeReveal.EDGE) to 400f, rail + EdgeReveal.SLACK to 400f, up(rail + EdgeReveal.SLACK) to 400f,
            400f to 0f, 400f to EdgeReveal.EDGE, 400f to up(EdgeReveal.EDGE), 400f to topBars + EdgeReveal.SLACK, 400f to up(topBars + EdgeReveal.SLACK),
            400f to height - footer - EdgeReveal.SLACK, 400f to down(height - footer - EdgeReveal.SLACK),
            400f to height - EdgeReveal.EDGE, 400f to down(height - EdgeReveal.EDGE), 0f to 0f, 0f to height, -5f to -5f, Float.NaN to 400f,
        )
        val taps = listOf(
            0f to 0f, 30f to 20f, 30f to 300f, 200f to 20f, 200f to 50f, 50f to 300f, 70f to 300f, 600f to 600f, 24f to 24f, up(24f) to up(24f),
            48f to 48f, 56f to 56f, 24f to 100f, up(24f) to 100f, 100f to up(24f), 100f to up(48f), up(56f) to 100f,
        )
        val combos = listOf(false, true).flatMap { i -> listOf(false, true).flatMap { h -> listOf(false, true).map { u -> Triple(i, h, u) } } }
        return buildList {
            add(ParityCase("edge constants", buildJsonObject { put("op", "edgeConstants") }, buildJsonObject {
                put("edge", text(EdgeReveal.EDGE)); put("slack", text(EdgeReveal.SLACK)); put("none", revealed(Revealed.NONE))
            }))
            for (state in states) {
                add(ParityCase(
                    "the bars from $state",
                    buildJsonObject {
                        put("op", "reveal"); put("current", state)
                        put("bars", floats(listOf(height, rail, topBars, footer)))
                        put("pointers", buildJsonArray { pointers.forEach { (x, y) -> add(buildJsonArray { add(x?.let { JsonPrimitive(text(it)) } ?: JsonNull); add(y?.let { JsonPrimitive(text(it)) } ?: JsonNull) }) } })
                        // The top strip 24, the left strip 24, the top bars 48 and the rail 56.
                        put("strips", floats(listOf(24f, 24f, 48f, 56f)))
                        put("taps", buildJsonArray { taps.forEach { (x, y) -> add(floats(listOf(x, y))) } })
                    },
                    buildJsonObject {
                        // Each answer named by immersive, holdTop and suppress.
                        for ((immersive, holdTop, suppress) in combos) {
                            put("next $immersive $holdTop $suppress", line(pointers.map { (x, y) -> revealed(EdgeReveal.next(revealedOf(state), x, y, height, rail, topBars, footer, immersive, holdTop, suppress)) }, " "))
                        }
                        for (immersive in listOf(false, true)) {
                            put("onTap $immersive", line(taps.map { (x, y) -> revealed(EdgeReveal.onTap(revealedOf(state), x, y, 24f, 24f, 48f, 56f, immersive)) }, " "))
                        }
                    },
                ))
            }
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // The grid (core/layout/GridFit.kt, GridStep.kt, GridRegion.kt, GridDropResolver.kt): how many columns a section
    // takes, where the arrow keys go, a group's outline, and where a dragged card drops.
    // ---------------------------------------------------------------------------------------------------------

    private fun boxJson(b: ItemBox): JsonArray = buildJsonArray { add(b.index); add(text(b.left)); add(text(b.top)); add(text(b.right)); add(text(b.bottom)) }

    /** [count] cards [w] by [h] in rows of [columns], [gap] apart, each box's index its position. */
    private fun gridBoxes(count: Int, columns: Int, w: Float, h: Float, gap: Float): List<ItemBox> = List(count) { i ->
        val left = (i % columns) * (w + gap)
        val top = (i / columns) * (h + gap)
        ItemBox(i, left, top, left + w, top + h)
    }

    private fun grid(): ParityLane = ParityLane(
        "grid", "com.kaiharimoto.mastertool.core.layout: GridFitter (fit, stableFit, requiredHeight), GridStep.move, GridRegion (outline, isConnected; RegionRing), GridDropResolver (insertionIndex, anchor; ItemBox)",
        buildList {
            // GridStep.move: every index of a grid and one either side, in every direction.
            val shapes = listOf(0 to 10, 1 to 10, 7 to 3, 9 to 3, 10 to 10, 11 to 10, 13 to 5, 40 to 10, 43 to 10, 60 to 15, 5 to 1, 5 to 0, 5 to -2, 3 to 7)
            for ((count, columns) in shapes) {
                add(ParityCase("move $count in $columns", buildJsonObject { put("op", "move"); put("count", count); put("columns", columns) }, buildJsonObject {
                    for (d in StepDirection.entries) put(d.name, line((-1..count).map { GridStep.move(it, count, columns, d) }))
                }))
            }
            // A step down past an Int wraps.
            for ((index, count, columns) in listOf(Triple(Int.MAX_VALUE - 1, Int.MAX_VALUE, 10), Triple(Int.MAX_VALUE - 3, Int.MAX_VALUE, Int.MAX_VALUE), Triple(5, Int.MAX_VALUE, Int.MAX_VALUE))) {
                add(ParityCase("move $index of $count in $columns", buildJsonObject { put("op", "moveOne"); put("index", index); put("count", count); put("columns", columns) }, buildJsonObject {
                    for (d in StepDirection.entries) put(d.name, GridStep.move(index, count, columns, d)?.let(::JsonPrimitive) ?: JsonNull)
                }))
            }

            // GridFitter: the fewest columns that fit, the counts and rooms of a pane and their edges.
            class Fit(val count: Int, val baseline: Int, val w: Float, val h: Float, val spacing: Float, val aspect: Float, val min: Int, val max: Int)
            val aspect = 0.686f
            val fits = listOf(
                Fit(40, 40, 1000f, 600f, 8f, aspect, 5, 15), Fit(40, 40, 1000f, 900f, 8f, aspect, 5, 15), Fit(60, 40, 1000f, 600f, 8f, aspect, 5, 15),
                Fit(0, 40, 1000f, 600f, 8f, aspect, 5, 15), Fit(-3, 0, 1000f, 600f, 8f, aspect, 5, 15), Fit(40, 40, 0f, 600f, 8f, aspect, 5, 15),
                Fit(40, 40, 1000f, -1f, 8f, aspect, 5, 15), Fit(40, 40, 1000f, 600f, 8f, 0f, 5, 15), Fit(40, 40, 1000f, 600f, 8f, aspect, 0, 0),
                Fit(40, 40, 1000f, 600f, 8f, aspect, 12, 3), Fit(40, 40, 1000f, 100f, 8f, aspect, 1, 15), Fit(15, 15, 600f, 120f, 4f, aspect, 1, 15),
                Fit(40, 40, 100f, 600f, 30f, aspect, 1, 15), Fit(40, 40, 1000f, Float.POSITIVE_INFINITY, 8f, aspect, 3, 15),
                Fit(40, 40, Float.NaN, 600f, 8f, aspect, 3, 15), Fit(40, 40, 1000f, Float.NaN, 8f, aspect, 3, 15), Fit(7, 7, 300f, 300f, 0f, 1f, 1, 7),
                Fit(41, 40, 1000f, 850f, 8f, aspect, 5, 15), Fit(1, 1, 50f, 50f, 0f, 1f, 1, 3), Fit(3, 3, 300f, 100f, 0f, 1f, 1, 3),
            )
            fits.forEachIndexed { i, f ->
                add(ParityCase("fit $i", buildJsonObject {
                    put("op", "fit"); put("count", f.count); put("baseline", f.baseline); put("room", floats(listOf(f.w, f.h))); put("spacing", text(f.spacing))
                    put("aspect", text(f.aspect)); put("columns", ints(listOf(f.min, f.max)))
                }, buildJsonObject {
                    val plain = GridFitter.fit(f.count, f.w, f.h, f.spacing, f.aspect, f.min, f.max)
                    val stable = GridFitter.stableFit(f.count, f.baseline, f.w, f.h, f.spacing, f.aspect, f.min, f.max)
                    put("fit", buildJsonArray { add(plain.columns); add(plain.fits) })
                    put("stableFit", buildJsonArray { add(stable.columns); add(stable.fits) })
                }))
            }
            // The exact height at which a column count fits, and a float either side of it.
            val exact = GridFitter.requiredHeight(40, 8, 1000f, 8f, aspect)
            for (h in listOf(exact, down(exact), up(exact))) {
                add(ParityCase("fit at ${text(h)}", buildJsonObject {
                    put("op", "fit"); put("count", 40); put("baseline", 0); put("room", floats(listOf(1000f, h))); put("spacing", text(8f)); put("aspect", text(aspect)); put("columns", ints(listOf(5, 15)))
                }, buildJsonObject {
                    val plain = GridFitter.fit(40, 1000f, h, 8f, aspect, 5, 15)
                    put("fit", buildJsonArray { add(plain.columns); add(plain.fits) })
                    put("stableFit", buildJsonArray { add(plain.columns); add(plain.fits) })
                }))
            }
            val heights = listOf(
                listOf(40f, 10f, 1000f, 8f, aspect), listOf(41f, 10f, 1000f, 8f, aspect), listOf(0f, 10f, 1000f, 8f, aspect), listOf(40f, 0f, 1000f, 8f, aspect),
                listOf(40f, 10f, 72f, 8f, aspect), listOf(40f, 10f, 73f, 8f, aspect), listOf(40f, 10f, 1000f, 0f, 0.7f), listOf(1f, 1f, 0.1f, 0f, 3f),
                listOf(60f, 15f, 1234.5f, 3.25f, aspect), listOf(7f, 3f, 100f, -10f, 1f), listOf(16777217f, 1f, 100f, 0f, 1f), listOf(40f, 10f, 1000f, 8f, 0f),
            )
            heights.forEachIndexed { i, (count, columns, width, spacing, a) ->
                add(ParityCase("requiredHeight $i", buildJsonObject {
                    put("op", "requiredHeight"); put("count", count.toInt()); put("columns", columns.toInt()); put("width", text(width)); put("spacing", text(spacing)); put("aspect", text(a))
                }, buildJsonObject { put("height", text(GridFitter.requiredHeight(count.toInt(), columns.toInt(), width, spacing, a))) }))
            }

            // GridRegion: shapes as rows of a grid, '#' a cell; then cells given in other orders, and spills of a row.
            val shapes2 = listOf(
                "#" to 1, "##" to 2, "#.\n.#" to 2, ".#\n#." to 2, "###\n#.#\n###" to 3, "###\n#.#\n#.#" to 3, "##.\n.##" to 3, "#.#\n.#.\n#.#" to 3,
                "#####\n#...#\n#.#.#\n#...#\n#####" to 5, "####\n####" to 4, "#..#\n####\n#..#" to 4, ".##.\n#..#\n.##." to 4,
                "##########\n##########\n##########\n##########" to 10, "#.#.#.#.#.\n.#.#.#.#.#\n#.#.#.#.#." to 10,
                "###############\n#.............#\n###############" to 15, "..........\n..........\n....##....\n....##...." to 10,
            )
            shapes2.forEachIndexed { i, (picture, columns) ->
                val cells = picture.split('\n').flatMapIndexed { r, line -> line.mapIndexedNotNull { c, ch -> if (ch == '#') r * columns + c else null } }
                add(regionCase("region $i", cells, columns))
            }
            val ring = listOf(0, 1, 2, 3, 13, 23, 33, 32, 31, 30, 20, 10)
            add(regionCase("a ring given backwards", ring.reversed(), 10))
            add(regionCase("a ring given out of order", listOf(23, 0, 31, 2, 10, 33, 1, 20, 3, 30, 13, 32), 10))
            add(regionCase("cells given twice and negative ones", listOf(5, 5, -1, 6, -10, 15, 6), 10))
            add(regionCase("no cells", emptyList(), 10))
            add(regionCase("only negative cells", listOf(-1, -5), 10))
            add(regionCase("columns of none", listOf(0, 1, 2, 4), 0))
            add(regionCase("a column", (0 until 30).toList(), 1))
            add(regionCase("far down the grid", listOf(990, 991, 1000, 1011), 10))
            add(regionCase("a row wrapping", listOf(8, 9, 10, 11), 10))

            // GridDropResolver: a ten-wide grid with a ragged last row, the cursor swept along every row and over the gaps.
            val tens = gridBoxes(43, 10, 60f, 88f, 8f)
            val xs = listOf(-20f, 0f, 29f, 30f, up(30f), 63f, 64f, 97f, 98f, 300f, 650f, 669f, 700f, Float.NaN)
            val ys = listOf(-50f, 0f, 44f, 90f, 91f, 140f, 380f, 400f, 1000f)
            for (y in ys) {
                add(dropCase("tens at y ${text(y)}", tens, xs, y, 20f, 0f, null))
            }
            // With the last answer and a hysteresis: a step of one held until the cursor is past the boundary by it.
            // Each centre is 30 + 68i: the boundary either side of the last answer, and the hysteresis either side of it.
            for (previous in listOf(3, 4, 5, 7, 43)) {
                val near = listOf(previous - 1, previous).flatMap { i -> val c = 30f + 68f * i; listOf(c - 7f, c - 6f, c - 1f, c, c + 1f, c + 6f, c + 7f) }
                add(dropCase("tens damped from $previous", tens, near, 44f, 20f, 6f, previous))
            }
            add(dropCase("no boxes", emptyList(), listOf(0f, 50f), 0f, 20f, 0f, null))
            // Boxes out of order, indices that are not their places, rows within the tolerance and just past it.
            val loose = listOf(
                ItemBox(7, 200f, 10f, 260f, 98f), ItemBox(2, 0f, 0f, 60f, 88f), ItemBox(5, 100f, 3f, 160f, 91f), ItemBox(9, 0f, 100f, 60f, 188f),
                ItemBox(11, 100f, 130f, 160f, 218f), ItemBox(4, 300f, 31f, 360f, 119f),
            )
            for (y in listOf(0f, 44f, 60f, 75f, 144f, 174f, 400f)) {
                add(dropCase("loose at y ${text(y)}", loose, listOf(-1f, 30f, 31f, 130f, 131f, 230f, 330f, 500f), y, 30f, 0f, null))
            }
            for (previous in listOf(2, 5, 6, 8, 12)) {
                add(dropCase("loose damped from $previous", loose, listOf(20f, 30f, 36f, 40f, 125f, 130f, 136f, 300f), 44f, 30f, 6f, previous))
            }
            // Boxes of different heights: a row is found by its first box's centre, in the order of the centres.
            val tall = listOf(ItemBox(0, 0f, 0f, 10f, 200f), ItemBox(1, 20f, 50f, 30f, 60f), ItemBox(2, 40f, 40f, 50f, 50f), ItemBox(3, 60f, 150f, 70f, 160f), ItemBox(4, 80f, 90f, 90f, 130f))
            for (y in listOf(0f, 45f, 55f, 100f, 110f, 155f, 300f)) {
                add(dropCase("tall and short at y ${text(y)}", tall, listOf(5f, 15f, 25f, 45f, 65f, 85f, 95f), y, 12f, 0f, null))
            }
            // Two rows tied for nearest: the first wins.
            val tied = listOf(ItemBox(0, 0f, 0f, 10f, 10f), ItemBox(1, 0f, 20f, 10f, 30f))
            add(dropCase("tied rows", tied, listOf(5f, 11f), 15f, 1f, 0f, null))
        },
    )

    private fun regionCase(name: String, cells: List<Int>, columns: Int): ParityCase {
        val rings = GridRegion.outline(cells, columns)
        return ParityCase(name, buildJsonObject { put("op", "region"); put("cells", ints(cells)); put("columns", columns) }, buildJsonObject {
            put("outline", buildJsonArray {
                rings.forEach { r ->
                    add(buildJsonObject {
                        put("corners", buildJsonArray { r.corners.forEach { p -> add(buildJsonArray { add(p.x); add(p.y) }) } })
                        put("signedArea2", r.signedArea2); put("isHole", r.isHole)
                    })
                }
            })
            put("isConnected", GridRegion.isConnected(cells, columns))
        })
    }

    private fun dropCase(name: String, boxes: List<ItemBox>, xs: List<Float>, y: Float, tolerance: Float, hysteresis: Float, previous: Int?): ParityCase =
        ParityCase(name, buildJsonObject {
            put("op", "drop"); put("boxes", buildJsonArray { boxes.forEach { add(boxJson(it)) } }); put("xs", floats(xs)); put("y", text(y))
            put("tolerance", text(tolerance)); put("hysteresis", text(hysteresis)); put("previous", previous?.let(::JsonPrimitive) ?: JsonNull)
        }, buildJsonObject {
            val indices = xs.map { x -> GridDropResolver.insertionIndex(boxes, x, y, tolerance, hysteresis, previous) }
            put("insertionIndex", line(indices))
            put("anchor", line((indices + listOf(-1, 0, boxes.size, boxes.size + 1)).map { index ->
                val (by, right) = GridDropResolver.anchor(boxes, y, tolerance, index)
                "$by:$right"
            }, " "))
        })

    // ---------------------------------------------------------------------------------------------------------
    // Decks as the lanes write them: each position's made-up passcode and its group, a key a letter ('.' for none).
    // ---------------------------------------------------------------------------------------------------------

    private class Deck(val ids: List<Int>, val keys: List<String?>, val order: List<String>)

    private const val BASE = 900_000_000

    /** Groups (a key, or null) of copy sets (card, copies), in the deck's order; the order is the groups' as written. */
    private fun deck(vararg groups: Pair<String?, List<Pair<Int, Int>>>): Deck {
        val ids = mutableListOf<Int>()
        val keys = mutableListOf<String?>()
        groups.forEach { (key, sets) -> sets.forEach { (card, n) -> repeat(n) { ids += BASE + card; keys += key } } }
        return Deck(ids, keys, groups.mapNotNull { it.first })
    }

    /** The same deck read in another order, as a deck sorted by card type interleaves its groups. */
    private fun shuffled(d: Deck, seed: Long): Deck {
        val random = SplitMix(seed)
        val order = d.ids.indices.toMutableList()
        for (i in order.indices.reversed()) {
            val j = random.below(i + 1)
            val t = order[i]; order[i] = order[j]; order[j] = t
        }
        return Deck(order.map { d.ids[it] }, order.map { d.keys[it] }, d.order)
    }

    private fun keysText(keys: List<String?>): String = keys.joinToString("") { it ?: "." }

    /** A deck as its passcodes less [BASE], one line, and its keys a letter a position where they are all one letter. */
    private fun deckJson(d: Deck): JsonObject = buildJsonObject {
        put("base", BASE); put("cards", line(d.ids.map { it - BASE }))
        if (d.keys.all { it == null || (it.length == 1 && it != ".") }) put("keys", keysText(d.keys)) else put("keys", strings(d.keys))
        put("order", buildJsonArray { d.order.forEach { add(it) } })
    }

    // The decks of the design run (1.0.37), as GroupBandsTest has them, with made-up passcodes and each group a letter.
    private val a = deck(
        "S" to listOf(1 to 3, 2 to 3, 3 to 2, 4 to 1),
        "E" to listOf(5 to 2, 6 to 2, 7 to 2, 8 to 1),
        "H" to listOf(9 to 3, 10 to 3, 11 to 2, 12 to 1),
        "B" to listOf(13 to 2, 14 to 2, 15 to 1, 16 to 1),
        null to listOf(17 to 2, 18 to 1, 19 to 2, 20 to 2, 21 to 1, 22 to 1),
    )
    private val b = deck(
        "N" to listOf(1 to 3, 2 to 3, 3 to 3, 4 to 2, 5 to 2, 6 to 1),
        "T" to listOf(7 to 3, 8 to 2, 9 to 2, 10 to 1),
        "H" to listOf(11 to 3, 12 to 3, 13 to 3),
        "B" to listOf(14 to 1, 15 to 2),
        null to listOf(16 to 3, 17 to 1, 18 to 1, 19 to 2),
    )
    private val big = deck(
        "N" to listOf(1 to 3, 2 to 3, 3 to 3, 4 to 2, 5 to 3, 6 to 2, 7 to 3, 8 to 1),
        "E" to listOf(9 to 3, 10 to 2, 11 to 1, 12 to 1, 13 to 1),
        "H" to listOf(14 to 3, 15 to 3, 16 to 2, 17 to 3, 18 to 2),
        "B" to listOf(19 to 2, 20 to 1, 21 to 2, 22 to 1),
        null to listOf(23 to 2, 24 to 1, 25 to 1, 26 to 2, 27 to 1, 28 to 1, 29 to 1),
    )
    private val singles = deck(
        "N" to (1..12).map { it to 1 } + (13 to 3),
        "H" to listOf(20 to 3, 21 to 3, 22 to 2, 23 to 1, 24 to 1),
        null to (30..44).map { it to 1 },
    )
    private val angelechy = deck(
        "C" to listOf(1 to 3, 2 to 3, 3 to 3, 4 to 1),
        "A" to listOf(5 to 3, 6 to 3, 7 to 3),
        "X" to listOf(8 to 3, 9 to 3, 10 to 3),
        "B" to listOf(11 to 2, 12 to 2),
        "R" to listOf(13 to 2, 14 to 1, 15 to 1, 16 to 2, 17 to 1, 18 to 1),
    )
    private val plainDeck = deck(null to (1..40).map { it to 1 })
    private val oneGroup = deck("A" to (1..13).map { it to 3 } + (14 to 1))
    private val small = deck("A" to listOf(1 to 3), "B" to listOf(2 to 2, 3 to 1), null to listOf(4 to 1))

    // ---------------------------------------------------------------------------------------------------------
    // DeckFitter, DeckLabels and DeckBox (core/layout/DeckFit.kt, DeckLabels.kt, DeckBox.kt): the deck's column sized.
    // ---------------------------------------------------------------------------------------------------------

    private fun requestJson(r: SectionFitRequest): JsonArray = buildJsonArray {
        add(r.count); add(r.columns); add(r.baselineCount); add(text(r.spacing)); add(r.collapsed); add(text(r.chromeHeight)); add(text(r.extraWidth)); add(text(r.extraHeight))
    }

    private fun sectionJson(s: SectionFit): JsonArray = buildJsonArray {
        add(s.columns); add(s.rows); add(text(s.cardWidth)); add(text(s.cardHeight)); add(text(s.gridHeight)); add(text(s.paneHeight))
    }

    private fun fitJson(f: DeckFit): JsonObject = buildJsonObject {
        put("contentWidth", text(f.contentWidth)); put("sections", buildJsonArray { f.sections.forEach { add(sectionJson(it)) } })
        put("totalHeight", text(f.totalHeight)); put("fits", f.fits)
    }

    private fun req(count: Int, columns: Int, baseline: Int, spacing: Float, collapsed: Boolean = false, chrome: Float = 0f, extraW: Float = 0f, extraH: Float = 0f) =
        SectionFitRequest(count, columns, baseline, spacing, collapsed, chrome, extraW, extraH)

    private fun deckFit(): List<ParityCase> =
        buildList {
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("minWidthFraction", text(DeckFitter.MIN_WIDTH_FRACTION)); put("phoneCardMinDp", text(DeckFitter.PHONE_CARD_MIN_DP))
                put("sectionGap", text(DeckBox.SECTION_GAP)); put("bandGap", text(DeckBox.BAND_GAP)); put("nameLine", text(DeckBox.NAME_LINE))
                put("mainColumns", DeckBox.MAIN_COLUMNS); put("otherColumns", DeckBox.OTHER_COLUMNS); put("aspect", text(DeckBox.ASPECT))
            }))
            val aspect = 0.686f
            val three = { main: Int -> listOf(req(main, 10, 40, 8f, chrome = 32f), req(15, 15, 15, 4f, chrome = 24f), req(12, 15, 15, 4f, chrome = 24f)) }
            class Plan(val name: String, val requests: List<SectionFitRequest>, val w: Float, val h: Float, val aspect: Float, val gap: Float)
            val plans = listOf(
                Plan("forty on a desk", three(40), 900f, 1000f, aspect, 16f),
                Plan("forty-one", three(41), 900f, 1000f, aspect, 16f),
                Plan("fifty", three(50), 900f, 1000f, aspect, 16f),
                Plan("sixty", three(60), 900f, 1000f, aspect, 16f),
                Plan("sixty in a wide pane", three(60), 2400f, 700f, aspect, 16f),
                Plan("forty in a tall pane", three(40), 600f, 2000f, aspect, 16f),
                Plan("empty extra and side", listOf(req(40, 10, 40, 8f), req(0, 15, 15, 4f), req(0, 15, 15, 4f)), 1000f, 900f, aspect, 0f),
                Plan("no baseline", listOf(req(3, 10, 0, 8f), req(0, 15, 0, 4f)), 1000f, 900f, aspect, 10f),
                Plan("collapsed side", listOf(req(40, 10, 40, 8f), req(15, 15, 15, 4f), req(15, 15, 15, 4f, collapsed = true, chrome = 20f)), 1000f, 900f, aspect, 12f),
                Plan("all collapsed", listOf(req(40, 10, 40, 8f, collapsed = true), req(15, 15, 15, 4f, collapsed = true)), 1000f, 900f, aspect, 12f),
                Plan("the pieces' gaps", listOf(req(44, 10, 44, 0f, extraW = 48f, extraH = 64f), req(15, 15, 15, 0f), req(15, 15, 15, 0f)), 1100f, 950f, aspect, 24f),
                Plan("too short for the floor", three(60), 1000f, 200f, aspect, 16f),
                Plan("no width", three(40), 0f, 900f, aspect, 16f),
                Plan("negative width", three(40), -5f, 900f, aspect, 16f),
                Plan("no aspect", three(40), 900f, 900f, 0f, 16f),
                Plan("a width that is not a number", three(40), Float.NaN, 900f, aspect, 16f),
                Plan("a height that is not a number", three(40), 900f, Float.NaN, aspect, 16f),
                Plan("an infinite width", three(40), Float.POSITIVE_INFINITY, 900f, aspect, 16f),
                Plan("nothing asked", emptyList(), 900f, 900f, aspect, 16f),
                Plan("no columns and a negative count", listOf(req(-7, 0, -3, 8f), req(15, -4, 15, 4f)), 900f, 900f, aspect, 0f),
                // 1 + 2^-24 is a tie between two floats: the chrome summed in doubles narrows to the even one.
                Plan("chrome on a tie", listOf(req(40, 10, 40, 8f, chrome = 1f), req(15, 15, 15, 4f, chrome = 5.9604645E-8f)), 900f, 1000f, aspect, 0f),
                Plan("chrome on a tie and no width", listOf(req(40, 10, 40, 8f, chrome = 1f), req(15, 15, 15, 4f, chrome = 5.9604645E-8f)), 0f, 1000f, aspect, 0f),
                // Found by a search: the gutters across a row, worked out in Float and widened, move the width's last bit.
                Plan("a Float's rounding in the gutters", listOf(req(51, 7, 40, 1.099179f, chrome = 18.447266f, extraW = 276.35193f), req(13, 13, 15, 24.092632f, chrome = 6.8463135f)), 1421.0022f, 611.2793f, aspect, 2.4060059f),
                Plan("chrome past a tie", listOf(req(40, 10, 40, 8f, chrome = 1f), req(15, 15, 15, 4f, chrome = 5.9604645E-8f), req(0, 15, 0, 0f, chrome = 1.0E-12f)), 900f, 1000f, aspect, 0f),
                Plan("negative zero chrome", listOf(req(40, 10, 40, 8f, chrome = -0f)), 900f, 1000f, aspect, -3f),
                Plan("negative zero chrome and no width", listOf(req(40, 10, 40, 8f, chrome = -0f)), 0f, 1000f, aspect, -3f),
                Plan("one section exactly", listOf(req(40, 10, 40, 0f)), 1000f, 584.6939f, 0.686f, 0f),
                Plan("odd spacing", listOf(req(37, 9, 40, 7.3f, chrome = 13.7f), req(11, 13, 15, 2.9f, chrome = 9.1f, extraW = 3.3f, extraH = 1.7f)), 777.7f, 888.8f, 0.7123f, 5.5f),
            )
            for (p in plans) {
                add(ParityCase("plan and stack: ${p.name}", buildJsonObject {
                    put("op", "fit"); put("requests", buildJsonArray { p.requests.forEach { add(requestJson(it)) } })
                    put("room", floats(listOf(p.w, p.h))); put("aspect", text(p.aspect)); put("paneGap", text(p.gap))
                }, buildJsonObject {
                    put("plan", fitJson(DeckFitter.plan(p.requests, p.w, p.h, p.aspect, p.gap)))
                    put("stack", fitJson(DeckFitter.stack(p.requests, p.w, p.h, p.aspect, p.gap)))
                }))
            }
            val widths = listOf(0f, -1f, Float.NaN, Float.POSITIVE_INFINITY, 287.9f, 288f, up(288f), 359f, 360f, 412f, 504f, down(504f), 720f, 800f, 1e30f, Float.MIN_VALUE)
            add(ParityCase("phoneColumns", buildJsonObject { put("op", "phoneColumns"); put("widths", floats(widths)) }, buildJsonObject {
                put("columns", ints(widths.map { DeckFitter.phoneColumns(it) }))
            }))
            class Labels(val name: String, val w: Float, val h: Float, val gutter: Float, val row: Float, val requests: List<SectionFitRequest>, val labelled: List<Boolean>)
            val plainThree = listOf(req(40, 10, 40, 4f), req(15, 15, 15, 4f), req(15, 15, 15, 4f))
            val labels = listOf(
                Labels("height-limited", 1600f, 700f, 60f, 20f, plainThree, listOf(false, true, true)),
                Labels("width-limited", 700f, 1600f, 60f, 20f, plainThree, listOf(false, true, true)),
                Labels("labels on every section", 1000f, 1000f, 40f, 24f, plainThree, listOf(true, true, true)),
                Labels("fewer flags than sections", 1000f, 1000f, 40f, 24f, plainThree, listOf(true)),
                Labels("no labels", 1000f, 1000f, 40f, 24f, plainThree, emptyList()),
                Labels("a gutter wider than the room", 50f, 1000f, 40f, 24f, plainThree, listOf(false, true, true)),
                Labels("no gutter and no row", 1000f, 1000f, 0f, 0f, plainThree, listOf(false, true, true)),
            )
            for (l in labels) {
                add(ParityCase("labels: ${l.name}", buildJsonObject {
                    put("op", "labels"); put("room", floats(listOf(l.w, l.h))); put("aspect", text(0.686f)); put("gutter", text(l.gutter)); put("row", text(l.row))
                    put("requests", buildJsonArray { l.requests.forEach { add(requestJson(it)) } }); put("labelled", buildJsonArray { l.labelled.forEach { add(it) } })
                }, buildJsonObject {
                    val placed = DeckLabels.place(l.w, l.h, 0.686f, l.gutter, l.row, l.requests, l.labelled)
                    val stacked = DeckLabels.stack(l.w, l.h, 0.686f, l.row, l.requests, l.labelled)
                    put("place", placed.place.name); put("placed", fitJson(placed.fit)); put("stacked", buildJsonObject { put("place", stacked.place.name); put("fit", fitJson(stacked.fit)) })
                }))
            }
            class Box(val w: Float, val h: Float, val main: Int, val extra: Boolean, val side: Boolean)
            for (box in listOf(Box(1000f, 900f, 40, true, true), Box(1000f, 900f, 60, true, false), Box(700f, 1400f, 45, false, false), Box(1920f, 1000f, 41, false, true), Box(0f, 900f, 40, true, true))) {
                add(ParityCase("box plain ${box.w}x${box.h} ${box.main} ${box.extra} ${box.side}", buildJsonObject {
                    put("op", "boxPlain"); put("room", floats(listOf(box.w, box.h))); put("main", box.main); put("extra", box.extra); put("side", box.side)
                }, buildJsonObject {
                    val c = DeckBox.plain(box.w, box.h, box.main, box.extra, box.side)
                    put("cards", floats(listOf(c.main, c.other)))
                }))
            }
            class Fitted(val name: String, val d: Deck, val w: Float, val h: Float, val extra: Boolean, val side: Boolean)
            for (f in listOf(
                Fitted("A on a desk", a, 1100f, 950f, true, true), Fitted("B with no side deck", b, 1100f, 950f, true, false),
                Fitted("Angelechy upright", angelechy, 900f, 1600f, false, false), Fitted("nothing to lay out", Deck(emptyList(), emptyList(), emptyList()), 1000f, 900f, true, true),
                Fitted("a short box", small, 900f, 30f, true, true),
            )) {
                add(ParityCase("box fitted: ${f.name}", buildJsonObject {
                    put("op", "boxFitted"); put("room", floats(listOf(f.w, f.h))); put("deck", deckJson(f.d)); put("extra", f.extra); put("side", f.side)
                }, buildJsonObject {
                    val c = DeckBox.fitted(f.w, f.h, f.d.ids, f.d.keys, f.d.order, f.extra, f.side)
                    put("cards", floats(listOf(c.main, c.other)))
                }))
            }
        }

    // ---------------------------------------------------------------------------------------------------------
    // DeckList (core/layout/DeckList.kt): the decklist picture's arithmetic.
    // ---------------------------------------------------------------------------------------------------------

    private fun deckList(): List<ParityCase> =
        buildList {
            add(ParityCase("kinds", buildJsonObject { put("op", "kinds") }, buildJsonObject {
                put("kinds", buildJsonArray { DeckList.Kind.entries.forEach { k -> add(buildJsonArray { add(k.name); add(k.label) }) } })
            }))
            val c = { n: Int -> BASE + n }
            val stackCases: List<Pair<List<Int?>, List<String?>>> = listOf(
                listOf(c(1), c(1), c(1), c(2), c(2), c(3)) to listOf("a", "a", "a", "a", "a", null),
                listOf(c(1), c(2), c(1), c(3), c(2), c(1)) to listOf(null, null, null, null, null, null),
                listOf(c(1), c(1), c(1)) to listOf("a", "b", "a"),
                listOf(null, null, c(4), null) to listOf("a", "a", "a", "a"),
                // A card the pool does not know is keyed -(i + 1): a passcode of -2 joins the unknown second card.
                listOf(c(1), null, -2, -2, null) to listOf(null, null, null, null, null),
                listOf(c(1), c(2), c(1), c(2)) to listOf("a"),
                emptyList<Int?>() to emptyList(),
                listOf(c(5), c(5)) to emptyList(),
            )
            stackCases.forEachIndexed { i, (ids, keys) ->
                add(ParityCase("stacks $i", buildJsonObject { put("op", "stacks"); put("ids", nullableInts(ids)); put("keys", strings(keys)) }, buildJsonObject {
                    put("stacks", buildJsonArray { DeckList.stacks(ids, keys).forEach { s -> add(buildJsonArray { add(s.first); add(s.count); add(s.key?.let(::JsonPrimitive) ?: JsonNull) }) } })
                }))
            }
            val types = listOf(
                "Effect Monster", "Normal Monster", "Spell Card", "Quick-Play Spell Card", "Trap Card", "Counter Trap Card", "SPELL", "TRAP",
                "Trap Spell", "Spellcaster", "Skill Card", "Token", "", "Spe ll", "\u0130SPELL", "Tr\u0251p", "trap\u0307",
            )
            add(ParityCase("kindOf", buildJsonObject { put("op", "kindOf"); put("types", strings(types)) }, buildJsonObject {
                put("kinds", buildJsonArray { types.forEach { add(DeckList.kindOf(it).name) } })
            }))
            val splits = listOf(
                emptyList(), listOf(10f), listOf(10f, 10f), listOf(10f, 20f), listOf(20f, 10f), listOf(5f, 5f, 10f), listOf(10f, 5f, 5f),
                listOf(3f, 1f, 1f, 1f), listOf(1f, 2f, 3f, 4f, 5f, 6f), listOf(100f, 1f, 1f), listOf(1f, 1f, 100f), listOf(10f, 10.0005f),
                listOf(10f, 10.002f), listOf(10.002f, 10f), listOf(Float.NaN, 1f), listOf(1f, Float.POSITIVE_INFINITY), listOf(0.1f, 0.2f, 0.3f, 0.4f, 0.5f, 0.6f, 0.7f),
            )
            splits.forEachIndexed { i, heights ->
                add(ParityCase("split $i", buildJsonObject { put("op", "split"); put("heights", floats(heights)) }, buildJsonObject { put("left", DeckList.split(heights)) }))
            }
        }

    // ---------------------------------------------------------------------------------------------------------
    // DeckReorder (core/layout/DeckReorder.kt): reordering by drag.
    // ---------------------------------------------------------------------------------------------------------

    private fun landingJson(l: DeckReorder.Landing): JsonArray = buildJsonArray {
        add(l.index); add(l.order?.let { JsonPrimitive(line(it)) } ?: JsonNull)
        add(l.edge?.let { (by, after) -> buildJsonArray { add(by); add(after) } } ?: JsonNull); add(l.accepted)
    }

    /** A step of a drag: the pointer at a place, or `null` for it leaving the section. */
    private fun sessionCase(
        name: String, boxes: List<ItemBox>, source: Int, ids: List<Int>, groups: List<String?>?, sets: List<Int>?, steps: List<Pair<Float, Float>?>,
    ): ParityCase = ParityCase(name, buildJsonObject {
        put("op", "session"); put("boxes", buildJsonArray { boxes.forEach { add(boxJson(it)) } }); put("source", source); put("ids", ints(ids))
        put("groups", groups?.let { strings(it) } ?: JsonNull); put("sets", sets?.let { ints(it) } ?: JsonNull)
        put("steps", buildJsonArray { steps.forEach { step -> add(step?.let { (x, y) -> floats(listOf(x, y)) } ?: JsonNull) } })
    }, buildJsonObject {
        val session = DeckReorder.Session(boxes, source, ids, groups, sets)
        put("grouped", session.grouped)
        put("landings", buildJsonArray {
            steps.forEach { step -> if (step == null) { session.leave(); add(JsonNull) } else add(landingJson(session.at(step.first, step.second))) }
        })
    })

    private fun deckReorder(): ParityLane = ParityLane(
        "deck-reorder", "com.kaiharimoto.mastertool.core.layout.DeckReorder: Session (at, leave, grouped), hit, pastEnd, moveCell, moveSet; Landing",
        buildList {
            // Twelve cards five across, 60 by 88, 8 apart: every place a pointer goes in a drag of cells.
            val cells = gridBoxes(12, 5, 60f, 88f, 8f)
            val centre = { i: Int -> cells[i].let { (it.left + it.right) / 2 to (it.top + it.bottom) / 2 } }
            val sweep = listOf(centre(3), centre(3), centre(0), centre(7), null, centre(7), centre(11), 30f to 290f, 200f to 230f, 300f to 230f, 63f to 44f, 61f to 44f, 400f to 20f, centre(3))
            add(sessionCase("cells from 3", cells, 3, emptyList(), null, null, sweep))
            add(sessionCase("cells from 0", cells, 0, emptyList(), null, null, listOf(centre(11), centre(1), centre(0), 200f to 400f, null, 500f to 200f)))
            add(sessionCase("cells from the last", cells, 11, emptyList(), null, null, listOf(centre(0), centre(10), 250f to 200f, 210f to 200f)))
            add(sessionCase("cells from nowhere", cells, 20, emptyList(), null, null, listOf(centre(2), null, centre(4))))
            add(sessionCase("no boxes", emptyList(), 0, emptyList(), null, null, listOf(10f to 10f, null)))
            // Groups given without a Fitted order: cells still, and a drag across groups refused.
            val cellGroups = listOf("a", "a", "a", "b", "b", null, null, "a", "b", null, "a", "a")
            add(sessionCase("cells with groups and no sets", cells, 1, emptyList(), cellGroups, null, listOf(centre(2), centre(3), centre(7), centre(5), centre(10))))
            // Fitted: copies as positions, the boxes where the bands put them and not in deck order.
            val ids = listOf(1, 1, 1, 2, 2, 3, 4, 4, 5, 6, 6, 6).map { BASE + it }
            val groups = listOf("a", "a", "a", "a", "a", "a", "b", "b", "b", null, null, null)
            val places = listOf(0 to 0, 0 to 1, 0 to 2, 1 to 0, 2 to 0, 1 to 1, 0 to 3, 0 to 4, 1 to 3, 3 to 0, 3 to 1, 3 to 2)
            val bands = places.mapIndexed { i, (r, c) -> ItemBox(i, c * 70f, r * 100f, c * 70f + 60f, r * 100f + 88f) }.reversed()
            val at = { i: Int -> bands.first { it.index == i }.let { (it.left + it.right) / 2 to (it.top + it.bottom) / 2 } }
            val sets = listOf(1, 2, 3, 4, 5, 6).map { BASE + it }
            add(sessionCase("sets: the 3-of along its group", bands, 0, ids, groups, sets, listOf(at(3), at(5), at(1), at(6), null, at(4), at(9), 500f to 500f, at(5))))
            add(sessionCase("sets: the 2-of standing", bands, 4, ids, groups, sets, listOf(at(0), at(5), at(3), at(2))))
            add(sessionCase("sets: the last group", bands, 10, ids, groups, sets, listOf(at(9), at(0), at(11), null, at(11))))
            add(sessionCase("sets: a card not in the order", bands, 6, ids, groups, listOf(BASE + 1, BASE + 2), listOf(at(7), at(0))))
            add(sessionCase("sets: an order naming a card twice", bands, 8, ids, groups, listOf(BASE + 4, BASE + 5, BASE + 4), listOf(at(6), at(7))))
            add(sessionCase("sets: the source past the ids", bands, 20, ids, groups, sets, listOf(at(0))))
            add(sessionCase("sets: ids shorter than the boxes", bands, 1, ids.take(5), groups, sets, listOf(at(3), at(7), at(4))))
            // hit, with its hysteresis, at each edge of a box and either side of it.
            val box = listOf(ItemBox(4, 100f, 200f, 200f, 300f), ItemBox(9, 100f, 200f, 200f, 300f), ItemBox(2, 300f, 200f, 300f, 300f))
            val xs = listOf(99f, 100f, 111.99f, 112f, 150f, 188f, up(188f), 200f, 300f)
            val ys = listOf(199f, 212f, down(212f), 250f, 288f, up(288f), 300f)
            for (inset in listOf(0.12f, 0f, 0.5f, -0.1f)) {
                add(ParityCase("hit inset ${text(inset)}", buildJsonObject {
                    put("op", "hit"); put("boxes", buildJsonArray { box.forEach { add(boxJson(it)) } }); put("xs", floats(xs)); put("ys", floats(ys)); put("inset", text(inset))
                }, buildJsonObject {
                    put("hits", buildJsonArray { ys.forEach { y -> add(line(xs.map { x -> DeckReorder.hit(box, x, y, inset) })) } })
                }))
            }
            // pastEnd: below the last row, beside the last card, and a last row whose boxes tie on top.
            val ragged = listOf(ItemBox(0, 0f, 0f, 10f, 10f), ItemBox(1, 20f, 0f, 30f, 10f), ItemBox(2, 0f, 20f, 10f, 30f), ItemBox(3, 20f, 20f, 30f, 30f), ItemBox(4, 0f, 40f, 10f, 50f))
            val tiedTops = listOf(ItemBox(0, 40f, 0f, 50f, 10f), ItemBox(1, 0f, 0f, 10f, 10f), ItemBox(2, 40f, 0f, 45f, 20f))
            for ((name, bs) in listOf("ragged" to ragged, "tied tops" to tiedTops, "none" to emptyList())) {
                val points = listOf(5f to 51f, 5f to 50f, 11f to 45f, 10f to 45f, 11f to 39f, 11f to 40f, 60f to 5f, 51f to 5f, 46f to 15f, 50f to 10f, 50f to 21f, 51f to 0f)
                add(ParityCase("pastEnd $name", buildJsonObject {
                    put("op", "pastEnd"); put("boxes", buildJsonArray { bs.forEach { add(boxJson(it)) } }); put("points", buildJsonArray { points.forEach { (x, y) -> add(floats(listOf(x, y))) } })
                }, buildJsonObject { put("past", line(points.map { (x, y) -> DeckReorder.pastEnd(bs, x, y) })) }))
            }
            // moveCell and moveSet on their own, the slots past either end and a value given twice.
            val order = listOf(0, 1, 2, 3, 4)
            val moves = listOf(Triple(order, 1, 3), Triple(order, 3, 1), Triple(order, 0, 0), Triple(order, 4, 9), Triple(order, 2, -3), Triple(listOf(3, 1, 3, 2), 3, 2), Triple(order, 7, 2), Triple(emptyList<Int>(), 1, 0))
            moves.forEachIndexed { i, (o, held, slot) ->
                add(ParityCase("moveCell $i", buildJsonObject { put("op", "moveCell"); put("order", ints(o)); put("held", held); put("slot", slot) }, buildJsonObject {
                    put("order", ints(DeckReorder.moveCell(o, held, slot)))
                }))
            }
            val setMoves = listOf(Triple(order, 1, 3), Triple(order, 3, 1), Triple(order, 0, 4), Triple(order, 4, 0), Triple(order, 2, 2), Triple(order, 9, 1), Triple(order, 1, 9), Triple(listOf(5, 6, 5, 7), 5, 7), Triple(listOf(5, 6, 7, 6), 7, 6))
            setMoves.forEachIndexed { i, (o, held, target) ->
                add(ParityCase("moveSet $i", buildJsonObject { put("op", "moveSet"); put("sets", ints(o)); put("held", held); put("target", target) }, buildJsonObject {
                    put("sets", ints(DeckReorder.moveSet(o, held, target)))
                }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckZoom (core/layout/DeckZoom.kt): the wheel's share and its glide.
    // ---------------------------------------------------------------------------------------------------------

    private fun deckZoom(): List<ParityCase> =
        buildList {
            add(ParityCase("zoom constants", buildJsonObject { put("op", "zoomConstants") }, buildJsonObject {
                put("min", text(DeckZoom.MIN)); put("perNotch", text(DeckZoom.PER_NOTCH)); put("maxNotches", text(DeckZoom.MAX_NOTCHES))
                put("snapFull", text(DeckZoom.SNAP_FULL)); put("glideMs", text(DeckZoom.GLIDE_MS)); put("settled", text(DeckZoom.SETTLED))
            }))
            val deltas = listOf(0f, -0f, 0.5f, 1f, 3f, 3.5f, 10f, -0.5f, -1f, -3f, -10f, 0.01f, -0.01f, Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY)
            val zooms = listOf(0.4f, down(0.4f), 0.41f, 0.5f, 0.9f, 0.93f, 0.95f, 0.97f, 0.99f, 1f, 1.2f, 0.3f, -0f, Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY)
            for (zoom in zooms) {
                add(ParityCase("wheel from ${text(zoom)}", buildJsonObject { put("op", "wheel"); put("zoom", text(zoom)); put("deltas", floats(deltas)) }, buildJsonObject {
                    put("zooms", line(deltas.map { DeckZoom.wheel(zoom, it) }, " "))
                }))
            }
            // Found by a search: deltas whose notch's exponential, taken in Double and narrowed, is not Float's own.
            val lastBits = listOf(2.9978466f, 2.9968743f, 2.995527f)
            add(ParityCase("wheel from 1.0 at a float's last bit", buildJsonObject { put("op", "wheel"); put("zoom", text(1f)); put("deltas", floats(lastBits)) }, buildJsonObject {
                put("zooms", line(lastBits.map { DeckZoom.wheel(1f, it) }, " "))
            }))
            val dts = listOf(0f, -5f, 1f, 16.6f, 45f, 100f, 180f, 1000f, Float.NaN, Float.POSITIVE_INFINITY)
            val glides = listOf(0.5f to 1f, 1f to 0.5f, 0.4f to 0.4f, 0.999f to 1f, 0.9984f to 1f, 0.9986f to 1f, 1.0016f to 1f, Float.NaN to 0.7f, Float.POSITIVE_INFINITY to 0.7f, 0.7f to Float.NaN, 0.6f to 0.9f)
            for ((shown, target) in glides) {
                add(ParityCase("approach ${text(shown)} to ${text(target)}", buildJsonObject {
                    put("op", "approach"); put("shown", text(shown)); put("target", text(target)); put("dts", floats(dts))
                }, buildJsonObject { put("shares", line(dts.map { DeckZoom.approach(shown, target, it) }, " ")) }))
            }
            val centrings = listOf(1f, 0.99f, 0.985f, 0.97f, up(0.97f), down(0.97f), 0.5f, 0.4f, 1.2f, -0f, Float.NaN, Float.POSITIVE_INFINITY)
            add(ParityCase("centring", buildJsonObject { put("op", "centring"); put("zooms", floats(centrings)) }, buildJsonObject {
                put("centrings", line(centrings.map { DeckZoom.centring(it) }, " "))
            }))
        }

    // ---------------------------------------------------------------------------------------------------------
    // GroupBands and GroupRows (core/layout/GroupBands.kt, GroupRows.kt): Fitted's bands and Separate's rows.
    // ---------------------------------------------------------------------------------------------------------

    private fun memoryJson(m: BandMemory): JsonObject = buildJsonObject {
        put("columns", m.columns)
        put("shapes", buildJsonArray { m.shapes.forEach { (key, shape) -> add(buildJsonArray { add(key); add(shape.first); add(shape.second) }) } })
    }

    private fun memoryLine(m: BandMemory): String = "${m.columns}: " + line(m.shapes.map { (key, shape) -> "$key=${shape.first}x${shape.second}" }, " ")

    private fun bandsJson(l: BandLayout?, ids: List<Int>): JsonElement = if (l == null) JsonNull else buildJsonObject {
        put("columns", l.columns); put("rows", l.rows); put("row", line(l.row)); put("col", line(l.col)); put("block", line(l.block))
        put("blocks", line(l.blocks.map { bl -> line(listOf(bl.key, bl.row, bl.col, bl.width, bl.height, bl.band, bl.stack, bl.above)) }, " "))
        put("memory", memoryLine(l.memory))
        val pieces = l.pieces()
        put("pieces", buildJsonArray { add(pieces.spanX); add(pieces.spanY); add(pieces.rowCount); add(pieces.pieces) })
        put("setOrder", ParityJson.outcome { JsonPrimitive(line(l.setOrder(ids))) })
    }

    /** A band layout's question: the deck and every parameter given, the defaults written out. */
    private class Bands(
        val name: String, val d: Deck, val pane: Pair<Float, Float>, val otherRows: Int = 0, val aspect: Float = 86f / 59f, val memory: BandMemory? = null,
        val widths: IntRange? = null, val gapX: Float = 0f, val gapY: Float = 0f, val setOrder: List<Int> = emptyList(),
    )

    private fun bandsInput(q: Bands): JsonObject = buildJsonObject {
        put("deck", deckJson(q.d)); put("pane", floats(listOf(q.pane.first, q.pane.second))); put("otherRows", q.otherRows); put("aspect", text(q.aspect))
        put("memory", q.memory?.let { memoryJson(it) } ?: JsonNull); put("widths", q.widths?.let { ints(listOf(it.first, it.last)) } ?: JsonNull)
        put("gaps", floats(listOf(q.gapX, q.gapY))); put("setOrder", ints(q.setOrder))
    }

    private fun lay(q: Bands, solves: BandSolves? = null): BandLayout? =
        GroupBands.layout(q.d.ids, q.d.keys, q.d.order, q.pane, q.otherRows, q.aspect, q.memory, q.widths, q.gapX, q.gapY, q.setOrder, solves)

    private val desk = 1400f to 760f

    // Decks a search found, each the first on which a wrong port of the bands answers differently.
    private val held = deck("0" to listOf(1 to 1), "1" to listOf(21 to 2, 22 to 3, 23 to 2, 24 to 1), "2" to listOf(41 to 3, 42 to 2, 43 to 3, 44 to 3, 45 to 3), "3" to listOf(61 to 2))
    private val kept = deck(
        null to listOf(1 to 3, 2 to 3, 3 to 3), "1" to listOf(21 to 2, 22 to 3, 23 to 1), "2" to listOf(41 to 3, 42 to 1, 43 to 3),
        "3" to listOf(61 to 3, 62 to 3, 63 to 1, 64 to 2, 65 to 2), "4" to listOf(81 to 1, 82 to 3, 83 to 2, 84 to 2), "5" to listOf(101 to 2, 102 to 1, 103 to 2, 104 to 1),
    )
    private val stacked = deck(
        "0" to listOf(1 to 1, 2 to 3, 3 to 2, 4 to 3), "1" to listOf(21 to 3, 22 to 2, 23 to 3), "2" to listOf(41 to 1, 42 to 2, 43 to 1, 44 to 1),
        "3" to listOf(61 to 2, 62 to 2, 63 to 3, 64 to 3, 65 to 3),
    )
    private val standing = deck(
        "A" to listOf(1 to 3, 2 to 2, 3 to 1, 4 to 2, 5 to 2, 6 to 1, 7 to 3, 8 to 3, 9 to 2, 10 to 3, 11 to 1, 12 to 2, 13 to 2, 14 to 1, 15 to 2),
        null to listOf(50 to 2, 51 to 1, 52 to 2, 53 to 2),
    )
    private val searched = deck(
        "A" to listOf(1 to 2, 2 to 3, 3 to 1, 4 to 3, 5 to 3, 6 to 2, 7 to 1, 8 to 3, 9 to 2, 10 to 2, 11 to 2, 12 to 1, 13 to 2, 14 to 2, 15 to 2, 16 to 3, 17 to 2, 18 to 3, 19 to 2, 20 to 2, 21 to 2, 22 to 1),
    )

    private fun groupBands(): List<ParityCase> =
        buildList {
            add(ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
                put("maxRows", GroupBands.MAX_ROWS); put("glance", GroupBands.GLANCE); put("ungrouped", BandLayout.UNGROUPED)
                put("arrangements", buildJsonArray { GroupArrangement.entries.forEach { add(it.name) } })
            }))
            val narrowA = lay(Bands("", a, 500f to 1400f))!!.memory
            val narrowAngelechy = lay(Bands("", angelechy, 500f to 1400f))!!.memory
            val ownA = lay(Bands("", a, desk))!!.memory
            val queries = listOf(
                Bands("A on a desk", a, desk), Bands("B on a desk", b, desk), Bands("the 56-card pile on a desk", big, desk), Bands("singles on a desk", singles, desk),
                Bands("Angelechy on a desk", angelechy, desk), Bands("A on a phone", a, 1000f to 900f), Bands("B on a phone", b, 1000f to 900f),
                Bands("A wide", a, 2000f to 500f), Bands("A upright", a, 800f to 1400f), Bands("big upright", big, 500f to 1400f),
                Bands("Angelechy on a phone upright, the extra and side decks under it", angelechy, 1000f to 600f, otherRows = 2, gapX = 26f, gapY = 58f),
                Bands("singles in the desk's column with others", singles, 750f to 870f, otherRows = 2, gapX = 10f, gapY = 22f),
                Bands("big in a square with one other row", big, 1100f to 1000f, otherRows = 1, gapX = 10f, gapY = 22f),
                Bands("B, wide gaps", b, 2400f to 1200f, otherRows = 2, gapX = 60f, gapY = 90f),
                Bands("A remembered narrow", a, 1000f to 600f, otherRows = 2, memory = narrowA, gapX = 26f, gapY = 58f),
                Bands("Angelechy remembered narrow", angelechy, 1000f to 600f, otherRows = 2, memory = narrowAngelechy, gapX = 26f, gapY = 58f),
                Bands("A remembering itself", a, desk, memory = ownA), Bands("B remembering A", b, desk, memory = ownA),
                Bands("A at eight only", a, desk, widths = 8..8), Bands("A at six to nine", a, desk, widths = 6..9), Bands("A at no width", a, desk, widths = 0..0),
                Bands("A at an empty range", a, desk, widths = 9..8), Bands("A at negative widths", a, desk, widths = -3..-1),
                Bands("A in the Fitted order, reversed", a, desk, setOrder = a.ids.distinct().reversed()),
                Bands("B with part of a Fitted order", b, desk, setOrder = listOf(BASE + 3, BASE + 1, BASE + 99, BASE + 3)),
                Bands("A interleaved", shuffled(a, 11), desk), Bands("big interleaved, with others", shuffled(big, 12), 1000f to 900f, otherRows = 2, gapX = 20f, gapY = 40f),
                Bands("a deck in no group", plainDeck, desk), Bands("one group", oneGroup, desk), Bands("a small deck", small, desk),
                Bands("groups in no order", Deck(a.ids, a.keys, emptyList()), desk), Bands("an order with strangers and a repeat", Deck(b.ids, b.keys, listOf("T", "Nope", "N", "T")), desk),
                Bands("a card in two groups and a four-of", deck("X" to listOf(1 to 2, 2 to 4), "Y" to listOf(1 to 1, 3 to 3), null to listOf(4 to 2)), desk),
                Bands("a group named as the cards in no group", deck(BandLayout.UNGROUPED to listOf(1 to 3, 2 to 2), null to listOf(3 to 3, 4 to 1), "Z" to listOf(5 to 2)), desk,
                    memory = BandMemory(9, mapOf(BandLayout.UNGROUPED to (3 to 2), "Z" to (2 to 1)))),
                Bands("a pane of no height", a, 1400f to 0f), Bands("a pane that is not a number", a, Float.NaN to 760f), Bands("a square card", b, desk, aspect = 1f),
                Bands("nothing to lay out", Deck(emptyList(), emptyList(), emptyList()), desk), Bands("ids and keys apart", Deck(a.ids, a.keys.drop(1), a.order), desk),
                // Found by a search, each where one weight or rule of the bands decides the layout.
                Bands("a remembered width that holds", held, 500f to 1400f, memory = lay(Bands("", held, desk))!!.memory),
                Bands("a first stack of two blocks", stacked, 1000f to 600f, otherRows = 2),
                Bands("a two-of that would stand out of the block", standing, desk, widths = 12..12),
                Bands("a block search cut short by its leaf limit", searched, desk, widths = 16..16),
            )
            for (q in queries) add(ParityCase("bands: ${q.name}", buildJsonObject { put("op", "layout"); put("query", bandsInput(q)) }, buildJsonObject { put("layout", bandsJson(lay(q), q.d.ids)) }))
            // setOrder asked of more positions than the layout has.
            add(ParityCase("setOrder past the layout", buildJsonObject { put("op", "setOrder"); put("query", bandsInput(Bands("", small, desk))); put("ids", ints(small.ids + (BASE + 77))) }, buildJsonObject {
                put("setOrder", ParityJson.outcome { JsonPrimitive(line(lay(Bands("", small, desk))!!.setOrder(small.ids + (BASE + 77)))) })
            }))
            // One keeper of solutions across a run of layouts: the pane, the gaps, the memory and the deck moving between them.
            val runs = listOf(
                listOf(Bands("", kept, 1000f to 900f), Bands("", kept, 1000f to 900f, memory = lay(Bands("", kept, 1000f to 600f))!!.memory)),
                listOf(Bands("", a, desk), Bands("", a, 1000f to 900f, gapX = 20f, gapY = 30f), Bands("", a, 1000f to 600f, otherRows = 2), Bands("", a, desk, memory = narrowA),
                    Bands("", b, desk), Bands("", a, desk), Bands("", a, desk, widths = 7..7), Bands("", a, desk, setOrder = a.ids.distinct().reversed())),
                listOf(Bands("", big, desk, otherRows = 1, gapX = 12f), Bands("", singles, desk), Bands("", singles, 600f to 1400f, otherRows = 2, gapX = 30f, gapY = 30f),
                    Bands("", Deck(singles.ids, singles.keys, singles.order.reversed()), desk), Bands("", big, desk)),
            )
            runs.forEachIndexed { i, run ->
                val solves = BandSolves()
                add(ParityCase("one keeper, run $i", buildJsonObject { put("op", "kept"); put("queries", buildJsonArray { run.forEach { add(bandsInput(it)) } }) }, buildJsonObject {
                    put("layouts", buildJsonArray { run.forEach { q -> add(bandsJson(lay(q, solves), q.d.ids)) } })
                }))
            }
        }

    private fun groupRows(): List<ParityCase> =
        buildList {
            class Rows(val name: String, val d: Deck, val pane: Pair<Float, Float>, val otherRows: Int = 0, val aspect: Float = 86f / 59f, val gapY: Float = 0f, val setOrder: List<Int> = emptyList(), val widths: IntRange? = null)
            val queries = listOf(
                Rows("A on a desk", a, desk), Rows("B on a desk", b, desk), Rows("big on a desk", big, desk), Rows("singles on a desk", singles, desk),
                Rows("Angelechy on a phone, others under it", angelechy, 1000f to 600f, otherRows = 2, gapY = 58f), Rows("A upright", a, 600f to 1600f, gapY = 30f),
                Rows("A very wide", a, 4000f to 300f), Rows("a tie for the card, the nearer ten", deck("G" to (1..20).map { it to 1 }), 2000f to 2000f),
                // Nine to fifteen across all give seventeen cards two rows: the largest card seven times over, and ten wins.
                Rows("a tie the nearer ten breaks", deck("G" to (1..17).map { it to 1 }), 10000f to 300f),
                Rows("a small deck", small, desk), Rows("four cards", deck("A" to listOf(1 to 2), null to listOf(2 to 2)), desk), Rows("a deck in no group", plainDeck, desk),
                Rows("A in a Fitted order", a, desk, setOrder = a.ids.distinct().reversed()), Rows("A interleaved", shuffled(a, 21), desk, gapY = 12f),
                Rows("A at seven", a, desk, widths = 7..7), Rows("A at an empty range", a, desk, widths = 9..8), Rows("A at no width", a, desk, widths = 0..0),
                Rows("A at no width among others", a, desk, widths = 0..3),
                // Kotlin throws at a width of none wherever it is; read as no rows it would be an infinite card, the largest, but
                // for a pane of negative height.
                Rows("A at no width among others in a pane of negative height", a, 1400f to -10f, widths = 0..3), Rows("A at negative widths", a, desk, widths = -4..-2), Rows("a square card", b, desk, aspect = 1f),
                Rows("nothing to lay out", Deck(emptyList(), emptyList(), emptyList()), desk), Rows("a pane of no height", b, 1000f to 0f, otherRows = 1),
            )
            for (q in queries) {
                add(ParityCase("rows: ${q.name}", buildJsonObject {
                    put("op", "rows"); put("deck", deckJson(q.d)); put("pane", floats(listOf(q.pane.first, q.pane.second))); put("otherRows", q.otherRows); put("aspect", text(q.aspect))
                    put("gapY", text(q.gapY)); put("setOrder", ints(q.setOrder)); put("widths", q.widths?.let { ints(listOf(it.first, it.last)) } ?: JsonNull)
                }, buildJsonObject {
                    put("layout", ParityJson.outcome { bandsJson(GroupRows.layout(q.d.ids, q.d.keys, q.d.order, q.pane, q.otherRows, q.aspect, q.gapY, q.setOrder, q.widths), q.d.ids) })
                }))
            }
        }

    // ---------------------------------------------------------------------------------------------------------
    // GroupPieces (core/layout/GroupPieces.kt): the deck broken into pieces, and its last row slid under its groups.
    // ---------------------------------------------------------------------------------------------------------

    private fun sides(b: BooleanArray): String = (if (b[0]) "L" else "-") + (if (b[1]) "T" else "-") + (if (b[2]) "R" else "-") + (if (b[3]) "B" else "-")

    private fun piecesJson(l: PieceLayout, keys: List<String?>, grid: Boolean): JsonObject = buildJsonObject {
        put("columns", l.columns); put("piece", line(l.piece)); put("shiftX", line(l.shiftX)); put("shiftY", line(l.shiftY)); put("column", line(l.column))
        put("rowCount", l.rowCount); put("spanX", l.spanX); put("spanY", l.spanY); put("pieces", l.pieces)
        put("outerSides", line(l.piece.indices.map { sides(l.outerSides(it)) }, " "))
        val named = keys.filterNotNull().distinct() + "nobody"
        put("labels", buildJsonArray {
            named.forEach { key -> add(line(listOf(0.5f, 1f, 1.8f, 2f, 3f, 100f, Float.NaN).map { need -> l.labelEdge(keys, key, need)?.let { e -> "${e.first}:${e.cells}" } }, " ")) }
        })
        if (grid) put("at", buildJsonArray { (-1..l.rowCount).forEach { r -> add(line((-1..l.columns).map { c -> l.at(r, c) })) } })
        put("beyond", buildJsonArray { listOf(-1, l.piece.size, l.piece.size + 13).forEach { p -> add(buildJsonArray { add(l.col(p)); add(l.row(p)) }) } })
    }

    private fun piecesCase(name: String, keys: List<String?>, columns: Int, grid: Boolean = true): ParityCase =
        ParityCase(name, buildJsonObject { put("op", "pieces"); put("keys", keysText(keys)); put("columns", columns); put("grid", grid) }, buildJsonObject {
            put("layout", piecesJson(GroupPieces.of(keys, columns), keys, grid))
            put("straggler", line(StragglerSlide.columns(keys, columns).toList()))
        })

    private fun pictureKeys(vararg rows: String): List<String?> = rows.joinToString("").map { if (it == '.') null else it.toString() }

    private fun runs(vararg runs: Pair<String?, Int>): List<String?> = runs.flatMap { (k, n) -> List(n) { k } }

    private fun groupPieces(): ParityLane = ParityLane(
        "group-pieces", "com.kaiharimoto.mastertool.core.layout: GroupPieces.of, StragglerSlide.columns, PieceLayout (col, row, rowCount, at, spanX, spanY, pieces, outerSides, labelEdge, EMPTY)",
        buildList {
            add(ParityCase("empty", buildJsonObject { put("op", "empty") }, buildJsonObject { put("layout", piecesJson(PieceLayout.EMPTY, emptyList(), true)) }))
            add(piecesCase("two groups side by side", pictureKeys("aabb"), 4))
            add(piecesCase("a group across rows", pictureKeys("bbaa", "aaac"), 4))
            add(piecesCase("cards in no group", pictureKeys("..a.", "...."), 4))
            add(piecesCase("no groups", List(40) { null }, 10))
            add(piecesCase("the U", pictureKeys("aaa", "aba"), 3))
            add(piecesCase("a U of cards in no group", pictureKeys("..........", "...aaaa...", "...aaaa...", ".........."), 10))
            add(piecesCase("an outline", pictureKeys("aab", "abb"), 3))
            add(piecesCase("a name on the longest edge", pictureKeys("..a..", "..aaa"), 5))
            add(piecesCase("a name and the larger piece", pictureKeys("a.aa.", "...a."), 5))
            add(piecesCase("an edge under its own piece", pictureKeys(".aaa.", ".aaa.", ".aaaa"), 5))
            add(piecesCase("a staircase", pictureKeys("aab..", "abbc.", "bbccd", "bccdd"), 5))
            add(piecesCase("a spiral", pictureKeys("aaaaa", "bbbba", "bccca", "bc.ca", "bccca"), 5))
            add(piecesCase("stragglers join their group", runs("S" to 19, "N" to 14, "B" to 9), 10))
            add(piecesCase("a last row that gains nothing", runs("A" to 13, "B" to 4), 10))
            add(piecesCase("a group nowhere above", runs("A" to 10, "B" to 3), 10))
            add(piecesCase("each run its own group, in order", runs("N" to 3, "B" to 7, "N" to 1, "B" to 2), 10))
            add(piecesCase("a tie between two slides", runs("A" to 2, "B" to 2, "A" to 2, "B" to 4, "A" to 1), 5))
            add(piecesCase("runs that would cross", runs("A" to 5, "B" to 5, "B" to 1, "A" to 1), 10))
            add(piecesCase("a last row of nulls", runs(null to 4, "A" to 6, null to 3), 10))
            add(piecesCase("one column", runs("A" to 3, "B" to 2, "A" to 2), 1))
            add(piecesCase("two columns", runs("A" to 3, "B" to 2, "A" to 2), 2))
            add(piecesCase("fewer cards than a row", runs("A" to 2, "B" to 3), 10))
            add(piecesCase("no columns", runs("A" to 2, "B" to 3), 0))
            add(piecesCase("no cards", emptyList(), 10))
            add(piecesCase("a full last row", runs("A" to 7, "B" to 13), 10))
            // Decks of forty to sixty as a deck sorted by group reads, with some scatter, ten and fifteen across.
            val random = SplitMix(0x9e1)
            repeat(14) { i ->
                val columns = if (i % 2 == 0) 10 else 15
                val n = random.between(40, 60)
                val groups = random.between(1, 5)
                val keys = buildList<String?> {
                    while (size < n) {
                        val g = random.below(groups + 1)
                        val len = random.between(1, 8)
                        repeat(len) { if (size < n) add(if (g == groups) null else ('a' + g).toString()) }
                    }
                }
                add(piecesCase("a deck of $n, $columns across ($i)", keys, columns, grid = false))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // PaneBudget and FormFactor (core/layout/PaneBudget.kt, FormFactor.kt): the page shared out, and what it runs on.
    // ---------------------------------------------------------------------------------------------------------

    private fun panesText(p: PaneBudget.Panes): String =
        listOf(p.pool, if (p.poolLayer) "layer" else "-", p.column, if (p.columnLayer) "layer" else "-", p.holds.name, p.deck, p.deckHeight, p.step,
            p.poolLayerWidth, p.columnLayerWidth).joinToString(",")

    private fun paneBudget(): List<ParityCase> =
        buildList {
            add(ParityCase("pane constants", buildJsonObject { put("op", "paneConstants") }, buildJsonObject {
                put("ints", ints(listOf(PaneBudget.MARGIN, PaneBudget.PANE_GAP, PaneBudget.POOL, PaneBudget.POOL_NARROW, PaneBudget.COLUMN, PaneBudget.AI, PaneBudget.AI_NARROW,
                    PaneBudget.GROUPS_ALONE, PaneBudget.DECK_FLOOR, PaneBudget.ROW, PaneBudget.TOUCH_ROW, PaneBudget.FOOT, PaneBudget.PHONE_MARGIN, PaneBudget.PHONE_BAR, PaneBudget.PHONE_TABS)))
                put("floats", floats(listOf(PaneBudget.TOUCH_RAIL, PaneBudget.RULE, PaneBudget.PHONE_POOL_SHARE, PaneBudget.PHONE_POOL_MIN, PaneBudget.PHONE_DECK_MIN, FormFactor.PHONE_BELOW)))
                put("modules", ints((-2..6).map { PaneBudget.modules(it) } + PaneBudget.modules(Int.MAX_VALUE)))
                put("holds", buildJsonArray { PaneBudget.Holds.entries.forEach { add(it.name) } })
                put("forms", buildJsonArray { FormFactor.entries.forEach { add(buildJsonArray { add(it.name); add(it.isPhone) }) } })
                put("orientations", buildJsonArray { ScreenOrientation.entries.forEach { add(buildJsonArray { add(it.name); add(it.key); add(it.label); add(it.next().name) }) } })
            }))
            // Every step's edge, a width either side, for every choice; each answer named by touch and groupsOn.
            val widths = listOf(-10, 0, 567, 568, 823, 824, 1079, 1080, 1199, 1200, 1319, 1320, 1439, 1440, 1559, 1560, 1920)
            for (bits in 0 until 8) {
                val aiDocked = bits and 1 != 0; val poolHidden = bits and 2 != 0; val columnHidden = bits and 4 != 0
                add(ParityCase("solve ai=$aiDocked poolHidden=$poolHidden columnHidden=$columnHidden", buildJsonObject {
                    put("op", "solve"); put("aiDocked", aiDocked); put("poolHidden", poolHidden); put("columnHidden", columnHidden); put("widths", ints(widths))
                }, buildJsonObject {
                    for (touch in listOf(false, true)) for (groupsOn in listOf(false, true)) {
                        put("$touch $groupsOn", line(widths.map { w -> panesText(PaneBudget.solve(w, 1000, touch, groupsOn, aiDocked, poolHidden, columnHidden)) }, " "))
                    }
                }))
            }
            // The deck's height under its row and over the foot, by a finger and by a mouse, down to nothing.
            for (touch in listOf(false, true)) {
                val heights = listOf(1000, 112, 81, 80, 79, 56, 0, -5)
                add(ParityCase("solve heights touch=$touch", buildJsonObject { put("op", "heights"); put("touch", touch); put("heights", ints(heights)) }, buildJsonObject {
                    put("panes", line(heights.map { h -> panesText(PaneBudget.solve(1400, h, touch, true, false, false, false)) }, " "))
                }))
            }
            val windows = listOf(-10f, 0f, 56f, 100f, 400f, 527f, 583f, 640f, 700f, 760f, 800f, 816f, 900f, 1200f, 2000f, Float.NaN, Float.POSITIVE_INFINITY)
            for (railOut in listOf(false, true)) for (poolVisible in listOf(false, true)) {
                add(ParityCase("phone railOut=$railOut poolVisible=$poolVisible", buildJsonObject { put("op", "phone"); put("railOut", railOut); put("poolVisible", poolVisible); put("windows", floats(windows)) }, buildJsonObject {
                    put("panes", line(windows.map { w -> val p = PaneBudget.phone(w, railOut, poolVisible); line(listOf(p.rail, p.pool, p.deck)) }, " "))
                }))
            }
            val talls = listOf(360 to 800, 412 to 915, 0 to 0, 32 to 160, 31 to 159, 1080 to 2400)
            add(ParityCase("tall", buildJsonObject { put("op", "tall"); put("sizes", buildJsonArray { talls.forEach { (w, h) -> add(ints(listOf(w, h))) } }) }, buildJsonObject {
                put("panes", buildJsonArray { talls.forEach { (w, h) -> val p = PaneBudget.tall(w, h); add(ints(listOf(p.deck, p.deckHeight))) } })
            }))
            val sizes = listOf(360f to 800f, 800f to 360f, 599f to 1000f, 600f to 1000f, 1000f to 600f, down(600f) to 2000f, 2560f to 1600f, Float.NaN to 400f, 400f to Float.NaN, Float.NaN to 700f, -0f to 900f, 0f to 0f)
            add(ParityCase("forms", buildJsonObject { put("op", "forms"); put("sizes", buildJsonArray { sizes.forEach { (w, h) -> add(floats(listOf(w, h))) } }) }, buildJsonObject {
                put("touch", buildJsonArray { sizes.forEach { (w, h) -> add(FormFactor.of(w, h, true).name) } })
                put("mouse", buildJsonArray { sizes.forEach { (w, h) -> add(FormFactor.of(w, h, false).name) } })
                put("smallest", buildJsonArray { sizes.forEach { (w, _) -> add(FormFactor.ofSmallestWidth(w, true).name) } })
            }))
            val stored = listOf(null, "portrait", "landscape", "auto", "Portrait", "", " auto", "sideways")
            add(ParityCase("orientations", buildJsonObject { put("op", "orientations"); put("stored", strings(stored)) }, buildJsonObject {
                put("parse", buildJsonArray { stored.forEach { add(ScreenOrientation.parse(it)?.name?.let(::JsonPrimitive) ?: JsonNull) } })
                for (form in FormFactor.entries) {
                    put("default ${form.name}", ScreenOrientation.defaultFor(form).name)
                    put("resolve ${form.name}", buildJsonArray { stored.forEach { add(ScreenOrientation.resolve(it, form).name) } })
                    put("forced ${form.name}", buildJsonArray { stored.forEach { add(ScreenOrientation.resolve(it, form, true).name) } })
                    put("unforced ${form.name}", buildJsonArray { stored.forEach { add(ScreenOrientation.resolve(it, form, false).name) } })
                }
            }))
        }
}

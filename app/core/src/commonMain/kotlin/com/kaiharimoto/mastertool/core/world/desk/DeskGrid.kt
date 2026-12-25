package com.kaiharimoto.mastertool.core.world.desk

import kotlin.math.floor

/**
 * The desktop's icon grid (§2.1, `DeskGridTest`): 88 × 80 dp tiles from the top-left, [INSET] in, the built-ins in a
 * column (two where the desktop is too short for one) and Ai's apps in columns of their own under *Made by Ai* ([MADE_HEAD]). How wide the icon columns stand is what
 * the work area starts after, so it is measured from the apps there are *now* — a window Ai opens on the app it has just
 * made must not land on that app's own new column, half covering its icon (the sliver at x ≈ 112–128 in the studio).
 */
object DeskGrid {
    const val TILE_W = 88.0
    const val TILE_H = 80.0
    const val GAP = 8.0
    const val INSET = 16.0

    /** The *Made by Ai* heading over Ai's apps: their column's tiles start under it. */
    const val MADE_HEAD = 28.0

    /** How many tiles a column holds on a desktop [height] dp tall. */
    fun rows(height: Double): Int = ((height - INSET * 2 - MADE_HEAD) / TILE_H).toInt().coerceAtLeast(1)

    /** How many icon columns there are: the built-ins, then Ai's [apps], a column more each time one is full. */
    fun columns(apps: Int, rows: Int): Int = 1 + if (apps <= 0) 0 else (apps + rows - 1) / rows.coerceAtLeast(1)

    /** How many of the built-ins a column holds: all of them where they fit, and never fewer than half, so two columns do. */
    private fun builtRows(height: Double): Int = ((height - INSET) / TILE_H).toInt().coerceIn((BuiltInApp.entries.size + 1) / 2, BuiltInApp.entries.size)

    /** How many columns the built-ins take, and so the first of Ai's: one, or two on a desktop too short for one (B341). */
    fun built(height: Double): Int = if (builtRows(height) < BuiltInApp.entries.size) 2 else 1

    /** How far the icon columns reach from the desktop's left edge, in dp: where the work area begins. */
    fun width(apps: Int, height: Double): Double {
        val cols = built(height) + columns(apps, rows(height)) - 1
        return INSET + TILE_W * cols + GAP * (cols - 1)
    }

    /** [area] with its icon columns measured for [apps] apps. */
    fun area(area: DeskArea, apps: Int): DeskArea = area.copy(iconColumns = width(apps, area.full.h))

    /** Where a column's left edge stands, in dp. */
    fun left(col: Int): Double = INSET + (TILE_W + GAP) * col

    /** Where a column's first tile stands on a desktop [height] dp tall, in dp: Ai's columns begin under their heading. */
    fun top(col: Int, height: Double): Double = INSET + if (col >= built(height)) MADE_HEAD else 0.0

    /** How many whole tiles stand in [col] above the desktop's foot, and how many columns before its right edge. */
    private fun deep(col: Int, height: Double): Int = floor((height - top(col, height)) / TILE_H).toInt().coerceAtLeast(1)
    private fun across(width: Double): Int = floor((width - INSET + GAP) / (TILE_W + GAP)).toInt().coerceAtLeast(1)

    /** The cell nearest to a tile let go at ([x], [y]) dp, of those that are whole on the desktop. */
    fun under(x: Double, y: Double, width: Double, height: Double): Pair<Int, Int> {
        val col = floor((x - INSET) / (TILE_W + GAP) + 0.5).toInt().coerceIn(0, across(width) - 1)
        val row = floor((y - top(col, height)) / TILE_H + 0.5).toInt().coerceIn(0, deep(col, height) - 1)
        return col to row
    }

    /**
     * Each icon's cell, in order: the built-ins, then Ai's [made] (their keys). One the person moved stands where they put it
     * ([own]) while that cell is whole on a desktop [width] × [height] dp; on a smaller one it is back in its own place, so
     * that nothing is out of sight (B325). Where someone else was put in an icon's own place, it takes the first one free;
     * of two put in one cell, the one put there last stands in it (B959).
     */
    fun cells(made: List<String>, own: List<IconCell>, width: Double, height: Double): List<IconCell> {
        val built = built(height)
        val down = builtRows(height)
        val rows = rows(height)
        val places = BuiltInApp.entries.mapIndexed { i, b -> IconCell(b.id, i / down, i % down) } +
            made.mapIndexed { i, app -> IconCell(app, built + i / rows, i % rows) }
        val shown = places.map { it.app }.toSet()
        val kept = HashMap<String, IconCell>()
        for (c in own.asReversed()) {
            val stands = c.app in shown && c.col < across(width) && c.row < deep(c.col, height)
            if (stands && c.app !in kept && kept.values.none { it.col == c.col && it.row == c.row }) kept[c.app] = c
        }
        val put = places.mapNotNull { kept[it.app] }.map { it.col to it.row }.toSet()
        val taken = put.toMutableSet()
        places.filter { it.app !in kept }.forEach { taken += it.col to it.row }
        return places.map { place ->
            kept[place.app] ?: if ((place.col to place.row) !in put) {
                place
            } else {
                val free = (0 until across(width)).firstNotNullOfOrNull { col ->
                    (0 until deep(col, height)).firstOrNull { row -> (col to row) !in taken }?.let { row -> col to row }
                }
                free?.let { taken += it; place.copy(col = it.first, row = it.second) } ?: place
            }
        }
    }
}

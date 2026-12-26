package com.kaiharimoto.mastertool.core.operator

/**
 * What Claude sees of the window beyond a picture (`docs/operator/REDTEAM.md` S7, U6, U7): a part of it (a crop), what
 * moved since an earlier picture (a diff), and the window's own tree of what it shows and what can be pressed — the
 * accessibility tree the kit's labels already feed for a screen reader. Pure: the desk hands in pixels and nodes.
 */

/** A rectangle in the window's own pixels. */
data class ShotBox(val x: Int, val y: Int, val w: Int, val h: Int) {
    val right: Int get() = x + w
    val bottom: Int get() = y + h
    override fun toString(): String = "($x,$y ${w}×$h)"

    companion object {
        /** [x], [y], [w], [h] held inside a [width]×[height] window; null when nothing of it is inside. */
        fun inside(x: Int, y: Int, w: Int, h: Int, width: Int, height: Int): ShotBox? {
            val left = x.coerceIn(0, width)
            val top = y.coerceIn(0, height)
            val r = (x + w).coerceIn(0, width)
            val b = (y + h).coerceIn(0, height)
            return if (r > left && b > top) ShotBox(left, top, r - left, b - top) else null
        }
    }
}

/** What changed between two pictures of the same size. */
data class ShotDiff(
    val changed: Int,
    val total: Int,
    /** The changed regions, largest first, in the pictures' pixels: cells of [ShotCompare.CELL] joined where they touch. */
    val regions: List<ShotBox>,
) {
    val fraction: Double get() = if (total == 0) 0.0 else changed.toDouble() / total

    /**
     * In words, for Claude: how much moved and where — each region in the window's pixels when the pictures compared were
     * scaled down by [scale] from a part of the window whose corner is ([dx], [dy]).
     */
    fun words(scale: Double = 1.0, dx: Int = 0, dy: Int = 0): String = when {
        changed == 0 -> "Nothing changed."
        else -> {
            val pct = (fraction * 1000).toLong() / 10.0
            fun s(v: Int) = (v * scale).toInt()
            "Changed: $pct% of the pixels, in ${regions.size} region${if (regions.size == 1) "" else "s"}: " +
                regions.joinToString("; ") { r -> "(${dx + s(r.x)},${dy + s(r.y)} ${s(r.w)}×${s(r.h)})" }
        }
    }
}

object ShotCompare {
    /** Cells this many pixels a side: a change is located to the cell, never to the pixel. */
    const val CELL = 16

    /** A channel moved by at most this much is the same pixel (JPEG's noise, anti-aliasing). */
    const val TOLERANCE = 24

    /** Regions said at most. */
    const val REGIONS = 8

    /**
     * [a] against [b], ARGB pixels of two [width]×[height] pictures: the pixels that moved by more than [tolerance] on any
     * channel, and where, as joined cells. Null when the sizes differ.
     */
    fun compare(a: IntArray, b: IntArray, width: Int, height: Int, tolerance: Int = TOLERANCE): ShotDiff? {
        if (a.size != width * height || b.size != width * height) return null
        val cols = (width + CELL - 1) / CELL
        val rows = (height + CELL - 1) / CELL
        val hot = BooleanArray(cols * rows)
        var changed = 0
        for (y in 0 until height) {
            val row = y * width
            for (x in 0 until width) {
                if (differs(a[row + x], b[row + x], tolerance)) {
                    changed++
                    hot[(y / CELL) * cols + x / CELL] = true
                }
            }
        }
        return ShotDiff(changed, width * height, regions(hot, cols, rows, width, height))
    }

    private fun differs(p: Int, q: Int, t: Int): Boolean {
        if (p == q) return false
        for (shift in intArrayOf(16, 8, 0)) {
            val d = ((p shr shift) and 0xff) - ((q shr shift) and 0xff)
            if (d > t || d < -t) return true
        }
        return false
    }

    /** The hot cells joined where they touch (sides and corners), each group's bounding box, largest first. */
    private fun regions(hot: BooleanArray, cols: Int, rows: Int, width: Int, height: Int): List<ShotBox> {
        val seen = BooleanArray(hot.size)
        val out = ArrayList<ShotBox>()
        val stack = ArrayList<Int>()
        for (start in hot.indices) {
            if (!hot[start] || seen[start]) continue
            var minC = cols; var minR = rows; var maxC = -1; var maxR = -1
            stack.add(start)
            seen[start] = true
            while (stack.isNotEmpty()) {
                val i = stack.removeAt(stack.size - 1)
                val c = i % cols
                val r = i / cols
                if (c < minC) minC = c
                if (r < minR) minR = r
                if (c > maxC) maxC = c
                if (r > maxR) maxR = r
                for (dr in -1..1) for (dc in -1..1) {
                    val nr = r + dr
                    val nc = c + dc
                    if (nr < 0 || nc < 0 || nr >= rows || nc >= cols) continue
                    val j = nr * cols + nc
                    if (hot[j] && !seen[j]) {
                        seen[j] = true
                        stack.add(j)
                    }
                }
            }
            val x = minC * CELL
            val y = minR * CELL
            out += ShotBox(x, y, ((maxC + 1) * CELL).coerceAtMost(width) - x, ((maxR + 1) * CELL).coerceAtMost(height) - y)
        }
        return out.sortedByDescending { it.w.toLong() * it.h }.take(REGIONS)
    }
}

/**
 * One node of the window's accessibility tree as the desk reads it: its role, its name (the kit's label: what a screen
 * reader says, `Modifier.cursor`'s `label`), its description, its states, and where it is in the window.
 */
data class SightNode(
    val role: String,
    val name: String = "",
    val description: String = "",
    val states: List<String> = emptyList(),
    val bounds: ShotBox? = null,
    val children: List<SightNode> = emptyList(),
)

object SightTree {
    /** Lines at most: past it the rest is counted. */
    const val LINES = 1_500

    /** The roles that say nothing by themselves: a node of one of them with no name is passed through to its children. */
    private val QUIET = setOf("panel", "filler", "layered pane", "root pane", "viewport", "scroll pane", "unknown", "group", "")

    /**
     * [root] as indented lines, one a node worth saying — a role with a name, a description or a state — the quiet wrappers
     * folded away; each with its box in the window. [under] keeps only the subtree whose node's name holds it.
     */
    fun lines(root: SightNode, under: String? = null): List<String> {
        val out = ArrayList<String>()
        var dropped = 0
        fun walk(n: SightNode, depth: Int, inside: Boolean) {
            val here = inside || under.isNullOrBlank() || n.name.contains(under, ignoreCase = true)
            val says = n.name.isNotBlank() || n.description.isNotBlank() || n.role !in QUIET
            val next = if (says && here) depth + 1 else depth
            if (says && here) {
                if (out.size < LINES) out += "  ".repeat(depth) + line(n) else dropped++
            }
            n.children.forEach { walk(it, next, here && !under.isNullOrBlank()) }
        }
        walk(root, 0, false)
        if (dropped > 0) out += "… and $dropped more: ask for a part with under."
        return out
    }

    /** [text] on the one line a node has: whatever ends a line, or is a control character, as a space (B606). */
    private fun flat(text: String) = text.map { if (it.isISOControl() || it == '\u2028' || it == '\u2029') ' ' else it }.joinToString("")

    fun line(n: SightNode): String = buildString {
        append(n.role.ifBlank { "node" })
        if (n.name.isNotBlank()) append(" \"").append(flat(n.name).take(120)).append('"')
        if (n.description.isNotBlank() && n.description != n.name) append(" — ").append(flat(n.description).take(120))
        val states = n.states.filter { it in SAID }
        if (states.isNotEmpty()) append(" [").append(states.joinToString()).append(']')
        n.bounds?.let { append(' ').append(it) }
    }

    /** The states worth saying: what can be pressed and what is chosen, shown or not to be used. */
    private val SAID = setOf("focused", "selected", "checked", "pressed", "expanded", "collapsed", "disabled", "editable")
}

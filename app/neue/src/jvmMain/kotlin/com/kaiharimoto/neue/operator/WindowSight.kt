package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.SightNode
import com.kaiharimoto.neue.platform.MinimisedStop
import kotlinx.coroutines.delay
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.awt.Window
import java.util.Locale
import javax.accessibility.AccessibleContext
import javax.accessibility.AccessibleState

/**
 * desk_tree (`docs/operator/REDTEAM.md` S7, U6): the window's accessibility tree, read through Java's own accessibility API on
 * the window's thread — what a screen reader reads, which Compose builds from the semantics the kit gives every control
 * (`Modifier.cursor`'s label is its name, I.3). No offscreen rendering and no second tree over the live holders: the window
 * the person sees is the one read. Bounds are in the window's pixels, as desk_screenshot's are.
 */
object WindowSight {
    internal var phone: Window? = null
    /** Nodes read at most, and how deep: a pool of thousands of cards is counted past it, never walked whole. */
    const val NODES = 6_000
    const val DEPTH = 60
    /** From this many characters a key is looked for inside other words too. */
    private const val PART = 4
    /** What a password is drawn as. */
    private const val DOT = '\u2022'
    private const val WAIT_MS = 5_000L
    /** How long a minimised window is given to draw what changed while it drew nothing, before it is read. */
    private const val CATCH_UP_MS = 250L

    suspend fun tree(phoneOnly: Boolean = false): Result<SightNode> = runCatching {
        withTimeoutOrNull(WAIT_MS) {
            withContext(Dispatchers.Main) {
                // A minimised window draws nothing (MinimisedStop), and Compose builds its semantics on a frame: so the
                // read lifts the stop and gives the window a moment to catch up, or the tree would be the one it had
                // when it was minimised.
                val behind = MinimisedStop.stopped
                MinimisedStop.drawing {
                    if (behind) delay(CATCH_UP_MS)
                    read(phoneOnly)
                }
            }
        }
            ?: error("The window did not answer in ${WAIT_MS / 1000} s (its thread is busy or hung)")
    }

    private fun read(phoneOnly: Boolean): SightNode {
        val windows = Window.getWindows().filter { it.isShowing && ((it === phone) == phoneOnly) }
        if (windows.isEmpty()) error("No window is open")
        val budget = intArrayOf(NODES)
        val keys = (WindowGrab.keys.spots() + PhoneGrab.keys.spots()).map { it.words }
        val read = windows.map { w ->
            val t = w.graphicsConfiguration?.defaultTransform
            val origin = runCatching { w.locationOnScreen }.getOrNull() ?: java.awt.Point(0, 0)
            node(w.accessibleContext, Frame(origin.x, origin.y, t?.scaleX ?: 1.0, t?.scaleY ?: 1.0), 0, budget, keys)
        }
        return if (read.size == 1) read.single() else SightNode("windows", children = read)
    }

    /** The window a node is measured against: its corner on the screen and its pixels to a point. */
    private class Frame(val x: Int, val y: Int, val sx: Double, val sy: Double)

    /** [text] of a node, or that it is withheld: one of [keys] on the screen, as it is or as dots, whose number tells its length. */
    internal fun seen(text: String, keys: List<String>): String {
        val holds = keys.any { k -> text == k || (k.length >= PART && k in text) || (text.length == k.length && text.all { it == DOT }) }
        return if (holds) Withheld.KEY else text
    }

    private fun node(c: AccessibleContext?, f: Frame, depth: Int, budget: IntArray, keys: List<String>): SightNode {
        if (c == null) return SightNode("unknown")
        budget[0]--
        val role = runCatching { c.accessibleRole?.toDisplayString(Locale.ENGLISH) }.getOrNull().orEmpty()
        val name = seen(runCatching { c.accessibleName }.getOrNull().orEmpty(), keys)
        val description = seen(runCatching { c.accessibleDescription }.getOrNull().orEmpty(), keys)
        val set = runCatching { c.accessibleStateSet }.getOrNull()
        val states = runCatching { set?.toArray()?.map { it.toDisplayString(Locale.ENGLISH) } }.getOrNull().orEmpty() +
            (if (set != null && !set.contains(AccessibleState.ENABLED)) listOf("disabled") else emptyList())
        val bounds = runCatching {
            val component = c.accessibleComponent ?: return@runCatching null
            val at = component.locationOnScreen ?: return@runCatching null
            val size = component.size ?: return@runCatching null
            ShotBox(((at.x - f.x) * f.sx).toInt(), ((at.y - f.y) * f.sy).toInt(), (size.width * f.sx).toInt(), (size.height * f.sy).toInt())
        }.getOrNull()
        val count = runCatching { c.accessibleChildrenCount }.getOrDefault(0)
        val children = if (depth >= DEPTH) emptyList() else (0 until count).mapNotNull { i ->
            if (budget[0] <= 0) return@mapNotNull null
            runCatching { c.getAccessibleChild(i)?.accessibleContext }.getOrNull()?.let { node(it, f, depth + 1, budget, keys) }
        }
        val cut = if (count > children.size && budget[0] <= 0) listOf(SightNode("note", "${count - children.size} more not read: the tree is larger than ${NODES} nodes")) else emptyList()
        return SightNode(role, name, description, states, bounds, children + cut)
    }
}

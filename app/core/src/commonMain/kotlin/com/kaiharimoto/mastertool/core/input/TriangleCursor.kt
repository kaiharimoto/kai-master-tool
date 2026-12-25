package com.kaiharimoto.mastertool.core.input

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Neue UI's cursor (`docs/neue-ui/CURSOR.md`, NEUE-UI §8; kai, 2026-12-07: *"a triangle, that will still have captions but
 * no box around the caption"*), as arithmetic: which pointer the system shows, what the caption says, where it stands, and
 * when it moves. It replaces Crop caption's frame; its rules for flipping near the window's edges carry over.
 *
 * Two things keep it cheap, which is why it is shaped as it is:
 * - **The triangle is the system's own pointer** where a platform can show a custom one ([Pointer] picks the image), so a
 *   pointer crossing a page whose cards are still asks the app for no frame at all.
 * - **The caption stands by its target, not by the pointer**: it is placed when the target changes and stays there while
 *   the pointer moves over the target; a wide target (a card, a pane, a field, a list row) places it by the pointer in
 *   steps of a whole line ([STEP]), never frame by frame. One frame per target entered, none for a move within one.
 *
 * Every length here is in dp (window pixels ÷ density).
 */
object TriangleCursor {
    /** The triangle: 16 tall along its axis, 11 across its base, its tip the hotspot. */
    const val HEIGHT = 16f
    const val WIDTH = 11f

    /** Leaning left as a pointer does: the axis from tip to base is this far from straight down, toward the right. */
    const val LEAN_DEGREES = 20f

    /** The ink edge round the paper triangle, and the hollow triangle's line while a button is held. */
    const val EDGE = 1f
    const val HOLLOW = 1.5f

    /**
     * The paper halo round each glyph of a caption on a flat ground, in dp outside the letter: shaped by the letters, never a
     * rectangle behind the line, so the caption reads over a dense column of words (the coordinator, for kai, 2026-12-08).
     */
    const val HALO = 2f

    /** A wide target's caption moves only once the pointer is a whole line from where it was placed. */
    const val STEP = 24f

    /** From the target's foot (or the triangle's base, by the pointer) to the caption. */
    const val GAP = 4f

    /** From the pointer's tip to where the caption's words start: clear of the triangle. */
    const val BESIDE = 14f

    /** Below the pointer's tip, where a caption placed by the pointer stands: under the triangle's base. */
    const val BELOW = 18f

    /** The window's edge the caption keeps clear of. */
    const val MARGIN = 4f

    /** A target this wide or this tall places its caption by the pointer (a pane, a list row, a card, a field). */
    const val WIDE_W = 480f
    const val TALL_H = 72f

    /** The focus mark (§6.6): a small triangle pointing at the control the keys are on, in the gutter before it. */
    const val FOCUS_W = 8f
    const val FOCUS_H = 9f
    const val FOCUS_GAP = 4f

    /** The caret over text: as tall as a line of 14, capped by a small triangle. */
    const val CARET_H = 20f
    const val CARET_CAP = 6f

    /** What the system shows, or the layer draws where the system cannot. */
    enum class Pointer { SOLID, HOLLOW, HALF, CARET, RESIZE_H, RESIZE_V, HIDDEN, SYSTEM }

    /** The triangle's three corners, tip first, with the tip at (0, 0): x, y pairs in dp. */
    fun triangle(): FloatArray {
        val a = LEAN_DEGREES * PI.toFloat() / 180f
        // The axis from the tip to the base's middle, and across the base.
        val ax = sin(a)
        val ay = cos(a)
        val bx = ay
        val by = -ax
        val mx = ax * HEIGHT
        val my = ay * HEIGHT
        val h = WIDTH / 2f
        return floatArrayOf(0f, 0f, mx + bx * h, my + by * h, mx - bx * h, my - by * h)
    }

    /** The focus mark's corners (►), its tip on the right at ([FOCUS_W], [FOCUS_H] / 2). */
    fun focusMark(): FloatArray = floatArrayOf(0f, 0f, FOCUS_W, FOCUS_H / 2f, 0f, FOCUS_H)

    /** Where the focus mark stands for a control at [bounds]: in the gutter before it, on its middle. Its top-left. */
    fun focusAt(bounds: CursorBox): Pair<Float, Float> =
        (bounds.x - FOCUS_GAP - FOCUS_W).coerceAtLeast(0f) to (bounds.y + bounds.h / 2f - FOCUS_H / 2f)

    /** The target under ([x], [y]): the innermost of those containing it; of two the same size, the later declared. */
    fun <T> innermost(targets: List<T>, x: Float, y: Float, boundsOf: (T) -> CursorBox): T? {
        var best: T? = null
        var bestArea = Float.MAX_VALUE
        for (t in targets) {
            val b = boundsOf(t)
            if (!b.contains(x, y)) continue
            if (b.area <= bestArea) {
                best = t
                bestArea = b.area
            }
        }
        return best
    }

    /** The state: busy over everything, else the target's own, else default. */
    fun modeOf(target: CursorTarget?, busy: CursorBusy?): CursorMode = when {
        busy != null -> CursorMode.BUSY
        target == null -> CursorMode.DEFAULT
        else -> target.mode
    }

    /** Which pointer: hollow while a button is held, half over what is disabled, a caret over text, two triangles to resize. */
    fun pointerOf(mode: CursorMode, target: CursorTarget?, pressed: Boolean, hidden: Boolean = false): Pointer = when {
        mode == CursorMode.NATIVE -> Pointer.SYSTEM
        hidden || mode == CursorMode.PAW -> Pointer.HIDDEN
        mode == CursorMode.NO -> Pointer.HALF
        mode == CursorMode.TEXT -> Pointer.CARET
        mode == CursorMode.DRAG -> {
            val r = target?.bounds
            if (r != null && !target.slider && r.h > r.w * 1.5f) Pointer.RESIZE_V else Pointer.RESIZE_H
        }
        pressed -> Pointer.HOLLOW
        else -> Pointer.SOLID
    }

    /**
     * What the caption says, or null for none. A button that shows its words needs none unless it says more ([caption]) or
     * a tip round it does ([tip]: `Export the deck · Ctrl E`); a target that shows no words says its label; a disabled one
     * says why; a field says Edit until it has focus; a drag its name and live value; busy its label and percentage.
     */
    fun caption(mode: CursorMode, target: CursorTarget?, busy: CursorBusy?, tip: String? = null): CursorCaption? {
        if (mode == CursorMode.BUSY) {
            return CursorCaption(busy?.label ?: "Working", busy?.pct?.let { "${it.roundToInt()}%" } ?: "")
        }
        val own = when (mode) {
            CursorMode.POINTER -> when {
                target == null -> null
                target.caption != null -> CursorCaption(target.caption)
                target.label != null && !target.showsWords -> CursorCaption(target.label)
                else -> null
            }
            CursorMode.TEXT -> if (target == null || target.focused || target.readOnly) null else CursorCaption(target.caption ?: "Edit")
            CursorMode.DRAG -> {
                val name = target?.caption ?: target?.label ?: ""
                val value = target?.value ?: ""
                if (name.isEmpty() && value.isEmpty()) null else CursorCaption(name, value)
            }
            CursorMode.NO -> (target?.reason ?: target?.caption)?.let { CursorCaption(it) }
            CursorMode.PAW -> target?.caption?.let { CursorCaption(it) }
            CursorMode.DEFAULT -> null
            else -> null
        }
        if (own != null) return own
        // A tip names what is under the pointer when the target says nothing of its own; never over a disabled one, whose
        // reason is what matters, nor over text being typed.
        val typing = mode == CursorMode.TEXT && target?.focused == true
        return if (tip != null && !typing && mode != CursorMode.NO && mode != CursorMode.NATIVE) CursorCaption(tip) else null
    }

    /** Whether a caption is placed by the pointer, in steps, rather than at the target's foot. */
    fun byPointer(mode: CursorMode, target: CursorTarget?): Boolean = when {
        target == null -> true
        mode == CursorMode.BUSY || mode == CursorMode.TEXT || mode == CursorMode.DRAG || mode == CursorMode.PAW -> true
        target.emphasis -> true
        else -> target.bounds.w >= WIDE_W || target.bounds.h >= TALL_H
    }

    /** Whether a caption placed by the pointer at ([fromX], [fromY]) moves now the pointer is at ([x], [y]): a whole line away. */
    fun stepped(fromX: Float, fromY: Float, x: Float, y: Float): Boolean = abs(x - fromX) >= STEP || abs(y - fromY) >= STEP

    /**
     * Where a caption [capW] × [capH] stands, its top-left. At a target's foot: just past the pointer where it entered
     * ([x]), [GAP] under the target. By the pointer: beside the triangle, under its base. Above instead near the window's
     * foot, left of the pointer near its right edge, never out of the window.
     */
    fun captionAt(
        target: CursorBox?,
        byPointer: Boolean,
        x: Float,
        y: Float,
        capW: Float,
        capH: Float,
        windowWidth: Float,
        windowHeight: Float,
    ): Pair<Float, Float> {
        var cx = x + BESIDE
        if (cx + capW > windowWidth - MARGIN) cx = x - GAP - capW
        cx = cx.coerceIn(MARGIN, max(MARGIN, windowWidth - capW - MARGIN))
        val foot = target != null && !byPointer
        var cy = if (foot) target!!.bottom + GAP else y + BELOW
        if (cy + capH > windowHeight - MARGIN) cy = (if (foot) target!!.y else y) - GAP - capH
        cy = cy.coerceIn(MARGIN, max(MARGIN, windowHeight - capH - MARGIN))
        return cx.roundToInt().toFloat() to cy.roundToInt().toFloat()
    }
}

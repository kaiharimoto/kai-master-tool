package com.kaiharimoto.mastertool.core.input

/**
 * What the pointer means over a thing on screen (NEUE-UI §8): the Compose form of the DOM semantics and `data-cursor*`
 * hooks the web kit reads. The screen declares each target's intent; [TriangleCursor] answers what the cursor shows.
 *
 * [PAW] is Chessy's petting mode's own (kai, 2026-10): a soft paw in place of the triangle, with the target's caption.
 */
enum class CursorMode { DEFAULT, POINTER, TEXT, DRAG, NO, BUSY, NATIVE, PAW }

/** A rectangle in window pixels. */
data class CursorBox(val x: Float, val y: Float, val w: Float, val h: Float) {
    val right: Float get() = x + w
    val bottom: Float get() = y + h
    fun contains(px: Float, py: Float): Boolean = px >= x && px < right && py >= y && py < bottom
    val area: Float get() = w * h
}

/**
 * One target and what the pointer means over it.
 *
 * - [caption]: `data-cursor-caption`, what a press does.
 * - [label]: `aria-label`, captioned only when the target [showsWords] is false.
 * - [reason]: `data-cursor-reason`, on a [CursorMode.NO] target.
 * - [value]: `data-cursor-value` / `aria-valuetext`, on a [CursorMode.DRAG] target.
 * - [fontSize], [singleLine], [focused], [readOnly]: what a text field's caret needs.
 * - [slider]: a horizontal range.
 * - [emphasis]: a card — a picture, over which the caption is set paper with an ink edge round each glyph, and placed by
 *   the pointer rather than at the card's foot.
 */
data class CursorTarget(
    val mode: CursorMode,
    val bounds: CursorBox,
    val caption: String? = null,
    val label: String? = null,
    val showsWords: Boolean = false,
    val reason: String? = null,
    val value: String? = null,
    val fontSize: Float = 14f,
    val singleLine: Boolean = true,
    val focused: Boolean = false,
    val readOnly: Boolean = false,
    val slider: Boolean = false,
    val emphasis: Boolean = false,
)

/** `setBusy(…)`: a label and a percentage, both optional. */
data class CursorBusy(val label: String? = null, val pct: Float? = null)

/** The caption's words: [text] and a [value] after it (a drag's live value, a key). */
data class CursorCaption(val text: String, val value: String = "") {
    /** As it is drawn: the text, then the value after a space. */
    val shown: String get() = if (value.isEmpty()) text else if (text.isEmpty()) value else "$text $value"
}

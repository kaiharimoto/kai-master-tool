package com.kaiharimoto.mastertool.studio

import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerKeyboardModifiers
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.DeskKeys
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.onKey

/**
 * A script of gestures and keys played through the builder's real handlers, for the Rust rewrite's builder
 * (`docs/rust/R3.md`, `fixtures/ui/builder/gestures/`): `--gestures=right@0.074,0.272;drag@…>…;key@ctrl+z;move@…;rest@5000`.
 *
 * Unlike `--mouse`, a drag here is kept (never undone), a key goes through the window's own key handler ([onKey]) as a
 * window's would, and after every step the whole deck is logged by passcode, with the selection and the history, so the
 * Rust builder can be held to Kotlin's deck after each step and not to its counts alone.
 *
 * - `left`, `right`, `shift-right`, `shift-left`, `left-hold`, `right-hold` `@x,y`: a press and a release at a fraction
 *   of the frame, as `--mouse` presses (3 frames between them, 50 for a hold, 30 after).
 * - `drag@x,y>x,y`: the primary button pressed, moved there in 16 steps a frame apart, and let go, as `--drags` drags.
 * - `key@ctrl+shift+z`: a chord's key going down and up through the window's key handler; the key is named as
 *   `DeskKeys` names it.
 * - `move@x,y`: the pointer moved there, nothing pressed.
 * - `leave@x,y`: the pointer moved there and out of the window, so nothing is under it and no pointer is drawn.
 * - `wheel@x,y,dy` and `shift-wheel@x,y,dy`: the pointer moved there and the wheel turned `dy` notches, down for a positive
 *   one, as a window hands Compose a wheel (`ComposeSceneMediator.onMouseWheelEvent`: across with Shift held), then 30
 *   frames. A script with a wheel logs the deck's size and the groups' gap after every step too.
 * - `rest@ms`: frames drawn for that long by the wall's clock, so what the app times by it (a toast, Auto save) is done.
 */
internal object GestureStudio {

    suspend fun run(spec: String, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, width: Int, height: Int) {
        fun at(where: String): Offset = where.split(",").map { it.trim().toFloat() }.let { (fx, fy) -> Offset(fx * width, fy * height) }
        val wheeled = "wheel@" in spec
        spec.split(";").map { it.trim() }.filter { it.isNotEmpty() }.forEachIndexed { i, step ->
            val (kind, where) = step.split("@", limit = 2)
            when (kind) {
                "drag" -> {
                    val (a, b) = where.split(">")
                    drag(scene, clock, at(a), at(b))
                }
                "key" -> key(clock, h, where)
                "move" -> {
                    scene.sendPointerEvent(PointerEventType.Move, at(where))
                    clock.run(30)
                }
                "leave" -> {
                    scene.sendPointerEvent(PointerEventType.Move, at(where))
                    clock.run(2)
                    scene.sendPointerEvent(PointerEventType.Exit, at(where))
                    clock.run(30)
                }
                "wheel", "shift-wheel" -> {
                    val (fx, fy, dy) = where.split(",").map { it.trim().toFloat() }
                    wheel(scene, clock, Offset(fx * width, fy * height), dy, shift = kind == "shift-wheel")
                }
                "rest" -> {
                    val until = System.currentTimeMillis() + where.toLong()
                    while (System.currentTimeMillis() < until) clock.run(1)
                    clock.run(10)
                }
                else -> press(scene, clock, kind, at(where))
            }
            println("[neue-studio] gesture $i $step: ${state(h)}${if (wheeled) sizes(h) else ""}")
        }
    }

    /** The deck by passcode, the selection, the history and the search, after a step. */
    private fun state(h: NeueHolders): String {
        val b = h.builder
        fun section(s: DeckSection) = b.deck[s].joinToString(",") { it.value.toString() }
        val selection = when (val sel = h.neue.selection) {
            is Selection.InDeck -> "deck:${sel.section.name.lowercase()}:${sel.index}"
            is Selection.InPool -> "pool:${sel.row}"
            null -> "none"
        }
        return "main=[${section(DeckSection.MAIN)}] extra=[${section(DeckSection.EXTRA)}] side=[${section(DeckSection.SIDE)}] " +
            "selection=$selection undo=${b.canUndo} redo=${b.canRedo} query=\"${b.query}\" lens=${b.lens.name.lowercase()} " +
            "arrangement=${h.neue.prefs.arrangement.name.lowercase()} pool=${h.neue.prefs.poolVisible} inspector=${h.neue.prefs.inspectorVisible}"
    }

    /** The deck's size on the wheel and the groups' gap, as stored: what a wheel over the deck changes. */
    private fun sizes(h: NeueHolders): String = " zoom=${h.neue.prefs.deckZoom} gap=${h.neue.prefs.groupGap}"

    /**
     * The wheel turned [dy] notches at [at], as a window's wheel reaches Compose: its rotation down the page, or across it
     * with Shift held. The studio's event carries no AWT event, so Compose reads it as one line a notch (`getScrollAmount`).
     */
    private suspend fun wheel(scene: ImageComposeScene, clock: FrameClock, at: Offset, dy: Float, shift: Boolean) {
        scene.sendPointerEvent(PointerEventType.Move, at)
        clock.run(4)
        scene.sendPointerEvent(
            PointerEventType.Scroll,
            at,
            scrollDelta = if (shift) Offset(dy, 0f) else Offset(0f, dy),
            keyboardModifiers = PointerKeyboardModifiers(isShiftPressed = shift),
        )
        clock.run(30)
    }

    private suspend fun press(scene: ImageComposeScene, clock: FrameClock, kind: String, at: Offset) {
        val secondary = kind.startsWith("right") || kind.startsWith("shift-right")
        val shift = kind.startsWith("shift")
        val hold = kind.endsWith("hold")
        val buttons = PointerButtons(isPrimaryPressed = !secondary, isSecondaryPressed = secondary)
        val button = if (secondary) PointerButton.Secondary else PointerButton.Primary
        val mods = PointerKeyboardModifiers(isShiftPressed = shift)
        scene.sendPointerEvent(PointerEventType.Move, at)
        clock.run(4)
        scene.sendPointerEvent(PointerEventType.Press, at, buttons = buttons, keyboardModifiers = mods, button = button)
        clock.run(if (hold) 50 else 3)
        scene.sendPointerEvent(PointerEventType.Release, at, buttons = PointerButtons(), keyboardModifiers = mods, button = button)
        clock.run(30)
    }

    private suspend fun drag(scene: ImageComposeScene, clock: FrameClock, from: Offset, to: Offset) {
        val primary = PointerButtons(isPrimaryPressed = true)
        scene.sendPointerEvent(PointerEventType.Move, from)
        clock.run(2)
        scene.sendPointerEvent(PointerEventType.Press, from, buttons = primary, button = PointerButton.Primary)
        clock.run(1)
        for (k in 1..16) {
            scene.sendPointerEvent(PointerEventType.Move, from + (to - from) * (k / 16f), buttons = primary)
            clock.run(1)
        }
        clock.run(2)
        scene.sendPointerEvent(PointerEventType.Release, to, buttons = PointerButtons(), button = PointerButton.Primary)
        clock.run(30)
    }

    /** `ctrl+shift+z`: the modifiers by name, then the key as `DeskKeys` names it. */
    private suspend fun key(clock: FrameClock, h: NeueHolders, chord: String) {
        val parts = chord.lowercase().split("+")
        val name = parts.last()
        val key = DeskKeys.names.entries.firstOrNull { it.value == name }?.key ?: error("no key named $name")
        fun event(type: KeyEventType) = KeyEvent(
            key = key,
            type = type,
            isCtrlPressed = "ctrl" in parts,
            isAltPressed = "alt" in parts,
            isShiftPressed = "shift" in parts,
        )
        h.onKey(event(KeyEventType.KeyDown))
        clock.run(2)
        h.onKey(event(KeyEventType.KeyUp))
        clock.run(30)
    }
}

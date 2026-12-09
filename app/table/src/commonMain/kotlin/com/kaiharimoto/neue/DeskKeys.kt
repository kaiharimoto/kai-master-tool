package com.kaiharimoto.neue

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.utf16CodePoint
import com.kaiharimoto.mastertool.core.input.KeyChord

/**
 * A key event, as the chord `DeskShortcuts` is written in.
 *
 * Control and Command are folded together — no shortcut tells them apart — and
 * only keys something is bound to are named, so an unbound key is never
 * mistaken for a bound one. `DeskKeysTest` holds this list to the table.
 */
object DeskKeys {
    val names: Map<Key, String> = mapOf(
        Key.Escape to "escape",
        Key.Slash to "slash",
        Key.Comma to "comma",
        Key.Period to "period",
        Key.Equals to "equals",
        Key.Plus to "equals",
        Key.NumPadAdd to "equals",
        Key.Minus to "minus",
        Key.NumPadSubtract to "minus",
        Key.DirectionUp to "up",
        Key.DirectionLeft to "left",
        Key.DirectionRight to "right",
        Key.DirectionDown to "down",
        Key.Enter to "enter",
        Key.NumPadEnter to "enter",
        Key.Delete to "delete",
        Key.Backspace to "backspace",
        Key.Spacebar to "space",
        Key.F1 to "f1",
        Key.F11 to "f11",
        Key.F5 to "f5",
        Key.PageUp to "pageup",
        Key.PageDown to "pagedown",
        Key.MoveHome to "home",
        Key.MoveEnd to "end",
        Key.LeftBracket to "bracketleft",
        Key.RightBracket to "bracketright",
        Key.Grave to "backquote",
        Key.Zero to "0",
        Key.One to "1",
        Key.Two to "2",
        Key.Three to "3",
        Key.Four to "4",
        Key.Five to "5",
        Key.Six to "6",
        Key.Seven to "7",
        Key.Eight to "8",
        Key.Nine to "9",
        Key.Tab to "tab",
        Key.A to "a",
        Key.B to "b",
        Key.C to "c",
        Key.D to "d",
        Key.E to "e",
        Key.F to "f",
        Key.G to "g",
        Key.H to "h",
        Key.I to "i",
        Key.J to "j",
        Key.K to "k",
        Key.L to "l",
        Key.M to "m",
        Key.N to "n",
        Key.O to "o",
        Key.P to "p",
        Key.Q to "q",
        Key.R to "r",
        Key.S to "s",
        Key.T to "t",
        Key.U to "u",
        Key.V to "v",
        Key.W to "w",
        Key.X to "x",
        Key.Y to "y",
        Key.Z to "z",
    )

    /** The key a chord's name stands for — the first listed, so `=` rather than `+` — for a menu's accelerator. */
    fun keyFor(name: String): Key? = names.entries.firstOrNull { it.value == name }?.key

    fun chord(event: KeyEvent): KeyChord? {
        val name = names[event.key] ?: return null
        return KeyChord(
            key = name,
            ctrl = event.isCtrlPressed || event.isMetaPressed,
            // `+` is Shift and `=` on most layouts; zoom means the same either way.
            shift = event.isShiftPressed && name != "equals",
            alt = event.isAltPressed,
        )
    }

    /**
     * What a key typed into the duel's Spotlight in the frame or two before its field has the keyboard: a letter or a
     * digit as the keyboard typed it (Shift's capital, in the keyboard's own layout), a space, or null for anything
     * else. A key whose event carries no character, or a Shift that makes a digit a sign, gives the key's own name.
     */
    fun typed(event: KeyEvent, chord: KeyChord): String? = when {
        chord.key == "space" -> " "
        chord.key.length == 1 && (chord.key[0] in 'a'..'z' || chord.key[0] in '0'..'9') ->
            event.utf16CodePoint.takeIf { it > 0 }?.let(::Char)?.takeIf { it.isLetterOrDigit() }?.toString() ?: chord.key
        else -> null
    }
}

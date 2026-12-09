package com.kaiharimoto.neue.cursor

import androidx.compose.ui.input.pointer.PointerIcon
import com.kaiharimoto.mastertool.core.input.TriangleCursor.Pointer

/**
 * The browser has no blank pointer icon to hand Compose, and the Lounge's page installs no cursor (its host gives no
 * `LocalCursor`): the browser's own arrow stays, as today (`docs/neue-ui/CURSOR.md`, slice 7 for the page).
 */
internal actual fun blankPointerIcon(): PointerIcon = PointerIcon.Default

internal actual object CursorImages {
    actual val available: Boolean = false

    actual fun icon(pointer: Pointer): PointerIcon? = null
}

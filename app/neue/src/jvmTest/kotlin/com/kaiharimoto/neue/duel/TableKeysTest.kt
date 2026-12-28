package com.kaiharimoto.neue.duel

import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.neue.lounge.TableKeys
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** The duel's keys on the Lounge's page. */
@OptIn(InternalComposeUiApi::class)
class TableKeysTest {

    /** The key that opens the box comes up in the box's own field, and the table never hears that it did. */
    @Test
    fun theBoxOpensAtEveryPressOfItsKey() {
        val h = BareTable()
        h.duel.start(DuelHeader("keys", 3, List(2) { SeatSetup("Player $it", List(40) { 900000001 }) }))
        var again = false
        val keys = TableKeys(h) { again }
        fun slash() = keys.onKey(KeyEvent(Key.Slash, KeyEventType.KeyDown), textFocused = false, overlayOpen = false)
        for (time in 1..3) {
            slash()
            assertNotNull(h.duel.spotlight, "press $time")
            h.duel.closeSpotlight()
        }
        // Held down, it only repeats: the box that was closed over it stays closed.
        again = true
        slash()
        assertNull(h.duel.spotlight, "held")
    }
}

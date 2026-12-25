package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.layout.WindowPlace.Screen
import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Where a window may open again (B107); the Rust app's rule, `neue-app/src/place.rs`, edge for edge. */
class WindowPlaceTest {
    private val main = Screen(0f, 0f, 1920f, 1080f)
    private val left = Screen(-1280f, 0f, 1280f, 720f)

    private fun opens(x: Float, y: Float, vararg screens: Screen) = WindowPlace.reachable(WindowBounds(x, y, 1100f, 700f), screens.toList())

    @Test
    fun aWindowLeftOnAScreenThatIsGoneIsNotOpenedThere() {
        assertTrue(opens(-1200f, 40f, main, left))
        assertFalse(opens(-1200f, 40f, main))
        assertFalse(opens(-32_000f, -32_000f, main), "where Windows puts one that is minimised")
        assertFalse(opens(Float.NaN, 40f, main))
        assertTrue(opens(-1200f, 40f), "a system that names no screen is taken at its word")
        assertFalse(opens(Float.NaN, 40f), "but never at a place that is none")
    }

    @Test
    fun oneHangingOffAnEdgeOpensThereWhileItsBarCanBeTakenHoldOf() {
        assertTrue(opens(1824f, 40f, main))
        assertFalse(opens(1825f, 40f, main))
        assertTrue(opens(-1004f, 40f, main))
        assertFalse(opens(-1005f, 40f, main))
        assertTrue(opens(100f, -12f, main))
        assertFalse(opens(100f, -13f, main))
        assertTrue(opens(100f, 1068f, main))
        assertFalse(opens(100f, 1069f, main))
        assertTrue(opens(-2284f, 40f, left))
        assertFalse(opens(-2285f, 40f, left))
    }
}

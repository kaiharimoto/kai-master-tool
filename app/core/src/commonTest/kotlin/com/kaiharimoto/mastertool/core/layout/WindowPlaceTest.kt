package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.layout.WindowPlace.Screen
import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import kotlin.test.Test
import kotlin.test.assertEquals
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

    /** B569: on a small laptop the first window hung off its screen, the Setup's Next with it. */
    @Test
    fun theFirstWindowIsNoLargerThanItsScreen() {
        fun on(width: Float, height: Float) = Screen(0f, 0f, width, height)
        val usual = WindowPlace.Opening(1440f, 900f, maximised = false)
        assertEquals(usual, WindowPlace.opening(main))
        assertEquals(usual, WindowPlace.opening(on(1440f, 980f)))
        assertEquals(usual, WindowPlace.opening(null), "a system that names no screen")
        val over = WindowPlace.Opening(1024f, 680f, maximised = true)
        assertEquals(over, WindowPlace.opening(on(1440f, 979f)))
        assertEquals(over, WindowPlace.opening(on(1439f, 1200f)))
        assertEquals(over, WindowPlace.opening(on(1366f, 768f)))
        // A full-HD laptop whose letters are made twice as large, as some are sold.
        assertEquals(WindowPlace.Opening(960f, 460f, maximised = true), WindowPlace.opening(on(960f, 540f)))
        assertEquals(1024f to 680f, WindowPlace.least(main))
        assertEquals(1024f to 640f, WindowPlace.least(on(1280f, 720f)))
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

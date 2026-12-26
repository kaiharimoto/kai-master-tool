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
    fun oneLargerThanTheScreenThatIsLeftIsMadeToFitIt() {
        val laptop = Screen(0f, 0f, 1366f, 768f)
        val large = WindowBounds(-2400f, 40f, 2400f, 1300f)
        assertEquals(1366f to 688f, WindowPlace.again(large, listOf(laptop), laptop))
        assertEquals(2400f to 1300f, WindowPlace.again(large, listOf(laptop, Screen(-2560f, 0f, 2560f, 1440f)), laptop), "its screen is there")
        assertEquals(2400f to 1300f, WindowPlace.again(large, emptyList(), null), "a system that names none")
        assertEquals(1100f to 640f, WindowPlace.again(WindowBounds(-2400f, 40f, 1100f, 640f), listOf(laptop), laptop))
    }

    /** An app before B569 left it so, and it hung off its screen at every start. */
    @Test
    fun oneLeftLargerThanItsScreenOpensOverAllOfIt() {
        val laptop = Screen(0f, 0f, 1366f, 768f)
        val over = WindowBounds(171f, 4f, 1024f, 680f, maximised = true)
        for ((x, y) in listOf(0f to 0f, -37f to -12f, 26f to 26f, 600f to 300f)) {
            assertEquals(over, WindowPlace.whole(WindowBounds(x, y, 1440f, 900f), listOf(laptop)), "$x, $y")
        }
        assertEquals(over, WindowPlace.whole(WindowBounds(26f, 26f, 1440f, 900f, maximised = true), listOf(laptop)), "and what it is made smaller to")
        assertEquals(over.copy(x = -1152f, y = 0f, height = 640f), WindowPlace.whole(WindowBounds(-1200f, 0f, 1440f, 900f), listOf(left)), "on the screen it is on")
        // As they were left: one that fits, wherever it stands; one half of the screen, its frame past the edge; one over two screens;
        // and where the system names none.
        val both = listOf(main, Screen(1920f, 0f, 1920f, 1080f))
        for ((kept, screens) in listOf(
            WindowBounds(700f, 300f, 1100f, 600f) to listOf(laptop),
            WindowBounds(-8f, 0f, 976f, 1088f) to listOf(main),
            WindowBounds(100f, 40f, 3000f, 900f) to both,
            WindowBounds(1000f, 600f, 800f, 1000f, maximised = false) to emptyList(),
            WindowBounds(-2400f, 40f, 1440f, 900f) to listOf(laptop),
        )) assertEquals(kept, WindowPlace.whole(kept, screens))
    }

    @Test
    fun theLeastIsWhatTheSmallestScreenHasRoomFor() {
        assertEquals(1024f to 640f, WindowPlace.least(listOf(main, Screen(1920f, 0f, 1280f, 720f))))
        assertEquals(1024f to 680f, WindowPlace.least(emptyList<Screen>()))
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

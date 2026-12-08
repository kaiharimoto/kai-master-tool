package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.prefs.Renderer
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.awt.ComposeWindow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.awt.GraphicsEnvironment
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import javax.swing.SwingUtilities
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A minimised window draws nothing, whatever asks, and comes back whole (`docs/PERFORMANCE.md` §2.2c): a real window, its
 * words streaming and a crew's status changing while it is down, as Ai's do overnight. Nothing is drawn while it is down;
 * the first frame after it comes back holds every word and the latest status; a grab (the operator's screenshot) lifts the
 * stop for its frames. A real window needs a display: CI runs this under Xvfb with `NEUE_WINDOW_TESTS=1`, and it says when
 * it was skipped.
 */
class MinimisedStopTest {
    private fun until(ms: Long, what: () -> Boolean): Boolean {
        val end = System.currentTimeMillis() + ms
        while (System.currentTimeMillis() < end) {
            if (what()) return true
            Thread.sleep(10)
        }
        return what()
    }

    @Test
    fun aMinimisedWindowDrawsNothingAndComesBackWhole() {
        if (System.getenv("NEUE_WINDOW_TESTS") != "1" || GraphicsEnvironment.isHeadless()) {
            println("MINIMISED STOP: skipped (no display; NEUE_WINDOW_TESTS=1 under Xvfb runs it)")
            return
        }
        // Skiko's software path, set as Settings › Renderer › Software sets it. Under Xvfb its OpenGL path is Mesa's, and the
        // JVM's exit then deadlocked now and again after the test had passed (2026-12-08, the slice's build 48014938598 an hour,
        // reproduced here): exiting, the VM thread runs libGLX's finaliser, which waits for the X display's lock in
        // XESetCloseDisplay, while AWT's X thread holds that lock inside XGetWindowProperty, its error handler calling into
        // Java and parked at the exit's safepoint for ever. Drawn in software, no GLX is loaded. The software redrawer asks
        // isShowing() before every frame as the OpenGL one does (docs/PERFORMANCE.md §2.2c), so the stop is proved the same.
        Renderer.properties(Renderer.SOFTWARE, Platform.os).forEach { (k, v) -> System.setProperty(k, v) }
        val words = mutableStateOf("")
        val status = mutableStateOf("crew: 0 of 5 done")
        val draws = AtomicInteger()
        val drawn = AtomicReference("")
        val window = AtomicReference<ComposeWindow>()
        SwingUtilities.invokeAndWait {
            val w = ComposeWindow()
            w.setSize(480, 320)
            w.setContent {
                Canvas(Modifier.fillMaxSize()) {
                    draws.incrementAndGet()
                    drawn.set(words.value + " | " + status.value)
                }
            }
            w.isVisible = true
            window.set(w)
        }
        try {
            assertTrue(until(10_000) { draws.get() > 0 }, "the window never drew")
            SwingUtilities.invokeAndWait { WindowFrames.attach(window.get()) }
            val framesAtStart = WindowFrames.lastMinute()

            SwingUtilities.invokeAndWait { MinimisedStop.minimised(window.get(), true) }
            Thread.sleep(300) // a frame already on its way
            val down = draws.get()
            val framesDown = WindowFrames.lastMinute()
            // Words stream in and the crew's status moves, as overnight.
            repeat(40) { i ->
                SwingUtilities.invokeAndWait {
                    words.value += "w$i "
                    status.value = "crew: ${i / 8} of 5 done"
                }
                Thread.sleep(15)
            }
            Thread.sleep(500)
            val drewDown = draws.get() - down
            val countedDown = WindowFrames.lastMinute() - framesDown
            val expected = words.value + " | " + status.value

            SwingUtilities.invokeAndWait { MinimisedStop.minimised(window.get(), false) }
            assertTrue(until(5_000) { draws.get() > down + drewDown }, "the window did not draw when it came back")
            val first = drawn.get()
            // The minute line's counter counts here at all: the frames since it came back.
            Thread.sleep(200)
            val countedBack = WindowFrames.lastMinute() - framesDown - countedDown

            // A grab while it is down: frames come for the grab, and stop again after it.
            SwingUtilities.invokeAndWait { MinimisedStop.minimised(window.get(), true) }
            Thread.sleep(300)
            val beforeGrab = draws.get()
            val grabbed = runBlocking {
                withContext(Dispatchers.Main) {
                    MinimisedStop.drawing {
                        words.value += "grab "
                        val end = System.currentTimeMillis() + 5_000
                        while (draws.get() == beforeGrab && System.currentTimeMillis() < end) kotlinx.coroutines.delay(10)
                        draws.get() > beforeGrab
                    }
                }
            }
            Thread.sleep(300)
            val afterGrab = draws.get()
            SwingUtilities.invokeAndWait { words.value += "after " }
            Thread.sleep(500)
            val drewAfterGrab = draws.get() - afterGrab

            println(
                "MINIMISED STOP: $drewDown draws and $countedDown frames counted while minimised over 40 changes, drawn by ${WindowFrames.api()} " +
                    "(${framesAtStart} counted before, $countedBack after it came back); the first frame back drew \"${first.takeLast(40)}\"; a grab drew: $grabbed; " +
                    "$drewAfterGrab draws after it",
            )
            assertEquals(0, drewDown, "the window drew while minimised")
            assertEquals(0, countedDown, "the minute line counted frames while minimised")
            assertTrue(countedBack > 0, "the minute line's counter counted no frame after the window came back")
            assertEquals(expected, first, "the first frame after it came back was not the latest")
            assertTrue(grabbed, "a grab while minimised drew no frame")
            assertEquals(0, drewAfterGrab, "the window drew while minimised after a grab")
        } finally {
            SwingUtilities.invokeAndWait {
                MinimisedStop.minimised(window.get(), false)
                window.get()?.dispose()
            }
        }
    }
}

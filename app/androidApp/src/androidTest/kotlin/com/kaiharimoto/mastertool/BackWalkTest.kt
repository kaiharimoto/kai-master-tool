package com.kaiharimoto.mastertool

import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.kaiharimoto.neue.Page
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * One press of Back closes one thing (B1182): the keyboard, then the dialog under it, then the page. Android 16 hands Back over by
 * asking, and in the Rust app the end of a press that put the keyboard away closed what was under it too. This app was never seen to
 * do so, and is held here to go on that way. So this is run on Android 16 as well (`android-smoke.yml`, *android16*); it holds on every version. Photographed: `back-*.png`.
 *
 * It waits by the clock and polls, as [NeueSmokeTest] does: a field's caret blinks, and the app never falls idle.
 */
@RunWith(AndroidJUnit4::class)
class BackWalkTest {
    private val app get() = ApplicationProvider.getApplicationContext<MasterToolApplication>()
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()

    /** What a shell command says, read to its end: so it is done when this returns. */
    private fun shell(command: String): String =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).bufferedReader().use { it.readText().trim() }

    @Before
    fun afresh() {
        // An emulator with a keyboard of its own shows no soft one unless it is told to.
        shell("settings put secure show_ime_with_hard_keyboard 1")
        coldStart(app)
    }

    @After
    fun letGo() {
        finishAll()
        val until = SystemClock.uptimeMillis() + 10_000
        while (SystemClock.uptimeMillis() < until && alive() > 0) Thread.sleep(200)
        Thread.sleep(1000)
    }

    private fun <T> on(read: (MainActivity) -> T): T = onNeue(app, read, ms = 60_000)

    private fun until(seconds: Int, cond: () -> Boolean): Boolean {
        val end = SystemClock.uptimeMillis() + seconds * 1000L
        while (SystemClock.uptimeMillis() < end) {
            if (cond()) return true
            Thread.sleep(200)
        }
        return cond()
    }

    private fun shoot(name: String) {
        val shot = instrumentation.uiAutomation.takeScreenshot() ?: return
        File(app.getExternalFilesDir(null), "back-$name.png").outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun keyboardUp(): Boolean = on { a ->
        val decor = a.window.decorView
        decor.rootWindowInsets?.let { WindowInsetsCompat.toWindowInsetsCompat(it, decor).isVisible(WindowInsetsCompat.Type.ime()) } == true
    }

    private fun stands() = on { a -> a.neue!!.let { "dialog ${it.overlays.dialogOpen}, page ${it.neue.page}" } } + ", keyboard ${keyboardUp()}"

    /**
     * One press, and long enough after it for a second thing to close, if it closes two. A box of the emulator's own takes it, and
     * one can open between the look for it and the press ("Pixel Launcher isn't responding", 29 December): where one stands after
     * the press and nothing of Neue has changed, the press was the box's, and is made again.
     */
    private fun back() {
        repeat(5) {
            if (answerSystemDialogs()) Thread.sleep(2500)
            val before = stands()
            shell("input keyevent KEYCODE_BACK")
            Thread.sleep(2500)
            if (!answerSystemDialogs()) return
            Thread.sleep(2500)
            if (stands() != before) return
        }
    }

    @Test(timeout = 600_000)
    fun oneBackClosesOneThing() {
        skipStart(app)
        launchByClock(app)
        assertTrue("Neue was never ready", until(60) { on { it.neue!!.neue.ready } })
        // The deck opened first is read, and with it the set of groups the dialog names.
        Thread.sleep(4000)
        answerSystemDialogs()
        on { it.neue!!.neue.go(Page.SETTINGS) }
        Thread.sleep(1500)
        on { a -> a.neue!!.let { it.neue.renamingSet = it.builder.groupSets.current.id } }
        assertTrue("no dialog opened", until(10) { on { it.neue!!.overlays.dialogOpen } })
        assertTrue("no soft keyboard came", until(30) { keyboardUp() })
        // Up, done moving, and no box of the emulator's own over it: its launcher that does not answer (28 December).
        Thread.sleep(2000)
        repeat(3) {
            if (answerSystemDialogs()) {
                assertTrue("the soft keyboard did not come back", until(30) { keyboardUp() })
                Thread.sleep(2000)
            }
        }
        shoot("1-keyboard")

        back()
        shoot("2-dialog")
        assertEquals("the first Back closes the keyboard alone", "dialog true, page SETTINGS, keyboard false", stands())
        back()
        shoot("3-page")
        assertEquals("the second Back closes the dialog alone", "dialog false, page SETTINGS, keyboard false", stands())
        back()
        shoot("4-builder")
        assertEquals("the third Back closes the page, and the app stays", "dialog false, page BUILDER, keyboard false", stands())
        assertFalse("the activity recorded a crash", File(app.filesDir, MasterToolApplication.CRASH_FILE).exists())
    }
}

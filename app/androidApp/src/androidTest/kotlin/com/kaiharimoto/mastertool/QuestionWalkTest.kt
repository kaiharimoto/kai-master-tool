package com.kaiharimoto.mastertool

import android.graphics.Bitmap
import android.graphics.Rect
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.layout.ScreenOrientation
import com.kaiharimoto.neue.Page
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * B1060: a Shortcut's question that is typed in, over the soft keyboard, on a phone with the system's largest letters. The
 * field and the way back lay under the keyboard, and no test on a desk has one. It is held lying down and then upright, on the
 * made-up cards the effects are tested with, and photographed: `question-*.png`.
 *
 * It waits by the clock and polls, as [NeueSmokeTest] does: a field's caret blinks, and the app never falls idle.
 */
@RunWith(AndroidJUnit4::class)
class QuestionWalkTest {
    private val app get() = ApplicationProvider.getApplicationContext<MasterToolApplication>()
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private var letters: Float? = null

    /** What a shell command says, read to its end: so it is done when this returns. */
    private fun shell(command: String): String =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command)).bufferedReader().use { it.readText().trim() }

    /**
     * Android's letters at [scale] of their size, and still so two seconds later. It writes its whole configuration down a moment
     * behind each change of it, and so may put the size before back over the one just asked for: on 29 December 2026 a tablet's stayed
     * at twice their size for every walk after this one.
     */
    private fun lettersAt(scale: Float) {
        val so = { app.resources.configuration.fontScale == scale && shell("settings get system font_scale").toFloatOrNull() == scale }
        repeat(10) {
            shell("settings put system font_scale $scale")
            if (until(5, so)) {
                Thread.sleep(2000)
                if (so()) return
            }
        }
        throw AssertionError("Android's letters do not come to $scale: ${app.resources.configuration.fontScale}, ${shell("settings get system font_scale")}")
    }

    @Before
    fun largestLetters() {
        // Asked first: a tablet's letters are never touched.
        assumeTrue("a tablet has room for both", isPhone(app))
        letters = shell("settings get system font_scale").toFloatOrNull() ?: 1f
        lettersAt(2f)
        shell("settings put global hide_error_dialogs 1")
        coldStart(app)
    }

    @After
    fun lettersAsTheyWere() {
        val were = letters ?: return
        finishAll()
        val until = SystemClock.uptimeMillis() + 10_000
        while (SystemClock.uptimeMillis() < until && alive() > 0) Thread.sleep(200)
        lettersAt(were)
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
        Thread.sleep(1200)
        val shot = instrumentation.uiAutomation.takeScreenshot() ?: return
        File(app.getExternalFilesDir(null), "question-$name.png").outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun tap(at: Rect) {
        val t = SystemClock.uptimeMillis()
        val finger = MotionEvent.PointerProperties().apply { id = 0; toolType = MotionEvent.TOOL_TYPE_FINGER }
        val place = MotionEvent.PointerCoords().apply { x = at.exactCenterX(); y = at.exactCenterY(); pressure = 1f; size = 1f }
        for ((action, late) in listOf(MotionEvent.ACTION_DOWN to 0L, MotionEvent.ACTION_UP to 60L)) {
            val e = MotionEvent.obtain(t, t + late, action, 1, arrayOf(finger), arrayOf(place), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
            instrumentation.uiAutomation.injectInputEvent(e, true)
            e.recycle()
        }
        Thread.sleep(400)
    }

    /** Everything of the app's window a screen reader is told of that is in sight, as it is now: its words and its box. */
    private fun nodes(): List<Pair<AccessibilityNodeInfo, Rect>> {
        if (Build.VERSION.SDK_INT >= 34) instrumentation.uiAutomation.clearCache()
        val queue = ArrayDeque(listOfNotNull(instrumentation.uiAutomation.rootInActiveWindow))
        val out = ArrayList<Pair<AccessibilityNodeInfo, Rect>>()
        while (queue.isNotEmpty()) {
            val node = queue.removeFirst()
            if (node.isVisibleToUser) out += node to Rect().also(node::getBoundsInScreen)
            for (i in 0 until node.childCount) node.getChild(i)?.let(queue::add)
        }
        return out
    }

    private fun words(n: AccessibilityNodeInfo) = (n.contentDescription ?: n.text)?.toString().orEmpty()

    /** The field a card's name is typed in: the lowest in sight, since the page's own line stands over the table. */
    private fun field(): Rect? = nodes().filter { (n, _) -> n.isEditable }.maxByOrNull { (_, at) -> at.top }?.second

    /**
     * The question's way back, whose words go on to say what it takes back: all of it a finger can press, which stands round
     * its words as a node of its own and is taller than they are.
     */
    private fun back(): Rect? {
        val all = nodes()
        val said = all.firstOrNull { (n, _) -> words(n).let { it == "Cancel" || it.startsWith("Back") } }?.second ?: return null
        return all.filter { (n, at) -> n.isClickable && at.contains(said) }.map { it.second }.minByOrNull { it.width() * it.height() }
    }

    /** Where the soft keyboard begins, in pixels of the screen; null while it is down or on its way. */
    private fun keyboardTop(): Int? = on { a ->
        val decor = a.window.decorView
        decor.rootWindowInsets?.let { WindowInsetsCompat.toWindowInsetsCompat(it, decor) }?.let { insets ->
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
            if (insets.isVisible(WindowInsetsCompat.Type.ime()) && ime > 0) decor.height - ime else null
        }
    }

    private fun lying(): Boolean = on { a -> a.window.decorView.let { it.width > it.height } }

    /** The keyboard up, by a tap on the field where opening the question did not bring it: where it begins, once it stands still. */
    private fun keyboard(held: String): Int {
        if (!until(3) { keyboardTop() != null }) field()?.let(::tap)
        assertTrue("$held: no soft keyboard came: ${shell("dumpsys input_method").lineSequence().filter { "mInputShown" in it || "mShowRequested" in it }.joinToString()}", until(20) { keyboardTop() != null })
        var top = keyboardTop()
        until(10) { Thread.sleep(600); keyboardTop().let { now -> (now == top).also { top = now } } }
        return checkNotNull(top) { "$held: the keyboard went away again" }
    }

    /** The field and the way back are whole over the keyboard, whatever size the letters are. */
    private fun inSight(held: String, top: Int) {
        val dp = app.resources.displayMetrics.density
        var said = ""
        val seen = until(10) {
            val name = field()
            val way = back()
            said = "$held, keyboard from $top px: field $name, back $way"
            name != null && way != null && name.height() >= 20 * dp && way.height() >= 40 * dp && name.bottom <= top && way.bottom <= top
        }
        shoot("$held-keyboard")
        assertTrue("$said; in sight: ${nodes().map { (n, at) -> "${words(n).take(40)} $at" }.filterNot { it.startsWith(" ") }}", seen)
    }

    @Test(timeout = 600_000)
    fun aNameIsDeclaredOverTheKeyboard() {
        skipStart(app)
        runBlocking {
            val prefs = app.preferencesRepository.loadNeue()
            app.preferencesRepository.saveNeue(prefs.copy(orientation = ScreenOrientation.LANDSCAPE.key))
        }
        launchByClock(app)
        try {
            assertTrue("the phone never lay down", until(60) { on { it.neue!!.neue.phone } && lying() })
            on { it.neue!!.neue.go(Page.DUEL) }
            // The duel left in play is read as the page opens; the made-up one is put in its place after it.
            Thread.sleep(4000)
            on { a ->
                val duels = a.neue!!.duel
                duels.catalog = FxSamples.catalog
                duels.writtenEffects = { FxSamples.written() }
                duels.game = FxSamples.game(solo = true)
                duels.bottom = 0
                assertTrue("the made-up card's effect is not used: ${duels.problem}", duels.useShortcut(FxSamples.U.OATH))
                assertTrue("no zone for it", duels.shortcutPart.key(DeskAction.SHORTCUT_S3))
                assertTrue("it asks no name", duels.shortcutPart.question?.decision is Decision.Declare)
            }
            assertEquals("Android's letters are not the largest", 2f, on { it.resources.configuration.fontScale }, 0.01f)
            answerSystemDialogs()
            // The question is read first: nothing takes the keys, and no keyboard stands over it.
            Thread.sleep(3000)
            shoot("lying")
            assertEquals("the keyboard came unasked, over the question", null, keyboardTop())
            inSight("lying", keyboard("lying"))

            instrumentation.sendStringSync("Gate")
            assertTrue("what is typed does not reach the field: ${on { it.neue!!.duel.shortcutPart.typed }}", until(10) { on { it.neue!!.duel.shortcutPart.typed } == "Gate" })
            inSight("lying-typed", keyboard("lying-typed"))

            // Turned upright with the question still asked.
            on { it.neue!!.neue.update { p -> p.copy(orientation = ScreenOrientation.PORTRAIT.key) } }
            assertTrue("the phone never stood up", until(30) { !lying() })
            Thread.sleep(2000)
            assertTrue("turning the phone put the question away", on { it.neue!!.duel.shortcutPart.question?.decision is Decision.Declare })
            inSight("upright", keyboard("upright"))
            assertFalse("the activity recorded a crash", File(app.filesDir, MasterToolApplication.CRASH_FILE).exists())
        } finally {
            runCatching { on { it.neue!!.duel.game = null } }
            runBlocking {
                val prefs = app.preferencesRepository.loadNeue()
                app.preferencesRepository.saveNeue(prefs.copy(orientation = null))
            }
        }
    }
}

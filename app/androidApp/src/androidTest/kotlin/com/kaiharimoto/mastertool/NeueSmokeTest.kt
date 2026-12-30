package com.kaiharimoto.mastertool

import android.graphics.Bitmap
import android.media.MediaExtractor
import android.media.MediaFormat
import android.os.Build
import android.os.SystemClock
import android.util.Log
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Para
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.record.CameraFrames
import com.kaiharimoto.mastertool.core.present.record.SyntheticCamera
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.present.record.TakeRate
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.present.record.Recording
import com.kaiharimoto.neue.present.record.record
import com.kaiharimoto.neue.present.record.stopRecording
import com.kaiharimoto.neue.run
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.neue.remote.DeskCertificate
import com.kaiharimoto.neue.remote.PhoneRemote
import com.kaiharimoto.neue.remote.RemoteServer
import com.kaiharimoto.neue.remote.remoteKeys
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import kotlin.math.abs

/**
 * The APK is Neue now (v1.3.0), and the one thing it must not get wrong is a
 * tablet's decks: they are in `kai_master_tool.db`, written by the tablet app,
 * and Neue must open onto them. So this writes a deck the way the tablet app
 * did — through the same repository, into the same database — launches the
 * activity, and waits for Neue's builder to have opened it (`StartingDeck`: the
 * one saved last). It photographs the screen on the way out, for the run's
 * artifacts, and fails on a crash the activity recorded.
 */
@RunWith(AndroidJUnit4::class)
class NeueSmokeTest {
    @get:org.junit.Rule
    val name = org.junit.rules.TestName()

    /**
     * After each walk, once its activity is finished and the heap collected, the app's memory as Android counts it — the live
     * Activities and ViewRootImpls among it — kept beside the pictures (`meminfo.txt`, 2026-12, the reviewing session: the
     * heap stood at 166 of 177 MB by the sixth walk). More than one MainActivity after a walk is a leak worth chasing; one is
     * the app's own working set. Never fails a walk.
     */
    /**
     * Every walk is a launch (2026-12, one set of holders a process): the walks share one process, so the holders an earlier
     * walk left — its open deck among them — let go first. Only the second-screen walk, whose point is a screen made again
     * over the same holders, keeps what is there.
     */
    @org.junit.Before
    fun launchCold() {
        if (name.methodName == "aSecondScreenIsTheSameAppAndTakesItsDeckFile") return
        coldStart(ApplicationProvider.getApplicationContext<MasterToolApplication>())
    }

    @org.junit.After
    fun memory() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        var activities: Int? = null
        runCatching {
            // Every MainActivity of the walk finished, and none left short of destroyed (slice 4's tablet run, 2026-12: the
            // second-screen walk's first activity was destroyed and unreachable, but not yet collected, when it was counted).
            finishAll()
            val until = SystemClock.uptimeMillis() + 10_000
            while (SystemClock.uptimeMillis() < until && alive() > 0) Thread.sleep(200)
            fun read(): String = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand("dumpsys meminfo ${app.packageName}")
                .let { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).bufferedReader().use { r -> r.readText() } }
            // Collected, then counted — a few times while a destroyed one is still waiting for the collector, never more
            // forgiving than ≤ 1 at the end: a kept activity stays reachable whatever the collector does.
            var said = ""
            for (attempt in 0 until 4) {
                Runtime.getRuntime().gc()
                Thread.sleep(1_500)
                Runtime.getRuntime().gc()
                said = read()
                activities = Regex("""Activities:\s+(\d+)""").find(said)?.groupValues?.get(1)?.toIntOrNull()
                if ((activities ?: 0) <= 1) break
            }
            val objects = said.lineSequence().dropWhile { "Objects" !in it }.take(12).joinToString("\n")
            val total = said.lineSequence().firstOrNull { it.trimStart().startsWith("TOTAL") }.orEmpty()
            File(app.getExternalFilesDir(null), "meminfo.txt").appendText("== ${name.methodName}\n$total\n$objects\n\n")
            Log.i("NeueSmoke", "memory after ${name.methodName}: $total; activities $activities")
        }
        // The leak's test (2026-12): after a walk's activity is finished and the heap collected, at most one MainActivity is
        // alive — the next walk's, starting. More is a finished activity kept, and the heap goes with the report to say by what.
        val n = activities ?: return
        if (n > 1) runCatching { android.os.Debug.dumpHprofData(File(app.getExternalFilesDir(null), "leak-${name.methodName}.hprof").path) }
        assertTrue("$n activities alive after ${name.methodName}: a finished one is kept (see leak-*.hprof)", n <= 1)
    }

    // A hang is a failure with a trace, not a job that runs out its hour.
    @Test(timeout = 600_000)
    fun neueOpensOntoTheTabletsDeck() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        val deck = Deck(
            main = List(40) { CardId(listOf(14558127, 23434538, 27204311, 81497285)[it % 4]) },
            extra = emptyList(),
            side = emptyList(),
        )
        runBlocking { app.deckRepository.save("smoke-deck", "Smoke deck", deck, null) }

        launchByClock(app).let { _ ->
          try {
            var opened: String? = null
            repeat(120) {
                if (opened == "Smoke deck") return@repeat
                Thread.sleep(250)
                opened = readActivity { activity -> activity.neue?.builder?.deckName }
            }
            // Long enough for the card pool to arrive and draw, for the picture.
            Thread.sleep(6000)
            val shot: Bitmap? = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
            assertNotNull("no screenshot", shot)
            val out = File(app.getExternalFilesDir(null), "neue-smoke.png")
            out.outputStream().use { shot!!.compress(Bitmap.CompressFormat.PNG, 100, it) }

            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
            assertEquals("Neue did not open the deck the tablet app saved", "Smoke deck", opened)
          } finally {
            readActivity { it.finish() }
          }
        }
    }

    /**
     * Ai's work outlives its screen (2026-12, the review): an answer still running when the activity ends — swiped from
     * Recents, Back on Android 11 — must still stop the foreground service and its wake lock when it ends. What starts and
     * stops the service is the Application's, never the activity's, which `Platform.detach` lets go.
     */
    @Test(timeout = 600_000)
    fun aisWorkOutlivesItsScreen() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        // Ai's first work asks whether it may notify, once ever: that question would stand over the screen this test is to
        // end, which is then not the one in front and is never found (`readActivity`).
        val asks = app.getSharedPreferences("neue.android", android.content.Context.MODE_PRIVATE)
        val asked = asks.getBoolean("askedNotifications", false)
        asks.edit().putBoolean("askedNotifications", true).commit()
        launchByClock(app)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        try {
            onNeue(app, { true }, ms = 60_000)
            instrumentation.runOnMainSync { com.kaiharimoto.neue.platform.Platform.keepAwake("walk", true, "The walk", "Ai at work") }
            assertTrue("Ai's foreground service did not start", AiWorkService.isOn)
            // Ended and begun again at once, over and over (B537): the app lives, and the service with it.
            repeat(20) { i ->
                instrumentation.runOnMainSync {
                    com.kaiharimoto.neue.platform.Platform.keepAwake("walk", false, "The walk", "Ai at work")
                    com.kaiharimoto.neue.platform.Platform.keepAwake("walk", true, "The walk", "Ai at work $i")
                }
                Thread.sleep(50)
            }
            Thread.sleep(2_000)
            assertTrue("Ai's work begun again at once has no service", AiWorkService.isOn)
            readActivity { it.finish() }
            var gone = false
            repeat(120) {
                if (gone) return@repeat
                Thread.sleep(250)
                instrumentation.runOnMainSync { gone = app.current == null }
            }
            assertTrue("the activity never ended", gone)
            instrumentation.runOnMainSync { com.kaiharimoto.neue.platform.Platform.keepAwake("walk", false, "The walk", "Ai at work") }
            assertFalse("Ai's work ended after its screen and the service ran on", AiWorkService.isOn)
        } finally {
            asks.edit().putBoolean("askedNotifications", asked).commit()
            instrumentation.runOnMainSync { com.kaiharimoto.neue.platform.Platform.keepAwake("walk", false, "", "") }
            readActivity { it.finish() }
        }
    }

    /**
     * The crash screen stands on its own (2026-12, the reviewer): with a crash report waiting, the activity shows it and
     * never asks for Neue's holders — what crashed may be in making them, and the report must still be read.
     */
    @Test(timeout = 600_000)
    fun theCrashScreenStandsWithoutTheApp() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        val crash = File(app.filesDir, MasterToolApplication.CRASH_FILE)
        crash.writeText("java.lang.IllegalStateException: the smoke walk's own crash, to be shown\n\tat nowhere")
        val before = app.asked
        launchByClock(app)
        try {
            var up = false
            repeat(120) { if (up) return@repeat; Thread.sleep(250); up = readActivity { true } == true }
            assertTrue("no activity came up with a crash report waiting", up)
            // Long enough for a composition that would make the holders to have made them.
            Thread.sleep(4000)
            val shot: Bitmap? = InstrumentationRegistry.getInstrumentation().uiAutomation.takeScreenshot()
            shot?.let { b -> File(app.getExternalFilesDir(null), "crash-screen.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) } }
            assertEquals("the crash screen's activity has Neue in it", null, readActivity { it.neue })
            assertEquals("the crash screen asked for Neue's holders", before, app.asked)
        } finally {
            crash.delete()
            readActivity { it.finish() }
        }
    }

    /** The app is offered for a deck's file however another app names it, and for nothing that is plainly something else (B547). */
    @Test
    fun aDecksFileIsOfferedTheAppAndAPictureIsNot() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        fun offered(address: String, kind: String): Boolean = app.packageManager.queryIntentActivities(
            android.content.Intent(android.content.Intent.ACTION_VIEW).setDataAndType(android.net.Uri.parse(address), kind)
                .addCategory(android.content.Intent.CATEGORY_DEFAULT),
            0,
        ).any { it.activityInfo.packageName == app.packageName }
        for ((address, kind) in listOf(
            "content://made.up/document/12" to "application/octet-stream",
            "content://made.up/document/12" to "text/plain",
            "content://made.up/document/primary%3ADownload%2FMade%20up.ydk" to "chemical/x-made-up",
            "content://made.up/files/v1.2/deck.ydkx" to "chemical/x-made-up",
            "content://made.up/files/web.ydkw" to "chemical/x-made-up",
        )) assertTrue("$address as $kind", offered(address, kind))
        for (kind in listOf("image/png", "video/mp4", "application/pdf", "application/zip")) {
            assertFalse(kind, offered("content://made.up/document/12", kind))
            assertFalse(kind, offered("content://made.up/files/holiday.bin", kind))
        }
    }

    /**
     * A second screen is the same app (2026-12, the activity leak): Neue's state is made once a process and handed to every
     * activity after, so a new MainActivity gets the very same holders — and so the same Ai, whose one collector was made
     * with them — and still takes a deck file from the intent that started it, as the first one does.
     */
    @Test(timeout = 600_000)
    fun aSecondScreenIsTheSameAppAndTakesItsDeckFile() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        launchByClock(app)
        try {
            // Never the activity itself: only what tells it apart, so the test keeps nothing of it alive.
            val first = onNeue(app, { a -> Triple(System.identityHashCode(a), a.neue!!, a.neue!!.ai) }, ms = 60_000)
            readActivity { it.finish() }
            repeat(120) { if (readActivity { true } == null) return@repeat; Thread.sleep(250) }

            val dir = File(app.cacheDir, "shared").apply { mkdirs() }
            val file = File(dir, "Second screen.ydk")
            file.writeText("#created by the smoke walk\n#main\n" + List(40) { listOf(14558127, 23434538, 27204311, 81497285)[it % 4] }.joinToString("\n") + "\n#extra\n!side\n")
            val uri = androidx.core.content.FileProvider.getUriForFile(app, "${app.packageName}.fileprovider", file)
            app.startActivity(
                android.content.Intent(app, MainActivity::class.java)
                    .setAction(android.content.Intent.ACTION_VIEW)
                    .setData(uri)
                    .addFlags(
                        android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP or
                            android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION,
                    ),
            )
            var opened: String? = null
            repeat(160) {
                if (opened == "Second screen") return@repeat
                Thread.sleep(250)
                opened = readActivity { a -> if (System.identityHashCode(a) != first.first) a.neue?.builder?.deckName else null }
            }
            val second = onNeue(app, { a -> Triple(System.identityHashCode(a), a.neue!!, a.neue!!.ai) }, ms = 30_000)
            assertTrue("the second screen is the first activity again", second.first != first.first)
            assertSame("a second activity made Neue's state afresh", first.second, second.second)
            assertSame("a second activity made a second Ai, and a second collector with it", first.third, second.third)
            assertEquals("the second activity did not open the deck file it was started with", "Second screen", opened)
            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
        } finally {
            readActivity { it.finish() }
        }
    }

    /**
     * The touch swarm's first release (v1.3.1), walked by a finger on the emulator:
     * the deck has the tablet's width, Groups no longer takes it, Back closes what
     * is open and brings a page home before it leaves the app, and a tap on the
     * paper along the top brings the bar out in immersive. Each step is
     * photographed, numbered, for the run's artifacts.
     */
    @Test(timeout = 600_000)
    fun aFingerFindsRoomAndWaysOut() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        // The tablet's walk taps where a tablet's controls are; a phone has its own walk.
        org.junit.Assume.assumeFalse("a phone: see aPhoneHeldUpright", isPhone(app))
        val deck = Deck(
            main = List(40) { CardId(listOf(14558127, 23434538, 27204311, 81497285)[it % 4]) },
            extra = emptyList(),
            side = emptyList(),
        )
        runBlocking { app.deckRepository.save("touch-deck", "Touch deck", deck, null) }
        // The walk's cards in the pool before the app opens: on a slow emulator the pool's
        // download can outlast the walk, and a card missing from the pool is a placeholder
        // that no gesture reaches. The app's own sync replaces these when it lands.
        seedPool(app, listOf(14558127, 23434538, 27204311, 81497285))
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        // Android's own "Viewing full screen" note appears the first time any app goes
        // immersive and takes the first Back for itself; it is the system's, not Neue's.
        instrumentation.uiAutomation.executeShellCommand("settings put secure immersive_mode_confirmations confirmed").close()
        // A slow emulator's own apps stall ("Pixel Launcher isn't responding"), and the
        // system's dialog for it takes the next Back; it is the emulator's, not Neue's.
        instrumentation.uiAutomation.executeShellCommand("settings put global hide_error_dialogs 1").close()

        // The walk waits by the clock, never for the app to fall idle: a focused field's caret
        // blinks forever, and on a slow emulator waitForIdleSync then never returns.
        // Not `use`: closing a scenario waits for the app to fall idle, which it never does on
        // the CI emulator, and a failure inside the walk became a ten-minute timeout. The
        // walk finishes the activity itself, in `finally`, so its own failure is the one reported.
        launchByClock(app).let { _ ->
          try {
            fun <T> on(read: (MainActivity) -> T): T = onNeue(app, read)
            // A slow emulator's frames run to 250 ms and more: what the app should come to,
            // given four seconds to come to it, rather than read once after a fixed sleep.
            fun until(cond: () -> Boolean): Boolean {
                repeat(40) {
                    if (cond()) return true
                    Thread.sleep(100)
                }
                return cond()
            }
            fun shoot(name: String) {
                Thread.sleep(1200)
                val shot = instrumentation.uiAutomation.takeScreenshot() ?: return
                File(app.getExternalFilesDir(null), name).outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            fun back() {
                // Every Back here has something to close: wait for the app to have seen it open
                // (its Back handler follows what is open a frame later), up to three seconds.
                // Neue's own chain must have something to close, and the activity's handler must
                // have followed it — another enabled callback is not Neue's.
                repeat(30) {
                    if (on { it.neue!!.canGoBack() && it.onBackPressedDispatcher.hasEnabledCallbacks() }) return@repeat
                    Thread.sleep(100)
                }
                // Any system dialog that came up anyway is put away first.
                instrumentation.uiAutomation.executeShellCommand("am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS").close()
                answerSystemDialogs()
                Thread.sleep(300)
                instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
                Thread.sleep(400)
            }
            fun tap(xDp: Float, yDp: Float) {
                answerSystemDialogs()
                val density = app.resources.displayMetrics.density
                val x = xDp * density
                val y = yDp * density
                val t = SystemClock.uptimeMillis()
                // A finger's, said so: the short MotionEvent.obtain leaves the tool type
                // unknown, and the app tells a finger from a mouse by it.
                val finger = MotionEvent.PointerProperties().apply { id = 0; toolType = MotionEvent.TOOL_TYPE_FINGER }
                listOf(MotionEvent.ACTION_DOWN to t, MotionEvent.ACTION_UP to t + 60).forEach { (action, at) ->
                    val coords = MotionEvent.PointerCoords().apply { this.x = x; this.y = y; pressure = 1f; size = 1f }
                    val e = MotionEvent.obtain(t, at, action, 1, arrayOf(finger), arrayOf(coords), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
                    instrumentation.uiAutomation.injectInputEvent(e, true)
                    e.recycle()
                }
                Thread.sleep(400)
            }

            // Several fingers at once, each a finger's: down one by one, up in reverse, [holdMs] apart.
            // [startAt]: when the gesture began, for a gesture timed against another one — a
            // double-tap's second tap is stamped from the first's clock, so a busy emulator that
            // is slow to take the injection cannot stretch the gap past the double-tap window.
            fun fingers(points: List<Pair<Float, Float>>, holdMs: Long = 60, settle: Boolean = true, startAt: Long? = null) {
                // Not between a double-tap's two taps: the first tap's clock is already running.
                if (startAt == null) answerSystemDialogs()
                val density = app.resources.displayMetrics.density
                val t = startAt ?: SystemClock.uptimeMillis()
                val props = points.indices.map { i -> MotionEvent.PointerProperties().apply { id = i; toolType = MotionEvent.TOOL_TYPE_FINGER } }
                val coords = points.map { (x, y) -> MotionEvent.PointerCoords().apply { this.x = x * density; this.y = y * density; pressure = 1f; size = 1f } }
                fun send(action: Int, at: Long, count: Int) {
                    val e = MotionEvent.obtain(t, at, action, count, props.take(count).toTypedArray(), coords.take(count).toTypedArray(), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
                    instrumentation.uiAutomation.injectInputEvent(e, true)
                    e.recycle()
                }
                val n = points.size
                send(MotionEvent.ACTION_DOWN, t, 1)
                for (i in 1 until n) send(MotionEvent.ACTION_POINTER_DOWN or (i shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), t + i * 10L, i + 1)
                for (i in n - 1 downTo 1) send(MotionEvent.ACTION_POINTER_UP or (i shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), t + holdMs + (n - i) * 10L, i + 1)
                send(MotionEvent.ACTION_UP, t + holdMs + n * 10L, 1)
                if (settle) {
                    Thread.sleep(400)
                }
            }

            repeat(120) {
                if (on { it.neue?.builder?.deckName } == "Touch deck") return@repeat
                Thread.sleep(250)
            }
            // A state left between walks names itself here, never as a wrong count later.
            assertEquals("the touch walk never opened its deck", "Touch deck", on { it.neue?.builder?.deckName })
            Thread.sleep(4000)
            shoot("01-builder.png")

            // Groups on: the panel takes the inspector's place, and the deck stays.
            on { it.neue!!.builder.useLens(Lens.ROLES) }
            shoot("02-groups.png")
            on { it.neue!!.builder.useLens(Lens.DECK) }

            // Back closes the help, and the app is still here. (Not the palette: it
            // raises the soft keyboard, which takes the first Back for itself.)
            on { it.neue!!.neue.helpOpen = true }
            back()
            val helpClosed = until { !on { it.neue!!.neue.helpOpen } }
            if (!helpClosed) shoot("help-stuck.png")
            assertTrue(
                "Back left the help open: " + on { a ->
                    val h = a.neue!!
                    "canGoBack=${h.canGoBack()} callbacks=${a.onBackPressedDispatcher.hasEnabledCallbacks()} " +
                        "update=${h.updates.dialogOpen} overlays=${h.overlays.isOpen} menu=${h.neue.menu != null} " +
                        "palette=${h.neue.paletteOpen} viewing=${h.neue.viewing != null} keyboard=${h.neue.hardwareKeyboard}"
                },
                helpClosed,
            )
            assertFalse("Back closed the app with the help open", on { it.isFinishing })

            // From another page, Back comes home to the builder before it leaves.
            on { it.neue!!.neue.go(Page.DECKS) }
            shoot("03-decks.png")
            back()
            assertTrue("Back did not bring the Decks page home", until { on { it.neue!!.neue.page } == Page.BUILDER })
            assertFalse("Back left the app from the Decks page", on { it.isFinishing })

            // Immersive: a tap on the paper strip along the top brings the bar out.
            on { it.neue!!.neue.immersive = true }
            // The system bars go on the system's time, and on a slow emulator in more than a
            // second: Neue drops its inset padding at once, so until they are gone the strip is
            // under the status bar, and a tap there is the system's, not Neue's.
            fun barsGone() = on { a ->
                a.window.decorView.rootWindowInsets?.let {
                    androidx.core.view.WindowInsetsCompat.toWindowInsetsCompat(it, a.window.decorView)
                        .isVisible(androidx.core.view.WindowInsetsCompat.Type.statusBars())
                } == false
            }
            // Not `repeat`: its `return@repeat` only skips a turn, and ten seconds idle is deep zen,
            // where a tap is the cards' and the bar never comes.
            var waited = 0
            while (!barsGone() && waited < 50) {
                Thread.sleep(100)
                waited++
            }
            Thread.sleep(500)
            tap(640f, 12f)
            val barOut = until { on { it.neue!!.neue.revealed.top } }
            if (!barOut) shoot("04-immersive-stuck.png")
            val bars = if (barOut) true else barsGone()
            assertTrue(
                "a tap on the top strip did not bring the bar out: " + on { a ->
                    val h = a.neue!!
                    "immersive=${h.neue.immersive} barsGone=$bars zen=${h.neue.zen} revealed=${h.neue.revealed} " +
                        "held=${h.drag.held != null} menu=${h.neue.menu != null} page=${h.neue.page} update=${h.updates.dialogOpen}"
                },
                barOut,
            )
            shoot("04-immersive-bar.png")
            back()
            assertTrue("Back did not leave immersive", until { !on { it.neue!!.neue.immersive } })

            // v1.3.2: the pool's search takes a finger's tap and raises the keyboard, over the
            // pool and never over the deck; a tap on the deck lets it go again.
            fun keyboardUp() = on { a ->
                a.window.decorView.rootWindowInsets?.let {
                    androidx.core.view.WindowInsetsCompat.toWindowInsetsCompat(it, a.window.decorView)
                        .isVisible(androidx.core.view.WindowInsetsCompat.Type.ime())
                } == true
            }
            Thread.sleep(800)
            tap(200f, 102f)
            Thread.sleep(1200)
            shoot("05-keyboard.png")
            assertTrue("the search field did not take the tap", until { on { it.neue!!.textFocus.any } })
            // The emulator's keyboard takes seconds to come up (6.1 s on 6fc3907's tablet), and a hide asked for while it is
            // still coming is cancelled by the system: the keyboard then finishes its show over a field that has let go
            // (ImeTracker: onCancelled at PHASE_CLIENT_APPLY_ANIMATION, then show(ime(), fromIme=true)). A person types
            // before tapping away, so the walk waits for the keyboard to be up first, ten seconds at most.
            var keyboardWait = 0
            while (!keyboardUp() && keyboardWait < 10_000) {
                Thread.sleep(100)
                keyboardWait += 100
            }
            // High on the deck: the keyboard covers the lower half, and a tap there is the keyboard's.
            tap(760f, 180f)
            Thread.sleep(800)
            assertTrue("a tap on the deck kept the keyboard", until { !on { it.neue!!.textFocus.any } })
            // The field lets go at once; the keyboard goes on the system's time, and the deck re-fits to the taller window
            // once it has gone. A double-tap begun before then had its first tap on one card and its second, queued behind a
            // 1.6 s frame as the keyboard went, on another (0a09952's tablet: SELECT @7, then SELECT @37 1,785 ms later; the
            // keyboard's onHidden between them in the logcat). So the walk waits for the keyboard, then for the re-fit.
            assertTrue("the keyboard stayed up after the field let go", until { !keyboardUp() })
            Thread.sleep(1500)

            // v1.3.3: a double-tap that drifts onto the neighbour is still the first card's, and
            // removes a copy; two fingers tapped together undo it, and three redo it.
            fun mainCount() = on { it.neue!!.builder.deck.main.size }
            // The count the app should reach, given three seconds to reach it.
            fun countBecomes(expected: Int): Int {
                repeat(30) {
                    if (mainCount() == expected) return expected
                    Thread.sleep(100)
                }
                return mainCount()
            }
            val before = mainCount()
            answerSystemDialogs()
            val tapped = SystemClock.uptimeMillis()
            fingers(listOf(760f to 420f), settle = false, startAt = tapped)
            // The second tap waits for its own time as well as carrying it: sent at once, it can
            // reach the card before the card is listening for its next press, and be lost.
            (tapped + 180 - SystemClock.uptimeMillis()).takeIf { it > 0 }?.let(Thread::sleep)
            fingers(listOf(772f to 424f), startAt = tapped + 180)
            val removed = countBecomes(before - 1)
            // What the deck heard, as the phone's says it (two reds in a row on the tablet, 2026-12-08, the screens pixel-identical
            // to the green run's): the gestures, the gap's presses (gapTaps), whether a field still held the keys, and whether the
            // viewer opened instead. Kept in the run's files whether it passed or not, so a green run says what it heard too.
            val heard = on { "focus=${it.neue!!.textFocus.any} viewing=${it.neue!!.neue.viewing != null} " + it.neue!!.neue.viewTrace.joinToString(" | ") } +
                " keyboard=${keyboardUp()}"
            File(app.getExternalFilesDir(null), "double-tap-trace.txt").writeText("before=$before after=$removed\n$heard\n")
            assertEquals("a drifting double-tap did not remove a copy: $heard", before - 1, removed)
            // Clear of the double-tap's window, so the next fingers start a gesture of their own.
            Thread.sleep(500)
            fingers(listOf(700f to 400f, 820f to 400f))
            assertEquals("a two-finger tap did not undo", before, countBecomes(before))
            fingers(listOf(660f to 400f, 760f to 400f, 860f to 400f))
            assertEquals("a three-finger tap did not redo", before - 1, countBecomes(before - 1))
            fingers(listOf(700f to 400f, 820f to 400f))
            assertEquals(before, countBecomes(before))
            shoot("06-undone.png")

            // v1.3.4: the pool's filters at a finger's size, and Settings with whole-row switches.
            on { it.neue!!.neue.update { p -> p.copy(filtersOpen = true) } }
            shoot("07-filters.png")
            on { it.neue!!.neue.update { p -> p.copy(filtersOpen = false) } }
            on { it.neue!!.neue.go(Page.SETTINGS) }
            shoot("08-settings.png")
            on { it.neue!!.neue.go(Page.BUILDER) }

            // The deck picture (Phase I, I.2): the desk's drawing, recorded out of sight in the window, comes back a PNG.
            val shots = on { it.neue!!.shots }
            val model = on { a -> shots.snapshot(a.neue!!.builder, a.neue!!.neue) }
            val (png, _) = runBlocking { kotlinx.coroutines.withTimeout(120_000) { shots.picture(model, artMs = 3_000) } }
            assertTrue("the deck picture is a PNG (${png.size} bytes)", png.size > 1_000 && png[1] == 'P'.code.toByte() && png[2] == 'N'.code.toByte())
            File(app.getExternalFilesDir(null), "08b-deck-picture.png").writeBytes(png)

            // Deep zen keeps the screen on, and waking lets the system's timeout back.
            on { it.neue!!.neue.immersive = true }
            Thread.sleep(800)
            on { it.neue!!.run(com.kaiharimoto.mastertool.core.input.DeskAction.ZEN) }
            var kept = false
            repeat(40) {
                if (kept) return@repeat
                Thread.sleep(250)
                kept = on { (it.window.attributes.flags and android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) != 0 }
            }
            assertTrue("deep zen did not keep the screen on", kept)
            shoot("09-zen.png")

            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
          } finally {
            readActivity { it.finish() }
          }
        }
    }

    /**
     * Every page opens, and draws (Phase I, I.7; F6: "the emulator walk checks every page, Ai World's JavaScript
     * included"): each of the app's pages in turn, on the tablet and the phone, photographed as `p-NN-<page>.png` and
     * held to having drawn something more than paper; then a script runs in Ai World on the device's own Rhino. A page
     * that crashes the app ends the walk with the crash it left.
     */
    @Test(timeout = 600_000)
    fun everyPageOpensAndAiWorldRunsItsJavaScript() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        val deck = Deck(
            main = List(40) { CardId(listOf(14558127, 23434538, 27204311, 81497285)[it % 4]) },
            extra = emptyList(),
            side = emptyList(),
        )
        runBlocking { app.deckRepository.save("pages-deck", "Pages deck", deck, null) }
        seedPool(app, listOf(14558127, 23434538, 27204311, 81497285))
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.executeShellCommand("settings put global hide_error_dialogs 1").close()
        launchByClock(app).let { _ ->
          try {
            fun <T> on(read: (MainActivity) -> T): T = onNeue(app, read)
            var opened: String? = null
            repeat(120) {
                if (opened == "Pages deck") return@repeat
                Thread.sleep(250)
                opened = readActivity { it.neue?.builder?.deckName }
            }
            assertEquals("the pages walk never opened its deck", "Pages deck", opened)
            for ((i, page) in Page.entries.withIndex()) {
                on { it.neue!!.neue.go(page) }
                var there = false
                repeat(40) {
                    if (there) return@repeat
                    Thread.sleep(100)
                    there = on { it.neue!!.neue.page == page }
                }
                assertTrue("${page.name} did not open", there)
                Thread.sleep(1500)
                val shot = instrumentation.uiAutomation.takeScreenshot()
                assertNotNull("no screenshot of ${page.name}", shot)
                val name = "p-%02d-%s.png".format(i + 1, page.name.lowercase())
                File(app.getExternalFilesDir(null), name).outputStream().use { shot!!.compress(Bitmap.CompressFormat.PNG, 100, it) }
                assertTrue("${page.name} drew nothing but paper", inked(shot!!) > 0.002)
                assertFalse("the activity recorded a crash on ${page.name}", File(app.filesDir, "last-crash.txt").exists())
            }
            on { it.neue!!.neue.go(Page.WORLD) }
            val world = on { it.neue!!.world }
            val outcome = runBlocking {
                kotlinx.coroutines.withTimeout(120_000) {
                    kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Main) {
                        world.create("Smoke", null)
                        world.run(null, "var answer = 6 * 7;\nprint('cards ' + answer);\nanswer;", "js")
                    }
                }
            }.getOrThrow()
            assertTrue("the script failed on the device: ${outcome.record.err}", outcome.record.ok)
            assertEquals("42", outcome.value)
            assertTrue(outcome.record.out, "cards 42" in outcome.record.out)
            Thread.sleep(1500)
            instrumentation.uiAutomation.takeScreenshot()?.let { shot ->
                File(app.getExternalFilesDir(null), "p-world-ran.png").outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
          } finally {
            readActivity { it.finish() }
          }
        }
    }

    /**
     * A take recorded and rendered on the device (Phase I, I.9): the synthetic camera and a silent microphone stand in for
     * the emulator's (the system property `neue.camera`, the desk's `-Dneue.camera=synthetic`); a two-slide presentation is
     * recorded for about two seconds through the app's own takes (`Presentations.takes`), rendered small by the window's
     * drawing and the device's own H.264, and the MP4 read back by `MediaExtractor` — a video track and the sound's, its
     * length, and a frame each 1/30 s. The video is kept beside the walk's pictures as `take-smoke.mp4`.
     */
    @Test(timeout = 600_000)
    fun aTakeIsRecordedAndRenderedOnTheDevice() {
        aTake()
    }

    /**
     * The synthetic camera's work alone for [ms], pictures a second: each made ([SyntheticCamera.frame]), put in a bitmap
     * and encoded as a take's camera encodes it (JPEG at 82), at the camera's thirty a second at most. Said beside the take's
     * verdict, never judged (TakeRate).
     */
    private fun cameraAlone(ms: Long): Double {
        val w = SyntheticCamera.WIDTH
        val h = SyntheticCamera.HEIGHT
        val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val sink = java.io.ByteArrayOutputStream(128 * 1024)
        val started = System.nanoTime()
        var n = 0
        while (System.nanoTime() - started < ms * 1_000_000L) {
            val wait = started + n * 1_000_000_000L / CameraFrames.FPS - System.nanoTime()
            if (wait > 0) Thread.sleep(wait / 1_000_000, (wait % 1_000_000).toInt())
            bitmap.setPixels(SyntheticCamera.frame(n), 0, w, 0, 0, w, h)
            sink.reset()
            bitmap.compress(Bitmap.CompressFormat.JPEG, 82, sink)
            n++
        }
        bitmap.recycle()
        return TakeRate.rate(n, (System.nanoTime() - started) / 1_000_000L)
    }

    private fun aTake() {
        System.setProperty("neue.camera", "synthetic")
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.executeShellCommand("settings put global hide_error_dialogs 1").close()
        fun text(id: String, words: String) =
            Element(id, Element.TEXT, 0.05f, 0.1f, 0.9f, 0.3f, anchor = Element.ANCHOR_STAGE, paras = listOf(Para.of(words)))
        val p = Presentation(
            "p-smoke-take", "Smoke take",
            webcam = WebcamZone(enabled = true, preset = WebcamZone.BOTTOM_RIGHT, shape = WebcamZone.SHAPE_RECT),
            slides = listOf(
                Slide("s1", title = "The first", elements = listOf(text("t1", "The first"))),
                Slide("s2", title = "The second", elements = listOf(text("t2", "The second"))),
            ),
        )
        launchByClock(app).let { _ ->
          try {
            fun <T> on(read: (MainActivity) -> T): T = onNeue(app, read)
            fun until(seconds: Int, cond: () -> Boolean): Boolean {
                repeat(seconds * 10) {
                    if (cond()) return true
                    Thread.sleep(100)
                }
                return cond()
            }
            fun shoot(name: String) {
                val shot = instrumentation.uiAutomation.takeScreenshot() ?: return
                File(app.getExternalFilesDir(null), name).outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            // Straight in: no count-in, the synthetic camera, 30 frames a second.
            on { a ->
                a.neue!!.neue.update { it.copy(record = it.record.copy(countdown = 0, camera = SYNTHETIC, microphone = null, muted = false, fps = 30, chosen = true)) }
            }
            on { it.neue!!.neue.go(Page.PRESENT) }
            /** A take of about two seconds of [talk], where it lies, and what its camera kept of it. */
            fun recorded(talk: Presentation): Triple<Take, File, TakeRate.Verdict> {
                on { a ->
                    val h = a.neue!!
                    h.present.create(talk)
                    h.present.takes.load(talk.id)
                }
                // The camera open first, so the take has it from its first moment.
                on { it.neue!!.present.takes.wantCamera("smoke", SYNTHETIC) }
                assertTrue("the synthetic camera gave no picture", until(15) { on { it.neue!!.present.takes.camera?.picture?.value != null } })
                // The synthetic camera's own work timed alone just before the take: said beside the verdict, never judged (TakeRate:
                // on the same emulator it read 7.8 one run and 28.0 the next while the take kept the same).
                val baseline = cameraAlone(2_000)
                // Only this walk's take counts, whatever an earlier run left on the device.
                val began = System.currentTimeMillis()
                on { a -> a.neue!!.present.takes.record(a.neue!!) }
                assertTrue("the take did not begin", until(15) { on { it.neue!!.present.takes.recording?.phase == Recording.Phase.RECORDING } })
                Thread.sleep(1_100)
                on { it.neue!!.present.next() }
                Thread.sleep(1_200)
                shoot("take-recording.png")
                on { a -> a.neue!!.present.takes.stopRecording(a.neue!!, thenShow = false) }
                var kept: Take? = null
                assertTrue("the take was not kept", until(15) { kept = on { it.neue!!.present.takes.takes.firstOrNull { t -> t.presentationId == talk.id && t.finished && t.startedAt >= began } }; kept != null })
                on { a ->
                    a.neue!!.present.stop()
                    a.neue!!.present.takes.releaseCamera("smoke")
                }
                val take = kept!!
                assertTrue("the take is ${take.durationMs} ms", take.durationMs >= 1_800)
                assertEquals("the camera's file", Take.CAMERA_FRAMES, take.camera)
                assertEquals("the sound's file", Take.AUDIO, take.audio)
                val dir = on { it.neue!!.present.takes.folderOf(take) }
                val stamps = CameraFrames.Reader(File(dir, Take.CAMERA_FRAMES)).use { r -> r.entries.map { it.atMs } }
                // The emulator's CPU is not a phone's: each picture is a JPEG made on the camera's own thread, and CI's emulator
                // keeps 2 to 15 a second where a phone keeps 30, by how busy its own services are. What the walk holds is what an
                // emulator can tell (TakeRate): a camera that runs, at least one picture a second and never a second between two,
                // each at its own moment on the take's clock, none past its end. How much of the CPU the app's own work during a
                // take takes from the camera is a question for kai's PC and the Windows soak, never this emulator.
                val verdict = TakeRate.judge(stamps, take.durationMs, baseline)
                Log.i("NeueSmoke", verdict.words)
                assertTrue("the camera's moments do not rise: ${stamps.take(12)}", stamps.zipWithNext().all { (a, b) -> b > a })
                assertTrue("a picture past the take's end: ${stamps.last()} of ${take.durationMs} ms", stamps.last() <= take.durationMs + 100)
                return Triple(take, dir, verdict)
            }
            // A wait by the wall's clock, on an emulator that shares its computer: one kept 1204 ms between two pictures where 1000
            // are allowed, with nothing changed (52421374524). The bounds stay, and the take is made again, five times at most: an app
            // that holds the camera up does it in every one. A talk of its own each time, as one begins at the slide last shown.
            val tries = mutableListOf<String>()
            var last = recorded(p)
            while (!last.third.ok && tries.size < 4) {
                tries += last.third.words
                last = recorded(p.copy(id = "${p.id}-${tries.size}"))
            }
            val (take, dir, verdict) = last
            assertTrue("five takes of five: ${(tries + verdict.words).joinToString("; ")}", verdict.ok)

            // Rendered small, through the app's own takes and the window's drawing.
            on { a -> a.neue!!.present.takes.render(a.neue!!, take, width = 640, height = 360) }
            assertTrue("the render did not begin", until(20) { on { it.neue!!.present.takes.rendering != null } })
            until(240) { on { it.neue!!.present.takes.rendering == null } }
            shoot("take-rendered.png")
            val note = on { it.neue!!.neue.note?.message }
            val rendered = on { it.neue!!.present.takes.takes.firstOrNull { t -> t.id == take.id } }?.rendered
            assertNotNull("the take was not rendered: $note", rendered)
            val video = File(dir, rendered!!)
            video.copyTo(File(app.getExternalFilesDir(null), "take-smoke.mp4"), overwrite = true)

            val extractor = MediaExtractor()
            try {
                extractor.setDataSource(video.path)
                var videoTrack = -1
                var audioTrack = -1
                var durationUs = 0L
                for (i in 0 until extractor.trackCount) {
                    val format = extractor.getTrackFormat(i)
                    val mime = format.getString(MediaFormat.KEY_MIME).orEmpty()
                    if (mime.startsWith("video/")) {
                        videoTrack = i
                        if (format.containsKey(MediaFormat.KEY_DURATION)) durationUs = format.getLong(MediaFormat.KEY_DURATION)
                    }
                    if (mime.startsWith("audio/")) audioTrack = i
                }
                assertTrue("the video has no picture track", videoTrack >= 0)
                assertTrue("the take had sound and the video has none", audioTrack >= 0)
                extractor.selectTrack(videoTrack)
                var frames = 0
                var lastUs = 0L
                while (extractor.sampleTime >= 0) {
                    frames++
                    lastUs = maxOf(lastUs, extractor.sampleTime)
                    extractor.advance()
                }
                val lengthUs = maxOf(durationUs, lastUs)
                assertTrue("the video is ${lengthUs / 1000} ms long", lengthUs >= 1_500_000)
                val expected = ((take.durationMs * 30 + 999) / 1000).toInt()
                assertTrue("the video has $frames frames, the take $expected", abs(frames - expected) <= 3)
            } finally {
                extractor.release()
            }
            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
          } finally {
            System.clearProperty("neue.camera")
            readActivity { it.finish() }
          }
        }
    }

    /**
     * The phone (v1.3.5), walked by a finger: Neue stands upright with the tabs along
     * the bottom and the pool docked under the deck; a double-tap on the deck removes a
     * copy and two fingers undo it; a tap opens the card large and Back closes it; the
     * overflow opens; the update dialog's Download is on the screen (it was off it, and a
     * phone could not update); the screen turns when told to. Photographed at each step.
     */
    @Test(timeout = 600_000)
    fun aPhoneHeldUpright() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        org.junit.Assume.assumeTrue("a tablet: see aFingerFindsRoomAndWaysOut", isPhone(app))
        // Ten duplicate copies, sixty different faces. The four-card gallery of the old
        // fixture never scrolled and therefore never exercised paused grid precomposition.
        val ids = List(60) { CardId(90_001_000 + it) }
        val deck = Deck(
            main = ids.take(30) + ids.take(10),
            extra = ids.subList(30, 45),
            side = ids.takeLast(15),
        )
        runBlocking { app.deckRepository.save("phone-deck", "Phone deck", deck, null) }
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        instrumentation.uiAutomation.executeShellCommand("settings put global hide_error_dialogs 1").close()
        val releasePool = seedPhonePool(app, deck)
        try {
            launchByClock(app)
            fun <T> on(read: (MainActivity) -> T): T = onNeue(app, read)
            fun until(tries: Int = 40, cond: () -> Boolean): Boolean {
                repeat(tries) {
                    if (cond()) return true
                    Thread.sleep(100)
                }
                return cond()
            }
            fun shoot(name: String) {
                Thread.sleep(1200)
                val shot = instrumentation.uiAutomation.takeScreenshot() ?: return
                File(app.getExternalFilesDir(null), "phone-$name").outputStream().use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            fun back() {
                repeat(30) {
                    if (on { it.neue!!.canGoBack() && it.onBackPressedDispatcher.hasEnabledCallbacks() }) return@repeat
                    Thread.sleep(100)
                }
                instrumentation.uiAutomation.executeShellCommand("am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS").close()
                answerSystemDialogs()
                Thread.sleep(300)
                instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
                Thread.sleep(400)
            }
            // Where Neue's window starts and ends, in dp: under the status bar, over the navigation bar.
            fun insets(): Pair<Float, Float> = on { a ->
                val d = a.resources.displayMetrics.density
                val i = androidx.core.view.ViewCompat.getRootWindowInsets(a.window.decorView)
                    ?.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars())
                ((i?.top ?: 0) / d) to ((i?.bottom ?: 0) / d)
            }
            // The whole window, bars and all: Neue draws edge to edge and pads itself.
            fun screenDp(): Pair<Float, Float> = on { a ->
                val d = a.resources.displayMetrics.density
                (a.window.decorView.width / d) to (a.window.decorView.height / d)
            }
            // [startAt]: when the gesture began, for a gesture timed against another one — a
            // double-tap's second tap is stamped from the first's clock, so a busy emulator that
            // is slow to take the injection cannot stretch the gap past the double-tap window.
            fun fingers(points: List<Pair<Float, Float>>, holdMs: Long = 60, settle: Boolean = true, startAt: Long? = null) {
                // Not between a double-tap's two taps: the first tap's clock is already running.
                if (startAt == null) answerSystemDialogs()
                val density = app.resources.displayMetrics.density
                val t = startAt ?: SystemClock.uptimeMillis()
                val props = points.indices.map { i -> MotionEvent.PointerProperties().apply { id = i; toolType = MotionEvent.TOOL_TYPE_FINGER } }
                val coords = points.map { (x, y) -> MotionEvent.PointerCoords().apply { this.x = x * density; this.y = y * density; pressure = 1f; size = 1f } }
                fun send(action: Int, at: Long, count: Int) {
                    val e = MotionEvent.obtain(t, at, action, count, props.take(count).toTypedArray(), coords.take(count).toTypedArray(), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
                    instrumentation.uiAutomation.injectInputEvent(e, true)
                    e.recycle()
                }
                val n = points.size
                send(MotionEvent.ACTION_DOWN, t, 1)
                for (i in 1 until n) send(MotionEvent.ACTION_POINTER_DOWN or (i shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), t + i * 10L, i + 1)
                for (i in n - 1 downTo 1) send(MotionEvent.ACTION_POINTER_UP or (i shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), t + holdMs + (n - i) * 10L, i + 1)
                send(MotionEvent.ACTION_UP, t + holdMs + n * 10L, 1)
                if (settle) Thread.sleep(400)
            }
            fun tap(x: Float, y: Float) = fingers(listOf(x to y))
            fun mainCount() = on { it.neue!!.builder.deck.main.size }
            fun countBecomes(expected: Int): Int {
                until(30) { mainCount() == expected }
                return mainCount()
            }

            repeat(120) {
                if (on { it.neue?.builder?.deckName } == "Phone deck") return@repeat
                Thread.sleep(250)
            }
            assertEquals("the phone walk never opened its deck", "Phone deck", on { it.neue?.builder?.deckName })
            // Upright, and drawn as a phone.
            assertEquals(
                "a phone did not stand upright",
                android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT,
                on { it.requestedOrientation },
            )
            assertTrue("Neue did not see a phone", until { on { it.neue!!.neue.phone && it.neue!!.neue.posture.isTall } })
            Thread.sleep(4000)
            shoot("01-builder.png")

            // The phone has adjustable columns. Exercise the same real hit boxes as a finger.
            val (top, bottom) = insets()
            val (w, h) = screenDp()
            fun cardCenter(index: Int): Pair<Float, Float> = on { a ->
                val d = a.resources.displayMetrics.density
                val rect = checkNotNull(a.neue!!.drag.boxOf(DeckSection.MAIN, index))
                rect.center.x / d to rect.center.y / d
            }
            // On first opening, even the last Side card must be above the pool dock.
            // boxOf is the unclipped rectangle used for hit testing, in window pixels.
            val density = app.resources.displayMetrics.density
            val screen = android.graphics.Rect(0, 0, (w * density).toInt(), (h * density).toInt())
            // The window as it is now: UiAutomation keeps a node it has read until an event says it changed, and on a
            // slow emulator a button's old label outlived the page it was on (IMPROVEMENTS 87).
            fun afresh() {
                if (Build.VERSION.SDK_INT >= 34) instrumentation.uiAutomation.clearCache()
            }
            fun find(label: String): android.graphics.Rect? {
                afresh()
                val root = instrumentation.uiAutomation.rootInActiveWindow ?: return null
                val queue = ArrayDeque(listOf(root))
                while (queue.isNotEmpty()) {
                    val node = queue.removeFirst()
                    val text = (node.text ?: node.contentDescription)?.toString().orEmpty()
                    if (text.equals(label, ignoreCase = true)) return android.graphics.Rect().also(node::getBoundsInScreen)
                    for (i in 0 until node.childCount) node.getChild(i)?.let(queue::add)
                }
                return null
            }
            // Every label in the window, as find reads them.
            fun labels(): List<String> {
                afresh()
                val root = instrumentation.uiAutomation.rootInActiveWindow ?: return listOf("(no window)")
                val queue = ArrayDeque(listOf(root))
                val held = mutableListOf<String>()
                while (queue.isNotEmpty()) {
                    val node = queue.removeFirst()
                    (node.text ?: node.contentDescription)?.toString()?.takeIf { it.isNotBlank() }?.let { held += it.take(80) }
                    for (i in 0 until node.childCount) node.getChild(i)?.let(queue::add)
                }
                return held
            }
            answerSystemDialogs()
            var split: android.graphics.Rect? = null
            assertTrue("The phone builder dock never appeared", until { split = find("Split"); split != null })
            val dockTop = split!!.top
            for (section in DeckSection.entries) {
                val boxes = on { a -> deck[section].indices.map { a.neue!!.drag.boxOf(section, it) } }
                for ((i, rect) in boxes.withIndex()) {
                    val box = checkNotNull(rect) { "Missing $section card $i" }
                    assertTrue(
                        "$section card $i at $box outside the visible deck above $dockTop",
                        box.width > 0f && box.height > 0f && box.left >= -1 && box.right <= screen.width() + 1 &&
                            box.top >= top * density - 1 && box.bottom <= dockTop + 1,
                    )
                }
            }
            val (deckX, deckY) = cardCenter(1)
            val before = mainCount()
            answerSystemDialogs()
            val tapped = SystemClock.uptimeMillis()
            fingers(listOf(deckX to deckY), settle = false, startAt = tapped)
            (tapped + 180 - SystemClock.uptimeMillis()).takeIf { it > 0 }?.let(Thread::sleep)
            fingers(listOf(deckX to deckY), startAt = tapped + 180)
            assertEquals(
                "a double-tap on a phone's deck did not remove a copy: " + on { it.neue!!.neue.viewTrace.joinToString(" | ") },
                before - 1,
                countBecomes(before - 1),
            )
            Thread.sleep(500)
            assertTrue(
                "the double-tap opened the viewer before the undo: " + on { it.neue!!.neue.viewTrace.joinToString(" | ") },
                on { it.neue!!.neue.viewing == null },
            )
            Thread.sleep(500)
            fingers(listOf(cardCenter(0), cardCenter(2)))
            assertEquals("a two-finger tap did not undo", before, countBecomes(before))
            assertTrue(
                "the double-tap opened the viewer: " + on { it.neue!!.neue.viewTrace.joinToString(" | ") },
                on { it.neue!!.neue.viewing == null },
            )

            // One tap opens the card large; Back closes it.
            Thread.sleep(500)
            tap(deckX, deckY)
            assertTrue("a tap on a phone did not open the card", until { on { it.neue!!.neue.viewing != null } })
            shoot("02-viewer.png")
            // v1.3.6: full screen from the viewer, the screen kept on for it, and Back back to the viewer.
            on { it.neue!!.neue.showcase = it.neue!!.neue.viewing!!.card }
            assertTrue(
                "the showcase did not keep the screen on",
                until { on { (it.window.attributes.flags and android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) != 0 } },
            )
            shoot("02b-showcase.png")
            back()
            assertTrue("Back did not close the showcase", until { on { it.neue!!.neue.showcase == null } })
            assertTrue("Back from the showcase closed the viewer too", on { it.neue!!.neue.viewing != null })
            back()
            assertTrue("Back did not close the viewer", until { on { it.neue!!.neue.viewing == null } })
            assertFalse("Back left the app from the viewer", on { it.isFinishing })

            // The overflow, top right.
            tap(w - 24f, top + 24f)
            assertTrue("the overflow did not open", until { on { it.neue!!.neue.menu != null } })
            shoot("03-menu.png")
            back()
            assertTrue("Back did not close the overflow", until { on { it.neue!!.neue.menu == null } })

            // The update dialog: its Download must be on the screen, and Later must close it.
            on { it.neue!!.updates.offer(it.neue!!.updates.sample()) }
            Thread.sleep(1500)
            shoot("04-update.png")
            var download: android.graphics.Rect? = null
            until(50) { download = find("Download"); download != null }
            assertNotNull("the update dialog has no Download a finger can find", download)
            assertTrue("the update's Download is off the screen: $download in $screen", screen.contains(download!!))
            var later: android.graphics.Rect? = null
            until(20) { later = find("Later"); later != null }
            assertNotNull("the update dialog has no Later", later)
            tap(later!!.exactCenterX() / density, later!!.exactCenterY() / density)
            assertTrue("Later did not close the update dialog", until { !on { it.neue!!.updates.dialogOpen } })

            // The tabs along the bottom, seven of equal width: Decks is the second (Builder, Decks, Siding, Format, Prep,
            // Shootout, Settings — Builder first since 1.0.89, Shootout since 1.1.2).
            tap(w * 1.5f / 7f, h - bottom - 28f)
            assertTrue("the Decks tab did not open Decks", until { on { it.neue!!.neue.page } == Page.DECKS })
            shoot("05-decks.png")
            on { it.neue!!.neue.go(Page.SETTINGS) }
            shoot("06-settings.png")
            on { it.neue!!.neue.go(Page.SIDING) }
            shoot("07-siding.png")
            on { it.neue!!.neue.go(Page.BUILDER) }

            // Take multiple frames of the live Android background. A light or blank flash changes the
            // average in the exposed margin far more than ordinary movement in the halftone.
            val beforeLook = on { it.neue!!.neue.prefs.look }
            on { it.neue!!.neue.update(persist = false) { p -> p.copy(look = "material") } }
            assertTrue("Material ground never started", until(80) { com.kaiharimoto.neue.theme.MaterialGroundState.lastPath == "cpu" })
            // Selecting a renderer precedes its first finished tile. In the empty left margin
            // alongside the first two rows, flat fallback paper has only one colour.
            fun backgroundSample(): Pair<Double, Int> {
                val image = checkNotNull(instrumentation.uiAutomation.takeScreenshot())
                val start = image.height / 4
                val strip = Bitmap.createBitmap(image, (density * 2).toInt(), start, (density * 6).toInt(), image.height / 8)
                val sample = checkNotNull(strip.copy(Bitmap.Config.ARGB_8888, false))
                val pixels = IntArray(sample.width * sample.height)
                sample.getPixels(pixels, 0, sample.width, 0, 0, sample.width, sample.height)
                sample.recycle()
                strip.recycle()
                image.recycle()
                return pixels.map { android.graphics.Color.green(it) }.average() to pixels.distinct().size
            }
            val textured = until(35) { backgroundSample().second >= 4 }
            assertTrue("The Material texture never appeared. Worker error: ${com.kaiharimoto.neue.theme.MaterialGroundState.lastFailure}", textured)
            shoot("08-material.png")
            val samples = List(8) { Thread.sleep(125); backgroundSample() }
            assertTrue("Material lost its texture: $samples", samples.all { it.second >= 4 })
            val levels = samples.map { it.first }
            android.util.Log.i("NeueSmoke", "Material margin frames (mean green, distinct colours) $samples")
            assertNull("Material renderer failed", com.kaiharimoto.neue.theme.MaterialGroundState.lastFailure)
            assertTrue("Material flashed between frames $levels", levels.max() - levels.min() < 24)
            on { it.neue!!.neue.update(persist = false) { p -> p.copy(look = beforeLook) } }

            // Launch the shortcut intent against the existing task, then leave through Android Back.
            val beforeCompanion = on { it.neue!!.builder.deck }
            app.startActivity(android.content.Intent(app, MainActivity::class.java)
                .setAction(com.kaiharimoto.neue.companion.OPEN_COMPANION)
                .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
            assertTrue("shortcut did not open Companion", until { on { it.neue!!.neue.companionOpen } })
            assertTrue("Companion never presented the match board", until(60) { find("Cards") != null && find("Standby") != null })
            shoot("09-companion.png")
            fun press(label: String) {
                var target: android.graphics.Rect? = null
                assertTrue("Companion missing $label", until(60) { target = find(label); target != null })
                tap(target!!.exactCenterX() / density, target!!.exactCenterY() / density)
            }
            press("Cards")
            assertTrue("The gallery did not deduplicate all three sections", until(60) { find("In this deck · ${ids.size}") != null })
            shoot("10-cards.png")
            // Use touch swipes rather than jumping to a list position: Android's lazy-grid
            // prefetch can pause a card partway through composing its face (1.5.3).
            val device = UiDevice.getInstance(instrumentation)
            val last = "Card ${deck.side.last().value}"
            assertNull("The last Side card should start off screen", find(last))
            fun swipeCards(up: Boolean) {
                answerSystemDialogs()
                val x = screen.centerX()
                val high = screen.height() * 35 / 100
                val low = screen.height() * 80 / 100
                assertTrue("Could not swipe the card gallery", device.swipe(x, if (up) low else high, x, if (up) high else low, 28))
                Thread.sleep(500)
            }
            swipeCards(true)
            swipeCards(true)
            swipeCards(false)
            for (attempt in 1..16) {
                if (find(last)?.let { it.centerY() < screen.height() - bottom * density } == true) break
                swipeCards(true)
            }
            assertTrue("The last Side card never scrolled into view", until { find(last) != null })
            shoot("10b-cards-scrolled.png")
            press(last)
            assertTrue("The card did not open on its cached face", until { find("English text") != null })
            shoot("10c-face.png")
            press("English text")
            // IMPROVEMENTS 87: this fails about half the time with the right card open, its picture drawn. What the
            // window holds then is said and photographed, so the next failure shows whether the press was lost, the
            // picture was given up on ("Retry image") or the words are there and read otherwise.
            if (!until { find(last) != null && find("Card") != null }) {
                val held = labels()
                shoot("10d-text-missing.png")
                fail("English text did not come after its press: \"$last\" ${find(last)}, \"Card\" ${find("Card")}; the window held $held")
            }
            back()
            assertTrue("Back did not restore the scrolled gallery", until { find("Deck") != null && find(last) != null })
            back()
            assertTrue("Back skipped the match", on { it.neue!!.neue.companionOpen })
            press("Standby")
            shoot("11-standby.png")
            back()
            back()
            assertTrue("Companion did not close", until { !on { it.neue!!.neue.companionOpen } })
            assertEquals("Companion changed the deck", beforeCompanion, on { it.neue!!.builder.deck })

            // Turned: Landscape asks the screen to lie down, and Neue lays itself out for it.
            on { it.neue!!.neue.update { p -> p.copy(orientation = "landscape") } }
            assertTrue(
                "Landscape did not turn the screen",
                until(60) { on { it.requestedOrientation } == android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE },
            )
            until(60) { on { !it.neue!!.neue.posture.isTall } }
            shoot("08-landscape.png")
            on { it.neue!!.neue.update { p -> p.copy(orientation = null) } }
            assertTrue(
                "the phone did not stand up again",
                until(60) { on { it.requestedOrientation } == android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT },
            )

            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
        } finally {
            try {
                readActivity { it.finish() }
            } finally {
                releasePool()
            }
        }
    }

    /**
     * The remote (O.3e; `docs/phases/O.md` §10.2) on the device's own Keystore: a PIN set for the walk (a phone with no lock
     * may not pair), a real door from the app's own code on loopback standing for the desk, and the phone's own side
     * (`PhoneRemote`) pairing with it. A Stop goes unsigned and is done; a Start written straight to the socket with no
     * approval is refused by the desk; a Start through the app shows the system's prompt, a Back there sends nothing, and
     * only the PIN typed into it signs one the desk then applies. Nothing in the APK signs without that prompt.
     */
    @Test(timeout = 600_000)
    fun theRemoteSignsOnlyAfterItsOwnerSaysYes() {
        val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
        skipStart(app)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        fun shell(command: String): String = instrumentation.uiAutomation.executeShellCommand(command)
            .let { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).bufferedReader().use { r -> r.readText() } }
        shell("settings put global hide_error_dialogs 1")
        shell("locksettings set-pin $PIN")
        // Android's own loopback is ::1; the door is IPv4 and the QR splits on colons.
        val loopback = java.net.InetAddress.getByName("127.0.0.1")
        val applied = java.util.Collections.synchronizedList(mutableListOf<RemoteMessage>())
        var devices = listOf<com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice>()
        val desk = DeskCertificate.make("Smoke desk")
        val server = RemoteServer(
            desk, { devices }, { devices = it }, { setOf("study") },
            apply = { _, m -> applied += m; "done" },
            log = { Log.i("NeueSmoke", "remote: $it") },
            feed = { RemoteFeed.encode(RemoteFeed(profiles = listOf(RemoteFeed.Profile("study", 30)))) },
        )
        server.start(loopback)
        // Started by an intent and waited for by the clock (2026-12, the tablet walk's third failure): ActivityScenario.launch
        // waits for the main thread to fall idle, and an app still drawing never does — it hung here for its whole 600 s.
        launchByClock(app)
        run {
          var remote: PhoneRemote? = null
          try {
            remote = onNeue(app, { it.neue!!.ai.phoneRemote }, ms = 120_000)
            assertNotNull("a phone has a remote", remote)
            val phone = remote!!
            assertEquals(null, phone.refusal())
            runBlocking {
                assertEquals(null, phone.pair(server.openWindow(loopback), "Smoke phone", System.currentTimeMillis()))
                assertEquals(desk.fingerprint, phone.desk?.fingerprint)
                assertEquals(null, phone.connect())
                // A Stop grants nothing: sent unsigned, no prompt, done.
                assertTrue(phone.note ?: "stop", phone.send(RemoteMessage.Stop("s1"), System.currentTimeMillis()))
            }
            assertEquals(1, applied.size)

            // A Start with no approval, written straight onto a pinned line: the desk refuses it.
            val keys = remoteKeys()!!
            (keys.tls(desk.fingerprint).socketFactory.createSocket(loopback, server.port) as javax.net.ssl.SSLSocket).use { s ->
                s.soTimeout = 10_000
                val r = s.inputStream.bufferedReader()
                val w = s.outputStream.bufferedWriter()
                fun next(): String {
                    while (true) {
                        val l = r.readLine() ?: return ""
                        if (!l.startsWith("{\"feed\"")) return l
                    }
                }
                assertTrue(next().contains("nonce"))
                w.write(RemoteMessages.encode(RemoteMessage.Start("study", "unsigned", 30)) + "\n")
                w.flush()
                val said = next()
                assertTrue("an unsigned Start was not refused: $said", said.contains("refused"))
            }
            assertEquals(1, applied.size)

            runBlocking {
                // Through the app, a Start asks the system first. Its own Cancel pressed signs and sends nothing, and the line
                // stays. Where the image shows no Cancel on the PIN screen (it has none findable there on some images), that
                // case is said in the log and the withdrawn one below stands for it.
                val device = UiDevice.getInstance(instrumentation)
                val pin = By.res("com.android.systemui", "lockPassword")
                val cancelled = async(Dispatchers.IO) { phone.send(RemoteMessage.Start("study", "read the field", 30), System.currentTimeMillis()) }
                assertTrue("the system's prompt never came up", device.wait(Until.hasObject(pin), 20_000))
                val cancel = device.findObject(By.res("com.android.systemui", "button_negative"))
                    ?: device.findObject(By.text("Cancel"))
                    ?: device.findObject(By.desc("Cancel"))
                if (cancel != null) {
                    cancel.click()
                    assertFalse("a Start went through with Cancel pressed", withTimeout(30_000) { cancelled.await() })
                    assertTrue("the prompt stayed up after Cancel", device.wait(Until.gone(pin), 20_000))
                    assertEquals(1, applied.size)
                    assertTrue("the line was lost to a cancelled prompt", phone.connected)
                } else {
                    Log.i("NeueSmoke", "remote: no Cancel findable on this image's PIN prompt; the withdrawn case stands for it")
                    cancelled.cancel()
                    cancelled.join()
                    device.wait(Until.gone(pin), 20_000)
                }
                // Withdrawn while the prompt is up (the person leaves it): nothing signed or sent, and the line stays.
                val declined = async(Dispatchers.IO) { phone.send(RemoteMessage.Start("study", "read the field", 30), System.currentTimeMillis()) }
                assertTrue("the system's prompt never came up", device.wait(Until.hasObject(pin), 20_000))
                declined.cancel()
                declined.join()
                assertTrue("the prompt stayed up", device.wait(Until.gone(pin), 20_000))
                assertEquals(1, applied.size)
                assertTrue("the line was lost to a withdrawn prompt", phone.connected)
                // The owner's PIN in that prompt is the yes: signed in the Keystore, and the desk applies it.
                val approved = async(Dispatchers.IO) { phone.send(RemoteMessage.Start("study", "read the field", 30), System.currentTimeMillis()) }
                val field = device.wait(Until.findObject(pin), 20_000)
                assertNotNull("the system's prompt never came up the second time", field)
                field!!.text = PIN
                device.pressEnter()
                assertTrue("the approved Start: ${phone.note}", withTimeout(60_000) { approved.await() })
            }
            assertEquals(listOf("stop", "start"), applied.map { if (it is RemoteMessage.Stop) "stop" else "start" })
            assertEquals("read the field", (applied.last() as RemoteMessage.Start).brief)
            assertFalse("the activity recorded a crash", File(app.filesDir, "last-crash.txt").exists())
          } finally {
            remote?.unpair()
            server.close()
            shell("locksettings clear --old $PIN")
            readActivity { it.finish() }
          }
        }
    }
}

/** The synthetic camera's name, as Capture lists it with `neue.camera=synthetic` (I.9). */
private const val SYNTHETIC = "Synthetic camera"

/** A phone, as Android draws the line: a smallest width under 600dp. */
internal fun isPhone(app: MasterToolApplication) = app.resources.configuration.smallestScreenWidthDp < 600

/** What a read came to, so a read of null is not taken for no activity to read. */
private class Got<T>(val value: T)

/**
 * [read] on the resumed activity once Neue is in it, waiting out a moment with neither for [ms] at most: Neue's holders
 * arrive a frame after the activity resumes, turning the screen upright makes a new activity, and an emulator's own
 * dialog can pause it. Then a crash the activity left is said, so a real end is never taken for a slow one.
 */
internal fun <T> onNeue(app: MasterToolApplication, read: (MainActivity) -> T, ms: Long = 10_000): T {
    val end = SystemClock.uptimeMillis() + ms
    while (true) {
        var got: Got<T>? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync {
            val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
                .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED)
                .filterIsInstance<MainActivity>()
                .firstOrNull()
            if (activity?.neue != null) got = Got(read(activity))
        }
        got?.let { return it.value }
        if (SystemClock.uptimeMillis() > end) {
            val crash = File(app.filesDir, "last-crash.txt").takeIf { it.exists() }?.readText()?.take(4000)
            error("no resumed activity with Neue in it to read" + (crash?.let { ": the app crashed:\n$it" } ?: ""))
        }
        answerSystemDialogs()
        Thread.sleep(200)
    }
}

/** Finishes every MainActivity of the walk, whatever its stage: a walk that opened a second screen leaves two. */
internal fun finishAll() {
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
        val registry = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
        androidx.test.runner.lifecycle.Stage.values().filter { it != androidx.test.runner.lifecycle.Stage.DESTROYED }
            .flatMap { registry.getActivitiesInStage(it) }.filterIsInstance<MainActivity>().forEach { if (!it.isFinishing) it.finish() }
    }
}

/** How many MainActivities are short of destroyed. */
internal fun alive(): Int {
    var n = 0
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
        val registry = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
        n = androidx.test.runner.lifecycle.Stage.values().filter { it != androidx.test.runner.lifecycle.Stage.DESTROYED }
            .sumOf { st -> registry.getActivitiesInStage(st).count { it is MainActivity } }
    }
    return n
}

/**
 * The app as a launch finds it (2026-12, one set of holders a process): the holders an earlier walk made let go, once that
 * walk's activity is destroyed, so the next activity makes them afresh. Waits out a finished activity's last moments.
 */
internal fun coldStart(app: MasterToolApplication) {
    val end = SystemClock.uptimeMillis() + 20_000
    while (true) {
        var failed: Throwable? = null
        InstrumentationRegistry.getInstrumentation().runOnMainSync { failed = runCatching { app.dropHoldersForTest() }.exceptionOrNull() }
        if (failed == null) return
        if (SystemClock.uptimeMillis() > end) throw AssertionError("no cold start: ${failed!!.message}")
        Thread.sleep(250)
    }
}

/**
 * Starts Neue by an intent; the caller waits for it by the clock (2026-12: the tablet walk hung three times inside
 * `ActivityScenario.launch`, which waits for the main thread to fall idle — and an app still drawing never does).
 */
internal fun launchByClock(app: android.content.Context) {
    app.startActivity(
        android.content.Intent(app, MainActivity::class.java)
            .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK or android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP),
    )
}

/**
 * Reads the resumed activity on its own thread. `ActivityScenario.onActivity` first
 * waits for the app to fall idle, which a blinking caret on a slow emulator never
 * lets happen; this runs between frames instead. Null before the activity resumes.
 */
private fun <T> readActivity(read: (MainActivity) -> T): T? {
    var out: T? = null
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
        val activity = androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry.getInstance()
            .getActivitiesInStage(androidx.test.runner.lifecycle.Stage.RESUMED)
            .filterIsInstance<MainActivity>()
            .firstOrNull()
        if (activity != null) out = read(activity)
    }
    return out
}

/**
 * The setup offered on opening (1.0.69) marked as seen, so the walk starts on the app itself: it would
 * otherwise cover the page, since a seeded deck reads as someone updating.
 */
/** The PIN the remote walk sets for its own length, and clears. */
private const val PIN = "1234"

internal fun skipStart(app: MasterToolApplication) = runBlocking {
    val prefs = app.preferencesRepository.loadNeue()
    app.preferencesRepository.saveNeue(prefs.copy(start = com.kaiharimoto.mastertool.core.start.StartPrefs(seen = "999.0.0")))
}

/** The phone walk exercises Coil's local image path without depending on a card service. */
private fun seedPhonePool(app: MasterToolApplication, deck: Deck): () -> Unit {
    val ids = (deck.main + deck.extra + deck.side).distinct().map { it.value }
    val dir = File(app.filesDir, "card-art-hd").apply { mkdirs() }
    val driver = AndroidDatabaseDriverFactory(app).create()
    val database = MasterToolDatabase(driver)
    val previous = database.cardQueries.selectSyncState().executeAsOneOrNull()
    val previousRecord = database.preferenceQueries.selectByKey(PoolRecord.KEY).executeAsOneOrNull()
    val originalIds = database.cardQueries.selectAll().executeAsList().map { it.id.toInt() }.toSet()
    val added = ids.filterNot { it in originalIds }
    val pictures = ids.map { File(dir, "$it.jpg") }.filterNot { it.exists() }
    val image = Bitmap.createBitmap(236, 344, Bitmap.Config.ARGB_8888)
    try {
        val canvas = android.graphics.Canvas(image)
        val pen = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { textSize = 18f }
        pictures.forEachIndexed { i, file ->
            image.eraseColor(android.graphics.Color.rgb(236, 218, 193))
            pen.color = android.graphics.Color.HSVToColor(floatArrayOf(i * 137.5f % 360f, 0.65f, 0.65f))
            canvas.drawRect(12f, 40f, 224f, 252f, pen)
            pen.color = android.graphics.Color.BLACK
            canvas.drawText("Card ${file.nameWithoutExtension}", 12f, 27f, pen)
            canvas.drawText("Draw one card.", 12f, 282f, pen)
            file.outputStream().use { check(image.compress(Bitmap.CompressFormat.JPEG, 90, it)) }
        }
    } finally {
        image.recycle()
    }
    seedPool(app, added, database, deck.extra.toSet())
    // Mark the fixture as fresh so startup cannot replace the catalogue during the scroll.
    database.cardQueries.upsertSyncState(System.currentTimeMillis(), database.cardQueries.countAll().executeAsOne())
    database.preferenceQueries.upsert(PoolRecord.KEY, """{"misc":true}""")
    return {
        try {
            database.transaction {
                for (id in added) driver.execute(null, "DELETE FROM cardEntity WHERE id = ?", 1) { bindLong(0, id.toLong()) }
                if (previous != null) database.cardQueries.upsertSyncState(previous.lastSyncEpochMs, previous.cardCount)
                else driver.execute(null, "DELETE FROM cardSyncState WHERE id = 1", 0)
                if (previousRecord != null) database.preferenceQueries.upsert(PoolRecord.KEY, previousRecord)
                else database.preferenceQueries.deleteByKey(PoolRecord.KEY)
            }
        } finally {
            driver.close()
            pictures.forEach { it.delete() }
        }
    }
}

/** Plain monsters under [ids], written into the card pool the way a sync writes them. */
private fun seedPool(
    app: MasterToolApplication,
    ids: List<Int>,
    database: MasterToolDatabase = com.kaiharimoto.mastertool.core.data.DatabaseFactory.create(AndroidDatabaseDriverFactory(app)),
    extra: Set<CardId> = emptySet(),
) {
    database.transaction {
        ids.forEach { id ->
            val fusion = CardId(id) in extra
            database.cardQueries.insert(
                id = id.toLong(), name = "Card $id", type = if (fusion) "Fusion Monster" else "Effect Monster",
                frameType = if (fusion) "fusion" else "effect",
                description = if (extra.isEmpty()) "" else "Draw one card.",
                race = "Spellcaster", attribute = "DARK", atk = 0L, def = 0L, level = 4L,
                linkValue = null, linkMarkers = "", pendulumScale = null, archetype = null,
                imageUrl = null, imageUrlSmall = null, tcgBanStatus = "UNLIMITED", ocgBanStatus = "UNLIMITED",
                alternateIds = "$id",
                konamiId = null, tcgDate = null, ocgDate = null, formats = "", genesysPoints = null,
            )
        }
    }
}

/**
 * The emulator's own launcher stalls on a slow CI machine, and Android puts up "Pixel
 * Launcher isn't responding" over whatever is in front — it took the walk's taps and
 * Backs while hide_error_dialogs was set. It is the emulator's, not Neue's: the walk
 * answers it, Wait, before each gesture and each Back. True when there was one.
 */
internal fun answerSystemDialogs(): Boolean {
    val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
    var answered = false
    repeat(3) {
        val root = automation.rootInActiveWindow ?: return answered
        if (root.packageName?.toString() == "com.kaiharimoto.mastertool") return answered
        val wait = root.findAccessibilityNodeInfosByText("Wait").firstOrNull { it.isClickable || it.parent?.isClickable == true }
            ?: return answered
        (if (wait.isClickable) wait else wait.parent).performAction(android.view.accessibility.AccessibilityNodeInfo.ACTION_CLICK)
        answered = true
        Thread.sleep(500)
    }
    return answered
}

/** The share of [shot] that is not its commonest colour, read on a grid: a page that drew nothing is all paper. */
private fun inked(shot: Bitmap): Double {
    val counts = HashMap<Int, Int>()
    var n = 0
    for (y in 0 until shot.height step 6) for (x in 0 until shot.width step 6) {
        val c = shot.getPixel(x, y)
        counts[c] = (counts[c] ?: 0) + 1
        n++
    }
    val top = counts.values.maxOrNull() ?: 0
    return if (n == 0) 0.0 else (n - top).toDouble() / n
}

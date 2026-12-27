package com.kaiharimoto.neue

import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.LocalWindowExceptionHandlerFactory
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowExceptionHandler
import androidx.compose.ui.window.WindowExceptionHandlerFactory
import androidx.compose.ui.window.WindowPlacement
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.WindowState
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.prefs.Renderer
import com.kaiharimoto.mastertool.core.layout.WindowPlace
import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.update.CpuArch
import com.kaiharimoto.mastertool.core.update.Device
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.mastertool.ui.update.AppUpdater
import com.kaiharimoto.mastertool.ui.update.InstallOutcome
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.operator.DeskLaunch
import com.kaiharimoto.neue.operator.OperatorUnattended
import com.kaiharimoto.neue.operator.WindowGrab
import com.kaiharimoto.neue.platform.ClassArchiveCare
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.InstanceLock
import com.kaiharimoto.neue.platform.SecondStart
import com.kaiharimoto.neue.platform.MinimisedStop
import com.kaiharimoto.neue.platform.NeueFileAccess
import com.kaiharimoto.neue.platform.EnglishFormats
import com.kaiharimoto.neue.platform.LastResort
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.neue.platform.ReleaseNotesFile
import com.kaiharimoto.neue.platform.SessionRest
import com.kaiharimoto.neue.platform.WindowFrames
import com.kaiharimoto.neue.perf.copyAtCrash
import com.kaiharimoto.neue.platform.crashFile
import com.kaiharimoto.neue.platform.writeCrash
import com.kaiharimoto.neue.present.play.PresentAudience
import com.kaiharimoto.neue.update.NeueUpdates
import java.awt.Dimension
import java.awt.Taskbar
import java.awt.Toolkit
import java.awt.datatransfer.StringSelection
import java.io.File
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.UUID
import javax.imageio.ImageIO
import kotlin.system.exitProcess
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.util.TimeZone

/**
 * Neue Master Tool.
 *
 * If the last run crashed, the trace is shown first — in a window with no theme
 * and no custom font, because whatever broke may have been the theme — with
 * Copy and Report. Otherwise the builder opens where the window last was.
 */
@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    EnglishFormats.keep()
    // One app on one data folder (REDTEAM R9): a second start — the keeper's, a script's, a double-click — leaves before it
    // touches a file, so the log, the crash journal and the operator stay the first one's. It waits for the app before it
    // first (InstanceLock.WAIT_MS): an update's new build starts while the one it replaced may still be letting go.
    // Beside an app that stays open it asks for that one's window, and says so itself where nobody answers (B24).
    var shown = false
    if (!InstanceLock.take(Platform.dataDir) { SecondStart.ask(Platform.dataDir, Platform.version).also { shown = it } }) {
        System.err.println("Neue Master Tool is open on ${Platform.dataDir}: this start leaves.")
        if (!shown) SecondStart.say()
        exitProcess(0)
    }
    if (Platform.os == DesktopOs.MAC) MacChrome.prepare()
    // What the app does, written down as it goes: the record of an end the app could not catch (1.1.60).
    DiagnosticLog.started()
    SecondStart.listen(Platform.dataDir, Platform.version)
    // The crash journal (Phase K, `K.md` §3½): the last run's end if it never said "closed", and the runtime's own reports of
    // a native crash, adopted from where it puts them (the working folder, else the temporary one), off the start's path.
    Background.thread("the crash journal") {
        CrashJournalWriter.atLaunch(
            Platform.dataDir, DiagnosticLog.previous, Platform.version, Platform.systemLine(),
            listOf(File(System.getProperty("user.dir").orEmpty()), File(System.getProperty("java.io.tmpdir").orEmpty())),
        )
        // Phase K, K.2b: an update's first start said in its log, and three crashes within its hour put the build before back.
        OperatorUnattended.atLaunch(Platform.dataDir, Platform.version)
    }
    // The class archive (docs/PERFORMANCE.md §2.5b, the Windows installer's): what the JVM did with it, read off its flags, the
    // folder beside the app tidied and the way off honoured, said once in the log. Off the start's path.
    Background.thread("the class archive") { ClassArchiveCare.atStart(Platform.dataDir) }
    Thread.setDefaultUncaughtExceptionHandler { _, error ->
        Platform.writeCrash(error)
        DeskLaunch.atCrash?.invoke()
        exitProcess(1)
    }
    // This start lets a person's quit go: Keep Neue running may start the app again once it closes without one (K.2b).
    DeskLaunch.started()
    // A crash last time is a note in the window, never a screen that waits for a click (Phase K, K.2b): so the operator,
    // Keep Neue running and running work come back with nobody there. The trace stays in last-crash.txt and the journal.
    // But when the last two runs each died within seconds of starting, the window itself is what crashes and a note would
    // never draw: the theme-free report shows instead, and stays open, so Keep Neue running stops starting it (the review).
    val loop = crashLoopTrace()
    val previousCrash = Platform.crashFile.takeIf { it.isFile }?.let { f ->
        runCatching { f.readText() }.getOrNull()?.also {
            val kept = File(Platform.dataDir, "last-crash.txt")
            kept.delete()
            if (!f.renameTo(kept)) f.delete()
        }
    }
    // The library opened and the settings read, waited for a few seconds and no longer (B156): past them a window says so.
    val opening = Opening({ buildDependencies() }) { it.preferencesRepository.loadNeue() }
    // Any other failure is said in a window too, never an app that ends without a word (B1087).
    var unopened: Throwable? = null
    val opened = try {
        opening.within(Opening.LIMIT_MS)
    } catch (e: Throwable) {
        unopened = e
        keepUnopened(e)
        null
    }
    if (opened == null && unopened == null) DiagnosticLog.event("the library is held by another program: the window waits for it")
    // What draws the window, the person's choice (docs/PERFORMANCE.md §1), set before the first window: Skiko reads it once.
    val renderer = opened?.read?.renderer ?: Renderer.AUTO
    Renderer.properties(renderer, Platform.os).forEach { (key, value) -> System.setProperty(key, value) }
    DiagnosticLog.event("renderer: ${Renderer.label(renderer)} asked for")
    // A locked session, a sleeping system or screen: at rest at once (docs/PERFORMANCE.md §1). AWT offers these on the Mac
    // alone; on Windows and Linux the window losing focus (a lock takes it) and the ten minutes without input do it.
    SessionRest.listen()
    // Measuring only (docs/PERFORMANCE.md §1): -Dneue.ambient=always keeps ambient motion drawing at rest, as before 1.2.19.
    if (System.getProperty("neue.ambient") == "always") Ambient.alwaysAwake = true

    application {
        // A restart or an update closes through here, flushing what waits to be saved (REDTEAM R8), never a bare exit.
        DeskLaunch.closeApp = {
            LastResort.begin()
            SecondStart.stop()
            DeskLaunch.beforeExit?.invoke()
            exitApplication()
        }
        var report by remember { mutableStateOf(loop?.let { previousCrash ?: it }) }
        // A person's quit (the window's close, the menu's Quit, ⌘Q): Keep Neue running leaves the app closed (K.2b).
        val quit = {
            LastResort.begin()
            SecondStart.stop()
            DeskLaunch.quitting()
            exitApplication()
        }
        CompositionLocalProvider(
            LocalWindowExceptionHandlerFactory provides WindowExceptionHandlerFactory { window ->
                WindowExceptionHandler { error ->
                    LastResort.begin()
                    Platform.writeCrash(error)
                    DeskLaunch.atCrash?.invoke()
                    window.dispose()
                    exitProcess(1)
                }
            },
        ) {
            val shown = report
            var library by remember { mutableStateOf(opened) }
            var fault by remember { mutableStateOf(unopened) }
            val failed = fault
            val here = library
            if (shown != null) {
                Window(onCloseRequest = quit, title = "Neue Master Tool", state = rememberWindowState(size = DpSize(900.dp, 640.dp))) {
                    CrashReport(shown) { report = null }
                }
            } else if (failed != null) {
                Window(onCloseRequest = quit, title = "Neue Master Tool", state = rememberWindowState(size = DpSize(760.dp, 520.dp))) {
                    val backups = remember { File(Platform.dataDir, "backups") }
                    LibraryUnopened(
                        libraryFile, backups.absolutePath,
                        backed = remember { backups.list().orEmpty().any { it.endsWith(".nmtbackup") } },
                        damaged = Opening.damaged(failed),
                        why = failed.message ?: failed::class.simpleName.orEmpty(),
                    )
                }
            } else if (here == null) {
                Window(onCloseRequest = quit, title = "Neue Master Tool", state = rememberWindowState(size = DpSize(720.dp, 320.dp))) {
                    LibraryHeld(Platform.dataDir.absolutePath)
                }
                LaunchedEffect(Unit) {
                    try {
                        library = withContext(Dispatchers.IO) { opening.patiently() }
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Throwable) {
                        keepUnopened(e)
                        fault = e
                    }
                }
            } else {
                MainWindow(here.made, previousCrash.takeIf { loop == null }, quit)
            }
        }
    }
}

/** The library's own file. */
private val libraryFile: File get() = File(Platform.dataDir, DatabaseFactory.DATABASE_NAME)

/**
 * A library that could not be opened, kept in the crash journal (B1087), where three within an update's hour still put the build
 * before back. It names no run: the app stays open behind its window, so it is no crash at start ([crashLoopTrace]), whose
 * report would stand in that window's place, and it leaves no crash.txt, whose note would say the app had closed.
 */
private fun keepUnopened(error: Throwable) {
    DiagnosticLog.event("the library could not be opened, and a window says so: ${DiagnosticLog.fault(error)}")
    CrashJournalWriter.caught(Platform.dataDir, error, Platform.version, Platform.systemLine(), "", DiagnosticLog.lastLines(CrashJournal.LOG_LINES))
}

/**
 * The newest crash's trace when the last two runs each crashed at start (`Unattended.crashLoop`), else null. A run is known
 * by the journal's `session`, the local time its log's "started" line was written.
 */
private fun crashLoopTrace(): String? = runCatching {
    val entries = CrashJournalWriter.crashes(Platform.dataDir)
    val stamp = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss")
    fun ms(session: String) = runCatching { LocalDateTime.parse(session, stamp).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli() }.getOrNull()
    val runs = entries.mapNotNull { e -> ms(e.session)?.let { it to e.at } }
    // Only while the run just before this one is the newest that crashed: once a run gets past it, the loop is over.
    if (!Unattended.crashLoop(runs, DiagnosticLog.previous?.session?.let(::ms))) return null
    entries.maxByOrNull { it.at }?.let { e -> e.trace.ifBlank { e.headline } }
}.getOrNull()

/** The note a crash last time leaves: its headline, with the trace to copy. */
private fun crashNote(trace: String): Note {
    val headline = trace.lineSequence().map { it.trim() }.filter { it.isNotEmpty() }.drop(1).firstOrNull()?.take(160) ?: "an error"
    return Note(
        "Neue closed after an error last time: $headline. The trace is in last-crash.txt and the crash journal.",
        action = "Copy trace",
        lastsMs = 20_000,
        onAction = { runCatching { Toolkit.getDefaultToolkit().systemClipboard.setContents(StringSelection(trace), null) } },
    )
}

/** The screens there are now, in the units a window is placed in; none where the system does not say. */
private fun screensNow(): List<WindowPlace.Screen> = runCatching {
    java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().screenDevices.map(::screen)
}.getOrDefault(emptyList())

/** The one a window opens on the first time: the system's own first. */
private fun firstScreen(): WindowPlace.Screen? = runCatching {
    screen(java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().defaultScreenDevice)
}.getOrNull()

private fun screen(device: java.awt.GraphicsDevice): WindowPlace.Screen {
    val at = device.defaultConfiguration.bounds
    return WindowPlace.Screen(at.x.toFloat(), at.y.toFloat(), at.width.toFloat(), at.height.toFloat())
}

@Composable
private fun MainWindow(deps: AppDependencies, previousCrash: String?, exit: () -> Unit) {
    val h = rememberHolders(deps) { scope ->
        NeueUpdates(
            NeueUpdateChecker(
                GitHubReleaseApi(HttpClientFactory.create()),
                Platform.version,
                Platform.os,
                CpuArch.of(System.getProperty("os.arch").orEmpty()),
                // The releases' notes kept (Phase K): desk_crashes reads "Fixes crash <id>" in them.
                onReleases = { releases -> ReleaseNotesFile.keep(Platform.dataDir, releases) },
                device = Device(Platform.os, osVersion = System.getProperty("os.version").orEmpty()),
            ),
            scope,
        )
    }
    LaunchedEffect(Unit) { previousCrash?.let { h.neue.note = crashNote(it) } }
    // In the middle of its screen: where Windows puts one, it can hang off the edge though it has the room.
    val first = remember { WindowPlace.opening(firstScreen()) }
    val windowState = rememberWindowState(
        size = DpSize(first.width.dp, first.height.dp),
        position = WindowPosition(Alignment.Center),
    )
    // The window is made once its stored bounds are read (off the UI thread, a moment), and with them: set on a window that is
    // on screen already, what the system says late of its first place takes theirs again. It opens without them if they never come.
    var opens by remember { mutableStateOf(false) }
    var host by remember { mutableStateOf<java.awt.Window?>(null) }
    LaunchedEffect(windowState) {
        fun place() {
            val screens = screensNow()
            val saved = h.neue.prefs.window?.let { WindowPlace.whole(it, screens) }
            if (saved != null) {
                val (width, height) = WindowPlace.again(saved, screens, firstScreen())
                // On a screen that is gone it would open where nobody can reach it (B107): the middle of the first one then.
                windowState.position = if (WindowPlace.reachable(saved, screens)) WindowPosition(saved.x.dp, saved.y.dp) else WindowPosition(Alignment.Center)
                windowState.size = DpSize(width.dp, height.dp)
            }
            if (saved?.maximised ?: first.maximised) windowState.placement = WindowPlacement.Maximized
        }
        val inTime = withTimeoutOrNull(3_000) { snapshotFlow { h.neue.ready }.first { it } } != null
        if (inTime) place()
        opens = true
        if (!inTime) {
            // Read at last: the place kept goes on the window there is, once the system has said all it says of a new one.
            snapshotFlow { h.neue.ready && host != null }.first { it }
            delay(400)
            place()
        }
        if (Platform.os == DesktopOs.LINUX && windowState.placement == WindowPlacement.Floating) {
            // X11 tells how thick a window's frame is only once it has one: made by a guess, the window lost the difference at every start.
            val asked = windowState.size
            snapshotFlow { host }.first { it != null }
            delay(400)
            if (windowState.placement == WindowPlacement.Floating) windowState.size = asked
        }
        // Where it stands is kept only from here, over settings that are read: before, the usual ones went over all of them (B573).
        snapshotFlow { Triple(windowState.position, windowState.size, windowState.placement) }
            .collectLatest { (position, size, placement) ->
                delay(600)
                // Full screen is a mode, not a place to reopen at.
                if (position is WindowPosition.Absolute && placement != WindowPlacement.Fullscreen) {
                    h.neue.update(debounce = true) {
                        it.copy(
                            window = WindowBounds(
                                x = position.x.value,
                                y = position.y.value,
                                width = size.width.value,
                                height = size.height.value,
                                maximised = placement == WindowPlacement.Maximized,
                            ),
                        )
                    }
                }
            }
    }

    // The app's own lifetime — the pool, the preferences, the art library — is here,
    // outside the windows, so a window swapped in for immersive mode starts nothing over.
    NeueEffects(h)
    // A restart, the operator's update and kai's own close through DeskLaunch, which keeps what waits first (B702).
    DisposableEffect(h) {
        DeskLaunch.beforeExit = { h.closing() }
        DeskLaunch.atCrash = { h.copyAtCrash() }
        onDispose {
            DeskLaunch.beforeExit = null
            DeskLaunch.atCrash = null
        }
    }
    // Measuring only (docs/PERFORMANCE.md §2.2d): a soak's crews, with -Dneue.soak.crews and a server on this machine.
    if (com.kaiharimoto.neue.perf.SoakCrews.asked) LaunchedEffect(Unit) { com.kaiharimoto.neue.perf.SoakCrews.run(h) }
    // The JVM gives memory back at rest (docs/PERFORMANCE.md §2.2j): on unless Settings › Diagnostics turns it off (kai, 2026-12-09).
    LaunchedEffect(Unit) { com.kaiharimoto.neue.perf.RestGiveBack.run { h.neue.prefs.restGiveBack } }

    // Immersive mode is full screen, reached two ways.
    //
    // On Windows it is a second, borderless window laid exactly over the monitor the
    // builder is on (Windows treats such a window as full screen), swapped in for the
    // decorated one and back. Compose's own full screen there is the JDK's exclusive
    // mode (GraphicsDevice.setFullScreenWindow): with Java2D's Direct3D pipeline it
    // minimised the window the moment another monitor took focus, and without it the
    // window kept its title bar (1.0.12). A frame's decorations cannot change while
    // it is showing, so the swap is a new window; everything the builder knows lives
    // in NeueHolders, outside it, and carries over.
    //
    // The swap is a handover (1.0.24, kai: "the whole app disappears for a second").
    // It used to dispose the window on screen and then build the next, so for as long
    // as the next took to make — a native surface, a whole tree, its first frame —
    // there was no window at all. Now the window on screen is first frozen: its last
    // frame is kept as a picture and its tree let go, so nothing it registered (drop
    // targets, zen's slots) outlives it or is undone after the next has made its own.
    // The picture stays up while the next window is built and painted (Compose draws
    // a window's first frame before showing it), and goes only once the next is on
    // screen over it — or after [HANDOVER_MS], whatever happens.
    //
    // On macOS and Linux it is the window's own full screen, which does neither.
    // Leaving that goes through Floating first: Compose's `placement = Maximized`
    // only sets maximised — it never clears full screen — so a window that was
    // maximised before was left stuck full screen with the bars back. Floating
    // clears both; Maximized is re-applied a frame later.
    val borderless = Platform.os == DesktopOs.WINDOWS
    h.neue.preview?.let { PhonePreview(h, it, host) }
    // The windows on screen, the newest last: one, but for the moment of a handover.
    var shown by remember { mutableStateOf(listOf(Shown(0, null))) }
    var before by remember { mutableStateOf(WindowPlacement.Floating) }
    var entered by remember { mutableStateOf(false) }
    LaunchedEffect(h.neue.immersive) {
        if (borderless) {
            // The monitor the builder is on now, in the same units AWT places windows in.
            val target = if (h.neue.immersive) {
                host?.graphicsConfiguration?.bounds
                    ?: java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().defaultScreenDevice.defaultConfiguration.bounds
            } else {
                null
            }
            val current = shown.last()
            if (current.full == target) {
                // Pressed again before a handover finished: stay with the newest window.
                current.freeze = false
                withTimeoutOrNull(HANDOVER_MS) { snapshotFlow { current.ready }.first { it } }
                shown = listOf(current)
                return@LaunchedEffect
            }
            // 1. The window on screen keeps its last frame and lets its tree go.
            current.freeze = true
            withTimeoutOrNull(FREEZE_MS) { snapshotFlow { current.released }.first { it } }
            // 2. The next is built, painted and shown over it.
            val next = Shown(current.id + 1, target)
            shown = shown + next
            withTimeoutOrNull(HANDOVER_MS) { snapshotFlow { next.ready }.first { it } }
            // 3. Only then does the picture go.
            shown = listOf(next)
            return@LaunchedEffect
        }
        if (h.neue.immersive) {
            if (windowState.placement != WindowPlacement.Fullscreen) before = windowState.placement
            entered = true
            windowState.placement = WindowPlacement.Fullscreen
        } else if (entered) {
            entered = false
            windowState.placement = WindowPlacement.Floating
            if (before == WindowPlacement.Maximized) {
                delay(120)
                windowState.placement = WindowPlacement.Maximized
            }
        }
    }
    LaunchedEffect(windowState) {
        var last = windowState.placement
        snapshotFlow { windowState.placement }.collect { placement ->
            // Leaving full screen any other way (the green button, a window manager's key) leaves immersive too.
            if (!borderless && last == WindowPlacement.Fullscreen && placement != WindowPlacement.Fullscreen && h.neue.immersive) {
                entered = false
                h.neue.immersive = false
            }
            last = placement
        }
    }
    val mac = Platform.os == DesktopOs.MAC
    if (mac) {
        LaunchedEffect(Unit) {
            MacChrome.handleAppMenu(h) {
                LastResort.begin()
                h.closing()
                exit()
            }
        }
    }
    // The presenter view (1.0.70): with a second screen, the slides go to a borderless window over
    // it while this window shows the notes, the next slide and the clock.
    LaunchedEffect(Unit) {
        // not ambient: the screens counted every five seconds, only while Present is open or slides are up
        while (true) {
            // Not while the window is down in the taskbar or the dock, unless slides are up on another
            // screen: nothing else shows the count there, and it is read again the moment the window is back.
            // Only on Present (docs/PERFORMANCE.md §2): no other page reads the count, and it was a wake-up every five seconds
            // on every page. Read again the moment Present opens.
            snapshotFlow {
                (!windowState.isMinimized && h.neue.page == Page.PRESENT) || (h.presentStarted && h.present.playing != null)
            }.first { it }
            h.present.screens = runCatching { java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().screenDevices.size }.getOrDefault(1)
            delay(5_000)
        }
    }
    // The slides in a window of their own (1.1.x, the audit's I1): an ordinary window on this screen that a
    // recorder (OBS's Window Capture) records, while this window is the presenter's console — notes and all,
    // never in the recording.
    if (h.present.playing != null && h.present.inSlidesWindow) {
        val slidesState = remember { WindowState(placement = WindowPlacement.Floating, size = DpSize(1280.dp, 720.dp)) }
        Window(
            onCloseRequest = { h.present.stop() },
            title = "Neue Master Tool · Slides",
            icon = basicWindowIcon(),
            state = slidesState,
            onPreviewKeyEvent = h::onKey,
        ) {
            // Window Capture normally crops to the client. Account for the OS title bar before
            // showing the first slide, so fitting the source to a 16:9 canvas adds no black strips.
            LaunchedEffect(window) {
                androidx.compose.runtime.withFrameNanos { }
                val config = window.graphicsConfiguration
                val trim = window.insets
                val desktop = window.toolkit.getScreenInsets(config)
                val w = trim.left + trim.right
                val h = trim.top + trim.bottom
                val width = config.bounds.width - desktop.left - desktop.right - w
                val height = config.bounds.height - desktop.top - desktop.bottom - h
                val scale = minOf(width / 16, height / 9, 80).coerceAtLeast(1)
                slidesState.size = DpSize((scale * 16 + w).dp, (scale * 9 + h).dp)
            }
            val pl = h.present.playing
            if (pl != null) PresentAudience(h, com.kaiharimoto.neue.present.rememberSlideContext(h, pl.show.presentation))
        }
    } else if (h.present.playing != null && h.present.audience && h.present.screens > 1) {
        val other = remember(host) {
            val devices = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().screenDevices
            val mine = host?.graphicsConfiguration?.device
            (devices.firstOrNull { it != mine } ?: devices.last()).defaultConfiguration.bounds
        }
        val audienceState = remember(other) {
            WindowState(placement = WindowPlacement.Floating, position = WindowPosition(other.x.dp, other.y.dp), size = DpSize(other.width.dp, other.height.dp))
        }
        Window(
            onCloseRequest = { h.present.audience = false },
            title = "Neue Master Tool · Presentation",
            icon = basicWindowIcon(),
            state = audienceState,
            undecorated = true,
            resizable = false,
            focusable = false,
            onPreviewKeyEvent = h::onKey,
        ) {
            val pl = h.present.playing
            if (pl != null) PresentAudience(h, com.kaiharimoto.neue.present.rememberSlideContext(h, pl.show.presentation))
        }
    }
    // not ambient: composes a window for each one shown, not a loop in time; the effects inside are read on their own
    if (opens) for (me in shown) key(me.id) {
        val full = me.full
        val shownState = if (full == null) {
            windowState
        } else {
            remember(full) {
                WindowState(
                    placement = WindowPlacement.Floating,
                    position = WindowPosition(full.x.dp, full.y.dp),
                    size = DpSize(full.width.dp, full.height.dp),
                )
            }
        }
        Window(
            onCloseRequest = {
                LastResort.begin()
                h.closing()
                exit()
            },
            title = "Neue Master Tool",
            // The app's icon (NEUE-UI §16): Ai's mark, the basic one only while Ai is disabled — the window's, and with it the taskbar's.
            icon = logoWindowIcon(h.neue.prefs.logoInForce()),
            state = shownState,
            undecorated = full != null,
            // A borderless window that is resizable gets Compose's own resize border — an
            // invisible band round the edge that takes the pointer and drags the window.
            // In immersive that band sat exactly where the rail is revealed from (1.0.15).
            resizable = full == null,
            onPreviewKeyEvent = h::onKey,
        ) {
            // The Dock's icon follows it while the app runs (macOS); the installed bundle's is Ai's, fixed at install.
            val logo = h.neue.prefs.logoInForce()
            LaunchedEffect(logo) { dockIcon(windowIcon(logo)) }
            LaunchedEffect(Unit) {
                host = window
                val (least, short) = WindowPlace.least(screensNow())
                window.minimumSize = Dimension(least.toInt(), short.toInt())
                window.background = if (h.neue.prefs.theme == NeueTheme.INK) java.awt.Color.BLACK else java.awt.Color.WHITE
                // On screen and painted: the window it takes over from may go.
                // not ambient: the new window's handover, waiting for it to be shown, once a window; it draws nothing itself
                while (!window.isShowing) delay(16)
                withFrameNanos { }
                withFrameNanos { }
                me.ready = true
                // Its frames counted where Skia draws them, and its render API, for the minute line (docs/PERFORMANCE.md §1).
                WindowFrames.attach(window)
            }
            // Minimised, nobody can see it: ambient motion stops at once, and the window's return wakes it (docs/PERFORMANCE.md §1);
            // and nothing is drawn at all until it comes back, whatever asks (§2.2c).
            LaunchedEffect(shownState) {
                snapshotFlow { shownState.isMinimized }.collect { down ->
                    if (down) Ambient.gone()
                    MinimisedStop.minimised(window, down)
                    if (!down) Ambient.input()
                }
            }
            if (mac) {
                MacMenuBar(h)
                MacTitleBar(h.neue.prefs.theme)
            }
            // desk_screenshot's picture is the window's own drawing (Phase K): the whole tree, drawn through a layer when asked.
            WindowGrab.Surface { Handover(me) { NeueRoot(h, launchEffects = false) } }
        }
    }
}

/** Theme-free on purpose: this must render when the thing that broke was the theme. */
private fun buildDependencies(): AppDependencies {
    val database = DatabaseFactory.create(
        NeueDatabaseDriverFactory(libraryFile.absolutePath),
    )
    // One client for both: the tablet's update checker below is present and never asked, so it
    // shares the pool's rather than building one of its own at launch (1.0.92).
    val http = HttpClientFactory.create()
    val api = YgoProDeckApi(http)
    return AppDependencies(
        cardRepository = CardRepository(database = database, api = api, clock = System::currentTimeMillis, ioDispatcher = Dispatchers.IO),
        deckRepository = DeckRepository(database = database, clock = System::currentTimeMillis, ioDispatcher = Dispatchers.IO, unread = UnreadDocuments),
        preferencesRepository = PreferencesRepository(database = database, ioDispatcher = Dispatchers.IO, unread = UnreadDocuments),
        fileAccess = NeueFileAccess(),
        // The shared state holders take the tablet's updater types; Neue has its
        // own (`NeueUpdates`), so these are present and never asked.
        updateChecker = UpdateChecker(GitHubReleaseApi(http), Platform.version),
        updater = ReleasePageUpdater,
        newDeckId = { UUID.randomUUID().toString() },
        now = System::currentTimeMillis,
        offsetAt = { TimeZone.getDefault().getOffset(it).toLong() },
        imageCacheDir = File(Platform.dataDir, "card-art").absolutePath,
    )
}

private object ReleasePageUpdater : AppUpdater {
    override val currentVersionName: String get() = Platform.version
    override val canInstallInPlace: Boolean = false
    override suspend fun downloadAndInstall(release: Release, onProgress: (Float?) -> Unit): InstallOutcome {
        Platform.browse(release.htmlUrl)
        return InstallOutcome.HandedToInstaller
    }
    override fun openReleasePage(url: String) = Platform.browse(url)
}

/**
 * The Dock's icon while the app runs, where the system lets an app set it (macOS's Dock; elsewhere the window's icon is the
 * taskbar's already). Never throws: an icon is not worth a crash.
 */
private fun dockIcon(resource: String) {
    runCatching {
        if (!Taskbar.isTaskbarSupported()) return
        val bar = Taskbar.getTaskbar()
        if (!bar.isSupported(Taskbar.Feature.ICON_IMAGE)) return
        val image = Thread.currentThread().contextClassLoader.getResourceAsStream(resource)?.use { ImageIO.read(it) } ?: return
        bar.iconImage = image
    }
}

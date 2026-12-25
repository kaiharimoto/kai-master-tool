package com.kaiharimoto.mastertool

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.onKey
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.toArgb
import com.kaiharimoto.neue.theme.MaterialLook
import com.kaiharimoto.neue.theme.NuLook
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.kaiharimoto.mastertool.core.files.HandedOver
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.Device
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.kaiharimoto.mastertool.core.ydk.DeckFile
import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.Exported
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.NeueRoot
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.platform.MAX_PICTURE_SIDE
import com.kaiharimoto.neue.platform.HandedFile
import com.kaiharimoto.neue.platform.PickedFile
import com.kaiharimoto.neue.platform.handed
import com.kaiharimoto.neue.platform.tooLarge
import com.kaiharimoto.neue.platform.DamagedDatabase
import com.kaiharimoto.neue.platform.KeptExport
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.sharedFile
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.neue.platform.QrScan
import com.kaiharimoto.neue.makeHolders
import com.kaiharimoto.neue.update.NeueUpdates
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/** Deliberately theme-free: it must render even when the theme cannot. */
@Composable
private fun CrashReportScreen(trace: String, onShare: () -> Unit, onDismiss: () -> Unit) = PlainScreen(
    title = "Neue Master Tool crashed last time it ran",
    line = "Share this report so it can be fixed, then continue.",
    body = trace,
    bodySize = 11.sp,
    share = "SHARE REPORT",
    onShare = onShare,
    onDismiss = onDismiss,
)

/** A page of plain words before the app and without its theme: a crash's report, or a damaged library's. */
@Composable
private fun PlainScreen(
    title: String,
    line: String,
    body: String,
    bodySize: androidx.compose.ui.unit.TextUnit,
    share: String,
    onShare: () -> Unit,
    onDismiss: () -> Unit,
) {
    Column(
        Modifier
            .fillMaxSize()
            .background(Color.White)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(24.dp),
    ) {
        BasicText(
            title,
            style = TextStyle(color = Color.Black, fontSize = 22.sp),
        )
        BasicText(
            line,
            style = TextStyle(color = Color.Black.copy(alpha = 0.7f), fontSize = 14.sp),
            modifier = Modifier.padding(top = 6.dp, bottom = 16.dp),
        )

        Row {
            BasicText(
                share,
                style = TextStyle(color = Color.Black, fontSize = 16.sp),
                modifier = Modifier.clickable(onClick = onShare).padding(10.dp),
            )
            Spacer(Modifier.width(20.dp))
            BasicText(
                "CONTINUE",
                style = TextStyle(color = Color.Black, fontSize = 16.sp),
                modifier = Modifier.clickable(onClick = onDismiss).padding(10.dp),
            )
        }

        SelectionContainer(
            Modifier
                .padding(top = 12.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            BasicText(
                body,
                style = TextStyle(color = Color.Black, fontSize = bodySize),
            )
        }
    }
}

/**
 * The APK is Neue Master Tool (v1.3.0): the same app as the desktop's, built on
 * the same `:core` and `:builder`, reading the same `kai_master_tool.db` the
 * tablet app kept — so an installed tablet updates onto it with its decks.
 *
 * What the desktop's `Main.kt` does for its window, this does for the activity:
 * the crash report, the files (the Storage Access Framework rather than a file
 * dialog), the keyboard (a hardware keyboard's keys reach Neue's key table
 * before anything else, as the window's do), full screen, and the back gesture
 * (Esc: it closes what is on top, and leaves only when nothing is).
 */
class MainActivity : ComponentActivity(), DeckFileAccess {

    private var holders: NeueHolders? = null

    private val backCallback = object : OnBackPressedCallback(false) {
        override fun handleOnBackPressed() {
            holders?.back()
        }
    }

    /** Whether a press of Back began here ([dispatchKeyEvent]). */
    private var backDown = false

    /** Neue's state, once it is composed: for the instrumented smoke test, which reads it. */
    internal val neue: NeueHolders? get() = holders

    private var pendingImport: CompletableDeferred<ImportedFile?>? = null
    private var pendingExport: CompletableDeferred<Exported>? = null
    private var pendingExportContent: String? = null
    private val keptExport by lazy { KeptExport(File(cacheDir, "asked-export.txt")) }
    private var pendingPick: CompletableDeferred<PickedFile?>? = null
    private var pickMost = HandedFile.ANY

    /** A deck file handed to the app from another (VIEW), waiting for the builder to ask for it. */
    private var incoming: ImportedFile? = null

    /** Where [incoming] is, to be read again by the activity made in this one's place. */
    private var incomingFrom: String? = null

    /** The companion's shortcut, waiting for the app to be there to open it. */
    private var companionAsked = false

    private val openDocument =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            val deferred = pendingImport
            pendingImport = null
            // Read off the main thread (the red team, 2026-10): a provider downloads as it is read.
            asking.launch(Dispatchers.IO) { deferred?.complete(uri?.let(::readDeckFile)) }
        }

    private var pendingTree: CompletableDeferred<String?>? = null

    /**
     * The folder sync meets the other devices in (1.0.68): the system's folder picker. The grant is
     * kept, so the folder stays the app's to read and write after a restart.
     */
    private val pickTree =
        registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
            val deferred = pendingTree
            pendingTree = null
            if (uri != null) {
                runCatching {
                    contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                }
            }
            deferred?.complete(uri?.toString())
        }

    private suspend fun pickFolder(): String? {
        pendingTree?.complete(null)
        val deferred = CompletableDeferred<String?>()
        pendingTree = deferred
        pickTree.launch(null)
        return deferred.await()
    }

    private val pickDocument =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            val deferred = pendingPick
            val most = pickMost
            pendingPick = null
            // Off the main thread (the red team, 2026-10): a backup or a photo from a cloud provider is downloaded as
            // it is read, and on the main thread that was the system's "isn't responding".
            asking.launch(Dispatchers.IO) { deferred?.complete(uri?.let { readPicked(it, most) }) }
        }

    private var pendingScan: CompletableDeferred<QrScan>? = null

    /**
     * The camera, reading a deck's QR code (v1.3.7) or all the parts of a split one
     * (1.0.32): [ScanActivity], which asks for the camera itself the first time.
     * Refused, it comes back saying so.
     */
    private val scanCode =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val deferred = pendingScan
            pendingScan = null
            val text = result.data?.getStringExtra(ScanActivity.TEXT)
            deferred?.complete(
                when {
                    result.resultCode == RESULT_OK && text != null -> QrScan.Read(listOf(text))
                    result.data?.getBooleanExtra(ScanActivity.NO_CAMERA, false) == true -> QrScan.NoCamera
                    else -> QrScan.Cancelled
                },
            )
        }

    private val createDocument =
        registerForActivityResult(ActivityResultContracts.CreateDocument(MIME_TYPE)) { uri ->
            val deferred = pendingExport
            val here = pendingExportContent
            pendingExport = null
            pendingExportContent = null

            asking.launch(Dispatchers.IO) {
                // The activity that asked may be gone, and this one made for the answer: what it was to write was kept (B521).
                val kept = keptExport.take()
                val content = here ?: kept
                val ended = when {
                    uri == null -> Exported.PutAway
                    content == null -> Exported.Failed("the deck was lost while the file was chosen. Export it again")
                    else -> runCatching {
                        // "wt": some places keep the end of a longer old file unless they are asked to cut it (B509).
                        checkNotNull(contentResolver.openOutputStream(uri, "wt")).use { it.write(content.toByteArray()) }
                    }.fold({ Exported.Written }) { Exported.Failed(it.message) }
                }
                // The file is there by now, and empty. Where nobody waits for the answer, nobody else would say so.
                if (deferred == null && ended is Exported.Failed) {
                    withContext(Dispatchers.Main) {
                        Toast.makeText(this@MainActivity, "The file is empty: the export was cut short. Export the deck again.", Toast.LENGTH_LONG).show()
                    }
                }
                deferred?.complete(ended)
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        // Edge to edge, said out loud rather than inherited (targeting SDK 35+
        // forces it anyway); Neue pads itself against the system bars below.
        // Paper by default, so the bars' icons are dark.
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
        )

        // The last crash, kept by the process's handler (installed once, in MasterToolApplication), shown with a share
        // button instead of the app dying silently again.
        val crashFile = File(filesDir, MasterToolApplication.CRASH_FILE)
        val pendingCrash = crashFile.takeIf { it.exists() }?.readText()

        // Upright on a phone, lying down on a tablet, before the first frame: the stored
        // choice replaces it once the settings are read (v1.3.5).
        applyOrientation(null)

        com.kaiharimoto.neue.sync.SyncPlatform.attach(this) { pickFolder() }
        Platform.attach(
            this,
            picker = { types -> pick(types) },
            scanner = { scan() },
            camera = { photo() },
            permission = { permission(it) },
            // Ai at work out of sight (1.0.61): the foreground service keeps the answer alive when
            // another app comes up, and a notification says when it has answered.
            // The Application's own, never this activity's: Ai's work outlives it (2026-12, the review).
            work = (application as MasterToolApplication).aiWork,
            answer = (application as MasterToolApplication).aiAnswer,
            notice = (application as MasterToolApplication).remoteNotice,
            // "Lists and cards as of → A day" (1.1.8): Android's own date picker, not a field of dashes.
            dayPicker = { initial, dark -> pickDay(initial, dark) },
        )

        // A library found damaged and set aside, said before anything else is shown of the app.
        val database = getDatabasePath(DatabaseFactory.DATABASE_NAME)

        val app = application as MasterToolApplication
        // This activity is the one on screen: what the app asks of an activity is asked of it (2026-12, the activity leak).
        app.current = java.lang.ref.WeakReference(this)

        // Back is Esc (touch swarm, rec 2): one layer at a time, through the same chain
        // (`BackChain`). The callback is enabled only while there is something to
        // close, so with nothing open the system's own back — and its predictive
        // preview of going home — plays, rather than the app vanishing.
        onBackPressedDispatcher.addCallback(this, backCallback)

        // Taken once: Android opens the app again with the intent it was first opened with (B9).
        val waiting = HandedOver.waiting(
            opened = HandedOver(intent?.data?.toString(), intent?.action == com.kaiharimoto.neue.companion.OPEN_COMPANION),
            kept = savedInstanceState?.let { HandedOver(it.getString(WAITING_DECK), it.getBoolean(WAITING_COMPANION)) },
            fromRecents = (intent?.flags ?: 0) and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0,
        )
        incoming = waiting.deck?.let(Uri::parse)?.let(::readDeckFile)
        incomingFrom = waiting.deck
        companionAsked = waiting.companion

        setContent {
            var showCrash by remember { mutableStateOf(pendingCrash != null) }
            var damaged by remember { mutableStateOf(DamagedDatabase.untold(database)) }
            LaunchedEffect(Unit) { DamagedDatabase.aside.collect { if (it != null) damaged = it } }
            if (showCrash && pendingCrash != null) {
                // Raw primitives on purpose: if the crash lives in the theme or
                // font pipeline, this screen must not share its fate.
                CrashReportScreen(
                    trace = pendingCrash,
                    onShare = {
                        val send = Intent(Intent.ACTION_SEND).apply {
                            type = "text/plain"
                            putExtra(Intent.EXTRA_TEXT, pendingCrash)
                        }
                        startActivity(Intent.createChooser(send, "Share crash report"))
                    },
                    onDismiss = {
                        crashFile.delete()
                        showCrash = false
                    },
                )
            } else if (damaged != null) {
                // Over the app, whether it was found as this opened or on a launch that ended there (B519).
                val file = damaged!!
                val (title, said) = DamagedDatabase.words(file)
                PlainScreen(
                    title = title,
                    line = "Read this before you go on.",
                    body = said,
                    bodySize = 15.sp,
                    share = "SHARE THESE WORDS",
                    onShare = {
                        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, "$title\n\n$said")
                        startActivity(Intent.createChooser(send, title))
                    },
                    onDismiss = {
                        DamagedDatabase.told(database, file)
                        damaged = null
                    },
                )
            } else {
                // One set of holders a process, made the first time here, on the main thread, and reused by every activity
                // after — and only past the crash screen, which must stand when what crashed was making them.
                val h = remember {
                    app.holders {
                        makeHolders(app.deps, app.appScope) { scope ->
                            val device = Device(DesktopOs.ANDROID, has64Bit = Build.SUPPORTED_64_BIT_ABIS.isNotEmpty())
                            NeueUpdates(NeueUpdateChecker(GitHubReleaseApi(app.httpClient), Platform.version, DesktopOs.ANDROID, device = device), scope)
                        }
                    }
                }
                LaunchedEffect(h) {
                    h.updates.beforeInstaller = h::keepAll
                    if (companionAsked) {
                        companionAsked = false
                        h.neue.openCompanion()
                    }
                }
                SideEffect {
                    holders = h
                    h.neue.hardwareKeyboard = hasHardwareKeyboard(resources.configuration)
                }
                LaunchedEffect(h) {
                    androidx.compose.runtime.snapshotFlow { h.canGoBack() }.collect { backCallback.isEnabled = it }
                }
                // The Screen setting (v1.3.5): Portrait, Landscape or Auto, one tap from the bar's menu.
                // Present lies down whatever the setting (1.0.70): its slides are 16:9.
                val presenting = !h.neue.companionOpen && (h.neue.page == com.kaiharimoto.neue.Page.PRESENT || h.present.playing != null)
                LaunchedEffect(h.neue.ready, h.neue.prefs.orientation, presenting) {
                    if (h.neue.ready) applyOrientation(h.neue.prefs.orientation, presenting)
                }
                // Immersive mode is the system bars hidden, swiped back in from an edge.
                LaunchedEffect(h.neue.immersive) { showImmersive(h.neue.immersive) }
                // Deep zen is a picture to be looked at: the screen stays on for it (touch swarm,
                // rec 30), and the system's timeout returns when zen wakes or immersive ends.
                // A card shown full screen is looked at too (v1.3.6), and a presentation is talked over
                // for longer than any screen timeout (Present's audit, B9).
                val keepOn = keepsScreenOn(h)
                LaunchedEffect(keepOn) {
                    if (keepOn) {
                        window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    } else {
                        window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                    }
                }
                // Deep zen drifts slowly and is only looked at (1.0.92): on a 90 or 120 Hz screen it asks for 60,
                // half the work for a picture nobody can tell apart; everything else keeps the screen's own rate.
                val calm = h.neue.immersive && h.neue.zen == com.kaiharimoto.mastertool.core.motion.ZenPhase.DEEP && h.neue.showcase == null
                LaunchedEffect(calm) {
                    window.attributes = window.attributes.apply { preferredRefreshRate = if (calm) 60f else 0f }
                }
                // Keep the edge-to-edge strips in the active look, including Companion's independent
                // look and its dark standby screen, even if the underlying preference is Light.
                val look = h.neue.companionLook?.takeIf { h.neue.companionOpen }
                    ?: NuLook.of(h.neue.prefs.lookInForce { it == "material" })
                LaunchedEffect(look) {
                    val paper = look == NuLook.LIGHT
                    WindowCompat.getInsetsController(window, window.decorView).apply {
                        isAppearanceLightStatusBars = paper
                        isAppearanceLightNavigationBars = paper
                    }
                    window.decorView.setBackgroundColor(when (look) {
                        NuLook.LIGHT -> getColor(R.color.paper)
                        NuLook.DARK -> getColor(R.color.ink)
                        NuLook.MATERIAL -> MaterialLook.paper.toArgb()
                    })
                }
                // A deck opened from another app, once the builder is there to take it.
                LaunchedEffect(h) {
                    if (incoming != null) {
                        h.neue.page = Page.BUILDER
                        h.builder.importFromFile()
                    }
                }
                Box(
                    Modifier
                        .fillMaxSize()
                        // The system bars and a camera cutout, but not the soft keyboard: the
                        // search fields are at the top, and a window that shrank under the
                        // keyboard would re-fit the deck and move every card.
                        // Immersive keeps clear of the camera's cutout: without it the deck's outer cards and the bar a
                        // tap brings out stood under the punch-hole (the red team, 2026-10).
                        .windowInsetsPadding(if (h.neue.immersive) WindowInsets.displayCutout else WindowInsets.systemBars.union(WindowInsets.displayCutout)),
                ) {
                    NeueRoot(h)
                }
            }
        }
    }

    /** A keyboard cover or a paired keyboard came or went: key hints follow it (touch swarm, rec 16). */
    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        holders?.neue?.hardwareKeyboard = hasHardwareKeyboard(newConfig)
    }

    private fun hasHardwareKeyboard(config: android.content.res.Configuration) =
        config.keyboard == android.content.res.Configuration.KEYBOARD_QWERTY &&
            config.hardKeyboardHidden == android.content.res.Configuration.HARDKEYBOARDHIDDEN_NO

    /**
     * Leaving the app saves the deck (touch swarm, rec 5): a tablet is put down,
     * swiped away and killed in the background, and nothing warns you first.
     */
    override fun onStart() {
        super.onStart()
        // Back in sight: the "Ai answered" notice has done its job.
        AiWorkService.seen(this)
        // onStop let the screen sleep; whatever kept it awake keeps it awake again (B9): a presentation playing,
        // and (the red team, 2026-10) deep zen or a card shown full screen, which the effect does not set twice.
        holders?.let { h -> if (keepsScreenOn(h)) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
    }

    /**
     * Notifications, asked for once (Android 13), the first time Ai works: they say it is working
     * out of sight and when it has answered. The service runs whatever the answer.
     */
    internal fun askNotificationsOnce() {
        if (android.os.Build.VERSION.SDK_INT < 33) return
        val prefs = getSharedPreferences("neue.android", MODE_PRIVATE)
        if (prefs.getBoolean("askedNotifications", false)) return
        prefs.edit().putBoolean("askedNotifications", true).apply()
        asking.launch { permission(android.Manifest.permission.POST_NOTIFICATIONS) }
    }

    private val asking = Background.scope("the APK's asks", Dispatchers.Main)

    /** What keeps the screen on: deep zen, a card full screen, a presentation playing. */
    private fun keepsScreenOn(h: NeueHolders): Boolean =
        !h.neue.companionOpen && (h.neue.immersive && h.neue.zen == com.kaiharimoto.mastertool.core.motion.ZenPhase.DEEP ||
            h.neue.showcase != null || h.present.playing != null)

    /**
     * Going (2026-12, the activity leak): the app's static seams let go of this activity's closures, and its own scope of
     * asks ends — a finished activity is kept by nothing of the app's.
     */
    override fun onDestroy() {
        Platform.detach(this)
        com.kaiharimoto.neue.sync.SyncPlatform.detach(this)
        asking.cancel()
        // An ask still open ends with this activity (2026-12, the review): its answer can never come, and its waiter — now on
        // the app's scope — would wait for ever, keeping this activity.
        pendingImport?.complete(null)
        pendingExport?.complete(Exported.PutAway)
        pendingExportContent = null
        pendingPick?.complete(null)
        pendingTree?.complete(null)
        pendingScan?.complete(QrScan.Cancelled)
        pendingPermission?.complete(false)
        pendingPhoto?.complete(false)
        pendingDay?.complete(null)
        // The double-tap held for a late second tap is a closure over this window (2026-12, the activity leak).
        com.kaiharimoto.neue.builder.LateTap.clear()
        val app = application as MasterToolApplication
        // A newer activity may already be on screen (Android starts it before this one ends): then the holders already hold
        // its window's focus and haptics, never this one's, and are left alone.
        val newer = app.current?.get()?.takeIf { it !== this }
        if (app.current?.get() === this) app.current = null
        if (newer == null) holders?.windowGone()
        holders = null
        super.onDestroy()
    }

    /** What was handed over and not taken yet, for the activity made again in this one's place (B9). */
    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(WAITING_DECK, incomingFrom.takeIf { incoming != null })
        outState.putBoolean(WAITING_COMPANION, companionAsked)
    }

    override fun onStop() {
        super.onStop()
        window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        holders?.keepAll()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.action == com.kaiharimoto.neue.companion.OPEN_COMPANION) {
            holders?.neue?.openCompanion() ?: run { companionAsked = true }
            return
        }
        // Back from signing in to a cloud (sync, 1.0.68): the app is in front again, and that is all.
        if (intent.data?.scheme == "neuemastertool") return
        val file = intent.data?.let(::readDeckFile) ?: return
        incoming = file
        incomingFrom = intent.data?.toString()
        holders?.let { h ->
            h.neue.page = Page.BUILDER
            h.builder.importFromFile()
        }
    }

    /**
     * A hardware keyboard's keys go to Neue's key table first, as a window's do on
     * the desktop (`Window(onPreviewKeyEvent = …)`), whatever has focus.
     */
    override fun dispatchKeyEvent(event: android.view.KeyEvent): Boolean {
        val h = holders
        // Back, while Neue has something open, is Neue's chain's (touch swarm, rec 2). With a
        // keyboard attached a control can hold focus, and Compose spends a Back on clearing
        // that focus: the help, a menu or the viewer stayed open under a pressed Back.
        // Android 16 sends no key for Back but the end of a press that put the keyboard away: [backCallback] hears the rest. An end
        // whose beginning went elsewhere is no press of the app's (the walk of 25 December: it closed the page under the keyboard too).
        if (event.keyCode == android.view.KeyEvent.KEYCODE_BACK) {
            val whole = backDown
            backDown = event.action == android.view.KeyEvent.ACTION_DOWN
            if (event.action == android.view.KeyEvent.ACTION_UP && !whole) return true
        }
        if (h != null && event.keyCode == android.view.KeyEvent.KEYCODE_BACK && h.canGoBack()) {
            if (event.action == android.view.KeyEvent.ACTION_UP && !event.isCanceled) h.back()
            return true
        }
        if (h != null && h.onKey(KeyEvent(event))) return true
        return super.dispatchKeyEvent(event)
    }

    /**
     * Which way the screen may turn (v1.3.5): the stored `ScreenOrientation`, else the
     * device's default — a phone (smallest width under 600dp) upright, a tablet lying
     * down. Each respects the rotation lock: the user-flavoured orientations do.
     */
    private fun applyOrientation(stored: String?, landscape: Boolean = false) {
        val form = com.kaiharimoto.mastertool.core.layout.FormFactor.ofSmallestWidth(
            resources.configuration.smallestScreenWidthDp.toFloat(),
            touch = true,
        )
        requestedOrientation = when (com.kaiharimoto.mastertool.core.layout.ScreenOrientation.resolve(stored, form, landscape)) {
            com.kaiharimoto.mastertool.core.layout.ScreenOrientation.PORTRAIT -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT
            com.kaiharimoto.mastertool.core.layout.ScreenOrientation.LANDSCAPE -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE
            com.kaiharimoto.mastertool.core.layout.ScreenOrientation.AUTO -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_FULL_USER
        }
    }

    private fun showImmersive(on: Boolean) {
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        if (on) {
            controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            controller.show(WindowInsetsCompat.Type.systemBars())
        }
    }

    // ---- DeckFileAccess ----------------------------------------------------

    override suspend fun importDeck(): ImportedFile? {
        // A file handed over by another app is the answer the first time it is asked.
        incoming?.let { file ->
            incoming = null
            return file
        }
        // Only one picker may be open at a time; abandon any previous request.
        pendingImport?.complete(null)

        val deferred = CompletableDeferred<ImportedFile?>()
        pendingImport = deferred
        // .ydk has no registered MIME type, so the picker has to allow anything.
        openDocument.launch(arrayOf("*/*"))
        return deferred.await()
    }

    override suspend fun exportDeck(suggestedName: String, content: String): Exported {
        pendingExport?.complete(Exported.PutAway)

        val deferred = CompletableDeferred<Exported>()
        pendingExport = deferred
        pendingExportContent = content
        withContext(Dispatchers.IO) { keptExport.keep(content) }
        createDocument.launch(suggestedName)
        return deferred.await()
    }

    override suspend fun shareDeck(suggestedName: String, content: String) {
        val uri = withContext(Dispatchers.IO) {
            val file = sharedFile(File(cacheDir, "shared"), suggestedName).apply { writeText(content) }
            FileProvider.getUriForFile(this@MainActivity, "$packageName.fileprovider", file)
        }

        val intent = Intent(Intent.ACTION_SEND).apply {
            type = MIME_TYPE
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TITLE, suggestedName)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        startActivity(Intent.createChooser(intent, "Share deck"))
    }

    /** Neue's file picker (a picture for a card): the system's document picker. */
    private suspend fun pick(types: Array<String>): PickedFile? {
        pendingPick?.complete(null)
        val deferred = CompletableDeferred<PickedFile?>()
        pendingPick = deferred
        pickMost = if (types.all { it.startsWith("image/") }) HandedFile.PICTURE else HandedFile.ANY
        pickDocument.launch(types)
        return deferred.await()
    }

    private var pendingPermission: CompletableDeferred<Boolean>? = null

    private val askPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            val deferred = pendingPermission
            pendingPermission = null
            deferred?.complete(granted)
        }

    /** A runtime permission, asked for when it is not held yet (1.0.55: the camera; 1.0.57: the microphone). */
    private suspend fun permission(name: String): Boolean {
        if (androidx.core.content.ContextCompat.checkSelfPermission(this, name) == android.content.pm.PackageManager.PERMISSION_GRANTED) return true
        pendingPermission?.complete(false)
        val deferred = CompletableDeferred<Boolean>()
        pendingPermission = deferred
        runCatching { askPermission.launch(name) }.onFailure {
            pendingPermission = null
            return false
        }
        return deferred.await()
    }

    private var pendingPhoto: CompletableDeferred<Boolean>? = null

    private val takePicture =
        registerForActivityResult(ActivityResultContracts.TakePicture()) { taken ->
            val deferred = pendingPhoto
            pendingPhoto = null
            deferred?.complete(taken)
        }

    /**
     * A photo for Ai to see (1.0.55), taken with the device's own camera app into the cache's
     * `shared/` folder, turned upright by its EXIF orientation. The camera permission comes with
     * the QR scanner, so it is asked for first: holding it undeclared-but-refused makes the
     * camera app's intent throw.
     */
    private suspend fun photo(): PickedFile? {
        if (!permission(android.Manifest.permission.CAMERA)) {
            // Android asks no more once it was refused for good: without a word, Photo would do nothing at all (B791).
            holders?.neue?.note = com.kaiharimoto.neue.Note("The camera could not be opened. Allow it in the app's settings")
            return null
        }
        val file = java.io.File(cacheDir, "shared/photo-${System.currentTimeMillis()}.jpg").apply { parentFile?.mkdirs() }
        val uri = androidx.core.content.FileProvider.getUriForFile(this, "$packageName.fileprovider", file)
        pendingPhoto?.complete(false)
        val deferred = CompletableDeferred<Boolean>()
        pendingPhoto = deferred
        runCatching { takePicture.launch(uri) }.onFailure {
            pendingPhoto = null
            return null
        }
        val taken = deferred.await()
        return try {
            if (taken && file.length() > 0) PickedFile("photo.jpg", upright(file)) else null
        } finally {
            file.delete()
        }
    }

    /**
     * Android's own date picker (1.1.8, the 1.1.2 design review, finding 6, kai's choice), in paper or ink to match the
     * app (`Theme.MasterTool.Day*`: the dialog's accent is ink on paper, paper on ink). Opens on [initial] or today; the
     * day chosen as `yyyy-MM-dd`, or null when it is put away. OK fires the date before the dismiss, so the first
     * completion is the answer.
     */
    private var pendingDay: CompletableDeferred<String?>? = null

    private suspend fun pickDay(initial: String?, dark: Boolean): String? = withContext(Dispatchers.Main) {
        val start = initial?.let { runCatching { java.time.LocalDate.parse(it) }.getOrNull() } ?: java.time.LocalDate.now()
        val chosen = CompletableDeferred<String?>()
        pendingDay?.complete(null)
        pendingDay = chosen
        val dialog = android.app.DatePickerDialog(
            this@MainActivity,
            if (dark) R.style.Theme_MasterTool_DayInk else R.style.Theme_MasterTool_DayPaper,
            { _, year, month, day -> chosen.complete(java.time.LocalDate.of(year, month + 1, day).toString()) },
            start.year,
            start.monthValue - 1,
            start.dayOfMonth,
        )
        dialog.setOnDismissListener { chosen.complete(null) }
        dialog.show()
        try {
            chosen.await()
        } finally {
            if (dialog.isShowing) dialog.dismiss()
        }
    }

    /**
     * A camera's JPEG, turned as its EXIF says it was held; the bytes as they are when it needs no turn. Read off the main
     * thread, and no larger than [MAX_PICTURE_SIDE] before it is turned (the red team, 2026-10): a 50-megapixel photo was
     * decoded whole and copied whole to turn it, on the main thread, and could close the app for its memory.
     */
    private suspend fun upright(file: java.io.File): ByteArray = withContext(Dispatchers.IO) {
        val bytes = file.readBytes()
        val degrees = runCatching {
            when (android.media.ExifInterface(file.absolutePath).getAttributeInt(android.media.ExifInterface.TAG_ORIENTATION, 1)) {
                android.media.ExifInterface.ORIENTATION_ROTATE_90 -> 90f
                android.media.ExifInterface.ORIENTATION_ROTATE_180 -> 180f
                android.media.ExifInterface.ORIENTATION_ROTATE_270 -> 270f
                else -> 0f
            }
        }.getOrDefault(0f)
        if (degrees == 0f) {
            bytes
        } else {
            runCatching {
                val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
                android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
                var sample = 1
                while (maxOf(bounds.outWidth, bounds.outHeight) / sample > MAX_PICTURE_SIDE) sample *= 2
                val options = android.graphics.BitmapFactory.Options().apply { inSampleSize = sample }
                val bitmap = android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
                if (bitmap == null) {
                    bytes
                } else {
                    val turned = android.graphics.Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, android.graphics.Matrix().apply { postRotate(degrees) }, true)
                    try {
                        java.io.ByteArrayOutputStream().also { turned.compress(android.graphics.Bitmap.CompressFormat.JPEG, 90, it) }.toByteArray()
                    } finally {
                        if (turned !== bitmap) turned.recycle()
                        bitmap.recycle()
                    }
                }
            }.getOrDefault(bytes)
        }
    }

    /** A deck's QR code, off another screen: the desk's Export → QR code, or anyone's `ydke://` code. */
    private suspend fun scan(): QrScan {
        pendingScan?.complete(QrScan.Cancelled)
        val deferred = CompletableDeferred<QrScan>()
        pendingScan = deferred
        runCatching { scanCode.launch(Intent(this, ScanActivity::class.java)) }.onFailure {
            pendingScan = null
            return QrScan.NoCamera
        }
        return deferred.await()
    }

    // ---- helpers -----------------------------------------------------------

    private fun readDeckFile(uri: Uri): ImportedFile? = runCatching {
        val name = displayName(uri) ?: "deck.ydk"
        val bytes = handed(uri, HandedFile.DECK) ?: return null
        // As words it is twice as large, and may be more than this device has.
        val content = try { DeckFile.text(bytes) } catch (e: OutOfMemoryError) { tooLarge(HandedFile.ANY); return null }
        ImportedFile(name, content)
    }.getOrNull()

    private fun readPicked(uri: Uri, most: Long): PickedFile? = runCatching {
        val name = displayName(uri) ?: "picture.${contentResolver.getType(uri)?.substringAfter('/') ?: "jpg"}"
        PickedFile(name, handed(uri, most) ?: return null)
    }.getOrNull()

    private fun displayName(uri: Uri): String? =
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }

    private companion object {
        const val MIME_TYPE = "text/plain"

        /** Where the deck that waits to be taken is, and whether the companion waits to be opened. */
        const val WAITING_DECK = "waiting-deck"
        const val WAITING_COMPANION = "waiting-companion"
    }
}

package com.kaiharimoto.mastertool

import com.kaiharimoto.mastertool.core.files.KeyScrub
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.EnglishFormats
import android.app.Application
import android.content.res.Configuration
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.neue.platform.UnreadDocuments
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.perf.copyAtCrash
import io.ktor.client.HttpClient
import androidx.compose.ui.platform.AndroidUiDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.plus
import java.lang.ref.WeakReference
import java.util.UUID
import java.util.TimeZone

/**
 * Builds the object graph once per process.
 *
 * The database and HTTP client are expensive to create and cheap to keep, so
 * they live for as long as the app does rather than per-Activity.
 */
class MasterToolApplication : Application() {

    lateinit var httpClient: HttpClient
        private set

    lateinit var cardRepository: CardRepository
        private set

    lateinit var deckRepository: DeckRepository
        private set

    lateinit var preferencesRepository: PreferencesRepository
        private set

    lateinit var updateChecker: UpdateChecker
        private set

    /** Android puts the system's language back over [EnglishFormats] each time anything of its settings changes. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        EnglishFormats.keep()
    }

    override fun onCreate() {
        super.onCreate()
        EnglishFormats.keep()

        // A crash on a tablet with no adb is a crash nobody can read: any uncaught exception is kept, and the next launch
        // shows it (MainActivity) with a share button. Installed once, here, for the process — never per activity: each
        // activity's handler captured that activity and chained the last one, so every activity ever made stayed alive
        // from a system class (2026-12, the heap dump after the emulator walks: Thread.defaultUncaughtExceptionHandler →
        // MainActivity's handler → the activity → the previous handler → …). It captures only the file.
        val crashFile = java.io.File(filesDir, CRASH_FILE)
        val previousHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { crashFile.writeText(systemLine() + "\n\n" + KeyScrub.whole(error.stackTraceToString())) }
            // Kept in the crash journal too (Phase K, `K.md` §3½), under the app's files, as the desk keeps it under its data.
            runCatching {
                val version = runCatching { packageManager.getPackageInfo(packageName, 0).versionName }.getOrNull() ?: "0.0.0-dev"
                CrashJournalWriter.caught(filesDir, error, version, systemLine(), "", emptyList())
            }
            // The deck nobody saved, beside the library (B996): the next start offers it. Two seconds at most, and nothing thrown.
            holders?.copyAtCrash()
            previousHandler?.uncaughtException(thread, error)
        }

        val database = DatabaseFactory.create(AndroidDatabaseDriverFactory(this))
        httpClient = HttpClientFactory.create()

        cardRepository = CardRepository(
            database = database,
            api = YgoProDeckApi(httpClient),
            clock = System::currentTimeMillis,
            ioDispatcher = Dispatchers.IO,
        )
        deckRepository = DeckRepository(
            database = database,
            clock = System::currentTimeMillis,
            ioDispatcher = Dispatchers.IO,
            unread = UnreadDocuments,
        )
        preferencesRepository = PreferencesRepository(
            database = database,
            ioDispatcher = Dispatchers.IO,
            unread = UnreadDocuments,
        )
        updateChecker = UpdateChecker(
            api = GitHubReleaseApi(httpClient),
            currentVersionName = appVersionName(),
        )
    }

    /**
     * The activity on screen now, weakly (2026-12, the activity leak): what the app does through an activity — the
     * Storage Access Framework's pickers, the installer — is asked of it, never of one captured when the holders were made.
     * Set in its `onCreate`, cleared in its `onDestroy`.
     */
    internal var current: WeakReference<MainActivity>? = null

    /**
     * The app's own lifetime, as the desk's `NeueEffects` is outside its windows: the holders' scope. On Compose's own main
     * dispatcher, whose context carries the Choreographer's frame clock, as the composition's scope the holders had before
     * did — work launched there may wait for a frame.
     */
    internal val appScope: CoroutineScope
        get() = scope ?: (Background.scope("the app", Dispatchers.Main) + AndroidUiDispatcher.Main).also { scope = it }

    private var scope: CoroutineScope? = null

    /** What Neue is given, once a process: the activity-backed parts reach whichever activity is current. */
    internal val deps: AppDependencies by lazy {
        AppDependencies(
            cardRepository = cardRepository,
            deckRepository = deckRepository,
            preferencesRepository = preferencesRepository,
            fileAccess = CurrentFileAccess(this),
            updateChecker = updateChecker,
            updater = AndroidAppUpdater(this, httpClient),
            newDeckId = { UUID.randomUUID().toString() },
            now = System::currentTimeMillis,
            offsetAt = { TimeZone.getDefault().getOffset(it).toLong() },
            imageCacheDir = cacheDir.resolve("card_art").absolutePath,
        )
    }

    private var holders: NeueHolders? = null

    /**
     * Ai at work out of sight (1.0.61) and its "Ai answered", built from the Application (2026-12, the review): Ai's work runs
     * on its own scope and outlives any activity, so what it calls to start and stop its foreground service must too — a
     * closure over an activity, let go when it ended, left the service and its wake lock running and the answer unsaid.
     * Only asking for the notification permission needs an activity: the one on screen, if any.
     */
    internal val aiWork: (Boolean, String, String) -> Unit = { on, title, line ->
        AiWorkService.set(this, on, title, line)
        if (on) current?.get()?.takeUnless { it.isDestroyed }?.askNotificationsOnce()
    }

    /** The paired desk's notices (2026-12): posted whatever is on screen, since the remote that would show them is closed. */
    internal val remoteNotice: (String, String, String) -> Unit = { key, _, _ -> AiWorkService.remote(this, key) }

    /** "Ai answered", posted only while no activity of the app is in sight. */
    internal val aiAnswer: (String, String) -> Unit = { title, line ->
        val shown = current?.get()?.takeUnless { it.isDestroyed }
        if (shown == null || !shown.lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.STARTED)) {
            AiWorkService.answered(this, title, line)
        }
    }

    /**
     * Neue's state, once a process (2026-12, the activity leak): made by [make] at the first activity's `onCreate`, on the main
     * thread, and handed to every activity after — never one set per activity, which kept each activity alive through its
     * set's app-lifetime work. Process death starts afresh, as before.
     */
    internal fun holders(make: () -> NeueHolders): NeueHolders {
        asked++
        return holders ?: make().also { holders = it }
    }

    /**
     * How many times an activity has asked for the holders, for the emulator walk: the crash screen must stand without
     * asking, since what crashed may be in making them (the reviewer, 2026-12).
     */
    internal var asked = 0
        private set

    /**
     * A cold start for the emulator walk, which never restarts its process between walks: the holders and their scope let
     * go, so the next activity makes them afresh and reads the database as a launch does. Main thread only; refused while an
     * activity is alive, whose holders are in use. Never called by the app. The dropped holders' own app-lifetime scopes
     * (Ai's, the pool's, sync's) are not stopped — nothing ends them, since in the app they live as long as the process — so
     * the walk's memory climbs from walk to walk; the walk's reading of the leak is the live activities, not the memory.
     */
    internal fun dropHoldersForTest() {
        check(current?.get()?.isDestroyed != false) { "an activity is alive: its holders are in use" }
        holders = null
        scope?.cancel()
        scope = null
    }

    /** The device in a line, for the crash report: Neue's own when it is attached, else Android's alone. */
    private fun systemLine(): String = runCatching { com.kaiharimoto.neue.platform.Platform.systemLine() }.getOrNull()
        ?: "Neue Master Tool · Android ${android.os.Build.VERSION.RELEASE} (API ${android.os.Build.VERSION.SDK_INT}) · ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}"

    companion object {
        /** Where an uncaught exception is kept for the next launch to show. */
        const val CRASH_FILE = "last-crash.txt"
    }
}

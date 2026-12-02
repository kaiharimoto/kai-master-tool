package com.kaiharimoto.mastertool

import android.app.Application
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import io.ktor.client.HttpClient
import kotlinx.coroutines.Dispatchers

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

    override fun onCreate() {
        super.onCreate()

        // A crash on a tablet with no adb is a crash nobody can read: any uncaught exception is kept, and the next launch
        // shows it (MainActivity) with a share button. Installed once, here, for the process — never per activity: each
        // activity's handler captured that activity and chained the last one, so every activity ever made stayed alive
        // from a system class (2026-12, the heap dump after the emulator walks: Thread.defaultUncaughtExceptionHandler →
        // MainActivity's handler → the activity → the previous handler → …). It captures only the file.
        val crashFile = java.io.File(filesDir, CRASH_FILE)
        val previousHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { crashFile.writeText(systemLine() + "\n\n" + error.stackTraceToString()) }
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
        )
        preferencesRepository = PreferencesRepository(
            database = database,
            ioDispatcher = Dispatchers.IO,
        )
        updateChecker = UpdateChecker(
            api = GitHubReleaseApi(httpClient),
            currentVersionName = appVersionName(),
        )
    }

    /** The device in a line, for the crash report: Neue's own when it is attached, else Android's alone. */
    private fun systemLine(): String = runCatching { com.kaiharimoto.neue.platform.Platform.systemLine() }.getOrNull()
        ?: "Neue Master Tool · Android ${android.os.Build.VERSION.RELEASE} (API ${android.os.Build.VERSION.SDK_INT}) · ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}"

    companion object {
        /** Where an uncaught exception is kept for the next launch to show. */
        const val CRASH_FILE = "last-crash.txt"
    }
}

package com.kaiharimoto.mastertool

import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.update.AppUpdater
import com.kaiharimoto.mastertool.ui.update.InstallOutcome
import com.kaiharimoto.neue.platform.Platform
import io.ktor.client.HttpClient

/**
 * The deck files' pickers and the share sheet, asked of the activity on screen now (2026-12, the activity leak): the
 * holders outlive every activity, so they hold this, never an activity. With none on screen, nothing is picked.
 */
internal class CurrentFileAccess(private val app: MasterToolApplication) : DeckFileAccess {
    private val activity: MainActivity? get() = app.current?.get()?.takeUnless { it.isDestroyed }

    override suspend fun importDeck(): ImportedFile? = activity?.importDeck()

    override suspend fun exportDeck(suggestedName: String, content: String): Boolean = activity?.exportDeck(suggestedName, content) ?: false

    override suspend fun shareDeck(suggestedName: String, content: String) {
        activity?.shareDeck(suggestedName, content)
    }
}

/**
 * Updating in place, through the activity on screen now (2026-12, the activity leak): the installer and its permission are
 * an activity's to start. With none on screen, it says so rather than keep one.
 */
internal class CurrentUpdater(private val app: MasterToolApplication, private val client: HttpClient) : AppUpdater {
    private val activity: MainActivity? get() = app.current?.get()?.takeUnless { it.isDestroyed }

    override val currentVersionName: String
        get() = app.appVersionName()

    override val canInstallInPlace: Boolean = true

    override suspend fun downloadAndInstall(release: Release, onProgress: (Float?) -> Unit): InstallOutcome {
        val a = activity ?: return InstallOutcome.Failed("Open the app to install the update.")
        return AndroidAppUpdater(a, client).downloadAndInstall(release, onProgress)
    }

    override fun openReleasePage(url: String) {
        val a = activity
        if (a != null) AndroidAppUpdater(a, client).openReleasePage(url) else Platform.browse(url)
    }
}

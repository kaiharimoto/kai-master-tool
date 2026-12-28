package com.kaiharimoto.neue.update

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.neue.platform.DiagnosticLog
import java.net.SocketException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import javax.net.ssl.SSLException
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.NeueUpdate
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.kaiharimoto.mastertool.core.update.NeueUpdateStatus
import com.kaiharimoto.mastertool.core.update.NewBuild
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.ReleaseAsset
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.downloadDir
import com.kaiharimoto.neue.platform.handOffInstaller
import com.kaiharimoto.neue.platform.httpDownload
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.security.MessageDigest

/**
 * Updates from GitHub, the way the tablet gets them: ask on launch, say so in
 * the title bar when there is something newer, and on a click download it and
 * hand it to the installer.
 *
 * - **Windows** installs in place. The MSI is per-user (see `build.gradle.kts`),
 *   so `msiexec` needs no administrator; a small script waits for it to finish
 *   and starts the new build, and this one quits so its files can be replaced.
 * - **macOS** opens the downloaded disk image. Replacing a running app bundle
 *   from inside itself is what Gatekeeper exists to stop.
 * - **Linux** hands the `.deb` to the desktop's package installer.
 */
class NeueUpdates(
    private val checker: NeueUpdateChecker,
    private val scope: CoroutineScope,
) {
    var checking by mutableStateOf(false)
        private set
    var available by mutableStateOf<NeueUpdate?>(null)
        private set
    var dialogOpen by mutableStateOf(false)
    var downloading by mutableStateOf(false)
        private set
    var progress by mutableStateOf<Float?>(null)
        private set
    /** One line for Settings: the last answer from GitHub. */
    var status by mutableStateOf("Not checked yet")
        private set
    /** A line for a toast, consumed once shown. */
    var message by mutableStateOf<String?>(null)

    /**
     * Everything unsaved kept, set where the system ends the app for the new version without a word: Android does it from a
     * prompt that stands over the app, which is then never told that it is out of sight.
     */
    var beforeInstaller: () -> Unit = {}

    /** [installer] handed on by [hand] once what is unsaved is on its way to the disk; what the person is to be told, if anything. */
    internal fun handOn(installer: File, hand: (File) -> String? = ::handOffInstaller): String? {
        // One that fails is no reason to keep somebody from the new version.
        runCatching { beforeInstaller() }.onFailure { DiagnosticLog.event("before the installer: not everything was kept (${it::class.simpleName})") }
        return hand(installer)
    }

    /** Asks GitHub now and waits for the answer (Claude at your desk's `desk_update`); the title bar learns it too. */
    suspend fun checkNow(): NeueUpdateStatus {
        val result = checker.check()
        if (result is NeueUpdateStatus.Available) {
            available = result.update
            status = "${result.update.versionName} is available"
        } else if (result == NeueUpdateStatus.UpToDate) {
            available = null
            status = "Up to date"
        } else if (result is NeueUpdateStatus.CannotRun) {
            available = null
            status = result.words
        }
        return result
    }

    /** This machine's installer of [version], from its release: the way back when none was kept. */
    suspend fun installerOf(version: String) = checker.installerOf(version)

    /** [asset] downloaded to [target] (off the frame thread) and checked, its progress shown as an install's is. */
    fun fetch(asset: ReleaseAsset, target: File): File = download(asset, target)

    fun check(userInitiated: Boolean) {
        if (checking) return
        scope.launch {
            checking = true
            when (val result = checker.check()) {
                is NeueUpdateStatus.Available -> {
                    available = result.update
                    status = "${result.update.versionName} is available"
                    if (userInitiated) dialogOpen = true
                }
                NeueUpdateStatus.UpToDate -> {
                    available = null
                    status = "Up to date"
                    if (userInitiated) message = "Up to date"
                }
                is NeueUpdateStatus.CannotRun -> {
                    available = null
                    status = result.words
                    if (userInitiated) message = result.words
                }
                is NeueUpdateStatus.Failed -> {
                    status = "Could not check · ${result.message}"
                    if (userInitiated) message = "Update check failed: ${result.message}"
                }
            }
            checking = false
        }
    }

    /**
     * The update dialog opened on [update] without asking GitHub: how the studio draws it
     * and the emulator walk proves its Install button is on a phone's screen (v1.3.5).
     */
    fun offer(update: NeueUpdate) {
        available = update
        dialogOpen = true
    }

    /** A made-up release with a page of notes, for [offer]. */
    fun sample(): NeueUpdate {
        val asset = ReleaseAsset("kai-master-tool-9.9.9.apk", "https://example.invalid/app.apk", 40_000_000)
        val notes = (1..24).joinToString("\n") { "- Line $it of the notes, long enough to wrap on a phone held upright." }
        val release = Release("9.9.9", "v9.9.9", notes, asset.url, asset.sizeBytes, "https://example.invalid", false, listOf(asset))
        return NeueUpdate("9.9.9", release, asset)
    }

    fun openReleasePage() {
        available?.release?.htmlUrl?.let(Platform::browse)
    }

    fun install() {
        val update = available ?: return
        val asset = update.installer
        if (asset == null) {
            openReleasePage()
            return
        }
        if (downloading) return
        scope.launch {
            downloading = true
            progress = null
            val file = runCatching {
                withContext(Dispatchers.IO) {
                    if (toldNoWayBack != update.versionName) keepOwn(update.versionName)
                    download(asset, File(downloadDir, asset.name))
                }
            }.getOrElse { error ->
                downloading = false
                if (error is NoWayBack) toldNoWayBack = update.versionName
                message = if (error is NoWayBack) error.message else "Download failed: ${downloadSaid(asset.url, error)}"
                return@launch
            }
            downloading = false
            runCatching { handOn(file)?.let { message = it } }.onFailure { message = "Could not start the installer: ${it.message}" }
        }
    }

    /** There is no installer of [version] left to go back with. */
    internal class NoWayBack(version: String) :
        IllegalStateException("There is no installer of $version left to go back with. Press the button again to go on without one.")

    /** The version the person was told they cannot come back from: pressed again for it, the update goes on. */
    private var toldNoWayBack: String? = null

    /**
     * The installer of the version running now, kept in `<data>/updates/` before the step onto the new build ([NewBuild]): what a
     * person goes back with. None on Android, which never installs an older version over a newer one. Where it cannot be kept
     * the update stops here: a full disk or no network passes. Where GitHub has none any more it is a [NoWayBack], and the person
     * may go on without one.
     */
    internal suspend fun keepOwn(
        versionName: String,
        current: String = Platform.version,
        os: DesktopOs = Platform.os,
        folder: File = File(Platform.dataDir, Unattended.UPDATES),
    ) {
        if (os == DesktopOs.ANDROID || !NewBuild.begins(current, versionName)) return
        val kept = File(folder, Unattended.keptName(current, os.extension))
        if (kept.isFile) return
        val why = runCatching {
            val mine = installerOf(current).getOrThrow()?.takeIf { it.sha256 != null } ?: throw NoWayBack(current)
            if (!folder.isDirectory && !folder.mkdirs()) error("no folder at $folder")
            download(mine, kept)
        }.exceptionOrNull() ?: return
        if (why is CancellationException || why is NoWayBack) throw why
        error("the installer of $current could not be kept to go back to (${why.message})")
    }

    /** Nothing takes [target]'s place but the very bytes GitHub published. */
    private fun download(asset: ReleaseAsset, target: File): File {
        val partial = File(target.path + ".part")
        val status = httpDownload(asset.url, partial, mapOf("Accept" to "application/octet-stream"), timeoutSeconds = 600, expected = asset.sizeBytes) { progress = it }
        if (status !in 200..299) {
            partial.delete()
            error("GitHub returned $status")
        }
        asset.problem(sha256Of(partial))?.let { why -> partial.delete(); error(why) }
        runCatching { WholeFiles.place(partial, target) }.onFailure { error("Could not write ${target.name}") }
        return target
    }

    private fun sha256Of(file: File): String {
        val sum = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val chunk = ByteArray(256 * 1024)
            while (true) {
                val n = input.read(chunk)
                if (n < 0) break
                sum.update(chunk, 0, n)
            }
        }
        return sum.digest().joinToString("") { "%02x".format(it) }
    }
}

/** Why [url] was not downloaded: a network that is away in words (B1011); the disk's reasons and the app's own as they are. */
internal fun downloadSaid(url: String, why: Throwable): String {
    val network = why is SocketException || why is UnknownHostException || why is SocketTimeoutException || why is SSLException
    val said = why.message ?: why::class.simpleName
    return if (network) Unreachable.say(url, said, why::class.simpleName) else said.orEmpty()
}

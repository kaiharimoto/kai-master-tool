package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.perf.restartBlockers
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.update.AppVersion
import com.kaiharimoto.mastertool.core.update.NeueUpdateStatus
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.ReleaseNotesFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.async.Background
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import java.io.File

/**
 * Unattended (Phase K, K.2b, `K.md` §3½): `desk_update` — says first what it would install and whether there is a way back,
 * installs only with `confirm: true`, waits for running work or refuses with it unless `force` — and `desk_restart`; and, at
 * every launch, the update log's "started" line and the crash rule that puts the build before back.
 */
class OperatorUnattended(private val h: NeueHolders) {

    /** What runs now that a restart would cut: the app's one list (`perf/AppWork`), which the memory guard asks too. */
    suspend fun busy(): List<String> = withContext(Dispatchers.Main) { h.restartBlockers() }

    /** Waits up to [input]'s `wait_minutes` for [busy] to empty; what still runs, or nothing. */
    private suspend fun settle(input: JsonObject): List<String> {
        if ((input["force"] as? JsonPrimitive)?.booleanOrNull == true) return emptyList()
        val minutes = (ToolArgs.int(input, "wait_minutes") ?: 0).coerceIn(0, MAX_WAIT_MINUTES)
        val until = System.currentTimeMillis() + minutes * 60_000L
        var now = busy()
        // not ambient: desk_update waits for the app's work to end, at most the minutes Claude asked for
        while (now.isNotEmpty() && System.currentTimeMillis() < until) {
            delay(POLL_MS)
            now = busy()
        }
        return now
    }

    private val updates: File get() = File(Platform.dataDir, Unattended.UPDATES)
    private val log: File get() = updateLog(Platform.dataDir)
    private val alive: File get() = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorCenter.ALIVE)

    suspend fun update(input: JsonObject): Operated {
        val confirm = (input["confirm"] as? JsonPrimitive)?.booleanOrNull == true
        val current = Platform.version
        val last = Unattended.last(log.takeIf { it.isFile }?.readText())?.let { "Last update: ${it.line}" } ?: "No update by Claude yet."
        val status = h.updates.checkNow()
        val update = when (status) {
            is NeueUpdateStatus.Failed -> return Operated("Could not ask GitHub: ${status.message}. $last", true)
            NeueUpdateStatus.UpToDate -> return Operated("Up to date: $current is the newest neue-v release for this computer. $last")
            is NeueUpdateStatus.CannotRun -> return Operated("Not offered here. ${status.words} $last")
            is NeueUpdateStatus.Available -> status.update
        }
        val asset = update.installer ?: return Operated("${update.versionName} is out, but has no installer for this computer. $last", true)
        val ext = DeskLaunch.extension
        val kept = File(updates, Unattended.keptName(current, ext))
        val way = when {
            kept.isFile -> "Way back: the installer of $current kept in updates/${kept.name}."
            else -> "Way back: the installer of $current is not kept yet; it is fetched from its release first, and the update stops if it cannot be."
        }
        val what = "Would install ${update.versionName} (${asset.name}, ${asset.sizeBytes / 1_000_000} MB) over $current. " +
            "Its first start has ${Unattended.ALIVE_SECONDS} s to say it is alive, or $current is put back; three crashes within an hour of it put $current back too. $way"
        // A schema change on the way (the review): the way back puts the build back, never the database, and a build only
        // migrates up — so the preview says so, and installing needs force.
        val notes = ReleaseNotesFile.read(Platform.dataDir) + (update.versionName to update.release.notes)
        val schema = Unattended.schemaChanges(notes, current, update.versionName)
        val schemaWords = if (schema.isEmpty()) "" else "\nThe database changes on the way (" +
            schema.joinToString("; ") { (v, line) -> "$v: ${line.trimStart('-', '*', ' ')}" } + "). Going back keeps the newer " +
            "database, which $current may not read: the backup the new build takes at its first start is the way back for your " +
            "data. Installing needs force: true."
        val force = (input["force"] as? JsonPrimitive)?.booleanOrNull == true
        if (!DeskLaunch.canInstall) return Operated("$what$schemaWords\nThis run cannot install over itself (it is not an installed Windows or Mac build): install it by hand. $last", confirm)
        if (!confirm) return Operated("$what$schemaWords\nNothing is installed until desk_update is called again with confirm: true. ${busy().takeIf { it.isNotEmpty() }?.let { Unattended.busyWords(it) } ?: "Nothing is running that it would cut."} $last")
        if (schema.isNotEmpty() && !force) return Operated("Not installed.$schemaWords", true)
        // One update or restart at a time (REDTEAM R3): a retry while one is under way never starts a second.
        if (!underway.compareAndSet(false, true)) return Operated("An update or a restart is already under way: its end is said in desk_wait.", true)
        // A job of its own (REDTEAM R3): waiting for the work to settle and downloading take minutes, longer than the tunnel
        // holds a call. Its end is said in the inbox; nothing about it rides on this answer.
        jobs.launch {
            val r = runCatching { install(input, update.versionName, asset, kept, current, ext, force) }
                .getOrElse { Operated("Not installed: ${it.message ?: it::class.simpleName}", true) }
            // A build that is installing closes before this line matters; any other end lets the next one start.
            underway.set(false)
            h.operator.tell(OperatorInbox.UPDATE, r.text, listOf("update:job:${update.versionName}"))
        }
        return Operated("Started installing ${update.versionName} over $current as a job: it waits for running work (wait_minutes), downloads, checks again that nothing new runs, then installs. Its end — installing, or why not — comes in desk_wait; when the new build answers, desk_status says how the update ended.")
    }

    /** The confirmed update's work, off the call: settle, keep the way back, download, check again, install. */
    private suspend fun install(
        input: JsonObject,
        version: String,
        asset: com.kaiharimoto.mastertool.core.update.ReleaseAsset,
        kept: File,
        current: String,
        ext: String,
        force: Boolean,
    ): Operated {
        settle(input).takeIf { it.isNotEmpty() }?.let { return Operated("Not installed. " + Unattended.busyWords(it), true) }
        return withContext(Dispatchers.IO) {
            updates.mkdirs()
            if (!kept.isFile) {
                val mine = h.updates.installerOf(current).getOrElse { return@withContext Operated("Not installed: the installer of $current could not be found to keep (${it.message}).", true) }
                    ?: return@withContext Operated("Not installed: GitHub has no installer of $current for this computer to keep as the way back.", true)
                runCatching { h.updates.fetch(mine, kept) }
                    .onFailure { return@withContext Operated("Not installed: the installer of $current could not be kept (${it.message}).", true) }
            }
            val fresh = File(updates, Unattended.keptName(version, ext))
            runCatching { h.updates.fetch(asset, fresh) }
                .onFailure { return@withContext Operated("Not installed: ${asset.name} could not be downloaded (${it.message}).", true) }
            prune(listOf(kept, fresh))
            // Work begun while it downloaded is never cut unasked (REDTEAM R7): the busy check again, just before.
            if (!force) busy().takeIf { it.isNotEmpty() }?.let { return@withContext Operated("Not installed: work began while it downloaded. " + Unattended.busyWords(it), true) }
            DiagnosticLog.event("Claude at your desk installs $version over $current")
            // The operator served before the update: the new build must open it too, or it is put back (the review of G2, F).
            val server = Unattended.needsServer(h.neue.prefs.operator.on, runCatching { OperatorAlive.decode(alive.readText()) }.getOrNull())
            val seconds = Unattended.aliveSeconds(server)
            DeskLaunch.install(fresh, kept, version, current, alive, log, server).fold(
                { Operated("Installing $version: this build closes now. The new one has $seconds s to say it is alive" + (if (server) " and open this server" else "") + ", else $current is put back. Read desk_status or operator/update.log when it answers again.") },
                { Operated("Not installed: ${it.message}", true) },
            )
        }
    }

    suspend fun restart(input: JsonObject): Operated {
        val launcher = DeskLaunch.launcher ?: return Operated("This run cannot start itself again: close and open it by hand.", true)
        if (!underway.compareAndSet(false, true)) return Operated("An update or a restart is already under way.", true)
        try {
            settle(input).takeIf { it.isNotEmpty() }?.let { return Operated("Not restarted. " + Unattended.busyWords(it), true) }
            DiagnosticLog.event("Claude at your desk restarts the app")
            return DeskLaunch.restart().fold(
                { Operated("Restarting: this build closes now and $launcher opens again. Claude at your desk comes back with it.") },
                { Operated("Not restarted: ${it.message}", true) },
            )
        } finally {
            underway.set(false)
        }
    }

    /** The installers kept: [keep] and the newest few others, by version. */
    private fun prune(keep: List<File>) {
        val all = updates.listFiles().orEmpty().filter { Unattended.keptVersion(it.name) != null }
        val extra = all.filter { it !in keep }.sortedByDescending { AppVersion.parse(Unattended.keptVersion(it.name)!!) }
        extra.drop((Unattended.KEEP - keep.size).coerceAtLeast(0)).forEach { it.delete() }
    }

    /** A confirmed update's job (REDTEAM R3): off any call, for the app's lifetime. */
    private val jobs = Background.scope("Claude's update", Dispatchers.IO)

    companion object {
        /** One update or restart at a time, in this process (REDTEAM R3). */
        val underway = java.util.concurrent.atomic.AtomicBoolean(false)

        const val MAX_WAIT_MINUTES = 30
        private const val POLL_MS = 10_000L

        fun updateLog(data: File) = File(File(data, OperatorLog.FOLDER), Unattended.LOG)

        /**
         * At every launch on the desk, after the crash journal (`Main`): the first start of a build an update installed says
         * so in the log, and three crashes of it within the hour put the build before it back (`K.md` §3½).
         */
        fun atLaunch(data: File, version: String) {
            val logFile = updateLog(data)
            val text = logFile.takeIf { it.isFile }?.readText() ?: return
            if (Unattended.firstStart(text, version)) logFile.appendText(Unattended.startedLine(version, System.currentTimeMillis()) + "\n")
            val now = logFile.readText()
            val crashes = CrashJournalWriter.crashes(data).map { it.at to it.version }
            if (!Unattended.crashRollback(Unattended.startedAt(now, version), version, crashes)) return
            val from = now.lines().lastOrNull { it.contains("${Unattended.INSTALLING} $version over ") }?.substringAfter(" over ")?.trim()?.substringBefore(' ')
            val dir = File(data, Unattended.UPDATES)
            val ext = DeskLaunch.extension
            val kept = from?.let { File(dir, Unattended.keptName(it, ext)) }
            val mine = File(dir, Unattended.keptName(version, ext))
            if (from == null || kept?.isFile != true || !mine.isFile || !DeskLaunch.canInstall) {
                DiagnosticLog.event("$version crashed ${Unattended.CRASHES_TO_ROLL_BACK} times within an hour of its update, but there is no kept build to put back")
                return
            }
            val why = "it crashed ${Unattended.CRASHES_TO_ROLL_BACK} times within an hour of its update"
            DiagnosticLog.event("Putting $from back: $version $why")
            DeskLaunch.rollback(mine, kept, version, from, logFile, why)
        }
    }
}

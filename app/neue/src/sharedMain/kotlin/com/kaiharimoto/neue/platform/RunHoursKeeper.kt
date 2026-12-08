package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.RunHours
import java.io.File
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * The hours each version runs here (AUTONOMY §4.4, `RunHours`): a launch at the diagnostic log's start, a minute at each of
 * its minute lines, written to `<data>/operator/hours.json` every [SAVE_EVERY] minutes and as the app closes. The app's own
 * code alone writes it: a release's crash and cost rates are read against it, so nothing the loop does may touch it
 * (`OperatorLawTest`). A write that fails is tried again at the next save; it never stops the minute line.
 */
internal object RunHoursKeeper {
    private var hours: RunHours? = null
    private var unsaved = 0

    private val file: File get() = File(File(Platform.dataDir, OperatorLog.FOLDER), RunHours.FILE)

    @Synchronized
    fun launched() {
        hours = load().launched(Platform.version, System.currentTimeMillis())
        save()
    }

    @Synchronized
    fun minute() {
        hours = (hours ?: load()).ticked(Platform.version, System.currentTimeMillis())
        if (++unsaved >= SAVE_EVERY) save()
    }

    @Synchronized
    fun closing() {
        if (unsaved > 0) save()
    }

    private fun load(): RunHours = RunHours.read(runCatching { file.takeIf { it.isFile }?.readText() }.getOrNull())

    /** Written beside the file and moved into place, so a crash leaves the old record or the new, never half. */
    private fun save() {
        val h = hours ?: return
        runCatching {
            val f = file
            f.parentFile?.mkdirs()
            val temp = File(f.parentFile, "." + f.name + ".tmp")
            temp.writeText(RunHours.write(h))
            runCatching { Files.move(temp.toPath(), f.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE) }
                .getOrElse { Files.move(temp.toPath(), f.toPath(), StandardCopyOption.REPLACE_EXISTING) }
            unsaved = 0
        }
    }

    const val SAVE_EVERY = 10
}

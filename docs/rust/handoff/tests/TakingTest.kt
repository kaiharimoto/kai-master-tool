// Left in an older build, `neue/src/jvmTest/kotlin/com/kaiharimoto/neue/`, and run with NEUE_AGES: see `every_age.rs`.
package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import kotlin.test.Test

class TakingTest {
    @Test
    fun takesWhatTheLaidTreeGave() = runBlocking {
        check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath)
        val out = File(System.getenv("NEUE_AGES"))
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val folder = File(Platform.dataDir, "backups").apply { mkdirs() }
        val h = TestHolders.make(scope)
        val here = File(out, "laid.nmtbackup").copyTo(File(folder, "2026-12-26 0100 By hand.nmtbackup"), overwrite = true)
        h.backups.restore(h.backups.list().single { it.file == here })
        withTimeout(60_000) { while (h.neue.note?.message == null || h.backups.working != null) delay(20) }
        println("SAID: " + h.neue.note?.message)
        val before = h.backups.list().map { it.file }.toSet()
        h.backups.backUpNow()
        withTimeout(60_000) { while (h.backups.working != null || h.backups.list().none { it.file !in before }) delay(20) }
        h.backups.list().single { it.file !in before }.file.copyTo(File(out, "taken-139.nmtbackup"), overwrite = true)
        scope.cancel()
    }
}

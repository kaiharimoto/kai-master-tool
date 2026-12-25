package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import kotlin.io.path.createTempDirectory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A cloud's folder with a broken copy of a device's list in it (B809), as the app itself syncs with it: said once, never deleted. */
class SyncBrokenCopyTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun syncGoesOnAfterThreeTriesAndSaysSoOnce() = runBlocking {
        val folder = createTempDirectory("sync-copy").toFile()
        val h = TestHolders.make(scope)
        try {
            h.neue.start()
            h.prep.load()
            h.deps.deckRepository.save("fox", "Fox", Deck())
            withTimeout(10_000) { while (!h.neue.ready || !h.webs.loaded || !h.prep.loaded) delay(10) }
            h.neue.update { it.copy(sync = SyncPrefs(service = SyncPrefs.FOLDER, folder = folder.path, auto = false)) }
            suspend fun sync() {
                h.neue.note = null
                h.sync.syncNow()
                delay(300)
                withTimeout(20_000) { while (h.sync.running) delay(10) }
                delay(100)
            }
            sync()
            assertNull(h.sync.problem)
            val list = File(folder, "NeueMasterTool/devices").listFiles().orEmpty().single()
            val copy = File(list.parentFile, list.name.replace(".json", " (conflicted copy).json")).apply { writeText("{") }
            repeat(3) {
                sync()
                assertTrue("Could not read devices/${copy.name}" in h.sync.problem.orEmpty(), h.sync.problem)
            }
            sync()
            assertNull(h.sync.problem)
            assertTrue(copy.name in h.neue.note?.message.orEmpty(), h.neue.note?.message)
            assertTrue(File(Platform.dataDir, "sync/copies.txt").readText().endsWith(" ${copy.name}\n"))
            sync()
            assertNull(h.sync.problem)
            assertNull(h.neue.note, "said once")
            assertEquals("{", copy.readText())
        } finally {
            folder.deleteRecursively()
        }
    }
}

package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.WebDavStore
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.SecretStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** A server an older build was given, whose address is not encrypted (B665): sync stops, the person hears it once, and nothing is taken away. */
class SyncAddressTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest fun away() = SecretStore.remove(SyncCenter.WEBDAV_KEY)

    @Test
    fun aSyncByItselfSaysOnceWhyItStoppedAndKeepsEverything() = runBlocking {
        val h = TestHolders.make(scope)
        h.neue.start()
        h.prep.load()
        SecretStore.put(SyncCenter.WEBDAV_KEY, "a made-up word")
        h.deps.deckRepository.save("fox", "Fox", Deck())
        withTimeout(10_000) { while (!h.neue.ready || !h.webs.loaded || !h.prep.loaded) delay(10) }
        val saved = SyncPrefs(service = SyncPrefs.WEBDAV, webdavUrl = "http://cloud.example/dav", webdavUser = "rowan", auto = true)
        h.neue.update { it.copy(sync = saved) }
        h.sync.syncNow(quiet = true)
        withTimeout(10_000) { while (h.neue.note == null) delay(10) }
        assertEquals(WebDavStore.NOT_ENCRYPTED, h.neue.note?.message)
        withTimeout(10_000) { while (h.sync.running) delay(10) }
        h.neue.note = null
        h.sync.syncNow(quiet = true)
        delay(300)
        withTimeout(10_000) { while (h.sync.running) delay(10) }
        assertNull(h.neue.note, "said once")
        assertEquals(WebDavStore.NOT_ENCRYPTED, h.sync.problem, "and it stands in Settings")
        assertEquals(saved, h.neue.prefs.sync)
        assertEquals("a made-up word", SecretStore.get(SyncCenter.WEBDAV_KEY))
        assertEquals("Fox", h.deps.deckRepository.byId("fox")?.entry?.name)
    }
}

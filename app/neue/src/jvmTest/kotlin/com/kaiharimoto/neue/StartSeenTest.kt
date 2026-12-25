package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** An older version opened over newer settings leaves what the newer one had seen (B110), or its setup is offered again. */
class StartSeenTest {
    @Test
    fun theVersionLastSeenOnlyRises() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        fun after(seen: String): String {
            h.neue.update { it.copy(start = StartPrefs(seen = seen)) }
            runBlocking { h.offerStart() }
            if (h.neue.starting) h.neue.startLater()
            return h.neue.prefs.start.seen
        }
        assertEquals("999.0.0", after("999.0.0"))
        assertEquals(Platform.version, after(""), "one that has seen nothing has seen this one")
        assertEquals(Platform.version, after(Platform.version))
    }
}

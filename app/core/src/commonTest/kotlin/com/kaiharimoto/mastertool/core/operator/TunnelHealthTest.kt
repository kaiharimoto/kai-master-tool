package com.kaiharimoto.mastertool.core.operator

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** `docs/operator/REDTEAM.md` R13: connected while any of cloudflared's connections is up, never only because it said so once. */
class TunnelHealthTest {
    private fun read(vararg lines: String): Set<Int> = lines.fold(emptySet()) { up, l -> TunnelHealth.next(up, l) ?: up }

    @Test
    fun connectionsComeAndGoByTheirIndex() {
        val two = read(
            "2026-12-07T10:00:00Z INF Registered tunnel connection connIndex=0 connection=abc event=0 ip=1.2.3.4 location=fra",
            "2026-12-07T10:00:01Z INF Registered tunnel connection connIndex=1 connection=def event=0 ip=1.2.3.5 location=ams",
        )
        assertEquals(setOf(0, 1), two)
        // One drops: still connected through the other.
        assertEquals(setOf(1), TunnelHealth.next(two, "WRN Unregistered tunnel connection connIndex=0 event=0"))
        // A drop that names none says nothing of which (the review of G2, G14): nothing changes; one that names it, that one.
        assertNull(TunnelHealth.next(two, "ERR Connection terminated error=context canceled"))
        assertEquals(setOf(0), TunnelHealth.next(two, "ERR Connection terminated error=\"timeout\" connIndex=1"))
        assertEquals(emptySet(), read("INF Registered tunnel connection connIndex=0", "WRN Unregistered tunnel connection connIndex=0"))
        // Lines about other things change nothing.
        assertNull(TunnelHealth.next(two, "INF Starting metrics server on 127.0.0.1:20241/metrics"))
    }
}

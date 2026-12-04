package com.kaiharimoto.neue.operator

import com.kaiharimoto.neue.tunnel.TunnelHolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** One `cloudflared` for the Lounge's door and the operator's (`K.md` §1): closing one never cuts the other off. */
class TunnelHolderTest {
    private var starts = 0
    private var stops = 0
    private var line: ((String) -> Unit)? = null
    private var ended: ((Int) -> Unit)? = null
    private var token: String? = "t"
    private val tunnel = TunnelHolder(
        start = { _, l, e -> starts++; line = l; ended = e; null },
        stop = { stops++ },
        token = { token },
    )

    @Test
    fun oneProcessWhileEitherDoorWantsIt() {
        val heard = mutableListOf<String>()
        assertEquals(null, tunnel.want(TunnelHolder.LOUNGE, { heard += "lounge: $it" }, {}))
        line!!("INF ${TunnelHolder.CONNECTED} connIndex=0")
        assertEquals(null, tunnel.want(TunnelHolder.OPERATOR, { heard += "operator: $it" }, {}))
        assertEquals(1, starts, "the second door joins the running process")
        assertTrue(heard.any { it.startsWith("operator:") && TunnelHolder.CONNECTED in it }, "a late door hears it is connected")
        tunnel.release(TunnelHolder.LOUNGE)
        assertEquals(0, stops, "closing the Lounge does not cut Claude off")
        assertTrue(tunnel.isRunning)
        tunnel.release(TunnelHolder.OPERATOR)
        assertEquals(1, stops)
        assertFalse(tunnel.isRunning)
    }

    @Test
    fun turningTheOperatorOffLeavesFriendsIn() {
        tunnel.want(TunnelHolder.OPERATOR, {}, {})
        tunnel.want(TunnelHolder.LOUNGE, {}, {})
        tunnel.release(TunnelHolder.OPERATOR)
        assertEquals(0, stops)
        assertEquals(setOf(TunnelHolder.LOUNGE), tunnel.wanting)
    }

    @Test
    fun anEndedProcessStartsAgainForTheNextDoorAndAnOldEndIsNotHeard() {
        val ends = mutableListOf<Int>()
        tunnel.want(TunnelHolder.LOUNGE, {}, { ends += it })
        val first = ended!!
        first(1)
        assertFalse(tunnel.isRunning)
        assertEquals(listOf(1), ends)
        tunnel.want(TunnelHolder.OPERATOR, {}, {})
        assertEquals(2, starts)
        first(2)
        assertTrue(tunnel.isRunning, "the old process's end, heard late, is not the new one's")
    }

    @Test
    fun startAgainStartsOneNewProcessForBothDoorsWithTheNewToken() {
        val tokens = mutableListOf<String>()
        val t = TunnelHolder(start = { tok, _, _ -> starts++; tokens += tok; null }, stop = { stops++ }, token = { token })
        t.want(TunnelHolder.OPERATOR, {}, {})
        t.want(TunnelHolder.LOUNGE, {}, {})
        token = "new"
        t.restart()
        assertEquals(2, starts, "one new process, not one a door")
        assertEquals(1, stops)
        assertEquals(listOf("t", "new"), tokens, "the new token is picked up")
        assertEquals(setOf(TunnelHolder.OPERATOR, TunnelHolder.LOUNGE), t.wanting)
    }

    @Test
    fun noTokenSaysSo() {
        token = null
        assertNotNull(tunnel.want(TunnelHolder.OPERATOR, {}, {}))
        assertEquals(0, starts)
    }
}

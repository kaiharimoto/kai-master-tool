package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.neue.tunnel.TunnelHolder
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The operator comes back by itself (kai: "without me being there"): the server at every launch while the switch is on and
 * never while it is off, the tunnel with it when the door is on and a token is kept, and an ended tunnel started again after
 * 5 s, 30 s, 2 min, then every 5 min — each restart written down, a connection setting the wait back to its start.
 */
class OperatorLifeTest {
    private var serverStarts = 0
    private var serverStops = 0
    private val alive = mutableListOf<Int>()
    private val notes = mutableListOf<String>()
    private val waits = mutableListOf<Pair<Long, () -> Unit>>()
    private var tunnelStarts = 0
    private var tunnelStops = 0
    private var line: ((String) -> Unit)? = null
    private var ended: ((Int) -> Unit)? = null
    private var token = true
    private val tunnel = TunnelHolder(
        start = { _, l, e -> tunnelStarts++; line = l; ended = e; null },
        stop = { tunnelStops++ },
        token = { if (token) "eyJtoken" else null },
    )
    private val life = OperatorLife(
        start = { port -> serverStarts++; Result.success(object : OperatorHandle { override val port = port; override fun stop() { serverStops++ } }) },
        tunnel = tunnel,
        hasTunnelToken = { token },
        alive = { alive += it },
        note = { notes += it },
        schedule = { ms, block -> waits += ms to block },
        post = { it() },
    )

    private fun runNextWait(): Long {
        val (ms, block) = waits.removeAt(0)
        block()
        return ms
    }

    @Test
    fun theServerStartsAtLaunchWithTheSwitchOnAndNotWithItOff() {
        life.apply(OperatorPrefs())
        assertEquals(0, serverStarts, "off by default: nothing starts")
        assertFalse(life.running)
        life.apply(OperatorPrefs(on = true))
        assertEquals(1, serverStarts)
        assertEquals(listOf(OperatorPrefs.DEFAULT_PORT), alive, "alive.json written at each start")
        life.apply(OperatorPrefs(on = true))
        assertEquals(1, serverStarts, "applying again changes nothing")
        assertEquals(0, tunnelStarts, "the door is off: no tunnel")
        life.apply(OperatorPrefs(on = false))
        assertEquals(1, serverStops)
        assertFalse(life.running)
    }

    @Test
    fun theDoorStartsTheTunnelAtLaunchOnlyWithAToken() {
        token = false
        life.apply(OperatorPrefs(on = true, door = true))
        assertEquals(0, tunnelStarts)
        assertTrue(life.tunnelWords!!.contains("No tunnel token"))
        token = true
        life.apply(OperatorPrefs(on = true, door = false))
        life.apply(OperatorPrefs(on = true, door = true))
        assertEquals(1, tunnelStarts, "a launch with the door on starts the tunnel, nobody clicking")
        life.apply(OperatorPrefs(on = false, door = true))
        assertEquals(1, tunnelStops, "the switch off lets the tunnel go")
    }

    @Test
    fun anEndedTunnelIsStartedAgainWithBackoff() {
        life.apply(OperatorPrefs(on = true, door = true))
        assertEquals(1, tunnelStarts)
        val seen = mutableListOf<Long>()
        repeat(6) {
            ended!!(1)
            seen += runNextWait()
            assertEquals(2 + it, tunnelStarts, "restart ${it + 1}")
        }
        assertEquals(listOf(5_000L, 30_000L, 120_000L, 300_000L, 300_000L, 300_000L), seen)
        assertTrue(notes.count { "restarting the tunnel" in it } == 6, notes.toString())
        // Connected again: the next wait is back to 5 s.
        line!!("INF ${TunnelHolder.CONNECTED} connIndex=0")
        assertTrue(life.tunnelWords!!.startsWith("Connected"))
        ended!!(1)
        assertEquals(5_000L, runNextWait())
    }

    @Test
    fun aWaitingRestartIsDroppedWhenTheDoorCloses() {
        life.apply(OperatorPrefs(on = true, door = true))
        ended!!(1)
        life.apply(OperatorPrefs(on = true, door = false))
        runNextWait()
        assertEquals(1, tunnelStarts, "the door was closed while it waited: not started again")
        assertNull(life.tunnelWords)
    }

    @Test
    fun theLoungeClosingNeverCutsTheDoorOff() {
        tunnel.want(TunnelHolder.LOUNGE, {}, {})
        life.apply(OperatorPrefs(on = true, door = true))
        assertEquals(1, tunnelStarts, "the door joins the Lounge's tunnel")
        tunnel.release(TunnelHolder.LOUNGE)
        assertEquals(0, tunnelStops)
    }

    @Test
    fun itIsStartedFromTheAppsLifetime() {
        // NeueEffects is the app's lifetime, outside every window and page: the operator is applied there once the settings
        // are read, and again whenever its switches change.
        val effects = File("src/sharedMain/kotlin/com/kaiharimoto/neue/NeueEffects.kt").readText()
        assertTrue(Regex("""LaunchedEffect\(neue\.ready, neue\.prefs\.operator\)\s*\{\s*if \(neue\.ready\) h\.operator\.apply\(\)""").containsMatchIn(effects))
        val settings = File("src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorSettings.kt").readText()
        assertFalse("op.apply()" in settings, "Settings does not start it")
    }

    @Test
    fun aPortInUseIsTriedAgainWithBackoffUntilItOpens() {
        // REDTEAM R9: a second app, or one still closing, holds the port; nobody may be there to choose another.
        var free = false
        var tries = 0
        val life = OperatorLife(
            start = { port -> tries++; if (free) Result.success(object : OperatorHandle { override val port = port; override fun stop() {} }) else Result.failure(IllegalStateException("Address already in use")) },
            tunnel = tunnel,
            hasTunnelToken = { token },
            alive = { alive += it },
            note = { notes += it },
            schedule = { ms, block -> waits += ms to block },
            post = { it() },
        )
        life.apply(OperatorPrefs(on = true))
        assertFalse(life.running)
        assertTrue(life.problem!!.contains("Trying again in 5 s"), life.problem)
        assertEquals(5_000L, runNextWait())
        assertEquals(30_000L, runNextWait())
        assertEquals(3, tries)
        free = true
        runNextWait()
        assertTrue(life.running, "it opens once the port is free")
        assertNull(life.problem)
        assertTrue(waits.isEmpty(), "no retry after it opened")
        // Turned off while a retry waits: the retry does nothing.
        free = false
        life.apply(OperatorPrefs(on = false))
        life.apply(OperatorPrefs(on = true))
        life.apply(OperatorPrefs(on = false))
        val before = tries
        runNextWait()
        assertEquals(before, tries, "a retry after the switch went off opens nothing")
    }

    @Test
    fun aTunnelThatLostItsConnectionsNeverShowsConnected() {
        // REDTEAM R13: the process runs on, its connections gone.
        life.apply(OperatorPrefs(on = true, door = true))
        line!!("INF Registered tunnel connection connIndex=0 connection=abc")
        assertTrue(life.tunnelWords!!.startsWith("Connected"), life.tunnelWords)
        line!!("WRN Unregistered tunnel connection connIndex=0")
        assertTrue(life.tunnelWords!!.contains("lost its connections"), life.tunnelWords)
        assertTrue(notes.any { "lost its connections" in it })
        // A door that joins now is not told the tunnel is connected: the holder kept no Connected line to say again.
        var told = ""
        tunnel.want(TunnelHolder.LOUNGE, line = { told += it }, ended = {})
        assertFalse("Registered" in told, told)
        line!!("INF Registered tunnel connection connIndex=1 connection=def")
        assertTrue(life.tunnelWords!!.startsWith("Connected"))
    }

    /**
     * The review of G2, G14: a door that joins a tunnel the Lounge already runs learns every connection up, so one dropping
     * never reads as all of them lost.
     */
    @Test
    fun aDoorThatJoinsARunningTunnelKnowsEveryConnection() {
        tunnel.want(TunnelHolder.LOUNGE, line = {}, ended = {})
        line!!("INF Registered tunnel connection connIndex=0 connection=abc")
        line!!("INF Registered tunnel connection connIndex=1 connection=def")
        life.apply(OperatorPrefs(on = true, door = true))
        assertEquals(1, tunnelStarts, "joined, never started again")
        assertTrue(life.tunnelWords!!.startsWith("Connected"), life.tunnelWords)
        line!!("WRN Unregistered tunnel connection connIndex=0 event=0")
        assertTrue(life.tunnelWords!!.startsWith("Connected"), "one of two is still up: ${life.tunnelWords}")
        assertTrue(notes.none { "lost its connections" in it }, notes.toString())
        // A drop that names no connection changes nothing.
        line!!("ERR Connection terminated error=context canceled")
        assertTrue(life.tunnelWords!!.startsWith("Connected"), life.tunnelWords)
        line!!("WRN Unregistered tunnel connection connIndex=1 event=0")
        assertTrue(life.tunnelWords!!.contains("lost its connections"), life.tunnelWords)
    }

    /** The review of G2, F: the server's stamp — what an update's check waits for — is written only once it has opened. */
    @Test
    fun aServerThatCannotOpenNeverSaysItIsAlive() {
        val stamps = mutableListOf<Int>()
        val shut = OperatorLife(
            start = { Result.failure(IllegalStateException("Address already in use")) },
            tunnel = tunnel,
            hasTunnelToken = { token },
            alive = { stamps += it },
            note = {},
            schedule = { _, _ -> },
            post = { it() },
        )
        shut.apply(OperatorPrefs(on = true))
        assertTrue(stamps.isEmpty(), "no server, no stamp: the check puts the update back")
        assertFalse(shut.running)
    }
}

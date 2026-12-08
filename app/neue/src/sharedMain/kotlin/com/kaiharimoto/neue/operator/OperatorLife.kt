package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.TunnelHealth
import com.kaiharimoto.neue.tunnel.TunnelHolder

/**
 * The operator kept alive by itself (kai: "autonomously improve the app and install the updates without me being there"):
 * with [OperatorPrefs.on] the server starts at every launch from the app's lifetime (`NeueEffects`), never from a window or
 * Settings; with [OperatorPrefs.door] too and a tunnel token kept, the shared tunnel starts with it; and if the tunnel's
 * process ends, its door claims it again after [backoff] (5 s, 30 s, 2 min, then every 5 min), each restart written down.
 * A connection made sets the backoff back to its start. Each start of the server writes `<data>/operator/alive.json`
 * ([alive]), which K.2's updater reads as a health check after an install.
 *
 * Pure of the platform: [start] opens the server, [schedule] waits, [post] hands a callback from the tunnel's thread to
 * the one this runs on. The app's [OperatorCenter] gives it real ones; a test, its own clock.
 */
class OperatorLife(
    private val start: (port: Int) -> Result<OperatorHandle>,
    private val tunnel: TunnelHolder,
    private val hasTunnelToken: () -> Boolean,
    private val alive: (port: Int) -> Unit,
    private val note: (String) -> Unit,
    private val schedule: (delayMs: Long, block: () -> Unit) -> Unit,
    private val post: (() -> Unit) -> Unit,
    private val backoff: List<Long> = BACKOFF,
) {
    var handle: OperatorHandle? = null
        private set
    var problem: String? = null
        private set
    /** What the tunnel said last, while the door wants it. */
    var tunnelWords: String? = null
        private set
    /** Changes to [handle], [problem] or [tunnelWords]: the app copies them into its state. */
    var changed: () -> Unit = {}

    val running: Boolean get() = handle != null

    private var port = 0
    private var door = false
    /** Restarts since the tunnel last connected: the next wait is [backoff] at this index (the last one after that). */
    private var attempts = 0
    /** A claim made later supersedes a waiting restart. */
    private var era = 0
    private var hostname = ""

    /** The switches as last applied: what a retried bind opens with. */
    private var last: OperatorPrefs? = null
    /** Binds tried since the server last opened: the next wait is [backoff] at this index (REDTEAM R9). */
    private var bindAttempts = 0
    /** A later apply supersedes a waiting bind retry. */
    private var bindEra = 0

    /** The server and the door made to match [p]. Idempotent: run at launch and after every change. */
    fun apply(p: OperatorPrefs) {
        hostname = p.hostname
        last = p
        if (p.on && (handle == null || port != p.port)) {
            stop()
            start(p.port).fold(
                onSuccess = {
                    handle = it
                    port = it.port
                    problem = null
                    bindAttempts = 0
                    bindEra++
                    runCatching { alive(it.port) }
                    note("Claude at your desk: the operator's server started on 127.0.0.1:${it.port}")
                },
                onFailure = { bindAgain(p.port, it.message ?: "it is in use") },
            )
        } else if (!p.on) {
            bindEra++
            bindAttempts = 0
            stop()
        }
        val wantDoor = p.on && p.door && running
        if (wantDoor && !door) {
            door = true
            attempts = 0
            claim()
        } else if (!wantDoor && door) {
            door = false
            era++
            tunnel.release(TunnelHolder.OPERATOR)
            tunnelWords = null
        }
        changed()
    }

    /**
     * The port could not be opened (REDTEAM R9: another app still on it, or one closing): said, and tried again with the
     * tunnel's backoff while the switch stays on — never given up on, since nobody may be there to choose another port.
     */
    private fun bindAgain(p: Int, why: String) {
        val wait = backoff[minOf(bindAttempts, backoff.size - 1)]
        bindAttempts++
        val mine = ++bindEra
        problem = "The server could not open on port $p: $why. Trying again in ${words(wait)}; or choose another port."
        note("Claude at your desk: the server could not open on port $p ($why); try ${bindAttempts + 1} in ${words(wait)}")
        schedule(wait) {
            post {
                val now = last
                if (mine == bindEra && now != null && now.on && handle == null) apply(now)
            }
        }
    }

    private fun stop() {
        handle?.stop()
        handle = null
        port = 0
    }

    /** The door claims the tunnel: started if nobody runs it, joined if the Lounge does. */
    private fun claim() {
        links = emptySet()
        if (!hasTunnelToken()) {
            tunnelWords = "No tunnel token yet: paste it in Settings › Lounge › Cloudflare tunnel"
            changed()
            return
        }
        val mine = ++era
        tunnelWords = "Connecting…"
        val why = tunnel.want(
            TunnelHolder.OPERATOR,
            line = { l -> post { heard(mine, l) } },
            ended = { code -> post { ended(mine, code) } },
        )
        if (why != null) {
            tunnelWords = why
            // The process could not start (cloudflared busy, a file locked): tried again as an ended one is.
            again(mine, "could not start: $why")
        }
        changed()
    }

    /** The tunnel's connections up now, read off its lines (REDTEAM R13). */
    private var links: Set<Int> = emptySet()

    private fun heard(mine: Int, line: String) {
        if (mine != era || !door) return
        val up = TunnelHealth.next(links, line) ?: return
        val was = links.isNotEmpty()
        links = up
        if (up.isNotEmpty() && TunnelHolder.CONNECTED in line) {
            attempts = 0
            tunnelWords = "Connected: Claude can knock at https://${hostname.ifBlank { "your hostname" }}/mcp"
            changed()
        } else if (up.isEmpty() && was) {
            // Every connection dropped while the process runs: said, never left showing Connected (REDTEAM R13).
            tunnelWords = "The tunnel lost its connections to Cloudflare; cloudflared is reconnecting by itself"
            note("Claude at your desk: the tunnel lost its connections (${line.take(160)})")
            changed()
        }
    }

    private fun ended(mine: Int, code: Int) {
        if (mine != era || !door) return
        again(mine, "stopped ($code)")
    }

    private fun again(mine: Int, why: String) {
        val wait = backoff[minOf(attempts, backoff.size - 1)]
        attempts++
        tunnelWords = "The tunnel $why: starting it again in ${words(wait)}"
        note("Claude at your desk: the tunnel $why; restart ${attempts} in ${words(wait)}")
        changed()
        schedule(wait) {
            post {
                if (mine == era && door) {
                    note("Claude at your desk: restarting the tunnel (restart $attempts)")
                    claim()
                }
            }
        }
    }

    private fun words(ms: Long): String = if (ms < 60_000) "${ms / 1000} s" else "${ms / 60_000} min"

    companion object {
        val BACKOFF = listOf(5_000L, 30_000L, 120_000L, 300_000L)
    }
}

package com.kaiharimoto.neue.tunnel

import com.kaiharimoto.mastertool.core.operator.TunnelHealth

/**
 * kai's Cloudflare tunnel, shared (Phase K, `K.md` §1): one `cloudflared` runs while **any** door wants it — the Lounge's,
 * the operator's — with the one token (`lounge:tunnel`). A door that lets go never cuts the others: the process stops only
 * when the last one has gone. Cloudflare routes each public hostname to its own port; the process is one.
 *
 * [start] runs the process and calls back each line and its end ([com.kaiharimoto.neue.lounge.LoungeDoor.tunnel]);
 * [stop] ends it; [token] is read each time a process starts. Thread-safe.
 */
class TunnelHolder(
    private val start: (token: String, line: (String) -> Unit, ended: (Int) -> Unit) -> String?,
    private val stop: () -> Unit,
    private val token: () -> String?,
) {
    /** Who is listening, by name ("lounge", "operator"). */
    private class Listener(val line: (String) -> Unit, val ended: (Int) -> Unit)

    private val listeners = LinkedHashMap<String, Listener>()
    private var running = false
    /** Which process is the current one: an old process's end, heard late, is not this one's. */
    private var generation = 0
    /** The line that said the tunnel is connected, said again to a door that arrives after it. */
    private var connected: String? = null

    /** Who wants it now. */
    val wanting: Set<String> get() = synchronized(this) { listeners.keys.toSet() }
    val isRunning: Boolean get() = synchronized(this) { running }

    /**
     * [who] wants the tunnel: started if it is not running, else joined. Its lines go to [line], its end to [ended]. The
     * problem in words, or null.
     */
    fun want(who: String, line: (String) -> Unit, ended: (Int) -> Unit): String? {
        val replay: String?
        synchronized(this) {
            listeners[who] = Listener(line, ended)
            if (!running) {
                val t = token() ?: return "No tunnel token yet: paste it in Settings › Lounge"
                val mine = ++generation
                connected = null; links = emptySet()
                val why = start(
                    t,
                    { l -> heard(mine, l) },
                    { code -> over(mine, code) },
                )
                running = why == null
                return why
            }
            replay = connected
        }
        replay?.let(line)
        return null
    }

    /** [who] no longer wants the tunnel; the process stops when nobody does. */
    fun release(who: String) = synchronized(this) {
        listeners.remove(who)
        if (listeners.isEmpty() && running) {
            running = false
            generation++
            connected = null; links = emptySet()
            stop()
        }
    }

    /** Starts the process again for everyone who wants it (Settings' Start again): a fresh token is read. The problem, or null. */
    fun restart(): String? {
        val all = synchronized(this) {
            if (running) { running = false; generation++; connected = null; links = emptySet(); stop() }
            listeners.toMap()
        }
        if (all.isEmpty()) return null
        var why: String? = null
        all.forEach { (who, l) -> want(who, l.line, l.ended)?.let { why = it } }
        return why
    }

    /** The connections `cloudflared` has up now (REDTEAM R13): connected while any is. */
    private var links: Set<Int> = emptySet()

    private fun heard(mine: Int, line: String) {
        val now = synchronized(this) {
            if (mine != generation) return
            TunnelHealth.next(links, line)?.let { up ->
                links = up
                connected = if (up.isEmpty()) null else if (CONNECTED in line) line else connected ?: line
            }
            listeners.values.toList()
        }
        now.forEach { it.line(line) }
    }

    private fun over(mine: Int, code: Int) {
        val now = synchronized(this) {
            if (mine != generation) return
            running = false
            connected = null
            links = emptySet()
            listeners.values.toList()
        }
        now.forEach { it.ended(code) }
    }

    companion object {
        /** What `cloudflared` logs once a connection to Cloudflare is up. */
        const val CONNECTED = "Registered tunnel connection"
        const val LOUNGE = "lounge"
        const val OPERATOR = "operator"
    }
}

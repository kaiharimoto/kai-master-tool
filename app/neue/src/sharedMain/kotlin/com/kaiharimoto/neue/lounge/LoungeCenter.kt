package com.kaiharimoto.neue.lounge

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.duel.lounge.TunnelToken
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.operator.OperatorPlatform
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.tunnel.TunnelHolder
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import io.ktor.client.plugins.timeout
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.security.SecureRandom

/**
 * The Lounge as the app holds it (`docs/LOUNGE.md`): open or closed, its passcode (only the hash is kept, with the
 * app's secrets), Cloudflare's tunnel, and kai's own place in it — kai joins as the host, in-process, and sits or
 * watches at a room's table on the Duel page like any friend in a browser.
 */
class LoungeCenter(private val h: NeueHolders) {
    private val scope = Background.scope("the Lounge", Dispatchers.Main)
    val dir: File get() = File(Platform.dataDir, "lounge")
    val prefs: LoungePrefs get() = h.neue.prefs.lounge

    /** Ai at the rooms' tables, on kai's connection (L5); none while Ai is off. */
    private val aiPlayers by lazy { NeueLoungeAi(h, dir) }

    val host: LoungeHost by lazy {
        LoungeHost(
            dir,
            catalog = { h.duel.catalog },
            keep = { name, game -> h.duel.replayer.keepReplay(name, game) },
            record = { r -> h.duel.keepResult(r) },
            tell = { h.neue.note = Note(it) },
            ai = { aiPlayers.takeIf { h.neue.prefs.ai.enabled } },
            legality = {
                // The builder's rules in force — kai's region, day or Genesys — over the pool kai has.
                val b = h.builder
                val rules = b.rulesInForce
                // Before the pool has arrived every card would read as unknown: nothing is checked until it has.
                if (b.index.cards.isEmpty()) null
                else LoungeLegality(rules.words(), mark = Triple(rules, b.index, b.today)) { deck -> rules.validate(deck, b.index::byId, b.today).errors.map { it.message } }
            },
            cards = { h.duel.cardIndex?.let { it::byId } },
        )
    }

    var open by mutableStateOf(false)
        private set
    /** Shut already, and ending: [open] until the door is closed. */
    var closing by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
    /** What the tunnel said last: connecting, connected, or why it stopped. */
    var tunnel by mutableStateOf<String?>(null)
        private set
    /** The Lounge's dialog on the Duel page: opening it, the lobby, kai's decks brought in. */
    var dialogOpen by mutableStateOf(false)
    /** kai's own side of the Lounge while it is open. */
    var client by mutableStateOf<LoungeClient?>(null)
        private set

    val available: Boolean get() = LoungeDoor.available
    /** Whether `cloudflared` is installed where the tunnel looks for it: Settings says how to add it when not. */
    val cloudflaredFound: Boolean get() = LoungeDoor.cloudflaredFound

    /** *Test the address*: running, or what the last check came to. */
    var checking by mutableStateOf(false)
        private set
    var addressCheck by mutableStateOf<LoungeProbe.Probe?>(null)
        private set
    /** Whether a passcode and a tunnel token are kept: state, so Settings shows a change as it is made. */
    var hasPasscode by mutableStateOf(SecretStore.get(PASSCODE) != null)
        private set
    var hasTunnelToken by mutableStateOf(SecretStore.get(TUNNEL) != null)
        private set

    fun update(change: (LoungePrefs) -> LoungePrefs) = h.neue.update { it.copy(lounge = change(it.lounge)) }

    /** The last passcode could not be kept, and [problem] says so (B1012). */
    val passcodeUnkept: Boolean get() = problem?.startsWith(UNKEPT) == true

    /** The passcode friends type: kept as its hash; the problem in words, or null. */
    fun setPasscode(passcode: String): String? {
        if (passcode.length < LoungeAuth.MIN_LENGTH) return "At least ${LoungeAuth.MIN_LENGTH} characters: it stands between the internet and this computer"
        val salt = ByteArray(16).also(SecureRandom()::nextBytes)
        scope.launch(Dispatchers.Default) {
            val hash = LoungeAuth.hash(passcode, salt)
            val why = SecretStore.keep(PASSCODE, hash)
            launch(Dispatchers.Main) {
                if (why == null) {
                    hasPasscode = true
                    if (passcodeUnkept) problem = null
                } else {
                    // The setup has gone on by now, so it is said in a note too; the passcode before it, if any, works still.
                    problem = "$UNKEPT: $why"
                    h.neue.note = Note(problem!!, lastsMs = 10_000)
                }
            }
        }
        return null
    }

    /**
     * Cloudflare's tunnel token (Networking › Tunnels › your tunnel, its install command): kept with the app's secrets; why it
     * was not, or null. Nothing pasted changes nothing: Enter in the empty field took the kept one away (B221).
     */
    fun setTunnelToken(token: String): String? {
        if (token.isBlank()) return null
        // Whatever was pasted, the token alone: Windows' line is `cloudflared.exe service install eyJ…` (Phase K).
        val t = TunnelToken.extract(token)
        val why = if (t.isEmpty()) SecretStore.drop(TUNNEL) else SecretStore.keep(TUNNEL, t)
        if (why == null) hasTunnelToken = t.isNotEmpty()
        return why
    }

    fun openLounge() {
        if (closing) return
        if (!hasPasscode) { problem = "Set a passcode first: it is what friends type to come in"; return }
        problem = LoungeDoor.open(
            host, prefs,
            passcodeHash = { OperatorPlatform.secret(PASSCODE) },
            pool = { h.builder.index.cards },
            original = { id -> h.art.fileFor(id) },
            artCache = File(dir, "art"),
        )
        if (problem != null) return
        open = true
        joinAsKai()
        if (prefs.tunnel) startTunnel()
    }

    fun closeLounge() {
        if (!open || closing) return
        closing = true
        client?.lost()
        client = null
        host.shutdown()
        // Begun here and now: nobody comes in between the goodbye and the door that is shut.
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            try {
                LoungeDoor.close()
            } finally {
                // The tunnel is shared (Phase K): letting go of it stops it only when the operator's door does not want it too.
                h.tunnel.release(TunnelHolder.LOUNGE)
                tunnel = null
                open = false
                closing = false
            }
        }
    }

    fun startTunnel() {
        if (SecretStore.get(TUNNEL) == null) { tunnel = "No tunnel token yet: friends can only come in on this network"; return }
        tunnel = "Connecting…"
        val line: (String) -> Unit = { l -> scope.launch { tunnelSaid(l) } }
        val ended: (Int) -> Unit = { code -> scope.launch { if (open) tunnel = "The tunnel stopped ($code). Close and open the Lounge to start it again." } }
        // Start again (Settings) starts the one process again for every door that wants it; else this door joins it.
        // Start again: the process started afresh for every door (a new token is read), never rejoined (the review).
        val why = if (TunnelHolder.LOUNGE in h.tunnel.wanting) h.tunnel.restart()
        else h.tunnel.want(TunnelHolder.LOUNGE, line, ended)
        if (why != null) tunnel = why
    }

    private fun tunnelSaid(line: String) {
        when {
            "Registered tunnel connection" in line -> tunnel = "Connected: friends can come in at ${prefs.address.ifBlank { "your address" }}"
            "Unauthorized" in line || "Invalid tunnel secret" in line -> tunnel = "Cloudflare refused the token: paste it again"
            " ERR " in line && tunnel?.startsWith("Connected") != true -> tunnel = "Connecting… (${line.substringAfter(" ERR ").take(80)})"
        }
    }

    /**
     * Asks the Lounge's address from this computer — out through the internet, back in through Cloudflare's tunnel —
     * and says what came of it (`LoungeProbe`): whether friends can reach this door, else what to do about it.
     */
    fun testAddress() {
        if (checking) return
        val nonce = ByteArray(12).also(SecureRandom()::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
        val url = LoungeProbe.url(prefs.address, nonce) ?: run {
            addressCheck = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Type the address friends open first, such as duel.labrynth.info.")
            return
        }
        if (!open) {
            addressCheck = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Open the Lounge first: the check knocks on its door.")
            return
        }
        checking = true
        addressCheck = null
        val door = LoungeDoor.door
        val address = prefs.address.trim()
        val port = prefs.port
        scope.launch {
            val probe = withContext(Dispatchers.Default) {
                val client = HttpClientFactory.create()
                try {
                    val r = client.get(url) { timeout { requestTimeoutMillis = CHECK_MS; connectTimeoutMillis = CHECK_MS } }
                    LoungeProbe.read(r.status.value, r.bodyAsText().take(4096), null, nonce, door, port, address)
                } catch (e: Exception) {
                    LoungeProbe.read(null, null, "${e::class.simpleName}: ${e.message}", nonce, door, port, address)
                } finally {
                    client.close()
                }
            }
            addressCheck = probe
            checking = false
        }
    }

    /** kai in the Lounge as the host: a client in-process, the table going back to the local network's after a room. */
    private fun joinAsKai() {
        val lan = h.duel.network
        lateinit var session: LoungeHost.Session
        val c = LoungeClient(h.duel, send = { w -> session.hear(w) }, away = { lan })
        session = host.open(out = { w -> c.hear(w) })
        client = c
        host.hostJoin(session, prefs.nick)
        // A friend's page asks for its list as it comes in; this window's was never asked for (B213).
        session.hear(LoungeWire.Decks)
    }

    companion object {
        const val UNKEPT = "The passcode could not be kept"
        const val PASSCODE = "lounge:passcode"
        const val TUNNEL = "lounge:tunnel"
        private const val CHECK_MS = 10_000L
    }
}

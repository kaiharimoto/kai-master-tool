package com.kaiharimoto.neue.operator

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorDoor
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorProbe
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.tunnel.TunnelHolder
import io.ktor.client.plugins.timeout
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import java.io.File
import java.security.SecureRandom

/**
 * Claude at your desk (Phase K, `docs/phases/K.md`): the operator as the app holds it — its switches (only Settings'
 * controls set them), its token (kept with the app's secrets, `operator:token`), its server, its share of the tunnel, and
 * what it was asked, written down for kai.
 */
class OperatorCenter(private val h: NeueHolders) : OperatorDesk {
    private val scope = Background.scope("Claude at your desk", Dispatchers.Main)
    private val writeLock = Any()

    val prefs: OperatorPrefs get() = h.neue.prefs.operator
    val available: Boolean get() = OperatorPlatform.available

    var running by mutableStateOf(false)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    /** What the shared tunnel said last, while the door wants it. */
    var tunnel by mutableStateOf<String?>(null)
        private set
    var hasToken by mutableStateOf(SecretStore.get(TOKEN) != null)
        private set
    /** The newest calls, newest first: Settings' What Claude did and the bar's menu. */
    val calls = mutableStateListOf<OperatorCall>()
    /** When a call last came in: the bar shows Claude for two minutes after. */
    var lastAt by mutableLongStateOf(0L)
        private set
    var checking by mutableStateOf(false)
        private set
    var check by mutableStateOf<LoungeProbe.Probe?>(null)
        private set

    private var handle: OperatorHandle? = null
    private var runningPort = 0
    private var doorWanted = false
    @Volatile private var nonce: String? = null
    private val clients = HashSet<String>()
    private var loaded = false

    /** Changes the switches — Settings' controls are the only callers. */
    fun update(change: (OperatorPrefs) -> OperatorPrefs) {
        h.neue.update { it.copy(operator = change(it.operator).sanitised()) }
        apply()
    }

    /** The server and the tunnel made to match the switches: run on opening, and after every change. */
    fun apply() {
        if (!available) return
        val p = prefs
        if (p.on && (handle == null || runningPort != p.port)) {
            stopServer()
            token()
            OperatorPlatform.start(this, p.port).fold(
                onSuccess = { handle = it; runningPort = it.port; running = true; problem = null },
                onFailure = { problem = "The server could not open on port ${p.port}: ${it.message ?: "it is in use"}. Choose another port."; running = false },
            )
        } else if (!p.on) {
            stopServer()
        }
        val wantDoor = p.on && p.door && running
        if (wantDoor && !doorWanted) {
            doorWanted = true
            tunnel = "Connecting…"
            val why = h.tunnel.want(
                TunnelHolder.OPERATOR,
                line = { l -> scope.launch { if (TunnelHolder.CONNECTED in l) tunnel = "Connected: Claude can knock at ${OperatorDoor.connectorUrl(prefs.hostname) ?: "your hostname"}" } },
                ended = { code -> scope.launch { if (doorWanted) tunnel = "The tunnel stopped ($code). Turn the door off and on to start it again." } },
            )
            if (why != null) tunnel = why
        } else if (!wantDoor && doorWanted) {
            doorWanted = false
            h.tunnel.release(TunnelHolder.OPERATOR)
            tunnel = null
        }
    }

    private fun stopServer() {
        handle?.stop()
        handle = null
        running = false
    }

    /** The bar's Disconnect: the switch off, the server closed, the door let go. */
    fun disconnect() = update { it.copy(on = false) }

    /** The token, made the first time it is asked for. */
    override fun token(): String = SecretStore.get(TOKEN) ?: fresh()

    /** A new token: every client holding the old one is refused from the next request. */
    fun regenerate() {
        fresh()
    }

    private fun fresh(): String {
        val t = ByteArray(32).also(SecureRandom()::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
        SecretStore.put(TOKEN, t)
        hasToken = true
        return t
    }

    val address: String get() = OperatorDoor.localUrl(prefs.port)
    val command: String get() = OperatorDoor.addCommand(prefs.port, token())

    /** Whether Claude called in the last two minutes, at [now]. */
    fun connected(now: Long): Boolean = lastAt > 0 && now - lastAt < CONNECTED_MS

    /** Settings' Test: out through the internet and back in through the tunnel. */
    fun test() {
        if (checking) return
        val p = prefs
        val n = ByteArray(12).also(SecureRandom()::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
        val url = OperatorProbe.url(p.hostname, n) ?: run {
            check = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Type the hostname Cloudflare carries to this desk first, such as desk.labrynth.info.")
            return
        }
        if (!running) {
            check = LoungeProbe.Probe(LoungeProbe.Verdict.FAIL, "Turn on Let Claude work in this app first: the check knocks on its door.")
            return
        }
        nonce = n
        checking = true
        check = null
        scope.launch {
            val probe = withContext(Dispatchers.Default) {
                val client = HttpClientFactory.create()
                try {
                    val r = client.get(url) { timeout { requestTimeoutMillis = CHECK_MS; connectTimeoutMillis = CHECK_MS } }
                    OperatorProbe.read(r.status.value, r.bodyAsText().take(4096), null, n, p.hostname, p.port)
                } catch (e: Exception) {
                    OperatorProbe.read(null, null, "${e::class.simpleName}: ${e.message}", n, p.hostname, p.port)
                } finally {
                    client.close()
                }
            }
            nonce = null
            check = probe
            checking = false
        }
    }

    /** The calls kept in the log, read once when Settings or the bar first asks. */
    fun load() {
        if (loaded) return
        loaded = true
        scope.launch {
            val newest = withContext(Dispatchers.IO) { runCatching { OperatorLog.newest(logFile.readText(), KEEP) }.getOrDefault(emptyList()) }
            if (calls.isEmpty()) calls.addAll(newest)
        }
    }

    val logFile: File get() = File(File(Platform.dataDir, OperatorLog.FOLDER), OperatorLog.FILE)

    // ---- OperatorDesk ------------------------------------------------------------------------------------------

    override val data: File get() = Platform.dataDir
    override val version: String get() = Platform.version
    override fun prefs(): OperatorPrefs = prefs
    override fun probeNonce(): String? = nonce
    override fun secrets(): Collection<String> = OperatorPlatform.secrets()
    override suspend fun screenshot(): Result<ByteArray> = OperatorPlatform.screenshot(MAX_WIDTH)
    override fun liveCrews(): Set<String> = runCatching { h.ai.crews.shown.filterValues { s -> s.active.isNotEmpty() }.keys.toSet() }.getOrDefault(emptySet())

    override suspend fun live(): String =
        withTimeoutOrNull(3_000) { withContext(Dispatchers.Main) { OperatorStatus.live(h) } } ?: OperatorStatus.live(h)

    override suspend fun prefsJson(): String = prefsJson.encodeToString(NeuePreferences.serializer(), h.neue.prefs)

    override fun called(call: OperatorCall) {
        synchronized(writeLock) {
            runCatching {
                val f = logFile
                f.parentFile.mkdirs()
                if (f.length() > OperatorLog.LIMIT) {
                    val old = File(f.parentFile, "log.1.jsonl")
                    old.delete()
                    f.renameTo(old)
                }
                f.appendText(OperatorLog.line(call) + "\n")
            }
        }
        val opened = call.tool != REFUSED
        val who = "${call.door} ${call.address} ${call.client}"
        val first = opened && synchronized(clients) { clients.add(who) }
        if (first) DiagnosticLog.event("Claude at your desk: a new client, ${call.client.ifBlank { "unnamed" }}, ${call.door} from ${call.address}")
        scope.launch {
            calls.add(0, call)
            while (calls.size > KEEP) calls.removeAt(calls.size - 1)
            if (opened) lastAt = call.at
        }
    }

    companion object {
        const val TOKEN = "operator:token"
        const val REFUSED = "refused"
        const val KEEP = 50
        const val MAX_WIDTH = 1280
        const val CONNECTED_MS = 2 * 60_000L
        private const val CHECK_MS = 10_000L
        private val prefsJson = Json { encodeDefaults = true; prettyPrint = true }
    }
}

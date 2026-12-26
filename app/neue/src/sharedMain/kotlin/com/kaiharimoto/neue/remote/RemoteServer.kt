package com.kaiharimoto.neue.remote

import java.io.IOException
import java.io.Reader
import com.kaiharimoto.mastertool.core.ai.remote.Nonces
import com.kaiharimoto.mastertool.core.ai.remote.PairingWindow
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevice
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemoteNotices
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import com.kaiharimoto.mastertool.core.ai.remote.Slots
import com.kaiharimoto.mastertool.core.ai.remote.SignatureCheck
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.BufferedReader
import java.io.Closeable
import java.io.Writer
import java.net.Inet4Address
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.net.SocketTimeoutException
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyStore
import java.security.SecureRandom
import java.security.Signature
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import java.util.Collections
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket

/**
 * The desk's door for its paired phones (O.3e; `docs/phases/O.md` §10.2): mutual TLS 1.3 pinned both ways on the LAN
 * interface alone, one line of JSON a message.
 *
 * - **An unpinned phone** gets through the handshake only while the person's pairing window is open, and then may send one
 *   thing: its pairing request. Its proof is checked over the certificate the TLS session presented — read here, never
 *   taken from the request. Anything else it sends is a failure of the window's; it is then closed, paired or not, and
 *   reconnects as pinned.
 * - **A pinned phone** is issued a fresh nonce as it connects and after each message; a message is judged by core's
 *   [RemoteMessages.refusal] (a yes signed by its approval key over that nonce) and only then handed to [apply], the
 *   supervisor's own rules. Its nonces go when its connection does.
 * - **Revoking** removes the pin and closes its live sockets at once.
 *
 * Every connection is logged by [log] — the phone's name, accepted or refused, and why — never a key.
 *
 * Shared code so the emulator walk stands a real door on the device for the phone to talk to; only the desk's
 * [RemoteDoor] ever opens one in the app.
 */
class RemoteServer(
    private val identity: DeskCertificate.Made,
    private val loadDevices: () -> List<RemoteDevice>,
    private val saveDevices: (List<RemoteDevice>) -> Unit,
    private val profiles: () -> Set<String>,
    private val apply: suspend (RemoteDevice, RemoteMessage) -> String,
    private val log: (String) -> Unit,
    /** The desk as a phone sees it (`RemoteFeed`, encoded): pushed on connecting, after each message, and when it changes. */
    private val feed: () -> String = { "" },
    private val now: () -> Long = System::currentTimeMillis,
    private val random: SecureRandom = SecureRandom(),
    /** How long a pinned phone's line may be silent both ways, and how often a feed that did not change is said again. */
    private val idleMs: Int = IDLE_MS,
    private val againMs: Long = AGAIN_MS,
    /** Told of each phone as it is paired. */
    private val paired: (RemoteDevice) -> Unit = {},
) : Closeable {
    private val lock = Any()
    private val nonces = Nonces()
    private var window: PairingWindow? = null
    private val live = Collections.synchronizedMap(HashMap<String, MutableList<SSLSocket>>())
    private val connections = AtomicLong()
    // Each listener's slots its own (the red team on 680dbe9c): the door end can never starve the LAN.
    // On the LAN each address holds at most a few unproved places; at the door end every connection comes from this computer's
    // loopback (the Lounge's relay), so the gate there counts addresses (DoorThrottle) and this listener does not.
    private val lanSlots = Slots<SSLSocket>(MOST_OPEN, perSource = UNPROVED_PER_ADDRESS)
    private val doorSlots = Slots<SSLSocket>(DOOR_MOST_OPEN)

    /**
     * Each unproved connection's handshake deadline, kept by one reaper thread (the re-check of f3caf14a): never a sleeping
     * thread a connection, which a flood would turn into thousands.
     */
    private val deadlines = ConcurrentHashMap<SSLSocket, Pair<Long, Slots<SSLSocket>>>()

    /** Every connection still held, with the plain socket under it, so that ending one waits for nobody (B621). */
    private val lines = ConcurrentHashMap<SSLSocket, TlsLine>()

    @Volatile private var reaping = false

    @Volatile private var closed = false

    /** Handshakes that gave up their places, said once a minute at most rather than once each. */
    private var givenWay = 0
    private var givenWaySaid = 0L
    private var server: Listener? = null

    /** The port it listens on, once started. */
    val port: Int get() = server?.port ?: 0

    /**
     * Listens on [address], which must be this machine's loopback or a private LAN address — never the wildcard, never a
     * public one (the review of §10.2): a phone at an event must not find the desk from the internet.
     */
    fun start(address: InetAddress, port: Int = 0) {
        require(lan(address)) { "the remote listens on a private LAN address only, never ${address.hostAddress}" }
        val at = listen(address, port, pairing = true)
        server = at
        accept(at, door = false)
    }

    private var doorEnd: Listener? = null

    /** The door end's port, once opened ([startDoorEnd]); 0 when none. */
    val doorPort: Int get() = doorEnd?.port ?: 0

    /**
     * The end the Lounge's door hands a phone's connection to (2026-12, `O.md` §10.2 point 5): this machine's loopback alone,
     * the same mutual TLS pinned both ways — the door only carries its bytes — and **never pairing**: its trust manager admits
     * no certificate a pin does not name, window or no window, and an unpinned phone reaching it is closed. Pairing stays on
     * the LAN, where the person shows the code.
     */
    fun startDoorEnd(): Int {
        doorEnd?.let { return it.port }
        val at = listen(InetAddress.getLoopbackAddress(), 0, pairing = false)
        doorEnd = at
        accept(at, door = true)
        return at.port
    }

    /** A plain socket that listens, and the TLS laid over each connection it takes. */
    private class Listener(val socket: ServerSocket, private val context: SSLContext) {
        val port: Int get() = socket.localPort

        fun over(plain: Socket): TlsLine = TlsLine.over(plain, context, plain.inetAddress?.hostAddress.orEmpty()).also { line ->
            val s = line.tls
            s.useClientMode = false
            s.needClientAuth = true
            // TLS 1.3, or 1.2 for the phones before Android 10 (API 29): ECDHE with AES-GCM only, so every session is
            // forward-secret and authenticated encryption (O.md §10.2).
            s.enabledProtocols = PROTOCOLS.filter { it in s.supportedProtocols }.toTypedArray()
            s.enabledCipherSuites = s.supportedCipherSuites.filter { it in SUITES }.toTypedArray()
        }
    }

    private fun listen(address: InetAddress, port: Int, pairing: Boolean): Listener {
        val ks = KeyStore.getInstance("PKCS12").apply { load(null, null); setKeyEntry("desk", identity.keys.private, CharArray(0), arrayOf(identity.certificate)) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, CharArray(0)) }
        val trust = Pinning(
            { synchronized(lock) { loadDevices().map { it.fingerprint }.toSet() } },
            admitUnpinned = { pairing && synchronized(lock) { window?.open(now()) == true } },
        )
        val ctx = SSLContext.getInstance("TLS").apply { init(kmf.keyManagers, arrayOf(trust), random) }
        return Listener(ServerSocket(port, 8, address), ctx)
    }

    /** [s] ended now: waits for nobody, so the window, the loop that listens and the deadlines' thread may each ask it. */
    private fun cut(s: SSLSocket) = lines.remove(s)?.cut() ?: Unit

    private fun accept(at: Listener, door: Boolean) {
        reaper()
        Background.thread(if (door) "the remote's door end" else "the remote's door") {
            while (!at.socket.isClosed) {
                val plain = runCatching { at.socket.accept() }.getOrNull() ?: continue
                val line = runCatching { at.over(plain) }.getOrNull()
                if (line == null) {
                    runCatching { plain.close() }
                    continue
                }
                val s = line.tls
                lines[s] = line
                // Nothing a connection brings ends the loop that listens (the re-check of f3caf14a): a thread that cannot be
                // made, or anything else, closes that one connection and the door goes on listening.
                try {
                    admit(s, door)
                } catch (t: Throwable) {
                    deadlines.remove(s)
                    synchronized(lock) { (if (door) doorSlots else lanSlots).ended(s) }
                    cut(s)
                }
            }
        }
    }

    private fun admit(s: SSLSocket, door: Boolean) {
        // A few connections at once, never one thread each without end (the review of 7e31419e); when full, the oldest
        // connection still short of a pinned handshake gives up its place (the red team on 680dbe9c), and one address holds at
        // most a few unproved places (the re-check of f3caf14a).
        val slots = if (door) doorSlots else lanSlots
        val source = if (door) "" else s.inetAddress?.hostAddress.orEmpty()
        when (val a = synchronized(lock) { slots.admit(s, source) }) {
            Slots.Admit.Refused -> {
                cut(s)
                said("too many connections at once")
                return
            }
            is Slots.Admit.In -> a.evicted?.let { old ->
                deadlines.remove(old)
                cut(old)
                said("unfinished handshakes gave up their places")
            }
        }
        // The whole handshake, to a pinned certificate, within its deadline: the reaper's, not a thread of its own.
        deadlines[s] = (now() + HANDSHAKE_MS) to slots
        Background.thread("a remote phone") {
            try {
                serve(s, door, slots)
            } finally {
                deadlines.remove(s)
                synchronized(lock) { slots.ended(s) }
            }
        }
    }

    /** A refusal or an eviction, said in the log once a minute at most, with how many since. */
    private fun said(why: String) {
        val say = synchronized(lock) {
            givenWay++
            val t = now()
            if (t - givenWaySaid < 60_000L) null else (givenWay to why).also { givenWay = 0; givenWaySaid = t }
        }
        say?.let { (n, w) -> log(RemoteDevices.logLine(null, accepted = false, why = if (n > 1) "$w ($n in the last minute)" else w)) }
    }

    /** One thread for every handshake's deadline: an unproved connection past it is closed. */
    private fun reaper() {
        synchronized(lock) {
            if (reaping) return
            reaping = true
        }
        Background.thread("the remote's handshake deadlines") {
            while (!closed) {
                runCatching { Thread.sleep(REAP_MS) }
                val t = now()
                // Gone over as it stands: a copy of one that ends as it is taken throws, which would end this thread (B536).
                deadlines.entries.forEach { (s, due) ->
                    if (t >= due.first) {
                        deadlines.remove(s)
                        if (!synchronized(lock) { due.second.isProved(s) }) cut(s)
                    }
                }
            }
        }
    }

    /** The person's pairing window (Settings › Ai › Remote): its QR's words, good for ten minutes and one phone. */
    fun openWindow(address: InetAddress): String = synchronized(lock) {
        val w = RemotePairing.open(now()) { n -> ByteArray(n).also(random::nextBytes) }
        // The platform may give no text for an address: refused and said, never a null written into the code.
        val host = address.hostAddress ?: run {
            window = null
            log("pairing refused: this computer's address could not be read")
            error("This computer's address could not be read: choose the network again, then open the door.")
        }
        window = w
        RemotePairing.qr(host, port, w.secret, identity.fingerprint)
    }

    fun closeWindow() = synchronized(lock) { window = null }

    /** Seconds the window has left, for its countdown; 0 when none is open. */
    fun windowLeft(): Long = synchronized(lock) { window?.secondsLeft(now()) ?: 0 }

    /** [fingerprint]'s phone unpaired: its pin gone, its nonces gone, its live connections closed now. */
    fun revoke(fingerprint: String) {
        val fp = fingerprint.lowercase()
        // The pin, its nonces and its live sockets under one lock (the review of 7e31419e): no connection is added between.
        val sockets = synchronized(lock) {
            saveDevices(RemoteDevices.revoke(loadDevices(), fp))
            nonces.dropAll(fp)
            live.remove(fp)
        }
        // Copied by Java, under the list's own lock: Kotlin's copy of the last one throws if it ends as it is taken (B536).
        sockets?.let { ArrayList(it) }?.forEach(::cut)
        log("Remote: a phone was unpaired; its connections were closed.")
    }

    override fun close() {
        closed = true
        runCatching { server?.socket?.close() }
        runCatching { doorEnd?.socket?.close() }
        doorEnd = null
        // Every line, one still shaking hands among them: nothing is left to end its handshake once the deadlines' thread has.
        // Gone over as they stand: a copy of the last line throws if it ends as it is taken (B536).
        lines.keys.forEach(::cut)
        live.clear()
    }

    private fun serve(s: SSLSocket, door: Boolean, slots: Slots<SSLSocket>) {
        var fp = ""
        // Taken as the door was closing: ended here, since closing it may have passed this line by.
        if (closed) return cut(s)
        // This connection's own nonces: another of the same phone's connections ending never spends them.
        val n = connections.incrementAndGet()
        try {
            s.soTimeout = HANDSHAKE_MS.toInt()
            s.startHandshake()
            // The certificate the session presented: the one thing a pin or a proof is ever about (the review, rule 1).
            fp = DeskCertificate.fingerprint(s.session.peerCertificates[0] as X509Certificate)
            val reader = s.inputStream.bufferedReader()
            val writer = s.outputStream.bufferedWriter()
            // Known: a phone just unpaired may come this far by resuming its last session, which asks no certificate anew. It is
            // looked up here like any other, found unpaired, and given nothing.
            // Its pin looked up and its socket put among the live ones at once: a revoke between can never miss it.
            val device = synchronized(lock) {
                RemoteDevices.of(loadDevices(), fp)?.also { live.getOrPut(fp) { Collections.synchronizedList(ArrayList()) }.add(s); slots.proved(s) }
            }
            when {
                device != null -> talk(device, Nonces.connection(fp, n), s, reader, writer)
                // Through the door, a phone this desk has not pinned gets nothing: pairing is on the LAN alone.
                door -> log(RemoteDevices.logLine(null, accepted = false, why = "an unpaired phone through the door: pairing is on the home network only"))
                // An unpinned handshake in the pairing window stays unproved (the reviewer's note on 3c45f2e0): it may be pushed
                // out and counts against its address until its request is read; then its place is let go before the reply, so
                // a pairing phone's quick retry never meets its own last connection.
                else -> pair(fp, reader, writer) { synchronized(lock) { slots.ended(s) } }
            }
        } catch (e: Exception) {
            if (e !is SocketException) {
                val why = "the connection failed: ${e.javaClass.simpleName}"
                // A paired phone's own is said each time; anybody else's as a refusal is, so that no stranger fills the log.
                if (synchronized(lock) { slots.isProved(s) }) log(RemoteDevices.logLine(null, accepted = false, why = why)) else said(why)
            }
        } finally {
            if (fp.isNotEmpty()) {
                live[fp]?.remove(s)
                synchronized(lock) { nonces.drop(Nonces.connection(fp, n)) }
            }
            // A phone that shook hands is told goodbye, so its last answer is read whole; one that did not is cut.
            lines.remove(s)?.let { if (fp.isEmpty()) it.cut() else it.leave() }
        }
    }

    /** An unpinned phone in the window: its pairing request and nothing else, then closed either way. */
    private fun pair(fp: String, reader: BufferedReader, writer: Writer, read: () -> Unit = {}) {
        val line = lineOf(reader, RemotePairing.MOST)
        read()
        val request = line?.let(RemotePairing::request)
        val outcome = synchronized(lock) {
            if (request == null) {
                RemotePairing.fail(window)
                RemotePairing.Outcome.Refused("only a pairing request may come from an unpaired phone", closed = window?.closed == true)
            } else {
                val proof = runCatching { Base64.getDecoder().decode(request.proof) }.getOrDefault(ByteArray(0))
                RemotePairing.attempt(window, now(), fp, proof, loadDevices().map { it.fingerprint }.toSet()).let { o ->
                    if (o is RemotePairing.Outcome.Paired) {
                        val pinned = RemoteDevices.pin(loadDevices(), RemoteDevice(request.name, fp, request.approvalKey, now()))
                        window = null
                        // A full list is said, never "paired" (the review of 7e31419e).
                        if (pinned == null) {
                            RemotePairing.Outcome.Refused("${RemoteDevices.MOST} phones are paired: unpair one first", closed = true)
                        } else {
                            saveDevices(pinned)
                            o
                        }
                    } else {
                        o
                    }
                }
            }
        }
        when (outcome) {
            is RemotePairing.Outcome.Paired -> {
                log("Remote: a phone was paired")
                RemoteDevices.of(loadDevices(), outcome.fingerprint)?.let(paired)
                send(writer, buildJsonObject { put("paired", true) }.toString())
            }
            is RemotePairing.Outcome.Refused -> {
                log(RemoteDevices.logLine(null, accepted = false, why = outcome.why + if (outcome.closed) "; the pairing window closed" else ""))
                send(writer, buildJsonObject { put("refused", outcome.why) }.toString())
            }
        }
    }

    /** A pinned phone: a nonce now and after each message; each message judged, then applied. */
    private fun talk(device: RemoteDevice, key: String, s: SSLSocket, reader: BufferedReader, writer: Writer) {
        synchronized(lock) { saveDevices(loadDevices().map { if (it.fingerprint == device.fingerprint) it.copy(lastSeen = now()) else it }) }
        log(RemoteDevices.logLine(device, accepted = true))
        // A pinned phone may sit idle a long while, never for ever: past [IDLE_MS] of silence both ways the line closes and the
        // phone opens it again on its next message (the review of 7e31419e). One that only follows a run says nothing, so what
        // the desk says counts, and while something goes it says its feed again though nothing changed (B540): a phone that is
        // gone does not take it, and its line ends there.
        s.soTimeout = idleMs
        issue(key, writer)
        var shown = ""
        var saidAt = System.nanoTime()
        fun quietMs() = synchronized(writer) { (System.nanoTime() - saidAt) / 1_000_000 }
        fun show() = synchronized(writer) {
            val f = runCatching(feed).getOrDefault("")
            if (f.isNotEmpty() && (f != shown || (quietMs() >= againMs && RemoteNotices.going(RemoteFeed.decode(f))))) {
                send(writer, "{\"feed\":$f}")
                shown = f
                saidAt = System.nanoTime()
            }
        }
        show()
        // What changes at the desk reaches the phone without its asking: checked every few seconds while connected.
        Background.thread("a remote phone's feed") {
            while (!s.isClosed) {
                runCatching { Thread.sleep(FEED_MS) }
                if (!s.isClosed) runCatching { show() }
            }
        }
        while (true) {
            val line = try {
                lineOf(reader, RemoteMessages.MOST) ?: return
            } catch (e: Silent) {
                // Words cut off half way are no silence, and a phone let go of is kept no longer.
                if (e.begun || quietMs() >= idleMs || synchronized(lock) { RemoteDevices.of(loadDevices(), device.fingerprint) } == null) return
                continue
            }
            // Revoked while connected: nothing more is read from it.
            if (synchronized(lock) { RemoteDevices.of(loadDevices(), device.fingerprint) } == null) return
            val m = RemoteMessages.decode(line)
            val refused = if (m == null) {
                RemoteMessages.unreadable(line)
            } else {
                synchronized(lock) { RemoteMessages.refusal(m, key, Base64.getDecoder().decode(device.approvalKey), profiles(), nonces, now(), ECDSA) }
            }
            if (refused != null || m == null) {
                log(RemoteDevices.logLine(device, accepted = false, why = refused ?: ""))
                send(writer, buildJsonObject { put("refused", refused ?: "") }.toString())
            } else {
                // Revoked after the check: dropped, never applied (the review of 7e31419e).
                if (synchronized(lock) { RemoteDevices.of(loadDevices(), device.fingerprint) } == null) return
                val said = runCatching { runBlocking { apply(device, m) } }.getOrElse { it.message ?: "it could not be done" }
                send(writer, buildJsonObject { put("ok", said) }.toString())
            }
            issue(key, writer)
            show()
        }
    }

    private fun issue(key: String, writer: Writer) {
        val n = synchronized(lock) { nonces.issue(key, now()) { k -> ByteArray(k).also(random::nextBytes) } }
        send(writer, buildJsonObject { put("nonce", n) }.toString())
    }

    /** One line, whole: the feed's thread and the replies never interleave on a socket. */
    private fun send(w: Writer, line: String) = synchronized(w) {
        w.write(line)
        w.write("\n")
        w.flush()
    }

    companion object {
        /** The most connections served at once on the LAN: a few paired phones and one pairing. */
        const val MOST_OPEN = 5

        /** The most at once at the door end, apart from the LAN's (the red team on 680dbe9c). */
        const val DOOR_MOST_OPEN = 4

        /** A connection's whole handshake, ending on a pinned certificate, within this; else it is closed. */
        const val HANDSHAKE_MS = 10_000L

        /** How often the one reaper looks for handshakes past their deadline. */
        const val REAP_MS = 250L

        /** Unproved connections one LAN address may hold at once (the re-check of f3caf14a). */
        const val UNPROVED_PER_ADDRESS = 2

        /** A line's silence, both ways, before it closes. */
        const val IDLE_MS = 30 * 60_000

        /** How often the feed is said again while something goes and nothing changes. */
        const val AGAIN_MS = 10 * 60_000L

        /**
         * One line from [r], never longer than [most] characters (the review of 7e31419e): past it the line is refused and
         * the connection closed — a line with no end never grows the desk's memory. Null at the end of the stream.
         */
        fun lineOf(r: Reader, most: Int): String? {
            val b = StringBuilder()
            while (true) {
                val c = try { r.read() } catch (e: SocketTimeoutException) { throw Silent(begun = b.isNotEmpty(), e) }
                if (c < 0) return if (b.isEmpty()) null else b.toString()
                if (c == '\n'.code) return b.toString()
                if (b.length >= most) throw IOException("a line past $most characters")
                b.append(c.toChar())
            }
        }

        /** Nothing came for as long as the socket waits: [begun] when a line had been. */
        class Silent(val begun: Boolean, cause: SocketTimeoutException) : IOException(cause)

        val PROTOCOLS = listOf("TLSv1.3", "TLSv1.2")

        /** TLS 1.3's own suites, and 1.2's ECDHE-ECDSA with AES-GCM: nothing else. */
        val SUITES = setOf(
            "TLS_AES_128_GCM_SHA256", "TLS_AES_256_GCM_SHA384", "TLS_CHACHA20_POLY1305_SHA256",
            "TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256", "TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384",
        )

        /** How often a connected phone's feed is checked for a change. */
        const val FEED_MS = 2_000L

        /**
         * A private LAN (10/8, 172.16/12, 192.168/16) or loopback address: never the wildcard, never a public one, and never
         * link-local (169.254/16, a network no one chose — the review of b68f50a8).
         */
        fun lan(a: InetAddress): Boolean = !a.isAnyLocalAddress && (a.isLoopbackAddress || a.isSiteLocalAddress) && a is Inet4Address

        /** The approval key's check: ECDSA P-256 over SHA-256, its public half as X.509 SubjectPublicKeyInfo. */
        val ECDSA = SignatureCheck { pub, data, sig ->
            runCatching {
                val key = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(pub))
                Signature.getInstance("SHA256withECDSA").apply { initVerify(key); update(data) }.verify(sig)
            }.getOrDefault(false)
        }

        /** The desk's identity kept in [get]/[put] (the app's `SecretStore`): made once, never synced or backed up. */
        fun identity(get: (String) -> String?, put: (String, String) -> Unit, name: String): DeskCertificate.Made {
            val key = get(KEY)
            val cert = get(CERT)
            if (key != null && cert != null) {
                runCatching {
                    val priv = KeyFactory.getInstance("EC").generatePrivate(PKCS8EncodedKeySpec(Base64.getDecoder().decode(key)))
                    val c = CertificateFactory.getInstance("X.509").generateCertificate(Base64.getDecoder().decode(cert).inputStream()) as X509Certificate
                    return DeskCertificate.Made(KeyPair(c.publicKey, priv), c)
                }
            }
            val made = DeskCertificate.make(name)
            put(KEY, Base64.getEncoder().encodeToString(made.keys.private.encoded))
            put(CERT, Base64.getEncoder().encodeToString(made.certificate.encoded))
            return made
        }

        const val KEY = "remote:desk-key"
        const val CERT = "remote:desk-cert"
    }
}

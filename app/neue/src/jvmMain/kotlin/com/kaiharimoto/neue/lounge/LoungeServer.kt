package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.remote.DoorThrottle
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAuth
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeCodec
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeSessions
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.PasscodeGate
import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.sync.Sha256
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.install
import io.ktor.server.application.serverConfig
import io.ktor.server.cio.CIO
import io.ktor.server.engine.EmbeddedServer
import io.ktor.server.engine.connector
import io.ktor.server.engine.embeddedServer
import io.ktor.server.request.header
import io.ktor.server.request.host
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.response.respondText
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.routing
import io.ktor.server.websocket.WebSockets
import io.ktor.server.websocket.webSocket
import io.ktor.utils.io.readRemaining
import io.ktor.websocket.CloseReason
import io.ktor.websocket.Frame
import io.ktor.websocket.close
import io.ktor.websocket.readText
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.InetAddress
import java.net.Socket
import java.net.URI
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.zip.GZIPOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * The Lounge's door on kai's computer (`docs/LOUNGE.md`): a small web server on 127.0.0.1 — Cloudflare's tunnel
 * carries `duel.labrynth.info` to it — that hands a friend's browser the Lounge's page, lets them in with kai's
 * passcode, and carries the Lounge over a WebSocket to [host]. Card art and the card pool come from here too, so the
 * page asks nothing of anyone but kai's computer.
 *
 * What it checks: the passcode (PBKDF2's hash in [passcodeHash]; wrong tries wait longer each time, per address — the
 * tunnel's `CF-Connecting-IP` believed only from this computer — and thirty a minute from everyone together, two
 * checked at once), a session cookie on everything after, the WebSocket's Origin against the address it was opened on,
 * and the size and pace of what a socket sends.
 */
class LoungeServer(
    private val host: LoungeHost,
    /** The passcode's hash (`LoungeAuth.hash`), read each time: kai may change it while the Lounge is open. */
    private val passcodeHash: () -> Result<String?>,
    /** The pool for the page: every card, as the builder knows them. */
    private val pool: () -> List<Card>,
    /** An original artwork on disk, when the art library has it. */
    private val original: (Int) -> File?,
    /** Where small renders fetched for guests are kept. */
    private val artCache: File,
    /** The page's files (the browser app), by path; null when there is no such file. */
    private val page: (String) -> ByteArray?,
    /** Which door this is, made each time one opens: *Test the address* knows its own door's answer by it. */
    val door: String = "",
    /**
     * The remote's door end on this computer (2026-12, `O.md` §10.2 point 5), while the person lets paired phones through:
     * the port [DoorThrottle.PATH]'s sockets are relayed to, or null.
     */
    private val remote: () -> Int? = { null },
    /** The most that waits to be sent to one page, in characters. */
    private val behind: Long = BEHIND,
    /** A card's small render from its maker's own address, or null. */
    private val fetch: (Int) -> ByteArray? = ::fetched,
) {
    private var server: EmbeddedServer<*, *>? = null
    private val random = SecureRandom()
    /** Session cookies given out, by their hash: bounded, and each let go at the cookie's age. Asked under its own lock. */
    private val sessions = LoungeSessions()
    /** Wrong passcodes per address and from every address together (the red team, 2026-10). Asked under its own lock. */
    private val gate = PasscodeGate()
    /** PBKDF2 at once: two, so a crowd of guesses never takes every core of kai's computer. */
    private val verifying = Semaphore(VERIFYING)
    /** Passcode checks waiting for [verifying]: past [WAITING] the door says it is busy rather than queue them. */
    private val waiting = AtomicInteger()
    /** Pictures asked of their maker: one at a time, whoever wants them, and no more than [PICTURES] wait. */
    private val fetching = Mutex()
    private val picturesWait = AtomicInteger()
    /** The passcodes of the pool, made once for a pool. */
    @Volatile private var known: Pair<List<Card>, Set<Int>>? = null
    @Volatile private var poolBody: Packed? = null
    private val packed = ConcurrentHashMap<String, Packed>()
    /** The remote's connections through this door, throttled (2026-12). Asked under its own lock. */
    private val remoteGate = DoorThrottle()

    /** Checks asked per address in the current minute: `(minute, count)`. */
    private val pings = ConcurrentHashMap<String, Pair<Long, Int>>()

    /** A page file as served: its tag, and its gzip, made once for the bytes [of] hashes to. */
    private class Packed(val of: Int, val tag: String, val gzip: ByteArray)

    val running: Boolean get() = server != null

    /** Nobody comes in any more and nothing more is heard, though who is here may still be told goodbye. */
    @Volatile private var shut = false

    /** Opens the door on [port]; on every address of this computer too when [lan], else only to the tunnel. */
    fun start(port: Int, lan: Boolean) {
        stop()
        shut = false
        val at = if (lan) "0.0.0.0" else "127.0.0.1"
        // On threads of its own: whatever else this computer works out at once, a friend's move is heard and answered.
        val whole = serverConfig {
            parentCoroutineContext = OWN
            module { serves() }
        }
        server = embeddedServer(CIO, whole) { connector { this.port = port; host = at } }.start(wait = false)
    }

    private fun Application.serves() {
        install(WebSockets) {
            maxFrameSize = LoungeCodec.MAX_IN.toLong()
            pingPeriodMillis = 20_000
            timeoutMillis = 40_000
        }
        routing {
            post("/api/enter") { enter(call) }
            get(LoungeProbe.PATH) { ping(call) }
            get("/api/me") { call.respond(if (signedIn(call)) HttpStatusCode.NoContent else HttpStatusCode.Unauthorized) }
            get("/cards.json") {
                if (!signedIn(call)) return@get call.respond(HttpStatusCode.Unauthorized)
                val p = withContext(OWN) { cardsBody() }
                // Asked again at every visit, and answered "unchanged" by its tag: the cards are megabytes (B881).
                call.response.header(HttpHeaders.CacheControl, "private, no-cache")
                call.response.header(HttpHeaders.ETag, p.tag)
                if (has(call, p.tag)) return@get call.respond(HttpStatusCode.NotModified)
                call.response.header(HttpHeaders.ContentEncoding, "gzip")
                call.respondBytes(p.gzip, ContentType.Application.Json)
            }
            get("/art/{size}/{name}") { art(call) }
            webSocket("/ws") {
                if (shut) { close(CloseReason(CloseReason.Codes.GOING_AWAY, "The Lounge is closed")); return@webSocket }
                if (!signedIn(call) || !sameOrigin(call)) {
                    // A page that asks for the passcode itself needs the code alone. One of before knows no more than the door says.
                    if (sameOrigin(call) && LoungeAuth.ASKS !in call.request.queryParameters) send(Frame.Text(LoungeCodec.encode(LoungeWire.Rejected(LoungeAuth.RELOAD))))
                    close(CloseReason(CloseReason.Codes.VIOLATED_POLICY, "Enter the passcode first"))
                    return@webSocket
                }
                // Nothing that waits is dropped, or their table would miss a move without a word. A page too far behind is let
                // go of instead, and comes back by itself with the whole table.
                val out = Channel<String>(Channel.UNLIMITED)
                val owed = AtomicLong()
                val line = this
                val session = withContext(Dispatchers.Main) {
                    if (shut) null else host.open(out = { w ->
                        val text = LoungeCodec.encode(w)
                        if (owed.addAndGet(text.length.toLong()) > behind) line.cancel() else out.trySend(text)
                    }, close = { out.close() })
                } ?: return@webSocket
                val writer = launch {
                    for (text in out) {
                        // The passcode was changed meanwhile: the browser is let go of, and asks for the new one.
                        if (!signedIn(call)) break
                        send(Frame.Text(text))
                        owed.addAndGet(-text.length.toLong())
                    }
                    close()
                }
                var budget = BURST
                var since = System.currentTimeMillis()
                try {
                    for (frame in incoming) {
                        if (frame !is Frame.Text) continue
                        // A token bucket: BURST at once, RATE a second after.
                        val now = System.currentTimeMillis()
                        budget = minOf(BURST.toDouble(), budget + (now - since) * RATE / 1000.0).toInt().also { since = now }
                        if (budget <= 0) continue
                        budget--
                        if (!signedIn(call)) break
                        val w = LoungeCodec.decode(frame.readText()) ?: continue
                        withContext(Dispatchers.Main) { if (!shut) session.hear(w) }
                    }
                } finally {
                    withContext(NonCancellable + Dispatchers.Main) { session.gone() }
                    out.close()
                    writer.cancel()
                }
            }
            // The remote through kai's door (2026-12): a phone's bytes relayed to the desk's door end on this computer's
            // loopback and back — the mutual TLS pinned both ways runs inside, end to end, so this door and the tunnel see
            // only ciphertext. Never the Lounge's passcode or cookie, never a browser's (no Origin), throttled.
            webSocket(DoorThrottle.PATH) {
                val end = remote() ?: run { close(CloseReason(CloseReason.Codes.VIOLATED_POLICY, "Not open")); return@webSocket }
                if (call.request.header(HttpHeaders.Origin) != null) { close(CloseReason(CloseReason.Codes.VIOLATED_POLICY, "Not for a page")); return@webSocket }
                val who = from(call)
                val refused = synchronized(remoteGate) { remoteGate.admit(who, System.currentTimeMillis()) }
                if (refused != null) { close(CloseReason(CloseReason.Codes.TRY_AGAIN_LATER, refused)); return@webSocket }
                try {
                    val socket = withContext(Dispatchers.IO) { Socket(InetAddress.getLoopbackAddress(), end) }
                    socket.use { sock ->
                        val back = launch(Dispatchers.IO) {
                            val buf = ByteArray(RELAY_CHUNK)
                            val input = sock.getInputStream()
                            while (true) {
                                val n = runCatching { input.read(buf) }.getOrDefault(-1)
                                if (n < 0) break
                                send(Frame.Binary(true, buf.copyOf(n)))
                            }
                            close()
                        }
                        val out = sock.getOutputStream()
                        for (frame in incoming) {
                            if (frame !is Frame.Binary) continue
                            withContext(Dispatchers.IO) { out.write(frame.data); out.flush() }
                        }
                        back.cancel()
                    }
                } catch (_: Exception) {
                    // The desk's end closed or refused: the phone hears the socket close.
                } finally {
                    synchronized(remoteGate) { remoteGate.release(who) }
                }
            }
            get("/") {
                // A build without the page (an everyday build, not a release) says so rather than a bare 404.
                if (page("index.html") == null) return@get call.respondText(NO_PAGE, ContentType.Text.Plain, HttpStatusCode.ServiceUnavailable)
                file(call, "index.html")
            }
            get("/{path...}") { file(call, call.parameters.getAll("path").orEmpty().joinToString("/")) }
        }
    }

    /** The door shut: at once, and waiting for nothing. [stop] ends what is left. */
    fun shut() { shut = true }

    /** Shut, and ended: who was told goodbye has two seconds at most to go, and this waits for them. Never on the window's thread. */
    fun stop() {
        shut()
        server?.stop(500, 2000)
        server = null
        synchronized(sessions) { sessions.clear() }
    }

    // ---- getting in ------------------------------------------------------------------------------------------

    /**
     * The address a request is counted under: Cloudflare's header only from this computer's own `cloudflared`, and only
     * when it is an address; else the socket's ([LoungeAddress]).
     */
    private fun from(call: ApplicationCall): String =
        LoungeAddress.of(call.request.local.remoteAddress, call.request.header(LoungeAddress.HEADER))

    /** How long [who] waits before a passcode is checked, 0 when it may be checked now. */
    private fun waitMs(who: String, now: Long): Long = synchronized(gate) { gate.waitMs(who, now) }

    private suspend fun tooMany(call: ApplicationCall, waitMs: Long) {
        call.response.header(HttpHeaders.RetryAfter, ((waitMs + 999) / 1000).coerceAtLeast(1L).toString())
        call.respondText("Too many wrong passcodes: wait a little and try again", status = HttpStatusCode.TooManyRequests)
    }

    private suspend fun enter(call: ApplicationCall) {
        val who = from(call)
        waitMs(who, System.currentTimeMillis()).takeIf { it > 0 }?.let { return tooMany(call, it) }
        val hash = passcode() ?: return call.respondText("The Lounge has no passcode set", status = HttpStatusCode.ServiceUnavailable)
        // A passcode is a line: no more than that is read of what was sent.
        val sent = call.receiveChannel().readRemaining(ENTER_MOST + 1L).readByteArray()
        if (sent.size > ENTER_MOST) return call.respondText("That is too long for a passcode", status = HttpStatusCode.PayloadTooLarge)
        val given = runCatching { Json.parseToJsonElement(sent.decodeToString()).jsonObject["passcode"]?.jsonPrimitive?.content }.getOrNull().orEmpty()
        // A crowd of checks at once: no more than WAITING queue for the two PBKDF2s, and each asks the gate again once
        // its turn comes, so the wrong ones counted meanwhile stop it before any work is done.
        if (waiting.incrementAndGet() > WAITING) {
            waiting.decrementAndGet()
            call.response.header(HttpHeaders.RetryAfter, "5")
            return call.respondText("The door is busy: try again in a moment", status = HttpStatusCode.TooManyRequests)
        }
        var queued = true
        val verdict: Boolean? = try {
            verifying.withPermit {
                waiting.decrementAndGet()
                queued = false
                if (waitMs(who, System.currentTimeMillis()) > 0) null else withContext(OWN) { LoungeAuth.verify(given, hash) }
            }
        } finally {
            // Let go while still queued (the browser gave up): it waits no more.
            if (queued) waiting.decrementAndGet()
        }
        val right = verdict ?: return tooMany(call, waitMs(who, System.currentTimeMillis()))
        val now = System.currentTimeMillis()
        if (!right) {
            synchronized(gate) { gate.failed(who, now) }
            return call.respondText("That is not the passcode", status = HttpStatusCode.Forbidden)
        }
        synchronized(gate) { gate.passed(who) }
        val token = ByteArray(32).also(random::nextBytes).joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
        synchronized(sessions) { sessions.add(session(token, hash), now) }
        // Secure through the tunnel (https); a LAN visit is plain http, where a Secure cookie would never come back.
        val secure = call.request.header("X-Forwarded-Proto") == "https" || call.request.header("CF-Visitor")?.contains("https") == true
        call.response.header(HttpHeaders.SetCookie, "$COOKIE=$token; Path=/; HttpOnly; SameSite=Strict; Max-Age=${60 * 60 * 24 * 30}" + if (secure) "; Secure" else "")
        call.respond(HttpStatusCode.NoContent)
    }

    /** *Test the address*'s answer: the nonce back and this door's id, no passcode asked and nothing else told. */
    private suspend fun ping(call: ApplicationCall) {
        val minute = System.currentTimeMillis() / 60_000
        val (at, count) = pings.compute(from(call)) { _, was -> if (was == null || was.first != minute) minute to 1 else minute to was.second + 1 }!!
        if (at == minute && count > PINGS) return call.respond(HttpStatusCode.TooManyRequests)
        if (pings.size > 4096) pings.entries.removeIf { it.value.first != minute }
        call.response.header(HttpHeaders.CacheControl, "no-store")
        call.respondText(LoungeProbe.answer(call.request.queryParameters["n"].orEmpty(), door), ContentType.Application.Json)
    }

    private fun signedIn(call: ApplicationCall): Boolean {
        val token = call.request.cookies[COOKIE] ?: return false
        val session = session(token, passcode() ?: return false)
        return synchronized(sessions) { sessions.has(session, System.currentTimeMillis()) }
    }

    @Volatile private var lastPasscode: String? = null

    /**
     * The passcode's hash in force, null when there is none. A keys file that could not be read just now is no word that it
     * changed: the last one read stands, so nobody is put out in the middle of a duel.
     */
    private fun passcode(): String? = passcodeHash().onSuccess { lastPasscode = it }.getOrElse { lastPasscode }

    /** What is kept of a cookie: its hash with the passcode it was given for, so a new passcode asks everyone for it again. */
    private fun session(token: String, passcode: String): String = Sha256.hex("$token\n$passcode")

    /** A WebSocket opened by this page, not by another site the friend has open. */
    private fun sameOrigin(call: ApplicationCall): Boolean {
        val origin = call.request.header(HttpHeaders.Origin) ?: return false
        val originHost = runCatching { URI(origin).host }.getOrNull() ?: return false
        return originHost.equals(call.request.host(), ignoreCase = true)
    }

    // ---- the page, the cards and their art ----------------------------------------------------------------------

    private suspend fun file(call: ApplicationCall, path: String) {
        if (".." in path || path.startsWith("/")) return call.respond(HttpStatusCode.NotFound)
        val bytes = page(path) ?: return call.respond(HttpStatusCode.NotFound)
        val type = when (path.substringAfterLast('.')) {
            "html" -> ContentType.Text.Html
            "js", "mjs" -> ContentType.Application.JavaScript
            "wasm" -> ContentType("application", "wasm")
            "css" -> ContentType.Text.CSS
            "json" -> ContentType.Application.Json
            "png" -> ContentType.Image.PNG
            "ttf" -> ContentType("font", "ttf")
            else -> ContentType.Application.OctetStream
        }
        // Asked again every time and answered "unchanged" by its tag: a new Neue's page is never mixed with an old
        // one's files in a friend's browser. The WebAssembly is megabytes, so it goes gzipped, packed once.
        val p = withContext(OWN) {
            val of = bytes.contentHashCode()
            packed[path]?.takeIf { it.of == of } ?: Packed(of, tagOf(bytes), gzipOf(bytes)).also { packed[path] = it }
        }
        call.response.header(HttpHeaders.CacheControl, "no-cache")
        call.response.header(HttpHeaders.ETag, p.tag)
        call.response.header(HttpHeaders.Vary, HttpHeaders.AcceptEncoding)
        if (has(call, p.tag)) return call.respond(HttpStatusCode.NotModified)
        val gzip = call.request.header(HttpHeaders.AcceptEncoding)?.contains("gzip") == true && path.substringAfterLast('.') in COMPRESS
        if (gzip) {
            call.response.header(HttpHeaders.ContentEncoding, "gzip")
            call.respondBytes(p.gzip, type)
        } else {
            call.respondBytes(bytes, type)
        }
    }

    /** Whether the browser has what goes by [tag] already. One a tunnel packed again on the way is named weakly, `W/` before it. */
    private fun has(call: ApplicationCall, tag: String): Boolean = call.request.headers.getAll(HttpHeaders.IfNoneMatch).orEmpty()
        .flatMap { it.split(',') }.map { it.trim() }.any { it == "*" || it.removePrefix("W/") == tag }

    private fun tagOf(bytes: ByteArray): String =
        "\"" + MessageDigest.getInstance("SHA-256").digest(bytes).take(12).joinToString("") { "%02x".format(it) } + "\""

    /** Every card, as the page builds its index from: gzipped once a pool, art addressed to this server. */
    private fun cardsBody(): Packed {
        val cards = pool()
        val key = cards.size * 31 + (cards.firstOrNull()?.id?.value ?: 0)
        poolBody?.takeIf { it.of == key }?.let { return it }
        val shaped = cards.map { c -> c.copy(imageUrl = "/art/f/${c.id.value}.jpg", imageUrlSmall = "/art/s/${c.id.value}.jpg") }
        val bytes = POOL_JSON.encodeToString(ListSerializer(Card.serializer()), shaped).encodeToByteArray()
        return Packed(key, tagOf(bytes), gzipOf(bytes)).also { poolBody = it }
    }

    private suspend fun art(call: ApplicationCall) {
        if (!signedIn(call)) return call.respond(HttpStatusCode.Unauthorized)
        val id = call.parameters["name"]?.removeSuffix(".jpg")?.toIntOrNull()?.takeIf { it > 0 } ?: return call.respond(HttpStatusCode.NotFound)
        val full = call.parameters["size"] == "f"
        // Only a card of the pool's: nobody has this computer ask for whatever number they like.
        if (!knows(id)) return call.respond(HttpStatusCode.NotFound)
        val file = if (full) original(id) else File(artCache, "$id.jpg")
        suspend fun kept() = withContext(Dispatchers.IO) { file?.takeIf { it.isFile }?.readBytes() }
        var bytes = kept()
        if (bytes == null && !full) {
            if (picturesWait.incrementAndGet() > PICTURES) {
                picturesWait.decrementAndGet()
                call.response.header(HttpHeaders.RetryAfter, "5")
                return call.respond(HttpStatusCode.ServiceUnavailable)
            }
            try {
                bytes = fetching.withLock { kept() ?: withContext(Dispatchers.IO) { small(id) } }
            } finally {
                picturesWait.decrementAndGet()
            }
        }
        if (bytes == null) return call.respond(HttpStatusCode.NotFound)
        call.response.header(HttpHeaders.CacheControl, "private, max-age=604800, immutable")
        call.respondBytes(bytes, ContentType.Image.JPEG)
    }

    /** A card's small render: kept once fetched, so a duel's cards cost YGOPRODeck one fetch each, ever. */
    private fun small(id: Int): ByteArray? {
        val kept = File(artCache, "$id.jpg")
        val bytes = fetch(id) ?: return null
        runCatching {
            kept.writeWhole(bytes)
        }
        return bytes
    }

    /** Whether [id] is a card's of the pool's, or another artwork of one. */
    private fun knows(id: Int): Boolean {
        val cards = pool()
        val ids = known?.takeIf { it.first === cards }?.second
            ?: cards.flatMapTo(HashSet()) { c -> (c.alternateIds + c.id).map { it.value } }.also { known = cards to it }
        return id in ids
    }

    private fun gzipOf(bytes: ByteArray): ByteArray =
        ByteArrayOutputStream().also { o -> GZIPOutputStream(o).use { it.write(bytes) } }.toByteArray()

    companion object {
        /** The most of a phone's ciphertext read from the desk's end before it is passed on. */
        private const val RELAY_CHUNK = 16 * 1024

        const val NO_PAGE = "The Lounge's page is not in this build of Neue. kai's released installers carry it."
        private val COMPRESS = setOf("wasm", "mjs", "js", "html", "json", "ttf")
        private const val COOKIE = "lounge"
        /** The most pictures that wait to be fetched: every card of eight friends' Decks at once. */
        internal const val PICTURES = 600

        private fun fetched(id: Int): ByteArray? = runCatching {
            URI("https://images.ygoprodeck.com/images/cards_small/$id.jpg").toURL().openConnection().apply {
                connectTimeout = 10_000
                readTimeout = 20_000
            }.getInputStream().use { it.readBytes() }
        }.getOrNull()

        /** The most bytes read of a passcode sent. */
        private const val ENTER_MOST = 1024
        /** The door's threads: apart from the pool the app's own work fills, core for core, while a Mapper and a goldfish run. */
        private val OWN = Dispatchers.IO.limitedParallelism(16)
        /** Messages a socket may send at once, and a second after that. */
        /** The door's threads: apart from the pool the app's own work fills, core for core, while a Mapper and a goldfish run. */
        private val OWN = Dispatchers.IO.limitedParallelism(16)
        private const val BURST = 40
        /** What a page may be behind: a long duel's whole table many times over. */
        private const val BEHIND = 24L * 1024 * 1024
        private const val RATE = 15
        /** Address checks one address may ask a minute. */
        private const val PINGS = 20
        /** Passcodes checked at once, and checks that may wait their turn. */
        private const val VERIFYING = 2
        private const val WAITING = 8
        private val POOL_JSON = Json { encodeDefaults = false; explicitNulls = false }
    }
}

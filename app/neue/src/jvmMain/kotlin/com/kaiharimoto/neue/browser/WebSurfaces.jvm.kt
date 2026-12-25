package com.kaiharimoto.neue.browser

import com.kaiharimoto.mastertool.core.ai.course.PageElement
import com.kaiharimoto.mastertool.core.ai.course.PageImage
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.future.await
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.File
import java.net.URI
import java.net.http.HttpClient
import java.net.http.WebSocket
import java.util.Base64
import java.util.concurrent.CompletableFuture
import java.util.concurrent.CompletionStage
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * On the desk the study's browser is the person's own Chrome or Edge (or Chromium, Brave), run by the app in a profile of
 * its own and driven over the Chrome DevTools Protocol: nothing is bundled, and a real browser plays what a page plays.
 */
actual object WebSurfaces {
    actual fun missing(custom: String): String? =
        if (ChromeFinder.find(custom) == null) "No Chrome, Edge or Chromium was found on this computer. Install one, or name yours in Settings." else null

    actual suspend fun launch(profile: File, start: String, custom: String, visible: Boolean): WebSurface =
        ChromeSurface.launch(ChromeFinder.find(custom) ?: error(missing(custom)!!), profile, start, visible)
}

/** Where a Chromium browser lives on this desk, the person's own choice first. */
object ChromeFinder {
    fun find(custom: String): File? {
        if (custom.isNotBlank()) return File(custom).let { f ->
            // A Mac app's folder is named for itself: the program inside it (1.1.52: the folder passed as one, and never ran).
            if (f.isDirectory && f.name.endsWith(".app")) File(f, "Contents/MacOS/" + f.name.removeSuffix(".app")) else f
        }.takeIf { it.isFile && it.canExecute() }
        val os = System.getProperty("os.name").orEmpty().lowercase()
        val candidates = when {
            "win" in os -> listOfNotNull(System.getenv("ProgramFiles"), System.getenv("ProgramFiles(x86)"), System.getenv("LOCALAPPDATA")).flatMap { root ->
                listOf(
                    "$root\\Google\\Chrome\\Application\\chrome.exe",
                    "$root\\Microsoft\\Edge\\Application\\msedge.exe",
                    "$root\\BraveSoftware\\Brave-Browser\\Application\\brave.exe",
                    "$root\\Chromium\\Application\\chrome.exe",
                )
            }
            "mac" in os -> listOf("Google Chrome", "Microsoft Edge", "Chromium", "Brave Browser").flatMap { app ->
                listOf("/Applications/$app.app/Contents/MacOS/$app", System.getProperty("user.home") + "/Applications/$app.app/Contents/MacOS/$app")
            }
            else -> listOf("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "microsoft-edge-stable", "brave-browser")
                .flatMap { name -> (System.getenv("PATH").orEmpty().split(File.pathSeparator) + "/snap/bin").map { "$it/$name" } }
        }
        return candidates.asSequence().map(::File).firstOrNull { it.isFile && it.canExecute() }
    }
}

/**
 * One browser and its one page, over the DevTools Protocol: the browser's own WebSocket from `DevToolsActivePort`, the
 * page attached as a flat session. Commands wait for their answers; the page's events are not needed and are let go.
 */
class ChromeSurface private constructor(
    private val process: Process,
    private val socket: WebSocket,
    private val inbox: Inbox,
    private val says: Says,
) : WebSurface {
    private var session: String = ""
    private val ids = AtomicInteger(0)
    private var ratio = 1.0

    override val alive: Boolean get() = process.isAlive && !inbox.closed

    /** What is said to the browser, one text at a time: its socket takes no second one before the first is through. */
    private class Says {
        private var last: CompletableFuture<*> = CompletableFuture.completedFuture(Unit)

        @Synchronized
        fun text(to: WebSocket, words: String): CompletableFuture<Unit> {
            val said = last.handle { _, _ -> }.thenCompose { to.sendText(words, true) }
            last = said
            // Its own to wait for: one given up on never stands for the text being through.
            return said.thenApply { }
        }
    }

    /** Every answer to a command, by its id; the text of a message arrives in parts. Events go to [onEvent], when set. */
    private class Inbox(private val says: Says) : WebSocket.Listener {
        val waiting = ConcurrentHashMap<Int, CompletableDeferred<JsonObject>>()
        private val part = StringBuilder()
        @Volatile var closed = false

        /** Hears the page's events (method, params) while someone listens; nobody, most of the time. */
        @Volatile var onEvent: ((String, JsonObject) -> Unit)? = null

        override fun onText(ws: WebSocket, data: CharSequence, last: Boolean): CompletionStage<*>? {
            part.append(data)
            if (last) {
                val text = part.toString()
                part.setLength(0)
                runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull()?.let { m ->
                    val id = m["id"]?.jsonPrimitive?.int
                    if (id != null) {
                        waiting.remove(id)?.complete(m)
                    } else {
                        val method = m["method"]?.jsonPrimitive?.contentOrNull
                        if (method == "Page.javascriptDialogOpening") answer(ws, m)
                        val listener = onEvent
                        if (method != null && listener != null) runCatching { listener(method, m["params"]?.jsonObject ?: JsonObject(emptyMap())) }
                    }
                }
            }
            ws.request(1)
            return null
        }

        /** A page's question holds the page until it is answered: always no, but to leaving a page, which is the study's own. */
        private fun answer(ws: WebSocket, asked: JsonObject) {
            val leaves = asked["params"]?.jsonObject?.get("type")?.jsonPrimitive?.contentOrNull == "beforeunload"
            says.text(ws, buildJsonObject {
                put("id", 0)
                put("method", "Page.handleJavaScriptDialog")
                put("params", buildJsonObject { put("accept", leaves) })
                asked["sessionId"]?.let { put("sessionId", it) }
            }.toString())
        }

        override fun onClose(ws: WebSocket, status: Int, reason: String): CompletionStage<*>? {
            closed = true
            waiting.values.forEach { it.completeExceptionally(IllegalStateException("The browser closed.")) }
            return null
        }

        override fun onError(ws: WebSocket, error: Throwable) {
            closed = true
            waiting.values.forEach { it.completeExceptionally(error) }
        }
    }

    /** Sends [method] and waits for its answer; to the page unless [browser]. */
    private suspend fun send(method: String, params: JsonObject = JsonObject(emptyMap()), browser: Boolean = false, timeoutMs: Long = 30_000): JsonObject {
        if (inbox.closed) error("The browser was closed.")
        val id = ids.incrementAndGet()
        val answer = CompletableDeferred<JsonObject>()
        inbox.waiting[id] = answer
        val message = buildJsonObject {
            put("id", id)
            put("method", method)
            put("params", params)
            if (!browser && session.isNotEmpty()) put("sessionId", session)
        }
        says.text(socket, message.toString()).await()
        // A browser that does not answer is an error, never a cancellation (1.1.47: withTimeout's TimeoutCancellationException
        // is one, and it ended the study silently, still marked as studying, with nothing to press but Stop).
        val reply = try {
            withTimeoutOrNull(timeoutMs) { answer.await() }
        } finally {
            inbox.waiting.remove(id)
        } ?: error("The browser did not answer ($method) in ${timeoutMs / 1000} seconds.")
        reply["error"]?.let { error("$method: " + (it.jsonObject["message"]?.jsonPrimitive?.contentOrNull ?: it.toString())) }
        return reply["result"]?.jsonObject ?: JsonObject(emptyMap())
    }

    /**
     * Where the app's scripts run: beside the page's own, reading the same page and sharing nothing with what the page made of
     * its functions. It is one for as long as the page stays, and asked for each time, for a page leaves by itself.
     */
    private suspend fun world(): Int {
        val frame = send("Page.getFrameTree")["frameTree"]?.jsonObject?.get("frame")?.jsonObject?.get("id")?.jsonPrimitive?.contentOrNull
        return send("Page.createIsolatedWorld", buildJsonObject {
            put("frameId", frame)
            put("worldName", "neue")
        })["executionContextId"]?.jsonPrimitive?.int ?: error("The browser gave no place to read its page from.")
    }

    /** [expression] run beside the page's own scripts ([world]), its value as a string (JSON when the script made it so). */
    private suspend fun eval(expression: String): String {
        val world = world()
        val r = send("Runtime.evaluate", buildJsonObject {
            put("expression", expression)
            put("contextId", world)
            put("returnByValue", true)
            put("awaitPromise", true)
        })
        r["exceptionDetails"]?.let { error("The page's script failed: " + (it.jsonObject["text"]?.jsonPrimitive?.contentOrNull ?: "")) }
        val v = r["result"]?.jsonObject?.get("value") ?: return ""
        return (v as? JsonPrimitive)?.contentOrNull ?: v.toString()
    }

    private suspend fun attach() {
        val targets = send("Target.getTargets", browser = true)["targetInfos"]?.let { it as? kotlinx.serialization.json.JsonArray }.orEmpty()
        val page = targets.map { it.jsonObject }.firstOrNull { it["type"]?.jsonPrimitive?.contentOrNull == "page" }
            ?.get("targetId")?.jsonPrimitive?.contentOrNull
            ?: send("Target.createTarget", buildJsonObject { put("url", "about:blank") }, browser = true)["targetId"]!!.jsonPrimitive.content
        session = send("Target.attachToTarget", buildJsonObject {
            put("targetId", page)
            put("flatten", true)
        }, browser = true)["sessionId"]!!.jsonPrimitive.content
        send("Page.enable")
        send("Runtime.enable")
        // Nothing is ever downloaded, whatever a link or a page asks (1.1.52: only a link's `download` was refused).
        send("Browser.setDownloadBehavior", buildJsonObject { put("behavior", "deny") }, browser = true)
        ratio = eval(PageScripts.RATIO).toDoubleOrNull() ?: 1.0
    }

    override suspend fun open(url: String, referrer: String?): WebSurface.Loaded {
        val r = send("Page.navigate", buildJsonObject {
            put("url", url)
            if (referrer != null) put("referrer", referrer)
        })
        // The browser's own reason a page did not load (1.1.52: its error page was kept as the chapter).
        r["errorText"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotBlank() }?.let { error("The page did not load ($it): $url") }
        settle()
        return here()
    }

    override suspend fun asksLogin(): Boolean = eval(PageScripts.ASKS_LOGIN) == "true"

    override suspend fun openReceiving(url: String, wanted: (String) -> Boolean, timeoutMs: Long): WebSurface.Received {
        val request = java.util.concurrent.atomic.AtomicReference<String?>(null)
        val finished = CompletableDeferred<String>()
        inbox.onEvent = { method, params ->
            when (method) {
                "Network.responseReceived" -> {
                    val response = params["response"]?.jsonObject
                    val address = response?.get("url")?.jsonPrimitive?.contentOrNull.orEmpty()
                    val status = response?.get("status")?.jsonPrimitive?.doubleOrNull ?: 0.0
                    if (status in 200.0..299.0 && wanted(address)) request.compareAndSet(null, params["requestId"]?.jsonPrimitive?.contentOrNull)
                }
                "Network.loadingFinished" -> {
                    val id = params["requestId"]?.jsonPrimitive?.contentOrNull
                    if (id != null && id == request.get()) finished.complete(id)
                }
            }
        }
        try {
            // The bodies the page receives stay readable while the page lives: up to 64 MB of them, a replay a few.
            send("Network.enable", buildJsonObject { put("maxTotalBufferSize", 64 * 1024 * 1024); put("maxResourceBufferSize", 32 * 1024 * 1024) })
            open(url)
            val id = withTimeoutOrNull(timeoutMs) { finished.await() }
            val body = id?.let { requestId ->
                val r = send("Network.getResponseBody", buildJsonObject { put("requestId", requestId) }, timeoutMs = 60_000)
                val text = r["body"]?.jsonPrimitive?.contentOrNull.orEmpty()
                if (r["base64Encoded"]?.jsonPrimitive?.contentOrNull == "true") String(Base64.getDecoder().decode(text), Charsets.UTF_8) else text
            }
            return WebSurface.Received(here(), body)
        } finally {
            inbox.onEvent = null
            runCatching { send("Network.disable") }
        }
    }

    /** Waits until the page has loaded and its text has stopped growing (a page that draws itself with scripts). */
    private suspend fun settle() {
        delay(400)
        var last = -1
        var steady = 0
        val until = System.currentTimeMillis() + 20_000
        // not ambient: a page in the study's browser watched until it settles, at most 20 s
        while (System.currentTimeMillis() < until) {
            val s = runCatching { Json.parseToJsonElement(eval(PageScripts.SETTLED)).jsonObject }.getOrNull()
            val ready = s?.get("ready")?.jsonPrimitive?.contentOrNull == "complete"
            val size = s?.get("size")?.jsonPrimitive?.int ?: -1
            steady = if (ready && size == last) steady + 1 else 0
            if (steady >= 3) break
            last = size
            delay(500)
        }
        ratio = runCatching { eval(PageScripts.RATIO).toDouble() }.getOrDefault(ratio)
    }

    override suspend fun here(): WebSurface.Loaded {
        val o = Json.parseToJsonElement(eval(PageScripts.HERE)).jsonObject
        val history = send("Page.getNavigationHistory")
        val at = history["currentIndex"]?.jsonPrimitive?.int ?: -1
        val url = (history["entries"] as? kotlinx.serialization.json.JsonArray)?.getOrNull(at)?.jsonObject?.get("url")?.jsonPrimitive?.contentOrNull
        if (url.isNullOrEmpty()) error("The browser does not say where its page is.")
        // What stands in place of a page that could not be loaded is the browser's own, and no page of that address.
        val drawn = o["url"]?.jsonPrimitive?.contentOrNull.orEmpty()
        val own = drawn.startsWith("chrome-error:") || drawn.startsWith("edge-error:")
        return WebSurface.Loaded(if (own) drawn else url, o["title"]?.jsonPrimitive?.contentOrNull.orEmpty())
    }

    override suspend fun html(): String = eval(PageScripts.HTML)

    override suspend fun pictures(): List<PageImage> =
        runCatching { json.decodeFromString(ListSerializer(PageImage.serializer()), eval(PageScripts.PICTURES)) }.getOrDefault(emptyList())

    override suspend fun markedHtml(): String = eval(PageScripts.MARKED_HTML).ifBlank { html() }

    /**
     * The bytes the page received for [url], from the browser's own copy (`Page.getResourceContent`): nothing is fetched. A page
     * that shows a picture may be receiving it once more, and the browser has no copy to give until it is here: at most 4 s.
     */
    override suspend fun resource(url: String): ByteArray? {
        fun find(node: JsonObject): Pair<String, JsonObject>? {
            val frame = node["frame"]?.jsonObject?.get("id")?.jsonPrimitive?.contentOrNull ?: return null
            val here = (node["resources"] as? kotlinx.serialization.json.JsonArray).orEmpty().map { it.jsonObject }
                .firstOrNull { it["url"]?.jsonPrimitive?.contentOrNull == url }
            if (here != null) return frame to here
            return (node["childFrames"] as? kotlinx.serialization.json.JsonArray).orEmpty().firstNotNullOfOrNull { find(it.jsonObject) }
        }
        val until = System.currentTimeMillis() + 4_000
        // not ambient: a picture the study's browser is still receiving, at most 4 s
        while (true) {
            val (frame, held) = find(send("Page.getResourceTree")["frameTree"]?.jsonObject ?: return null) ?: return null
            val r = runCatching {
                send("Page.getResourceContent", buildJsonObject { put("frameId", frame); put("url", url) }, timeoutMs = 30_000)
            }.getOrNull()
            if (r != null) {
                val content = r["content"]?.jsonPrimitive?.contentOrNull ?: return null
                val b64 = r["base64Encoded"]?.jsonPrimitive?.contentOrNull == "true"
                return if (b64) runCatching { Base64.getDecoder().decode(content) }.getOrNull() else content.toByteArray()
            }
            fun said(key: String) = held[key]?.jsonPrimitive?.contentOrNull
            val over = said("failed") == "true" || said("canceled") == "true"
            val coming = !over && said("mimeType").isNullOrEmpty() && said("contentSize")?.toDoubleOrNull() == 0.0
            if (!coming || System.currentTimeMillis() >= until) return null
            delay(200)
        }
    }

    override suspend fun links(): List<Pair<String, String>> =
        Json.parseToJsonElement(eval(PageScripts.LINKS)).let { it as kotlinx.serialization.json.JsonArray }.map { pair ->
            val p = pair as kotlinx.serialization.json.JsonArray
            p[0].jsonPrimitive.content to p[1].jsonPrimitive.content
        }

    override suspend fun elements(): List<PageElement> = json.decodeFromString(ListSerializer(PageElement.serializer()), eval(PageScripts.ELEMENTS))

    override suspend fun elementAt(x: Int, y: Int): PageElement? {
        val raw = eval(PageScripts.at(x / ratio, y / ratio))
        return if (raw == "null" || raw.isBlank()) null else json.decodeFromString(PageElement.serializer(), raw)
    }

    /** What a press of the element [ref] names would reach now: where to press, and all that would hear it. */
    private suspend fun reaches(ref: Int): Pair<JsonObject, List<PageElement>> {
        val raw = eval(PageScripts.press(ref))
        if (raw == "null" || raw.isBlank()) error("That element is gone: read the page's elements again.")
        val at = Json.parseToJsonElement(raw).jsonObject
        // The press lands on whatever is on top at that point: only ever on the element the guard looked at (1.1.52).
        at["covered"]?.jsonPrimitive?.contentOrNull?.let { error("Something else is over that element ($it): it was not pressed.") }
        return at to json.decodeFromJsonElement(ListSerializer(PageElement.serializer()), at.getValue("all"))
    }

    override suspend fun press(ref: Int, judge: suspend (List<PageElement>) -> String?): String? {
        val on = document()
        val (first, listed) = reaches(ref)
        judge(listed)?.let { return it }
        val before = pages()
        suspend fun mouse(type: String, at: JsonObject) = send("Input.dispatchMouseEvent", buildJsonObject {
            put("type", type)
            put("x", at.getValue("x"))
            put("y", at.getValue("y"))
            if (type != "mouseMoved") {
                put("button", "left")
                put("clickCount", 1)
            }
        })
        mouse("mouseMoved", first)
        delay(150)
        // Judged again with the pointer over it and the button next: what a page showed may be something else by now.
        val (now, reached) = reaches(ref)
        judge(reached)?.let { return it }
        // A press is the button down and up on one page. One that went on meanwhile, to another of the course's too, has the
        // button let go of off its edge, where nothing hears it.
        if (document() != on) error(WENT_ON)
        mouse("mousePressed", now)
        val stayed = document() == on
        mouse("mouseReleased", if (stayed) now else buildJsonObject { put("x", -1); put("y", -1) })
        if (!stayed) error(WENT_ON)
        settle()
        // A press that opened a tab or a window of its own: closed — the study reads the one page it was given (1.1.52).
        (pages() - before).forEach { id -> runCatching { send("Target.closeTarget", buildJsonObject { put("targetId", id) }, browser = true) } }
        return null
    }

    /** Which page is open, as the browser tells one from the next: this load of it, and its address but for what is after the "#". */
    private suspend fun document(): Pair<String?, String?> =
        send("Page.getFrameTree")["frameTree"]?.jsonObject?.get("frame")?.jsonObject.let { f ->
            f?.get("loaderId")?.jsonPrimitive?.contentOrNull to f?.get("url")?.jsonPrimitive?.contentOrNull
        }

    /** The browser's open pages, by target id. */
    internal suspend fun pages(): Set<String> = runCatching {
        (send("Target.getTargets", browser = true)["targetInfos"] as? kotlinx.serialization.json.JsonArray).orEmpty()
            .map { it.jsonObject }.filter { it["type"]?.jsonPrimitive?.contentOrNull == "page" }
            .mapNotNull { it["targetId"]?.jsonPrimitive?.contentOrNull }.toSet()
    }.getOrDefault(emptySet())

    override suspend fun scroll(down: Boolean) {
        eval(PageScripts.scroll(down))
        delay(700)
    }

    // Never brought to the front for a picture: the study's window would take the keyboard from whatever the person is doing.
    override suspend fun screenshot(): ByteArray {
        val data = send("Page.captureScreenshot", buildJsonObject { put("format", "png") })["data"]?.jsonPrimitive?.content ?: error("No picture.")
        return Base64.getDecoder().decode(data)
    }

    override suspend fun hasVideo(): Boolean = eval(PageScripts.VIDEO) == "true"

    override suspend fun video(): WebSurface.Video? {
        val raw = eval(PageScripts.VIDEO_INFO)
        if (raw == "null" || raw.isBlank()) return null
        val o = Json.parseToJsonElement(raw).jsonObject
        fun d(k: String) = o[k]?.jsonPrimitive?.doubleOrNull ?: 0.0
        fun b(k: String) = o[k]?.jsonPrimitive?.contentOrNull == "true"
        return WebSurface.Video(
            frame = o["frame"]?.jsonPrimitive?.contentOrNull.orEmpty(), duration = d("duration"), time = d("time"),
            ended = b("ended"), paused = b("paused"), protected = b("drm"), x = d("x"), y = d("y"), w = d("w"), h = d("h"),
        )
    }

    override suspend fun captions(): List<Pair<Double, String>> {
        val raw = eval(PageScripts.CAPTIONS)
        return (Json.parseToJsonElement(raw) as? kotlinx.serialization.json.JsonArray).orEmpty().mapNotNull { e ->
            val p = e as? kotlinx.serialization.json.JsonArray ?: return@mapNotNull null
            (p[0].jsonPrimitive.doubleOrNull ?: return@mapNotNull null) to p[1].jsonPrimitive.content
        }
    }

    override suspend fun listen(rate: Double): String = eval(PageScripts.startListening(rate))

    override suspend fun takeSound(): List<ByteArray> {
        val raw = eval(PageScripts.TAKE_SOUND)
        return (Json.parseToJsonElement(raw) as? kotlinx.serialization.json.JsonArray).orEmpty()
            .map { Base64.getDecoder().decode(it.jsonPrimitive.content) }
    }

    override suspend fun stopListening() {
        eval(PageScripts.STOP_LISTENING)
    }

    override suspend fun videoFrame(scale: Double): ByteArray? {
        val v = video()?.takeIf { it.frame.isEmpty() && it.w >= 8 && it.h >= 8 } ?: return null
        val data = send("Page.captureScreenshot", buildJsonObject {
            put("format", "jpeg")
            put("quality", 75)
            put("clip", buildJsonObject {
                put("x", v.x.coerceAtLeast(0.0))
                put("y", v.y.coerceAtLeast(0.0))
                put("width", v.w)
                put("height", v.h)
                put("scale", scale)
            })
        })["data"]?.jsonPrimitive?.content ?: return null
        return Base64.getDecoder().decode(data)
    }

    override fun close() {
        runCatching { says.text(socket, buildJsonObject { put("id", ids.incrementAndGet()); put("method", "Browser.close") }.toString()) }
        runCatching { socket.abort() }
        runCatching { if (!process.waitFor(3, java.util.concurrent.TimeUnit.SECONDS)) process.destroy() }
        Leftovers.forget(process)
    }

    /**
     * The browsers the app started and has not closed: closed when the app quits (1.1.52: one left running kept its profile,
     * and the next study's browser closed as it started on it, a chapter charged for each try).
     */
    private object Leftovers {
        private val open = java.util.Collections.synchronizedSet(mutableSetOf<Process>())

        init {
            Runtime.getRuntime().addShutdownHook(
                Background.thread("the study's browser, closed", start = false) { synchronized(open) { open.toList() }.forEach { runCatching { it.destroy() } } },
            )
        }

        fun keep(p: Process) { open += p }
        fun forget(p: Process) { open -= p }
    }

    companion object {
        private val json = Json { ignoreUnknownKeys = true; coerceInputValues = true }

        /** The flags the study's browser runs with: its own profile, a debugging port only it knows, nothing on first run. */
        fun flags(profile: File, start: String, visible: Boolean): List<String> = listOfNotNull(
            "--user-data-dir=${profile.absolutePath}",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-sync",
            "--disable-features=Translate",
            if (visible) null else "--headless=new",
            "--window-size=1280,900",
            // A course's videos play without a click, and silently: the study records their sound from the page itself.
            "--autoplay-policy=no-user-gesture-required",
            "--mute-audio",
            start,
        )

        private const val WENT_ON = "The page went on to another as it was pressed: read its elements again."

        suspend fun launch(executable: File, profile: File, start: String, visible: Boolean, extra: List<String> = emptyList()): ChromeSurface = withContext(Dispatchers.IO) {
            // Anything else could be read as one of the browser's own flags.
            require(start == "about:blank" || start.startsWith("https://", ignoreCase = true)) { "Only https pages are opened: $start" }
            profile.mkdirs()
            val port = File(profile, "DevToolsActivePort")
            port.delete()
            val process = ProcessBuilder(listOf(executable.absolutePath) + extra + flags(profile, start, visible))
                .redirectErrorStream(true)
                .redirectOutput(File(profile.parentFile ?: profile, "browser.log"))
                .start()
            // The browser writes the port it chose, and its WebSocket's path, once it listens.
            val until = System.currentTimeMillis() + 30_000
            // not ambient: waits for the study's browser to say its port, at most 30 s
            while (!port.isFile || port.readLines().size < 2) {
                if (!process.isAlive) error("The browser closed as it started (is another window of it using this profile?).")
                if (System.currentTimeMillis() > until) {
                    process.destroy()
                    error("The browser did not open in time.")
                }
                delay(150)
            }
            Leftovers.keep(process)
            try {
                val (p, path) = port.readLines().let { it[0].trim() to it[1].trim() }
                val says = Says()
                val inbox = Inbox(says)
                val socket = HttpClient.newBuilder().build().newWebSocketBuilder()
                    .buildAsync(URI("ws://127.0.0.1:$p$path"), inbox).await()
                ChromeSurface(process, socket, inbox, says).also { it.attach() }
            } catch (t: Throwable) {
                // A browser the app could not take hold of is not left running on the profile (1.1.52).
                process.destroy()
                Leftovers.forget(process)
                throw t
            }
        }
    }
}

package com.kaiharimoto.neue.ai.course

import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.PageElement
import com.kaiharimoto.mastertool.core.ai.course.PageImage
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.deckGone
import com.kaiharimoto.neue.browser.WebSurface
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.Said
import com.kaiharimoto.neue.tools.card
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.File
import java.net.InetSocketAddress
import java.security.MessageDigest
import java.util.Base64
import java.util.TreeMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * A course studied from end to end, for the Rust rewrite (`docs/rust/R6.md`, R6.7e): the made-up courses of
 * `fixtures/study/courses.json` — their pages, and what a made-up model asks for — played on Kotlin's own app, whole and cut
 * off at every page and every answer. `fixtures/study/played.json` holds what each step was told and answered, what the browser
 * was asked, and every file left; `rust/crates/neue-pages/tests/study.rs` plays the same. With no variable set the file must be
 * what Kotlin answers now; with `NEUE_STUDY_WRITE=1` it is written.
 *
 * Every page, name, card and word here is made up, and nothing leaves this machine.
 */
class StudyFixtureTest {
    private val folder = File("../../fixtures/study")
    private val whole = System.getenv("NEUE_STUDY_WHOLE")?.let(::File)?.also { it.mkdirs() }

    @Test
    fun aCourseIsStudiedAsItWas() {
        val given = Json.parseToJsonElement(File(folder, "courses.json").readText()).jsonObject
        val only = System.getenv("NEUE_STUDY_ONLY")
        val now = buildString {
            append("{\"format\":1,\n\"cards\":[\n").append(DeckToolScenes.cards.joinToString(",\n") { card(it).toString() }).append("\n],\n\"scenes\":[\n")
            append(given.getValue("scenes").jsonArray.map { it.jsonObject }.filter { only == null || only in it.str("name") }.joinToString(",\n", transform = ::scene))
            append("\n]}\n")
        }
        val file = File(folder, "played.json")
        if (System.getenv("NEUE_STUDY_WRITE") == "1") return file.writeText(now)
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "line ${n + 1} is not what Kotlin does. $HOW") }
        assertEquals(file.readText().length, now.length, HOW)
    }

    /** A deck deleted under its study (B342): the study ends, nothing it wrote of the deck stays, and the course waits. */
    @Test
    fun aDeckDeletedEndsItsStudyAndLeavesNothingOfIt() {
        val given = Json.parseToJsonElement(File(folder, "courses.json").readText()).jsonObject
        val scene = given.getValue("scenes").jsonArray.map { it.jsonObject }.first { it.str("start").contains("short") && it["cuts"] != null }
        val had = listOf(1, 5, 12, 27, 29, 31).map { at -> Play(scene, at).losesItsDeck(bySync = at == 12) }
        assertTrue(had.any { it }, "no cut fell after something of the deck was written")
        Play(scene, null).losesItsDeckOnceDone()
    }

    /** Codex chosen while a study runs (B225): the study stops there and waits for the person, whatever step it was at. */
    @Test
    fun aStudyStopsWhereItsConnectionBecomesOneItIsNotStudiedOver() {
        val given = Json.parseToJsonElement(File(folder, "courses.json").readText()).jsonObject
        val scene = given.getValue("scenes").jsonArray.map { it.jsonObject }.first { it.str("start").contains("short") && it["cuts"] != null }
        for (at in listOf(2, 5, 12)) Play(scene, null).goesOverToCodex(at)
    }

    private fun scene(scene: JsonObject): String {
        val run = Play(scene, null).played()
        val lines = run.log.map { it.toString() }
        val out = StringBuilder("{\"name\":${scene["name"]},\"log\":[\n${lines.joinToString(",\n")}\n],\n\"left\":${JsonObject(run.left)}")
        if (scene["cuts"]?.jsonPrimitive?.booleanOrNull == true && System.getenv("NEUE_STUDY_CUTS") != "0") {
            // Cut off at every page asked for and every answer waited for, the app closed there and opened again.
            val cuts = (1..run.points).map { at ->
                val cut = Play(scene, at).played()
                buildJsonObject {
                    put("at", at)
                    put("log", said(cut.log.joinToString("\n")))
                    put("left", JsonObject(cut.left.filter { (k, v) -> run.left[k] != v }))
                    run.left.keys.filter { it !in cut.left }.takeIf { it.isNotEmpty() }?.let { gone -> put("gone", JsonArray(gone.map(::JsonPrimitive))) }
                }.toString()
            }
            out.append(",\n\"cuts\":[\n${cuts.joinToString(",\n")}\n]")
        }
        return out.append("}").toString()
    }

    private fun said(text: String): JsonElement {
        val sum = MessageDigest.getInstance("SHA-256").digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
        whole?.let { File(it, sum).writeText(text) }
        return JsonPrimitive(sum)
    }

    private class Ran(val log: List<JsonElement>, val left: Map<String, JsonElement>, val points: Int)

    /** One scene played once, cut off at its [cut]th page or answer when there is one. */
    private inner class Play(val scene: JsonObject, val cut: Int?) {
        val log = CopyOnWriteArrayList<JsonElement>()
        val points = AtomicInteger()
        val same = Said(whole, false)

        /** Completed when the run came to where it is cut. */
        @Volatile var reached = CompletableDeferred<Unit>()

        /** Where a sitting of the exam is stopped, and where another model is set while one answers. */
        @Volatile var stops = -1
        @Volatile var turns: Pair<Int, String>? = null
        val site = scene.getValue("site").jsonObject
        val opened = HashMap<String, Int>()
        val stumbled = HashMap<Int, Int>()

        /** Whether this is where the run is cut. */
        fun cutHere(): Boolean = points.incrementAndGet().let { it == cut || it == stops }.also { if (it) reached.complete(Unit) }

        fun note(what: String, vararg of: Pair<String, JsonElement>) {
            // Its keys in order, so that a line is the same text from either side.
            log += JsonObject(TreeMap(mapOf<String, JsonElement>("did" to JsonPrimitive(what)) + of))
        }

        fun text(raw: String): JsonElement = same.element(COURSE.replace(raw, "<course>"))

        fun played(): Ran {
            val data = Platform.dataDir
            listOf("ai", "logs").forEach { File(data, it).deleteRecursively() }
            scene["files"]?.jsonObject?.forEach { (path, t) -> File(data, path).apply { parentFile.mkdirs() }.writeText(t.jsonPrimitive.content) }
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.executor = Executors.newCachedThreadPool()
            server.createContext("/v1/chat/completions") { ex -> runCatching { answer(ex) }.onFailure { ex.close() } }
            server.start()
            try {
                runBlocking {
                    var h = opens(server.address.port)
                    var again = scene["how"]?.jsonPrimitive?.content != "reopen"
                    withContext(Dispatchers.Main) {
                        if (again) {
                            h.ai.courses.prepare(scene.str("start")) ?: error("not prepared: ${h.ai.courses.problem}")
                        } else {
                            h.ai.courses.reopen()
                        }
                    }
                    if (again) {
                        settle { h.ai.courses.awaitingLogin && log.any { "opened the browser" in it.toString() } }
                        stands(h, "prepared")
                        withContext(Dispatchers.Main) { h.ai.courses.begin() }
                    }
                    if (cut != null) {
                        settle { reached.isCompleted }
                        // The app is closed as it stands, and opened again.
                        h.scopes.forEach { it.cancel() }
                        withContext(Dispatchers.Main) { h.ai.backgroundJobs.toList().forEach { it.cancel() } }
                        settle { !h.ai.courses.running }
                        stands(h, "closed")
                        h = opens(server.address.port)
                        withContext(Dispatchers.Main) { h.ai.courses.reopen() }
                    }
                    var left = 3
                    while (true) {
                        // Going on is asked of the window: a moment passes before it has begun.
                        delay(120)
                        settle { !h.ai.courses.running }
                        val how = scene["again"]?.jsonPrimitive?.content
                        if (how == "begin") delay(120)
                        stands(h, "over")
                        if (how == null || left-- == 0 || withContext(Dispatchers.Main) { h.ai.courses.courses().first().state } != Course.State.BLOCKED) break
                        withContext(Dispatchers.Main) { if (how == "begin") h.ai.courses.begin() else h.ai.courses.resume() }
                    }
                    scene["shelf"]?.jsonArray.orEmpty().map { it.jsonObject }.forEach { shelf(h, it) }
                    scene["sits"]?.jsonArray.orEmpty().map { it.jsonObject }.forEach { sits(h, it) }
                    h.scopes.forEach { it.cancel() }
                }
            } finally {
                server.stop(0)
            }
            return Ran(log.toList(), files(), points.get())
        }

        /** The study with Codex chosen as a model answers, [at] or later: nothing more is asked of the browser or a model, until another is chosen. */
        fun goesOverToCodex(at: Int) {
            turns = at to "codex"
            val data = Platform.dataDir
            listOf("ai", "logs").forEach { File(data, it).deleteRecursively() }
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.executor = Executors.newCachedThreadPool()
            server.createContext("/v1/chat/completions") { ex -> runCatching { answer(ex) }.onFailure { ex.close() } }
            server.start()
            try {
                runBlocking {
                    val h = opens(server.address.port)
                    val c = h.ai.courses
                    withContext(Dispatchers.Main) { c.prepare(scene.str("start")) ?: error("not prepared: ${c.problem}") }
                    settle { c.awaitingLogin && log.any { "opened the browser" in it.toString() } }
                    withContext(Dispatchers.Main) { c.begin() }
                    settle { points.get() >= at }
                    withContext(Dispatchers.Main) { h.neue.update { p -> p.copy(ai = p.ai.copy(connections = p.ai.connections.map { it.copy(provider = "codex") })) } }
                    turns = null
                    settle { !c.running }
                    val left = c.courses().single()
                    assertEquals(Course.State.BLOCKED to CourseStudies.CODEX.take(300), left.state to left.note, "at $at")
                    val asked = points.get()
                    withContext(Dispatchers.Main) { c.resume(); c.reopen() }
                    delay(200)
                    settle { !c.running }
                    assertEquals(asked, points.get(), "it went on, at $at")
                    h.scopes.forEach { it.cancel() }
                }
            } finally {
                server.stop(0)
            }
        }

        /** The study cut at [cut], its deck deleted there. Whether anything of the deck had been written by then. */
        fun losesItsDeck(bySync: Boolean): Boolean {
            val data = Platform.dataDir
            listOf("ai", "logs").forEach { File(data, it).deleteRecursively() }
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.executor = Executors.newCachedThreadPool()
            server.createContext("/v1/chat/completions") { ex -> runCatching { answer(ex) }.onFailure { ex.close() } }
            server.start()
            fun ofTheDeck() = DeckLearning.paths("lantern-deck", File(data, "ai/exams").list()?.toList().orEmpty()).filter { File(data, "ai/$it").exists() }
            try {
                return runBlocking {
                    val h = opens(server.address.port)
                    val c = h.ai.courses
                    withContext(Dispatchers.Main) { c.prepare(scene.str("start")) ?: error("not prepared: ${c.problem}") }
                    settle { c.awaitingLogin && log.any { "opened the browser" in it.toString() } }
                    withContext(Dispatchers.Main) { c.begin() }
                    settle { reached.isCompleted }
                    val had = ofTheDeck().isNotEmpty()
                    withContext(Dispatchers.Main) {
                        if (bySync) {
                            val local = NeueSyncLocal(h, SeenTimes(File(java.nio.file.Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
                            check(local.apply(SyncedDeck.path("lantern-deck"), null))
                        } else {
                            h.deps.deckRepository.delete("lantern-deck")
                            h.deckGone("lantern-deck")
                        }
                        // A press meanwhile begins nothing.
                        c.resume()
                    }
                    settle { !c.running && c.line == CourseStudies.DECK_GONE }
                    val asked = log.size
                    withContext(Dispatchers.Main) { c.resume(); c.reopen() }
                    delay(200)
                    settle { !c.running && c.line == CourseStudies.DECK_GONE }
                    assertEquals(asked, log.size, "it went on, cut at $cut")
                    assertEquals(emptyList(), ofTheDeck(), "cut at $cut")
                    val left = c.courses().single()
                    assertEquals(Triple(Course.State.BLOCKED, CourseStudies.DECK_GONE, true), Triple(left.state, left.note, left.reviewed))
                    assertNull(h.ai.review, "its Undo would write the guide again")
                    h.deps.deckRepository.save("other-deck", "Other", Deck(main = listOf(DeckToolScenes.cards[0].id), extra = emptyList(), side = emptyList()), null)
                    withContext(Dispatchers.Main) { assertNull(c.repoint(left.id, "other-deck", "Other", setOf("other-deck"))) }
                    assertEquals("" to "", c.courses().single().note to c.line)
                    h.scopes.forEach { it.cancel() }
                    had
                }
            } finally {
                server.stop(0)
            }
        }

        /** The study at its end, its review on screen, as the deck goes: the review goes too, and the course is done yet. */
        fun losesItsDeckOnceDone() {
            val data = Platform.dataDir
            listOf("ai", "logs").forEach { File(data, it).deleteRecursively() }
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.executor = Executors.newCachedThreadPool()
            server.createContext("/v1/chat/completions") { ex -> runCatching { answer(ex) }.onFailure { ex.close() } }
            server.start()
            try {
                runBlocking {
                    val h = opens(server.address.port)
                    val c = h.ai.courses
                    withContext(Dispatchers.Main) { c.prepare(scene.str("start")) ?: error("not prepared: ${c.problem}") }
                    settle { c.awaitingLogin && log.any { "opened the browser" in it.toString() } }
                    withContext(Dispatchers.Main) { c.begin() }
                    settle { !c.running && h.ai.review != null }
                    withContext(Dispatchers.Main) {
                        assertEquals(Course.State.DONE, c.current?.state)
                        h.deps.deckRepository.delete("lantern-deck")
                        h.deckGone("lantern-deck")
                        assertNull(h.ai.review, "its Undo would write the guide again")
                    }
                    delay(200)
                    assertEquals(Course.State.DONE to true, c.courses().single().let { it.state to it.reviewed })
                    assertTrue(DeckLearning.paths("lantern-deck").none { File(data, "ai/$it").exists() })
                    h.scopes.forEach { it.cancel() }
                }
            } finally {
                server.stop(0)
            }
        }

        /** One thing done with the replay library, and what is there after. */
        suspend fun shelf(h: NeueHolders, step: JsonObject) {
            val shelf = h.ai.replays
            withContext(Dispatchers.Main) { shelf.said = null; h.neue.note = null }
            fun entry(key: String) = shelf.entries().first { it.id == step.str(key) }
            var words: String? = null
            when (val what = step.keys.first()) {
                "add" -> withContext(Dispatchers.Main) { shelf.add(step.str("add"), step.maybe("note")) }
                "search" -> words = shelf.search(shelf.entries(), step.str("search")).joinToString("\n") { "${it.id} ${it.label} ${it.games} ${it.note}" }
                "words" -> words = shelf.words(entry(what))
                "notes" -> words = shelf.notes(entry(what))
                "remove" -> withContext(Dispatchers.Main) { shelf.remove(entry(what)) }
                "play" -> {
                    val e = entry(what)
                    withContext(Dispatchers.Main) { shelf.open = true; h.playDbReplay(e, step.getValue("n").jsonPrimitive.int) }
                    settle { h.neue.note != null || shelf.said != null }
                }
            }
            settle { shelf.adding == null }
            withContext(Dispatchers.Main) {
                val on = h.duel.replay?.record
                note(
                    "the library", "step" to step, "said" to (shelf.said?.let(::text) ?: JsonNull), "words" to (words?.let(::text) ?: JsonNull), "version" to JsonPrimitive(shelf.version),
                    "note" to (h.neue.note?.message?.let(::text) ?: JsonNull), "table" to (on?.let { text("${it.name}, ${it.entries.size} entries") } ?: JsonNull),
                )
            }
        }

        /** One sitting of the course's exam, stopped on the way or with another model set on it, as [how] says. */
        suspend fun sits(h: NeueHolders, how: JsonObject) {
            val exams = h.ai.exams
            how["write"]?.jsonObject?.forEach { (path, t) -> File(Platform.dataDir, path).writeText(t.jsonPrimitive.content) }
            reached = CompletableDeferred()
            stops = how["stop"]?.jsonPrimitive?.int?.let { points.get() + it } ?: -1
            turns = how["model"]?.jsonObject?.let { points.get() + it.getValue("at").jsonPrimitive.int to it.str("to") }
            withContext(Dispatchers.Main) { exams.start(h.ai.courses.courses().first(), control = how.str("as") == "control") }
            if (stops > 0) {
                settle { reached.isCompleted }
                withContext(Dispatchers.Main) { exams.stop() }
            }
            settle {
                turns?.takeIf { it.first <= points.get() }?.let { (_, to) ->
                    h.neue.update { s -> s.copy(ai = s.ai.copy(connections = s.ai.connections.map { it.copy(model = to) })) }
                    turns = null
                }
                !exams.running
            }
            withContext(Dispatchers.Main) {
                val written = h.ai.courses.monitor.written.filter { it.kind == "exam" }
                note(
                    "sat", "as" to how.getValue("as"), "line" to text(exams.line), "control" to JsonPrimitive(exams.control), "course" to text(exams.lineCourse),
                    "shown" to JsonArray(written.map { text("${it.ref} | ${it.title}\n${it.text}") }),
                )
            }
        }

        val NeueHolders.scopes: List<CoroutineScope> get() = made.getValue(this)
        val made = java.util.IdentityHashMap<NeueHolders, List<CoroutineScope>>()

        fun opens(port: Int): NeueHolders {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val connection = AiConnection("made-up", "custom", model = "made-up", baseUrl = "http://127.0.0.1:$port/v1")
            val settings = NeuePreferences(ai = AiPrefs(connections = listOf(connection), active = connection.id))
            fun of(vararg n: Int) = n.map { DeckToolScenes.cards[it - 1].id }
            val deck = Deck(main = of(1, 1, 1, 2, 2, 13, 4, 6), extra = of(8), side = emptyList<CardId>())
            val h = TestHolders.make(scope, cards = DeckToolScenes.cards, fill = { decks, preferences ->
                decks.save("lantern-deck", "Lanterns", deck, null)
                preferences.saveNeue(settings)
            })
            made[h] = listOf(scope)
            runBlocking {
                withContext(Dispatchers.Main) {
                    h.neue.update { settings }
                    h.builder.load("lantern-deck")
                    val c = h.ai.courses
                    c.missing = { null }
                    c.launch = { _, start, _ ->
                        note("opened the browser", "on" to JsonPrimitive(start))
                        Made(start)
                    }
                    c.rest = { ms -> if (scene["slow"] != null && ms <= 1_000) delay(ms) }
                }
                settle { h.builder.deckId == "lantern-deck" }
            }
            return h
        }

        suspend fun settle(done: () -> Boolean) = try {
            withTimeout(120_000) { while (!withContext(Dispatchers.Main) { done() }) delay(5) }
        } catch (t: Throwable) {
            throw IllegalStateException("${scene["name"]}, cut at $cut, never came to rest:\n" + log.takeLast(6).joinToString("\n") { it.toString().take(600) }, t)
        }

        /** What the person sees now. */
        suspend fun stands(h: NeueHolders, name: String) = withContext(Dispatchers.Main) {
            val c = h.ai.courses
            note(
                name, "line" to text(c.line), "problem" to (c.problem?.let(::text) ?: JsonNull), "awaiting" to JsonPrimitive(c.awaitingLogin),
                "state" to JsonPrimitive(c.courses().firstOrNull()?.state?.name), "note" to text(c.courses().firstOrNull()?.note.orEmpty()),
                "review" to (h.ai.review?.let { r -> JsonArray(r.map(::change)) } ?: JsonNull),
            )
        }

        fun change(c: MemoryChange): JsonElement = buildJsonObject {
            put("added", JsonArray(c.added.map(::text))); put("path", c.path); put("removed", JsonArray(c.removed.map(::text)))
        }

        // ---- the model ----------------------------------------------------------------------------------------------

        private fun answer(ex: HttpExchange) {
            val body = Json.parseToJsonElement(ex.requestBody.readBytes().decodeToString()).jsonObject
            val messages = body.getValue("messages").jsonArray.map { it.jsonObject }
            fun words(m: JsonObject): String = when (val c = m["content"]) {
                is JsonPrimitive -> c.contentOrNull.orEmpty()
                is JsonArray -> c.mapNotNull { it.jsonObject["text"]?.jsonPrimitive?.contentOrNull }.joinToString("\n")
                else -> ""
            }
            val brief = words(messages.first { it.str("role") == "user" })
            val round = messages.count { it.str("role") == "assistant" }
            val since = messages.drop(messages.indexOfLast { it.str("role") == "assistant" } + 1)
            if (round == 0) {
                val tools = body["tools"]?.jsonArray.orEmpty().map { it.jsonObject.getValue("function").jsonObject.getValue("name") }
                note("a step", "system" to text(words(messages.first { it.str("role") == "system" })), "brief" to text(brief), "tools" to JsonArray(tools))
            } else {
                note("answered", *since.filter { it.str("role") == "tool" }.mapIndexed { i, m -> "$i" to text(words(m)) }.toTypedArray())
            }
            if (cutHere()) {
                // No answer comes: whoever asked goes away.
                Thread.sleep(3_000)
                return ex.close()
            }
            // Another model is set while this one still answers.
            while (turns?.let { it.first <= points.get() } == true) Thread.sleep(2)
            scene["stumbles"]?.jsonArray.orEmpty().map { it.jsonObject }.forEachIndexed { i, s ->
                if (s.str("when") in brief && stumbled.getOrDefault(i, 0) < s.getValue("times").jsonPrimitive.int) {
                    stumbled.merge(i, 1, Int::plus)
                    val said = s.str("body").toByteArray()
                    ex.responseHeaders.add("Content-Type", "application/json")
                    ex.sendResponseHeaders(s.getValue("status").jsonPrimitive.int, said.size.toLong())
                    return ex.responseBody.use { it.write(said) }
                }
            }
            val rule = scene.getValue("model").jsonArray.map { it.jsonObject }.firstOrNull { r -> r.getValue("when").jsonArray.all { it.jsonPrimitive.content in brief } }
            val calls = rule?.get("rounds")?.jsonArray?.getOrNull(round)?.jsonArray.orEmpty().map { it.jsonObject }
            ex.responseHeaders.add("Content-Type", "text/event-stream")
            ex.sendResponseHeaders(200, 0)
            ex.responseBody.bufferedWriter().use { w ->
                fun send(o: JsonObject) = w.write("data: $o\n\n")
                fun delta(o: JsonObject, end: String? = null) = JsonObject(mapOf("choices" to JsonArray(listOf(buildJsonObject {
                    put("index", 0); put("delta", o); put("finish_reason", end)
                }))))
                calls.forEachIndexed { i, c ->
                    send(delta(JsonObject(mapOf("tool_calls" to JsonArray(listOf(buildJsonObject {
                        put("index", i); put("id", "call_${round}_$i"); put("type", "function")
                        put("function", buildJsonObject { put("name", c.str("name")); put("arguments", c.getValue("input").toString()) })
                    }))))))
                }
                if (calls.isEmpty()) send(delta(buildJsonObject { put("content", rule?.str("say") ?: "Nothing to do.") }))
                send(JsonObject(delta(JsonObject(emptyMap()), if (calls.isEmpty()) rule?.maybe("finish")?.ifEmpty { null } ?: "stop" else "tool_calls") + mapOf("usage" to buildJsonObject { put("prompt_tokens", 100); put("completion_tokens", 10) })))
                w.write("data: [DONE]\n\n")
            }
        }

        // ---- the browser --------------------------------------------------------------------------------------------

        /** A browser over the scene's own pages. */
        private inner class Made(start: String) : WebSurface {
            private var at = "about:blank"
            private var page: JsonObject = JsonObject(emptyMap())
            private var time = 0.0
            private var plays = false
            private var frame = 0
            override var alive = true

            init { show(start) }

            /** The page at [url], without a word: where it ended. */
            private fun show(url: String): WebSurface.Loaded {
                time = 0.0
                plays = false
                val found = site[url]?.jsonObject
                page = found ?: JsonObject(emptyMap())
                at = found?.get("lands")?.jsonPrimitive?.content ?: url
                return WebSurface.Loaded(at, page.maybe("title"))
            }

            private suspend fun visit(what: String, url: String, referrer: String? = null) {
                note(what, "url" to JsonPrimitive(url), "from" to JsonPrimitive(referrer))
                if (cutHere()) awaitCancellation()
                val n = opened.merge(url, 1, Int::plus)!! - 1
                site[url]?.jsonObject?.get("fails")?.jsonArray?.getOrNull(n)?.let { throw IllegalStateException("The page would not load: ${it.jsonPrimitive.content}") }
            }

            override suspend fun open(url: String, referrer: String?): WebSurface.Loaded {
                visit("opened", url, referrer)
                return show(url)
            }

            override suspend fun here() = WebSurface.Loaded(at, page.maybe("title"))

            override suspend fun asksLogin(): Boolean = opened.getOrDefault(at, 0) <= (page["login"]?.jsonPrimitive?.intOrNull ?: 0) && page["login"] != null

            override suspend fun openReceiving(url: String, wanted: (String) -> Boolean, timeoutMs: Long): WebSurface.Received {
                visit("received", url)
                val sent = opened.getValue(url) > (site[url]?.jsonObject?.get("unsent")?.jsonPrimitive?.int ?: 0)
                return WebSurface.Received(show(url), page["sent"]?.jsonPrimitive?.content?.takeIf { sent })
            }

            override suspend fun html(): String = page.maybe("html")
            override suspend fun markedHtml(): String = page["marked"]?.jsonPrimitive?.content ?: html()
            override suspend fun links() = page["links"]?.jsonArray.orEmpty().map { it.jsonArray[0].jsonPrimitive.content to it.jsonArray[1].jsonPrimitive.content }
            override suspend fun elements() = page["elements"]?.jsonArray.orEmpty().map { Json.decodeFromJsonElement(PageElement.serializer(), it) }
            override suspend fun elementAt(x: Int, y: Int) = elements().firstOrNull { it.ref == x }

            override suspend fun press(ref: Int, judge: suspend (List<PageElement>) -> String?): String? {
                judge(elements().filter { it.ref == ref })?.let { return it }
                note("pressed", "ref" to JsonPrimitive(ref))
                val to = page["press"]?.jsonObject?.get("$ref")?.jsonObject ?: return null
                to["goes"]?.let { show(it.jsonPrimitive.content) }
                to["shows"]?.let { page = site.getValue(it.jsonPrimitive.content).jsonObject }
                return null
            }

            override suspend fun scroll(down: Boolean) = note("scrolled", "down" to JsonPrimitive(down))
            override suspend fun screenshot(): ByteArray = SHOT
            override suspend fun hasVideo(): Boolean = page["video"] != null
            override suspend fun pictures() = page["pictures"]?.jsonArray.orEmpty().map { it.jsonObject }.map { p ->
                PageImage(p.getValue("n").jsonPrimitive.int, p.str("src"), p.str("alt"), p.str("near"), p.getValue("w").jsonPrimitive.int, p.getValue("h").jsonPrimitive.int)
            }

            override suspend fun resource(url: String): ByteArray? =
                page["pictures"]?.jsonArray.orEmpty().map { it.jsonObject }.firstOrNull { it.str("src") == url }?.get("bytes")?.let { Base64.getDecoder().decode(it.jsonPrimitive.content) }

            override suspend fun video(): WebSurface.Video? {
                val v = page["video"]?.jsonObject ?: return null
                val long = v["duration"]?.jsonPrimitive?.double ?: 0.0
                if (plays) time = minOf(long, time + v.getValue("step").jsonPrimitive.double)
                return WebSurface.Video(frame = v.maybe("frame"), duration = long, time = time, ended = plays && time >= long, paused = !plays)
            }

            override suspend fun captions() = page["video"]?.jsonObject?.get("captions")?.jsonArray.orEmpty().map { it.jsonArray[0].jsonPrimitive.double to it.jsonArray[1].jsonPrimitive.content }

            override suspend fun listen(rate: Double): String {
                note("played", "rate" to JsonPrimitive(rate))
                time = 0.0
                plays = true
                return "ok"
            }

            override suspend fun takeSound(): List<ByteArray> = emptyList()
            override suspend fun stopListening() { plays = false }
            override suspend fun videoFrame(scale: Double): ByteArray? {
                val frames = page.getValue("video").jsonObject["frames"]?.jsonArray ?: return null
                return Base64.getDecoder().decode(frames[frame++ % frames.size].jsonPrimitive.content)
            }

            override fun close() {
                if (alive) note("closed the browser")
                alive = false
            }
        }

        // ---- what is left -------------------------------------------------------------------------------------------

        private fun files(): Map<String, JsonElement> {
            val out = TreeMap<String, JsonElement>()
            val root = Platform.dataDir
            File(root, "ai").walkTopDown().filter { it.isFile && !it.name.endsWith(".tmp") }.forEach { f ->
                val name = f.relativeTo(root).invariantSeparatorsPath
                if (name.startsWith("ai/traces/")) return@forEach
                val told = Said(whole, false)
                out[COURSE.replace(name, "<course>")] = if (f.extension in PICTURES) {
                    JsonPrimitive(MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) })
                } else {
                    told.element(COURSE.replace(f.readText(), "<course>").replace(DAY, "\"loadsDay\": <day>").let { if (f.name == "pace.txt") it.replace(Regex("^\\d+"), "<day>") else it })
                }
            }
            return out
        }
    }

    private companion object {
        const val HOW = "Write it again: cd app && NEUE_STUDY_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*StudyFixtureTest' --rerun"
        val PICTURES = setOf("png", "jpg")

        /** A course's id, which holds when it was begun. */
        val COURSE = Regex("\\b(?:lantern|short)-[0-9a-z]{6}\\b")
        val DAY = Regex("\"loadsDay\": \\d+")

        /** A page's picture that is no picture: nothing here looks at it. */
        val SHOT = "a picture of the page".toByteArray()

        fun JsonObject.str(key: String): String = getValue(key).jsonPrimitive.content
        fun JsonObject.maybe(key: String): String = this[key]?.jsonPrimitive?.contentOrNull.orEmpty()
    }
}

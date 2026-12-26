package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.crew.CrewBounds
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.StudyClaims
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.secretKey
import com.kaiharimoto.neue.ai.startTuning
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.Said
import com.kaiharimoto.neue.tools.card
import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put
import java.io.File
import java.net.InetSocketAddress
import java.util.TreeMap
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * Whole crews, for the Rust rewrite (`docs/rust/R6.md`, R6.8k): the made-up crews of `fixtures/crews/scripts.json` — what the
 * person starts, and what each agent's made-up model says and calls — played on Kotlin's own app. `fixtures/crews/played.json`
 * holds what each model was sent, the crew's log and what it folds to, what the person was asked, and every file left;
 * `rust/crates/neue-runs/src/crews_played_tests.rs` plays the same. With no variable set the file must be what Kotlin does now; with
 * `NEUE_CREWS_WRITE=1` it is written.
 *
 * What agents at work at once do between them has no order, so requests are told by who is asked and the log by whose line it
 * is; its numbers and its moments are left out. Every card and word here is made up, and nothing leaves this machine.
 */
class CrewFixtureTest {
    private val folder = File("../../fixtures/crews")
    private val whole = System.getenv("NEUE_CREWS_WHOLE")?.let(::File)?.also { it.mkdirs() }

    @Test
    fun crewsRunAsTheyDid() {
        val given = Json.parseToJsonElement(File(folder, "scripts.json").readText()).jsonObject
        val only = System.getenv("NEUE_CREWS_ONLY")
        val now = buildString {
            append("{\"format\":1,\n\"cards\":[\n").append(DeckToolScenes.cards.joinToString(",\n") { card(it).toString() }).append("\n],\n\"scenes\":[\n")
            append(given.getValue("scenes").jsonArray.map { it.jsonObject }.filter { only == null || only in it.str("name") }.joinToString(",\n") { Play(it).played() })
            append("\n]}\n")
        }
        val file = File(folder, "played.json")
        if (System.getenv("NEUE_CREWS_WRITE") == "1") return file.writeText(now)
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "line ${n + 1} is not what Kotlin does. $HOW") }
        assertEquals(file.readText().length, now.length, HOW)
    }

    private inner class Play(val scene: JsonObject) {
        val rules = scene.getValue("rules").jsonArray.map { it.jsonObject }
        /** What each model was asked, by its rule's name. */
        val asked = ConcurrentHashMap<String, CopyOnWriteArrayList<JsonElement>>()
        val questions = ArrayList<JsonElement>()
        val over = CountDownLatch(1)
        val priced = scene["priced"]?.jsonPrimitive?.booleanOrNull == true
        /** Where the app is closed: a rule's name, and how often it was asked by then. */
        val cut = scene["cut"]?.jsonPrimitive?.content?.let(::counted)
        @Volatile var isCut = false
        @Volatile var crew = ""

        /** What the person starts beside the crew, the first of it next, and what stood in the panel as each began. */
        val beside = ArrayDeque(scene["beside"]?.jsonArray.orEmpty().map { it.jsonObject })
        val stood = ArrayList<JsonElement>()
        @Volatile var courses = 0
        var dueAt = 0L
        /** The conversations begun beside the crew's, in their order: their ids have none. */
        val begun = CopyOnWriteArrayList<String>()
        fun named(raw: String) = begun.foldIndexed(if (crew.isEmpty()) raw else raw.replace(crew, "<crew>")) { i, text, id -> text.replace(id, "<beside ${i + 1}>") }

        fun starts(h: NeueHolders, scope: CoroutineScope) {
            val next = beside.firstOrNull() ?: return
            val due = when {
                next["over"] != null -> h.ai.crews.budgeted(crew) == null && !h.ai.running && h.ai.crews.of(crew).snapshot().active.isEmpty()
                next["at"] != null -> times(counted(next.str("at")))
                else -> true
            }
            if (!due) return
            // A moment after, when whoever was asked goes by the answer.
            if (dueAt == 0L) dueAt = System.nanoTime()
            if (System.nanoTime() - dueAt < 400_000_000L) return
            dueAt = 0L
            beside.removeFirst()
            val before = h.ai.problem?.let { text(it.first) } ?: JsonNull
            when (next.str("does")) {
                "study" -> h.ai.startTuning(AiSession.MODE_STUDY, TuneIntensity.QUICK)
                "write" -> h.ai.startTuning(AiSession.MODE_WRITE, TuneIntensity.QUICK)
                "read" -> { reads = true; h.shootout.chooseDeck("lantern-deck") }
                "course" -> {
                    courses++
                    scope.launch {
                        val why = h.ai.crews.studyTask("made-up", StudyClaims.profile("lantern-deck", "made-up"), StudyClaims.study("lantern-deck"), "Study Made up") {
                            while (!times(counted(next.str("until")))) delay(5)
                            delay(400)
                        }
                        stood.add(JsonArray(listOf(JsonPrimitive("course"), why?.let(::text) ?: JsonNull)))
                        courses--
                    }
                }
            }
            h.ai.session?.id?.takeIf { next.str("does") in setOf("study", "write") && it != crew }?.let(begun::add)
            if (next.str("does") in setOf("study", "write")) stood.add(JsonArray(listOf(next.getValue("does"), JsonPrimitive(h.ai.session?.id != crew), before)))
        }
        /** The deck is chosen on Shootout's page, and read once it stands there. */
        var reads = false

        fun reading(h: NeueHolders): Boolean {
            if (reads && h.shootout.bench != null) {
                reads = false
                h.shootout.deckReading.ask()
            }
            return reads || (scene["beside"] != null && "\"read\"" in "${scene["beside"]}" && h.shootout.deckReading.asking)
        }

        /** Whether all that was started beside it is over too. */
        fun still(h: NeueHolders) = beside.isEmpty() && courses == 0 && !reading(h)

        fun counted(words: String) = words.substringBefore(':') to words.substringAfter(':').toInt()
        fun times(of: Pair<String, Int>) = asked[of.first].orEmpty().size >= of.second

        fun text(raw: String): JsonElement = Said(whole, false).element(named(raw))
        fun plain(e: JsonElement): JsonElement = when (e) {
            is JsonObject -> JsonObject(TreeMap<String, JsonElement>().apply { e.forEach { (k, v) -> put(k, plain(v)) } })
            is JsonArray -> JsonArray(e.map(::plain))
            is JsonNull -> e
            is JsonPrimitive -> if (e.isString) text(e.content) else e
        }

        fun played(): String {
            val data = Platform.dataDir
            listOf("ai", "logs", "operator").forEach { File(data, it).deleteRecursively() }
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.executor = Executors.newCachedThreadPool()
            server.createContext("/v1/chat/completions") { ex -> runCatching { answer(ex) }.onFailure { ex.close() } }
            server.start()
            val out = StringBuilder()
            try {
                runBlocking {
                    var (scope, h) = opens(server.address.port)
                    if (beside.firstOrNull()?.let { it["at"] == null && it["over"] == null } == true) {
                        settle(h) { starts(h, scope); courses > 0 }
                        delay(400)
                    }
                    val profile = Json.decodeFromJsonElement(RunProfile.serializer(), scene.getValue("profile"))
                    val id = withContext(Dispatchers.Main) { h.ai.startCrew(scene.str("brief"), profile) } ?: error("not begun")
                    crew = id
                    if (cut != null) {
                        settle(h) { isCut }
                        delay(1_500)
                        // The app is closed as it stands, and opened again: what the old one writes after is not there.
                        val kept = File(data, "ai-kept").apply { deleteRecursively() }
                        File(data, "ai").copyRecursively(kept)
                        withContext(Dispatchers.Main) { h.ai.crews.forget(); h.ai.stop(); h.ai.backgroundJobs.toList().forEach { it.cancel() } }
                        delay(500)
                        scope.cancel()
                        delay(500)
                        File(data, "ai").deleteRecursively()
                        kept.copyRecursively(File(data, "ai"))
                        kept.deleteRecursively()
                        opens(server.address.port).let { scope = it.first; h = it.second }
                        // Its conversation is opened by the person: at once, or once its agents have ended.
                        val first = scene.str("opened") == "at once"
                        withContext(Dispatchers.Main) { if (first) h.ai.open(id); h.ai.crews.reopen() }
                        settle(h) { h.ai.crews.has(id) && h.ai.crews.of(id).snapshot().let { s -> s.active.isEmpty() && s.tasks.all { it.state.word == "done" } } }
                        withContext(Dispatchers.Main) { if (!first) h.ai.open(id) }
                        // Longer than the moment before a cue.
                        delay(2_500)
                    }
                    settle(h) { starts(h, scope); still(h) && !h.ai.running && h.ai.crews.budgeted(id) == null && h.ai.crews.of(id).snapshot().active.isEmpty() }
                    delay(400)
                    val log = logged(id)
                    val others = File(data, "ai/crews").listFiles().orEmpty().filter { it.isDirectory && it.name != id }
                        .map { d -> Said(whole, false).text(named(d.name)) to byWhom(logged(d.name)) }.filter { it.second.isNotEmpty() }
                        .sortedBy { it.first }
                    out.append("{\"name\":${scene["name"]},\n\"asked\":{\n")
                    out.append(asked.toSortedMap().entries.joinToString(",\n") { (who, all) -> "\"$who\":[\n${all.joinToString(",\n")}\n]" })
                    out.append("\n},\n\"log\":{\n")
                    out.append(byWhom(log).entries.joinToString(",\n") { (who, all) -> "\"$who\":[\n${all.joinToString(",\n") { line(it).toString() }}\n]" })
                    out.append("\n},\n\"crew\":${shown(h.ai.crews.of(id).snapshot())},\n\"asks\":${JsonArray(questions)},\n")
                    out.append("\"plan\":${JsonArray(h.ai.todos.map(::text))},\n\"problem\":${h.ai.problem?.let { text(it.first) } ?: JsonNull},\n")
                    out.append("\"writes\":${writes(h, id)}")
                    if (scene["beside"] != null) {
                        out.append(",\n\"beside\":${JsonArray(stood)},\n\"others\":{\n")
                        out.append(others.joinToString(",\n") { (name, by) -> "\"$name\":${JsonObject(by.mapValues { (_, all) -> JsonArray(all.map(::line)) })}" }).append("\n}")
                    }
                    val then = scene["then"]?.jsonArray.orEmpty().map { it.jsonArray }.map { t ->
                        val n = t[1].jsonPrimitive.int
                        val why = withContext(Dispatchers.Main) { if (t[0].jsonPrimitive.content == "keep") h.ai.crews.reviews.keep(id, n) else h.ai.crews.reviews.undo(id, n) }
                        JsonArray(listOf(t[0], t[1], why?.let(::text) ?: JsonNull, writes(h, id)))
                    }
                    if (then.isNotEmpty()) out.append(",\n\"then\":[\n${then.joinToString(",\n")}\n]")
                    delay(400)
                    scope.cancel()
                    if (scene["again"] != null) {
                        val (more, again) = opens(server.address.port)
                        withContext(Dispatchers.Main) { again.ai.open(id) }
                        delay(300)
                        out.append(",\n\"again\":${shown(again.ai.crews.of(id).snapshot())}")
                        more.cancel()
                    }
                    out.append(",\n\"left\":{\n${files().entries.joinToString(",\n") { (k, v) -> "\"$k\":$v" }}\n}}")
                }
            } finally {
                over.countDown()
                server.stop(0)
            }
            return out.toString()
        }

        fun opens(port: Int): Pair<CoroutineScope, NeueHolders> {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val connection = AiConnection("made-up", if (priced) "openai" else "custom", label = "Paper Lamp", model = if (priced) PRICED else "made-up", baseUrl = "http://127.0.0.1:$port/v1")
            val settings = NeuePreferences(ai = AiPrefs(enabled = true, connections = listOf(connection), active = connection.id, factCheck = false, studyAsCrew = scene["crews"]?.jsonPrimitive?.booleanOrNull == true))
            fun of(vararg n: Int) = n.map { DeckToolScenes.cards[it - 1].id }
            val deck = Deck(main = of(1, 1, 1, 2, 2, 13, 4, 6), extra = of(8), side = emptyList<CardId>())
            val h = TestHolders.make(scope, cards = DeckToolScenes.cards, fill = { decks, preferences ->
                decks.save("lantern-deck", "Lanterns", deck, null)
                preferences.saveNeue(settings)
            })
            runBlocking {
                withContext(Dispatchers.Main) {
                    h.neue.update { settings }
                    if (priced) SecretStore.put(h.ai.secretKey(connection.id), "sk-planted-7f3a91c2")
                    h.builder.load("lantern-deck")
                    scene["stall"]?.jsonPrimitive?.long?.let { h.ai.crews.bounds = CrewBounds(stallMs = it) }
                }
                settle(h) { h.builder.deckId == "lantern-deck" }
            }
            return scope to h
        }

        /** Until [done], what the person is asked meanwhile answered as the scene says, no when it says nothing. */
        suspend fun settle(h: NeueHolders, done: () -> Boolean) = try {
            withTimeout(90_000) {
                while (!withContext(Dispatchers.Main) { asks(h); done() }) delay(5)
            }
        } catch (t: Throwable) {
            throw IllegalStateException("${scene["name"]} never came to rest: ${asked.mapValues { it.value.size }}\n${h.ai.problem}\n${h.ai.crews.of(crew).entries.value.takeLast(8).joinToString("\n")}", t)
        }

        fun asks(h: NeueHolders) {
            fun reply(who: String, title: String, detail: String): Boolean {
                val yes = scene["person"]?.jsonArray?.getOrNull(questions.size)?.jsonPrimitive?.booleanOrNull == true
                questions.add(JsonArray(listOf(JsonPrimitive(who), text(title), text(detail), JsonPrimitive(yes))))
                return yes
            }
            h.ai.confirm?.takeIf { it !== was }?.let { was = it; it.reply(reply("", it.title, it.detail)) }
            h.ai.crews.tray.toList().filter { rows.add(it.id) }.forEach { it.reply(reply(it.who, it.title, it.detail)) }
        }
        private var was: Any? = null
        private val rows = HashSet<String>()

        fun logged(id: String): List<CrewEntry> =
            File(Platform.dataDir, "ai/crews/$id").listFiles().orEmpty().filter { it.name.startsWith("log-") }.sortedBy { it.name }
                .flatMap { CrewLog.read(it.readText()) }.filter { it.kind != CrewEntry.ALIVE }

        /**
         * [log] by whose line it is. A Stop ends the root's wait and its run at once, and either is written first, which nothing
         * reads (`CrewBudgetTest`): told here with the run's end first.
         */
        fun byWhom(log: List<CrewEntry>): Map<String, List<CrewEntry>> = log.groupByTo(TreeMap(), ::whose).onEach { (_, all) ->
            for (i in 1 until all.size) if (all[i - 1].kind == CrewEntry.ROOT_WOKE && all[i].kind == CrewEntry.ROOT_IDLE) all[i - 1] = all[i].also { all[i] = all[i - 1] }
        }

        /** Whose line it is: a task's that it is from or for, else who wrote it. */
        fun whose(e: CrewEntry) = listOf(e.from, e.to).firstOrNull { it.startsWith("t") } ?: e.from

        fun line(e: CrewEntry): JsonElement = plain(JsonObject(Json.parseToJsonElement(CrewLog.line(e)).jsonObject - "seq" - "at"))

        fun usage(u: Usage) = JsonArray(listOf(u.input, u.output, u.cacheRead, u.cacheWrite, u.costUsd).map(::JsonPrimitive))

        fun shown(s: CrewSnapshot): JsonElement = plain(buildJsonObject {
            put("tasks", JsonArray(s.tasks.map { t ->
                buildJsonObject {
                    put("id", t.id); put("parent", t.parent); put("role", t.role); put("brief", t.brief); put("steps", t.steps); put("state", t.state.word)
                    put("progress", t.progress); put("spent", usage(t.spent)); put("report", t.report); put("why", t.why); put("ended", t.endedAt != null)
                    put("lane", t.lane); put("model", t.model); put("served", t.served); put("part", t.part); put("resumable", t.resumable)
                    put("waitingOn", t.waitingOn); put("claims", JsonArray(t.claims.map(::JsonPrimitive))); put("waitingFor", t.waitingFor)
                }
            }))
            put("spent", usage(s.spent)); put("overrun", usage(s.overrun)); put("limit", s.limit); put("asking", s.asking); put("unpriced", s.unpriced)
            put("over", s.over); put("why", s.overWhy)
        })

        fun writes(h: NeueHolders, id: String) = plain(JsonArray(h.ai.crews.reviews.of(id).map { w ->
            JsonArray(listOf(JsonPrimitive(w.n), JsonPrimitive(w.task), JsonPrimitive(w.tool), JsonPrimitive(w.resource), JsonPrimitive(w.words), JsonPrimitive(w.path), JsonPrimitive(w.kind), JsonPrimitive(w.state), JsonPrimitive(w.why), JsonArray(w.outside.map(::JsonPrimitive))))
        }))

        /** Ai's files but the traces and the crew's own log, which are told above. */
        fun files(): Map<String, JsonElement> {
            val out = TreeMap<String, JsonElement>()
            val root = Platform.dataDir
            val names = Said(whole, false)
            File(root, "ai").walkTopDown().filter { it.isFile && !it.name.endsWith(".tmp") }.forEach { f ->
                val name = f.relativeTo(root).invariantSeparatorsPath
                if (name.startsWith("ai/traces/") || f.name.startsWith("log-")) return@forEach
                out[names.text(named(name))] = text(f.readText())
            }
            return out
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
            val rule = rules.firstOrNull { it.str("when") in brief }
            val who = rule?.str("name") ?: "nobody"
            val last = messages.indexOfLast { it.str("role") == "assistant" }
            val rest = JsonObject(body - "messages" + mapOf(
                "round" to JsonPrimitive(round),
                "tools" to JsonArray(body["tools"]?.jsonArray.orEmpty().map { it.jsonObject.getValue("function").jsonObject.getValue("name") }),
                "described" to JsonPrimitive(body["tools"]?.toString().orEmpty().length > 2),
            ))
            // The first time all of it, and then what is new.
            val told = if (round == 0) rest + ("messages" to JsonArray(messages)) else JsonObject(rest - "tools" - "described") + ("messages" to JsonArray(messages.drop(last)))
            val mine = asked.getOrPut(who) { CopyOnWriteArrayList() }
            while (crew.isEmpty()) Thread.sleep(2)
            mine += plain(JsonObject(told))
            if (cut != null && !isCut && who == cut.first && mine.size == cut.second) {
                isCut = true
                over.await()
                return ex.close()
            }
            val says = rule?.getValue("rounds")?.jsonArray?.getOrNull(round)?.jsonObject ?: JsonObject(mapOf("say" to JsonPrimitive("Nothing to do.")))
            says["after"]?.jsonPrimitive?.content?.let(::counted)?.let { while (!times(it) && over.count > 0) Thread.sleep(3) }
            says["rests"]?.jsonPrimitive?.long?.let(Thread::sleep)
            if (says["holds"] != null) {
                over.await()
                return ex.close()
            }
            says["status"]?.jsonPrimitive?.intOrNull?.let { status ->
                val said = says.str("body").toByteArray()
                ex.responseHeaders.add("Content-Type", "application/json")
                ex.sendResponseHeaders(status, said.size.toLong())
                return ex.responseBody.use { it.write(said) }
            }
            val calls = says["calls"]?.jsonArray.orEmpty().map { it.jsonObject }
            val used = says["usage"]?.jsonArray?.map { it.jsonPrimitive.int } ?: listOf(100, 10)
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
                if (calls.isEmpty()) send(delta(buildJsonObject { put("content", says.str("say")) }))
                send(JsonObject(delta(JsonObject(emptyMap()), if (calls.isEmpty()) "stop" else "tool_calls") + mapOf("usage" to buildJsonObject { put("prompt_tokens", used[0]); put("completion_tokens", used[1]) })))
                w.write("data: [DONE]\n\n")
            }
        }
    }

    private companion object {
        const val HOW = "Write it again: NEUE_CREWS_WRITE=1 tools/rewrite/neue-tests.sh '*CrewFixtureTest'"

        /** A model with a price of its own, for a budget in dollars. */
        const val PRICED = "o3"

        fun JsonObject.str(key: String): String = getValue(key).jsonPrimitive.content
    }
}

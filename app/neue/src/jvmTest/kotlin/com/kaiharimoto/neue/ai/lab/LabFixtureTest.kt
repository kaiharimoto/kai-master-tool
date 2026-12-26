package com.kaiharimoto.neue.ai.lab

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.lab.LabPaths
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.mastertool.core.ai.lab.LabReading
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.lab.VariantDecision
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.Said
import com.kaiharimoto.neue.tools.card
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.util.TreeMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * The harness lab from end to end, for the Rust rewrite (`docs/rust/R6.md`, R6.7e): the made-up trials of
 * `fixtures/lab/trials.json` — what is asked of the lab, and what a made-up model answers — played on Kotlin's own app.
 * `fixtures/lab/played.json` holds what the model was sent, what the lab said, and every file left in the lab's folder and in
 * Ai's; `rust/crates/neue-pages/tests/lab.rs` plays the same. With no variable set the file must be what Kotlin answers now;
 * with `NEUE_LAB_WRITE=1` it is written.
 *
 * Every name, card and word here is made up, and nothing leaves this machine.
 */
class LabFixtureTest {
    private val folder = File("../../fixtures/lab")
    private val whole = System.getenv("NEUE_LAB_WHOLE")?.let(::File)?.also { it.mkdirs() }

    @Test
    fun aTrialIsRunAsItWas() {
        val given = Json.parseToJsonElement(File(folder, "trials.json").readText()).jsonObject
        val only = System.getenv("NEUE_LAB_ONLY")
        val now = buildString {
            append("{\"format\":1,\n\"cards\":[\n").append(DeckToolScenes.cards.joinToString(",\n") { card(it).toString() }).append("\n],\n\"scenes\":[\n")
            append(given.getValue("scenes").jsonArray.map { it.jsonObject }.filter { only == null || only in it.str("name") }.joinToString(",\n") { Play(it).played() })
            append("\n]}\n")
        }
        val file = File(folder, "played.json")
        if (System.getenv("NEUE_LAB_WRITE") == "1") return file.writeText(now)
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "line ${n + 1} is not what Kotlin does. $HOW") }
        assertEquals(file.readText().length, now.length, HOW)
    }

    private inner class Play(val scene: JsonObject) {
        val log = CopyOnWriteArrayList<JsonElement>()
        val same = Said(whole, false)
        val talks = scene.getValue("talks").jsonArray.map { it.jsonObject }

        /** How many conversations were begun, and how many times the model was asked. */
        val begun = AtomicInteger()
        val asked = AtomicInteger()

        /** Where the trial under way is stopped, or another of Ai's runs begins. */
        @Volatile var at = -1

        fun note(what: String, vararg of: Pair<String, JsonElement>) {
            log += JsonObject(TreeMap(mapOf<String, JsonElement>("did" to JsonPrimitive(what)) + of))
        }

        fun text(raw: String): JsonElement = same.element(plainly(raw))

        fun played(): String {
            val data = Platform.dataDir
            listOf("ai", "logs", "lab").forEach { File(data, it).deleteRecursively() }
            scene.getValue("files").jsonObject.forEach { (path, t) -> put(path, t.jsonPrimitive.content) }
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val settings = NeuePreferences(
                ai = Json.decodeFromJsonElement(AiPrefs.serializer(), scene.getValue("ai")),
                lab = scene["lab"]?.let { Json.decodeFromJsonElement(LabPrefs.serializer(), it) } ?: LabPrefs(),
            )
            val h = TestHolders.make(scope, cards = DeckToolScenes.cards, fill = { decks, preferences ->
                decks.save(DECK, "Lanterns", deck(1, 1, 1, 2, 2, 13, 6), null)
                decks.save("tide-deck", "Tide", Deck(main = codes(4, 7, 7, 5), extra = codes(9), side = emptyList()), null)
                if (scene["web"] != null) preferences.saveWebs(WebLibrary(listOf(DeckWeb("web-1", "The regional", entries = listOf(WebEntry(DECK, mine = true), WebEntry("tide-deck", share = 20))))))
                preferences.saveNeue(settings)
            })
            runBlocking {
                withContext(Dispatchers.Main) {
                    h.neue.update { settings }
                    h.builder.load(DECK)
                }
                settle { h.builder.deckId == DECK && (scene["web"] == null || h.webs.library.webs.isNotEmpty()) }
                val labs = Labs(h, make = { c, effort -> Scripted(c, effort) }, close = {})
                scene.getValue("steps").jsonArray.map { it.jsonObject }.forEach { step ->
                    val spent = labs.day()
                    val said = withContext(Dispatchers.Main) { does(h, labs, step) }
                    if ("start" in step && said == null) {
                        settle { step["does"] == null || asked.get() >= at }
                        when (step["does"]?.jsonPrimitive?.content) {
                            "stop" -> withContext(Dispatchers.Main) { labs.stop() }
                            "busy" -> withContext(Dispatchers.Main) { h.ai.running = true }
                        }
                        at = -1
                        settle { !labs.busyRunning }
                        // One stopped is still writing what it has, and counts what it spent last of all.
                        settle { step["does"] == null || labs.day() != spent }
                    }
                    note(step.keys.first(), "said" to (said?.let(::text) ?: JsonNull), "last" to text(labs.said))
                }
                scope.cancel()
            }
            return "{\"name\":${scene["name"]},\"log\":[\n${log.joinToString(",\n")}\n],\n\"left\":{\n${files().entries.joinToString(",\n") { (k, v) -> "${JsonPrimitive(k)}:$v" }}\n}}"
        }

        fun put(path: String, text: String) = File(Platform.dataDir, path).apply { parentFile.mkdirs() }.writeText(text)
        fun codes(vararg n: Int) = n.map { DeckToolScenes.cards[it - 1].id }
        fun deck(vararg n: Int) = Deck(main = codes(*n), extra = codes(8), side = codes(7))

        /** One thing asked of the lab: what it said, or null for nothing. */
        suspend fun does(h: NeueHolders, labs: Labs, step: JsonObject): String? {
            val key = step.keys.first()
            val value = step.getValue(key)
            val one by lazy { value.jsonPrimitive.content }
            val all by lazy { value.jsonArray }
            fun word(n: Int) = all[n].jsonPrimitive.contentOrNull
            fun <T> told(r: Result<T>, words: (T) -> String) = r.fold(words) { "refused: ${it.message}" }
            fun ran(run: String) = labs.adoptable(all[0].jsonPrimitive.content, run)
            return when (key) {
                "variant" -> told(if (one == "{") labs.saveVariant(one).recoverCatching { error("The variant did not read") } else labs.saveVariant(one)) { "kept ${it.id}" }
                "make" -> told(labs.make(Json.decodeFromJsonElement(TrialPlan.serializer(), value))) { LabPaths.json.encodeToString(TrialPlan.serializer(), it) }
                "start" -> {
                    at = step["at"]?.jsonPrimitive?.int?.let { asked.get() + it } ?: -1
                    labs.start(one)
                }
                "lab" -> null.also { labs.setBudget(Json.decodeFromJsonElement(LabPrefs.serializer(), value)) }
                "busy" -> null.also { h.ai.running = value.jsonPrimitive.boolean }
                "unplug" -> null.also { h.neue.update { s -> s.copy(ai = s.ai.copy(connections = s.ai.connections.filter { it.id != one })) } }
                "put" -> null.also { value.jsonObject.forEach { (path, t) -> put(path, t.jsonPrimitive.content) } }
                "deck" -> null.also { h.deps.deckRepository.save(DECK, "Lanterns", deck(*all.map { it.jsonPrimitive.int }.toIntArray()), null) }
                "edit" -> null.also {
                    val path = GuideBook.path(DECK)
                    val book = GuideBook.read(h.ai.files.read(path))!!
                    h.ai.files.write(path, GuideBook.write(book.copy(chapters = book.chapters.map { c -> if (c.title == word(0)) c.copy(summary = word(1)!!) else c })))
                }
                "runs" -> labs.runs(one).joinToString("\n") { (r, m) -> "${r.seq} ${r.arm} ${r.end} ${r.why} ${r.rounds} ${r.cents} ${m?.words}" }
                "reading" -> labs.reading(one)?.let { LabPaths.json.encodeToString(LabReading.Reading.serializer(), it) }
                "status" -> labs.status()
                "seen" -> null.also { labs.seen(one) }
                "next" -> labs.operatorNext(one)?.let { "${it.pair}, ${it.ask}\n${it.left}\n=====\n${it.right}\nDeck(main=${it.deck.main}, extra=${it.deck.extra}, side=${it.deck.side})" }
                "verdict" -> labs.operatorVerdict(word(0)!!, all[1].jsonPrimitive.int, all[2].jsonPrimitive.int, word(3)!!, word(4)!!, word(5)!!)
                "picks" -> labs.toPick(one).joinToString("\n") { "${it.pair} ${it.left} ${it.right}" }
                "pick" -> null.also {
                    val pair = all[1].jsonPrimitive.int
                    val runs = labs.runs(word(0)!!).map { it.first }.filter { it.pair == pair }.associate { it.arm to "${it.seq.toString().padStart(2, '0')}-${it.arm}" }
                    val (left, right) = runs.values.toList()
                    labs.pick(word(0)!!, com.kaiharimoto.mastertool.core.ai.lab.LabJudge.Pick(pair, left, right, word(2)?.let(runs::getValue), word(4)!!, reads = word(3)?.let(runs::getValue)))
                }
                "decide" -> labs.decide(value.jsonObject.let { VariantDecision(0, it.str("variant"), it.str("decision"), it.str("trial"), it.str("evidence"), it.str("by")) })
                "adoptable" -> ran(word(1)!!).joinToString("\n") { "${it.title}: ${it.summary}" }
                "keep" -> labs.keepDraft(word(0)!!, word(1)!!, ran(word(1)!!).getOrNull(all[2].jsonPrimitive.int)?.id ?: "none")
                "undo" -> labs.undoDraft(word(0)!!, word(1)!!, word(2)!!)
                else -> error("nothing does $key")
            }
        }

        suspend fun settle(done: () -> Boolean) = try {
            withTimeout(60_000) { while (!withContext(Dispatchers.Main) { done() }) delay(3) }
        } catch (t: Throwable) {
            throw IllegalStateException("${scene["name"]} never came to rest:\n" + log.takeLast(6).joinToString("\n") { it.toString().take(600) }, t)
        }

        /** `trials.json`'s model: one conversation after another, each answered by how far it is. */
        private inner class Scripted(val connection: AiConnection, val effort: Boolean) : ModelBackend {
            override val runsOwnLoop = false
            val talk = begun.getAndIncrement()

            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                val its = talks.getOrNull(talk) ?: error("no talk ${talk + 1}")
                val round = request.history.count { it.role == Role.ASSISTANT }
                val history = request.history.joinToString("\n") { t -> "${t.role}\n" + t.parts.joinToString("\n", transform = ::part) }
                note(
                    "asked", "talk" to JsonPrimitive(talk + 1), "by" to JsonPrimitive("${connection.id} ${request.model} ${request.effort} $effort"),
                    "system" to text(request.system), "history" to text(history), "tools" to text(request.tools.joinToString("\n") { "${it.name}: ${it.description}" }),
                )
                val n = asked.incrementAndGet()
                if (n == at) while (at == n) delay(2)
                if (stopping()) awaitCancellation()
                // What a rewrite is written with is what its reading was told.
                val base = Regex(",\"base\":\"(\\w+)\"").findAll(history).lastOrNull()?.groupValues?.get(1).orEmpty()
                val calls = its["rounds"]?.jsonArray?.getOrNull(round)?.jsonArray.orEmpty().map { it.jsonObject }
                val usage = its["usage"]?.jsonArray?.map { it.jsonPrimitive.int.toLong() }?.let { (i, o, c) -> Usage(input = i, output = o, cacheRead = c) } ?: Usage(input = 100, output = 10)
                its["fail"]?.let { return@flow emit(BackendEvent.Failed(it.jsonPrimitive.content)) }
                val parts = calls.mapIndexed { i, c -> Part.ToolUse("call_${round}_$i", c.str("name"), Json.parseToJsonElement(c.getValue("input").toString().replace("<base>", base)).jsonObject) }
                val turn = if (parts.isEmpty()) ChatTurn.assistant(its.str("say")) else ChatTurn(Role.ASSISTANT, parts)
                emit(BackendEvent.Finished(if (parts.isEmpty()) StopReason.END else StopReason.TOOL_USE, turn, usage, served = its["served"]?.jsonPrimitive?.content.orEmpty()))
            }

            suspend fun stopping(): Boolean = kotlinx.coroutines.currentCoroutineContext()[kotlinx.coroutines.Job]?.isActive == false

            fun part(p: Part): String = when (p) {
                is Part.Text -> "text ${p.text}"
                is Part.Context -> "context ${p.text}"
                is Part.ToolUse -> "use ${p.id} ${p.name} ${p.input}"
                is Part.ToolResult -> "result ${p.id} ${p.name} ${p.isError} ${p.summary}\n${p.content}"
                else -> p::class.simpleName.orEmpty()
            }
        }

        private fun files(): Map<String, JsonElement> {
            val out = TreeMap<String, JsonElement>()
            val root = Platform.dataDir
            listOf("ai", "lab").forEach { at ->
                File(root, at).walkTopDown().filter { it.isFile && !it.name.endsWith(".tmp") }.forEach { f ->
                    val name = f.relativeTo(root).invariantSeparatorsPath
                    if (!name.startsWith("ai/traces/")) out[name] = Said(whole, false).element(plainly(f.readText()))
                }
            }
            return out
        }
    }

    private companion object {
        const val DECK = "lantern-deck"
        const val HOW = "Write it again: cd app && NEUE_LAB_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*LabFixtureTest' --rerun"

        /** How long something took, and the day of the week, which hold when they were. */
        val TOOK = Regex("\"ms\": \\d+")
        val MINUTES = Regex("\\{\\s*\"name\": \"minutes\"[^}]*\\}")
        val DAY = Regex("\\((?:Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day\\)")
        fun plainly(raw: String) = raw.replace(TOOK, "\"ms\": 0").replace(MINUTES, "<minutes>").replace(DAY, "(<weekday>)")

        fun JsonObject.str(key: String): String = getValue(key).jsonPrimitive.content
    }
}

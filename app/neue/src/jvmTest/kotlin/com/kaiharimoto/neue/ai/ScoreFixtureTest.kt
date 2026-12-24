package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection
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
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.security.MessageDigest
import java.util.TreeMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * Test scores' runs and the two trials beside them, for the Rust rewrite (`docs/rust/R6.md`, R6.7e): the made-up sets of
 * `fixtures/scores/asked.json`, and what a made-up model says to them, on Kotlin's own app. `fixtures/scores/played.json` holds
 * what the model was sent, what each tool answered and what was kept; `rust/crates/neue-ai/tests/scores.rs` plays the same. What
 * is about the app's own puzzles, decks and pictures, which name real cards, is held by its sum alone. With no variable set
 * the file must be what Kotlin answers now; with `NEUE_SCORES_WRITE=1` it is written.
 */
class ScoreFixtureTest {
    private val folder = File("../../fixtures/scores")
    private val whole = System.getenv("NEUE_SCORES_WHOLE")?.let(::File)?.also { it.mkdirs() }

    @Test
    fun aSetIsRunAsItWas() {
        val given = Json.parseToJsonElement(File(folder, "asked.json").readText()).jsonObject
        val now = buildString {
            append("{\"format\":1,\n\"cards\":[\n").append(DeckToolScenes.cards.joinToString(",\n") { card(it).toString() }).append("\n],\n\"scenes\":[\n")
            append(given.getValue("scenes").jsonArray.map { it.jsonObject }.joinToString(",\n") { Play(it).played() })
            append("\n]}\n")
        }
        val file = File(folder, "played.json")
        if (System.getenv("NEUE_SCORES_WRITE") == "1") return file.writeText(now)
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "line ${n + 1} is not what Kotlin does. $HOW") }
        assertEquals(file.readText().length, now.length, HOW)
    }

    private inner class Play(val scene: JsonObject) {
        val log = CopyOnWriteArrayList<JsonElement>()
        // How long an answer took is left out below: one that took no time at all is stored without it.
        val same = Said(whole, false, timed = false)
        val asked = AtomicInteger()
        var own = false
        @Volatile var stops = -1

        fun note(what: String, vararg of: Pair<String, JsonElement>) {
            log += JsonObject(TreeMap(mapOf<String, JsonElement>("did" to JsonPrimitive(what)) + of))
        }

        fun text(raw: String): JsonElement {
            val said = raw.replace(TOOK, "")
            if (!own) return same.element(said)
            val sum = MessageDigest.getInstance("SHA-256").digest(same.text(said).toByteArray()).joinToString("") { "%02x".format(it) }
            whole?.let { File(it, sum).writeText(same.text(said)) }
            return JsonPrimitive(sum)
        }

        fun played(): String {
            File(Platform.dataDir, "ai").deleteRecursively()
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
            runBlocking {
                scene.getValue("steps").jsonArray.map { it.jsonObject }.forEach { step ->
                    when {
                        "run" in step -> runs(h, step)
                        "crew" in step -> {
                            val price = (step["price"] as? JsonArray)?.map { it.jsonPrimitive.double }?.let { (i, o) -> Prices.Price(i, o) }
                            val (first, second) = h.ai.crewTrial(listOf(EvalSet("made", "", "", items(step.getValue("crew")))), connection(h, step), models(step), price)
                            arm("crew", first.items, first.dollars, first.scouts, first.overBudget)
                            arm("loop", second.items, second.dollars, second.scouts, second.overBudget)
                        }
                        else -> {
                            val (i, o) = step.getValue("price").jsonArray.map { it.jsonPrimitive.double }
                            val (first, second) = h.ai.advisorTrial(
                                listOf(EvalSet("made", "", "", items(step.getValue("advisor")))), connection(h, step), "answers", "advises", "alone", models(step),
                            ) { name -> if (name == "answers") Prices.Price(i, o) else Prices.Price(i * 2, o * 2) }
                            arm("advised", first.items, first.dollars, first.consults, 0)
                            arm("alone", second.items, second.dollars, second.consults, 0)
                        }
                    }
                }
                scope.cancel()
            }
            return "{\"name\":${scene["name"]},\"log\":[\n${log.joinToString(",\n")}\n]}"
        }

        fun arm(name: String, items: List<ItemOutcome>, dollars: Double?, asked: Int, over: Int) =
            note("arm", "name" to JsonPrimitive(name), "items" to text(Json.encodeToString(kotlinx.serialization.builtins.ListSerializer(ItemOutcome.serializer()), items)), "dollars" to JsonPrimitive(dollars.toString()), "asked" to JsonPrimitive(asked), "over" to JsonPrimitive(over))

        fun connection(h: NeueHolders, step: JsonObject): AiConnection {
            val c = AiConnection("made-up", step["provider"]?.jsonPrimitive?.content ?: "custom", model = step["model"]?.jsonPrimitive?.content ?: "made-up", baseUrl = "http://127.0.0.1:1/v1")
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(c), active = c.id, effort = "high")) }
            return c
        }

        fun models(step: JsonObject): (AiConnection) -> ModelBackend {
            val n = AtomicInteger()
            return { _ -> n.getAndIncrement().let { Scripted(it, step.getValue("talks").jsonObject.getValue("$it").jsonArray.map { t -> t.jsonObject }, false) } }
        }

        fun items(all: JsonElement): List<EvalItem> = all.jsonArray.map { it.jsonObject }.map { i ->
            i["of"]?.jsonPrimitive?.content?.let { of ->
                own = true
                val set = EvalSets.all.first { it.id == of }
                val id = i.str("id")
                return@map set.items.firstOrNull { it.id == id } ?: set.items.first().let { first ->
                    when (id) { "FIRST" -> first; else -> first.copy(id = id, grader = Grader.Optimize(id)) }
                }
            }
            val (kind, v) = i.getValue("grader").jsonObject.entries.single()
            EvalItem(
                i.str("id"), i.str("prompt"),
                when (kind) {
                    "percent" -> Grader.Percent(v.jsonArray[0].jsonPrimitive.double, v.jsonArray[1].jsonPrimitive.int)
                    "yesNo" -> Grader.YesNo(v.jsonPrimitive.boolean)
                    "number" -> Grader.Number(v.jsonPrimitive.int)
                    "decklist" -> Grader.Decklist(v.jsonObject.mapValues { it.value.jsonPrimitive.int })
                    else -> Grader.Planted(v.jsonArray[0].jsonPrimitive.boolean, v.jsonArray[1].jsonArray.map { it.jsonPrimitive.content })
                },
            )
        }

        suspend fun runs(h: NeueHolders, step: JsonObject) {
            own = false
            val run = step.getValue("run").jsonObject
            val set = EvalSet(run.str("set"), run.str("title"), "", items(run.getValue("items")), checker = run["checker"] != null)
            val c = connection(h, step)
            val talks = step.getValue("talks").jsonArray.map { it.jsonObject }
            stops = step["stop"]?.jsonPrimitive?.int?.let { asked.get() + it } ?: -1
            withContext(Dispatchers.Main) {
                h.ai.backend = "${c.id}:${c.model}:${c.baseUrl}:${c.program}" to Scripted(0, talks, step["loops"] != null)
                h.ai.startEval(set, c, step.getValue("tries").jsonPrimitive.int)
            }
            withTimeout(60_000) {
                if (stops > 0) {
                    while (asked.get() < stops) delay(3)
                    withContext(Dispatchers.Main) { h.ai.stopEval() }
                }
                while (withContext(Dispatchers.Main) { h.ai.evalJob != null }) delay(3)
            }
            note("ran", "note" to (h.ai.evalNote?.let(::text) ?: JsonNull), "kept" to (h.ai.files.read(EvalLog.path(c.id))?.let(::text) ?: JsonNull))
        }

        /** `asked.json`'s model: one talk after another, each answered by how far it is. */
        private inner class Scripted(val n: Int, val talks: List<JsonObject>, override val runsOwnLoop: Boolean) : ModelBackend {
            val talk = AtomicInteger(-1)

            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                val round = request.history.count { it.role == Role.ASSISTANT }
                if (round == 0) talk.incrementAndGet()
                val its = talks.getOrNull(talk.get()) ?: error("no talk ${talk.get() + 1} of $n in ${scene["name"]}")
                val results = request.history.lastOrNull()?.parts.orEmpty().filterIsInstance<Part.ToolResult>()
                note(
                    "asked", "by" to JsonPrimitive("$n ${talk.get() + 1} ${request.model} ${request.effort}"), "system" to text(request.system),
                    "said" to text(request.history.first().text), "tools" to JsonPrimitive(request.tools.joinToString(" ") { it.name }), "pictures" to JsonPrimitive(request.history.first().images.size),
                    // Whole where it is the made-up cards' own, since the port's tools are these.
                    "results" to JsonArray(results.map { r ->
                        val said = if (own) text(r.content) else JsonPrimitive(same.text(r.content))
                        JsonObject(TreeMap(mapOf("id" to JsonPrimitive(r.id), "name" to JsonPrimitive(r.name), "error" to JsonPrimitive(r.isError), "said" to said)))
                    }),
                )
                if (asked.incrementAndGet() == stops) awaitCancellation()
                val (i, o, r) = its["usage"]?.jsonArray?.map { it.jsonPrimitive.int.toLong() } ?: listOf(100L, 10L, 0L)
                if (its["fail"] != null && round == (its["failAt"]?.jsonPrimitive?.int ?: 0)) return@flow emit(BackendEvent.Failed(its.str("fail")))
                val calls = its.getValue("rounds").jsonArray.getOrNull(round)?.jsonArray.orEmpty().map { it.jsonObject }
                val parts = calls.mapIndexed { k, c -> Part.ToolUse("call_${talk.get()}_${round}_$k", c.str("name"), c.getValue("input").jsonObject) }
                val turn = if (parts.isEmpty()) ChatTurn.assistant(its.str("say")) else ChatTurn(Role.ASSISTANT, parts)
                emit(BackendEvent.Finished(if (parts.isEmpty()) StopReason.END else StopReason.TOOL_USE, turn, Usage(input = i, output = o, cacheRead = r)))
            }
        }
    }

    private companion object {
        const val HOW = "Write it again: cd app && NEUE_SCORES_WRITE=1 ./gradlew -Pmastertool.android=true :neue:jvmTest --tests '*ScoreFixtureTest' --rerun"
        val TOOK = Regex(",\"ms\":\\d+")
        fun JsonObject.str(key: String): String = getValue(key).jsonPrimitive.content
    }
}

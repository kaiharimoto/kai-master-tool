package com.kaiharimoto.neue.tools

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.deck.Legality
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckDecks
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.atWork
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.builder.legalityRules
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.prep.withOpponentCards
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.respondError
import io.ktor.http.HttpStatusCode
import java.io.File
import java.security.MessageDigest
import java.net.URLDecoder
import java.time.LocalDate
import java.time.ZoneOffset
import java.util.Collections
import java.util.TreeMap
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * What Ai's tools answer, for the Rust rewrite (`docs/rust/R6.md`, R6.7c): a made-up app, asked one call after another through
 * `AiHost.run` as a model's are, and for each call its answer, its line, whether it failed, what the person was asked, and
 * everything it changed. The scenes are written beside this file; `fixtures/tools/` holds them with Kotlin's answers, and
 * `rust/crates/neue-pages/tests/tools.rs` asks the same of the port.
 *
 * Every card, deck, web and word here is made up. An id made as a call runs, a moment and today are written as `<id 1>`, `<ms>`
 * and `<today>`; a text past [WHOLE] by its SHA-256 and its length.
 */

/** The longest text written whole. */
private const val WHOLE = 1_200

private val json = Json { encodeDefaults = true; ignoreUnknownKeys = true }

/** A deck that is kept before the app opens. */
class Kept(val id: String, val name: String, val deck: Deck, val extended: JsonObject? = null, val at: Long)

/** Who calls: the panel's conversation, an agent of a crew, a step of a course study, or Claude at the desk. */
sealed interface By {
    data object Panel : By
    class Agent(val role: String, val crew: String = "conv-crew", val mode: String = AiSession.MODE_CHAT, val connection: AiConnection? = null) : By
    class Study(val deck: String, val crew: Agent? = null, val room: Triple<Int, Int, String>? = null, val unit: String? = null) : By
    class Operator(val own: Boolean = true) : By
}

/** The person's Apply on the card of a proposal kept: no tool of Ai's, and asked of the host beside them. */
const val APPLY = "the person applies"

/** One call, and what the person says to what it asks, in order: true, false or words. */
class Call(val tool: String, val input: JsonObject, val by: By = By.Panel, val says: List<Any> = emptyList())

/** A made-up app, and what is asked of it. */
class Scene(
    val name: String,
    val decks: List<Kept> = emptyList(),
    /** The deck on the builder. */
    val open: String? = null,
    val webs: WebLibrary = WebLibrary(),
    val prep: PrepDoc = PrepDoc.EMPTY,
    val settings: NeuePreferences = NeuePreferences(),
    val format: Format = Format.TCG,
    val page: Page = Page.BUILDER,
    val session: AiSession? = null,
    val runConnection: AiConnection? = null,
    /** Files of the app's own folder, by their paths; what is in them may name a moment and a length ([filled]). */
    val files: Map<String, String> = emptyMap(),
    val banlists: List<BanlistDoc> = emptyList(),
    /** The profile the conversation's crew runs under. */
    val profile: RunProfile? = null,
    /** A Fine Tuning run's room in the guide: how long it was, what may be added, and what that is called. */
    val guideStart: Triple<Int, Int, String>? = null,
    /** The connection that answered last, by its id, and the model it said it was. */
    val served: Pair<String, String>? = null,
    /** The web, a page an address: its status and what it says; any other is not found. With none, nothing answers. */
    val web: Map<String, Pair<Int, String>>? = null,
    /** Its days are counted from today ([inDays]), and written so: `<today+14>`. */
    val near: Boolean = false,
    /** The deck and the opponent that Shootout is open on. */
    val shootout: Pair<String, String?>? = null,
    /** Whether its results are shown. */
    val results: Boolean = false,
    val calls: List<Call>,
)

/** [text] with `<ago 5000>` as the moment that long ago, and `<fill 9>` as that many letters. */
private fun filled(text: String): String = text.replace(Regex("<ago (\\d+)>")) { (System.currentTimeMillis() - it.groupValues[1].toLong()).toString() }
    .replace(Regex("<fill (\\d+)>")) { "x".repeat(it.groupValues[1].toInt()) }

/** The day [n] days from today, for a scene that is [Scene.near]. */
internal fun inDays(n: Int): String = LocalDate.now(ZoneOffset.UTC).plusDays(n.toLong()).toString()

/** [text]'s days near today said by how far they are, as they are written and as they are read. */
internal fun near(text: String): String = (-60..60).filter { it != 0 }.fold(text.replace(inDays(0), "<today>")) { said, n ->
    val by = if (n > 0) "+$n" else "$n"
    said.replace(inDays(n), "<today$by>").replace(Regex("\\b" + Regex.escape(Legality.readable(inDays(n)))), "<the day$by>")
}

/** A call's input, written plainly. */
fun input(vararg pairs: Pair<String, Any?>): JsonObject = buildJsonObject { pairs.forEach { (k, v) -> put(k, element(v)) } }

/** Each of these tools asked with a list for every word it cannot do without. */
internal fun misshapen(vararg tools: String): List<Call> = tools.map { tool ->
    val schema = AiTools.named(tool)!!.schema
    val kinds = schema["properties"] as JsonObject
    val needs = (schema["required"] as? JsonArray).orEmpty().map { (it as JsonPrimitive).content }
    Call(tool, input(*needs.map { it to if (((kinds[it] as JsonObject)["type"] as? JsonPrimitive)?.content == "string") listOf(1) else 1 }.toTypedArray()))
}

private fun element(v: Any?): JsonElement = when (v) {
    null -> JsonNull
    is JsonElement -> v
    is String -> JsonPrimitive(v)
    is Number -> JsonPrimitive(v)
    is Boolean -> JsonPrimitive(v)
    is List<*> -> JsonArray(v.map(::element))
    else -> error("no element for $v")
}

/** The texts of one scene made the same on every run and every machine; [timed] leaves out how long a run in it took. */
internal class Said(private val whole: File?, private val near: Boolean, private val timed: Boolean = true) {
    private val ids = LinkedHashMap<String, String>()
    /** What a presentation, a slide and what is on it are called: a letter and eight more, as many a word is, so known by their files. */
    private val own = HashSet<String>()

    fun knows(state: Map<String, String>) =
        state.filterKeys { it.startsWith("file present/") }.values.forEach { text -> OWNED.findAll(text).forEach { own += it.groupValues[1] } }

    private val today = LocalDate.now(ZoneOffset.UTC).toString()

    fun text(raw: String): String {
        val named = MADE.replace(raw) { m -> if (OWN.matches(m.value) && m.value !in own && !m.value.startsWith("wm")) m.value else ids.getOrPut(m.value) { "<id ${ids.size + 1}>" } }
        val hashless = HASHED.replace(named, "\"<hash>\"")
        return MOMENT.replace(MAPPED.replace(if (timed) TOOK.replace(hashless, "$1<n>") else hashless, "$1<n>"), "<ms>").replace(today, "<today>").replace(Legality.readable(today), "<the day>").replace(WEEKDAY, "<today> (<weekday>)").let { if (near) near(it) else it }
    }

    /** [raw] as it is written: whole, or by its sum when it is long. */
    fun element(raw: String): JsonElement {
        val said = text(raw)
        if (said.length <= WHOLE) return JsonPrimitive(said)
        val sum = MessageDigest.getInstance("SHA-256").digest(said.toByteArray()).joinToString("") { "%02x".format(it) }
        whole?.let { File(it, sum).writeText(said) }
        return buildJsonObject { put("sha256", sum); put("length", said.length) }
    }

    private companion object {
        val MADE = Regex("""\b(?:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|(?:ev|g)-[0-9a-z]{8}-[0-9a-z]{1,4}|p-[0-9a-f]{8}-[0-9a-f]{3}|g-[0-9a-f]{8}|(?:[cdr]|ai)1[7-9]\d{11}|prop-[0-9a-z]{8}-[0-9a-z]{1,3}|m-[0-9a-z]{7,}|wm[0-9a-z]{7}a*|b\d{1,2}-[0-9a-z]{4}|m[0-9a-z]{7}(?=\.log\b)|fxr-[0-9a-z]{8}|[a-z][0-9a-z]{8})\b""")
        val OWN = Regex("[a-z][0-9a-z]{8}")
        val OWNED = Regex("\"(?:id|group)\": *\"([a-z][0-9a-z]{8})\"")
        /** How long a run in a World took. */
        val TOOK = Regex("""(\bin |"ms":)\d+(?= ms\b|[,}])""")
        /** And how long the Mapper did. */
        val MAPPED = Regex("""(engine moves in )[\d.]+(?= s\b)""")
        /** The hash a package of Ai's is let in by: of its file, which says when it was written. */
        val HASHED = Regex(""""[0-9a-f]{64}"(?=:\s*\{\s*"gates")""")
        /** The day of the week beside today's date, as a conversation's context has it. */
        val WEEKDAY = Regex("""<today> \([A-Z][a-z]+day\)""")
        val MOMENT = Regex("""\b1[7-9]\d{11}\b""")
    }
}

/** [scenes] played on Kotlin's own app: the fixture's text, a line a call. */
fun play(cards: List<Card>, scenes: List<Scene>, whole: File?): String = buildString {
    append("{\"format\":1,\n\"cards\":[\n")
    append(cards.joinToString(",\n") { card(it).toString() })
    append("\n],\n\"scenes\":[\n")
    append(scenes.joinToString(",\n") { scene -> played(cards, scene, whole) })
    append("\n]}\n")
}

private fun played(cards: List<Card>, scene: Scene, whole: File?): String {
    // The app's own is its window's thread: on any other a deck half opened is seen, and edited, before it has all come.
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    val data = Platform.dataDir
    (WATCHED + listOf("banlists", DeckVersions.FOLDER)).forEach { File(data, it).deleteRecursively() }
    scene.files.forEach { (path, text) -> File(data, path).apply { parentFile.mkdirs() }.writeText(filled(text)) }
    var at: Long? = null
    val asked = Collections.synchronizedList(ArrayList<String>())
    val pages = scene.web?.mapKeys { plainly(it.key) }
    val web = pages?.let {
        HttpClientFactory.create(MockEngine { request ->
            val url = plainly(request.url.toString())
            asked += url
            val (status, body) = it[url] ?: (404 to "no such page")
            respond(body, HttpStatusCode.fromValue(status))
        })
    }
    val busy = HttpClientFactory.create(MockEngine { respondError(HttpStatusCode.ServiceUnavailable) })
    val h = TestHolders.make(scope, webClient = web?.let { { it } }, cards = cards, clock = { at ?: System.currentTimeMillis() }, fill = { decks, preferences ->
        scene.decks.forEach { at = it.at; decks.save(it.id, it.name, it.deck, it.extended) }
        at = null
        preferences.saveWebs(scene.webs)
        preferences.savePrep(scene.prep)
        preferences.saveNeue(scene.settings)
    })
    // A picture that is not here is asked of the art's service, and waited for.
    if (scene.calls.any { it.tool.startsWith("present_") }) h.art.enable(false)
    val said = Said(whole, scene.near)
    try {
        return runBlocking {
            withContext(Dispatchers.Main) {
                // A region's lists that a scene was not given are held with nothing in them; the ones it was are read just now.
                Format.entries.forEach { h.banlists.use(it, BanlistDoc(region = it)) }
                h.neue.update { scene.settings }
                h.builder.onFormatChange(scene.format)
                h.prep.load()
                h.prep.stamp = { h.withOpponentCards(it) }
                scene.open?.let(h.builder::load)
                scene.banlists.forEach { h.banlists.use(it.region, it.copy(checked = System.currentTimeMillis())) }
                h.builder.rules = h.legalityRules(h.neue.prefs, scene.format)
                h.neue.go(scene.page)
                h.ai.session = scene.session
                h.ai.runConnection = scene.runConnection
                h.ai.guideStart = scene.guideStart
                // A page a second is asked for: this clock is two on each time it is looked at, so that nobody waits.
                var looks = 0L
                h.ai.tournaments = YgoProDeckDecks(web ?: busy, clock = { System.currentTimeMillis() + 2_000 * looks++ })
                scene.served?.let { (on, model) -> served(h, Triple(on, "", model)) }
            }
            scene.profile?.let { profile(h, scene.session!!.id, it, scene.calls.any { c -> (c.by as? By.Agent)?.crew == scene.session.id }) }
            // What the Duel page reads as it opens: the duel left in play, and the replays kept.
            if ("duel/current.json" in scene.files) {
                withContext(Dispatchers.Main) { h.duel.load() }
                settle { h.duel.game != null }
            }
            val replays = scene.files.keys.count { it.startsWith("duel/replays/") }
            if (replays > 0) {
                withContext(Dispatchers.Main) { h.duel.loadReplays() }
                settle { h.duel.replays.size == replays }
            }
            settle { h.builder.deckId == scene.open && h.webs.library == scene.webs && h.prep.doc == scene.prep }
            scene.shootout?.let { (deck, opponent) ->
                suspend fun read(choose: () -> Unit) {
                    withContext(Dispatchers.Main) { choose() }
                    settle { !h.shootout.loading && (h.shootout.bench != null || h.shootout.problem != null) }
                }
                read { h.shootout.chooseDeck(deck) }
                opponent?.let { read { h.shootout.chooseOpponent(it) } }
                if (scene.results) read { h.shootout.showResults() }
                if (scene.results) settle { h.shootout.results != null }
            }
            // Read a moment after it is first asked for: a call that came before finds no world at all.
            scene.settings.world.open?.let { open -> settle { h.world.open?.id == open } }
            // At rest before the first call: the deck's groups come a moment after the deck.
            var before = settled(h, emptyMap())
            said.knows(before)
            val calls = scene.calls.map { call ->
                val questions = ArrayList<JsonElement>()
                asked.clear()
                val result = answered(h, call, questions)
                // The duel in play is written a moment after its last move: written now, and never into the next scene.
                if (call.tool.startsWith("duel_")) withContext(Dispatchers.Main) { h.duel.takeUnsaved()?.let { h.duel.saveNow(it) } }
                // No window is drawn here: an app's own starts it, as it does on the page.
                if (h.neue.page == Page.WORLD) h.world.apps.list.map { it.slug }.forEach { slug ->
                    if (withContext(Dispatchers.Main) { h.world.apps.windows.isOpen(AppRef.Made(slug)) }) withContext(Dispatchers.Main) { h.world.apps.screenNow(slug) }
                }
                // A presentation is written a while after its last edit.
                if (call.tool.startsWith("present_")) withContext(Dispatchers.Main) { h.present.flushNow() }
                val after = settled(h, before)
                said.knows(after)
                val line = buildJsonObject {
                    put("tool", call.tool)
                    if (call.by != By.Panel) put("by", by(call.by))
                    put("input", if (scene.near) Json.parseToJsonElement(near(call.input.toString())) else call.input)
                    if (call.says.isNotEmpty()) put("says", JsonArray(call.says.map(::element)))
                    put("content", said.element(result.content))
                    put("summary", said.element(result.summary))
                    if (result.isError) put("error", true)
                    if (asked.isNotEmpty()) put("web", element(asked.toList()))
                    if (questions.isNotEmpty()) put("asked", JsonArray(questions.map { a -> JsonObject((a as JsonObject).mapValues { (_, v) -> plain(said, v) }) }))
                    val changed = TreeMap<String, JsonElement>()
                    (before.keys + after.keys).filter { before[it] != after[it] }.sorted().forEach { k ->
                        // A duel dealt is dealt by chance: who sits where, with what, is all that is held.
                        val chance = call.tool == "duel_setup" && k == "file duel/current.json"
                        changed[said.text(k)] = if (chance) JsonPrimitive(seated(after.getValue(k))) else after[k]?.let(said::element) ?: JsonNull
                    }
                    if (changed.isNotEmpty()) put("changed", JsonObject(changed))
                }
                before = after
                line.toString()
            }
            // The duel is written once more 300 ms after a move, which is by then another scene's folder.
            h.duel.scope.cancel()
            // An empty list is asked for again, and a real one would be written down: a scene that reads one is given one.
            check(File(data, "banlists").list().isNullOrEmpty()) { "${scene.name} read real banlists: give it made-up ones" }
            "{\"name\":${JsonPrimitive(scene.name)},\"given\":${given(scene).toString().let { if (scene.near) near(it) else it }},\"calls\":[\n${calls.joinToString(",\n")}\n]}"
        }
    } finally {
        scope.cancel()
    }
}

/** An address without its escapes, which each side's library writes in its own way. */
private fun plainly(url: String) = URLDecoder.decode(url, Charsets.UTF_8)

private fun plain(said: Said, v: JsonElement): JsonElement = when {
    v is JsonPrimitive && v.isString -> said.element(v.content)
    v is JsonArray -> JsonArray(v.map { plain(said, it) })
    else -> v
}

private suspend fun answered(h: NeueHolders, call: Call, asked: MutableList<JsonElement>): Part.ToolResult = withContext(Dispatchers.Default) {
    val id = "call"
    val context = when (val by = call.by) {
        By.Panel -> EmptyCoroutineContext
        is By.Agent -> run(h, by)
        is By.Study -> StudyRun("course-1", by.deck, "The study's deck", { emptyList() }, by.room, by.unit) + (by.crew?.let { run(h, it) } ?: EmptyCoroutineContext)
        is By.Operator -> OperatorRun("here", if (by.own) id else "another")
    }
    val running = async(context) { if (call.tool == APPLY) applied(h, call) else h.ai.host.run(Part.ToolUse(id, call.tool, call.input)) }
    val says = ArrayDeque(call.says)
    withTimeout(20_000) {
        while (!running.isCompleted) {
            val confirm = h.ai.confirm?.takeIf { !it.answer.isCompleted }
            val question = h.ai.question?.takeIf { !it.answer.isCompleted }
            if (confirm != null) {
                asked += buildJsonObject { put("title", confirm.title); put("detail", confirm.detail); put("action", confirm.action) }
                confirm.reply(says.removeFirstOrNull() as? Boolean ?: error("${call.tool} asks whether it may: ${confirm.title}"))
            } else if (question != null) {
                asked += buildJsonObject {
                    put("question", question.question)
                    put("options", element(question.options))
                    put("multiple", question.multiple)
                    put("cards", element(question.cards.map { it.id.value }))
                    put("heard", element(question.heard))
                }
                question.reply(says.removeFirstOrNull() as? String ?: error("${call.tool} asks: ${question.question}"))
            }
            delay(5)
        }
    }
    check(says.isEmpty()) { "${call.tool} did not ask for $says" }
    running.await()
}

private suspend fun applied(h: NeueHolders, call: Call): Part.ToolResult = withContext(Dispatchers.Main) {
    val (deck, id) = listOf("deck_id", "id").map { (call.input.getValue(it) as JsonPrimitive).content }
    val kept = ProposalCodec.decode(h.ai.files.read(ProposalPaths.of(deck))).byId(id)
    // No window is here to say that the app's state moved, which it waits to hear of the deck it opened.
    val heard = launch { while (true) { Snapshot.sendApplyNotifications(); delay(5) } }
    try { Part.ToolResult("call", call.tool, h.ai.host.applyProposal(checkNotNull(kept) { id })) } finally { heard.cancel() }
}

private fun run(h: NeueHolders, by: By.Agent) =
    CrewRun(by.crew, "t1", role(by.role), by.mode, by.connection)

/** A role by its name, the course's student with them. */
private fun role(name: String) = checkNotNull(Roles.STUDENT.takeIf { it.name == name } ?: Roles.named(name)) { name }

/** The crew's engine is made by a start on screen: its profile alone is put where it would be, over an engine where it has [agents], whose first call would open one without it. */
@Suppress("UNCHECKED_CAST")
private fun profile(h: NeueHolders, conversation: String, profile: RunProfile, agents: Boolean) {
    val held = h.ai.crews.javaClass.getDeclaredField("profiles").apply { isAccessible = true }.get(h.ai.crews) as MutableMap<String, RunProfile>
    if (agents) h.ai.crews.of(conversation)
    held[conversation] = profile
}

/** Which model answered: said by a run's own events, so put where they put it. */
private fun served(h: NeueHolders, by: Triple<String, String, String>) =
    h.ai.javaClass.methods.first { it.name.startsWith("setServed") }.invoke(h.ai, by)

private suspend fun settle(done: () -> Boolean) = withTimeout(90_000) { while (!withContext(Dispatchers.Main) { done() }) delay(10) }

/**
 * The app once nothing moves in it any more, and nothing is worked out behind it: a file may be written only once something was, and on
 * a busy computer that is longer than this looks.
 */
private suspend fun settled(h: NeueHolders, before: Map<String, String>): Map<String, String> {
    var last = state(h)
    var still = 0
    val until = System.currentTimeMillis() + 60_000
    // A call that changed nothing is looked at for as long as one that did.
    while (System.currentTimeMillis() < until) {
        delay(20)
        val busy = atWork()
        val now = state(h)
        still = if (now == last && !busy) still + 1 else 0
        if (still >= 4) return now
        last = now
    }
    error("the app never came to rest: ${before.keys.size} things")
}

/** The folders of the app's own that a tool may write in. A deck's versions are kept by the window, which is not here. */
private val WATCHED = listOf("ai", "duel", "effects", "shootout", "seminar-audio", "world", "present", "field")

/** Who sits at the duel [record] holds, with what, and whether they are alone and roll for it. */
private fun seated(record: String): String {
    val header = Json.parseToJsonElement(record).jsonObject.getValue("header").jsonObject
    return listOf("seats", "solo", "openingRoll").joinToString("; ", "<dealt> ") { "$it ${header[it]}" }
}

/** Everything a tool may change, by what it is called. */
private suspend fun state(h: NeueHolders): Map<String, String> {
    val out = TreeMap<String, String>()
    h.deps.deckRepository.all().forEach { d ->
        out["deck ${d.entry.id}"] = "${d.entry.name} | ${cards(d.entry.deck)} | ${d.extended ?: ""}"
    }
    withContext(Dispatchers.Main) {
        val b = h.builder
        out["page"] = h.neue.page.name
        out["builder"] = "${b.deckId ?: "unsaved"} | ${b.deckName} | ${cards(b.deck)}${if (b.dirty) " | unsaved changes" else ""}"
        out["groups"] = groups(b.groups) + (if (b.groupsOut) " | out" else "")
        out["search"] = b.query
        out["note"] = b.toast?.message.orEmpty()
        out["format"] = b.format.name
        out["searchEffects"] = b.searchEffects.toString()
        // Which World is open is kept by its page, which is not here.
        AiSettings.flatten(h.neue.prefs).filterKeys { it != "world" }.forEach { (k, v) -> out["setting $k"] = v.toString() }
        if (h.presentStarted) h.present.open?.let { out["present"] = "${it.id} | ${h.present.slideId} | ${h.present.history.undoLabel}" }
        out["webs"] = json.encodeToString(WebLibrary.serializer(), h.webs.library)
        out["prep"] = json.encodeToString(PrepDoc.serializer(), h.prep.doc)
    }
    WATCHED.map { File(Platform.dataDir, it) }.flatMap { it.walkTopDown().filter(File::isFile).toList() }.forEach { f ->
        val name = f.relativeTo(Platform.dataDir).invariantSeparatorsPath
        // Where a World's windows stand is held by its own fixture, and is written a while after they move.
        if (!f.name.endsWith(".tmp") && f.name != "desk.json" && f.name != "state.json") said(name, runCatching { f.readText() }.getOrDefault(""))?.let { out["file $name"] = it }
    }
    return out
}

/**
 * What a file says. A crew that works writes once a minute that it does, and once how much of its half an hour is gone, whatever is
 * asked meanwhile, so those lines are no call's; nor is a log of nothing else, begun by a crew of a scene before whose folder is
 * cleared (a slow machine's, where the scenes take minutes).
 */
private fun said(name: String, text: String): String? {
    if (!name.startsWith("ai/crews/") || !name.endsWith(".jsonl")) return text
    return text.lineSequence().filterNot { "\"kind\":\"alive\"" in it || "\"kind\":\"budget\"" in it }.joinToString("\n").takeUnless { it.isBlank() && text.isNotBlank() }
}

private val com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState.groupsOut: Boolean
    get() = lens == com.kaiharimoto.mastertool.core.deck.Lens.ROLES

private fun cards(d: Deck): String = DeckSection.entries.joinToString("/") { s -> d[s].joinToString(" ") { it.value.toString() } }

private fun groups(g: DeckGroups): String = g.ordered().joinToString("; ") { group ->
    "${group.id} ${group.name} (${group.color}): " + g.assignments.filterValues { it == group.id }.keys.map { it.value }.sorted().joinToString(" ")
}

// ---- what was given, as the port reads it ------------------------------------------------------------------------------

internal fun card(c: Card): JsonObject = buildJsonObject {
    put("id", c.id.value); put("name", c.name); put("type", c.type); put("frame", c.frameType); put("text", c.description)
    put("race", c.race); put("attribute", c.attribute.name); put("atk", c.atk); put("def", c.def); put("level", c.level)
    put("link", c.linkValue); put("archetype", c.archetype); put("tcg", c.tcgBanStatus.name); put("ocg", c.ocgBanStatus.name)
    put("alternates", element(c.alternateIds.map { it.value })); put("konami", c.konamiId); put("tcgDate", c.tcgDate); put("ocgDate", c.ocgDate)
    put("formats", element(c.formats)); put("points", c.genesysPoints)
    if (c.linkMarkers.isNotEmpty()) put("arrows", element(c.linkMarkers))
    c.pendulumScale?.let { put("scale", it) }
}

private fun codes(ids: List<CardId>) = element(ids.map { it.value })

private fun given(s: Scene): JsonObject = buildJsonObject {
    put("decks", buildJsonArray {
        s.decks.forEach { d ->
            add(buildJsonObject {
                put("id", d.id); put("name", d.name); put("at", d.at)
                put("main", codes(d.deck.main)); put("extra", codes(d.deck.extra)); put("side", codes(d.deck.side))
                put("extended", d.extended?.toString())
            })
        }
    })
    put("open", s.open)
    put("webs", json.encodeToString(WebLibrary.serializer(), s.webs))
    put("prep", json.encodeToString(PrepDoc.serializer(), s.prep))
    // Only what is not as the app begins: a setting added later moves nothing here.
    val plain = json.encodeToJsonElement(NeuePreferences.serializer(), NeuePreferences()) as JsonObject
    val own = json.encodeToJsonElement(NeuePreferences.serializer(), s.settings) as JsonObject
    put("settings", JsonObject(own.filter { (k, v) -> plain[k] != v }).toString())
    put("format", s.format.name)
    put("page", s.page.name)
    s.session?.let { put("session", json.encodeToString(AiSession.serializer(), it)) }
    s.runConnection?.let { put("connection", json.encodeToString(AiConnection.serializer(), it)) }
    if (s.files.isNotEmpty()) put("files", JsonObject(s.files.mapValues { JsonPrimitive(it.value) }))
    if (s.banlists.isNotEmpty()) put("banlists", JsonArray(s.banlists.map { JsonPrimitive(json.encodeToString(BanlistDoc.serializer(), it)) }))
    s.profile?.let { put("profile", RunProfile.encode(it)) }
    s.guideStart?.let { put("guideStart", element(it.toList())) }
    s.web?.let { put("web", JsonObject(it.entries.associate { (url, page) -> plainly(url) to element(page.toList()) })) }
    s.served?.let { put("served", element(it.toList())) }
    if (s.near) put("near", true)
    s.shootout?.let { put("shootout", element(it.toList())) }
    if (s.results) put("results", true)
}

private fun by(by: By): JsonObject = buildJsonObject {
    when (by) {
        By.Panel -> Unit
        is By.Agent -> {
            put("agent", by.role); put("crew", by.crew); put("mode", by.mode)
            by.connection?.let { put("connection", json.encodeToString(AiConnection.serializer(), it)) }
        }
        is By.Study -> { put("study", by.deck); by.crew?.let { put("crew", by(it)) }; by.room?.let { put("room", element(it.toList())) }; by.unit?.let { put("unit", it) } }
        is By.Operator -> put("operator", by.own)
    }
}

package com.kaiharimoto.neue.seminar

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.present.record.Wav
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.card
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import java.util.TreeMap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * Seminars for the Rust rewrite (`docs/rust/R6.md`, R6.7e): what is written of a made-up seminar as the person teaches, what is
 * made of the files an app left behind as it closed, and the words a seminar is said in, on Kotlin's own app from
 * `fixtures/seminars/asked.json`. `fixtures/seminars/played.json` is what it answers; `rust/crates/neue-pages/tests/seminars.rs`
 * plays the same. With no variable set the file must be what Kotlin answers now; with `NEUE_SEMINARS_WRITE=1` it is written.
 */
class SeminarFixtureTest {
    private val folder = File("../../fixtures/seminars")

    @Test
    fun aSeminarIsRecordedAndRecoveredAsItWas() {
        val asked = Json.parseToJsonElement(File(folder, "asked.json").readText()).jsonObject
        fun all(key: String) = asked.getValue(key).jsonArray
        val now = buildString {
            append("{\"format\":1,\n\"cards\":[\n").append(DeckToolScenes.cards.joinToString(",\n") { card(it).toString() })
            append("\n],\n\"clocks\":").append(JsonArray(all("clocks").map { JsonPrimitive(Seminars.clock(it.jsonPrimitive.long)) }))
            append(",\n\"states\":").append(JsonArray(all("states").flatMap { of ->
                val s = SeminarCodec.read(of.toString())!!
                listOf(JsonPrimitive(Seminars.state(s, sound = true)), JsonPrimitive(Seminars.state(s, sound = false)))
            }))
            append(",\n\"groups\":").append(JsonArray(all("groups").map { of ->
                JsonPrimitive(Seminars.groupWords(groups(of.jsonObject.getValue("before")), groups(of.jsonObject.getValue("after"))))
            }))
            append(",\n\"left\":[\n").append(all("left").joinToString(",\n") { left(it.jsonObject).toString() })
            append("\n],\n\"taught\":[\n").append(taught(all("taught").map { it.jsonObject }).joinToString(",\n"))
            append("\n]}\n")
        }
        val file = File(folder, "played.json")
        if (System.getenv("NEUE_SEMINARS_WRITE") == "1") return file.writeText(now)
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "line ${n + 1} is not what Kotlin does. $HOW") }
        assertEquals(file.readText().length, now.length, HOW)
    }

    private fun groups(of: JsonElement): DeckGroups = DeckGroups(
        of.jsonObject.getValue("groups").jsonArray.map { it.jsonObject }.mapIndexed { n, g -> DeckGroup(g.str("id"), g.str("name"), 0, n) },
        of.jsonObject.getValue("cards").jsonArray.associate { CardId(it.jsonArray[0].jsonPrimitive.int) to it.jsonArray[1].jsonPrimitive.content },
    )

    private fun clean() {
        File(Platform.dataDir, SeminarPaths.AUDIO).deleteRecursively()
        File(Platform.dataDir, "ai/seminars").deleteRecursively()
    }

    /** Every file of the seminars by its path: a text whole, a sound by its sum. */
    private fun kept(plain: (String) -> String = { it }): JsonObject {
        val data = Platform.dataDir
        val files = listOf(SeminarPaths.AUDIO, "ai/seminars").flatMap { File(data, it).walkTopDown().filter(File::isFile) }
        return JsonObject(TreeMap(files.associate { f ->
            val sound = f.name.endsWith(".wav")
            f.relativeTo(data).invariantSeparatorsPath.let(plain) to JsonPrimitive(if (sound) sum(f.readBytes()) else plain(f.readText()))
        }))
    }

    private fun sum(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    /** One folder an app left behind: recovered and swept, then what the person deletes of it. */
    private fun left(scene: JsonObject): JsonObject {
        clean()
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        // The holder's own look at what was left is over before there is anything.
        Thread.sleep(200)
        scene.getValue("files").jsonArray.map { it.jsonObject }.forEach { of ->
            val f = File(Platform.dataDir, of.str("path")).apply { parentFile.mkdirs() }
            of["text"]?.let { f.writeText(it.jsonPrimitive.content) } ?: f.writeBytes(sound(of))
        }
        h.seminars.recover()
        h.seminars.sweep()
        scene["delete"]?.jsonArray.orEmpty().map { it.jsonObject }.forEach {
            h.seminars.deleteFiles(Seminar(id = it.str("id"), deck = it.str("deck")), it.getValue("sound").jsonPrimitive.boolean)
        }
        val listed = h.seminars.readAll().map { JsonPrimitive("${it.seminar.deck}/${it.seminar.id} ${it.soundBytes} ${it.duels.sorted().joinToString(" ")}") }
        scope.cancel()
        return JsonObject(mapOf("name" to scene.getValue("name"), "files" to kept(), "listed" to JsonArray(listed.sortedBy { it.content })))
    }

    private fun sound(of: JsonObject): ByteArray {
        fun n(key: String) = of.getValue(key).jsonPrimitive.int
        val samples = n("frames") * n("channels")
        val b = ByteBuffer.allocate(samples * 2).order(ByteOrder.LITTLE_ENDIAN)
        repeat(samples) { b.putShort(((it * 7919L) % 20011 - 10005).toInt().toShort()) }
        return Wav.header(n("rate"), n("channels"), n("told").toLong()) + b.array()
    }

    /** What is written of a seminar as the person teaches: its events, and the files it leaves. */
    private fun taught(steps: List<JsonObject>): List<String> = runBlocking {
        clean()
        // The window's own thread, as the app runs: on any other, a deck half opened can be seen.
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        val cards = DeckToolScenes.cards
        val h = TestHolders.make(scope, cards = cards, fill = { decks, _ ->
            decks.save(DECK, "Lanterns", Deck(main = listOf(cards[1].id, cards[2].id), extra = emptyList(), side = emptyList()))
        })
        withContext(Dispatchers.Main) {
            h.builder.load(DECK)
            withTimeout(10_000) { while (h.builder.deckId != DECK) delay(5) }
            // As the Duel page does when it opens.
            h.duel.useIndex(h.builder.index)
            h.seminars.start()
            settled()
            steps.forEach { step -> does(h, step); settled() }
            h.seminars.stop()
        }
        val saved = File(Platform.dataDir, SeminarPaths.duelsDir(DECK, "s")).parentFile
        withTimeout(10_000) { while (saved.walkTopDown().count { it.name.endsWith(".json") && it.parentFile.name.endsWith(".duels") } < 2) delay(20) }
        scope.cancel()
        val files = kept(::plainly)
        val seminar = SeminarCodec.read(File(Platform.dataDir, "ai/seminars/$DECK").listFiles()!!.single().readText())!!
        val events = seminar.events.map { e ->
            JsonObject(mapOf("kind" to JsonPrimitive(e.kind), "words" to JsonPrimitive(e.words), "refs" to JsonObject(e.refs.mapValues { JsonPrimitive(it.value) }))).toString()
        }
        // The timeline itself is its events above, with when they were.
        events + files.filterKeys { it.endsWith(".json") && "duels/" in it }.map { (path, text) -> JsonObject(mapOf(path to text)).toString() } +
            JsonObject(mapOf("paths" to JsonArray(files.keys.map(::JsonPrimitive)))).toString()
    }

    private fun plainly(text: String) = TIMES.replace(text) { "\"${it.groupValues[1]}\":0" }.replace(MADE, "s<ms>")

    /** What changed is told, and heard. */
    private suspend fun settled() {
        Snapshot.sendApplyNotifications()
        repeat(6) { delay(5); Snapshot.sendApplyNotifications() }
    }

    /** Told at every turn, as the window tells it, until [so]. */
    private suspend fun until(so: () -> Boolean) = withTimeout(10_000) { while (!so()) { Snapshot.sendApplyNotifications(); yield() } }

    private suspend fun does(h: NeueHolders, step: JsonObject) {
        val b = h.builder
        fun of(n: JsonElement) = DeckToolScenes.cards[n.jsonPrimitive.int - 1]
        val (kind, what) = step.entries.first()
        when (kind) {
            "page" -> h.neue.go(Page.entries.first { it.title == what.jsonPrimitive.content })
            "add" -> b.addCard(of(what), DeckSection.valueOf(step.str("to")))
            "remove" -> b.removeOne(of(what), DeckSection.valueOf(step.str("from")))
            "read" -> h.neue.viewing = if (what is JsonNull) null else Viewing(of(what), null, 0)
            "pick" -> h.neue.selection = if (what is JsonNull) null else Selection.InPool(of(what), 0)
            "group" -> b.updateGroups { g ->
                val made = DeckGroup(what.jsonPrimitive.content, step.str("name"), 0, 0)
                g.copy(groups = g.groups.filter { it.id != made.id } + made)
            }
            "assign" -> b.assignCardToGroup(of(what).id, step.str("group"))
            "mark" -> h.seminars.mark()
            "pause" -> h.seminars.pause()
            "resume" -> h.seminars.resume()
            "deal" -> h.duel.start(Json.decodeFromJsonElement(DuelHeader.serializer(), what))
            "act" -> {
                val action = ACTIONS.decodeFromJsonElement(DuelAction.serializer(), what)
                check(h.duel.act(listOf(action), step.getValue("by").jsonPrimitive.int)) { "$what: ${h.duel.problem}" }
            }
            "undo" -> h.duel.undo()
            // The deck standing here is saved before a new one, or an id, is there.
            "new" -> { b.newDeck(); until { b.deckId == null } }
            "save" -> { b.save(quiet = true); until { b.deckId != null } }
            "called" -> b.rename(what.jsonPrimitive.content)
            "load" -> { b.load(DECK); until { b.deckId == DECK } }
            else -> error("no step $kind")
        }
    }

    private fun JsonObject.str(key: String) = getValue(key).jsonPrimitive.content

    private companion object {
        const val DECK = "lantern-deck"
        const val HOW = "Write it again with NEUE_SEMINARS_WRITE=1 ./gradlew :neue:jvmTest --tests '*SeminarFixtureTest', and hold the Rust port to it."
        val ACTIONS = Json { classDiscriminator = "t" }
        val TIMES = Regex(""""(at|saved)":\d+""")
        val MADE = Regex("""\bs1[7-9]\d{11}\b""")
    }
}

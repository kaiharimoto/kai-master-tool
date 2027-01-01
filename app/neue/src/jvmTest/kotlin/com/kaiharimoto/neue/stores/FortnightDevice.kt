package com.kaiharimoto.neue.stores

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncedPrefs
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import kotlin.test.Test

/**
 * One device of the fortnight in which one is switched to the Rust app and the other is not (`docs/rust/R8.md`): this app on a
 * made-up folder, told what to do a line at a time by `tools/rewrite/fortnight.py` and answering a line each, which begins `@@`. Its
 * twin is `rust/crates/neue-pages/src/sync/tests/fortnight.rs`. Without `NEUE_FORTNIGHT` there is nothing to do.
 */
class FortnightDevice {
    private var now = 0L
    private lateinit var scope: CoroutineScope
    private lateinit var h: NeueHolders
    private lateinit var driver: app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver

    private suspend fun until(what: String, done: () -> Boolean) = withTimeout(60_000) { while (!done()) delay(5) }.also { check(done()) { what } }

    private suspend fun open(place: String, name: String) {
        scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        h = TestHolders.make(scope, cards = emptyList(), clock = { now }, opened = { driver = it }, file = File(Platform.dataDir, "kai_master_tool.db"))
        var laid = false
        withContext(Dispatchers.Main) {
            h.prep.load()
            h.neue.start()
            h.layout.start {
                h.builder.onFormatChange(it.format)
                laid = true
            }
        }
        until("read") { laid && h.neue.ready && h.webs.loaded && h.prep.loaded }
        withContext(Dispatchers.Main) {
            h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place, deviceName = name, auto = false) }
        }
        kept()
    }

    /** What was changed a moment ago is in the library. */
    private suspend fun kept() {
        delay(30)
        h.neue.flush()?.join()
        h.prep.flush()?.join()
        h.deps.preferencesRepository.saveWebs(h.webs.library)
    }

    /** The backup in [file] put back to its end, for a power cut in it (tools/rewrite/power-cut-batch.sh): begun once its note is another. */
    private suspend fun putsBack(file: String): JsonObject {
        val before = h.neue.note
        withContext(Dispatchers.Main) { h.backups.restore(h.backups.list().single { it.file.name == file }) }
        until("a restore") { h.neue.note !== before && h.backups.working == null }
        kept()
        return buildJsonObject { put("said", JsonPrimitive(h.neue.note?.message)) }
    }

    private suspend fun does(said: JsonObject): JsonObject {
        fun word(key: String) = said.getValue(key).jsonPrimitive.content
        now = said.getValue("now").jsonPrimitive.long
        when (val what = word("do")) {
            "open" -> open(word("place"), word("name"))
            "deck" -> {
                val was = h.deps.deckRepository.byId(word("id"))
                fun cards(key: String) = said[key]?.jsonArray?.map { CardId(it.jsonPrimitive.int) }
                val deck = Deck(
                    main = cards("cards").orEmpty(),
                    extra = cards("extra") ?: was?.entry?.deck?.extra.orEmpty(),
                    side = cards("side") ?: was?.entry?.deck?.side.orEmpty(),
                )
                // Its groups and its siding plans, where they are what is changed.
                val extended = said["extended"]?.jsonObject ?: was?.extended
                h.deps.deckRepository.save(word("id"), word("name"), deck, extended, was?.entry?.notes.orEmpty())
            }
            "dropdeck" -> h.deps.deckRepository.delete(word("id"))
            "web" -> withContext(Dispatchers.Main) { h.webs.adopt(Sync.json.decodeFromString(DeckWeb.serializer(), word("text"))) }
            "dropweb" -> withContext(Dispatchers.Main) { h.webs.forget(word("id")) }
            "settings" -> withContext(Dispatchers.Main) { h.neue.update { SyncedPrefs.apply(it, word("text").encodeToByteArray()) } }
            "format" -> {
                val next = SyncedPrefs.applyFormat(h.layout.preferences, word("text").encodeToByteArray())
                withContext(Dispatchers.Main) { h.setFormat(next.format) }
                until("the format") { h.layout.preferences.format == next.format }
            }
            "prep" -> withContext(Dispatchers.Main) { h.prep.commit(requireNotNull(PrepCodec.read(word("text")))) }
            "sync" -> {
                val before = h.sync.last
                withContext(Dispatchers.Main) { h.sync.syncNow() }
                // What went wrong the last time stands until a sync ends well: this one has begun before its end is waited for.
                withTimeoutOrNull(3_000) { while (!h.sync.running && h.sync.last === before) delay(1) }
                until("synced") { !h.sync.running && (h.sync.last !== before || h.sync.problem != null) }
                val r = h.sync.last
                kept()
                return buildJsonObject {
                    put("problem", JsonPrimitive(h.sync.problem))
                    if (r != null) put("counts", JsonArray(listOf(r.sent, r.received, r.merged, r.conflicts, r.copies).map(::JsonPrimitive)))
                }
            }
            "holds" -> {
                val none = File.createTempFile("seen", ".json").apply { delete() }
                val all = NeueSyncLocal(h, SeenTimes(none) { now }).snapshot()
                return buildJsonObject {
                    all.forEach { (path, item) ->
                        val whole = path.startsWith("decks/") || path.startsWith("webs/") || path.startsWith("prefs/")
                        put(path, JsonPrimitive(if (whole) item.bytes().decodeToString() else "#" + item.hash))
                    }
                }
            }
            "reads" -> return buildJsonObject {
                EveryStore.READS.forEach { (path, read) ->
                    val f = File(Platform.dataDir, path)
                    if (f.isFile && read(f.readText()) == null) put(path, JsonPrimitive("does not read"))
                }
            }
            "backup" -> {
                val before = h.neue.note
                withContext(Dispatchers.Main) { h.backups.backUpNow() }
                until("a backup") { h.neue.note !== before && h.backups.working == null }
            }
            // The one of a name put back, or the last made by hand: to its end, or for so long and then the app is closed, whatever it has come to.
            "restore" -> {
                if ("name" in said) return putsBack(word("name"))
                val before = h.backups.revision
                h.backups.restore(h.backups.list().first { it.manifest.reason == "By hand" })
                // One backup is made first.
                fun ended() = h.backups.revision > before + 1 && h.backups.working == null
                val closes = said["after"]?.jsonPrimitive?.long
                if (closes == null) until("a restore") { ended() } else withTimeoutOrNull(closes) { while (!ended()) delay(1) }
                val ended = ended()
                if (closes != null) withContext(Dispatchers.Main) { h.closing() }
                return buildJsonObject { put("ended", JsonPrimitive(ended)) }
            }
            "close" -> {
                kept()
                scope.cancel()
                driver.close()
            }
            else -> error("no such thing to do: $what")
        }
        if (word("do") != "close") kept()
        return JsonObject(emptyMap())
    }

    @Test
    fun doesAsItIsTold() {
        if (System.getenv("NEUE_FORTNIGHT").isNullOrBlank()) return
        check("/fortnight/" in Platform.dataDir.invariantSeparatorsPath) { "${Platform.dataDir} is not the made-up one" }
        // For the readers alone.
        java.nio.file.Files.createTempDirectory("stores").toFile().let { EveryStore.write(it, later = false); it.deleteRecursively() }
        println("@@{}")
        while (true) {
            val line = readlnOrNull() ?: return
            val said = Sync.json.parseToJsonElement(line).jsonObject
            val answer = runCatching { runBlocking { does(said) } }.getOrElse { why ->
                why.printStackTrace()
                buildJsonObject { put("fault", JsonPrimitive(why.toString())) }
            }
            println("@@$answer")
            // Closed as the app itself is, with whatever is under way.
            if ("after" in said) Runtime.getRuntime().halt(0)
            if (said.getValue("do").jsonPrimitive.content == "close") return
        }
    }
}

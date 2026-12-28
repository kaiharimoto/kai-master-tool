package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.sync.Cloud
import com.kaiharimoto.mastertool.core.sync.CloudSignIn
import com.kaiharimoto.mastertool.core.sync.CloudTokens
import com.kaiharimoto.mastertool.core.sync.GoogleDriveStore
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.ManifestCache
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.sync.WebDavStore
import io.ktor.client.HttpClient
import io.ktor.client.plugins.HttpSend
import io.ktor.client.plugins.plugin
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import io.ktor.http.URLProtocol
import io.ktor.http.Url
import kotlinx.coroutines.runBlocking
import java.io.File
import kotlin.test.Test

/** The services' bad days, played against `server.py` as `bad_days.rs` plays them (README.md): the app's own client and stores. */
class BadDaysTest {
    private class Device(val id: String) : SyncLocal {
        val items = sortedMapOf<String, Pair<ByteArray, Long>>()
        var copies = 0
        var aside = 0
        var state = SyncState(id)
        val taken = mutableListOf<Pair<String, Version>>()
        val sent = mutableListOf<Long>()
        val known = ManifestCache()
        fun put(path: String, text: String, now: Long) { items[path] = text.encodeToByteArray() to now }
        override suspend fun snapshot() = items.mapValues { (_, v) -> LocalItem.of(v.first, v.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items.remove(path) else items[path] = bytes to 0L
            return true
        }
        override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean { copies++; return true }
        override suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean { aside++; return true }
        override fun publishes(at: Long) { sent += at }
        override fun published(at: Long) = at in sent
        override fun took(path: String, version: Version) { taken += path to version }
        suspend fun run(store: SyncStore, now: Long) {
            val (next, _) = SyncEngine(store, this, id, id, { now }, known).run(state.copy(items = state.items + taken))
            state = next
            taken.clear()
            sent.clear()
        }
    }

    private class Play(val http: HttpClient, val base: String, val service: String) {
        var now = 1_000_000L
        val desk = Device("d1desk00000")
        val phone = Device("d2phone0000")
        val both = listOf(desk, phone)

        suspend fun ctl(what: String) = http.get("$base/ctl/$what").bodyAsText()

        suspend fun sync(d: Device): String {
            now += 1_000
            return try {
                val store = if (service == "dav") WebDavStore(http, "$base/dav", "rowan", "made up") else {
                    var held: String? = null
                    GoogleDriveStore(http, { held ?: CloudSignIn.refresh(http, Cloud.GOOGLE_DRIVE, CloudTokens(refresh = "r"), now).access.also { held = it } })
                }
                d.run(store, now)
                "ok"
            } catch (e: SyncException) {
                "said: ${e.message}"
            } catch (e: Exception) {
                "FAULT: ${(e.message ?: e::class.simpleName).orEmpty().lines().first()}"
            }
        }

        suspend fun begin() = apply {
            ctl("reset")
            for (deck in listOf("a", "b", "c", "d")) desk.put("decks/$deck.json", """{"name":"${deck}1"}""", now)
            desk.put("webs/w.json", """{"k":1}""", now)
            desk.put("prefs/neue.json", """{"k":1}""", now)
            desk.put("ai/MEMORY.md", "- One.\n", now)
            desk.put("ai/SOUL.md", "Kind.", now)
            for (d in listOf(desk, phone, desk)) sync(d).let { check(it == "ok") { it } }
            now += 1_000
            desk.put("decks/a.json", """{"name":"a2"}""", now)
            desk.items.remove("decks/b.json")
            desk.put("decks/e.json", """{"name":"e1"}""", now)
            desk.put("prefs/neue.json", """{"k":1,"x":2}""", now)
            desk.put("ai/SOUL.md", "Kinder.", now)
            phone.put("decks/c.json", """{"name":"c2"}""", now)
            phone.items.remove("decks/d.json")
            phone.put("decks/f.json", """{"name":"f1"}""", now)
            phone.put("prefs/neue.json", """{"k":1,"y":3}""", now)
            phone.put("ai/MEMORY.md", "- One.\n- Two.\n", now)
        }

        suspend fun bad(): String {
            var was = 0
            return listOf(desk, phone, desk, phone).map { d ->
                val said = sync(d)
                val asked = ctl("trace").length - 1
                " | ${asked - was} $said".also { was = asked }
            }.joinToString("")
        }

        suspend fun after(): String {
            ctl("heal")
            val want = mapOf(
                "decks/a.json" to """{"name":"a2"}""", "decks/c.json" to """{"name":"c2"}""", "decks/e.json" to """{"name":"e1"}""",
                "decks/f.json" to """{"name":"f1"}""", "webs/w.json" to """{"k":1}""", "ai/MEMORY.md" to "- One.\n- Two.\n", "ai/SOUL.md" to "Kinder.",
            )
            val wrong = StringBuilder()
            repeat(3) {
                for (d in both) sync(d).let { if (it != "ok") { wrong.clear(); wrong.append("${d.id} stands: ${it.substringAfter(": ")}") } }
            }
            for (d in both) {
                val has = d.items.mapValuesTo(sortedMapOf()) { it.value.first.decodeToString() }
                val prefs = has.remove("prefs/neue.json").orEmpty()
                if (listOf("\"k\":1", "\"x\":2", "\"y\":3").any { it !in prefs }) wrong.append(" ${d.id} prefs $prefs")
                for ((path, text) in want) {
                    val t = has.remove(path)
                    if (t == null) wrong.append(" ${d.id} LOST $path") else if (t.trimEnd() != text.trimEnd()) wrong.append(" ${d.id} $path is \"$t\"")
                }
                for (path in has.keys) wrong.append(" ${d.id} BACK $path")
                if (d.copies + d.aside > 0) wrong.append(" ${d.id} copies ${d.copies} aside ${d.aside}")
            }
            return if (wrong.isEmpty()) "well" else "WRONG ${wrong.trim()}"
        }
    }

    @Test
    fun theServicesBadDays() = runBlocking {
        val base = System.getenv("BAD_DAYS") ?: return@runBlocking
        val here = Url(base)
        val http = HttpClientFactory.create()
        http.plugin(HttpSend).intercept { req ->
            if (req.url.host.endsWith("googleapis.com")) {
                req.url.protocol = URLProtocol.HTTP
                req.url.host = here.host
                req.url.port = here.port
            }
            execute(req)
        }
        val plan = File(System.getenv("PLAN")).readLines()
        File(System.getenv("OUT")).bufferedWriter().use { out ->
            for (service in listOf("drive", "dav")) {
                val clean = Play(http, base, service).begin()
                clean.ctl("arm?kind=none&type=Z&k=0&persist=0")
                val said = clean.bad()
                val trace = clean.ctl("trace")
                out.write("$service clean $trace$said | ${clean.after()}\n")
                for (line in plan.filter { it.startsWith("$service ") }) {
                    val (_, kind, types, modes) = line.split(' ')
                    for (of in types) for (k in 0 until trace.count { it == of }) for (mode in modes) {
                        val p = Play(http, base, service).begin()
                        p.ctl("arm?kind=$kind&type=$of&k=$k&persist=${if (mode == '+') 1 else 0}")
                        val told = p.bad()
                        val hit = if (p.ctl("trace").startsWith("+")) "hit" else "miss"
                        out.write("$service $kind $of$k$mode $hit$told | ${p.after()}\n")
                        out.flush()
                    }
                }
            }
        }
    }
}

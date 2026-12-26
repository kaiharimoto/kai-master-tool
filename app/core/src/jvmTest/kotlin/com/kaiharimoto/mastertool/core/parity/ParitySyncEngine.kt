package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutLog
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.GuideHistory
import com.kaiharimoto.mastertool.core.sync.GuideMerge
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Manifest
import com.kaiharimoto.mastertool.core.sync.ManifestCache
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import com.kaiharimoto.mastertool.core.sync.SyncReport
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.Version
import kotlinx.coroutines.runBlocking

/*
 * R7.10a, `sync-engine`: two and three devices that meet through stores in memory. A case is a script: what is edited, on
 * which device, and which device syncs through which store with what going wrong. After every step the answer is all that
 * step changed: each device's files with their times, the store's files in the order they came, what is remembered, and
 * every request in its order. Both sides begin with nothing, so equal changes after every step are equal devices and equal
 * stores, byte for byte.
 *
 * `next` hands over one device in the middle of a script, with the store as Kotlin left it: what a Rust device finds that
 * shares a store with a Kotlin one.
 */
internal object ParitySyncEngine {
    fun lanes(): List<ParityLane> {
        val a = Asking()
        written(a)
        cuts(a)
        drawn(a)
        emptied(a)
        return listOf(ParityLane("sync-engine", "com.kaiharimoto.mastertool.core.sync: SyncEngine.run over a store and a device in memory, with GuideHistory, SyncPlan, SyncMerges and ManifestCache", a.cases))
    }

    /** A step: what is done, on what, and with what. */
    class Step(val what: String, val on: String, val with: List<Any?> = emptyList()) {
        fun said(): List<Any?> = listOf(what, on) + with
    }

    /** What goes wrong in one sync: nothing, unless it is said. */
    class Fault(
        /** The request the store fails at, from 1; `late` when it was done all the same and only the answer was lost. */
        val cut: Int = 0, val late: Boolean = false,
        /** The request at which the person edits a file. */
        val edit: Int = 0, val path: String = "", val text: String = "",
        /** The names of a folder come twice over; a content comes short. */
        val twice: Boolean = false, val short: Boolean = false,
        /** The write that is cut leaves half of its file behind, under its name. */
        val half: Boolean = false,
        /** What was agreed is not remembered: the app was closed before it was written. */
        val forgets: Boolean = false,
    ) {
        fun said(): Map<String, Any?> = LinkedHashMap<String, Any?>().also {
            if (cut > 0) it["cut"] = cut
            if (late) it["late"] = true
            if (edit > 0) { it["edit"] = edit; it["path"] = path; it["text"] = text }
            if (twice) it["twice"] = true
            if (short) it["short"] = true
            if (half) it["half"] = true
            if (forgets) it["forgets"] = true
        }
    }

    /** Bytes as a script writes them: a text, or `hex:` and the digits where they are none. */
    private fun bytes(text: String): ByteArray = if (text.startsWith("hex:")) ParityJson.unhex(text.drop(4)) else text.encodeToByteArray()
    private fun text(bytes: ByteArray): String = bytes.decodeToString().takeIf { it.encodeToByteArray().contentEquals(bytes) } ?: ("hex:" + ParityJson.hex(bytes))
    fun sha(text: String): String = Sha256.hex(bytes(text))

    class World(val brief: Boolean) {
        var tick = 0L
        val stores = LinkedHashMap<String, LinkedHashMap<String, ByteArray>>()
        val devices = LinkedHashMap<String, Device>()

        inner class Device(val id: String) {
            var skew = 0L
            val items = LinkedHashMap<String, Pair<ByteArray, Long>>()
            var state = SyncState(id)

            /** The lists it put into the store since its state was last saved. */
            var lists = listOf<Long>()

            /** The copy of itself it can be put back to. */
            var kept: Triple<Map<String, Pair<ByteArray, Long>>, SyncState, List<Long>>? = null
            var cache: ManifestCache? = null
            fun now(): Long = ++tick + skew
        }

        fun device(id: String) = devices.getOrPut(id) { Device(id) }
        fun store(name: String) = stores.getOrPut(name) { LinkedHashMap() }

        /** The files changed since [before], and those gone. */
        private fun <T> moved(before: Map<String, T>, after: Map<String, T>, same: (T, T) -> Boolean, show: (T) -> Any?): Map<String, Any?> {
            val out = LinkedHashMap<String, Any?>()
            before.keys.filter { it !in after }.forEach { out[it] = null }
            after.forEach { (k, v) -> val was = before[k]; if (was == null || !same(was, v)) out[k] = show(v) }
            return out
        }

        private fun content(b: ByteArray): String = if (brief) Sha256.hex(b).take(12) else text(b)

        fun run(s: Step): Any? = when (s.what) {
            "put" -> { val d = device(s.on); d.items[s.with[0] as String] = bytes(s.with[1] as String) to d.now(); null }
            "del" -> { device(s.on).items.remove(s.with[0]); null }
            "skew" -> { device(s.on).skew = s.with[0] as Long; null }
            "cache" -> { device(s.on).cache = ManifestCache(); null }
            "forget" -> { device(s.on).state = SyncState(s.on); null }
            "keep" -> { val d = device(s.on); d.kept = Triple(LinkedHashMap(d.items), d.state, d.lists); null }
            "back" -> { val d = device(s.on); val (items, state, lists) = d.kept!!; d.items.clear(); d.items.putAll(items); d.state = state; d.lists = lists; null }
            "plant" -> { store(s.on)[s.with[0] as String] = bytes(s.with[1] as String); null }
            "drop" -> { store(s.on).remove(s.with[0]); null }
            // One store's files copied to another, but for one: a folder kept by another app, that arrives when it does.
            "copy" -> { val from = store(s.on); val to = store(s.with[0] as String); from.forEach { (k, v) -> if (k != s.with[1]) to[k] = v }; null }
            else -> sync(device(s.on), s.with[0] as String, s.with[1] as Fault)
        }

        private fun sync(d: Device, storeName: String, f: Fault): Any? {
            val files = store(storeName)
            val before = LinkedHashMap(files)
            val had = LinkedHashMap(d.items)
            val asked = ArrayList<String>()
            val short = { name: String -> if (name.startsWith("blobs/")) "blobs/" + name.drop(6).take(8) else name }
            val mem = object : SyncStore {
                override val label = "memory"
                private fun <T> request(what: String, name: String, block: () -> T): T {
                    asked += "$what ${short(name)}"
                    if (asked.size == f.edit) d.items[f.path] = bytes(f.text) to d.now()
                    if (asked.size == f.cut && !f.late) throw SyncException("The store went away.")
                    val out = block()
                    if (asked.size == f.cut) throw SyncException("The store went away.")
                    return out
                }
                override suspend fun list(folder: String) = request("list", folder) { files.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") }.let { if (f.twice) it + it else it } }
                override suspend fun stamps(folder: String) = request("stamps", folder) { files.filterKeys { it.startsWith("$folder/") && !it.endsWith("nostamp.json") }.map { (k, v) -> k.removePrefix("$folder/") to Sha256.hex(v).take(6) }.toMap() }
                override suspend fun read(name: String) = request("read", name) { files[name]?.let { if (f.short && name.startsWith("blobs/")) it.copyOf(it.size / 2) else it } }
                override suspend fun write(name: String, bytes: ByteArray) = run {
                    if (f.half && asked.size + 1 == f.cut) files[name] = bytes.copyOf(bytes.size / 2)
                    request("write", name) { files[name] = bytes }
                }
                override suspend fun lengths(folder: String) = files.filterKeys { it.startsWith("$folder/") }.map { (k, v) -> k.removePrefix("$folder/") to v.size.toLong() }.toMap()
                override suspend fun delete(name: String) = request("delete", name) { files.remove(name); Unit }
            }
            val own = object : SyncLocal {
                override fun publishes(at: Long) { d.lists += at }
                override fun published(at: Long) = at in d.lists
                override suspend fun snapshot() = d.items.mapValues { (p, v) -> LocalItem(Sha256.hex(v.first), v.second) { (d.items[p] ?: v).first } }
                override suspend fun apply(path: String, bytes: ByteArray?): Boolean { if (bytes == null) d.items.remove(path) else d.items[path] = bytes to d.now(); return true }
                override suspend fun syncGuideArt(store: SyncStore, agreed: Map<String, Version>, knownBlobs: Set<String>?) { asked += "art ${agreed.size} ${knownBlobs?.size}" }
                override suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean { asked += "aside $path from $from: ${content(bytes)}"; return !path.startsWith("ai/mail/") }
                override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean {
                    if (!path.startsWith("decks/")) return false
                    asked += "copy $path from $from"
                    d.items[path.removeSuffix(".json") + "-copy.json"] = bytes to d.now()
                    return true
                }
            }
            val end = ParitySync.outcome {
                val (state, report) = runBlocking { SyncEngine(mem, own, d.id, NAMES.getValue(d.id), d::now, d.cache).run(d.state) }
                if (!f.forgets) { d.state = state; d.lists = emptyList() }
                listOf(content(Sync.json.encodeToString(SyncState.serializer(), state).encodeToByteArray()), report(report))
            }
            return mapOf(
                "end" to end, "asked" to asked,
                "here" to moved(had, d.items, { x, y -> x.first.contentEquals(y.first) && x.second == y.second }) { listOf(content(it.first), it.second) },
                "store" to moved(before, files, { x, y -> x.contentEquals(y) }) { content(it) },
            )
        }

        private fun report(r: SyncReport) = listOf(r.sent, r.received, r.merged, r.conflicts, r.copies, r.at, r.devices, r.recoveries, r.guidePeers.map { listOf(it.key, it.value) }, r.presentationPeers.map { listOf(it.key, it.value.toList()) }, r.peerNames.map { listOf(it.key, it.value) }, r.nothing, r.aside, r.unread)
    }

    /** What the person calls each device; the last has no name. */
    val NAMES = mapOf("desk" to "Desk", "phone" to "Phone \u00e9", "tab" to " ")

    private fun script(a: Asking, name: String, steps: List<Step>, brief: Boolean = false) =
        a.ask(name, "script", "brief" to brief, "steps" to steps.map { s -> s.said().map { if (it is Fault) it.said() else it } }) { val w = World(brief); steps.map(w::run) }

    // ---- What a script is written with ---------------------------------------------------------------------------------

    private fun put(d: String, path: String, text: String) = Step("put", d, listOf(path, text))
    private fun del(d: String, path: String) = Step("del", d, listOf(path))
    private fun sync(d: String, fault: Fault = Fault(), store: String = "s") = Step("sync", d, listOf(store, fault))
    private fun skew(d: String, by: Long) = Step("skew", d, listOf(by))
    private fun plant(name: String, text: String) = Step("plant", "s", listOf(name, text))
    private fun rounds(vararg d: String) = d.map { sync(it) } + d.map { sync(it) } + d.map { sync(it) }

    private const val BOOK = "ai/guides/fox.book.json"
    private const val NOTES = "ai/guides/fox.notes.json"
    private fun report(at: Int, started: Int) = "{\"deckId\":\"a\",\"deckName\":\"Fox\",\"mode\":\"tune\",\"at\":$at,\"startedAt\":$started}"
    private const val ARCHIVED = "[{\"play\":{\"id\":\"ID\",\"kind\":\"PRINCIPLE\",\"title\":\"t\",\"body\":\"b\"},\"sleep\":1,\"into\":\"p-9\",\"at\":10}]"
    private const val NOTED = "ai/guides/fox.suggestions.json"
    private val book = ParitySync.books[0]
    private val here = book.replace("One", "Changed here")
    private val there = book.replace("Two", "Changed there")
    private fun shared(vararg files: Pair<String, String>) = files.map { put("desk", it.first, it.second) } + listOf(sync("desk"), sync("phone"))
    private fun version(v: Version) = Manifest("tab", "Tab", 5, mapOf("webs/w.json" to v))
    private fun text(m: Manifest) = Sync.json.encodeToString(Manifest.serializer(), m)

    /** What a power cut left with nothing in it is damaged, and no word that its entries were taken out (B1265). */
    private fun emptied(a: Asking) {
        // Notes with no heading are empty once their last line is taken out, on either side.
        script(a, "the last line taken out of notes with no heading", shared("ai/MEMORY.md" to "- One\n") + put("desk", "ai/MEMORY.md", "") + sync("desk") + sync("phone") + put("phone", "ai/MEMORY.md", "- Two\n") + rounds("phone", "desk"))
        val memory = "# Notes\n\n- Goes first\n"
        fun ask(name: String, vararg steps: List<Step>) = script(a, name, steps.toList().flatten())
        for (left in listOf("", "hex:000000")) {
            val marked = "{\"version\":1,\"passes\":[{\"id\":\"p\",\"name\":\"One\",\"at\":1}],\"items\":[{\"id\":\"s\",\"pass\":\"p\",\"kind\":\"note\",\"text\":\"Made up\",\"at\":2}]}"
            val of = listOf("ai/MEMORY.md" to memory, NOTED to marked, BOOK to book, "ai/skills/a/SKILL.md" to "# A", "world/w/a.json" to "{}", "ai/guide-recovery/a.json" to "x", "effects/1.js" to "// a")
            val cut = of.map { put("desk", it.first, left) }
            ask("files a power cut left ${if (left == "") "empty" else "as noughts"}, alone", shared(*of.toTypedArray()), cut, rounds("desk", "phone"))
            ask("files a power cut left ${if (left == "") "empty" else "as noughts"}, changed and deleted elsewhere", shared(*of.toTypedArray()), cut, listOf(put("phone", "ai/MEMORY.md", "$memory- More\n"), del("phone", NOTED), sync("phone")), rounds("desk", "phone"))
            ask("files a power cut left ${if (left == "") "empty" else "as noughts"}, sent before that was known", shared(*of.toTypedArray()), of.map { put("tab", it.first, left) }, listOf(sync("tab")), rounds("desk", "phone", "tab"))
            val lines = "duel/lines.txt"
            ask("files a power cut left ${if (left == "") "empty" else "as noughts"}, sent over an edit here", shared("ai/MEMORY.md" to memory, lines to "s h1"), listOf(put("phone", "ai/MEMORY.md", left), put("phone", lines, left), put("tab", "ai/MEMORY.md", left), put("tab", lines, left), put("tab", "ai/USER.md", left), sync("tab"), put("desk", "ai/MEMORY.md", "$memory- More\n"), put("desk", lines, "s h2")), rounds("desk", "phone", "tab"))
        }
    }

    private fun written(a: Asking) {
        val deck = "{\"name\":\"Fox\"}"
        val memory = "# Notes\n\n- Goes first\n"
        val prefs = "{\"foil\":\"holo\",\"theme\":\"PAPER\"}"
        fun ask(name: String, vararg steps: List<Step>) = script(a, name, steps.toList().flatten())
        ask("two devices meet, an edit and a deletion travel", shared("decks/a.json" to deck, "ai/MEMORY.md" to memory), listOf(put("phone", "ai/MEMORY.md", "$memory- More\n"), sync("phone"), sync("desk"), sync("desk"), sync("phone"), del("desk", "decks/a.json"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        val talk = "present/p1.json" to "{\"id\":\"p1\"}"; val picture = "present/media/a.png" to "hex:89504e47"; val print = "present/media/b.png" to "hex:89504e48"
        ask("a presentation with its pictures on three devices", shared(talk, picture, print), listOf(sync("tab"), sync("desk")), listOf(put("phone", talk.first, "{\"id\":\"p1\",\"name\":\"Changed\"}"), sync("phone"), sync("desk"), sync("tab"), sync("desk")))
        ask("a presentation one of whose pictures another device lost", shared(talk, picture, print), listOf(sync("tab"), del("phone", picture.first), sync("phone"), sync("tab"), put("tab", picture.first, picture.second), sync("tab"), sync("phone"), sync("desk"), del("desk", talk.first), sync("desk"), sync("phone")))
        ask("a presentation beside what is none", shared(talk, "presents/p.json" to "{}", "decks/present/p.json" to "{}"), listOf(sync("desk")))
        ask("two listings by one device, and one with no name", shared(talk), listOf(
            plant("devices/copy.json", text(Manifest("phone", "Phone, again", 3, mapOf(talk.first to Version(sha("else"), 1, "phone"))))), plant("blobs/${sha("else")}", "else"), sync("desk"),
            plant("devices/copy.json", text(Manifest("phone", "", 3, mapOf(talk.first to Version(sha(talk.second), 1, "phone"))))), sync("desk"),
        ))
        ask("a deck renamed here, edited there under its old name", shared("decks/a.json" to deck), listOf(put("desk", "decks/b.json", deck), del("desk", "decks/a.json"), put("phone", "decks/a.json", "{\"name\":\"Fox, there\"}"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a file renamed to one name here and to another there", shared("webs/w.json" to "{}"), listOf(put("desk", "webs/x.json", "{}"), del("desk", "webs/w.json"), put("phone", "webs/y.json", "{}"), del("phone", "webs/w.json"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("one deck changed on both", shared("decks/a.json" to deck), listOf(put("desk", "decks/a.json", "{\"name\":\"Fox, here\"}"), put("phone", "decks/a.json", "{\"name\":\"Fox, there\"}"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("one deck changed on both, the store's the newer", shared("decks/a.json" to deck), listOf(put("desk", "decks/a.json", "{\"name\":\"Fox, here\"}"), put("phone", "decks/a.json", "{\"name\":\"Fox, there\"}"), sync("phone"), sync("desk")), rounds("desk", "phone"))
        ask("a deck of a device with no name", shared("decks/a.json" to deck), listOf(sync("tab"), put("desk", "decks/a.json", "{\"name\":\"Fox, here\"}"), put("tab", "decks/a.json", "{\"name\":\"Fox, on it\"}"), put("phone", "decks/a.json", "{\"name\":\"Fox, there\"}"), sync("tab"), sync("phone")), rounds("desk", "tab", "phone"))
        ask("settings changed on both", shared("prefs/neue.json" to prefs), listOf(put("desk", "prefs/neue.json", prefs.replace("PAPER", "INK")), put("phone", "prefs/neue.json", prefs.replace("holo", "none")), sync("desk"), sync("phone")), rounds("desk", "phone"))
        val deep = "{\"duel\":{\"looks\":{\"mat\":1,\"cloth\":1},\"n\":1}}"
        ask("settings changed two levels down on both", shared("prefs/neue.json" to deep), listOf(put("desk", "prefs/neue.json", deep.replace("\"mat\":1", "\"mat\":2")), put("phone", "prefs/neue.json", deep.replace("\"cloth\":1", "\"cloth\":2").replace("\"n\":1", "\"n\":2")), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("settings that are no document on one side", shared("prefs/neue.json" to prefs), listOf(put("desk", "prefs/neue.json", "[]"), put("phone", "prefs/neue.json", prefs.replace("holo", "none")), sync("desk"), sync("phone")), listOf(put("desk", "prefs/neue.json", "hex:ff"), put("phone", "prefs/neue.json", prefs), sync("phone"), sync("desk")), rounds("desk", "phone"))
        ask("settings no kotlinx writes", shared("prefs/neue.json" to "{\"a\":1,\"b\":1}"), listOf(put("desk", "prefs/neue.json", "{\"a\":Infinity,\"b\":1}"), put("phone", "prefs/neue.json", "{\"a\":1,\"b\":2}"), sync("desk"), sync("phone")))
        ask("a first sync against a store that holds other things", listOf(put("desk", "prefs/neue.json", prefs), put("desk", "decks/a.json", deck), put("desk", "webs/w.json", "{}"), sync("desk"), put("phone", "prefs/neue.json", "{\"theme\":\"INK\",\"x\":1}"), put("phone", "decks/a.json", "{}"), put("phone", "webs/w.json", "[]"), put("phone", "art/1/a.png", "hex:89504eff"), sync("phone")), rounds("desk", "phone"))
        ask("memory learnt on both", shared("ai/MEMORY.md" to memory), listOf(put("desk", "ai/MEMORY.md", "$memory- Here\n"), put("phone", "ai/MEMORY.md", "$memory- There\n"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        // Bytes that are no text: half a surrogate (whole, cut short, broken off), a cut letter and emoji, an overlong one.
        val spoilt = "hex:" + listOf("2d20eda08078", "2d20eda02078", "2d20e28278", "2d20f09f9878", "2d20c08078", "2d20f580ff78", "2d20f0808080f490808078", "2d2078eda0").joinToString("0a")
        ask("memory that is not all text, learnt on both", shared("ai/MEMORY.md" to memory, "prefs/neue.json" to prefs), listOf(put("desk", "ai/MEMORY.md", spoilt), put("phone", "ai/MEMORY.md", "$memory- There\n"), put("desk", "prefs/neue.json", "hex:7b2261223a22eda08022" + "7d"), put("phone", "prefs/neue.json", prefs.replace("holo", "none")), sync("desk"), sync("phone")), rounds("desk", "phone"))
        // An older app put up what is not all text, and two made something of it unseen of each other: what stood in it is known.
        val torn = "hex:2d20eda080780a2d20eda02078"
        val made = { by: String, at: Long, what: String -> plant("devices/$by.json", text(Manifest(by, by, at, mapOf("ai/MEMORY.md" to Version(sha(what), at, by, guide = GuideHistory(bases = listOf(sha(torn).take(12)))))))) }
        val (first, second) = "- \uFFFDx\n- \uFFFD x\n- One\n" to "- Two\n"
        ask("memory made of what was not all text, on two devices", listOf(plant("blobs/${sha(torn)}", torn), plant("blobs/${sha(first)}", first), made("tab", 900, first), sync("desk"), put("desk", "ai/MEMORY.md", "$first- Here\n"), plant("blobs/${sha(second)}", second), made("pad", 901, second), sync("desk")), rounds("desk", "phone"))
        ask("what each other rule makes of two edits", shared("ai/reports/d.json" to "[]", "ai/feedback.jsonl" to "", "ai/predictions.json" to "[]", "ai/playbooks/d.json" to "{\"deckId\":\"d\"}", "ai/evidence/d.json" to "[]", "ai/schedules.json" to "[]", "ai/brain/d/items.json" to "{}", "ai/brain/d/archive.json" to "[]", NOTED to "{\"passes\":[]}", "webs/w.json" to "{}", "ai/SOUL.md" to "calm"),
            listOf(
                put("desk", "ai/reports/d.json", "[${report(1, 1)}]"), put("phone", "ai/reports/d.json", "[${report(2, 2)}]"), put("desk", "ai/playbooks/d.json", "{\"deckId\":\"d\",\"next\":4}"), put("phone", "ai/playbooks/d.json", "{\"deckId\":\"d\",\"next\":6}"),
                put("desk", "ai/evidence/d.json", "[{\"entry\":\"a\"}]"), put("phone", "ai/evidence/d.json", "[{\"entry\":\"b\"}]"), put("desk", "ai/schedules.json", " []"), put("phone", "ai/schedules.json", "{}"), put("desk", "ai/brain/d/items.json", "{\"pinned\":[\"a\"]}"), put("phone", "ai/brain/d/items.json", "{\"cold\":[\"b\"]}"),
                put("desk", "ai/brain/d/archive.json", "[ ]"), put("phone", "ai/brain/d/archive.json", "x"), put("desk", NOTED, "{\"passes\":[],\"x\":1}"), put("phone", NOTED, "{\"passes\":[],\"y\":1}"), put("desk", "ai/predictions.json", "[ ]"), put("phone", "ai/predictions.json", "[  ]"), put("desk", "ai/feedback.jsonl", "x"), put("phone", "ai/feedback.jsonl", "\n"),
                put("desk", "webs/w.json", "{\"d\":1}"), put("phone", "webs/w.json", "{\"p\":1}"), put("phone", "ai/SOUL.md", "wry"), put("desk", "ai/SOUL.md", "dry"), sync("desk"), sync("phone"),
            ), rounds("desk", "phone"))
        val plan = { id: String, more: String -> "{\"id\":\"$id\",\"brief\":\"b\",\"profile\":{},\"everyMinutes\":60,\"desk\":\"d\"$more}" }
        ask("schedules and an archive changed on both", shared("ai/schedules.json" to "[${plan("a", "")}]", "ai/brain/d/archive.json" to "[]"), listOf(
            put("desk", "ai/schedules.json", "[${plan("a", ",\"lastRun\":9")}]"), put("phone", "ai/schedules.json", "[${plan("a", ",\"paused\":true")},${plan("c", "")}]"),
            put("desk", "ai/brain/d/archive.json", ARCHIVED.replace("ID", "i1")), put("phone", "ai/brain/d/archive.json", ARCHIVED.replace("ID", "i2")), sync("desk"), sync("phone"),
        ), rounds("desk", "phone"))
        ask("deleted here, edited there, and the other way", shared("webs/w.json" to "{}", "decks/a.json" to deck, BOOK to book), listOf(del("desk", "webs/w.json"), put("phone", "webs/w.json", "{\"p\":1}"), put("desk", "decks/a.json", "{}"), del("phone", "decks/a.json"), del("desk", BOOK), put("phone", BOOK, there), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("deleted on both", shared("webs/w.json" to "{}"), listOf(del("desk", "webs/w.json"), del("phone", "webs/w.json"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a clock far behind", shared("webs/w.json" to "{}", BOOK to book), listOf(skew("phone", -5000), put("phone", "webs/w.json", "{\"p\":1}"), put("phone", BOOK, there), sync("phone"), sync("desk"), del("phone", "webs/w.json"), sync("phone"), sync("desk")), rounds("desk", "phone"))
        ask("a clock far ahead", shared("webs/w.json" to "{}"), listOf(skew("phone", 90_000), put("phone", "webs/w.json", "{\"p\":1}"), sync("phone"), sync("desk"), put("desk", "webs/w.json", "{\"d\":1}"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a clock at the end of time", shared("webs/w.json" to "{}"), listOf(skew("phone", Long.MAX_VALUE - 60), put("phone", "webs/w.json", "{\"p\":1}"), sync("phone")) + List(60) { put("phone", "webs/x$it.json", "{}") } + sync("phone"))
        ask("a guide changed on both", shared(BOOK to book, NOTES to ParitySync.marks[0]), listOf(put("desk", BOOK, here), put("phone", BOOK, there), put("desk", NOTES, ParitySync.marks[1]), put("phone", NOTES, ParitySync.marks[2]), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("one passage of a guide changed on both", shared(BOOK to book), listOf(put("phone", BOOK, there.replace("One", "Changed there")), put("desk", BOOK, here), sync("phone"), sync("desk")), rounds("phone", "desk"))
        ask("a guide on three devices", shared(BOOK to book), listOf(sync("tab"), put("tab", BOOK, book.replace("Three", "On the tablet")), put("phone", BOOK, there), put("desk", BOOK, here), sync("tab"), sync("phone"), sync("desk")), rounds("tab", "phone", "desk"))
        val apart = listOf(Step("copy", "s", listOf("t", "")), put("phone", BOOK, here), put("desk", BOOK, there), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json")))
        ask("each publishes before it sees the other", shared(BOOK to book), apart, rounds("desk", "phone"))
        // Everything else too, since B900.
        fun unseen(path: String, was: String, one: String?, other: String?) = listOf(put("desk", path, was), sync("desk"), sync("phone"), Step("copy", "s", listOf("t", "")), if (one == null) del("phone", path) else put("phone", path, one), if (other == null) del("desk", path) else put("desk", path, other), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json"))) + rounds("desk", "phone")
        val games = { ids: String -> "{\"games\":[" + ids.split(' ').joinToString(",") { "{\"id\":\"$it\"}" } + "],\"active\":\"e\"}" }
        for ((path, texts) in listOf(
            "decks/a.json" to listOf(deck, "{\"name\":\"Fox, there\"}", "{\"name\":\"Fox, here\"}"), "ai/MEMORY.md" to listOf("$memory- Goes\n", "$memory- There\n", "$memory- Goes\n- Here\n"),
            "prefs/prep.json" to listOf(games("a b c"), games("a c there"), games("a b c here")), "ai/SOUL.md" to listOf("A voice", "A voice there", "A voice here"), "ai/mail/x.json" to listOf("{}", "{\"n\":1}", "{\"n\":2}"),
            "ai/feedback.jsonl" to listOf("", "", "{\"id\":\"t\",\"at\":3,\"target\":\"swarm:a/b\",\"kind\":\"good\"}\n"),
        )) {
            ask("each publishes $path before it sees the other's", unseen(path, texts[0], texts[1], texts[2]))
            ask("each publishes $path, one a deletion", unseen(path, texts[0], null, texts[2]), unseen(path, texts[0], texts[1], null))
        }
        // A device is put back to an older copy of itself, and writes one more thing before it syncs again: what the newer list of its
        // own holds was never taken out. A sync that ended as its list was in the store is the other case, and is asked below.
        fun entry(id: String) = "{\"entry\":\"$id\"}"
        for ((path, texts) in listOf(
            "ai/MEMORY.md" to listOf("- One\n", "- One\n- Since\n", "- One\n- Back\n"), "prefs/prep.json" to listOf(games("a"), games("a since"), games("a back")),
            "prefs/neue.json" to listOf("{\"theme\":\"dark\",\"n\":1}", "{\"theme\":\"light\",\"n\":1}", "{\"theme\":\"dark\",\"n\":2}"), "decks/a.json" to listOf(deck, "{\"name\":\"Since\"}", "{\"name\":\"Back\"}"),
            "ai/evidence/a.json" to listOf("[${entry("a")}]", "[${entry("a")},${entry("since")}]", "[${entry("a")},${entry("back")}]"),
            "ai/playbooks/a.json" to listOf("a", "a since", "a back").map { "{\"deckId\":\"a\",\"entries\":[" + it.split(' ').joinToString(",") { w -> "{\"id\":\"line-$w-1\",\"kind\":\"LINE\",\"title\":\"$w\",\"updatedAt\":3}" } + "],\"next\":2}" },
            "ai/reports/a.json" to listOf("[${report(1, 1)}]", "[${report(2, 2)},${report(1, 1)}]", "[${report(3, 3)},${report(1, 1)}]"), BOOK to listOf(book, there, here), "ai/SOUL.md" to listOf("A voice", "A voice since", "A voice back"),
        )) for (edits in listOf(true, false)) ask("$path of a device put back, ${if (edits) "and edited" else "with nothing done"}", shared(path to texts[0]), listOf(Step("keep", "desk", emptyList()), put("desk", path, texts[1]), sync("desk"), sync("phone"), Step("back", "desk", emptyList())), if (edits) listOf(put("desk", path, texts[2])) else emptyList(), rounds("desk", "phone"))
        // One side does not read: it waits, and what stands beside it goes on.
        val waiting = listOf("ai/reports/a.json", "ai/predictions.json", "ai/playbooks/a.json", "ai/evidence/a.json", "ai/schedules.json", "ai/brain/a/items.json", "ai/brain/a/archive.json", "ai/guides/fox.suggestions.json", "ai/feedback.jsonl", "ai/MEMORY.md", "prefs/neue.json", BOOK, NOTES,
            "shootout/a/alone.json", "present/p.json", "ai/proposals/a.json", "ai/exams/a.json", "world/a.json", "ai/skills/a/a.json", "ai/guide-recovery/fox.book.json/a.json", "present/p.txt")
        val whole = { path: String -> when { path == BOOK -> book; path.startsWith("shootout/") -> ShootoutCodec.encode(ShootoutLog(deck = "a")); path.endsWith(".md") || path.endsWith(".jsonl") -> ""; path.contains("brain/a/items") || path.contains("prefs/") || path.contains("suggestions") || path.contains("predictions") || path == NOTES -> "{}"; path.contains("playbooks") -> "{\"deckId\":\"a\"}"; else -> "[]" } }
        for (path in waiting) for ((what, bad) in listOf("cut off" to "[{\"a\"", "no text" to "hex:7bff7d")) {
            ask("$path here $what, and changed there", shared(path to whole(path), "webs/w.json" to "{}"), listOf(put("desk", path, bad), put("desk", "webs/w.json", "{\"n\":1}"), sync("desk"), put("phone", path, whole(path) + " "), sync("phone")), rounds("desk", "phone"), listOf(put("desk", path, whole(path) + "  ")), rounds("desk", "phone"))
            ask("$path $what in the store", shared(path to whole(path)), listOf(plant("blobs/${sha(bad)}", bad), plant("devices/tab.json", text(Manifest("tab", "Tab", 9, mapOf(path to Version(sha(bad), 900, "tab"), "webs/t.json" to Version(sha("{}"), 900, "tab"))))), plant("blobs/${sha("{}")}", "{}"), sync("desk"), put("phone", path, whole(path) + " "), sync("phone")), rounds("desk", "phone"))
        }
        ask("a tap this app does not know, beside one it does", unseen("ai/feedback.jsonl", "", "{\"id\":\"u\",\"at\":3,\"target\":\"swarm:a/b\",\"kind\":\"later\"}\n", "{\"id\":\"t\",\"at\":3,\"target\":\"swarm:a/1\",\"kind\":\"good\"}\n{\"id\":\"cut"))
        // One goes back to exactly what stood before, and the other goes on from what came after; whichever settles first.
        val dark = "{\"theme\":\"dark\",\"n\":1}"
        for ((path, x, y, w) in listOf(listOf("prefs/neue.json", dark, dark.replace("dark", "light"), "{\"theme\":\"light\",\"n\":2}"), listOf("ai/MEMORY.md", memory, "$memory- Y\n", "$memory- Y\n- W\n"), listOf("decks/a.json", deck, "{\"name\":\"Y\"}", "{\"name\":\"W\"}")))
            for (first in listOf("desk", "phone")) ask("$path, one gone back to what stood before, the $first first", listOf(put("desk", path, x), sync("desk"), sync("phone")), unseen(path, y, x, w).dropLast(6), listOf(sync(first)), rounds("desk", "phone"))
        ask("reports deleted here, and cut off in the store since", shared("ai/reports/a.json" to "[]"), listOf(del("desk", "ai/reports/a.json"), plant("blobs/${sha("[{")}", "[{"), plant("devices/tab.json", text(Manifest("tab", "Tab", 9, mapOf("ai/reports/a.json" to Version(sha("[{"), 900, "tab")))))), rounds("desk", "phone"))
        ask("three publish a deck before they see each other", shared("decks/a.json" to deck), listOf(sync("tab"), Step("copy", "s", listOf("t", "")), Step("copy", "s", listOf("u", "")), put("desk", "decks/a.json", "{\"name\":\"Desk\"}"), put("phone", "decks/a.json", "{\"name\":\"Phone\"}"), put("tab", "decks/a.json", "{\"name\":\"Tab\"}"), sync("desk"), sync("phone", store = "t"), sync("tab", store = "u"), Step("copy", "t", listOf("s", "")), Step("copy", "u", listOf("s", "")), sync("desk"), sync("tab"), sync("phone")), rounds("desk", "tab", "phone"))
        ask("each publishes one passage before it sees the other", shared(BOOK to book), listOf(Step("copy", "s", listOf("t", "")), put("phone", BOOK, here), put("desk", BOOK, book.replace("One", "Another")), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json"))), rounds("desk", "phone"))
        ask("each publishes, one a deletion", shared(BOOK to book), listOf(Step("copy", "s", listOf("t", "")), del("phone", BOOK), put("desk", BOOK, there), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json"))), rounds("desk", "phone"))
        ask("each publishes, the one looking having deleted it", shared(BOOK to book), listOf(Step("copy", "s", listOf("t", "")), put("phone", BOOK, here), del("desk", BOOK), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json"))), rounds("desk", "phone"))
        ask("each publishes, and it is edited again before they meet", shared(BOOK to book), apart, listOf(put("desk", BOOK, there.replace("Three", "Later"))), rounds("desk", "phone"))
        ask("what was published is not remembered", shared(BOOK to book), listOf(put("desk", BOOK, here), sync("desk", Fault(forgets = true)), put("desk", BOOK, book.replace("Two", "Edited later")), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a device that forgot everything", shared(BOOK to book, "webs/w.json" to "{}", "decks/a.json" to deck), listOf(Step("forget", "desk"), put("desk", BOOK, here), put("desk", "decks/a.json", "{}"), sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a guide edited while it is fetched", shared(BOOK to book), listOf(put("phone", BOOK, here), sync("phone"), sync("desk", Fault(edit = 4, path = BOOK, text = there)), sync("desk")), rounds("desk", "phone"))
        ask("a file edited while another is sent", shared("ai/MEMORY.md" to memory, "webs/w.json" to "{}"), listOf(put("desk", "ai/MEMORY.md", "$memory- More\n"), put("desk", "webs/w.json", "[1]"), sync("desk", Fault(edit = 5, path = "webs/w.json", text = "[2]")), sync("desk")), rounds("desk", "phone"))
        ask("a guide edited while another file is sent", shared("ai/MEMORY.md" to memory, BOOK to book), listOf(put("desk", "ai/MEMORY.md", "$memory- More\n"), put("desk", BOOK, here), sync("desk", Fault(edit = 5, path = BOOK, text = there)), sync("desk")), rounds("desk", "phone"))
        // The phone's changes stand; then the desk goes back to the words it had, whose content has gone from the store.
        ask("an original kept before, gone from the store and met again", shared(BOOK to book), listOf(put("desk", BOOK, here), put("phone", BOOK, book.replace("One", "Theirs")), sync("phone"), sync("desk"), sync("phone"), put("desk", BOOK, here), put("phone", BOOK, book.replace("One", "Third")), sync("phone"), Step("drop", "s", listOf("blobs/${sha(here)}")), sync("desk")), rounds("desk", "phone"))
        val marked = "{\"passes\":[{\"id\":\"s1\",\"at\":4,\"touched\":9}]}".encodeToByteArray().let { SyncMerges.suggestions(null, it, it)!!.decodeToString() }
        ask("each publishes its marks, one holding all the other's", shared(NOTED to "{\"passes\":[]}"), listOf(Step("copy", "s", listOf("t", "")), put("phone", NOTED, marked), put("desk", NOTED, "{\"passes\": []}"), sync("phone", store = "t"), sync("desk"), Step("copy", "t", listOf("s", "devices/desk.json"))), rounds("desk", "phone"))
        ask("a guide edited as it is sent", shared(BOOK to book), listOf(put("desk", BOOK, here), sync("desk", Fault(edit = 2, path = BOOK, text = there)), sync("desk")), rounds("desk", "phone"))
        ask("a file edited while another's is fetched", shared("webs/w.json" to "{}"), listOf(put("phone", "webs/w.json", "{\"p\":1}"), sync("phone"), sync("desk", Fault(edit = 4, path = "webs/w.json", text = "{\"d\":1}")), sync("desk")), rounds("desk", "phone"))
        ask("a store emptied", shared(BOOK to book, "webs/w.json" to "{}"), listOf("blobs/${sha(book)}", "blobs/${sha("{}")}", "devices/desk.json", "devices/phone.json").map { Step("drop", "s", listOf(it)) } + listOf(sync("desk"), sync("phone")), rounds("desk", "phone"))
        ask("a store put back in part", shared(BOOK to book, NOTES to ParitySync.marks[0], "webs/w.json" to "{}"), listOf("blobs/${sha(book)}", "blobs/${sha("{}")}", "blobs/${sha(ParitySync.marks[0])}").map { Step("drop", "s", listOf(it)) } + listOf(sync("desk"), sync("phone"), put("phone", NOTED, "{\"passes\":[]}")), rounds("phone", "desk"))
        ask("a content missing where one is taken", shared("webs/w.json" to "{}"), listOf(put("phone", "webs/w.json", "[]"), sync("phone"), Step("drop", "s", listOf("blobs/${sha("[]")}")), sync("desk")))
        ask("a content that comes short", shared("webs/w.json" to "{}"), listOf(put("phone", "webs/w.json", "[]"), sync("phone"), sync("desk", Fault(short = true)), sync("desk")))
        ask("the content both began from is gone", shared(BOOK to book, "prefs/neue.json" to prefs, "ai/MEMORY.md" to memory), listOf(put("desk", BOOK, here), put("phone", BOOK, there), put("desk", "prefs/neue.json", prefs.replace("PAPER", "INK")), put("phone", "prefs/neue.json", prefs.replace("holo", "none")), put("desk", "ai/MEMORY.md", "$memory- a\n"), put("phone", "ai/MEMORY.md", "- b\n"), sync("desk")) +
            listOf(book, prefs, memory).map { Step("drop", "s", listOf("blobs/${sha(it)}")) } + sync("phone"), rounds("desk", "phone"))
        ask("the content both began from is gone, and neither edit meets the other", shared(BOOK to book), listOf(put("desk", BOOK, book.dropLast(1) + ",\"later\":1}"), put("phone", BOOK, book.dropLast(1) + ",\"newer\":2}"), sync("desk"), Step("drop", "s", listOf("blobs/${sha(book)}")), sync("phone")), rounds("desk", "phone"))
        ask("the content both began from comes short", shared("prefs/neue.json" to prefs), listOf(put("desk", "prefs/neue.json", prefs.replace("PAPER", "INK")), put("phone", "prefs/neue.json", prefs.replace("holo", "none")), sync("desk"), plant("blobs/${sha(prefs)}", "x"), sync("phone")), rounds("desk", "phone"))
        val broken = "{\"title\":\"Oops\",\"chapters\":[{\"title\":\"C\",\"sections\":[{\"title\":\"S\",\"blocks\":\"lost\"}]}]}"
        ask("a guide that does not read never takes the place of one that does", shared(BOOK to book), listOf(put("phone", BOOK, there), sync("phone"), plant("blobs/${sha(broken)}", broken), plant("devices/phone.json", text(Manifest("phone", "Phone", 9, mapOf(BOOK to Version(sha(broken), 90, "phone"))))), sync("desk"), sync("desk")))
        ask("a guide that does not read, and none here", listOf(plant("blobs/${sha(broken)}", broken), plant("devices/phone.json", text(Manifest("phone", "Phone", 9, mapOf(BOOK to Version(sha(broken), 90, "phone"))))), sync("desk"), put("desk", BOOK, broken), sync("desk")))
        val worse = broken.replace("Oops", "Worse")
        fun phones(text: String, at: Long) = listOf(plant("blobs/${sha(text)}", text), plant("devices/phone.json", text(Manifest("phone", "Phone", at, mapOf(BOOK to Version(sha(text), at, "phone"))))))
        ask("a guide that does not read, on both, and another that does not", listOf(put("desk", BOOK, broken)), phones(broken, 90), listOf(sync("desk")), phones(worse, 95), listOf(sync("desk")))
        ask("notes here that do not read are not sent", shared(NOTES to ParitySync.marks[0]), listOf(put("desk", NOTES, "{\"marks\":3}"), sync("desk")))
        ask("notes that do not read never take the place of ones that do", shared(NOTES to ParitySync.marks[0]), listOf(plant("blobs/${sha("{}")}", "{}"), plant("devices/phone.json", text(Manifest("phone", "Phone", 9, mapOf(NOTES to Version(sha("{}"), 90, "phone"))))), sync("desk")), rounds("desk"))
        ask("a guide on two devices before they met", listOf(put("desk", BOOK, book.replace("One", "Changed here").replace("Two", "Changed there")), sync("desk"), put("phone", BOOK, there), sync("phone")), rounds("desk", "phone"))
        ask("a guide on two devices before they met, one the longer", listOf(put("desk", BOOK, "{\"title\":\"First\"}"), sync("desk"), put("phone", BOOK, "{\"title\":\"First\",\"bigIdea\":\"More\"}"), sync("phone")), rounds("desk", "phone"))
        ask("a deck changed here and by a device nobody lists", shared("decks/a.json" to deck), listOf(plant("blobs/${sha("{\"n\":3}")}", "{\"n\":3}"), plant("devices/tab.json", text(Manifest("tab", "Tab", 5, mapOf("decks/a.json" to Version(sha("{\"n\":3}"), 5, "gone"))))), put("desk", "decks/a.json", "{\"n\":4}"), sync("desk")))
        ask("a guide here that does not read is not sent", shared(BOOK to book), listOf(put("desk", BOOK, broken), sync("desk")))
        ask("two edits of a guide, one that does not read", shared(BOOK to book), listOf(put("desk", BOOK, broken), put("phone", BOOK, there), sync("phone"), sync("desk")), rounds("desk", "phone"))
        ask("a folder listed twice over", shared(BOOK to book, "webs/w.json" to "{}"), listOf(put("desk", BOOK, here), put("phone", BOOK, there), sync("desk", Fault(twice = true)), sync("phone", Fault(twice = true)), sync("desk", Fault(twice = true))))
        ask("manifests read again only when they moved", listOf(Step("cache", "desk"), Step("cache", "phone")), shared("webs/w.json" to "{}"), listOf(sync("desk"), sync("desk"), put("phone", "webs/w.json", "[]"), sync("phone"), sync("desk"), sync("desk"), plant("devices/nostamp.json", text(Manifest("tab", at = 3))), sync("desk"), sync("desk")))
        ask("files that are no manifest", listOf(plant("devices/readme.txt", "x"), plant("devices/", "x"), put("desk", "webs/w.json", "{}"), sync("desk"), plant("devices/a/b.json", "{}"), sync("desk")))
        ask("a manifest under a Windows folder", listOf(plant("devices/a\\b.json", "{}"), sync("desk")))
        val ok = sha("{}")
        for ((i, m) in listOf(
            "", "{", "hex:7bff7d", "{\"device\":\"tab\",\"format\":2}", "{\"device\":\" \"}", "{\"name\":\"x\"}", text(version(Version("ab", 1, "tab"))), text(version(Version(ok.uppercase(), 1, "tab"))), text(version(Version(ok, Long.MAX_VALUE, "tab"))), text(version(Version(ok, 1, "tab", true))), text(version(Version("", 1, "tab"))),
            text(version(Version(ok, Long.MAX_VALUE - 1, "tab"))), text(version(Version("", 1, "tab", true))), text(version(Version("f".repeat(63) + "g", 1, "tab"))),
        ).withIndex()) ask("a manifest that cannot be trusted ${i + 1}", listOf(put("desk", "webs/w.json", "[]"), plant("devices/tab.json", m), sync("desk")))
        ask("this device's own manifest under another's name", listOf(put("desk", "webs/w.json", "{}"), sync("desk"), plant("devices/other.json", text(Manifest("desk", "Old", 1))), sync("desk"), sync("phone")))
        ask("a device that is called something else now", listOf(put("desk", "webs/w.json", "{}"), sync("desk"), plant("devices/desk.json", text(Manifest("desk", "Before", 1, mapOf("webs/w.json" to Version(ok, 2, "desk"))))), sync("desk"), sync("desk")))
        ask("a clock that is wrong on an item", listOf(put("desk", "webs/w.json", "[]"), plant("devices/tab.json", text(version(Version(ok, Long.MAX_VALUE - 2, "tab")))), plant("blobs/$ok", "{}"), sync("desk"), put("desk", "webs/w.json", "[1]"), sync("desk"), del("desk", "webs/w.json"), sync("desk")))
        // Lists cut off as they were written, and files the place has lost (B1161, B1162), with what the app keeps between syncs and without.
        val cached = listOf(Step("cache", "desk"), Step("cache", "phone"), Step("cache", "tab"))
        fun lost(text: String) = Step("drop", "s", listOf("blobs/${sha(text)}"))
        for (kept in listOf(emptyList(), cached)) {
            val how = if (kept.isEmpty()) "" else ", with what was known"
            for ((i, cut) in listOf("", "{", "{}", "{\"device\":\"desk\"}", "{\"format\":1}", "{\"format\":2,\"items\":[]}", "{\"format\":2,\"device\":\"desk\"}").withIndex()) {
                ask("a device's own list cut ${i + 1}$how", kept, shared("decks/a.json" to deck, "webs/w.json" to "{}"), listOf(sync("desk"), put("desk", "webs/n.json", "[1]"), del("desk", "decks/a.json"), plant("devices/desk.json", cut), sync("desk"), sync("phone"), sync("desk"), sync("phone"), sync("desk")))
                ask("the one device's own list cut ${i + 1}$how", kept, listOf(put("desk", "webs/w.json", "{}"), sync("desk"), plant("devices/desk.json", cut), lost("{}"), sync("desk"), sync("desk")))
            }
            ask("a list cut otherwise at the next look$how", kept, shared("webs/w.json" to "{}"), listOf(plant("devices/desk.json", ""), sync("desk"), plant("devices/desk.json", "{"), sync("desk"), sync("desk")))
            ask("both devices' lists cut$how", kept, shared("webs/w.json" to "{}"), listOf(plant("devices/desk.json", "{"), plant("devices/phone.json", "{"), sync("phone"), sync("phone"), sync("desk"), sync("desk"), sync("phone")))
            ask("a list cut where nothing was agreed$how", kept, shared("webs/w.json" to "{}"), listOf(Step("forget", "desk"), plant("devices/desk.json", "{"), sync("desk"), sync("desk"), sync("phone")))
            for ((i, name) in listOf("\"Ada's \\\"phone\\\"\"", "\" \"", "\"cut", "\"\\x\"").withIndex()) ask("another's list cut after its name ${i + 1}$how", kept, listOf(put("desk", "webs/w.json", "{}"), plant("devices/tab.json", "{\"device\":\"tab\",\"name\":$name,\"at\":5,\"it"), sync("desk")))
            ask("a file the place has lost$how", kept, shared("decks/a.json" to deck, "webs/w.json" to "{}"), listOf(sync("desk"), lost(deck), sync("desk"), sync("phone"), sync("tab"), skew("desk", 3_500_000), sync("desk"), skew("desk", 3_700_000), sync("desk"), sync("phone"), sync("tab"), skew("desk", -9_000_000), lost(deck), sync("desk")))
            ask("a lost file that is deleted elsewhere$how", kept, shared("decks/a.json" to deck, "webs/w.json" to "{}"), listOf(del("phone", "decks/a.json"), put("phone", "webs/w.json", "[]"), sync("phone"), lost(deck), lost("{}"), Step("cache", "desk"), sync("desk"), sync("phone")))
            ask("a place put back to an earlier day$how", kept, shared("decks/a.json" to deck), listOf(sync("desk"), Step("copy", "s", listOf("old", "")), put("desk", "decks/a.json", "[2]"), put("desk", "webs/n.json", "[3]"), sync("desk"), Step("copy", "old", listOf("s", "")), lost("[2]"), lost("[3]"), sync("desk"), sync("phone"), sync("tab"), sync("desk")))
        }
        // The same two edits meet twice, and the place has lost an original kept the first time, less than an hour after it was looked at.
        val other = book.replace("One", "Changed there")
        ask("an original kept that the place has lost since", cached, shared(BOOK to book), listOf(sync("desk"), put("desk", BOOK, here), put("phone", BOOK, other), sync("phone"), sync("desk"), sync("phone"), put("desk", BOOK, book.replace("One", "A third")), sync("desk"), sync("phone"), lost(here), put("desk", BOOK, here), put("phone", BOOK, other), sync("phone"), sync("desk"), sync("phone")))
        ask("originals another device kept", shared(BOOK to book), listOf(put("desk", "ai/guide-recovery/fox.book.json/${sha(here)}.json", here), put("desk", "ai/guide-recovery/fox.book.json/other.json", there), put("desk", "ai/guide-recovery/fox.book.json/x${sha(there)}.json", there), put("desk", "world/${sha("{}")}.json", "{}"), put("desk", "world/x.book.json", "{}"), sync("desk"), sync("phone"), sync("tab")))
        ask("enough files that the table grows", (1..40).map { put("desk", "webs/w$it.json", "{\"n\":$it}") } + listOf(sync("desk"), sync("phone")) + (1..9).map { put("phone", "decks/d$it.json", "{\"n\":$it}") } + (1..5).map { del("phone", "webs/w${it * 7}.json") } + listOf(sync("phone"), sync("desk")))
    }

    /** One exchange that does nearly everything, ended at every request in turn, and once more after the request was done. */
    private fun cuts(a: Asking) {
        val memory = "- a\n"
        val before = shared(BOOK to book, "decks/a.json" to "{}", "prefs/neue.json" to "{\"a\":1,\"b\":1}", "webs/w.json" to "{}", "ai/MEMORY.md" to memory) + listOf(
            put("phone", BOOK, there.replace("One", "Both")), put("phone", "decks/a.json", "{\"p\":1}"), put("phone", "prefs/neue.json", "{\"a\":2,\"b\":1}"), del("phone", "webs/w.json"), put("phone", "ai/MEMORY.md", "- a\n- p\n"), put("phone", "webs/p.json", "{\"p\":2}"), sync("phone"),
            put("desk", BOOK, here), put("desk", "decks/a.json", "{\"d\":1}"), put("desk", "prefs/neue.json", "{\"a\":1,\"b\":2}"), put("desk", "ai/MEMORY.md", "- a\n- d\n"), put("desk", "webs/d.json", "{\"d\":2}"),
        )
        for (late in listOf(false, true)) for (n in 1..28) script(a, "ended at request $n${if (late) ", which was done" else ""}", before + listOf(sync("desk", Fault(cut = n, late = late)), sync("phone"), sync("desk"), sync("phone"), sync("desk")), brief = true)
        // A file whose sending was cut half way is sent again, and another device then takes it.
        for (n in 1..6) script(a, "half a file left at request $n", listOf(put("desk", "webs/w.json", "{\"a\":[1,2,3]}"), put("desk", "ai/SOUL.md", "a voice"), sync("desk", Fault(cut = n, half = true)), sync("phone"), sync("desk"), sync("phone")))
    }

    // ---- Scripts nobody wrote ------------------------------------------------------------------------------------------

    private val files = listOf("decks/a.json", "decks/b.json", "prefs/neue.json", "webs/w.json", "ai/MEMORY.md", "ai/decks/a.md", BOOK, BOOK, NOTES, NOTES, NOTED, "ai/reports/a.json", "ai/schedules.json", "ai/playbooks/a.json", "ai/evidence/a.json", "ai/brain/a/items.json", "world/x.json", "present/p1.json", "present/media/a.png")

    /** What an edit leaves. A guide that does not read ends every later sync of its device, so few edits leave one. */
    private fun content(r: SplitMix, path: String, was: String?): String {
        val text = edited(r, path, was)
        val rule = Sync.rule(path)
        if (rule != ConflictRule.GUIDE_BOOK && rule != ConflictRule.GUIDE_NOTES || r.below(40) == 0 || GuideMerge.read(rule, bytes(text)) != null) return text
        return if (path == BOOK) ParitySync.books[0].replace("One", "Take ${r.below(9)}") else ParitySync.marks[0]
    }

    private fun edited(r: SplitMix, path: String, was: String?): String {
        fun <T> pick(of: List<T>) = of[r.below(of.size)]
        if (r.below(40) == 0) return pick(listOf("", "x", "[]", "{}", "hex:ff00"))
        return when {
            path == BOOK -> ParityStir.document(r, was?.takeIf { it.startsWith("{") && r.below(5) > 0 } ?: pick(ParitySync.books), 1 + r.below(2))
            path == NOTES -> if (r.below(3) == 0) pick(ParitySync.marks) else ParityStir.document(r, was?.takeIf { it.startsWith("{") } ?: pick(ParitySync.marks), 1)
            path == NOTED -> "{\"passes\":[],\"n\":${r.below(4)}}"
            path.endsWith(".md") -> (was.orEmpty().removePrefix("hex:").lines().filter { it.isNotEmpty() && r.below(6) > 0 } + "- Entry ${r.below(12)}").joinToString("\n", postfix = "\n")
            path.startsWith("prefs/") -> "{" + (1..5).filter { r.below(5) > 0 }.joinToString(",") { "\"k$it\":" + if (it > 3) "{\"x\":${r.below(3)},\"y\":${r.below(3)}}" else "${r.below(3)}" } + "}"
            path.contains("reports") -> "[" + List(1 + r.below(3)) { report(r.below(9), r.below(3)) }.joinToString(",") + "]"
            path.contains("schedules") -> "[" + (1..3).filter { r.below(3) > 0 }.joinToString(",") { "{\"id\":\"s$it\",\"brief\":\"b${r.below(2)}\",\"profile\":{},\"everyMinutes\":1440,\"desk\":\"d\",\"lastRun\":${r.below(5)},\"paused\":${r.below(2) == 0}}" } + "]"
            path.contains("playbooks") -> "{\"deckId\":\"a\",\"entries\":[" + (1..4).filter { r.below(3) > 0 }.joinToString(",") { "{\"id\":\"p-$it\",\"kind\":\"PRINCIPLE\",\"title\":\"t$it\",\"body\":\"b${r.below(3)}\",\"updatedAt\":${r.below(6)}}" } + "],\"next\":${5 + r.below(4)}}"
            path.contains("evidence") -> "[" + (1..4).filter { r.below(3) > 0 }.joinToString(",") { "{\"entry\":\"e$it\",\"checkedAt\":${r.below(6)}}" } + "]"
            path.contains("brain") -> "{\"pinned\":[\"i${r.below(4)}\"],\"cold\":[\"i${r.below(4)}\"]}"
            else -> "{\"n\":${r.below(5)}}"
        }
    }

    /** A script of [length] steps: mostly edits and syncs, now and then a clock that is wrong or a store that fails. */
    private fun steps(r: SplitMix, length: Int): List<Step> {
        fun <T> pick(of: List<T>) = of[r.below(of.size)]
        val who = if (r.below(2) == 0) listOf("desk", "phone") else listOf("desk", "phone", "tab")
        val held = who.associateWith { HashMap<String, String>() }
        // Two folders that another app copies from one to the other, or one store for all.
        val apart = r.below(3) == 0
        val store = { d: String -> if (apart && d == "phone") "t" else "s" }
        val out = ArrayList<Step>()
        if (r.below(3) == 0) out += Step("cache", "desk")
        while (out.size < length) {
            val d = pick(who)
            when (r.below(20)) {
                in 0..6 -> { val p = pick(files); val t = content(r, p, held.getValue(pick(who))[p]); held.getValue(d)[p] = t; out += put(d, p, t) }
                // A file under another name: gone from one, new at the other.
                7 -> { val p = pick(files.filter { !it.contains("guides") }); val to = p.substringBeforeLast('.') + "-renamed." + p.substringAfterLast('.'); held.getValue(d)[p]?.let { t -> out += put(d, to, t); out += del(d, p); held.getValue(d).remove(p); held.getValue(d)[to] = t } }
                8 -> { val p = pick(files); held.getValue(d).remove(p); out += del(d, p) }
                9 -> out += skew(d, pick(listOf(0L, -40L, 40L, 500L)))
                10 -> if (apart) out += pick(listOf(Step("copy", "s", listOf("t", "devices/phone.json")), Step("copy", "t", listOf("s", "devices/desk.json"))))
                11 -> out += sync(d, Fault(cut = 1 + r.below(14), late = r.below(2) == 0), store(d))
                12 -> out += sync(d, Fault(forgets = true), store(d))
                13 -> { val p = pick(files); out += sync(d, Fault(edit = 1 + r.below(8), path = p, text = content(r, p, held.getValue(d)[p])), store(d)) }
                14 -> out += if (r.below(4) == 0) Step("forget", d) else sync(d, Fault(twice = r.below(2) == 0), store(d))
                else -> out += sync(d, store = store(d))
            }
        }
        if (apart) repeat(2) { out += listOf(Step("copy", "s", listOf("t", "devices/phone.json")), Step("copy", "t", listOf("s", "devices/desk.json"))) + who.map { sync(it, store = store(it)) } }
        else out += who.map { sync(it) } + who.map { sync(it) }
        return out
    }

    private fun drawn(a: Asking) {
        val scripts = (1..60).map { steps(SplitMix(7_100_000L + it), 24) } + ParityStir.made("sync scripts") { _, r -> listOf(steps(r, 40)) }
        for ((i, s) in scripts.withIndex()) {
            script(a, "drawn ${i + 1}", s, brief = true)
            if (i % 5 == 0) handed(a, "taken up in the middle of drawn ${i + 1}", s)
        }
    }

    /** The last sync of a script, asked alone of a device and a store as they stood before it. */
    private fun handed(a: Asking, name: String, steps: List<Step>) {
        val at = steps.indexOfLast { it.what == "sync" }
        val w = World(false)
        steps.take(at).forEach(w::run)
        val last = steps[at]
        val d = w.device(last.on)
        d.cache = null
        val store = last.with[0] as String
        a.ask(
            name, "next", "tick" to w.tick, "device" to d.id, "skew" to d.skew, "state" to Sync.json.encodeToString(SyncState.serializer(), d.state),
            "here" to d.items.mapValues { listOf(text(it.value.first), it.value.second) }, "store" to w.store(store).map { it.key to text(it.value) },
        ) { w.run(sync(d.id, store = store)) }
    }
}

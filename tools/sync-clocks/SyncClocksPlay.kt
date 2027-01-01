package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test

/** Devices whose clocks do not agree: `tools/sync-clocks/README.md`. The Rust half, `sync_clocks.rs`, makes the same plays. */
class SyncClocksPlay {
    /** The same rolls in both languages. */
    private class Dice(seed: Int) {
        private var at = seed.toULong() * 0x9E37_79B9_7F4A_7C15uL
        fun roll(sides: Int): Int {
            at = at * 6364136223846793005uL + 1442695040888963407uL
            return ((at shr 33) % sides.toULong()).toInt()
        }
    }

    private class Device(val name: String) : SyncStore, SyncLocal {
        var items = sortedMapOf<String, Pair<String, Long>>()
        val store = sortedMapOf<String, ByteArray>()
        /** When each file of the store was written, in whatever store: a folder's program carries the newer one. */
        val wrote = HashMap<String, Int>()
        val aside = HashSet<String>()
        var state = SyncState(name.lowercase())
        var time = 1_000_000_000_000L
        var skew = 0L
        val now get() = time + skew

        override val label = "a folder"
        override suspend fun list(folder: String) = store.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") }
        override suspend fun read(name: String) = store[name]
        override suspend fun write(name: String, bytes: ByteArray) { store[name] = bytes }
        override suspend fun delete(name: String) { store.remove(name) }
        override suspend fun snapshot() = items.mapValues { (_, v) -> v.first.encodeToByteArray().let { b -> LocalItem(Sha256.hex(b), v.second) { b } } }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items.remove(path) else items[path] = bytes.decodeToString() to now
            return true
        }
        override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean = apply("$path.${Sha256.hex(bytes).take(8)}", bytes)
        override suspend fun keepAside(path: String, bytes: ByteArray, from: String): Boolean = aside.add(bytes.decodeToString()).let { true } // since B900
        override suspend fun settle() = Unit // since 1.3.9
    }

    private class Plan(val name: String, val skews: List<Long>, val jump: Long = 0, val back: String = "")

    private val plans = buildList {
        val hour = 3_600_000L
        add(Plan("agree", listOf(0, 0, 0)))
        for ((name, by) in listOf("hour" to hour, "day" to 24 * hour, "year" to 8760 * hour)) {
            add(Plan("$name ahead", listOf(by, 0, 0)))
            add(Plan("$name behind", listOf(-by, 0, 0)))
            add(Plan("$name jumps back", listOf(by, 0, 0), jump = -by))
            add(Plan("$name falls behind", listOf(0, 0, 0), jump = -by))
            add(Plan("$name jumps ahead", listOf(0, 0, 0), jump = by))
        }
        add(Plan("all differ", listOf(8760 * hour, -24 * hour, hour)))
        // Put back to an older copy of itself: what it holds alone, or with what it had agreed then.
        for (back in listOf("items", "state")) for ((name, by) in listOf("" to 0L, " year ahead" to 8760 * hour, " year behind" to -8760 * hour)) {
            add(Plan("put back $back$name", listOf(by, 0, 0), back = back))
        }
    }

    private val kinds = listOf("numbers", "switches", "theres", "memory", "games", "decks", "voice")

    private fun path(kind: String) = when (kind) {
        "memory" -> "ai/MEMORY.md"
        "games" -> "prefs/prep.json"
        "decks" -> "decks/a.json"
        "voice" -> "ai/SOUL.md"
        else -> "prefs/neue.json"
    }

    /** What was written, taken out by nobody, and is nowhere: a line of the play's outcome. */
    private fun play(seed: Int, kind: String, count: Int, plan: Plan): String = runBlocking {
        val dice = Dice(seed)
        val path = path(kind)
        val all = listOf("Desk", "Tablet", "Phone").take(count).map(::Device)
        var writes = 0
        var published = ""
        fun carry(from: Device, to: Device, part: Boolean) {
            if (from === to) return
            for ((name, bytes) in from.store) {
                val newer = name !in to.store || to.wrote.getValue(name) < from.wrote.getValue(name)
                if (newer && (!part || name.startsWith("blobs/") || dice.roll(2) == 0)) {
                    to.store[name] = bytes
                    to.wrote[name] = from.wrote.getValue(name)
                }
            }
        }
        suspend fun sync(d: Device) {
            val held = HashMap(d.store)
            d.time += 10
            d.state = SyncEngine(d, d, d.name.lowercase(), d.name, { d.now }).run(d.state).first
            for ((name, bytes) in d.store) if (held[name] !== bytes) d.wrote[name] = ++writes
            if (d === all[0]) published = d.items[path]?.first.orEmpty()
        }
        suspend fun settled(): Boolean {
            repeat(20) {
                var quiet = true
                for (d in all) {
                    for (a in all) for (b in all) carry(a, b, false)
                    val (was, at) = d.items.mapValues { it.value.first } to writes
                    sync(d)
                    if (writes != at || d.items.mapValues { it.value.first } != was) quiet = false
                }
                if (quiet) return true
            }
            return false
        }

        val set = IntArray(count * 2)
        val (written, gone) = LinkedHashSet<String>() to HashSet<String>()
        fun put(d: Device, text: String) { d.items[path] = text to d.now }
        fun held(d: Device) = d.items.getValue(path).first
        fun keys(d: Device) = Json.parseToJsonElement(held(d)).jsonObject
        fun word(k: Int): JsonElement? = if (kind == "theres" && set[k] == 0) null else JsonPrimitive(set[k])
        /** The things of a list: memory's lines, or Prep's games by their ids. */
        fun things(d: Device) = if (kind == "memory") held(d).lines().filter { it.isNotEmpty() }
            else Json.parseToJsonElement(held(d)).jsonObject.getValue("games").jsonArray.map { it.jsonObject.getValue("id").jsonPrimitive.content }
        fun list(of: List<String>) = if (kind == "memory") of.joinToString("") { "$it\n" } else "{\"games\":[" + of.joinToString(",") { "{\"id\":\"$it\"}" } + "]}"
        /** Each device sets two keys of its own, and no other's. */
        fun set(d: Device, k: Int, value: Int) {
            set[k] = value
            val now = keys(d).toSortedMap()
            now.remove("k$k")
            word(k)?.let { now["k$k"] = it }
            put(d, JsonObject(now).toString())
        }
        fun edit(i: Int, n: Int) {
            val d = all[i]
            when (kind) {
                "numbers", "switches", "theres" -> {
                    val k = i * 2 + dice.roll(2)
                    set(d, k, if (kind == "numbers") n else 1 - set[k])
                }
                "memory", "games" -> {
                    val has = things(d)
                    val one = if (kind == "memory") "- l$n" else "l$n"
                    if (dice.roll(3) == 0 && has.isNotEmpty()) {
                        val out = has[dice.roll(has.size)]
                        gone += out
                        put(d, list(has - out))
                    } else {
                        written += one
                        put(d, list(has + one))
                    }
                }
                else -> {
                    gone += held(d)
                    written += "v$n"
                    put(d, "v$n")
                }
            }
        }

        all.forEachIndexed { i, d -> d.skew = plan.skews[i] }
        put(all[0], when (kind) {
            "numbers", "switches", "theres" -> JsonObject((0 until count * 2).mapNotNull { k -> word(k)?.let { "k$k" to it } }.toMap()).toString()
            "memory" -> "- first\n"
            "games" -> list(listOf("first"))
            else -> "first"
        })
        settled()
        var kept = all[0].items to all[0].state
        val ops = 20 + dice.roll(40)
        for (n in 1..ops) {
            val gap = dice.roll(1_200_000)
            all.forEach { it.time += gap }
            if (n == ops / 4) kept = java.util.TreeMap(all[0].items) to all[0].state
            if (n == ops / 2) {
                val d = all[0]
                d.skew += plan.jump
                if (plan.back.isNotEmpty()) {
                    // What it never sent goes with the putting back, whatever sync does.
                    when (kind) {
                        "memory" -> gone += things(d).filter { it !in published.lines() }
                        "games" -> gone += things(d).filter { "\"$it\"" !in published }
                        "decks", "voice" -> gone += held(d)
                    }
                    d.items = kept.first
                    if (plan.back == "state") d.state = kept.second
                    if (kind in listOf("numbers", "switches", "theres")) for (k in 0..1) {
                        set(d, k, if (kind == "numbers") 1000 + k else 1 - (keys(d)["k$k"]?.jsonPrimitive?.int ?: 0))
                    } else edit(0, 1000)
                }
            }
            val i = dice.roll(count)
            when (dice.roll(4)) {
                0, 1 -> edit(i, n)
                2 -> sync(all[i])
                else -> {
                    val to = all[dice.roll(count)]
                    carry(all[i], to, dice.roll(3) == 0)
                }
            }
        }
        if (!settled()) return@runBlocking "never settles"
        if (all.map { d -> d.items.mapValues { it.value.first } }.distinct().size > 1) return@runBlocking "they differ"
        val d = all[0]
        val lost = when (kind) {
            "numbers", "switches", "theres" -> (0 until count * 2).filter { keys(d)["k$it"] != word(it) }.map { "k$it" }
            "memory", "games" -> written.filter { it !in gone && it !in things(d) }
            else -> written.filter { w -> w !in gone && d.items.values.none { it.first == w } && all.none { w in it.aside } }
        }
        "lost [${lost.joinToString()}] held " + d.items.entries.joinToString(" ") { "${it.key}=${it.value.first.replace("\n", "|")}" }
    }

    @Test
    fun clocks() {
        val plays = System.getenv("PLAYS")?.toInt() ?: 200
        File(System.getenv("OUT") ?: return).printWriter().use { out ->
            for (count in 2..3) for (kind in kinds) for (plan in plans) {
                val lines = (1..plays).toList().parallelStream().map { play(it, kind, count, plan) }.toList()
                lines.forEachIndexed { i, line -> out.print("$count devices, $kind, ${plan.name}, seed ${i + 1}: $line\n") }
            }
        }
    }
}

// Not part of the app's tests: devices of neue-v1.3.6 and of today's Kotlin app over one store, 15,000 made-up walks (reviewer C).
// Put it in app/core/src/commonTest/kotlin/com/kaiharimoto/mastertool/core/syncold/, with 1.3.6's own engine beside it:
//   for f in GuideHistory GuideMerge InboundPath JsonMerge Sha256 Sync SyncEngine SyncMerges SyncPlan; do
//     git show neue-v1.3.6:app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/sync/$f.kt |
//       sed 's/mastertool\.core\.sync\b/mastertool.core.syncold/' > $f.kt
//   done
// then ./gradlew :core:jvmTest --tests '*BesideOlderTest' -i | grep WALKS
package com.kaiharimoto.mastertool.core.syncold

import kotlinx.coroutines.test.runTest
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private typealias NewEngine = com.kaiharimoto.mastertool.core.sync.SyncEngine
private typealias NewStore = com.kaiharimoto.mastertool.core.sync.SyncStore
private typealias NewLocal = com.kaiharimoto.mastertool.core.sync.SyncLocal
private typealias NewItem = com.kaiharimoto.mastertool.core.sync.LocalItem
private typealias NewVersion = com.kaiharimoto.mastertool.core.sync.Version
private typealias NewState = com.kaiharimoto.mastertool.core.sync.SyncState
private typealias NewJson = com.kaiharimoto.mastertool.core.sync.Sync

/** Devices of neue-v1.3.6 and of this app over one store, edited, cleared, deleted, cut off and synced at random (reviewer C). */
class BesideOlderTest {
    private val files = LinkedHashMap<String, ByteArray>()
    private var clock = 1_000L
    private var left = Int.MAX_VALUE
    private var near = false
    private var back = 0
    private var tooth = false
    private fun asked() { if (left-- <= 0) throw IllegalStateException("The store went away.") }

    private inner class Device(val name: String, val old: Boolean) {
        val items = LinkedHashMap<String, Pair<String, Long>>()
        var state = """{"device":"$name"}"""
        val lists = ArrayList<Long>()
        var kept = 0
        fun put(path: String, text: String?) { if (text == null) items.remove(path) else items[path] = text to clock }
        fun copy(path: String, bytes: ByteArray) { kept++; put(path.removeSuffix(".json") + "-" + Sha256.hex(bytes).take(8) + ".json", bytes.decodeToString()) }

        suspend fun sync() {
            clock += 10
            if (old) {
                val store = object : SyncStore {
                    override val label = "a folder"
                    override suspend fun list(folder: String): List<String> { asked(); return files.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") } }
                    override suspend fun read(name: String): ByteArray? { asked(); return files[name] }
                    override suspend fun write(name: String, bytes: ByteArray) { asked(); files[name] = bytes }
                    override suspend fun delete(name: String) { files.remove(name) }
                }
                val local = object : SyncLocal {
                    override suspend fun snapshot() = items.mapValues { (_, v) -> LocalItem.of(v.first.encodeToByteArray(), v.second) }
                    override suspend fun apply(path: String, bytes: ByteArray?): Boolean { put(path, bytes?.decodeToString()); return true }
                    override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean { copy(path, bytes); return true }
                }
                val was = Sync.json.decodeFromString(SyncState.serializer(), state)
                state = Sync.json.encodeToString(SyncState.serializer(), SyncEngine(store, local, name, name, { ++clock }).run(was).first)
            } else {
                val store = object : NewStore {
                    override val label = "a folder"
                    override val near get() = this@BesideOlderTest.near
                    override suspend fun list(folder: String): List<String> { asked(); return files.keys.filter { it.startsWith("$folder/") }.map { it.removePrefix("$folder/") } }
                    override suspend fun read(name: String): ByteArray? { asked(); return files[name] }
                    override suspend fun write(name: String, bytes: ByteArray) { asked(); files[name] = bytes }
                    override suspend fun delete(name: String) { files.remove(name) }
                }
                val local = object : NewLocal {
                    override suspend fun snapshot() = items.mapValues { (_, v) -> NewItem.of(v.first.encodeToByteArray(), v.second) }
                    override suspend fun apply(path: String, bytes: ByteArray?): Boolean { put(path, bytes?.decodeToString()); return true }
                    override suspend fun keepCopy(path: String, bytes: ByteArray, from: String): Boolean { copy(path, bytes); return true }
                    override fun took(path: String, version: NewVersion) {}
                    override fun publishes(at: Long) { lists += at }
                    override fun published(at: Long) = at in lists
                }
                val was = NewJson.json.decodeFromString(NewState.serializer(), state)
                state = NewJson.json.encodeToString(NewState.serializer(), NewEngine(store, local, name, name, { ++clock }).run(was).first)
            }
            lists.clear()
        }
    }

    private val notes = listOf("ai/MEMORY.md", "ai/decks/a.md")
    private val decks = listOf("decks/a.json", "decks/b.json")
    private val plain = listOf("duel/lines.txt", "effects/1.js")

    private suspend fun walk(seed: Int, versions: List<Boolean>, clears: Boolean) {
        files.clear(); clock = 1_000; left = Int.MAX_VALUE
        val r = Random(seed)
        near = r.nextBoolean()
        val all = versions.mapIndexed { i, old -> Device("d$i", old) }
        // What each entry of Ai's notes is, and whether anybody took it out.
        val written = LinkedHashMap<String, MutableSet<String>>()
        val out = HashSet<String>()
        var n = 0
        val said = ArrayList<String>()
        repeat(60) {
            clock += 5
            val d = all.random(r)
            when (r.nextInt(12)) {
                0, 1, 2 -> { val p = notes.random(r); val e = "Entry number ${++n} of ${d.name}"; written.getOrPut(p) { HashSet() } += e
                    d.put(p, (d.items[p]?.first?.ifBlank { null } ?: "# Notes\n") + "\n- $e\n"); said += "${d.name} adds $n to $p" }
                3 -> { val p = decks.random(r); d.put(p, """{"name":"Deck ${++n}","main":[$n]}"""); said += "${d.name} edits $p $n" }
                4 -> { val p = plain.random(r); d.put(p, "line ${++n}\n"); said += "${d.name} writes $p $n" }
                5 -> { val p = (decks + plain).random(r); if (p in d.items) { d.put(p, null); said += "${d.name} deletes $p" } }
                6 -> if (clears) { val p = (notes + plain).random(r); if (p in d.items) {
                    // As its own app clears a file by hand.
                    written[p]?.filter { it in d.items.getValue(p).first }?.let { out += it }
                    d.put(p, if (d.old) "" else "\n"); said += "${d.name} clears $p" } }
                7 -> { left = r.nextInt(1, 14); runCatching { d.sync() }; left = Int.MAX_VALUE; said += "${d.name} cut off" }
                else -> { d.sync(); said += "${d.name} syncs" }
            }
        }
        repeat(8) { all.forEach { it.sync() } }
        val held = all.map { d -> d.items.mapValues { it.value.first } }
        assertTrue(held.all { it == held[0] }, "seed $seed $versions: they hold the same\n${said.joinToString("\n")}\n${held.joinToString("\n")}")
        val before = files.filterKeys { it.startsWith("blobs/") }.size
        all.forEach { it.sync() }
        assertEquals(before, files.filterKeys { it.startsWith("blobs/") }.size, "seed $seed: at rest")
        for ((p, entries) in written) back += entries.count { it in out && it in held[0][p].orEmpty() }
        if (tooth) out.clear()
        for ((p, entries) in written) for (e in entries) if (e !in out) assertTrue(e in held[0][p].orEmpty(), "seed $seed $versions: “$e” is gone from $p\n${said.joinToString("\n")}\n${held[0][p]}")
    }

    private fun walks(clears: Boolean): String {
        var bad = 0; var first = ""
        var count = 0
        for (versions in listOf(listOf(true, true), listOf(false, false), listOf(true, false), listOf(true, false, false), listOf(true, true, false))) {
            var here = 0
            back = 0
            for (seed in 1..1500) {
                count++
                val why = runCatching { runTest { walk(seed, versions, clears) } }.exceptionOrNull() ?: continue
                here++; bad++
                if (first.isEmpty() && versions != listOf(true, true)) first = why.message.orEmpty()
            }
            println("WALKS clears=$clears old=$versions bad=$here, cleared and back=$back")
        }
        println("WALKS of $count, $bad bad\n$first")
        return first
    }

    @Test fun nothingWrittenIsLostBesideAnOlderApp() { assertEquals("", walks(false)) }
    @Test fun theWalksCanFail() { tooth = true; assertTrue(walks(true).isNotEmpty()) }
    @Test fun norWhereFilesAreCleared() { assertEquals("", walks(true)) }
}

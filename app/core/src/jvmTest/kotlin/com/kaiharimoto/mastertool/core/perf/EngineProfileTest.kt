package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TableKey
import com.kaiharimoto.mastertool.core.duel.search.TurnSearch
import java.io.File
import java.lang.management.ManagementFactory
import jdk.jfr.Configuration
import jdk.jfr.Recording
import kotlin.test.Test

/**
 * The duel search's cost on the reference table, measured (docs/perf/LANGUAGE.md): `TurnSearch` from [FxRef.full] at its
 * default budget, the JIT warmed first, then searches timed one by one with the bytes each allocated and the collector's
 * pauses beside them. A JFR recording of the timed searches is written for `jfr view hot-methods`.
 *
 * Measuring only: it runs when `NEUE_PERF_ENGINE` is set (its value is how many seconds to warm, default 30), and writes to
 * `NEUE_PERF_OUT` (default `build/perf`). Nothing here is a test of behaviour.
 */
class EngineProfileTest {
    private val kit = GoldfishFixtures.kit(GoldfishFixtures.trust(FxRef.book.cards.mapNotNull { FxRef.book.script(it) }))

    private class Run(val ms: Double, val moves: Int, val positions: Int, val bytes: Long, val value: Double, val complete: Boolean)

    private fun search(t: FxTable): Run {
        val threads = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean
        val id = Thread.currentThread().id
        val before = threads.getThreadAllocatedBytes(id)
        val started = System.nanoTime()
        val r = TurnSearch(kit).search(t, FxEngine.next(t))
        val ms = (System.nanoTime() - started) / 1e6
        return Run(ms, r.moves, r.positions, threads.getThreadAllocatedBytes(id) - before, r.value, r.complete)
    }

    @Test
    fun turnSearchOnTheReferenceTable() {
        val warmSeconds = System.getenv("NEUE_PERF_ENGINE")?.toLongOrNull() ?: return
        val out = File(System.getenv("NEUE_PERF_OUT") ?: "build/perf").apply { mkdirs() }
        val seeds = (1L..8L).toList()
        val tables = seeds.map { FxRef.full(it).second }
        // Warm: the JIT's later tiers take seconds to settle on this code (FxBenchTest).
        val w0 = System.nanoTime()
        var warm = 0
        while ((System.nanoTime() - w0) / 1e9 < warmSeconds) { search(tables[warm % tables.size]); warm++ }
        val gcs = ManagementFactory.getGarbageCollectorMXBeans()
        fun gcCount() = gcs.sumOf { it.collectionCount }
        fun gcMs() = gcs.sumOf { it.collectionTime }
        val c0 = gcCount()
        val t0 = gcMs()
        val rec = Recording(Configuration.getConfiguration("profile")).apply { start() }
        val runs = ArrayList<Run>()
        repeat(3) { tables.forEach { runs += search(it) } }
        rec.stop()
        rec.dump(out.resolve("turnsearch.jfr").toPath())
        rec.close()
        val gcN = gcCount() - c0
        val gcT = gcMs() - t0
        val ms = runs.sumOf { it.ms }
        val moves = runs.sumOf { it.moves.toLong() }
        val positions = runs.sumOf { it.positions.toLong() }
        val bytes = runs.sumOf { it.bytes }
        val rt = Runtime.getRuntime()
        val lines = buildList {
            add("warm searches: $warm in $warmSeconds s")
            add("timed searches: ${runs.size}, ${"%.0f".format(ms)} ms")
            add("engine moves: $moves, ${"%.0f".format(moves * 1000 / ms)} a second")
            add("positions (tables kept): $positions, ${"%.0f".format(positions * 1000 / ms)} a second")
            add("allocated: ${bytes / 1_000_000} MB, ${bytes / moves} bytes a move, ${bytes / positions} bytes a position")
            add("collections: $gcN, $gcT ms in total (${"%.1f".format(100.0 * gcT / ms)} % of the time)")
            add("heap now: ${(rt.totalMemory() - rt.freeMemory()) / 1_000_000} MB of ${rt.totalMemory() / 1_000_000} MB, max ${rt.maxMemory() / 1_000_000} MB")
            runs.take(tables.size).forEachIndexed { i, r ->
                add("seed ${seeds[i]}: ${"%.1f".format(r.ms)} ms, ${r.moves} moves, ${r.positions} positions, value ${r.value}, complete ${r.complete}")
            }
        }
        out.resolve("turnsearch.txt").writeText(lines.joinToString("\n") + "\n")
        lines.forEach { println("EngineProfile: $it") }
    }

    /**
     * The same searches on the text's key and on the structural one (docs/perf/LANGUAGE.md §3), alternated so the machine's
     * drift falls on both. Before any time is compared each pair is held to the same work: the same engine moves, the same
     * tables kept and the same answer.
     */
    @Test
    fun theTwoKeysOnTheSameSearches() {
        val warmSeconds = System.getenv("NEUE_PERF_KEYS")?.toLongOrNull() ?: return
        val out = File(System.getenv("NEUE_PERF_OUT") ?: "build/perf").apply { mkdirs() }
        val tables = (1L..8L).map { FxRef.full(it).second }
        fun on(text: Boolean, t: FxTable): Run { TableKey.byText = text; try { return search(t) } finally { TableKey.byText = false } }
        val w0 = System.nanoTime()
        var warm = 0
        while ((System.nanoTime() - w0) / 1e9 < warmSeconds) { on(warm % 2 == 0, tables[warm % tables.size]); warm++ }
        val text = ArrayList<Run>()
        val structural = ArrayList<Run>()
        repeat(3) { round ->
            tables.forEachIndexed { i, t ->
                // Alternated: text first in even rounds, structural first in odd ones.
                val pair = if ((round + i) % 2 == 0) on(true, t) to on(false, t) else on(false, t).let { s -> on(true, t) to s }
                check(pair.first.moves == pair.second.moves && pair.first.positions == pair.second.positions) { "seed ${i + 1}: not the same work" }
                check(pair.first.value == pair.second.value && pair.first.complete == pair.second.complete) { "seed ${i + 1}: not the same answer" }
                text += pair.first
                structural += pair.second
            }
        }
        fun line(name: String, runs: List<Run>): String {
            val ms = runs.sumOf { it.ms }
            val moves = runs.sumOf { it.moves.toLong() }
            val sorted = runs.map { it.ms }.sorted()
            return "$name: ${runs.size} searches, ${moves} engine moves (the same on both), ${"%.0f".format(ms)} ms, " +
                "${"%.0f".format(moves * 1000 / ms)} moves a second, median search ${"%.1f".format(sorted[sorted.size / 2])} ms, " +
                "${runs.sumOf { it.bytes } / moves} bytes a move"
        }
        val lines = listOf("warm searches: $warm in $warmSeconds s", line("text key", text), line("structural key", structural))
        out.resolve("keys.txt").writeText(lines.joinToString("\n") + "\n")
        lines.forEach { println("EngineKeys: $it") }
    }
}

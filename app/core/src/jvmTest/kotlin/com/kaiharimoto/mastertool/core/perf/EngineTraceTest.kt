package com.kaiharimoto.mastertool.core.perf

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxWalker
import com.kaiharimoto.mastertool.core.parity.ParityEffects
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonObject
import java.io.File
import java.lang.management.ManagementFactory
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The duel's physics as a trace, for the language comparison (docs/perf/LANGUAGE.md): seeded walks over the reference table
 * ([FxRef.full]), each engine move's actions as the engine made them, with the table it started from. A port of the physics
 * (`DuelRules`) in another language replays the same actions from the same tables and must reach the same [canon] after
 * every move; both are then timed on the same work.
 *
 * Each move also says how the engine came to it, so a port of the engine (R4.2) is held to it too: the walk's seed (its
 * first move), the seat, the move as `ParityEffects.moveEl` writes it, where it stood among the seat's moves (`pick` of
 * `count`), and the walk's answers to each decision the move asked, in order.
 *
 * After the full table's walks, which are as they were when the trace was first written, the same walks go over every other
 * reference table the `fx-moves` lane lays ([ParityEffects.walkTables]), [TABLE_SEEDS] each. Such a walk's first move also
 * carries its table's spec (`table`), as the lane's input holds it, since its seed no longer names its table.
 *
 * Measuring only: it runs when `NEUE_PERF_TRACE` names the folder to write to (`trace.jsonl`, `kotlin.txt`). The timings are of
 * the full table's walks alone, so they stay comparable with those taken before the other tables were walked.
 */
class EngineTraceTest {
    /** One engine move: the table before it (the walk's first only, else null: it is the last move's result) and its actions. */
    private class Step(
        val start: DuelState?,
        val actions: List<DuelAction>,
        val canon: Long,
        val structural: Long,
        val seed: Long?,
        val seat: Int,
        val move: String,
        val pick: Int,
        val count: Int,
        val answers: List<List<Int>>,
        /** The walk's table's spec, on its first move, when it is not [FxRef.full]'s. */
        val table: JsonObject?,
    )

    /** Walks of at most [steps] moves from each of [seeds], on [table] when given, else on [FxRef.full] of the seed. */
    private fun walks(seeds: LongRange, steps: Int, table: ParityEffects.Laid? = null): List<Step> {
        val out = ArrayList<Step>()
        for (seed in seeds) {
            val r = Random(seed)
            var t: FxTable = table?.make()?.second ?: FxWalker.start(seed).second
            val walker = FxWalker.chooser(r, cancelOneIn = 0)
            // The walker's answers, noted as it gives them.
            val answers = ArrayList<List<Int>>()
            val choose = Chooser { d -> walker.choose(d).also { answers += it } }
            var first = true
            repeat(steps) {
                val seat = FxEngine.next(t)
                val moves = FxEngine.moves(t, seat)
                if (moves.isEmpty()) return@repeat
                answers.clear()
                val pick = r.nextInt(moves.size)
                val p = FxEngine.play(t, seat, moves[pick], choose)
                if (p is FxPlay.Done && p.actions.isNotEmpty()) {
                    out += Step(
                        if (first) t.state else null, p.actions, hash(canon(p.state)), structural(p.state),
                        if (first) seed else null, seat, ParityEffects.moveEl(moves[pick]).toString(), pick, moves.size, answers.toList(),
                        if (first) table?.spec else null,
                    )
                    first = false
                    t = FxTable(p.state, p.fx, t.book, t.facts, t.seed)
                }
            }
        }
        return out
    }

    @Test
    fun physicsTrace() {
        val dir = System.getenv("NEUE_PERF_TRACE")?.let(::File) ?: return
        dir.mkdirs()
        val full = walks(1L..400L, 60)
        val walked = ParityEffects.walkTables.map { it to walks(TABLE_SEEDS, 60, it) }
        val steps = full + walked.flatMap { it.second }
        val json = DuelCodec.json
        // The trace, one move a line: {"start": table or null, "actions": [...], "canon": hash, "structural": hash}, then how
        // the engine came to the move: {"seed": the walk's (its first move only), "seat", "move", "pick", "count", "answers"},
        // and on a walk's first move off the full table, {"table": its spec}.
        dir.resolve("trace.jsonl").bufferedWriter().use { w ->
            steps.forEach { s ->
                w.write("{\"start\":")
                w.write(s.start?.let { json.encodeToString(DuelState.serializer(), it) } ?: "null")
                w.write(",\"actions\":")
                w.write(json.encodeToString(ListSerializer(DuelAction.serializer()), s.actions))
                w.write(",\"canon\":\"${java.lang.Long.toUnsignedString(s.canon)}\",\"structural\":\"${java.lang.Long.toUnsignedString(s.structural)}\"")
                if (s.seed != null) w.write(",\"seed\":${s.seed}")
                if (s.table != null) w.write(",\"table\":${s.table}")
                w.write(",\"seat\":${s.seat},\"move\":${s.move},\"pick\":${s.pick},\"count\":${s.count},\"answers\":")
                w.write(s.answers.joinToString(",", "[", "]") { a -> a.joinToString(",", "[", "]") })
                w.write("}\n")
            }
        }
        // What kinds of action the physics is asked to make, so the port covers every one.
        val kinds = steps.flatMap { s -> s.actions.map { it::class.simpleName } }.groupingBy { it }.eachCount()
        // The trace replayed by DuelRules alone, as the port will replay it: the canon must match the engine's after each move.
        val tables = ArrayList<DuelState>(steps.size)
        var state: DuelState? = null
        for (s in steps) {
            var at = s.start ?: state!!
            for (a in s.actions) at = (DuelRules.apply(at, a, null) as Outcome.Ok).state
            assertEquals(s.canon, hash(canon(at)), "the physics alone reaches the engine's table")
            tables += at
            state = at
        }
        // Timed on the full table's walks alone: the same replay again and again (warm), then the keys of every table.
        val threads = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean
        val id = Thread.currentThread().id
        val actions = steps.sumOf { it.actions.size }
        val fullActions = full.sumOf { it.actions.size }
        val fullTables = tables.subList(0, full.size)
        fun replay(): Long {
            var sum = 0L
            var st: DuelState? = null
            for (s in full) {
                var at = s.start ?: st!!
                for (a in s.actions) at = (DuelRules.apply(at, a, null) as Outcome.Ok).state
                sum += at.turn
                st = at
            }
            return sum
        }
        fun keys(): Long { var sum = 0L; for (t in fullTables) sum += hash(canon(t)); return sum }
        fun structuralKeys(): Long { var sum = 0L; for (t in fullTables) sum += structural(t); return sum }
        // The structural key must tell apart exactly the tables the text does, on this trace.
        val byText = HashMap<Long, Long>()
        for (t in tables) {
            val k = hash(canon(t))
            val st = structural(t)
            val was = byText.put(k, st)
            check(was == null || was == st) { "the structural key differs on equal tables" }
        }
        check(byText.values.toSet().size == byText.size) { "the structural key joins tables the text keeps apart" }
        val lines = ArrayList<String>()
        lines += "moves ${steps.size}, actions $actions, kinds $kinds"
        lines += "full table: moves ${full.size}, actions $fullActions (FxRef.full, seeds 1 to 400; the timings below are of these alone)"
        lines += "other tables, seeds ${TABLE_SEEDS.first} to ${TABLE_SEEDS.last} each: " + walked.joinToString("; ") { (laid, w) ->
            "${laid.name} moves ${w.size}, actions ${w.sumOf { it.actions.size }}"
        }
        for ((label, op, unit) in listOf(Triple("physics", ::replay, fullActions), Triple("keys", ::keys, fullTables.size), Triple("keys (structural)", ::structuralKeys, fullTables.size))) {
            val w0 = System.nanoTime()
            while (System.nanoTime() - w0 < 20_000_000_000L) op()
            val rates = ArrayList<Double>()
            var bytes = 0L
            val gcs = ManagementFactory.getGarbageCollectorMXBeans()
            val gc0 = gcs.sumOf { it.collectionTime }
            val n0 = gcs.sumOf { it.collectionCount }
            repeat(20) {
                val b0 = threads.getThreadAllocatedBytes(id)
                val t0 = System.nanoTime()
                op()
                rates += unit * 1e9 / (System.nanoTime() - t0)
                bytes += threads.getThreadAllocatedBytes(id) - b0
            }
            rates.sort()
            lines += "$label: median ${"%.0f".format(rates[10])} a second (best ${"%.0f".format(rates.last())}), ${bytes / (20L * unit)} bytes allocated each, " +
                "${gcs.sumOf { it.collectionCount } - n0} collections taking ${gcs.sumOf { it.collectionTime } - gc0} ms over 20 passes"
        }
        // Each move's time, every move of 20 passes: the tail is where a collector's pause shows.
        val each = DoubleArray(full.size * 20)
        var k = 0
        repeat(20) {
            var st: DuelState? = null
            for (s in full) {
                val t0 = System.nanoTime()
                var at = s.start ?: st!!
                for (a in s.actions) at = (DuelRules.apply(at, a, null) as Outcome.Ok).state
                each[k++] = (System.nanoTime() - t0) / 1000.0
                st = at
            }
        }
        each.sort()
        fun pct(p: Double) = each[((each.size - 1) * p).toInt()]
        lines += "a move (µs): median ${"%.2f".format(pct(0.5))}, p99 ${"%.2f".format(pct(0.99))}, p99.9 ${"%.2f".format(pct(0.999))}, worst ${"%.1f".format(each.last())}"
        val status = File("/proc/self/status").takeIf { it.exists() }?.readLines().orEmpty()
        fun kb(key: String) = status.firstOrNull { it.startsWith(key) }?.split(Regex("\\s+"))?.getOrNull(1)?.toLongOrNull() ?: 0L
        val rt = Runtime.getRuntime()
        lines += "resident ${kb("VmRSS:") / 1024} MB now, ${kb("VmHWM:") / 1024} MB at most; heap in use ${(rt.totalMemory() - rt.freeMemory()) / 1_000_000} MB of ${rt.totalMemory() / 1_000_000} MB committed"
        dir.resolve("kotlin.txt").writeText(lines.joinToString("\n") + "\n")
        lines.forEach { println("EngineTrace: $it") }
    }

    companion object {
        /** The walks on each reference table after the full one: as many as keep the trace gate's debug replay short. */
        val TABLE_SEEDS: LongRange = 1L..100L

        /** The table as one text, every field the physics writes, in a fixed order: the same in any port. */
        fun canon(s: DuelState): String {
            val b = StringBuilder(4096)
            b.append(s.turn).append('|').append(s.active).append('|').append(s.phase.ordinal).append('|')
            fun list(xs: List<Int?>) { xs.forEach { b.append(it ?: -1).append(',') }; b.append(';') }
            s.seats.forEach { seat ->
                b.append(seat.lp).append(':')
                PileKind.entries.forEach { k -> list(seat.pile(k)) }
                list(seat.monsters); list(seat.spells); b.append(seat.field ?: -1).append(';')
            }
            list(s.emz)
            s.cards.keys.sorted().forEach { uid ->
                val c = s.card(uid)!!
                b.append(uid).append(':').append(c.code).append(':').append(c.owner).append(':').append(c.controller).append(':')
                    .append(c.pos.ordinal).append(':').append(if (c.token) 1 else 0).append(':')
                c.counters.entries.sortedBy { it.key }.forEach { (k, v) -> b.append(k).append('=').append(v).append(',') }
                b.append(':'); list(c.under)
            }
            s.chain.forEach { l -> b.append(l.seat).append(':').append(l.uid ?: -1).append(':').append(if (l.negated) 1 else 0).append(':'); list(l.targets) }
            b.append('|')
            s.seen.keys.sorted().forEach { u -> b.append(u).append(':'); list(s.seen.getValue(u).sorted()) }
            b.append('|'); list(s.resolved)
            s.attacks.forEach { a -> b.append(a.seat).append(':').append(a.attacker).append(':').append(a.target ?: -1).append(';') }
            return b.toString()
        }

        /**
         * The same fields as [canon], hashed as they are read: no text is built, nothing allocated but the sorted uids. What a
         * structural `TableKey` would do (docs/perf/LANGUAGE.md §3).
         */
        fun structural(s: DuelState): Long {
            var h = -0x340d631b7bdddcdbL
            // A word at a time: multiply by the golden ratio's 64 bits, fold the high half down (FNV's byte-wise prime, fed
            // whole words, let two different tables of this trace meet).
            fun mix(x: Int) { h = (h xor x.toLong()) * -0x61c8864680b583ebL; h = h xor (h ushr 32) }
            fun list(xs: List<Int?>) { mix(xs.size); for (x in xs) mix(x ?: -1) }
            mix(s.turn); mix(s.active); mix(s.phase.ordinal)
            for (seat in s.seats) {
                mix(seat.lp)
                for (k in PileKind.entries) list(seat.pile(k))
                list(seat.monsters); list(seat.spells); mix(seat.field ?: -1)
            }
            list(s.emz)
            val uids = s.cards.keys.toIntArray().also { it.sort() }
            mix(uids.size)
            for (uid in uids) {
                val c = s.card(uid)!!
                mix(uid); mix(c.code); mix(c.owner); mix(c.controller); mix(c.pos.ordinal); mix(if (c.token) 1 else 0)
                if (c.counters.isNotEmpty()) c.counters.entries.sortedBy { it.key }.forEach { (k, v) -> mix(k.hashCode()); mix(v) }
                mix(-7)
                list(c.under)
            }
            mix(s.chain.size)
            for (l in s.chain) { mix(l.seat); mix(l.uid ?: -1); mix(if (l.negated) 1 else 0); list(l.targets) }
            val seen = s.seen.keys.toIntArray().also { it.sort() }
            mix(seen.size)
            for (u in seen) { mix(u); val v = s.seen.getValue(u).toIntArray().also { it.sort() }; mix(v.size); for (x in v) mix(x) }
            list(s.resolved)
            mix(s.attacks.size)
            for (a in s.attacks) { mix(a.seat); mix(a.attacker); mix(a.target ?: -1) }
            return h
        }

        /** FNV-1a over the text's UTF-16 units, as `TableKey` hashes its own text. */
        fun hash(text: String): Long {
            var a = -0x340d631b7bdddcdbL
            for (ch in text) a = (a xor ch.code.toLong()) * 0x100000001b3L
            return a
        }
    }
}

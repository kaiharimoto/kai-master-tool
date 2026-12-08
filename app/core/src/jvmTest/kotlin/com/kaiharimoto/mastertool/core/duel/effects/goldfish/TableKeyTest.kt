package com.kaiharimoto.mastertool.core.duel.effects.goldfish

import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxWalker
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.CALLER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.ELDER
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.FROG
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.NET
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.SAGE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.STONE
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishFixtures.WALL
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.MovePrior
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressDeal
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSearch
import com.kaiharimoto.mastertool.core.duel.search.TurnSearch
import kotlin.random.Random
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The structural [TableKey.key] tells apart exactly the tables the text's key ([TableKey.stored]) does (docs/perf/LANGUAGE.md
 * §3): on every table of the engine's seeded walks over the reference table — the 11,959 the language benchmark replays —
 * read both ways (Deck order kept and not), and on every table three searches key. And each search finds the same with
 * either key: its answer, its lines, and the engine moves and tables it spent (memo against old).
 */
class TableKeyTest {
    @AfterTest fun structural() { TableKey.byText = false }

    /** Both keys of [t] read [ordered], into the two maps the partition is proven on. */
    private class Partition {
        val byText = HashMap<TableKey.Key, TableKey.Key>()
        val byStructure = HashMap<TableKey.Key, TableKey.Key>()
        var tables = 0

        fun add(t: FxTable, ordered: Boolean) {
            val k = TableKey(t, ordered)
            val text = k.stored()
            val structure = k.key()
            tables++
            val a = byText.put(text, structure)
            assertTrue(a == null || a == structure, "two tables with one text have two structural keys:\n${k.build()}")
            val b = byStructure.put(structure, text)
            assertTrue(b == null || b == text, "two tables with different texts share a structural key:\n${k.build()}")
        }
    }

    /** The language benchmark's walks (EngineTraceTest): seeded random play over [FxRef.full], every table it reaches. */
    private fun walks(seeds: LongRange, steps: Int, visit: (FxTable) -> Unit): Int {
        var moves = 0
        for (seed in seeds) {
            val r = Random(seed)
            var t: FxTable = FxWalker.start(seed).second
            visit(t)
            val choose = FxWalker.chooser(r, cancelOneIn = 0)
            repeat(steps) {
                val seat = FxEngine.next(t)
                val ms = FxEngine.moves(t, seat)
                if (ms.isEmpty()) return@repeat
                val p = FxEngine.play(t, seat, ms[r.nextInt(ms.size)], choose)
                if (p is FxPlay.Done && p.actions.isNotEmpty()) {
                    moves++
                    t = FxTable(p.state, p.fx, t.book, t.facts, t.seed)
                    visit(t)
                }
            }
        }
        return moves
    }

    @Test
    fun theEnginesWalksArePartitionedAsTheTextPartitionsThem() {
        val p = Partition()
        val moves = walks(1L..400L, 60) { t -> p.add(t, false); p.add(t, true) }
        println("TableKey: ${p.tables} readings of ${moves} engine moves' tables, ${p.byText.size} distinct texts, ${p.byStructure.size} distinct structural keys")
        assertEquals(11_959, moves, "the walks are the benchmark's")
        assertEquals(p.byText.size, p.byStructure.size)
        assertTrue(p.byText.size > 10_000, "the walks reach many different tables: ${p.byText.size}")
    }

    /** [run] once on the text's key and once on the structural one; their answers must be equal. */
    private fun <R> both(run: () -> R): Pair<R, R> {
        TableKey.byText = true
        val text = try { run() } finally { TableKey.byText = false }
        return text to run()
    }

    @Test
    fun aTurnSearchFindsTheSameWithEitherKey() {
        val kit = GoldfishFixtures.kit(GoldfishFixtures.trust(FxRef.book.cards.mapNotNull { FxRef.book.script(it) }))
        for (seed in 1L..4L) {
            val t = FxRef.full(seed).second
            val (a, b) = both { TurnSearch(kit, budget = 4_000).search(t, FxEngine.next(t)) }
            assertEquals(a.moves, b.moves, "seed $seed: engine moves")
            assertEquals(a.positions, b.positions, "seed $seed: tables kept")
            assertEquals(a.complete, b.complete)
            assertEquals(a.value, b.value, "seed $seed: the turn's value")
            assertEquals(a.steps.toString(), b.steps.toString(), "seed $seed: the line")
            assertEquals(a.end?.let { TableKey(it, false).stored() }, b.end?.let { TableKey(it, false).stored() })
            println("TableKey: TurnSearch seed $seed, ${a.moves} moves, ${a.positions} tables, the same")
        }
    }

    private val pondKit = GoldfishFixtures.kit(GoldfishFixtures.trust(GoldfishFixtures.scripts + FxRef.script(FxRef.WARD) + FxRef.script(FxRef.VEIL)))
    private val pond = GoldfishFixtures.deck(CALLER to 3, NET to 3, SAGE to 3, WALL to 3, FROG to 3, ELDER to 3) + List(22) { STONE }
    private val hands = listOf(
        listOf(CALLER), listOf(NET), listOf(CALLER, CALLER), listOf(CALLER, NET), listOf(NET, NET),
        listOf(CALLER, FROG, SAGE), listOf(CALLER, NET, WALL), listOf(NET, SAGE, WALL, ELDER), listOf(CALLER, CALLER, NET, WALL, FROG),
    )

    @Test
    fun theMapperFindsTheSameWithEitherKey() {
        val p = Partition()
        val watch = MovePrior { t, _, ms -> p.add(t, false); ms }
        for (hand in hands) for (ordered in listOf(false, true)) {
            val table = MapDeal(hand).table(pond, emptyList(), pondKit)
            val (a, b) = both { MapSearch(pondKit, ordered = ordered, trace = true).map(table) }
            val c = MapSearch(pondKit, ordered = ordered, prior = watch).map(table)
            for (m in listOf(b, c)) {
                assertEquals(a.moves, m.moves, "$hand: engine moves")
                assertEquals(a.positions, m.positions, "$hand: tables kept")
                assertEquals(a.complete, m.complete)
                assertEquals(a.reachExact, m.reachExact)
                assertEquals(a.priorRefused, m.priorRefused)
                assertEquals(a.ends.map { listOf(it.key, it.cards, it.traits.toString(), it.line.toString(), it.sets, it.at) }, m.ends.map { listOf(it.key, it.cards, it.traits.toString(), it.line.toString(), it.sets, it.at) }, "$hand: the ends")
            }
            assertEquals(a.nodes.map { it.moves.toString() + it.reach.map { r -> r.toList() } }, b.nodes.map { it.moves.toString() + it.reach.map { r -> r.toList() } }, "$hand: the traced decisions")
            println("TableKey: MapSearch $hand ordered $ordered, ${a.moves} moves, ${a.positions} tables, ${a.ends.size} ends, the same")
        }
        println("TableKey: the mapper's tables, ${p.tables}, partitioned alike")
    }

    @Test
    fun aStressSearchFindsTheSameWithEitherKey() {
        val against = listOf(emptyList(), listOf(FxRef.WARD), listOf(FxRef.VEIL), listOf(FxRef.WARD, FxRef.VEIL))
        for (hand in hands.take(6)) for (them in against) {
            val table = StressDeal(MapDeal(hand), them).table(pond, emptyList(), pondKit)
            val (a, b) = both { StressSearch(pondKit).test(table) }
            assertEquals(a.moves, b.moves, "$hand against $them: engine moves")
            assertEquals(a.positions, b.positions, "$hand against $them: tables kept")
            assertEquals(a, b, "$hand against $them")
            println("TableKey: StressSearch $hand against $them, ${a.moves} moves, ${a.positions} tables, guarantee ${a.guarantee}, the same")
        }
    }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.ai.meta.StrategyProfile
import com.kaiharimoto.mastertool.core.ai.meta.Opens
import com.kaiharimoto.mastertool.core.ai.meta.FieldProfile
import com.kaiharimoto.mastertool.core.ai.meta.CardCopies
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHands
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishReduce
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.LineStep
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TableKey
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardFilter
import com.kaiharimoto.mastertool.core.duel.mapper.BoardKey
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.BoardQuery
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.EliteArchive
import com.kaiharimoto.mastertool.core.duel.mapper.EliteAxis
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapEnd
import com.kaiharimoto.mastertool.core.duel.mapper.MapLine
import com.kaiharimoto.mastertool.core.duel.mapper.MapStep
import com.kaiharimoto.mastertool.core.duel.mapper.Pareto
import com.kaiharimoto.mastertool.core.duel.mapper.RunPart
import com.kaiharimoto.mastertool.core.duel.mapper.StarterOdds
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Ablation
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareAsk
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CompareSetup
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Comparison
import com.kaiharimoto.mastertool.core.duel.mapper.compare.CoverageGuard
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckChange
import com.kaiharimoto.mastertool.core.duel.mapper.compare.DeckCoverage
import com.kaiharimoto.mastertool.core.duel.mapper.compare.FieldHold
import com.kaiharimoto.mastertool.core.duel.mapper.compare.HandAnswer
import com.kaiharimoto.mastertool.core.duel.mapper.compare.MapCache
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Paired
import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import com.kaiharimoto.mastertool.core.duel.mapper.compare.RatioSearch
import com.kaiharimoto.mastertool.core.duel.mapper.compare.Variants
import com.kaiharimoto.mastertool.core.duel.search.TurnSolve
import com.kaiharimoto.mastertool.core.duel.search.TurnStep
import com.kaiharimoto.mastertool.core.world.HandCounter
import com.kaiharimoto.mastertool.core.shootout.bench.ShootoutResults
import com.kaiharimoto.mastertool.core.duel.mapper.compare.VersionCompare
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapperLines
import com.kaiharimoto.mastertool.core.duel.mapper.MapperReport
import com.kaiharimoto.mastertool.core.duel.mapper.MapperView
import com.kaiharimoto.mastertool.core.duel.mapper.MapperWords
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoal
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.BoardGoals
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.GoalValue
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzle
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.MapPuzzles
import com.kaiharimoto.mastertool.core.duel.mapper.puzzle.PuzzleSolve
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.search.TurnValue
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressResult
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressRun
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSearch
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSet
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressStep
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSuite
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressWords
import com.kaiharimoto.mastertool.core.duel.mapper.MapPlan
import com.kaiharimoto.mastertool.core.duel.mapper.MapReplay
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import com.kaiharimoto.mastertool.core.duel.mapper.Mapper
import com.kaiharimoto.mastertool.core.duel.mapper.MapperRun
import com.kaiharimoto.mastertool.core.duel.mapper.MapperSetup
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R4.4, Gameplay Mapper (docs/rust/R4.md): a run's hands mapped to their boards with their counts and the library after
 * (`mapper-run`). Every card is FxRef's, made-up passcodes 900000001 to 900000101, and the blank card 999999999. A kit is
 * the bench's, every reference script trusted as written, less the scripts a case withholds: a card withheld is played as
 * inert, so hands carry fodder and blanks. Budgets are a few hundred engine moves, so a debug build maps them in seconds;
 * a map the budget cuts short is as much an answer as one searched to its end.
 *
 * A double held exactly is written as its bits in hex.
 */
internal object ParityMapper {
    fun lanes(): List<ParityLane> = listOf(run(), library(), replays(), stress(), compare(), puzzle(), view()).map { l ->
        ParityLane(l.name, l.kotlin, l.cases.map { c -> ParityCase(c.name, c.input, packed(c.expect), c.note) })
    }

    // ---- packing, as ParityDuelSearch packs --------------------------------------------------------------------

    private const val MOST_NODES = 400
    private const val MOST_PACKED = 64

    private fun nodes(e: JsonElement): Int = when (e) {
        is JsonObject -> 1 + e.values.sumOf { nodes(it) }
        is JsonArray -> 1 + e.sumOf { nodes(it) }
        else -> 1
    }

    private fun packed(expect: JsonElement): JsonElement = if (nodes(expect) <= MOST_NODES) expect else pack(ParityDuel.out(expect))

    private fun pack(e: JsonElement): JsonElement = when {
        (e is JsonObject || e is JsonArray) && nodes(e) <= MOST_PACKED -> JsonPrimitive(buildString { canonical(e, this) })
        e is JsonObject -> JsonObject(e.mapValues { (_, v) -> pack(v) })
        e is JsonArray -> JsonArray(e.map { pack(it) })
        else -> e
    }

    private fun canonical(e: JsonElement, out: StringBuilder) {
        when (e) {
            is JsonObject -> {
                out.append('{')
                e.keys.sorted().forEachIndexed { i, k ->
                    if (i > 0) out.append(',')
                    quoted(k, out)
                    out.append(':')
                    canonical(e.getValue(k), out)
                }
                out.append('}')
            }
            is JsonArray -> {
                out.append('[')
                e.forEachIndexed { i, v ->
                    if (i > 0) out.append(',')
                    canonical(v, out)
                }
                out.append(']')
            }
            is JsonPrimitive -> if (e.isString) quoted(e.content, out) else out.append(e.content)
        }
    }

    private fun quoted(s: String, out: StringBuilder) {
        val hex = "0123456789abcdef"
        out.append('"')
        for (c in s) {
            when {
                c == '"' -> out.append("\\\"")
                c == '\\' -> out.append("\\\\")
                c == '\n' -> out.append("\\n")
                c == '\r' -> out.append("\\r")
                c == '\t' -> out.append("\\t")
                c == '\b' -> out.append("\\b")
                c == '\u000c' -> out.append("\\f")
                c < ' ' -> out.append("\\u00").append(hex[c.code shr 4]).append(hex[c.code and 15])
                else -> out.append(c)
            }
        }
        out.append('"')
    }

    // ---- words -------------------------------------------------------------------------------------------------

    private fun hex(x: Double): String = java.lang.Long.toHexString(x.toBits()).padStart(16, '0')

    private fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun mv(m: FxMove): String = when (m) {
        is FxMove.Activate -> "a${m.uid}:${m.effect}"
        is FxMove.NormalSummon -> (if (m.set) "s" else "n") + m.uid
        is FxMove.Procedure -> "p${m.uid}:${m.proc}"
        is FxMove.Phase -> "f" + m.to.name
        FxMove.Pass -> "x"
        FxMove.Resolve -> "r"
    }

    private fun answers(a: List<List<Int>>): String = a.joinToString(";") { it.joinToString(",") }

    private fun traits(b: BoardTraits): String =
        listOf(b.interruptions, b.negates, b.removal, b.bodies, b.set, b.hand, b.gy, b.banished, b.handInterruptions).joinToString(",") +
            b.through.entries.sortedBy { it.key }.joinToString("") { ";${it.key}=${it.value}" }

    private fun cards(c: BoardCards): String = BoardKey.text(c, BoardTraits())

    private fun lineStep(s: LineStep): String =
        "${s.seat}:${mv(s.move)}:${answers(s.answers)}:${s.card ?: "-"}:${s.effects.joinToString(",")}"

    private fun line(l: MapLine): String = l.text + "@" + l.deck + "#" + l.cost

    private fun keyText(k: TableKey.Key): String = hex(Double.fromBits(k.a)) + ":" + hex(Double.fromBits(k.b))

    // ---- kits and decks ----------------------------------------------------------------------------------------

    private val kits = HashMap<Set<Int>, GoldfishKit>()

    /** The bench's kit less the scripts of [withheld]: those cards are played as inert. */
    private fun kitOf(withheld: Set<Int>): GoldfishKit = kits.getOrPut(withheld) {
        val scripts = FxRef.cards.mapNotNull { c -> runCatching { FxRef.script(c.id.value) }.getOrNull() }.filter { it.card !in withheld }
        val trust = FxTrust(
            scripts.associate { s -> s.card to FxEntry(s.card, compiled = FxRead.Script(s), report = FxReport(s.card, emptyList())) },
            canonical = FxRef.facts::canonical,
        )
        GoldfishKit.of(trust, FxRef.cards)
    }

    private fun bench(id: String): GoldfishDeck = Bench.deck(id)!!.let { GoldfishDeck(it.main, it.extra, id = it.id, fingerprint = "print-${it.id}", name = it.name) }

    private fun deckEl(d: GoldfishDeck): JsonObject = buildJsonObject {
        put("main", ints(d.main))
        put("extra", ints(d.extra))
        d.keyAs?.let { put("keyAs", ints(it)) }
        d.id?.let { put("id", it) }
        put("fingerprint", d.fingerprint)
    }

    // ---- mapper-run --------------------------------------------------------------------------------------------

    private fun dealEl(d: MapDeal): JsonObject = buildJsonObject {
        put("hand", ints(d.hand))
        put("first", d.first)
        put("seed", d.seed)
        put("fodder", ints(d.fodder))
    }

    /** A map of [deal] on [deck] read whole: the deal's order, its fodder, every end with its line, and the trace. */
    private fun mapCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, deal: MapDeal, budget: Int, depth: Int, trace: Boolean): ParityCase {
        val kit = kitOf(withheld)
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val plan = MapPlan(main, extra, kit, budget, depth)
        val t = deal.table(main, extra, kit)
        val fodder = deal.fodderUids(t)
        val m = MapSearch(kit, budget, depth, ordered = plan.ordered, zonesMatter = plan.zones, trace = trace).map(t, fodder)
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "map")
                put("deck", deckEl(deck))
                put("withheld", ints(withheld.sorted()))
                put("deal", dealEl(deal))
                put("budget", budget)
                put("depth", depth)
                put("trace", trace)
            },
            buildJsonObject {
                put("order", ints(deal.order(main)))
                put("fodder", ints(fodder))
                put("ordered", plan.ordered)
                put("zones", plan.zones)
                put("ends", buildJsonArray {
                    m.ends.forEach { e ->
                        add(buildJsonObject {
                            put("key", e.key)
                            put("cards", cards(e.cards))
                            put("traits", traits(e.traits))
                            put("line", strs(e.line.map(::lineStep)))
                            put("sets", ints(e.sets))
                            put("at", e.at)
                            put("kept", line(MapLine.of(deal, e)))
                        })
                    }
                })
                put("complete", m.complete)
                put("moves", m.moves)
                put("positions", m.positions)
                put("refused", m.priorRefused)
                put("exact", m.reachExact)
                put("front", strs(m.front()))
                put("found", strs(m.found.map { (k, v) -> "$k=$v" }))
                put("nodes", buildJsonArray {
                    m.nodes.forEach { n ->
                        add(buildJsonObject {
                            put("table", keyText(TableKey(n.table, plan.ordered).key()))
                            put("seat", n.seat)
                            put("step", n.step)
                            put("moves", strs(n.moves.map(::mv)))
                            put("reach", strs(n.reach.map { it.joinToString(",") }))
                        })
                    }
                })
            },
        )
    }

    private fun libraryEl(l: BoardLibrary): JsonObject = buildJsonObject {
        put("deckId", l.deckId)
        put("deck", l.deck)
        put("library", l.library)
        put("first", l.first)
        put("runs", l.runs)
        put("keys", l.keys)
        put("boards", buildJsonArray {
            l.boards.forEach { b ->
                add(buildJsonObject {
                    put("key", b.key)
                    put("cards", cards(b.cards))
                    put("traits", traits(b.traits))
                    put("lines", strs(b.lines.map(::line)))
                    put("starters", strs(b.starters.map { it.joinToString(",") }))
                    put("found", b.found)
                    put("run", b.run)
                    put("stale", b.stale)
                })
            }
        })
    }

    private fun runEl(r: MapperRun, ask: List<Int>): JsonObject = buildJsonObject {
        put("deckId", r.deckId)
        put("deck", r.deck)
        put("library", r.library)
        put("first", r.first)
        put("hands", r.hands)
        put("seed", r.seed)
        put("budget", r.budget)
        put("deal", r.deal)
        put("stopped", r.stopped)
        put("moves", r.moves)
        put("at", r.at)
        put("traits", strs(r.traits.map(::traits)))
        put("added", strs(r.added))
        put("parts", strs(r.parts.map { p -> "${p.cards.joinToString(",")}+${p.fodder.joinToString(",")}x${p.hands}>${p.ends.joinToString(",")}:${p.complete}:${p.moves}" }))
        put("dealt", ints(r.dealt))
        put("incomplete", r.incomplete)
        put("shares", strs(ask.map { n ->
            val s = r.share { it.interruptions >= n }
            val (lo, hi) = s.range
            "$n:${r.reaching { it.interruptions >= n }}/${s.of}=${hex(s.share)}:${hex(lo)}:${hex(hi)}"
        }))
        put("atLeast", strs(r.traits.map { t -> r.atLeast(t).let { "${it.hits}/${it.of}" } }))
        put("stale", buildJsonArray { add(r.stale(r.deck, r.library)); add(r.stale(r.deck + "x", r.library)) })
    }

    /** A setup to run, as the case's input names it. */
    private class Setup(val deck: GoldfishDeck, val withheld: Set<Int>, val first: Boolean, val hands: Int, val seed: Long, val budget: Int, val depth: Int, val deal: Int = GoldfishHands.DEAL, val start: Int = 0, val stop: Int? = null) {
        fun el(): JsonObject = buildJsonObject {
            put("deck", deckEl(deck))
            put("withheld", ints(withheld.sorted()))
            put("first", first)
            put("hands", hands)
            put("seed", seed)
            put("budget", budget)
            put("depth", depth)
            put("deal", deal)
            put("start", start)
            stop?.let { put("stop", it) }
        }
    }

    /** One or more runs folded into one library in turn: each run's plan, its counts and the library after it. */
    private fun runCase(name: String, setups: List<Setup>, now: Long = 77L): ParityCase {
        var lib = BoardLibrary()
        val out = buildJsonArray {
            for (s in setups) {
                val kit = kitOf(s.withheld)
                val setup = MapperSetup(s.deck, s.first, s.hands, s.seed, s.budget, s.depth, s.deal, s.start)
                val plan = Mapper.Plan(setup, kit)
                val reduce = GoldfishReduce(kit, GoldfishDeck(plan.main, plan.extra), EndBoard("mapper", "mapper", ""))
                val (run, after) = if (s.stop == null) Mapper.runHere(setup, kit, lib, now) else {
                    var n = 0
                    runBlocking { Mapper.run(setup, kit, lib, workers = 1, stop = { n++ >= s.stop }, now = now) }
                }
                lib = after
                add(buildJsonObject {
                    put("ordered", plan.maps.ordered)
                    put("zones", plan.maps.zones)
                    put("dealt", ints(plan.dealt.toList()))
                    put("deals", buildJsonArray { plan.deals.forEach { add(dealEl(it)) } })
                    put("counts", ints(plan.counts.toList()))
                    put("blanks", ints(plan.main.distinct().sorted().filter { reduce.blank(it) }))
                    put("scripts", Mapper.scripts(s.deck, kit))
                    put("run", runEl(run, listOf(1, 2)))
                    put("library", libraryEl(after))
                })
            }
        }
        return ParityCase(name, buildJsonObject { put("op", "run"); put("setups", buildJsonArray { setups.forEach { add(it.el()) } }); put("now", now) }, buildJsonObject { put("runs", out) })
    }

    /** Every card of the reference scripts but [keep]: what a kit withholds to leave [keep] written. */
    private fun allBut(vararg keep: Int): Set<Int> = FxRef.cards.map { it.id.value }.filter { it !in keep }.toSet()

    /** The Mapper's constants, each as Kotlin declares it. */
    private fun constantsCase(): ParityCase = ParityCase(
        "the Mapper's constants",
        buildJsonObject { put("op", "constants") },
        buildJsonObject {
            put("ints", ints(listOf(
                GoldfishHands.DEAL, GoldfishKit.BLANK, BoardLibrary.LINES, BoardKey.VERSION, MapSearch.DEFAULT_BUDGET, Mapper.DESK_HANDS, Mapper.PHONE_HANDS, Mapper.MOST_HANDS,
                StarterTable.ORDER_SEEDS, FieldHold.DECK, FieldHold.OPENING, RatioSearch.MOST, RatioSearch.HANDS, RatioSearch.CAP, CompareSetup.STRESS_BUDGET,
                StressRun.BOARD_BUDGET, StressRun.MOST_BOARDS, StressSearch.DEFAULT_BUDGET, StressSearch.DEFAULT_DEPTH, StressSearch.THEM, StressSearch.YOU, HandCounter.MAX_SETS,
            )))
            put("doubles", strs(listOf(FieldHold.COPIES, ShootoutResults.CALL_ALPHA).map(::hex)))
            put("texts", strs(listOf(
                BoardPreset.PERSON, BoardPreset.AI, BoardTraits.THROUGH, StressDeal.THEM, StressSearch.DEFAULT_TRAIT, StressSet.PERSON,
            )))
            put("heads", strs(BoardTraits.HEADS))
            put("better", strs(BoardTraits.MORE_IS_BETTER))
            put("parts", strs(EliteArchive.PARTS.map { "${it.first}/${it.second}" }))
        },
    )

    private fun run(): ParityLane = ParityLane(
        "mapper-run",
        "core/duel/mapper/Mapper.kt, MapSearch.kt, MapDeal.kt, MapLine.kt, MapWork.kt, MapperDeck.kt, BoardRead.kt, BoardLibrary.kt (add, admits, rebased); core/duel/effects/goldfish/GoldfishTable.kt (GoldfishHands), GoldfishDeck.kt (GoldfishReduce)",
        buildList {
            val r = FxRef
            val scouts = bench("scouts")
            val giants = bench("giants")
            val rites = bench("rites")
            val small = allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE)
            // One map at a time, read whole.
            add(mapCase("scouts, a starter alone", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON, r.KNIGHT)), 400, 60, trace = true))
            add(mapCase("scouts, the call and a lamp", scouts, small, MapDeal(listOf(r.CALL, r.LAMP), true, 5L, listOf(r.WARD)), 400, 60, trace = true))
            add(mapCase("scouts, every card written, cut by the budget", scouts, emptySet(), MapDeal(listOf(r.SCOUT, r.CALL, r.FLASH), true, 1L), 150, 60, trace = true))
            add(mapCase("giants, cut by the depth", giants, emptySet(), MapDeal(listOf(r.KNIGHT, r.PAWN), true, 2L), 300, 3, trace = true))
            for (depth in listOf(1, 2, 3)) {
                add(mapCase("scouts, a starter alone, at most $depth moves a line", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON, r.KNIGHT)), 400, depth, trace = true))
            }
            add(mapCase("rites, going second", rites, allBut(r.ORACLE, r.RITE, r.SCOUT, r.MILL), MapDeal(listOf(r.RITE, r.ORACLE, r.MILL), false, 9L, listOf(r.PAWN)), 300, 60, trace = false))
            // Runs, each folded into the library the one before it left.
            add(runCase("scouts, a small kit", listOf(Setup(scouts, small, true, 6, 1L, 300, 60))))
            add(runCase("scouts, a small kit, then again from another seed", listOf(Setup(scouts, small, true, 4, 1L, 300, 60), Setup(scouts, small, true, 4, 8L, 300, 60, start = 2))))
            add(runCase("giants, every card written", listOf(Setup(giants, emptySet(), true, 2, 4L, 120, 60))))
            add(runCase("rites, the order read", listOf(Setup(rites, allBut(r.ORACLE, r.RITE, r.MILL, r.SCOUT), false, 3, 2L, 200, 60))))
            add(runCase("scouts, a knight alone written: hands share their maps", listOf(Setup(scouts, allBut(r.KNIGHT), true, 10, 5L, 100, 60))))
            add(runCase("giants, a draw in play: every hand its own map", listOf(Setup(giants, allBut(r.CROSSROADS, r.KNIGHT, r.COLOSSUS), true, 12, 3L, 60, 60))))
            add(runCase("scouts, dealt the old way", listOf(Setup(scouts, small, true, 4, 6L, 200, 60, deal = 1))))
            add(runCase("scouts, stopped part way", listOf(Setup(scouts, small, true, 6, 1L, 300, 60, stop = 500))))
            add(constantsCase())
            addAll(ParityStir.made("mapper-run", 8) { i, s ->
                val deck = strewnDeck(s, "strewn-$i")
                val deal = strewnDeal(s, deck)
                listOf(mapCase("strewn $i", deck, someWithheld(s), deal, 60 + s.below(140), if (s.below(4) == 0) 2 + s.below(4) else 60, trace = s.below(3) == 0))
            })
        },
    )

    /** A deck of the bench's cards made by a stir, a few of them many times over. */
    private fun strewnDeck(r: SplitMix, id: String): GoldfishDeck {
        val extra = FxRef.cards.filter { c -> listOf("Link", "Fusion", "Synchro", "XYZ").any { it in c.type } }.map { it.id.value }
        val main = FxRef.cards.map { it.id.value } - extra.toSet()
        val few = List(6 + r.below(12)) { main[r.below(main.size)] }
        return GoldfishDeck(List(20 + r.below(25)) { few[r.below(few.size)] }, List(r.below(12)) { extra[r.below(extra.size)] }, id = id, fingerprint = "print-$id", name = id)
    }

    private fun strewnDeal(r: SplitMix, deck: GoldfishDeck): MapDeal {
        val held = deck.main.distinct()
        val hand = List(1 + r.below(3)) { held[r.below(held.size)] }.distinct()
        return MapDeal(hand, r.below(3) > 0, r.below(1_000).toLong(), held.filter { it !in hand }.take(r.below(3)))
    }

    /** Some of the bench's scripts taken away, or none. */
    private fun someWithheld(r: SplitMix): Set<Int> = if (r.below(3) == 0) emptySet() else FxRef.cards.map { it.id.value }.filter { r.below(3) == 0 }.toSet()

    // ---- mapper-library ----------------------------------------------------------------------------------------

    private val CODES = listOf(FxRef.SCOUT, FxRef.LAMP, FxRef.KNIGHT, FxRef.PAWN, FxRef.BRIDGE, FxRef.REGENT, FxRef.CALL, FxRef.FLASH, FxRef.SNARE, FxRef.WARD)

    private fun pick(r: SplitMix, most: Int): List<Int> = List(r.below(most + 1)) { CODES[r.below(CODES.size)] }.sorted()

    /** Made-up cards: a few of [CODES] in each place, an attached material now and then, a token now and then. */
    private fun madeCards(r: SplitMix, plainField: Boolean = false): BoardCards = BoardCards(
        monsters = pick(r, 3),
        setMonsters = pick(r, 1),
        spells = pick(r, 1),
        set = pick(r, 2),
        hand = if (plainField) emptyList() else pick(r, 3),
        gy = if (plainField) emptyList() else pick(r, 2),
        banished = if (plainField) emptyList() else pick(r, 1),
        under = if (r.below(3) == 0) listOf("${FxRef.REGENT}:${FxRef.PAWN}+${FxRef.SCOUT}") else emptyList(),
        lp = 8000 - 500 * r.below(3),
        tokens = if (r.below(4) == 0) listOf("Example Token") else emptyList(),
    )

    private fun madeTraits(r: SplitMix, through: Map<String, Int> = emptyMap()): BoardTraits {
        val i = r.below(4)
        val n = r.below(i + 1)
        return BoardTraits(i, n, i - n, r.below(4), r.below(3), r.below(4), r.below(3), r.below(2), through, r.below(2))
    }

    private fun madeLine(r: SplitMix, deck: String): MapLine {
        val hand = pick(r, 2).ifEmpty { listOf(FxRef.SCOUT) }
        val kinds = listOf("a", "n", "s", "p", "f", "x", "r")
        val steps = List(r.below(5)) {
            val k = kinds[r.below(kinds.size)]
            MapStep(0, k, 100 + r.below(20), when (k) { "a" -> "e${1 + r.below(2)}"; "p" -> "${r.below(2)}"; "f" -> "END"; else -> "" }, List(r.below(2)) { listOf(r.below(3)) }, if (k in setOf("a", "n", "s", "p")) CODES[r.below(CODES.size)] else null)
        }
        return MapLine(MapDeal(hand, true, 1L + r.below(3), pick(r, 1)), steps, if (r.below(3) == 0) listOf(130) else emptyList(), deck)
    }

    private fun madeEntry(r: SplitMix, deck: String, key: String? = null, stale: Boolean = false, through: Map<String, Int> = emptyMap()): BoardEntry {
        val cards = madeCards(r)
        val traits = madeTraits(r, through)
        val lines = List(1 + r.below(3)) { madeLine(r, if (r.below(4) == 0) "other" else deck) }
        return BoardEntry(key ?: BoardKey.of(cards, traits), cards, traits, lines, lines.map { it.starter }.distinct(), r.below(50).toLong(), 1 + r.below(3), stale)
    }

    private fun cardsEl(c: BoardCards): JsonArray = buildJsonArray {
        add(ints(c.monsters)); add(ints(c.setMonsters)); add(ints(c.spells)); add(ints(c.set)); add(ints(c.hand)); add(ints(c.gy)); add(ints(c.banished))
        add(strs(c.under)); add(c.lp); add(strs(c.tokens))
    }

    private fun traitsEl(t: BoardTraits): JsonObject = buildJsonObject {
        put("n", ints(listOf(t.interruptions, t.negates, t.removal, t.bodies, t.set, t.hand, t.gy, t.banished, t.handInterruptions)))
        put("through", buildJsonObject { t.through.forEach { (k, v) -> put(k, v) } })
    }

    private fun lineEl(l: MapLine): JsonObject = buildJsonObject {
        put("deal", dealEl(l.deal))
        put("steps", buildJsonArray {
            l.steps.forEach { s -> add(buildJsonArray { add(s.seat); add(s.kind); add(s.uid); add(s.what); add(buildJsonArray { s.answers.forEach { add(ints(it)) } }); add(s.card?.let { JsonPrimitive(it) } ?: JsonNull) }) }
        })
        put("sets", ints(l.sets))
        put("deck", l.deck)
    }

    private fun entryEl(e: BoardEntry): JsonObject = buildJsonObject {
        put("key", e.key)
        put("cards", cardsEl(e.cards))
        put("traits", traitsEl(e.traits))
        put("lines", buildJsonArray { e.lines.forEach { add(lineEl(it)) } })
        put("starters", buildJsonArray { e.starters.forEach { add(ints(it)) } })
        put("found", e.found)
        put("run", e.run)
        put("stale", e.stale)
    }

    private fun libIn(l: BoardLibrary): JsonObject = buildJsonObject {
        put("deckId", l.deckId); put("deck", l.deck); put("library", l.library); put("first", l.first); put("runs", l.runs); put("keys", l.keys)
        put("boards", buildJsonArray { l.boards.forEach { add(entryEl(it)) } })
    }

    private fun endEl(e: MapEnd): JsonObject = buildJsonObject {
        put("key", e.key); put("cards", cardsEl(e.cards)); put("traits", traitsEl(e.traits)); put("line", lineEl(e.line)); put("at", e.at)
    }

    /** A made-up library of [n] boards on deck "deck-a", some stale, some tested through "x". */
    private fun madeLibrary(r: SplitMix, n: Int, keys: Int = BoardKey.VERSION): BoardLibrary {
        val boards = List(n) { i -> madeEntry(r, "deck-a", stale = r.below(5) == 0, through = if (r.below(3) == 0) mapOf("x" to r.below(3)) else emptyMap()) }
        return BoardLibrary(deckId = "d", deck = "deck-a", library = "lib-a", first = true, boards = boards.distinctBy { it.key }.sortedBy { it.key }, runs = 2, keys = keys)
    }

    private fun madeEnds(r: SplitMix, lib: BoardLibrary, n: Int): List<MapEnd> {
        val out = ArrayList<MapEnd>()
        repeat(n) {
            when (r.below(4)) {
                // A board the library holds already.
                0 -> lib.boards.getOrNull(r.below(lib.boards.size.coerceAtLeast(1)))?.let { b -> out += MapEnd(b.key, b.cards, b.traits.copy(through = mapOf("y" to 1)), madeLine(r, ""), r.below(40)) }
                // A board on the field of one the map already found, measured otherwise.
                1 -> out.lastOrNull()?.let { o ->
                    val c = o.cards.copy(hand = pick(r, 3), lp = 8000 - 500 * r.below(3))
                    val t = madeTraits(r)
                    out += MapEnd(BoardKey.of(c, t), c, t, madeLine(r, ""), r.below(40))
                }
                else -> {
                    val c = madeCards(r)
                    val t = madeTraits(r)
                    out += MapEnd(BoardKey.of(c, t), c, t, madeLine(r, ""), r.below(40))
                }
            }
        }
        return out
    }

    private fun libraryOut(l: BoardLibrary): JsonObject = libraryEl(l)

    private fun foldCase(name: String, seed: Long): ParityCase {
        val r = SplitMix(seed)
        val lib = madeLibrary(r, 3 + r.below(6))
        val ends = madeEnds(r, lib, 3 + r.below(8))
        val deal = MapDeal(listOf(FxRef.SCOUT, FxRef.CALL), true, 2L, listOf(FxRef.WARD))
        val other = madeLibrary(r, 2 + r.below(5), keys = if (r.below(2) == 0) 0 else BoardKey.VERSION).let { o ->
            when (r.below(3)) {
                0 -> o
                1 -> o.copy(deck = "deck-b")
                else -> o.copy(boards = o.boards + lib.boards.take(2).map { it.copy(stale = !it.stale, found = it.found - 3, starters = it.starters + listOf(listOf(FxRef.LAMP)), traits = it.traits.copy(through = mapOf("x" to 9, "w" to 1))) })
            }
        }
        val rekey = lib.copy(keys = 0, boards = lib.boards.mapIndexed { i, b -> b.copy(key = "old-$i") } + lib.boards.take(1).map { it.copy(key = "old-x", stale = false, found = 1L) })
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "fold")
                put("library", libIn(lib))
                put("ends", buildJsonArray { ends.forEach { add(endEl(it)) } })
                put("deal", dealEl(deal))
                put("other", libIn(other))
                put("rekey", libIn(rekey))
            },
            buildJsonObject {
                put("admits", strs(lib.admits(ends).map { it.key }))
                put("admitsAlone", strs(lib.admits(ends, againstLibrary = false).map { it.key }))
                put("added", libraryOut(lib.add(deal, lib.admits(ends), 5, 9L)))
                put("addedAll", libraryOut(lib.add(deal, ends, 3, 4L)))
                put("refused", runCatching { lib.add(deal.copy(first = false), ends, 3, 4L) }.isFailure)
                put("adopted", libraryOut(lib.adopted(setOf("deck-a", "x"), "deck-c")))
                put("adoptedNot", libraryOut(lib.adopted(setOf("deck-z"), "deck-c")))
                put("rebased", libraryOut(lib.rebased("deck-a", "lib-b")))
                put("same", libraryOut(lib.rebased("deck-a", "lib-a")))
                put("through", libraryOut(lib.through(lib.boards.first().key, "z", 2)))
                put("merged", libraryOut(lib.merged(other)))
                put("mergedSide", libraryOut(lib.merged(other.copy(first = false))))
                put("rekeyed", libraryOut(rekey.rekeyed()))
                put("live", strs(lib.live.map { it.key }))
                put("byKey", strs(lib.boards.map { lib.byKey.getValue(it.key).key }))
                put("judged", strs(lib.boards.map { b -> BoardLibrary.judged(b.cards, b.traits).joinToString(",") { hex(it) } }))
                put("field", strs(lib.boards.map { cards(BoardLibrary.field(it.cards)) }))
            },
        )
    }

    private fun presetEl(p: BoardPreset): JsonObject = buildJsonObject {
        put("filters", buildJsonArray { p.filters.forEach { f -> add(buildJsonObject { put("head", f.head); f.min?.let { put("min", hex(it)) }; f.max?.let { put("max", hex(it)) } }) } })
        put("weights", buildJsonArray { p.weights.forEach { (h, w) -> add(buildJsonArray { add(h); add(hex(w)) }) } })
        put("uses", ints(p.uses)); put("avoids", ints(p.avoids)); put("stale", p.stale); put("name", p.name); put("id", p.id)
    }

    private val presets: List<BoardPreset> = listOf(
        BoardPreset.DEFAULT,
        BoardPreset(weights = emptyMap()),
        BoardPreset(weights = linkedMapOf("negates" to 2.0, "interruptions" to 1.0, "hand" to -0.5)),
        BoardPreset(weights = linkedMapOf("hand" to 0.3, "bodies" to 0.7, "through:x" to 1.0, "gy" to 0.0)),
        BoardPreset(weights = linkedMapOf("interruptions" to Double.NaN, "set" to Double.POSITIVE_INFINITY, "banished" to -1.0)),
        BoardPreset(filters = listOf(BoardFilter("interruptions", min = 1.0)), weights = linkedMapOf("bodies" to 1.0)),
        BoardPreset(filters = listOf(BoardFilter("hand", max = 1.0), BoardFilter("through:x", min = 0.0)), stale = true),
        BoardPreset(uses = listOf(FxRef.SCOUT), avoids = listOf(FxRef.SNARE), weights = linkedMapOf("removal" to 1.0)),
        BoardPreset(filters = listOf(BoardFilter("nothing", min = 0.0)), weights = linkedMapOf("interruptions" to 1.0)),
    )

    private fun queryCase(name: String, seed: Long): ParityCase {
        val r = SplitMix(seed)
        val lib = madeLibrary(r, 4 + r.below(8))
        return ParityCase(
            name,
            buildJsonObject { put("op", "query"); put("library", libIn(lib)); put("presets", buildJsonArray { presets.forEach { add(presetEl(it)) } }) },
            buildJsonObject {
                put("ranked", buildJsonArray {
                    presets.forEach { p ->
                        add(strs(BoardQuery.rank(lib.boards, p).map { x ->
                            "${x.entry.key}:${hex(x.score)}:${x.front}:${x.parts.entries.joinToString(",") { "${it.key}=${hex(it.value)}" }}:${x.unmeasured.joinToString(",")}"
                        }))
                    }
                })
                put("passes", buildJsonArray { presets.forEach { p -> add(strs(lib.boards.filter { BoardQuery.passes(it, p) }.map { it.key })) } })
                put("pareto", buildJsonArray { presets.forEach { p -> add(strs(BoardQuery.pareto(lib.boards, p.weights).toList())) } })
                put("plainly", strs(BoardQuery.plainlyBetter(lib.boards)))
                put("front", ints(Pareto.front(lib.boards.map { BoardLibrary.judged(it.cards, it.traits) }).toList()))
                put("filters", strs(presets.flatMap { it.filters }.map { f -> lib.boards.joinToString("") { if (f.passes(it.traits)) "1" else "0" } }))
                put("heads", strs(lib.boards.map { it.traits.heads().joinToString(",") + "=" + it.traits.heads().joinToString(",") { h -> it.traits[h]?.let(::hex) ?: "-" } }))
            },
        )
    }

    private fun axesEl(axes: List<EliteAxis>): JsonArray = buildJsonArray { axes.forEach { a -> add(buildJsonArray { add(a.head); add(a.cap) }) } }

    private fun eliteCase(name: String, seed: Long, axes: List<EliteAxis>): ParityCase {
        val r = SplitMix(seed)
        val lib = madeLibrary(r, 6 + r.below(10))
        val a = EliteArchive.of(lib, axes)
        val offers = List(4) { madeEntry(r, "deck-a", stale = it == 3, through = if (it == 2) mapOf("x" to 1) else emptyMap()) } + lib.live.take(1)
        val after = EliteArchive.of(lib, axes)
        val took = offers.map { after.offer(it) }
        return ParityCase(
            name,
            buildJsonObject { put("op", "elite"); put("library", libIn(lib)); put("axes", if (axes === EliteArchive.DEFAULT_AXES) JsonPrimitive("default") else axesEl(axes)); put("offers", buildJsonArray { offers.forEach { add(entryEl(it)) } }) },
            buildJsonObject {
                put("filled", strs(a.filled.entries.sortedWith { x, y -> compareCells(x.key.bins, y.key.bins) }.map { (c, e) -> c.bins.joinToString(",") + "=" + e.key }))
                put("size", a.size)
                put("coverage", hex(a.coverage))
                put("frontier", strs(a.frontier().map { (c, s) -> c.bins.joinToString(",") + "=" + s.joinToString(";") { it.joinToString(",") } }))
                put("cells", strs(lib.boards.map { b -> a.cellOf(b)?.bins?.joinToString(",") ?: "-" }))
                put("took", buildJsonArray { took.forEach { add(it) } })
                put("filledAfter", strs(after.filled.entries.sortedWith { x, y -> compareCells(x.key.bins, y.key.bins) }.map { (c, e) -> c.bins.joinToString(",") + "=" + e.key }))
                put("possible", strs(listOf(listOf(0, 0, 0, 0), listOf(1, 2, 0, 0), listOf(5, 3, 1, 1), listOf(2, 3, 1, 1)).filter { it.size == axes.size }.map { "${it.joinToString(",")}=${a.possible(EliteArchive.Cell(it))}" }))
            },
        )
    }

    private fun compareCells(a: List<Int>, b: List<Int>): Int {
        for (i in a.indices) if (a[i] != b[i]) return a[i].compareTo(b[i])
        return 0
    }

    private fun rowEl(row: StarterTable.Row): String =
        "${row.cards.joinToString(",")}>${row.ends.joinToString(",")}:${row.complete}:${row.moves}:${hex(row.odds)}:${row.together.joinToString(",")}:${row.fodder.joinToString(",")}:${row.seeds}"

    private fun starterCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, first: Boolean, budget: Int, pairs: Boolean, withFodder: Boolean, seeds: Int, stop: Int? = null): ParityCase {
        val kit = kitOf(withheld)
        var n = 0
        val t = StarterTable.run(deck.main, deck.extra, kit, BoardLibrary(), first = first, seed = 3L, budget = budget, pairs = pairs, withFodder = withFodder, seeds = seeds, at = 11L, cancelled = { stop != null && n++ >= stop })
        val main = deck.main.map(kit::canonical)
        val engine = StarterTable.engine(main, kit)
        val oddsOf = StarterOdds.of(t.rows, t.library, main) { it.interruptions >= 1 }
        val anyBoard = StarterOdds.of(t.rows, t.library, main) { it.bodies + it.set + it.interruptions > 0 }
        val starters = StarterOdds.passing(t.rows, t.library) { it.bodies >= 1 }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "starters"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("first", first); put("budget", budget)
                put("pairs", pairs); put("withFodder", withFodder); put("seeds", seeds); stop?.let { put("stop", it) }
            },
            buildJsonObject {
                put("engine", ints(engine))
                put("answerOnly", ints(main.distinct().sorted().filter { StarterTable.answerOnly(it, kit) }))
                put("starters", strs(StarterTable.starters(main, kit, pairs).map { it.joinToString(",") }))
                put("fodder", strs(StarterTable.starters(main, kit, pairs).map { StarterTable.fodder(it, main, kit, first).joinToString(",") }))
                put("rows", strs(t.rows.map(::rowEl)))
                put("library", libraryEl(t.library))
                put("odds", strs(listOfNotNull(oddsOf, anyBoard).map { o -> "${hex(o.first)}:${hex(o.second)}:${o.starters.joinToString(";") { it.joinToString(",") }}" }))
                put("passing", strs(starters.map { it.joinToString(",") }))
                put("sweep", strs(engine.take(2).flatMap { c -> StarterOdds.sweep(starters, main, c, 3).map { (k, f, s) -> "$c:$k:${hex(f)}:${hex(s)}" } }))
                put("audit", strs(StarterOdds.audit(t.rows, t.library, { it.interruptions >= 1 }, { c -> when { c == FxRef.SCOUT -> "Starters"; c % 3 == 0 -> "Extenders"; c % 3 == 1 -> "Starter pieces"; else -> null } }, { "card $it" })))
            },
        )
    }

    private fun oddsCase(name: String, starters: List<List<Int>>, main: List<Int>): ParityCase = ParityCase(
        name,
        buildJsonObject { put("op", "odds"); put("starters", buildJsonArray { starters.forEach { add(ints(it)) } }); put("main", ints(main)) },
        buildJsonObject {
            put("hands", strs((0..7).map { h -> StarterOdds.probability(starters, main, h)?.let(::hex) ?: "-" }))
            put("sweep", strs(starters.flatten().distinct().take(2).flatMap { c -> StarterOdds.sweep(starters, main, c, 4).map { (k, f, s) -> "$c:$k:${hex(f)}:${hex(s)}" } }))
        },
    )

    private fun library(): ParityLane = ParityLane(
        "mapper-library",
        "core/duel/mapper/BoardLibrary.kt, BoardQuery.kt (with Pareto), EliteArchive.kt, StarterTable.kt, StarterOdds.kt; core/world/HandMath.kt (HandCounter)",
        buildList {
            for (i in 0 until 16) add(foldCase("library folds $i", 500L + i))
            for (i in 0 until 8) add(queryCase("library ranked $i", 700L + i))
            for (i in 0 until 4) add(eliteCase("elites $i", 900L + i, EliteArchive.DEFAULT_AXES))
            add(eliteCase("elites by hand traps and a stress key", 950L, listOf(EliteAxis("interruptions", 2), EliteAxis("handInterruptions", 1), EliteAxis("through:x", 2))))
            add(eliteCase("elites by negates alone", 951L, listOf(EliteAxis("negates", 2), EliteAxis("removal", 1))))
            add(eliteCase("elites, a whole with fewer bins than its parts", 952L, listOf(EliteAxis("interruptions", 1), EliteAxis("negates", 2), EliteAxis("removal", 2))))
            val r = FxRef
            val scouts = bench("scouts")
            val giants = bench("giants")
            val rites = bench("rites")
            add(starterCase("scouts, a small kit", scouts, allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE, r.WARD), true, 120, pairs = true, withFodder = true, seeds = 3))
            add(starterCase("scouts, a small kit going second, no fodder", scouts, allBut(r.SCOUT, r.CALL, r.LAMP), false, 120, pairs = true, withFodder = false, seeds = 3))
            add(starterCase("giants, singles", giants, allBut(r.KNIGHT, r.COLOSSUS, r.MANDATE, r.EMBER, r.WARD, r.DENIAL, r.SNARE), true, 60, pairs = false, withFodder = true, seeds = 3))
            add(starterCase("rites, the order read", rites, allBut(r.ORACLE, r.RITE, r.MILL, r.SCOUT), true, 60, pairs = true, withFodder = true, seeds = 2))
            add(starterCase("giants, the order read", giants, allBut(r.CROSSROADS, r.KNIGHT), true, 40, pairs = true, withFodder = true, seeds = 2))
            add(starterCase("scouts, stopped", scouts, allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE), true, 120, pairs = true, withFodder = true, seeds = 3, stop = 300))
            add(oddsCase("odds, singles and pairs", listOf(listOf(r.SCOUT), listOf(r.CALL, r.LAMP), listOf(r.SCOUT, r.CALL), listOf(r.LAMP, r.LAMP)), scouts.main))
            add(oddsCase("odds, pairs only", listOf(listOf(r.CALL, r.LAMP), listOf(r.KNIGHT, r.PAWN), listOf(r.WARD, r.WARD)), scouts.main))
            add(oddsCase("odds, none", emptyList(), scouts.main))
            add(oddsCase("odds, three of a card", listOf(listOf(r.PAWN, r.PAWN, r.PAWN), listOf(r.FLASH)), giants.main))
            add(oddsCase("odds, a small deck", listOf(listOf(r.SCOUT), listOf(r.LAMP, r.KNIGHT)), listOf(r.SCOUT, r.LAMP, r.LAMP, r.KNIGHT, r.PAWN, r.PAWN, r.PAWN)))
        },
    )

    // ---- mapper-replay -----------------------------------------------------------------------------------------

    private fun replayEl(r: MapReplay.Replay): JsonObject = buildJsonObject {
        put("problem", r.problem?.let { JsonPrimitive(it) } ?: JsonNull)
        put("key", r.key?.let { JsonPrimitive(it) } ?: JsonNull)
        put("log", r.game?.let { JsonPrimitive(Sha256.hex(recordOf(it))) } ?: JsonNull)
        put("table", r.table?.let { JsonPrimitive(keyText(TableKey(it, true).key())) } ?: JsonNull)
        put("set", r.table?.let { ints(it.fx.setCards.sorted()) } ?: JsonNull)
    }

    /** [line] as it was kept, and the ways it stops being one that plays. */
    private fun bent(r: SplitMix, line: MapLine): List<MapLine> {
        val i = r.below(line.steps.size + 1)
        fun put(s: MapStep) = line.copy(steps = line.steps.take(i) + s + line.steps.drop(i))
        fun swap(f: (MapStep) -> MapStep) = if (line.steps.isEmpty()) line else r.below(line.steps.size).let { k -> line.copy(steps = line.steps.mapIndexed { n, s -> if (n == k) f(s) else s }) }
        return listOf(
            line,
            put(MapStep(kind = "f", what = "SOME_FUTURE_PHASE")),
            put(MapStep(kind = "z", uid = 104, what = "e1")),
            put(MapStep(kind = "p", uid = 104, what = "one")),
            put(MapStep(kind = "a", uid = 104, what = "e9")),
            put(MapStep(kind = "n", uid = 104)),
            put(MapStep(kind = "r")),
            put(MapStep(kind = "f", what = "END")),
            swap { it.copy(answers = emptyList()) },
            swap { it.copy(seat = 1) },
            line.copy(steps = line.steps.drop(1)),
            line.copy(sets = emptyList()),
            line.copy(sets = line.sets + line.sets.take(1)),
            line.copy(sets = listOf(31, 32, 33, 34, 35, 36)),
            line.copy(sets = listOf(9_999)),
            line.copy(steps = line.steps.dropLast(1), sets = listOf(31)),
        )
    }

    private fun replayCase(name: String, seed: Long, deck: GoldfishDeck, withheld: Set<Int>, deal: MapDeal, budget: Int, depth: Int): ParityCase {
        val r = SplitMix(seed)
        val kit = kitOf(withheld)
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val plan = MapPlan(main, extra, kit, budget, depth)
        val t = deal.table(main, extra, kit)
        val ends = MapSearch(kit, budget, depth, ordered = plan.ordered, zonesMatter = plan.zones).map(t, deal.fodderUids(t)).ends
        val kept = ends.map { MapLine.of(deal, it, "deck-a") }
        val some = List(3) { kept[r.below(kept.size)] }
        val lines = kept.takeLast(6) + some.flatMap { bent(r, it) } + kept.first().let { it.copy(deal = it.deal.copy(hand = it.deal.hand + 1)) }
        val turned = main.reversed()
        val less = main.filter { it != deal.hand.first() }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "replay"); put("withheld", ints(withheld.sorted())); put("extra", ints(extra))
                put("mains", buildJsonArray { add(ints(turned)); add(ints(less)) })
                put("lines", buildJsonArray { lines.forEach { add(lineEl(it)) } })
            },
            buildJsonObject {
                put("whole", buildJsonArray { lines.forEach { add(replayEl(MapReplay.of(it, turned, extra, kit))) } })
                put("less", buildJsonArray { lines.take(2).forEach { add(replayEl(MapReplay.of(it, less, extra, kit))) } })
            },
        )
    }

    /** A library a run kept, its deck changed: which lines still play. */
    private fun againCase(name: String, seed: Long, deck: GoldfishDeck, withheld: Set<Int>, first: Boolean, less: List<Int>): ParityCase {
        val r = SplitMix(seed)
        val kit = kitOf(withheld)
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val (_, ran) = Mapper.runHere(MapperSetup(deck, first, 3, seed, 120, 60), kit, BoardLibrary(), 7L)
        // A board now and then keyed as another's: its lines end elsewhere.
        val lib = ran.copy(boards = ran.boards.take(14).map { e -> if (r.below(5) == 0) e.copy(key = "elsewhere-${e.key}") else e }).rebased("deck-b", "lib-b")
        val changed = main.toMutableList().apply { less.forEach { remove(it) } }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "again"); put("withheld", ints(withheld.sorted())); put("extra", ints(extra))
                put("mains", buildJsonArray { add(ints(main)); add(ints(changed)) })
                put("library", libIn(lib))
            },
            buildJsonObject {
                put("same", libraryEl(lib.revalidated(main, extra, kit)))
                put("changed", libraryEl(lib.revalidated(changed, extra, kit)))
            },
        )
    }

    private fun replays(): ParityLane = ParityLane(
        "mapper-replay",
        "core/duel/mapper/MapLine.kt (MapReplay), BoardLibrary.kt (revalidated)",
        buildList {
            val r = FxRef
            val scouts = bench("scouts")
            val giants = bench("giants")
            val rites = bench("rites")
            val small = allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE, r.SNARE, r.WARD)
            add(replayCase("scouts, going first", 1L, scouts, small, MapDeal(listOf(r.SCOUT, r.CALL), true, 3L, listOf(r.WARD, r.SNARE)), 300, 60))
            add(replayCase("scouts, going second", 2L, scouts, emptySet(), MapDeal(listOf(r.SCOUT, r.LAMP), false, 5L, listOf(r.SNARE)), 200, 60))
            add(replayCase("rites, going second", 3L, rites, allBut(r.ORACLE, r.RITE, r.SCOUT, r.MILL), MapDeal(listOf(r.RITE, r.ORACLE, r.MILL), false, 9L, listOf(r.PAWN)), 200, 60))
            add(replayCase("giants, a draw in play", 4L, giants, allBut(r.CROSSROADS, r.KNIGHT, r.COLOSSUS), MapDeal(listOf(r.CROSSROADS, r.KNIGHT), true, 11L), 80, 60))
            add(againCase("scouts, a starter cut", 5L, scouts, small, true, listOf(r.SCOUT, r.SCOUT, r.SCOUT)))
            add(againCase("rites, a copy cut", 6L, rites, allBut(r.ORACLE, r.RITE, r.MILL, r.SCOUT), false, listOf(r.RITE)))
        },
    )

    // ---- mapper-stress -----------------------------------------------------------------------------------------

    private fun nameOf(c: Int): String = kitOf(emptySet()).name(c)

    private fun stressStep(s: StressStep): String = "${s.seat}:${mv(s.move)}:${answers(s.answers)}:${s.card ?: "-"}:${s.effect}:${s.choke}"

    private fun resultEl(r: StressResult, set: String): JsonObject = buildJsonObject {
        put("trait", r.trait)
        put("guarantee", r.guarantee)
        put("complete", r.complete)
        put("line", strs(r.line.map(::stressStep)))
        put("end", r.end?.let { JsonPrimitive(cards(it)) } ?: JsonNull)
        put("endTraits", r.endTraits?.let { JsonPrimitive(traits(it)) } ?: JsonNull)
        put("unopposed", r.unopposed?.let { JsonPrimitive(it) } ?: JsonNull)
        put("ifTheyPass", r.ifTheyPass?.let { JsonPrimitive(it) } ?: JsonNull)
        put("moves", r.moves)
        put("positions", r.positions)
        put("chokes", ints(r.chokes))
        put("cost", r.cost?.let { JsonPrimitive(it) } ?: JsonNull)
        put("words", strs(listOf(StressWords.guarantee(r, set)) + StressWords.line(r, ::nameOf) + StressWords.chokes(r, ::nameOf) + listOfNotNull(StressWords.cost(r))))
    }

    private fun testCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, deal: MapDeal, against: List<Int>, budget: Int, ceiling: Int?, depth: Int = StressSearch.DEFAULT_DEPTH, trait: String = StressSearch.DEFAULT_TRAIT): ParityCase {
        val kit = kitOf(withheld)
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val sd = StressDeal(deal, against)
        val t = sd.table(main, extra, kit)
        val fodder = deal.fodderUids(deal.table(main, extra, kit))
        val search = StressSearch(kit, trait = trait, budget = budget, depth = depth)
        val r = search.test(t, fodder, ceiling)
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "test"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("deal", dealEl(deal)); put("against", ints(against))
                put("budget", budget); ceiling?.let { put("ceiling", it) }; put("depth", depth); put("trait", trait)
            },
            buildJsonObject {
                put("table", keyText(TableKey(t, false).key()))
                put("hands", strs(t.state.seats.map { s -> s.hand.joinToString(",") { "${t.code(it)}" } }))
                put("first", sd.game(main, extra).header.first)
                put("result", resultEl(r, "Example Set"))
                put("spent", search.spentMoves)
                put("trait", search.trait)
            },
        )
    }

    private fun throughCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, deal: MapDeal, against: List<Int>, mapBudget: Int, budget: Int, lines: Int, depth: Int = StressSearch.DEFAULT_DEPTH): ParityCase {
        val kit = kitOf(withheld)
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val plan = MapPlan(main, extra, kit, mapBudget, MapSearch.DEFAULT_DEPTH)
        val mt = deal.table(main, extra, kit)
        val fodder = deal.fodderUids(mt)
        val m = MapSearch(kit, mapBudget, MapSearch.DEFAULT_DEPTH, ordered = plan.ordered, zonesMatter = plan.zones).map(mt, fodder)
        val search = StressSearch(kit, budget = budget, depth = depth)
        val t = StressDeal(deal, against).table(main, extra, kit)
        val out = m.ends.take(lines).map { e ->
            val line = MapLine.of(deal, e)
            val th = search.through(t, line, fodder)
            "${e.key}=${th.keeps}:${th.complete}:${th.at ?: "-"}:${th.answer?.let(::stressStep) ?: "-"}:${th.replayed}"
        }
        // A line that cannot be read: a move this build does not know.
        val unread = m.ends.firstOrNull()?.let { e -> MapLine.of(deal, e).let { it.copy(steps = it.steps + MapStep(0, "q")) } }
        val th = unread?.let { search.through(t, it, fodder) }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "through"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("deal", dealEl(deal)); put("against", ints(against))
                put("mapBudget", mapBudget); put("budget", budget); put("lines", lines); put("depth", depth)
            },
            buildJsonObject {
                put("through", strs(out))
                put("unread", th?.let { JsonPrimitive("${it.keeps}:${it.complete}:${it.replayed}") } ?: JsonNull)
                put("spent", search.spentMoves)
            },
        )
    }

    /**
     * [multi]: only the boards with more than one line; [rows]: only the starter table's first rows' hands; [graft]: the
     * first such board given, besides its own, the line of the first board with no interruption.
     */
    private fun stressRunCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, set: StressSet, starterBudget: Int, boards: Int, budget: Int, stop: Int? = null, pairs: Boolean = false, multi: Boolean = false, rows: Int? = null, graft: Boolean = false): ParityCase {
        val kit = kitOf(withheld)
        val table = StarterTable.run(deck.main, deck.extra, kit, BoardLibrary(), first = true, seed = 3L, budget = starterBudget, pairs = pairs, at = 1L)
        val keys = table.library.boards.filter { !multi || it.lines.size > 1 }.map { it.key }.take(boards)
        val library = if (!graft) table.library else {
            val other = table.library.boards.first { it.traits.interruptions == 0 && it.lines.isNotEmpty() }.lines.first()
            table.library.copy(boards = table.library.boards.map { if (it.key == keys.first()) it.copy(lines = it.lines + other) else it })
        }
        var n = 0
        val gd = GoldfishDeck(deck.main.map(kit::canonical), deck.extra.map(kit::canonical))
        val (lib, report) = StressRun.run(library, rows?.let { table.rows.take(it) } ?: table.rows, gd, set, kit, keys, budget, seed = 3L, stop = { stop != null && n++ >= stop })
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "run"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("set", ints(set.cards))
                put("starterBudget", starterBudget); put("boards", boards); put("budget", budget); stop?.let { put("stop", it) }; put("pairs", pairs)
                if (multi) put("multi", true)
                if (graft) put("graft", true)
                rows?.let { put("rows", it) }
            },
            buildJsonObject {
                put("library", libraryEl(lib))
                put("set", report.set)
                put("hands", buildJsonArray { report.hands.forEach { h -> add(buildJsonObject { put("starter", ints(h.starter)); put("fodder", ints(h.fodder)); put("result", resultEl(h.result, report.set)) }) } })
                put("counts", ints(listOf(report.boards, report.tested, report.settled)))
                put("moves", report.moves)
                put("stopped", report.stopped)
                put("missing", ints(report.missing))
                put("words", StressWords.report(report, lib, "Example Set", ::nameOf))
                put("only", StressWords.report(report, lib, "Example Set", ::nameOf, only = report.hands.firstOrNull()?.starter?.firstOrNull()))
                put("kept", StressWords.kept(lib, report.set))
            },
        )
    }

    private fun suiteCase(): ParityCase {
        val r = FxRef
        var s = StressSuite()
        val log = ArrayList<String>()
        fun show(x: StressSuite) = x.sets.joinToString(";") { "${it.key}/${it.cards.joinToString(",")}/${it.by}/${it.why}/${it.share?.let(::hex) ?: "-"}" }
        val steps = listOf(
            StressSet(listOf(r.WARD)), StressSet(listOf(r.VEIL, r.WARD), by = StressSet.AI, why = "a pair"), StressSet(listOf(r.WARD), why = "again", share = 0.25),
            StressSet(listOf(r.ECHO, r.VEIL, r.WARD)),
        )
        for (x in steps) { s = s.put(x); log += show(s) }
        s = s.remove(StressSuite.keyOf(listOf(r.WARD, r.VEIL))); log += show(s)
        s = s.remove("nothing"); log += show(s)
        val keys = listOf(StressSuite.keyOf(listOf(r.WARD, r.VEIL)), "${r.WARD}", "${r.WARD}+x", "", "abc", "${r.ECHO}+${r.WARD}")
        // What the field plays: a share a hundredth of which is no whole number, a card nobody knows, and a tie.
        val known = mapOf(CardId(r.WARD) to 0.29, CardId(r.VEIL) to 0.57, CardId(r.ECHO) to 0.57, CardId(900000999) to 0.9)
        val profile = FieldProfile(listOf(StrategyProfile("Example", 100, 4, known.map { (c, x) -> CardCopies(c, x, 2.0) }, emptyList(), Opens.NONE, emptyList())), Opens.NONE)
        val card = FxRef.cards.first()
        fun proposed(top: Int, but: Int) = show(StressSuite(sets = StressSuite.fromField(profile, { id -> card.takeIf { id.value != 900000999 && id.value != but } }, top, 7L))) + "@" +
            StressSuite.fromField(profile, { card }, top, 7L).map { it.at }
        return ParityCase(
            "the suite",
            buildJsonObject { put("op", "suite"); put("keys", strs(keys)); put("field", strs(known.map { (c, x) -> "${c.value}:${hex(x)}" })) },
            buildJsonObject {
                put("log", strs(log))
                put("byKey", strs(keys.map { k -> s.byKey(k)?.key ?: "-" }))
                put("cardsOf", strs(keys.map { StressSuite.cardsOf(it).joinToString(",") }))
                put("words", strs(keys.map { StressSuite.words(it, ::nameOf) }))
                put("short", strs(keys.map { StressSuite.short(it, ::nameOf) }))
                put("proposed", strs(listOf(5 to 0, 2 to 0, 1 to 0, 5 to r.VEIL).map { (top, but) -> proposed(top, but) }))
            },
        )
    }

    // ---- tables laid out --------------------------------------------------------------------------------------

    private fun reread(g: DuelGame): DuelGame = DuelGame.of(DuelCodec.decode(DuelCodec.encode(g.record()))!!)

    private fun recordOf(g: DuelGame): String = DuelCodec.encode(g.record())

    private fun slot(code: Int, index: Int, pos: CardPosition = CardPosition.FACE_UP_ATK, kind: ZoneKind = ZoneKind.MONSTER) = FxRef.Slot(code, index, pos, kind)

    private fun position(you: FxRef.Side, them: FxRef.Side, turn: Int, active: Int, phase: DuelPhase, seed: Long = 7L): DuelGame =
        reread(FxRef.game(you, them, turn, active, phase, FxRef.book, seed).first)

    /** A test from a table laid out, not dealt: seat 0's monsters already on the field. */
    private fun positionCase(name: String, g: DuelGame, withheld: Set<Int>, budget: Int, trait: String): ParityCase {
        val kit = kitOf(withheld)
        val t = FxTable(g.state, FxFold.fold(g.header, g.played, kit.book, kit.facts, g.state), kit.book, kit.facts, g.header.seed)
        val search = StressSearch(kit, trait = trait, budget = budget)
        val r = search.test(t, emptySet(), null)
        return ParityCase(
            name,
            buildJsonObject { put("op", "position"); put("record", recordOf(g)); put("withheld", ints(withheld.sorted())); put("budget", budget); put("trait", trait) },
            buildJsonObject { put("result", resultEl(r, "Example Set")); put("spent", search.spentMoves) },
        )
    }

    /** A made-up line's words: two answers, each after several of seat 0's moves and a pass. */
    private fun wordsCase(): ParityCase {
        val r = FxRef
        val made = listOf(
            listOf(0, 0, 1, r.SCOUT), listOf(0, 1, 2, r.LAMP), listOf(1, 1, 1001, r.VEIL), listOf(0, 2, 0, 0), listOf(0, 0, 3, r.PAWN),
            listOf(0, 3, 0, 0), listOf(1, 1, 1002, r.WARD), listOf(0, 4, 0, 0),
        )
        fun move(kind: Int, uid: Int): FxMove = when (kind) {
            0 -> FxMove.NormalSummon(uid)
            1 -> FxMove.Activate(uid, "e1")
            2 -> FxMove.Pass
            3 -> FxMove.Resolve
            else -> FxMove.Phase(DuelPhase.END)
        }
        val steps = made.map { (seat, kind, uid, card) -> StressStep(seat, move(kind, uid), emptyList(), card.takeIf { it != 0 }, if (kind == 1) "e1" else "") }
        val res = StressResult(StressSearch.DEFAULT_TRAIT, 1, true, steps, null, null, 3, 2, 10, 5)
        return ParityCase(
            "a made-up line's words",
            buildJsonObject { put("op", "words"); put("steps", buildJsonArray { made.forEach { add(ints(it)) } }) },
            buildJsonObject {
                put("chokes", ints(res.chokes))
                put("words", strs(listOf(StressWords.guarantee(res, "Example Set")) + StressWords.line(res, ::nameOf) + StressWords.chokes(res, ::nameOf) + listOfNotNull(StressWords.cost(res))))
            },
        )
    }

    private fun stress(): ParityLane = ParityLane(
        "mapper-stress",
        "core/duel/mapper/stress/StressSuite.kt, StressDeal.kt, StressSearch.kt, StressRun.kt (with StressWords); core/duel/mapper/MapperWords.kt (head, step)",
        buildList {
            val r = FxRef
            val scouts = bench("scouts")
            val giants = bench("giants")
            val small = allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE, r.WARD, r.VEIL)
            add(suiteCase())
            add(wordsCase())
            // A Scout already out and a second summoned, its search finding the Ward to keep in hand: the veil on the first does nothing,
            // on the second it refutes, and an answer to the first is there before the second comes.
            val scoutsOut = position(
                FxRef.Side(hand = listOf(r.SCOUT), field = listOf(slot(r.SCOUT, 0)), deck = listOf(r.WARD, r.PAWN, r.PAWN, r.PAWN, r.PAWN)),
                FxRef.Side(hand = listOf(r.VEIL), deck = List(5) { r.PAWN }), 3, 0, DuelPhase.MAIN1,
            )
            add(positionCase("a scout laid out and a scout summoned, against a veil", scoutsOut, allBut(r.SCOUT, r.WARD, r.VEIL), 800, "handInterruptions"))
            add(testCase("a scout against a ward", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON)), listOf(r.WARD), 600, null))
            add(testCase("a scout against a ward, with its ceiling", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON)), listOf(r.WARD), 600, 1))
            add(testCase("the call and a lamp against a veil", scouts, small, MapDeal(listOf(r.CALL, r.LAMP), true, 5L), listOf(r.VEIL), 600, null))
            add(testCase("a scout against both", scouts, small, MapDeal(listOf(r.SCOUT, r.CALL), true, 2L), listOf(r.WARD, r.VEIL), 500, null))
            add(testCase("cut by the budget", scouts, small, MapDeal(listOf(r.SCOUT, r.CALL, r.LAMP), true, 2L), listOf(r.WARD, r.VEIL), 120, null))
            add(testCase("going second, bodies", scouts, small, MapDeal(listOf(r.SCOUT, r.LAMP), false, 4L), listOf(r.WARD), 400, null, trait = "bodies"))
            add(testCase("a shallow bound", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L), listOf(r.WARD), 400, null, depth = 3))
            add(testCase("giants against a veil", giants, allBut(r.KNIGHT, r.MANDATE, r.EMBER, r.VEIL, r.WARD, r.SNARE), MapDeal(listOf(r.KNIGHT, r.EMBER, r.SNARE), true, 6L), listOf(r.VEIL), 500, null))
            val traps = allBut(r.SCOUT, r.CALL, r.LAMP, r.BRIDGE, r.WARD, r.VEIL, r.SNARE, r.FLASH, r.DENIAL)
            add(testCase("traps set against a ward", scouts, traps, MapDeal(listOf(r.SCOUT, r.SNARE, r.FLASH), true, 3L), listOf(r.WARD), 700, null))
            add(testCase("traps set against a veil, with a ceiling", scouts, traps, MapDeal(listOf(r.SCOUT, r.SNARE, r.FLASH), true, 3L), listOf(r.VEIL), 700, 2))
            add(testCase("a counter trap against both", giants, allBut(r.KNIGHT, r.DENIAL, r.SNARE, r.WARD, r.VEIL, r.FLASH), MapDeal(listOf(r.KNIGHT, r.DENIAL, r.SNARE), true, 8L), listOf(r.WARD, r.VEIL), 700, null))
            add(throughCase("trap lines through a veil", scouts, traps, MapDeal(listOf(r.SCOUT, r.SNARE, r.FLASH), true, 3L), listOf(r.VEIL), 150, 400, 4))
            add(stressRunCase("a run with traps through a veil", scouts, allBut(r.SCOUT, r.CALL, r.SNARE, r.FLASH, r.VEIL), StressSet(listOf(r.VEIL)), 60, 4, 300))
            val calls = allBut(r.SCOUT, r.CALL, r.BEACON, r.LAMP, r.WARD, r.VEIL)
            add(testCase("bodies, a call into a beacon against a ward", scouts, calls, MapDeal(listOf(r.CALL, r.BEACON, r.PAWN), true, 4L), listOf(r.WARD), 300, null, trait = "bodies"))
            add(testCase("a call into a scout's search against a ward", scouts, calls, MapDeal(listOf(r.CALL, r.SCOUT), true, 6L), listOf(r.WARD), 300, null, trait = "bodies"))
            add(testCase("three monsters against a veil", scouts, calls + setOf(r.KNIGHT) - setOf(r.KNIGHT), MapDeal(listOf(r.KNIGHT, r.SCOUT, r.CALL), true, 7L), listOf(r.VEIL), 300, null, trait = "bodies"))
            add(testCase("a call against both, bodies", scouts, calls, MapDeal(listOf(r.CALL, r.LAMP, r.BEACON), true, 2L), listOf(r.WARD, r.VEIL), 300, null, trait = "bodies"))
            val lamps = allBut(r.LAMP, r.SCOUT, r.SNARE, r.VEIL, r.WARD)
            add(testCase("a lamp's send against a veil", scouts, lamps, MapDeal(listOf(r.LAMP, r.SNARE), true, 3L), listOf(r.VEIL), 700, null))
            add(testCase("a lamp and a pawn against a veil", scouts, lamps, MapDeal(listOf(r.LAMP, r.SNARE, r.PAWN), true, 5L), listOf(r.VEIL), 700, null))
            add(throughCase("a lamp's lines through a veil", scouts, lamps, MapDeal(listOf(r.LAMP, r.SNARE), true, 3L), listOf(r.VEIL), 150, 500, 5))
            add(throughCase("trap lines through a veil, shallow", scouts, traps, MapDeal(listOf(r.SCOUT, r.SNARE, r.FLASH), true, 3L), listOf(r.VEIL), 150, 600, 4, depth = 4))
            add(throughCase("a call's lines through a ward", scouts, calls, MapDeal(listOf(r.CALL, r.SCOUT), true, 6L), listOf(r.WARD), 200, 600, 5))
            // A board two starters reach, one line answered whole and the other cut short: its result is not written.
            add(stressRunCase("a run with a line cut short", scouts, allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH, r.SNARE, r.VEIL, r.WARD, r.BEACON), StressSet(listOf(r.WARD)), 80, 2, 300, pairs = true, multi = true, rows = 2))
            // That board settled, given a line of a board with no interruption as well: it keeps the most of its lines.
            add(stressRunCase("a run with a line grafted on", scouts, allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH, r.SNARE, r.VEIL, r.WARD, r.BEACON), StressSet(listOf(r.WARD)), 80, 1, 600, pairs = true, multi = true, rows = 1, graft = true))
            add(stressRunCase("a run with pairs through a ward", scouts, allBut(r.SCOUT, r.CALL, r.SNARE, r.FLASH, r.WARD, r.BEACON), StressSet(listOf(r.WARD)), 40, 8, 400, pairs = true))
            add(throughCase("a scout's lines through a ward", scouts, small, MapDeal(listOf(r.SCOUT), true, 3L, listOf(r.BEACON)), listOf(r.WARD), 200, 400, 4))
            add(throughCase("the call's lines through a veil", scouts, small, MapDeal(listOf(r.CALL, r.LAMP), true, 5L), listOf(r.VEIL), 150, 300, 3))
            add(stressRunCase("a run through a ward", scouts, allBut(r.SCOUT, r.CALL, r.WARD), StressSet(listOf(r.WARD)), 80, 3, 300))
            add(stressRunCase("a run through an unwritten card", scouts, allBut(r.SCOUT, r.CALL), StressSet(listOf(r.WARD, r.VEIL)), 80, 3, 300))
            add(stressRunCase("a run stopped", scouts, allBut(r.SCOUT, r.CALL, r.WARD), StressSet(listOf(r.WARD)), 80, 3, 300, stop = 40))
            addAll(ParityStir.made("mapper-stress", 8) { i, s ->
                val deck = strewnDeck(s, "strewn-$i")
                val against = List(1 + s.below(2)) { listOf(r.WARD, r.VEIL, r.FLASH, r.SNARE, r.DENIAL, r.ECHO)[s.below(6)] }.distinct()
                val trait = listOf(StressSearch.DEFAULT_TRAIT, "bodies", "handInterruptions")[s.below(3)]
                val table = reread(ParityEffects.strewn(s, "strewn $i").make().first)
                listOf(testCase("strewn $i", deck, someWithheld(s), strewnDeal(s, deck), against, 100 + s.below(200), if (s.below(4) == 0) 1 else null, trait = trait), positionCase("a table strewn $i", table, someWithheld(s), 100 + s.below(200), trait))
            })
        },
    )

    // ---- mapper-compare ----------------------------------------------------------------------------------------

    private fun near(x: Double): JsonObject = buildJsonObject { put("near", hex(x)) }

    /** Whether [x] lies within twice the runners' tolerance of [line]: such a case is not written. */
    private fun nearLine(x: Double, line: Double): Boolean = kotlin.math.abs(x - line) <= 2 * maxOf(1e-12, 1e-9 * maxOf(kotlin.math.abs(x), kotlin.math.abs(line)))

    /** Whether a value through `pow`, `ln` or `exp` decides anything near its edge: a rounding's half, a line, a sign. */
    private fun shaky(p: Paired): Boolean {
        val (lo, hi) = p.interval
        val pv = p.pValue
        val near = p.discordant == 0
        val edges = listOf(0.0, PairedMath.CLOSE, -PairedMath.CLOSE, 0.05, -0.05, 0.2, -0.2)
        if (near && (edges.any { nearLine(lo, it) || nearLine(hi, it) })) return true
        fun halfEdge(x: Double, scale: Double): Boolean { val y = x * scale; return nearLine(y, kotlin.math.floor(y) + 0.5) }
        if (near && (halfEdge(lo, 1000.0) || halfEdge(hi, 1000.0))) return true
        if (halfEdge(pv, 1000.0) || nearLine(pv, 0.001)) return true
        return (1..30).any { m -> nearLine(pv, RatioSearch.ALPHA / m) }
    }

    private fun intervalEl(p: Paired): JsonElement {
        val (lo, hi) = p.interval
        return if (p.discordant == 0) buildJsonArray { add(near(lo)); add(near(hi)) } else strs(listOf(hex(lo), hex(hi)))
    }

    private fun pairedEl(p: Paired): JsonObject = buildJsonObject {
        put("counts", ints(listOf(p.both, p.onlyA, p.onlyB, p.neither, p.undecidedA, p.undecidedB, p.swingA, p.swingB)))
        put("shares", strs(listOf(p.a, p.b, p.difference).map(::hex) + p.bounds.toList().map(::hex)))
        put("interval", intervalEl(p))
        put("p", near(p.pValue))
        put("settled", buildJsonArray { add(p.settled()); add(p.settled(0.05, 10)); add(p.settled(0.2, 0)); add(p.settled(0.2, p.hands)) })
        put("verdict", p.verdict.name)
    }

    private fun answer(c: Char): HandAnswer = when (c) { 'y' -> HandAnswer.YES; 'n' -> HandAnswer.NO; else -> HandAnswer.UNDECIDED }

    private fun pairedCases(): List<ParityCase> {
        val out = ArrayList<ParityCase>()
        val r = SplitMix(1301)
        var tries = 0
        while (out.size < 30 && tries < 400) {
            tries++
            val n = listOf(0, 1, 3, 12, 40, 150, 260, 400)[r.below(8)]
            val skew = r.below(5)
            val a = (0 until n).map { "ynu"[minOf(2, r.below(3 + skew) / (1 + skew / 2))] }.joinToString("")
            val b = (0 until n).map { i -> if (r.below(6) == 0) "ynu"[r.below(3)] else a[i] }.joinToString("")
            val p = Paired.of(a.map(::answer), b.map(::answer))
            if (shaky(p)) continue
            out += ParityCase(
                "paired ${out.size}",
                buildJsonObject { put("op", "paired"); put("a", a); put("b", b) },
                buildJsonObject {
                    put("paired", pairedEl(p))
                    put("plus", pairedEl(p + p))
                    put("unpaired", strs(PairedMath.unpaired(p.both + p.onlyA, p.both + p.onlyB, p.hands).toList().map(::hex)))
                    put("points", strs(listOf(p.difference, -p.difference, p.difference * 7.3, 0.0004, -0.0006, 0.123456).map(PairedMath::points)))
                },
            )
        }
        out += ParityCase("paired, two lengths", buildJsonObject { put("op", "paired"); put("a", "yy"); put("b", "y") }, buildJsonObject { put("refused", runCatching { Paired.of(listOf(HandAnswer.YES, HandAnswer.YES), listOf(HandAnswer.YES)) }.isFailure) })
        // Newcombe's interval when no hand changed: its bound crosses a point near 367 hands, never written within reach.
        for (n in listOf(1, 10, 100, 366, 368, 1000, 4000)) {
            val p = Paired(both = n / 3, neither = n - n / 3)
            if (shaky(p)) continue
            out += ParityCase("no hand changed, $n hands", buildJsonObject { put("op", "counts"); put("counts", ints(listOf(p.both, 0, 0, p.neither))) }, buildJsonObject { put("paired", pairedEl(p)) })
        }
        for ((a, b) in listOf(0 to 0, 0 to 1, 3 to 9, 20 to 20, 1 to 600, 450 to 550, 1200 to 800)) {
            val p = Paired(both = 5, onlyA = a, onlyB = b, neither = 7)
            if (shaky(p)) continue
            out += ParityCase("mcnemar $a against $b", buildJsonObject { put("op", "counts"); put("counts", ints(listOf(5, a, b, 7))) }, buildJsonObject { put("paired", pairedEl(p)) })
        }
        return out
    }

    private fun decksEl(a: GoldfishDeck, b: GoldfishDeck): JsonObject = buildJsonObject { put("a", deckEl(a)); put("b", deckEl(b)) }

    private fun guardCase(name: String, a: GoldfishDeck, changes: List<DeckChange>, withheld: Set<Int>, extraCards: Set<Int>): ParityCase {
        val kit = kitOf(withheld)
        val b = Variants.apply(a, changes) { it in extraCards }
        val check = b?.let { CoverageGuard.check(a, it, kit) }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "guard"); put("deck", deckEl(a)); put("withheld", ints(withheld.sorted())); put("extraCards", ints(extraCards.sorted()))
                put("changes", buildJsonArray { changes.forEach { c -> add(buildJsonArray { add(c.out?.let { JsonPrimitive(it) } ?: JsonNull); add(c.into?.let { JsonPrimitive(it) } ?: JsonNull); add(c.copies) }) } })
            },
            buildJsonObject {
                put("variant", b?.let { v -> buildJsonObject { put("main", ints(v.main)); put("extra", ints(v.extra)); put("keyAs", v.keyAs?.let { ints(it) } ?: JsonNull) } } ?: JsonNull)
                put("check", check?.let { c -> buildJsonObject {
                    put("unwritten", ints(c.unwritten)); put("questions", strs(c.questions)); put("ok", c.ok)
                    put("removed", strs(c.diff.removed.map { "${it.key}x${it.value}" })); put("added", strs(c.diff.added.map { "${it.key}x${it.value}" })); put("cards", ints(c.diff.cards.toList()))
                } } ?: JsonNull)
                val cov = DeckCoverage.of(a, kit)
                put("coverage", buildJsonObject { put("cards", ints(cov.cards)); put("playing", ints(cov.playing)); put("inert", ints(cov.inert)); put("words", cov.words); put("inertCopies", cov.inertCopies) })
                b?.let { v -> val cv = DeckCoverage.of(v, kit); put("coverageB", buildJsonObject { put("inert", ints(cv.inert)); put("words", cv.words); put("inertCopies", cv.inertCopies) }) }
            },
        )
    }

    private fun comparisonEl(c: Comparison): JsonObject = buildJsonObject {
        put("paired", pairedEl(c.paired))
        put("changed", strs(c.changed.map { "${it.k}:${it.a}:${it.b}:${it.handA.joinToString(",")}:${it.handB.joinToString(",")}:${it.held ?: "-"}" }))
        put("flags", buildJsonArray { add(c.settled); add(c.stopped) })
        put("counts", ints(listOf(c.mappedA, c.mappedB, c.cachedA, c.cachedB, c.rechecked, c.held, c.stressedA, c.stressedB)))
        put("moves", c.moves)
        put("guard", c.guard?.let { JsonPrimitive("${it.ok}:${it.unwritten.joinToString(",")}:${it.questions.size}") } ?: JsonNull)
        put("kindsA", strs(c.kindsA.map(::traits).sorted()))
        put("kindsB", strs(c.kindsB.map(::traits).sorted()))
        put("lost", strs(c.kindsLost.map(::traits).sorted()))
    }

    private fun askOf(name: String): CompareAsk = when (name) {
        "any" -> CompareAsk.ANY
        "one" -> CompareAsk.interruptions(1)
        "two" -> CompareAsk.interruptions(2)
        else -> CompareAsk.of(BoardPreset(name = "", filters = listOf(BoardFilter("bodies", min = 1.0), BoardFilter("hand", max = 3.0))))
    }

    private class Cmp(val a: GoldfishDeck, val changes: List<DeckChange>, val withheld: Set<Int>, val ask: String, val first: Boolean, val seed: Long, val batch: Int, val most: Int, val budget: Int, val recheck: Int, val sequential: Boolean, val against: List<Pair<Int, Double>>? = null, val stressBudget: Int = 60, val stop: Int? = null, val once: Boolean = false) {
        fun stoppedAt(n: Int, once: Boolean = false) = Cmp(a, changes, withheld, ask, first, seed, batch, most, budget, recheck, sequential, against, stressBudget, n, once)

        /** The stop: yes from its ask on, or, [once], at that ask alone. */
        fun halt(): () -> Boolean {
            var n = 0
            return { val at = n++; stop != null && (if (once) at == stop else at >= stop) }
        }
    }

    /** How many times [c]'s first run asks its stop, and that run: with no stop, one that never says yes. */
    private fun stopsOf(c: Cmp): Pair<Int, Comparison> {
        val kit = kitOf(c.withheld)
        val b = Variants.apply(c.a, c.changes) { false }!!
        val setup = CompareSetup(c.a, b, askOf(c.ask), c.first, c.seed, c.batch, c.most, c.budget, recheck = c.recheck, sequential = c.sequential, against = holdOf(kit, c.against), stressBudget = c.stressBudget)
        var n = 0
        val halt = c.halt()
        val run = runBlocking { VersionCompare.run(setup, kit, MapCache(), workers = 1, stop = { n++; halt() }) }
        return n to run
    }

    private fun holdOf(kit: GoldfishKit, against: List<Pair<Int, Double>>?): FieldHold? = against?.let { list ->
        FieldHold.of(StressSuite(sets = list.map { (c, s) -> StressSet(listOf(c), share = s) } + StressSet(listOf(FxRef.ECHO, FxRef.WARD))), { kit.book.has(it) }, { c -> if (c == FxRef.VEIL) 2.0 else null })
    }

    private fun compareCase(name: String, c: Cmp): ParityCase {
        val kit = kitOf(c.withheld)
        val b = Variants.apply(c.a, c.changes) { false }!!
        val hold = holdOf(kit, c.against)
        val setup = CompareSetup(c.a, b, askOf(c.ask), c.first, c.seed, c.batch, c.most, c.budget, recheck = c.recheck, sequential = c.sequential, against = hold, stressBudget = c.stressBudget)
        val cache = MapCache()
        val first = runBlocking { VersionCompare.run(setup, kit, cache, workers = 1, stop = c.halt()) }
        val again = runBlocking { VersionCompare.run(setup, kit, cache, workers = 1) }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "compare"); put("deck", deckEl(c.a)); put("withheld", ints(c.withheld.sorted()))
                put("changes", buildJsonArray { c.changes.forEach { x -> add(buildJsonArray { add(x.out?.let { JsonPrimitive(it) } ?: JsonNull); add(x.into?.let { JsonPrimitive(it) } ?: JsonNull); add(x.copies) }) } })
                put("ask", c.ask); put("first", c.first); put("seed", c.seed); put("batch", c.batch); put("most", c.most); put("budget", c.budget); put("recheck", c.recheck); put("sequential", c.sequential)
                c.against?.let { list -> put("against", buildJsonArray { list.forEach { (card, share) -> add(buildJsonArray { add(card); add(hex(share)) }) } }) }
                put("stressBudget", c.stressBudget)
                c.stop?.let { put("stop", it) }
                if (c.once) put("once", true)
            },
            buildJsonObject {
                put("first", comparisonEl(first))
                put("again", comparisonEl(again))
                put("cache", cache.size)
                cache.clear()
                put("cleared", cache.size)
            },
        )
    }

    private fun holdCase(): ParityCase {
        val r = FxRef
        val withheld = allBut(r.SCOUT, r.WARD, r.VEIL, r.CALL)
        val kit = kitOf(withheld)
        val shares = listOf(listOf(r.WARD to 0.5, r.VEIL to 0.3), listOf(r.WARD to 0.9, r.VEIL to 0.8, r.ECHO to 0.6), listOf(r.ECHO to 0.05), listOf(r.WARD to 1.0, r.VEIL to 1.0, r.CALL to 1.0, r.SCOUT to 1.0))
        return ParityCase(
            "the field held",
            buildJsonObject { put("op", "hold"); put("withheld", ints(withheld.sorted())); put("shares", buildJsonArray { shares.forEach { l -> add(buildJsonArray { l.forEach { (c, s) -> add(buildJsonArray { add(c); add(hex(s)) }) } }) } }) },
            buildJsonObject {
                put("holds", buildJsonArray {
                    shares.forEach { l ->
                        val h = holdOf(kit, l)
                        add(buildJsonObject {
                            put("sets", strs(h?.sets.orEmpty().map { "${it.key}=${hex(it.chance)}:${hex(it.share)}:${hex(it.copies)}" }))
                            put("unwritten", strs(h?.unwritten.orEmpty().map { "${it.key}=${hex(it.chance)}" }))
                            put("chance", h?.let { JsonPrimitive(hex(it.chance)) } ?: JsonNull)
                            put("on", strs((0 until 24).map { k -> h?.on(7L + k, k)?.card?.toString() ?: "-" }))
                            put("words", RatioSearch.heldWords(h, ::nameOf))
                        })
                    }
                })
                put("none", FieldHold.of(StressSuite(), { true }) == null)
                put("opens", strs(listOf(0.0, 0.4, 1.0, 1.5, 2.6, 3.0, 7.0).map { hex(FieldHold.opens(it)) }))
                put("uniform", strs(listOf(0L to 0, 1L to 1, -5L to 77, Long.MAX_VALUE to -3, 123456789L to 100000).map { (s, k) -> hex(FieldHold.uniform(s, k)) }))
            },
        )
    }

    private fun ablationCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, card: Int, copies: Ablation.Copies, ask: String, hands: Int, budget: Int, engine: Boolean = false): ParityCase {
        val kit = kitOf(withheld)
        val cache = MapCache()
        val rows = if (engine) runBlocking { Ablation.engine(deck, copies, askOf(ask), kit, cache, hands = hands, budget = budget, workers = 1) }
        else listOfNotNull(runBlocking { Ablation.run(deck, card, copies, askOf(ask), kit, cache, hands = hands, budget = budget, workers = 1) })
        val v = Ablation.variant(deck, card, copies, kit)
        return ParityCase(
            name,
            buildJsonObject { put("op", "ablation"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("card", card); put("copies", copies.name); put("ask", ask); put("hands", hands); put("budget", budget); put("engine", engine) },
            buildJsonObject {
                put("variant", v?.let { buildJsonObject { put("main", ints(it.main)); put("extra", ints(it.extra)); put("keyAs", ints(it.keyAs.orEmpty())) } } ?: JsonNull)
                put("rows", buildJsonArray { rows.forEach { row -> add(buildJsonObject { put("card", row.card); put("worth", hex(row.worth)); put("bricks", ints(row.bricks.map { it.k })); put("comparison", comparisonEl(row.comparison)) }) } })
            },
        )
    }

    private fun ratioCase(name: String, deck: GoldfishDeck, withheld: Set<Int>, ask: String, hands: Int, budget: Int, most: Int, asked: List<RatioSearch.Swap>, against: List<Pair<Int, Double>>? = null, stop: Int? = null): ParityCase? {
        val kit = kitOf(withheld)
        val allowed = { c: Int -> if (c == FxRef.SCOUT) 2 else 3 }
        val swaps = RatioSearch.swaps(deck, kit, allowed, most)
        val admitted = RatioSearch.admit(asked + swaps.take(1), deck, kit, allowed, most = 3)
        var n = 0
        val result = runBlocking { RatioSearch.run(deck, swaps, askOf(ask), kit, MapCache(), holdOf(kit, against), hands = hands, budget = budget, workers = 1, stop = { stop != null && n++ >= stop }) }
        if (result.steps.any { s -> s.comparison?.let { shaky(it.paired) } == true }) return null
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "ratio"); put("deck", deckEl(deck)); put("withheld", ints(withheld.sorted())); put("ask", ask); put("hands", hands); put("budget", budget); put("most", most)
                put("asked", buildJsonArray { asked.forEach { s -> add(ints(listOf(s.add, s.cut))) } })
                against?.let { list -> put("against", buildJsonArray { list.forEach { (card, share) -> add(buildJsonArray { add(card); add(hex(share)) }) } }) }
                stop?.let { put("stop", it) }
            },
            buildJsonObject {
                put("swaps", strs(swaps.map { "${it.add}>${it.cut}" }))
                put("admitted", strs(admitted.swaps.map { "${it.add}>${it.cut}" }))
                put("refused", strs(admitted.refused.map { RatioSearch.refusedWords(it, ::nameOf) }))
                put("steps", buildJsonArray { result.steps.forEach { s -> add(buildJsonObject { put("swap", "${s.swap.add}>${s.swap.cut}"); put("complete", s.complete); put("refused", s.refused ?: "-"); put("comparison", s.comparison?.let(::comparisonEl) ?: JsonNull) }) } })
                put("calls", strs(result.calls.map { it.name }))
                put("better", strs(result.better.map { "${it.swap.add}>${it.swap.cut}" }))
                put("stopped", result.stopped)
                put("words", RatioSearch.words(result, ::nameOf))
            },
        )
    }

    /** Calls and words on made-up comparisons: p near a thousandth and a hundredth, a gain Holm does not keep. */
    private fun callsCase(): ParityCase? {
        val made = listOf(listOf(5, 0, 12, 7), listOf(5, 1, 12, 7), listOf(5, 2, 10, 7), listOf(5, 6, 2, 7), listOf(5, 0, 0, 7), null, listOf(3, 1, 1, 30), listOf(9, 14, 2, 4))
        val steps = made.mapIndexed { i, c ->
            RatioSearch.Step(
                RatioSearch.Swap(FxRef.LAMP, FxRef.SCOUT),
                c?.let { Comparison(Paired(both = it[0], onlyA = it[1], onlyB = it[2], neither = it[3]), emptyList(), false, i == 6, 0, 0, 0, 0, 0L, 0L) },
                if (c == null) "nothing differs" else null,
            )
        }
        if (steps.any { s -> s.comparison?.let { shaky(it.paired) } == true }) return null
        val holms = listOf(listOf(0.01, 0.04, 0.03, 0.005), listOf(0.001, 0.2), listOf(0.02, 0.02, 0.02), listOf(0.06), emptyList(), listOf(0.0125, 0.0166, 0.025, 0.05))
        return ParityCase(
            "calls on made-up comparisons",
            buildJsonObject {
                put("op", "calls")
                put("steps", buildJsonArray { made.forEach { c -> add(c?.let { ints(it) } ?: JsonNull) } })
                put("holm", buildJsonArray { holms.forEach { l -> add(strs(l.map(::hex))) } })
            },
            buildJsonObject {
                put("calls", strs(RatioSearch.calls(steps, steps.size + 2).map { it.name }))
                put("callsAll", strs(RatioSearch.calls(steps).map { it.name }))
                put("numbers", strs(steps.map(RatioSearch::numbers)))
                put("holm", buildJsonArray { holms.forEach { l -> add(buildJsonArray { ShootoutResults.holm(l, RatioSearch.ALPHA).forEach { add(it) } }) } })
            },
        )
    }

    private fun answersCase(): ParityCase {
        val r = FxRef
        val kit = kitOf(allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH))
        val setup = MapperSetup(bench("scouts"), true, 6, 4L, 80, 60)
        val (run, _) = Mapper.runHere(setup, kit, BoardLibrary())
        var n = 0
        val (stopped, _) = runBlocking { Mapper.run(setup, kit, BoardLibrary(), workers = 1, stop = { n++ >= 120 }) }
        return ParityCase(
            "a kept run's answers",
            buildJsonObject { put("op", "answers"); put("withheld", ints(allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH).sorted())) },
            buildJsonObject {
                for ((k, x) in listOf("run" to run, "stopped" to stopped)) {
                    put(k, buildJsonArray { listOf("any", "one", "two", "preset").forEach { a -> add(strs(VersionCompare.answers(x, askOf(a)).map { it?.name ?: "-" })) } })
                }
                put("asks", strs(listOf("any", "one", "two", "preset").map { askOf(it).name }))
            },
        )
    }

    private fun compare(): ParityLane = ParityLane(
        "mapper-compare",
        "core/duel/mapper/compare/Paired.kt, VersionCompare.kt (with Variants, CoverageGuard, MapCache), Ablation.kt, DeckCoverage.kt, FieldHold.kt, RatioSearch.kt; core/ai/meta/FieldProfile.kt (atLeast); core/shootout/bench/ShootoutResults.kt (holm)",
        buildList {
            addAll(pairedCases())
            val r = FxRef
            val scouts = bench("scouts")
            val small = allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH, r.WARD, r.VEIL)
            add(guardCase("a swap of two written cards", scouts, listOf(DeckChange(out = r.SCOUT, into = r.CALL)), small, emptySet()))
            add(guardCase("an unwritten card cut", scouts, listOf(DeckChange(out = r.KNIGHT, into = r.SCOUT)), small, emptySet()))
            add(guardCase("a hand trap for an engine card", scouts, listOf(DeckChange(out = r.LAMP, into = r.WARD)), small, emptySet()))
            add(guardCase("an engine card for a hand trap", scouts, listOf(DeckChange(out = r.WARD, into = r.LAMP, copies = 2)), small, emptySet()))
            add(guardCase("cuts and adds in both sections", scouts, listOf(DeckChange(out = r.BRIDGE, copies = 2), DeckChange(into = r.CALL), DeckChange(out = r.PAWN, into = r.BRIDGE)), small, setOf(r.BRIDGE)))
            add(guardCase("a cut past the copies", scouts, listOf(DeckChange(out = r.SCOUT, copies = 4)), small, emptySet()))
            add(guardCase("nothing differs", scouts, listOf(DeckChange(out = r.SCOUT, into = r.SCOUT)), small, emptySet()))
            add(guardCase("a blank for a card", scouts, listOf(DeckChange(out = r.KNIGHT, into = GoldfishKit.BLANK)), allBut(r.SCOUT, r.CALL), emptySet()))
            val pair = allBut(r.SCOUT, r.CALL, r.LAMP)
            add(compareCase("a scout for a call", Cmp(scouts, listOf(DeckChange(out = r.SCOUT, into = r.CALL)), pair, "any", true, 2L, 4, 8, 40, 3, false)))
            add(compareCase("a lamp cut, rechecked", Cmp(scouts, listOf(DeckChange(out = r.LAMP)), pair, "preset", true, 5L, 6, 6, 25, 4, true)))
            val field = Cmp(scouts, listOf(DeckChange(out = r.LAMP, into = r.SCOUT)), allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH, r.WARD), "one", true, 3L, 5, 10, 40, 1, false, listOf(r.WARD to 1.0, r.VEIL to 1.0))
            add(compareCase("against the field", field))
            // Stopped at the ask that would have let its last stress test run: the largest stop that runs fewer tests.
            val (asks, whole) = stopsOf(field)
            val tests = whole.stressedA + whole.stressedB
            if (tests > 0) {
                var lo = 0
                var hi = asks
                while (hi - lo > 1) {
                    val mid = (lo + hi) / 2
                    val cut = stopsOf(field.stoppedAt(mid)).second
                    if (cut.stressedA + cut.stressedB < tests) lo = mid else hi = mid
                }
                // That ask says stop once and never again: the test never runs, its hand is undecided, and the batch is kept.
                add(compareCase("against the field, one stress test skipped", field.stoppedAt(lo, once = true)))
            }
            add(compareCase("refused by the guard", Cmp(scouts, listOf(DeckChange(out = r.KNIGHT, into = r.SCOUT)), pair, "two", true, 1L, 4, 4, 40, 1, false)))
            add(holdCase())
            add(ablationCase("without the call", scouts, pair, r.CALL, Ablation.Copies.ALL, "any", 6, 40))
            add(ablationCase("without one lamp", scouts, pair, r.LAMP, Ablation.Copies.ONE, "preset", 6, 40))
            add(ablationCase("without a card the deck lacks", scouts, pair, r.COLOSSUS, Ablation.Copies.ONE, "any", 6, 40))
            add(ablationCase("every engine card", scouts, allBut(r.SCOUT, r.CALL), 0, Ablation.Copies.ONE, "any", 4, 30, engine = true))
            // Two engine cards a copy short of three, so there are swaps to ask.
            val room = Variants.apply(scouts, listOf(DeckChange(out = r.LAMP, into = r.COLOSSUS), DeckChange(out = r.CALL, into = r.COLOSSUS))) { false }!!
            val asked = listOf(
                RatioSearch.Swap(r.SCOUT, r.SCOUT), RatioSearch.Swap(r.WARD, r.CALL), RatioSearch.Swap(r.CALL, r.WARD), RatioSearch.Swap(r.LAMP, r.PAWN), RatioSearch.Swap(r.SCOUT, r.LAMP),
                RatioSearch.Swap(r.LAMP, r.SCOUT), RatioSearch.Swap(r.CALL, r.SCOUT), RatioSearch.Swap(r.LAMP, r.CALL), RatioSearch.Swap(r.LAMP, r.SCOUT), RatioSearch.Swap(r.CALL, r.LAMP),
            )
            listOfNotNull(
                ratioCase("the ratios", scouts, pair, "any", 6, 40, 4, asked.take(5)),
                ratioCase("the ratios with room", room, pair, "any", 5, 30, 4, asked),
                ratioCase("the ratios against the field", room, allBut(r.SCOUT, r.CALL, r.LAMP, r.WARD), "one", 5, 30, 2, emptyList(), against = listOf(r.WARD to 1.0)),
            ).forEach { add(it) }
            // Stopped part of the way: past its first swap, before its last.
            listOf(150, 300, 600, 1200, 2400).asSequence().mapNotNull { ratioCase("the ratios stopped", room, pair, "any", 5, 30, 4, emptyList(), stop = it) }
                .firstOrNull { c -> (c.expect as JsonObject)["steps"].let { it is JsonArray && it.size >= 2 } && (c.expect as JsonObject)["stopped"] == JsonPrimitive(true) }
                ?.let { add(it) }
            callsCase()?.let { add(it) }
            add(answersCase())
        },
    )

    // ---- mapper-puzzle -----------------------------------------------------------------------------------------

    private fun goalEl(g: BoardGoal): JsonObject = buildJsonObject {
        when (g) {
            is BoardGoal.TheirLp -> { put("kind", "their-lp"); put("n", g.atMost) }
            is BoardGoal.YourLp -> { put("kind", "your-lp"); put("n", g.atLeast) }
            BoardGoal.TheirFieldClear -> put("kind", "their-field-clear")
            is BoardGoal.TheirMonsters -> { put("kind", "their-monsters"); put("n", g.atMost) }
            is BoardGoal.TheirAnswers -> { put("kind", "their-answers"); put("n", g.atMost) }
            is BoardGoal.Interruptions -> { put("kind", "interruptions"); put("n", g.atLeast) }
            is BoardGoal.Negates -> { put("kind", "negates"); put("n", g.atLeast) }
            is BoardGoal.Bodies -> { put("kind", "bodies"); put("n", g.atLeast) }
            is BoardGoal.Control -> { put("kind", "control"); put("n", g.code) }
            is BoardGoal.All -> { put("kind", "all"); put("all", buildJsonArray { g.all.forEach { add(goalEl(it)) } }) }
        }
    }

    private val goals: List<BoardGoal> by lazy {
        val r = FxRef
        listOf(
            BoardGoal.TheirLp(0), BoardGoal.TheirLp(5000), BoardGoal.YourLp(8000), BoardGoal.YourLp(9000), BoardGoal.TheirFieldClear,
            BoardGoal.TheirMonsters(1), BoardGoal.TheirMonsters(0), BoardGoal.TheirAnswers(0), BoardGoal.TheirAnswers(2), BoardGoal.Interruptions(1),
            BoardGoal.Negates(1), BoardGoal.Bodies(2), BoardGoal.Bodies(1), BoardGoal.Control(r.KNIGHT), BoardGoal.Control(r.SCOUT_ALT),
            BoardGoal.All(listOf(BoardGoal.Bodies(1), BoardGoal.TheirLp(8000))), BoardGoal.All(emptyList()),
        )
    }

    private fun goalsCase(name: String, g: DuelGame): ParityCase {
        val kit = Bench.kit
        val t = FxTable(g.state, FxFold.fold(g.header, g.played, kit.book, kit.facts, g.state), kit.book, kit.facts, g.header.seed)
        return ParityCase(
            name,
            buildJsonObject { put("op", "goals"); put("record", recordOf(g)); put("goals", buildJsonArray { goals.forEach { add(goalEl(it)) } }) },
            buildJsonObject {
                for (seat in 0..1) {
                    put("seat $seat", strs(goals.map { goal -> "${goal.met(t, seat)}:${goal.read(t, seat)}:${hex(GoalValue(goal).of(t, seat))}:${hex(GoalValue(goal).of(t, seat, t.state.seats[0].hand.take(1).toSet()))}" }))
                }
                put("words", strs(goals.map { it.words(::nameOf) }))
                put("met", strs(listOf(0.0, GoalValue.MET - GoalValue.TIE, GoalValue.MET - GoalValue.TIE - 1.0, TurnValue.WIN, GoalValue.MET).map { "${GoalValue.met(it)}" }))
            },
        )
    }

    private fun puzzleOf(g: DuelGame, knows: String, goal: BoardGoal, title: String): MapPuzzle? = MapPuzzles.of(g, knows, goal, "p-1", title, "The duel in play", 5L)

    private fun refusalCase(name: String, g: DuelGame): ParityCase = ParityCase(
        name,
        buildJsonObject { put("op", "refusal"); put("record", recordOf(g)) },
        buildJsonObject {
            put("refusal", MapPuzzles.refusal(g) ?: "-")
            val p = puzzleOf(g, DuelBrief.SELF, BoardGoal.TheirLp(0), "  ")
            put("puzzle", p?.let { JsonPrimitive("${it.title}:${it.seat}:${it.record.entries.size}:${it.record.cursor}:${it.record.name}") } ?: JsonNull)
            put("position", p?.let { JsonPrimitive(MapPuzzles.position(it)) } ?: JsonNull)
            put("solveRefusal", p?.let { JsonPrimitive(PuzzleSolve.refusal(it) ?: "-") } ?: JsonNull)
        },
    )

    private fun solveCase(name: String, g: DuelGame, knows: String, goal: BoardGoal, budget: Int): ParityCase {
        val kit = Bench.kit
        val p = puzzleOf(g, knows, goal, "A made-up puzzle")!!
        val s = PuzzleSolve.solve(p, kit, budget)
        val a = s?.let { PuzzleSolve.answer(it, kit, ::nameOf, 9L) }
        val fork = PuzzleSolve.position(p)
        return ParityCase(
            name,
            buildJsonObject { put("op", "solve"); put("record", recordOf(g)); put("knows", knows); put("goal", goalEl(goal)); put("budget", budget) },
            buildJsonObject {
                put("puzzle", "${p.title}:${p.seat}:${p.knows}:${p.record.entries.size}")
                put("cards", ints(MapPuzzles.cards(p).sorted()))
                put("position", MapPuzzles.position(p))
                put("fork", fork?.let { JsonPrimitive(keyText(TableKey(FxTable(it.state, FxFold.fold(it.header, it.played, kit.book, kit.facts, it.state), kit.book, kit.facts, it.header.seed), false).key())) } ?: JsonNull)
                put("verdict", s?.verdict?.name ?: "-")
                put("value", s?.let { JsonPrimitive(hex(it.turn.result.value)) } ?: JsonNull)
                put("steps", s?.let { strs(it.turn.result.steps.map(::turnStep)) } ?: JsonArray(emptyList()))
                put("problem", s?.turn?.problem ?: "-")
                put("game", s?.let { JsonPrimitive(it.turn.game.played.size.toString() + ":" + keyText(TableKey(FxTable(it.turn.game.state, FxFold.fold(it.turn.game.header, it.turn.game.played, kit.book, kit.facts, it.turn.game.state), kit.book, kit.facts, it.turn.game.header.seed), false).key())) } ?: JsonNull)
                put("answer", a?.let { buildJsonObject { put("verdict", it.verdict); put("line", strs(it.line)); put("read", it.read); put("moves", it.moves); put("positions", it.positions); put("complete", it.complete); put("effects", it.effects) } } ?: JsonNull)
                put("words", a?.let { JsonPrimitive(PuzzleSolve.words(it)) } ?: JsonNull)
                put("stale", a?.let { JsonPrimitive(PuzzleSolve.stale(p, it, kit)) } ?: JsonNull)
                put("staleOther", a?.let { JsonPrimitive(PuzzleSolve.stale(p, it, kitOf(setOf(FxRef.KNIGHT, FxRef.CALL)))) } ?: JsonNull)
                put("assumes", PuzzleSolve.assumes(p))
                put("goalWords", p.goal.words(::nameOf))
                put("forkSeed", fork?.let { JsonPrimitive(it.header.seed) } ?: JsonNull)
            },
        )
    }

    private fun turnStep(s: TurnStep): String = when (s) {
        is TurnStep.Move -> "M${s.seat}:${mv(s.move)}:${answers(s.answers)}:${s.card ?: "-"}"
        is TurnStep.Sets -> "S" + s.uids.joinToString(",")
        is TurnStep.Attack -> "A${s.step.attack.attacker}>${s.step.attack.target ?: "d"}:${s.step.actions.size}"
    }

    private fun puzzle(): ParityLane = ParityLane(
        "mapper-puzzle",
        "core/duel/mapper/puzzle/MapPuzzle.kt, BoardGoal.kt (with GoalValue, BoardGoals), PuzzleSolve.kt; core/duel/search/TurnSolve.kt, TurnLine.kt (words)",
        buildList {
            val r = FxRef
            val pawns = List(5) { r.PAWN }
            val attack = position(
                FxRef.Side(hand = listOf(r.CALL, r.FLASH), field = listOf(slot(r.KNIGHT, 0), slot(r.PAWN, 1)), deck = listOf(r.SCOUT, r.LAMP, r.PAWN, r.PAWN)),
                FxRef.Side(hand = listOf(r.WARD), field = listOf(slot(r.WARDEN, 0)), deck = pawns), 3, 0, DuelPhase.MAIN1,
            )
            val quiet = position(
                FxRef.Side(hand = listOf(r.PAWN), deck = pawns),
                FxRef.Side(field = listOf(slot(r.COLOSSUS, 0), slot(r.SNARE, 0, CardPosition.FACE_DOWN_DEF, ZoneKind.SPELL)), deck = pawns), 3, 0, DuelPhase.MAIN1,
            )
            val second = position(
                FxRef.Side(hand = listOf(r.SCOUT, r.WARD), field = listOf(slot(r.LAMP, 2)), deck = listOf(r.SCOUT, r.PAWN, r.LAMP)),
                FxRef.Side(hand = listOf(r.VEIL), field = listOf(slot(r.KNIGHT, 1), slot(r.PAWN, 3, CardPosition.FACE_DOWN_DEF)), deck = pawns), 4, 1, DuelPhase.MAIN2,
            )
            add(goalsCase("goals on an attack", attack))
            add(goalsCase("goals on a quiet table", quiet))
            add(goalsCase("goals on their turn", second))
            // Their LP taken past zero: a won table's value held under a met goal's tie, and a lost one never meeting it.
            val won = position(FxRef.Side(field = listOf(slot(r.SCOUT, 0), slot(r.KNIGHT, 1, CardPosition.FACE_DOWN_DEF)), deck = pawns), FxRef.Side(deck = pawns), 3, 0, DuelPhase.MAIN1)
            add(goalsCase("goals on a duel won", reread(won.act(listOf(DuelAction.Lp(1, -9000)), 0).game)))
            add(ParityCase("the goals by name", buildJsonObject { put("op", "names") }, buildJsonObject {
                put("kinds", strs(BoardGoals.kinds.map { "${it.key}:${it.words}:${it.counted}" }))
                put("of", buildJsonArray {
                    for ((k, n, c) in listOf(Triple("lethal", 1, null), Triple(" Clear ", 3, null), Triple("NO-ANSWERS", 0, null), Triple("interruptions", 0, null), Triple("negates", 12, null), Triple("bodies", 4, null), Triple("control", 1, r.SCOUT), Triple("control", 1, null), Triple("nothing", 1, null))) {
                        add(BoardGoals.of(k, n, c)?.let { goalEl(it) } ?: JsonNull)
                    }
                })
                put("safe", strs(listOf("p-1", "a b/c", "", "\u00dcn\u00efcode_ok", "....").map { MapPuzzles.safe(it) + "=" + MapPuzzles.path(it) }))
            }))
            add(refusalCase("a puzzle of an attack", attack))
            add(refusalCase("a puzzle in the Battle Phase", position(FxRef.Side(field = listOf(slot(r.KNIGHT, 0)), deck = pawns), FxRef.Side(deck = pawns), 3, 0, DuelPhase.BATTLE)))
            add(refusalCase("a puzzle of a duel over", position(FxRef.Side(field = listOf(slot(r.KNIGHT, 0)), deck = pawns), FxRef.Side(deck = pawns), 3, 0, DuelPhase.MAIN1).let { g ->
                reread(g.act(listOf(DuelAction.Lp(1, -8000)), 0).game)
            }))
            add(refusalCase("a puzzle on their turn", second))
            add(solveCase("lethal is not there", attack, DuelBrief.SELF, BoardGoal.TheirLp(0), 400))
            add(solveCase("leave them at 5000", attack, DuelBrief.SELF, BoardGoal.TheirLp(5000), 400))
            add(solveCase("clear their field, seen whole", attack, DuelBrief.FULL, BoardGoal.TheirFieldClear, 400))
            add(solveCase("bodies, cut short", attack, DuelBrief.SELF, BoardGoal.Bodies(4), 40))
            add(solveCase("a quiet table, no solution", quiet, DuelBrief.SELF, BoardGoal.Bodies(2), 400))
            add(solveCase("a quiet table, seen whole", quiet, DuelBrief.FULL, BoardGoal.All(listOf(BoardGoal.Bodies(1), BoardGoal.YourLp(8000))), 400))
            add(solveCase("their turn, control a knight", second, DuelBrief.SELF, BoardGoal.Control(r.SCOUT), 300))
            add(solveCase("a quiet table, a body by your own eyes", quiet, DuelBrief.SELF, BoardGoal.Bodies(1), 300))
            val open = position(FxRef.Side(hand = listOf(r.LAMP), field = listOf(slot(r.KNIGHT, 0), slot(r.PAWN, 1)), deck = pawns), FxRef.Side(deck = pawns), 3, 0, DuelPhase.MAIN1)
            add(solveCase("an open field, leave them at 5000", open, DuelBrief.SELF, BoardGoal.TheirLp(5000), 300))
            add(solveCase("an open field, all of it", open, DuelBrief.FULL, BoardGoal.All(listOf(BoardGoal.TheirLp(5000), BoardGoal.Control(r.KNIGHT), BoardGoal.YourLp(1000))), 300))
            add(puzzleConstantsCase())
            addAll(ParityStir.made("mapper-puzzle", 8) { i, s ->
                val g = reread(ParityEffects.strewn(s, "strewn $i").make().first)
                val asked = listOf(BoardGoal.TheirLp(0), BoardGoal.TheirLp(5000), BoardGoal.TheirFieldClear, BoardGoal.Bodies(2 + s.below(3)), BoardGoal.All(listOf(BoardGoal.Bodies(1), BoardGoal.YourLp(8000))))
                val goal = asked[s.below(asked.size)]
                val knows = if (s.below(2) == 0) DuelBrief.SELF else DuelBrief.FULL
                listOf(goalsCase("goals on a table strewn $i", g), refusalCase("a puzzle of a table strewn $i", g)) +
                    (if (MapPuzzles.refusal(g) == null) listOf(solveCase("a table strewn $i solved", g, knows, goal, 100 + s.below(200))) else emptyList())
            })
        },
    )

    /** The puzzles' constants, each as Kotlin declares it. */
    private fun puzzleConstantsCase(): ParityCase = ParityCase(
        "the puzzles' constants",
        buildJsonObject { put("op", "constants") },
        buildJsonObject {
            put("ints", ints(listOf(MapPuzzle.VERSION, PuzzleSolve.BUDGET)))
            put("texts", strs(listOf(MapPuzzles.FOLDER, PuzzleSolve.ASSUMES, PuzzleSolve.HIDDEN, TurnSolve.ASSUMES, TurnSolve.ASSUMES_SEEN)))
            put("seats", ints(MapPuzzles.SEATS.toList()))
        },
    )

    // ---- mapper-view -------------------------------------------------------------------------------------------

    /** A made-up run over [lib]'s kinds of board: each part a few of them, some parts incomplete, one hand never mapped. */
    private fun madeRun(r: SplitMix, lib: BoardLibrary): MapperRun {
        val traits = lib.boards.map { it.traits.copy(through = emptyMap()) }.distinct()
        val parts = List(1 + r.below(5)) {
            RunPart(listOf(FxRef.SCOUT), emptyList(), 1 + r.below(4), List(r.below(3)) { r.below(traits.size.coerceAtLeast(1)) }.distinct().sorted().filter { it < traits.size }, r.below(4) != 0, r.below(90))
        }
        return MapperRun(deck = lib.deck, library = lib.library, hands = parts.sumOf { it.hands }, seed = 3L, traits = traits, parts = parts, dealt = parts.indices.toList() + (-1), moves = 1234L)
    }

    private fun runIn(run: MapperRun): JsonObject = buildJsonObject {
        put("deck", run.deck); put("library", run.library); put("hands", run.hands); put("seed", run.seed); put("moves", run.moves); put("first", run.first); put("stopped", run.stopped)
        put("traits", buildJsonArray { run.traits.forEach { add(traitsEl(it)) } })
        put("parts", buildJsonArray { run.parts.forEach { p -> add(buildJsonObject { put("cards", ints(p.cards)); put("hands", p.hands); put("ends", ints(p.ends)); put("complete", p.complete); put("moves", p.moves) }) } })
        put("dealt", ints(run.dealt)); put("added", strs(run.added))
    }

    private fun shareOf(e: BoardEntry): Double? = (e.key.hashCode() and 7).let { if (it == 0) null else (it - 1) / 6.0 * (if (e.key[0] < '8') 0.1 else 1.0) }

    private fun viewCase(name: String, seed: Long, damaged: Boolean = false): ParityCase {
        val r = SplitMix(seed)
        val lib = madeLibrary(r, 3 + r.below(9))
        // A damaged file's hands name boards it does not hold.
        val run = madeRun(r, lib).let { m -> if (damaged) m.copy(parts = m.parts.map { it.copy(ends = it.ends + listOf(99, -1)) }) else m }
        val asks = MapperView.ASKS + listOf(presets[2], presets[4], BoardPreset(id = "made-up", weights = linkedMapOf("hand" to -2.0, "interruptions" to 1.0)))
        return ParityCase(
            name,
            buildJsonObject { put("op", "view"); put("library", libIn(lib)); put("run", runIn(run)); put("presets", buildJsonArray { asks.forEach { add(presetEl(it)) } }) },
            buildJsonObject {
                put("asks", buildJsonArray {
                    asks.forEach { p ->
                        val ranked = BoardQuery.rank(lib.boards, p)
                        add(buildJsonObject {
                            for (o in MapperView.Order.entries) {
                                val ordered = MapperView.order(ranked, o, ::shareOf)
                                put(o.name, strs(ordered.map { it.entry.key }))
                                put("${o.name} sections", strs(MapperView.sections(ordered, o, p.weights, share = ::shareOf).map { s -> "${s.title}=${s.boards.size}" }))
                                put("${o.name} coarse", strs(MapperView.sections(ordered, o, p.weights, coarse = true, share = ::shareOf).map { s -> "${s.title}=${s.boards.size}" }))
                            }
                            put("leads", strs(ranked.map { x -> MapperView.leads(x.entry.traits, p.weights).joinToString(";") { "${it.head}=${it.value}:${it.asked}" } + "|" + MapperView.rest(x.entry.traits, MapperView.leads(x.entry.traits, p.weights, 2), ::nameOf) }))
                            put("versus", strs(ranked.map { x -> MapperView.versus(x.entry.traits, ranked.first().entry.traits, p.weights).joinToString(";") }))
                            put("askOf", MapperView.askOf(p.weights)?.id ?: "-")
                            put("share", run.share(p).let { "${it.hits}/${it.of}" })
                            put("report", MapperReport.library(lib, run, p, 3, ::nameOf))
                            put("query", MapperReport.query(p, ::nameOf))
                        })
                    }
                })
                put("boards", strs(lib.boards.map { MapperReport.board(it, if (it.run % 2 == 0) run else null, ::nameOf) }))
                put("shortest", strs(lib.boards.map { e -> "${MapperView.shortest(e) ?: "-"}:${e.lines.map { MapperView.moves(it) }}" }))
                put("pct", strs(lib.boards.map { shareOf(it)?.let { s -> MapperView.pct(s) + "|" + MapperView.often(s) } ?: MapperView.often(null) }))
                put("lines", strs(lib.boards.flatMap { e -> e.lines.map { l -> MapperLines.draft(e, l, ::nameOf)?.let { d -> "${d.title}|${d.body}|${d.needs}|${d.steps!!.joinToString(";") { "${it.card}>${it.action}" }}|${d.endBoard}|${d.going}|${d.sources!!.joinToString(";") { "${it.ref}>${it.note}" }}|${d.confidence}" } ?: "-" } }))
                put("refs", strs(lib.boards.map { MapperLines.ref(it.key, it.run % 2 == 0) }))
                // The proof a taught line carries, of the entry as the playbook keeps it, on a print of its own and on the line's.
                put("proofs", strs(lib.boards.flatMap { e -> e.lines.mapNotNull { l -> MapperLines.draft(e, l, ::nameOf)?.let { l to it } } }.mapNotNull { (l, d) ->
                    PlaybookEdits.add(Playbook("example"), listOf(d), 5L).book.entries.firstOrNull()?.let { p ->
                        MapperLines.check(p, l, "scripts", 7L, "print").let { c -> "${c.tool}|${c.at}|${c.seed}|${c.note}|${c.entry}|${c.deck}|${c.library}|${c.first}|${c.cards}" }
                    }
                }))
                put("runWords", MapperReport.run(run))
                // Every board a starter's end, in the library's order and the other way: the best of equals is the first.
                val keys = lib.boards.map { it.key }
                val rows = listOf(StarterTable.Row(listOf(FxRef.SCOUT), keys, odds = 0.25), StarterTable.Row(listOf(FxRef.LAMP), keys.reversed(), odds = 0.5))
                put("starters", MapperReport.starters(StarterRun(rows = rows, first = lib.first), lib, null, ::nameOf))
                put("manyStarters", MapperReport.board(lib.boards.first().copy(starters = List(8) { listOf(FxRef.SCOUT + it) }), null, ::nameOf))
                // A twin of the first board with one more body: equal where the starters' best is chosen, said apart.
                val first = lib.boards.first()
                val tied = lib.copy(boards = lib.boards + first.copy(key = "twin", traits = first.traits.copy(bodies = first.traits.bodies + 1)))
                put("tied", MapperReport.starters(StarterRun(rows = listOf(StarterTable.Row(listOf(FxRef.SCOUT), listOf(first.key, "twin"), odds = 0.25)), first = lib.first), tied, null, ::nameOf))
            },
        )
    }

    private fun momentCase(): ParityCase = ParityCase(
        "moments, densities and orders",
        buildJsonObject { put("op", "moment") },
        buildJsonObject {
            put("moments", strs((0 until 32).map { i -> MapperView.moment(i and 1 != 0, i and 2 != 0, i and 4 != 0, if (i and 8 != 0) 3 else 0, i and 16 != 0).name }))
            put("densities", strs(MapperView.Density.entries.map { "${it.words}:${it.denser().name}:${it.looser().name}" }))
            put("auto", strs(listOf(0, 39, 40, 41, 100).flatMap { n -> listOf(true, false).map { MapperView.autoDensity(n, it).name } }))
            put("autoOverview", MapperView.AUTO_OVERVIEW)
            put("orders", strs(MapperView.Order.entries.map { "${it.words}:${it.help}" }))
            put("labels", strs(listOf("interruptions", "negates", "removal", "bodies", "set", "hand", "gy", "banished", "handInterruptions", "through:${FxRef.WARD}+${FxRef.VEIL}", "through:x", "other").flatMap { h -> listOf(0, 1, 2).map { n -> MapperView.unit(h, n, ::nameOf) + "|" + MapperView.label(h, n) } }))
            put("shorts", strs(listOf("interruptions", "negates", "removal", "bodies", "set", "hand", "gy", "banished", "handInterruptions", "through:${FxRef.WARD}+${FxRef.VEIL}", "through:x", "other").map { h -> MapperWords.short(h) + "|" + MapperWords.short(h, ::nameOf) }))
            put("pct", strs(listOf(0.0, 0.0004, 0.05, 0.0999, 0.1, 0.287, 1.0).map { MapperView.pct(it) + "|" + MapperView.often(it) }))
            put("asks", strs(MapperView.ASKS.map { "${it.id}:${it.name}:${it.weights.entries.joinToString(",") { e -> "${e.key}=${hex(e.value)}" }}" }))
            put("askOf", strs(listOf(mapOf("interruptions" to 1.0), mapOf("interruptions" to 1.0, "hand" to 1.0), mapOf("hand" to 1.0, "interruptions" to 1.0, "gy" to 0.0), mapOf("interruptions" to 2.0)).map { MapperView.askOf(it)?.id ?: "-" }))
        },
    )

    private fun reportRunCase(): ParityCase {
        val r = FxRef
        val kit = kitOf(allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH))
        val scouts = bench("scouts")
        val (run, lib) = Mapper.runHere(MapperSetup(scouts, true, 4, 2L, 60, 60), kit, BoardLibrary())
        val table = StarterTable.run(scouts.main, scouts.extra, kit, lib, first = true, seed = 3L, budget = 40, at = 1L)
        val sr = StarterRun(rows = table.rows, first = true, stopped = true)
        return ParityCase(
            "the report on a run and its starters",
            buildJsonObject { put("op", "report"); put("withheld", ints(allBut(r.SCOUT, r.CALL, r.LAMP, r.FLASH).sorted())) },
            buildJsonObject {
                put("run", MapperReport.run(run.copy(ms = 0L)))
                put("library", MapperReport.library(table.library, run, BoardPreset.DEFAULT, 4, ::nameOf))
                put("other", MapperReport.library(table.library, run.copy(deck = "elsewhere"), BoardPreset(filters = listOf(BoardFilter("bodies", 1.0, 3.0))), 2, ::nameOf))
                put("empty", MapperReport.library(BoardLibrary(first = false), null, BoardPreset.DEFAULT, 4, ::nameOf))
                put("starters", MapperReport.starters(sr, table.library, null, ::nameOf))
                put("starter", MapperReport.starters(sr.copy(stopped = false, first = false), table.library, r.CALL, ::nameOf))
            },
        )
    }

    private fun view(): ParityLane = ParityLane(
        "mapper-view",
        "core/duel/mapper/MapperView.kt, MapperReport.kt, MapperLines.kt (ref, draft); core/duel/mapper/MapperWords.kt",
        buildList {
            add(momentCase())
            for (i in 0 until 10) add(viewCase("the view $i", 1500L + i))
            for (i in 0 until 4) add(viewCase("the view of a damaged run $i", 1550L + i, damaged = true))
            add(reportRunCase())
        },
    )

    // ---- the gate at the app's own budgets (MapperTraceTest, `cargo xtask mapper-gate`) ----------------------------
    //
    // The lanes' own cases, made at the budgets the app runs with instead of a few hundred engine moves: each is answered by
    // the lane's runner, so the gate holds the same fields the lane does. Every card is written (nothing withheld), as
    // the bench plays.

    /** [c] as its lane writes it: an answer past [MOST_NODES] nodes packed. */
    internal fun packedCase(c: ParityCase): ParityCase = ParityCase(c.name, c.input, packed(c.expect), c.note)

    /** `mapper-run`'s run: bench deck [id], [hands] hands dealt from [seed] going first, each mapped at [budget], into an empty library. */
    internal fun gateRun(id: String, hands: Int, seed: Long, budget: Int): ParityCase =
        runCase("$id, $hands hands from seed $seed at $budget moves", listOf(Setup(bench(id), emptySet(), true, hands, seed, budget, MapSearch.DEFAULT_DEPTH)))

    /**
     * `mapper-stress`'s run: bench deck [id]'s starter table at [starterBudget] (pairs too when [pairs]), then [set] against its
     * first [boards] boards and every starter at [budget].
     */
    internal fun gateStress(id: String, set: List<Int>, starterBudget: Int, boards: Int, budget: Int, pairs: Boolean): ParityCase =
        stressRunCase("$id through ${set.joinToString("+")}", bench(id), emptySet(), StressSet(set), starterBudget, boards, budget, pairs = pairs)

    /** `mapper-puzzle`'s solve: [goal] from [position] (the [table] named), as the seat whose turn it is sees it, at [budget]. */
    internal fun gateSolve(table: String, position: DuelGame, goal: BoardGoal, budget: Int): ParityCase =
        solveCase("$table, ${goal.words(::nameOf)}", reread(position), DuelBrief.SELF, goal, budget)
}

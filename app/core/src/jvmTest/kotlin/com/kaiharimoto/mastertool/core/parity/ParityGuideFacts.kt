package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.mastertool.core.ai.report.book.Lookups
import com.kaiharimoto.mastertool.core.ai.report.book.caption
import com.kaiharimoto.mastertool.core.ai.report.book.deckRows
import com.kaiharimoto.mastertool.core.ai.report.book.guideGroupColumns
import com.kaiharimoto.mastertool.core.ai.report.book.guideOverviewBands
import com.kaiharimoto.mastertool.core.ai.report.book.guideOverviewColumns
import com.kaiharimoto.mastertool.core.ai.report.book.hasGuideLayout
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.said
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.2, `guide-facts`: the numbers a guide draws (`GuideFacts`: whole hands, shares, derivations written out, sample hands
 * dealt from a seed, the printed rows of the deck), the tables worked out from it (`Lookups`) and the cover's line
 * (`KeyTagline`). A double is its bits. The one real card the app's own words name is held by a digest (`ParityGuide.said`),
 * and is `@card` in an input.
 */
internal object ParityGuideFacts {
    fun lanes(): List<ParityLane> = listOf(facts())

    private fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun counted(c: GuideFacts.Counted): JsonArray = buildJsonArray { add(JsonPrimitive(c.favourable)); add(JsonPrimitive(c.total)); add(ParityJson.double(c.p)) }

    private fun many(cs: List<Pair<Int, GuideFacts.Counted>>): JsonArray = buildJsonArray { cs.forEach { (n, c) -> add(buildJsonArray { add(JsonPrimitive(n)); add(counted(c)) }) } }

    private fun pairs(xs: List<Pair<String, Int>>): JsonArray = buildJsonArray { xs.forEach { (n, k) -> add(buildJsonArray { add(JsonPrimitive(n)); add(JsonPrimitive(k)) }) } }

    private fun factsJson(f: GuideFacts): JsonObject = buildJsonObject {
        put("deck", f.deckSize)
        put("roles", buildJsonArray { f.roles.forEach { r -> add(buildJsonArray { add(JsonPrimitive(r.name)); add(JsonPrimitive(r.count)); add(JsonPrimitive(r.fill.name)) }) } })
        put("cells", ints(f.cells))
        put("odds", buildJsonArray { listOf(f.startFirst, f.startSecond, f.brick).forEach { add(ParityJson.double(it)) } })
        put("hands", buildJsonArray { f.hands.forEach { h -> add(buildJsonObject { put("cards", strs(h.cards)); put("verdict", h.verdict.label); put("starter", opt(h.starter)) }) } })
        put("sides", buildJsonArray { f.sides.forEach { s -> add(buildJsonObject { put("matchup", s.matchup); put("ins", pairs(s.ins)); put("outs", pairs(s.outs)); put("moved", s.moved) }) } })
    }

    private fun role(name: String, vararg cards: Pair<String, Int>) = ReaderGuide.Role(name, cards.map { (c, n) -> ReaderGuide.RoleCard(c, copies = n) })

    private val roles = listOf(
        role("Starters", "Alpha Wisp" to 3, "Bravo Wisp" to 3, "Charlie Imp" to 1), role("Payoffs", "Delta Ox" to 2, "Golf Myth" to 2, "alpha wisp" to 3),
        role("Going Second", "Hotel Shade" to 3), role("Tech", "Echo Gem" to 3), role("Traps", "Foxtrot Snare" to 3), role("Rest", "Nameless" to 0),
    )
    private val deck = List(3) { "Alpha Wisp" } + List(3) { "BRAVO WISP" } + "Charlie Imp" + List(2) { "Delta Ox" } + List(2) { "Golf Myth" } + List(3) { "Hotel Shade" } + List(3) { "Echo Gem" } + List(3) { "Foxtrot Snare" } + List(20) { "Stranger ${it % 7}" }

    private fun bookJson(rs: List<ReaderGuide.Role>): String = GuideBook.write(GuideBook("T", roles = rs))

    private fun factsOf(cases: MutableList<ParityCase>) {
        val sides = listOf(
            ReaderGuide.Side("Made-up Aggro", listOf("Delta Ox", "Hotel Shade", "Delta Ox"), listOf("Echo Gem", "Echo Gem", "Alpha Wisp")), ReaderGuide.Side("Nothing"),
        )
        fun of(name: String, rs: List<ReaderGuide.Role>, d: List<String>?, ss: List<ReaderGuide.Side> = emptyList(), seed: Long = 711878) {
            cases += ParityCase("facts $name", buildJsonObject {
                put("op", "of"); put("guide", ReaderGuide.write(ReaderGuide("D", pitch = "P", roles = rs, siding = ss))); put("deck", d?.let { strs(it) } ?: JsonNull); put("seed", seed)
            }, factsJson(if (d == null) GuideFacts.of(ReaderGuide("D", pitch = "P", roles = rs, siding = ss), seed) else GuideFacts.of(rs, d, ss, seed)))
        }
        of("by the roles", roles, null, sides)
        of("by the deck", roles, deck)
        for (seed in listOf(0L, 1L, -5L, 4_294_967_297L)) of("seed $seed", roles, deck, seed = seed)
        of("a deck in its own order", roles, deck.reversed())
        of("nothing", emptyList(), null)
        of("no roles", emptyList(), deck)
        of("no deck", roles, emptyList())
        of("four cards", listOf(role("Starters", "Alpha Wisp" to 4)), null)
        of("five cards", listOf(role("Starters", "Alpha Wisp" to 1), role("For the second turn", "Bravo Wisp" to 4)), null)
        of("no starter", listOf(role("Starters"), role("second", "Bravo Wisp" to 6), role("c", "Delta Ox" to 6)), null)
        of("second is first", listOf(role("Second", "Bravo Wisp" to 3), role("c", "Delta Ox" to 6)), null)
        of("starters only", listOf(role("Starters", "Alpha Wisp" to 6)), null)
    }

    private fun arithmetic(cases: MutableList<ParityCase>) {
        val asked = listOf(-1 to 0, 0 to 0, 5 to -1, 5 to 6, 5 to 0, 5 to 5, 40 to 5, 40 to 35, 60 to 10, 60 to 30, 61 to 30, 66 to 33, 70 to 35, 100 to 50, 28 to 5)
        cases += ParityCase("choose", buildJsonObject { put("op", "choose"); put("asked", buildJsonArray { asked.forEach { (n, k) -> add(ints(listOf(n, k))) } }) }, buildJsonArray { asked.forEach { (n, k) -> add(JsonPrimitive(GuideFacts.choose(n, k))) } })
        val hands = listOf(listOf(12, 40, 5, 1), listOf(12, 40, 6, 2), listOf(3, 40, 5, 0), listOf(0, 40, 5, 1), listOf(1, 41, 7, 1), listOf(40, 40, 5, 5), listOf(41, 40, 5, 1), listOf(5, 5, 5, 3), listOf(5, 4, 5, 1), listOf(3, 0, 5, 1), listOf(9, 60, 10, 4), listOf(3, 40, 5, -2), listOf(2, 40, 5, 3), listOf(38, 40, 5, 1))
        for (h in hands) {
            val (c, d, n, k) = h
            cases += ParityCase("hands $h", buildJsonObject { put("op", "hands"); put("asked", ints(h)) }, buildJsonObject {
                put("exactly", counted(GuideFacts.exactly(k, c, d, n))); put("atLeast", counted(GuideFacts.atLeast(k, c, d, n))); put("none", counted(GuideFacts.none(c, d, n)))
                put("distribution", buildJsonArray { GuideFacts.distribution(c, d, n).forEach { add(counted(it)) } })
                put("sensitivity", many(GuideFacts.sensitivity(c, d, n))); put("byHand", many(GuideFacts.byHand(c, d))); put("byHandFrom", many(GuideFacts.byHand(c, d, k, n)))
                put("both", counted(GuideFacts.both(c, k + 2, d, n))); put("odds", ParityJson.double(GuideFacts.odds(c, d, n))); put("atLeastOne", ParityJson.double(GuideFacts.atLeastOne(c, d, n)))
            })
        }
        val needs = listOf(listOf(12 to 1, 9 to 1), listOf(12 to 1, 9 to 2, 3 to 0), emptyList(), listOf(12 to 6), listOf(41 to 1), listOf(20 to 1, 21 to 1), listOf(3 to -2, 5 to 1), listOf(20 to 1, 20 to 1))
        for (ns in needs) cases += ParityCase("needs $ns", buildJsonObject { put("op", "all"); put("needs", buildJsonArray { ns.forEach { (s, l) -> add(ints(listOf(s, l))) } }); put("deck", 40); put("hand", 5) },
            counted(GuideFacts.all(ns.map { (s, l) -> GuideFacts.Need(s, l) }, 40, 5)))
        val shares = listOf(0.0, 1.0, 0.5, 0.125, 0.005, 0.015, 0.025, 0.7418, 0.99999, 0.000049, 0.00005, 0.00015, 1.0 / 3, 2.5, -0.255, -0.00005)
        cases += ParityCase("shares", buildJsonObject { put("op", "shares"); put("asked", buildJsonArray { shares.forEach { add(ParityJson.double(it)) } }) },
            buildJsonArray { shares.forEach { p -> add(strs(listOf(GuideFacts.percent(p), GuideFacts.decimal(p), GuideFacts.decimal(p, 2), GuideFacts.decimal(p, 0)))) } })
        val counts = listOf(0L, 7L, 999L, 1000L, 98280L, 658008L, 1234567L, -1000L, -999L, Long.MAX_VALUE)
        cases += ParityCase("counts", buildJsonObject { put("op", "counts"); put("asked", buildJsonArray { counts.forEach { add(JsonPrimitive(it)) } }) }, strs(counts.map { GuideFacts.count(it) }))
        val names = listOf("starters", "bodies", "boss", "Starter", "s", "", "ies", "ss", "classes", "STARTERS")
        cases += ParityCase("singulars", buildJsonObject { put("op", "singulars"); put("asked", strs(names)) }, strs(names.map { GuideFacts.singular(it) }))
        val phases = listOf("Their Main Phase 1", "their turn", "Your Main Phase 1", "", "The", "THEIRS", "\u0166heir")
        cases += ParityCase("their turn", buildJsonObject { put("op", "theirTurn"); put("phases", strs(phases)) }, ints(phases.map { GuideFacts.theirTurn(ReaderGuide.Line("L", steps = listOf(ReaderGuide.Step("c", "a", it)))) }))
        for (kind in listOf("at-least-one", "none", "exactly", "at-least", "both", "other")) {
            val asks = listOf(listOf(12, 40, 5, 1, 9), listOf(12, 40, 6, 2, 9), listOf(3, 40, 7, 3, 3), listOf(12, 41, 8, 0, 30), listOf(2, 60, 9, 3, 1), listOf(0, 40, 5, 0, 5), listOf(12, 40, 0, 1, 1), listOf(5, 5, 5, 5, 0), listOf(6, 5, 5, 1, 1), listOf(12, 40, 41, 1, 1), listOf(12, 0, 1, 1, 1), listOf(3, 40, 5, -1, 38), listOf(-1, 40, 5, 0, 1), listOf(40, 40, 5, 5, 1))
            for (a in asks) for (one in listOf(null, "searcher")) {
                if (one != null && (kind != "at-least-one" || a != asks[0])) continue
                val w = if (one == null) GuideFacts.worked(kind, "starters", a[0], a[1], a[2], a[3], a[4], "traps") else GuideFacts.worked(kind, "starters", a[0], a[1], a[2], a[3], a[4], "traps", one)
                cases += ParityCase("worked $kind $a $one", buildJsonObject { put("op", "worked"); put("kind", kind); put("name", "starters"); put("other", "traps"); put("asked", ints(a)); put("one", opt(one)) }, w?.let {
                    buildJsonObject { put("steps", buildJsonArray { it.steps.forEach { s -> add(strs(listOf(s.math, s.words))) } }); put("value", it.value); put("words", it.words) }
                } ?: JsonNull)
            }
        }
    }

    private fun rowsJson(rows: List<Pair<String, List<String>>>): JsonArray = buildJsonArray { rows.forEach { (n, cs) -> add(buildJsonArray { add(JsonPrimitive(n)); add(strs(cs)) }) } }

    private fun rows(cases: MutableList<ParityCase>) {
        val small = listOf(role("Starters", "Alpha Wisp" to 2, "Bravo Wisp" to 0), role("Empty"), role("Traps", "Foxtrot Snare" to 1))
        val same = listOf("Foxtrot Snare", "Alpha Wisp", "Bravo Wisp", "Alpha Wisp")
        val extra = listOf("India Fused", "Lima Rank", "India Fused")
        val blocks = listOf(
            """{"type":"cells"}""", """{"type":"cells","layout":"fitted"}""", """{"type":"cells","layout":"Fitted"}""", """{"type":"cells","overview":true}""",
            """{"type":"cells","captions":{"Starters":" They start. ","Side Deck":"s"}}""",
        )
        val zones = listOf(Triple(same, extra, listOf("Delta Ox")), Triple(same + "Delta Ox", extra, emptyList()), Triple(null, null, listOf("Delta Ox")), Triple(emptyList(), emptyList(), null))
        for ((bi, block) in blocks.withIndex()) for ((zi, z) in zones.withIndex()) for (live in listOf(emptyMap(), mapOf("Alpha Wisp" to 1, "Bravo Wisp" to 3, "Foxtrot Snare" to -1))) {
            val cells = GuideBook.json.decodeFromString(Block.serializer(), block) as Block.Cells
            val book = GuideBook("T", roles = small)
            val (m, e, s) = z
            val out = cells.deckRows(book, { live[it] ?: 0 }, e, s, m)
            cases += ParityCase("rows $bi $zi ${live.size}", buildJsonObject {
                put("op", "rows"); put("book", bookJson(small)); put("block", block); put("main", m?.let { strs(it) } ?: JsonNull); put("extra", e?.let { strs(it) } ?: JsonNull); put("side", s?.let { strs(it) } ?: JsonNull)
                put("live", buildJsonObject { live.forEach { (k, v) -> put(k, v) } })
            }, buildJsonObject {
                put("rows", rowsJson(out)); put("bands", rowsJson(guideOverviewBands(out, e, s))); put("layout", cells.hasGuideLayout); put("captions", strs(listOf("Starters", "Side Deck", "none").map { cells.caption(it) }))
            })
        }
        val counts = (0..61).toList()
        cases += ParityCase("columns", buildJsonObject { put("op", "columns"); put("counts", ints(counts)) }, buildJsonArray { counts.forEach { add(ints(listOf(guideGroupColumns(it, true), guideGroupColumns(it, false), guideOverviewColumns(it)))) } })
    }

    private fun taglines(cases: MutableList<ParityCase>) {
        val lines = listOf(
            KeyTagline(), KeyTagline("starter_second"), KeyTagline("starter_second", " My \n words "), KeyTagline("deck_size"), KeyTagline("deck_size", "Cards"), KeyTagline("custom"), KeyTagline("custom", " Win\t rate ", " 48.2 % "), KeyTagline("none", "x"), KeyTagline("other"),
            KeyTagline("custom", "a".repeat(220)), KeyTagline("custom", " " + "a".repeat(221)), KeyTagline("custom", "  " + "a".repeat(220) + " ", " " + "9".repeat(16) + " "), KeyTagline("starter_first", "", "a".repeat(16)), KeyTagline("starter_first", "", "a".repeat(17)), KeyTagline("custom", "\ud83c\udccf".repeat(111)),
        )
        val decks = listOf(
            "whole" to roles, "none" to emptyList(), "later" to listOf(role("Tech", "Echo Gem" to 9), role("My STARTER cards", "Alpha Wisp" to 9), role("Starters", "Bravo Wisp" to 3)), "empty" to listOf(role("Starters"), role("Tech", "Echo Gem" to 9)), "no starters" to listOf(role("Tech", "Echo Gem" to 9)),
        )
        for ((name, rs) in decks) {
            val f = GuideFacts.of(rs, null)
            cases += ParityCase("taglines $name", buildJsonObject { put("op", "taglines"); put("book", bookJson(rs)); put("lines", buildJsonArray { lines.forEach { add(strs(listOf(it.template, it.text, it.value))) } }) },
                buildJsonArray { lines.forEach { t -> add(buildJsonObject { put("problem", opt(t.problem())); put("shown", t.resolve(f)?.let { d -> buildJsonArray { add(JsonPrimitive(d.value)); add(JsonPrimitive(d.text)); add(JsonPrimitive(d.computed)) } } ?: JsonNull) }) } })
        }
        cases += ParityCase("templates", buildJsonObject { put("op", "templates") }, buildJsonArray { KeyTagline.templates.forEach { (k, v) -> add(strs(listOf(k, v))) } })
    }

    // ---- the tables worked out from the deck -----------------------------------------------------------------------------

    private fun table(t: Lookups.Table?): JsonElement = t?.let {
        buildJsonObject {
            put("rows", t.rowsLabel); put("cols", t.colsLabel); put("rowHeads", strs(t.rowHeads)); put("colHeads", strs(t.colHeads))
            put("cells", buildJsonArray { t.cells.forEach { r -> add(buildJsonArray { r.forEach { c -> add(strs(listOf(c.main, c.under))) } }) } })
            put("key", buildJsonArray { t.key.forEach { k -> add(buildJsonArray { add(JsonPrimitive(k.head)); add(pairs(k.cards)) }) } })
            put("note", said(t.note)); put("none", said(t.none)); put("under", said(t.under))
        }
    } ?: JsonNull

    private fun sideJson(s: Block.Stepper.Side?): JsonElement = s?.let { buildJsonArray { add(JsonPrimitive(it.hand)); add(strs(it.monsters.map(::hidden))); add(strs(it.spells.map(::hidden))) } } ?: JsonNull

    private fun hidden(card: String): String = if (card == Lookups.CARD_NAME) "@card" else card

    private fun lookups(cases: MutableList<ParityCase>) {
        val stats: (String) -> com.kaiharimoto.mastertool.core.ai.report.book.CardStats? = { STATS[it] }
        val extras = listOf(
            listOf("Lima Rank", "Mike Rank", "India Fused", "Kilo Fused", "November Rank", "November Rank", "Juliet Fused", "Papa Link"), listOf("Lima Rank", "India Fused"), listOf("Lima Rank", "Lima Rank"), listOf("Oscar Rank", "Oscar Rank", "Kilo Fused", "Kilo Fused", "Lima Rank", "Nobody"),
            emptyList(),
            // Two pairs of one total: Rank 4 with Level 5, and Rank 3 with Level 7.
            listOf("Lima Rank", "Mike Rank", "Sierra Rank", "Sierra Rank", "India Fused", "Juliet Fused"),
        )
        for ((ei, extra) in extras.withIndex()) {
            val c = Lookups.Cannons.of(extra, stats)
            val ranges = listOf(null to null, 10 to null, null to 12, 11 to 13, 30 to 40, 14 to 12)
            cases += ParityCase("the equation $ei", buildJsonObject { put("op", "cannons"); put("extra", strs(extra)); put("stats", ParityGuide.statsJson()); put("ranges", buildJsonArray { ranges.forEach { (a, b) -> add(buildJsonArray { add(a?.let { JsonPrimitive(it) } ?: JsonNull); add(b?.let { JsonPrimitive(it) } ?: JsonNull) }) } }) }, buildJsonObject {
                put("ranks", buildJsonArray { c.ranks.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(pairs(v)) }) } })
                put("levels", buildJsonArray { c.levels.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(pairs(v)) }) } })
                put("lone", ints(c.lone)); put("totals", c.totals?.let { ints(listOf(it.first, it.last)) } ?: JsonNull)
                put("tables", buildJsonArray { ranges.forEach { (a, b) -> add(table(Lookups.of("cannons", extra, stats, a, b))) } }); put("other", table(Lookups.of("small-world", extra, stats)))
                put("splits", buildJsonArray { (0..26).forEach { t -> add(buildJsonArray { c.splits(t).forEach { s -> add(buildJsonArray { add(ints(listOf(s.n, s.rank, s.level))); add(JsonPrimitive(s.paid)); add(opt(s.needs)) }) } }) } })
                put("pairs", buildJsonArray { (0..26).forEach { n -> add(buildJsonArray { c.pairs(n).forEach { (r, f) -> add(ints(listOf(r, f))) } }) } })
                put("solve", buildJsonArray { (6..20).forEach { n -> (3..13).forEach { t -> c.solve(n, t)?.let { (r, f) -> add(ints(listOf(n, t, r, f))) } } } })
            })
            val boards = listOf(
                Triple("""{"you":{"hand":2,"monsters":["Alpha Wisp"],"spells":["@card","@card"]},"them":{"hand":4,"monsters":["Golf Myth"],"spells":["Echo Gem","Echo Gem"]}}""", "Golf Myth", "eq"),
                Triple("""{"you":{"hand":2,"spells":["@card"]},"them":{"hand":5,"monsters":["Golf Myth"]}}""", "Golf Myth", ""),
                Triple("""{"you":{"hand":4,"spells":["@card"]},"them":{"hand":4,"monsters":["Lima Rank","Alpha Wisp"],"spells":["Echo Gem"]}}""", "Lima Rank", " "),
                Triple("""{"you":{"hand":4},"them":{"hand":9}}""", "", ""), Triple("""{"you":{"hand":4},"them":{"hand":9}}""", "Papa Link", ""), Triple("""{"you":{"hand":4},"them":{"hand":9}}""", "Nobody", ""), Triple("""{"them":{"hand":8}}""", "Juliet Fused", ""), Triple("""{}""", "", ""),
                Triple("""{"you":{"hand":1,"spells":["@card","@card"]},"them":{"hand":5,"monsters":["Golf Myth"]}}""", "Golf Myth", ""),
                // Hands no table has, that a file can say: the count goes round past the largest number, and comes to 13.
                Triple("""{"you":{"hand":2147483647,"monsters":["Alpha Wisp"]},"them":{"hand":-2147483640,"monsters":["Golf Myth"],"spells":["Echo Gem","Echo Gem","Echo Gem","Echo Gem"]}}""", "Golf Myth", ""),
            )
            for ((bi, b) in boards.withIndex()) {
                val pos = GuideBook.json.decodeFromString(Block.Stepper.Position.serializer(), b.first.replace("@card", Lookups.CARD_NAME))
                cases += ParityCase("the board $ei $bi", buildJsonObject { put("op", "frames"); put("extra", strs(extra)); put("stats", ParityGuide.statsJson()); put("position", b.first); put("target", b.second); put("equation", b.third) },
                    Lookups.cannonsFrames(c, pos, b.second, stats, b.third)?.let { fs ->
                        buildJsonArray { fs.forEach { f -> add(buildJsonObject { put("words", said(f.words)); put("math", f.math); put("you", sideJson(f.you)); put("them", sideJson(f.them)); put("cards", strs(f.cards)); put("lit", strs(f.lit)) }) } }
                    } ?: JsonNull)
            }
        }
        val main = listOf("Alpha Wisp", "Alpha Wisp", "Bravo Wisp", "Charlie Imp", "Delta Ox", "Echo Gem", "Golf Myth", "Hotel Shade", "Quebec Token", "Hotel Shade", "Nobody")
        val targets = STATS.keys.toList() + "Nobody"
        cases += ParityCase("the ways", buildJsonObject { put("op", "ways"); put("main", strs(main)); put("stats", ParityGuide.statsJson()); put("targets", strs(targets)) },
            buildJsonArray { Lookups.smallWorld(main, stats, targets).targets.forEach { (t, rs) -> add(buildJsonArray { add(JsonPrimitive(t)); add(buildJsonArray { rs.forEach { add(strs(listOf(it.reveal, it.bridge))) } }) }) } })
        cases += ParityCase("shared", buildJsonObject { put("op", "shared"); put("stats", ParityGuide.statsJson()) }, buildJsonObject {
            put("shared", buildJsonArray { STATS.values.forEach { a -> add(ints(STATS.values.map { Lookups.shared(a, it) })) } })
            put("kinds", buildJsonArray { STATS.values.forEach { a -> add(buildJsonArray { add(JsonPrimitive(a.fusion)); add(JsonPrimitive(a.xyz)); add(JsonPrimitive(a.isMonster)) }) } })
        })
        cases += ParityCase("lookup words", buildJsonObject { put("op", "lookupWords") }, buildJsonObject { put("names", strs(Lookups.NAMES)); put("card", said(Lookups.CARD_NAME)) })
    }

    private fun facts(): ParityLane {
        val cases = ArrayList<ParityCase>()
        factsOf(cases)
        arithmetic(cases)
        rows(cases)
        taglines(cases)
        lookups(cases)
        return ParityLane("guide-facts", "com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts, Lookups, KeyTagline", cases)
    }
}

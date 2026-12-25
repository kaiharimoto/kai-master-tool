package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckIssue
import com.kaiharimoto.mastertool.core.deck.DeckValidation
import com.kaiharimoto.mastertool.core.deck.IssueSeverity
import com.kaiharimoto.mastertool.core.duel.coach.MisplayDrills
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.Backtest
import com.kaiharimoto.mastertool.core.prep.Checklist
import com.kaiharimoto.mastertool.core.prep.Countdown
import com.kaiharimoto.mastertool.core.prep.DecklistSheet
import com.kaiharimoto.mastertool.core.prep.Decklists
import com.kaiharimoto.mastertool.core.prep.Drill
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.EventCheck
import com.kaiharimoto.mastertool.core.prep.EventOdds
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.OpponentMatch
import com.kaiharimoto.mastertool.core.prep.Policy
import com.kaiharimoto.mastertool.core.prep.PracticePlan
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.PrepProfile
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.prep.TestStats
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SideCoverage
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.world.MatchMath
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.abs
import kotlin.math.floor

/*
 * R7.4a, Prep. `prep-day`: the policy, the dates, the day's checks, the siding drills, the document's edits and the
 * decklist sheet's rows, words and layout numbers. `prep-odds`: the game log read as rates, matches, an event's odds,
 * practice, rounds scored, one ledger and opponents by strategy.
 *
 * A double held exactly is written as its bits; one that passed through `exp`, `ln` or `cos` is written `near`, and no
 * word is asked of one that lies within twice the tolerance of the half its rounding turns on. Every name is made up and
 * every card is numbered from 900000001.
 */
internal object ParityPrep {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("prep-day", "com.kaiharimoto.mastertool.core.prep", policy() + dates() + drills() + documents() + checks() + sheets()),
        ParityLane("prep-odds", "com.kaiharimoto.mastertool.core.prep", rates() + matches() + logs() + events() + rounds() + ledgers() + opponents()),
    )

    private const val BASE = 900_000_000
    private val json = Json { encodeDefaults = false }

    private fun bits(x: Double): JsonObject = ParityJson.double(x)
    private fun near(x: Double): JsonObject = buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }

    /** [x] in whole percent is clear of the half its rounding turns on, by twice the tolerance it is held to. */
    private fun clearPct(x: Double): Double {
        val at = x * 100
        require(abs(at - floor(at) - 0.5) > 1e-6) { "$x is written within the tolerance of a rounding" }
        return x
    }

    private fun strings(xs: Collection<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun ints(xs: Collection<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun cards(xs: Collection<CardId>): JsonArray = ints(xs.map { it.value })
    private fun all(xs: DoubleArray): JsonArray = buildJsonArray { xs.forEach { add(bits(it)) } }
    private fun shares(xs: Map<String, Int>): JsonArray = buildJsonArray { xs.forEach { (k, v) -> add(buildJsonArray { add(k); add(v) }) } }

    private fun case(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); input() }, expect)

    // ---- prep-day -----------------------------------------------------------------------------------------------------

    private fun policy(): List<ParityCase> = buildList {
        // The numbers and words themselves, some of which only a screen reads.
        add(case("constants", "constants", {}, buildJsonObject {
            put("prep_model.DECKLIST_NEURON", PrepEvent.DECKLIST_NEURON)
            put("prep_model.DECKLIST_ONLINE", PrepEvent.DECKLIST_ONLINE)
            put("prep_model.DECKLIST_PAPER", PrepEvent.DECKLIST_PAPER)
            put("prep_model.FIRST", TestGame.FIRST)
            put("prep_model.SECOND", TestGame.SECOND)
            put("prep_model.WIN", TestGame.WIN)
            put("prep_model.LOSS", TestGame.LOSS)
            put("prep_model.DRAW", TestGame.DRAW)
            put("prep_model.REASON_BRICK", TestGame.REASON_BRICK)
            put("prep_model.REASON_INTERRUPTED", TestGame.REASON_INTERRUPTED)
            put("prep_model.REASON_OUTPLAYED", TestGame.REASON_OUTPLAYED)
            put("prep_model.REASON_TIME", TestGame.REASON_TIME)
            put("prep_model.REASON_OTHER", TestGame.REASON_OTHER)
            put("prep_model.SOURCE_PERSON", TestGame.SOURCE_PERSON)
            put("prep_model.SOURCE_AI", TestGame.SOURCE_AI)
            put("prep_model.SOURCE_SELF", TestGame.SOURCE_SELF)
            put("prep_model.SOURCE_LOUNGE", TestGame.SOURCE_LOUNGE)
            put("prep_model.SOURCE_AI_VS_AI", TestGame.SOURCE_AI_VS_AI)
            put("prep_model.BY_AI", TestGame.BY_AI)
            put("drill.MISPLAY", MisplayDrills.PREFIX)
            put("drill.TOP_BOX", Drill.TOP_BOX)
            put("prep_plan.SWAPS", EventCheck.SWAPS)
            put("backtest.COIN", bits(Backtest.COIN))
            put("backtest.ENOUGH", Backtest.ENOUGH)
            put("backtest.EDGES", buildJsonArray { Backtest.EDGES.forEach { add(bits(it)) } })
            put("opponent_match.SAME", bits(OpponentMatch.SAME))
            put("side_coverage.MOST", bits(SideCoverage.MOST))
            put("match_math.PRIOR_GAMES", MatchMath.PRIOR_GAMES)
            put("ledger_record.LOUNGE", DuelResult.LOUNGE)
            put("ledger_record.AI_VS_AI", DuelResult.AI_VS_AI)
            put("matchup_ledger.OTHERS", strings(MatchupLedger.OTHERS))
        }))
        add(case("policy/numbers", "policy", {}, buildJsonObject {
            put("round", Policy.ROUND_MINUTES); put("siding", Policy.SIDING_MINUTES); put("report", Policy.REPORT_MINUTES)
            put("rules", strings(Policy.rules))
        }))
        val sizes = listOf(-1, 0, 1, 3, 4, 8, 9, 16, 17, 20, 32, 33, 64, 65, 100, 128, 129, 200, 256, 257, 512, 513, 700, 1024, 1025, 2048, 2049, 5000, Int.MAX_VALUE)
        for (tier in 0..5) for (players in sizes) {
            val s = Policy.swiss(tier, players)
            add(case("swiss/$tier/$players", "swiss", { put("tier", tier); put("players", players) }, buildJsonObject {
                put("rounds", s.rounds); put("day1", s.day1); put("day2", s.day2); put("cut", s.topCut); put("twoDays", s.twoDays)
                put("record", Policy.cutRecord(s, players))
                put("decklist", Policy.decklistRequired(tier)); put("sleeves", Policy.sleevesRequired(tier))
                put("chance", buildJsonArray { listOf(-0.5, 0.0, 0.31, 0.5, 0.625, 0.7, 0.9, 1.0, 1.5).forEach { p -> add(Policy.cutChance(p, s, players)?.let(::bits) ?: JsonNull) } })
            }))
        }
        // Rounds and cuts the tables do not hold: only some of the undefeated, everyone, and a line that lands exactly.
        for ((r, cut, players) in listOf(Triple(3, 1, 9), Triple(3, 2, 64), Triple(5, 40, 41), Triple(4, 16, 16), Triple(4, 5, 16), Triple(3, 4, 8), Triple(6, 7, 64), Triple(1, 1, 3), Triple(10, 11, 1024), Triple(3, 8, 5))) {
            val s = Policy.Swiss(r, r, 0, cut)
            add(case("cut/$r/$cut/$players", "cut", { put("rounds", r); put("cut", cut); put("players", players) }, buildJsonObject {
                put("record", Policy.cutRecord(s, players)); put("chance", Policy.cutChance(0.6, s, players)?.let(::bits) ?: JsonNull)
            }))
        }
        val byes = listOf(emptyMap(), mapOf(2 to 5), mapOf(1 to 3, 2 to 4, 3 to 2), mapOf(0 to 5, 4 to 1, 12 to 2, -1 to 7), mapOf(3 to -2))
        byes.forEachIndexed { i, b ->
            add(case("byes/$i", "byes", { put("one", 1000); put("byes", buildJsonArray { b.forEach { (k, v) -> add(ints(listOf(k, v))) } }) }, buildJsonObject { put("players", Policy.playersForRounds(1000, b)) }))
        }
    }

    private fun event(
        date: String, tier: Int = 2, name: String = "Made-up Open", decklist: String = PrepEvent.DECKLIST_PAPER, deadline: String? = null,
        attendance: Int = 0, otherShare: Int = 0, otherWin: Int = 50, countTime: Boolean = false, id: String = "ev",
    ) = PrepEvent(id, name, date, tier, attendance, decklist = decklist, deadline = deadline, otherShare = otherShare, otherWin = otherWin, countTime = countTime)

    private fun eventJson(e: PrepEvent): JsonElement = json.encodeToJsonElement(PrepEvent.serializer(), e)

    private fun dates(): List<ParityCase> = buildList {
        val texts = listOf(
            null, "", "2026-12-22", " 2026-12-22T09:30 ", "2026-12-22T09", "1970-01-01", "1969-12-31", "2000-02-29", "1900-03-01", "2024-02-30", "2026-2-3",
            "0000-01-01", "0000-03-01", "9999-12-31", "99999-1-1", "2026-13-01", "2026-00-10", "2026-12-32", "2026-12-0", "2026/12/22", "2026-12", "a-b-c", "+2026-12-1",
            "2026-12-1x", "2026-12-222", "0001-02-28", "1600-02-29", "\u0661\u0662-01-01", "-026-01-01", "2026-01-01-", "400-3-1", "2100-12-31",
        )
        (texts + ParityStir.texts("dates", texts.filterNotNull(), listOf("-", "-0", "T", " ", "+", "2026", "12", "02-29"))).forEachIndexed { i, t ->
            add(case("date/$i", "date", { put("text", t) }, buildJsonObject { put("day", IsoDate.epochDay(t)); put("between", IsoDate.daysBetween("2026-12-22", t)); put("back", IsoDate.daysBetween(t, "2026-12-22")) }))
        }
        for (d in listOf(1459L, 1460, 1461, 36523, 36524, 36525, 146095, 146096, 146098).map { it - 719_468 } + listOf(0L, 1, -1, 59, 60, 365, 366, 11016, 11017, 20809, 20810, -719468, -719469, -719528, -800000, -25509, 2932896, 2932897, 40000000, 146097, -146097, -720200, -730000, -1100000)) {
            add(case("day/$d", "day", { put("day", d) }, buildJsonObject { put("date", IsoDate.of(d)); put("words", IsoDate.words(d)) }))
        }
        listOf(2L, 3, -2, -40, Long.MAX_VALUE).forEach { d -> add(case("words/$d", "days-words", { put("days", d) }, buildJsonObject { put("words", IsoDate.words(d)) })) }
        val events = listOf(
            event("2027-01-10"), event("2027-01-10", tier = 1), event("2027-01-10", decklist = "NEURON", deadline = "2027-01-08T18:00"),
            event("2027-01-10", deadline = "2027-01-12", name = " "), event("2027-01-10", deadline = "soon"), event("no day"), event("2026-03-02T10:00", tier = 3, deadline = "2026-02-27"),
            event("2027-01-10", decklist = "ONLINE", deadline = "2027-01-03"), event("2027-01-10", decklist = "PIGEON", deadline = "2027-01-07"),
        )
        events.forEachIndexed { i, e ->
            for (today in listOf("2026-12-22", "2027-01-10", "never")) add(case("milestones/$i/$today", "milestones", { put("event", eventJson(e)); put("today", today) }, buildJsonArray {
                Countdown.milestones(e, today).forEach { m -> add(buildJsonObject { put("id", m.id); put("label", m.label); put("date", m.date); put("days", m.days) }) }
            }))
            add(case("checklist/$i", "checklist", { put("event", eventJson(e)) }, buildJsonArray { Checklist.of(e).forEach { add(strings(listOf(it.id, it.label))) } }))
        }
    }

    private const val HOUR = 3_600_000L
    private const val DAY = 24 * HOUR

    private fun statJson(s: DrillStat): JsonElement = json.encodeToJsonElement(DrillStat.serializer(), s)

    private fun drills(): List<ParityCase> = buildList {
        val stats = listOf(DrillStat(), DrillStat(3, 2, 1000, 2), DrillStat(9, 9, 5000, 4), DrillStat(1, 0, 70, 0), DrillStat(4, 1, 10, 1), DrillStat(2, 2, 10, 9), DrillStat(2, 2, 10, -3))
        val answers = listOf(
            listOf(listOf(1, 1, 2), listOf(5, 6), listOf(1, 1, 2), listOf(6, 5)),
            listOf(listOf(1, 1, 2), listOf(5, 6), listOf(1, 2), listOf(5, 6)),
            listOf(listOf(1, 1, 2, 3), listOf(5, 6, 6, 7), listOf(1, 1, 2, 3), listOf(5, 6, 6, 8)),
            listOf(listOf(1, 1, 2, 3), listOf(5, 6, 6, 7), listOf(1, 1, 2, 3), listOf(5, 6, 6)),
            listOf(listOf(1), listOf(2), listOf(2), listOf(1)),
            listOf(emptyList(), emptyList(), emptyList(), emptyList()),
            listOf(emptyList(), emptyList(), listOf(1), emptyList()),
            listOf(listOf(1, 1), listOf(9), listOf(1, 1, 1), listOf(9)),
            listOf(listOf(1, 1, 1), emptyList(), listOf(1, 1, 1), listOf(4)),
            listOf(listOf(1, 2, 3), emptyList(), listOf(1, 2), listOf(4)),
        )
        answers.forEachIndexed { i, (po, pi, o, n) ->
            val s = Drill.score(po, pi, o, n)
            add(case("score/$i", "score", { put("planOut", ints(po)); put("planIn", ints(pi)); put("out", ints(o)); put("into", ints(n)); put("stats", buildJsonArray { stats.forEach { add(statJson(it)) } }) }, buildJsonObject {
                put("score", ints(listOf(s.outRight, s.outWrong, s.outMissed, s.inRight, s.inWrong, s.inMissed)))
                put("perfect", s.perfect); put("fraction", bits(s.fraction))
                put("after", buildJsonArray { stats.forEach { add(statJson(Drill.update(it, s, 9000))) } })
            }))
        }
        stats.forEachIndexed { i, s ->
            val times = listOf(0L, s.lastAt, s.lastAt + HOUR - 1, s.lastAt + HOUR, s.lastAt + 5 * HOUR, s.lastAt + DAY - HOUR, s.lastAt + DAY, s.lastAt + DAY + 1, s.lastAt + 6 * DAY, s.lastAt + 7 * DAY - 1, s.lastAt + 7 * DAY)
            add(case("due/$i", "due", { put("stat", statJson(s)); put("times", buildJsonArray { times.forEach { add(it) } }) }, buildJsonObject {
                put("at", Drill.dueAt(s)); put("words", strings(times.map { Drill.dueWords(s, it) }))
                put("right", statJson(Drill.answered(s, true, 77))); put("wrong", statJson(Drill.answered(s, false, 78)))
            }))
        }
        add(case("due/none", "due-none", {}, buildJsonObject { put("at", Drill.dueAt(null)); put("words", strings(listOf(Drill.dueWords(null, 0), Drill.dueWords(null, 5), Drill.dueWords(null, -DAY)))) }))
        val keys = listOf("a:FIRST", "a:SECOND", "b:FIRST", "b:SECOND", "misplay:r1:4")
        fun next(name: String, ks: List<String>, st: Map<String, DrillStat>, now: Long) = add(case("next/$name", "next", {
            put("keys", strings(ks)); put("stats", buildJsonArray { st.forEach { (k, v) -> add(buildJsonArray { add(k); add(statJson(v)) }) } }); put("now", now)
        }, buildJsonObject { put("next", Drill.next(ks, st, now)) }))
        next("none", emptyList(), emptyMap(), 5)
        next("new", keys, emptyMap(), 5)
        next("one", keys.take(1), mapOf(keys[0] to DrillStat(2, 2, 900, 4)), 901)
        next("twice", listOf(keys[1], keys[1]), mapOf(keys[1] to DrillStat(2, 2, 900, 0)), 901)
        next("just answered waits", keys.take(2), mapOf(keys[0] to DrillStat(2, 0, 900, 0), keys[1] to DrillStat(3, 3, 100, 0)), 900)
        next("just answered and the one due", keys.take(2), mapOf(keys[0] to DrillStat(2, 0, 900, 0), keys[1] to DrillStat(3, 3, 100, 3)), 900)
        next("just answered waits for a fuller box", keys.take(2), mapOf(keys[0] to DrillStat(2, 0, 900, 0), keys[1] to DrillStat(3, 3, 100, 3)), 100 + 3 * DAY)
        next("due first", keys.take(3), mapOf(keys[0] to DrillStat(2, 2, 1000, 1), keys[1] to DrillStat(3, 3, 1000 - 8 * DAY, 4), keys[2] to DrillStat(3, 3, 1001, 1)), 2000)
        next("none due", keys.take(3), mapOf(keys[0] to DrillStat(2, 2, 1000, 3), keys[1] to DrillStat(3, 3, 1500, 2), keys[2] to DrillStat(3, 3, 1501, 2)), 2000)
        next("at the hour", keys.take(2), mapOf(keys[0] to DrillStat(2, 2, 1000, 1), keys[1] to DrillStat(3, 3, 1001, 1)), 1000 + HOUR)
        next("just before the hour", keys.take(2), mapOf(keys[0] to DrillStat(2, 2, 1000, 2), keys[1] to DrillStat(3, 3, 1001, 1)), 1000 + HOUR)
        next("a new one", keys, mapOf(keys[0] to DrillStat(2, 2, 1000, 0), keys[2] to DrillStat(3, 3, 1001, 0)), 2000)
        val mix = SplitMix(0x7D21L)
        repeat(30) { n ->
            val st = keys.filter { mix.below(4) > 0 }.associateWith { DrillStat(mix.below(3), 0, mix.below(6) * HOUR * 13, mix.below(6)) }
            next("mixed $n", keys.take(1 + mix.below(5)), st, mix.below(12) * DAY)
        }
        for (k in keys + listOf("misplay:", "misplay", "Misplay:x:1", "", "a-misplay:1")) add(case("kind/$k", "kind", { put("key", k) }, buildJsonObject { put("misplay", MisplayDrills.isMisplay(k)) }))
        add(case("keys", "keys", {}, strings(listOf(Drill.key("m-1", "FIRST"), MisplayDrills.key("r-9", 14)))))
    }

    private fun docJson(d: PrepDoc): JsonElement = json.encodeToJsonElement(PrepDoc.serializer(), d)

    private fun game(id: String, at: Long, opponent: String = "o1", result: String = "W", turn: String = "FIRST", deck: String? = "d1", name: String = "Made-up $opponent") =
        TestGame(id, at, deck, opponent, name, turn, result = result)

    private fun documents(): List<ParityCase> = buildList {
        val doc = PrepDoc(
            events = listOf(event("2026-01-05", id = "a"), event("2026-02-05", id = "b"), event("2026-02-05", id = "c", name = "Made-up Cup")),
            games = listOf(game("g1", 10), game("g2", 20), game("g3", 20, result = "L")), active = "b",
        )
        val docs = listOf(PrepDoc(), doc, doc.copy(active = "gone"), doc.copy(events = doc.events.reversed(), games = doc.games.reversed()))
        // By UTF-16 units a face stands before a private letter, though its code point is the greater.
        val odd = PrepDoc(events = listOf(event("\ufffd", id = "u"), event("\ud83d\ude00", id = "v")))
        add(case("doc/odd/put", "doc-put", { put("doc", docJson(odd)); put("event", eventJson(event("2026-01-01", id = "w"))) }, docJson(odd.put(event("2026-01-01", id = "w")))))
        docs.forEachIndexed { i, d ->
            for (e in listOf(event("2026-02-05", id = "z"), event("2025-12-31", id = "b", name = "Made-up Moved"), event("9", id = "a"), event("\ufffd", id = "u"), event("\ud83d\ude00", id = "v"))) {
                add(case("doc/$i/put/${e.id}", "doc-put", { put("doc", docJson(d)); put("event", eventJson(e)) }, docJson(d.put(e))))
            }
            for (id in listOf("a", "b", "none")) add(case("doc/$i/remove/$id", "doc-remove", { put("doc", docJson(d)); put("id", id) }, buildJsonObject {
                put("event", docJson(d.removeEvent(id))); put("game", docJson(d.removeGame(if (id == "a") "g2" else id)))
                put("found", d.event(id)?.name); put("active", d.activeEvent?.name)
            }))
            for (g in listOf(game("g9", 15), game("g1", 30), game("g2", 20, result = "D"))) {
                add(case("doc/$i/record/${g.id}", "doc-record", { put("doc", docJson(d)); put("game", json.encodeToJsonElement(TestGame.serializer(), g)) }, docJson(d.record(g))))
            }
        }
        val gone = game("g", 1).copy(game = 2)
        add(case("post-side", "post-side", {}, buildJsonArray { listOf(-1, 0, 1, 2, 3).forEach { add(gone.copy(game = it).postSide) } }))
    }

    // Cards 1 to 9 are Main Deck cards, 11 to 13 Extra Deck cards, 21 to 24 the side's; 30 is known to no one.
    private fun id(n: Int) = CardId(BASE + n)
    private fun ids(vararg n: Int) = n.map(::id)
    private fun copies(vararg n: Pair<Int, Int>) = n.flatMap { (c, k) -> List(k) { id(c) } }
    private fun cardName(c: CardId) = "Made-up ${c.value - BASE}"
    private fun isExtra(c: CardId): Boolean? = when (c.value - BASE) { in 11..19 -> true; 30 -> null; else -> false }
    private fun deckJson(d: Deck): JsonObject = buildJsonObject { put("main", cards(d.main)); put("extra", cards(d.extra)); put("side", cards(d.side)) }

    private fun checks(): List<ParityCase> = buildList {
        val main = copies(1 to 3, 2 to 3, 3 to 3, 4 to 3, 5 to 3, 6 to 3, 7 to 3, 8 to 3, 9 to 16)
        val deck = Deck(main, ids(11, 11, 12, 13), copies(21 to 3, 22 to 3, 23 to 2, 14 to 1, 30 to 1))
        fun plan(out: List<CardId>, into: List<CardId>, note: String = "") = SidePlan(out, into, note)
        val good = plan(copies(1 to 2, 11 to 1), copies(21 to 2, 14 to 1), "Made-up why")
        val uneven = plan(copies(1 to 3), copies(21 to 2))
        val more = plan(copies(1 to 1), copies(21 to 2, 22 to 1))
        val stale = plan(copies(1 to 4), copies(22 to 4))
        val long = plan(copies(1 to 3, 2 to 3, 3 to 1), copies(21 to 3, 22 to 3, 23 to 1))
        val mainForExtra = plan(copies(1 to 1), copies(14 to 1))
        val unknown = plan(copies(12 to 1), copies(30 to 1))
        val extraForMain = plan(copies(11 to 1), copies(21 to 1))
        val six = plan(copies(1 to 3, 2 to 3), copies(21 to 3, 22 to 3))
        val sidings = listOf(
            DeckSiding(),
            DeckSiding(listOf(Matchup("m1", "Made-up One"), Matchup("m2", "Made-up Two", first = plan(emptyList(), emptyList(), "only words")))),
            DeckSiding(listOf(Matchup("m1", "Made-up One", first = good, second = six), Matchup("m2", "Made-up Two", second = good))),
            DeckSiding(listOf(Matchup("m1", "Made-up One", first = uneven, second = stale), Matchup("m2", "Made-up Two", first = long, second = more))),
            DeckSiding(listOf(Matchup("m1", "Made-up One", first = mainForExtra, second = unknown), Matchup("m2", "Made-up Two", first = extraForMain))),
        )
        val decks = listOf(deck, deck.copy(main = main.drop(6)), deck.copy(extra = copies(11 to 3, 12 to 3, 13 to 9)), deck.copy(main = main + copies(8 to 20)), Deck())
        val issues = listOf(
            emptyList(),
            listOf(DeckIssue(IssueSeverity.WARNING, "Made-up look")),
            listOf(DeckIssue(IssueSeverity.ERROR, "Made-up wrong"), DeckIssue(IssueSeverity.WARNING, "Made-up look"), DeckIssue(IssueSeverity.ERROR, "Made-up worse"), DeckIssue(IssueSeverity.WARNING, "again")),
            listOf(DeckIssue(IssueSeverity.ERROR, "")),
        )
        fun check(name: String, d: Deck, v: List<DeckIssue>, s: DeckSiding, tier: Int, extra: Boolean) = add(case("check/$name", "check", {
            put("deck", deckJson(d)); put("issues", buildJsonArray { v.forEach { add(strings(listOf(it.severity.name, it.message))) } })
            put("siding", SidingCodec.node(s)); put("tier", tier); put("extra", extra)
        }, buildJsonArray {
            EventCheck.check(d, DeckValidation(v), s, tier, if (extra) ::isExtra else null).forEach { i -> add(buildJsonObject { put("ok", i.ok); put("title", i.title); put("detail", i.detail); put("warning", i.warning) }) }
        }))
        decks.forEachIndexed { i, d -> sidings.forEachIndexed { j, s -> check("$i/$j", d, issues[(i + j) % issues.size], s, 1 + (i + j) % 3, extra = true); if (i < 2) check("$i/$j/unknown", d, issues[0], s, 2, extra = false) } }

        fun legal(name: String, d: Deck, p: SidePlan) = add(case("legal/$name", "legal", { put("deck", deckJson(d)); put("out", cards(p.out)); put("into", cards(p.into)) }, buildJsonObject {
            put("problem", com.kaiharimoto.mastertool.core.siding.SidingMath.legalAfter(d, p, ::isExtra))
        }))
        decks.forEachIndexed { i, d -> listOf(good, uneven, more, stale, long, mainForExtra, unknown, extraForMain, six).forEachIndexed { j, p -> legal("$i/$j", d, p) } }
        fun kept(name: String, d: Deck, to: Deck) = add(case("kept/$name", "kept", { put("deck", deckJson(d)); put("proposed", deckJson(to)) }, buildJsonObject {
            put("problem", com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch.check(d, to, ::isExtra))
        }))
        kept("same", deck, deck)
        kept("another card", deck, deck.copy(main = main.drop(1) + ids(2)))
        kept("a smaller side", deck, deck.copy(main = main + ids(21), side = deck.side - id(21)))
        kept("extra in the main", deck.copy(main = main + ids(1)), Deck(main + ids(14), deck.extra, deck.side - id(14) + ids(1)))
        kept("main in the extra", deck, Deck(main, deck.extra - id(13) + ids(21), deck.side - id(21) + ids(13)))
        kept("unknown in the extra", deck, Deck(main, deck.extra - id(13) + ids(30), deck.side - id(30) + ids(13)))
        kept("down to forty", Deck(copies(9 to 40) + ids(11), copies(11 to 2), copies(21 to 1)), Deck(copies(9 to 40), copies(11 to 3), copies(21 to 1)))
        kept("sixty", Deck(copies(9 to 60), ids(), copies(21 to 1)), Deck(copies(9 to 60), ids(), copies(21 to 1)))
        kept("sixty-one", Deck(copies(9 to 61), ids(), copies(21 to 1)), Deck(copies(9 to 61), ids(), copies(21 to 1)))
        kept("sixteen extra", Deck(copies(9 to 40), copies(11 to 16), ids()), Deck(copies(9 to 40), copies(11 to 16), ids()))
        kept("under forty, no smaller", Deck(copies(9 to 30), copies(11 to 2), copies(21 to 1)), Deck(copies(9 to 29) + ids(21), copies(11 to 2), ids(9)))
        kept("under forty, smaller", Deck(copies(9 to 30), copies(11 to 2), copies(14 to 1)), Deck(copies(9 to 29), copies(11 to 2) + ids(14), ids(9)))

        fun cover(name: String, d: Deck, os: List<SideCoverage.Opponent>) {
            val c = SideCoverage.of(d, os, ::isExtra)
            val ordered = listOf(c.outAgainstMost, c.inAgainstMost).all { m -> m.map { it.share }.toSet().size == m.size }
            // Two cards at one share stand in no order of Kotlin's own (a hash of an enum's address), so those are written
            // by turn and card, and no words are asked of them.
            add(case("coverage/$name", "coverage", {
                put("deck", deckJson(d)); put("opponents", buildJsonArray { os.forEach { o -> add(buildJsonObject {
                    put("name", o.name); put("share", o.share); put("siding", o.matchup?.let { SidingCodec.node(DeckSiding(listOf(it))) } ?: JsonNull)
                }) } })
            }, buildJsonObject {
                put("cards", buildJsonArray { c.cards.forEach { s -> add(buildJsonObject {
                    put("card", s.card.value); put("held", s.held); put("needed", s.needed); put("first", bits(s.first)); put("second", bits(s.second))
                    put("against", strings(s.against)); put("dead", s.dead); put("short", s.short)
                }) } })
                put("dead", c.deadCopies)
                fun moved(m: List<SideCoverage.Moved>) = buildJsonArray { m.sortedWith(compareByDescending<SideCoverage.Moved> { it.share }.thenBy { it.turn }.thenBy { it.card.value }).forEach { add(buildJsonObject { put("card", it.card.value); put("turn", it.turn.title); put("share", bits(it.share)) }) } }
                put("out", moved(c.outAgainstMost)); put("into", moved(c.inAgainstMost))
                put("unplannedFirst", bits(c.unplannedFirst)); put("unplannedSecond", bits(c.unplannedSecond)); put("unplanned", strings(c.unplanned))
                put("illegal", buildJsonArray { c.illegal.forEach { add(strings(listOf(it.opponent, it.turn.title, it.words))) } })
                put("equal", c.equalWeights); put("size", c.sideSize); put("deadWords", c.deadWords())
                put("ordered", ordered); if (ordered) { put("guide", strings(SideCoverage.guideLines(c, ::cardName))); put("words", SideCoverage.words(c, ::cardName)) }
                put("item", EventCheck.coverage(c, ::cardName)?.let { strings(listOf(it.title, it.detail, "${it.ok} ${it.warning}")) } ?: JsonNull)
            }))
        }
        fun against(name: String, share: Int, first: SidePlan = SidePlan(), second: SidePlan = SidePlan()) = SideCoverage.Opponent(name, share, Matchup(name, name, first = first, second = second))
        val ones = plan(copies(1 to 1), copies(21 to 1))
        cover("none", deck, emptyList())
        // Two cards moved against most of the field, the more often moved read last; and two plans that are not legal.
        cover("two moved", deck, listOf(against("Made-up One", 60, plan(copies(3 to 1, 2 to 1), copies(24 to 1, 22 to 1))), against("Made-up Two", 40, plan(copies(2 to 1), copies(22 to 1)))))
        cover("two not legal", deck, listOf(against("Made-up One", 60, plan(copies(2 to 2), copies(22 to 1))), against("Made-up Two", 40, plan(copies(2 to 1), copies(22 to 2)))))
        cover("no plans", deck, listOf(SideCoverage.Opponent("Made-up One", 30, null), SideCoverage.Opponent("Made-up Two", 20, null)))
        cover("no shares", deck, listOf(against("Made-up One", 0, first = ones), against("Made-up Two", 0, first = ones), against("Made-up Three", 0, second = good)))
        cover("shares", deck, listOf(against("Made-up One", 40, good, plan(copies(2 to 2), copies(22 to 2))), against("Made-up Two", 25, ones, uneven), against("Made-up Three", 10), SideCoverage.Opponent("Made-up Four", 7, null)))
        cover("past the side", deck, listOf(against("Made-up One", 60, plan(copies(3 to 4), copies(24 to 2, 25 to 1, 41 to 1)), mainForExtra), against("Made-up One", 5, ones)))
        cover("one side card, half the field", Deck(main, emptyList(), ids(21)), listOf(against("Made-up One", 50, ones), against("Made-up Two", 50, plan(copies(2 to 1), copies(22 to 1)))))
        cover("every copy used", Deck(main, emptyList(), ids(21, 21)), listOf(against("Made-up One", 9, plan(copies(1 to 2), copies(21 to 2)), plan(copies(1 to 1), copies(21 to 1)))))
        cover("two plans past the deck", deck, listOf(against("Made-up One", 60, plan(copies(3 to 4), copies(24 to 2, 25 to 1, 41 to 1)), mainForExtra), against("Made-up Two", 30, second = plan(copies(4 to 5), copies(24 to 5)))))
        cover("a side card sided out", deck.copy(main = main + ids(21)), listOf(against("Made-up One", 9, plan(copies(21 to 1), copies(22 to 1)))))
        cover("none sided in, held apart", Deck(main, emptyList(), ids(21, 22, 23, 23, 24, 24, 24)), listOf(against("Made-up One", 9, plan(copies(1 to 1), copies(22 to 1)))))
        // Cards the side does not hold stand in the order a table of sixteen buckets walks them.
        cover("many past the side", Deck(main, emptyList(), ids(21)), listOf(against("Made-up One", 9, plan(copies(9 to 7), ids(57, 40, 33, 24, 41, 25, 58)))))
        ParityStir.made("sidings") { i, r ->
            fun some(from: List<CardId>, most: Int) = List(r.below(most + 1)) { from[r.below(from.size)] }
            fun plan() = SidePlan(some(main + deck.extra, 6), some(deck.side + ids(1, 41), 6))
            cover("random $i", deck, List(1 + r.below(6)) { k -> SideCoverage.Opponent("Made-up ${k + 1}", r.below(5) * 7, if (r.below(6) == 0) null else Matchup("$k", "$k", first = if (r.below(4) == 0) SidePlan() else plan(), second = if (r.below(4) == 0) SidePlan() else plan())) })
            emptyList<ParityCase>()
        }
    }

    private fun sheets(): List<ParityCase> = buildList {
        listOf("", "  ", "Madeup", "Madeup Player", " Ma de  up\t Player \u000b Name ", "Ma\u00a0de Up", "One\nTwo").let { it + ParityStir.texts("players", it.filter(String::isNotBlank), listOf(" ", "\t", "\u2003", "\u00a0", "\n", "-", "de")) }.forEachIndexed { i, n ->
            add(case("name/$i", "split-name", { put("name", n) }, DecklistSheet.splitName(n).let { strings(listOf(it.first, it.second)) }))
        }
        fun card(n: Int, name: String, type: String, frame: String) = Card(id(n), name, type, frame)
        val pool = listOf(
            card(1, "Made-up Sprite", "Effect Monster", "effect"), card(2, "Made-up Pot", "Spell Card", "spell"), card(3, "Made-up Gate", "Trap Card", "trap"),
            card(4, "Made-up Skill", "Skill Card", "skill"), card(11, "Made-up Dragon", "Fusion Monster", "fusion"),
        )
        val find: (CardId) -> Card? = { c -> pool.firstOrNull { it.id == c } }
        val decks = listOf(Deck(), Deck(copies(3 to 1, 1 to 2, 2 to 3, 30 to 2, 4 to 1, 1 to 1), copies(11 to 2), copies(3 to 2, 31 to 1)), Deck(copies(2 to 40)))
        val profile = PrepProfile("Madeup Player", "0000000000", "Nowhere")
        decks.forEachIndexed { i, d ->
            for (e in listOf(null, event("2027-01-10"))) {
                val c = Decklists.content(d, "Made-up Deck", find, profile, e)
                add(case("content/$i/${e != null}", "content", {
                    put("deck", deckJson(d)); put("event", e?.let(::eventJson) ?: JsonNull)
                    put("cards", buildJsonArray { pool.forEach { add(buildJsonObject { put("id", it.id.value); put("name", it.name); put("type", it.type); put("frame", it.frameType) }) } })
                }, buildJsonObject {
                    fun lines(l: List<DecklistSheet.Line>) = buildJsonArray { l.forEach { add("${it.count} ${it.name}") } }
                    put("fields", strings(listOf(c.playerName, c.cardGameId, c.country, c.eventName, c.eventDate, c.deckName)))
                    put("monsters", lines(c.monsters)); put("spells", lines(c.spells)); put("traps", lines(c.traps)); put("side", lines(c.side)); put("extra", lines(c.extra))
                    put("total", c.mainTotal); put("text", DecklistSheet.plainText(c))
                }))
            }
        }
        // The layout's own numbers are private to the sheet, so they are read off its class.
        fun number(name: String): Double = DecklistSheet::class.java.getDeclaredField(name).also { it.isAccessible = true }.getFloat(null).toDouble()
        val pages = DecklistSheet::class.java.getDeclaredMethod("pagesFor", List::class.java, Int::class.java).also { it.isAccessible = true }
        val height = DecklistSheet::class.java.getDeclaredMethod("columnHeight", Int::class.java).also { it.isAccessible = true }
        add(case("layout", "layout", {}, buildJsonObject {
            put("numbers", buildJsonArray { listOf("WIDTH", "HEIGHT", "ML", "MT", "CW", "GUTTER", "ROW", "NAME_SIZE", "NAME_MIN").forEach { add(bits(number(it))) } })
            put("rows", ints(listOf(DecklistSheet.MAIN_ROWS, DecklistSheet.SIDE_ROWS)))
            put("height", buildJsonArray { listOf(DecklistSheet.MAIN_ROWS, DecklistSheet.SIDE_ROWS).forEach { add(bits((height.invoke(DecklistSheet, it) as Float).toDouble())) } })
        }))
        for ((m, s, t, x, y) in listOf(listOf(0, 0, 0, 0, 0), listOf(20, 20, 20, 15, 15), listOf(21, 0, 0, 0, 0), listOf(0, 41, 0, 0, 0), listOf(0, 0, 61, 0, 0), listOf(0, 0, 0, 16, 0), listOf(3, 0, 0, 0, 31))) {
            fun lines(n: Int) = List(n) { DecklistSheet.Line(1, "Made-up $it") }
            fun of(n: Int, rows: Int) = pages.invoke(DecklistSheet, lines(n), rows) as Int
            val most = maxOf(1, maxOf(of(m, 20), of(s, 20), of(t, 20)), maxOf(of(x, 15), of(y, 15)))
            add(case("pages/$m-$s-$t-$x-$y", "pages", { put("lines", ints(listOf(m, s, t, x, y))) }, buildJsonObject { put("pages", most) }))
        }
    }

    // ---- prep-odds ----------------------------------------------------------------------------------------------------

    private fun rateJson(r: TestStats.Rate): JsonArray = ints(listOf(r.wins, r.games))
    private fun rateOf(w: Int, g: Int) = TestStats.Rate(w, g)

    private fun rowJson(r: TestStats.Row): JsonObject = buildJsonObject {
        put("opponent", r.opponent); put("name", r.name)
        put("rates", buildJsonArray { listOf(r.first, r.second, r.preSide, r.postSide, r.all, r.preFirst, r.preSecond, r.postFirst, r.postSecond).forEach { add(rateJson(it)) } })
        put("minutes", r.avgMinutes?.let(::bits) ?: JsonNull)
    }

    private fun intervalJson(i: MatchMath.Interval, exact: Boolean = false): JsonObject = buildJsonObject {
        put("point", bits(i.point)); put("low", if (exact) bits(i.low) else near(i.low)); put("high", if (exact) bits(i.high) else near(i.high))
    }

    private fun rates(): List<ParityCase> = buildList {
        val rs = listOf(rateOf(0, 0), rateOf(0, 3), rateOf(3, 3), rateOf(1, 2), rateOf(7, 10), rateOf(25, 29), rateOf(1, 1), rateOf(0, 1), rateOf(48, 100), rateOf(500, 1000))
        for (r in rs) add(case("rate/${r.wins}-${r.games}", "rate", { put("rate", rateJson(r)) }, buildJsonObject {
            put("pct", bits(r.pct))
            put("wilson", buildJsonArray { listOf(1.96, 1.0, 1.2815515655446004).forEach { z -> r.wilson(z).let { add(bits(it.first)); add(bits(it.second)) } } })
            put("plus", rateJson(r + rateOf(2, 5))); put("words", MatchupLedger.rateWords(r)); put("shrunk", bits(MatchMath.shrunk(r)))
            put("smooth", buildJsonArray { listOf(0.5 to 4, 0.3 to 0, 0.75 to 10, 0.4 to -3).forEach { (p, w) -> add(bits(TestStats.smooth(r, p, w))) } })
        }))
        for (a in rs) for (b in rs) if ((a.games + b.wins) % 2 == 0) {
            val d = MatchupLedger.difference(a, b)
            add(case("difference/${a.wins}-${a.games}/${b.wins}-${b.games}", "difference", { put("a", rateJson(a)); put("b", rateJson(b)) }, d?.let {
                buildJsonObject { put("points", bits(it.points)); put("low", bits(it.low)); put("high", bits(it.high)); put("clear", it.clear); put("words", MatchupLedger.differenceWords(it)) }
            } ?: JsonNull))
        }
        for ((a, b, grid) in listOf(Triple(rs[0], rs[0], 100), Triple(rs[4], rs[1], 100), Triple(rs[5], rs[3], 40), Triple(rs[2], rs[8], 60), Triple(rs[6], rs[7], 1), Triple(rs[1], rs[2], 100))) {
            for (level in listOf(0.95, 0.5)) add(case("best-of-three/${a.wins}-${a.games}/${b.wins}-${b.games}/$grid/$level", "best-of-three", { put("a", rateJson(a)); put("b", rateJson(b)); put("grid", grid); put("level", bits(level)) },
                // The number answered is always one of the lattice's, walked to exactly.
                intervalJson(MatchMath.bestOfThree(a, b, level, grid), exact = true)))
        }
        for ((k, n, p) in listOf(Triple(0, 10, 0.2), Triple(3, 10, 0.0), Triple(3, 10, 1.0), Triple(3, 10, 0.2), Triple(10, 10, 0.9), Triple(11, 10, 0.9), Triple(40, 400, 0.08), Triple(1, 1, 0.5), Triple(5, 9, 0.999))) {
            add(case("binomial/$k/$n/$p", "binomial", { put("k", k); put("n", n); put("p", bits(p)) }, near(TestStats.binomialAtLeast(k, n, p))))
        }
    }

    private fun matches(): List<ParityCase> = buildList {
        val given = listOf(doubleArrayOf(0.5, 0.5, 0.5, 0.5), doubleArrayOf(0.7, 0.4, 0.6, 0.35), doubleArrayOf(1.0, 0.0, 1.0, 0.0), doubleArrayOf(0.0, 0.0, 0.0, 0.0), doubleArrayOf(0.35, 0.8, 0.25, 0.9), doubleArrayOf(0.62, 0.41, 0.9, 0.1))
        given.forEachIndexed { i, r ->
            add(case("match/$i", "match", { put("rates", all(r)) }, buildJsonObject {
                put("win", buildJsonArray { listOf(true, false).forEach { f -> add(bits(TestStats.matchWin(r[0], r[1], r[2], r[3], f))); add(bits(TestStats.matchWin(r[0], r[1], f))) } })
                put("timed", buildJsonArray { for (fits in listOf(-1, 0, 1, 2, 3, 4)) for (f in listOf(true, false)) add(bits(TestStats.matchWinTimed(r[0], r[1], r[2], r[3], fits, f))) })
            }))
        }
        val lengths = listOf(null, -3.0, 0.0, 5.0, 16.6, 16.7, 25.0, 25.5, 50.0, 50.1, 1e-9)
        add(case("fits", "fits", { put("minutes", buildJsonArray { lengths.forEach { add(it?.let(::bits) ?: JsonNull) } }) }, buildJsonArray { lengths.forEach { l -> add(ints(listOf(TestStats.gamesThatFit(l), TestStats.gamesThatFit(l, 40), TestStats.gamesThatFit(l, 0)))) } }))
        listOf(TestStats.TurnCall(0.8, 3), TestStats.TurnCall(0.7999, 3), TestStats.TurnCall(1 - 0.8, 9), TestStats.TurnCall(0.21, 9), TestStats.TurnCall(0.5, 0), TestStats.TurnCall(0.05, 1)).forEachIndexed { i, c ->
            add(case("call/$i", "call", { put("better", bits(c.secondBetter)); put("games", c.games) }, buildJsonObject { put("choice", c.choice()); put("sure", c.choice(0.95)); put("words", EventOdds.callWords(c)) }))
        }
        val steps = listOf(PracticePlan.Step("k", "Made-up One", PracticePlan.Kind.G1_FIRST, 5, 20.0, 16.4), PracticePlan.Step("k", "Made-up One", PracticePlan.Kind.SIDED_SECOND, 5, 20.0, 20.7), PracticePlan.Step("k", "Made-up One", PracticePlan.Kind.G1_SECOND, 1, 20.0, 17.5), PracticePlan.Step("k", "k", PracticePlan.Kind.G1_SECOND, 1, 20.0, 17.5))
        steps.forEachIndexed { i, s -> add(case("step/$i", "step", { put("name", s.name); put("kind", s.kind.ordinal); put("games", s.games); put("before", bits(s.before)); put("after", bits(s.after)) }, buildJsonObject { put("words", PracticePlan.words(s)); put("named", s.named { "Made-up Two" }.name); put("gain", bits(s.gain)) })) }
        listOf(MatchMath.Interval(0.49, 0.411, 0.584) to 37, MatchMath.Interval(0.495, 0.0, 1.0) to 1, MatchMath.Interval(0.5, 0.405, 0.505) to 0).forEachIndexed { i, (iv, n) ->
            add(case("odds-words/$i", "odds-words", { put("point", bits(iv.point)); put("low", bits(iv.low)); put("high", bits(iv.high)); put("games", n) }, buildJsonObject { put("words", EventOdds.words(iv, n)) }))
        }
    }

    /** A game log drawn from [seed]: a few opponents, turns, sides, results, lengths, reasons and cards. */
    private fun log(seed: Long, n: Int, rounds: Boolean = false, reach: Int = 4): List<TestGame> {
        val mix = SplitMix(seed)
        val opponents = listOf("o1" to "Made-up One", "o2" to "Made-up Two", "Made-up Mine" to "Made-up Mine", "o3" to " ", "o4" to "made-up alpha", "o5" to "Made-up Zed").take(reach)
        return List(n) { i ->
            val (o, name) = opponents[mix.below(opponents.size)]
            val strong = opponents.indexOfFirst { it.first == o } * 12 + 30
            val round = if (rounds && mix.below(3) > 0) 1 + mix.below(4) else null
            TestGame(
                id = "g$i", at = 1_000L + mix.below(5 * n), deckId = listOf("d1", "d1", "d1", "d2", null)[mix.below(5)], opponent = o,
                opponentName = if (name.isBlank() || mix.below(5) > 0) name else "$name II", turn = if (mix.below(2) == 0) "FIRST" else "SECOND", game = 1 + mix.below(3),
                result = if (mix.below(12) == 0) "D" else if (mix.below(100) < strong) "W" else "L",
                reason = listOf(null, "BRICK", "TIME", null, "OUTPLAYED")[mix.below(5)],
                keyCards = List(mix.below(3)) { BASE + 1 + mix.below(5) }, minutes = if (mix.below(3) > 0) 8 + mix.below(20) else null,
                eventId = round?.let { listOf("e1", "e2")[mix.below(2)] }, round = round,
                deckPrint = listOf(null, "p1", "p2")[mix.below(3)], source = listOf(null, "person", "ai", "self", "lounge", "ai-vs-ai", "other")[mix.below(7)],
                opening = if (mix.below(2) == 0) List(5) { BASE + 1 + mix.below(6) } else null,
            )
        }
    }

    private fun gamesJson(gs: List<TestGame>): JsonElement = json.encodeToJsonElement(ListSerializer(TestGame.serializer()), gs)
    private fun stepJson(s: PracticePlan.Step): JsonObject = buildJsonObject {
        put("opponent", s.opponent); put("name", s.name); put("kind", s.kind.name); put("games", s.games); put("before", bits(s.before)); put("after", bits(s.after))
    }

    /** Steps in order of their gain, no two of different gain nearer than a thousandth of a point part: `sqrt` is exact, so is the order. */
    private fun stepsJson(ss: List<PracticePlan.Step>): JsonArray = buildJsonArray { ss.forEach { add(stepJson(it)) } }

    private fun logs(): List<ParityCase> = buildList {
        val sets = listOf(emptyMap(), mapOf("o1" to 30, "o2" to 20, "Made-up Mine" to 15), mapOf("o2" to 60, "nobody" to 40), mapOf("o1" to 0, "o3" to -4), mapOf("o1" to 100))
        val sizes = listOf(0, 1, 2, 3, 5, 8, 13, 21, 34, 55, 90, 150)
        fun of(n: String, games: List<TestGame>): List<ParityCase> = buildList {
            for (deck in listOf(null, "d1")) {
                val rows = TestStats.matrix(games, deck)
                add(case("log/$n/$deck", "log", { put("games", gamesJson(games)); put("deck", deck); put("shares", buildJsonArray { sets.forEach { add(shares(it)) } }) }, buildJsonObject {
                    put("rows", buildJsonArray { rows.forEach { add(rowJson(it)) } })
                    put("against", buildJsonArray { (rows + null).forEach { r -> add(bits(TestStats.matchAgainst(r))); add(bits(TestStats.matchAgainst(r, 0.4, 7, timed = true))) } })
                    put("smoothed", buildJsonArray { (rows + null).forEach { r -> add(all(TestStats.smoothed(r))); add(all(TestStats.smoothed(r, 0.35, 2))); add(all(TestStats.rates(r) { it?.pct ?: 0.25 })) } })
                    put("calls", buildJsonArray { (rows + null).forEach { r -> val c = TestStats.turnCall(r); clearPct(c.secondBetter); clearPct(1 - c.secondBetter); add(buildJsonObject { put("better", near(c.secondBetter)); put("games", c.games); put("words", EventOdds.callWords(c)) }) } })
                    put("risk", strings(TestStats.timeRisk(rows))); put("risk60", strings(TestStats.timeRisk(rows, 60)))
                    put("expected", buildJsonArray { sets.forEach { s ->
                        add(bits(TestStats.expected(rows, s)))
                        add(bits(TestStats.expected(rows, s, 0.45, 6, TestStats.Other(25, 0.42), timed = true)))
                        add(bits(TestStats.expected(rows, s, other = TestStats.Other(0, 0.9))))
                    } })
                    put("steps", buildJsonArray { sets.forEach { s -> add(stepsJson(PracticePlan.steps(rows, s))); add(stepsJson(PracticePlan.steps(rows, s, 12, TestStats.Other(40, 0.5)).take(3))) } })
                    put("field", buildJsonArray { sets.forEach { s ->
                        add(intervalJson(MatchMath.field(rows, s, draws = 300)))
                        add(intervalJson(MatchMath.field(rows, s, draws = 120, seed = 9, level = 0.8, other = TestStats.Other(25, 0.42), timed = true)))
                    } })
                }))
            }
            val byCard = TestStats.byCard(games)
            add(case("cards/$n", "by-card", { put("games", gamesJson(games)) }, buildJsonArray { byCard.forEach { add(buildJsonArray { add(it.card); add(rateJson(it.opened)); add(rateJson(it.decided)); add(it.games) }) } }))
            for ((a, b) in listOf(0.09 to 0.04, 0.0 to 0.0, 0.7 to 0.9, 0.2 to 0.15)) {
                val k = TestStats.bricks(games, a, b)
                add(case("bricks/$n/$a", "bricks", { put("games", gamesJson(games)); put("first", bits(a)); put("second", bits(b)) }, k?.let {
                    if (it.pAtLeast >= 0.01) clearPct(it.pAtLeast)
                    buildJsonObject { put("bricked", it.bricked); put("games", it.games); put("expected", bits(it.expected)); put("p", near(it.pAtLeast)); put("tooMany", it.tooMany); put("words", TestStats.brickWords(it)) }
                } ?: JsonNull))
            }
        }
        sizes.forEachIndexed { i, n -> addAll(of("$n", log(0x10A0L + i, n, reach = 2 + i % 5))) }
        addAll(ParityStir.made("games") { i, r -> of("random $i", log(r.next(), r.below(60), rounds = r.below(2) == 0, reach = 1 + r.below(6))) })
        // Two games at one moment, the first keeps the name; a card named twice in a game counts once.
        val tied = listOf(
            game("a", 5, name = "Made-up First"), game("b", 5, name = "Made-up Second", result = "D"), game("c", 4, name = "Made-up Third", result = "L"),
            game("d", 9, opponent = "o2", name = "").copy(minutes = 20, keyCards = listOf(BASE + 1, BASE + 1), opening = listOf(BASE + 2, BASE + 2, BASE + 1)),
            game("e", 9, opponent = "o3", name = "\u0130o", turn = "SIDEWAYS").copy(minutes = 11, game = 0), game("f", 9, opponent = "o4", name = "ib").copy(minutes = 16),
        )
        add(case("tied", "by-card", { put("games", gamesJson(tied)) }, buildJsonArray { TestStats.byCard(tied).forEach { add(buildJsonArray { add(it.card); add(rateJson(it.opened)); add(rateJson(it.decided)); add(it.games) }) } }))
        // A turn that is neither counts as going second.
        TestStats.bricks(tied, 0.7, 0.2)!!.let { add(case("tied/bricks", "bricks", { put("games", gamesJson(tied)); put("first", bits(0.7)); put("second", bits(0.2)) }, buildJsonObject { put("bricked", it.bricked); put("games", it.games); put("expected", bits(it.expected)); put("p", near(it.pAtLeast)); put("tooMany", it.tooMany); put("words", TestStats.brickWords(it)) })) }
        add(case("tied/matrix", "matrix", { put("games", gamesJson(tied)) }, buildJsonArray { TestStats.matrix(tied).forEach { add(rowJson(it)) } }))
        val mine = listOf(game("a", 1, opponent = " MADE-UP Mine "), game("b", 2, opponent = "d1"), game("c", 3, opponent = "o1"), game("d", 4, opponent = ""))
        for ((i, m) in listOf<Pair<String?, List<String>>>("d1" to listOf("Made-up mine", " "), null to listOf("Made-up mine"), "d1" to emptyList(), "d1" to listOf("  "), "o1" to listOf("o1", "d1 ")).withIndex()) {
            add(case("mirrored/$i", "mirrored", { put("games", gamesJson(mine)); put("mine", m.first); put("names", strings(m.second)) }, strings(TestStats.mirrored(mine, m.first, m.second).map { it.opponent })))
        }
        val entries = listOf(WebEntry("a", mine = true, share = 10), WebEntry("b"), WebEntry("c", share = 0), WebEntry("d", share = -1), WebEntry("e", share = 5), WebEntry("a", share = 12))
        add(case("field", "field", { put("entries", entriesJson(entries)) }, shares(TestStats.field(entries))))
    }

    private fun entriesJson(es: List<WebEntry>): JsonElement = json.encodeToJsonElement(ListSerializer(WebEntry.serializer()), es)

    private fun events(): List<ParityCase> = buildList {
        val field = listOf(WebEntry("o1", share = 30), WebEntry("o2", share = 25), WebEntry("d1", mine = true, share = 15), WebEntry("o4", share = 12), WebEntry("o5"))
        val evs = listOf(event("2027-01-10"), event("2027-01-10", attendance = 180, tier = 3), event("2027-01-10", attendance = 60, otherShare = 18, otherWin = 44, countTime = true), event("2027-01-10", attendance = 5, otherShare = 5, otherWin = 130), event("2027-01-10", attendance = 900, tier = 2, otherShare = -3, otherWin = 90))
        fun read(i: String, games: List<TestGame>, es: List<WebEntry>, e: PrepEvent, mine: String?, name: String?) {
            val r = EventOdds.read(games, es, e, mine, name, draws = 200)
            add(case("event/$i", "event", { put("games", gamesJson(games)); put("entries", entriesJson(es)); put("event", eventJson(e)); put("mine", mine); put("name", name) }, buildJsonObject {
                put("rows", buildJsonArray { r.rows.forEach { add(rowJson(it)) } }); put("shares", shares(r.shares)); put("interval", r.interval?.let { intervalJson(it) } ?: JsonNull)
                put("games", r.games); put("other", r.other?.let { buildJsonArray { add(it.share); add(bits(it.matchWin)) } } ?: JsonNull)
                put("rounds", r.swiss?.rounds); put("cut", r.cut?.let(::bits) ?: JsonNull); put("record", r.cutRecord); put("next", r.next?.let(::stepJson) ?: JsonNull)
                put("calls", buildJsonArray { r.calls.forEach { (k, c) -> add(buildJsonObject { put("opponent", k); put("better", near(c.secondBetter)); put("games", c.games) }) } })
                put("nextWords", r.next?.let(PracticePlan::words))
            }))
        }
        var i = 0
        for (n in listOf(0, 12, 60)) for ((e, es) in evs.map { it to field } + (evs[1] to emptyList())) for ((mine, name) in listOf("d1" to "Made-up Mine", null to null)) {
            i++
            read("$i", log(0xE0L + n + i % 3, n, rounds = i % 2 == 0, reach = 6), es, e, mine, name)
        }
        ParityStir.made("events") { n, r ->
            val e = event("2027-01-10", tier = r.below(5), attendance = r.below(4) * r.below(400), otherShare = r.below(3) * r.below(60), otherWin = r.below(101), countTime = r.below(2) == 0)
            val es = field.filter { r.below(5) > 0 }.map { it.copy(share = if (r.below(5) == 0) null else r.below(60)) }
            read("random $n", log(r.next(), r.below(80), rounds = r.below(2) == 0, reach = 1 + r.below(6)), es, e, listOf("d1", "o2", null)[r.below(3)], listOf("Made-up Mine", "Made-up One", null)[r.below(3)])
            emptyList<ParityCase>()
        }
        add(case("event/defaults", "event-defaults", { put("games", gamesJson(log(0xE0L, 40))); put("entries", entriesJson(field)); put("event", eventJson(evs[1])) },
            EventOdds.read(log(0xE0L, 40), field, evs[1], "d1", "Made-up Mine").interval!!.let { intervalJson(it) }))
    }

    private fun scoreJson(s: Backtest.Score): JsonObject = buildJsonObject {
        put("calls", buildJsonArray { s.calls.forEach { c -> add(buildJsonObject {
            put("event", c.event); put("round", c.round); put("opponent", c.opponent); put("name", c.name); put("at", c.at); put("said", bits(c.said)); put("won", c.won); put("before", c.before); put("error", bits(c.error))
        }) } })
        put("numbers", all(doubleArrayOf(s.brier, s.skill, s.ece)))
        put("bins", buildJsonArray { s.bins.forEach { b -> add(buildJsonArray { add(b.n); listOf(b.from, b.to, b.said, b.won).forEach { add(bits(it)) } }) } })
        put("matchups", buildJsonArray { s.matchups.forEach { m -> add(buildJsonArray { add(m.opponent); add(m.name); add(m.calls); listOf(m.brier, m.said, m.won).forEach { add(bits(it)) } }) } })
        put("undecided", s.undecided); put("words", Backtest.words(s))
    }

    private fun rounds(): List<ParityCase> = buildList {
        val written = listOf(0, 3, 10, 25, 60, 120, 200).withIndex().map { (i, n) -> "$n" to log(0xBACL + i, n, rounds = true, reach = 2 + i % 5) }
        for ((n, games) in written + ParityStir.made("rounds") { i, r -> listOf("random $i" to log(r.next(), r.below(90), rounds = true, reach = 1 + r.below(6))) }) {
            for (deck in listOf(null, "d1")) add(case("rounds/$n/$deck", "rounds", { put("games", gamesJson(games)); put("deck", deck) }, scoreJson(Backtest.score(games, deck))))
        }
        fun called(said: Double, won: Boolean, o: String = "o1", name: String = "Made-up $o") = Backtest.Call("e", 1, o, name, 5, said, won, 0)
        val given = listOf(
            listOf(called(0.35, true)), listOf(called(0.5, true), called(0.65, false), called(1.0, true), called(0.0, false)),
            List(9) { called(0.8, true) }, List(10) { called(0.8, true) }, List(10) { called(0.8, it % 2 == 0) }, List(10) { called(0.5, it % 2 == 0) },
            listOf(called(0.4, true, "b", "made-up b"), called(0.4, true, "a", "Made-up A"), called(0.6, false, "c"), called(0.7, true, "c", "Made-up later")),
        )
        given.forEachIndexed { i, cs -> for (u in listOf(0, 1, 3)) add(case("scored/$i/$u", "scored", {
            put("calls", buildJsonArray { cs.forEach { c -> add(buildJsonArray { add(c.opponent); add(c.name); add(bits(c.said)); add(c.won) }) } }); put("undecided", u)
        }, scoreJson(Backtest.score(cs, u)))) }
        // A round begun as another of its games was logged reads only what came strictly before it.
        val close = listOf(game("a", 5), game("b", 10).copy(eventId = "e", round = 2), game("c", 10), game("d", 12).copy(eventId = "e", round = 2, result = "L", game = 2), game("e", 13).copy(eventId = "e", round = 2, game = 3, opponentName = " "), game("f", 9, deck = "d2"))
        add(case("rounds/close", "rounds", { put("games", gamesJson(close)); put("deck", null as String?) }, scoreJson(Backtest.score(close))))
    }

    private fun seat(name: String, deck: String?, player: String, deckName: String = "Made-up $deck", print: String? = null, model: String? = null, connection: String? = null) =
        ResultSeat(name, deck, deckName, player, connection = connection, model = model, deckPrint = print)

    private fun recordJson(r: DuelResult): JsonObject = buildJsonObject {
        put("id", r.id); put("ended", r.ended); put("first", r.first); put("winner", r.winner); put("whatIf", r.whatIf); put("kind", r.kind)
        put("seats", buildJsonArray { r.seats.forEach { s -> add(buildJsonObject {
            put("name", s.name); put("deck", s.deckId); put("deckName", s.deckName); put("player", s.player); put("connection", s.connection); put("model", s.model); put("print", s.deckPrint)
        }) } })
    }

    private fun ledgers(): List<ParityCase> = buildList {
        val lounge = DuelResult.LOUNGE
        val ai = DuelResult.AI_VS_AI
        val records = listOf(
            DuelResult("r1", ended = 40, seats = listOf(seat("Made-up Host", "d1", "person", print = "p1"), seat("Made-up Guest", "x1", "guest")), first = 0, winner = 0, kind = lounge),
            DuelResult("r2", ended = 41, seats = listOf(seat("Made-up Guest", "x1", "guest", deckName = " "), seat("Made-up Host", "d1", "person")), first = 0, winner = 0, kind = lounge),
            DuelResult("r3", ended = 42, seats = listOf(seat("Made-up Host", "d1", "guest"), seat("Made-up Other", "d1", "person", print = "p2")), first = 1, winner = null, kind = lounge),
            DuelResult("r4", ended = 43, seats = listOf(seat("Made-up Host", "d1", "person"), seat("Ai", null, "ai", deckName = "")), first = 1, winner = 1, kind = lounge),
            DuelResult("r5", ended = 44, seats = listOf(seat("North", "d1", "ai", model = "made-up model", connection = "Made-up line", print = "p1"), seat("South", "d1", "ai", model = " ", connection = "Made-up line")), winner = 0, kind = ai),
            DuelResult("r6", ended = 45, seats = listOf(seat("North", "x1", "ai", connection = ""), seat("South", "d0", "ai", print = "p0")), winner = 1, kind = ai),
            DuelResult("r7", ended = 46, seats = listOf(seat("North", "d1", "person"), seat("South", "x1", "person")), kind = null, winner = 0),
            DuelResult("r8", ended = 47, seats = listOf(seat("North", "d1", "person"), seat("South", "x1", "person")), kind = lounge, whatIf = true),
            DuelResult("r9", ended = 48, seats = listOf(seat("North", "d1", "person")), kind = lounge),
            DuelResult("r10", ended = 49, seats = listOf(seat("North", "x1", "person"), seat("South", "x2", "person")), kind = lounge),
            DuelResult("r11", ended = 50, seats = listOf(seat("North", "d1", "person"), seat("South", "x2", "person"), seat("East", "x3", "person")), kind = lounge),
            DuelResult("r1", ended = 39, seats = listOf(seat("Made-up Host", "d1", "person"), seat("Made-up Twin", "x4", "guest")), first = 5, winner = 5, kind = lounge),
            DuelResult("r12", ended = 51, seats = listOf(seat("North", "d1", "person"), seat("South", "x2", "person")), kind = "self-play"),
        )
        for (deck in listOf("d1", "x1", "d0", "none")) add(case("records/$deck", "records", { put("records", buildJsonArray { records.forEach { add(recordJson(it)) } }); put("deck", deck) }, gamesJson(MatchupLedger.fromRecords(records, deck))))
        val prep = log(0x1EDL, 30) + listOf(game("record:r1:0", 7), game("old", 3, deck = "d0").copy(deckPrint = "p0"), game("older", 2, deck = "d0").copy(deckPrint = "p9"))
        for ((i, lineage) in listOf(emptyList(), listOf("d0" to "p0"), listOf("d0" to "p0", "d2" to "p1", "x1" to "p0")).withIndex()) {
            val got = MatchupLedger.gather(prep, records, "d1", lineage)
            add(case("gather/$i", "gather", { put("prep", gamesJson(prep)); put("records", buildJsonArray { records.forEach { add(recordJson(it)) } }); put("lineage", buildJsonArray { lineage.forEach { add(strings(listOf(it.first, it.second))) } }) }, gamesJson(got)))
            for (extra in listOf(emptyList(), listOf("ai"), listOf("self", "ai-vs-ai", "other"))) add(case("select/$i/${extra.size}", "select", { put("games", gamesJson(got)); put("extra", strings(extra)) }, buildJsonObject {
                val kept = MatchupLedger.select(got, extra)
                put("ids", strings(kept.map { it.id }))
                put("sources", buildJsonArray { MatchupLedger.bySource(kept).forEach { s -> add(buildJsonArray { add(s.source); add(rateJson(s.rate)); add(s.people); add(MatchupLedger.sourceName(s.source)) }) } })
                put("versions", buildJsonArray { MatchupLedger.byVersion(kept).forEach { v -> add(buildJsonArray { add(v.print); add(rateJson(v.all)); add(rateJson(v.first)); add(rateJson(v.second)); add(v.last) }) } })
            }))
        }
        for (s in listOf("people", "ai", "self", "ai-vs-ai", "lounge", "person", "")) add(case("source/$s", "source", { put("source", s) }, buildJsonObject { put("name", MatchupLedger.sourceName(s)) }))
        for ((i, d) in listOf(MatchupLedger.Difference(12.4, -4.2, 27.0), MatchupLedger.Difference(-0.4, -9.5, -0.5), MatchupLedger.Difference(0.5, 0.0, 3.5), MatchupLedger.Difference(8.0, 0.2, 15.0)).withIndex()) {
            add(case("words/$i", "difference-words", { put("points", bits(d.points)); put("low", bits(d.low)); put("high", bits(d.high)) }, buildJsonObject { put("words", MatchupLedger.differenceWords(d)); put("clear", d.clear) }))
        }
        add(case("versions/one-moment", "select", { put("games", gamesJson(listOf(game("a", 5).copy(deckPrint = "p1"), game("b", 5), game("c", 4).copy(deckPrint = "p1")))); put("extra", strings(emptyList())) }, buildJsonObject {
            val kept = listOf(game("a", 5).copy(deckPrint = "p1"), game("b", 5), game("c", 4).copy(deckPrint = "p1"))
            put("ids", strings(kept.map { it.id })); put("sources", buildJsonArray { MatchupLedger.bySource(kept).forEach { s -> add(buildJsonArray { add(s.source); add(rateJson(s.rate)); add(s.people); add(MatchupLedger.sourceName(s.source)) }) } })
            put("versions", buildJsonArray { MatchupLedger.byVersion(kept).forEach { v -> add(buildJsonArray { add(v.print); add(rateJson(v.all)); add(rateJson(v.first)); add(rateJson(v.second)); add(v.last) }) } })
        }))
        add(case("sources/draws alone", "select", { put("games", gamesJson(listOf(game("a", 5), game("b", 6, result = "D").copy(source = "ai-vs-ai"), game("c", 7, result = "D").copy(source = "ai")))); put("extra", strings(listOf("ai", "ai-vs-ai"))) }, buildJsonObject {
            val kept = listOf(game("a", 5), game("b", 6, result = "D").copy(source = "ai-vs-ai"), game("c", 7, result = "D").copy(source = "ai"))
            put("ids", strings(kept.map { it.id })); put("sources", buildJsonArray { MatchupLedger.bySource(kept).forEach { s -> add(buildJsonArray { add(s.source); add(rateJson(s.rate)); add(s.people); add(MatchupLedger.sourceName(s.source)) }) } })
            put("versions", buildJsonArray { MatchupLedger.byVersion(kept).forEach { v -> add(buildJsonArray { add(v.print); add(rateJson(v.all)); add(rateJson(v.first)); add(rateJson(v.second)); add(v.last) }) } })
        }))
    }

    private fun opponents(): List<ParityCase> = buildList {
        fun opp(id: String, name: String, cards: List<Int>, covers: List<Int> = emptyList()) = OpponentMatch.Opponent(id, name, cards.map(::id).toSet(), covers.map(::id))
        val today = listOf(
            opp("n1", "Made-up One", listOf(1, 2, 3, 4, 5, 50, 51)), opp("n2", "Made-up Two", listOf(6, 7, 8, 50, 51), listOf(6, 7)),
            opp("n3", " made-up THREE", emptyList(), listOf(20, 21, 22)), opp("n4", "Made-up One", listOf(1, 2, 3, 9, 10, 50)),
        )
        val known = mapOf("old1" to listOf(6, 7, 60, 61, 62, 63), "old2" to emptyList(), "old3" to listOf(1, 2, 3, 4, 5))
        fun of(i: Int, o: String, name: String, cs: List<Int>?) = game("g$i", i.toLong(), opponent = o, name = name).copy(opponentCards = cs?.map { BASE + it })
        val games = listOf(
            of(1, "n1", "Made-up One", listOf(6, 7, 8)), of(2, "x", "Elsewhere", listOf(1, 2, 3, 4, 5, 50, 51)), of(3, "x", "Elsewhere", listOf(5, 4, 3, 2, 2, 1, 70)),
            of(4, "old1", "Elsewhere", null), of(5, "old1", "Elsewhere", emptyList()), of(6, "old2", "Made-up Two", null), of(7, "old2", "MADE-UP three ", null), of(8, "old3", "Made-up Two", null),
            of(9, "Made-up two", "", null), of(10, "nobody", " ", null), of(11, "x", "Elsewhere", listOf(20, 21, 22, 23)), of(12, "x", "Elsewhere", listOf(20, 21)), of(13, "x", "Elsewhere", listOf(50, 51)),
            of(14, "x", "Made-up One", listOf(80, 81)), of(15, "x", "Elsewhere", listOf(1, 2, 3, 9, 50, 10, 5)),
        )
        fun input(o: List<OpponentMatch.Opponent>): JsonObjectBuilder.() -> Unit = {
            put("opponents", buildJsonArray { o.forEach { add(buildJsonObject { put("id", it.id); put("name", it.name); put("cards", cards(it.cards)); put("covers", cards(it.covers)) }) } })
            put("known", buildJsonArray { known.forEach { (k, v) -> add(buildJsonObject { put("id", k); put("cards", cards(v.map(::id))) }) } })
        }
        fun fold(name: String, o: List<OpponentMatch.Opponent>, games: List<TestGame>, include: Boolean) {
            val f = OpponentMatch.fold(games, o, { known[it]?.map(::id)?.toSet() }, include)
            add(case("fold/$name/$include", "fold", { input(o)(); put("games", gamesJson(games)); put("include", include) }, buildJsonObject {
                put("games", gamesJson(f.games)); put("earlier", buildJsonArray { f.earlier.toSortedMap().forEach { (k, n) -> add(buildJsonArray { add(k); add(n) }) } }); put("total", f.earlierTotal); put("included", f.included)
                put("weights", buildJsonArray { OpponentMatch.weights(o).toSortedMap(compareBy { it.value }).forEach { (c, w) -> add(buildJsonArray { add(c.value); add(near(w)) }) } })
            }))
        }
        for ((i, o) in listOf(emptyList(), today, today.take(1), today.reversed(), today.drop(2)).withIndex()) for (include in listOf(true, false)) fold("$i", o, games, include)
        // Half of a list's cards, all that a game showed, is enough; of two lists alike the first; a list with no name is nobody's.
        fold("half", listOf(opp("h1", "Made-up Half", listOf(1, 2, 3, 4))), listOf(of(1, "x", "Elsewhere", listOf(1, 2)), of(2, "x", "Elsewhere", listOf(1))), true)
        fold("twins", listOf(opp("t1", "Made-up Twin", listOf(1, 2, 3)), opp("t2", "Made-up Other", listOf(1, 2, 3))), listOf(of(1, "x", "Elsewhere", listOf(1, 2, 3))), true)
        fold("nameless", listOf(opp("b1", " ", emptyList())), listOf(of(1, " ", "", null)), true)
        fold("a crowd", List(60) { opp("c$it", "Made-up $it", listOf(1, 10 + it)) }, listOf(of(1, "x", "Elsewhere", listOf(1, 15))), true)
        for (n in listOf(-1, 0, 1, 4)) add(case("earlier/$n", "earlier", { put("n", n) }, buildJsonObject { put("in", OpponentMatch.words(n, true)); put("out", OpponentMatch.words(n, false)) }))
        val lists = listOf(emptyList(), listOf(1), listOf(1, 2, 3), listOf(3, 2, 9), listOf(4, 5))
        for ((i, a) in lists.withIndex()) for ((j, b) in lists.withIndex()) {
            val w = mapOf(id(1) to 0.1, id(2) to 0.7, id(3) to 0.05)
            add(case("alike/$i/$j", "alike", { put("a", ints(a)); put("b", ints(b)) }, bits(com.kaiharimoto.mastertool.core.ai.meta.FieldBuilder.similarity(a.map(::id).toSet(), b.map(::id).toSet(), w))))
        }
    }
}

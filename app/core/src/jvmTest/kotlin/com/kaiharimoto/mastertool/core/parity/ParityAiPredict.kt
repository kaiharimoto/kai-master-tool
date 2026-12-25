package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.BrainMeasure
import com.kaiharimoto.mastertool.core.ai.brain.BrainPairs
import com.kaiharimoto.mastertool.core.ai.brain.BrainSeries
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.predict.PredictionLog
import com.kaiharimoto.mastertool.core.ai.predict.Predictions
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.duel.record.AiPlay
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import com.kaiharimoto.mastertool.core.prep.Backtest
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/*
 * R6.4a, `ai-predict`: what Ai and its work are graded by, never by Ai. Its stated chances as they are kept, settled from
 * the duels and the rounds and scored; the person's one-tap word, a line a tap; and whether its brain makes it play
 * better: the paired games planned, read back from the records, and the measures in words.
 */
internal object ParityAiPredict {
    private const val DAY = 86_400_000L
    private val plain = Json { }
    private fun <T> texts(s: KSerializer<T>, all: List<T>) = all.map { plain.encodeToString(s, it) }
    private fun said(all: List<Prediction>) = texts(Prediction.serializer(), all)

    fun lane(): ParityLane {
        val a = Asking()
        predictions(a)
        scores(a)
        feedback(a)
        brain(a)
        return ParityLane(
            "ai-predict",
            "com.kaiharimoto.mastertool.core.ai.predict.Predictions, ai.feedback.Feedback, ai.brain: BrainMeasure (predictions, series, report, lines), BrainSeries, BrainPairs; core.prep: Backtest.score, IsoDate.epochDay; core.duel.record: DuelResult, DuelResultCodec",
            a.cases,
        )
    }

    private fun predictions(a: Asking) {
        val first = """{"version":1,"predictions":[{"id":"p1","at":1760000000000,"target":"duel-1","chance":0.7,"seat":0,"words":"Seat 0 wins","turn":3,"connection":"c1","model":"m","happened":true,"settled":1760000100000},{"id":"p2","at":1760000000000,"about":"round","target":"e1#2","chance":0.55,"connection":"c1","model":"m"}]}"""
        val stored = listOf(
            "as first written" to first, "a newer build's" to first.replace("\"id\":\"p2\"", "\"id\":\"p2\",\"asked\":[1],\"brainChecked\":4,\"void\":\"late\"").dropLast(1) + ",\"since\":2}", "with no version" to """{"predictions":[{}]}""",
            "nulls written out" to """{"predictions":[{"seat":null,"happened":null,"void":null}]}""", "a null where none may be" to """{"predictions":[{"id":null}]}""", "a chance in words" to """{"predictions":[{"chance":"often"}]}""", "a whole chance" to """{"version":2,"predictions":[{"chance":1}]}""",
            "a list" to "[]", "empty" to "{}", "blank" to "\n", "none" to null, "torn" to first.dropLast(3),
        )
        for ((what, t) in stored) a.ask("predictions kept, $what", "stored", "text" to t) { Predictions.read(t).let { listOf(said(it), Predictions.write(it), it.map { p -> p.open }, Predictions.readOrNull(t) != null) } }

        val duels = listOf(
            DuelResult("r1", "d1", ended = 50, winner = 0), DuelResult("r2", "d1", ended = 90, winner = 1), DuelResult("r3", "d1", ended = 90, winner = 0), DuelResult("r4", "d1", ended = 99, winner = 0, whatIf = true),
            DuelResult("r5", "d2", ended = 70, how = DuelResult.LIMIT), DuelResult("r6", "d3", ended = 70, winner = 1, whatIf = true), DuelResult("r7", "", ended = 71, winner = 1),
        )
        fun game(event: String?, round: Int?, result: String, at: Long) = TestGame("g$at", at, "deck-1", "web-2", "Tidal Glass", TestGame.FIRST, result = result, eventId = event, round = round)
        val games = listOf(
            game("e1", 1, "W", 10), game("e1", 1, "L", 12), game("e1", 1, "W", 11), game("e1", 2, "L", 20), game("e1", 2, "L", 21), game("e1", 3, "W", 30), game("e1", 4, "D", 40), game("e1", 5, "W", 50), game("e1", 5, "L", 51),
            game("e2", 1, "W", 60), game(null, 1, "W", 70), game("e1", null, "W", 71), game("e3", 1, "W", 80), game("e#4", 1, "W", 90), game("e#4", 1, "W", 91), game("e1", 6, "W", 95), game("e1", 6, "W", 94), game("e1", 6, "L", 93), game("e1", 6, "L", 96), game("e1", 6, "L", 97),
        )
        val events = listOf(PrepEvent("e1", "Regional", "2026-03-10"), PrepEvent("e2", "Locals", "soon"), PrepEvent("e#4", "Open", "2026-03-10"), PrepEvent("e1", "Again", "2020-01-01"))
        val calls = listOf(
            Prediction("p1", 1, target = "d1", chance = 0.7, seat = 1), Prediction("p2", 1, target = "d1", seat = 0), Prediction("p3", 1, target = "d1"), Prediction("p4", 1, target = "d2", seat = 0), Prediction("p5", 1, target = "d3", seat = 1), Prediction("p6", 1, target = "d9", seat = 1), Prediction("p7", 1, target = "", seat = 1),
            Prediction("p8", 1, target = "d1", seat = 1, happened = false, settled = 3), Prediction("p9", 1, target = "d1", seat = 1, void = "called off"), Prediction("pa", 1, "game", "d1", seat = 1),
        ) + listOf("e1#1", "e1#2", "e1#3", "e1#4", "e1#5", "e1#6", "e1#7", "e2#1", "e3#1", "e#4#1", "e1", "e1#", "1", "e1#x").mapIndexed { i, t -> Prediction("r$i", 1, Prediction.ROUND, t) }
        val day = IsoDate.epochDay("2026-03-10")!!
        for ((what, now) in listOf("before the event" to day - 1, "two days after" to day + 2, "three days after" to day + 3)) {
            a.ask("settled $what", "settle", "of" to said(calls), "duels" to texts(DuelResult.serializer(), duels), "games" to plain.encodeToJsonElement(ListSerializer(TestGame.serializer()), games), "events" to texts(PrepEvent.serializer(), events), "now" to now * DAY + DAY - 1) {
                said(Predictions.settle(calls, duels, games, events, now * DAY + DAY - 1))
            }
        }
        val dates = listOf("1970-01-01", "2026-03-10", "2026-03-10T09:00", " 2026-3-1 ", "2024-02-29", "2000-02-29", "1900-03-01", "0000-01-01", "1969-12-31", "2026-13-01", "2026-00-01", "2026-01-32", "2026-02-31", "2026-03", "2026-03-10-1", "-26-03-10", "a-b-c", "", null, "+2026-+3-+1", "99999-12-1")
        a.ask("a date's day", "days", "of" to dates) { dates.map { IsoDate.epochDay(it) } }
        a.ask("a round named", "round", "event" to "e#1", "round" to 3) { Prediction.roundTarget("e#1", 3) }
    }

    /** Predictions settled as [marks] say: `w` went as said, `l` did not, `v` void, `o` open. */
    private fun calls(marks: String, chance: Double, model: String = "m", checked: Int? = null) = marks.mapIndexed { i, m ->
        Prediction("$model$i$chance", i.toLong(), Prediction.DUEL, "d$i", chance, 0, "", if (i % 2 == 0) i else null, "c", model, when (m) { 'w' -> true; 'l' -> false; else -> null }, 5L, if (m == 'v') "a draw" else null, checked)
    }

    private fun score(s: Backtest.Score) = listOf(
        s.calls.map { listOf(it.event, it.round, it.opponent, it.name, it.at, it.said, it.won, it.before, it.error) }, s.brier, s.skill, s.ece, s.bins.map { listOf(it.from, it.to, it.n, it.said, it.won) },
        s.matchups.map { listOf(it.opponent, it.name, it.calls, it.brier, it.said, it.won) }, s.undecided,
    )

    private fun scores(a: Asking) {
        val sets = listOf(
            "nothing said" to emptyList(), "none settled" to calls("oov", 0.6), "one" to calls("w", 0.7), "a few" to calls("wwlov", 0.8) + calls("lw", 0.3, "B") + calls("w", 0.5, " "), "good at it" to calls("w".repeat(16) + "l", 0.9) + calls("lllllw", 0.1, "b"),
            "no better than a coin" to calls("wl".repeat(10), 0.5), "worse than a coin" to calls("l".repeat(20) + "oo", 0.65), "each bin's edges" to calls("wl", 0.0) + calls("wl", 0.35) + calls("wl", 0.5) + calls("wl", 0.65) + calls("wwl", 1.0) + calls("w", 0.3499999), "out of all bins" to calls("wl", 1.5) + calls("w", -0.5),
            "nineteen" to calls("w".repeat(19), 1.0), "twenty" to calls("w".repeat(20), 1.0), "a third" to calls("wwl".repeat(9), 2.0 / 3),
        )
        for ((what, ps) in sets) a.ask("scored, $what", "score", "of" to said(ps)) { listOf(score(Predictions.score(ps)), Predictions.words(ps)) }
        val rounds = listOf(
            Backtest.Call("e1", 1, "web-1", "Tide", 1, 0.6, true, 4), Backtest.Call("e1", 2, "web-2", "ember", 2, 0.4, false, 0), Backtest.Call("e1", 3, "web-3", "Zinc", 3, 0.55, false, 1), Backtest.Call("e2", 1, "web-1", "Tide, renamed", 4, 0.7, false, 5), Backtest.Call("e2", 2, "web-4", "\u00c9lan", 5, 0.35, true, 5),
        )
        a.ask("calls scored by opponent", "calls", "of" to rounds.map { listOf(it.event, it.round, it.opponent, it.name, it.at, it.said, it.won, it.before) }, "undecided" to 2) { score(Backtest.score(rounds, 2)) }
        val measured = listOf(
            "none said" to emptyList(), "none recorded" to calls("wl".repeat(12), 0.6), "none settled" to calls("ov", 0.6, checked = 3), "too few" to calls("w".repeat(19), 0.8, checked = 2) + calls("wo", 0.8, checked = 0),
            "both measured" to calls("w".repeat(15) + "l".repeat(5), 0.8, checked = 2) + calls("w".repeat(6) + "l".repeat(16), 0.7, checked = 0) + calls("w", 0.8), "less than none checked" to calls("w".repeat(20), 0.8, checked = -1), "a hair worse" to calls("wl".repeat(10), 0.505, checked = 1) + calls("wl".repeat(10), 0.5, checked = 0),
        )
        for ((what, ps) in measured) a.ask("its brain behind it, $what", "measured", "of" to said(ps)) { BrainMeasure.predictions(ps) }
    }

    private fun feedback(a: Asking) {
        val taps = listOf(
            Tap("a1", 10 * DAY, "crew:c1/1", Feedback.GOOD), Tap("a2", 12 * DAY, "crew:c1/1", Feedback.NOT_GOOD, "phone:Pixel"), Tap("a3", 12 * DAY, "swarm:s1/12", Feedback.NOT_NOW), Tap("a0", 12 * DAY, "swarm:s1/12", Feedback.GOOD), Tap("b1", 11 * DAY, "crew:c2/3", Feedback.GOOD),
        )
        val ts = Tap.serializer()
        val lines = Feedback.write(taps)
        val stored = listOf(
            "as written" to lines, "a newer build's" to """{"id":"x","at":1,"target":"crew:c/1","kind":"good","via":"phone:a","note":"n"}""", "Windows' line ends" to lines.replace("\n", "\r\n") + "\r\n \n", "torn" to lines.dropLast(9), "a kind of tomorrow's" to lines.replace("not_now", "later"),
            "on what no tap may be" to lines.replace("crew:c2/3", "deck:c2/3").replace("crew:c1/1", "crew:c1/0"), "no id" to """{"at":1,"target":"crew:c/1","kind":"good"}""", "empty" to "", "none" to null,
        )
        for ((what, t) in stored) a.ask("taps kept, $what", "taps", "text" to t) { Feedback.read(t).let { listOf(texts(ts, it), Feedback.write(it)) } }
        val targets = listOf(Feedback.crew("c1", 2), Feedback.swarm("s1", 2), "crew:c1", "crew:/1", "crew:c1/", "crew:c1/-1", "crew:c1/0", "crew:c1/+1", "crew:5", "crew:c/d/3", "deck:c1/1", " crew:c1/1", "crew:c\n/1", "crew:c\r/1", "crew:" + "c".repeat(293) + "/1", "crew:" + "c".repeat(294) + "/1")
        a.ask("what a tap may be on", "known", "of" to targets, "crew" to "c1", "swarm" to "s1", "n" to 2) { listOf(Feedback.crew("c1", 2), Feedback.swarm("s1", 2), targets.map { Feedback.known(it) }) }
        val theirs = listOf(taps[2].copy(kind = Feedback.GOOD), Tap("a", 12 * DAY, "crew:c1/1", Feedback.GOOD), Tap("B", 12 * DAY, "crew:c1/1", Feedback.GOOD), taps[0].copy(at = 1))
        for ((what, m, t) in listOf(Triple("both", taps, theirs), Triple("the other way", theirs, taps), Triple("one side", emptyList(), taps))) a.ask("taps merged, $what", "merge", "mine" to texts(ts, m), "theirs" to texts(ts, t)) { texts(ts, Feedback.merge(m, t)) }
        val sets = listOf("some" to taps, "the oldest first" to listOf(taps[4], taps[3]), "one" to taps.take(1), "none" to emptyList(), "the same moment" to listOf(taps[3], taps[2], Tap("a9", 12 * DAY, "crew:c1/1", Feedback.GOOD), taps[1]))
        for ((what, l) in sets) {
            a.ask("the person's word, $what", "latest", "of" to texts(ts, l)) { Feedback.latest(l).entries.map { listOf(it.key, plain.encodeToString(ts, it.value)) } }
            for (now in listOf(12 * DAY + 5, 19 * DAY - 1, 19 * DAY, 9 * DAY)) {
                a.ask("the digest, $what at ${now / DAY}", "digest", "of" to texts(ts, l), "from" to 11 * DAY, "to" to now, "most" to 2) {
                    listOf(Feedback.quietDays(l, now), Feedback.held(l, now), Feedback.digest(l, 11 * DAY, now), Feedback.report(l, now, { "day ${it / DAY}" }, 2))
                }
            }
        }
        a.ask("the window is thirty days", "digest", "of" to texts(ts, taps), "from" to 0, "to" to 41 * DAY, "most" to 200) {
            listOf(Feedback.quietDays(taps, 41 * DAY), Feedback.held(taps, 41 * DAY), Feedback.digest(taps, 0, 41 * DAY), Feedback.report(taps, 41 * DAY, { "day ${it / DAY}" }))
        }
        a.ask("the fixed words and numbers", "fixed") {
            listOf(
                Prediction.DUEL, Prediction.ROUND, PredictionLog.VERSION, Predictions.PATH, Predictions.ROUND_DAYS, Predictions.ENOUGH, Backtest.EDGES, Backtest.COIN, Feedback.FILE, Feedback.GOOD, Feedback.NOT_GOOD, Feedback.NOT_NOW, Feedback.KINDS, Feedback.DESK,
                Feedback.QUIET_DAYS, BrainPairs.COUNTS, BrainPairs.MOST, DuelResult.VERSION, DuelResult.SET, DuelResult.LP, DuelResult.UNKNOWN, DuelResult.AI_VS_AI, DuelResultCodec.FOLDER,
            )
        }
    }

    /** Two games of [seed], the deck at [seat], winning as [marks] say: `w`, `l` or `d`, or `.` for a game not played, with its brain and without. */
    private fun deal(seed: Long, marks: String, series: String? = null, seat: Int = 0, other: String? = "deck-2") = marks.mapIndexedNotNull { i, m ->
        val mine = ResultSeat("Ai", "deck-1", noBrain = i == 1)
        val theirs = ResultSeat("Ai", other)
        if (m == '.') null else DuelResult(
            "$seed-$i", "$seed-$i", seats = if (seat == 0) listOf(mine, theirs) else listOf(theirs, mine), winner = when (m) { 'w' -> seat; 'l' -> 1 - seat; else -> null },
            kind = DuelResult.AI_VS_AI, seed = seed, series = series,
        )
    }

    private fun brain(a: Asking) {
        for ((base, pairs) in listOf(4100L to 5, 0L to 0, -3L to 1, 7L to 51, 7L to -2)) a.ask("$pairs pairs planned", "plan", "base" to base, "pairs" to pairs) {
            listOf(BrainPairs.plan(base, pairs).map { listOf(it.pair, it.seed, it.noBrain) }, BrainPairs.tag(base, pairs), BrainPairs.words(base, pairs))
        }
        val tags = listOf("4100/5", "a/5", "4100", "", null, "1/2/3", "/7", "4/x", "4/-1", "4/ 5")
        a.ask("what a tag planned", "planned", "of" to tags) { tags.map { BrainPairs.planned(it) } }

        fun many(marks: List<String>, base: Long, series: String? = null) = marks.flatMapIndexed { i, m -> deal(base + i, m, series, i % 2) }
        // Discordant pairs whose p is no round thousandth, so its last bit cannot change the words.
        val won = List(6) { "wl" } + List(1) { "lw" } + List(3) { "ww" } + List(2) { "ll" } + List(3) { "wl" }
        // Five more its own way: one pair alone is a chance of 1, cut to thousandths, and on some systems a hair under.
        val more = many(List(5) { "wl" }, 60)
        val broken = deal(1, "wl", "1/2") + deal(2, "w.", "1/2")
        val sets = listOf(
            "nothing" to emptyList(), "nothing paired" to deal(1, "w.") + deal(2, ".l"), "paired" to many(won, 1), "all alike" to many(List(4) { "ww" }, 1), "a series to its end" to many(List(5) { "wl" } + "lw" + "ww", 10, "10/7"), "one stopped" to broken + many(List(5) { "wl" }, 40, "40/5"),
            "drawn games" to many(List(5) { "wl" }, 40, "40/7") + deal(45, "dw", "40/7") + deal(46, "dd", "40/7"), "one drawn" to many(List(5) { "wl" }, 40, "40/6") + deal(45, "dw", "40/6"), "a game twice" to many(List(5) { "wl" }, 1) + deal(1, "l.").map { it.copy(id = "again") } + deal(2, ".w"),
            "not of this deck" to deal(1, "wl", other = null).map { r -> r.copy(seats = r.seats.map { if (it.deckId == "deck-1") it.copy(deckId = "deck-9") else it }) }, "the mirror" to many(List(5) { "wl" }, 1).map { r -> r.copy(seats = r.seats.map { it.copy(deckId = "deck-1") }) },
            "one seat, and none" to deal(1, "wl", other = null) + deal(2, "ww").map { it.copy(seats = it.seats.take(1)) } + deal(3, "ww").map { it.copy(seats = emptyList()) } + more, "not matches" to deal(1, "wl").map { it.copy(kind = null) } + deal(2, "wl").map { it.copy(whatIf = true) } + deal(3, "wl").map { it.copy(seed = null) },
            "other opponents and seats" to deal(1, "w.") + deal(1, ".l", other = "deck-3") + deal(2, "w.") + deal(2, ".l", seat = 1), "a pair across two series" to deal(1, "w.", "1/1") + deal(1, ".l", "2/1") + more, "a tag of no shape" to deal(1, "wl", "1") + deal(2, "w.", "x/y") + more,
            "many series, each short" to listOf("4100/5", "9/3", "Aa/2", "BB/2", "77/4", "a/9", "31/6", "500/7", "12/8", "0/5", "1/6", "2/7", "3/8", "4/9").flatMapIndexed { i, t -> deal(100L + i, if (i % 3 == 0) "wl" else "w.", t) } + many(List(4) { "wl" }, 1),
        )
        for ((what, l) in sets) for (playing in listOf(null, "40/7", "1/2").filter { it == null || l.any { r -> r.series == it } }) {
            a.ask("its brain against none, $what" + if (playing == null) "" else ", still playing", "series", "of" to texts(DuelResult.serializer(), l), "deck" to "deck-1", "playing" to playing) {
                BrainSeries.read(l, "deck-1", playing).let { r ->
                    listOf(listOf(r.pairs, r.both, r.onlyWith, r.onlyWithout, r.neither, r.unpaired, r.drawn), r.short.map { listOf(it.first, it.second) }, r.difference, Near(r.range.first), Near(r.range.second), Near(r.p), r.words())
                }
            }
        }
        val reports = listOf(SessionReport("d", "D", 1, "taught", understanding = 70, playing = 55, mirror = 40), SessionReport("d", "D", 1, "taught"))
        a.ask("its own report's scores", "report", "of" to reports.map { listOf(it.understanding, it.playing, it.mirror) }) { reports.map { BrainMeasure.report(it) } }
        val readings = listOf(BrainMeasure.Reading("not sat.", listOf("a", "b"), "r", "s"), BrainMeasure.Reading("e", emptyList(), null, " "))
        a.ask("the measures' lines", "lines", "of" to readings.map { listOf(it.exam, it.predictions, it.report, it.series) }) { readings.map { it.lines() } }

        val full = DuelResult(
            "d8", "d8", 1760000000000, 1, listOf(ResultSeat("One", "k", "Glass", "person", mapOf("person" to 12), "c", "m", "print", true), ResultSeat()), 1, "roll", listOf(listOf(7, 7), listOf(5, 9)), 1, true, "ai", 1, "concede", 6,
            AiPlay(0, "auto", 2, 14, 1, 1, "search"), true, "seat", true, 2, "ai-vs-ai", -5, "f", "s", "1/2",
        )
        val records = listOf(
            "as first written" to """{"id":"d8","duel":"d8","ended":1760000000000,"seats":[{"name":"One","deckId":"k","deckName":"Glass","player":"person",
                "moves":{"person":12}},{"name":"Ai","player":"ai","moves":{"ai":14,"table":2}}],"first":1,"firstBy":"roll","rolls":[[7,7],[5,9]],
                "rollWinner":1,"choseFirst":true,"chosenBy":"ai","winner":1,"turns":6,"ai":{"seat":1,"knows":"self","moves":14},"eyes":"seat"}""",
            "every field" to DuelResultCodec.encode(full), "a newer build's" to """{"id":"a","later":{"b":1},"turns":null,"seats":[{"name":null,"hand":[1]}],"ai":{}}""", "unquoted" to "{id: a, how: lp}", "no id" to """{"ended":1}""", "a blank id" to """{"id":" "}""", "torn" to "{",
        )
        for ((what, t) in records + ParityStir.documents("records", records.map { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) a.ask("a duel's record, $what", "record", "text" to t) { DuelResultCodec.decode(t)?.let { listOf(plain.encodeToString(DuelResult.serializer(), it), DuelResultCodec.encode(it)) } }
        val ids = listOf("d8", "a/b c", "", "..", "\u00e9-_9", "\ud83c\udccf")
        a.ask("where a record is kept", "places", "of" to ids) { ids.map { DuelResultCodec.path(it) } }
    }
}

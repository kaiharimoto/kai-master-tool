package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.MisplayDrills
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.DuelResultCodec
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.4b, what Prep reads off files other pages keep.
 *
 * misplay-drills: a replay's review read back, the drills its mistakes make, their questions and what an answer comes to.
 * ledger-records: finished duels' records read as the games the match-up ledger counts.
 *
 * Every duel, card and name is made up. A double is its raw bits in hexadecimal.
 */
internal object ParityPrepKept {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("misplay-drills", "com.kaiharimoto.mastertool.core.duel.coach: MisplayDrills, ReviewCodec, ReviewBook.fits, Mark (sign, words)", drills()),
        ParityLane("ledger-records", "com.kaiharimoto.mastertool.core.prep.MatchupLedger.fromRecords over DuelResultCodec.decode", records()),
    )

    private val json = Json { encodeDefaults = true }
    private fun strings(list: List<String?>): JsonArray = buildJsonArray { list.forEach { add(it?.let(::JsonPrimitive) ?: JsonNull) } }
    private fun bits(x: Double): String = "%016x".format(x.toRawBits())

    private fun said(i: MisplayDrills.Item): JsonObject = buildJsonObject {
        put("item", strings(listOf(i.key, i.replay, "${i.at}", "${i.seat}", i.mark.name, i.mark.sign, i.mark.words, "${i.turn}", i.phase, i.played, i.best) + i.line))
        put("question", MisplayDrills.question(i, "The \u201cfirst\u201d duel"))
        put("choices", strings(i.choices.map { "${it.words}|${bits(it.drop)}|${it.right}" }))
        put("verdicts", strings(i.choices.map { MisplayDrills.verdict(i, it) }))
    }

    private fun drills(): List<ParityCase> = buildList {
        fun j(at: Int, mark: String?, ways: List<Way> = emptyList(), drop: Double = 12.0, by: String? = "person", why: String? = null, turn: Int = 3, phase: String = "Main Phase 1", line: List<String> = emptyList(), played: String = "set the Kettle", best: String = "summon the Lantern") =
            Judged(at, 0, by, played, best, line, drop, 0.5, mark, 4, true, why, turn, phase, ways)
        val ways = listOf(Way("summon the Lantern", 0.0), Way("set the Kettle", 12.0), Way("end the turn", 4.9), Way("attack", 22.4))
        val books = listOf(
            ReviewBook("r1", at = 50, played = 900, steps = 12, decisions = listOf(
                j(1, "MISTAKE", ways), j(2, "BLUNDER", ways, 22.4, line = listOf("summon the Lantern", "attack")), j(3, "INACCURACY", ways), j(4, null, ways), j(5, "GAFFE", ways), j(6, "mistake", ways), j(7, "MISTAKE", ways, by = "ai"), j(8, "MISTAKE", ways, by = null), j(9, "MISTAKE", ways, why = "not judged"),
                j(10, "MISTAKE", turn = 0, phase = " "), j(11, "BLUNDER", drop = 100.0, phase = "", turn = 11), j(12, "MISTAKE", played = "summon the Lantern"), j(13, "MISTAKE", drop = 4.0), j(14, "MISTAKE", drop = 5.0), j(15, "MISTAKE", listOf(Way("one", 9.0), Way("two", 11.0))), j(16, "MISTAKE", listOf(Way("one", 0.0), Way("one", 11.0))),
                j(17, "MISTAKE", listOf(Way("one", 0.0), Way("two", 7.0), Way("one", 9.0), Way("three", 5.0), Way("four", 4.999999))), j(18, "MISTAKE", listOf(Way("a", 0.0), Way("b", 1234567.5), Way("c", 2147483648.0), Way("d", 12345678901.0), Way("e", 0.1), Way("\u00e9\ud83d\ude00", 10.05))),
            )),
            ReviewBook("r2", at = 40, played = 0, decisions = listOf(j(1, "MISTAKE", ways))), ReviewBook("r3", at = 9999, played = 30, decisions = listOf(j(1, "BLUNDER", ways), j(1, "BLUNDER", ways))), ReviewBook("r 4:x", at = 40, played = -5, decisions = listOf(j(-1, "BLUNDER", ways))),
        )
        for ((what, some) in listOf("four books" to books, "the other way about" to books.reversed(), "one" to books.take(1), "none" to emptyList())) for (who in listOf("person", "ai", "nobody")) {
            add(ParityCase("drills, $what, $who", buildJsonObject { put("op", "drills"); put("books", strings(some.map(ReviewCodec::encode))); put("who", who) }, buildJsonArray { MisplayDrills.items(some, who).forEach { add(said(it)) } }))
        }
        val kept = books.map(ReviewCodec::encode) + listOf(
            "", "{}", "null", "[]", """{"replay":"r"}""", """{"replay":"r","more":{"x":1},"steps":4}""", """{"replay":"r","steps":4,"print":"aa11"}""", """{"replay":"r","print":"bb22"}""", """{"replay":null}""", """{"replay":"r","decisions":[{"at":1}]}""", """{"replay":"r","decisions":[{"at":1,"seat":0}]}""", """{"replay":"r","decisions":[{"at":1,"seat":0,"ways":[{"words":"x"}]}]}""",
            """{"replay":"r","decisions":[{"at":1,"seat":0,"ways":[{"words":"x","drop":3}],"mark":"MISTAKE","engine":"search"}],"priorDay":"2026-01-02"}""", """{"replay":"r","at":"7"}""", """{replay:"r"}""", """{"replay":"r","at":1.5}""", """{"replay":"r","steps":null}""",
        )
        val shaken = ParityStir.documents("reviews", kept.filter { it.length > 20 })
        for ((i, some) in (listOf(kept) + shaken.chunked(20)).withIndex()) add(ParityCase(if (i == 0) "books read" else "shaken books, $i", buildJsonObject { put("op", "read"); put("texts", strings(some)) }, buildJsonArray {
            some.forEach { t -> add(ReviewCodec.decode(t)?.let { b -> buildJsonObject { put("text", ReviewCodec.encode(b)); put("fits", strings(listOf(0, 4, 12, 13).flatMap { n -> listOf("", "aa11", "bb22").map { "${b.fits(n, it)}" } })) } } ?: JsonNull) }
        }))
    }

    private fun records(): List<ParityCase> = buildList {
        fun seat(name: String, deck: String?, player: String = "person", model: String? = null, connection: String? = null, print: String? = null) = ResultSeat(name, deck, deck?.let { "Deck $it" }.orEmpty(), player, connection = connection, model = model, deckPrint = print)
        fun r(id: String, seats: List<ResultSeat>, winner: Int?, first: Int = 0, ended: Long = 5_000, kind: String? = null, whatIf: Boolean = false) = DuelResult(id = id, ended = ended, seats = seats, first = first, winner = winner, kind = kind, whatIf = whatIf)
        val results = listOf(
            r("a", listOf(seat("Me", "d1", print = "v2:1"), seat("You", "d2")), 0), r("b", listOf(seat("You", "d2"), seat("Me", "d1")), 0, first = 1), r("c", listOf(seat("Me", "d1"), seat("Ai", "d2", "ai", model = "A model")), null), r("d", listOf(seat("Me", "d1"), seat("Ai", "d2", "ai")), 1, whatIf = true),
            r("e", listOf(seat("One", "d1", "ai", model = "A model"), seat("Two", "d2", "ai", connection = "A connection")), 0, kind = "ai-vs-ai"), r("f", listOf(seat("One", "d1", "ai"), seat("Two", "d1", "ai", model = " ")), 1, kind = "ai-vs-ai"), r("g", listOf(seat("Me", "d1"), seat("Guest", "d3", "guest")), 1, kind = "lounge"),
            r("h", listOf(seat("Me", "d1")), 0), r("i", listOf(seat("Me", null), seat("You", null)), 0), r("j", listOf(seat("Me", "d1"), seat("Guest", null, "guest")), 0, kind = "lounge", ended = -4),
            r("l", listOf(seat("Me", "d1", print = "v2:1"), seat("Guest", "d2", "guest", print = "v2:2")), 0, first = 1, kind = "lounge"), r("m", listOf(seat("Me", "d1"), seat("Guest", "d2", "guest")), 0, kind = "lounge", whatIf = true), r("n", listOf(seat("Guest", "d1", "guest", print = "v2:3"), seat("Me", "d1", print = "v2:4")), null, first = 1, kind = "lounge"),
        )
        val texts = results.map(DuelResultCodec::encode) + listOf("", "{}", "null", """{"id":" "}""", """{"id":"k"}""", """{"id":"k","seats":[{},{"deckId":"d1"}],"winner":1}""", """{"id":"k","seats":null,"kind":"lounge"}""", """{id:k,seats:[{deckId:d1,player:person},{deckId:d2,player:guest}],winner:0,kind:lounge,ended:"9"}""")
        val shaken = ParityStir.documents("duel results", texts.filter { it.length > 60 })
        for ((i, some) in (listOf(texts) + shaken.chunked(20)).withIndex()) for (deck in listOf("d1", "d2", "nobody's")) {
            val games = MatchupLedger.fromRecords(some.mapNotNull(DuelResultCodec::decode), deck)
            add(ParityCase(if (i == 0) "records for $deck" else "shaken records for $deck, $i", buildJsonObject { put("op", "records"); put("texts", strings(some)); put("deck", deck) }, json.encodeToJsonElement(ListSerializer(TestGame.serializer()), games)))
        }
    }
}

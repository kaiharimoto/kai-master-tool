package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.ReplayStats
import com.kaiharimoto.mastertool.core.ai.exam.AuthorExam
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamAuthor
import com.kaiharimoto.mastertool.core.ai.exam.ExamBrief
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamPairs
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.exam.ExamTable
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.replay.DbConvert
import com.kaiharimoto.mastertool.core.parity.ParityDuelingBook.card
import com.kaiharimoto.mastertool.core.parity.ParityDuelingBook.log
import com.kaiharimoto.mastertool.core.parity.ParityDuelingBook.play
import com.kaiharimoto.mastertool.core.parity.ParityDuelingBook.seat
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.4b, `replay-convert` and `author-exam`: a DuelingBook replay as our own duel log (`DbConvert`), and the exam that reads
 * it: the author's turns as positions with the table there (`AuthorExam`, `ExamTable`), Ai's plays graded, the sittings kept
 * (`ExamLog`, kai's stored data, every shape an older build wrote), gone on from and compared (`ExamPairs`), and what Ai is
 * told (`ExamBrief`). Every replay is `ParityDuelingBook`'s, made up.
 */
internal object ParityAiExam {
    fun lanes(): List<ParityLane> = listOf(convert(), exam())

    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt

    private fun JsonObjectBuilder.at(id: Int, zone: String? = null) { put("id", id); zone?.let { put("zone", it) } }

    /**
     * One duel by hand, numbered: Ada's cards from 100 (ten, then three Extra), Bo's from 200. Every play the converter
     * knows by its own rule, each on a table where the rule tells.
     */
    private val whole: String = ParityDuelingBook.doc(seat("Ada", 100, 14, 4), seat("Bo", 200, 14, 4), listOf(
        play("RPS", "Ada"), play("Preview skillback", "Ada"), play("Start turn", "Ada") { put("seconds", 1.25) }, play("Enter M1", "Ada"),
        play("Normal Summon", "Ada") { at(100, "M-3"); card("Paper Lantern 1", 900000001); log("Normal Summoned \"Paper Lantern 1\"") },
        play("SS DEF from deck", "Ada") { at(101, "M-3"); card("Moth \"C\"", 900000002); put("position", "def") }, play("SS ATK from hand", "Ada") { at(102, "Left EMZ"); card("Ember 3"); put("position", "FD def") }, play("SS ATK", "Ada") { at(103, "Right EMZ"); put("position", "Set") },
        play("Set ST", "Ada") { at(104, "S-1") }, play("Set ST", "Ada") { at(105, "S-1") }, play("Activate ST", "Ada") { at(104); card("Ember 4") }, play("Activate ST", "Ada") { at(104) }, play("Activate spell", "Ada") { at(106, "S-9") },
        play("Activate field spell", "Ada") { at(107); card("Ember Field 7") }, play("Activate field spell", "Ada") { at(107) }, play("Set field spell", "Ada") { at(107) }, play("Activate field spell", "Ada") { at(108); card("Ember Field 8") }, play("Set field spell 2", "Ada") { at(109) }, play("Activate field spell", "Bo") { at(200, "F-2") },
        play("Overlay", "Ada") { put("start_id", 114); put("end_id", 100) }, play("OL DEF from extra", "Ada") { put("start_id", 115); put("end_id", 101) }, play("OL ATK", "Ada") { put("start_id", 116); put("end_id", 113) }, play("Attach", "Ada") { put("start_id", 110); put("end_id", 114) }, play("Detach", "Ada") { at(100) }, play("Attach", "Ada") { put("start_id", 110) },
        play("Life points", "Ada") { put("amount", -900) }, play("Life points", "Bo") { put("life", -5) }, play("Life points", "Bo") { put("life", "7000.9") }, play("Life points", "Bo") { log("Life?") }, play("Coin", "Ada") { put("result", "HEADS") }, play("Coin", "Ada") { put("result", "TRUE") }, play("Coin", "Ada") { put("result", 1) }, play("Coin", "Ada") { put("result", "tails") }, play("Coin", "Ada"),
        play("Die", "Ada") { put("result", 6) }, play("Die", "Ada") { put("result", 7); log("Rolled a 7") }, play("Shuffle deck", "Ada"), play("Shuffle hand", "Ada"), play("Shuffle hand", "Bo"),
        play("Summon token", "Ada") { at(990, "M-5") }, play("Summon token", "Bo") { at(991) }, play("Summon token", "Ada") { log("A token") }, play("Add counter", "Ada") { at(990) }, play("Add counter", "Ada") { at(990); put("total", 5) }, play("Add counter", "Ada") { at(990); put("total", 5) }, play("Remove counter", "Ada") { at(990) }, play("Remove token", "Ada") { at(990) },
        play("Target card", "Ada") { at(104) }, play("Reveal", "Ada") { at(105) }, play("Reveal card from hand", "Bo") { at(201) }, play("Flip", "Ada") { at(102) }, play("Flip summon", "Ada") { at(103) }, play("To DEF", "Ada") { at(103); put("face_down", true) }, play("To DEF", "Ada") { at(103); put("face_down", "False") }, play("To ATK", "Ada") { at(103) }, play("Turn face-down", "Ada") { at(102) }, play("Turn face-down", "Ada") { at(104) }, play("Turn face-down", "Ada") { at(113); log("It is not there") },
        play("Change control", "Ada") { at(114, "M2-2") }, play("Change control", "Bo") { at(114) }, play("Change control", "Ada") { at(103, "M2-9") }, play("Change control", "Ada") { at(113) }, play("Move", "Ada") { at(102, "M-1") }, play("Move", "Ada") { at(105, "S-4") }, play("Move", "Ada") { at(105, "M2-4") }, play("Move", "Ada") { at(105, "F-1") }, play("Move", "Ada") { at(105, "over there") }, play("Move", "Ada"),
        play("Enter BP", "Ada"), play("Attack", "Ada") { put("attacking_id", 102); put("attacked_id", 114) }, play("Attack directly", "Ada") { at(103) }, play("Attack", "Ada"), play("Enter M2", "Ada"), play("End turn", "Bo"), play("End turn", "Ada"), play("Attack", "Ada") { put("attacking_id", 102); log("Attacked anyway") },
        play("Enter DP", "Bo"), play("Draw card", "Bo") { at(202); log("Drew a card", "Drew \"Secret 2\"") }, play("Start turn", "Ada"), play("Start turn", "Bo"), play("Start turn", "Bo"), play("To hand", "Bo") { at(203); card("Heron 3") }, play("Mill", "Bo") { at(204); card("Heron 4") }, play("To GY from hand", "Bo") { at(205) }, play("To grave", "Bo") { at(206) }, play("Banish", "Bo") { at(207); card("Heron 7") }, play("Banish FD", "Bo") { at(208); card("Heron 8") }, play("Banish FD", "Ada") { at(111); card("Ember 11") },
        play("To T deck", "Bo") { at(204) }, play("To B deck", "Bo") { at(207) }, play("To ED", "Bo") { at(209) }, play("To ED FU", "Bo") { at(210) }, play("To extra deck", "Ada") { at(114) }, play("To ED", "Ada") { at(990) }, play("Activate pendulum left", "Bo") { at(211) }, play("Activate pendulum left", "Bo") { at(211) }, play("Activate pendulum right", "Bo") { at(212) }, play("Set monster to ST from hand", "Bo") { at(213) }, play("Set monster", "Bo") { at(214, "M-1") }, play("To ST", "Bo") { at(215, "S2-2") },
        play("Declare", "Bo") { log("Declared \"FIRE\"\nand more") }, play("Declare", "Bo"), play("Declare", "Cy") { log("Who?") }, play("Normal Summon", "Cy") { at(100) }, play("Normal Summon", "Bo") { at(999) }, play("Normal Summon", "Bo"), play("SS ATK from extra", "Bo") { put("start_id", 215) },
        play("Duel message", "Bo") { put("message", "gg") }, play("Duel message", "Cy") { put("text", " hello ") }, play("Watcher message") { put("msg", "hi") }, play("Message", "Bo") { put("message", "said") }, play("Duel message", "Bo") { put("message", " ") },
        play("Admit defeat", "Bo"),
        play("Begin next duel") { put("player1", seat("Bo", 500, 6, 1)); put("player2", seat("Ada", 600, 6, 1)) }, play("Normal Summon", "Bo") { at(500) }, play("Activate ST", "Ada") { at(600) }, play("Resolve", "Ada") { at(601); log("Sent from their hand") }, play("Resolve", "Ada") { at(602); log("the top card of their deck") }, play("Resolve", "Ada") { at(603); log("from your deck") }, play("Resolve", "Ada") { at(604) }, play("To GY", "Ada") { at(604) },
        play("Back to RPS"), play("RPS", "Ada"), play("Duel message", "Ada") { put("message", "one more?") }, play("Begin next duel"), play("Set ST", "Ada") { at(605) },
    ))

    /** A watcher given a turn of their own by what they do after a turn has ended. */
    private val watched: String = ParityDuelingBook.doc(seat("Ada", 100, 8, 2), seat("Bo", 200, 8, 2), listOf(play("Enter M1", "Ada"), play("Set ST", "Ada") { at(101); card("Ember 1") }, play("End turn", "Ada"), play("Set ST", "Cy") { card("Ember 3") }, play("End turn", "Cy"), play("Set ST", "Bo") { at(201); card("Heron 1") }))

    private val shapes = listOf(
        // A card moved to the Extra Monster Zone it stands in, and a card back looked at with words of its own.
        ParityDuelingBook.doc(seat("Ada", 100, 8, 2), seat("Bo", 200, 8, 2), listOf(play("Enter M1", "Ada"), play("SS ATK", "Ada") { at(101, "Left EMZ") }, play("Move", "Ada") { at(101, "Left EMZ") }, play("Preview skillback", "Ada") { log("Looked at a card back") }, play("Set ST", "Ada") { at(102) })),
        // A turn ended before the first one is said to start.
        ParityDuelingBook.doc(seat("Ada", 100, 8, 2), seat("Bo", 200, 8, 2), listOf(play("Set ST", "Bo") { at(201) }, play("End turn", "Bo"), play("Start turn", "Bo"), play("Set ST", "Bo") { at(202) }, play("Start turn", "Bo"), play("Start turn", "Ada"), play("Die", "Ada") { put("result", 0); log("The die fell off") }, play("Normal Summon", "Bo") { at(203, "M-2") }, play("Normal Summon", "Ada") { at(101, "M-4") }, play("Change control", "Ada") { at(101, "M2-2") })),
        // A second game dealt with its players the other way round, their decks of two sizes; and a card named twice, two ways.
        ParityDuelingBook.doc(seat("Ada", 100, 8, 2), seat("Bo", 200, 7, 1), listOf(play("Set ST", "Ada") { at(101); card("Ember 2") }, play("To GY", "Ada") { at(101); card("Ember 4") }, play("Begin next duel") { put("player1", seat("Bo", 500, 9, 3)); put("player2", seat("Ada", 600, 6, 1)) }, play("Set ST", "Ada") { at(602); card("Ember 6") }, play("Set ST", "Bo") { at(508); card("Heron 8") }, play("Mill", "Bo") { at(507); card("Heron 10") })),
        // A second game whose players are named again and not numbered: the first deal's numbers hold.
        ParityDuelingBook.doc(seat("Ada", 100, 8, 2), seat("Bo", 200, 8, 2), listOf(play("Set ST", "Ada") { at(101) }, play("Begin next duel") { put("player1", seat("Bo")); put("player2", seat("Ada")) }, play("Set ST", "Ada") { at(102) }, play("Mill", "Bo") { at(203); card("Heron 3") })),
        "{\"player1\":{\"username\":\" \"},\"player2\":{},\"plays\":[{\"play\":\"Set ST\"}]}", "{\"player1\":{\"username\":\"Ada\",\"start\":1,\"main_total\":3},\"plays\":[{\"play\":\"Set ST\",\"username\":\"Ada\",\"id\":2},{\"play\":\"Mill\",\"username\":\"Ada\",\"id\":3}]}",
        "{\"player1\":{\"username\":\"Ada\"},\"player2\":{\"username\":\"Bo\"},\"plays\":[{\"play\":\"Resolve\",\"username\":\"Cy\",\"id\":9,\"public_log\":\"x\"},{\"play\":\"Set ST\",\"username\":\"Bo\",\"id\":9,\"card\":{\"name\":\"Ember 9\"}},{\"play\":\"Summon token\",\"username\":\"Ada\",\"id\":9},{\"play\":\"Remove token\",\"username\":\"Ada\",\"id\":9}]}",
    )

    private fun codeOf(name: String): Int? = name.substringAfterLast(' ').toIntOrNull()?.takeIf { it % 2 == 0 }?.let { 900_000_000 + it }

    private val duels = listOf(whole) + shapes + ParityDuelingBook.drawn + (21L..32L).map { ParityDuelingBook.made(it, games = 1, length = 70, numbered = it % 3 != 0L, wild = true) }

    /** Main Decks of one card, of none, of fewer than none, and one of these for the second player alone. */
    private val counts = listOf(1 to 5, 0 to 5, -1 to 5, 5 to 0, 5 to -3).map { (one, two) ->
        ParityDuelingBook.doc(seat("Ada", 100, one, 2), seat("Bo", 200, two, 2), listOf(play("Enter M1", "Ada"), play("Set ST", "Ada") { at(100) }, play("Mill", "Bo") { at(200) }))
    }

    /** Not a deck of millions, which fills the memory of both (docs/rust/BUGS.md, B68). */
    private fun fits(d: String): Boolean = !Regex("_total\":\\D{0,3}\\d{5}").containsMatchIn(d)

    /** Nor a deck of fewer than no cards, which throws: the converter's own cases say so. */
    private fun converts(d: String): Boolean = fits(d) && runCatching { DbConvert.convert(d, "", ::codeOf) }.isSuccess

    private fun convert(): ParityLane {
        val c = ParityAiCourse.Cases()
        for (d in ParityDuelingBook.written + duels + counts + (ParityDuelingBook.stirred() + ParityStir.documents("converted", listOf(whole) + shapes)).filter(::fits)) for (title in if (d == whole) listOf("", "The final") else listOf("")) c.ask("convert", { put("raw", d); put("title", title) }, ParityJson.outcome {
            val r = DbConvert.convert(d, title, ::codeOf)
            if (r == null) JsonNull else buildJsonObject {
                put("players", strs(r.players))
                put("games", buildJsonArray { r.games.forEach { g -> add(buildJsonObject {
                    put("n", g.n); put("record", DuelCodec.encode(g.record)); put("moves", g.moves); put("notes", g.notes); put("unseen", g.unseen); put("numbered", g.numbered)
                    put("before", buildJsonArray { g.before.entries.sortedBy { it.key }.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(v)) }) } })
                    put("names", buildJsonArray { g.names.entries.sortedBy { it.key }.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(v)) }) } })
                    put("fromHand", ParityAiCourse.ints(g.fromHand.sorted()))
                }) } })
            }
        })
        return ParityLane("replay-convert", "core/duel/replay/DbConvert.kt: a DuelingBook replay as our own duel log, a game at a time", c.all)
    }

    // ---- author-exam ----------------------------------------------------------------------------------------------

    /** A chance, held within the runner's tolerance: its last digit is each system's own. */
    private fun near(x: Double): JsonElement = buildJsonObject { put("near", "%016x".format(x.toRawBits())) }
    private fun bits(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull

    private fun hand(h: ExamTable.Hand?): JsonElement = if (h == null) JsonNull else buildJsonObject { put("named", strs(h.named)); put("unshown", h.unshown); put("size", h.size); put("words", h.words()) }

    /** A long duel by its digest and its length, its end as it is. */
    private fun held(t: String): String = if (t.length <= 1_500) t else "${ParityJson.sha256(t.encodeToByteArray())} ${t.length} ${t.takeLast(300)}"

    private fun point(p: AuthorExam.Point): JsonObject = buildJsonObject {
        put("id", p.id); put("author", p.author); put("opponent", opt(p.opponent)); put("context", held(p.context)); put("target", strs(p.target.map { "${it.at} ${it.play}" })); put("hand", hand(p.hand)); put("played", strs(p.played)); put("cards", strs(p.cards))
    }

    /** A duel long enough that its start is cut, whose plays are asides and draws beside real ones. */
    private val long: String = ParityDuelingBook.doc(seat("Ada", 100, 10, 0), seat("Bo", 200, 10, 0), buildList {
        add(play("Enter M1", "Ada")); add(play("Duel message", "Bo") { put("message", "good\nluck") })
        for (w in listOf("Target card", "Targeted", "Reveal card from hand", "Declare", "Coin", "Flip coin", "toss  coin", "Die", "Roll dice", "Life points", "LifePoints", "Thinking hard", "Attack", "Attack directly", "Draw card", "draw")) add(play(w, "Ada") { at(101); card("Ember 1") })
        for (w in listOf("Ada targets \"Heron 2\"", "Targeted \"Heron 2\"", "reveals \"Heron 2\"", "Ada declared \"Heron 2\"", "Flipped a coin for \"Heron 2\"", "tossed  a coin \"Heron 2\"", "rolls a die \"Heron 2\"", "Attacks \"Heron 2\"", "Ada drew \"Heron 2\"", "Draws \"Heron 2\"")) add(play("Resolve", "Ada") { log(w) })
        add(play("Resolve", "Ada") { log("Drewry \"Heron 2\"") }); add(play("Attacker's effect", "Ada") { card("Ember 5"); log("Activated its effect") }); add(play("Drawbridge", "Ada") { card("EMBER 5") }); add(play("Set ST", "Ada") { at(103); card("Ember 3") })
        add(play("Enter EP", "Ada")); add(play("End turn", "Ada")); add(play("Enter DP", "Bo")); repeat(420) { add(play("Resolve", "Bo") { log("Bo thinks about line $it of a long, long turn of his", "Private $it") }) }
        add(play("Resolve", "Bo") { log("", "Only Bo saw \"Heron 2\"") }); add(play("Enter EP", "Bo")); add(play("End turn", "Bo")); add(play("Enter DP", "Ada")); add(play("Draw card", "Ada") { at(104); card("Ember 4") }); add(play("Enter M1", "Ada"))
        for (i in 105..109) add(play("Set ST", "Ada") { at(i); card("Ember $i") }); add(play("Normal Summon", "Ada") { at(104, "M-1"); card("Ember 4") }); add(play("SS ATK from GY", "Ada") { at(104); card("Ember 4") }); add(play("Mill", "Ada") { at(100); card("Ember 0") })
        add(play("Quit duel", "Ada")); add(play("Begin next duel")); add(play("Enter M1", "Bo")); add(play("Set ST", "Bo") { at(201) }); add(play("End turn", "Bo")); add(play("Enter DP", "Ada")); add(play("Set ST", "Ada") { at(101); card("Ember 1") })
    })

    private val stored = listOf(
        "", " ", "[]", "{}", "null",
        // 1.1.44.
        "[{\"at\":1760000000000,\"deckId\":\"d1\",\"model\":\"m\",\"effort\":\"high\",\"playbook\":12,\"guide\":4000,\"answers\":[{\"id\":\"r1-g1-t2\",\"replay\":1,\"game\":1,\"turn\":2,\"target\":[\"A\"],\"answer\":[\"A\"],\"first\":true,\"recall\":1.0,\"precision\":1.0}]}]",
        // Before the hand was shown.
        "[{\"at\":1760000000000,\"deckId\":\"d1\",\"course\":\"c1\",\"model\":\"m\",\"effort\":\"high\",\"playbook\":12,\"guide\":4000,\"answers\":[{\"id\":\"r1-g1-t2\",\"replay\":1,\"game\":1,\"turn\":2,\"target\":[\"A\",\"B\"],\"answer\":[\"A\"],\"first\":true,\"recall\":0.5,\"precision\":1.0,\"why\":\"w\"},{\"id\":\"r1-g1-t4\",\"replay\":1,\"game\":1,\"turn\":4,\"target\":[\"C\"],\"missed\":true}]}]",
        // This build's, a control, and a later build's keys.
        "[{\"at\":1,\"deckId\":\"d\",\"version\":2,\"control\":true,\"answers\":[{\"id\":\"i\",\"replay\":1,\"game\":1,\"turn\":1,\"target\":[],\"order\":0.5,\"heldBack\":0.3333333333333333,\"hand\":[\"A\",\"D\"],\"later\":{}}],\"later\":1},{\"at\":2,\"deckId\":\"e\",\"version\":1,\"answers\":[{\"id\":\"i\",\"replay\":1,\"game\":1,\"turn\":1,\"target\":[\"x\"],\"order\":null,\"hand\":[]}]}]",
        "[{\"at\":1}]", "[{\"at\":1,\"deckId\":\"d\",\"model\":null}]", "[{at:1,deckId:d}]",
    )

    private fun run(xs: List<ExamAnswer>, version: Int = 2, control: Boolean = false, model: String = "m", effort: String = "high", course: String = "c", playbook: Int = 3, guide: Int = 90, deck: String = "d") = ExamRun(5, deck, course, model, effort, playbook, guide, xs, version, control)

    private fun answers(r: SplitMix, n: Int, from: Int = 1): List<ExamAnswer> = (0 until n).map { i ->
        val missed = r.below(9) == 0
        ExamAnswer("r${from + i}-g1-t1", from + i, 1, 1, listOf("A"), first = !missed && r.below(3) > 0, recall = r.below(5) / 4.0, precision = r.below(4) / 3.0, missed = missed, order = if (r.below(3) == 0) null else r.below(4) / 3.0, heldBack = if (r.below(3) == 0) null else r.below(7) / 6.0, hand = if (r.below(4) == 0) null else listOf("A"))
    }

    private fun log(runs: List<ExamRun>): JsonPrimitive = JsonPrimitive(ExamLog.write(runs))

    private fun exam(): ParityLane {
        val c = ParityAiCourse.Cases()
        val docs = listOf(whole, long) + ParityDuelingBook.written.filter { DbReplays.parse(it) != null } + ParityDuelingBook.drawn.take(6) + (21L..24L).map { ParityDuelingBook.made(it, games = 2, length = 50, wild = false) }
        for (d in docs + (ParityDuelingBook.stirred() + ParityStir.documents("exams", listOf(whole, long) + shapes)).filter { DbReplays.parse(it) != null && converts(it) }) for (who in listOf("Ada", "Bo") + if (d == whole) listOf("Cy") else emptyList()) for (table in if (d == whole || d == long) listOf(true, false) else listOf(true)) {
            c.ask("points", { put("raw", d); put("author", who); put("table", table) }, buildJsonArray { AuthorExam.points(7, DbReplays.parse(d)!!, who, if (table) d else null).forEach { add(point(it)) } })
        }
        c.ask("points", { put("raw", watched); put("author", "Cy"); put("table", false) }, buildJsonArray { AuthorExam.points(7, DbReplays.parse(watched)!!, "Cy", null).forEach { add(point(it)) } })
        for ((d, who) in listOf(whole to "Ada", whole to "Bo", whole to "Cy", long to "Ada", ParityDuelingBook.drawn[3] to "Ada", ParityDuelingBook.drawn[0] to "Bo", ParityDuelingBook.drawn[8] to "Ada", "" to "Ada", "{}" to "Ada")) {
            val places = (-1..70).toList() + listOf(113, 118, 124, 999)
            c.ask("table", { put("raw", d); put("author", who); put("at", ParityAiCourse.ints(places)) }, buildJsonArray { val t = ExamTable.of(d, who); places.forEach { p -> val s = t?.at(p); add(if (s == null) JsonNull else buildJsonObject { put("hand", hand(s.hand)); put("lines", strs(s.lines)) }) } })
        }
        for (d in (ParityDuelingBook.stirred() + ParityStir.documents("tables", listOf(whole, long) + shapes)).filter(::converts)) { val places = (-1..45).toList(); c.ask("table", { put("raw", d); put("author", "Ada"); put("at", ParityAiCourse.ints(places)) }, buildJsonArray { val t = ExamTable.of(d, "Ada"); places.forEach { p -> val s = t?.at(p); add(if (s == null) JsonNull else buildJsonObject { put("hand", hand(s.hand)); put("lines", strs(s.lines)) }) } }) }
        c.ask("table", { put("raw", JsonNull); put("author", "Ada"); put("at", ParityAiCourse.ints(listOf(1))) }, buildJsonArray { add(if (ExamTable.of(null, "Ada")?.at(1) == null) JsonNull else JsonPrimitive("a table")) })
        for (h in listOf(ExamTable.Hand(emptyList(), 0), ExamTable.Hand(emptyList(), 1), ExamTable.Hand(emptyList(), 5), ExamTable.Hand(listOf("A"), 0), ExamTable.Hand(listOf("A", "B", "A"), 0), ExamTable.Hand(listOf("A", "B"), 1), ExamTable.Hand(listOf("A", "A"), 3))) c.ask("hand", { put("named", strs(h.named)); put("unshown", h.unshown) }, hand(h))
        // The positions a run asks.
        val many = (1..9).flatMap { r -> (1..3).flatMap { g -> (1..3).map { t -> AuthorExam.Point(r, g, t * 2, "Ada", null, "", emptyList()) } } }.reversed()
        for (max in listOf(0, 1, 5, AuthorExam.MAX_POINTS, 99)) c.ask("pick", { put("points", strs(many.map { it.id })); put("max", max) }, strs(AuthorExam.pick(many, max).map { it.id }))
        // Graded.
        val cards = listOf("Ember 1", "Moth \"C\"", "ember-1!", "Heron", "Lantern", " ", "Owl", "Wren", "Finch", "Swift", "Crow")
        val asked = listOf(
            emptyList<Int>() to emptyList(), listOf(0) to emptyList(), listOf(0, 1) to listOf(2, 1), listOf(0, 1, 3) to listOf(3, 1, 0), listOf(0, 1, 3) to listOf(1, 0, 4, 6), listOf(5) to listOf(0), listOf(0, 1, 3, 4, 6, 7) to listOf(7, 6, 5, 4, 3, 2, 1, 8, 9, 10), listOf(9) to listOf(0, 1, 3, 4, 6, 7, 8, 10, 9),
            // One card twice, in two spellings.
            listOf(0, 2, 1, 1) to listOf(0, 0, 3),
        )
        for ((t, a) in asked) for (h in listOf(null, emptyList(), listOf(0, 1), listOf(0, 3, 8, 2, 10))) for (p in listOf(null, emptyList(), listOf(0, 3, 9))) {
            val (target, answer) = t.map { cards[it] } to a.map { cards[it] }
            val g = if (p == null) AuthorExam.grade(target, answer, h?.map { cards[it] }) else AuthorExam.grade(target, answer, h?.map { cards[it] }, p.map { cards[it] })
            c.ask("grade", { put("target", strs(target)); put("answer", strs(answer)); put("hand", h?.let { xs -> strs(xs.map { cards[it] }) } ?: JsonNull); put("played", p?.let { xs -> strs(xs.map { cards[it] }) } ?: JsonNull) },
                buildJsonObject { put("first", g.first); put("recall", bits(g.recall)); put("precision", bits(g.precision)); put("order", bits(g.order)); put("heldBack", bits(g.heldBack)); put("f1", bits(g.f1)) })
        }
        for (s in listOf("", "Moth \"C\"", "  A--b  ", "\u00c9TUDE \u4e2d", "\ud83c\udccf x")) c.ask("norm", { put("text", s) }, JsonPrimitive(AuthorExam.norm(s)))
        // The sittings, kept.
        for (t in stored) {
            c.ask("log", { put("text", t) }, log(ExamLog.read(t)))
            val one = t.removePrefix("[").removeSuffix("]")
            for ((a, b) in listOf(one to null, null to one, "" to one, "{}" to one)) c.ask("sitting", { put("text", opt(a)); put("old", opt(b)) }, opt(ExamLog.readSitting(a, b)?.let(ExamLog::writeSitting)))
        }
        // Both files are there: the course's own is read, not the deck's old one.
        val ownFile = "{\"at\":1,\"deckId\":\"d\",\"course\":\"c1\"}"
        val oldFile = "{\"at\":2,\"deckId\":\"d\"}"
        c.ask("sitting", { put("text", ownFile); put("old", oldFile) }, opt(ExamLog.readSitting(ownFile, oldFile)?.let(ExamLog::writeSitting)))
        for (d in listOf("d1", "A deck/..", "")) for (k in listOf("", " ", "c 1")) for (x in listOf(false, true)) c.ask("paths", { put("deck", d); put("course", k); put("control", x) }, strs(listOf(ExamLog.path(d), ExamLog.sitting(d, k, x), ExamLog.oldSitting(d))))
        val r = SplitMix(5)
        val sat = run(answers(r, 4) + answers(r, 2))
        val ids = listOf("r2-g1-t1", "r1-g1-t1", "r9-g1-t1", "r4-g1-t1")
        val others = listOf(sat, sat.copy(deckId = "e"), sat.copy(version = 1), sat.copy(control = true), sat.copy(model = "n"), sat.copy(effort = "low"), sat.copy(course = "k"), sat.copy(playbook = 4), sat.copy(guide = 1), sat.copy(control = true, version = 7), sat.copy(control = true, deckId = "e"), sat.copy(control = true, course = "k"))
        for (o in others) for (x in listOf(false, true)) for (v in listOf(1, 2)) c.ask("resume", { put("sitting", ExamLog.writeSitting(o)); put("ids", strs(ids)); put("version", v); put("control", x) }, buildJsonObject {
            put("why", opt(ExamLog.afresh(o, "d", "m", "high", "c", 3, 90, v, x))); put("kept", strs(ExamLog.resume(o, "d", "m", "high", ids, "c", 3, 90, v, x).map { "${it.id} ${it.recall}" }))
            put("plain", strs(ExamLog.resume(o, "d", "m", "high", ids, "c").map { it.id }))
        })
        c.ask("resume", { put("sitting", JsonNull); put("ids", strs(ids)); put("version", 2); put("control", false) }, buildJsonObject { put("why", opt(ExamLog.afresh(null, "d", "m", "high"))); put("kept", strs(ExamLog.resume(null, "d", "m", "high", ids).map { it.id })); put("plain", strs(emptyList())) })
        // Read and compared.
        val runs = listOf(run(emptyList()), run(emptyList(), control = true), run(answers(r, 1)), run(answers(r, 7), version = 1), run(answers(r, 40)), run(answers(r, 40), control = true, model = "n"), run(answers(r, 40, 30), effort = "", model = ""), run(answers(r, 3, 900)), run(answers(r, 12), version = 1, control = true), run(answers(r, 9), version = 5), sat,
            run(answers(r, 20).map { it.copy(first = true, missed = false, order = null, heldBack = null) }), run(answers(r, 20).map { it.copy(first = false) }), run(answers(r, 20).mapIndexed { i, a -> a.copy(first = i < 13, missed = false) }, control = true),
            // An eighth, half a percent over twelve; and answers said to be both first and missed.
            run(answers(r, 8).mapIndexed { i, a -> a.copy(first = i == 0, missed = false) }), run(answers(r, 8).mapIndexed { i, a -> a.copy(first = i < 4, missed = i < 2) }))
        for (x in runs) c.ask("words", { put("run", ExamLog.writeSitting(x)) }, buildJsonObject {
            put("words", x.words()); put("f1", bits(x.f1)); put("asked", x.asked); put("firsts", x.firsts); put("shown", x.handShown); val (lo, hi) = x.range(); put("range", buildJsonArray { add(bits(lo)); add(bits(hi)) })
            put("heldBack", buildJsonArray { x.heldBack?.let { (m, k) -> add(bits(m)); add(JsonPrimitive(k)) } }); put("order", buildJsonArray { x.order?.let { (m, k) -> add(bits(m)); add(JsonPrimitive(k)) } })
        })
        for ((i, a) in runs.withIndex()) for ((j, b) in runs.withIndex()) {
            // Every sitting on both sides, and enough of the pairs: each beside itself, its neighbour and a spread of the rest.
            if (i != j && j != i + 1 && (i * 5 + j * 3) % 7 > 1) continue
            val p = ExamPairs.of(a, b)
            c.ask("compare", { put("run", ExamLog.writeSitting(b)); put("before", ExamLog.writeSitting(a)) }, buildJsonObject {
                put("since", ExamLog.compare(b, a)); put("beside", ExamLog.compare(b, null, a)); put("alone", ExamLog.compare(b, null))
                put("pairs", ParityAiCourse.ints(listOf(p.shared, p.both, p.onlyA, p.onlyB, p.neither, p.discordant))); put("a", bits(p.a)); put("b", bits(p.b)); put("p", near(p.p)); put("noise", p.withinNoise); put("call", p.call())
            })
        }
        for (v in 0..3) c.ask("version", { put("version", v) }, JsonPrimitive(ExamRun.versionWords(v)))
        val met = listOf(listOf("Ada", "Bo"), listOf("Cy", "Ada"), listOf("Bo", "Bo"), listOf("Dee", "Cy"))
        for (n in 0..4) c.ask("lead", { put("players", buildJsonArray { met.take(n).forEach { add(strs(it)) } }) }, opt(ExamAuthor.lead(met.take(n).mapIndexed { i, ps -> ReplayStats.Entry(i, 1, com.kaiharimoto.mastertool.core.ai.course.DbReplay(ps, "", emptyList())) })))
        // What Ai is told.
        for (x in listOf(false, true)) for ((deck, guide) in listOf("Lanterns" to " - a line \n", " " to "", "Lanterns" to " ")) c.ask("system", { put("control", x); put("deck", deck); put("guide", guide) }, JsonPrimitive(ExamBrief.system("Ai", " A soul.\n", deck, guide, x)))
        c.ask("ask", {}, JsonPrimitive(ExamBrief.ask(AuthorExam.Point(3, 2, 5, "Ada", "Bo", "The duel.", emptyList()))))
        c.ask("tool", {}, buildJsonObject { val t = ExamBrief.answer; put("name", t.name); put("description", t.description); put("schema", t.schema); put("group", t.group.name); put("phase", t.phase); put("destructive", t.destructive); put("tools", strs(ExamBrief.toolsFor(false))); put("control", strs(ExamBrief.toolsFor(true))) })
        c.ask("constants", {}, strs(listOf("${AuthorExam.TARGET}", "${AuthorExam.CONTEXT}", "${AuthorExam.MAX_POINTS}", "${ExamRun.FIRST}", "${ExamRun.VERSION}", ExamLog.DIR, "${ExamPairs.ALPHA}")))
        return ParityLane("author-exam", "core/ai/exam: the author's turns as positions, Ai's plays graded, the sittings kept, gone on from and compared", c.all)
    }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.report.GuideDoc
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.ReportMeasures
import com.kaiharimoto.mastertool.core.ai.report.ReportPdf
import com.kaiharimoto.mastertool.core.ai.report.SessionQuestions
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.prep.DecklistSheet
import com.kaiharimoto.mastertool.core.siding.GuideCard
import com.kaiharimoto.mastertool.core.siding.GuideContent
import com.kaiharimoto.mastertool.core.siding.GuideFonts
import com.kaiharimoto.mastertool.core.siding.GuideMatchup
import com.kaiharimoto.mastertool.core.siding.GuidePlan
import com.kaiharimoto.mastertool.core.siding.GuideStyle
import com.kaiharimoto.mastertool.core.siding.GuideTurn
import com.kaiharimoto.mastertool.core.siding.SidingGuide
import com.kaiharimoto.mastertool.core.siding.Turn
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.3: the app's plain sheets. `session-report`: a Fine Tuning session's report as it is kept, read and compared, what Ai
 * asked in it, a deck's guide under its sections, and both printed. `sheet-pages`: the decklist to hand in. `siding-guide`: the
 * plans against a field, as pictures and as names. A PDF is written
 * with no zlib and held whole by its digest, its drawing beside it as text. Made-up decks, players and words.
 */
internal object ParitySheets {
    fun lanes(): List<ParityLane> = listOf(reports(), decklists(), sidingGuides())

    private val NAMES = listOf("inter_regular", "inter_bold", "jetbrainsmono_regular")
    private val fonts: GuideFonts by lazy { GuideFonts(ParityFonts.of(NAMES[0]), ParityFonts.of(NAMES[1]), ParityFonts.of(NAMES[2])) }

    /** A file whole by its digest, and what its pages draw, line by line, which says where two differ. */
    private fun file(bytes: ByteArray): JsonObject = buildJsonObject {
        put("bytes", bytes.size); put("sha256", ParityJson.sha256(bytes))
        val text = bytes.toString(Charsets.ISO_8859_1)
        put("drawn", strs(text.split("stream\n").filter { it.startsWith("BT /F") }.flatMap { it.substringBefore("\nend").lines() }))
    }

    private fun input(op: String, vararg more: Pair<String, JsonElement>) = buildJsonObject { put("op", op); put("fonts", ParityFonts.hashes(NAMES)); more.forEach { (k, v) -> put(k, v) } }

    // ---- session-report ----------------------------------------------------------------------------------------------------

    private const val FULL = """{"deckId":"d/1","deckName":"Made-up deck","at":1759000900000,"mode":"study","intensity":"deep","summary":"It learned **two** lines of [[Alpha Wisp]], and `counts` them.","learned":["Open [[Alpha Wisp]].","**Hold** the *rest*, and say so at a length that goes past one line of the page and on to the next one."],"insights":["Cut one.","Add one."],"openQuestions":["Why three?"],"understanding":62,"playing":45,"mirror":50,"why":"More duels would raise it.","questions":[{"question":"What wins?","answer":"The **board**."},{"question":"And `then`?","answer":" "}],"startedAt":1759000000000,"deckPrint":"p1","measured":[{"what":"The exam","value":"3 of 9","detail":"33 %"},{"what":"Its duels","value":"won 1 of 2"}],"against":"Made-up Aggro"}"""
    private const val BARE = """{"deckId":"d/1","deckName":"Made-up deck","at":5,"mode":"tune"}"""
    private const val LATER = """{"deckId":"d/1","deckName":"Made-up deck","at":1759000000000,"mode":"principles","understanding":70,"playing":45,"mirror":20,"why":"","startedAt":1759000000001}"""

    private val FILES = listOf(
        null, "", " ", "[]", "[$FULL]", "[$LATER,$BARE,$FULL]", "[$BARE,{\"deckId\":\"d\"}]", "{}", "not json", """[{"deckId":"d","deckName":"n","at":"7","mode":later,"later":[1],"learned":null,"understanding":null,"measured":null,"deckPrint":null}]""",
        // 1.0.54's, before a report knew its print, its measures or its matchup.
        """[{"deckId":"d","deckName":"Made-up deck","at":100,"mode":"tune","intensity":"standard","summary":"s","learned":["a"],"insights":[],"openQuestions":[],"understanding":40,"playing":30,"mirror":45,"why":"w","questions":[{"question":"q","answer":"a"}],"startedAt":50}]""",
        """[{"deckId":"d","deckName":"n","at":9223372036854775807,"mode":"x","startedAt":1}]""", """[{"deckId":"d","deckName":"n","at":5,"mode":"x"},{"deckId":"e","deckName":"n","at":5,"mode":"y"}]""",
    )

    private const val GUIDE = "# Made-up deck\n\n- Goals: Set and pass with [[Alpha Wisp]].\n- **Lines:** [[Alpha Wisp]] finds [[Bravo Wisp]], and **that** wins.\n- roles: [[Bravo Wisp]] extends; [[ Bravo Wisp ]] again.\n- A note with no label, [[Zulu]] and [[Alpha Wisp]].\n- Combo: One more line.\n- Odd label: kept whole.\n"

    private val TURNS = """[{"role":"USER","parts":[{"type":"text","text":"Teach it."}]},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"1","name":"ask_user","input":{"question":" What wins? "}},{"type":"tool_use","id":"2","name":"ask_user","input":{"question":"Unanswered?"}},{"type":"tool_use","id":"3","name":"ask_user","input":{"question":" "}},{"type":"tool_use","id":"4","name":"ask_user","input":{"question":["a"]}},{"type":"tool_use","id":"5","name":"other","input":{"question":"Not asked"}},{"type":"tool_use","id":"6","name":"ask_user","input":{"question":7}},{"type":"tool_use","id":"7","name":"ask_user","input":{"question":null}}]},
        {"role":"USER","parts":[{"type":"tool_result","id":"1","name":"ask_user","content":"The person answered: The board. "},{"type":"tool_result","id":"1","name":"ask_user","content":"The person answered: Twice, the last."},{"type":"tool_result","id":"6","name":"ask_user","content":"Closed","isError":true}]}]"""

    private val turns = Json { ignoreUnknownKeys = true }

    private fun scored(at: Long, u: Int, p: Int, m: Int) = SessionReport("d", "Made-up deck", at, "tune", understanding = u, playing = p, mirror = m)

    private fun reports(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for ((i, text) in FILES.withIndex()) cases += ParityCase("a deck's reports $i", input("log", "text" to ParityGuide.opt(text)), buildJsonObject {
            val log = ReportLog.read(text)
            put("written", ReportLog.write(log)); put("again", ReportLog.read(ReportLog.write(log)) == log); put("minutes", buildJsonArray { log.forEach { add(JsonPrimitive(it.minutes)) } })
            val next = scored(7, 50, 40, 30)
            put("added", ReportLog.write(ReportLog.add(log, next))); put("last", ReportLog.write(ReportLog.add(log, next, keep = 1)))
            put("change", buildJsonArray { (log + next).forEach { r -> add(ReportLog.change(log, r) { it.understanding }?.let { JsonPrimitive(it) } ?: JsonNull); add(ReportLog.change(log, r) { it.mirror }?.let { JsonPrimitive(it) } ?: JsonNull) } })
        })
        val scores = listOf(null, Double.NaN, -5.0, 0.0, 0.004, 0.005, 0.5, 0.625, 0.999, 1.0, 1.5, 62.0, 62.5, 99.5, 100.0, 101.0, 1e30, Double.NEGATIVE_INFINITY)
        cases += ParityCase("what a report is called", input("words", "scores" to buildJsonArray { scores.forEach { add(it?.let { s -> ParityJson.double(s) } ?: JsonNull) } }), buildJsonObject {
            put("modes", strs(SessionReport.MODES + listOf("", "other")).let { all -> buildJsonArray { all.forEach { add(JsonPrimitive(SessionReport.modeWords((it as JsonPrimitive).content))) } } }); put("scores", buildJsonArray { scores.forEach { add(JsonPrimitive(SessionReport.score(it))) } })
            put("paths", strs(listOf("d1", "a/b", "", "\u00c9 x").map { ReportLog.path(it) })); put("none", ReportMeasures.NONE)
        })
        for ((i, text) in listOf(null, "", GUIDE, "- vs: Made-up Aggro\n- Goals:\n- Sources: s\n- : x").withIndex()) cases += ParityCase("a guide under its sections $i", input("doc", "text" to ParityGuide.opt(text)), buildJsonObject {
            val doc = GuideDoc.parse(text)
            put("title", doc.title); put("sections", buildJsonArray { doc.sections.forEach { s -> add(strs(listOf(s.name) + s.entries)) } }); put("count", doc.entryCount); put("empty", doc.isEmpty); put("cards", strs(doc.cardMentions()))
        })
        val spoken = turns.decodeFromString(ListSerializer(ChatTurn.serializer()), TURNS)
        cases += ParityCase("what it asked", input("asked", "turns" to JsonPrimitive(TURNS)), buildJsonObject {
            put("asked", buildJsonArray { SessionQuestions.of(spoken).forEach { add(strs(listOf(it.question, it.answer))) } }); put("reported", SessionQuestions.reported(spoken))
        })
        val filed = TURNS.replace("\"other\"", "\"session_report\"")
        cases += ParityCase("what it filed", input("asked", "turns" to JsonPrimitive(filed)), buildJsonObject {
            val all = turns.decodeFromString(ListSerializer(ChatTurn.serializer()), filed)
            put("asked", buildJsonArray { SessionQuestions.of(all).forEach { add(strs(listOf(it.question, it.answer))) } }); put("reported", SessionQuestions.reported(all))
        })

        val long = (1..60).joinToString("") { "- Lines: Entry $it, **bold** and [[Card $it]], at a length that takes this entry on to a second line of the printed page, as many do.\n" }
        val many = "[" + (1..11).joinToString(",") { """{"deckId":"d","deckName":"n","at":$it,"mode":"tune","understanding":${it * 9},"playing":${100 - it * 8},"mirror":${if (it % 2 == 0) 50 else 47},"why":"Why $it."}""" } + "]"
        val cards = listOf("Alpha Wisp", "A name that is much too long to stand on one line under its card, or two", "Unbreakablelongcardname", "Two words", "E", "F", "G", "H", "Ninth")
        val guides = listOf(
            Triple("empty", listOf("", "[]"), emptyList<String>()), Triple("one session", listOf(GUIDE, "[$FULL]"), cards), Triple("many", listOf(long, many), cards.take(2)), Triple("a session with no why", listOf(GUIDE, "[$LATER,$BARE]"), emptyList()),
        ) + (35..39).map { n -> Triple("$n entries and a heading", listOf((1..n).joinToString("") { "- Lines: E$it\n" } + "- Weak points: w\n", "[]"), emptyList()) }
        for ((name, texts, key) in guides) cases += ParityCase("the living guide, $name", input("guide", "text" to JsonPrimitive(texts[0]), "log" to JsonPrimitive(texts[1]), "cards" to strs(key)), file(
            ReportPdf.guide(GuideDoc.parse(texts[0]), if (name == "many") "A deck whose name is too long for the head of the page it stands on" else "Made-up deck", ReportLog.read(texts[1]), key.mapIndexed { i, n -> ReportPdf.KeyCard(CardId(900000001 + i), n) }, "1 October", fonts, { if (it.value % 2 == 1) PdfImage(1, 1, byteArrayOf(1, 2, 3)) else null }, null),
        ))
        val sessions = listOf(FULL to "[$FULL,$LATER,$BARE]", BARE to "[]", LATER to "[$FULL,$LATER,$BARE]", FULL.replace("\"against\":\"Made-up Aggro\"", "\"against\":\"\"").replace("\"mode\":\"study\"", "\"mode\":\"\u4e00\"") to "[$FULL]")
        for ((i, s) in sessions.withIndex()) cases += ParityCase("a session's report $i", input("session", "report" to JsonPrimitive("[${s.first}]"), "log" to JsonPrimitive(s.second), "text" to JsonPrimitive(if (i == 1) "" else GUIDE)), file(
            ReportPdf.session(ReportLog.read("[${s.first}]").single(), ReportLog.read(s.second), GuideDoc.parse(if (i == 1) "" else GUIDE), "1 October", fonts, null),
        ))
        return ParityLane("session-report", "com.kaiharimoto.mastertool.core.ai.report.SessionReport, ReportLog, GuideDoc, SessionQuestions, ReportPdf", cases)
    }

    // ---- sheet-pages -------------------------------------------------------------------------------------------------------

    private fun rows(n: Int, name: String) = (1..n).map { DecklistSheet.Line(it % 3 + 1, "$name $it") }

    private fun decklists(): ParityLane {
        val none = DecklistSheet.Content("", "", "", "", "", "", emptyList(), emptyList(), emptyList(), emptyList(), emptyList())
        val some = DecklistSheet.Content("A made-up player", "0000000000", "Nowhere", "A regional", "1 October 2026", "Made-up deck", rows(9, "Monster"), rows(3, "Spell"), rows(2, "Trap"), rows(5, "Side"), rows(6, "Extra"))
        val long = "A card whose full English name is far too long for the column it has to stand in, whatever its size"
        val sheets = listOf(
            "nothing" to none, "a deck" to some, "long names" to some.copy(deckName = "$long $long", eventName = "$long $long", monsters = listOf(DecklistSheet.Line(12, "A name set a little smaller to fit"), DecklistSheet.Line(3, long), DecklistSheet.Line(1, "W\u4e00")) + (28..44).map { DecklistSheet.Line(1, "A name of $it ".padEnd(it, 'n')) }),
            "full columns" to some.copy(monsters = rows(20, "Monster"), side = rows(15, "Side")), "past its rows" to some.copy(monsters = rows(21, "Monster"), side = rows(31, "Side")), "a blank name" to some.copy(playerName = "Mononym", deckName = " "),
        )
        fun json(c: DecklistSheet.Content) = buildJsonObject {
            val (first, last) = DecklistSheet.splitName(c.playerName)
            put("words", strs(listOf(first, last, c.cardGameId, c.country, c.eventName, c.eventDate, c.deckName)))
            put("rows", buildJsonArray { listOf(c.monsters, c.spells, c.traps, c.side, c.extra).forEach { all -> add(buildJsonArray { all.forEach { l -> add(buildJsonArray { add(JsonPrimitive(l.count)); add(JsonPrimitive(l.name)) }) } }) } })
        }
        return ParityLane("sheet-pages", "com.kaiharimoto.mastertool.core.prep.DecklistSheet", sheets.map { (name, c) -> ParityCase(name, JsonObject(input("sheet") + json(c)), file(DecklistSheet.write(c, fonts, null))) })
    }

    // ---- siding-guide ------------------------------------------------------------------------------------------------------

    private fun cards(vararg all: Triple<Int, String, Int>) = all.map { (id, name, n) -> GuideCard(CardId(900_000_000 + id), name, n) }
    private const val LONG = "They go second into our board. Keep the answer for their first play; we win by a longer game than theirs, a card at a time."

    private fun sidingGuides(): ParityLane {
        val traps = cards(Triple(1, "Alpha Wisp", 2), Triple(2, "Bravo Wisp, whose name goes past one line of its half of the box and on", 1))
        val ins = cards(Triple(3, "Charlie Wisp", 2), Triple(4, "Delta Wisp", 1))
        val many = cards(*(5..15).map { Triple(it, "Wisp the ${it}th", it % 4) }.toTypedArray())
        val both = GuideTurn(Turn.FIRST, GuidePlan(traps, ins, LONG), GuidePlan(cards(Triple(8, "Echo Wisp", 2)), cards(Triple(9, "Foxtrot Wisp", 1)), "They break it at the end."))
        fun against(i: Int) = GuideMatchup("Opponent $i", if (i % 3 == 0) null else 10 + i, if (i % 2 == 0) LONG else "", (5..5 + i % 5).map { CardId(900_000_000 + it) }, listOf(both, GuideTurn(Turn.SECOND, if (i % 2 == 0) null else GuidePlan(ins, traps, ""), null)))
        val plain = GuideContent("Made-up deck", "A made-up web", "40 \u00b7 15 \u00b7 15", listOf(against(1)))
        val odd = listOf(
            GuideMatchup("A name so long that it is cut both in the table at a glance and over the block of its own matchup, wherever it stands", 7, "one\n\ntwo\n", emptyList(), listOf(
                GuideTurn(Turn.FIRST, GuidePlan(many, emptyList(), "Averyveryverylongwordthatnolineofaboxofaturnhasanyroomforsoitiscutwhereitmustbeandgoesononthenext"), GuidePlan(emptyList(), many, "")),
                GuideTurn(Turn.SECOND, GuidePlan(emptyList(), emptyList(), " "), GuidePlan(emptyList(), emptyList(), "A note alone.\n\nAnd a line.")),
            )),
            GuideMatchup("Nobody", 0, " ", listOf(CardId(900_000_002)), listOf(GuideTurn(Turn.SECOND, GuidePlan(emptyList(), emptyList(), "Nothing to change."), GuidePlan(emptyList(), emptyList(), "")))),
            GuideMatchup("No turns", null, "", emptyList(), emptyList()),
        )
        val sheets = listOf(
            "nothing" to GuideContent("", null, "0 \u00b7 0 \u00b7 0", emptyList()), "one matchup" to plain,
            "a field over pages" to plain.copy(matchups = (1..9).map(::against), webNotes = "$LONG $LONG\n\nThe last.", coverage = listOf("Not brought in: Delta Wisp.", LONG + LONG)),
            "odd ones" to plain.copy(deckName = "A deck whose name is too long for the head of the page it stands on, and is cut", webName = " ", matchups = odd, webNotes = " "),
            "a glance past its page" to plain.copy(matchups = (1..60).map { GuideMatchup("Opponent $it", it, "", emptyList(), listOf(GuideTurn(Turn.FIRST, null, null))) }),
        )
        fun plan(p: GuidePlan?): JsonElement = p?.let { buildJsonObject { listOf("out" to it.out, "into" to it.into).forEach { (k, all) -> put(k, buildJsonArray { all.forEach { c -> add(buildJsonArray { add(JsonPrimitive(c.id.value)); add(JsonPrimitive(c.name)); add(JsonPrimitive(c.count)) }) } }) }; put("note", it.note) } } ?: JsonNull
        fun json(c: GuideContent) = buildJsonObject {
            put("words", strs(listOf(c.deckName, c.webName.orEmpty(), c.counts, c.webNotes))); put("coverage", strs(c.coverage))
            put("matchups", buildJsonArray { c.matchups.forEach { m -> add(buildJsonObject {
                put("name", m.name); put("share", m.share?.let { JsonPrimitive(it) } ?: JsonNull); put("note", m.note); put("covers", buildJsonArray { m.covers.forEach { add(JsonPrimitive(it.value)) } })
                put("turns", buildJsonArray { m.turns.forEach { t -> add(buildJsonObject { put("first", t.turn == Turn.FIRST); put("plan", plan(t.plan)); put("theirs", plan(t.theirs)) }) } })
            }) } })
        }
        // Two cards in three have a picture, and each asking makes a new one: the file holds each once all the same.
        fun picture(id: CardId) = if (id.value % 3 == 0) null else PdfImage(1, 1, byteArrayOf(1, 2, (id.value % 100).toByte()))
        val cases = sheets.flatMap { (name, c) -> GuideStyle.entries.map { style ->
            ParityCase("$name, ${style.name}", JsonObject(input("sheet", "list" to JsonPrimitive(style == GuideStyle.LIST)) + json(c)), file(SidingGuide.write(c, fonts, ::picture, null, style)))
        } }
        return ParityLane("siding-guide", "com.kaiharimoto.mastertool.core.siding.SidingGuide", cases)
    }
}

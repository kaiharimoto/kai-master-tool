package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.BrainMeasure
import com.kaiharimoto.mastertool.core.ai.brain.BrainSeries
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.lab.GuideMeasures
import com.kaiharimoto.mastertool.core.ai.lab.LabBook
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.LabStart
import com.kaiharimoto.mastertool.core.ai.lab.LabVerify
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R6.5a, `lab-book`: what R6.4b left of the harness lab for the guide's book: `reader_guide` in a trial's run, the app's
 * check before a run ends, what a run wrote over the book it was handed, a book as the judge reads it, and a book measured;
 * and `BrainMeasure`'s exam against its control. Made-up books, decks, people and cards: the guide lanes' own.
 */
internal object ParityLabBook {
    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt
    private val small = Json { encodeDefaults = false }
    private fun double(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull
    private fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    private fun long(t: String): String = if (t.length <= 600) t else held(t)
    private fun read(t: String): GuideBook = GuideBook.json.decodeFromString(GuideBook.serializer(), t)

    private val main = listOf("Echo Gem", "Echo Gem", "Alpha Wisp", "Alpha Wisp", "Alpha Wisp", "Bravo Imp", "Moth", "Paper Lantern", "Lantern")
    private val deck = GuideMeasures.Deck(main, listOf("Tango Fused"), listOf("Delta Ox", "Delta Ox"))
    private val texts = mapOf(
        "alpha wisp" to "Add 1 \"Echo\" card from your deck, or Special Summon Bravo Imp.", "echo gem" to "Draw 1 card.", "bravo imp" to "", "paper lantern" to "You can send 1 \"X\" card.", "tango fused" to "2 monsters", "lantern" to "Paper.", "elk" to "Draw.", "alpha wisp prime" to "x",
    )

    /** Every kind of block, worded and bare, for the judge's reading and the measures. */
    private val whole = """{"title":"Made-up book","subtitle":"By nobody","bigIdea":"Set and pass, then win 40 % of the time.","writingStyle":"private 99 %","methodology":"public",
"roles":[{"name":"Starters","cards":[{"card":"Echo Gem","copies":2,"note":"first"},{"card":"alpha wisp","copies":3}]},{"name":"Rest","cards":[{"card":"Stray Card"}]}],"chapters":[
{"id":"c1","title":"Start","summary":"What it is.","sections":[{"id":"c1/a","title":"One","blocks":[
{"type":"text","id":"1","text":"Open [[Alpha Wisp]] in 33.8 % of hands.\n\nThen a Combo piece.\n \nMoth is here.","label":"Idea"},{"type":"text","id":"2","text":"Bare words. (estimate) 12 %"},
{"type":"lesson","id":"3","maxim":"Never chain first.","card":"Bravo Imp","number":"3","label":"copies"},{"type":"lesson","id":"4","maxim":"Pass."},
{"type":"odds","id":"5","hand":6,"rows":[{"label":"A starter","cards":["Echo Gem","Moth"]},{"label":"A role","role":"Rest"}]},{"type":"cells","id":"6"},
{"type":"engine","id":"7","edges":[{"from":"Echo Gem","to":"Unknown One","verb":"finds"},{"from":"Moth","to":"Moth"}]},
{"type":"line","id":"8","line":{"name":"The line","note":"Mind the turn.","steps":[{"card":"Alpha Wisp","action":"Add Echo Gem and [[Bravo Imp]], then [[Alpha Wisp Prime]].","phase":"Main","stoppedBy":["Delta Ox"],"ifStopped":"Pass the turn."},{"card":"Echo Gem","action":"Draw into Paper Lantern."},{"card":"Nobody","action":"Take Moth and [[Moth]]."}],"endBoard":["Tango Fused"],"endSet":["Moth","Stray Card"]}},
{"type":"line","id":"9","line":{"name":"Bare line","steps":[]}},{"type":"lanes","id":"10","line":{"name":"Lanes","steps":[{"card":"Delta Ox","action":"Wait."}],"endSet":["Moth"]}}]}]},
{"id":"c2","title":"The math","sections":[{"id":"c2/a","title":"Two","blocks":[
{"type":"board","id":"11","up":["Tango Fused"],"down":["Moth","Echo Gem"],"caption":"The end"},{"type":"board","id":"12"},
{"type":"ledger","id":"13","side":{"matchup":"Herons","sideIn":["Delta Ox"],"sideOut":["Moth"],"theirChoke":"Their Card","plan":"Go slow.","why":"They burn out."}},{"type":"ledger","id":"14","side":{"matchup":"Mice"}},
{"type":"hands","id":"15"},{"type":"hands","id":"16","hands":[{"cards":["Echo Gem","Lost Card"],"verdict":"Keep","answer":"It opens."},{"cards":[],"verdict":"Pass"}]},
{"type":"checklist","id":"17","title":"Before you play","items":["Count.","Breathe out."]},{"type":"checklist","id":"18","items":["One"]},{"type":"table","id":"19","header":["A","B"],"rows":[["1","2 %"],["3"]]},
{"type":"cards","id":"20","cards":[{"card":"Moth","note":"flies","copies":1},{"card":"Zed"}]},{"type":"callout","id":"21","text":"Careful.","kind":"warn","card":"Moth"},{"type":"callout","id":"22","text":"So.","kind":" "},
{"type":"chart","id":"23","kind":"copies","role":"Starters","hand":6},{"type":"chart","id":"24","kind":"hand","cards":["Moth","Echo Gem"]},{"type":"chart","id":"25","kind":"bars","title":"Wins","unit":"","source":"made up","bars":[{"label":"One","value":40,"low":33.5,"high":47},{"label":"Two","value":0.25,"low":0.1}],"series":[{"name":"S","points":[[1,2.5],[1000000000,3]]}]},{"type":"chart","id":"26","kind":"line"},
{"type":"formula","id":"27","math":"a + b = 7","words":"Seven in all.","ref":"seven"},{"type":"formula","id":"28","math":"c"},{"type":"worked","id":"29","compute":"none","role":"Starters"},{"type":"worked","id":"30","compute":"both","cards":["Moth"],"hand":6},
{"type":"worked","id":"31","title":"By hand","steps":[{"math":"1 + 1","words":"Add."},{"math":"2"}],"result":{"value":"2","words":"Two."}},{"type":"worked","id":"32","steps":[{"math":"9"}],"result":{"value":"9"}},{"type":"worked","id":"33","steps":[{"math":"9"},{"math":"8"}]}]}]},
{"id":"c3","title":"The textbook","summary":" ","sections":[{"id":"c3/a","title":"Three","blocks":[
{"type":"matrix","id":"34","title":"Who wins","rows":{"label":"You","heads":["Fast"]},"cols":{"label":"Them","heads":["Slow","Odd"]},"cells":[["60 %","x"],["y"]]},{"type":"matrix","id":"35"},{"type":"lookup","id":"36","of":"cannons","cards":["Moth","Echo Gem"]},{"type":"lookup","id":"37","of":"cannons"},
{"type":"visual","id":"38","of":"cannons.panels","targets":[4,7]},{"type":"visual","id":"39","of":"cannons.panels"},{"type":"stepper","id":"40","target":"7"},{"type":"stepper","id":"41","of":"cannons"},
{"type":"stepper","id":"42","title":"The turn","frames":[{"words":"Look.","math":"1 + 2","you":{"hand":3,"monsters":["Moth"],"spells":["Echo Gem"]},"them":{"hand":1}},{"words":""}]},
{"type":"claim","id":"43","claim":"It is fast.","kind":"thesis","mechanism":"By drawing.","evidence":"In 40 % of games.","consequence":"Go first."},{"type":"claim","id":"44","claim":"It is slow.","evidence":"See [[#seven]]."},{"type":"claim","id":"45","claim":"It is odd.","kind":" ","evidence":"Said so.","mechanism":"m","consequence":"c"},
{"type":"choice","id":"46","card":"Moth","copies":1,"why":"It flies.","count":"One is enough.","instead":["Delta Ox","Zed"]},{"type":"choice","id":"47","card":"MOTH","why":"Same","count":"same"},{"type":"choice","id":"48","card":"Delta Ox","why":"w"},
{"type":"abstract","id":"49","text":"All of it, furthermore, in short."},{"type":"objectives","id":"50","items":["Count to 7."]},{"type":"objectives","id":"51","title":"You can","items":["a","b"]},{"type":"term","id":"52","term":"Combo piece","definition":"A card that is one.","also":["piece"]},{"type":"term","id":"53","term":"Brick-hand","definition":"No brick is good."},
{"type":"term","id":"54","term":" ","definition":"d"},{"type":"term","id":"55","term":"Lantern","definition":"A Paper Lantern."},{"type":"caption","id":"56","text":"Said below.","ref":"r"},{"type":"note","id":"57","text":"A note.","source":"a judge"},{"type":"note","id":"58","text":"Bare."},{"type":"text","id":"59","text":"A brick-hands is not it, nor re-Lantern, unnested, re-nested or nested-in. It wins 60 % of games."},{"type":"term","id":"61","term":"Nested","definition":"Inside."},
{"type":"later-kind","id":"60","term":"x","words":"Unknown [[Newer Card]] 77 %"}]}]},{"id":"c4","title":"Planned"}]}"""

    private val plain = """{"title":"Plain","chapters":[{"title":"Only","sections":[{"title":"S","blocks":[{"type":"text","text":"Words."}]}]}]}"""
    private val five = """{"title":"Five","chapters":[${(1..5).joinToString(",") { """{"title":"C$it","sections":[{"title":"s"}]}""" }}]}"""
    private val loose = """{"title":"Loose","chapters":[{"title":"L1","summary":"Moreover, it goes.","sections":[{"title":"s","blocks":[{"type":"text","text":"Furthermore, delve into it. Moreover \u2014 it wins \u2014 it holds. Notably, it unlocks a landscape."},{"type":"line","line":{"name":"Strays","steps":[{"card":"Nobody","action":"Take Echo Gem and Elk."},{"card":"Echo Gem","action":"Draw [[ Alpha Wisp ]], then Elk."},{"card":"Stray 0","action":"Pass."},{"card":"Stray 1","action":"Pass."},{"card":"Stray 2","action":"Pass."},{"card":"Stray 3","action":"Pass."},{"card":"Stray 4","action":"Pass."},{"card":"Stray 5","action":"Pass."},{"card":"Stray 6","action":"Pass."},{"card":"Stray 7","action":"Pass."},{"card":"Stray 8","action":"Pass."},{"card":"Stray 9","action":"Pass."},{"card":"Stray 10","action":"Pass."},{"card":"Stray 11","action":"Pass."},{"card":"Stray 12","action":"Pass."},{"card":"Stray 13","action":"Pass."},{"card":"Stray 14","action":"Pass."},{"card":"Stray 15","action":"Pass."},{"card":"Stray 16","action":"Pass."},{"card":"Stray 17","action":"Pass."},{"card":"Stray 18","action":"Pass."},{"card":"Stray 19","action":"Pass."},{"card":"Stray 20","action":"Pass."},{"card":"Stray 21","action":"Pass."}]}}]}]},{"title":"L2","sections":[{"title":"s","blocks":[{"type":"choice","card":"Moth","count":"Three","why":"three"},{"type":"choice","card":"Echo Gem","why":"It opens."},{"type":"choice","card":"Bravo Imp","count":"Two"},{"type":"claim","claim":"It wins.","mechanism":"m","evidence":"By feel.","consequence":"c"}]}]},{"title":"L3","sections":[{"title":"s","blocks":[{"type":"worked","title":"w","steps":["a","b"]},{"type":"worked","title":"w","steps":["a","b"],"result":"5"},{"type":"worked","title":"w","steps":["a"],"result":"5"}]}]},{"title":"L4","sections":[{"title":"s"}]},{"title":"L5","sections":[{"title":"s"}]},{"title":"Planned","summary":"Not written yet."}]}"""
    private val none = """{"title":"Nothing yet"}"""

    private fun ctx(book: List<String>?) = BookWriter.Context(
        known = { n -> (main + deck.extra + deck.side + "Stray Card").firstOrNull { it.equals(n.trim(), ignoreCase = true) } }, deck = book, now = 5L, deckPrint = "print-1", notesHash = "notes-1", extra = deck.extra,
    )

    private fun obj(t: String): JsonObject = Json.parseToJsonElement(t).jsonObject

    private val transcript = listOf(
        ChatTurn(Role.USER, listOf(Part.Text("They win 71 % of games.")), 1),
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("a", "hand_odds", obj("{}")), Part.ToolUse("b", "calculate", obj("{}")), Part.ToolUse("c", "mcp__neue__hand_odds", obj("{}"))), 2),
        ChatTurn(Role.USER, listOf(Part.ToolResult("a", "hand_odds", "It opens in 33.8 % of hands."), Part.ToolResult("b", "calculate", "0.4"), Part.ToolResult("c", "mcp__neue__hand_odds", "62.5 %")), 3),
    )

    private fun section(title: String, text: String) = """{"title":"$title","blocks":[{"type":"text","text":"$text"}]}"""
    private fun chapter(vararg s: String, title: String = "New chapter") = """{"action":"write_chapter","chapter":{"title":"$title","summary":"s","sections":[${s.joinToString(",")}]}}"""

    private val calls = listOf(
        """{"action":"outline"}""", """{"action":"nothing_like_it"}""", "{}", """{"action":"set_outline","chapters":[{"title":"One"},{"title":"Two"}]}""", """{"action":"set_front"}""", """{"action":"remove_chapter","id":"gone"}""", """{"action":"write_chapter"}""", """{"action":"write_chapter","chapter":"text"}""",
        """{"action":"write_chapter","chapter":{"title":"T"}}""", """{"action":"write_chapter","chapter":{"title":"In 55 %","sections":[]}}""",
        chapter(section("Proven", "In 33.8 % and 40 % of hands."), section("Mine", "In 62.5 % of them.")), chapter(section("Said", "They win 71 % of games.")), chapter(section("Good", "It opens."), section("Bad", "In 55 % and 56 % of games."), section("", "In 57 % of games.")), chapter(section("Good", "It opens."), """{"title":"Both","blocks":[{"type":"text","text":"In 55 % of games."},{"type":"text","text":" "}]}"""),
        chapter(section("Good", "It opens."), """{"title":7,"blocks":[{"type":"line","line":{"name":"L","steps":"none"}}]}""", section("Bad", "In 55 % of games.")), chapter(section("Bad", "In 55 % of games."), """{"title":null,"blocks":[{"type":"text","text":" "}]}"""), chapter(section("Fact", "In 88.1 % of hands."), section("Note", "In 21 % of hands.")),
        chapter(section("Bad", "In 55 % of games (estimate).")), chapter(section("Bad", "In 55 % of games."), "\"no section\""), """{"action":"write_chapter","chapter":{"sections":[${section("A", "Words.")},${section("B", "In 55 % of games.")}]}}""", chapter(section("A", "Again."), title = "Start"),
        """{"action":"replace_block","id":"c1","block":"1","with":{"type":"text","text":"In 55 % of hands."}}""", """{"action":"replace_block","id":"c1","block":"4","with":{"type":"lesson","maxim":"Go."}}""", """{"action":"add_section","id":"c1","section":${section("More", "Words.")}}""", """{"action":"read_chapter","id":"c1"}""",
    )

    private fun call(name: String, action: String = "", refused: String = "", error: Boolean = false, notHere: Boolean = false) = RunRecord.Call(name, action, error = error, notHere = notHere, refused = refused)
    private val records = listOf(
        RunRecord("t", "a", 1, 1, started = 1_000, ended = 61_000, end = RunRecord.DONE, usage = Usage(100, 20, 300, 40, 0.5, 7), rounds = 9, cents = 12.5, firstChapterRound = 3, calls = listOf(
            call("reader_guide", "write_chapter"), call("mcp__neue__reader_guide", "write_chapter", LabBook.NUMBERS), call("reader_guide", "set_front", LabBook.CHECK, error = true), call("reader_guide", "replace_block", error = true), call("reader_guide", "outline"), call("calculate", "write_chapter", error = true, notHere = true), call("gone", notHere = true),
        )),
        RunRecord("t", "a", 1, 2), RunRecord("t", "b", 2, 3, end = "stopped"),
    )

    private fun exam(at: Long, control: Boolean, right: Int, of: Int, version: Int = 2) = ExamRun(at, "d1", playbook = 4, guide = 2, version = version, control = control, answers = List(of) { i -> ExamAnswer("a$i", i, 1, 2, listOf("Moth"), listOf("Moth"), first = i < right, recall = if (i < right) 1.0 else 0.25) })

    fun lanes(): List<ParityLane> {
        val c = ParityAiCourse.Cases()
        val books = listOf(whole, plain, none)
        for (b in books) for (d in listOf(main, null)) for (i in calls) for (partial in if ("write_chapter" in i) listOf(true, false) else listOf(false)) {
            if (d == null && ("%" !in i || b != whole)) continue
            c.ask("run", { put("book", b); put("deck", d?.let { strs(it) } ?: JsonNull); put("input", i); put("transcript", small.encodeToString(ListSerializer(ChatTurn.serializer()), transcript)); put("notes", strs(listOf("It wins 21 % (counted)."))); put("facts", strs(listOf("88.1 %"))); put("partial", partial) }, ParityJson.outcome {
                val o = LabBook.run(obj(i), read(b), ctx(d), transcript, listOf("It wins 21 % (counted)."), partial, listOf("88.1 %"))
                buildJsonObject { put("message", long(o.result.message)); put("ok", o.result.ok); put("book", held(GuideBook.write(o.result.book))); put("refused", opt(o.refused)); put("kept", o.keptSections); put("sent", o.sentSections) }
            })
        }
        c.ask("actions", {}, strs(LabBook.ACTIONS + LabBook.WRITES))
        val decks = listOf(deck, GuideMeasures.Deck(emptyList(), emptyList(), emptyList()), GuideMeasures.Deck(listOf("Moth", "moth", "Zed"), emptyList(), listOf("Lost Card")))
        fun of(d: GuideMeasures.Deck) = JsonArray(listOf(strs(d.main), strs(d.extra), strs(d.side)))
        val proofs = listOf(LabBook.Proofs(listOf("33.8 %", "2 in 100", "12 %"), listOf("0.4", "60")), LabBook.Proofs(emptyList(), emptyList()))
        val fields = listOf(listOf("herons", "Newts", " ", "Lanes"), emptyList())
        for (b in books + five + loose) for (d in decks + GuideMeasures.Deck(main + "Elk", emptyList(), emptyList())) for ((k, r) in records.withIndex()) for (p in proofs) for (f in fields) for (level in listOf("quick", "deep")) {
            if (k > 0 && (d != deck || f.isEmpty())) continue
            c.ask("measure", { put("book", b); put("deck", of(d)); put("field", strs(f)); put("record", small.encodeToString(RunRecord.serializer(), r)); put("sources", strs(p.sources)); put("calculated", strs(p.calculated)); put("intensity", level); put("texts", strs(texts.flatMap { listOf(it.key, it.value) })) },
                strs(small.encodeToString(GuideMeasures.serializer(), GuideMeasures.of(read(b), d, f, r, p, level) { texts[it.lowercase()] }).split(",\"")))
        }
        for (b in books + five + loose) for (d in decks) {
            c.ask("book", { put("book", b); put("deck", of(d)) }, buildJsonObject {
                val x = read(b)
                put("words", GuideMeasures.words(x)); put("prose", strs(GuideMeasures.prose(x))); put("played", strs(GuideMeasures.played(x)))
                GuideMeasures.textbook(x, d).let { t -> put("textbook", ParityAiCourse.ints(listOf(t.claims, t.claimsWhole, t.claimsEvidenced, t.choices, t.choicesReasoned, t.mainExplained, t.worked, t.terms, t.termsBeforeUse))) }
                val steps = x.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Line>().flatMap { it.line.steps }
                put("steps", JsonArray(steps.map { s -> strs(GuideMeasures.stepClaims(s, d) { texts[it.lowercase()] }.map { it.name }) }))
                put("text", strs(LabJudge.text(x).lines())); put("brief", held(LabJudge.brief(d, x, read(plain))))
            })
            for (f in fields) for (level in listOf("quick", "standard")) c.ask("lacks", { put("book", b); put("deck", of(d)); put("field", strs(f)); put("intensity", level) }, opt(LabVerify.checklist(read(b), d, f, level)))
        }
        for (d in decks) c.ask("shown", { put("deck", of(d)) }, strs(LabJudge.brief(d, read(plain), read(none)).lines()))
        // A book a run went on with: a chapter as it was, one changed, one renamed by its id, one found by its title, and new ones.
        val start = """{"title":"B","chapters":[{"id":"a","title":"As it was","sections":[{"title":"s"}]},{"id":"b","title":"Changed","sections":[{"title":"s"}]},{"id":"","title":"By title"},{"id":"d","title":"Planned"}]}"""
        val end = """{"title":"B2","chapters":[{"id":"a","title":"As it was","sections":[{"title":"s"}]},{"id":"b","title":"Changed","sections":[{"title":"t"}]},{"id":"z","title":"BY TITLE","sections":[{"title":"s"}]},{"id":"d","title":"Planned"},{"id":"","title":"New","sections":[{"title":"n"}]},{"id":"e","title":"Changed","sections":[{"title":"s"}]},{"id":"f","title":"Only planned"}]}"""
        for (s in listOf(null, none, start, end)) for (e in listOf(end, start, none)) c.ask("own", { put("start", opt(s)); put("end", e) }, buildJsonObject {
            val from = s?.let(::read); val to = read(e)
            put("own", GuideBook.write(LabStart.own(from, to))); put("added", strs(LabStart.added(from, to).map { it.title })); put("before", if (from == null) JsonNull else buildJsonArray { to.chapters.forEach { add(opt(LabStart.before(from, it)?.let { b -> "${b.id}|${b.title}" })) } })
        })
        for (t in listOf("null", "[1,\"a\",null,true,{\"b\":\"c\",\"d\":[\"e\"]}]", "\"x\"", "{}")) c.ask("texts", { put("json", t) }, strs(LabBook.textsOf(Json.parseToJsonElement(t))))

        val sat = listOf(emptyList(), listOf(exam(5, false, 6, 10)), listOf(exam(5, false, 6, 10), exam(6, true, 3, 10)), listOf(exam(5, true, 6, 10)), listOf(exam(5, false, 6, 10), exam(6, true, 3, 10, version = 1)), listOf(exam(9, false, 0, 0), exam(5, false, 6, 10), exam(7, false, 9, 10), exam(7, false, 1, 10), exam(1, true, 3, 10), exam(2, true, 8, 10), exam(8, true, 0, 0)))
        val report = SessionReport(deckId = "d1", deckName = "Lanterns", at = 5, mode = "tune", understanding = 61, playing = 50, mirror = 42)
        // Four against two: a chance of 0.6875, whose cut to thousandths no last digit turns, as it would three against one's 0.625.
        val series = listOf(null, BrainSeries.Reading(10, 3, 4, 2, 1, 0))
        for (x in sat) for (r in listOf(null, report)) for (s in series) c.ask("brain", { put("runs", small.encodeToString(ListSerializer(ExamRun.serializer()), x)); put("report", opt(r?.let { small.encodeToString(SessionReport.serializer(), it) })); put("series", s != null) }, strs(BrainMeasure.read(x, emptyList<Prediction>(), r, s).lines()))
        return listOf(ParityLane("lab-book", "com.kaiharimoto.mastertool.core.ai.lab.LabBook, LabVerify, LabStart, LabJudge, GuideMeasures; core.ai.brain.BrainMeasure", c.all))
    }
}

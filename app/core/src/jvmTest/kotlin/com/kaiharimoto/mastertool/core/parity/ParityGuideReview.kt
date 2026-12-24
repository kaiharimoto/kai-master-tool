package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReview
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewItem
import com.kaiharimoto.mastertool.core.ai.report.book.ReviewRecord
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.parity.ParityGuide.BLOCKS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.obj
import com.kaiharimoto.mastertool.core.parity.ParityGuide.one
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

/*
 * R6.2, `guide-review`: the person's marks and private decisions beside a guide (`guides/<deck>.notes.json`: every shape an
 * older build wrote, what would not read kept as it was), and the review those decisions are of (`GuideReview`, and the queue
 * `reader_guide` shows a writer). A decision's revision is the scan's own, so a case names only the passage it is on.
 */
internal object ParityGuideReview {
    fun lanes(): List<ParityLane> = listOf(review())

    private fun j(s: String): JsonElement = Json.parseToJsonElement(s)

    private val book = """{"title":"Made-up deck","chapters":[
        {"id":"c1","title":"Lessons","sections":[{"id":"s1","title":"First","blocks":[{"type":"text","id":"b1","text":"Open [[Alpha Wisp]] and wait for them to answer it before anything else at all, then go on and pass the turn."},{"type":"checklist","id":"b2","items":["Count","Pass","Look"]}]}]},
        {"id":"c2","title":"Hands","sections":[{"id":"s2","title":"Puzzles","blocks":[{"type":"hands","id":"b3","hands":[{"cards":["Alpha Wisp"],"verdict":"Keep"}]},{"type":"text","id":"b4","text":"Short."},{"type":"later","id":"b5","x":1}]}]}]}"""

    // ---- the notes -------------------------------------------------------------------------------------------------------

    private val files: List<Pair<String, String?>> = listOf(
        "nothing" to null, "empty" to "", "blank" to " \n", "words" to "not json", "a list" to """[{"block":"b1"}]""", "a number" to "5", "an empty object" to "{}", "cut short" to """{"marks":[{"block":"b1"""",
        "H.6" to """{"version":1,"marks":[{"block":"b1","highlight":true,"note":"The wisp goes here","at":5,"later":1},{"block":"b4","note":"Ask about it"}],"later":2}""",
        "1.1.87" to """{"marks":[{"block":"b3","ticks":[0,2],"got":[1],"missed":[0],"later":1},{"block":"b2","ticks":[1,0],"at":7}]}""",
        "a mark that does not read" to """{"version":1,"marks":[{"block":"b1","highlight":true,"note":"The wisp goes here","at":5},{"block":"b4","note":{"rich":"Ask about it"},"later":1}],"later":2}""",
        "marks of every wrong shape" to """{"marks":[null,5,"b1",[],{},{"block":null},{"block":7},{"block":"b1","highlight":"true"},{"block":"b1","highlight":1},{"block":"b2","at":"12"},{"block":"b2","at":1.5},{"block":"b3","ticks":["1",2]},{"block":"b3","ticks":[1.5]},{"block":"b1"}]}""",
        "marks not a list" to """{"marks":{"block":"b1","highlight":true}}""", "marks null" to """{"marks":null,"version":"3"}""", "marks a word" to """{"marks":"b1"}""",
        "a version not a number" to """{"version":"two","marks":[]}""", "a later version" to """{"version":9,"marks":[]}""", "a version too large" to """{"version":9000000000}""",
        "extra keys in an order" to """{"z":1.50,"marks":[{"z":[1,{"q":null}],"note":"n","block":"b1","a":1e2}],"a":{"b":"c"},"version":2}""",
        "two marks on a block" to """{"marks":[{"block":"b1","note":"one"},{"block":"b1","note":"two","highlight":true}]}""",
        "every review" to """{"marks":[],"reviewScope":"A region, a date","reviews":{"OPEN":{"revision":"r","status":"OPEN"},"AUTHOR":{"revision":"r","status":"AUTHOR","evidence":"e","reason":"w","reviewer":"p","independent":"q","counterexample":"x","at":37},"EXTERNAL":{"revision":"r","status":"EXTERNAL"},"VERIFIED":{"revision":"r","status":"VERIFIED"},"CORRECTED":{"revision":"r","status":"CORRECTED"},"TESTING":{"revision":"r","status":"TESTING"},"REMOVE":{"revision":"r","status":"REMOVE"}}}""",
        "reviews that do not read" to """{"future":42,"marks":[{"block":"b1","note":"kept","future":true}],"reviews":{"ok":{"revision":"a","status":"TESTING"},"future":{"revision":"b","status":"NEW"},"shape":{"status":"VERIFIED","revision":"c","unseen":1},"broken":null,"empty":{"status":"VERIFIED","revision":""},"blank":{"status":"VERIFIED","revision":" "},"missing":{"status":"VERIFIED"}," ":{"revision":"r","status":"OPEN"},"early":{"revision":"r","status":"OPEN","at":-1},"lower":{"revision":"r","status":"open"},"quoted":{"revision":"r","status":"OPEN","at":"5"},"number":{"revision":5,"status":"OPEN"}}}""",
        "reviews a list" to """{"marks":[],"reviews":[{"new":true}]}""", "reviews null" to """{"marks":[],"reviews":null}""",
        "a scope not text" to """{"marks":[],"reviewScope":42,"reviews":{"x":{"revision":"r","status":"VERIFIED"}}}""", "a scope null" to """{"reviewScope":null,"marks":[{"block":"b1","note":"n"}]}""",
        "a scope alone" to """{"reviewScope":" Here "}""", "gone parts" to """{"marks":[{"block":"x1","note":"Lost one"},{"block":"x2","highlight":true},{"block":"b1","note":"Here"}]}""", "a gone one with blank words" to """{"marks":[{"block":"x1","highlight":true,"note":"  "},{"block":"x2","note":"Kept"}]}""", "one gone" to """{"marks":[{"block":"x1","highlight":true}]}""",
        "blank words" to """{"marks":[{"block":"b1","note":" "},{"block":"b4","highlight":true,"note":"a\nb"},{"block":"b5","highlight":true},{"block":"b3","missed":[2,0]}]}""", "a number that is none" to """{"marks":[{"block":"b1","x":NaN}]}""",
    )

    private fun steps(vararg s: String): JsonArray = j("[" + s.joinToString(",") + "]") as JsonArray

    /** Each thing the person does to a file, one after another. */
    private val walks: List<Triple<String, String?, JsonArray>> = listOf(
        Triple("marks made", null, steps("""["highlight","b1",true,5]""", """["note","b1","  Ask.\n ",6]""", """["note","b2","n",7]""", """["highlight","b1",false,8]""", """["note","b1"," ",9]""", """["highlight","b4",false,10]""", """["remove","b2"]""", """["remove","b9"]""")),
        Triple("ticks", null, steps("""["tick","b2",2,true,1]""", """["tick","b2",0,true,2]""", """["tick","b2",2,true,3]""", """["tick","b2",2,false,4]""", """["tick","b2",7,false,5]""", """["tick","b2",0,false,6]""")),
        Triple("ticks twice over", """{"marks":[{"block":"b2","ticks":[3,1,1,3]}]}""", steps("""["tick","b2",1,false,1]""", """["tick","b2",5,false,2]""")),
        Triple("grades", null, steps("""["grade","b3",2,true,1]""", """["grade","b3",0,true,2]""", """["grade","b3",2,false,3]""", """["grade","b3",0,null,4]""", """["grade","b3",2,null,5]""")),
        Triple("grades twice over", """{"marks":[{"block":"b3","got":[1,1,0],"missed":[1]}]}""", steps("""["grade","b3",1,true,1]""", """["grade","b3",1,null,2]""")),
        Triple("extra keys kept", """{"later":{"a":1.50},"marks":[{"block":"b1","note":"n","later":[1]},{"block":"b4","note":5},{"block":"b2","highlight":true}]}""", steps("""["note","b1","m",3]""", """["highlight","b2",false,4]""", """["remove","b1"]""")),
        Triple("two marks on a block", """{"marks":[{"block":"b1","note":"one"},{"block":"b1","note":"two","highlight":true}]}""", steps("""["highlight","b1",true,1]""")),
        Triple("empty marks swept", """{"marks":[{"block":"b1"},{"block":"b4","note":"x"}]}""", steps("""["highlight","b4",true,1]""")),
        Triple("a decision beside marks", """{"reviews":{"future":{"revision":"b","status":"NEW"}},"marks":[]}""", steps("""["scope"," Here "]""", """["review","k",{"revision":"r","status":"OPEN"}]""", """["note","b1","n",1]""", """["review","future",{"revision":"r","status":"OPEN"}]""")),
        Triple("a decision on a file that does not hold them", """{"reviews":[1],"marks":[]}""", steps("""["note","b1","n",1]""", """["review","k",{"revision":"r","status":"OPEN"}]""")),
        Triple("a scope on a file that does not hold it", """{"reviewScope":7,"marks":[]}""", steps("""["scope",""]""", """["scope","x"]""")),
        Triple("a note on a file that did not read", "not json", steps("""["note","b1","n",1]""")),
    )

    private fun step(n: BookNotes, s: JsonArray): BookNotes {
        val block = s[1].jsonPrimitive.content
        fun at(i: Int) = s[i].jsonPrimitive
        return when (at(0).content) {
            "highlight" -> n.highlight(block, at(2).booleanOrNull!!, at(3).long)
            "note" -> n.note(block, at(2).content, at(3).long)
            "tick" -> n.tick(block, at(2).int, at(3).booleanOrNull!!, at(4).long)
            "grade" -> n.grade(block, at(2).int, at(3).booleanOrNull, at(4).long)
            "remove" -> n.remove(block)
            "scope" -> n.copy(reviewScope = block)
            else -> n.copy(reviews = n.reviews + (block to Json.decodeFromJsonElement(ReviewRecord.serializer(), s[2])))
        }
    }

    private fun held(n: BookNotes): JsonElement = buildJsonObject {
        val b = GuideBook.read(book)!!
        put("version", n.version); put("marks", strs(n.marks.map { it.block })); put("unread", n.unread.size); put("readable", n.reviewStorageReadable)
        put("reviews", strs(n.reviews.keys)); put("unreadReviews", strs(n.unreadReviews.keys)); put("scope", n.reviewScope)
        put("written", thrown { JsonPrimitive(BookNotes.write(n)) }); put("again", thrown { JsonPrimitive(BookNotes.read(BookNotes.write(n)) == n) })
        put("words", BookNotes.words(n, b)); put("chapter", BookNotes.words(n, b, "c2")); put("orphans", strs(n.orphans(b).map { it.block }))
        put("onExport", n.onExport(b)); put("onExportAsked", thrown { JsonPrimitive(BookNotes.write(n.forExport(true))) }); put("onExportUnasked", n.forExport(false) == BookNotes())
        put("graded", buildJsonArray { n.marks.forEach { m -> (0..2).forEach { h -> add(JsonPrimitive(m.graded(h))) } } })
    }

    private fun notes(cases: MutableList<ParityCase>) {
        for ((name, text) in files + ParityStir.documents("notes", files.mapNotNull { it.second }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) cases += ParityCase("notes: $name", buildJsonObject { put("op", "notes"); put("text", opt(text)); put("book", book) }, held(BookNotes.read(text)))
        // On a stepper's later frame, whose own id is no part's.
        for ((name, mark) in listOf("a frame" to """{"block":"b1/frame/2","note":"Here"}""", "a frame of a gone part" to """{"block":"x1/frame/2","note":"Here"}""")) {
            val text = """{"marks":[$mark]}"""
            cases += ParityCase("notes: $name", buildJsonObject { put("op", "notes"); put("text", text); put("book", book) }, held(BookNotes.read(text)))
        }
        for ((name, text, walk) in walks) cases += ParityCase("kept: $name", buildJsonObject { put("op", "steps"); put("text", opt(text)); put("steps", walk) }, buildJsonArray {
            var n = BookNotes.read(text)
            walk.forEach { s -> n = step(n, s as JsonArray); add(thrown { JsonPrimitive(BookNotes.write(n)) }) }
        })
        cases += ParityCase("a note at its longest", buildJsonObject { put("op", "steps"); put("text", JsonNull); put("steps", buildJsonArray { add(buildJsonArray { add(JsonPrimitive("note")); add(JsonPrimitive("b1")); add(JsonPrimitive("  " + "ab ".repeat(700))); add(JsonPrimitive(1)) }) }) },
            buildJsonArray { add(JsonPrimitive(BookNotes.write(BookNotes().note("b1", "  " + "ab ".repeat(700), 1)))) })
        val ids = listOf("d1", "", "../x y", "\u00e9 deck", "a/b")
        cases += ParityCase("where they are kept", buildJsonObject { put("op", "paths"); put("ids", strs(ids)) }, strs(ids.map { BookNotes.path(it) }))
    }

    // ---- the review ------------------------------------------------------------------------------------------------------

    /** What a scan is made against. */
    private class Against(val print: String? = null, val deck: Deck? = null, val teaching: String? = null) {
        fun json() = buildJsonObject {
            put("print", opt(print)); put("teaching", opt(teaching))
            put("deck", deck?.let { d -> buildJsonArray { listOf(d.main, d.extra, d.side).forEach { z -> add(buildJsonArray { z.forEach { add(JsonPrimitive(it.value)) } }) } } } ?: JsonNull)
        }

        fun scan(b: GuideBook, n: BookNotes) = GuideReview.scan(b, n, print ?: b.deckPrint, deck, teaching)
    }

    private val made = Deck(listOf(900000001, 900000001, 900000002).map(::CardId), listOf(CardId(900000101)), listOf(CardId(900000201)))
    private val legacy = com.kaiharimoto.mastertool.core.ai.evidence.Ledger.fingerprintV1(made)

    private val guide = """{"title":"Made-up deck","subtitle":"Someone, Top 8","bigIdea":"Always pass.","deckPrint":"print-1","notesHash":"notes-1","methodology":"How it was made.","writingStyle":"Plain.","updatedAt":5,
        "home":{"elements":"<p>One</p>"},"cardAliases":{"wisp":"Alpha Wisp","imp":"Charlie Imp"},"archetypes":{"Shade":"They hide.","Wisp":"They can't."},"roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3}]}],
        "chapters":[{"id":"front","title":"Lessons","part":"One","summary":"What decides games","deckPrint":"print-1","notesHash":"notes-1","sections":[{"id":"front/a","title":"First","blocks":[
          {"type":"text","id":"b1","text":"You open it 61.5 % of the time."},{"type":"text","id":"b2","text":"They can\u2019t activate it twice."},{"type":"text","id":"b3","text":"I usually side it."},{"type":"text","id":"b4","text":"It went 5 rounds and Top 8."},
          {"type":"text","id":"b5","text":"Plain words."},{"type":"callout","id":"b6","text":"Rarely right.","kind":"note"},{"type":"lesson","id":"b7","maxim":"Set and pass."},{"type":"text","id":"b8","text":"By the TCG FAQ it never does."}]}]},
         {"id":"aliases","title":"Lines","deckPrint":"print-2","sections":[{"id":"l/a","title":"S","blocks":[{"type":"later","id":"release:math","words":["one",{"id":"no","type":"no","deep":"two"},3,null]},{"type":"abstract","id":"b1","text":"What it holds."},{"type":"caption","id":"passage:b1","text":"","ref":"fig"},{"type":"divider"}]}]},
         {"id":"swarm-progress","title":"Swarm","sections":[{"id":"w","title":"W","blocks":[{"type":"text","id":"w1","text":"Kept home."}]}]},{"id":"planned","title":"Planned","summary":"Always later"}]}"""

    private fun row(i: ReviewItem): JsonElement = buildJsonArray {
        listOf(i.key, i.location, i.text, i.signals.joinToString("|"), i.status.name, i.revision, i.chapterId, i.sectionId, i.blocker, i.blockId).forEach { add(JsonPrimitive(it)) }
        listOf(i.stale, i.complete, i.needsSecond, i.release).forEach { add(JsonPrimitive(it)) }
    }

    /** [decisions] made on the passages a scan finds, each at the revision it has there unless it names its own. */
    private fun decided(b: GuideBook, scope: String, against: Against, decisions: JsonArray): BookNotes {
        val bare = BookNotes(reviewScope = scope)
        val rev = against.scan(b, bare).associate { it.key to it.revision }
        return bare.copy(reviews = decisions.associate { d ->
            val (key, record) = d as JsonArray
            val r = Json.decodeFromJsonElement(ReviewRecord.serializer(), record)
            key.jsonPrimitive.content to if (r.revision == "@") r.copy(revision = rev[key.jsonPrimitive.content].orEmpty()) else r
        })
    }

    private const val FULL = """"evidence":"doc 4","reason":"Counted","reviewer":"Reader A","independent":"Reader B","counterexample":"An empty hand","at":37"""

    private fun d(key: String, status: String, fields: String = FULL, revision: String = "@") = """["$key",{"revision":"$revision","status":"$status"${if (fields.isEmpty()) "" else ",$fields"}}]"""

    private val decisions: List<Pair<String, JsonArray>> = listOf(
        "none" to steps(),
        "every status" to steps(d("b1", "VERIFIED"), d("b2", "CORRECTED"), d("b3", "AUTHOR", ""), d("b4", "TESTING", ""), d("b5", "REMOVE", ""), d("b6", "OPEN", ""), d("b7", "EXTERNAL", ""), d("b8", "VERIFIED", FULL, "old"), d("gone", "VERIFIED"), d("release:rules", "VERIFIED"), d("release:scope", "VERIFIED"), d("passage:front", "VERIFIED"), d("passage:release:math", "VERIFIED")),
        "short of a decision" to steps(
            d("b1", "VERIFIED", FULL.replace("Reader A", " Pending ")), d("b2", "VERIFIED", FULL.replace("Counted", "-")), d("b4", "VERIFIED", FULL.replace("doc 4", "N/A")), d("b7", "VERIFIED", FULL.replace("Reader B", " reader a ")), d("b8", "VERIFIED", FULL.replace("An empty hand", "?")),
            d("b5", "VERIFIED", """"evidence":"e","reason":"r","reviewer":"p","at":37"""), d("b3", "VERIFIED", """"evidence":"e","reason":"r","reviewer":"p","at":0"""), d("b6", "VERIFIED", FULL.replace(":37", ":9000000000000000")), d("front", "VERIFIED", FULL.replace("Reader B", "todo")), d("methodology", "CORRECTED"), d("aliases", "CORRECTED"),
        ),
    )

    private fun triaged(b: GuideBook, input: String, original: String, items: List<ReviewItem>, notes: BookNotes): JsonElement = try {
        buildJsonObject { GuideReview.triage(input, original, items, notes, 41L).forEach { (k, r) -> put(k, Json.encodeToString(ReviewRecord.serializer(), r)) } }.also { check(b.chapters.isNotEmpty()) }
    } catch (e: SerializationException) {
        JsonPrimitive("not json")
    } catch (e: IllegalArgumentException) {
        buildJsonObject { put("refused", e.message) }
    } catch (e: IllegalStateException) {
        buildJsonObject { put("refused", e.message) }
    }

    private fun scans(cases: MutableList<ParityCase>) {
        val plain = """{"title":"T","chapters":[{"title":"A","sections":[{"title":"S","blocks":[{"type":"text","text":"Words"}]}]}]}"""
        val settings = listOf(
            Triple("as it stands", guide, Against()), Triple("a deck moved on", guide, Against("print-2")), Triple("a deck with its zones", guide, Against("print-1", made, "notes-1")), Triple("teaching moved on", guide, Against("print-1", null, "notes-2")), Triple("no teaching", guide, Against("print-1", null, " ")),
            Triple("the empty notes", guide, Against("print-1", null, com.kaiharimoto.mastertool.core.ai.report.ReaderGuide.hashOf(""))), Triple("no deck", guide, Against("")), Triple("an older print", guide.replace("print-1", legacy), Against("print-9", made)), Triple("nearly nothing", plain, Against()),
            Triple("every block", one(BLOCKS), Against("p")), Triple("no chapters", """{"title":""}""", Against("p")),
        )
        for ((name, text, against) in settings) {
            val b = GuideBook.read(text)!!
            for ((which, made) in if (name == "as it stands" || name == "a deck moved on" || name == "a deck with its zones") decisions else decisions.take(1)) for (scope in if (which == "none") listOf("", " A region ") else listOf("A region")) {
                cases += ParityCase("review: $name, $which${if (scope.isEmpty()) ", no scope" else ""}", buildJsonObject {
                    put("op", "scan"); put("book", text); put("scope", scope); put("against", against.json()); put("decisions", made)
                }, buildJsonObject {
                    val n = decided(b, scope, against, made)
                    val items = against.scan(b, n)
                    put("items", buildJsonArray { items.forEach { add(row(it)) } })
                    put("problems", buildJsonArray { items.forEach { i -> n.reviews[i.key]?.let { add(opt(GuideReview.problem(i, it))) } } })
                    put("csv", GuideReview.csv(items, n))
                })
            }
        }
        val b = GuideBook.read(guide)!!
        val sha = com.kaiharimoto.mastertool.core.sync.Sha256.hex(guide)
        fun found(notes: String) = """{"book_sha256":"@sha","notes":$notes}"""
        val inputs = listOf(
            "", "not json", "[]", "{}", """{"book_sha256":"x","notes":{"b1":["A","B"]}}""", """{"book_sha256":null}""", """{"book_sha256":"@sha"}""", """{"book_sha256":"@sha","notes":[]}""", found("{}"), found("""{"nobody":["A","B"]}"""), found("""{"release:math":["A","B"]}"""),
            found("""{"b1":["A","B"],"b3":["A","B"],"b5":["","x"]}"""), found("""{"b1":"A"}"""), found("""{"b1":["A"]}"""), found("""{"b1":["A","B","C"]}"""), found("""{"b1":["A",5]}"""), found("""{"b1":["A",null]}"""), found("""{"b1":["",""]}"""), found("""{"b1":["","${"x".repeat(5999)}"]}"""), found("""{"b1":["","${"x".repeat(6000)}"]}"""),
            found("""{"b2":["A","B"]}"""), found("""{"b4":["A","B"]}"""), found("""{"b2":["A","B"],"b7":["A","B"]}"""), " \uFEFF" + found("""{"b1":["A","B"]}""") + "\n",
        )
        val held = """{"reviews":{"b2":{"revision":"r","status":"OPEN"},"b4":{"revision":"r","status":"NEW"}}}"""
        cases += ParityCase("findings brought in", buildJsonObject { put("op", "triage"); put("book", guide); put("notes", held); put("inputs", strs(inputs)) }, buildJsonArray {
            val n = BookNotes.read(held)
            val items = Against().scan(b, n)
            inputs.forEach { add(triaged(b, it.replace("@sha", sha), guide, items, n)) }
            add(triaged(b, " ".repeat(500_001), guide, items, n))
        })
        val odd = """{"title":"=T","subtitle":" +1","methodology":"\"q\"","cardAliases":{"a":"-b"},"chapters":[{"id":"@c","title":"'t"},{"id":"=1","title":"a\nb"}]}"""
        cases += ParityCase("a handoff's cells", buildJsonObject { put("op", "scan"); put("book", odd); put("scope", "=S"); put("against", Against().json()); put("decisions", steps(d("@c", "OPEN", """"reviewer":"\t=x","evidence":" -1","reason":"a \"b\"","at":5"""))) }, buildJsonObject {
            val o = GuideBook.read(odd)!!
            val n = decided(o, "=S", Against(), steps(d("@c", "OPEN", """"reviewer":"\t=x","evidence":" -1","reason":"a \"b\"","at":5""")))
            val items = Against().scan(o, n)
            put("items", buildJsonArray { items.forEach { add(row(it)) } })
            put("problems", buildJsonArray { items.forEach { i -> n.reviews[i.key]?.let { add(opt(GuideReview.problem(i, it))) } } })
            put("csv", GuideReview.csv(items, n))
        })
    }

    private fun queue(cases: MutableList<ParityCase>) {
        fun q(fields: String = "") = """{"action":"review_queue"${if (fields.isEmpty()) "" else ",$fields"}}"""
        val asked = listOf(q(), q("\"id\":\"front\""), q("\"id\":\"LINES\""), q("\"id\":\"nobody\""), q("\"id\":5"), q("\"id\":null"), q("\"from\":3"), q("\"from\":\"4\""), q("\"from\":-1"), q("\"from\":null"), q("\"from\":1.5"), q("\"from\":18"), q("\"from\":19"), q("\"from\":20"), q("\"from\":99"), q("\"status\":\"OPEN\""), q("\"reviews\":{}"), q("\"review_scope\":\"x\""), """{"action":"facts","reviewScope":"x"}""")
        val many = """{"title":"T","deckPrint":"p","chapters":[{"id":"c","title":"C","sections":[{"id":"s","title":"${"S".repeat(170)}","blocks":[${(1..60).joinToString(",") { """{"type":"text","id":"m$it","text":"$it ${"always ".repeat(20 + it)}"}""" }}]}]}]}"""
        val split = """{"title":"T","chapters":[{"id":"c","title":"C","sections":[{"id":"s","title":"S","blocks":[{"type":"text","id":"a","text":"${"x".repeat(348)}\ud83d\ude00y"},{"type":"text","id":"b","text":"${"x".repeat(350)}"},{"type":"text","id":"c1","text":"${"x".repeat(351)}"}]}]}]}"""
        val wide = """{"title":"T","chapters":[{"id":"${"w".repeat(13000)}","title":"C"}]}"""
        for ((name, text, against) in listOf(Triple("a guide", guide, Against("print-1", made, "notes-1")), Triple("a guide with no print of its own", guide, Against("", null, "")), Triple("a long guide", many, Against("p")), Triple("words cut in a pair", split, Against("p")), Triple("an id too long", wide, Against("p")))) {
            val b = GuideBook.read(text)!!
            val inputs = if (text === guide) asked else (listOf(q()) + (1..5).map { q("\"from\":${it * 13}") })
            val chosen = if (text === guide) decisions[1].second else steps()
            cases += ParityCase("the queue of $name", buildJsonObject {
                put("op", "queue"); put("book", text); put("scope", "A region"); put("against", against.json()); put("decisions", chosen); put("inputs", strs(inputs))
            }, buildJsonArray {
                // As the tool scans: a blank print is the book's own.
                val n = decided(b, "A region", Against(against.print!!.ifBlank { b.deckPrint }, against.deck, against.teaching), chosen)
                val ctx = BookWriter.Context({ null }, null, 1L, deckPrint = against.print, notesHash = against.teaching.orEmpty(), reviewDeck = against.deck)
                inputs.forEach { i -> val r = ReaderGuideTool.run(b, obj(i), ctx, n); check(r.book == b); add(buildJsonArray { add(JsonPrimitive(r.message)); add(JsonPrimitive(r.ok)) }) }
                val unheld = ReaderGuideTool.run(b, obj(q()), ctx, null as BookNotes?)
                add(buildJsonArray { add(JsonPrimitive(unheld.message)); add(JsonPrimitive(unheld.ok)) })
                val broken = ReaderGuideTool.run(b, obj(q()), ctx, BookNotes.read("""{"reviews":[]}"""))
                add(buildJsonArray { add(JsonPrimitive(broken.message)); add(JsonPrimitive(broken.ok)) })
            })
        }
    }

    private fun review(): ParityLane {
        val cases = ArrayList<ParityCase>()
        notes(cases)
        scans(cases)
        queue(cases)
        return ParityLane("guide-review", "com.kaiharimoto.mastertool.core.ai.report.book.BookNotes, ReviewRecord, GuideReview, ReaderGuideTool's review_queue", cases)
    }
}

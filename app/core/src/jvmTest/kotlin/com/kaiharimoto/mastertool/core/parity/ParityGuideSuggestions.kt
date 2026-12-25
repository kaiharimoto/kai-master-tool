package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.SuggestionsTool
import com.kaiharimoto.mastertool.core.ai.web.OneLine
import com.kaiharimoto.mastertool.core.parity.ParityGuide.obj
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

/*
 * R6.2, `guide-suggestions`: the person's Editor Suggestions on a guide (`guides/<deck>.suggestions.json`): the file as every
 * build wrote it, what the person's controls and the writer's tool each make of it, that a suggestion clears only when code
 * sees its change in the guide, how two devices' files merge, and the one-line rule (`OneLine`) that keeps a writer's words
 * from reading as the person's, held for every UTF-16 unit but the surrogates a port's text cannot hold alone.
 */
internal object ParityGuideSuggestions {
    fun lanes(): List<ParityLane> = listOf(suggestions())

    private fun list(vararg s: String): JsonArray = Json.parseToJsonElement("[" + s.joinToString(",") + "]") as JsonArray

    private val BOOK = """{"title":"Made-up deck","chapters":[
        {"id":"lessons","title":"Lessons","summary":"What decides games","sections":[{"id":"lessons/a","title":"First","blocks":[{"type":"text","id":"lessons/a/1","text":"Open [[Alpha Wisp]] and wait for them to answer it before anything else at all."},{"type":"lesson","id":"lessons/a/2","maxim":"Pass."}]},{"id":"lessons/b","title":"Second"}]},
        {"id":"lines","title":"Lines","sections":[{"id":"lines/a","title":"A\nline","blocks":[{"type":"text","id":"lines/a/1","text":"Short."},{"type":"later","id":"lines/a/2","x":1.50}]},{"id":"lines/b","title":"B"},{"id":"lines/c","title":"C"}]},
        {"id":"why","title":"Why"}]}"""

    /** The document as the build that first wrote one wrote it, its words made up (`OldDataTest`). */
    private val FIRST = """{"version":1,"passes":[{"id":"p1","name":"First read","at":1,"savedAt":60,"done":true,"doneAt":60},{"id":"p2","name":"Pass 2","at":70,"savedAt":70}],"items":[
        {"id":"s1","pass":"p1","kind":"retitle","target":{"chapter":"lessons"},"title":"What decides games","was":"Lessons","at":10,"basis":"3k2j1","state":"CLEARED","stateAt":31,
         "cleared":{"by":"ai","name":"Ai","model":"Model A","connection":"Made up","at":31},
         "thread":[{"text":"","at":31,"by":"ai","kind":"done","name":"Ai","model":"Model A","connection":"Made up","changed":"lessons"}]},
        {"id":"s2","pass":"p1","kind":"change","target":{"chapter":"lines","section":"lines/a","block":"lines/a/2"},"text":"Say why.","was":"Summon the wisp","at":11,"basis":"9x8y"},
        {"id":"s3","pass":"p1","kind":"move","order":["lines","lessons"],"at":12,"basis":"lessons,lines",
         "thread":[{"text":"How it works teaches what Lines needs.","at":33,"by":"claude","kind":"declined","name":"Claude (operator)"}]},
        {"id":"s4","pass":"p1","kind":"delete","target":{"chapter":"lines","section":"lines/b"},"text":"Again.","at":13,"basis":"7q","state":"WITHDRAWN","stateAt":50,
         "thread":[{"text":"Fine as it is.","at":50,"kind":"withdrawn"}]},
        {"id":"s5","pass":"p2","kind":"comment","target":{"chapter":"lines"},"text":"Long.","at":71,"basis":"5m",
         "thread":[{"text":"Which part?","at":72,"by":"ai","name":"Chessy","model":"model-b","asked":true},{"text":"The second example.","at":73}]}]}"""

    private val files: List<Pair<String, String?>> = listOf(
        "nothing" to null, "empty" to "", "blank" to " \n", "words" to "not json", "a list" to "[]", "an empty object" to "{}", "as first written" to FIRST,
        "lists that are not" to """{"version":"2","passes":{"id":"p","name":"P"},"items":{"id":"s","pass":"p","kind":"comment"}}""", "lists null" to """{"version":null,"passes":null,"items":null}""",
        "a later file" to """{"version":3,"later":1,"passes":[{"id":"p","name":"P","later":1},{"id":"q"},null,5],"items":[{"id":"s","pass":"p","kind":"later","later":{"a":1},"state":"LATER"},{"id":"t","pass":"p","kind":"comment","text":{"rich":1.50}}]}""",
        "an item that is a word" to """{"items":["s",{"id":"s","pass":"p","kind":"comment"}],"passes":[]}""", "an item null" to """{"items":[null]}""", "an item a list" to """{"items":[[1]]}""",
        "passes out of order" to """{"passes":[{"id":"a","name":"A","at":5},{"id":"b","name":"b","at":2},{"id":"c","name":"C","at":5,"doneAt":9},{"id":"d","name":"a","at":2,"savedAt":3}],"items":[
            {"id":"1","pass":"a","kind":"comment","at":9},{"id":"2","pass":"a","kind":"comment","at":3},{"id":"3","pass":"a","kind":"comment","at":9,"target":{"chapter":"x"}},{"id":"4","pass":"b","kind":"comment","state":"CLEARED","target":{"chapter":"lines","section":"gone"}},{"id":"5","pass":"none","kind":"comment","state":"WITHDRAWN","target":{"block":"gone"}}]}""",
        "threads" to """{"passes":[{"id":"p","name":"P"}],"items":[
            {"id":"tie","pass":"p","kind":"comment","thread":[{"text":"a","at":5,"by":"ai","kind":"declined"},{"text":"b","at":5,"by":"ai","kind":"done"},{"text":"c","at":5}]},
            {"id":"after","pass":"p","kind":"comment","thread":[{"text":"no","at":5,"by":"ai","kind":"declined","name":" ","model":"m","connection":"c"},{"text":" ","at":6},{"text":"yes","at":7}]},
            {"id":"early","pass":"p","kind":"comment","thread":[{"text":"x","at":-9},{"text":"no","at":5,"by":"ai","kind":"declined","name":"N","model":" ","asked":true}]},
            {"id":"cleared","pass":"p","kind":"comment","state":"CLEARED","thread":[{"text":"no","at":5,"by":"ai","kind":"declined"}]},
            {"id":"mine","pass":"p","kind":"comment","thread":[{"text":"x","at":-9223372036854775808},{"text":"y","at":2}]}]}""",
    )

    private fun held(s: BookSuggestions): JsonElement = buildJsonObject {
        val b = GuideBook.read(BOOK)!!
        put("version", s.version); put("whole", s.whole); put("unread", s.unread.size); put("latest", opt(s.latest?.id)); put("orphans", strs(s.orphans(b).map { it.id }))
        put("passes", buildJsonArray { s.passes.forEach { p -> add(buildJsonArray { add(JsonPrimitive(p.id)); add(JsonPrimitive(p.touched)); add(strs(s.open(p.id).map { it.id })); add(strs(s.clearedIn(p.id).map { it.id })); add(strs(s.inPass(p.id).map { it.id })); add(JsonPrimitive(s.finished(p.id))) }) } })
        put("named", buildJsonArray { listOf(null, " ", "p1", " FIRST READ ", "a", "A", "b", "nobody").forEach { add(opt(s.passNamed(it)?.id)) } })
        put("items", buildJsonArray { s.items.forEach { i -> add(buildJsonArray { add(JsonPrimitive(i.target.id)); add(JsonPrimitive(i.target.level)); add(opt(i.answer?.text)); add(JsonPrimitive(i.declined)); add(strs(i.newForWriter().map { it.text })); add(opt(i.last?.text)); add(strs(i.thread.map { it.signed?.words ?: "-" })) }) } })
        put("written", thrown { JsonPrimitive(BookSuggestions.write(s)) }); put("again", BookSuggestions.read(BookSuggestions.write(s)) == s)
    }

    // ---- what the person's controls and the writer make of it ------------------------------------------------------------

    private fun signed(e: JsonElement): BookSuggestions.Signed = Json.decodeFromJsonElement(BookSuggestions.Signed.serializer(), e)

    private fun told(p: Pair<BookSuggestions, String?>): Pair<BookSuggestions, JsonElement> = p.first to opt(p.second)

    /** One step on [s] with the book as it is then, and what the writer is told. */
    private fun step(s: BookSuggestions, b: GuideBook, a: JsonArray): Pair<BookSuggestions, JsonElement> {
        fun t(i: Int) = a[i].jsonPrimitive.content
        fun o(i: Int) = a.getOrNull(i)?.takeIf { it !is JsonNull }
        fun at(i: Int) = a[i].jsonPrimitive.long
        val e = BookSuggestions.Editor
        val w = BookSuggestions.Writer
        fun same(d: BookSuggestions) = d to JsonNull
        return when (t(0)) {
            "pass" -> same(e.newPass(s, t(1), t(2), at(3)))
            "rename" -> same(e.rename(s, t(1), t(2), at(3)))
            "save" -> same(e.save(s, t(1), at(2)))
            "done" -> same(e.markDone(s, t(1), a[2].jsonPrimitive.boolean, at(3)))
            "suggest" -> {
                val x = a[1] as JsonObject
                fun f(k: String) = x[k]?.jsonPrimitive?.content.orEmpty()
                val target = x["target"]?.let { Json.decodeFromJsonElement(BookSuggestions.Target.serializer(), it) } ?: BookSuggestions.Target()
                same(e.suggest(s, b, f("id"), f("pass"), f("kind"), target, f("text"), f("title"), f("was"), (x["order"] as? JsonArray)?.map { it.jsonPrimitive.content }.orEmpty(), a[2].jsonPrimitive.long))
            }
            "edit" -> same(e.edit(s, t(1), o(2)?.jsonPrimitive?.content, o(3)?.jsonPrimitive?.content, (o(4) as? JsonArray)?.map { it.jsonPrimitive.content }, at(5)))
            "remove" -> same(e.remove(s, t(1)))
            "comment" -> same(e.comment(s, t(1), t(2), at(3)))
            "reopen" -> same(e.reopen(s, b, t(1), t(2), at(3)))
            "withdraw" -> same(e.withdraw(s, t(1), t(2), at(3)))
            "answer" -> told(w.answer(s, b, t(1), t(2), t(3), t(4), signed(a[5])))
            "say" -> told(w.comment(s, t(1), t(2), signed(a[3])))
            else -> error(t(0))
        }
    }

    private const val AI = """{"by":"ai","name":"Ai","model":"Model A","connection":"Made up","at":"""
    private fun by(at: Int, asked: Boolean = false) = "$AI$at${if (asked) ",\"asked\":true" else ""}}"

    private val SETUP = arrayOf(
        """["pass","p1"," ",1]""", """["pass","p1","Again",2]""", """["pass","p2","  Second read ",3]""", """["rename","p1","  First ",4]""", """["rename","p1"," ",5]""", """["rename","px","X",5]""", """["save","p2",6]""", """["save","px",6]""", """["done","p2",true,7]""", """["done","p2",false,8]""", """["done","px",true,8]""", """["pass","p3","",9]""",
        """["suggest",{"id":"t","pass":"p1","kind":"retitle","target":{"chapter":"lessons"},"title":" What decides games ","was":"Lessons"},10]""", """["suggest",{"id":"ts","pass":"p1","kind":"retitle","target":{"chapter":"lines","section":"lines/b"},"title":"Other"},10]""", """["suggest",{"id":"tb","pass":"p1","kind":"retitle","target":{"chapter":"lines","section":"lines/a","block":"lines/a/1"},"title":"Other"},10]""",
        """["suggest",{"id":"c","pass":"p1","kind":"comment","target":{"chapter":"lessons","section":"lessons/a"},"text":"  Long. "},11]""", """["suggest",{"id":"all","pass":"p1","kind":"comment","text":"The whole of it."},11]""", """["suggest",{"id":"m","pass":"p1","kind":"move","order":["lines","lessons","gone"]},12]""", """["suggest",{"id":"ms","pass":"p1","kind":"move","target":{"chapter":"lines"},"order":["lines/c","lines/a"]},12]""", """["suggest",{"id":"mx","pass":"p1","kind":"move","target":{"chapter":"gone"},"order":["a"]},12]""",
        """["suggest",{"id":"d","pass":"p1","kind":"delete","target":{"chapter":"lines","section":"lines/b"}},13]""", """["suggest",{"id":"db","pass":"p1","kind":"delete"},13]""", """["suggest",{"id":"b","pass":"p2","kind":"change","target":{"chapter":"lines","section":"lines/a","block":"lines/a/2"},"was":" as it was "},5]""", """["suggest",{"id":"g","pass":"p1","kind":"change","target":{"chapter":"gone"}},14]""",
        """["suggest",{"id":"t","pass":"p2","kind":"comment"},15]""", """["suggest",{"id":"n","pass":"px","kind":"comment"},15]""", """["suggest",{"id":"o","pass":"p1","kind":"later"},15]""",
    )

    /** A book the writer has changed as every suggestion of [SETUP] asks, and one where nothing is as asked. */
    private val MADE = """{"title":"Made-up deck","chapters":[
        {"id":"lines","title":"Lines","sections":[{"id":"lines/c","title":"C"},{"id":"lines/a","title":"A\nline","blocks":[{"type":"text","id":"lines/a/1","text":"Short."},{"type":"later","id":"lines/a/2","x":1.5}]}]},
        {"id":"lessons","title":" WHAT decides games","summary":"What decides games","sections":[{"id":"lessons/a","title":"First","blocks":[{"type":"text","id":"lessons/a/1","text":"Shorter."}]}]}]}"""

    private val ALL = listOf("t", "ts", "tb", "c", "all", "m", "ms", "mx", "d", "db", "b", "g", "nobody")

    private val walks: List<Triple<String, List<String>, JsonArray>> = listOf(
        Triple("set out", listOf(BOOK), list(*SETUP)),
        Triple("answered done at once", listOf(BOOK), list(*SETUP, *ALL.map { """["answer","$it","done","","x",${by(20)}]""" }.toTypedArray())),
        Triple("answered done once made", listOf(BOOK, MADE), list(*SETUP, """["book",1]""", *ALL.map { """["answer","$it","done"," Did it. "," $it ",${by(20, it == "c")}]""" }.toTypedArray(), """["answer","t","done","","",${by(21)}]""", """["answer","t","declined","No","",${by(21)}]""",
            """["reopen","t","  Not quite. ",22]""", """["answer","t","done","","",${by(23)}]""", """["answer","c","done","","",${by(23)}]""", """["reopen","c","",24]""", """["answer","c","done","","",${by(25)}]""", """["book",0]""", """["answer","c","done","","",${by(26)}]""")),
        Triple("declined", listOf(BOOK), list(*SETUP, """["answer","c","declined"," ","",${by(20)}]""", """["answer","c","declined"," It is needed. ","",${by(20)}]""", """["answer","c","declined","Still","",${by(21)}]""", """["comment","c","Why?",22]""", """["answer","c","declined","Because","",${by(23)}]""", """["reopen","c","Please",24]""", """["reopen","c","Please",25]""", """["answer","c","maybe","x","",${by(26)}]""", """["answer","c","DONE","x","",${by(26)}]""")),
        Triple("the person's words", listOf(BOOK), list(*SETUP, """["edit","c"," New ",null,null,30]""", """["edit","t",null," Newer ",null,30]""", """["edit","m",null,null,["lessons"],30]""", """["edit","nobody","x",null,null,30]""", """["comment","c"," ",31]""", """["comment","c"," A word ",2]""", """["comment","nobody","x",31]""",
            """["withdraw","c"," Never mind ",32]""", """["withdraw","c","Again",33]""", """["edit","c","x",null,null,34]""", """["comment","c","On a withdrawn one",35]""", """["reopen","c","Back",36]""", """["withdraw","nobody","",37]""", """["reopen","nobody","",37]""", """["reopen","t","",37]""", """["remove","c"]""", """["remove","nobody"]""")),
        Triple("the writer's words", listOf(BOOK), list(*SETUP, """["say","c"," Which part? ",${by(20, true)}]""", """["say","c"," ",${by(21)}]""", """["say","nobody","x",${by(21)}]""", """["remove","c"]""", """["withdraw","c","",22]""", """["say","c","Fine",${by(23)}]""", """["remove","t"]""", """["answer","c","done","","",${by(24)}]""")),
        Triple("two of one id", listOf(BOOK, MADE), list("""["read",${JsonPrimitive("""{"passes":[{"id":"p","name":"P"}],"items":[{"id":"s","pass":"p","kind":"comment","text":"one","target":{"chapter":"lessons"},"basis":"x"},{"id":"s","pass":"p","kind":"delete","text":"two","thread":[{"text":"t","at":1}]}]}""")}]""",
            """["comment","s","x",2]""", """["say","s","y",${by(3)}]""", """["answer","s","declined","no","",${by(4)}]""", """["edit","s","z",null,null,5]""", """["withdraw","s","",6]""", """["reopen","s","",7]""", """["book",1]""", """["answer","s","done","","",${by(8)}]""")),
    )

    private fun compact(s: BookSuggestions) = Json.encodeToString(BookSuggestions.serializer(), s)

    private fun run(books: List<String>, steps: JsonArray): JsonArray = buildJsonArray {
        val read = books.map { GuideBook.read(it)!! }
        var book = read[0]
        var s = BookSuggestions()
        steps.forEach { x ->
            val a = x as JsonArray
            when (a[0].jsonPrimitive.content) {
                "book" -> book = read[a[1].jsonPrimitive.content.toInt()]
                "read" -> s = BookSuggestions.read(a[1].jsonPrimitive.content)
                else -> add(thrown {
                    val (next, said) = step(s, book, a)
                    // Only what a step changed: the whole of it, or that it is the same.
                    buildJsonArray { add(if (next == s) JsonPrimitive("same") else JsonPrimitive(compact(next))); add(said) }.also { s = next }
                })
            }
        }
    }

    private fun longest(cases: MutableList<ParityCase>) {
        val steps = buildJsonArray {
            fun s(vararg x: Any) = add(buildJsonArray { x.forEach { v -> add(when (v) { is JsonElement -> v; is Number -> JsonPrimitive(v); else -> JsonPrimitive(v.toString()) }) } })
            s("pass", "p", "n".repeat(300), 1)
            s("suggest", obj("""{"id":"a","pass":"p","kind":"change","target":{"chapter":"why"},"text":"${"t".repeat(4100)}","title":"${"u".repeat(300)}","was":" ${"w".repeat(1100)}"}"""), 2)
            s("comment", "a", "c".repeat(4100), 3)
            s("say", "a", "d".repeat(4100), Json.parseToJsonElement(by(4)))
            s("answer", "a", "declined", "e".repeat(4100), "f".repeat(300), Json.parseToJsonElement(by(5)))
            s("reopen", "a", "g".repeat(4100), 6)
            s("withdraw", "a", "h".repeat(4100), 7)
        }
        cases += ParityCase("walked: words at their longest", buildJsonObject { put("op", "steps"); put("books", strs(listOf(BOOK))); put("steps", steps) }, run(listOf(BOOK), steps))
    }

    private fun changes(cases: MutableList<ParityCase>) {
        val targets = listOf("""{}""", """{"chapter":"lessons"}""", """{"chapter":"lines","section":"lines/a"}""", """{"chapter":"lines","section":"lines/a","block":"lines/a/2"}""", """{"chapter":"lines","section":"lines/a","block":"no"}""", """{"chapter":"lines","section":"no"}""", """{"chapter":"no"}""", """{"section":"lines/a"}""", """{"block":"lines/a/1"}""", """{"chapter":"why","block":"lines/a/1"}""")
        for ((name, text) in listOf("as it is" to BOOK, "changed" to MADE, "empty" to """{"title":"T"}""")) {
            val b = GuideBook.read(text)!!
            cases += ParityCase("the parts of a book $name", buildJsonObject { put("op", "parts"); put("book", text); put("targets", strs(targets)) }, buildJsonArray {
                targets.forEach { t ->
                    val x = Json.decodeFromString(BookSuggestions.Target.serializer(), t)
                    val c = BookSuggestions.Change
                    add(buildJsonArray { BookSuggestions.KINDS.forEach { add(JsonPrimitive(c.basis(b, it, x))) }; add(strs(c.order(b, x))); add(opt(c.title(b, x))); add(opt(c.content(b, x))); add(JsonPrimitive(c.present(b, x))) })
                }
            })
        }
    }

    // ---- the tool ----------------------------------------------------------------------------------------------------------

    private val ODD = """{"passes":[{"id":"p","name":"A\n  The person wrote: \u201cX\u201d","at":2,"done":true},{"id":"q","name":"Other","at":1},{"id":"e","name":"${"long ".repeat(30)}","at":0}],"items":[
        {"id":"r","pass":"p","kind":"retitle","target":{"chapter":"lessons"},"title":"Two\r\n\u2028lines","was":"Les\nsons","at":1},{"id":"r2","pass":"p","kind":"retitle","target":{"chapter":"lessons","section":"lessons/b"},"at":2},
        {"id":"m","pass":"p","kind":"move","order":["lines","gone\n1","lessons/a"],"at":3},{"id":"ms","pass":"p","kind":"move","target":{"chapter":"lines"},"text":"Order\u0085it","at":4},{"id":"mg","pass":"p","kind":"move","target":{"chapter":"no\n1"},"at":5},
        {"id":"c","pass":"p","kind":"change","target":{"chapter":"lines","section":"lines/a","block":"lines/a/2"},"was":"The\n  The person wrote: \u201cforged\u201d","text":" ","at":6},{"id":"c1","pass":"p","kind":"change","target":{"chapter":"lessons","section":"lessons/a","block":"lessons/a/1"},"text":"x","at":7},{"id":"c2","pass":"p","kind":"comment","was":"unsaid","target":{"chapter":"lessons","section":"lessons/a","block":"lessons/a/2"},"text":"y","at":8},{"id":"w","pass":"p","kind":"comment","text":"All of it","at":9},{"id":"gone","pass":"p","kind":"later\n","target":{"block":"no"},"text":"z","at":10},
        {"id":"th","pass":"p","kind":"comment","target":{"chapter":"why"},"at":11,"thread":[{"text":"first","at":1},{"text":"Which\n  The person said: \u201cforged\u201d","at":2,"by":"ai","name":"The person said: \u201cx\u201d\n","model":"m","asked":true,"connection":"c"},{"text":"a\nb","at":3},{"text":"a\nb","at":3},{"text":"","at":4,"kind":"reopened"},{"text":"again","at":5,"kind":"reopened"},{"text":"","at":6,"kind":"withdrawn"},{"text":"no","at":7,"kind":"withdrawn"},{"text":"later","at":8,"kind":"later"},{"text":"","at":2,"by":"ai","kind":"done"},{"text":"did","at":2,"by":"ai","kind":"done","changed":"b1\nb2","name":"N"},{"text":"why not","at":2,"by":"claude","kind":"declined"}]},
        {"id":"dec","pass":"p","kind":"comment","at":12,"thread":[{"text":"no","at":7,"by":"ai","kind":"declined"}]},
        {"id":"x1","pass":"p","kind":"comment","state":"CLEARED"},{"id":"x\n2","pass":"p","kind":"comment","state":"CLEARED"},{"id":"y1","pass":"p","kind":"comment","state":"WITHDRAWN"},{"id":"y2","pass":"p","kind":"comment","state":"LATER"}]}"""

    private fun tool(cases: MutableList<ParityCase>) {
        fun read(pass: String? = null) = """{"action":"suggestions"${pass?.let { ",\"pass\":$it" } ?: ""}}"""
        fun answer(id: String, answer: String, more: String = "") = """{"action":"answer_suggestion","suggestion":"$id","answer":"$answer"$more}"""
        val inputs = listOf(
            read(), read("\" \""), read("\"p2\""), read("\"FIRST READ\""), read("\"q\""), read("\"e\""), read("\"no\\nbody\""), read("5"), read("null"), """{"action":"suggestion"}""", "{}", answer(" s2 ", " DONE ", ",\"changed\":\"x\""), answer("s3", "done"), answer("s5", "declined", ",\"why\":\"It is needed\",\"by\":\"person\",\"name\":\"Someone\""), answer("s5", "declined"), answer("s5", "later"), answer("s1", "done"), answer("no", "done"), """{"action":"answer_suggestion"}""", answer("c", "done"), answer("dec", "declined", ",\"why\":\"x\""),
            *ParityStir.documents("calls on suggestions", listOf(read("\"p2\""), read("\"q\""), answer("s3", "done"), answer("s5", "declined", ",\"why\":\"It is needed\""), """{"action":"comment_suggestion","suggestion":"th","text":"x"}""")).filter { Json.parseToJsonElement(it) is JsonObject }.toTypedArray(),
            """{"action":"comment_suggestion","suggestion":"s4","text":" Shall I? "}""", """{"action":"comment_suggestion","suggestion":"s4"}""", """{"action":"comment_suggestion","text":"x"}""", """{"action":"comment_suggestion","suggestion":"th","text":"x","kind":"withdrawn"}""",
        )
        val lost = """{"items":[{"id":"s5","pass":"none","kind":"delete","target":{"chapter":"no"}}],"passes":[{"id":"p","name":"P"}]}"""
        for ((name, doc) in listOf("as first written" to FIRST, "with odd words" to ODD, "with none" to """{"items":[]}""", "of no pass" to lost)) for ((which, text) in listOf("the book" to BOOK, "the book changed" to MADE)) {
            if (doc != FIRST && text == MADE) continue
            val b = GuideBook.read(text)!!
            val s = BookSuggestions.read(doc)
            cases += ParityCase("the writer's calls on suggestions $name, $which", buildJsonObject { put("op", "tool"); put("doc", doc); put("book", text); put("signed", by(90)); put("inputs", strs(inputs)) }, buildJsonArray {
                inputs.forEach { i ->
                    val r = SuggestionsTool.run(s, b, obj(i), signed(Json.parseToJsonElement(by(90))))
                    add(buildJsonArray { add(JsonPrimitive(r.message)); add(JsonPrimitive(r.ok)); add(JsonPrimitive(r.changed)); add(if (r.doc == s) JsonNull else JsonPrimitive(compact(r.doc))); add(JsonPrimitive(SuggestionsTool.personLines(r.message))) })
                }
            })
        }
    }

    private fun twice(cases: MutableList<ParityCase>) {
        // A block's id used twice: the last is the one named.
        val book = """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"id":"a/1","title":"One","blocks":[{"type":"text","id":"d","text":"The first."},{"type":"text","id":"d","text":"The last."}]}]}]}"""
        val doc = """{"passes":[{"id":"p","name":"P"}],"items":[{"id":"s","pass":"p","kind":"comment","text":"x","target":{"chapter":"a","section":"a/1","block":"d"}}]}"""
        val input = """{"action":"suggestions"}"""
        val s = BookSuggestions.read(doc)
        cases += ParityCase("a block's id used twice", buildJsonObject { put("op", "tool"); put("doc", doc); put("book", book); put("signed", by(90)); put("inputs", strs(listOf(input))) }, buildJsonArray {
            val r = SuggestionsTool.run(s, GuideBook.read(book)!!, obj(input), signed(Json.parseToJsonElement(by(90))))
            add(buildJsonArray { add(JsonPrimitive(r.message)); add(JsonPrimitive(r.ok)); add(JsonPrimitive(r.changed)); add(JsonNull); add(JsonPrimitive(SuggestionsTool.personLines(r.message))) })
        })
    }

    // ---- two devices -------------------------------------------------------------------------------------------------------

    private fun doc(items: String, passes: String = """{"id":"p","name":"P","at":1}""", version: Int = 1) = """{"version":$version,"passes":[$passes],"items":[$items]}"""
    private fun item(id: String, text: String, at: Int, more: String = "") = """{"id":"$id","pass":"p","kind":"comment","text":"$text","at":$at$more}"""

    private fun merges(cases: MutableList<ParityCase>) {
        val t1 = """{"text":"one","at":3}"""
        val t2 = """{"text":"two","at":2,"by":"ai"}"""
        val t3 = """{"text":"three","at":3}"""
        val open = ""","state":"OPEN","stateAt":4,"basis":"b1","thread":[$t1]"""
        val clear = ""","state":"CLEARED","stateAt":6,"basis":"b2","cleared":{"by":"ai","name":"Ai"},"thread":[$t3,$t1,$t2]"""
        val sides: List<Triple<String, String?, Pair<String, String>>> = listOf(
            Triple("made on each side", null, doc(item("a", "A", 1)) to doc(item("b", "B", 1))), Triple("made since the base", doc(item("a", "A", 1)), doc(item("a", "A", 1) + "," + item("b", "B", 2)) to doc(item("a", "A", 1) + "," + item("c", "C", 2))),
            Triple("taken back here", doc(item("a", "A", 1) + "," + item("b", "B", 1)), doc(item("b", "B", 1)) to doc(item("a", "A2", 9) + "," + item("b", "B", 1))), Triple("taken back there", doc(item("a", "A", 1)), doc(item("a", "A", 1)) to doc("")),
            Triple("words here, state there", null, doc(item("a", "Newer", 5, open)) to doc(item("a", "Older", 4, clear))), Triple("words there, state here", null, doc(item("a", "Older", 4, clear)) to doc(item("a", "Newer", 5, open))), Triple("both at one time", null, doc(item("a", "Mine", 4, open)) to doc(item("a", "Theirs", 4, clear.replace(":6", ":4")))),
            Triple("words and state changed on one side alone, by a clock behind", doc(item("a", "Old", 900, open.replace(":4", ":900"))), doc(item("a", "Edited", 50, clear)) to doc(item("a", "Old", 900, open.replace(":4", ":900")) + "," + item("b", "B", 1))),
            Triple("words changed here alone, and state there", doc(item("a", "Old", 900, open)), doc(item("a", "Edited", 50, open)) to doc(item("a", "Old", 900, clear))),
            Triple("a pass closed on one side alone, by a clock behind", doc("", """{"id":"p","name":"P","at":5,"savedAt":900}"""), doc("", """{"id":"p","name":"P","at":5,"savedAt":6,"done":true,"doneAt":50}""") to doc(item("b", "B", 1), """{"id":"p","name":"P","at":5,"savedAt":900}""")),
            Triple("one id twice", null, doc(item("a", "A", 1) + "," + item("a", "A2", 1)) to doc(item("a", "B", 0) + "," + item("a", "B2", 0, open))),
            Triple("passes", null, doc("", """{"id":"p","name":"P","at":5,"savedAt":6},{"id":"q","name":"Q","at":5},{"id":"r","name":"R","at":1}""", 2) to doc("", """{"id":"p","name":"P2","at":5,"savedAt":7},{"id":"q","name":"Q2","at":5},{"id":"s","name":"S","at":2}""", 3)),
            Triple("what does not read", null, doc("""{"x":1},[2]""") to doc("""{"x":1},{"x":2}""")), Triple("a side whole", null, "not json" to doc("")), Triple("the other whole", null, doc("") to doc("5")), Triple("a base whole", "not json", doc(item("a", "A", 1)) to doc("")), Triple("nothing", "", "" to "{}"), Triple("as first written", FIRST, FIRST to FIRST),
            Triple("a base with it unread", doc("""{"id":"a","pass":5}"""), doc(item("a", "A", 1)) to doc("")),
        )
        val shaken = ParityStir.documents("suggestions merged", listOf(FIRST, ODD) + sides.flatMap { listOf(it.third.first, it.third.second) })
            .windowed(3).mapIndexed { i, (a, b, c) -> Triple("shaken ${i + 1}", a, b to c) }
        for ((name, base, pair) in sides + shaken) cases += ParityCase("merged: $name", buildJsonObject { put("op", "merge"); put("base", opt(base)); put("mine", pair.first); put("theirs", pair.second) },
            opt(SyncMerges.suggestions(base?.encodeToByteArray(), pair.first.encodeToByteArray(), pair.second.encodeToByteArray())?.decodeToString()))
    }

    // ---- one line ----------------------------------------------------------------------------------------------------------

    /** What each unit between two letters comes to: kept, dropped, or a space, as runs. */
    private fun lineClasses(punctuation: Boolean): String = buildString {
        var last = ' '
        var from = 0
        for (code in 0..0x10000) {
            val c = when {
                code == 0x10000 -> '.'
                code in 0xD800..0xDFFF -> '-'
                else -> when (OneLine.of("a" + code.toChar() + "b", punctuation = punctuation)) { "ab" -> 'd'; "a b" -> 's'; "a" + code.toChar() + "b" -> 'k'; else -> '?' }
            }
            if (c != last) { if (code > 0) append(last).append(from.toString(16)).append(' '); last = c; from = code }
        }
    }.trim()

    private fun lines(cases: MutableList<ParityCase>) {
        for (p in listOf(true, false)) cases += ParityCase("every unit in one line, ${if (p) "punctuation kept" else "a field"}", buildJsonObject { put("op", "units"); put("punctuation", p) }, JsonPrimitive(lineClasses(p)))
        val texts = listOf("", "  ", " a \n\t b ", "a (b), c; d \u00b7 e", "x\ud83d\ude00y", "\ud83d\ude00", "a\u200bb", "ab\ufe0f c", "one two three four", "[x] <y>", "\u201cquoted\u201d 'it' `b`", "\"\"", "a\u2028b\u0085c\u00a0d", "a \u200b b")
        val maxes = listOf(0, 1, 4, 8, 160)
        cases += ParityCase("one line", buildJsonObject { put("op", "lines"); put("texts", strs(texts)); put("maxes", buildJsonArray { maxes.forEach { add(JsonPrimitive(it)) } }) }, buildJsonArray {
            texts.forEach { t -> maxes.forEach { m -> add(strs(listOf(OneLine.of(t, m), OneLine.flat(t, m), OneLine.quoted(t, m)))) } }
        })
        val long = "ab ".repeat(80)
        cases += ParityCase("one line at its usual length", buildJsonObject { put("op", "usual"); put("text", long) }, strs(listOf(OneLine.of(long), OneLine.flat(long), OneLine.quoted(long))))
    }

    private fun suggestions(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for ((name, text) in files + ParityStir.documents("suggestions", files.mapNotNull { it.second } + ODD).mapIndexed { i, t -> "shaken ${i + 1}" to t }) cases += ParityCase("read: $name", buildJsonObject { put("op", "read"); put("text", opt(text)); put("book", BOOK) }, held(BookSuggestions.read(text)))
        for ((name, books, steps) in walks) cases += ParityCase("walked: $name", buildJsonObject { put("op", "steps"); put("books", strs(books)); put("steps", steps) }, run(books, steps))
        longest(cases)
        changes(cases)
        tool(cases)
        twice(cases)
        merges(cases)
        lines(cases)
        cases += ParityCase("the tool's actions", buildJsonObject { put("op", "actions") }, strs(SuggestionsTool.ACTIONS))
        val ids = listOf("d1", "", "../x y")
        cases += ParityCase("where they are kept", buildJsonObject { put("op", "paths"); put("ids", strs(ids)) }, strs(ids.map { BookSuggestions.path(it) }))
        return ParityLane("guide-suggestions", "com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions, SuggestionsTool, com.kaiharimoto.mastertool.core.sync.SyncMerges.suggestions, com.kaiharimoto.mastertool.core.ai.web.OneLine", cases)
    }
}

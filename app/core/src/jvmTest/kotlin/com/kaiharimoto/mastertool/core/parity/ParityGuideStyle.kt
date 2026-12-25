package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookGlossary
import com.kaiharimoto.mastertool.core.ai.report.book.BookMath
import com.kaiharimoto.mastertool.core.ai.report.book.BookProse
import com.kaiharimoto.mastertool.core.ai.report.book.BookRefs
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.style.WritingStyle
import com.kaiharimoto.mastertool.core.parity.ParityGuide.BLOCKS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.obj
import com.kaiharimoto.mastertool.core.parity.ParityGuide.one
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.said
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.2, `guide-style`: the words of the guide. How prose measures (`WritingStyle`, `BookStyle`), the author's private style
 * whole and in a bounded answer (pull request 23), the glossary's sixteen terms (`BookGlossary`), the formula language read
 * (`BookMath`), figures and notes numbered by their order (`BookRefs`), and what the prose pass may change (`BookProse`).
 */
internal object ParityGuideStyle {
    fun lanes(): List<ParityLane> = listOf(style())

    private fun case(cases: MutableList<ParityCase>, name: String, op: String, texts: List<String>, answer: (String) -> JsonElement) {
        for ((i, part) in texts.chunked(20).withIndex()) {
            cases += ParityCase(if (i == 0) name else "$name $i", buildJsonObject { put("op", op); put("texts", strs(part)) }, buildJsonArray { part.forEach { add(answer(it)) } })
        }
    }

    private fun measures(cases: MutableList<ParityCase>) {
        val proses = listOf(
            emptyList(), listOf(""), listOf("One."), listOf("One two three. Four five six. Seven eight nine ten eleven twelve thirteen."),
            listOf("Open [[Alpha Wisp]] and **wait**. `Then` pass! Do it? \u201cYes.\u201d (Maybe.) 3 is enough. lower case follows. [[Echo Gem]] is next."),
            listOf("Furthermore, we delve. Moreover we go. Additionally: no. In addition, yes. Notably so.", "Overall, a robust, seamless plan. Overall we win."),
            listOf("It's worth noting that a game-changer is a game changer. Undelved, delve-like, delves.", "Not fast, but slow. Not one two, however; but no. It is not X. But Y is. NOT a , but b."),
            listOf("a \u2014 b \u2013 c - d. e\u2014f g\u2013h. \u2014 i", "The end. In short, it works.", "The end. In short it works.", "The rest. In shorts it works.", "Overall, one sentence."),
            listOf("The first.", "the second.", "\u201cThe third.", "A fourth.", "\u2026 !", "   "), listOf("The first.", "the second."),
            listOf("\u0661\u0662 \u00e9t\u00e9 \ud83c\udccf x.\u00a0Y \u2003Z.  A.\nB. C.\tD"), listOf("# Head > quote ~ _it_ * *", "> \u201cQuoted.\u201d He said."), listOf("At the end of the day, plays a vital role in a myriad of realms and a realm."),
            listOf("A a a a a a a a. B b. C c c c c c. D d d. E e e e e e e. F."), listOf("[[A b]] c. [[D]", "[[]] x"), List(4) { "Same words here again and again. Same words here again and again." },
        )
        for ((i, p) in proses.withIndex()) cases += ParityCase("measure $i", buildJsonObject { put("op", "measure"); put("prose", strs(p)); put("after", strs(proses[(i + 1) % proses.size])) }, buildJsonObject {
            put("measures", buildJsonArray { BookStyle.measure(p).forEach { m -> add(buildJsonArray { add(JsonPrimitive(m.name)); add(ParityJson.double(m.value)) }) } })
            put("stock", strs(WritingStyle.measure(p).stock)); put("report", BookStyle.report(p, proses[(i + 1) % proses.size]))
        })
        cases += ParityCase("the lists", buildJsonObject { put("op", "lists") }, buildJsonObject {
            put("stock", strs(WritingStyle.STOCK)); put("summing", strs(WritingStyle.SUMMING)); put("filler", strs(WritingStyle.FILLER)); put("full", said(WritingStyle.full())); put("version", WritingStyle.VERSION)
        })
        val long = "Short lines. " + "\ud83c\udccf < & > \"q\" \\ ".repeat(300)
        val styles = listOf("", "  \n ", " Plain words.\n\"Quoted\" <b> & \u2028 \u0001 ", long, "x".repeat(2100))
        for ((i, s) in styles.withIndex()) {
            val book = GuideBook("T", writingStyle = s)
            val whole = BookStyle.preference(book).length
            val rooms = listOf(-1, 0, s.length - 1, s.length, whole - 1, whole, 12_000)
            cases += ParityCase("private style $i", buildJsonObject { put("op", "private"); put("style", s); put("rooms", buildJsonArray { rooms.forEach { add(JsonPrimitive(it)) } }) }, buildJsonObject {
                put("whole", BookStyle.preference(book)); put("prose", said(BookStyle.forProse(book))); put("tool", strs(rooms.map { BookStyle.toolPreference(book, it) }))
            })
        }
    }

    private fun glossary(cases: MutableList<ParityCase>) {
        cases += ParityCase("glossary", buildJsonObject { put("op", "glossary") }, buildJsonArray {
            BookGlossary.terms.forEach { t -> add(buildJsonObject { put("id", t.id); put("kind", t.kind.name); put("names", strs(t.names)); put("definition", BookGlossary.definitions.getValue(t.id)) }) }
        })
        case(cases, "found terms", "find", listOf("hand", " Hands ", "HAND  TRAP", "hand\ntraps", "Main Phase 1", "main phases", "MP2s", "decks", "searches", "searchess", "Sets", "setes", "bricks", "", "s", "es", "gy", "GYs", "activationes", "nothing")) { opt(BookGlossary.find(it)?.id) }
        case(cases, "marked words", "marked", listOf(
            "Normal Summon it in Main Phase 1, then Set.", "Main Phase 12", "aSet Set1 [Set] Set]", "[[Set]] and Set", "[[a Set", "a set of Sets", "Normal Summoned, Normal Summons. Special Summon!", "Set\u00e9 \u00e9Set \u0661Set Set\u2167", "", "Main Phase Main Phase 2", "Battle Phase/End Phase", "MP1 mp1 MP3", "Set\ud83c\udccf \ud83c\udccfSet", "[[x]]Set[[y]]", "[[]]Set", "From the Main Deck to the Graveyard, the GY or the Deck.",
        )) { JsonPrimitive(BookGlossary.marked(it)) }
    }

    private fun node(n: BookMath.Node): JsonElement = when (n) {
        is BookMath.Words -> JsonPrimitive(n.text)
        is BookMath.Row -> buildJsonObject { put("row", buildJsonArray { n.items.forEach { add(node(it)) } }) }
        is BookMath.Frac -> buildJsonObject { put("frac", buildJsonArray { add(node(n.num)); add(node(n.den)) }) }
        is BookMath.Binom -> buildJsonObject { put("binom", buildJsonArray { add(node(n.n)); add(node(n.k)) }) }
        is BookMath.Sum -> buildJsonObject { put("sum", buildJsonArray { add(node(n.lower)); add(node(n.upper)); add(node(n.body)) }) }
        is BookMath.Sub -> buildJsonObject { put("sub", buildJsonArray { add(node(n.base)); add(node(n.index)) }) }
    }

    private fun maths(cases: MutableList<ParityCase>) {
        val texts = listOf(
            "", "x", "1 + 1 = 2", "P = 1 - frac(binom(26, 5), binom(40, 5))", "frac(98,280, 658,008)", "frac(98,280,658,008)", "frac(1,234, 5)", "frac(1,2345, 6)", "frac(1,23, 4)", "frac(a,b)", "frac(a,   b)", "frac(1)", "frac(1, 2, 3)", "frac(1, 2", "frac(", "frac()", "binom(n)", "sum(j = 1, 3, x)", "sum(1, 2)", "sub(x, i)",
            "sub(frac(1, 2), binom(3, 4)) * 2", "(a, b)", "(a", "a)", "a, b", "a) b", "((x))", "(frac(1, 2))", "xfrac(1, 2)", "2frac(1, 2)", "\u00e9frac(1, 2)", "_sub(a, b)", "a >= b <= c ~= d != e", "- 3", "-3", "a - b", "a -b", "a * b", "- - a", ")", "(1,234)", "(1,2)", "(a,)", "frac(\u0661,\u0662\u0663\u0664, 2)",
            "\ud83c\udccffrac(1", "F + 2R = N", "sum(a, b, frac(1, 2)) + sub(c, d)", "frac((a, b), 2)", " ", "1,234,567", "frac(1,234,567, 8)", "(x) (y)", "frac(1, 2)frac(3, 4)",
        )
        // Past the deepest that is read, by brackets and by functions.
        val deep = listOf("(".repeat(300) + "x" + ")".repeat(300), "sub(".repeat(300) + "x", "frac(1, ".repeat(400))
        case(cases, "formulas", "math", texts + ParityStir.texts("formulas", texts, listOf("frac(", "binom(", "sum(", "sub(", "(", ")", ", ", ",", " + ", " >= ", "~=", "1,234", "x", "_", "=", "!", " ", "*")) + deep) { t ->
            buildJsonObject {
                put("check", opt(BookMath.check(t))); put("plain", BookMath.plain(t)); put("symbols", BookMath.symbols(t))
                try { put("tree", node(BookMath.parse(t))) } catch (f: BookMath.Fault) { put("at", f.at) }
            }
        }
    }

    // ---- references ------------------------------------------------------------------------------------------------------

    private val referring: List<Pair<String, String>> = listOf(
        "every kind" to one(BLOCKS), "nothing" to """{"title":"T"}""", "chapters with no title" to """{"title":"T","chapters":[{"id":"c1","title":" "},{"id":"c2","title":"Y"}]}""",
        "a textbook" to """{"title":"T","chapters":[
            {"id":"c1","title":"First","sections":[{"id":"c1/a","title":"Opening","blocks":[
              {"type":"text","id":"1","text":"A Starter begins; the starter, [[starter]] and **starter** starters. See [[#fig-one]], [[#eq]] and [[^n1]]. Restarter."},{"type":"board","id":"2"},{"type":"caption","id":"3","text":"x","ref":"fig-one"},
              {"type":"table","id":"4","header":["a"],"rows":[]},{"type":"caption","id":"5","text":"x","ref":"tab"},{"type":"caption","id":"6","text":"x"},{"type":"formula","id":"7","math":"x","ref":"eq"},{"type":"formula","id":"8","math":"x","ref":"unused"},{"type":"formula","id":"9","math":"x","ref":"stepped"},
              {"type":"note","id":"10","text":"x","ref":"n1"},{"type":"note","id":"11","text":"x"},{"type":"term","id":"12","term":"Starter","definition":"d","also":["starters","opener"," "]},{"type":"term","id":"13","term":"hand","definition":"d","also":["hand traps"]}]},
             {"id":"c1/b","title":"","blocks":[{"type":"caption","id":"14","text":"alone","ref":"alone"},{"type":"text","id":"15","text":"An OPENER, a hand trap and hand traps in hand. starter"},{"type":"note","id":"16","text":"x","ref":"n3"},{"type":"stepper","id":"17","equation":"stepped"}]}]},
            {"id":"c2","title":"Second","sections":[{"id":"c1","title":"Taken","blocks":[{"type":"matrix","id":"20"},{"type":"caption","id":"21","text":"x","ref":"m"},{"type":"lookup","of":"x"},{"type":"caption","id":"22","text":"x","ref":"l"},{"type":"note","id":"","text":"x","ref":"n1"},{"type":"text","id":"23","text":"[[ hand and **starter hand"},{"type":"text","id":"24","text":"[[x]] hand **y** starter"},{"type":"progress","words":"[[#unused2]]"}]}]},
            {"id":" ","title":"Third","sections":[{"id":"s3","title":"Named","blocks":[{"type":"formula","id":"30","math":"x [[#eq2| y]]","ref":"eq2"},{"type":"text","id":"31","text":"a [[# spaced ]] **b"},{"type":"formula","id":"32","math":"x","ref":"spaced"},{"type":"formula","id":"33","math":"x","ref":"spaced"},{"type":"caption","id":"34","text":"x","ref":"spaced"}]}]}]}""",
        "case and letters" to """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"title":"S","blocks":[{"type":"term","term":"\u017ftart","definition":"d"},{"type":"term","term":"b|c","definition":"d"},{"type":"term","term":"","definition":"d","also":["x"]},{"type":"text","id":"t","text":"\u00e9start START b|c \ud83c\udccfx"},{"type":"text","id":"u","text":"\ud83c\udccf\ud83c\udccf start ** b|C"}]}]}]}""",
        "a term first in bold" to one(listOf("""{"type":"term","term":"Opener","definition":"d"}""", """{"type":"text","id":"t","text":"An **opener** is an opener."}""")),
        "a term first inside a longer word" to one(listOf("""{"type":"term","term":"Opener","definition":"d"}""", """{"type":"text","id":"t","text":"Openerly, an opener."}""")),
        "no writing" to one(listOf("""{"type":"later","x":NaN}""")),
    )

    private fun refs(cases: MutableList<ParityCase>) {
        val words = listOf("[[#fig-one]] and [[^n1]]", "[[# tab ]] [[^ n3 ]]", "[[#none]] [[^none]] [[Alpha Wisp]]", "[[#c1]] [[#c2]] [[#c1/a]] [[#c1/b]]", "plain", "[[#eq]] [[#unused]] [[#stepped]]", "[[^10]]")
        val links = listOf("#fig-one", "# tab", "^n1", "^ n3", "^10", "#none", "^none", "Alpha Wisp", "#=slug|words | more", "#=slug", "#=|", "#c1", "#alone", "#m", "", "#s3", "#spaced", "^")
        for ((name, text) in referring) for (named in listOf(false, true)) {
            val book = GuideBook.read(text)!!
            cases += ParityCase("references $name $named", buildJsonObject { put("op", "refs"); put("book", text); put("named", named); put("words", strs(words)); put("links", strs(links)) }, thrown {
                val r = BookRefs(book, named)
                buildJsonObject {
                    fun map(m: Map<String, Any>) = buildJsonObject { m.forEach { (k, v) -> if (v is Int) put(k, v) else put(k, v as String) } }
                    put("labels", map(r.labels)); put("captions", map(r.captions)); put("equations", map(r.equations)); put("notes", map(r.notes)); put("anchors", map(r.anchors)); put("terms", strs(r.terms.map { it.term })); put("glossary", r.hasGlossary)
                    put("resolved", strs(words.map { r.resolve(it) }))
                    put("links", buildJsonArray { links.forEach { l -> add(thrown { r.link(l)?.let { (a, b) -> strs(listOf(a, b)) } ?: JsonNull }) } })
                    put("texts", strs(book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Text>().map { r.text(it) }))
                    put("tables", buildJsonArray { book.chapters.flatMap { it.sections }.flatMap { it.blocks }.forEach { add(JsonPrimitive(BookRefs.isTable(it))) } })
                }
            })
        }
        val numbers = listOf(0, 1, 12, 34567890)
        cases += ParityCase("small figures", buildJsonObject { put("op", "superscripts"); put("numbers", buildJsonArray { numbers.forEach { add(JsonPrimitive(it)) } }) }, strs(numbers.map { BookRefs.superscript(it) }))
        val term = Block.Term("ab", "d", listOf("abc", "\ud83c\udccf\ud83c\udccf", "abcd", " ", "xy"))
        cases += ParityCase("a term's names", buildJsonObject { put("op", "termNames"); put("term", term.term); put("also", strs(term.also)) }, strs(BookRefs.names(term)))
    }

    // ---- the prose pass --------------------------------------------------------------------------------------------------

    private fun chapter(text: String): GuideBook.Chapter = GuideBook.json.decodeFromString(GuideBook.Chapter.serializer(), text)

    private fun chapterText(c: GuideBook.Chapter): String = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), c)

    /** [e] with every string at any depth changed by [f], but the kinds and the ids. */
    private fun reworded(e: JsonElement, f: (String, String) -> String, key: String = ""): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.mapValues { (k, v) -> if (k == "type" || k == "id") v else reworded(v, f, k) })
        is JsonArray -> JsonArray(e.map { reworded(it, f, key) })
        is JsonPrimitive -> if (e.isString) JsonPrimitive(f(key, e.content)) else e
    }

    private fun prose(cases: MutableList<ParityCase>) {
        val pairs = listOf(
            "a 5 b" to "b 5 a", "a 5" to "a 6", "5 5" to "5", "1,234.5." to "1,234.5", "1,234" to "1.234", "[[A 3]] 4" to "4 [[A 3]]", "[[ A 3 ]] 4" to "4", "[[A]]" to "[[B]]", "[[A]] [[A]]" to "[[A]]", "say \"four\" now" to "now say \"four\"", "say \"four\"" to "say \"five\"", "\"abc\"" to "abc", "\u201cabcd\u201d" to "\"abcd\"", "\u201cabcd\u201d" to "abcd",
            "x" to "", "" to "x", " " to "", "50% (estimate)" to "50%", "50% (Estimate) x" to "50% x (ESTIMATE)", "five" to "six", "[[#fig]] [[^n]]" to "[[#fig]]", "same" to "same", "\u0661\u0662" to "\u0661", "3.14.15" to "3.14 15", "7," to "7", "\"a \"b\" cdef\"" to "a b cdef",
        )
        for ((i, part) in pairs.chunked(13).withIndex()) cases += ParityCase("prose $i", buildJsonObject { put("op", "prose"); put("pairs", buildJsonArray { part.forEach { (a, b) -> add(strs(listOf(a, b))) } }) }, buildJsonArray {
            part.forEach { (a, b) -> add(buildJsonObject { put("why", opt(BookProse.prose("here", a, b))); put("numbers", strs(BookProse.numbers(a))); put("names", strs(BookProse.names(a))); put("quotes", strs(BookProse.quotes(a))) }) }
        })
        val whole = """{"id":"c1","title":"The chapter","summary":"Holds 3 things.","deckPrint":"p","notesHash":"h","part":"One","sections":[{"id":"c1/a","title":"Part 1","blocks":[${BLOCKS.joinToString(",")}]},{"id":"c1/b","title":"B","blocks":[]}]}"""
        val was = chapter(whole)
        val edits = linkedMapOf<String, String>(
            "the same" to whole,
            "every word before" to reworded(obj(whole), { k, s -> if (k in setOf("title", "summary", "text", "maxim", "claim", "mechanism", "evidence", "consequence", "why", "count", "items", "definition", "words", "verdict", "answer", "note", "plan")) "So $s" else s }).toString(),
            "every string" to reworded(obj(whole), { _, s -> "$s more" }).toString(),
            "every number" to reworded(obj(whole), { _, s -> "$s 99" }).toString(),
            "no ids" to whole.replace(Regex("\"id\":\"[^\"]*\""), "\"id\":\"\""),
            "other ids" to whole.replace("\"id\":\"", "\"id\":\"z"),
            "a section fewer" to """{"title":"The chapter","sections":[]}""",
            "a block fewer" to JsonObject(obj(whole) + ("sections" to JsonArray((obj(whole).getValue("sections") as JsonArray).map { s -> JsonObject((s as JsonObject) + ("blocks" to JsonArray((s.getValue("blocks") as JsonArray).drop(1)))) }))).toString(),
            "blocks turned round" to JsonObject(obj(whole) + ("sections" to JsonArray((obj(whole).getValue("sections") as JsonArray).map { s -> JsonObject((s as JsonObject) + ("blocks" to JsonArray((s.getValue("blocks") as JsonArray).reversed()))) }))).toString(),
            "a longer title" to whole.replace("\"Part 1\"", "\"Part 1 " + "x".repeat(60) + "\""),
            "items" to whole.replace("[\"Count\",\"Pass\"]", "[\"Count\"]").replace("\"items\":[\"Count\"]", "\"items\":[\"Pass\",\"Count\",\"Go\"]"),
        )
        for ((name, text) in edits) {
            val now = chapter(text)
            cases += ParityCase("a pass: $name", buildJsonObject { put("op", "pass"); put("before", whole); put("after", text) }, buildJsonObject {
                put("check", strs(BookProse.check(was, now))); put("back", strs(BookProse.check(now, was))); put("kept", chapterText(BookProse.kept(was, now))); put("paragraphs", strs(BookProse.paragraphs(now)))
            })
        }
        cases += ParityCase("prose fields", buildJsonObject { put("op", "proseFields") }, buildJsonArray { BookProse.PROSE.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(strs(v)) }) } })
    }

    private fun style(): ParityLane {
        val cases = ArrayList<ParityCase>()
        measures(cases)
        glossary(cases)
        maths(cases)
        refs(cases)
        prose(cases)
        return ParityLane("guide-style", "com.kaiharimoto.mastertool.core.ai.style.WritingStyle; core.ai.report.book.BookStyle, BookGlossary, BookMath, BookRefs, BookProse", cases)
    }
}

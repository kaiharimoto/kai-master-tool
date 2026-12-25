package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BlockList
import com.kaiharimoto.mastertool.core.ai.report.book.CardStats
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.GuideLink
import com.kaiharimoto.mastertool.core.ai.report.book.blockIds
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.2, the guide's book: `guide-book` (the stored `guides/<deck>.book.json`, every shape an older build wrote, a block of
 * a later kind or written wrong kept as it was, ids, exports, links) and `guide-home` (a home's design and what its CSS and
 * elements may hold). Every deck, card, person and word is made up. What the slice's other lanes share stands here too.
 */
internal object ParityGuide {
    fun lanes(): List<ParityLane> = listOf(book(), home())

    // ---- what the guide's lanes share ------------------------------------------------------------------------------------

    fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    fun opt(s: String?): JsonElement = s?.let { JsonPrimitive(it) } ?: JsonNull

    fun obj(text: String): JsonObject = Json.parseToJsonElement(text) as JsonObject

    /** What [block] answered, or that it threw: which exception is the JVM's, never a port's. */
    fun thrown(block: () -> JsonElement): JsonElement = try {
        block()
    } catch (e: Exception) {
        buildJsonObject { put("throws", true) }
    }

    /** Words of Kotlin's own that name a real card: a text holding one is written as its SHA-256 and its length. */
    private val REAL = listOf("Cannons", "Simultaneous", "Small World", "Ash on")

    fun said(text: String?): JsonElement = when {
        text == null -> JsonNull
        REAL.any { it in text } -> buildJsonObject { put("sha256", ParityJson.sha256(text.encodeToByteArray())); put("units", text.length) }
        else -> JsonPrimitive(text)
    }

    /** The made-up cards the guide's lanes know, by name. */
    val STATS: Map<String, CardStats> = linkedMapOf(
        "Alpha Wisp" to CardStats("effect", 4, "Fiend", "DARK", 1500, 1000),
        "Bravo Wisp" to CardStats("effect", 4, "Fiend", "LIGHT", 1600, 900),
        "Charlie Imp" to CardStats("effect", 3, "Warrior", "DARK", 1000, 1000, limit = 1),
        "Delta Ox" to CardStats("normal", 4, "Beast", "EARTH", 1500, 200, limit = 2),
        "Echo Gem" to CardStats("spell"),
        "Foxtrot Snare" to CardStats("trap", limit = 0),
        "Golf Myth" to CardStats("effect_pendulum", 7, "Dragon", "UNKNOWN", 2500, 2000),
        "Hotel Shade" to CardStats("effect", 1, "Fiend", "UNKNOWN", 0, 1800),
        "India Fused" to CardStats("fusion", 5, "Dragon", "FIRE", 2000, 1500),
        "Juliet Fused" to CardStats("fusion", 7, "Dragon", "WATER", 2500, 2100),
        "Kilo Fused" to CardStats("Fusion_pendulum", 8, "Dragon", "WIND", 2800, 2100),
        "Lima Rank" to CardStats("xyz", 4, "Warrior", "LIGHT", 2300, 2000),
        "Mike Rank" to CardStats("xyz", 4, "Warrior", "DARK", 2400, 2000),
        "November Rank" to CardStats("xyz", 2, "Aqua", "WATER", 1800, 1000),
        "Oscar Rank" to CardStats("XYZ", 0, "Aqua", "WATER", 100, 1000),
        "Papa Link" to CardStats("link", null, "Cyberse", "FIRE", 1000, null),
        "Quebec Token" to CardStats("token", 1, "Fiend", "DARK", 0, 0),
        "Romeo's Keep" to CardStats("spell"),
        "Sierra Rank" to CardStats("xyz", 3, "Aqua", "FIRE", 1700, 900),
        "Tango Fused" to CardStats("fusion", 3, "Beast", "DARK", 1200, 900),
        "Uniform Fused" to CardStats("fusion", 4, "Beast", "LIGHT", 1400, 900),
        "Victor Fused" to CardStats("fusion", 6, "Beast", "EARTH", 2200, 900),
        "Whiskey Fused" to CardStats("fusion", 9, "Beast", "WIND", 2900, 900),
        "Xray Rank" to CardStats("xyz", 1, "Aqua", "FIRE", 1100, 900),
        "Yankee Rank" to CardStats("xyz", 5, "Aqua", "WIND", 2100, 900),
        "Zebra Rank" to CardStats("xyz", 7, "Aqua", "DARK", 2700, 900),
    )

    fun statsJson(): JsonObject = buildJsonObject {
        STATS.forEach { (n, s) ->
            put(n, buildJsonArray {
                add(JsonPrimitive(s.frame))
                listOf(s.level, s.atk, s.def, s.limit).forEach { add(it?.let { v -> JsonPrimitive(v) } ?: JsonNull) }
                add(opt(s.race)); add(opt(s.attribute))
            })
        }
    }

    /** One block of every kind as this build writes them, each with every field it has. */
    val BLOCKS: List<String> = listOf(
        """{"type":"text","text":"Open [[Alpha Wisp]] and **wait**. See [[#fig]] and [[^src]].","label":"Why","id":"b/1","links":[{"label":"Made up","url":"https://example.com/a"}],"imageAsset":"plate 1.png","imageAlt":"A plate","representativeCard":" Bravo Wisp "}""",
        """{"type":"lesson","maxim":"Set and pass.","card":"Alpha Wisp","number":"74%","label":"to open one","id":"b/2"}""",
        """{"type":"odds","rows":[{"label":"Any starter","role":"Starters"},{"label":"Two cards","cards":["Alpha Wisp","Bravo Wisp"]}],"hand":6,"title":"Odds","id":"b/3"}""",
        """{"type":"cells","id":"b/4","layout":"fitted","overview":true,"captions":{"Starters":"They find [[Alpha Wisp]].","Side Deck":" Against [[Delta Ox]] "}}""",
        """{"type":"engine","edges":[{"from":"Alpha Wisp","to":"Bravo Wisp","verb":"adds"},{"from":"Bravo Wisp","to":"Charlie Imp"}],"id":"b/5"}""",
        """{"type":"line","line":{"name":"Main","note":"First","steps":[{"card":"Alpha Wisp","action":"adds","phase":"Your Main Phase 1","stoppedBy":["Delta Ox"],"ifStopped":"Pass."},{"card":"Echo Gem","action":"sets","phase":"Their Main Phase 1"}],"endBoard":["India Fused"],"endSet":["Foxtrot Snare"]},"frames":false,"id":"b/6"}""",
        """{"type":"lanes","line":{"name":"Turn","steps":[{"card":"Alpha Wisp","action":"adds"}]},"id":"b/7"}""",
        """{"type":"board","up":["India Fused"],"down":["Foxtrot Snare"],"caption":"The end","id":"b/8"}""",
        """{"type":"ledger","side":{"matchup":"Made-up Aggro","sideIn":["Delta Ox","Delta Ox"],"sideOut":["Charlie Imp"],"why":"Speed","theirChoke":"Hotel Shade","plan":"Stall"},"id":"b/9"}""",
        """{"type":"hands","hands":[{"cards":["Alpha Wisp","Echo Gem"],"verdict":"Keep","answer":"Lead"}],"id":"b/10"}""",
        """{"type":"checklist","items":["Count","Pass"],"title":"Before you pass","id":"b/11"}""",
        """{"type":"table","header":["Deck","Lead","Why"],"rows":[["Aggro","Set","It is fast"],["Control","Draw"],[" "]],"id":"b/12","mobileCards":{"Aggro":["Alpha Wisp"," Alpha Wisp ","","Bravo Wisp"],"Control":["1","2","3","4","5","6"]},"comparison":true}""",
        """{"type":"cards","cards":[{"card":"Alpha Wisp","note":"Starts","copies":3},{"card":"Bravo Wisp"}],"id":"b/13","comparison":true}""",
        """{"type":"callout","text":"Hold [[Echo Gem]].","kind":"misplay","card":"Alpha Wisp","id":"b/14"}""",
        """{"type":"chart","kind":"line","title":"T","role":"Starters","cards":["Alpha Wisp"],"hand":6,"from":1,"to":12,"unit":"share","x":"Copies","bars":[{"label":"Aggro","value":62.5,"low":55.0,"high":69.25}],"series":[{"name":"Five","points":[[1.0,0.125],[2.0,1.0E-5]]}],"source":"Logged games","id":"b/15"}""",
        """{"type":"formula","math":"frac(1, 2)","words":"Half of [[Alpha Wisp]]","ref":"eq","id":"b/16"}""",
        """{"type":"worked","compute":"both","title":"W","role":"Starters","cards":["Alpha Wisp"],"other":"Going second","otherCards":["Delta Ox"],"hand":6,"k":2,"steps":[{"math":"1 + 1 = 2","words":"One [[Bravo Wisp]]."}],"result":{"value":"2","words":"cards"},"id":"b/17"}""",
        """{"type":"matrix","title":"M","rows":{"label":"Theirs","heads":["Aggro"]},"cols":{"label":"Yours","heads":["A","B"]},"cells":[["Lead [[Alpha Wisp]]","Set"]],"id":"b/18"}""",
        """{"type":"lookup","of":"cannons","title":"L","from":6,"to":18,"cards":["Alpha Wisp"],"id":"b/19"}""",
        """{"type":"stepper","of":"cannons","title":"S","position":{"you":{"hand":2,"monsters":["Alpha Wisp"],"spells":["Echo Gem"]},"them":{"hand":4,"monsters":["Golf Myth"]}},"target":"Golf Myth","frames":[{"words":"Count [[Bravo Wisp]].","math":"N = 7","you":{"hand":1},"them":{"spells":["Foxtrot Snare"]},"cards":["India Fused"],"lit":["Lima Rank"]}],"equation":"eq","id":"b/20"}""",
        """{"type":"claim","claim":"It wins [[Alpha Wisp]]","kind":"weakness","mechanism":"By 3","evidence":"[[#fig]]","consequence":"Lead","id":"b/21"}""",
        """{"type":"choice","card":"Alpha Wisp","copies":3,"why":"It starts [[Bravo Wisp]]","count":"Two is 60%","instead":["Delta Ox"],"id":"b/22"}""",
        """{"type":"abstract","text":"What it holds.","id":"b/23"}""",
        """{"type":"objectives","items":["Count"],"title":"After this","id":"b/24"}""",
        """{"type":"term","term":"starter","definition":"It begins.","also":["starters"],"id":"b/25"}""",
        """{"type":"caption","text":"The board","ref":"fig","id":"b/26"}""",
        """{"type":"note","text":"From a judge.","ref":"src","source":"Made up","id":"b/27"}""",
        """{"type":"visual","of":"cannons.panels","for":"b/19","targets":[4,6],"desk":"across","phone":"down","checked":["desk"],"id":"b/28"}""",
        """{"type":"progress","id":"b/29","rounds":[3,1.50,1e2,true,null,"x"]}""",
    )

    /** A book of one section holding [blocks], under [head]'s other fields. */
    fun one(blocks: List<String>, head: String = ""): String =
        """{"title":"Made-up deck",$head"chapters":[{"id":"c1","title":"Lessons","sections":[{"id":"c1/a","title":"A","blocks":[${blocks.joinToString(",")}]}]}]}"""

    // ---- guide-book ------------------------------------------------------------------------------------------------------

    /** The files older builds wrote, and files that are not quite a book. */
    private val files: List<Pair<String, String?>> = listOf(
        "nothing" to null, "empty" to "", "blank" to " \n\t", "words" to "not json", "a list" to "[]", "no title" to "{}", "a null title" to """{"title":null}""",
        "a bare book" to """{"title":"T"}""",
        "1.0.67" to """{"title":"Made-up deck","bigIdea":"Set and pass.","chapters":[{"id":"lessons","title":"Lessons","sections":[
            {"id":"lessons/a","title":"A","blocks":[{"type":"text","text":"Words"},{"type":"lesson","maxim":"Open it","card":"Alpha Wisp","number":"74%"}]}]}]}""",
        "a later kind" to """{"title":"Made-up deck","chapters":[{"id":"lessons","title":"Lessons","sections":[{"id":"lessons/a","title":"A","blocks":[
            {"type":"text","id":"lessons/a/1","text":"Words"},{"type":"progress","id":"lessons/a/2","rounds":[3,1]}]}]}]}""",
        "1.0.98" to """{"title":"Made-up deck","bigIdea":"Set and pass.","updatedAt":1759000000000,"notesHash":"1x2y3z","chapters":[
            {"id":"lessons","title":"Lessons","summary":"What decides games","sections":[{"id":"lessons/a","title":"A","blocks":[
            {"type":"lesson","id":"lessons/a/1","maxim":"Open it","card":"Alpha Wisp","number":"74%"}]}]},{"id":"lines","title":"Lines"}]}""",
        "the textbook's kinds" to """{"title":"Made-up deck","chapters":[{"id":"maths","title":"The mathematics","sections":[{"id":"maths/a","title":"A","blocks":[
            {"type":"chart","id":"maths/a/1","kind":"copies","role":"Starters"},
            {"type":"chart","id":"maths/a/2","kind":"bars","unit":"%","source":"Logged games","bars":[{"label":"Aggro","value":62,"low":55,"high":69}]},
            {"type":"chart","id":"maths/a/3","kind":"line","series":[{"name":"Five cards","points":[[1,12.5],[2,23.6]]}]},
            {"type":"worked","id":"maths/a/5","compute":"both","role":"Starters","other":"Going second","hand":5},
            {"type":"lookup","id":"maths/a/8","of":"cannons","from":6,"to":18}]}]}]}""",
        "every kind" to one(BLOCKS),
        "cards two kinds count apart" to one(listOf(
            """{"type":"lanes","line":{"name":"Turn","steps":[{"card":"Alpha Wisp","action":"adds","stoppedBy":["Delta Ox"]}],"endBoard":["India Fused"]}}""",
            """{"type":"table","header":["Deck","Lead"],"rows":[["Aggro","Set","It is fast"],["Control","Draw"]],"mobileCards":{"Aggro":["Alpha Wisp"],"Control":["Bravo Wisp"]}}""",
            """{"type":"table","header":["Deck","Lead"],"rows":[["Aggro","Set"]],"mobileCards":{"Aggro":["Alpha Wisp"]}}""",
        )),
        "every field" to one(
            BLOCKS.take(2),
            """"subtitle":"A person, Top 8","bigIdea":"Set.","roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3,"note":"n"},{"card":"Bravo Wisp"}]},{"name":"Empty","cards":[]}],"sources":["a","b"],"updatedAt":5,"notesHash":"h","deckPrint":"p","keyTagline":{"template":"custom","text":"t","value":"9"},"home":{"enabled":true,"artwork":"none","desktopSize":"small","mobileSize":"small","css":"a{}","elements":"<p>x</p>","finish":{"depth":1.50,"z":{"a":[]}},"assetId":"0","component":"<b>"},"cardAliases":{"wisp":"Alpha Wisp","shades":"Shade","odd":"Hotel Shade"},"archetypes":{"Shade":"They hide."},"writingStyle":"Plain.","readerTheme":"dark","methodology":"By hand.",""",
        ),
        "every field at its default" to """{"title":"T","subtitle":"","bigIdea":"","roles":[],"chapters":[],"sources":[],"updatedAt":0,"notesHash":"","deckPrint":"","keyTagline":{"template":"starter_first","text":"","value":""},"home":{"enabled":false,"artwork":"cover","desktopSize":"large","mobileSize":"medium","css":"","elements":"","finish":null,"assetId":"","component":""},"cardAliases":{},"archetypes":{},"writingStyle":"","readerTheme":"","methodology":""}""",
        "unquoted" to """{title:T,bigIdea:words here,updatedAt:"7",chapters:[{title:C,sections:[{title:S,blocks:[{type:text,text:plain},{type:future,x:NaN2}]}]}]}""",
        "a number between spaces" to one(listOf("""{"type":"worked","compute":"both","role":"Starters","k":" 2 ","hand":"6\n","id":"q"}""", """{"type":"odds","rows":[],"hand":" 6 ","id":"r"}""")),
        "a number not finite" to one(listOf("""{"type":"future","x":NaN}""")),
        "a key given twice" to """{"title":"A","title":"B","chapters":[{"title":"C","sections":[{"title":"S","title":"S2","blocks":[{"type":"text","text":"one"}],"blocks":[{"type":"text","text":"two","text":"three"},{"type":"later","a":1,"b":2,"a":3}]}]}]}""",
        "unknown keys" to """{"title":"T","later":{"a":1},"chapters":[{"title":"C","later":1,"sections":[{"title":"S","later":[],"blocks":[{"type":"text","text":"x","later":2}]}]}]}""",
        "blocks that are not a list" to """{"title":"T","chapters":[{"title":"C","sections":[{"title":"S","blocks":{"type":"text"}},{"title":"S","blocks":null},{"title":"S","blocks":"x"},{"title":"S","blocks":[1,null,"x",[],{}]}]}]}""",
        "a chapter with no title" to """{"title":"T","chapters":[{"id":"a"}]}""",
        "a section with no title" to """{"title":"T","chapters":[{"title":"a","sections":[{"id":"x"}]}]}""",
        "a null list" to """{"title":"T","chapters":null}""",
        "a null text" to """{"title":"T","subtitle":null}""",
        "a time quoted wrong" to """{"title":"T","updatedAt":"x"}""",
        "a time past a Long" to """{"title":"T","updatedAt":9223372036854775808}""",
        "cut short" to """{"title":"T","chapters":[""",
        "words after it" to """{"title":"T"} x""",
        "ids missing" to """{"title":"T","chapters":[{"title":"Where it breaks!"},{"title":"Where it breaks"},{"id":" ","title":"?!"},{"id":"x","title":"y"},{"id":"x","title":"z","sections":[{"title":"One Two","blocks":[{"type":"text","text":"a"},{"type":"text","text":"b","id":"x/one-two/3"},{"type":"text","text":"c"},{"type":"later"},{"type":"later","id":""}]},{"title":"","blocks":[{"type":"text","text":"a","id":" "}]},{"title":"One Two","blocks":[]},{"id":"x","title":"q"},{"title":"Twice","blocks":[{"type":"text","text":"a","id":"same"},{"type":"text","text":"b","id":"same"},{"type":"text","text":"c","id":"same-2"}]}]}]}""",
        "titled as a view" to """{"title":"T","chapters":[{"title":"Swarm progress","sections":[{"title":"S"}]},{"title":"Swarm Regional!"},{"title":"Swarm of Herons","sections":[{"title":"S"}]},{"id":"swarm-progress","title":"V","sections":[{"title":"S"}]},{"id":"swarm-progress-2","title":"W"}]}""",
        "views and plans" to """{"title":"T","writingStyle":"private","chapters":[{"id":"swarm-regional","title":"V","sections":[{"title":"S"}]},{"id":"a","title":"Planned"},{"id":"b","title":"Written","sections":[{"title":"S"}]},{"id":"Swarm-x","title":"Written","sections":[{"title":"S"}]}]}""",
    )

    private fun answers(text: String?): JsonElement {
        val book = GuideBook.read(text) ?: return JsonNull
        return buildJsonObject {
            put("written", thrown { JsonPrimitive(GuideBook.write(book)) })
            put("again", thrown { JsonPrimitive(GuideBook.read(GuideBook.write(book)) == book) })
            put("ids", thrown { JsonPrimitive(GuideBook.write(book.withIds())) })
            put("export", thrown { JsonPrimitive(GuideBook.write(GuideBook.forExport(book))) })
            put("exportAll", thrown { JsonPrimitive(GuideBook.write(GuideBook.forExport(book) { true })) })
            put("cards", strs(book.cards()))
            put("blockIds", strs(book.blockIds()))
            put("empty", book.isEmpty)
            put("chapters", buildJsonArray { book.chapters.forEach { c -> add(buildJsonArray { add(JsonPrimitive(c.written)); add(JsonPrimitive(GuideBook.isView(c))); add(JsonPrimitive(GuideBook.kept(c))) }) } })
            put("blocks", buildJsonArray {
                book.chapters.flatMap { it.sections }.flatMap { it.blocks }.forEach { b ->
                    add(buildJsonObject {
                        put("id", b.id); put("cards", strs(b.cards()))
                        when (b) {
                            is Block.Unknown -> put("kind", b.kind)
                            is Block.Text -> { put("image", opt(b.imageName)); put("print", opt(b.representativeName)) }
                            is Block.Table -> put("cardsFor", buildJsonArray { b.rows.forEach { add(strs(b.cardsFor(it))) } })
                            is Block.Chart -> put("computed", b.computed)
                            is Block.Callout -> put("label", b.kindLabel)
                            is Block.Claim -> put("label", b.kindLabel)
                            is Block.Stepper -> put("field", b.position?.you?.field?.let { JsonPrimitive(it) } ?: JsonNull)
                            else -> Unit
                        }
                    })
                }
            })
        }
    }

    /** [block] with each field left out, and set to a value of each other shape. */
    private fun variants(block: String): List<String> {
        val o = obj(block)
        val others = listOf("null", "3", "\"7\"", "true", "[]", "{}", "[1]", "2.5").map { Json.parseToJsonElement(it) }
        return buildList {
            for (key in o.keys.filter { it != "id" }) {
                add(JsonObject(o - key).toString())
                others.forEach { add(JsonObject(o + (key to it)).toString()) }
            }
            add(JsonObject((o - "type") + ("later" to JsonPrimitive(1)) + ("type" to o.getValue("type"))).toString())
        }
    }

    private fun book(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for ((name, text) in files + ParityStir.documents("books", files.mapNotNull { it.second } + BLOCKS.map { one(listOf(it)) }).mapIndexed { i, t -> "shaken ${i + 1}" to t }) cases += ParityCase("read $name", buildJsonObject { put("op", "read"); put("text", opt(text)) }, answers(text))
        for (block in BLOCKS) {
            val kind = (obj(block).getValue("type") as JsonPrimitive).content
            for ((i, part) in variants(block).chunked(24).withIndex()) {
                val read = part.map { v -> GuideBook.read(one(listOf(v)))!!.chapters.single().sections.single().blocks }
                cases += ParityCase("variants $kind $i", buildJsonObject { put("op", "variants"); put("blocks", strs(part)) },
                    strs(read.map { GuideBook.json.encodeToString(BlockList, it) }))
            }
        }
        cases += ParityCase("through its own serializer", buildJsonObject { put("op", "own"); put("blocks", strs(BLOCKS + """{"type":"unknown","json":{"type":"a","id":"q"},"id":"z"}""")) },
            strs(GuideBook.read(one(BLOCKS + """{"type":"unknown","json":{"type":"a","id":"q"},"id":"z"}"""))!!.chapters.single().sections.single().blocks.map { GuideBook.json.encodeToString(Block.serializer(), it) }))
        for ((name, text) in listOf("nothing" to null, "blank" to "  ", "a book" to """{"title":"Kept"}""", "broken" to "{", "no title" to "{}")) {
            cases += ParityCase("for writing $name", buildJsonObject { put("op", "forWrite"); put("text", opt(text)) },
                GuideBook.readForWrite(text) { GuideBook("Fresh") }.fold({ buildJsonObject { put("title", it.title) } }, { buildJsonObject { put("refused", it.message) } }))
        }
        val slugs = listOf("Where it breaks", "  ", "A--B", "\u00c9t\u00e9 1", "x".repeat(50), "a \ud83c\udccf b", "-a-", "\u0661\u0662 \u2167", "a_b/c", "abcdefghijabcdefghijabcdefghijabcdefghi jk", "\u0130stanbul")
        cases += ParityCase("slugs", buildJsonObject { put("op", "slugs"); put("texts", strs(slugs)) }, strs(slugs.map { GuideBook.slug(it) }))
        val keys = listOf(" Alpha's ", "ALPHA\u2019S", "\u2018x\u2019", "\u001ca\u00a0", "")
        cases += ParityCase("name keys", buildJsonObject { put("op", "nameKeys"); put("texts", strs(keys)) }, strs(keys.map { guideNameKey(it) }))
        val decks = listOf("deck-1", "a b/c", "", "x".repeat(90))
        cases += ParityCase("paths", buildJsonObject { put("op", "paths"); put("decks", strs(decks)) }, strs(decks.map { GuideBook.path(it) }))
        val named = listOf("[[A]] and [[ B ]] [[#fig]] [[^n]] [[]] [[C", "[[a]b]] [[c]]]", "[[[d]]", "[[e\nf]]")
        cases += ParityCase("named", buildJsonObject { put("op", "named"); put("texts", strs(named)) }, buildJsonArray { named.forEach { add(strs(Block.named(it))) } })
        links(cases)
        media(cases)
        labels(cases)
        guides(cases)
        return ParityLane("guide-book", "com.kaiharimoto.mastertool.core.ai.report.book.GuideBook, Block, BlockList, GuideLink; core.ai.report.ReaderGuide", cases)
    }

    private fun links(cases: MutableList<ParityCase>) {
        val urls = listOf(
            "https://example.com", "HTTPS://Example.com/a?b#c", "http://example.com", "https://localhost", "https://a..b", "https://-a.com", "https://a-.com", "https://a-b.com",
            "https://example.com/a b", "https://example.com/\"", "https://example.com/<", "https://example.com\\a", "https://@example.com", "https://example.com:80", "https://example.com/" + "a".repeat(2040),
            "https://example.com/" + "a".repeat(2028), "https://" + "a".repeat(63) + ".com", "https://" + "a".repeat(64) + ".com", "https://" + "abcdefghi.".repeat(25) + "com", "https://" + "abcdefghi.".repeat(25) + "come", "https://\u00e9.com", "https://example.com/\u0085", "https://example.com/\u00a0", "", "https:",
            "https://youtu.be/x", "https://WWW.YouTube.com/x", "https://youtube.com.example.com", "https://m.youtube.com?x", "https://music.youtube.com#x", "https://youtube-nocookie.com", "https://www.youtube-nocookie.com", "javascript:alert(1)//.com",
            "http\u017f://example.com",
        )
        cases += ParityCase("links", buildJsonObject { put("op", "links"); put("label", "A label"); put("urls", strs(urls)) },
            buildJsonArray { urls.forEach { u -> val l = GuideLink("A label", u); add(buildJsonArray { add(JsonPrimitive(l.safe)); add(opt(l.youtubeMark)) }) } })
        val names = listOf("", "  ", "a".repeat(80), "a".repeat(81), "a\u0007", "a\u0085", "\ud83c\udccf".repeat(40), "\ud83c\udccf".repeat(41))
        cases += ParityCase("link labels", buildJsonObject { put("op", "linkLabels"); put("url", "https://example.com"); put("labels", strs(names)) },
            buildJsonArray { names.forEach { add(JsonPrimitive(GuideLink(it, "https://example.com").safe)) } })
    }

    private fun media(cases: MutableList<ParityCase>) {
        val assets = listOf(
            "a.png", "A b_c-1.JPEG", "a.jpg", "a.webp", "a.gif", "a.png ", ".png", "../a.png", "a..b.png", "a/b.png", "-a.png", "a.svg.png", "a".repeat(120) + ".png", "a".repeat(121) + ".png", "\u212a.png", "a\u017f.png", "\u00e9.png", "",
        )
        cases += ParityCase("pictures", buildJsonObject { put("op", "pictures"); put("assets", strs(assets)) }, buildJsonArray {
            assets.forEach { a -> val t = Block.Text("x", imageAsset = a, representativeCard = "  Alpha Wisp "); add(buildJsonArray { add(opt(t.imageName)); add(opt(t.representativeName)); add(strs(t.cards())) }) }
        })
    }

    private fun labels(cases: MutableList<ParityCase>) {
        val kinds = listOf("tip", " Tip ", "misplay", "ruling", "choke", "note", "warn", "WARNING", "", "  ", " My own ", "thesis", "Strength", " weakness ", "WEAKNESS", "\u0130")
        cases += ParityCase("labels", buildJsonObject { put("op", "labels"); put("kinds", strs(kinds)) }, buildJsonArray {
            kinds.forEach { k -> add(strs(listOf(Block.Callout("x", kind = k).kindLabel, Block.Claim("x", kind = k).kindLabel))) }
        })
    }

    private fun guides(cases: MutableList<ParityCase>) {
        val texts = listOf(
            null, "", "x", "{}", """{"deckName":"D","pitch":""}""",
            """{"deckName":"D","pitch":"P","subtitle":"s","roles":[{"name":"R","cards":[{"card":"Alpha Wisp"},{"card":" "}]}],"goingFirst":["a"],"goingSecond":["b"],"lines":[{"name":"L","steps":[{"card":"Bravo Wisp","action":"x","stoppedBy":["Delta Ox"]}],"endBoard":["India Fused"],"endSet":["Alpha Wisp"]}],"chokePoints":[{"text":"t"},{"card":"Hotel Shade","text":"t"}],"siding":[{"matchup":"m","sideIn":["1"],"sideOut":["2"],"theirChoke":"3"}],"tips":["t"],"sources":["s"],"updatedAt":4,"notesHash":"h","bigIdea":"b","lessons":[{"maxim":"m","card":"4","number":"n","numberLabel":"l","why":"w","show":"odds"}],"connections":[{"from":"5","to":"6"}],"checklist":["c"],"later":1}""",
            """{deckName:D,pitch:P,tips:null}""", """{"deckName":"D","pitch":" ","lines":[{"name":"L","steps":[]}]}""",
        )
        for ((i, t) in texts.withIndex()) cases += ParityCase("reader's guide $i", buildJsonObject { put("op", "guide"); put("text", opt(t)) }, ReaderGuide.read(t)?.let { g ->
            buildJsonObject { put("written", ReaderGuide.write(g)); put("cards", strs(g.cards())); put("empty", g.isEmpty) }
        } ?: JsonNull)
        val notes = listOf("", " a ", "a", "- Opens 74.2%\n- Bricks", "\u00e9 \ud83c\udccf", "x".repeat(500))
        cases += ParityCase("hashes", buildJsonObject { put("op", "hashes"); put("texts", strs(notes)) }, strs(notes.map { ReaderGuide.hashOf(it) }))
    }

    // ---- guide-home ------------------------------------------------------------------------------------------------------

    private fun home(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val sound = listOf(
            "", "a{}", "a{color:red}", "@media (min-width:1px){a{b:c}}", "@MEDIA x{}", "@supports(a:b){}", "@container x{}", "@mediax{}", "@import x;", "@keyframes a{}", "@font-face{}", "a{", "a}", "a{)}", "a[b=(c)]{}", "a[b=(c]){}",
            "a{content:\"}\"}", "a{content:'}'}", "a{content:\"'\"}", "a{content:\"x}", "a{content:\"x\ny\"}", "a{content:'\r'}", "a{content:'\u000c'}", "/* } */", "/*x*/*{}", "/* x", "/* @import */", "/ *", "a{}/**/b{}", "/*/", "/**/", "a{b:url(x)}", "a{b:URL (x)}", "a{b:\u017frc(x)}",
            "a{b:src(x)}", "a{b:image-set(x)}", "a{b:image(x)}", "a{b:paint(x)}", "a{b:expression(x)}", "a{b:curl (x)}", "</style>", "a\\b", "a\u0000", "\"@import\"", "@media\u00e9{}", "\"a\"@media{}", "@supports_x{}", "a{b:c}} {", "a{b:'\u0085'}",
        )
        for ((i, part) in sound.chunked(12).withIndex()) {
            cases += ParityCase("css $i", buildJsonObject { put("op", "problems"); put("homes", strs(part.map { GuideHome.write(GuideHome(css = it)) })) }, buildJsonArray { part.forEach { add(opt(GuideHome(css = it).problem())) } })
        }
        val elements = listOf(
            "words", "<p>x</p>", "<P>x</P>", "<p>x", "x</p>", "<p><b>x</p></b>", "<p class=\"a b\">x</p>", "<p class='a'>x</p>", "<p class=a>x</p>", "<p class=\"\">x</p>", "<p class = \"a\" >x</p >", "<p id=\"a\">x</p>", "<p class=\"a\" class=\"b\">x</p>",
            "<br>", "<br/>", "<br />", "<br class=\"a\"/>", "<p/>", "</br>", "<script>x</script>", "<a>x</a>", "<h1>x</h1>", "<h2>x</h2>", "<p", "<p<b>x</b>", "a > b", "a < b", "<p>a > b</p>", "<div>".repeat(32) + "</div>".repeat(32), "<div>".repeat(33) + "</div>".repeat(33), "<p>\u0000</p>", "<p\u00a0>x</p>", "<!-- x -->", "< p>x</p>", "<p class=\"\u00e9\">x</p>", "<dl><dt>a</dt><dd>b</dd></dl>",
        )
        for ((i, part) in elements.chunked(12).withIndex()) {
            cases += ParityCase("elements $i", buildJsonObject { put("op", "problems"); put("homes", strs(part.map { GuideHome.write(GuideHome(elements = it)) })) }, buildJsonArray { part.forEach { add(opt(GuideHome(elements = it).problem())) } })
        }
        val finishes = listOf(
            "{}", """{"depth":0}""", """{"depth":160}""", """{"depth":161}""", """{"depth":-1}""", """{"depth":"5"}""", """{"depth":5.0}""", """{"depth":1e1}""", """{"depth":null}""", """{"depth":true}""", """{"depth":[]}""", """{"other":"x"}""",
            """{"reflectionStrength":201,"depth":999}""", """{"roughness":4}""", """{"roughness":95}""", """{"lightingAngle":-180}""", """{"lightingAngle":181}""", """{"lightElevation":9}""", """{"response":240}""", """{"response":19}""",
            """{"x":"${"a".repeat(8184)}"}""", """{"x":"${"a".repeat(8185)}"}""", """{"x":"${"\u00e9".repeat(4093)}"}""",
        )
        cases += ParityCase("settings", buildJsonObject { put("op", "problems"); put("homes", strs(finishes.map { """{"finish":$it}""" })) }, buildJsonArray { finishes.forEach { add(opt(GuideHome.parse("""{"finish":$it}""")!!.problem())) } })
        val homes = listOf(
            GuideHome(), GuideHome(artwork = "other"), GuideHome(artwork = "none"), GuideHome(artwork = "custom"), GuideHome(artwork = "custom", component = " "), GuideHome(artwork = "custom", component = "x"),
            GuideHome(artwork = "custom", assetId = "a1".repeat(32)), GuideHome(assetId = "A1".repeat(32)), GuideHome(assetId = "a1"), GuideHome(assetId = "a1".repeat(32) + "\n"), GuideHome(desktopSize = "Large"), GuideHome(mobileSize = "huge"), GuideHome(mobileSize = "small", desktopSize = "medium"),
            GuideHome(css = "a".repeat(6000)), GuideHome(css = "a".repeat(6001)), GuideHome(elements = "a".repeat(3000)), GuideHome(elements = "a".repeat(3001)), GuideHome(elements = "\ud83c\udccf".repeat(1501)), GuideHome(component = "a".repeat(32768)), GuideHome(component = "\u00e9".repeat(16385)),
            GuideHome(artwork = "x", css = "a{", desktopSize = "x"), GuideHome(css = "a{", elements = "<p>"), GuideHome(elements = "<p>", finish = obj("""{"depth":999}""")),
        )
        cases += ParityCase("homes", buildJsonObject { put("op", "problems"); put("homes", strs(homes.map { GuideHome.write(it) })) }, buildJsonArray { homes.forEach { add(opt(it.problem())) } })
        val parsed = listOf(
            "{}", """{"later":1}""", """{"enabled":"true"}""", """{"enabled":null}""", """{"finish":null}""", """{"finish":[]}""", """{"finish":{"a":1.50,"b":1e2,"c":"x","a":2}}""", """{enabled:true}""", "[]", "", """{"css":5}""", """{"artwork":"none"} x""",
        )
        for ((i, t) in (parsed + ParityStir.documents("homes", parsed + homes.map { GuideHome.write(it) }.filter { it.length < 900 })).withIndex()) cases += ParityCase("parse $i", buildJsonObject { put("op", "parse"); put("text", t) }, GuideHome.parse(t)?.let { JsonPrimitive(GuideHome.write(it)) } ?: JsonNull)
        val base = """{"enabled":true,"artwork":"custom","finish":{"depth":1e1,"z":1.50},"component":"x"}"""
        val patches = listOf("{}", """{"artwork":"none"}""", """{"later":1}""", """{"finish":{"depth":2}}""", """{"finish":null}""", """{"css":"a\n\u0001","enabled":false}""", """{"enabled":"yes"}""", """{"mobileSize":null}""", """{"finish":{"depth":1e1}}""")
        for ((i, p) in patches.withIndex()) cases += ParityCase("patch $i", buildJsonObject { put("op", "patch"); put("home", base); put("fields", p) },
            GuideHome.patch(GuideHome.parse(base)!!, obj(p))?.let { buildJsonObject { put("home", GuideHome.write(it)); put("problem", opt(it.problem())) } } ?: JsonNull)
        cases += ParityCase("words", buildJsonObject { put("op", "words") }, buildJsonObject {
            put("artwork", strs(GuideHome.artworkChoices)); put("sizes", strs(GuideHome.sizes)); put("css", GuideHome.CSS_LIMIT); put("elements", GuideHome.ELEMENTS_LIMIT); put("tags", GuideHome.TAGS)
        })
        return ParityLane("guide-home", "com.kaiharimoto.mastertool.core.ai.report.book.GuideHome", cases)
    }
}

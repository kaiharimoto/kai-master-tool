package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFreshness
import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.BookUpgrade
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import com.kaiharimoto.mastertool.core.ai.report.book.WriteBrief
import com.kaiharimoto.mastertool.core.ai.report.book.guideNameKey
import com.kaiharimoto.mastertool.core.parity.ParityGuide.BLOCKS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.obj
import com.kaiharimoto.mastertool.core.parity.ParityGuide.one
import com.kaiharimoto.mastertool.core.parity.ParityGuide.opt
import com.kaiharimoto.mastertool.core.parity.ParityGuide.said
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import com.kaiharimoto.mastertool.core.parity.ParityGuide.thrown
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
 * R6.2, `guide-writer`: the book written a chapter at a time through `reader_guide`'s own path (`ReaderGuideTool`,
 * `BookWriter`), read in pages (`GuidePages`), told and undone (`BookReview`), judged against the deck as it is
 * (`BookFreshness`) and planned for the textbook's blocks (`BookUpgrade`). Where a chapter does not read, the answer holds
 * kotlinx's own message, and only what stands round it is written ([masked]).
 */
internal object ParityGuideWriter {
    fun lanes(): List<ParityLane> = listOf(writer())

    /** What a case is judged by: the deck's cards, its Extra Deck, the app's version, the prints. */
    class Setting(val deck: List<String>?, val extra: List<String>?, val version: String = "", val print: String = "print-2", val notes: String = "notes-2", val side: List<String>? = null) {
        fun json(): JsonObject = buildJsonObject {
            put("deck", deck?.let { strs(it) } ?: JsonNull); put("extra", extra?.let { strs(it) } ?: JsonNull); put("version", version); put("print", print); put("notes", notes); if (side != null) put("side", strs(side))
        }

        fun context() = BookWriter.Context(known = ::known, deck = deck, now = NOW, deckPrint = print, notesHash = notes, extra = extra, stats = { STATS[it] }, appVersion = version, sided = side?.let { s -> { out, into -> into.filter { it !in s }.map { "$it is not in the Side Deck" } + if (out.size == into.size) emptyList() else listOf("${out.size} go out") } })
    }

    private const val NOW = 1_760_000_000_000L

    fun known(name: String): String? = STATS.keys.firstOrNull { guideNameKey(it) == guideNameKey(name) }

    private val MAIN = List(3) { "Alpha Wisp" } + List(3) { "Bravo Wisp" } + "Charlie Imp" + List(2) { "Delta Ox" } + List(2) { "Echo Gem" } + List(3) { "Foxtrot Snare" } + "Golf Myth" + "Hotel Shade" + "Romeo's Keep"
    val full = Setting(MAIN, listOf("Lima Rank", "Mike Rank", "India Fused", "Kilo Fused"))
    private val bare = Setting(null, null, print = "", notes = "")

    private val DID_NOT_READ = listOf(
        "The chapter did not read: " to " Each block needs", "The block did not read: " to " It needs", "The section did not read: " to " It needs", "roles did not read: each is" to "\"\u2026\"}]}. ",
    )

    /** [message] with a decoder's own words, which no port has, taken out. */
    private fun masked(message: String): String {
        val (head, tail) = DID_NOT_READ.firstOrNull { message.startsWith(it.first) } ?: return message
        val at = message.indexOf(tail, head.length)
        return if (head.startsWith("roles")) message.substring(0, at + tail.length) else head + "?" + if (at < 0) "" else message.substring(at)
    }

    private fun compact(b: GuideBook): String = GuideBook.json.encodeToString(GuideBook.serializer(), b)

    private fun answer(r: BookWriter.Result, book: GuideBook): JsonObject = buildJsonObject {
        put("message", said(masked(r.message))); put("ok", r.ok); if (r.book != book) put("book", compact(r.book))
    }

    /** What was asked of [base], for the shaken ones. */
    private val asked = ArrayList<String>()

    /** [inputs] each run on [book]: one case. */
    private fun runs(cases: MutableList<ParityCase>, name: String, book: String, inputs: List<String>, setting: Setting = full, sources: List<String> = emptyList(), calculated: List<String> = emptyList(), heard: List<String> = emptyList()) {
        val b = GuideBook.read(book)!!
        if (book == base && !name.startsWith("shaken")) asked += inputs
        cases += ParityCase(name, buildJsonObject {
            put("op", "runs"); put("book", book); put("inputs", strs(inputs)); put("setting", setting.json()); put("sources", strs(sources)); put("calculated", strs(calculated)); put("heard", strs(heard)); put("stats", ParityGuide.statsJson())
        }, buildJsonArray { inputs.forEach { i -> add(thrown { answer(ReaderGuideTool.run(b, obj(i), setting.context(), { sources }, { calculated }, { heard }), b) }) } })
    }

    private val base = """{"title":"Made-up deck","subtitle":"Someone, Top 8","bigIdea":"Set and pass.","updatedAt":5,"notesHash":"notes-1","deckPrint":"print-1","readerTheme":"dark","writingStyle":" Plain <words>. ","keyTagline":{"template":"custom","text":"Wins","value":"9"},
        "roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3},{"card":"Bravo Wisp","copies":3}]},{"name":"Traps","cards":[{"card":"Foxtrot Snare","copies":3},{"card":"Papa Link","copies":1}]}],
        "cardAliases":{"wisp":"Alpha Wisp","shades":"Shade","lost":"A card nobody has"},"archetypes":{"Shade":"They hide."},
        "chapters":[
          {"id":"lessons","title":"Lessons","summary":"What decides games","part":"One","deckPrint":"print-1","notesHash":"notes-1","sections":[{"id":"lessons/a","title":"First","blocks":[
            {"type":"text","id":"lessons/a/1","text":"Open [[Alpha Wisp]] and it wins 61% of games when they cannot answer it at all. Then pass."},{"type":"lesson","id":"lessons/a/2","maxim":"Set and pass.","card":"Alpha Wisp"},{"type":"caption","id":"lessons/a/3","text":"A caption","ref":"fig"}]},
            {"id":"lessons/b","title":"Second","blocks":[{"type":"text","id":"lessons/b/1","text":"The board holds because they have no answer to it on the first turn. The board holds because they have no answer to it on the first turn."},{"type":"text","id":"lessons/b/2","text":"See [[#nowhere]]."}]}]},
          {"id":"lines","title":"Lines","summary":"Every line"},
          {"id":"why","title":"Why this deck is good","part":"Two","deckPrint":"print-2","sections":[{"id":"why/a","title":"The case","blocks":[{"type":"abstract","id":"why/a/1","text":"The case for it."},{"type":"choice","id":"why/a/2","card":"alpha wisp","copies":3,"why":"It starts.","count":"Three, since it is 40% better."},{"type":"objectives","id":"why/a/3","items":["Argue it"]}]}]},
          {"id":"swarm-progress","title":"Progress","sections":[{"title":"S","id":"swarm-progress/s","blocks":[{"type":"later","id":"p/1","x":1.50}]}]}]}"""

    private fun action(name: String, fields: String = ""): String = """{"action":"$name"${if (fields.isEmpty()) "" else ",$fields"}}"""

    private fun chapter(blocks: String, title: String = "Lines", more: String = ""): String = """"chapter":{"title":"$title",$more"sections":[{"title":"S","blocks":[$blocks]}]}"""

    private fun writes(cases: MutableList<ParityCase>) {
        runs(cases, "the outline", base, listOf(action("outline"), action("outline", "\"for\":\"names\""), action("outline", "\"for\":\"writing_style\""), action("outline", "\"for\":\"names\",\"from\":5"), action("read_home"), action("facts"), action("nothing"), "{}", action("remove_chapter", "\"id\":\"lines\""), action("remove_chapter", "\"id\":\"LESSONS\""), action("remove_chapter", "\"id\":\"x\""), action("remove_chapter"), """{"action":"facts","methodology":"x"}""", """{"action":"facts","reviewScope":null}""", """{"action":["facts"]}"""))
        runs(cases, "the outline of a book with nothing", """{"title":"T"}""", listOf(action("outline"), action("facts"), action("remove_chapter", "\"id\":\"x\"")), bare)
        runs(cases, "the outline of a book with nothing on a deck", """{"title":"T"}""", listOf(action("outline"), action("facts")))
        runs(cases, "facts by the roles", base, listOf(action("facts")), bare)
        val roles = """"roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3}]},{"name":"Boss","cards":[{"card":"Golf Myth","copies":1}]}]"""
        runs(cases, "facts with others", """{"title":"T",$roles}""", listOf(action("facts")))
        runs(cases, "an outline set", base, listOf(
            action("set_outline"), action("set_outline", "\"chapters\":[]"), action("set_outline", "\"chapters\":[{\"title\":\"New one\",\"summary\":\"s\",\"part\":\" P \"},{\"title\":\"LINES\"},{\"id\":\"lessons\",\"title\":\"The lessons\",\"summary\":\" \",\"part\":\"\"},{\"summary\":\"no title\"},{\"title\":\" \"}]"),
            action("set_outline", "\"chapters\":[{\"title\":\"A\"},{\"title\":\"A\"},{\"title\":null},{\"id\":\"why\",\"title\":\"why\"}]"), action("set_outline", "\"chapters\":[{\"title\":[]}]"), action("set_outline", "\"chapters\":[{\"title\":\"A\",\"summary\":{}}]"), action("set_outline", "\"chapters\":{\"title\":7,\"id\":3}"), action("set_outline", "\"chapters\":[{\"title\":\"Lines\",\"part\":[]}]"),
        ))
        // The front.
        runs(cases, "a front set", base, listOf(
            action("set_front"), action("set_front", "\"title\":\" \",\"subtitle\":\"\",\"big_idea\":null"), action("set_front", "\"title\":\"New\",\"subtitle\":\"s\",\"big_idea\":\"b\""), action("set_front", "\"title\":[]"),
            action("set_front", "\"reset_home\":true"), action("set_front", "\"reset_home\":\"yes\",\"home\":{}"), action("set_front", "\"reset_home\":false,\"home\":{\"artwork\":\"none\"}"), action("set_front", "\"home\":[]"), action("set_front", "\"home\":{\"later\":1}"), action("set_front", "\"home\":{\"artwork\":\"custom\"}"),
            action("set_front", "\"key_tagline\":{}"), action("set_front", "\"key_tagline\":null"), action("set_front", "\"key_tagline\":{\"template\":\"deck_size\",\"later\":1}"), action("set_front", "\"key_tagline\":{\"template\":null}"), action("set_front", "\"key_tagline\":{\"template\":\"other\"}"),
            action("set_front", "\"reader_theme\":\"light\""), action("set_front", "\"reader_theme\":\"\""), action("set_front", "\"reader_theme\":\"pink\""), action("set_front", "\"reader_theme\":null"),
            action("set_front", "\"writing_style\":\"  Plain <words>.\""), action("set_front", "\"writing_style\":\"New\""), action("set_front", "\"writing_style\":\"\""), action("set_front", "\"writing_style\":5"), action("set_front", "\"writing_style\":\" Plain <words>. \",\"title\":\"Made-up deck\""),
            action("set_front", roles), action("set_front", "\"roles\":[{\"name\":\"A\",\"cards\":[{\"card\":\"ALPHA WISP\"},{\"card\":\"Nobody\"},{\"card\":\"Nothing\"}]}]"), action("set_front", "\"roles\":[{\"name\":\"A\",\"cards\":[{\"card\":\"ALPHA WISP\"}]}]"), action("set_front", "\"roles\":[]"), action("set_front", "\"roles\":[{\"cards\":[]}]"), action("set_front", "\"roles\":\"x\""),
        ))
        runs(cases, "names set", base, listOf(
            """"card_aliases":{"imp":"charlie imp","Wisp":null}""", """"card_aliases":{"WISP":"Bravo Wisp"}""", """"card_aliases":{"keep":"romeo\u2019s keep"}""", """"card_aliases":{"a":"Shade","b":"shade"}""", """"card_aliases":{"Shade":"Alpha Wisp"}""", """"card_aliases":{"x":"Nobody"}""", """"card_aliases":[]""", """"card_aliases":null""",
            """"card_aliases":{"a":5}""", """"card_aliases":{"a":" "}""", """"card_aliases":{" a ":" Alpha Wisp "}""", """"card_aliases":{"a":"Alpha Wisp","A":"Alpha Wisp"}""", """"card_aliases":{"#a":"Alpha Wisp"}""", """"card_aliases":{"^a":"Alpha Wisp"}""", """"card_aliases":{"!!":"Alpha Wisp"}""", """"card_aliases":{"a\nb":"Alpha Wisp"}""", """"card_aliases":{"[[a":"Alpha Wisp"}""", """"card_aliases":{"a]]":"Alpha Wisp"}""",
            """"card_aliases":{"Bravo Wisp":"Bravo Wisp"}""", """"card_aliases":{"bravo wisp":"Alpha Wisp"}""", """"archetypes":{"Shade":null}""", """"archetypes":{"Shade":null},"card_aliases":{"shades":null}""", """"archetypes":{"SHADE":"Louder."}""", """"archetypes":{"Alpha Wisp":"x"}""", """"archetypes":{"Alpha Wisp":"Alpha Wisp"}""", """"archetypes":{"Wisp":"x"}""", """"archetypes":{"Imp":"They run."},"card_aliases":{"imps":"IMP"}""",
            """"card_aliases":{"lost":"Another nobody has"}""", """"card_aliases":{"lost":"A card nobody has"}""",
        ).map { action("set_front", it) })
        // A chapter written, over a planned one, over a written one with its base, or new.
        val held = GuideBook.read(base)!!.chapters
        val lessons = GuidePages.stamp(held[0])
        val whole = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), held[0])
        val good = """{"type":"text","text":"Open [[alpha wisp]]."},{"type":"lesson","maxim":"m","card":"ALPHA WISP"},{"type":"odds","rows":[{"label":"l","cards":["bravo wisp"]}]},{"type":"engine","edges":[{"from":"alpha wisp","to":"bravo wisp"}]},{"type":"line","line":{"name":"L","steps":[{"card":"alpha wisp","action":"a","stoppedBy":["delta ox"]}],"endBoard":["india fused"],"endSet":["foxtrot snare"]}},{"type":"lanes","line":{"name":"L","steps":[{"card":"alpha wisp","action":"a"}]}},{"type":"board","up":["alpha wisp"],"down":["foxtrot snare"]},{"type":"ledger","side":{"matchup":"m","sideIn":["delta ox"],"sideOut":["echo gem"],"theirChoke":"hotel shade"}},{"type":"hands","hands":[{"cards":["alpha wisp"]}]},{"type":"cards","cards":[{"card":"alpha wisp"}]},{"type":"callout","text":"t","card":"alpha wisp"},{"type":"chart","cards":["alpha wisp"]},{"type":"worked","compute":"both","cards":["alpha wisp"],"otherCards":["bravo wisp"]},{"type":"choice","card":"alpha wisp","copies":3,"why":"It starts the plays.","count":"Two would miss it too often to matter.","instead":["hotel shade"]},{"type":"lookup","of":"cannons","cards":["alpha wisp"]},{"type":"stepper","of":"small-world","position":{"you":{"monsters":["alpha wisp"],"spells":["echo gem"]}},"target":"golf myth","frames":[{"you":{"monsters":["alpha wisp"]},"them":{"spells":["echo gem"]},"cards":["india fused"],"lit":["lima rank"]}]}"""
        runs(cases, "chapters written", base, listOf(
            chapter(good), chapter(good, "New one"), chapter(good, "New one", """"id":"lines","part":" Three ","deckPrint":"mine","notesHash":"mine","summary":"s","""), chapter("""{"type":"text","text":"x"}""", "LESSONS"), chapter("""{"type":"text","text":"x"}""", "LESSONS") + ",\"base\":\"$lessons\"", chapter("""{"type":"text","text":"x"}""", "Lessons") + ",\"base\":\" $lessons \"", chapter("""{"type":"text","text":"x"}""", "Lessons") + ",\"base\":\"0000\"", chapter("""{"type":"text","text":"x"}""", "Another", "\"id\":\"lessons\",") + ",\"base\":\" \"",
            // One rewritten that says twice what it already did, and one named by its title, whose id is its own.
            "\"chapter\":$whole,\"base\":\"$lessons\"", "\"chapter\":${whole.replace("[[#nowhere]]", "that")},\"base\":\"$lessons\"", chapter("""{"type":"text","text":"x"}""", "Why this deck is good") + ",\"base\":\"${GuidePages.stamp(held[2])}\"",
            "\"chapter\":\"x\"", "\"chapter\":{}", "\"chapter\":{\"title\":\"T\"}", "\"chapter\":{\"title\":\"T\",\"sections\":[{\"title\":\"S\"}]}", "\"chapter\":{\"title\":[]}", "\"chapter\":{\"title\":\"T\",\"sections\":5}", "\"base\":\"x\"",
            chapter("""{"type":"text","text":"It opens 61% of the time."}"""), chapter("""{"type":"text","text":"It wins 61% of games."}""", "Lessons") + ",\"base\":\"$lessons\"", chapter("""{"type":"text","text":"It opens 12.5% and 1 in 3 and 12.5%."}"""), chapter("""{"type":"text","text":"It opens 12.5% (estimate)."}"""), chapter("""{"type":"text","text":"It opens 77% of hands."}"""), chapter("""{"type":"text","text":"It is 0.42 likely."}"""),
        ).map { action("write_chapter", it) }, sources = listOf("Opened: 77.0%"), calculated = listOf("0.42"))
        val marked = """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"id":"a/s","title":"S","blocks":[{"type":"text","id":"a/s/1","text":"It wins 57% (estimate)."},{"type":"text","id":"a/s/2","text":"They say 58% (per Ann)."},{"type":"text","id":"a/s/3","text":"It opens 59%."}]}]}]}"""
        runs(cases, "whose number it is", marked, listOf("It wins 57%.", "It wins 57% (estimate).", "They say 58%.", "They say 58% (per Ann).", "It opens 59%.", "A page says 61%.", "A page says 61% (per the page).", "A page says 62% (per the page).", "It wins 57 percent.").map { action("replace_block", """"id":"a","block":"a/s/3","with":{"type":"text","text":"$it"}""") }, heard = listOf("61%"))
        for (v in listOf("1.2.14", "1.2.15", "1.3.99", "1.4.91", "v1.4.92", "2.0.0", "1.5.0", "1.2", "source", "0.4.92")) runs(cases, "a build of $v", base, listOf(chapter(good), chapter("""{"type":"text","text":"x"}""")).map { action("write_chapter", it) } + action("replace_block", """"id":"why","block":"why/a/1","with":{"type":"text","text":"x"}"""), Setting(MAIN, full.extra, v))
        runs(cases, "a build past an Int", base, listOf(action("write_chapter", chapter("""{"type":"text","text":"x"}"""))), Setting(MAIN, full.extra, "1.99999999999.1"))
    }

    /** Blocks each wrong in a way of its own, and some that are right. */
    private val judged: List<String> = listOf(
        """{"type":"line","line":{"name":"L","steps":[{"card":" ","action":"a"},{"card":"Alpha Wisp","action":"b"},{"card":"","action":"c"}]}}""", """{"type":"lanes","line":{"name":"L","steps":[]}}""", """{"type":"table","header":[],"rows":[]}""", """{"type":"odds","rows":[]}""", """{"type":"odds","rows":[{"label":"a","role":"R"},{"label":"b"}]}""",
        """{"type":"later"}""", """{"type":"text"}""", """{"id":"x"}""", """{"type":"cards","cards":[{"card":"Nobody"},{"card":"Alpha Wisp"},{"card":"Nobody"},{"card":" "},{"card":"Nothing"}]}""",
        """{"type":"chart","kind":"pie"}""", """{"type":"chart"}""", """{"type":"chart","kind":"hand","role":"R"}""", """{"type":"chart","cards":["alpha wisp"],"to":4}""", """{"type":"chart","cards":["alpha wisp","ALPHA WISP","Charlie Imp"],"from":8,"to":2}""", """{"type":"chart","cards":["Alpha Wisp","Charlie Imp","Delta Ox"],"to":6}""", """{"type":"chart","cards":["Foxtrot Snare"],"from":1}""", """{"type":"chart","cards":["Alpha Wisp"],"role":"R","to":9}""", """{"type":"chart","kind":"hand","cards":["Alpha Wisp"],"to":9}""",
        """{"type":"chart","kind":"bars"}""", """{"type":"chart","kind":"bars","source":"s","bars":[{"label":"a","value":101}]}""", """{"type":"chart","kind":"bars","source":"s","unit":"share","bars":[{"label":"a","value":0.5,"low":-0.1}]}""", """{"type":"chart","kind":"bars","source":"s","unit":"share","bars":[{"label":"a","value":1.01}]}""", """{"type":"chart","kind":"bars","source":"s","unit":" % ","bars":[{"label":"a","value":0,"high":100}]}""", """{"type":"chart","kind":"bars","source":"s","bars":[${List(13) { "{\"label\":\"a\",\"value\":0}" }.joinToString(",")}]}""",
        """{"type":"chart","kind":"line","source":"s"}""", """{"type":"chart","kind":"line","source":"s","series":[{"name":"a"}]}""", """{"type":"chart","kind":"line","source":"s","series":[${List(5) { "{\"name\":\"a\",\"points\":[[1,2]]}" }.joinToString(",")}]}""", """{"type":"chart","kind":"line","source":"s","series":[{"name":"a","points":[${List(13) { "[1,2]" }.joinToString(",")}]}]}""", """{"type":"chart","kind":"line","source":" ","series":[{"name":"a","points":[[1],[1,2,3],[5,-1]]}]}""",
        """{"type":"formula","math":" "}""", """{"type":"formula","math":"frac(1"}""", """{"type":"formula","math":"x"}""", """{"type":"worked","compute":"most"}""", """{"type":"worked","compute":"both","role":"R","hand":11}""", """{"type":"worked","compute":"both","role":"R","other":"S","hand":0}""", """{"type":"worked","compute":"none","role":"R","hand":10}""", """{"type":"worked"}""", """{"type":"worked","steps":[{"math":"a)"},{"math":" "}],"result":{"value":"v"}}""",
        """{"type":"matrix"}""", """{"type":"matrix","rows":{"heads":["a","b"]},"cols":{"heads":["1","2","3","4","5","6"]},"cells":[["x"]]}""", """{"type":"matrix","rows":{"heads":["a"]},"cols":{"heads":["1"]},"cells":[["x"]]}""", """{"type":"matrix","rows":{"heads":["a"]},"cols":{"heads":["1"]},"cells":[["x"],["y"]]}""",
        """{"type":"lookup","of":"other"}""", """{"type":"lookup","of":"small-world"}""", """{"type":"lookup","of":"small-world","cards":["golf myth","hotel shade","Charlie Imp"]}""", """{"type":"lookup","of":"cannons"}""", """{"type":"lookup","of":"cannons","from":40}""", """{"type":"lookup","of":"cannons","from":14,"to":15}""",
        """{"type":"stepper"}""", """{"type":"stepper","frames":[${List(13) { "{\"math\":\"x\\n \\na)\"}" }.joinToString(",")}]}""", """{"type":"stepper","of":"other"}""", """{"type":"stepper","of":"cannons"}""", """{"type":"stepper","of":"cannons","position":{"you":{"hand":5,"spells":["Echo Gem"]},"them":{"hand":7}},"target":"Golf Myth"}""", """{"type":"stepper","of":"cannons","position":{"you":{"hand":5},"them":{"hand":5}},"target":"Papa Link"}""", """{"type":"stepper","of":"cannons","position":{"you":{"hand":13}},"target":"Echo Gem"}""", """{"type":"stepper","of":"small-world","position":{}}""", """{"type":"stepper","of":"cannons","position":{"you":{"hand":13}},"equation":"gone"}""",
        """{"type":"claim","claim":""}""", """{"type":"claim","claim":"The deck wins the long games by drawing more cards than they can answer in time","kind":"Strength","mechanism":"It just does","evidence":"It simply is so","consequence":"The deck wins the long games by drawing more cards"}""", """{"type":"claim","claim":"c","kind":"boast","mechanism":"You Set it","evidence":"in two of the games","consequence":"x"}""", """{"type":"claim","claim":"c","mechanism":"with 3 cards","evidence":"it says \u201cadd one card\u201d here","consequence":"x"}""", """{"type":"claim","claim":"c","mechanism":"[[Alpha Wisp]]","evidence":"a \"short\" one","consequence":"x"}""", """{"type":"claim","claim":"c","mechanism":"[[Alpha Wisp]]","evidence":"half; the rest","consequence":"x"}""", """{"type":"claim","claim":"a b c d","mechanism":"a b c d 1","evidence":"thirds.","consequence":"a b"}""",
        """{"type":"claim","claim":"alpha bravo","mechanism":"alpha bravo 1","evidence":"alpha bravo 2","consequence":"alpha bravo charlie"}""", """{"type":"claim","claim":"alpha bravo charlie delta echo","mechanism":"alpha bravo charlie delta 1","evidence":"alpha bravo charlie nine","consequence":"alpha, bravo, charlie, delta, golf"}""",
        """{"type":"choice","card":""}""", """{"type":"choice","card":"Alpha Wisp","copies":2,"why":"It opens every hand we keep","count":"It opens every hand"}""", """{"type":"choice","card":"alpha wisp","copies":3,"why":"w","count":""}""", """{"type":"choice","card":"India Fused","copies":2,"why":"w","count":"c"}""", """{"type":"choice","card":"Delta Ox","why":"w","count":"c"}""",
        """{"type":"abstract","text":" "}""", """{"type":"objectives","items":[]}""", """{"type":"term","term":"a","definition":" "}""", """{"type":"term","term":" ","definition":"a"}""", """{"type":"caption","text":""}""", """{"type":"note","text":""}""", """{"type":"visual","of":"other","for":"gone","targets":[0,1,13,14]}""", """{"type":"visual","of":"cannons.panels"}""", """{"type":"text","id":"here","text":"x"},{"type":"visual","of":"cannons.panels","for":"here"}""",
        """{"type":"text","text":"[[#gone]] [[^gone]] [[#gone]] [[# lessons ]] [[#fig]]"}""", """{"type":"note","text":"n","ref":"n"},{"type":"text","text":"[[^n]] [[#n]]"}""", """{"type":"text","text":"[[#why/a]] [[#lines]]"}""",
        """{"type":"text","text":"One two three four five six seven eight. And one TWO three, four five six seven eight nine!"}""", """{"type":"text","text":"One two three four five six seven. One two three four five six seven."}""", """{"type":"callout","text":"The same eight words said here and again below."},{"type":"abstract","text":"The same **eight** words said here and again below."}""", """{"type":"caption","text":"The same eight words said here and again below."},{"type":"abstract","text":"The same eight words said here and again below."}""",
    )

    private fun checks(cases: MutableList<ParityCase>) {
        for ((si, s) in listOf(full, bare, Setting(MAIN, listOf("Lima Rank", "Lima Rank")), Setting(MAIN, listOf("Lima Rank"))).withIndex()) {
            val some = if (si == 0) judged else judged.filter { "lookup" in it || "stepper" in it || "\"choice\"" in it }
            for ((i, part) in some.chunked(12).withIndex()) runs(cases, "judged $si $i", """{"title":"T","chapters":[{"id":"lines","title":"Lines"},{"id":"lessons","title":"L"},{"id":"why","title":"W","sections":[{"id":"why/a","title":"Case","blocks":[{"type":"caption","text":"c","ref":"fig"}]}]}]}""", part.map { action("write_chapter", chapter(it)) }, s, calculated = listOf("60", "0.6", "101% 50% 10% 2% 1%"))
        }
        val words = "one two three four five six seven eight nine ten eleven twelve twenty forty sixty half third thirds quarter quarters twice thirteen".split(' ')
        runs(cases, "evidence counted in words", """{"title":"T"}""", words.map { w -> action("write_chapter", chapter("""{"type":"claim","claim":"c","mechanism":"[[Alpha Wisp]]","evidence":"$w","consequence":"x"}""")) })
        val texts = BLOCKS + judged.filter { "chart" in it && "}," !in it } + listOf(""""just words 5%"""", "[1,\"a\",null]", """{"type":"chart","kind":"bars","unit":"share","bars":[{"label":"b","value":0.125,"low":1,"high":0.07}]}""", """{"type":"chart","kind":"line","series":[{"name":"s","points":[[1,12.5],[2],[3,40]]}]}""", """{"a":{"type":"chart","kind":"bars"}}""", """{"type":5}""")
        cases += ParityCase("number texts", buildJsonObject { put("op", "numberTexts"); put("texts", strs(texts)) }, buildJsonArray { texts.forEach { add(strs(BookWriter.numberTexts(Json.parseToJsonElement(it)))) }; add(strs(BookWriter.numberTexts(null))) })
        cases += ParityCase("the tool's words", buildJsonObject { put("op", "toolWords") }, buildJsonObject {
            put("actions", strs(ReaderGuideTool.ACTIONS)); put("writes", strs(ReaderGuideTool.WRITES)); put("refusal", ReaderGuideTool.numbersRefusal(listOf("5%", "1 in 4", "5%")))
        })
    }

    private fun edits(cases: MutableList<ParityCase>) {
        val b = GuideBook.read(base)!!
        val stamp = GuidePages.stamp(b.chapters[0])
        fun block(id: String, block: String, with: String) = action("replace_block", """"id":"$id","block":"$block","with":$with""")
        runs(cases, "blocks replaced", base, listOf(
            block("lessons", "lessons/a/1", """{"type":"text","text":"Better words."}"""), block("LESSONS", "lessons/a/2", """{"type":"lesson","maxim":"m","card":"bravo wisp","id":"other"}"""), block("gone", "x", "{}"), block("lessons", "gone", """{"type":"text","text":"x"}"""), block("lessons", "lessons/a/1", """{"type":"text"}"""), block("lessons", "lessons/a/1", """{"type":"later"}"""), block("lessons", "lessons/a/1", """{"type":"unknown","json":{"type":"old","id":"q"}}"""),
            block("lessons", "lessons/a/1", "\"x\""), block("lessons", "lessons/a/1", """{"type":"formula","math":""}"""), block("lessons", "lessons/a/1", """{"type":"text","text":"It wins 61%, not 62%."}"""), block("lessons", "lessons/a/1", """{"type":"text","text":"It wins 61%."}"""), action("replace_block", "\"id\":\"lessons\""), action("replace_block"), block("lines", "x", """{"type":"text","text":"x"}"""), block("why", "why/a/3", """{"type":"caption","text":"40% of it"}"""), block("swarm-progress", "p/1", """{"type":"text","text":"x"}"""),
        ))
        // A number nothing but the chapter it replaces carries.
        val numbered = """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"title":"S","blocks":[{"type":"text","text":"It wins 83.7%.","id":"d"},{"type":"text","text":"x","id":"e"}]}]}]}"""
        val read = GuidePages.stamp(GuideBook.read(numbered)!!.chapters[0])
        runs(cases, "a number the chapter carries", numbered, listOf(
            block("a", "d", """{"type":"text","text":"Of games, 83.7% are won."}"""), block("a", "e", """{"type":"text","text":"It wins 83.7%."}"""), block("a", "e", """{"type":"text","text":"It wins 83.8%."}"""),
            action("add_section", """"id":"a","base":"$read","section":{"title":"N","blocks":[{"type":"text","text":"Won: 83.7%."}]}"""), action("write_chapter", chapter("""{"type":"text","text":"Won: 83.7%."}""", "A") + ",\"base\":\"$read\""),
        ), bare)
        runs(cases, "a block used twice", """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"title":"S","blocks":[{"type":"text","text":"1","id":"d"},{"type":"text","text":"2","id":"d"}]}]}]}""", listOf(block("a", "d", """{"type":"text","text":"x"}""")))
        fun section(more: String, title: String = "Third", blocks: String = """{"type":"text","text":"New words.","id":"lessons/a/1"}""") = action("add_section", """"id":"lessons",$more"section":{"title":"$title","id":"mine","blocks":[$blocks]}""")
        val ok = """"base":"$stamp","""
        runs(cases, "sections added", base, listOf(
            section(ok), section(""), section("\"base\":\"x\","), section(ok + "\"after\":\"lessons/a\","), section(ok + "\"after\":\" second \","), section(ok + "\"after\":\"gone\","), section(ok + "\"after\":\" \","), section(ok, "FIRST"), section(ok, " "), section(ok, "?!"), section(ok, "a"), section(ok, "Third", ""),
            section(ok, "Third", """{"type":"text","text":"Again: the board holds because they have no answer to it on the first turn."}"""), section(ok, "Third", """{"type":"text","text":"[[#gone]] [[#nowhere]]"}"""), section(ok, "Third", """{"type":"cards","cards":[{"card":"Nobody"}]}"""), section(ok, "Third", """{"type":"text","text":"It wins 61%."}"""), section(ok, "Third", """{"type":"text","text":"It wins 63%."}"""),
            action("add_section", "\"id\":\"lines\",\"section\":{\"title\":\"x\"}"), action("add_section", "\"id\":\"gone\",\"section\":{\"title\":\"x\"}"), action("add_section", "\"id\":\"lessons\",\"base\":\"$stamp\""), action("add_section", "\"id\":\"lessons\",\"base\":\"$stamp\",\"section\":{\"blocks\":[]}"),
        ))
        // Siding judged on the guide's deck (B1391), all of a chapter written and only what is new of one that stands.
        fun ledger(into: String, out: String = "\"Alpha Wisp\"", matchup: String = "Herons") = """{"type":"ledger","side":{"matchup":"$matchup","sideIn":[$into],"sideOut":[$out],"plan":"p"}}"""
        val old = """{"type":"ledger","id":"sides/a/1","side":{"matchup":"Herons","sideIn":["Bravo Wisp"],"sideOut":[],"plan":"p"}}"""
        val sides = """{"title":"T","chapters":[{"id":"sides","title":"Sides","sections":[{"id":"sides/a","title":"A","blocks":[$old,{"type":"text","text":"x","id":"sides/a/2"}]}]}]}"""
        val sidesRead = GuidePages.stamp(GuideBook.read(sides)!!.chapters[0])
        val besides = listOf("\"Delta Ox\"", "\"Bravo Wisp\"", "", "\"Delta Ox\",\"Bravo Wisp\"", "\"Nobody\"", "\" \"").map { ledger(it) } + ledger("\"Bravo Wisp\"", matchup = " ")
        for (side in listOf(listOf("Delta Ox"), null)) runs(cases, "siding${if (side == null) " unjudged" else ""}", sides, besides.map { action("write_chapter", chapter(it, "New")) } + listOf(
            block("sides", "sides/a/2", """{"type":"text","text":"y"}"""), block("sides", "sides/a/1", old), block("sides", "sides/a/1", ledger("\"Bravo Wisp\"")), block("sides", "sides/a/1", ledger("\"Delta Ox\"")), block("sides", "sides/a/2", ledger("")),
            action("add_section", """"id":"sides","base":"$sidesRead","section":{"title":"B","blocks":[{"type":"text","text":"y"}]}"""), action("add_section", """"id":"sides","base":"$sidesRead","section":{"title":"B","blocks":[${ledger("\"Bravo Wisp\"")}]}"""), action("write_chapter", chapter(old, "Sides") + ",\"base\":\"$sidesRead\""),
        ), Setting(MAIN, full.extra, side = side))
        // Ids already taken: a new section's id steps past them.
        val crowded = """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"id":"a/new","title":"One","blocks":[{"type":"text","text":"x","id":"a/new-2/1"}]}]}]}"""
        val at = GuidePages.stamp(GuideBook.read(crowded)!!.chapters[0])
        runs(cases, "a crowded chapter", crowded, listOf(action("add_section", "\"id\":\"a\",\"base\":\"$at\",\"section\":{\"title\":\"New\",\"blocks\":[{\"type\":\"text\",\"text\":\"y\"}]}")))
        // One chapter given another's title (B893).
        val two = """{"title":"T","chapters":[{"id":"a","title":"First","sections":[{"title":"S","blocks":[{"type":"text","text":"One.","id":"d"}]}]},{"id":"b","title":"Second","sections":[{"title":"S","blocks":[{"type":"text","text":"Two.","id":"e"}]}]}]}"""
        val (first, second) = GuideBook.read(two)!!.chapters.map(GuidePages::stamp)
        fun over(id: String, title: String, more: String) = action("write_chapter", """"chapter":{"id":"$id","title":"$title","sections":[{"title":"S","blocks":[{"type":"text","text":"New."}]}]}$more""")
        runs(cases, "a title another chapter has", two, listOf(
            over("b", "first", ",\"base\":\"$second\""), over("b", "First", ""), over("b", "Third", ",\"base\":\"$second\""), over("", "Second", ",\"base\":\"$second\""),
            action("set_outline", """"chapters":[{"id":"b","title":"First"}]"""), action("set_outline", """"chapters":[{"id":"b","title":"First"},{"id":"a","title":"Second"}]"""), action("set_outline", """"chapters":[{"title":"second"}]"""),
        ))
        val lines = two.replace("\"id\":\"b\"", "\"id\":\"lines\"")
        runs(cases, "a title that is another chapter's id", lines, listOf(
            over("a", "Lines", ",\"base\":\"$first\""), over("a", " second ", ",\"base\":\"$first\""), over("a", " Third ", ",\"base\":\"$first\""), over("", "LINES", ""), over("", " first ", ",\"base\":\"$first\""),
            action("remove_chapter", "\"id\":\"lines\""), action("remove_chapter", "\"id\":\" Second \""), action("remove_chapter", "\"id\":\"  \""),
        ))
        val twins = lines.replace("\"title\":\"First\"", "\"title\":\"Lines\"").replace("\"title\":\"Second\"", "\"title\":\"Lines\"")
        val twin = GuidePages.stamp(GuideBook.read(twins)!!.chapters[1])
        val sees = over("lines", "Lines", ",\"base\":\"$twin\"").replace("New.", "See [[#a]].")
        runs(cases, "two chapters of one title already", twins, listOf(over("lines", "Lines", ",\"base\":\"$twin\""), sees, action("remove_chapter", "\"id\":\"lines\""), action("remove_chapter", "\"id\":\"LINES\"")))
        // The prose pass.
        fun prose(chapter: String, more: String = ",\"base\":\"$stamp\"") = action("revise_prose", "\"chapter\":$chapter$more")
        val whole = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), b.chapters[0])
        runs(cases, "prose revised", base, listOf(
            prose(whole), prose(whole, ""), prose(whole.replace("Then pass.", "And then you pass.").replace("\"Lessons\"", "\"LESSONS\"").replace("\"First\"", "\"The first\"")), prose(whole.replace("61%", "62%")), prose(whole.replace("Then pass.", "Then pass. The board holds because they have no answer to it on the first turn.")), prose("{\"id\":\"lines\",\"title\":\"Lines\"}"), prose("{\"title\":\"Gone\"}"), prose("5"), prose("{\"title\":\"Lessons\",\"sections\":{}}"), prose("{\"sections\":[]}"),
        ))
    }

    private fun pages(cases: MutableList<ParityCase>) {
        val long = (1..40).joinToString(",") { """{"type":"text","id":"b$it","text":"${"word \\\"$it\\\" ".repeat(60 + it * 3)}"}""" }
        val many = (1..90).joinToString(",") { """{"id":"s$it","title":"Section $it","blocks":[{"type":"text","id":"s$it/1","text":"${"x".repeat(120)}"}]}""" }
        val huge = """{"type":"text","id":"h","text":"${"y".repeat(13_000)}"}"""
        val books = listOf(
            "base" to base,
            "long" to """{"title":"T","writingStyle":"${"style ".repeat(300)}","chapters":[{"id":"c","title":"C","part":"P","summary":"s","sections":[{"id":"a","title":"A","blocks":[$long]},{"id":"","title":"A","blocks":[{"type":"cells","overview":true,"captions":{"Side Deck":"Words"}},{"type":"cells","layout":"fitted"},{"type":"cells"}]},{"id":"a","title":"Again","blocks":[{"type":"text","text":"x"}]}]}]}""",
            "many" to """{"title":"T","chapters":[{"id":"c","title":"C","sections":[$many]}]}""", "huge" to """{"title":"T","chapters":[{"id":"c","title":"C","sections":[{"title":"A","blocks":[$huge,$huge,{"type":"text","text":"end","id":"e"}]}]}]}""", "empty" to """{"title":"T","chapters":[{"id":"c","title":"C","summary":"s"}]}""", "full" to """{"title":"T","chapters":[{"id":"c","title":"C","sections":[{"id":"a","title":"A","blocks":[{"type":"text","id":"f","text":"${"z".repeat(11_000)}"}]}]}]}""",
            "every kind" to one(BLOCKS),
        )
        for ((name, text) in books) {
            val book = GuideBook.read(text)!!
            val c = book.chapters[0]
            val froms = buildList { var f: Int? = 0; while (f != null && size < 9) { add(f); f = GuidePages.json(c, f).next } } + listOf(-1, 3, 999)
            fun page(p: GuidePages.Page) = buildJsonObject { put("text", if (p.text.length > 2500) buildJsonObject { put("sha256", ParityJson.sha256(p.text.encodeToByteArray())); put("units", p.text.length) } else said(p.text)); put("from", p.from); put("next", p.next?.let { JsonPrimitive(it) } ?: JsonNull); put("total", p.total) }
            cases += ParityCase("pages of $name", buildJsonObject { put("op", "pages"); put("book", text); put("froms", buildJsonArray { froms.forEach { add(JsonPrimitive(it)) } }) }, buildJsonObject {
                put("stamp", GuidePages.stamp(c)); put("json", buildJsonArray { froms.forEach { add(page(GuidePages.json(c, it))) } }); put("reserved", buildJsonArray { froms.forEach { add(page(GuidePages.json(c, it, 5000))) } }); put("text", buildJsonArray { froms.forEach { add(page(GuidePages.text(c, it))) } }); put("outline", GuidePages.outline(book))
            })
            runs(cases, "read $name", text, listOf(action("read_chapter", "\"id\":\"${c.id}\"").let { if (name in setOf("base", "empty", "every kind")) it else action("facts") }, action("read_chapter", "\"id\":\"gone\""), action("read_chapter", "\"id\":\"${c.title.lowercase()}\",\"for\":\"prose\",\"from\":${froms.dropLast(3).last()}")).let { if (name == "every kind") it.take(2) else it }, bare)
        }
        val pair = "\ud83c\udccf"
        val names = (1..400).joinToString(",") { "\"name $it $pair\":\"Alpha Wisp <$it>\"" }
        val big = """{"title":"T","cardAliases":{$names},"home":{"css":"${"a{b:c}".repeat(990)}","elements":"${"<p>x</p>".repeat(300)}","component":"${"<b>\\\"".repeat(900)}"},"writingStyle":"x${(pair + "<\\\"\\u0001").repeat(2500)}"}"""
        val book = GuideBook.read(big)!!
        val froms = listOf(0, 1, 2, 5899, 5900, 5901, 11800, 13000, 99999, -4)
        cases += ParityCase("long names, home and style", buildJsonObject { put("op", "slices"); put("book", big); put("froms", buildJsonArray { froms.forEach { add(JsonPrimitive(it)) } }) }, buildJsonArray {
            // Each slice by its length and its digest: the whole of them would be the book many times over.
            froms.forEach { f -> add(buildJsonArray { listOf(GuidePages.namesJson(book, f), GuidePages.homeJson(book.home, f), GuidePages.styleJson(book, f)).forEach { t -> add(buildJsonArray { add(JsonPrimitive(t.length)); add(JsonPrimitive(ParityJson.sha256(t.encodeToByteArray()))) }) } }) }
        })
        // A page that just fits, and one a letter past it.
        val bare = GuideHome.write(GuideHome()).length
        val (fits, past) = listOf(GuidePages.PAGE, GuidePages.PAGE + 1).map { n -> GuideBook("T", home = GuideHome(css = "a".repeat(n - bare))) }
        for ((name, b) in listOf("just fits" to fits, "is a letter too long" to past)) cases += ParityCase("a home that $name", buildJsonObject { put("op", "slices"); put("book", compact(b)); put("froms", buildJsonArray { add(JsonPrimitive(0)); add(JsonPrimitive(5)) }) }, buildJsonArray {
            listOf(0, 5).forEach { f -> add(buildJsonArray { listOf(GuidePages.namesJson(b, f), GuidePages.homeJson(b.home, f), GuidePages.styleJson(b, f)).forEach { t -> add(buildJsonArray { add(JsonPrimitive(t.length)); add(JsonPrimitive(ParityJson.sha256(t.encodeToByteArray()))) }) } }) }
        })
        cases += ParityCase("the outline points at a long style", buildJsonObject { put("op", "outlineOf"); put("book", big) }, JsonPrimitive(GuidePages.outline(book)))
    }

    private fun freshness(cases: MutableList<ParityCase>) {
        val book = GuideBook.read(base)!!
        val old = GuideBook.read("""{"title":"T","notesHash":"n1","chapters":[{"id":"a","title":"A","sections":[{"title":"S"}]},{"id":"b","title":"B"},{"id":"c","title":"C","notesHash":"n2","sections":[{"title":"S"}]}]}""")!!
        val asked = listOf(listOf("print-1", "notes-1"), listOf("print-2", "notes-2"), listOf("print-3", null), listOf(null, "n1"), listOf(" ", " "), listOf("print-1", "n1"), listOf("x", "n9"))
        for ((name, text, b) in listOf(Triple("base", base, book), Triple("an old book", compact(old), old), Triple("nothing", """{"title":"T"}""", GuideBook("T")))) for (also in listOf(emptySet(), setOf("print-1"))) {
            cases += ParityCase("freshness of $name ${also.size}", buildJsonObject { put("op", "fresh"); put("book", text); put("asked", buildJsonArray { asked.forEach { (p, n) -> add(buildJsonArray { add(opt(p)); add(opt(n)) }) } }); put("also", strs(also)) }, buildJsonArray {
                asked.forEach { (p, n) -> val s = BookFreshness.of(b, p, n, also); add(buildJsonObject { put("deck", s.deck.name); put("olderDeck", strs(s.olderDeck)); put("front", s.frontOnOlderDeck); put("olderNotes", strs(s.olderNotes)); put("stale", s.stale); put("words", strs(BookFreshness.words(b, s, "Helper"))) }) }
            })
        }
        val ids = listOf(emptyList(), listOf("why"), listOf("why", "lessons"), listOf("lines", "why", "lessons"), listOf("gone"))
        cases += ParityCase("chapters by their place", buildJsonObject { put("op", "places"); put("book", base); put("ids", buildJsonArray { ids.forEach { add(strs(it)) } }) }, strs(ids.map { BookFreshness.chapters(book, it) }))
        val blocks = BLOCKS + """{"type":"lesson","maxim":"Wins 5% and 1 in 4","number":" 5% "}""" + """{"type":"lesson","maxim":"m","number":"many"}""" + """{"type":"lesson","maxim":"m","number":" 3 copies "}""" + """{"type":"text","text":"1 in 4, 74.2%, 1 in 4","id":"9%"}"""
        cases += ParityCase("typed numbers", buildJsonObject { put("op", "typed"); put("blocks", strs(blocks)) }, buildJsonArray { GuideBook.read(one(blocks))!!.chapters[0].sections[0].blocks.forEach { add(strs(BookFreshness.typedNumbers(it))) } })
        cases += ParityCase("briefs", buildJsonObject { put("op", "briefs"); put("books", strs(listOf(base, """{"title":"T"}"""))) }, buildJsonArray { TuneIntensity.entries.forEach { t -> listOf(null, book, GuideBook("T")).forEach { add(JsonPrimitive(WriteBrief.of("Made-up", t, it))) } } })
    }

    private fun upgrades(cases: MutableList<ParityCase>) {
        val told = """{"title":"T","chapters":[
            {"title":"START here!","summary":"Read this.","sections":[{"title":"One","blocks":[{"type":"text","text":"You open 74% of hands, 12.5 % and 74% and 3% and 4%."},{"type":"table","header":["Card","Runs","Why"],"rows":[["Alpha Wisp","x3","It starts"],["Bravo Wisp","","", "more"],[]]}]}]},
            {"title":"Why the deck is good","sections":[{"title":"One","blocks":[{"type":"text","text":"  Strength: it opens. And more.","label":""},{"type":"text","text":"words","label":"Why"},{"type":"text","text":"Weakness it is slow","label":"x"},{"type":"text","text":"w","label":"Weakness"},{"type":"table","header":["Weakness","Strength"],"rows":[["It is slow","b"],[]]},{"type":"table","header":["Plan","Strength"],"rows":[["${"long ".repeat(20)}","b"]]},{"type":"claim","claim":"c","kind":"thesis"}]}]},
            {"title":"The theory of card choices","sections":[{"title":"One","blocks":[{"type":"cards","cards":[{"card":"Alpha Wisp","copies":3},{"card":"Bravo Wisp"}]},{"type":"table","header":["Name","Role"],"rows":[["Alpha Wisp","Starter"]]},{"type":"table","header":["Reason","Name","Count"],"rows":[["r","Alpha Wisp","\u0663 of 60"]]},{"type":"objectives","items":["x"]}]}]},
            {"title":"The math","summary":"s","sections":[{"title":"One","blocks":[{"type":"odds","rows":[{"label":"Any","role":"Starters"},{"label":"Two","cards":["Alpha Wisp","Bravo Wisp"]},{"label":"None"}]},{"type":"text","text":"It is 5% good"},{"type":"table","header":["n","a","b"],"rows":[["x","1",""],["y","2","3%"]]},{"type":"table","header":["n","a"],"rows":[["x","1"],["y","2"]]},{"type":"table","header":["n","a","b"],"rows":[["x","1","2"],["y","many","few"]]},{"type":"chart","kind":"copies","role":"R"}]},{"title":"Two"}]},
            {"title":"The odds","sections":[{"title":"One","blocks":[{"type":"text","text":"It is 5% good and 6%"},{"type":"formula","math":"x"},{"type":"chart","kind":"distribution","role":"R"},{"type":"abstract","text":"a"}]}]},
            {"title":"The equation","sections":[{"title":"One","blocks":[{"type":"text","text":"F + 2R is N"},{"type":"text","text":"The Rank and the Level"},{"type":"table","header":["Rank","Level"],"rows":[["1","2"]]}]},{"title":"Two","blocks":[]}]},
            {"title":"An equation again","sections":[{"title":"One","blocks":[{"type":"lookup","of":"cannons"},{"type":"stepper"},{"type":"later"}]}]},{"title":"Matchups and ratios"},{"title":"\u2014","sections":[{"title":"x"}]}]}"""
        val alone = listOf("Why", "Strength", "Weak", "Good", "Card", "Theory", "Choice", "Card theory", "Plain")
        val single = """{"title":"T","chapters":[${alone.joinToString(",") { """{"title":"$it","sections":[{"title":"One","blocks":[{"type":"cards","cards":[{"card":"Alpha Wisp","copies":3}]}]}]}""" }}]}"""
        runs(cases, "the upgrade of titles of one word", single, alone.map { action("plan_upgrade", "\"id\":\"$it\"") })
        val planned = """{"title":"T","chapters":[{"id":"p","title":"The equation"}]}"""
        val titles = listOf("Start here", "why this deck is GOOD", "Strengths and weaknesses", "theory", "card choices for the deck", "The math", "math the odds", "The odds", "equation", "An equation again", "ratios", "?!", "start-here", "x of y", "The one thing nobody wrote", "Something else entirely", "good deck")
        for ((name, text) in listOf("a told book" to told, "base" to base, "a planned chapter" to planned)) {
            val b = GuideBook.read(text)!!
            cases += ParityCase("the upgrade of $name", buildJsonObject { put("op", "upgrade"); put("book", text); put("titles", strs(titles)) }, buildJsonArray { titles.forEach { t -> add(thrown { said(BookUpgrade.words(BookUpgrade.plan(b, listOf(t)))) }) } })
            runs(cases, "the upgrade asked of $name", text, listOf(action("plan_upgrade"), action("plan_upgrade", "\"id\":\"Start here\""), action("plan_upgrade", "\"id\":\" \"")))
        }
        cases += ParityCase("the textbook's titles", buildJsonObject { put("op", "titles") }, buildJsonArray { BookUpgrade.TEXTBOOK_TITLES.forEach { add(said(it)) } })
    }

    private fun reviews(cases: MutableList<ParityCase>) {
        val b = GuideBook.read(base)!!
        val c = b.chapters
        fun text(b: GuideBook) = compact(b)
        val moved = b.copy(chapters = listOf(c[2], c[0], c[3]))
        val texts: List<Pair<String, Pair<String?, String?>>> = listOf(
            "nothing" to (null to null), "a new book" to (null to base), "the same" to (base to base), "gone" to (base to null), "broken" to (base to "{"), "from broken" to ("{" to base),
            "the front" to (base to text(b.copy(title = "N", roles = emptyList()))), "the tagline" to (base to text(b.copy(keyTagline = com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline("none")))), "the home" to (base to text(b.copy(home = b.home.copy(enabled = true)))), "the names" to (base to text(b.copy(cardAliases = emptyMap()))), "the archetypes" to (base to text(b.copy(archetypes = mapOf("X" to "y")))), "names in another order" to (base to text(b.copy(cardAliases = b.cardAliases.entries.reversed().associate { it.key to it.value }))), "the style" to (base to text(b.copy(writingStyle = ""))),
            "reworded" to (base to base.replace("Then pass.", "So pass.").replace("\"Second\"", "\"The second\"")), "rewritten" to (base to base.replace("61%", "62%").replace("\"lessons/b\"", "\"lessons/c\"")), "moved and removed" to (base to text(moved)), "back again" to (text(moved) to base), "one left" to (base to text(b.copy(chapters = listOf(c[3])))), "none left" to (base to text(b.copy(chapters = emptyList()))),
            "planned" to (text(b.copy(chapters = c.take(1))) to text(b.copy(chapters = c.take(2)))), "written at last" to (base to text(b.copy(chapters = listOf(c[0], c[2].copy(id = "lines", title = "Lines"))))), "no ids" to ("""{"title":"T","chapters":[{"title":"A"},{"title":"B"}]}""" to """{"title":"T","chapters":[{"title":"B","summary":"x"},{"title":"C"}]}"""), "an id used twice" to ("""{"title":"T","chapters":[{"id":"a","title":"A"},{"id":"a","title":"B"}]}""" to """{"title":"T","chapters":[{"id":"a","title":"C"}]}"""),
            "many sections" to ("""{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"id":"1","title":"1"},{"id":"2","title":"2"},{"title":"3"}]}]}""" to """{"title":"T","chapters":[{"id":"a","title":"A","sections":[{"id":"4","title":"4"},{"id":"5","title":"5"},{"id":"6","title":"4"},{"title":"3"}]}]}"""), "a first chapter" to ("""{"title":"T"}""" to """{"title":"T","chapters":[{"id":"a","title":"A"}]}"""), "a new book of one" to (null to """{"title":"T","chapters":[{"id":"a","title":"A"}]}"""),
        )
        for ((name, pair) in texts) {
            val (was, now) = pair
            val changes = BookReview.changes(was, now)
            cases += ParityCase("told: $name", buildJsonObject { put("op", "told"); put("before", opt(was)); put("after", opt(now)); put("also", strs(listOf("The front: title, big idea and roles", "Lessons"))) }, buildJsonObject {
                put("changes", buildJsonArray { changes.forEach { x -> add(buildJsonArray { add(JsonPrimitive(x.entry)); add(opt(x.chapter)); add(JsonPrimitive(x.added)) }) } })
                val (added, removed) = BookReview.diff(was, now)
                put("added", strs(added)); put("removed", strs(removed))
                // What each entry put back leaves, in the compact form.
                fun left(entry: String, added: Boolean) = BookReview.revert(was, now, entry, added)?.let { t -> GuideBook.read(t)?.let { JsonPrimitive(compact(it)) } ?: JsonPrimitive(t) } ?: JsonNull
                put("reverted", buildJsonArray { changes.forEach { x -> add(left(x.entry, x.added)) } })
                put("others", buildJsonArray { add(left("The front: title, big idea and roles", true)); add(left("Lessons", false)); add(left("Lessons", true)) })
            })
        }
    }

    private fun writer(): ParityLane {
        val cases = ArrayList<ParityCase>()
        writes(cases)
        checks(cases)
        edits(cases)
        pages(cases)
        freshness(cases)
        upgrades(cases)
        reviews(cases)
        ParityStir.documents("the writer's calls", asked).filter { it.length < 40_000 }.chunked(4).forEachIndexed { i, some -> runs(cases, "shaken ${i + 1}", base, some) }
        asked.clear()
        return ParityLane("guide-writer", "com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool, BookWriter, BookReview, GuidePages, BookFreshness, BookUpgrade, WriteBrief", cases)
    }
}

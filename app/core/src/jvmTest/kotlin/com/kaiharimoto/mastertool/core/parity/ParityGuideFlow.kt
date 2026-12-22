package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookSlides
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.EngineLayout
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.parity.ParityGuide.STATS
import com.kaiharimoto.mastertool.core.parity.ParityGuide.strs
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.3: a guide laid out on the grid (`BookFlow`), for a page, the slides, the phone's scroll, a desk's, the wide desk's, a
 * custom home's and the app's reader: every item, its gap, its lines, what stands beside it and every mark it draws, a line
 * of text each. Made-up books and decks; the one real card the app's own words name is held by a digest.
 */
internal object ParityGuideFlow {
    fun lanes(): List<ParityLane> = listOf(flow())

    /** The reader's grid, as `ReaderLayout` works one out: [width] in [columns], a note's a little smaller. */
    private fun reader(desktop: Boolean, width: Float, columns: Int, note: Boolean = false): BookGrid {
        val base = if (desktop) BookGrid.DESK else BookGrid.PHONE
        val gap = if (width >= 560f) 16f else 8f
        val size = if (note) 17f * 0.85f else 17f
        val lead = size * if (note) 1.45f else 1.55f
        return base.copy(
            width = width, margin = 0f, columns = columns, column = (width - (columns - 1) * gap) / columns, gutter = gap,
            type = base.type.copy(body = BookGrid.Type(size, lead, Weight.REGULAR), label = BookGrid.Type(14f, lead, Weight.MEDIUM, wrapLead = 19f)),
        )
    }

    private class Way(val grid: BookGrid, val scroll: BookFlow.Scroll? = null, val aside: Boolean = false)

    private fun way(name: String): Way = when (name) {
        "page" -> Way(BookGrid.PHONE); "slides" -> Way(BookSlides.WORDS, aside = true); "phone" -> Way(BookGrid.PHONE, BookFlow.Scroll.PHONE)
        "desk" -> Way(BookGrid.DESK, BookFlow.Scroll.DESK); "wide" -> Way(BookGrid.DESK, BookFlow.Scroll.WIDE)
        "reader" -> Way(reader(false, 360f, 6), BookFlow.Scroll(1, false, reading = BookFlow.Scroll.Reading(54f, 17f * 1.9f, cardWidth = 130f)))
        else -> Way(reader(true, 612f, 6), BookFlow.Scroll(1, false, wide = reader(true, 880f, 10), reading = BookFlow.Scroll.Reading(54f, 17f * 2.4f, reader(true, 240f, 4, note = true), 168f)))
    }

    private val WAYS = listOf("page", "slides", "phone", "desk", "wide", "reader", "reader desk")

    val MAIN = List(3) { "Alpha Wisp" } + List(3) { "Bravo Wisp" } + List(1) { "Charlie Imp" } + List(2) { "Delta Ox" } + List(3) { "Echo Gem" } + List(3) { "Hotel Shade" } + List(3) { "Romeo's Keep" } + List(22) { "Filler ${it / 3}" }
    val EXTRA = listOf("India Fused", "Juliet Fused", "Kilo Fused", "Lima Rank", "Mike Rank", "November Rank", "November Rank", "Papa Link", "Oscar Rank", "Sierra Rank", "Sierra Rank")
    /** An Extra Deck of more Ranks and Levels than the words' columns hold. */
    private val LEVELS = EXTRA + listOf("Tango Fused", "Uniform Fused", "Victor Fused", "Whiskey Fused") + listOf("Xray Rank", "Yankee Rank", "Zebra Rank").flatMap { listOf(it, it) }
    val SIDE = listOf("Foxtrot Snare", "Delta Ox", "Golf Myth", "Golf Myth")

    private val ROLES = """"roles":[{"name":"Starters","cards":[{"card":"Alpha Wisp","copies":3,"note":"It starts."},{"card":"Bravo Wisp","copies":2}]},{"name":"Going second","cards":[{"card":"Delta Ox","copies":2},{"card":"Echo Gem"}]}],"""
    private fun book(vararg chapters: String, head: String = ROLES): String = """{"title":"Made-up deck",$head"chapters":[${chapters.joinToString(",")}]}"""
    private fun chapter(id: String, title: String, vararg sections: String, summary: String = ""): String = """{"id":"$id","title":"$title","summary":"$summary","sections":[${sections.joinToString(",")}]}"""
    private fun section(id: String, title: String, vararg blocks: String): String = """{"id":"$id","title":"$title","blocks":[${blocks.joinToString(",")}]}"""

    private const val LONG = "The first turn is won by the hand you keep, so count what [[Alpha Wisp]] finds before you Normal Summon it, and **never pass** with [[Bravo Wisp]] unspent."

    val WORDS = book(
        chapter("words", "What the words of a guide look like when they wrap", section(
            "words/a", "Opening", """{"type":"abstract","id":"w/0","text":"$LONG"}""", """{"type":"text","id":"w/1","label":"Why it wins","text":"$LONG $LONG $LONG"}""", """{"type":"text","id":"w/2","text":"**Their plan:** Set and pass.\n\nSecond paragraph.\r\n \r\n**Yours:** $LONG"}""",
            """{"type":"text","id":"w/3","label":" ","text":"**Two\nlines:** no cue"}""", """{"type":"text","id":"w/4","text":" "}""",
        ), section("words/b", "", """{"type":"callout","id":"w/5","kind":"tip","text":"$LONG"}""", """{"type":"text","id":"w/6","text":"$LONG $LONG"}""", """{"type":"callout","id":"w/7","kind":"misplay","card":"Alpha Wisp","text":"$LONG"}""", """{"type":"callout","id":"w/8","kind":"House rule","card":"Golf Myth","text":"Short."}"""),
            section("words/c", "Beside", """{"type":"text","id":"w/9","text":"$LONG $LONG"}""", """{"type":"callout","id":"w/10","kind":"choke","card":"Delta Ox","text":"Wait."}""", """{"type":"note","id":"w/11","ref":"n","text":"From play.","source":"Made up"}""", """{"type":"note","id":"w/12","text":"Another, with no source."}"""),
            section("words/d", "Tall", """{"type":"text","id":"w/13","text":"One line."}""", """{"type":"callout","id":"w/14","text":"$LONG $LONG"}"""),
            section("words/e", "First", """{"type":"callout","id":"w/15","text":"Tip one."}""", """{"type":"text","id":"w/16","text":"$LONG"}""", """{"type":"callout","id":"w/17","text":"Tip two."}"""), summary = "A summary that is long enough to wrap to a second line on a phone's page.",
        ),
        chapter("plan", "Planned"), chapter("run", "Runs", section("run/a", "A run", """{"type":"text","id":"w/18","text":"See [[#plan]] and [[#run/a]]. $LONG $LONG"}""", """{"type":"callout","id":"w/19","text":"One."}""", """{"type":"callout","id":"w/20","text":"Two."}""")), chapter("empty", "Only a kind to come", section("empty/a", "Later", """{"type":"later","id":"l/1"}""", """{"type":"lesson","id":"l/2","maxim":"Then a lesson."}""")),
    )

    val PLAY = book(
        chapter("lessons", "Lessons", section("les/a", "One", """{"type":"lesson","id":"p/1","maxim":"Open it, and hold the rest of what you drew.","card":"Alpha Wisp","number":"74%","label":"to open one"}""", """{"type":"text","id":"p/2","text":"After."}"""), section("les/b", "Two", """{"type":"lesson","id":"p/3","maxim":"No card.","number":"3"}"""), section("les/c", "Three", """{"type":"text","id":"p/4","text":"Between."}""", """{"type":"lesson","id":"p/5","maxim":"Late.","card":"Bravo Wisp"}"""), section("les/d", "Four", """{"type":"lesson","maxim":"No id."}""")),
        chapter("lines", "Lines", section("lin/a", "The main line", """{"type":"line","id":"p/6","line":{"name":"the Main Line!","note":"It ends on two.","steps":[{"card":"Alpha Wisp","action":"adds [[Bravo Wisp]] and [[echo gem]].","phase":"Your Main Phase 1","stoppedBy":["Delta Ox","Hotel Shade"],"ifStopped":"Set and pass."},{"card":"Echo Gem","action":"is Set."},{"card":"","action":"Pass.","phase":"End Phase"},{"card":"Echo Gem","action":"resolves","phase":"their Main Phase 1"},{"card":"Bravo Wisp","action":"attacks","phase":"Their Battle Phase"}],"endBoard":["India Fused","Bravo Wisp"],"endSet":["Foxtrot Snare"]}}"""),
            section("lin/b", "Another", """{"type":"text","id":"p/7","text":"Said already."}""", """{"type":"line","id":"p/8","frames":false,"line":{"name":"A line whose name is long enough to wrap at its size","note":"Said already.","steps":[{"card":"Alpha Wisp","action":"adds"}]}}""", """{"type":"line","id":"p/9","frames":false,"line":{"name":"Another","note":" ","steps":[{"card":"Alpha Wisp","action":"adds"},{"card":"Foxtrot Snare","action":"is Set"}],"endSet":["Foxtrot Snare","Echo Gem"]}}""", """{"type":"lanes","id":"p/10","line":{"name":"Turn","steps":[{"card":"Alpha Wisp","action":"adds","phase":"Theirs"},{"card":"Alpha Wisp","action":"adds","phase":"Their turn"},{"card":"Alpha Wisp","action":"adds","phase":"Their turn"}]}}""", """{"type":"line","id":"p/11","line":{"name":"None","steps":[]}}"""),
            section("lin/c", "Boards", """{"type":"board","id":"p/12","up":["A","B","C","D","E","F"],"down":["Echo Gem"],"caption":"$LONG"}""", """{"type":"board","id":"p/13"}""")),
        chapter("odds", "Odds", section("odd/a", "Odds", """{"type":"odds","id":"p/14","rows":[{"label":"Any starter in the opening hand of five","role":"starters"}],"title":"Opening"}""", """{"type":"odds","id":"p/15","rows":[{"label":"Two","cards":["Alpha Wisp","Alpha Wisp","Charlie Imp"]}]}""", """{"type":"odds","id":"p/16","hand":6,"title":"Six","rows":[{"label":"Any starter","role":"Starters"},{"label":"Any of these three, which is a longer row that wraps to another line of the page","cards":["Alpha Wisp","Nobody","Echo Gem","Golf Myth"]},{"label":"","role":"nobody"}]}""", """{"type":"odds","id":"p/17","rows":[]}"""),
            section("odd/b", "Hands", """{"type":"hands","id":"p/18"}""", """{"type":"hands","id":"p/19","hands":[{"cards":["Alpha Wisp","Echo Gem","Delta Ox","Bravo Wisp","Hotel Shade","Golf Myth"],"verdict":"keep","answer":"Lead with [[Alpha Wisp]]."},{"cards":["Alpha Wisp"]}]}""", """{"type":"checklist","id":"p/20","items":["Count what is left","$LONG"],"title":"Before you pass"}""", """{"type":"checklist","id":"p/21","items":["One"]}""")),
        chapter("siding", "Siding", section("sid/a", "Aggro", """{"type":"ledger","id":"p/22","side":{"matchup":"Made-up Aggro","sideIn":["Delta Ox","Delta Ox","Golf Myth"],"sideOut":["Charlie Imp"],"why":"Speed.","theirChoke":"Hotel Shade","plan":"$LONG"}}"""), section("sid/b", "Midrange", """{"type":"ledger","id":"p/23","side":{"matchup":"vs. Something long enough that its name has to wrap","theirChoke":"Hotel Shade"}}"""), section("sid/c", "Nobody", """{"type":"ledger","id":"p/24","side":{"matchup":"Nobody known","sideOut":["Echo Gem"],"plan":"Stall."}}""")),
        chapter("rhythm", "Rhythm", section("rhy/a", "Three", """{"type":"ledger","id":"p/30","side":{"matchup":"Nobody 0","plan":"Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/31","side":{"matchup":"Nobody 1","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/32","side":{"matchup":"Nobody 2","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/33","side":{"matchup":"Nobody 3","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/34","side":{"matchup":"Nobody 4","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/35","side":{"matchup":"Nobody 5","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}""", """{"type":"ledger","id":"p/36","side":{"matchup":"Nobody 6","plan":"Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again. Say it again and again."}}"""),
            section("rhy/b", "Two lessons", """{"type":"lesson","id":"p/40","maxim":"One."}""", """{"type":"lesson","id":"p/41","maxim":"Two."}""")),
    )

    val TABLES = book(chapter("tab", "Tables", section("tab/a", "Tables",
        """{"type":"table","id":"t/1","header":["Deck","Games","Won"],"rows":[["Aggro","12","62.5%"],["Control","1,204","+3 \u2192 5"],["Other","","\u22122"]]}""",
        """{"type":"table","id":"t/2","header":["Deck","Plan","Why"],"rows":[["Aggro","Set two and pass the turn to them","It is faster than you"],["Control","Go first"],["",""]]}""",
        """{"type":"table","id":"t/3","header":["Matchup","What they want to do","Your best card"],"rows":[["Made-up Aggro","They want to attack before you have set anything at all","[[Alpha Wisp]] every time"]]}""",
        """{"type":"table","id":"t/4","header":["A","B","C","D","E","F","G"],"rows":[["1","2","3","4","5","6","7"]]}""", """{"type":"table","id":"t/5","header":["A","B","C","D","E","F"],"rows":[["1","2","3","4","5","6"],["1","2","3","4","5","six"]]}""",
        """{"type":"table","id":"t/6","header":[],"rows":[]}""", """{"type":"table","id":"t/7","header":["Only heads","here"],"rows":[]}""", """{"type":"table","id":"t/8","header":[],"rows":[["No","head"]]}""",
        """{"type":"table","id":"t/9","header":["Copies","Hand","Chance","Note","After"],"rows":[["1","5","12.5%","Low"],["3","5","33.8%","Better"],["9","6","80%","$LONG","$LONG"]],"mobileCards":{"3":["Alpha Wisp"],"9":["Alpha Wisp","Bravo Wisp","Delta Ox"]}}""",
        """{"type":"table","id":"t/10","header":["Deck","Lead","",""],"rows":[["Aggro","Set","It is fast","x"],["Control","Draw"]],"mobileCards":{"Aggro":["Alpha Wisp"]}}""", """{"type":"table","id":"t/11","header":["Deck","Lead","Why"],"rows":[["Aggro","Set","It is fast"]],"mobileCards":{"Nobody":["Alpha Wisp"]}}""",
        """{"type":"matrix","id":"t/12","title":"Leads","rows":{"label":"Theirs","heads":["Aggro"]},"cols":{"label":"Yours","heads":["First","Second"]},"cells":[["Lead [[Alpha Wisp]]","Set"],["3","4"]]}""", """{"type":"matrix","id":"t/13","rows":{"heads":["A"]},"cols":{"heads":["One that is wide enough","Two that is wide enough","Three that is wide","Four that is wide"]},"cells":[["aaaaaaaaaaaaaaa","bbbbbbbbbbbbbbbb","ccccccccccccccc","dddddddddddd"]]}""", """{"type":"matrix","id":"t/14","cols":{"heads":[]},"cells":[["1"]]}""",
    )), chapter("cards", "Cards", section("car/a", "Cards",
        """{"type":"cards","id":"t/15","cards":[{"card":"Alpha Wisp","note":"$LONG","copies":3},{"card":"Bravo Wisp","note":"Short."},{"card":"A card with a very long name that wraps","copies":2}]}""", """{"type":"cells","id":"t/16"}""", """{"type":"cells","id":"t/17","layout":"fitted"}""", """{"type":"cells","id":"t/18","overview":true}""", """{"type":"cells","id":"t/19","captions":{"Starters":" They find [[Alpha Wisp]]. ","Side Deck":"$LONG"}}""",
    )), chapter("engine", "Engine", section("eng/a", "Web",
        """{"type":"engine","id":"t/20","edges":[{"from":"Alpha Wisp","to":"Bravo Wisp","verb":"adds"},{"from":"Alpha Wisp","to":"Charlie Imp"},{"from":"Bravo Wisp","to":"Delta Ox","verb":"summons"},{"from":"Charlie Imp","to":"Delta Ox","verb":"sends"},{"from":"Delta Ox","to":"Alpha Wisp","verb":"returns"}]}""", """{"type":"engine","id":"t/21","edges":[]}""",
        """{"type":"engine","id":"t/22","edges":[${(1..8).joinToString(",") { """{"from":"Root of the Extraordinarily Long Name","to":"Leaf number $it of the web"}""" }},{"from":"Leaf number 3 of the web","to":"Unpronounceablething"}]}""", """{"type":"engine","id":"t/23","edges":[${(1..9).joinToString(",") { """{"from":"Step $it","to":"Step ${it + 1}","verb":"finds"}""" }}]}""",
    )))

    val STUDY = book(chapter("study", "The study", section("stu/a", "Argument",
        """{"type":"claim","id":"s/1","claim":"It wins with [[Alpha Wisp]], see [[#fig]] and **this**.","kind":"thesis","mechanism":"By [[#eq]].","evidence":"[[#tab]] says.","consequence":"Lead with it.[[^src]]"}""", """{"type":"claim","id":"s/2","claim":"Alone."}""", """{"type":"choice","id":"s/3","card":"Alpha Wisp","copies":3,"why":"It starts [[Bravo Wisp]].","count":"Two is less.","instead":["Delta Ox","Echo Gem"]}""",
        """{"type":"choice","id":"s/3b","card":"Echo Gem","count":"One."}""", """{"type":"choice","id":"s/4","card":"Delta Ox","count":"Two."}""", """{"type":"choice","id":"s/5","card":"Nobody","count":"None."}""", """{"type":"choice","id":"s/6","card":"Charlie Imp","copies":9,"count":"Nine."}""", """{"type":"objectives","id":"s/7","items":["Count","$LONG"]}""", """{"type":"objectives","id":"s/8","items":["Count"],"title":"After this"}""",
        """{"type":"term","id":"s/9","term":"opener","definition":"A card you want in the Main Phase.","also":["openers"]}""", """{"type":"term","id":"s/10","term":"Banish","definition":"Gone."}""", """{"type":"text","id":"s/11","text":"The openers start it, then Main Phase 1, then you banish and search the Deck."}""",
    ), section("stu/b", "Numbers",
        """{"type":"chart","id":"s/12","kind":"copies","role":"Starters"}""", """{"type":"caption","id":"s/13","ref":"fig","text":"By copies."}""", """{"type":"chart","id":"s/14","kind":"copies","cards":["Alpha Wisp","Charlie Imp"]}""", """{"type":"chart","id":"s/15","kind":"distribution","role":"Going Second"}""", """{"type":"chart","id":"s/16","kind":"hand","cards":["Nobody"]}""", """{"type":"chart","id":"s/17","kind":"bars","title":"Games","source":"Logged","bars":[{"label":"Aggro","value":62,"low":55,"high":69},{"label":"Control","value":40}]}""",
        """{"type":"table","id":"s/18","header":["A","B"],"rows":[["1","2"]]}""", """{"type":"caption","id":"s/19","ref":"tab","text":"A table."}""", """{"type":"formula","id":"s/20","math":"P = 1 - frac(binom(26, 5), binom(40, 5))","words":"What [[Alpha Wisp]] opens.","ref":"eq"}""", """{"type":"formula","id":"s/21","math":"frac(1","words":"It does not read."}""", """{"type":"formula","id":"s/22","math":"1 + 1 = 2"}""", """{"type":"formula","id":"s/23","math":"a very long run of words with no sign in it at all that will not fit","ref":"wide"}""", """{"type":"text","id":"s/24","text":"See [[#wide]]."}""",
        """{"type":"worked","id":"s/25","compute":"at-least-one","role":"Starters","hand":5}""", """{"type":"worked","id":"s/26","compute":"both","cards":["Alpha Wisp"],"other":"Going second","title":"Both"}""", """{"type":"worked","id":"s/27","compute":"unheard"}""", """{"type":"worked","id":"s/28","steps":[{"math":"1 + 1 = 2","words":"One [[Bravo Wisp]]."},{"words":"Then."},{}],"result":{"value":"2","words":"cards"}}""", """{"type":"worked","id":"s/29","steps":[{"math":"2"}]}""", """{"type":"worked","id":"s/30"}""", """{"type":"note","id":"s/31","ref":"src","text":"From a judge, $LONG","source":"Made up"}""",
    )), chapter("look", "Looked up", section("loo/a", "Lookups",
        """{"type":"lookup","id":"s/32","of":"cannons","title":"Totals","from":4,"to":14}""", """{"type":"lookup","id":"s/33","of":"cannons"}""", """{"type":"lookup","id":"s/34","of":"small-world","title":"Bridges","cards":["Alpha Wisp","Hotel Shade","Nobody"]}""", """{"type":"lookup","id":"s/35","of":"small-world","title":"Nothing to find"}""", """{"type":"lookup","id":"s/36","of":"unheard","title":"Later"}""",
        """{"type":"visual","id":"s/37","of":"cannons.panels"}""", """{"type":"visual","id":"s/38","of":"cannons.panels","targets":[4,12]}""", """{"type":"visual","id":"s/39","of":"unheard"}""", """{"type":"visual","id":"s/39b","of":"cannons","targets":[4,12]}""",
    ), section("loo/b", "Steps",
        """{"type":"stepper","id":"s/40","of":"cannons","title":"Walked","position":{"you":{"hand":2,"monsters":["Alpha Wisp"],"spells":["Echo Gem"]},"them":{"hand":4,"monsters":["Delta Ox"]}},"target":"Delta Ox","equation":"eq"}""", """{"type":"stepper","id":"s/41","of":"cannons","title":"None","position":{"you":{"hand":60}}}""", """{"type":"stepper","id":"s/42","of":"cannons"}""", """{"type":"stepper","id":"s/43","of":"unheard","position":{}}""",
        """{"type":"stepper","id":"s/44","title":"Written","frames":[{"words":"Count [[Bravo Wisp]].","math":"N = 7\n \nfrac(1, 2)","you":{"hand":1,"monsters":["A","B","C","D","E","F"]},"them":{"spells":["Foxtrot Snare"]},"cards":["India Fused","Lima Rank","A","B","C","D"],"lit":["Lima Rank","B","Foxtrot Snare"]},{"cards":["A"]},{"math":"1","you":{}}]}""",
    )))

    private val BOOKS = linkedMapOf("words" to WORDS, "play" to PLAY, "tables" to TABLES, "study" to STUDY, "every kind" to ParityGuide.one(ParityGuide.BLOCKS, ROLES))

    /** What a guide's words are read for, to be put into them anywhere. */
    private val SAID = listOf(
        "**Their plan:** ", "**", "*", "[[Alpha Wisp]]", "[[", "]]", "[[#fig]]", "[[#tab]]", "[[#plan]]", "[[^src]]", "[[^n]]", "\n", "\n\n", "- ", "\n- ", "1. ", "\n12. ", " ", ", ", ". ", ": ", "Set", " Set ", "wisp", "Shade", "opener",
        "12.5%", "3 \u2192 5", "\u2212", "frac(1, 2)", "binom(5, 2)", " = ", "|", "<b>", "&", "\"", "\u00b7", "Starters", "Going second", "Echo Gem", "India Fused", "Unpronounceablething", "|1|", "#",
    )

    /**
     * Guides nobody wrote, for the lanes that lay one out: some of the blocks of all of these, in chapters and sections of
     * their own, under the heads a book may have, then shaken as the document they are, until one can be read.
     */
    fun shaken(group: String, prefix: String, made: (index: Int, book: String) -> ParityCase): List<ParityCase> {
        val blocks = (listOf(WORDS, PLAY, TABLES, STUDY) + ParityGuideExport.OTHERS).flatMap { b -> GuideBook.read(b)!!.chapters.flatMap { it.sections }.flatMap { it.blocks } }.map { GuideBook.json.encodeToString(Block.serializer(), it) } + ParityGuide.BLOCKS
        val heads = listOf(
            "\"subtitle\":\"A person \u00b7 Top 8\",", "\"bigIdea\":\"Set and pass, then win.\",", "\"sources\":[\"Made-up games\",\" \"],", "\"methodology\":\"By hand, with [[Alpha Wisp]].\",", "\"home\":{\"enabled\":true},",
            "\"cardAliases\":{\"wisp\":\"Alpha Wisp\"},", "\"archetypes\":{\"Shade\":\"They hide.\"},", "\"keyTagline\":{\"template\":\"custom\",\"text\":\"$LONG\",\"value\":\"3 of 4\"},",
        )
        val names = listOf("", " ", "Opening", "The main line", "Set [[Alpha Wisp]] **up**", "What a long title is and why it wraps at any size at all")
        fun one(r: SplitMix): String {
            fun <T> pick(xs: List<T>): T = xs[r.below(xs.size)]
            var n = 0
            val chapters = List(1 + r.below(2)) { c ->
                val sections = List(1 + r.below(3)) { s -> """{"id":"c$c/s$s","title":${JsonPrimitive(pick(names))},"blocks":[${List(r.below(5)) { pick(blocks).replaceFirst(Regex("\"id\":\"[^\"]*\""), "\"id\":\"z/${n++}\"") }.joinToString(",")}]}""" }
                """{"id":"c$c","title":${JsonPrimitive(pick(names))},"part":${JsonPrimitive(pick(listOf("", "", " ", "One")))},"summary":${JsonPrimitive(pick(listOf("", " ", LONG)))},"sections":[${sections.joinToString(",")}]}"""
            }
            val book = """{"title":"Made-up deck",${if (r.below(4) > 0) ROLES else ""}${heads.filter { r.below(3) == 0 }.joinToString("")}"chapters":[${chapters.joinToString(",")}]}"""
            return if (r.below(2) == 0) ParityStir.document(r, book, 1 + r.below(8), SAID) else ParityStir.loosened(r, book, setOf("type", "id", "chapters", "sections"))
        }
        return ParityStir.drawn(group) { r -> generateSequence { one(r) }.first { GuideBook.read(it)?.let(::drawable) == true } }
            .mapIndexed { i, book -> made(i, book).let { ParityCase("$prefix ${i + 1}", it.input, it.expect) } }
    }

    /** Whether Kotlin can lay the book out: an engine with a loop of cards beside a card that starts one runs its stack out (docs/rust/BUGS.md, B76). */
    private fun drawable(book: GuideBook) = book.chapters.flatMap { it.sections }.flatMap { it.blocks }.filterIsInstance<Block.Engine>().all { runCatching { EngineLayout.of(it.edges) }.isSuccess }

    private fun homed(book: String) = book.replaceFirst("\"chapters\"", "\"home\":{\"enabled\":true},\"chapters\"")

    // ---- a layout in words -----------------------------------------------------------------------------------------------

    private fun piece(p: BookFlow.Piece, step: String, out: MutableList<String>) {
        out += "${step}piece ${p.lines} ${p.drawing.width} ${p.drawing.height}"
        ParityGuideInk.lines(p.drawing.ops, "$step  ", out)
    }

    private fun item(i: BookFlow.Item, step: String, out: MutableList<String>) {
        out += "${step}item ${i.gap} ${i.lines} ${if (i.wide) "wide" else "-"} ${i.block?.id ?: "-"} ${i.id}"
        i.pieces.forEach { piece(it, "$step  ", out) }
        i.side?.let { out += "$step  beside"; item(it, "$step    ", out) }
    }

    private fun said(lines: List<String>): JsonArray = buildJsonArray { lines.forEach { add(ParityGuide.said(it)) } }

    private fun items(all: List<BookFlow.Item>): JsonArray = said(buildList { all.forEach { item(it, "", this) } })
    private fun pieces(all: List<BookFlow.Piece?>): JsonArray = said(buildList { all.forEach { p -> if (p == null) add("none") else piece(p, "", this) } })

    private fun flowOf(book: GuideBook, way: String, deck: Boolean, extra: List<String> = EXTRA, main: List<String> = MAIN): BookFlow {
        val w = way(way)
        return BookFlow.of(ParityGuideInk.faces, book, if (deck) main else null, { STATS[it]?.let { s -> when (s.frame) { "spell" -> 'S'; "trap" -> 'T'; else -> 'M' } } }, ParityGuideInk.marks("all"), w.grid, w.aside, if (deck) extra else null, if (deck) SIDE else null, w.scroll)
    }

    private fun laid(f: BookFlow): JsonArray = buildJsonArray {
        f.chapters().forEach { c ->
            add(buildJsonObject {
                put("head", "${c.id} ${c.number} ${c.title}"); put("opener", items(c.opener))
                put("sections", buildJsonArray { c.sections.forEach { s -> add(buildJsonObject { put("head", "${s.id} ${s.title}"); put("items", items(s.items)) }) } })
            })
        }
    }

    private fun input(op: String, way: String, book: String, deck: Boolean, more: Map<String, JsonElement> = emptyMap()) = buildJsonObject {
        put("op", op); put("fonts", ParityGuideInk.fonts()); put("stats", ParityGuide.statsJson()); put("way", way); put("book", book)
        if (deck) { put("main", strs(MAIN)); put("extra", strs(EXTRA)); put("side", strs(SIDE)) }
        more.forEach { (k, v) -> put(k, v) }
    }

    private val HEADS = listOf("Concurrent sums, from zero", "One word", "What a long chapter title is and why it is the", "Unbreakablelongwordthatdoesnotfitonthehead at all", "A \u2013 dash after one and then very many more words", "The deck (as it was in the spring of the year)", " spaced   out   words that go on and on and on ", "", "Go for it, and the, of", ": odd start that goes on for longer than a head may")

    private fun front(f: BookFlow): JsonObject = buildJsonObject {
        put("top", pieces(listOf(f.coverTop(null), f.coverTop("Alpha Wisp"), f.coverFigure(), f.coverHead())))
        val back = f.back { "of $it" }
        put("back", strs(back.map { "${it.id} ${it.title} ${it.page}" }))
        put("contents", pieces(listOf(f.contents(f.book.chapters, back) { it.title.length.toString() }, f.contents(f.book.chapters.drop(1)) { "" }, f.contents(emptyList()) { "" })))
        put("parts", strs(listOf(1, 2, 3, 4, 5, 40).map { room -> f.contentsParts(f.book.chapters, back, room).let { (parts, fits) -> parts.joinToString(" ") { it.size.toString() } + " $fits" } }))
        put("heads", pieces(HEADS.map { f.runningHead(it.length, it, "p. ${it.length}") } + f.runningHead(null, " ", " ")))
        put("glossary", items(f.glossary()))
        put("words", pieces(listOf(f.labelPiece("Your note"), f.labelPiece("Your note", 3), f.wordsPiece("Search in the Main Phase."), f.wordsPiece("Search in the Main Phase.", 1, true))))
        put("places", strs(listOf("${f.body} ${f.bodyX} ${f.width} ${f.hierarchy} ${f.margin?.width}") + BookFlow.Gap.entries.map { g -> "$g " + (1..12).joinToString(" ") { f.gapLines(g, it).toString() } }))
        put("counts", strs(listOf("Starters" to emptyList(), " going second " to emptyList(), "Nobody" to emptyList(), "" to listOf("Alpha Wisp", "alpha wisp", "Alpha Wisp", "Echo Gem")).map { (r, c) -> f.countOf(r, c).toString() } + STATS.keys.map { f.limitOf(it).toString() }))
    }

    /** What the reader asks of a flow beside its chapters. */
    private fun asked(f: BookFlow): JsonObject = buildJsonObject {
        val blocks = f.book.chapters.flatMap { it.sections }.flatMap { it.blocks }
        put("ticked", items(blocks.mapNotNull { b -> when (b) { is Block.Checklist -> f.checklist(b, setOf(0, 7)); is Block.Objectives -> f.objectives(b, setOf(1)); else -> null } }))
        put("puzzles", pieces(blocks.filterIsInstance<Block.Hands>().flatMap { it.hands }.map { f.puzzle(it, false) }))
        put("boards", items(blocks.filterIsInstance<Block.Line>().filter { f.hasBoard(it) }.flatMap { b -> b.line.steps.indices.map { f.lineBoard(b, it) } + f.lineBoard(b, 99) }))
        put("steps", items(blocks.filterIsInstance<Block.Lanes>().flatMap { f.steps(it.line, null) }))
        put("frames", strs(blocks.filterIsInstance<Block.Stepper>().flatMap { b -> f.stepperFrames(b).indices.map { f.frameId(b, it) } }))
        put("counted", pieces(listOf(f.counted("", 3, listOf("Alpha Wisp" to 2)), f.counted("In", null, listOf("Nobody" to 1), "+")) + f.deckRows("Deck", EXTRA)))
        put("notes", items(blocks.filterIsInstance<Block.Callout>().mapNotNull { f.annotation(it) }))
    }

    private val PHRASES = listOf("Destructive", "Lanternglow", "Ox", "a", "Concurrently", "aeiouyaeiouy", "x1y2z3a4b5", "\u00c9clairissement", "Unpronounceablething")

    private fun flow(): ParityLane {
        val cases = ArrayList<ParityCase>()
        for ((name, text) in BOOKS) for (way in WAYS) for (home in listOf(false, true)) {
            // A custom home changes a scroll alone; the page is asked once, to say so.
            if (home && !(way == "phone" || way == "desk" && name != "study" || name == "words" && way in listOf("page", "wide"))) continue
            if (name == "every kind" && (home || way !in listOf("page", "wide", "reader desk"))) continue
            val decks = if (name == "study" && !home && way in listOf("page", "desk")) listOf(true, false) else listOf(name != "every kind")
            for (deck in decks) {
                val source = if (home) homed(text) else text
                val f = flowOf(GuideBook.read(source)!!, way, deck)
                cases += ParityCase("$name, $way${if (home) ", a home of its own" else ""}${if (deck) "" else ", no deck"}", input("chapters", way, source, deck), laid(f))
            }
        }
        val looked = book(chapter("look", "Looked up", section("loo/a", "Lookups", """{"type":"lookup","id":"s/1","of":"cannons","title":"Totals"}""", """{"type":"visual","id":"s/2","of":"cannons.panels"}""", """{"type":"lookup","id":"s/3","of":"small-world","cards":["Alpha Wisp"]}""")))
        val anyone = STATS.keys.toList()
        for (way in WAYS) cases += ParityCase("many Levels, $way", JsonObject(input("chapters", way, looked, true) + mapOf("extra" to strs(LEVELS), "main" to strs(anyone))), laid(flowOf(GuideBook.read(looked)!!, way, true, LEVELS, anyone)))
        val covered = STUDY.replaceFirst("\"chapters\"", "\"subtitle\":\"A person \u00b7 Top 8 \u00b7 Spring\",\"bigIdea\":\"$LONG\",\"chapters\"")
        for (way in WAYS) {
            for ((name, source) in listOf("study" to covered, "words" to WORDS)) if (name == "study" || way in listOf("page", "reader desk")) cases += ParityCase("the front, $name, $way", input("front", way, source, true), front(flowOf(GuideBook.read(source)!!, way, true)))
            for ((name, source, ways) in listOf(Triple("play", PLAY, listOf("page", "wide", "reader desk")), Triple("words", WORDS, listOf("page", "reader", "reader desk")), Triple("study", STUDY, listOf("desk")))) if (way in ways) cases += ParityCase("asked, $name, $way", input("asked", way, source, true), asked(flowOf(GuideBook.read(source)!!, way, true)))
        }
        val lines = listOf("""{"template":"custom","text":"$LONG","value":"3 of 4"}""", """{"template":"custom","text":"A line across the cover.","value":""}""", """{"template":"custom","text":"Under it.","value":"A figure far too wide to stand beside its words"}""", """{"template":"starter_second"}""", """{"template":"custom"}""")
        for ((i, line) in lines.withIndex()) {
            val source = WORDS.replaceFirst("\"chapters\"", "\"keyTagline\":$line,\"chapters\"")
            cases += ParityCase("a tagline $i", input("tagline", "page", source, true), pieces(listOf("page", "slides", "desk").map { flowOf(GuideBook.read(source)!!, it, true).coverFigure() }))
        }
        cases += shaken("guides laid out", "shaken") { i, source ->
            val f = flowOf(GuideBook.read(source)!!, WAYS[i % WAYS.size], i % 5 > 0)
            ParityCase("", input("chapters", WAYS[i % WAYS.size], source, i % 5 > 0), laid(f))
        }
        cases += shaken("guides asked", "shaken, asked") { i, source ->
            val op = if (i % 2 == 0) "asked" else "front"
            val f = flowOf(GuideBook.read(source)!!, WAYS[i / 2 % WAYS.size], true)
            ParityCase("", input(op, WAYS[i / 2 % WAYS.size], source, true), if (i % 2 == 0) asked(f) else front(f))
        }
        cases += ParityCase("words cut", buildJsonObject { put("op", "words"); put("heads", strs(HEADS)); put("words", strs(PHRASES)) }, buildJsonObject {
            put("whole", buildJsonArray { listOf(8, 20, 30, 200).forEach { n -> add(strs(HEADS.map { h -> BookFlow.whole(h) { it.length <= n } })) } })
            put("hyphen", buildJsonArray { listOf(1, 2, 3, 5, 8, 11).forEach { n -> add(JsonArray(PHRASES.map { w -> BookFlow.hyphenAt(w) { it.length <= n }?.let { JsonPrimitive(it) } ?: JsonNull })) } })
            put("continued", strs((HEADS + listOf("Alpha, one card.", "Why?! ", "[[Alpha Wisp]] **now**.")).map { BookFlow.continued(it) }))
            put("same", strs(listOf("The main line" to "the MAIN-line!", "a" to "b", "" to "?", "\u00c9" to "\u00e9").map { (a, b) -> BookFlow.same(a, b).toString() }))
        })
        return ParityLane("guide-flow", "com.kaiharimoto.mastertool.core.ai.report.book.BookFlow", cases)
    }
}

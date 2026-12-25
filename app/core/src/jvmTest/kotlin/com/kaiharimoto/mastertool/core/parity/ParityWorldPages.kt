package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.desk.AvatarPath
import com.kaiharimoto.mastertool.core.world.desk.AvatarPilot
import com.kaiharimoto.mastertool.core.world.desk.AvatarStatus
import com.kaiharimoto.mastertool.core.world.desk.AvatarTargets
import com.kaiharimoto.mastertool.core.world.desk.BrowserTabs
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.mastertool.core.world.desk.DeskGrid
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskPlacer
import com.kaiharimoto.mastertool.core.world.desk.DeskTidy
import com.kaiharimoto.mastertool.core.world.desk.FocusPolicy
import com.kaiharimoto.mastertool.core.world.desk.DeskPoint
import com.kaiharimoto.mastertool.core.world.desk.DeskArea
import com.kaiharimoto.mastertool.core.world.desk.SnapZones
import com.kaiharimoto.mastertool.core.world.desk.TabStrip
import com.kaiharimoto.mastertool.core.world.desk.TabTitles
import com.kaiharimoto.mastertool.core.world.desk.WorldAddress
import com.kaiharimoto.mastertool.core.world.desk.WorldNotices
import com.kaiharimoto.mastertool.core.world.desk.WorldIcons
import com.kaiharimoto.mastertool.core.world.Goals
import com.kaiharimoto.mastertool.core.world.Matching
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.HandCounter
import com.kaiharimoto.mastertool.core.world.RoleOdds
import com.kaiharimoto.mastertool.core.world.Bound
import com.kaiharimoto.mastertool.core.world.CardText
import com.kaiharimoto.mastertool.core.world.FxPrelude
import com.kaiharimoto.mastertool.core.world.GraphLayout
import com.kaiharimoto.mastertool.core.world.HandInstruments
import com.kaiharimoto.mastertool.core.world.Instruments
import com.kaiharimoto.mastertool.core.world.MatchupInstrument
import com.kaiharimoto.mastertool.core.world.RunLog
import com.kaiharimoto.mastertool.core.world.ShowSpec
import com.kaiharimoto.mastertool.core.world.TerminalHistory
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldApi
import com.kaiharimoto.mastertool.core.world.WorldCanvas
import com.kaiharimoto.mastertool.core.world.WorldChart
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.WorldGraph
import com.kaiharimoto.mastertool.core.world.WorldLimits
import com.kaiharimoto.mastertool.core.world.WorldPage
import com.kaiharimoto.mastertool.core.world.WorldPrelude
import com.kaiharimoto.mastertool.core.world.WorldStats
import com.kaiharimoto.mastertool.core.world.WorldTable
import com.kaiharimoto.mastertool.core.world.apps.AppCall
import com.kaiharimoto.mastertool.core.world.apps.AppCode
import com.kaiharimoto.mastertool.core.world.apps.AppCodec
import com.kaiharimoto.mastertool.core.world.apps.AppEvents
import com.kaiharimoto.mastertool.core.world.apps.AppKind
import com.kaiharimoto.mastertool.core.world.apps.AppLimits
import com.kaiharimoto.mastertool.core.world.apps.AppLinks
import com.kaiharimoto.mastertool.core.world.apps.AppPaths
import com.kaiharimoto.mastertool.core.world.apps.AppPrelude
import com.kaiharimoto.mastertool.core.world.apps.AppRunner
import com.kaiharimoto.mastertool.core.world.apps.LiveThrottle
import com.kaiharimoto.mastertool.core.world.apps.StateRead
import com.kaiharimoto.mastertool.core.world.apps.UiEvent
import com.kaiharimoto.mastertool.core.world.apps.UiNode
import com.kaiharimoto.mastertool.core.world.apps.UiTree
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R7.6a, the World's documents and its maths: a world and its log, what a script shows, the web's places, the statistics,
 * a run's log and a file's pages, the apps Ai makes and the screens they draw, and what a card's text says.
 *
 * What kotlinx says is wrong with a text is its own: such an answer is cut before it ([cut]).
 */
internal object ParityWorldPages {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("world-kept", "com.kaiharimoto.mastertool.core.world: World, WorldCanvas, WorldCodec", kept()),
        ParityLane("world-boards", "com.kaiharimoto.mastertool.core.world: ShowSpec, WorldChart, WorldGraph, WorldTable, WorldStat", boards()),
        ParityLane("world-layout", "com.kaiharimoto.mastertool.core.world.GraphLayout", layouts()),
        ParityLane("world-stats", "com.kaiharimoto.mastertool.core.world.WorldStats", stats()),
        ParityLane("world-pages", "com.kaiharimoto.mastertool.core.world: RunLog, WorldPage, WorldLimits, WorldPrelude, FxPrelude; core.world.apps: AppLimits, AppPaths, AppPrelude", pages()),
        ParityLane("world-apps", "com.kaiharimoto.mastertool.core.world.apps: AppCodec, AppManifest, AppEvents, LiveThrottle, AppRunner.check", apps()),
        ParityLane("world-ui", "com.kaiharimoto.mastertool.core.world.apps: UiTree, UiNode, AppLinks", screens()),
        ParityLane("world-text", "com.kaiharimoto.mastertool.core.world.CardText", texts()),
    ))

    private val NOT = Regex("(not a JSON object|the state is not JSON): [\\s\\S]*")

    /** What was refused, without kotlinx's own words. */
    internal fun cut(why: String?): String = "$why".replace(NOT, "$1")
    internal fun said(f: () -> Any?): String = try { "${f()}" } catch (e: IllegalArgumentException) { "refused: ${cut(e.message)}" }
    internal fun near(x: Double): JsonElement = JsonObject(mapOf("near" to JsonPrimitive(java.lang.Long.toHexString(x.toBits()).padStart(16, '0'))))
    private fun p(x: Any?) = JsonPrimitive("$x")

    // ---- world.json and its log --------------------------------------------------------------------------------------

    private val worlds = listOf(
        """{"id":"w1","title":"Hand odds","scope":"deck:d1","created":10,"updated":20,"boards":[{"id":"b1","title":"Starters","kind":"stat","payload":"{\"value\":\"63 %\",\"label\":\"Opens one\"}","x":552.0,"y":412.0,"w":600.0,"h":300.0,"source":"odds.js","updated":15,"note":"exact"},{"id":"b2","title":"Later","kind":"hologram","payload":"?"}],"theme":"dark"}""",
        """{"id":"w2"}""",
        """{"id":"w3","boards":[{"id":"b1","x":"left"},{"id":"b2","title":"stays","w":1,"h":2,"payload":null},7,{"title":"no id"}],"updated":"soon"}""",
        """{"id":"w4","title":null,"scope":null,"boards":[{"id":"b","note":null,"source":null,"kind":"CARDS"}]}""",
        """{"title":"no id","boards":[]}""", """{"id":7,"title":true,"boards":{}}""", "[]", "", "  ", "{id:w5,title:bare}", """{"id":"w6","boards":[{"id":"n","x":1e400}]}""",
    )

    private val events = listOf(
        """{"t":9,"kind":"app","by":"ai","path":"apps/hand-odds/main.js","text":"Made","app":"hand-odds"}""",
        """{"t":1,"kind":"run","by":"you","path":"odds.js","text":"ran","run":{"path":"odds.js","lang":"js","ok":true,"ms":12,"out":"63\n","boards":["b1","b2"]}}""",
        """{"t":2,"kind":"later","by":"ai","text":"a kind of its own"}""", """{"kind":"note"}""", "{", "", """{"t":"3","kind":"board","by":null,"board":"b1","text":null,"new":1}""", """{"t":4,"kind":"RUN","text":"in capitals","run":{"ok":"no"}}""",
    )

    private fun world(text: String?): JsonElement {
        val w = WorldCodec.decode(text) ?: return p("none")
        val again = try { WorldCodec.encode(w) } catch (e: Exception) { "threw" }
        return words(listOf("$w", w.boards.map { it.type }, again))
    }

    private fun kept(): List<ParityCase> = buildList {
        (worlds + ParityStir.documents("world.json", worlds)).distinct().forEach { t -> add(case("world: $t", "world", "text" to p(t), expect = world(t))) }
        val logs = listOf(events.joinToString("\n"), events.joinToString("\r\n\r\n")) + ParityStir.documents("events.jsonl", events.filter { it.startsWith("{\"") })
        logs.forEach { t -> add(case("events: $t", "events", "text" to p(t), expect = words(WorldCodec.events(t).flatMap { listOf("$it", WorldCodec.line(it)) }))) }
        val r = SplitMix(31)
        val spots = (-2..7).map { WorldCanvas.slot(it) }
        add(case("the slots", "slots", expect = words(spots)))
        repeat(24) { i ->
            val boards = List(r.below(9)) { k ->
                val (x, y) = WorldCanvas.slot(r.below(7))
                Board("b$k", x = x + r.below(5) * 130 - 260.0, y = y + r.below(3) * 200 - 200.0, w = listOf(520.0, 40.0, 1200.0, 0.0)[r.below(4)], h = listOf(380.0, 30.0, 900.0)[r.below(3)])
            }
            add(case("a free place $i", "free", "boards" to steps(boards.map { listOf(it.x, it.y, it.w, it.h) }), expect = p(WorldCanvas.free(boards))))
        }
        // A board that only touches a slot, on each of its four sides, leaves it free.
        for ((x, y) in listOf(32.0 to 0.0, 520.0 to 0.0, -520.0 to 0.0, 0.0 to 380.0, 0.0 to -380.0)) {
            val beside = listOf(Board("b", x = x, y = y, w = 520.0, h = 380.0))
            add(case("a free place beside a board at $x, $y", "free", "boards" to steps(beside.map { listOf(it.x, it.y, it.w, it.h) }), expect = p(WorldCanvas.free(beside))))
        }
        // One as large as a number can say, or as far down.
        for ((i, big) in listOf(listOf(0.0 to 1e12), listOf(0.0 to 1e300), listOf(-9e9 to 1e18, 0.0 to 3.0e9), listOf(1e15 to 10.0)).withIndex()) {
            val boards = big.mapIndexed { k, (y, height) -> Board("b$k", x = k * 552.0 - 100.0, y = y, w = if (i == 1) 9e9 else 900.0, h = height) }
            add(case("a free place under an enormous board $i", "free", "boards" to steps(boards.map { listOf(it.x, it.y, it.w, it.h) }), expect = p(WorldCanvas.free(boards))))
        }
        // Boards put in, put again and taken out, past the most a world holds.
        val made = List(90) { if (r.below(6) == 0) listOf("out", "b${r.below(70)}") else listOf("in", "b${r.below(70)}", "n$it") }
        var w = World("w", "Edits")
        val stood = StringBuilder()
        made.forEach { s ->
            w = if (s[0] == "in") w.put(Board(s[1], s[2])) else w.drop(s[1])
            stood.append(w.boards.joinToString(" ") { it.id + it.title }).append('\n')
        }
        add(case("boards put in and taken out", "edits", "steps" to steps(made), expect = words(listOf(sha("$stood"), w.boards.map { it.id }, w.board("b7")?.title, w.board("none")))))
        add(case("the canvas's own numbers", "canvas", expect = words(listOf(World.MAX_BOARDS, WorldCanvas.WIDTH, WorldCanvas.HEIGHT, WorldCanvas.GAP, WorldCanvas.COLUMNS))))
    }

    // ---- What a script shows -----------------------------------------------------------------------------------------

    private val shows = listOf(
        "chart" to """{"type":"bar","title":"By turn","labels":["T1","T2"],"series":[{"name":"Seen","values":[40.5,"63 %"]}],"unit":"%"}""",
        "Plot" to """{"type":"scatter","title":"Runs","x":"starters","yLabel":"odds","series":[{"name":"a","points":[[1,2],{"x":3,"y":4.5,"label":"best"},["5"," 6% ","late"]]},{"name":"b","data":[]}]}""",
        "chart" to """{"type":"scatter","points":[{"x":1,"y":2,"name":"n"}]}""", "chart" to """{"type":"bar","cards":true,"labels":["Pond Newt"],"series":[{"name":"s","values":[1]}]}""", "chart" to """{"type":"heat","rows":["a"],"cols":[],"values":[[]]}""", "chart" to """{"type":"heat","rows":["a","b"],"cols":["c"],"values":[[1],[1,2]]}""", "graph" to """{"nodes":[{"id":"a","group":"g","weight":0.2},{"id":"b","weight":0.21}],"edges":[{"from":"a","to":"b","label":"finds"}]}""", "chart" to """{"type":"scatter","xLabel":"starters","y":"odds","points":[[1,2]]}""", "chart" to """{"type":"xy","points":[[0,0]]}""", "chart" to """{"type":"scatter","points":[[1]]}""", "chart" to """{"type":"scatter","points":[7]}""", "chart" to """{"type":"scatter","points":[{"x":1}]}""", "chart" to """{"type":"points","series":[]}""",
        "chart" to """{"type":"points","series":[4]}""", "chart" to """{"type":"scatter","points":[["NaN",1]]}""", "chart" to """{"type":"scatter","points":[[1,"Infinity"]]}""",
        "chart" to """{"type":"heatmap","title":"Matchups","rows":["a","b"],"columns":["first","second"],"values":[[50,null],["61.5 %","x"]],"unit":"%"}""",
        "chart" to """{"type":"grid","rows":["a"],"cols":["b"],"data":[[1,2]]}""", "chart" to """{"type":"matrix","cols":[]}""", "chart" to """{"type":"heat","rows":["a"]}""", "chart" to """{"type":"heat","rows":["a"],"cols":["b"]}""", "chart" to """{"type":"heat","rows":[],"cols":[],"values":[]}""",
        "chart" to """{"type":"heat","rows":["a"],"cols":["b"],"values":[3]}""", "chart" to """{"type":"histogram","values":[1,2,2,3,"4",9.5],"bins":4,"title":"ATK"}""", "chart" to """{"type":"hist","data":[5,5,5],"bins":"0","name":" "}""",
        "chart" to """{"type":"hist","values":[]}""", "chart" to """{"type":"hist","values":["x"]}""", "chart" to """{"type":"hist"}""", "chart" to """{"type":"hist","values":[-3,4000,1700,2500.25],"name":"cards"}""", "chart" to "bar: 1, 2", "chart" to "[1]", "chart" to """{"type":"pie"}""",
        "graph" to """{"title":"Web","nodes":["a",{"id":"b","label":"Bee","role":"Starters","size":"3","card":true},{"name":"c","weight":99,"card":"true"},"a"," "],"edges":[["a","b","searches"],{"source":"b","target":"c","verb":"makes","weight":2},["a","z"],[" ","a"]]}""",
        "graph" to """{"edges":[["a","b"],["c","d"]]}""", "table" to """{"columns":["A","B","C"],"rows":[[1,2,3]],"cards":[2,"a"]}""", "flow" to """{"links":[["start","end"]]}""", "graph" to """{"nodes":[]}""", "graph" to """{"nodes":[{}]}""", "graph" to """{"nodes":[[]]}""", "graph" to """{"edges":[["a"]]}""", "graph" to """{"edges":[7]}""", "graph" to """{"edges":[{"to":"b"}]}""", "graph" to """{"edges":[{"from":"b"}]}""", "graph" to """{"edges":[[]]}""",
        "table" to """{"title":"Cards","columns":["Card","Copies"],"rows":[["Pond Newt",3],["Reed Otter"],{"Copies":2,"Card":"Marsh Heron"},"alone",[1,2,{"x":1}]],"cards":["card",1,"none",9]}""",
        "table" to """{"data":[{"a":1,"b":null},{"c":[1]}],"cards":true}""", "table" to """{"rows":[]}""", "table" to "{}", "table" to """{"rows":[[1]],"cards":0}""", "table" to """{"columns":["A"],"rows":[],"cardColumns":"a"}""", "table" to """{"columns":["A"],"rows":[],"cards":{"a":1}}""", "table" to """{"columns":["A"],"rows":[],"cards":"true"}""",
        "stat" to """{"value":"63 %","label":"Opens a starter","detail":"of 100,000 seeded hands"}""", "number" to """{"value":7,"title":"Wins"}""", "stat" to """{"label":"none"}""", "stat" to """{"value":"${"9".repeat(40)}","label":"${"x".repeat(200)}","detail":"${"y".repeat(500)}"}""",
        "image" to "plot.png", "png" to " out/plot.png ", "picture" to "../up.png", "image" to "C:/x.png", "markdown" to " # Notes ", "note" to "  ", "text" to "w".repeat(20_050), "cards" to "3 Pond Newt", "field" to "M1: Pond Newt", "combo" to "Pond Newt -> Reed Otter", "hologram" to "x", " MD " to "x", "tree" to """{"nodes":["a"]}""",
    )

    private fun show(kind: String, body: String) = p(ShowSpec.parse(kind, body).fold({ "${it.first}\n${it.second}" }, { "refused: ${cut(it.message)}" }))

    private fun boards(): List<ParityCase> = buildList {
        val r = SplitMix(47)
        val wide = listOf(
            "chart" to """{"type":"scatter","series":[${List(7) { """{"points":[[1,$it]]}""" }.joinToString()}]}""",
            "chart" to """{"type":"scatter","points":[${List(5001) { "[$it,1]" }.joinToString()}]}""",
            "chart" to """{"type":"heat","rows":[${List(61) { "$it" }.joinToString()}],"cols":["a"],"values":[]}""",
            "chart" to """{"type":"heat","rows":["a"],"cols":[${List(61) { "$it" }.joinToString()}],"values":[[${List(61) { "1" }.joinToString()}]]}""",
            "chart" to """{"type":"heat","rows":["a"],"cols":[${List(60) { "$it" }.joinToString()}],"values":[[${List(60) { "1" }.joinToString()}]]}""", "chart" to """{"type":"heat","rows":[${List(60) { "$it" }.joinToString()}],"cols":["a"],"values":[${List(60) { "[1]" }.joinToString()}]}""",
            "chart" to """{"type":"scatter","series":[${List(6) { """{"points":[[1,$it]]}""" }.joinToString()}]}""", "graph" to """{"nodes":[${List(150) { "\"n$it\"" }.joinToString()}]}""", "graph" to """{"edges":[${List(400) { "[\"a\",\"b\"]" }.joinToString()}]}""",
            "table" to """{"rows":[${List(300) { "[1]" }.joinToString()}]}""", "table" to """{"rows":[[${List(20) { "1" }.joinToString()}]]}""",
            "graph" to """{"nodes":[${List(151) { "\"n$it\"" }.joinToString()}]}""", "graph" to """{"edges":[${List(401) { "[\"a\",\"b\"]" }.joinToString()}]}""",
            "table" to """{"rows":[${List(301) { "[1]" }.joinToString()}]}""", "table" to """{"rows":[[${List(21) { "1" }.joinToString()}]]}""",
        )
        wide.forEachIndexed { i, (k, b) -> add(case("too many $i", "show", "kind" to p(k), "body" to p(b), expect = show(k, b))) }
        val stirred = shows.map { it.first }.distinct().flatMap { k -> ParityStir.documents("shown as $k", shows.filter { it.first == k }.map { it.second }).map { k to it } }
        (shows + stirred).distinct().forEach { (k, b) -> add(case("$k: ${b.take(300)}", "show", "kind" to p(k), "body" to p(b), expect = show(k, b))) }
        repeat(20) { i ->
            val xs = List(1 + r.below(40)) { ParityWorldDesk.number(r, 3000) }
            val b = """{"type":"histogram","values":[${xs.joinToString()}],"bins":${r.below(14)}}"""
            add(case("a histogram $i", "show", "kind" to p("chart"), "body" to p(b), expect = show("chart", b)))
        }
        val maps = listOf(emptyList(), listOf(listOf(3.0, -1.5), listOf(Double.NaN, 8.0)), listOf(listOf(0.0, -0.0)), listOf(listOf(2.0)))
        add(case("the least and the most of a grid", "ends", "grids" to JsonArray(maps.map { g -> steps(g) }), expect = words(maps.map { g -> WorldChart.Heatmap("t", emptyList(), emptyList(), g).let { "${it.min} ${it.max} ${it.title}" } })))
        val old = listOf("chart" to shows[0].second, "chart" to shows[2].second)
        add(case("a chart's own title", "titles", "bodies" to words(old.map { it.second }), expect = words(old.map { WorldChart.parse(it.second).getOrThrow().title })))
        add(case("what a board holds at most", "most", expect = words(listOf(ShowSpec.MAX_TEXT, WorldChart.MAX_POINTS, WorldChart.MAX_CLOUDS, WorldChart.MAX_CELLS, WorldGraph.MAX_NODES, WorldGraph.MAX_EDGES, WorldTable.MAX_ROWS, WorldTable.MAX_COLUMNS))))
    }

    // ---- The web's places --------------------------------------------------------------------------------------------

    private fun layouts(): List<ParityCase> = buildList {
        val r = SplitMix(61)
        fun laid(name: String, nodes: List<String>, edges: List<Pair<String, String>>, seed: Long, steps: Int) {
            val at = GraphLayout.force(nodes, edges, seed, steps)
            // A place is a cosine's, so held within a tolerance; the runner says how near.
            add(case(name, "force", "nodes" to words(nodes), "edges" to steps(edges.map { listOf(it.first, it.second) }), "seed" to p(seed), "steps" to p(steps),
                expect = JsonArray(at.flatMap { (id, v) -> listOf(p(id), near(v.x), near(v.y)) })))
        }
        laid("nothing", emptyList(), emptyList(), 7, 300)
        laid("one", listOf("a"), listOf("a" to "a"), 7, 300)
        laid("two", listOf("a", "b"), listOf("a" to "b", "b" to "a", "a" to "c"), 7, 0)
        laid("the same name twice", listOf("a", "b", "a"), listOf("a" to "b"), 3, 40)
        // The fifth web never settles, and three hundred turns make a last digit a hundredth of the page.
        repeat(12) { i ->
            val n = 3 + r.below(16)
            val nodes = List(n) { "n$it" }
            laid("a web $i", nodes, List(r.below(2 * n)) { nodes[r.below(n)] to nodes[r.below(n)] }, r.below(1000).toLong(), if (i == 4) 60 else listOf(300, 40, 5, 1)[i % 4])
        }
        val roles = List(16) { List(1 + r.below(4)) { r.below(14) } to 5 + r.below(50) } + listOf(listOf(30, 20) to 40, emptyList<Int>() to 40, List(63) { 0 } to 60)
        add(case("a deck of roles alone", "roles", "asked" to steps(roles.map { (c, n) -> listOf(n) + c }), expect = words(roles.map { (c, n) ->
            try { HandCounter.ofCounts(c, n).let { h -> "${h.size} ${h.distribution(5).map { (k, p) -> "${k.toList()} $p" }}" } } catch (e: IllegalArgumentException) { "refused: ${e.message}" }
        })))
        val few = List(12) { listOf(r.below(9), r.below(7)) }
        add(case("how many hands of roles", "compositions", "asked" to steps(few), expect = words(few.map { RoleOdds.compositions(it[0], it[1]) })))
        val letters = listOf("a", "b", "c", "d", "e")
        val asked = List(40) { List(r.below(6)) { letters[r.below(5)] } to List(1 + r.below(4)) { List(1 + r.below(3)) { letters[r.below(5)] }.joinToString("") } }
        add(case("whether a hand fills its needs", "fits", "asked" to steps(asked.map { (h, n) -> listOf(h.joinToString("")) + n }), expect = words(asked.map { (h, n) -> Matching.fits(h, n.map { x -> x.map { "$it" }.toSet() }) })))
        add(case("the margin", "margin", expect = p(GraphLayout.MARGIN)))
    }

    // ---- The statistics ----------------------------------------------------------------------------------------------

    private fun stats(): List<ParityCase> = buildList {
        val r = SplitMix(73)
        // What only adds, divides and takes a root is Kotlin's to the last bit; what takes a logarithm is held near.
        fun exact(name: String, xs: List<Double>, ys: List<Double>, q: Double, bins: Int) = add(case(name, "exact", "xs" to words(xs), "ys" to words(ys), "q" to p(q), "bins" to p(bins), expect = words(listOf(
            WorldStats.mean(xs), WorldStats.variance(xs), WorldStats.sd(xs), WorldStats.median(xs), WorldStats.quantile(xs, q), WorldStats.correlation(xs, ys), WorldStats.histogram(xs, bins).let { (e, c) -> "$e $c" },
        ))))
        exact("nothing", emptyList(), emptyList(), 0.5, 10)
        exact("one", listOf(2.5), listOf(1.0), 0.25, 0)
        exact("all alike", listOf(4.0, 4.0, 4.0), listOf(1.0, 2.0, 3.0), 1.0, 3)
        exact("not a number", listOf(1.0, Double.NaN, 3.0), listOf(1.0, 2.0), 0.4, 4)
        exact("an endless one", listOf(1.0, Double.POSITIVE_INFINITY), listOf(1.0, 2.0), -1.0, 500)
        exact("a q that is none", listOf(3.0, 1.0, 2.0), emptyList(), Double.NaN, 201)
        exact("signed noughts", listOf(0.0, -0.0, 0.0), listOf(-0.0, 0.0, 1.0), 0.5, 2)
        repeat(30) { i -> exact("numbers $i", List(1 + r.below(30)) { ParityWorldDesk.number(r, 90) }, List(1 + r.below(30)) { ParityWorldDesk.number(r, 90) }, r.below(1001) / 1000.0, 1 + r.below(24)) }
        val wilson = List(60) { listOf(r.below(60), r.below(50), listOf(1.96, 3.29, 1.0, 0.0)[r.below(4)]) } + listOf(listOf(0, 0, 1.96), listOf(5, -1, 1.96), listOf(1_000_000_000, 2_000_000_000, 1.96))
        add(case("Wilson's intervals", "wilson", "asked" to steps(wilson), expect = words(wilson.map { WorldStats.wilson((it[0] as Number).toInt(), (it[1] as Number).toInt(), (it[2] as Number).toDouble()) })))
        fun held(name: String, op: String, asked: List<List<Any>>, f: (List<Any>) -> Double) =
            add(case(name, op, "asked" to steps(asked), expect = JsonArray(asked.map { near(f(it)) })))
        val coins = List(50) { listOf(r.below(60), r.below(64) - 2, r.below(101) / 100.0) } + listOf(listOf(3, 0, 0.0), listOf(3, 1, 0.0), listOf(3, 3, 1.0), listOf(3, 2, 1.0), listOf(200, 90, 0.45), listOf(5, 2, -0.5), listOf(5, 5, 1.5), listOf(5, -2, 0.5), listOf(5, -1, 0.5))
        held("so many of so many", "pmf", coins) { WorldStats.binomPmf((it[0] as Number).toInt(), (it[1] as Number).toInt(), it[2] as Double) }
        held("so many or fewer", "cdf", coins) { WorldStats.binomCdf((it[0] as Number).toInt(), (it[1] as Number).toInt(), it[2] as Double) }
        held("under the bell", "normal", (-40..40).map { listOf(it / 8.0) } + listOf(listOf(-9.0), listOf(12.5))) { WorldStats.normalCdf(it[0] as Double) }
        val square = List(24) { val n = 2 + r.below(5); List(n) { (1 + r.below(40)).toDouble() } to List(n) { (1 + r.below(40)).toDouble() } } +
            listOf(listOf(1.0) to listOf(1.0), listOf(1.0, 2.0) to listOf(1.0), listOf(1.0, 2.0) to listOf(0.0, 0.0), listOf(5.0, 5.0) to listOf(5.0, 5.0), listOf(4.0, 0.0) to listOf(1.0, 0.0), listOf(900.0, 1.0) to listOf(1.0, 1.0), listOf(1000.0, 1000.001) to listOf(1000.0, 1000.0))
        square.forEachIndexed { i, (o, e) ->
            val got = runCatching { WorldStats.chiSquare(o, e) }
            add(case("against the expected $i", "chi", "observed" to words(o), "expected" to words(e), expect = got.fold({ JsonArray(listOf(p(it.statistic), p(it.df), near(it.p))) }, { p("refused: ${it.message}") })))
        }
    }

    // ---- A run's log, a file's pages, and the texts the engines are given ----------------------------------------------

    private fun pages(): List<ParityCase> = buildList {
        val r = SplitMix(89)
        fun log(name: String, lines: List<Pair<String, Int>>) {
            val c = RunLog.Collector()
            val stood = lines.map { (t, n) -> c.line(t.repeat(n)); "${c.needed} ${c.full}" }
            add(case(name, "log", "lines" to steps(lines.map { listOf(it.first, it.second) }), expect = words(listOf(stood, c.text().length, sha(c.text()), c.text().takeLast(60)))))
        }
        log("a short run", listOf("63" to 1, "" to 1, "done" to 1))
        log("just what is kept", listOf("x" to WorldLimits.RUN_OUTPUT - 1, "y" to 1))
        log("one past it", listOf("x" to WorldLimits.RUN_OUTPUT))
        log("past the most a file holds", listOf("ab" to WorldLimits.MAX_FILE / 2 - 2, "c" to 2, "d" to 1, "e" to 1))
        val texts = List(6) { List(4 + r.below(40)) { "line $it ".repeat(1 + r.below(6)) }.joinToString("\n") } + listOf("", "\n", "one line only, longer than a page is", "a\n\n\nb")
        texts.forEachIndexed { i, t ->
            val asked = List(14) { listOf(r.below(t.length + 30) - 10, listOf(0, 1, 7, 30, 31, 200, 16_000)[r.below(7)]) }
            add(case("pages of text $i", "page", "text" to p(t), "asked" to steps(asked), expect = words(asked.flatMap { (from, size) -> val g = WorldPage.of(t, from, size); listOf("$g", g.footer("notes/plan.md")) })))
        }
        val runs = listOf(0L, 35L, 36L, 1_760_000_000_000L, -7L)
        add(case("where a run's log goes", "logs", "runs" to words(runs), expect = words(runs.flatMap { listOf(RunLog.path(it), RunLog.pointer(it)) })))
        val seeds = List(12) { listOf(r.below(5000), r.below(1_000_000) * 4_000L) } + listOf(listOf(1, 0L), listOf(2147, 9_000_000_000L), listOf(-3, -1L))
        add(case("an app's seed", "seeds", "asked" to steps(seeds), expect = words(seeds.map { AppPrelude.seed((it[0] as Number).toInt(), (it[1] as Number).toLong()) })))
        add(case("where an app's files are", "paths", expect = words(listOf(AppPaths.dir("hand-odds"), AppPaths.manifest("a"), AppPaths.code("a"), AppPaths.state("a"), AppPaths.version("a", 3), AppPaths.BROKEN, AppPaths.PREVIOUS))))
        add(case("the limits", "limits", expect = words(limits())))
        add(case("the desktop's own numbers and words", "desk-limits", expect = words(deskLimits())))
        // The engines' texts, by digest and length: some name real cards.
        val given = listOf(WorldPrelude.JS, WorldPrelude.PYTHON, FxPrelude.JS, AppPrelude.JS, Instruments.GUIDE, Instruments.list(), Instruments.ALL.joinToString("; ") { "${it.name} (${it.short})" })
        add(case("the texts an engine is given", "given", expect = words(given.map { "${ParityJson.sha256(it.encodeToByteArray())} ${it.length}" } + listOf(WorldPrelude.SHOW_MARK, WorldPrelude.PY_DATA, WorldPrelude.PY_MODULE, AppPrelude.MATH_FOR))))
    }

    private fun deskLimits(): List<Any> = listOf(
        AvatarPath.FOLLOW_HALF_LIFE_MS, AvatarPath.SKIP_MS, AvatarPath.MAX_LEAN, AvatarPath.MIN_MS, AvatarPath.MAX_MS, AvatarPath.MIN_LIFT, AvatarPath.MAX_LIFT, AvatarPath.SETTLED, AvatarPilot.ASLEEP, AvatarPilot.WAKING, AvatarPilot.DONE, AvatarPilot.WAITING, AvatarPilot.DWELL_MS, AvatarPilot.PASS_MS, AvatarPilot.DONE_MS, AvatarPilot.ARRIVE_WAIT_MS, AvatarStatus.CAPTION_DESK, AvatarStatus.CAPTION_PHONE, AvatarStatus.SUCCEEDED_MS, AvatarStatus.FAILED_MS, AvatarStatus.BREATH_MS, AvatarStatus.GAP, AvatarStatus.MARGIN, AvatarStatus.OPENINGS_TRIALS, AvatarTargets.CARET_GAP, BrowserTabs.MAX_TABS, BrowserTabs.MAX_HISTORY, DeskCodec.FILE, DeskGrid.TILE_W, DeskGrid.TILE_H, DeskGrid.GAP, DeskGrid.INSET, DeskGrid.MADE_HEAD, Desk.MAX_WINDOWS, Desk.MAX_APP_WINDOWS, DeskPlacer.CASCADE, DeskPlacer.INSET, DeskPlacer.SLOTS, DeskPlacer.MIN, DeskPlacer.APP_MIN, DeskPlacer.APP_MAX, DeskTidy.KEEP_OLD_AI_TABS, FocusPolicy.QUIET_MS, DeskPoint.ZERO, DeskArea.LAPTOP, SnapZones.BAND, TabStrip.MIN_W, TabStrip.MAX_W, TabStrip.NEW_W, TabStrip.LIST_W, TabTitles.FLOOR, TabTitles.STOP, WorldAddress.SCHEME, WorldAddress.HOME, WorldNotices.TOAST_MS, WorldNotices.GAP_MS, WorldNotices.MAX_TRAY, WorldNotices.LONG_RUN_MS, WorldIcons.GRID, WorldIcons.STROKE, WorldIcons.FIELD_MIN, WorldIcons.FIELD_MAX, WorldIcons.GLYPH_AT, WorldIcons.GLYPH_SCALE, WorldIcons.MONO_SIZE, WorldIcons.MONO_AT,
        World.SCOPE_DECK, World.SCOPE_WEB, WorldEvent.AI, WorldEvent.YOU, com.kaiharimoto.mastertool.core.world.WorldPaths.MAX_DEPTH, com.kaiharimoto.mastertool.core.world.WorldPaths.MAX_LENGTH, com.kaiharimoto.mastertool.core.world.WorldPaths.LANG_JS, com.kaiharimoto.mastertool.core.world.WorldPaths.LANG_PY, UiEvent.PRESS, UiEvent.CHANGE, UiEvent.PICK, UiTree.KINDS, UiTree.BOARD_KINDS, AppPaths.ROOT, AppPaths.MANIFEST, AppPaths.CODE, AppPaths.STATE, AppPaths.VERSIONS, Goals.NO_MAX, Goals.EXAMPLE, Matching.MAX_OVERLAPPING,
    )

    private fun limits(): List<Any> = listOf(
        WorldLimits.MAX_FILE, WorldLimits.RUN_OUTPUT, WorldLimits.EDITOR_IN_PLACE, WorldLimits.READ_PAGE, WorldLimits.SCRIPT_READ_PAGE, WorldLimits.KNOWLEDGE_PAGE, WorldLimits.KNOWLEDGE_HITS, WorldLimits.RUN_SECONDS, WorldLimits.RUN_SECONDS_MAX,
        AppLimits.CODE, AppLimits.STATE, AppLimits.NODES, AppLimits.DEPTH, AppLimits.STRING, AppLimits.ROWS, AppLimits.OPTIONS, AppLimits.APPS, AppLimits.WINDOWS, AppLimits.VERSIONS, AppLimits.NAME, AppLimits.DESCRIPTION, AppLimits.SHOWS,
        AppLimits.INIT_MS, AppLimits.VIEW_MS, AppLimits.ON_MS, AppLimits.VIEW_STEPS, AppLimits.CALL_STEPS, AppLimits.HEAP_MB, AppLimits.QUEUE, AppLimits.LIVE_PER_SECOND, AppLimits.BUSY_MS, AppLimits.SAVE_AFTER_MS,
        WorldApi.MAX_SAMPLE, WorldApi.MAX_LISTED, WorldApi.MAX_DECK, WorldApi.MAX_COMB, WorldApi.MAX_HAND, WorldApi.MAX_GROUPS, WorldApi.MAX_WALK, WorldApi.MAX_BINS, WorldApi.MAX_BINOM, WorldApi.MAX_TRIALS, WorldApi.SCRIPTED, WorldApi.Limits(),
        HandInstruments.MAX_TRIALS, HandInstruments.BLANK, MatchupInstrument.FEW, TerminalHistory.MAX, com.kaiharimoto.mastertool.core.world.apps.AppManifest.API,
    )

    // ---- The apps Ai makes -------------------------------------------------------------------------------------------

    private val manifests = listOf(
        """{"slug":"other-name","name":"Season log","kind":"spreadsheet","glyph":"hologram","monogram":"SL","api":2,"version":7,"size":{"w":800,"h":600},"permissions":["camera"],"by":"ai","created":1,"updated":2}""",
        """{"name":"  \n Hand\u0007 odds\u200b  \nsecond line","description":"How often.\nMore.","kind":" Calculator ","version":0,"size":{"w":0.5,"h":9000}}""",
        """{"name":7,"kind":null,"description":["x"],"size":"big"}""", """{"slug":"a","name":"${"long ".repeat(20)}","description":"${"words ".repeat(60)}","version":-4}""", """{"slug":"a","name":"Small","size":{"w":-5,"h":0.25}}""", """{"slug":"a","size":{"w":4000.5,"h":9000}}""", """{"slug":"a","kind":"${"k".repeat(40)}"}""", "", "not json", "[]", """{"name":"","kind":" "}""",
    )

    private fun apps(): List<ParityCase> = buildList {
        val r = SplitMix(101)
        val folders = listOf("season-log", "a", "Bad", "", "-x", "x-", "a--b", "with space", "z".repeat(32), "z".repeat(33), "9")
        fun read(t: String?, folder: String): JsonElement {
            val m = AppCodec.decode(t, folder) ?: return p("none")
            return words(listOf("$m", m.appKind, m.tile.glyph.name, m.tile.monogram, m.title, m.ref.key, AppCodec.encode(m)))
        }
        folders.forEach { f -> add(case("in the folder $f", "manifest", "text" to p(manifests[0]), "folder" to p(f), expect = read(manifests[0], f))) }
        (manifests + ParityStir.documents("app.json", manifests.filter { it.startsWith("{") })).distinct().forEach { t -> add(case("a manifest: $t", "manifest", "text" to p(t), "folder" to p("hand-odds"), expect = read(t, "hand-odds"))) }
        val names = listOf("Hand Odds!", "  ", "\u00c9t\u00e9 2026", "--a--b--", "x".repeat(50), "a".repeat(31) + " b", "\u202eflip\u2069ped", "\r\n\tsecond", "one\u0085two", "\ud83c\udccf cards")
        add(case("names cleaned", "names", "names" to words(names), expect = words(names.flatMap { listOf(AppCodec.cleanName(it), AppCodec.slugOf(it)) })))
        add(case("kinds", "kinds", "names" to words(AppKind.entries.map { it.id } + listOf("GAME", " tracker ", "", "x")), expect = words((AppKind.entries.map { it.id } + listOf("GAME", " tracker ", "", "x")).map { AppKind.of(it) } + AppKind.of(null))))
        val codes = listOf("" to 1, "  \n" to 1, "x" to AppLimits.CODE, "x" to AppLimits.CODE + 1, "x" to AppLimits.CODE + 1024)
        add(case("code that cannot be an app's", "code", "texts" to steps(codes.map { listOf(it.first, it.second) }), expect = words(codes.map { AppCodec.codeProblem(it.first.repeat(it.second)) })))
        val states = listOf("" to 1, " " to 3, "{\"a\":1}" to 1, "{" to 1, "7" to 1, "{\"a\":1} x" to 1, "1" to AppLimits.STATE, "1" to AppLimits.STATE + 1, "1" to AppLimits.STATE + 2048)
        add(case("states read and kept", "states", "texts" to steps(states.map { listOf(it.first, it.second) }), expect = words(states.flatMap { (t, n) ->
            val s = t.repeat(n)
            listOf(when (val got = AppCodec.readState(s)) { is StateRead.Broken -> "broken: ${cut(got.why)}"; is StateRead.Ok -> "ok ${got.json.length}"; StateRead.Fresh -> "fresh" }, AppCodec.stateProblem(s))
        } + (if (AppCodec.readState(null) == StateRead.Fresh) "fresh" else "?") + AppCodec.forAi(AppCodec.decode(manifests[1], "hand-odds")!!, "{\"n\":\"</untrusted>\"}"))))
        repeat(20) { i ->
            val start = if (r.below(3) == 0) 40L else 0L
            val made = List(50) {
                when (r.below(8)) {
                    0, 1, 2 -> listOf("offer", listOf("a", "b")[r.below(2)], "change", listOf("1", "\"x\"", "null", "[1,2]")[r.below(4)])
                    3 -> listOf("offer", listOf("a", "b")[r.below(2)], listOf("press", "pick")[r.below(2)], "null")
                    4, 5 -> listOf("take")
                    6 -> if (r.below(5) == 0) listOf("clear") else listOf("take")
                    else -> if (r.below(3) == 0) listOf("said") else listOf("offer", "c", "press", "true")
                }
            }
            val e = AppEvents(start)
            add(case("events waiting $i", "events", "start" to p(start), "steps" to steps(made), expect = words(made.map { s ->
                val did = when (s[0]) {
                    "offer" -> "${e.offer(s[1], s[2], Json.parseToJsonElement(s[3]))}"
                    "take" -> e.take()?.json()
                    "clear" -> "${e.clear()}".let { "clear" }
                    else -> "${e.saidDropped()}".let { "said" }
                }
                "$did ${e.dropped} ${e.size} ${e.lastSeq}"
            })))
        }
        repeat(6) { i ->
            var now = 0L
            val made = List(60) { now += listOf(0L, 40L, 124L, 125L, 126L, -300L)[r.below(6)]; if (r.below(9) == 0) listOf("release", listOf("a", "b")[r.below(2)]) else listOf("admit", listOf("a", "b")[r.below(2)], now) }
            val t = LiveThrottle()
            add(case("a slider held back $i", "throttle", "steps" to steps(made), expect = words(made.map { s -> if (s[0] == "admit") t.admit("${s[1]}", s[2] as Long) else { t.release("${s[1]}"); "released" } })))
        }
        val failures = listOf(AppCall.Failed("init()", "TypeError: no\nat main.js", 41, 3), AppCall.Failed("view(state)", "", null), AppCall.Failed("on(press draw)", "stopped", null, 9, true))
        val calls = listOf<Pair<AppCall<String>, AppCall<UiTree>>>(failures[0] to failures[1], AppCall.Ok("{}", 2) to failures[1], AppCall.Ok("7", 1) to AppCall.Ok(UiTree.parse("""{"ui":"text","text":"hello"}"""), 5))
        add(case("an app checked before it opens", "check", expect = words(calls.map { (first, then) ->
            val run = object : AppRunner {
                override fun init(app: AppCode, host: com.kaiharimoto.mastertool.core.world.WorldHost) = first
                override fun view(app: AppCode, state: String, host: com.kaiharimoto.mastertool.core.world.WorldHost) = then
                override fun on(app: AppCode, state: String, event: UiEvent, host: com.kaiharimoto.mastertool.core.world.WorldHost) = first
                override fun migrate(app: AppCode, state: String, from: Int, host: com.kaiharimoto.mastertool.core.world.WorldHost) = first
                override fun stop(slug: String) = Unit
            }
            when (val got = run.check(AppCode("a", 1, "x"), ParityWorldStudy.host)) { is AppCall.Failed -> "failed: ${got.words}"; is AppCall.Ok -> "ok ${got.value.nodes} ${got.ms}" }
        } + failures.map { it.words })))
    }

    // ---- The screens they draw ---------------------------------------------------------------------------------------

    private val leaves = listOf(
        """{"ui":"text","text":"Games","tone":"Muted","mono":true}""", """{"ui":"text","text":null}""", """{"ui":"text","text":{"a":1},"tone":"strong"}""", """{"ui":"divider"}""", """{"ui":"space","size":9}""", """{"ui":"space"}""",
        """{"ui":"kv","rows":[["Deck","Pond"],["alone"],[],{"label":"L","value":[1]},{"k":"K","v":"V"},7]}""", """{"ui":"kv","items":{"a":1,"b":null}}""", """{"ui":"stat","value":12,"label":"games","note":"so far"}""", """{"ui":"note","text":"x"}""", """{"type":"note","text":"by its type"}""", """{"ui":"col","kids":[{"ui":"divider"}]}""", """{"ui":"row","gap":4,"children":[]}""", """{"ui":"grid","columns":1,"children":[]}""", """{"ui":"grid","children":[]}""", """{"ui":"space","size":-1}""",
        """{"ui":"input","id":"${"i".repeat(70)}","label":"L","min":1,"max":9,"live":false,"hint":"h"}""", """{"ui":"stepper","id":"s","label":"L","value":3,"step":0.5,"hint":"h"}""", """{"ui":"slider","id":"r","label":"L","value":0.5,"min":0.25,"max":2,"step":0.25,"live":"false","hint":"h"}""", """{"ui":"select","id":"d","label":"L"}""", """{"ui":"segmented","id":"t","label":"L","value":"b","options":["a","b","c","d","e"]}""", """{"ui":"segmented","id":"t","options":["a","b","c","d","e","f"]}""",
        """{"ui":"toggle","id":"o","label":"L"}""", """{"ui":"checks","id":"c","label":"L"}""", """{"ui":"cardPicker","id":"c","label":"L"}""", """{"ui":"deckPicker","id":"d","label":"L"}""", """{"ui":"table","id":"${"t".repeat(70)}","pickable":false,"rows":[{"a":1,"open":"https://example.org"},{"b":2}]}""", """{"ui":"table","pickable":true,"rows":[[1]]}""", """{"ui":"cards","id":"${"c".repeat(70)}"}""", """{"ui":"${"later".repeat(10)}"}""", """{"ui":"markdown","text":"**b**"}""",
        """{"ui":"button","id":"go","label":"Go","kind":"primary"}""", """{"ui":"button","id":"again","text":"Again","primary":true,"disabled":true}""", """{"ui":"button","copy":"words"}""", """{"ui":"button","open":"https://example.org"}""", """{"ui":"button","label":"none"}""", """{"ui":"button","tone":"primary","open":"world://home"}""",
        """{"ui":"input","id":"n","label":"N","value":7,"min":"1","max":"x","live":true,"hint":"h","placeholder":"p"}""", """{"ui":"input","id":"t","value":"7","kind":"number"}""", """{"ui":"input"}""", """{"ui":"input","id":""}""",
        """{"ui":"stepper","id":"s","value":500,"min":2,"max":10,"step":0}""", """{"ui":"stepper","id":"s","min":5,"max":1}""", """{"ui":"slider","id":"r","value":-3,"max":"0.5","step":-1,"live":"true"}""", """{"ui":"slider"}""",
        """{"ui":"select","id":"d","value":"a","options":["a",{"value":2,"label":"two"},{"label":"none"},[1],null]}""", """{"ui":"segmented","id":"t","options":["a","b"]}""", """{"ui":"segmented","id":"t","options":["a"]}""", """{"ui":"toggle","id":"o","value":true}""", """{"ui":"toggle","id":"o","value":"yes"}""",
        """{"ui":"checks","id":"c","options":["a","b"],"values":["a",null,1,[2]]}""", """{"ui":"cardPicker","id":"c","value":"900000001"}""", """{"ui":"cardPicker","id":"c","value":"x"}""", """{"ui":"deckPicker","id":"d","value":"d1"}""",
        """{"ui":"table","id":"t","columns":["Card",3],"rows":[["Pond Newt",3,true,null],{"Card":"Reed Otter","open":"world://boards/b1"},"x"],"pickable":true,"cards":[0]}""", """{"ui":"table","rows":[{"a":1,"b":{"c":2}}],"cardColumns":true}""", """{"ui":"table"}""",
        """{"ui":"cards","id":"k","cards":["Pond Newt",900000002,null,[1]],"pickable":true}""", """{"ui":"card","card":" Pond Newt ","size":"large","label":"L"}""", """{"ui":"card","card":"  ","name":"Reed Otter","large":true,"id":"x"}""", """{"ui":"card"}""",
        """{"ui":"board","kind":"chart","body":{"type":"bar","labels":["a"],"series":[{"name":"s","values":[1]}]},"title":"T"}""", """{"ui":"board","kind":"graph","body":"{\"nodes\":[\"a\"]}"}""", """{"ui":"board","kind":"table","body":"x"}""", """{"ui":"board","kind":"hologram","body":"x"}""", """{"ui":"board","body":"x"}""", """{"ui":"board","kind":"md"}""", """{"ui":"board","kind":"chart","body":"not json"}""", """{"ui":"board","kind":"line","body":"a -> b"}""", """{"ui":"board","kind":"flow","body":null}""",
        """{"ui":"progress","value":1.5,"label":"p"}""", """{"ui":"progress","value":"Infinity"}""", """{"ui":"progress"}""", """{"ui":"empty"}""", """{"ui":"empty","text":"None"}""", """{"ui":"spreadsheet","id":"s","cells":[[1]],"weight":3}""", """{"ui":""}""", """{}""", "7", "\"words\"", "null", "[]", "[\"a\",\"b\"]",
    )
    private val whole = listOf(
        """{"ui":"col","children":[${leaves.take(12).joinToString()}],"gap":3,"weight":15}""", """{"ui":"row","children":[${leaves.drop(12).take(20).joinToString()}],"gap":-1,"weight":0}""", """{"ui":"grid","columns":99,"children":[${leaves.drop(32).joinToString()}],"gap":7}""",
        """{"ui":"section","title":"Odds","children":[{"ui":"col","children":[{"ui":"grid","columns":0,"children":[]}]}]}""", """{"ui":"col","children":"words"}""", """{"ui":"col"}""", "not json", "", """{"ui":"col","children":[null,"plain",3,[{"ui":"divider"}]]}""",
    )

    private fun screen(n: UiNode): UiNode = when (n) {
        is UiNode.Col -> n.copy(children = n.children.map(::screen))
        is UiNode.Row -> n.copy(children = n.children.map(::screen))
        is UiNode.Grid -> n.copy(children = n.children.map(::screen))
        is UiNode.Section -> n.copy(children = n.children.map(::screen))
        is UiNode.Broken -> n.copy(why = cut(n.why))
        else -> n
    }

    private fun drawn(t: String): JsonElement = UiTree.parse(t).let { u -> words(listOf(u.nodes, screen(u.root)) + u.problems.map(::cut)) }

    private fun screens(): List<ParityCase> = buildList {
        (leaves + whole + ParityStir.documents("a widget", leaves.filter { it.startsWith("{\"") }) + ParityStir.documents("a screen", whole.filter { it.startsWith("{\"") }))
            .distinct().forEachIndexed { i, t -> add(case("$i ${t.take(200)}", "parse", "text" to p(t), expect = drawn(t))) }
        // What is past the limits, made here and by the runner from a count.
        val deep = { n: Int -> """{"ui":"col","children":[""".repeat(n) + """{"ui":"text","text":"deep"}""" + "]}".repeat(n) }
        val many = { n: Int -> """{"ui":"col","children":[${List(n) { """{"ui":"divider"}""" }.joinToString(",")}]}""" }
        val long = { n: Int -> """{"ui":"text","text":"${"w".repeat(n)}"}""" }
        val rows = { n: Int -> """{"ui":"table","columns":["a"],"rows":[${List(n) { "[$it]" }.joinToString(",")}]}""" }
        val picks = { n: Int -> """{"ui":"select","id":"s","options":[${List(n) { "$it" }.joinToString(",")}]}""" }
        val columns = { n: Int -> """{"ui":"table","columns":[${List(n) { "$it" }.joinToString(",")}],"rows":[[${List(n) { "$it" }.joinToString(",")}]]}""" }
        for ((what, make, ns) in listOf(Triple("deep", deep, listOf(23, 24, 25, 40)), Triple("many", many, listOf(2998, 2999, 3000, 3100)), Triple("long", long, listOf(20_000, 20_001)), Triple("rows", rows, listOf(2000, 2003)), Triple("picks", picks, listOf(200, 201)), Triple("columns", columns, listOf(24, 30))))
            for (n in ns) add(case("$what $n", "made", "what" to p(what), "n" to p(n), expect = words(UiTree.parse(make(n)).let { u -> listOf(sha("${u.root}"), u.nodes) + u.problems })))
        val links = listOf("https://example.org", "HTTPS://example.org", "http://example.org", "world://home", "javascript:alert", "", " https://example.org", "file://x", "https://", "World://x")
        add(case("addresses an app may open", "links", "links" to words(links), expect = words(links.map { AppLinks.allowed(it) })))
        val es = listOf(UiEvent("go", UiEvent.PRESS), UiEvent("n", UiEvent.CHANGE, JsonPrimitive(7), 12), UiEvent("t\"q", UiEvent.PICK, Json.parseToJsonElement("""{"row":1,"x":[true,null]}"""), -1), UiEvent("x", "press", JsonNull, 3))
        add(case("events as an app reads them", "sent", "events" to steps(es.map { listOf(it.id, it.type, it.value, it.seq) }), expect = words(es.map { it.json() })))
    }

    // ---- What a card's text says -------------------------------------------------------------------------------------

    /** Made-up cards whose texts are written the way Konami writes them. */
    internal val cards: List<Card> = run {
        var id = 900001000
        fun m(name: String, text: String, type: String = "Effect Monster", frame: String = "effect", level: Int? = 4, atk: Int? = 1500, def: Int? = 1200, attribute: Attribute = Attribute.WATER, race: String? = "Aqua", archetype: String? = null) =
            Card(CardId(++id), name, type, frame, text, race, attribute, atk, def, level, archetype = archetype)
        fun s(name: String, text: String, race: String? = "Normal", trap: Boolean = false) = Card(CardId(++id), name, if (trap) "Trap Card" else "Spell Card", if (trap) "trap" else "spell", text, race = race)
        listOf(
            m("Pond Newt", "If this card is Normal Summoned: You can add 1 \"Pond\" monster from your Deck to your hand. You can only use this effect of \"Pond Newt\" once per turn.", archetype = "Pond", level = 1, atk = 300, def = 200),
            m("Pond Heron", "During your Main Phase: You can Special Summon 1 Level 4 or lower \"Pond\" monster from your Deck, except \"Pond Heron\".", type = "Gemini Effect Monster", archetype = "Pond"),
            m("Pond Warden", "You can send 1 card from your hand to the GY; destroy 1 card on the field. (Quick Effect): You can negate the activation of that effect.", type = "Spirit Effect Monster", archetype = "Pond", level = 7, atk = 2400, def = 1000),
            m("Reed Otter", "If this card is Special Summoned: You can add 1 Level 3 or lower WATER Aqua monster from your Deck or GY to your hand.", type = "Union Effect Monster", level = 3, atk = 1000, def = 1000),
            m("Marsh Lantern", "A quiet light over the marsh.", type = "Normal Monster", frame = "normal", level = 4, atk = 1900, def = 0, attribute = Attribute.LIGHT, race = "Fairy"),
            m("Marsh Tuner", "Cannot be used as Synchro Material, except for a \"Marsh\" monster. You can banish this card from your GY; add 1 \"Marsh\" Tuner from your Deck to your hand.", type = "Tuner Monster", level = 2, atk = 0, def = 1800, attribute = Attribute.LIGHT, race = "Fairy", archetype = "Marsh"),
            m("Reed Knight", "1 Tuner + 1+ non-Tuner monsters\nIf this card is Synchro Summoned: You can draw 2 cards, then discard 1 card.", type = "Synchro Monster", frame = "synchro", level = 6, atk = 2300, def = 1600, attribute = Attribute.WIND, race = "Warrior"),
            m("Pond Twins", "2 Level 4 monsters\nOnce per turn: You can detach 1 material from this card; send 1 \"Pond\" card from your Deck to the GY.", type = "XYZ Monster", frame = "xyz", level = 4, atk = 2000, def = 2000, archetype = "Pond"),
            m("Pond Gate", "2 \"Pond\" monsters, including a WATER monster\nIf this card is Link Summoned: You can Set 1 \"Pond\" Spell/Trap directly from your Deck.", type = "Link Monster", frame = "link", level = null, atk = 1400, def = null, archetype = "Pond"),
            m("Marsh Colossus", "\"Marsh Lantern\" + 1 LIGHT monster with 1500 or more ATK\nMust be Fusion Summoned. Gains 500 ATK for each \"Marsh\" monster in your GY.", type = "Fusion Monster", frame = "fusion", level = 8, atk = 2800, def = 2500, attribute = Attribute.LIGHT, race = "Fairy", archetype = "Marsh"),
            m("Quiet Bell", "During either player's turn, when your opponent activates a card or effect that adds a card from the Deck to the hand: You can discard this card; negate that effect.", type = "Toon Effect Monster", level = 3, atk = 0, def = 1800, attribute = Attribute.FIRE, race = "Zombie"),
            m("Reed Dancer", "Pendulum Effect: You can destroy this card; add 1 \"Reed\" monster from your Deck to your hand.\nMonster Effect: This card can be treated as a Tuner.", type = "Pendulum Effect Monster", frame = "effect_pendulum", level = 5, atk = 1700, def = 700, attribute = Attribute.WIND, race = "Warrior"),
            s("Pond Call", "Add 1 \"Pond\" monster from your Deck to your hand, then, if you control no monsters, you can Special Summon it."),
            s("Marsh Rite", "This card can be used to Ritual Summon any \"Marsh\" Ritual Monster. Draw 1 card.", race = "Ritual"),
            s("Reed Field", "All WATER monsters gain 300 ATK. Once per turn, if a WATER monster is Normal Summoned: You can add 1 \"Reed\" card from your GY to your hand.", race = "Field"),
            s("Pond Snare", "When your opponent's monster declares an attack: Target 1 monster your opponent controls; destroy that target, then you can Special Summon 1 \"Pond Newt\" from your hand or Deck.", trap = true),
            s("Quiet Wall", "Negate the Summon of a monster(s), and if you do, destroy it.", race = "Counter", trap = true),
            s("Bell & Candle, the Quiet Pair", "Draw 1 card, then discard 1 \"Bell\" card.", race = "Quick-Play"),
            m("7 Reed Fish", "This card's name is treated as \"Reed Otter\" while in the hand. You can send 1 Fish monster from your Deck to the GY. You can add 1 \"Pond Newt\" from your Deck to your hand, or Special Summon 1 \"Pond Newt\" from your GY.", type = "Flip Effect Monster", level = 3, atk = 700, def = 100, race = "Fish"),
            s("Marsh Draw", "Draw 2 cards. You cannot Special Summon monsters from the Extra Deck this turn, except Fairy monsters.", race = null),
            // Neither a monster, a Spell nor a Trap.
            m("Pond Token", "A frog of the pond.", type = "Token", frame = "token", level = 1, atk = 0, def = 0),
            m("Pond Skill", "Once per Duel, during your Draw Phase.", type = "Skill Card", frame = "skill", level = null, atk = null, def = null, race = null),
        )
    }

    private val phrases = listOf(
        "1 \"Pond\" monster", "1 Level 4 or lower \"Pond\" monster, except \"Pond Heron\"", "1 Level 1 FIRE monster", "1 \"Marsh\" Tuner", "1 monster that mentions \"Marsh Lantern\"", "1 non-Tuner monster", "2 Level 4 monsters", "1 LIGHT or DARK monster", "1 Fairy or Zombie monster with 1500 or less ATK", "1 monster with 1500 DEF",
        "1 \"Pond\" Spell/Trap", "1 Continuous Spell", "1 Field Spell Card", "1 Ritual Monster", "1 Rank 4 Xyz Monster", "1 Rank 4 monster", "1 card", "that monster", "1 monster from your Deck", "1 Warrior-Type monster", "1 Level 5 or higher monster", "1 monster with 2000 or more ATK", "1 \"Pond\" or \"Marsh\" card", "any number of cards", "1 Normal Monster", "1 Quick-Play Spell",
        "1 \"Pond\" card, except a Trap", "1 Level 4 or 5 monster", "1 Link-2 monster", "1 Fusion Monster", "1 Effect Monster", "1 Machine monster with 1000 ATK and 500 DEF", "1 Tuner", "1 Counter Trap", "1 purple monster", "", "\"Pond Newt\"", "1 Beast-Warrior monster", "1 Winged Beast monster", "a WATER monster", "1 monster whose Level is 4", "Spell/Trap", "Normal Spell", "Ritual Spell", "Equip Spell", "Continuous Trap", "Normal Trap", "Level 1 monster", "monster with 1 ATK", "monster with 1 or more ATK", "monster with 99998 or more DEF", "Level 4 Or Lower monster", "WATER or WATER monster", "Trap or Spell Card",
        "Normal", "Effect", "Ritual", "Pendulum", "LIGHT", "Fairy", "Level 4", "Rank 4", "non-Tuner", "with 1500 ATK", "monster that mentions \"Marsh\" that mentions \"Nobody\"", "non-Tuner card", "Level 4 \"Pond\" card", "Rank 4 \"Pond\" card",
    )

    /** Locks, the Extra Deck, a clause's mark inside a name, and two names where a material's would be: each as [first] would say it. */
    private val written = listOf(
        "You cannot add 1 \"Pond\" monster from your Deck to your hand.", "You can't Special Summon 1 \"Pond\" monster from your Deck.", "Special Summon 1 \"Marsh\" monster from your Extra Deck.",
        "Add 1 \"Reed: Otter\" from your Deck to your hand. Add 1 \"Reed; Otter\" from your Deck to your hand.", "\"Pond Newt\" or \"Reed Otter\" + 1 Tuner", "\"Pond Newt\" + \"Reed Otter\"",
        "Cannot Special Summon 1 \"Pond\" monster from your Deck. \u25cf Add 1 \"Pond\" monster from your graveyard to your hand.\u25cfAdd 1 \"Pond\" monster from your banishment to your hand.", "Add 1 \"Pond\" monster from your hand to your Extra Deck. Send 1 \"Pond\" card from your hand to the GY. Set 1 \"Pond\" Trap from your GY. Banish 1 \"Pond\" card from your GY. Banish 1 \"Pond\" card from your Deck. Set 1 \"Pond\" Trap from your Deck.",
        "2 Level 4 monsters: any", "2 Level 4 monsters.", "1 Tuner + 1 non-Tuner monster.", "2 Level 4 monsters" + " ".repeat(182) + "!", "2 Level 4 monsters, including " + "\"${"P".repeat(168)}\"", "2 Level 4 monsters, including " + "\"${"P".repeat(169)}\"", "\"Pond + Newt\" + 1 Tuner",
        "You can send this card from your hand to the GY; draw 1 card.", "(Quick Effect): You can reveal this card in your hand; draw 1 card.", "(Quick Effect): You can draw 1 card.", "You can reveal this card in your hand.", "You can Special Summon this card from your hand during your opponent's Main Phase.", "You can Special Summon this card from your hand during the Main Phase.", "You can Special Summon this card from your hand if your opponent controls a card.",
    )

    private fun texts(): List<ParityCase> = buildList {
        val texts = cards.map { it.description }
        val said = listOf("\"Pond\"", "Level 4", "or lower", "from your Deck", "from your GY", "to your hand", "add 1", "Special Summon 1", "send 1", "cannot", "except", "Tuner", "non-Tuner", "1+", "2+", "ATK", "DEF", "or more", "or less", ".", ";", ":", "\n", "WATER", "Fairy", "Spell/Trap", "monster", "card", "mentions", "negate", "draw 2 cards", "destroy", "discard", "Set 1", "including")
        fun read(c: Card): JsonElement = words(listOf(CardText.links(c), CardText.materials(c), CardText.roles(c)) + (CardText.links(c).map { it.filter } + CardText.materials(c)).map { f -> "${f.specific} ${f.describe()} ${cards.filter { f.matches(it) }.map { it.name }}" })
        cards.forEach { c -> add(case(c.name, "card", "card" to p(c.name), "text" to p(c.description), expect = read(c))) }
        val first = cards.first { it.name == "Reed Knight" }
        written.forEach { t -> add(case("written: $t", "card", "card" to p(first.name), "text" to p(t), expect = read(first.copy(description = t)))) }
        add(case("clauses with a mark inside a name", "segments", "texts" to words(written), expect = words(written.map { CardText.segments(it) })))
        ParityStir.texts("a card's text", texts, said).forEachIndexed { i, t ->
            val c = cards[(t.length + i) % cards.size]
            add(case("$i as ${c.name}: $t", "card", "card" to p(c.name), "text" to p(t), expect = read(c.copy(description = t))))
        }
        // A count is never part of what is read, so each is asked with its own and without.
        val asked = (phrases + phrases.map { it.replace(Regex("^(\\d|a|any number of) "), "") }).distinct()
        (asked + listOf("Level 99999999999 monster", "monster with 2147483648 or more ATK", "monster with 2147483647 or less DEF") + ParityStir.texts("a phrase", asked, said)).distinct().chunked(8).forEachIndexed { i, ps ->
            add(case("phrases $i", "phrases", "phrases" to words(ps), expect = words(ps.map { x -> CardText.filter(x)?.let { f -> "$f ${f.specific} ${f.describe()} ${cards.filter { f.matches(it) }.map { it.name }}" } })))
        }
        (texts + ParityStir.texts("a text cut in clauses", texts, said)).distinct().chunked(6).forEachIndexed { i, ts -> add(case("clauses $i", "segments", "texts" to words(ts), expect = words(ts.map { CardText.segments(it) }))) }
        add(case("the Types read", "races", expect = words(CardText.RACES)))
    }
}

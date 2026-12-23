package com.kaiharimoto.mastertool.studio

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.BoardKind
import com.kaiharimoto.mastertool.core.world.RunRecord
import com.kaiharimoto.mastertool.core.world.ShowSpec
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCanvas
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.world.TermLine
import java.awt.Color
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlin.random.Random
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * `--world=demo` (1.0.97): a world seeded straight onto Ai World's page — files, a run's lines, the activity, a short
 * conversation in Thoughts and one board of every kind — so the page can be photographed without a model.
 * `--world=fresh` seeds a world with nothing in it yet, for the fresh desktop. The desktop's own scenes are
 * `--world-desk=…` (`DeskStudio.kt`).
 */
internal fun studioWorld(h: NeueHolders, map: Map<String, String>) {
    if (map["world"] == "fresh") {
        val now = System.currentTimeMillis()
        val w = World(id = "wfresh", title = "lab openings", scope = h.builder.deckId?.let { World.SCOPE_DECK + it }, created = now, updated = now)
        // A desk left by an earlier run is not this picture's.
        File(h.world.dir, "${w.id}/desk.json").delete()
        h.world.seed(w, mapOf("README.md" to "# lab openings\n"), emptyList(), emptyList(), null)
        println("[neue-studio] world: fresh")
        return
    }
    val now = System.currentTimeMillis()
    val index = h.builder.index
    // The builder's cards, by name, so the boards that draw art draw real cards.
    val names = h.builder.deck.main.mapNotNull { index.byId(it)?.name }.distinct().ifEmpty {
        listOf("Ash Blossom & Joyous Spring", "Maxx \"C\"", "Infinite Impermanence", "Called by the Grave", "Triple Tactics Talent", "Pot of Prosperity")
    }
    fun n(i: Int) = names[i % names.size]
    fun q(s: String) = s.replace("\\", "\\\\").replace("\"", "\\\"")

    // `--world-names=made-up`: no real deck's name in the picture, for the Rust rewrite's fixtures.
    val field = (if (map["world-names"] == "made-up") listOf("Us", "Pond", "Marsh", "Kiln", "Reed") else listOf("Us", "Maliss", "Mitsurugi", "Ryzeal", "Yummy")).joinToString(",") { "\"$it\"" }

    val specs = listOf(
        Triple("stat", "Opens a starter", """{"value":"63.4%","label":"Opens a starter","detail":"Of 100,000 seeded five-card hands, going first. 1 in 8 opens two."}"""),
        Triple("chart", "Starters seen", """{"type":"hbar","cards":true,"title":"","labels":["${q(n(0))}","${q(n(1))}","${q(n(2))}","${q(n(3))}","${q(n(4))}"],"series":[{"name":"in hand","values":[38.1,33.2,29.8,21.4,12.9]},{"name":"live","values":[31.0,30.1,22.6,18.9,10.2]}],"unit":"%"}"""),
        Triple("chart", "Hand strength", run {
            val r = Random(11)
            val a = (0 until 70).joinToString(",") { val x = r.nextDouble() * 10; "[${"%.2f".format(x)},${"%.2f".format(x * 0.7 + r.nextDouble() * 3)}]" }
            val b = (0 until 40).joinToString(",") { val x = r.nextDouble() * 10; "[${"%.2f".format(x)},${"%.2f".format(2 + r.nextDouble() * 4)}]" }
            """{"type":"scatter","title":"","x":"starters","y":"end board","series":[{"name":"going first","points":[$a]},{"name":"going second","points":[$b]}]}"""
        }),
        Triple("chart", "Matchups", """{"type":"heatmap","title":"","rows":[$field],"cols":[$field],"values":[[50,46,58,61,55],[54,50,52,48,60],[42,48,50,57,51],[39,52,43,50,47],[45,40,49,53,50]],"unit":"%"}"""),
        Triple("graph", "Who finds whom", """{"nodes":[{"id":"a","label":"${q(n(0))}","group":"Starter","card":"true"},{"id":"b","label":"${q(n(1))}","group":"Starter","card":"true"},{"id":"c","label":"${q(n(2))}","group":"Extender","card":"true"},{"id":"d","label":"${q(n(3))}","group":"Extender","card":"true"},{"id":"e","label":"${q(n(4))}","group":"Payoff","card":"true"},{"id":"f","label":"Link 2","group":"Payoff"},{"id":"g","label":"End board","group":"Payoff"}],"edges":[["a","c","searches"],["b","c","summons"],["c","d","adds"],["a","f","links"],["d","f","links"],["f","e","revives"],["e","g","makes"],["b","d","sends"]]}"""),
        Triple("flow", "The main line", """{"nodes":[{"id":"Normal ${q(n(0))}","group":"Starter"},{"id":"Search ${q(n(2))}","group":"Extender"},{"id":"Special ${q(n(3))}","group":"Extender"},{"id":"Link 2","group":"Payoff"},{"id":"Revive ${q(n(4))}","group":"Payoff"},{"id":"Rank 4","group":"Payoff"},{"id":"End: 2 interruptions","group":"Payoff"}],"edges":[["Normal ${q(n(0))}","Search ${q(n(2))}","effect"],["Normal ${q(n(0))}","Special ${q(n(3))}","material"],["Search ${q(n(2))}","Link 2"],["Special ${q(n(3))}","Link 2"],["Link 2","Revive ${q(n(4))}"],["Revive ${q(n(4))}","Rank 4"],["Rank 4","End: 2 interruptions"],["Link 2","End: 2 interruptions","negate"]]}"""),
        Triple("table", "Every card", run {
            val rows = (0 until 14).joinToString(",") { i ->
                """["${q(n(i))}",${3 - i % 3},"${"%.1f".format(40.0 - i * 2.3)}%","${listOf("Starter", "Extender", "Hand trap", "Brick")[i % 4]}","${"%.2f".format(1.0 - i * 0.05)}"]"""
            }
            """{"columns":["Card","Copies","Opens","Role","Value"],"rows":[$rows],"cards":["Card"]}"""
        }),
        Triple("chart", "Starters by turn", """{"type":"line","title":"","labels":["T1","T2","T3","T4","T5"],"series":[{"name":"going first","values":[63,71,78,83,87]},{"name":"going second","values":[68,75,81,85,89]}],"unit":"%"}"""),
        Triple("chart", "What a hand holds", """{"type":"stacked","title":"","labels":["0","1","2","3+"],"series":[{"name":"starters","values":[36,41,17,6]},{"name":"hand traps","values":[22,30,12,4]},{"name":"bricks","values":[12,9,4,1]}]}"""),
        Triple("cards", "The core", "Starters: 3 ${n(0)}, 3 ${n(1)}\nExtenders: 2 ${n(2)}, 1 ${n(3)}\nPayoff: 1 ${n(4)}"),
        Triple("board", "The end board", "Monsters: ${n(4)}, -, ${n(2)}, -, -\nSpells/Traps: ${n(5)} (set), -, -, -, -\nHand: ${n(1)}\nGY: ${n(0)}, ${n(3)}"),
        Triple("line", "The main line, step by step", "1. [[${n(0)}]] Normal Summon\n2. [[${n(2)}]] searched by its effect\n3. [[${n(3)}]] Special Summoned\n4. [[${n(4)}]] revived: two interruptions"),
        Triple("image", "Hands, pictured", "out/hands.png"),
        Triple("markdown", "What I found", "## Openings\n\nThe deck opens a starter in **63 %** of hands, but only **41 %** of those survive one hand trap.\n\n- [[${n(0)}]] is the best single card: it starts every line.\n- Two copies of [[${n(5)}]] would lift the survival rate by about 4 points.\n\n| Change | Opens | Survives |\n| --- | ---: | ---: |\n| As is | 63% | 41% |\n| +1 ${n(5)} | 66% | 45% |"),
    )
    var boards = emptyList<Board>()
    specs.forEachIndexed { i, (kind, title, body) ->
        val (k, payload) = ShowSpec.parse(kind, body).getOrElse { throw IllegalStateException("studio board $title: ${it.message}") }
        val (x, y) = WorldCanvas.slot(i)
        val note = when (k) {
            BoardKind.STAT -> "Seeded so it can be run again and agree."
            BoardKind.GRAPH -> "Arrows are what a card does to reach the next."
            else -> ""
        }
        boards = boards + Board("b${i + 1}", title, k.id, payload, x, y, source = "openings.js", updated = now, note = note)
    }
    // A board from a newer build, and one whose payload no longer reads: both are said in words.
    run {
        val (x, y) = WorldCanvas.slot(boards.size)
        boards = boards + Board("b${boards.size + 1}", "From a newer build", "timeline", "{}", x, y, updated = now)
        val (x2, y2) = WorldCanvas.slot(boards.size)
        boards = boards + Board("b${boards.size + 1}", "Half-written chart", BoardKind.CHART.id, "{\"type\":\"bar\"", x2, y2, updated = now)
    }
    // `--world-boards=<file>`: more boards, the ways a chart may be that no study makes, for the Rust rewrite's fixtures.
    map["world-boards"]?.let { file ->
        Json.parseToJsonElement(File(file).readText()).jsonArray.map { it.jsonObject }.forEach { o ->
            fun of(key: String) = o.getValue(key).jsonPrimitive.content
            val body = (0 until 3).fold(of("body")) { text, i -> text.replace("@$i@", q(n(i))) }
            val payload = ShowSpec.parse(of("kind"), body).fold({ it.second }, { body })
            val (x, y) = WorldCanvas.slot(boards.size)
            boards = boards + Board("b${boards.size + 1}", of("title"), of("kind"), payload, x, y, updated = now)
        }
    }
    val w = World(id = "wstudio", title = "${h.builder.deckName} openings", scope = h.builder.deckId?.let { World.SCOPE_DECK + it }, created = now, updated = now, boards = boards, open = "openings.js")
    val script = """
// How often does the deck open a starter? 100,000 seeded hands, going first.
var deck = ygo.deck();
var starters = deck.groups.Starters || [];
var r = ygo.rng(7);

var opens = 0, two = 0;
for (var i = 0; i < 100000; i++) {
  var hand = ygo.hand(deck.main, r, 5);
  var n = hand.filter(function (c) { return starters.indexOf(c) >= 0; }).length;
  if (n > 0) opens++;
  if (n > 1) two++;
}

print('opens: ' + (opens / 1000).toFixed(1) + '%');
print('two or more: ' + (two / 1000).toFixed(1) + '%');
ygo.show.stat({ value: (opens / 1000).toFixed(1) + '%', label: 'Opens a starter' }, { note: '100,000 hands, seed 7' });
""".trimStart()
    val files = mapOf(
        "README.md" to "# ${w.title}\n\nHow often the deck opens, and what it opens into.\n",
        "openings.js" to script,
        "engine.py" to "import ygo\n\nd = ygo.deck()\nfor name in d['main']:\n    print(name, searches[name])\n",
        "lib/hands.js" to "// Opening hands for any study: the first n of a fair shuffle.\nfunction hands(cards, seed, n, trials) {\n  var r = ygo.rng(seed);\n  return ygo.simulate(trials, seed, function () { return ygo.hand(cards, r, n); });\n}\n",
        "notes/plan.md" to "1. Count starters\n2. Map the engine\n3. Compare the flex slots\n",
    )
    val lines = listOf(
        TermLine(TermLine.Kind.COMMAND, "js openings.js"),
        TermLine(TermLine.Kind.OUT, "opens: 63.4%"),
        TermLine(TermLine.Kind.OUT, "two or more: 12.6%"),
        TermLine(TermLine.Kind.NOTE, "— done in 412 ms, 1 board(s)"),
        TermLine(TermLine.Kind.COMMAND, "python engine.py"),
        TermLine(TermLine.Kind.ERR, "NameError: name 'searches' is not defined (line 4)"),
        TermLine(TermLine.Kind.COMMAND, "instrument card_web {\"deck\":\"open\"}"),
        TermLine(TermLine.Kind.OUT, "18 cards, 31 edges, hubs: ${n(2)}"),
        TermLine(TermLine.Kind.NOTE, "— done in 96 ms, 2 board(s)"),
    )
    val t = now - 60_000
    val events = listOf(
        WorldEvent(t, WorldEvent.Kind.NEW, WorldEvent.AI, text = "Made “${w.title}”"),
        WorldEvent(t + 4_000, WorldEvent.Kind.WRITE, WorldEvent.AI, path = "openings.js", text = "Wrote openings.js (19 lines)"),
        WorldEvent(t + 9_000, WorldEvent.Kind.RUN, WorldEvent.AI, path = "openings.js", text = "Ran openings.js", run = RunRecord("js", "openings.js", ok = true, ms = 412)),
        WorldEvent(t + 9_500, WorldEvent.Kind.SHOW, WorldEvent.AI, board = "b1", text = "Pinned “Opens a starter”"),
        WorldEvent(t + 20_000, WorldEvent.Kind.WRITE, WorldEvent.AI, path = "engine.py", text = "Wrote engine.py (5 lines)"),
        WorldEvent(t + 24_000, WorldEvent.Kind.RUN, WorldEvent.AI, path = "engine.py", text = "Failed engine.py", run = RunRecord("py", "engine.py", ok = false, err = "NameError")),
        WorldEvent(t + 30_000, WorldEvent.Kind.SHOW, WorldEvent.AI, board = "b5", text = "Pinned “Who finds whom”"),
        WorldEvent(t + 41_000, WorldEvent.Kind.WRITE, WorldEvent.YOU, path = "notes/plan.md", text = "Wrote notes/plan.md (3 lines)"),
        WorldEvent(t + 50_000, WorldEvent.Kind.SHOW, WorldEvent.AI, board = "b14", text = "Pinned “What I found”"),
    )
    File(h.world.dir, "${w.id}/desk.json").delete()
    h.world.seed(w, files, lines, events, "openings.js")
    picture(File(h.world.dir, "${w.id}/files/out/hands.png"))
    h.world.selectedBoard = "b1"
    fun result(name: String, summary: String) = Part.ToolResult("t-$name", name, "{}", summary = summary)
    h.ai.preview(
        AiSession(
            id = "studio-world",
            title = "Openings",
            connection = "anthropic-demo",
            turns = listOf(
                ChatTurn.user("Study my deck's openings in Ai World."),
                ChatTurn(
                    Role.ASSISTANT,
                    listOf(
                        Part.Reasoning("The question is how often a hand has a starter, and how often that starter survives a hand trap. A seeded simulation answers the first; the engine map answers which cards the second depends on."),
                        Part.Text("I'll count first, then map who finds whom."),
                    ),
                ),
                ChatTurn(Role.USER, listOf(result("world_write", "Wrote openings.js"), result("world_run", "Ran openings.js: opens 63.4%"))),
                ChatTurn(
                    Role.ASSISTANT,
                    listOf(
                        Part.Reasoning("63% is fine but the two-starter rate is low. The engine map should show whether ${n(2)} is the hub."),
                        Part.Text("**63 %** of hands open a starter. ${n(2)} is the hub of the engine — every line passes through it."),
                    ),
                ),
            ),
            createdAt = now,
            updatedAt = now,
        ),
    )
    println("[neue-studio] world: ${w.boards.size} boards, ${h.world.files.size} files, ${h.world.activity.size} events")
}

/** The picture a run would have saved for the IMAGE board: a histogram of starters per hand, drawn plainly. */
private fun picture(file: File) {
    val img = BufferedImage(640, 400, BufferedImage.TYPE_INT_RGB)
    val g = img.createGraphics()
    g.color = Color.WHITE
    g.fillRect(0, 0, 640, 400)
    g.color = Color(40, 40, 40)
    g.drawLine(60, 340, 600, 340)
    g.drawLine(60, 40, 60, 340)
    val values = listOf(36, 41, 17, 5, 1)
    values.forEachIndexed { i, v ->
        val h = v * 7
        g.color = Color(70, 110, 180)
        g.fillRect(90 + i * 100, 340 - h, 60, h)
        g.color = Color(40, 40, 40)
        g.drawString("$i", 116 + i * 100, 360)
        g.drawString("$v%", 108 + i * 100, 334 - h)
    }
    g.drawString("starters in the opening hand (matplotlib would draw this)", 60, 30)
    g.dispose()
    file.parentFile.mkdirs()
    ImageIO.write(img, "png", file)
}

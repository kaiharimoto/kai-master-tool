package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.RunRecord
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.apps.AppCodec
import com.kaiharimoto.mastertool.core.world.apps.AppManifest
import com.kaiharimoto.mastertool.core.world.apps.AppPaths
import com.kaiharimoto.mastertool.core.world.desk.BrowserTabs
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.grouped

/** What the tools of Ai's World are asked: its worlds, their files, what is run in them and what is shown. */
object WorldToolScenes {
    private val decks = listOf(
        Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2, 2, 3, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4)), grouped, BEGAN),
        Kept("deck-tide", "Tide", Deck(codes(4, 7, 7, 1, 2, 2, 6), emptyList(), emptyList()), null, BEGAN + DAY),
    )
    private val every = arrayOf("world_state", "world_new", "world_write", "world_read", "world_open", "world_run", "world_tool", "world_show", "world_app", "run_instrument")

    private val board = Board("b-odds", "Openings", "markdown", "# Openings\n\nIt opens.", updated = BEGAN, note = "Counted from a run")
    private val one = World("w-one", "Odds", "deck:deck-lanterns", BEGAN, BEGAN + 9, listOf(board, Board("b-old", "Old", "hologram", "?", updated = BEGAN)), open = "lab/count.js")
    private val two = World("w-two", "Another", null, BEGAN, BEGAN + 3)
    private fun kept(w: World, vararg files: Pair<String, String>) = mapOf("world/${w.id}/world.json" to WorldCodec.encode(w)) + files.associate { (path, text) -> "world/${w.id}/files/$path" to text }
    private val runs = (1..7).map { n ->
        WorldEvent(BEGAN + n, WorldEvent.Kind.RUN, WorldEvent.AI, "lab/count.js", text = "Ran lab/count.js", run = RunRecord("js", "lab/count.js", ok = n != 6, ms = 4, out = "one\ntwo\nthree\nline $n", err = if (n == 6) "ReferenceError: nothing" else ""))
    }
    private val worlds = kept(one, "README.md" to "# Odds\n\nWhat it is for.\n", "lab/count.js" to "print(1 + 1)\nprint('done')\n", "lab/twice.txt" to "again and again\nonce\naaa", "long.txt" to (1..900).joinToString("\n") { "Line $it: hold the Nix until the search." }, "empty.txt" to "") +
        kept(two, "README.md" to "# Another\n") + ("world/w-one/log.jsonl" to runs.joinToString("") { WorldCodec.line(it) + "\n" }) + ("world/w-torn/world.json" to "{")
    /** An app that starts: one that did not would be said in the world's log wherever its window runs it. */
    private fun whole(slug: String) = "// $slug\nfunction init() { return {}; }\nfunction view(s) { return ui.text('$slug'); }\nfunction on(s, e) { return s; }\n"
    private val apps = mapOf(
        "world/w-one/${AppPaths.manifest("notes")}" to AppCodec.encode(AppManifest("notes", "Notes", description = "Keeps notes", version = 3, created = BEGAN, updated = BEGAN)), "world/w-one/${AppPaths.code("notes")}" to whole("notes"),
        "world/w-one/${AppPaths.manifest("bare")}" to AppCodec.encode(AppManifest("bare", created = BEGAN + 1, updated = BEGAN + 1)), "world/w-one/${AppPaths.code("bare")}" to whole("bare"),
    )
    /** [open] is a World of the scene's own: a desktop left by the scene before is written a while after it. */
    private fun on(name: String, open: String? = "w-one", files: Map<String, String> = worlds, follow: Boolean = true, python: Boolean = false, page: Page = Page.BUILDER, always: Boolean = false, calls: List<Call>) =
        Scene(name, decks, "deck-lanterns", page = page, session = chat(), banlists = DeckToolScenes.banlists, settings = NeuePreferences().let { it.copy(ai = it.ai.copy(alwaysAllow = always), world = it.world.copy(open = open, follow = follow, python = python, typing = 100_000)) }, files = files.map { (path, text) -> path.replace("w-one", open ?: "w-one") to text.replace("w-one", open ?: "w-one") }.toMap(), calls = calls)

    private val none = on("no world at all", null, emptyMap(), calls = every.flatMap { badly(it) } + listOf(
        call("world_state", "world_id" to "w-nine"), call("world_write", "path" to "a.js", "text" to "1"), call("world_write", "path" to "a.js", "delete" to true), call("world_write", "path" to "a.js", "edits" to listOf(input("find" to "a", "replace" to "b"))),
        call("world_read", "path" to "a.js"), call("world_run", "code" to "1"), call("world_show", "action" to "put", "kind" to "markdown", "body" to "x"), call("world_show", "action" to "remove", "id" to "b"), call("world_open", "address" to "world://home"), call("world_open", "address" to "a.js"), call("world_open", "address" to "editor"),
        call("world_tool", "name" to "openings", "args" to input("conditions" to listOf("Starters>=1"))), call("run_instrument", "name" to "openings", "args" to input("conditions" to listOf("Starters>=1"))), call("run_instrument", "name" to "openings", "args" to "{conditions: ['x']}"), call("run_instrument", "name" to "openings", "args" to """{"conditions":["Lantern Warden>=1"]}"""),
        call("run_instrument", "name" to "list"), call("run_instrument", "name" to "nothing of ours"), call("run_instrument", "name" to "ratios", "args" to listOf(1)), call("run_instrument", "name" to "ratios", "args" to 4), call("world_tool", "name" to "list"), call("world_tool", "name" to "openings", "args" to listOf(1)), call("run_instrument", "name" to "guide"),
        call("world_new", "title" to "  First light  ", "scope" to "open"), call("world_state"), call("world_new", "title" to "Bad", "scope" to "nowhere"), call("world_new", "scope" to " web:web-1"), call("world_new", "scope" to "web:web-1"), call("world_state"), call("world_new", "world_id" to "w-nine"),
    ))
    private val looking = on("worlds looked at", files = worlds + apps, calls = listOf(
        call("world_state"), call("world_state", "world_id" to "w-two"), call("world_state", "world_id" to "w-one"), call("world_state", "world_id" to "w-torn"),
        call("world_read", "path" to "lab/count.js"), call("world_read", "path" to "/lab/count.js"), call("world_read", "path" to "lab/none.js"), call("world_read", "path" to "../world.json"), call("world_read", "path" to "long.txt"), call("world_read", "path" to "long.txt", "from" to 16_000), call("world_read", "path" to "long.txt", "from" to 99_999), call("world_read", "path" to "long.txt", "from" to -4), call("world_read", "path" to "empty.txt"), call("world_read", "path" to AppPaths.code("notes")),
        call("world_open", "address" to " "), call("world_open", "address" to "Browser"), call("world_open", "address" to "FILES"), call("world_open", "address" to "world://home"), call("world_open", "address" to "WORLD://boards/b-odds"), call("world_open", "address" to "world://boards/b-odds"), call("world_open", "address" to "world://nowhere/at/all"), call("world_open", "address" to "world://apps/notes"), call("world_open", "address" to "world://apps/none"),
        call("world_open", "address" to "lab/count.js"), call("world_open", "address" to "lab/none.js"), call("world_open", "address" to "../x"), call("world_state"), call("world_new", "world_id" to "w-two"), call("world_state"),
    ))
    private val writing = on("files written", "w-write", calls = listOf(
        call("world_write"), call("world_write", "path" to "new/a.js", "text" to "print('a')\nprint('b')"), call("world_write", "path" to "new/a.js", "text" to ""), call("world_write", "path" to "../out.js", "text" to "x"), call("world_write", "path" to "new/a.js"), call("world_write", "path" to "new/a.js", "edits" to emptyList<Any>()), call("world_write", "path" to "none.js", "edits" to listOf(input("find" to "a", "replace" to "b"))),
        call("world_write", "path" to "lab/twice.txt", "edits" to listOf(input("find" to "once", "replace" to "twice"), input("find" to "twice", "replace" to "thrice"))), call("world_write", "path" to "lab/twice.txt", "edits" to listOf(input("find" to "again", "replace" to "x"))), call("world_write", "path" to "lab/twice.txt", "edits" to listOf(input("find" to "aa", "replace" to "b"))), call("world_write", "path" to "lab/twice.txt", "edits" to listOf(input("find" to "aaa", "replace" to ""), input("find" to "", "replace" to "x"))), call("world_write", "path" to "lab/twice.txt", "edits" to listOf(input("find" to "aaa"))), call("world_read", "path" to "lab/twice.txt"),
        call("world_write", "path" to AppPaths.code("notes"), "text" to "x"), call("world_write", "path" to "new/a.js", "delete" to true), call("world_write", "path" to "new/a.js", "delete" to true), call("world_state"),
    ))
    private val running = on("scripts run", "w-run", python = false, page = Page.WORLD, calls = listOf(
        call("world_run"), call("world_run", "path" to "lab/count.js"), call("world_run", "code" to "print('hello'); 6 * 7"), call("world_run", "code" to "1 + 1", "seconds" to 2), call("world_run", "path" to "lab/none.js"), call("world_run", "path" to "README.md"), call("world_run", "path" to "../x.js"), call("world_run", "code" to "print(1)", "lang" to "py"), call("world_run", "code" to " "),
        call("world_run", "code" to "for (let i = 0; i < 9000; i++) print('line ' + i)"), call("world_run", "code" to "ygo.show.markdown('# A board', {title: 'From a run'})"), call("world_tool", "name" to "openings", "args" to input("conditions" to listOf("Starters>=1"))), call("world_tool", "name" to "nothing of ours"), call("world_tool"), call("world_tool", "name" to "openings", "args" to "words"), call("world_state"),
    ))
    private val showing = on("boards shown", "w-show", follow = false, calls = listOf(
        call("world_show", "action" to "put", "kind" to "markdown", "title" to "Said", "body" to "# Said\n\nPlainly.", "id" to "b-said", "note" to "Mine"), call("world_show", "action" to "put", "kind" to "markdown", "title" to "Said again", "body" to "Again.", "id" to "b-said"), call("world_show", "action" to "put", "kind" to "markdown", "body" to "No title", "id" to "b/odd name!"), call("world_show", "action" to "put", "kind" to "markdown", "body" to "Kept shut", "id" to "b-shut", "open" to false),
        call("world_show", "action" to "put", "kind" to "chart", "body" to input("type" to "bar", "title" to "Bars", "labels" to listOf("a", "b"), "series" to listOf(input("name" to "s", "values" to listOf(1, 2)))), "id" to "b-chart"), call("world_show", "action" to "put", "kind" to "hologram", "body" to "x"), call("world_show", "action" to "put", "kind" to "markdown"), call("world_show", "action" to "put", "body" to "x"),
        call("world_show", "action" to "remove"), call("world_show", "action" to "remove", "id" to "b-said"), call("world_show", "action" to "remove", "id" to "b-said"), call("world_show", "action" to "remove", "id" to "b-old"), call("world_state"),
    ))
    private val bare = on("nothing made yet", null, emptyMap(), calls = listOf(
        call("world_state"), call("world_read", "path" to "a.js"), call("world_open", "address" to "world://home"), call("world_open", "address" to "a.js"), call("world_open", "address" to "files"),
        call("world_tool", "name" to "openings", "args" to input("conditions" to listOf("Starters>=1"))), call("world_tool", "name" to "nothing of ours"), call("world_state"),
    ))
    private val lamps = input("conditions" to listOf("Starters>=1"))
    private val shut = on("worlds kept and none open", "w-gone", calls = listOf(
        call("world_state"), call("world_state", "world_id" to "w-two"), call("world_read", "path" to "lab/count.js"), call("world_open", "address" to "world://home"), call("world_open", "address" to "world://boards/b-odds"), call("world_open", "address" to "lab/count.js"),
        call("world_tool", "name" to "openings", "args" to lamps), call("world_tool", "name" to "nothing of ours"), call("world_run", "code" to "1"), call("world_show", "action" to "put", "kind" to "markdown", "body" to "x"), call("world_write", "path" to "a.js", "text" to "1"),
        call("world_new", "world_id" to "w-one"), call("world_new", "title" to "Blank", "scope" to "  "), call("world_new", "scope" to " Open "), call("world_new", "scope" to "deck:deck-tide  "), call("world_new", "scope" to "web:web-1 "), call("world_state"),
    ))
    private val long = "a word and another, ".repeat(20)
    private val runsLong = listOf(true to long, false to long, true to "short").mapIndexed { n, (ok, text) ->
        WorldEvent(BEGAN + n, WorldEvent.Kind.RUN, WorldEvent.AI, "lab/count.js", text = "Ran it $n", run = RunRecord("js", "lab/count.js", ok = ok, ms = 4, out = text, err = if (ok) "" else text))
    }
    private val edge = World("w-edge", "Edges", null, BEGAN, BEGAN + 9, listOf(board.copy(id = "b-blank", note = "  "), board), open = "lab/count.js")
    private val tabs = Desk(tabs = BrowserTabs().open("world://boards/b-odds", BEGAN, WorldEvent.AI).let { it.copy(tabs = it.tabs.map { t -> t.copy(kept = true) }) }.open("world://home", BEGAN, WorldEvent.AI), turn = 4)
    // What each engine says of a script it cannot read is its own: only what a script throws itself is asked.
    private val edges = on("a world at its edges", "w-edge", python = true, page = Page.DECKS, files = kept(edge, "README.md" to "# Edges\n", "lab/count.js" to "print(1)\n", "browser" to "a file by an app's name") + mapOf(
        "world/w-edge/log.jsonl" to runsLong.joinToString("") { WorldCodec.line(it) + "\n" }, "world/w-edge/desk.json" to DeskCodec.encode(tabs),
        "world/w-edge/${AppPaths.manifest("blank")}" to AppCodec.encode(AppManifest("blank", "Blank", description = "  ", created = BEGAN, updated = BEGAN)), "world/w-edge/${AppPaths.code("blank")}" to whole("blank"),
        "world/w-edge/${AppPaths.manifest("next")}" to AppCodec.encode(AppManifest("next", "Next", created = BEGAN + 1, updated = BEGAN + 1)), "world/w-edge/${AppPaths.code("next")}" to whole("next"),
    ), calls = listOf(
        call("world_state"), call("world_open", "address" to "  library "), call("world_open", "address" to "Thoughts"), call("world_open", "address" to " lab/count.js "), call("world_open", "address" to "world://apps/blank"), call("world_open", "address" to "world://boards/b-blank"), call("world_state"),
        call("world_write", "path" to "lab/count.js", "edits" to listOf(input("find" to long, "replace" to ""))), call("world_write", "path" to "lab/count.js", "edits" to listOf(input("find" to "print", "replace" to "print"), input("find" to "gone", "replace" to ""))),
        call("world_write", "path" to "lab/same.txt", "text" to "abab, ababa"), call("world_write", "path" to "lab/same.txt", "edits" to listOf(input("find" to "ababa", "replace" to "x"))), call("world_write", "path" to "lab/same.txt", "text" to "ababa"), call("world_write", "path" to "lab/same.txt", "edits" to listOf(input("find" to "aba", "replace" to "x"))),
        call("world_read", "path" to "lab/count.js", "from" to 1), call("world_read", "path" to "lab/count.js", "from" to 0),
        call("world_run", "code" to "throw new Error('it broke')"), call("world_run", "code" to "print('a'); throw new Error('${"far ".repeat(90)}')"), call("world_run", "code" to "while (true) {}", "seconds" to 1),
        call("world_show", "action" to "put", "kind" to "hologram", "body" to "x"), call("world_state"),
    ))
    private val odd = on("words that are none", "w-odd", calls = misshapen(*every))

    private val counter = """
        function init() { return { n: 0, label: 'Count' }; }
        function view(s) { if (s.n > 8) throw new Error('drawn wrong'); return ui.col([ui.stat({ value: String(s.n), label: s.label }), ui.button({ id: 'add', label: 'Add one', kind: 'primary' }), ui.input({ id: 'label', label: 'Label', value: s.label })]); }
        function on(s, e) { if (e.id === 'add') s.n = s.n + 1; else if (e.id === 'far') s.n = 9; else if (e.id === 'label') s.label = String(e.value); else if (e.id === 'boom') throw new Error('it broke'); return s; }
    """.trimIndent()
    private fun app(action: String, slug: String, vararg more: Pair<String, Any?>) = call("world_app", "action" to action, "slug" to slug, *more)
    private val made = on("apps made", "w-apps", always = true, calls = listOf(
        call("world_app", "slug" to "tally"), call("world_app", "action" to "open"), app("open", "No Slug"), app("dance", "tally"), app("open", "tally"), app("press", "tally", "id" to "add"), app("press", "tally"), app("state", "tally"), app("delete", "tally"), app("back", "tally"), app("back", "tally", "to" to 1), app("change", "tally", "code" to counter), app("close", "tally"),
        app("make", "tally"), app("make", "tally", "code" to "function init() {}"), app("make", " TALLY ", "code" to counter, "name" to "A tally", "description" to "Counts lamps", "kind" to "calculator", "w" to 100, "h" to 5000), app("make", "tally", "code" to counter), call("world_state"),
        app("press", "tally", "id" to "add"), app("press", "tally", "id" to "add", "value" to 3), app("press", "tally", "id" to "label", "type" to "change", "value" to "Lamps"), app("press", "tally", "id" to "label", "type" to "change"), app("press", "tally", "id" to "boom"), call("world_state"), call("world_state"), app("press", "tally", "id" to "add"), app("open", "tally"), app("state", "tally"),
        app("change", "tally"), app("change", "tally", "edits" to listOf(input("find" to "Add one", "replace" to "One more"))), app("change", "tally", "edits" to listOf(input("find" to "nowhere", "replace" to ""))), app("change", "tally", "edits" to listOf(input("find" to "s.n", "replace" to "s.m"))), app("change", "tally", "edits" to listOf(input("find" to "", "replace" to "x"))), app("change", "tally", "code" to counter, "name" to "Tally", "w" to 640),
        app("change", "tally", "code" to "function init() { throw new Error('no start'); }\nfunction view(s) { return ui.text('x'); }\nfunction on(s, e) { return s; }"), app("back", "tally", "to" to 1), app("back", "tally", "to" to 77), app("press", "tally", "id" to "far"), app("open", "tally"),
        app("close", "tally"), app("state", "tally"), app("change", "tally", "code" to counter, "description" to ""), call("world_read", "path" to AppPaths.code("tally")), app("make", "shut", "code" to counter, "open" to false), app("make", "torn", "code" to "function init() { return {}; }\nfunction view(s) { throw new Error('no screen'); }\nfunction on(s, e) { return s; }"), call("world_state"), app("delete", "tally"), app("delete", "tally"), app("open", "tally"), call("world_state"),
    ))

    val scenes = listOf(odd, none, looking, writing, running, showing, bare, shut, edges, made)
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.QueuedWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeCli
import com.kaiharimoto.mastertool.core.ai.cli.ClaudeStream
import com.kaiharimoto.mastertool.core.ai.cli.CliUnread
import com.kaiharimoto.mastertool.core.ai.cli.CliCarry
import com.kaiharimoto.mastertool.core.ai.cli.CliLaunch
import com.kaiharimoto.mastertool.core.ai.cli.CliNames
import com.kaiharimoto.mastertool.core.ai.cli.CliWeb
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.cli.CodexCli
import com.kaiharimoto.mastertool.core.ai.cli.CodexStream
import com.kaiharimoto.mastertool.core.ai.cli.summarise
import com.kaiharimoto.mastertool.core.ai.library.FileStat
import com.kaiharimoto.mastertool.core.ai.library.LibraryCatalog
import com.kaiharimoto.mastertool.core.ai.library.LibraryDoc
import com.kaiharimoto.mastertool.core.ai.library.LibraryFiles
import com.kaiharimoto.mastertool.core.ai.library.LibraryKind
import com.kaiharimoto.mastertool.core.ai.library.LibraryKnowledge
import com.kaiharimoto.mastertool.core.ai.library.LibraryQuery
import com.kaiharimoto.mastertool.core.ai.library.LibraryReader
import com.kaiharimoto.mastertool.core.ai.library.LibrarySearch
import com.kaiharimoto.mastertool.core.ai.library.LibrarySections
import com.kaiharimoto.mastertool.core.ai.library.Shelf
import com.kaiharimoto.mastertool.core.ai.mcp.McpIcon
import com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.7a's second lanes. `ai-library`: the Library's catalogue, its search a window at a time and its sections, over a folder
 * kept in a map. `ai-mcp`: the app's MCP server as a function from a request to its reply, tools made up, a session's drawn
 * half left out. `ai-cli`: what the command-line apps are started with, their streams a line at a time, and a conversation
 * carried over. Every deck, word, tool and token is made up. A line Kotlin throws on is not asked, and says so where it is
 * left out.
 */
internal object ParityAiServers {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("ai-library", "com.kaiharimoto.mastertool.core.ai.library: LibraryCatalog, LibraryKnowledge, LibrarySearch, LibrarySections", library()),
        ParityLane("ai-mcp", "com.kaiharimoto.mastertool.core.ai.mcp.McpServerCore", mcp()),
        ParityLane("ai-cli", "com.kaiharimoto.mastertool.core.ai.cli: ClaudeCli, ClaudeStream, CodexCli, CodexStream, CliCarry, CliWeb", cli()),
    ))

    private fun p(x: Any?) = JsonPrimitive("$x")

    /** Half a pair as the JVM writes it down, which a fixture may not hold. */
    private fun clean(t: String): String = t.encodeToByteArray().decodeToString()

    /** A long text whole up to 400 characters, else by its length and its SHA-256. */
    private fun brief(t: String?): String = if (t == null) "null" else if (t.length <= 400) clean(t) else "${t.length} ${sha(t)}"

    // ---- The Library -------------------------------------------------------------------------------------------------

    /** Texts by where they lie, read [cuts] characters at a time, one after another and round again. */
    private class Kept(val texts: Map<String, String>, val cuts: List<Int> = listOf(LibrarySearch.WINDOW)) : LibraryFiles {
        override fun list(dir: String) = texts.entries.filter { it.key.startsWith("$dir/") }.mapIndexed { i, (at, t) -> FileStat(at, t.length.toLong(), 7L * i) }

        override fun reader(path: String): LibraryReader? {
            val text = texts[path] ?: return null
            var at = 0
            var turn = 0
            return object : LibraryReader {
                override fun read(into: CharArray, off: Int, len: Int): Int {
                    if (at >= text.length) return -1
                    val n = minOf(len, text.length - at, cuts[turn++ % cuts.size])
                    text.toCharArray(into, off, at, at + n)
                    at += n
                    return n
                }

                override fun close() {}
            }
        }
    }

    /** A text from its pieces, each with how many times it stands. */
    private fun laid(pieces: List<Any>): String = pieces.chunked(2).joinToString("") { (t, n) -> "$t".repeat(n as Int) }

    private val folder = listOf(
        "ai/guides/d1.md", "ai/guides/d1.book.json", "ai/guides/d1.notes.json", "ai/guides/gone.md", "ai/guides/deep/d1.md", "ai/guides/.md", "ai/guides/.book.json", "ai/decks/d1.md", "ai/decks/d_2.md", "ai/decks/d2.txt", "ai/reports/d1.json", "ai/reports/d1.md", "ai/evidence/d1.json", "ai/evidence/d9.json", "ai/playbooks/d1.md", "ai/playbooks/d1.json",
        "ai/webs/w1.md", "ai/webs/w-gone.md", "ai/webs/w1.json", "ai/MEMORY.md", "ai/SOUL.md", "ai/USER.md", "ai/soul.md", "ai/deep/SOUL.md", "ai/credentials.json", "ai/courses/c1/notes/3.md", "ai/courses/c1/notes/3.json", "ai/courses/c1/pages/3.md", "ai/courses/c1/notes.md", "ai/courses/c1/notes/deep/3.md", "ai/courses/c2/notes/10.md", "ai/brain/d1/x.md",
        "shootout/d1/alone.rubric.md", "shootout/d1/d_2.rubric.md", "shootout/d1/d-2.rubric.md", "shootout/d1/nobody.rubric.md", "shootout/d1/alone.json", "shootout/d1/deep/alone.rubric.md", "shootout/alone.rubric.md", "shootout/gone/d1.rubric.md", "shootout/d1/.rubric.md", "other/SOUL.md",
        "shootout/d~2f2/alone.rubric.md", "shootout/d1/d~2f2.rubric.md", "shootout/d1/e~205~3ax.rubric.md", "shootout/d1/~alone.rubric.md", "ai/guides/e_5_x.md",
    )

    private fun hits(texts: Map<String, String>, cuts: List<Int>, q: String, limit: Int, stopAt: Int): List<String> {
        val query = LibraryQuery.parse(q) ?: return listOf("nothing")
        val docs = texts.keys.map { LibraryDoc(it, LibraryKind.GUIDE, "deck:d", it, 0, 0) } + LibraryDoc("ai/nowhere.md", LibraryKind.GUIDE, "ai", "none", 0, 0)
        val out = ArrayList<String>()
        var asked = 0
        val n = LibrarySearch.walk(Kept(texts, cuts), docs, query, limit, { ++asked == stopAt }) { h -> out += clean("${h.doc.path} ${h.offset} ${h.ranges} ${h.line}") }
        val shown = if (out.size <= 12) out else out.take(6) + sha(out.joinToString("\n"))
        return shown + "$n $asked"
    }

    private fun library(): List<ParityCase> = buildList {
        val texts = folder.associateWith { "The words of $it.\nA second line of ${it.substringAfterLast('/')}, and more words." }
        val decks = listOf("d1" to "Pond Newts", "d/2" to "Marsh Rites", "d-2" to "Fen Owls", "e 5:x" to "Reed Otters")
        val webs = listOf("w1" to "Pond Regional", "w2" to "Nobody's")
        for ((name, ds, ws) in listOf(Triple("named", decks, webs), Triple("no decks", emptyList(), emptyList()), Triple("the other way round", decks.reversed(), webs))) {
            val files = Kept(texts)
            val cat = LibraryCatalog.build(files, ds.toMap(), ws.toMap())
            val know = LibraryKnowledge(files) { cat }
            val shelves = Shelf.entries.flatMap { s -> listOf(null, "d1", "d-2", "gone").map { d -> "${s.title}: ${cat.shelf(s, d).map { it.path }}" } }
            val scopes = listOf(null, "", " ", "all", "ai", "deck:d1", "web:w1", "deck:").map { s -> "${cat.scoped(s).size} ${know.list(s).size} ${know.search("words second", s, 3).map { "${it.doc.path} ${it.offset}" }}" }
            val known = know.list(null).take(6).map { "${it.path} ${it.kind} ${it.scope} ${it.title} ${it.bytes} ${it.updated}" }
            val read = listOf("ai/SOUL.md" to 0, "ai/SOUL.md" to 9, "ai/SOUL.md" to 900, "ai/credentials.json" to 0, "../SOUL.md" to 0).map { (at, from) -> know.read(at, from)?.let { (d, page) -> "${d.title} ${page.from} ${page.next} ${page.total} ${page.text}" } }
            val first = cat.shelf(Shelf.WEBS) + cat.docs.take(2)
            val searched = listOf("words" to 0, "words" to -4, "words" to 5, "words" to 900, "!" to 5, "second line of" to 200).map { (q, n) -> know.search(q, null, n).map { "${it.doc.title} ${it.offset} ${it.line}" }.let { "${it.size} ${sha(it.joinToString("\n"))}" } }
            add(case("a folder, $name", "catalog", "files" to words(folder), "decks" to steps(ds.map { it.toList() }), "webs" to steps(ws.map { it.toList() }),
                expect = words(cat.docs.map { "$it" } + shelves + scopes + known + read + searched + cat.ordered(first).map { it.path } + listOf("${cat.doc("ai/USER.md")?.kind?.title}", "${cat.doc("ai/x")}") + LibraryCatalog.deckPaths("d/2"))))
        }
        fun kindOf(k: LibraryKind) = LibraryDoc("x", k, "ai", "t", 1, 1)
        val counted = listOf("", "one", "one two  three-four", "caf\u00e9 \uff11\uff12 \u0661 \ud835\udd52b x\ud835\udd52y", "a'b_c", "word ".repeat(999), "word ".repeat(1000), "w ".repeat(12_345), "w ".repeat(1_234_567)).map { t -> t to 1 }
        add(case("words counted", "words", "of" to steps(listOf(listOf("", 1), listOf("one", 1), listOf("one two  three-four", 1), listOf("caf\u00e9 \uff11\uff12 \u0661 \ud835\udd52b x\ud835\udd52y", 1), listOf("a'b_c", 1), listOf("word ", 999), listOf("word ", 1000), listOf("w ", 12_345), listOf("w ", 1_234_567))),
            expect = words(counted.map { (t, _) -> "${LibraryCatalog.words(t)} ${LibraryCatalog.count(kindOf(LibraryKind.GUIDE), t)}" })))
        val proofs = { ks: List<String> -> ks.joinToString(",", "[", "]") { s -> """{"entry":"e$s","label":"l","tool":"hand_odds","input":"","deckPrint":"p","at":1,"status":"$s"}""" } }
        val reports = { n: Int -> List(n) { """{"deckId":"d1","deckName":"Pond Newts","at":$it,"mode":"tune"}""" }.joinToString(",", "[", "]") }
        val kept = listOf("[]", "", "no", proofs(listOf("CHECKED")), proofs(listOf("CHECKED", "STALE")), proofs(listOf("CONTRADICTED")), proofs(listOf("CHECKED", "STALE", "CONTRADICTED", "ESTIMATE")), proofs(List(1200) { "STALE" }), reports(1), reports(2), reports(0), reports(1500))
        add(case("a document's count", "count", "of" to words(kept), expect = words(kept.flatMap { t -> LibraryKind.entries.map { k -> LibraryCatalog.count(kindOf(k), t) } })))

        val cat = LibraryCatalog
        add(case("its own words", "own", expect = words(listOf(cat.AI, cat.DECK, cat.WEB, cat.MEMORY, LibrarySearch.WINDOW, LibrarySearch.MAX_HITS, LibrarySearch.SHOWN, LibraryQuery.MIN_LENGTH, LibrarySections.BLOCK))))

        // Searches as typed.
        val typed = listOf("", "x", "ok", "  !! ", "pond newt", "pond newt ", "\"pond newt\"", "\"pond newt\" rite", "rite \"pond newt", "\"\"", "\"!\" a", "a b", "a a", "pond pond", "\"pond\" pond", "pond \"pond\" ", "Pond-Newt's", "\u0130stanbul", "caf\u00e9", "\uff21\uff22", "\u00bd cup", "\u2167 x", "\ud835\udd52b", "ab\ud835\udd52", "x\"y\"z", "\"a\"\"b\"", "\"\" pond \"reed otter\"", "\"\" pond \"reed", "a\u0301b", "\u01c5x", "12 34", "a\"", "\"a\" \u00a0", "\u216b", "\u00b2x", "a\u05b0bc", "x\u24d0y")
        val pieces = listOf("pond", "newt", "rite", "\"", " ", "-", "\u00e9", "\u0130", "\ud835\udd52", "\u00bd", "\uff21", "!", "1", "x")
        val queries = typed + ParityStir.texts("a search", typed, pieces)
        for ((i, some) in queries.chunked(120).withIndex()) add(case("searches as typed $i", "query", "of" to words(some), expect = words(some.map { q -> LibraryQuery.parse(q)?.let { "${it.terms}" } })))

        // Searches made.
        fun search(name: String, texts: List<List<Any>>, qs: List<String>, cuts: List<Int> = listOf(LibrarySearch.WINDOW), limit: Int = LibrarySearch.MAX_HITS, stopAt: Int = -1) {
            val all = texts.mapIndexed { i, t -> "ai/guides/t$i.md" to laid(t) }.toMap()
            add(case(name, "search", "texts" to steps(texts), "of" to words(qs), "cuts" to words(cuts), "limit" to p(limit), "stop" to p(stopAt), expect = words(qs.flatMap { hits(all, cuts, it, limit, stopAt) })))
        }
        val page = listOf("- Open with Newt.\n- Pond Bell & Joyous Heron stops it.\n- Marsh and Light.\n\nnewt\n Newts, NEWT newt-pond\r\npond  newt\npond\nnewt \u0130x \u01c5x caf\u00e9 \uff21\uff22\ud835\udd52b \u216b12\n", 1)
        val asked = listOf("pond bell", "joyous", "joy", "joy ", "and newt", "marsh light", "\"light and\"", "\"marsh and light\"", "\"bell joyous\"", "newt", "newt ", "\"pond newt\"", "\"newt pond\"", "newt pond", "pond newt", "\u0130x", "\u01c5x", "caf\u00e9", "\uff41\uff42", "\ud835\udd52b", "b", "xb", "12 ", "\"stops it\"", "open wit", "\"open wit\"", "it", "light")
        search("a page", listOf(page), asked)
        search("words run together", listOf(listOf("pondnewt\npond\u00e9newt pond newts\npond.newt\npondnewt pond", 1)), listOf("\"pond newt\"", "\"pond newt\" pond", "\"pond new", "pond newt"))
        for (cut in listOf(1, 2, 3, 7, 50)) search("a page, $cut at a time", listOf(page), asked, listOf(cut))
        search("several pages", listOf(page, listOf("no such thing", 1), page, listOf("", 1), listOf("a newt with no end", 1)), listOf("newt", "end", "pond newt"), listOf(5, 1, 11))
        for (limit in listOf(0, 1, 2, 3, 4)) search("at most $limit", listOf(page, page), listOf("newt", "pond"), limit = limit)
        for (stop in listOf(1, 2, 3, 4, 5, 6, 9)) search("stopped when asked the ${stop}th time", listOf(page, page), listOf("newt", "nobody"), listOf(40), stopAt = stop)
        search("more than are shown", listOf(listOf("hit it\n", 700)), listOf("hit"))
        search("short lines that never hit", listOf(listOf("a line\n", 30_000)), listOf("nobody", "line"))
        search("stopped among them", listOf(listOf("a line\n", 9_000)), listOf("nobody"), stopAt = 4)
        val w = LibrarySearch.WINDOW
        search("a word across a window's end", listOf(listOf("a ", w / 2 - 3, "straddle ", 1, "b ", w, "end", 1)), listOf("straddle", "end", "a straddle", "\"a straddle b\"", "straddle b"))
        search("a pair across a window's end", listOf(listOf("a", w - 1, "\ud835\udd52b here ", 1, "c ", 20, "\nnewt \ud835\udd52b\n", 1)), listOf("here", "b here", "newt"))
        search("a pair across a small cut", listOf(listOf("newt \ud835\udd52b\ud835\udd52 \u00e9\n", 9)), listOf("newt", "\"newt b\"", "b"), listOf(6, 1, 4))
        search("lines longer than a window", listOf(listOf("xnewt", 1, "y", w, " newt ", 1, "z ", w, "newt\nnewt", 1), listOf("newt ", w)), listOf("newt", "\"newt newt\"", "newt z", "z newt", "y"))
        // The end of a word is none, wherever a window ends in it.
        for (more in 0..24) search("a window ends about $more in", listOf(listOf("q", w - 30 + more, "newtx newts", 1, " ", 9, "p", 60)), listOf("newt", "newtx", "ewtx", "wtx "), listOf(w))
        for (after in 14..22) search("a match $after from a cut line's end", listOf(listOf("q", w, " newt ", 1, "r", after)), listOf("newt"), listOf(w, 900))
        search("words far apart on a line", listOf(listOf("a line\nnewt ", 1, "y ", w, "pond ", 1, "z ", w, "rite\nnewt", 1), listOf("newt ", 1, "y ", w * 2, "\npond", 1), listOf("newt", 1, " - ", w, "pond ", 1, "y", w, " end", 1)), listOf("newt rite", "rite pond newt", "newt pond", "\"newt pond\"", "newt nobody"), listOf(w, 5000))
        search("a long line stopped", listOf(listOf("newt ", 1, "y ", w * 3, "end", 1)), listOf("newt end"), listOf(w), stopAt = 4)
        search("a line of just a window", listOf(listOf("a ", w / 2, "\nnewt\n", 1, "b ", w / 2 - 3, "\n\nnewt", 1)), listOf("newt", "a", "b"))
        for (n in listOf(200, 239, 240, 241, 400)) search("a line of about $n shown", listOf(listOf("x ", n / 2 - 5, "needle", 1, " y", 9, "\n", 1, "needle ", 1, "x ", n, "newt\n", 1, "newt ", 1, "x", n, " needle\n", 1)), listOf("needle", "needle newt", "newt needle", "x needle"))
        search("a pair where the shown line is cut", listOf(listOf("\ud835\udd52", 150, " needle ", 1, "\ud835\udd52", 150, "\n", 1, "\ud835\udd52", 151, " needle", 1), listOf("a", 1, "\ud835\udd52", 150, " needle ", 1, "\ud835\udd52", 150, "\n", 1)), listOf("needle"))
        val r = SplitMix(67_301)
        val vocabulary = listOf("newt", "Newt", "newts", "pond", "Pond", "rite", "caf\u00e9", "CAF\u00c9", "\ud835\udd52", "n", "12", "\uff21")
        val between = listOf(" ", " ", " ", ", ", "-", "\n", "\n\n", "", "  ", "\r\n", ": ")
        fun made(r: SplitMix) = List(8 + r.below(60)) { vocabulary[r.below(vocabulary.size)] + between[r.below(between.size)] }.joinToString("")
        fun query(r: SplitMix) = List(1 + r.below(3)) { vocabulary[r.below(vocabulary.size)].take(1 + r.below(4)) }.joinToString(if (r.below(2) == 0) " " else ", ").let { if (r.below(3) == 0) "\"$it\"" else it }.filterNot { it.isSurrogate() } + if (r.below(3) == 0) " " else ""
        for (i in 0 until 24) search("made up $i", List(1 + r.below(3)) { listOf(made(r), 1) }, List(12) { query(r) }, List(1 + r.below(3)) { 1 + r.below(30) }, 1 + r.below(40))
        ParityStir.made("a library walked") { i, s -> listOf(i to s) }.forEach { (i, s) -> search("drawn $i", List(1 + s.below(3)) { listOf(made(s), 1) }, List(6) { query(s) }, List(1 + s.below(3)) { 1 + s.below(30) }, 1 + s.below(40), if (s.below(4) == 0) 1 + s.below(9) else -1) }

        // Sections.
        fun sections(name: String, texts: List<List<Any>>) = add(case(name, "sections", "of" to steps(texts), expect = words(texts.flatMap { t -> LibrarySections.split(laid(t)).flatMap { s -> listOf("${s.level} ${s.offset} ${s.title}") + s.blocks.map { b -> "${b.offset} ${brief(b.text)}" } } + "." })))
        val para = "word ".repeat(60).trim()
        val whole = listOf("Before.\n\n# One\n\nFirst.\n\n## Two\nSecond.\n# Three ###\n", "#hashtag", "", "\n\n", "# ", "#", "# #", "####### seven", "###### six", "#  spaced  # #  ", " # led", "a\n# b", "# a\r\nb\r\n\r\nc", "# One\n# Two\n", "text\n#\n# x", "\u2003\n# \u2003wide\u2003##\u2003", "## \n\nunder nothing", "# caf\u00e9 \ud835\udd52\n\ud835\udd52")
        sections("headings", whole.map { listOf(it, 1) })
        val b = LibrarySections.BLOCK
        sections("blocks", listOf(listOf("$para\n\n", 200), listOf("$para\n", 200), listOf("$para ", 200), listOf("y", 10_000), listOf("y", b, "\n", 1), listOf("y", b - 1, "\n\n", 1, "z", 9), listOf("y", b, "\n\n", 1, "z", 9), listOf("y", b - 2, "\n\n", 1, "z", 9), listOf("y", b - 1, "\n", 1, "z", 9), listOf("a", 1, "\ud835\udd52", b), listOf("\ud835\udd52", b), listOf("\n", 2, "y", b - 1, "\n\nz\n", 3), listOf("a\n\n", 1, "y", b - 3, "\nq", 1, "y", b), listOf("# h\n", 1, "y", b, "\n# i\n", 1, "z\r\n\r\n", 900), listOf("\r\n", 3000), listOf("y\r\n", 3000), listOf("x\n\n", 1, "line\n", 3000), listOf("x\n\ny\n", 1, "z", 4090, "\n\n", 1)))
        val ranges = listOf(0 to 40, 3 to 40, 9 to 9, 12 to 5, 0 to 5000, 100 to 4900)
        add(case("blocks of a part", "blocks", "text" to steps(listOf(listOf("ab\ncd\n\nef", 700))), "of" to steps(ranges.map { it.toList() }), expect = words(ranges.flatMap { (f, t) -> LibrarySections.blocks("ab\ncd\n\nef".repeat(700), f, t).map { "${it.offset} ${brief(it.text)}" } + "." })))
        for ((i, some) in ParityStir.texts("a document in sections", whole, listOf("# ", "## ", "\n", "\n\n", "#", " ", "\r\n", "words", "\ud835\udd52")).chunked(60).withIndex()) sections("shaken documents $i", some.map { listOf(it, 1) })
    }

    // ---- The app's MCP server ----------------------------------------------------------------------------------------

    private fun spec(name: String, destructive: Boolean = false, readOnly: Boolean = false) =
        ToolSpec(name, "What \"$name\" does, caf\u00e9 \u2028 too.", schema { string("deck_id", "The deck's id.", required = name == "drop"); if (readOnly) integer("n", "How many.") }, ToolGroup.LOOK, destructive = destructive, readOnly = readOnly)

    /** Lists of tools as a build may have them. */
    private val lists = listOf(listOf(spec("look"), spec("drop", destructive = true), spec("swap"), spec("show")), listOf(spec("look"), spec("read", readOnly = true)), emptyList(), listOf(spec("look", destructive = true, readOnly = true), spec("swap")))

    private val icons = listOf(McpIcon("data:image/png;base64,AA==", "image/png", listOf("48x48", "96x96")), McpIcon("https://example.org/i.svg", "image/svg+xml", theme = "dark"))

    /** What a made-up tool answers. `swap` changes the list to the one its input names, as an update would. */
    private fun answer(c: Part.ToolUse, to: (Int) -> Unit): Part.ToolResult {
        val asked = c.input["n"]?.toString()?.toIntOrNull()
        if (c.name == "swap") to(asked ?: 1)
        val said = "${c.id} ${c.name} ${JsonObject(c.input)} caf\u00e9 \"quoted\"\n"
        return Part.ToolResult(c.id, c.name, if (c.name == "look" && asked != null) said + "\ud835\udd52b".repeat(asked) else said, isError = c.name == "drop",
            pictures = if (c.name == "show") listOf(Part.Image("a.png", "image/png", 1, 1, "QUJD"), Part.Image("b.png", "image/png", 1, 1, null), Part.Image("c.jpg", "image/jpeg", 1, 1, "")) else emptyList())
    }

    /** What is asked of one server, in turn: `body`, the session (`-` none, `@0` the first it gave), and the list it offers then (`-` as it stands). */
    private fun served(way: String, asks: List<List<String>>): List<String> {
        var now = 0
        val server = McpServerCore(
            tools = { lists[now] }, call = { c -> answer(c) { now = it } }, serverName = if ("i" in way) "Neue \"desk\"" else "neue", serverVersion = if ("i" in way) "1.2.3" else "1",
            instructions = if ("i" in way) "Use the app.\nSay so." else null, pictures = "p" in way, icons = if ("i" in way) icons else emptyList(), sessions = "s" in way,
        )
        val given = ArrayList<String>()
        return asks.map { (body, session, list) ->
            if (list != "-") now = list.toInt()
            val from = if (session == "-") null else if (session.startsWith("@")) given.getOrNull(session.drop(1).toInt()) ?: "" else session
            if (body == "forget") {
                runBlocking { server.forget(from) }
                return@map "forgotten"
            }
            val reply = runBlocking { server.handle(body, from) }
            // A session's second half is drawn: only that it is one is said.
            val headers = reply.headers.map { (k, v) -> given += v; "$k ${v.substringBefore('-')} ${Regex("[0-9a-f]{1,16}").matches(v.substringAfter('-'))}" }
            "${reply.status} ${reply.events} $headers ${if ((reply.body?.length ?: 0) > 3000) brief(reply.body) else reply.body}"
        }
    }

    private fun ask(id: String, method: String, params: String? = null) = """{"jsonrpc":"2.0","id":$id,"method":"$method"${params?.let { ",\"params\":$it" } ?: ""}}"""
    private fun call(id: String, name: String, args: String? = "{}") = ask(id, "tools/call", """{"name":"$name"${args?.let { ",\"arguments\":$it" } ?: ""}}""")

    private val bodies: List<String> = listOf(
        ask("1", "initialize", """{"protocolVersion":"2025-03-26","capabilities":{}}"""), ask("\"a\"", "initialize", """{"protocolVersion":"2099-01-01"}"""), ask("2", "initialize"), ask("3", "initialize", """{"protocolVersion":20250618}"""), ask("3", "initialize", """{"protocolVersion":null}"""), ask("3", "initialize", """{"protocolVersion":["2024-11-05"]}"""), ask("3", "initialize", "[]"), """{"method":"initialize"}""",
        ask("null", "ping"), ask("1.50", "ping"), ask("-0", "ping"), ask("12345678901234567890", "ping"), ask("true", "ping"), ask("[1, 2]", "ping"), ask("""{"b":1,"a":2}""", "ping"), ask("\"\\u00e9\\n\\\"\"", "ping"), """{"method":"ping","id":1}""", """{"id":1}""", """{"id":1,"method":null}""", """{"id":1,"method":7}""", """{"id":1,"method":["ping"]}""", """{"id":1,"result":{}}""", """{"id":1,"id":2,"method":"ping"}""",
        ask("4", "tools/list"), ask("4", "tools/list", """{"cursor":"2"}"""), ask("5", "resources/list"), ask("6", "prompts/list"), ask("7", "tools/other"), ask("8", "Ping"), ask("8", ""), ask("8", "a \\\"b\\\" \\u00e9"), """{"jsonrpc":"2.0","method":"notifications/initialized"}""", """{"jsonrpc":"2.0","method":"tools/list"}""",
        call("9", "look"), call("9", "look", null), call("9", "look", "null"), call("9", "look", "[1]"), call("\"9\"", "look", """{"deck_id":"x","n":"3"}"""), call("9", "look", """{"n":40}"""), call("9", "look", """{"n":9000}"""), call("9", "look", """{"deck_id":"x","of":[{"n":-1e400}]}"""), call("9", "look", """{"n":NaN}"""), call("9", "drop", """{"deck_id":"x"}"""), call("9", "nope"), call("9", ""), ask("9", "tools/call"), ask("9", "tools/call", """{"name":null}"""), ask("9", "tools/call", """{"name":7}"""), ask("9", "tools/call", """{"name":{}}"""), call("9", "show"), call("9", "read", """{"n":2}"""),
        "[]", "[1,\"x\",null,[]]", "[${ask("7", "ping")},{\"method\":\"notifications/cancelled\"}]", "[${call("1", "look")},${ask("2", "ping")},${call("\"3\"", "drop")},${ask("4", "none")},7,${call("5", "look")}]", "[${ask("1", "tools/list")},${call("2", "swap", """{"n":1}""")},${ask("3", "tools/list")},${call("4", "drop")},${call("5", "read")}]", "[${ask("1", "initialize")}]", "[{\"method\":\"ping\"}]",
        "not json", "", " ", "{", "null", "7", "\"ping\"", "true", "{\"id\":1,\"method\":\"ping\"} x", "{'id':1}", "{\"id\":1,}", "[1,]", "nul", " {\"id\":1,\"method\":\"ping\"}\n", "\ufeff{\"id\":1,\"method\":\"ping\"}",
    )

    private fun mcp(): List<ParityCase> = buildList {
        fun talk(name: String, way: String, asks: List<List<Any>>) = asks.map { a -> a.map { "$it" } }.let { all -> add(case(name, "talk", "way" to p(way), "asks" to steps(all), expect = words(served(way, all)))) }
        for (way in listOf("-", "i", "p", "s", "isp")) for ((i, some) in bodies.chunked(24).withIndex()) talk("a server of \"$way\", $i", way, some.map { listOf(it, "-", "-") })
        val begin = ask("1", "initialize", """{"protocolVersion":"2025-06-18"}""")
        val list = ask("2", "tools/list")
        val look = call("3", "look")
        for (way in listOf("s", "sp", "-", "p")) {
            talk("a list that changed, $way", way, listOf(
                listOf(begin, "-", 0), listOf(look, "@0", "-"), listOf(list, "@0", "-"), listOf(look, "@0", "-"), listOf(look, "@0", 1), listOf(look, "@0", "-"), listOf(ask("4", "ping"), "@0", "-"), listOf(ask("4", "none"), "@0", "-"), listOf(call("5", "nope"), "@0", "-"), listOf("""{"id":7,"result":{}}""", "@0", "-"), listOf("{\"method\":\"ping\"}", "@0", "-"), listOf("no", "@0", "-"), listOf("[$look]", "@0", "-"), listOf(list, "@0", "-"), listOf(look, "@0", "-"), listOf(look, "@0", 0),
                listOf(look, "0123456789abcdef-1", "-"), listOf(look, "0123456789abcdef-1", "-"), listOf(ask("4", "ping"), "0123456789abcdef", "-"), listOf(look, "0123456789abcdef", "-"), listOf(look, "", "-"), listOf(look, "-x", "-"), listOf(begin, "0123456789abcdef-1", "-"), listOf(look, "@1", "-"), listOf(look, "@1", 3), listOf("forget", "@0", "-"), listOf(look, "@0", 1), listOf(look, "@0", 3), listOf(list, "-", "-"), listOf("forget", "-", "-"), listOf("forget", "nobody", "-"), listOf(look, "-", 1), listOf(list, "-", "-"), listOf("[$list]", "@1", "-"), listOf(look, "@1", "-"),
                listOf(call("8", "swap", """{"n":0}"""), "@1", 3), listOf(look, "@1", "-"), listOf(ask("4", "ping"), "@1", "-"), listOf(call("8", "nope"), "0123456789abcdef-2", "-"), listOf(look, "0123456789abcdef-2", "-"),
            ))
        }
        // A call with no id is a notification: it is not answered, and the one word a session is given stays for the call that is.
        talk("a call nobody waits for", "s", listOf(listOf(begin, "-", 0), listOf("""{"method":"tools/call","params":{"name":"look"}}""", "@0", 1), listOf(look, "@0", "-"), listOf(look, "@0", "-")))
        // More sessions than are remembered: the oldest is told in words again, and its list forgotten.
        val many = McpServerCore.SESSIONS
        val crowd = listOf(listOf(look, "a-1", 0), listOf(list, "a-1", "-"), listOf(look, "a-1", "-")) + (0 until many).flatMap { listOf(listOf(ask("1", "tools/list"), "b$it-1", "-"), listOf(call("1", "look"), "c$it-1", "-")) }
        val after = listOf(listOf(look, "c0-1", "-"), listOf(look, "a-1", "-"), listOf(look, "a-1", "-"), listOf(look, "b0-1", "-"), listOf(look, "c0-1", "-"), listOf(look, "c1-1", "-"), listOf(list, "b0-1", "-"), listOf(list, "z-1", "-"), listOf(look, "b0-1", "-"), listOf(look, "b1-1", "-"), listOf(look, "b2-1", "-"))
        val crowded = (crowd + after).map { a -> a.map { "$it" } }
        add(case("a crowd of sessions", "crowd", "of" to p(many), "after" to steps(after), expect = words(served("s", crowded).drop(crowd.size))))

        val good = listOf("http://127.0.0.1", "http://127.0.0.1:53682", "https://localhost", "http://LOCALHOST:8080", "HTTP://localhost", "http://[::1]:9000", "http://[::1]", "http://localhost:1", "http://localhost:65535", "http://localhost:00080")
        val bad = listOf("http://127.0.0.1.evil.com", "http://localhost.attacker", "https://evil.com/127.0.0.1", "http://evil.com?localhost", "http://127.0.0.1@evil", "http://localhost:80@evil", "http://evil-localhost", "http://127.0.0.1:99999", "http://127.0.0.1:65536", "http://127.0.0.1:0", "http://127.0.0.1:", "http://localhost/", "ws://localhost", "file://localhost", "null", "", " http://localhost", "http://localhost\n", "http://127.0.0.2", "http://127x0.0.1", "http://0.0.0.0", "http://localhost:000080", "http://localhost:\uff18\uff10", "http://loca\u017fhost", "http\u017f://localhost", "httpss://localhost", "http://[::1", "http://::1", "http://[::1]x")
        val origins = good + bad + ParityStir.texts("an origin", good + bad, listOf("http://", "https://", "localhost", "127.0.0.1", "[::1]", ":", "80", "@", ".", "/", "evil", "\u017f", "\n"))
        for ((i, some) in origins.chunked(100).withIndex()) add(case("origins $i", "origins", "of" to words(some), expect = words(some.map { McpServerCore.originAllowed(it) } + McpServerCore.originAllowed(null))))
        val headers = listOf("Bearer abc", "Bearer  abc ", "abc", " abc", "bearer abc", "Bearer abd", "Bearer Bearer abc", "", "Bearer ", "Basic abc", "Bearer\tabc", "Bearer abc\u2003", "Bearer abcd").flatMap { h -> listOf("abc", "", "Bearer abc").map { listOf(h, it) } }
        add(case("who may ask", "tokens", "of" to steps(headers), expect = words(headers.map { (h, t) -> McpServerCore.authorised(h, t) } + McpServerCore.authorised(null, "abc") + McpServerCore.authorised(null, ""))))
        val cs = McpServerCore
        add(case("its own words", "own", expect = words(listOf(cs.SESSION_HEADER, cs.SESSIONS, cs.LIST_CHANGED, cs.STALE_WORDS, cs.VERSIONS, cs.PARSE_ERROR, cs.INVALID_REQUEST, cs.METHOD_NOT_FOUND, cs.INVALID_PARAMS, Compaction.RESULT_CAP, cs.listPrint(JsonObject(emptyMap()))))))
        for ((i, some) in ParityStir.documents("a message to the server", bodies.filter { it.startsWith("{\"") && it.length < 400 && runCatching { Json.parseToJsonElement(it) }.isSuccess } + "[$list,$look]").chunked(20).withIndex()) talk("shaken messages $i", "ps", some.mapIndexed { k, t -> listOf(t, if (k % 3 == 0) "0-1" else "-", "-") })
    }

    // ---- The command-line apps ---------------------------------------------------------------------------------------

    private fun launched(l: CliLaunch) = l.args + listOf("<", l.stdin) + l.env.map { (k, v) -> "$k=$v" }

    private fun heard(e: BackendEvent): String = when (e) {
        is BackendEvent.TextDelta -> "says ${e.text}"
        is BackendEvent.ReasoningDelta -> "thinks ${e.text}"
        is BackendEvent.ToolSeen -> "ran ${e.name}: ${e.summary}"
        is BackendEvent.Status -> "is ${e.text}"
        is BackendEvent.Session -> "session ${e.id}"
        is BackendEvent.Finished -> "finished ${e.stop} ${e.turn} ${e.usage} [${e.served}] ${e.text}"
        is BackendEvent.Failed -> "failed ${e.auth} ${e.retryable} ${e.message}"
        is BackendEvent.Delivered -> "delivered"
        is BackendEvent.AsksToWait -> "asks for ${e.seconds}"
        is BackendEvent.Taken -> "taken but ${e.left}"
        is BackendEvent.Spent -> "spent ${e.usage}"
        is BackendEvent.Lost -> "lost ${e.usage}"
    }

    /** Each line's events, how it stands at the end, and none when a line made Kotlin throw. */
    private fun streamed(claude: Boolean, lines: List<String>): List<String>? = runCatching {
        val c = ClaudeStream()
        val x = CodexStream()
        lines.map { l -> (if (claude) c.line(l) else x.line(l)).map { clean(heard(it)) }.toString() + if (claude && c.begun) " begun" else "" } + (if (claude) "${c.finished?.let(::heard)} ${c.served} used ${c.used} steps ${c.steps} turnings ${c.turnings} calls ${c.calls}" else "${x.finished?.let(::heard)} steps ${x.steps}")
    }.getOrNull()

    private fun delta(text: String) = """{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"$text"}}}"""
    private const val START = """{"type":"stream_event","event":{"type":"message_start"}}"""
    private fun init(servers: String, more: String = "") = """{"type":"system","subtype":"init","session_id":"s-1","model":"m-one","mcp_servers":$servers$more}"""
    private const val JOINED = """[{"name":"other","status":"failed"},7,{"name":"neue","status":"connected"}]"""

    private val claudes: List<Pair<String, List<String>>> = listOf(
        "an answer" to listOf(
            init(JOINED), START, """{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"Let me see."}}}""", delta("The newt "), delta("wins."), """{"type":"assistant","message":{"model":"m-two","content":[{"type":"text","text":" The newt wins. "}]}}""",
            """{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"tool_use","name":"mcp__neue__get_deck","input":{}},{"type":"tool_use","name":"WebSearch","input":{"max":2,"query":"pond newt"}}]}}""", """{"type":"user","message":{"content":[{"type":"tool_result"}]}}""",
            START, delta("Then "), delta("the heron."), """{"type":"assistant","message":{"content":[{"type":"text","text":"Then the heron."}]}}""", """{"type":"result","subtype":"success","is_error":false,"result":"Then the heron.","total_cost_usd":0.25,"usage":{"input_tokens":10,"output_tokens":20,"cache_read_input_tokens":300,"cache_creation_input_tokens":4}}""",
        ),
        "words that never streamed" to listOf(init("[]"), """{"type":"assistant","message":{"content":[{"type":"text","text":"Whole."},{"type":"text","text":"  "},{"type":"text","text":"And more."},{"type":"image"},5]}}""", """{"type":"assistant","message":{"content":[{"type":"text","text":"Last."}]}}""", """{"type":"result","result":"Last."}"""),
        "nobody signed in" to listOf(init("[]"), """{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"Fine so far."},{"type":"text","text":"Invalid API key, please run /login"}]}}""", """{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"A limit is reached."}]}}"""),
        "begun with nothing said" to listOf("""{"type":"assistant"}""", """{"type":"assistant","message":{}}""", """{"type":"assistant","message":{"content":"x"}}""", """{"type":"assistant","message":{"content":[]}}"""),
        "begun by a call, though it speaks of a login" to listOf("""{"type":"assistant","message":{"content":[{"type":"tool_use","name":"t","input":{"text":"/login"}},7]}}"""),
        "begun by an event that is none" to listOf("noise", """{"type":"stream_event"}"""),
        "words lost on the way" to listOf(START, delta("Pond Ne"), """{"type":"assistant","message":{"content":[{"type":"text","text":"Pond Newt is a starter."}]}}""", """{"type":"result","subtype":"success","result":"x"}"""),
        "only streamed" to listOf(START, delta(" Pond "), delta(""), delta(" Newt "), """{"type":"result","subtype":"success"}"""),
        "streamed twice and never whole" to listOf(START, delta("One."), """{"type":"assistant","message":{"model":" ","content":[{"type":"tool_use","name":"Task"}]}}""", START, delta("Two."), """{"type":"result","subtype":"success"}"""),
        "one that broke off, then one whole" to listOf(START, delta("Lost"), START, """{"type":"assistant","message":{"model":"m-two","content":[{"type":"text","text":"Whole."}]}}""", """{"type":"assistant","message":{"model":"","content":[]}}""", """{"type":"result","subtype":"erroneous","result":"x"}"""),
        "failed with a blank" to listOf("""{"type":"result","is_error":true,"result":" "}"""),
        "failed with a kind and a blank" to listOf("""{"type":"result","subtype":"error_during_execution","result":"\n"}"""),
        "only its end" to listOf("""{"type":"result","subtype":"success","result":"From the end."}"""),
        "nothing said" to listOf("""{"type":"result"}"""),
        "two turns" to listOf("""{"type":"result","result":"a","total_cost_usd":0.1,"usage":{"input_tokens":1,"output_tokens":2}}""", """{"type":"result","result":"b","usage":{"input_tokens":"10","output_tokens":20.5,"cache_read_input_tokens":3e2}}""", """{"type":"result","result":"c"}""", """{"type":"result","result":"d","total_cost_usd":"0.75","usage":{"input_tokens":100,"cache_creation_input_tokens":9223372036854775807}}""", """{"type":"result","result":"e","total_cost_usd":null,"usage":{"cache_creation_input_tokens":5}}"""),
        "failed" to listOf(delta("Half"), """{"type":"result","subtype":"error_max_turns","is_error":false,"usage":{"input_tokens":5}}""", """{"type":"result","is_error":true,"result":"Invalid API key \u00b7 Please run /login"}""", """{"type":"result","is_error":"TRUE","result":" "}""", """{"type":"result","is_error":"no","subtype":"Error"}""", """{"type":"result","is_error":true}"""),
        "out of the turns it was given" to listOf(delta("So far "), delta("three."), """{"type":"assistant","message":{"model":"m-two","content":[{"type":"text","text":"So far three."},{"type":"tool_use","name":"mcp__neue__get_deck","input":{}}]}}""", """{"type":"result","subtype":"error_max_turns","is_error":true,"errors":["Reached maximum number of turns (2)"],"total_cost_usd":0.5,"usage":{"input_tokens":7,"output_tokens":3}}"""),
        "the plan's limit met" to listOf("""{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","utilization":0.9}}""", """{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1800000000}}""", """{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"You've hit your session limit"}]}}""", """{"type":"result","subtype":"success","is_error":true,"result":"You've hit your session limit","total_cost_usd":0.5,"usage":{"input_tokens":7,"output_tokens":3}}"""),
        "a limit gone past by paying" to listOf("""{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","isUsingOverage":true}}""", """{"type":"result","is_error":true,"result":"x"}"""),
        "a limit let go again" to listOf("""{"type":"rate_limit_event","rate_limit_info":{"status":"rejected"}}""", """{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}""", """{"type":"rate_limit_event"}""", """{"type":"result","is_error":true,"result":"x"}"""),
        "failed as its provider was busy" to listOf("""{"type":"result","is_error":true,"result":"API Error: 529 {\"type\":\"error\",\"error\":{\"message\":\"Overloaded\"}}"}""", """{"type":"result","is_error":true,"result":"API Error: 400 made up"}"""),
        "failed with its errors named" to listOf("""{"type":"result","subtype":"error_during_execution","is_error":true,"errors":[" ",7,"It broke."]}""", """{"type":"result","subtype":"error_during_execution","is_error":true,"errors":[" ",null,{}]}"""),
        "failed for the login" to listOf("""{"type":"result","is_error":true,"result":"Invalid API key \u00b7 Please run /login"}"""),
        "servers that did not join" to listOf(init("""[{"name":"neue","status":"failed"}]"""), init("""[{"name":"neue"}]"""), init("""[{"name":"neue","status":null}]"""), init("""[{"name":"neue","status":"failed"},{"name":"neue","status":"connected"}]"""), init("{}"), init("null"), """{"type":"system","subtype":"init"}""", """{"type":"system","subtype":"init","model":" "}""", """{"type":"system","subtype":"other","session_id":"s-2"}""", """{"type":"system","subtype":"init","session_id":5,"model":7}"""),
        "tools seen" to listOf("{}", """{"url":"https://example.org","query":null}""", """{"prompt":"","command":"ls"}""", """{"a":[1, 2],"b":"\u00e9"}""", "7", """{"query":{"a":1},"command":"run \ud835\udd52"}""", """{"query":"${"\ud835\udd52a".repeat(60)}"}""").map { """{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Task","input":$it},{"type":"tool_use","input":$it},{"type":"tool_use","name":"mcp__other__x"}]}}""" },
        "lines that say nothing" to listOf("", " ", "noise", "[1]", "{", "{}", "7", "null", "{\"type\":5}", """{"type":"assistant"}""", """{"type":"assistant","message":[]}""", """{"type":"assistant","message":{"content":"x"}}""", """{"type":"stream_event"}""", """{"type":"stream_event","event":{"type":"content_block_delta"}}""", """{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"input_json_delta","text":"x"}}}""", """{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":""}}}""", """{"type":"stream_event","event":{"type":"message_stop"}}""", "  ${delta("led")}\r", """{"type":"unknown"}""", delta("a\\nb \\u00e9 \\ud835\\udd52")),
    )

    private fun item(kind: String, body: String) = """{"type":"item.$kind","item":{$body}}"""

    private val codexes: List<Pair<String, List<String>>> = listOf(
        "an answer" to listOf("""{"type":"thread.started","thread_id":"th-1"}""", """{"type":"turn.started"}""", item("started", """"type":"reasoning""""), item("completed", """"type":"reasoning","text":"x""""), item("started", """"type":"web_search","query":"pond newt""""), item("started", """"type":"mcp_tool_call","server":"neue","tool":"get_deck""""), item("started", """"type":"mcp_tool_call","server":"other","tool":"x""""),
            item("updated", """"type":"agent_message","text":"The ne""""), item("completed", """"type":"agent_message","text":" The newt wins. """"), item("completed", """"type":"agent_message","text":" """"), item("completed", """"type":"agent_message","text":"Then the heron.\n""""), """{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":7}}"""),
        "items" to listOf(item("started", """"type":"web_search""""), item("completed", """"type":"web_search","query":"x""""), item("updated", """"type":"mcp_tool_call""""), item("started", """"type":"command_execution","command":"ls""""), item("started", """"type":"command_execution""""), item("completed", """"type":"command_execution","command":"ls""""), item("completed", """"type":"error","message":"${"\ud835\udd52".repeat(99)}xyz""""), item("started", """"type":"error""""), item("started", """"type":"file_change""""), """{"type":"item.started"}""", """{"type":"item.started","item":[]}""", """{"type":"item.deleted","item":{"type":"reasoning"}}""", """{"type":"turn.completed"}"""),
        "failed" to listOf("""{"type":"error","message":"Reconnecting... 1/5 (stream lost)"}""", """{"type":"error","message":"Reconnecting"}""", """{"type":"error","message":"it broke (badly)"}""", """{"type":"error"}""", """{"type":"turn.failed"}""", """{"type":"error","message":"last status: 429 Too Many"}""", """{"type":"turn.failed"}""", """{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized"}}""", """{"type":"turn.failed","error":{"message":"stream disconnected before completion"}}"""),
        "failed with why" to listOf("""{"type":"turn.failed","error":{"message":"HTTP 401"}}"""),
        "failed with no words" to listOf("""{"type":"turn.failed","error":{"code":1}}"""),
        "refused, not for the login" to listOf("""{"type":"error","message":"Reconnectin (x)"}""", """{"type":"error","message":"Reconnecting  2/5  (x) (y)"}""", """{"type":"turn.failed","error":{"message":"HTTP 403"}}"""),
        "a tool of another's, done" to listOf(item("completed", """"type":"mcp_tool_call","server":"other","tool":"x""""), item("completed", """"type":"mcp_tool_call","server":"neue","tool":"x"""")),
        "failed for the login" to listOf("""{"type":"error","message":"x"}""", """{"type":"turn.failed","error":{"message":"Please log in"}}"""),
        "the plan's limit met" to listOf("""{"type":"error","message":"You\u2019ve hit your usage limit. Try again later."}""", """{"type":"turn.failed","error":{"message":"You\u2019ve hit your usage limit. Try again later."}}"""),
        "only an error" to listOf("""{"type":"error","message":"Unauthorized"}"""),
        "an error and then an end" to listOf("""{"type":"error","message":"x"}""", """{"type":"turn.completed","usage":{"input_tokens":-9223372036854775808,"cached_input_tokens":1}}"""),
        "nothing" to listOf("", "noise", "{", "[]", "{}", """{"type":"thread.started"}"""),
    )

    private fun cli(): List<ParityCase> = buildList {
        val images = listOf(Part.Image("a.png", "image/png", 1, 1, "QUJD"), Part.Image("b.png", "image/png", 1, 1, null), Part.Image("c.jpg", "image/jpeg", 1, 1, ""))
        val r = SplitMix(67_401)
        val said = listOf("", " ", "opus-like", "high")
        for (i in 0 until 40) {
            val (model, effort, resume, prompt) = listOf(said[r.below(4)], said[r.below(4)], listOf("-", "", " ", "s-1")[r.below(4)], listOf("hello", "", " \n", "caf\u00e9 \"x\"\n\ud835\udd52")[r.below(4)])
            val web = CliWeb(r.below(2) == 0, r.below(2) == 0)
            val pics = listOf(emptyList(), emptyList(), images, images.drop(1).take(1), images.drop(2))[r.below(5)]
            val turns = listOf(null, 0, 12)[r.below(3)]
            val stream = r.below(3) == 0
            val at = listOf("model" to p(model), "effort" to p(effort), "resume" to p(resume), "prompt" to p(prompt), "search" to p(web.search), "fetch" to p(web.fetch))
            add(case("claude started $i", "claude-launch", *at.toTypedArray(), "pictures" to steps(pics.map { listOf(it.mime, it.data ?: "-") }), "turns" to p(turns ?: "-"), "stream" to p(stream),
                expect = words(launched(ClaudeCli.launch("claude", prompt, "/s.md", "/m.json", model, effort, resume.takeIf { it != "-" }, pics, web, turns, stream)))))
            add(case("codex started $i", "codex-launch", *at.toTypedArray(), "pictures" to words(pics.map { it.file }), expect = words(launched(CodexCli.launch("codex", prompt, "/work", "http://127.0.0.1:5/mcp", "a token", model, effort, resume.takeIf { it != "-" }, pics.map { it.file }, web)))))
        }
        fun stream(name: String, claude: Boolean, lines: List<String>) { streamed(claude, lines)?.let { add(case(name, if (claude) "claude" else "codex", "lines" to words(lines), expect = words(it))) } }
        for ((claude, all) in listOf(true to claudes, false to codexes)) {
            val who = if (claude) "claude" else "codex"
            for ((name, lines) in all) {
                stream("$who, $name", claude, lines)
                for (i in lines.indices) {
                    stream("$who, $name, line $i lost", claude, lines.filterIndexed { k, _ -> k != i })
                    stream("$who, $name, line $i twice", claude, lines.take(i + 1) + lines.drop(i))
                    stream("$who, $name, line $i cut", claude, lines.take(i) + clean(lines[i].take(lines[i].length / 2)) + clean(lines[i].drop(lines[i].length / 2)) + lines.drop(i + 1))
                }
                stream("$who, $name, backwards", claude, lines.reversed())
            }
            // A cost or an `is_error` that is a list or an object makes Kotlin throw: such a stream is not asked.
            val seeds = all.flatMap { it.second }.filter { runCatching { Json.parseToJsonElement(it) is JsonObject }.getOrDefault(false) }
            ParityStir.documents("a line of $who", seeds).chunked(12).forEachIndexed { i, some -> stream("$who, shaken $i", claude, some) }
        }
        // What it was written and has not begun on: `w` written, `l` a line, with the steps and turnings by then.
        fun unread(name: String, script: List<List<Any>>) {
            val of = CliUnread()
            add(case(name, "cli-unread", "script" to steps(script), expect = words(script.map { (what, now, begun, turned) ->
                if (what == "w") { of.written((now as Int).toLong()); "-" } else "${of.line(begun as Int, turned as Int, what == "call", (now as Int).toLong())}"
            })))
        }
        fun w(now: Int) = listOf<Any>("w", now, 0, 0)
        fun l(now: Int, begun: Int, turned: Int) = listOf<Any>("l", now, begun, turned)
        fun call(now: Int, begun: Int, turned: Int) = listOf<Any>("call", now, begun, turned)
        val began = l(0, 1, 0)
        unread("words read by the message after a tool's answer", listOf(began, w(10), l(500, 1, 0), l(600, 1, 1), l(900, 2, 1), l(950, 2, 2)))
        unread("words a tool's answer crossed", listOf(began, w(10), l(60, 1, 1), l(400, 2, 1), l(700, 2, 2), l(800, 3, 2)))
        unread("words crossed by the last of them that counts", listOf(began, w(10), l(109, 1, 1), l(300, 2, 1), l(400, 3, 1)))
        unread("words crossed, and a call by the message after", listOf(began, w(10), call(15, 1, 0), l(60, 1, 1), call(70, 1, 1), l(400, 2, 1), call(700, 2, 1), l(800, 2, 2)))
        unread("words crossed, and a message that begins with its call", listOf(began, w(10), l(60, 1, 1), call(400, 2, 1), l(800, 2, 2)))
        unread("words a tool's answer did not cross", listOf(began, w(10), l(110, 1, 1), l(300, 2, 1)))
        unread("words two answers of one message crossed", listOf(began, w(10), l(20, 1, 1), l(30, 1, 2), l(400, 2, 2), l(600, 2, 3)))
        unread("a turning much later after one that crossed", listOf(began, w(10), l(20, 1, 1), l(900, 1, 2), l(1000, 2, 2), l(1100, 3, 2), l(1200, 3, 3)))
        unread("words before and after an answer", listOf(began, w(10), l(500, 1, 1), w(510), l(700, 2, 1), l(900, 2, 2), l(950, 3, 2)))
        for (i in 0 until 60) {
            var (now, begun, turned) = listOf(0, 0, 0)
            unread("written and read $i", List(18) {
                now += listOf(0, 7, 40, 99, 100, 300)[r.below(6)]
                when (r.below(4)) { 0 -> w(now); 1 -> l(now, ++begun, turned); 2 -> l(now, begun, ++turned); else -> if (r.below(2) == 0) call(now, begun, turned) else l(now, begun, turned) }
            })
        }
        val statuses = listOf("", "{}", "{\"loggedIn\":true}", "warning\n{\"loggedIn\": false, \"x\": 1}\n", "{\"loggedIn\":\"TRUE\"}", "{\"loggedIn\":null}", "{\"loggedIn\":1}", "{\"loggedIn\":[]}", "{\"loggedIn\":true} x", "no { here", "[{\"loggedIn\":true}]", "logged in", "{\"x\":{\"y\":1},\"loggedIn\":true}") + ParityStir.documents("a login's status", listOf("{\"loggedIn\": true, \"method\": \"oauth\"}"))
        add(case("logged in to claude", "claude-login", "of" to words(statuses), expect = words(statuses.map { ClaudeCli.loggedIn(it) })))
        val codexSays = listOf("Logged in using x", "Not logged in", "Not logged i~", "NOT LOGGED IN", "").flatMap { t -> listOf(0, 1).map { listOf(it, t) } }
        add(case("logged in to codex", "codex-login", "of" to steps(codexSays), expect = words(codexSays.map { (c, t) -> CodexCli.loggedIn(c as Int, "$t") })))
        val failures = listOf("Please run /login", "log in first", "You are not Logged In", "INVALID API KEY", "authentication_error", "Unauthorized", "OAuth token expired", "network lost", "the author left", "", "login", "No conversation found with session ID: 1", "no CONVERSATION found", "conversation found") + listOf("/login", "log in", "logged in", "invalid api key", "authentication", "unauthorized", "oauth", "no conversation found").map { it.dropLast(1) + "~" }
        add(case("what went wrong", "failures", "of" to words(failures), expect = words(failures.map { "${ClaudeStream.looksLikeAuth(it)} ${CliCarry.lostSession(it)}" } + CliCarry.lostSession(null))))
        val offers = listOf("", "web_search", "web_fetch", "web_search web_fetch", "look Web_Search", "web_searches")
        add(case("its own web", "web", "of" to words(offers), expect = words(offers.flatMap { o -> val names = o.split(' '); listOf(false, true).map { on -> CliWeb.forTurn(TurnRequest("s", emptyList(), names.map(::spec), serverWeb = on)) } + CliWeb.offered(names) } + CliWeb.NONE)))
        val makers = Providers.all.map { it.id } + listOf("", "nobody")
        add(case("its provider's web", "web-held", "of" to words(offers), "makers" to words(makers), expect = words(makers.flatMap { m -> offers.flatMap { o -> listOf(false, true).map { on -> "$m $on $o: ${CliWeb.inHands(m, o.split(' '), on)}" } } })))
        val models = listOf("", "made-up/lamp", "made-up/lamp:ONLINE", "Perplexity/lamp", "sonar-made", "lamp-search-made", "o0-deep-research", "searching", "online", "research", "groq/compound", "Groq/Compound-Mini", "compound-beta")
        add(case("a model that searches by itself", "web-itself", "of" to words(models), expect = words(models.map { "$it: ${CliWeb.byItself(it)}" })))
        val configs = listOf(listOf("http://127.0.0.1:5/mcp", "tok"), listOf("", ""))
        add(case("its servers", "config", "of" to steps(configs), expect = words(configs.map { (u, t) -> ClaudeCli.mcpConfig(u, t) } + CliNames.MCP_NAME + CliNames.CLAUDE_PREFIX + CodexCli.TOKEN_ENV + ClaudeCli.TOOL_WAIT_MS + CliCarry.CAP + summarise(null))))

        fun turn(t: List<String>): ChatTurn = when (t[0]) {
            "P" -> ChatTurn(Role.USER, listOf(Part.Context("a page"), Part.Text(t[1])))
            "A" -> ChatTurn(Role.ASSISTANT, listOf(Part.Reasoning("hm"), Part.Text(t[1])))
            "AA" -> ChatTurn(Role.ASSISTANT, listOf(Part.Text(t[1]), Part.Text(t[1])))
            "T" -> ChatTurn(Role.USER, listOf(Part.ToolResult("t", "look", t[1])))
            "S" -> ChatTurn(Role.USER, listOf(Part.Text(t[1])), by = "app:crew")
            "K" -> ChatTurn(Role.USER, listOf(Part.Text(t[1])), taken = true)
            "Q" -> QueuedWords.turn(listOf(Queued(t[1])), 5)
            "QK" -> QueuedWords.turn(listOf(Queued(t[1])), 5).copy(taken = true)
            else -> ChatTurn(Role.USER, listOf(Part.Context(t[1])))
        }
        fun carry(name: String, history: List<List<String>>, message: String, cap: Int) = add(case(name, "carry", "history" to steps(history), "message" to p(message), "cap" to p(cap), expect = words(listOf(CliCarry.message(history.map(::turn), message, cap)) + CliCarry.unheard(history.map(::turn)).map { it.text } + listOf(0, 1, 2).map { n -> CliCarry.taken(history.map(::turn), n).joinToString("") { if (it.taken) "t" else "-" } } + CliCarry.answered(history.map(::turn), ChatTurn.assistant("so far")).joinToString(" ") { it.text.trim().take(6) + "/" + it.personText.take(6) })))
        val talk = listOf(listOf("P", "Build me newts."), listOf("A", " Done. "), listOf("T", "a result"), listOf("AA", "Two parts"), listOf("P", " "), listOf("C", "only a page"), listOf("P", "I go second \ud835\udd52."), listOf("A", "Good."), listOf("P", "Now side it"))
        for (n in 0..talk.size) carry("the first $n turns", talk.take(n), "Now side it", CliCarry.CAP)
        carry("one the program had begun on", listOf(listOf("P", "Add three"), listOf("A", "Yes"), listOf("K", "Add two more"), listOf("P", "And one"), listOf("P", "What is a comet?")), "What is a comet?", CliCarry.CAP)
        carry("queued and never read", listOf(listOf("P", "Add three"), listOf("Q", "Add two"), listOf("Q", "Not two")), "Not two", CliCarry.CAP)
        carry("queued, the first of them read", listOf(listOf("K", "Add three"), listOf("QK", "Add two"), listOf("Q", "Not two"), listOf("P", "go")), "go", CliCarry.CAP)
        carry("queued and read, the last word said", listOf(listOf("K", "Add three"), listOf("QK", "Add two")), "go", CliCarry.CAP)
        carry("queued after an answer", listOf(listOf("P", "Add three"), listOf("A", "So"), listOf("Q", "Add two")), "go", CliCarry.CAP)
        carry("queued on a tool's answer", listOf(listOf("Q", "One"), listOf("T", "a result"), listOf("Q", "Two")), "go", CliCarry.CAP)
        carry("the supervisor's words", listOf(listOf("P", "Build it"), listOf("S", "Carry on"), listOf("A", "Yes"), listOf("P", "go")), "go", CliCarry.CAP)
        for (cap in listOf(0, 20, 33, 34, 8, 9, 10, 35, 36, 37, 60, 100)) carry("within $cap", talk, "go", cap)
        for (i in 0 until 12) carry("made up $i", List(r.below(9)) { listOf(listOf("P", "A", "T", "C", "AA")[r.below(5)], listOf("a", "bb cc", " ", "a longer line of words \u00e9")[r.below(4)]) }, "m", 20 + r.below(80))
    }
}

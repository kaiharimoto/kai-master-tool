package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.motion.DeskLean
import com.kaiharimoto.mastertool.core.motion.FamilyEase
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.case
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.number
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.sha
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.steps
import com.kaiharimoto.mastertool.core.parity.ParityWorldDesk.words
import com.kaiharimoto.mastertool.core.world.BoardKind
import com.kaiharimoto.mastertool.core.world.apps.AppKind
import com.kaiharimoto.mastertool.core.world.desk.AiDoes
import com.kaiharimoto.mastertool.core.world.desk.AiNow
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.AvatarPath
import com.kaiharimoto.mastertool.core.world.desk.AvatarPilot
import com.kaiharimoto.mastertool.core.world.desk.AvatarSign
import com.kaiharimoto.mastertool.core.world.desk.AvatarStatus
import com.kaiharimoto.mastertool.core.world.desk.AvatarTarget
import com.kaiharimoto.mastertool.core.world.desk.AvatarTargets
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskPoint
import com.kaiharimoto.mastertool.core.world.desk.DeskRect
import com.kaiharimoto.mastertool.core.world.desk.DeskWindow
import com.kaiharimoto.mastertool.core.world.desk.FocusDecision
import com.kaiharimoto.mastertool.core.world.desk.Icon
import com.kaiharimoto.mastertool.core.world.desk.WorldIcons
import com.kaiharimoto.mastertool.core.world.WorldCodec
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

/*
 * R7.6a, Ai's avatar on the World's desktop: where it goes, how it walks there, what it says, and the World's icons.
 * The clock is the case's own, a time a step.
 */
internal object ParityWorldAvatar {
    fun lanes(): List<ParityLane> = ParityTables.light(listOf(
        ParityLane("world-avatar", "com.kaiharimoto.mastertool.core.world.desk: AvatarPilot, AvatarTargets", avatar()),
        ParityLane("world-path", "com.kaiharimoto.mastertool.core.world.desk.AvatarPath; core.motion: FamilyEase, DeskLean.approach", walks()),
        ParityLane("world-status", "com.kaiharimoto.mastertool.core.world.desk.AvatarStatus", status()),
        ParityLane("world-icons", "com.kaiharimoto.mastertool.core.world.desk.WorldIcons; core.world.apps.AppKind", icons()),
    ))

    private fun opt(s: String): String? = s.takeIf { it != "-" }
    private fun app(s: String): AppRef = checkNotNull(AppRef.parse(s))

    private fun does(w: List<String>): AiDoes = when (w[0]) {
        "turn-start" -> AiDoes.TurnStart
        "write" -> AiDoes.Write(w[1])
        "run" -> AiDoes.Run(w[1])
        "tool" -> AiDoes.Tool(w[1], opt(w[2]))
        "show" -> AiDoes.Show(w[1], opt(w[2]))
        "make" -> AiDoes.MakeApp(w[1], w[2])
        "open" -> AiDoes.OpenApp(w[1], w[2])
        "press" -> AiDoes.Press(w[1], w[2], w[3])
        "read" -> AiDoes.Read(app(w[1]), w[2])
        "question" -> AiDoes.Question
        "turn-end" -> AiDoes.TurnEnd
        else -> error(w[0])
    }

    private val doings = listOf(
        listOf("turn-start"), listOf("write", "lib/deck-odds.js"), listOf("write", "plan"), listOf("run", "snippet.js"), listOf("run", "a/b/one long run"), listOf("tool", "card_web", "-"), listOf("tool", "openings", "50,000 hands"), listOf("show", "t3", "-"), listOf("show", "t4", "\u201cOpeners \u2265 1\u201d by turn"), listOf("show", "t5", "\"\""),
        listOf("make", "odds", "Hand odds"), listOf("open", "odds", "Hand odds"), listOf("press", "odds", "Hand odds", "draw"), listOf("read", "library", "library"), listOf("read", "library", "the guide"), listOf("read", "editor", "notes/plan.md"), listOf("read", "editor", "plan.md"), listOf("read", "browser", "a page"), listOf("read", "app:odds", "Odds"), listOf("question"), listOf("turn-end"),
    )

    // ---- world-avatar -------------------------------------------------------------------------------------------------

    private fun desk(open: String): Desk = Desk(windows = open.split(' ').filter { it.isNotEmpty() }.map { DeskWindow(it) })

    private fun avatar(): List<ParityCase> = buildList {
        val asked = doings.flatMap { d -> listOf("", "editor terminal app:odds", "browser library thoughts").flatMap { open -> FocusDecision.entries.map { listOf(open, it.name) + d } } }
        add(case("routes", "route", "asked" to steps(asked), expect = words(asked.map { AvatarPilot.route(does(it.drop(2)), desk(it[0]), FocusDecision.valueOf(it[1])).joinToString("; ") })))
        add(case("waits", "waits", expect = words(listOf(true to true, true to false, false to true, false to false).map { AvatarPilot.arriveWait(it.first, it.second) })))
        for (run in 1..40) {
            val r = SplitMix(76_700L + run)
            var now = 0L
            val todo = buildList {
                if (run % 5 == 0) add(listOf("next", "0", "true"))
                repeat(60) {
                    now += r.below(300)
                    add(when (r.below(12)) {
                        0, 1 -> listOf("on", listOf("", "editor terminal", "browser app:odds")[r.below(3)], if (r.below(3) == 0) FocusDecision.entries[r.below(3)].name else "RAISE") + doings[r.below(doings.size)]
                        2 -> if (r.below(3) == 0) listOf("skip") else listOf("next", "$now", "true")
                        3 -> listOf("next", "${now - r.below(400)}", "${r.below(2) == 0}")
                        4 -> listOf("next", "${now + 3_000}", "true").also { now += 3_000 }
                        else -> listOf("next", "$now", "${r.below(5) > 0}")
                    })
                }
            }
            val p = AvatarPilot()
            fun stands() = "${p.current}|${p.status}|${p.doing}|${p.asleep}|${p.behind}"
            val seen = todo.map { w ->
                val answer = when (w[0]) {
                    "on" -> { p.on(does(w.drop(3)), desk(w[1]), FocusDecision.valueOf(w[2])); "" }
                    "skip" -> { p.skip(); "" }
                    else -> "${p.next(w[1].toLong(), w[2] == "true")}"
                }
                "${p.current?.anchor} ${p.status} ${p.asleep} ${p.behind} " + sha(answer + stands())
            }
            add(case("the pilot, run $run", "walk", "steps" to steps(todo), expect = words(seen + stands())))
        }
        for (run in 1..12) {
            val r = SplitMix(76_800L + run)
            fun pick(vararg xs: String) = xs[r.below(xs.size)]
            fun some() = "${number(r, 1300)}"
            val todo = List(60) {
                val place = listOf(pick("-", "editor", "browser", "app:odds"), Anchor.entries[r.below(Anchor.entries.size)].name, pick("-", "-", "t1", "draw"))
                when (r.below(8)) {
                    0, 1, 2 -> listOf("report") + place + listOf(some(), some(), some(), some())
                    3 -> if (r.below(3) == 0) listOf("forget", pick("editor", "browser", "app:odds")) else listOf("drop") + place
                    else -> listOf("point") + place + listOf(some(), some(), pick("28.0", "20.0", "33.3"))
                }
            } + (0..3).flatMap { listOf(listOf("report", "app:odds", "ICON", "-", some(), some(), "88.0", "80.0"), listOf("report", "app:odds", "CELL", "-", some(), some(), "40.0", "44.0"), listOf("point", "app:odds", "LAUNCH", "-", some(), some(), "28.0")) } + Anchor.entries.map { listOf("point", "editor", it.name, "-", "5.0", "6.0", "28.0") }
            val t = AvatarTargets()
            add(case("where things are, run $run", "targets", "steps" to steps(todo), expect = words(todo.map { w ->
                when (w[0]) {
                    "report" -> { t.report(opt(w[1]), Anchor.valueOf(w[2]), DeskRect(w[4].toDouble(), w[5].toDouble(), w[6].toDouble(), w[7].toDouble()), opt(w[3])); "" }
                    "forget" -> { t.forget(w[1]); "" }
                    "drop" -> { t.drop(opt(w[1]), Anchor.valueOf(w[2]), opt(w[3])); "" }
                    else -> "${t.rect(opt(w[1]), Anchor.valueOf(w[2]), opt(w[3]))} ${t.point(AvatarTarget(Anchor.valueOf(w[2]), opt(w[1]), opt(w[3])), DeskPoint(w[4].toDouble(), w[5].toDouble()), w[6].toDouble())}"
                }
            })))
        }
    }

    // ---- world-path ---------------------------------------------------------------------------------------------------

    private fun walks(): List<ParityCase> = buildList {
        val eased = (0..200).map { it / 200f } + listOf(-1f, 2f, 0.0001f, 0.9999f, 1e-7f)
        add(case("the easing", "ease", "at" to words(eased), expect = words(eased.map { FamilyEase.ease(it) })))
        val near = listOf(0f, 1f, -40f, 1366.5f).flatMap { a -> listOf(0f, 700.25f).flatMap { b -> listOf(0f, -1f, 0.001f, 0.016f, 0.06f, 0.5f, 9f).flatMap { s -> listOf(0f, 0.06f, 1f).map { h -> listOf(a, b, s, h) } } } }
        add(case("following", "approach", "asked" to steps(near), expect = words(near.map { (a, b, s, h) -> DeskLean.approach(a, b, s, h) })))
        val long = listOf(0.0, 10.0, 66.0, 67.0, 88.9, 100.0, 355.5, 356.0, 977.7, 978.0, 5000.0)
        add(case("a hop's time and height", "measures", "of" to words(long), expect = words(long.map { "${AvatarPath.duration(it)} ${AvatarPath.lift(it)}" })))
        for (run in 1..45) {
            val r = SplitMix(76_900L + run)
            var now = 100L
            val reduced = run % 6 == 0
            fun some() = "${number(r, 1300)}"
            val start = listOf(some(), some(), "$reduced")
            var ride = 0
            val todo = List(80) { i ->
                now += listOf(0, 8, 16, 16, 16, 33, 120, 700)[r.below(8)]
                when {
                    i == 0 || r.below(9) == 0 -> { ride = 0; listOf("hop", some(), some(), "$now", if (r.below(4) == 0) "${r.below(500)}" else "-") }
                    r.below(12) == 0 -> listOf("skip", "$now")
                    ride > 0 || r.below(8) == 0 -> { ride = if (ride == 0) 9 else ride - 1; listOf("follow", "${200 + ride * 7.3}", "${300.0 + ride % 2}", "$now") }
                    r.below(20) == 0 -> listOf("step", "${now - 50}")
                    r.below(25) == 0 -> listOf("hop-near", "0.1", "$now")
                    else -> listOf("step", "$now")
                }
            }
            val a = AvatarPath(DeskPoint(start[0].toDouble(), start[1].toDouble()), reduced)
            add(case("a walk, run $run", "walk", "start" to words(start), "steps" to steps(todo), expect = words(todo.map { w ->
                val at = when (w[0]) {
                    "hop" -> w[3].toLong().also { a.hopTo(DeskPoint(w[1].toDouble(), w[2].toDouble()), it, opt(w[4])?.toLong()) }
                    "hop-near" -> w[2].toLong().also { a.hopTo(a.position + DeskPoint(w[1].toDouble(), 0.0), it) }
                    "follow" -> w[3].toLong().also { a.follow(DeskPoint(w[1].toDouble(), w[2].toDouble()), it) }
                    "skip" -> w[1].toLong().also { a.skip(it) }
                    else -> w[1].toLong().also { a.step(it) }
                }
                "${a.position} ${a.target} ${a.landedAt} ${a.wantsFrames(at)} ${a.progress(at)} ${a.alpha(at)} ${a.lean(at)} ${a.direction(at)}"
            })))
        }
    }

    // ---- world-status -------------------------------------------------------------------------------------------------

    /** Whether a name reads as one of a file. */
    private val fileLike: (String) -> Boolean = AvatarStatus::looksLikeFile

    private fun full(s: AvatarStatus?): String = if (s == null) "null" else "$s ${s.expression.id} ${s.sign} ${s.text} ${s.pulses} ${s.speaksUp} ${AvatarStatus.hold(s)}"

    private fun status(): List<ParityCase> = buildList {
        add(case("what it went to do", "of", "asked" to steps(doings), expect = words(doings.map { full(AvatarStatus.of(does(it))) } + listOf(AvatarStatus.THINK, AvatarStatus.ANSWER, AvatarStatus.WAITING, AvatarStatus.DONE).map(::full))))
        val runs = listOf(listOf("lib/a.js", "true", ""), listOf("lib/a.js", "false", "TypeError"), listOf("a run", "false", " Python is off on this computer"), listOf("a run", "true", "Python is off"), listOf("a.python", "false", "python is off"), listOf("a.pythons", "false", "x"))
        add(case("how a run ended", "ran", "asked" to steps(runs), expect = words(runs.map { (l, ok, e) -> full(AvatarStatus.ran(l, ok == "true", e)) })))
        val tools = listOf("card_info", "resolve_cards", "rulings", "duel_ruling", "banlist", "archetype_guide", "get_deck", "get_web", "get_siding", "memory_read", "recall", "session_search", "skill_view", "search_cards", "web_search", "web_fetch", "watch_video", "ygopro_tournament_decks", "ygopro_player", "ygopro_deck", "calculate", "hand_odds", "world_run", "world", "mcp__neue__world_tool", "mcp__neue__card_info", "mcp__other__card_info", "", "Edit")
        add(case("other tools", "tools", "tools" to words(tools), expect = words(tools.map { full(AvatarStatus.forTool(it)) + AvatarStatus.isWorldTool(it) })))

        val said = listOf<List<String>?>(null, listOf("write", "a.js"), listOf("question"), listOf("turn-end"), listOf("run", "b.js"))
        val ends = listOf<List<String>?>(null, listOf("a.js", "true", ""), listOf("a.js", "false", "no"), listOf("a.js", "false", "Python is off"))
        val resolved = buildList {
            for (d in said.indices) for (e in ends.indices) for (since in listOf(50, 150)) for (now in listOf(120, 2_599, 2_600, 8_099, 8_100)) for ((n, ai) in listOf("0 - 0 0", "1 - 0 0", "1 - 0 1", "1 rulings 0 0", "1 world_run 0 1", "0 rulings 0 1", "1 rulings 1 0", "1 rulings 0 1").withIndex())
                if ((d + e + since / 50 + now + n) % 3 != 0) add(listOf(d, e, since, now, ai))
        }
        add(case("what it says now", "resolve", "said" to steps(said.map { it ?: emptyList() }), "ends" to steps(ends.map { it ?: emptyList() }), "asked" to steps(resolved), expect = words(resolved.map { (d, e, since, now, ai) ->
            val a = "$ai".split(' ')
            val end = ends[e as Int]?.let { AvatarStatus.ran(it[0], it[1] == "true", it[2]) }
            AvatarStatus.resolve(said[d as Int]?.let { AvatarStatus.of(does(it)) }, "$since".toLong(), end, 100, AiNow(a[0] == "1", opt(a[1]), a[2] == "1", a[3] == "1"), "$now".toLong())?.let { "${it.kind} ${it.text}" } + " ${AvatarStatus.expires(end, 100)}"
        })))
        val plates = buildList { for (s in listOf("-", "write", "turn-end", "question")) for (n in 0..31) add(listOf(s, n)) }
        add(case("the plate", "plate", "asked" to steps(plates), expect = words(plates.map { (s, n) ->
            val b = (0..4).map { (n as Int) shr it and 1 == 1 }
            AvatarStatus.plate(opt("$s")?.let { AvatarStatus.of(does(listOf(it, "a.js"))) }, b[0], b[1], b[2], b[3], b[4])
        })))
        val r = SplitMix(77_001)
        val places = List(160) { i ->
            val room = listOf("0.0", "48.0", if (i % 4 == 0) "150.0" else "1366.0", if (i % 5 == 0) "20.0" else "676.0")
            listOf("${number(r, 1400)}", "${number(r, 720)}", "28.0", "${20 + number(r, 200)}", "${20 + r.below(20)}.0") + (if (i % 9 == 0) listOf("-") else room)
        } + listOf(listOf("100.0", "100.0", "28.0", "50.0", "20.0", "0.0", "0.0", "180.0", "200.0"), listOf("10.0", "10.0", "20.0", "90.0", "20.0", "0.0", "0.0", "100.0", "40.0")) +
            // Too narrow for either side, the avatar moved across: the roomier side, the right one when they are even.
            listOf(-20.0, 20.0, 60.0, 74.9, 75.0, 75.1, 85.0, 90.0, 100.0, 130.0).flatMap { x -> listOf(28.0, 60.0).map { w -> listOf("${50.0 + x}", "100.0", "$w", "120.0", "20.0", "50.0", "0.0", "150.0", "200.0") } }
        add(case("where the plate stands", "place", "asked" to steps(places), expect = words(places.map { w ->
            val on = if (w[5] == "-") null else DeskRect(w[5].toDouble(), w[6].toDouble(), w[7].toDouble(), w[8].toDouble())
            val at = DeskPoint(w[0].toDouble(), w[1].toDouble())
            "${AvatarStatus.place(at, w[2].toDouble(), w[3].toDouble(), w[4].toDouble(), on)} ${AvatarStatus.onPage(at, on)} ${AvatarStatus.onPage(at, on, 28.0)}"
        })))
        val edge = DeskRect(10.0, 20.0, 100.0, 50.0)
        val edges = listOf(10.0 to 20.0, 9.9 to 20.0, -4.0 to 6.0, -4.1 to 30.0, 124.0 to 84.0, 124.1 to 30.0, 50.0 to 84.1, 50.0 to 5.9, 110.0 to 70.0, 110.1 to 70.0)
        add(case("on the page's edge", "edges", "bounds" to words(listOf(edge.x, edge.y, edge.w, edge.h)), "at" to steps(edges.map { listOf(it.first, it.second) }), expect = words(edges.map { AvatarStatus.onPage(DeskPoint(it.first, it.second), edge) to AvatarStatus.onPage(DeskPoint(it.first, it.second), edge, 28.0) })))
        val beats = (0L..2_400L step 75).toList() + listOf(-1L, -1_200L, 2_401L, 9_999_999_999L, Long.MIN_VALUE)
        add(case("the pulse", "breath", "at" to words(beats), expect = words(beats.map { AvatarStatus.breath(it) })))

        val named = listOf("matchup-kettle-lantern-v2.js", "deck-odds.js", "averyveryverylongfilenamewithnoparts.js", "a.b.c.d.e.f.g.h.i.j.k.js", "one two three four five", "one_two-three.four five six.python3", "noending-but-many-parts-in-it", ".hidden-file-with-long-name.md", "x-averyveryverylongpartindeed.js", "long-ending.abcdefghijklmnop", "notes-of-many-long-words.plans", "notes-of-many-long-words.planes", "\ud83d\ude00-smile-and-more-words-here.js", "-lead-and-trail-and-more-.js", "trailing-dash-name-long-.js", "\u00e9t\u00e9-en-ville-et-ailleurs.js")
        val asks = named.flatMap { n -> listOf(0, 12, 13, 16, 18, 20, 24, 40).map { listOf(n, it) } }
        add(case("short names", "names", "asked" to steps(asks), expect = words(asks.map { (n, room) -> AvatarStatus.shortName("$n", room as Int) } + named.map { fileLike(it) })))
        val files = listOf("a.js", "a.b.js", ".js", "a.", "a", "a.jsjsjs", "a.jsjsj", "a b.js", "a/b.js", "\u00e9.js", "a.\u00e9", "a.js\n", "-_.x", "..", "...a")
        add(case("what looks like a file", "files", "of" to words(files), expect = words(files.map { fileLike(it) })))
        val captions = doings.flatMap { d -> listOf(5, 20, 26, 34).map { listOf("$it") + d } } + listOf(listOf("20", "write", "x/matchup-kettle-lantern-v2.js"), listOf("26", "show", "t", "What each lantern is worth to Openers"), listOf("22", "show", "t", "What each lantern is worth to Openers"))
        add(case("captions", "words", "asked" to steps(captions), expect = words(captions.map { w -> AvatarStatus.of(does(w.drop(1)))?.words(w[0].toInt())?.let { "$it ${it.text}" } })))
        for ((i, some) in ParityStir.texts("file names", named, listOf("-", "_", ".", " ", ".js", "a", "\u00e9")).chunked(30).withIndex())
            add(case("shaken names ${i + 1}", "names", "asked" to steps(some.flatMap { listOf(listOf(it, 14), listOf(it, 22)) }), expect = words(some.flatMap { n -> listOf(14, 22).map { AvatarStatus.shortName(n, it) } } + some.flatMap { listOf(fileLike(it), fileLike(it)) }.filterIndexed { k, _ -> k % 2 == 0 })))
        val counted = listOf(0L, 5L, 999L, 1_000L, 50_000L, 1_234_567L, -1_000L, -12L, Long.MAX_VALUE, Long.MIN_VALUE)
        add(case("numbers in threes", "grouped", "of" to words(counted), expect = words(counted.map { AvatarStatus.grouped(it) })))
        val told = listOf(listOf("openings", "-"), listOf("openings", """{"trials":2000}"""), listOf(" OPENINGS ", """{"trials":"2e3"}"""), listOf("openings", """{"trials":"1500.7"}"""), listOf("openings", """{"trials":0}"""), listOf("openings", """{"trials":-4}"""), listOf("openings", """{"trials":null}"""), listOf("openings", """{"trials":[1]}"""), listOf("openings", """{"trials":"many"}"""), listOf("openings", """{"trials":" 7 "}"""), listOf("openings", """{"trials":1e30}"""), listOf("card-web", "-"), listOf("Side_Plan", "{}"))
        add(case("an instrument in a few words", "instrument", "asked" to steps(told), expect = words(told.map { (n, a) -> AvatarStatus.instrument(n, opt(a)?.let { WorldCodec.json.parseToJsonElement(it).jsonObject }) })))
    }

    // ---- world-icons --------------------------------------------------------------------------------------------------

    private fun drawn(i: Icon): String = "${i.name}: ${i.shapes.joinToString("; ")}"

    private fun icons(): List<ParityCase> = buildList {
        add(case("every icon", "all", expect = words(WorldIcons.ALL.map(::drawn) + WorldIcons.GLYPHS.map { (k, v) -> "$k ${v.name}" } + BuiltInApp.entries.map { WorldIcons.builtIn(it).name } + (BoardKind.entries + null).map { WorldIcons.page(it).name } + AvatarSign.entries.map { WorldIcons.sign(it).name } + AppKind.entries.map { WorldIcons.defaultGlyph(it) } + "${WorldIcons.TILE_FRAME}")))
        val tiles = listOf(listOf("Hand odds", "calculator", "-", "-"), listOf("Hand odds", "viewer", "dice", "h1"), listOf("hand", "drill", " DICE ", "-"), listOf("", "planner", "nothing", "--"), listOf("\u00e9t\u00e9 en ville", "notebook", "hand", "\u00e9\u00df"), listOf("3 lamps", "tracker", "", "abc"), listOf("a-b-c", "explorer", "web", "-"), listOf("---", "simulator", "-", " z9 "), listOf("\u0131x \u017fy", "simulator", "-", "\u0131"))
        add(case("tiles", "tiles", "asked" to steps(tiles), expect = words(tiles.map { (n, k, g, m) -> WorldIcons.tile(n, AppKind.of(k), opt(g), opt(m)).let { "${it.glyph.name} ${it.monogram}" } })))
        val kinds = listOf("viewer", " Drill ", "NOTEBOOK", "radio", "")
        add(case("kinds of app", "kinds", "of" to words(kinds), expect = words(kinds.map { AppKind.of(it).id } + AppKind.of(null).id)))
    }
}

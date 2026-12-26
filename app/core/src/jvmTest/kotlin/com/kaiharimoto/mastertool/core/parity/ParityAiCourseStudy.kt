package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.CourseTools
import com.kaiharimoto.mastertool.core.ai.course.CaptionCues
import com.kaiharimoto.mastertool.core.ai.course.CardMentions
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseBrief
import com.kaiharimoto.mastertool.core.ai.course.CourseExport
import com.kaiharimoto.mastertool.core.ai.course.CourseSearch
import com.kaiharimoto.mastertool.core.ai.course.DbReplay
import com.kaiharimoto.mastertool.core.ai.course.DbReplays
import com.kaiharimoto.mastertool.core.ai.course.KeyFrames
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.course.ReplayReading
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.course.ReplayStats
import com.kaiharimoto.mastertool.core.ai.course.Sections
import com.kaiharimoto.mastertool.core.ai.course.StudyChunks
import com.kaiharimoto.mastertool.core.ai.course.StudyQueue
import com.kaiharimoto.mastertool.core.ai.course.StudyRetry
import com.kaiharimoto.mastertool.core.ai.course.Transcript
import com.kaiharimoto.mastertool.core.ai.skills.CourseSkills
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.4b, `course-replays` and `course-study`: the DuelingBook replays a course links to (`DbReplays`, `ReplayReading`,
 * `ReplayStats`, `ReplayLibrary`), and the study itself: what comes next from the course as it is saved (`StudyQueue`), in
 * parts (`StudyChunks`), tried again (`StudyRetry`), read closely (`Sections`, `CardMentions`, `CourseSearch`), from a video
 * (`Transcript`, `CaptionCues`, `KeyFrames`), each step's words (`CourseBrief`) and the course as one page (`CourseExport`).
 * Every replay is `ParityDuelingBook`'s, made up; so is every other word.
 */
internal object ParityAiCourseStudy {
    fun lanes(): List<ParityLane> = listOf(replays(), study())

    private val strs = ParityAiCourse::strs
    private val ints = ParityAiCourse::ints
    private val opt = ParityAiCourse::opt
    private val text = ParityAiCourse::text
    private val replay = ParityAiCourse::replay
    private const val START = ParityAiCourse.START

    // ---- course-replays -------------------------------------------------------------------------------------------

    private fun action(a: DbReplay.Action): JsonObject = buildJsonObject {
        put("play", a.play); put("player", a.player); put("words", a.words); put("cards", strs(a.cards)); put("seconds", ParityJson.double(a.seconds)); put("chat", a.chat); put("phase", a.phase); put("public", a.public); put("at", a.at)
    }

    private fun dump(r: DbReplay?): JsonElement = if (r == null) JsonNull else buildJsonObject {
        put("players", strs(r.players)); put("format", r.format); put("actions", r.actions); put("talk", r.talk); put("opponents", buildJsonArray { (r.players + "Cy").forEach { add(opt(r.opponentOf(it))) } })
        put("games", buildJsonArray { r.games.forEach { g -> add(buildJsonObject {
            put("n", g.n); put("first", opt(g.first)); put("loser", opt(g.loser)); put("actions", g.actions)
            put("turns", buildJsonArray { g.turns.forEach { t -> add(buildJsonObject { put("n", t.n); put("player", t.player); put("actions", buildJsonArray { t.actions.forEach { add(action(it)) } }) }) } })
        }) } })
    }

    private fun counts(xs: List<Pair<String, Int>>): JsonArray = buildJsonArray { xs.forEach { (n, k) -> add(buildJsonArray { add(JsonPrimitive(n)); add(JsonPrimitive(k)) }) } }

    private fun reading(r: ReplayReading.Reading): JsonObject = buildJsonObject {
        put("players", strs(r.players)); put("format", r.format); put("cards", buildJsonArray { r.cards.forEach { (p, cs) -> add(buildJsonObject { put("player", p); put("cards", counts(cs)) }) } }); put("results", strs(ReplayReading.results(r)))
        put("games", buildJsonArray { r.games.forEach { g -> add(buildJsonObject {
            put("n", g.n); put("first", opt(g.first)); put("loser", opt(g.loser))
            put("turns", buildJsonArray { g.turns.forEach { t -> add(buildJsonObject { put("n", t.n); put("player", t.player); put("lines", buildJsonArray { t.lines.forEach { l -> add(buildJsonObject { put("who", l.who); put("text", l.text); put("chat", l.chat); put("phase", l.phase) }) } }) }) } })
        }) } })
    }

    private fun entry(e: ReplayLibrary.Entry): JsonObject = buildJsonObject {
        put("id", e.id); put("url", e.url); put("players", e.players); put("games", e.games); put("course", e.course); put("courseLabel", e.courseLabel); put("n", e.n); put("chapter", e.chapter); put("state", e.state)
        put("heldOut", e.heldOut); put("addedAt", e.addedAt); put("note", e.note); put("added", e.added); put("label", e.label)
    }

    private fun replays(): ParityLane {
        val c = ParityAiCourse.Cases()
        val urls = listOf(
            "", replay("900000001"), " ${replay("900000001-900000002")} ", "http://duelingbook.com/replay?game=2&id=900000001-7&utm=x", replay("900000001") + "&match=4&game=9", replay("900000001") + "&game=x", replay("x"), replay("900000001x"), "https://www.duelingbook.com/replay/?id=900000001#a&id=2",
            "https://www.duelingbook.com/Replay?id=900000001", "https://www.duelingbook.com/replay?ID=900000001", "https://www.duelingbook.com/replay?x=1;id=2", "https://www.duelingbook.com/deck?id=5", "ftp://www.duelingbook.com/replay?id=1", "https://www.duelingbook.com.evil.example/replay?id=1", "https://a_@www.duelingbook.com/replay?id=1", "https://notduelingbook.com/replay?id=900000001",
            "https://www.duelingbook.com/replay?id=900000001-", "https://www.duelingbook.com/replay?id=-9", "https://WWW.DuelingBook.com/replay?id=900000009",
        )
        for (u in urls + ParityStir.texts("replay addresses", urls, listOf("?", "&", "=", "/", "id=", "#", "-", "game=2", "&match=3", "www.", "duelingbook.com", "replay", "900000001", "https://", ":", "@"))) c.ask("url", { put("url", u) }, buildJsonObject { put("is", DbReplays.isReplay(u)); put("id", opt(DbReplays.id(u))); put("normal", opt(DbReplays.normal(u))) })
        val said = "Watch ${replay("900000012")}. Or (http://duelingbook.com/replay?id=900000013&game=1), <${replay("900000014")}>, HTTPS://WWW.DUELINGBOOK.COM/replay?id=900000015 and \"${replay("900000012")}\" [${replay("900000016")}] https://www.duelingbook.com/deck?id=1"
        for ((xs, t) in listOf(emptyList<Pair<String, String>>() to "", urls.map { "x" to it } to "", listOf("Game 1" to replay("900000012"), "Shop" to "https://courses.example/shop") to said)) {
            c.ask("found", { put("links", ParityAiCourse.links(xs)); put("text", t) }, strs(DbReplays.found(xs, t)))
        }
        val docs = ParityDuelingBook.written + ParityDuelingBook.drawn + ParityStir.documents("replays", ParityDuelingBook.written) + ParityDuelingBook.stirred()
        for (d in docs) {
            c.ask("parse", { put("raw", d) }, buildJsonObject { put("error", opt(DbReplays.error(d))); put("replay", dump(DbReplays.parse(d))) })
            val r = DbReplays.parse(d) ?: continue
            c.ask("render", { put("raw", d); put("heading", "Replay 3") }, JsonPrimitive(DbReplays.render(r, "Replay 3")))
            if (d in ParityDuelingBook.drawn.drop(3)) continue
            for (p in listOf(true, false)) c.ask("reading", { put("raw", d); put("private", p) }, buildJsonObject { put("reading", reading(ReplayReading.of(r, p))); put("cards", strs(ReplayReading.cards(r))) })
        }
        // What a course's replays show together.
        val read = (ParityDuelingBook.written + ParityDuelingBook.drawn).mapNotNull { d -> DbReplays.parse(d)?.let { d to it } }
        val some = read.filter { it.first in ParityDuelingBook.written }
        val sets = listOf(emptyList(), some.take(1), some, some.filter { it.second.players.isEmpty() }, some.takeLast(2) + read.filter { it.first in ParityDuelingBook.drawn.take(3) }.reversed())
        for (xs in sets) for (who in listOf(null, "Bo", "Nobody")) for (top in listOf(25, 3)) {
            val es = xs.mapIndexed { i, (_, r) -> ReplayStats.Entry(xs.size - i, i % 3 + 1, r) }
            val s = ReplayStats.of(es, who, top)
            c.ask("stats", { put("entries", buildJsonArray { es.forEachIndexed { i, e -> add(buildJsonObject { put("n", e.n); put("chapter", e.chapter); put("raw", xs[i].first) }) } }); put("who", opt(who)); put("top", top) }, buildJsonObject {
                put("focus", opt(s.focus)); put("lead", opt(ReplayStats.focus(es))); put("replays", s.replays); put("games", s.games); put("lost", ints(listOf(s.all.lost, s.first.lost, s.second.lost)))
                put("openers", counts(s.openers)); put("used", counts(s.used)); put("faced", counts(s.faced)); put("talk", s.talk); put("words", ReplayStats.words(s, es))
            })
        }
        // The library.
        fun ref(n: Int, id: String, st: Chapter.State = Chapter.State.READ, exam: Boolean = false, players: String = "", chapter: Int = 1) = ReplayRef(n, replay(id), chapter, state = st, exam = exam, players = players, games = n)
        val one = Course("c1", START, title = "Lantern lines", updatedAt = 5, replays = listOf(ref(3, "900000003", players = "Ada vs Bo"), ref(1, "900000001", Chapter.State.NOTED, players = "Cy vs Bo", chapter = 12), ref(2, "900000002", Chapter.State.PENDING), ref(4, "900000004", Chapter.State.FAILED), ReplayRef(5, "https://courses.example/x", 1, state = Chapter.State.READ)))
        val two = Course("c2", "$START/b", updatedAt = 9, replays = listOf(ref(1, "900000001", exam = true, players = "Cy vs Bo"), ref(2, "900000005-900000006", players = "\u00c9va vs Bo")))
        val added = listOf(ReplayLibrary.Added("900000003", replay("900000003"), "x", 1, 50, "mine"), ReplayLibrary.Added("900000009", replay("900000009"), "", 0, 10, "the Heron line"), ReplayLibrary.Added("900000005-900000006", "u", "", 0, 5), ReplayLibrary.Added("900000008", replay("900000008"), "Dee vs Ada", 3, 20))
        // A replay another course holds out for its exam, read here first; and one held out before it was read, added by hand.
        val three = Course("c3", "$START/c", updatedAt = 20, replays = listOf(ref(1, "900000001", players = "Cy vs Bo"), ref(2, "900000009", Chapter.State.PENDING, exam = true)))
        for ((cs, xs) in listOf(listOf(one, two, three) to added, emptyList<Course>() to emptyList(), listOf(one) to emptyList(), listOf(one, two) to added, listOf(two, one) to added.reversed(), emptyList<Course>() to added)) {
            val es = ReplayLibrary.entries(cs, xs)
            c.ask("library", { put("courses", buildJsonArray { cs.forEach { add(text(it)) } }); put("added", ReplayLibrary.writeIndex(xs)) }, buildJsonArray { es.forEach { add(entry(it)) } })
            for (q in listOf("", " ", "ada", "da", "BO lines", "heron", "ch 12", "12", "9", "900000001", "00001", "900000006", "\u00e9va", "lantern-lines", "moth", "moth ada", "3", "vs")) {
                c.ask("search", { put("courses", buildJsonArray { cs.forEach { add(text(it)) } }); put("added", ReplayLibrary.writeIndex(xs)); put("query", q) },
                    strs(ReplayLibrary.search(es, q) { e -> if (e.id.endsWith("3")) listOf("Moth \"C\"", "Paper Lantern 3") else emptyList() }.map { it.id }))
            }
        }
        val duel = DbReplays.parse(ParityDuelingBook.drawn[0])
        for (u in listOf(replay("900000003") + "&game=2&x=1", replay("900000020"), "https://courses.example/")) for (r in listOf(null, duel)) {
            c.ask("add", { put("added", ReplayLibrary.writeIndex(added)); put("url", u); put("raw", if (r == null) JsonNull else JsonPrimitive(ParityDuelingBook.drawn[0])); put("now", 99); put("note", "n") }, JsonPrimitive(ReplayLibrary.writeIndex(ReplayLibrary.add(added, u, r, 99, "n"))))
        }
        for (id in listOf("900000003", "x")) c.ask("remove", { put("added", ReplayLibrary.writeIndex(added)); put("id", id) }, JsonPrimitive(ReplayLibrary.writeIndex(ReplayLibrary.remove(added, id))))
        c.ask("constants", {}, strs(listOf(DbReplays.HOST, DbReplays.DATA)))
        return ParityLane("course-replays", "core/ai/course/DbReplay.kt, ReplayLibrary.kt, ReplayStats.kt: a DuelingBook replay read into words, kept and counted", c.all)
    }

    // ---- course-study ---------------------------------------------------------------------------------------------

    private fun step(s: StudyQueue.Step): JsonElement = when (s) {
        StudyQueue.Step.List -> strs(listOf("List")); is StudyQueue.Step.Read -> strs(listOf("Read", "${s.n}")); is StudyQueue.Step.Notes -> strs(listOf("Notes", "${s.n}")); is StudyQueue.Step.Scan -> strs(listOf("Scan", "${s.n}"))
        is StudyQueue.Step.Save -> strs(listOf("Save", "${s.n}")); is StudyQueue.Step.Watch -> strs(listOf("Watch", "${s.n}")); is StudyQueue.Step.Replay -> strs(listOf("Replay", "${s.n}")); is StudyQueue.Step.ReplayNotes -> strs(listOf("ReplayNotes", "${s.n}"))
        StudyQueue.Step.Distil -> strs(listOf("Distil")); StudyQueue.Step.Consolidate -> strs(listOf("Consolidate")); StudyQueue.Step.Done -> strs(listOf("Done")); is StudyQueue.Step.Waiting -> strs(listOf("Waiting", s.why))
    }

    /** A course somewhere in its study, drawn: mostly far along, so each later step is reached too. */
    private fun course(r: SplitMix): Course {
        fun yes(n: Int) = r.below(n) > 0
        val along = r.below(5)
        fun chapterState(): Chapter.State = if (r.below(6) < along + 1) Chapter.State.NOTED else Chapter.State.entries[r.below(5)]
        val chapters = List(r.below(4)) { i ->
            val st = chapterState()
            Chapter(if (yes(8)) 4 - i else r.below(4), "Chapter ${i + 1}", "$START/$i", state = st, attempts = r.below(5), scanned = yes(along + 1), depth = if (yes(along + 1)) 2 else r.below(3), videoChecked = yes(along + 1), hasVideo = r.below(3) == 0, watched = r.below(2) == 0,
                notedThrough = r.below(5), sections = r.below(5), saved = yes(along + 2))
        }
        val replays = List(r.below(4)) { i -> ReplayRef(if (yes(8)) 5 - i else r.below(4), replay("${900_000_100 + i}"), 1, state = chapterState(), attempts = r.below(5), exam = r.below(3) == 0, depth = if (yes(along + 1)) 2 else r.below(3), notedThrough = r.below(5), sections = r.below(5)) }
        val parts = StudyChunks.consolidateParts
        return Course("q", START, listed = yes(12), chapters = chapters, replays = replays, state = if (yes(10)) Course.State.STUDYING else Course.State.entries[r.below(4)], note = listOf("", " ", "Log in again.")[r.below(3)],
            consolidated = r.below(2) == 0, distilled = r.below(2) == 0, distilDepth = r.below(3), consolidateDone = parts.take(r.below(parts.size + 1)), distilDone = listOf(emptyList(), listOf("ch:1-4"), listOf("ch:2-4", "replays:3-5", "whole"))[r.below(3)])
    }

    private fun section(s: Sections.Section): JsonObject = buildJsonObject { put("n", s.n); put("title", s.title); put("text", s.text); put("words", s.words) }

    /** A long text by its digest and its length. */
    private fun held(t: String): String = if (t.length <= 240) t else "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"

    private fun part(p: StudyChunks.Part?): JsonElement = if (p == null) JsonNull else buildJsonArray { add(JsonPrimitive(p.first)); add(JsonPrimitive(p.last)); add(JsonPrimitive(p.of)); add(JsonPrimitive(p.label)) }

    private fun words(n: Int, w: String = "w"): String = (1..n).joinToString(" ") { "$w$it" }

    private val texts = listOf(
        "", "  \n ", "Just a line.", "# One heading\n\nand its words", "Before.\n\n# First #\n\n" + words(45) + "\n\n## Second ##  \n" + words(39) + "\n### \n#### Third # x #\n\n\n######Not one\n####### Nor this\n# \u00a0\nend",
        "# A\n# B\n\n" + words(40, "b") + "\n# C\n  ", "# \n# Real\nx\n## Real too\ny",
        (1..90).joinToString("\n") { "Line $it of a chapter with no headings at all, some way along it goes on." + if (it % 9 == 0) "\n" else "" },
        (37..41).joinToString("\n") { "# Ash $it\n" + words(it) },
        "x".repeat(2_399) + "\n\n" + "tail one", "x".repeat(2_398) + "\n\nshort\n\ntail", "\ud83c\udccf".repeat(1_199) + "\n\n\nafter",
        words(3_000), words(3_001), words(6_500), "- ".repeat(50) + words(3_100),
        // Longer than a part: cut at a blank line past the half, else at a line break, else at a word.
        "# T\n" + words(1_400) + "\n\n" + words(200, "p") + "\n \t\n" + words(800, "q") + "\n" + words(900, "r") + "\n\n" + words(100, "s") + "\n# U\n" + words(1_000) + "\n\n" + words(2_200, "v") + "\n" + words(400, "w"),
        "# T\r\n" + words(30) + "\r\n\r\n" + "# U\r\n" + words(50), words(2_990) + "\n" + words(20, "x") + "\u2003" + words(10, "y"), "# A\n" + words(3_100).replace(' ', '\n') + "\n# B\nz",
        // The last word that fits holds an emoji: one word still.
        words(2_999) + " a\ud83c\udccfb " + words(40, "x"),
    )

    private val notes = listOf(
        "", "Nothing cited.", "\u00a71 and \u00a7 2, \u00a7\u00a03 \u00a71234", "The plan (ch. 7 \u00a71). The line (replay 3 \u00a72) and [chapter 4 \u00a73] (\u00a74) \u00a75", "(Ch 7 \u00a71, replay 3 \u00a72) (CHAPTER.  7 \u00a76)", "(ch. 7\n\u00a71) (unclosed \u00a72 [ch. 4 \u00a73)", "(" + "a".repeat(201) + " ch. 4 \u00a71) (" + "a".repeat(190) + "ch. 4 \u00a72)",
    )

    private val cards = listOf("Paper Lantern", "Paper Lantern Fusion", "Lantern", "Moth \"C\"", "Ox", "Owl-X", "Fusion", "Heron", "Copper Heron, the Late", "\u00c9tude", "", "!!", "PAPER LANTERN")

    private val messages = listOf(
        "", "It broke", "HTTP 402: Made-up. There is no credit left with the provider: add some there, or choose another model.", "Rate limit reached for this key", "429", "HTTP 429: slow down", "Error 500", "500 tokens left", "215003 tokens", "v500.1", "503", "504ms", "529", "505", "x,500", "500,", "at 500 characters", "502 bad gateway", "Your credit balance is too low", "billing", "invalid API key", "Unauthorized", "Please log in", "https://courses.example/login",
        "net::ERR_NAME_NOT_RESOLVED at https://courses.example/login", "net::ERR_INTERNET_DISCONNECTED", "Net::Err_Network_Changed", "net::err_proxy_connection_failed", "net::ERR_NETWORK_ACCESS_DENIED at x", "The course asked to log in again", "THE COURSE ASKED TO LOG IN AGAIN.", "The browser closed as it started", "No Chrome or Edge on this computer", "no chrome", "The browser did not open in time", "the browser did not start",
        "prompt is too long: 215003 tokens > 200000 maximum", "context window exceeded, try again", "context length, rate limit", "Overloaded", "timed out", "Connection reset by peer", "broken pipe", "did not answer", "It resets at 5pm", "stopped without an answer", "no connection set up", "cannot use this model", "insufficient_quota", "payment required", "did not accept the key", "socket closed", "at capacity", "busy", "authentication failed", "temporarily down", "service unavailable",
        "not logged in", "insufficient quota", "rate-limit", "rate_limit", "usage limit", "you hit your limit", "limit will reset", "too many requests", "network down", "host unreachable", "could not reach it", "the model stumbled",
    )

    private val vtt = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03,500 align:start\n<v Ada>Hello <b>there</b></v>\n\n00:04.5 --> 00:06.0\nHello there now &amp; then\n &lt;i&gt;&nbsp;\n\nNOTE nothing\n\n1:02:03.25 --> 1:02:05.0\n<i></i>\n\n01:00:00,000-->01:00:01,000\nAn hour in.\r\n\r\n59:59.999 --> 1:00:00.000\rlate\r\rno time"

    private fun line(l: Transcript.Line): JsonArray = buildJsonArray { add(JsonPrimitive(l.atMs)); add(JsonPrimitive(l.text)) }

    private fun study(): ParityLane {
        val c = ParityAiCourse.Cases()
        val r = SplitMix(64)
        repeat(300) {
            val x = course(r)
            for (w in listOf(false, true)) {
                val n = StudyQueue.next(x, w)
                c.ask("next", { put("course", text(x)); put("watch", w) }, buildJsonObject { put("step", step(n)); put("more", StudyQueue.more(x, w)); put("line", StudyQueue.line(x, n)) })
            }
        }
        val full = Course("f", START, title = "The Lantern course", author = "Ada", deckName = "Lanterns", listed = true, chapters = (1..14).map { Chapter(15 - it, "Part $it", "$START/$it", state = if (it == 3) Chapter.State.FAILED else Chapter.State.NOTED, attempts = 1, notedThrough = 2, sections = if (it == 5) 0 else 2) },
            replays = (1..27).map { ReplayRef(it, replay("${900_000_200 + it}"), 2, state = if (it == 2) Chapter.State.READ else Chapter.State.NOTED, exam = it % 5 == 0, players = if (it % 2 == 0) "" else "Ada vs Bo", games = it % 3, notedThrough = 1, sections = 7) })
        val bare = Course("b", START, chapters = listOf(Chapter(1, "Only", START, depth = 1)), replays = listOf(ReplayRef(1, replay("900000300"), 1, exam = true, games = 1)))
        for (x in listOf(full, bare)) for (s in listOf(StudyQueue.Step.List, StudyQueue.Step.Read(1), StudyQueue.Step.Notes(1), StudyQueue.Step.Notes(10), StudyQueue.Step.Notes(99), StudyQueue.Step.Scan(2), StudyQueue.Step.Save(2), StudyQueue.Step.Watch(2), StudyQueue.Step.Replay(2), StudyQueue.Step.ReplayNotes(1), StudyQueue.Step.ReplayNotes(99), StudyQueue.Step.Distil, StudyQueue.Step.Consolidate, StudyQueue.Step.Done, StudyQueue.Step.Waiting("why"))) {
            c.ask("line", { put("course", text(x)); put("step", step(s)) }, JsonPrimitive(StudyQueue.line(x, s)))
        }
        for (n in listOf(1, 99)) for (why in listOf("It broke", "e".repeat(400))) {
            c.ask("failed", { put("course", text(bare)); put("n", n); put("why", why) }, text(StudyQueue.failed(bare, n, why)))
            for (g in listOf(false, true)) c.ask("replayFailed", { put("course", text(bare)); put("n", n); put("why", why); put("giveUp", g) }, text(StudyQueue.replayFailed(bare, n, why, g)))
        }
        // In parts.
        val shaken = ParityStir.texts("sections", texts + notes, listOf("\n# ", "\n## ", "#", " #\n", "\n\n", "\n", "\u00a71", "\u00a7 2", "ch. 7", "(", ")", "[", "]", "replay 3", words(20), words(45, "v"), "chapter 4", "\n###### ", "\n####### ", "x".repeat(1_300)))
        for (t in texts + shaken) {
            c.ask("sections", { put("text", t) }, buildJsonArray { Sections.of(t).forEach { add(JsonObject(section(it) + ("text" to JsonPrimitive(held(it.text))))) } })
            c.ask("numbered", { put("text", t) }, buildJsonObject { put("numbered", held(Sections.numbered(t))); put("only", held(Sections.only(t, 2, 3))) })
            c.ask("parts", { put("text", t) }, buildJsonObject {
                put("parts", buildJsonArray { StudyChunks.parts(t).forEach { add(part(it)) } }); put("small", buildJsonArray { StudyChunks.parts(t, 60).forEach { add(part(it)) } }); put("next", buildJsonArray { listOf(0, 1, 2, 3, 99).forEach { add(part(StudyChunks.next(t, it))) } })
            })
            if (t in shaken) { c.ask("covered", { put("text", t); put("notes", notes[3]); put("unit", "ch. 7") }, buildJsonObject { put("uncovered", ints(Sections.uncovered(t, notes[3], "ch. 7").map { it.n })); val (a, b) = Sections.coverage(t, notes[3], "ch. 7"); put("coverage", ints(listOf(a, b))) }); continue }
            for (n in notes) for (u in listOf(null, "ch. 7", "replay 3", "chapter 4", "nothing")) if (t.length < 1_200) c.ask("covered", { put("text", t); put("notes", n); put("unit", opt(u)) }, buildJsonObject {
                put("uncovered", ints(Sections.uncovered(t, n, u).map { it.n })); val (a, b) = Sections.coverage(t, n, u); put("coverage", ints(listOf(a, b)))
            })
        }
        for (n in notes + ParityStir.texts("cited", notes, listOf("\u00a7", "\u00a71", "\u00a7 12", " ch. 7", "CH 4", "chapter", "replay 3", "(", ")", "[", "]", "\n", ",", "7", " ", "x".repeat(90)))) for (u in listOf(null, "ch. 7", "replay 3", "chapter 4", "nothing", "replay")) c.ask("cited", { put("notes", n); put("unit", opt(u)) }, ints(Sections.cited(n, u).sorted()))
        for (n in listOf("", "Kept.\n\nHalf a part", "Kept.   \n\n  x", "  ", "abc")) for (m in listOf(-1, 0, 2, 7, 9, 99)) c.ask("setBack", { put("notes", n); put("mark", m) }, JsonPrimitive(StudyChunks.setBack(n, m)))
        for (x in listOf(full, bare, full.copy(consolidateDone = listOf("line", "ruling", "decision"), distilDone = listOf("ch:1-6", "ch:7-13")), full.copy(consolidateDone = StudyChunks.consolidateParts, distilDone = StudyChunks.distilParts(full)))) {
            c.ask("chunks", { put("course", text(x)) }, buildJsonObject { put("consolidate", opt(StudyChunks.nextConsolidate(x))); put("distil", opt(StudyChunks.nextDistil(x))); put("parts", strs(StudyChunks.distilParts(x))); put("kinds", strs(StudyChunks.consolidateParts)) })
        }
        for (p in listOf("whole", "ch:1-6", "ch:3-3", "replays:1-12", "line", "card", "", ":1-2", "ch:1", "ch:1-2-3", "ch:a-b", "ch:1-x-4", "other:2-9", "ch:-1-2")) c.ask("range", { put("part", p) }, buildJsonObject {
            put("range", StudyChunks.range(p)?.let { (k, a, b) -> strs(listOf(k, "$a", "$b")) } ?: JsonNull); put("words", StudyChunks.words(p))
        })
        // Tried again.
        val shakenMessages = ParityStir.texts("messages", messages, messages.filter { it.length < 24 } + listOf("net::ERR_", "500", " 429 ", "login", "log in", "limit", "rate ", "/", ".", "v"))
        for (m in messages + shakenMessages) for ((a, b) in listOf(false to false, false to true, true to false)) c.ask("retry", { put("message", m); put("auth", a); put("retryable", b) }, buildJsonObject { put("kind", StudyRetry.kind(m, a, b).name); put("offline", StudyRetry.offline(m)) })
        for (k in StudyRetry.Kind.entries) for (t in listOf(0, 1, 4, 5, 9)) for (m in listOf("", "net::ERR_INTERNET_DISCONNECTED", "net::ERR_TIMED_OUT")) c.ask("givesUp", { put("kind", k.name); put("tries", t); put("message", m) }, buildJsonArray { add(JsonPrimitive(StudyRetry.givesUp(k, t))); add(JsonPrimitive(StudyRetry.unitGivesUp(k, t, m))) })
        c.ask("waits", { put("tries", ints(listOf(-3, 0, 1, 2, 3, 6, 7, 8, 11, 12, 99, Int.MAX_VALUE))) }, buildJsonArray { listOf(-3, 0, 1, 2, 3, 6, 7, 8, 11, 12, 99, Int.MAX_VALUE).forEach { add(JsonPrimitive(StudyRetry.waitMs(it))) } })
        for ((w, m) in listOf(" The model was busy " to 0L, "x" to 1L, "x" to 2L, "x" to 59L, "x" to 60L, "y".repeat(300) to 5L)) c.ask("note", { put("why", w); put("minutes", m) }, JsonPrimitive(StudyRetry.note(w, m)))
        // Read closely.
        for (t in ParityStir.texts("mentions", cards + "Open Paper Lantern, then paper lantern fusion; the Lantern! moth c and Moth \"C\", an ox", cards + listOf("-", "'s", "s", ", "))) c.ask("mentions", { put("text", t); put("names", strs(cards)) }, strs(CardMentions.find(t, cards)))
        for (t in listOf("", "Open Paper Lantern, then paper lantern fusion; the Lantern! moth c and Moth \"C\", an ox", "Copper Heron the Late \u00e9tude ETUDE", "Owl X owl-x fusion paper Paper Lantern", "lanterns paper-lantern")) for (ns in listOf(cards, cards.reversed(), emptyList())) {
            c.ask("mentions", { put("text", t); put("names", strs(ns)) }, strs(CardMentions.find(t, ns)))
        }
        val shelf = listOf(
            CourseSearch.Doc("ch. 2", "The plan", "Open with the lantern.\n  Then the heron line,  \nif they hold a moth.\n\n" + "long ".repeat(100) + "heron"), CourseSearch.Doc("ch. 2 notes", "The plan", "The heron line beats the moth.\nHeron."),
            CourseSearch.Doc("replay 12", "Ada vs Bo", "- Ada: \"Copper Heron\"\n- Bo says: \u201cthe line\u201d"), CourseSearch.Doc("ch. 10", "", "heron\nline\nheron line heron line"),
        )
        for (q in ParityStir.texts("queries", listOf("heron line", "\"heron line\" moth", "the lantern", "copper heron"), listOf("\"", " ", "the", "moth", "heron", "lin", "long", "if"))) c.ask("search", { put("query", q); put("limit", 20); put("docs", buildJsonArray { shelf.forEach { add(strs(listOf(it.ref, it.title, it.text))) } }) }, buildJsonArray { CourseSearch.search(shelf, q, 20).forEach { h -> add(buildJsonArray { add(JsonPrimitive(h.ref)); add(JsonPrimitive(h.title)); add(JsonPrimitive(h.line)); add(JsonPrimitive(h.excerpt)); add(JsonPrimitive(h.score)) }) } })
        for (t in ParityStir.texts("shelf", shelf.map { it.text }, listOf("heron", "line", "\n", "long ".repeat(30), ". ", "\n\n", "heron line"))) { val d = listOf(CourseSearch.Doc("ch. 1", "A page", t)); c.ask("search", { put("query", "heron line"); put("limit", 9); put("docs", buildJsonArray { d.forEach { add(strs(listOf(it.ref, it.title, it.text))) } }) }, buildJsonArray { CourseSearch.search(d, "heron line", 9).forEach { h -> add(buildJsonArray { add(JsonPrimitive(h.ref)); add(JsonPrimitive(h.title)); add(JsonPrimitive(h.line)); add(JsonPrimitive(h.excerpt)); add(JsonPrimitive(h.score)) }) } }) }
        for (q in listOf("", "the", "a b", "heron", "heron line", "HERON  Line moth", "\"heron line\"", "\"heron line\" moth", "\"line heron\"", "\"\" heron", "\"the\"", "\"unclosed heron", "the heron of the line", "lin", "zzz", "\"heron\" \"moth\"", "heron heron")) for (l in listOf(20, 2, 0, 100)) {
            c.ask("search", { put("query", q); put("limit", l); put("docs", buildJsonArray { shelf.forEach { add(strs(listOf(it.ref, it.title, it.text))) } }) }, buildJsonArray { CourseSearch.search(shelf, q, l).forEach { h -> add(buildJsonArray { add(JsonPrimitive(h.ref)); add(JsonPrimitive(h.title)); add(JsonPrimitive(h.line)); add(JsonPrimitive(h.excerpt)); add(JsonPrimitive(h.score)) }) } })
        }
        // A video.
        val pieces = listOf(
            emptyList(), listOf(Transcript.Line(5_000, "Late"), Transcript.Line(1_000, " First  words \n here "), Transcript.Line(2_000, "First words here"), Transcript.Line(3_000, "First words here and more"), Transcript.Line(3_500, " "), Transcript.Line(4_000, "First words here and more.")),
            (0 until 40).map { Transcript.Line(it * 2_000L, "piece $it says a little" + if (it % 4 == 3) "." else "") }, listOf(Transcript.Line(-5, "before"), Transcript.Line(-3, "zero")), listOf(Transcript.Line(3_725_000, "z".repeat(300)), Transcript.Line(3_726_000, "after")),
        )
        for (ps in pieces) for (t in listOf(240, 40)) { val x = Transcript.of(ps, t); c.ask("transcript", { put("pieces", buildJsonArray { ps.forEach { add(line(it)) } }); put("target", t) }, buildJsonObject { put("lines", buildJsonArray { x.lines.forEach { add(line(it)) } }); put("render", x.render("A video")); put("plain", x.render(" ")); put("words", x.words) }) }
        for (m in listOf(-1L, 0L, 999L, 59_999L, 60_000L, 3_599_999L, 3_600_000L, 36_610_000L)) c.ask("clock", { put("ms", m) }, JsonPrimitive(Transcript.clock(m)))
        for (t in ParityStir.texts("cues", listOf(vtt), listOf("-->", " --> ", "00:01.0", "\n\n", "\n", "&amp;", "&lt;", "<b>", "</v>", "1:00:00.5", "2", "NOTE", ":", "&nbsp;", "Hello there")) + listOf("", vtt, "1\n0:01.5 --> 0:02.5\nWords\n\n\n2\n10:00,250 --> 10:01,000\nMore words", "99:01.0 --> 99:02.0\nx")) c.ask("cues", { put("text", t) }, buildJsonArray { CaptionCues.parse(t).forEach { add(line(it)) } })
        for (t in listOf("1.5", "01:02.345", "1:02:03,004", "0:00.0005", "1:2:3:4.5", "x", "1:x", "a:1:2", "", "1:99")) c.ask("ms", { put("text", t) }, ParityJson.outcome { JsonPrimitive(CaptionCues.ms(t)) }.let { o -> if ("ok" in o) o else buildJsonObject { put("throws", true) } })
        val f = SplitMix(9)
        fun shots(n: Int, gap: Long, same: Int): List<Pair<Long, ByteArray>> { var b = f.bytes(6); return (0 until n).map { i -> if (f.below(same) == 0) b = f.bytes(6); (i * gap + f.below(500)) to b } }
        for ((n, gap, same) in listOf(Triple(0, 1L, 1), Triple(1, 1L, 1), Triple(12, 9_000L, 2), Triple(90, 21_000L, 1), Triple(60, 25_000L, 3))) {
            val xs = shots(n, gap, same)
            for ((th, g, m) in listOf(Triple(0.08, KeyFrames.MIN_GAP_MS, KeyFrames.MAX), Triple(0.3, 5_000L, 5), Triple(0.0, 0L, 1), Triple(0.08, 1_000L, 0), Triple(0.08, 1_000L, 7))) c.ask("frames", { put("frames", buildJsonArray { xs.forEach { (at, b) -> add(buildJsonArray { add(JsonPrimitive(at)); add(JsonPrimitive(ParityJson.hex(b))) }) } }); put("threshold", ParityJson.double(th)); put("gap", g); put("max", m) }, ints(KeyFrames.pick(xs, th, g, m)))
        }
        // Scenes at chosen times: just different enough, two as near a time wanted, and one the nearest to two of them.
        for ((ts, m) in listOf(listOf(0L, 10L, 20L) to 9, listOf(0L, 400L, 600L, 1_000L) to 3, listOf(0L, 9_996L, 9_997L, 9_998L, 9_999L, 10_000L) to 5)) for (th in listOf(0.2, 0.21)) {
            val xs = ts.mapIndexed { i, at -> at to byteArrayOf(if (i % 2 == 0) 0 else 51) }
            c.ask("frames", { put("frames", buildJsonArray { xs.forEach { (at, b) -> add(buildJsonArray { add(JsonPrimitive(at)); add(JsonPrimitive(ParityJson.hex(b))) }) } }); put("threshold", ParityJson.double(th)); put("gap", 1L); put("max", m) }, ints(KeyFrames.pick(xs, th, 1L, m)))
        }
        for ((a, b) in listOf("" to "", "00" to "0000", "00ff" to "ff00", "7f80" to "807f", "010203" to "010203", "00000a" to "000005")) c.ask("difference", { put("a", a); put("b", b) }, ParityJson.double(KeyFrames.difference(ParityJson.unhex(a), ParityJson.unhex(b))))
        // Each step's words.
        val left = listOf(Sections.Section(2, "The line", words(44)), Sections.Section(5, "Part 5", "a b"))
        val short = full.copy(chapters = full.chapters.take(2), replays = full.replays.take(2))
        for (x in listOf(short, bare, short.copy(replays = short.replays.map { it.copy(games = 0) }), short.copy(author = " ", title = "", deckName = ""))) {
            c.ask("system", { put("course", text(x)); put("soul", "\n A soul. \n"); put("name", "Ai") }, JsonPrimitive(CourseBrief.system("Ai", "\n A soul. \n", x)))
            c.ask("briefs", { put("course", text(x)) }, strs(listOf(CourseBrief.list(x), CourseBrief.read(x, x.chapters[0], "No words."), CourseBrief.notes(x, x.chapters[0]), CourseBrief.consolidate(x), CourseBrief.distil(x), CourseBrief.replayNotes(x, x.replays[0]), CourseBrief.notes(x, x.chapters[0].copy(depth = 2)))))
            for (b in listOf(false, true)) {
                for (p in listOf(StudyChunks.Part(1, 3, 9), StudyChunks.Part(4, 4, 9))) c.ask("partBriefs", { put("course", text(x)); put("part", part(p)); put("begun", b) }, strs(listOf(CourseBrief.notesPart(x, x.chapters[0], p, b), CourseBrief.replayNotesPart(x, x.replays[0], p, b))))
                for (p in StudyChunks.consolidateParts) c.ask("consolidatePart", { put("course", text(x)); put("part", p); put("begun", b) }, JsonPrimitive(CourseBrief.consolidatePart(x, p, b)))
                for (p in listOf("whole", "ch:1-6", "replays:1-12")) c.ask("distilPart", { put("course", text(x)); put("part", p); put("begun", b) }, JsonPrimitive(CourseBrief.distilPart(x, p, b)))
            }
        }
        for (b in listOf(false, true)) c.ask("uncovered", { put("left", buildJsonArray { left.forEach { add(section(it)) } }); put("begun", b) }, strs(listOf(CourseBrief.uncovered("ch. 1", "The plan", left), CourseBrief.uncoveredAgain("replay 2", "Ada vs Bo", left, b))))
        // The skills are R6.4a's: which one a step follows, and what stands before its words.
        val skills = mapOf(CourseSkills.STUDY to "Study", CourseSkills.REPLAY to "Replay", CourseSkills.CONSOLIDATE to "Consolidate", CourseSkills.DISTIL to "Distil")
        for (k in listOf(CourseTools.STEP_LIST, CourseTools.STEP_READ, CourseTools.STEP_NOTES, CourseTools.STEP_REPLAY_NOTES, CourseTools.STEP_CONSOLIDATE, CourseTools.STEP_DISTIL, CourseTools.STEP_REPLAY_DISTIL, "x")) c.ask("skill", { put("kind", k) }, buildJsonObject {
            val s = CourseBrief.skill(k)
            put("skill", opt(s?.let { skills.getValue(it) })); put("system", CourseBrief.withSkill("The system.", k).let { w -> if (s == null) w else w.removeSuffix(s.trim()) + "[skill]" })
        })
        // The course as one page.
        val body = "Words that\n  run on\n\n# Head **bold** <b>\n###### Six\n####### Seven\n- one\n* **two** & three\n  - in\nplain after\n[Picture 1: the \"end\" board]\n [Picture 2] \n[Picture 3: ]\n[Picture 1] trailing\n\n-not a list\n**a** **b"
        val chapters = listOf(CourseExport.ChapterDoc(1, "The <plan>", "$START/1?a=1&b=\"2\"", body, mapOf(1 to "data:image/png;base64,AA\"", 3 to "data:x"), "- noted **well**"), CourseExport.ChapterDoc(2, "Empty", " ", "", notes = " "))
        val duels = listOf(CourseExport.ReplayDoc(1, "Ada vs Bo", replay("900000001") + "&game=2", "# Replay <1>", false), CourseExport.ReplayDoc(2, "", replay("900000002"), "The exam's answers", true), CourseExport.ReplayDoc(3, "", "u", " ", false))
        for (x in listOf(full, bare)) for (n in listOf(false, true)) for ((cs, ds) in listOf(chapters to duels, emptyList<CourseExport.ChapterDoc>() to emptyList(), chapters.take(1) to emptyList())) {
            c.ask("html", { put("course", text(x)); put("notes", n); put("chapters", buildJsonArray { cs.forEach { d -> add(buildJsonObject { put("n", d.n); put("title", d.title); put("url", d.url); put("text", d.text); put("notes", d.notes); put("pictures", buildJsonArray { d.pictures.forEach { (k, v) -> add(strs(listOf("$k", v))) } }) }) } })
                put("replays", buildJsonArray { ds.forEach { d -> add(buildJsonObject { put("n", d.n); put("players", d.players); put("url", d.url); put("text", d.text); put("heldOut", d.heldOut) }) } }) }, JsonPrimitive(CourseExport.html(x, cs, ds, n)))
        }
        for (t in listOf("The Lantern course", "", "https://a.example/@x/y", "  A: b/c -- d  ", "???", "t".repeat(90), "\u00c9tude \ud83c\udccf 2")) { val x = bare.copy(title = t); c.ask("fileName", { put("course", text(x)) }, JsonPrimitive(CourseExport.fileName(x))) }
        c.ask("constants", {}, strs(listOf(StudyQueue.CAP_REACHED, StudyQueue.NOTHING_READ, "${StudyQueue.ATTEMPTS}", "${StudyChunks.WORDS}", "${StudyChunks.DISTIL_CHAPTERS}", "${StudyChunks.DISTIL_REPLAYS}", StudyChunks.WHOLE, "${StudyRetry.TRIES}", "${StudyRetry.LONGEST_MS}", StudyRetry.LOGGED_OUT,
            "${Sections.MIN_WORDS}", "${Sections.PART}", "${Sections.LONGEST}", "${CourseSearch.EXCERPT}", "${KeyFrames.MIN_GAP_MS}", "${KeyFrames.MAX}")))
        return ParityLane("course-study", "core/ai/course/StudyQueue.kt, StudyChunks.kt, CourseReading.kt, Transcript.kt, CourseBrief.kt, CourseExport.kt: a course studied a step and a part at a time, stopped and gone on from anywhere", c.all)
    }
}

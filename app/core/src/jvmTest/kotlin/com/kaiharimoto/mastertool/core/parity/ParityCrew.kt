package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.crew.Assumptions
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.ClaimBoard
import com.kaiharimoto.mastertool.core.ai.crew.ClaimScope
import com.kaiharimoto.mastertool.core.ai.crew.Claims
import com.kaiharimoto.mastertool.core.ai.crew.ConsultBrief
import com.kaiharimoto.mastertool.core.ai.crew.CrewBounds
import com.kaiharimoto.mastertool.core.ai.crew.CrewBudget
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.CrewClock
import com.kaiharimoto.mastertool.core.ai.crew.CrewEnds
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewFailure
import com.kaiharimoto.mastertool.core.ai.crew.CrewFold
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewRules
import com.kaiharimoto.mastertool.core.ai.crew.CrewView
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.ReviewTargets
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.ScopeTargets
import com.kaiharimoto.mastertool.core.ai.crew.StudyClaims
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R6.5a, what decides a crew's work beside its engine: `crew-log` (its log folded, its working time, its history),
 * `crew-words` (what is said of it and to it, and what taints it), `crew-claims` (what a task may write, and the roles),
 * `crew-profile` (what it may do and spend, and the start dialog's form), `crew-routes`, `crew-schedules` and `crew-review`.
 * Every deck, person, desk, connection and brief is made up; a real model is named only as `Prices`' own tables name it.
 */
@OptIn(ExperimentalCoroutinesApi::class)
internal object ParityCrew {
    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt
    private val small = Json { encodeDefaults = false }
    private fun double(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull
    private fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    private fun flags(vararg xs: Boolean): JsonArray = JsonArray(xs.map { JsonPrimitive(it) })
    private fun pairs(xs: List<Pair<String, String>>) = buildJsonArray { xs.forEach { add(strs(listOf(it.first, it.second))) } }
    private fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]

    // ---- crew-log --------------------------------------------------------------------------------------------------------

    private val oldLogs = listOf(
        // As neue-v1.2.6 wrote it.
        """{"seq":1,"at":1764547200000,"from":"t1","to":"root","kind":"spawned","text":"Read list 1","role":"scout","parent":"root","steps":12}
{"seq":2,"at":1764547200100,"from":"t1","kind":"started"}
{"seq":3,"at":1764547201000,"from":"t1","kind":"spent","input":120,"output":30,"costUsd":0.002}
{"seq":4,"at":1764547202000,"from":"t1","to":"root","kind":"report","text":"**Found** three lists"}
{"seq":5,"at":1764547202001,"from":"t1","to":"root","kind":"ended","state":"done"}""",
        // Its profile first, a question, its stop and a report after it.
        """{"seq":1,"at":1764633600000,"from":"supervisor","kind":"profile","text":"{\"version\":1,\"name\":\"study\",\"tiers\":{\"write\":\"allow\",\"outward\":\"allow\",\"destructive\":\"off\"},\"scope\":[\"deck:d1\"],\"writeEffects\":\"ask\",\"budget\":{\"kind\":\"dollars\",\"minutes\":0,\"planPercent\":0,\"dollars\":2.0},\"parallel\":4,\"depth\":2,\"asks\":\"wait\",\"resume\":false}"}
{"seq":2,"at":1764633600100,"from":"t1","to":"root","kind":"spawned","text":"dig","role":"scout","parent":"root","steps":12}
{"seq":3,"at":1764633600200,"from":"t1","kind":"started"}
{"seq":4,"at":1764633601000,"from":"t1","kind":"spent","input":100,"output":10,"costUsd":1.7}
{"seq":5,"at":1764633601001,"from":"supervisor","to":"person","kind":"budget","text":"The crew has used 85 % of its budget of $2. Go on to the end of it?","state":"asked"}
{"seq":6,"at":1764633602000,"from":"person","kind":"budget","text":"Go on.","state":"going-on"}
{"seq":7,"at":1764633603000,"from":"t1","kind":"spent","input":100,"output":10,"costUsd":0.4}
{"seq":8,"at":1764633603001,"from":"supervisor","kind":"budget","text":"Its budget of $2 is spent.","state":"stopped"}
{"seq":9,"at":1764633604000,"from":"t1","kind":"spent","input":50,"output":40,"costUsd":0.01}
{"seq":10,"at":1764633604001,"from":"t1","to":"root","kind":"report","text":"Found two"}
{"seq":11,"at":1764633604002,"from":"t1","to":"root","kind":"ended","state":"done"}""",
        // Closed under, opened again and resumed.
        """{"seq":1,"at":1764720000000,"from":"root","kind":"root-busy"}
{"seq":2,"at":1764720000100,"from":"t1","to":"root","kind":"spawned","text":"study","role":"scout","parent":"root","steps":12,"lane":"api:c1"}
{"seq":3,"at":1764720000200,"from":"t1","kind":"started"}
{"seq":4,"at":1764720000300,"from":"t1","kind":"part","text":"one"}
{"seq":5,"at":1764720060000,"from":"supervisor","kind":"alive"}
{"seq":6,"at":1764720061000,"from":"root","kind":"root-idle"}
{"seq":7,"at":1764750000000,"from":"t1","to":"root","kind":"ended","state":"stopped","text":"The app closed while it worked."}
{"seq":8,"at":1764750000100,"from":"t1","kind":"resumed"}
{"seq":9,"at":1764750000200,"from":"t1","kind":"part","text":"two"}
{"seq":10,"at":1764750010000,"from":"t1","to":"person","kind":"waiting","text":"Search the web for made-up tops?"}
{"seq":11,"at":1764750040000,"from":"person","to":"t1","kind":"answered","text":"no"}
{"seq":12,"at":1764750060000,"from":"t1","to":"root","kind":"report","text":"done"}
{"seq":13,"at":1764750060001,"from":"t1","to":"root","kind":"ended","state":"done"}
{"seq":14,"at":1764750060002,"from":"root","kind":"root-busy"}
{"seq":15,"at":1764750060003,"from":"root","kind":"root-waiting"}
{"seq":16,"at":1764750060004,"from":"root","kind":"root-woke"}
{"seq":17,"at":1764790000000,"from":"root","kind":"root-idle","text":"The app closed here."}
{"seq":18,"at":1764790000001,"from":"supervisor","kind":"budget","state":"closed","text":"The app closed here."}""",
        // Before why its root's run ended was kept, and after.
        """{"seq":1,"at":1765000000000,"from":"root","kind":"root-busy"}
{"seq":2,"at":1765000001000,"from":"root","kind":"root-idle"}
{"seq":3,"at":1765000001000,"from":"supervisor","kind":"budget","text":"The crew's run is over.","state":"over"}""",
        """{"seq":2,"at":1765000001000,"from":"root","kind":"root-idle","why":"it stopped"}
{"seq":3,"at":1765000001000,"from":"supervisor","kind":"budget","text":"The crew's run is over.","state":"over","why":"the supervisor stopped cueing: 3 cues in a row changed nothing","later":{"x":[1]}}""",
    )

    /** What no engine writes, and a reader meets all the same. */
    private val oddLogs = listOf(
        "", "\n \n", "{torn", "null\n[]\n{}\n{\"seq\":1}\n{\"seq\":\"3\",\"at\":\"4\",\"from\":\"t1\",\"kind\":\"spawned\"}",
        """{"seq":9,"at":10,"from":"t1","kind":"spawned","text":"first","role":"scout","steps":3,"claims":["write guide:a"],"model":"m"}
{"seq":4,"at":20,"from":"t2","kind":"spawned","parent":"t1"}
{"seq":5,"at":30,"from":"t1","kind":"spawned","text":"again","parent":"t2","role":"lead"}
{"seq":6,"at":40,"from":"t1","kind":"started"}
{"seq":7,"at":41,"from":"t1","kind":"started"}
{"seq":8,"at":50,"from":"t2","kind":"ended","state":"lost","text":"why"}
{"seq":8,"at":55,"from":"t3","kind":"ended","state":"done"}
{"seq":10,"at":60,"from":"t1","kind":"a-newer-kind","text":"passed over"}
{"seq":11,"at":61,"from":"t1","kind":"ended","text":"no state"}
{"seq":12,"at":70,"from":"t1","kind":"started"}
{"seq":13,"at":90,"from":"t1","kind":"waiting","text":"?"}
{"seq":14,"at":95,"from":"t1","kind":"waiting","text":"??"}
{"seq":15,"at":99,"from":"t1","kind":"answered","text":"yes"}""",
        """{"seq":1,"at":100,"from":"t1","kind":"spawned","parent":"root"}
{"seq":2,"at":100,"from":"t1","kind":"started"}
{"seq":3,"at":200,"from":"supervisor","kind":"budget","state":"asked","text":"Go on?"}
{"seq":4,"at":250,"from":"t1","kind":"waiting","text":"May I?"}
{"seq":5,"at":300,"from":"supervisor","kind":"budget","state":"asked","text":"Go on now?"}
{"seq":6,"at":400,"from":"person","kind":"budget","text":"Go on."}
{"seq":7,"at":380,"from":"supervisor","kind":"budget","state":"asked","text":"Again?"}
{"seq":8,"at":350,"from":"person","kind":"budget","state":"going-on"}
{"seq":9,"at":500,"from":"person","to":"t1","kind":"answered","text":"yes"}
{"seq":10,"at":510,"from":"t2","kind":"spawned","parent":"t1"}
{"seq":11,"at":520,"from":"t2","kind":"started"}
{"seq":12,"at":700,"from":"t1","kind":"ended","state":"done","text":"The app closed here."}
{"seq":13,"at":720,"from":"t2","kind":"ended","state":"cancelled","text":"The app closed before it began."}
{"seq":14,"at":800,"from":"supervisor","kind":"budget","state":"asked","text":"Last?"}""",
        """{"seq":1,"at":0,"from":"root","kind":"root-busy"}
{"seq":2,"at":10,"from":"root","kind":"root-waiting"}
{"seq":3,"at":20,"from":"root","kind":"root-waiting"}
{"seq":4,"at":30,"from":"root","kind":"root-busy"}
{"seq":5,"at":45,"from":"root","kind":"root-waiting"}
{"seq":6,"at":50,"from":"root","kind":"root-idle"}
{"seq":7,"at":60,"from":"root","kind":"root-woke"}
{"seq":8,"at":70,"from":"root","kind":"root-idle"}
{"seq":9,"at":80,"from":"root","kind":"root-busy"}
{"seq":10,"at":80,"from":"t1","kind":"started"}
{"seq":11,"at":130,"from":"t1","kind":"resumed"}
{"seq":12,"at":131,"from":"supervisor","kind":"alive"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout","parent":"t1"}
{"seq":2,"at":5,"from":"t2","kind":"spawned","role":"scout","parent":"t3"}
{"seq":3,"at":5,"from":"t3","kind":"spawned","role":"checker","parent":"t2"}
{"seq":4,"at":6,"from":"t1","kind":"ended","state":"done"}
{"seq":5,"at":9,"from":"t2","kind":"ended","state":"failed","text":" It said \u201cno\u201d.\nTwice. "}
{"seq":6,"at":7,"from":"t3","kind":"ended","state":"cancelled","text":" "}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":5,"from":"t1","kind":"started"}
{"seq":3,"at":6,"from":"t1","kind":"spent"}
{"seq":4,"at":7,"from":"t2","kind":"spawned","role":"scout"}
{"seq":5,"at":8,"from":"t2","kind":"started"}
{"seq":6,"at":90,"from":"t1","kind":"ended","state":"stopped","text":"The app closed while it worked."}
{"seq":7,"at":200,"from":"t1","kind":"resumed"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"match-seat"}
{"seq":2,"at":6,"from":"t1","kind":"ended","state":"done"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"judge"}
{"seq":2,"at":6,"from":"t1","kind":"ended","state":"stopped","text":"The app closed while it worked."}""",
        // Waited on the person as it ended, and taken up again; the root the same; and one that ended with nothing neat to say.
        """{"seq":1,"at":0,"from":"root","kind":"root-busy"}
{"seq":2,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":3,"at":10,"from":"t1","kind":"started"}
{"seq":4,"at":20,"from":"t1","to":"person","kind":"waiting","text":"May it?"}
{"seq":5,"at":25,"from":"root","kind":"root-waiting"}
{"seq":6,"at":30,"from":"t1","kind":"ended","state":"failed","text":"  It fell   over. "}
{"seq":7,"at":40,"from":"root","kind":"root-idle"}
{"seq":8,"at":100,"from":"t1","kind":"resumed"}
{"seq":9,"at":130,"from":"root","kind":"root-busy"}
{"seq":10,"at":400,"from":"t1","kind":"ended","state":"done"}
{"seq":11,"at":900,"from":"root","kind":"root-idle"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":6,"from":"t2","kind":"spawned","role":"match-seat"}
{"seq":3,"at":7,"from":"t1","kind":"ended","state":"done"}
{"seq":4,"at":8,"from":"t2","kind":"ended","state":"done"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":6,"from":"t1","kind":"started"}
{"seq":3,"at":7,"from":"t1","to":"person","kind":"waiting","text":"May it?"}
{"seq":4,"at":8,"from":"t1","kind":"ended","state":"failed","text":"  It fell   over. "}""",
    )

    private fun entries(xs: List<CrewEntry>) = strs(xs.map(CrewLog::line))

    private fun logged(text: String): JsonElement {
        val read = CrewLog.read(text)
        val live = CrewFold.fold(read)
        val later = CrewFold.fold(read, live = false)
        val last = read.maxOfOrNull { it.at } ?: 0L
        return buildJsonObject {
            put("lines", JsonPrimitive(held(read.joinToString("\n", transform = CrewLog::line)))); put("live", ParityCrewEngine.snapshot(live))
            put("later", buildJsonArray { later.tasks.forEach { add(JsonPrimitive(it.state.word)) }; add(opt(later.asking)) })
            put("worked", buildJsonArray { for (l in listOf(true, false)) for (n in listOf(last, last + 1_000, last - 30)) add(JsonPrimitive(CrewClock.worked(read, n, l))) })
            put("closes", JsonPrimitive(read.count(CrewClock::closes)))
            put("depth", buildJsonArray { live.tasks.forEach { add(JsonPrimitive(live.depth(it.id))) }; add(JsonPrimitive(live.depth("nobody"))); add(JsonPrimitive(live.active.size)) })
            put("inbox", buildJsonArray { for (who in listOf("root", "t1", "t2")) for (after in listOf(0, 7)) add(JsonPrimitive(CrewView.inbox(read, who, after).joinToString(",") { "${it.seq}" })) })
            put("children", buildJsonArray { for (who in listOf("root", "t1", "t2")) add(JsonPrimitive(live.children(who).joinToString(",") { it.id })) })
            put("ends", strs(live.tasks.map { CrewEnds.taskLine("c1", it, "", "") } + listOf(CrewEnds.crewLine("c1", live), CrewEnds.crewLine("c1", later)))); put("stopped", opt(CrewEnds.stopped(later)))
            put("history", buildJsonArray { for ((c, crew) in listOf("chat-1" to later, "match-1" to later, "chat-1" to live)) add(opt(CrewHistory.of(c, "log-1", crew, 77)?.let { held(CrewHistory.write(it)) })) })
        }
    }

    private fun crewLog(): ParityLane {
        val c = ParityAiCourse.Cases()
        val logs = ParityCrewEngine.logs.map { it.joinToString("\n") }
        val r = SplitMix(41)
        val cut = ParityCrewEngine.logs.flatMap { l -> List(4) { l.take(r.between(1, l.size)).joinToString("\n") } }
        val shaken = ParityStir.drawn("crew logs") { s ->
            val l = s.pick(logs + oldLogs + oddLogs.drop(4)).lines().toMutableList()
            repeat(s.between(1, 3)) {
                val i = s.below(l.size)
                when (s.below(4)) { 0 -> l.removeAt(i).also { if (l.isEmpty()) l += "" }; 1 -> l.add(s.below(l.size + 1), l[i]); 2 -> l.add(s.below(l.size), l.removeAt(i)); else -> l[i] = ParityStir.document(s, l[i], 1) }
            }
            l.joinToString("\n")
        }
        for (t in (logs + cut + oldLogs + oddLogs + shaken).distinct()) c.ask("log", { put("text", t) }, ParityJson.outcome { logged(t) })
        for (t in listOf("t1", "", " ", "a/b", "match-9")) c.ask("paths", { put("id", t) }, strs(listOf(CrewHistory.dir(t), CrewHistory.path(t, "log-5"), CrewHistory.path("c", t), CrewLog.file(1_764_547_200_000), CrewReview.path(t))))
        val kept = listOf(
            """{"conversation":"c","run":"log-1"}""", """{"conversation":"c"}""", """{"conversation":"c","run":"r","endedAt":5,"profile":"study","tasks":[{"id":"t1","role":"scout","state":"done","brief":"b","report":"r","why":"w","new":1}],"new":2}""",
            """{"conversation":"c","run":"r","tasks":[{"id":"t1","role":"scout"}]}""", "", "[]",
        )
        for (t in listOf<String?>(null) + kept + ParityStir.documents("crew history", kept)) c.ask("kept", { put("text", opt(t)) }, opt(CrewHistory.read(t)?.let(CrewHistory::write)))
        val long = CrewFold.fold(listOf(
            CrewEntry(1, 1, "t1", kind = CrewEntry.SPAWNED, text = "b".repeat(2_001), role = "scout"), CrewEntry(2, 2, "t1", kind = CrewEntry.REPORT, text = "r".repeat(20_001)), CrewEntry(3, 3, "t1", kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = "w".repeat(601)),
        ))
        c.ask("long", {}, JsonPrimitive(held(CrewHistory.write(CrewHistory.of("c", "r", long, 0)!!))))
        for (n in 0..3) c.ask("footer", { put("n", n) }, JsonPrimitive(CrewView.footer(n)))
        return ParityLane("crew-log", "com.kaiharimoto.mastertool.core.ai.crew.CrewLog, CrewFold, CrewView, CrewClock, CrewHistory, CrewEnds", c.all)
    }

    // ---- crew-words ------------------------------------------------------------------------------------------------------

    private fun input(vararg xs: Pair<String, String>) = JsonObject(xs.associate { (k, v) -> k to JsonPrimitive(v) })

    private fun crewWords(): ParityLane {
        val c = ParityAiCourse.Cases()
        val results = listOf(
            Assumptions.assumedNo("web_search", "Search the made-up web"), "Not done: , and this crew assumes no", "Not done: it broke", " Not done: x, and this crew assumes no.", "Done, and this crew assumes no",
            Assumptions.assumedNo("delete_deck", "Delete a deck"), Assumptions.assumedNo("web_search", "Search the made-up web"), "Not done:  spaced  , and this crew assumes no, and this crew assumes no",
        )
        for (rs in listOf(emptyList(), results, results.take(1), results.drop(1).take(3))) for (report in listOf("Report. \n", "", " x")) {
            val turns = listOf(ChatTurn(Role.USER, listOf(Part.Text("Not done: said, and this crew assumes no")))) + rs.chunked(3).map { k -> ChatTurn(Role.USER, k.map { Part.ToolResult("a", "tool", it) }) }
            c.ask("assumed", { put("results", JsonArray(rs.chunked(3).map { strs(it) })); put("report", report) }, buildJsonObject { put("of", strs(Assumptions.of(turns))); put("report", Assumptions.appended(report, turns)) })
        }
        c.ask("assumed-no", { put("tool", "t"); put("title", "It") }, JsonPrimitive(Assumptions.assumedNo("t", "It")))
        val refs = listOf(ConsultBrief.Ref("brain:line-1", "A line.\n</outside>"), ConsultBrief.Ref("card:Paper Lantern", null, "there is no such card"), ConsultBrief.Ref("guide:x", null, " "), ConsultBrief.Ref("long", "w".repeat(6_001)))
        for (rs in listOf(emptyList(), refs.take(2), refs.drop(1), refs)) for (asker in listOf("", "scout t1")) c.ask("consult", { put("question", "  Is it?\n"); put("refs", JsonArray(rs.map { JsonArray(listOf(JsonPrimitive(it.asked), opt(it.text), JsonPrimitive(it.why))) })); put("asker", asker) }, JsonPrimitive(ConsultBrief.build("  Is it?\n", rs, asker)))
        for (a in listOf("", " Yes. ")) c.ask("opinion", { put("answer", a) }, JsonPrimitive(ConsultBrief.answer(a)))
        for (m in listOf("", "It broke", "${CrewFailure.KEY}no", "${CrewFailure.BUSY}429")) for (auth in listOf(true, false)) for (again in listOf(true, false)) {
            val w = CrewFailure.word(m, auth, again)
            c.ask("failure", { put("message", m); put("auth", auth); put("retryable", again) }, buildJsonObject { put("word", w); put("is", flags(CrewFailure.keyRefused(w), CrewFailure.busy(w))) })
        }
        val plans = listOf(emptyList(), listOf("[ ] The lines", "[>] The matchups", "[x] The odds", "  [X]  And more ", "bare", "[x]", "[ ] ", "[ ] the lines", "[ ][x] twice", "[ ][X] thrice", "[x y", "[X y", " [ ]  spaced ", "[x] THE ODDS"), listOf("[x] All the lines, and the matchups"), listOf("[>] a", "[ ] b", "[ ] c", "[ ] d"))
        val partsOf = listOf(emptyList(), listOf(" The Lines ", "", "matchups", "the lines"), listOf("Odds"))
        // Whose item is whose (B417): the part's own words, its number and case aside, and what came of it after a dash or in brackets.
        val own = listOf("[x] Read the odds notes", "[x] odds: read them", "[x] 2. Odds", "[X] **The Lines** \u2014 three", "[x] matchups.", "[x] Openings (two)", "[x] openings-two", "[x] 10) Tech ;", "[x] ...", "[x] 7", "[x] 3. ", "[x] Odds \u2013 done", "[x] tech - in", "[x] Odds - second", "[x] Odds - second (three)", "[x] odds \u2014 second - done", "[x] Odds - third", "[x] \u0662. Side")
        val asked = listOf(listOf("Odds"), listOf("the lines", "Matchups", "Openings", "1. Tech", "...", "7", "3.", "Side", "Odds - second", "**"), listOf("Odds", "Odds - second", "Odds (two)", "ODDS \u2014 second"))
        for (item in own + own.joinToString("\n")) for (q in asked) item.lines().let { p -> c.ask("open", { put("parts", strs(q)); put("plan", strs(p)) }, strs(CrewCarryOn.open(q, p) + "--" + CrewCarryOn.seed(q))) }
        for (p in plans) for (q in partsOf) c.ask("open", { put("parts", strs(q)); put("plan", strs(p)) }, strs(CrewCarryOn.open(q, p) + "--" + CrewCarryOn.seed(q)))
        val memos = listOf(CrewCarryOn.Memo(), CrewCarryOn.Memo(3, 1, 5), CrewCarryOn.Memo(3, 2, 5), CrewCarryOn.Memo(39, 0, 2), CrewCarryOn.Memo(40, 0, 2), CrewCarryOn.Memo(41, 2, 9))
        for (p in listOf(plans[0], plans[2], plans[3])) for (q in partsOf.take(2)) for (m in memos) for (changes in listOf(0L, 5L, 6L)) for (k in listOf(1, 0) + if (m == memos[0] && changes == 5L) listOf(3, 5, 8, 15) else emptyList()) for ((writes, timed) in listOf(true to true, false to true, true to false)) {
            // The four ways an answer ends, in one number.
            val (rounds, stopped, failed, spent) = listOf(k and 1 != 0, k and 2 != 0, k and 4 != 0, k and 8 != 0)
            c.ask("next", { put("parts", strs(q)); put("plan", strs(p)); put("ended", flags(rounds, !spent, stopped, failed)); put("changes", changes); put("writes", writes); put("timed", timed); put("memo", JsonArray(listOf(m.cues, m.unchanged, m.changes).map { JsonPrimitive(it.toLong()) })) },
                when (val n = CrewCarryOn.next(q, p, rounds, !spent, stopped, failed, changes, m, writes, timed)) {
                    is CrewCarryOn.Next.End -> JsonArray(listOf(opt(n.why), JsonPrimitive(n.reason)))
                    is CrewCarryOn.Next.Cue -> JsonArray(listOf(JsonPrimitive(n.words), JsonPrimitive(n.memo.cues), JsonPrimitive(n.memo.unchanged), JsonPrimitive(n.memo.changes)))
                })
        }
        for (w in listOf("", "Go on.", CrewCarryOn.LEAD + "Go on.")) c.ask("lead", { put("words", w) }, JsonPrimitive(CrewCarryOn.lead(w)))
        val tools = AiTools.all.map { it.name } + listOf("course_", "course", "mcp__neue__web_search", "mcp__neue_web", "mcp__other__read", "TodoWrite", " todo_write ", "WebSearch", "Bash", "Consulted its advisor", "", "replay_librarys")
        for (t in tools.distinct().chunked(20)) c.ask("reads", { put("tools", strs(t)) }, buildJsonArray { t.forEach { add(flags(Taint.readsOutside(it), Taint.providerReads(it))) } })
        val inputs = listOf(
            input(), input("url" to "https://made.up/a b", "query" to "x"), input("q" to " what\nis it ", "name" to "n"), input("url" to " ", "player" to "Ada"), input("id" to "7", "course_id" to "c-1"), input("card" to "Paper [Lantern]"), input("query" to "long ".repeat(40)), input("query" to "abcdefg".repeat(30)),
            JsonObject(mapOf("id" to JsonPrimitive(7), "other" to JsonPrimitive("x"))), input("text" to "none of them"),
        )
        for (i in inputs) for (t in listOf("web_search", "a\ntool")) c.ask("source", { put("tool", t); put("input", "$i") }, JsonPrimitive(Taint.source(t, i)))
        val sources = listOf("web_fetch https://made.up", "rulings Paper", "web_fetch https://made.up", "recall", "banlist", "more\nlines")
        for (n in 0..6) c.ask("sources", { put("sources", strs(sources.take(n))) }, JsonPrimitive(Taint.words(sources.take(n))))
        for ((now, more) in listOf(emptyList<String>() to sources, sources to listOf(" ", "", "new  one", "recall"), List(39) { "s$it" } to listOf("a", "b"), listOf("kept  as it is") to emptyList())) for (u in listOf(emptySet(), setOf(Unwatched.ARRIVED), setOf(Unwatched.ARRIVED, Unwatched.NOT_BEGUN_HERE)))
            c.ask("taint", { put("now", strs(now)); put("more", strs(more)); put("unknown", strs(u.map { it.name })) }, buildJsonObject { put("added", strs(Taint.add(now, more))); put("claude", strs(Unwatched.forClaude(now, u))) })
        c.ask("unwatched", {}, strs(Unwatched.entries.map { "${it.name} ${it.words} ${Unwatched.named(it.name)}" } + "${Unwatched.named("LATER")}"))
        for (role in listOf(Roles.SCOUT, Roles.CHECKER)) for (a in listOf(null, -1, 0, 1, 7, 30, 31)) c.ask("steps", { put("role", role.name); put("asked", a?.let { JsonPrimitive(it) } ?: JsonNull) }, JsonPrimitive(CrewRules.steps(role, a)))
        for (l in listOf(listOf("a", "a", "a"), listOf("a", "a"), listOf("b", "a", "a", "a"), listOf("a", "a", "a", "b"), listOf("a", "b", "a"))) c.ask("circling", { put("calls", strs(l)) }, JsonPrimitive(CrewRules.circling(l)))
        val view = CrewFold.fold(CrewLog.read(oddLogs[7])).tasks[1]
        for ((served, model) in listOf("" to "", "served\u00b7x" to "m", " " to "m [1]", "" to " ")) for ((p, m) in listOf("" to "", "made-up" to "its", " " to " ")) c.ask("task-line", { put("log", oddLogs[7]); put("served", served); put("model", model); put("provider", p); put("its", m) }, JsonPrimitive(CrewEnds.taskLine("c1", view.copy(served = served, model = model), p, m)))
        c.ask("constants", {}, strs(listOf(
            Assumptions.HEADING, ConsultBrief.OPINION, "${ConsultBrief.MOST_REFS} ${ConsultBrief.DEFAULT_CAP} ${ConsultBrief.MOST_CAP}", CrewCarryOn.BY, "${CrewCarryOn.NO_CHANGE} ${CrewCarryOn.CUES_MAX}", Taint.PROVIDER_WEB, Taint.UNREADABLE, Taint.KNOWLEDGE_READS.sorted().joinToString(),
            Schedules.BY, Schedules.PATH, Schedules.CONFIRMED_PATH, Routes.SEEN_PATH, Claims.BROWSER, ClaimScope.PINNED, ClaimScope.PROPOSE, ClaimScope.DECK_WRITES.sorted().joinToString(), ClaimScope.DECK_CARDS.sorted().joinToString(), ClaimScope.PERSONS_UNDER_A_CREW.sorted().joinToString(),
            RunProfile.INSIDE_ONLY_REFUSAL, RunProfile.PROOF_TOOLS.sorted().joinToString(), RunProfile.PRESETS.joinToString(), RunProfile.ASKS.joinToString(), "${RunProfile.ROOT_STEPS_MAX} ${RunProfile.PARTS_MAX} ${RunProfile.PART_MAX}", CrewForm.OFFERED.joinToString(), "${CrewEnds.WHY_MAX} ${CrewForm.MAX_MINUTES} ${CrewForm.MAX_EFFECT_CARDS}",
            CrewForm.OFFERED.joinToString { "${CrewForm.minutesFor(it)}" }, listOf("30", " 480 ", "", " ", "90", "480").joinToString { m -> CrewForm.OFFERED.flatMap { f -> CrewForm.OFFERED.map { t -> CrewForm.chosen(m, f, t) } }.joinToString("/") },
            listOf(null, -5, 0, 30, 200, 480).joinToString { k -> CrewForm.OFFERED.joinToString("/") { "${CrewForm.minutesFor(it, k)}" } + " " + listOf("30", "200", "480").joinToString("/") { m -> CrewForm.OFFERED.joinToString("/") { t -> CrewForm.chosen(m, RunProfile.OVERNIGHT, t, k) } + "/" + CrewForm.chosen(m, RunProfile.FREE_HAND, RunProfile.OVERNIGHT, k) } },
            CrewBounds().let { "${it.depth} ${it.tasks} ${it.lifetime} ${it.atOnceApi} ${it.atOnceCli} ${it.stallMs} ${it.progressMs}" }, CrewBudget.run { "$ASK_AT $GRACE_ROUNDS $GRACE_MS $TICK_MS" }, "${ClaimBoard.RECHECK_MS}", CrewClock.CLOSED, CrewClock.CLOSED_BEFORE, Roles.MATCH_CREW, CrewHistory.FOLDER, CrewLog.FOLDER,
        )))
        return ParityLane("crew-words", "com.kaiharimoto.mastertool.core.ai.crew.Assumptions, ConsultBrief, CrewFailure, CrewCarryOn, Taint, Unwatched, CrewRules, CrewEnds", c.all)
    }

    // ---- crew-claims -----------------------------------------------------------------------------------------------------

    private fun claim(word: String) = Claim(word.removePrefix("write ").removePrefix("read "), word.startsWith("write "))

    private fun board(ops: List<List<String>>, gone: List<String>): JsonElement {
        val said = ArrayList<JsonElement>()
        runTest {
            val b = ClaimBoard(alive = { it !in gone }, onLeak = { said.add(JsonPrimitive("leak $it")) })
            for (o in ops) {
                val claims = o.drop(2).filter { !it.startsWith("+") }.map(::claim)
                val shares = o.drop(2).filter { it.startsWith("+") }.map { it.drop(1) }.toSet()
                when (o[0]) {
                    "take" -> said.add(opt(b.take(o[1], claims, wait = false, shares = shares)))
                    "look" -> said.add(opt(b.blocker(o[1], claims, shares)?.let { "${it.first} ${it.second}" }))
                    else -> b.release(o[1])
                }
            }
            b.holders().forEach { (h, cs) -> said.add(strs(listOf(h) + cs.map { "$it" })) }
        }
        return JsonArray(said)
    }

    /** Turns at a thing, one holder at a time: who takes, who lets go of all it holds, and who holds what after each. */
    private fun turns(ops: List<List<String>>): JsonElement {
        val said = ArrayList<JsonElement>()
        runTest {
            val c = Claims()
            val jobs = HashMap<String, Job>()
            for (o in ops) {
                when (o[0]) {
                    "take" -> jobs[o[1] + o[2]] = launch(start = CoroutineStart.UNDISPATCHED) { c.take(o[1], o[2]) }
                    "stop" -> jobs.getValue(o[1] + o[2]).cancel()
                    else -> c.releaseAll(o[1])
                }
                runCurrent()
                said.add(strs(listOf("browser", "other").map { "${c.holder(it)}" }))
            }
            jobs.values.forEach { it.cancel() }
        }
        return JsonArray(said)
    }

    private fun crewClaims(): ParityLane {
        val c = ParityAiCourse.Cases()
        val things = listOf("playbook:d1", "deck:a b", "deck:", "deck:\u2003", "prefs", "ui", "prefs:x", "world:w/a.js", "effects:1", "brain:d", "notes:web:w", "web:w", "guide:d", "deck", "swarm:x", "", ":x", "deck::", "Deck:d", "world:w", "world:w/", "world:w/./lib/a.js", "world:w//lib//a.js", "world:w/lib\\a.js", "world:w/../a.js", "world:w/a:b", "world:w/A.js", "world:/a.js", "deck:a/./b")
        for (t in things) for (w in listOf(t, "write $t", "read $t", " write  $t ", "write read $t", "write write $t")) c.ask("claim", { put("word", w) }, buildJsonArray { add(JsonPrimitive(Claim.valid(w))); add(opt(Claim.parse(w)?.toString())) })
        for (t in things) c.ask("target", { put("resource", t) }, opt(ClaimScope.target(t)))
        val boards = listOf(
            // One file of a World however it is spelt, and whatever its case; a deck's id goes by its case.
            listOf(listOf("take", "a", "write world:w1/lib/a.js", "write deck:d"), listOf("take", "b", "write world:w1/./lib/a.js"), listOf("take", "b", "write world:w1/lib//A.js"), listOf("take", "b", "write world:w1/LIB\\b.js", "write deck:D"), listOf("take", "c", "write world:W1/lib"), listOf("let", "a"), listOf("let", "b"), listOf("take", "c", "write world:w1/LIB"), listOf("take", "a", "write world:w1/lib/a.js")),
            // A World and what is inside it are one thing to write (B405).
            listOf(listOf("take", "a", "write world:w/a.js"), listOf("take", "b", "write world:w"), listOf("look", "b", "write world:w/a.js/b", "read world:w"), listOf("take", "c", "write world:w/a.jsx", "write world:wide"), listOf("let", "a"), listOf("let", "c"), listOf("take", "b", "write world:w"), listOf("take", "a", "write world:w/a.js"), listOf("take", "a", "read world:w/a.js", "write world:w2/a.js")),
            listOf(listOf("take", "a", "write x:1", "read x:2"), listOf("take", "b", "read x:1", "write x:2"), listOf("take", "b", "write x:1"), listOf("take", "a", "write x:2"), listOf("look", "c", "write x:3", "write x:2", "write x:1"), listOf("take", "c", "write x:1", "+a"), listOf("take", "c", "write x:1", "+a", "+b"), listOf("let", "a"), listOf("take", "b", "write x:1"), listOf("let", "c"), listOf("take", "b", "write x:1")),
            listOf(listOf("take", "gone", "write x:1", "write x:2"), listOf("take", "late", "write x:3"), listOf("look", "a", "write x:1"), listOf("take", "a", "write x:1", "write x:3"), listOf("take", "a", "write x:4"), listOf("let", "nobody")),
            listOf(listOf("take", "a", "write x:1"), listOf("take", "b", "write x:2"), listOf("take", "a", "write x:3"), listOf("take", "c", "write x:1", "write x:2")),
            listOf(listOf("take", "gone", "write x:1"), listOf("take", "b", "write x:2"), listOf("take", "c", "write x:1", "write x:2"), listOf("take", "c")),
        )
        for (b in boards) for (gone in listOf(emptyList(), listOf("gone", "late"))) c.ask("board", { put("ops", JsonArray(b.map { strs(it) })); put("gone", strs(gone)) }, board(b, gone))
        val turnsOf = listOf(
            listOf(listOf("take", "browser", "a"), listOf("take", "browser", "a"), listOf("take", "browser", "b"), listOf("take", "other", "a"), listOf("take", "browser", "c"), listOf("let", "z"), listOf("let", "a"), listOf("take", "other", "b"), listOf("let", "b"), listOf("let", "c")),
            listOf(listOf("take", "browser", "a"), listOf("take", "browser", "b"), listOf("take", "browser", "c"), listOf("stop", "browser", "b"), listOf("let", "a"), listOf("take", "browser", "a"), listOf("let", "c")),
        )
        for (t in turnsOf) c.ask("turns", { put("ops", JsonArray(t.map { strs(it) })) }, turns(t))
        val calls = listOf(
            input(), input("deck_id" to " d2 ", "web_id" to " w2 ", "scope" to " deck ", "path" to " /a/b.js "), input("deck_id" to "open", "scope" to "guide", "path" to "c.py"), input("deck_id" to " ", "web_id" to " ", "scope" to "web"), input("scope" to "agent"), input("scope" to "user"),
            input("path" to " ./a//b.js"), input("path" to "a\\b.js"), input("path" to "../b.js"),
        )
        val views = listOf(Triple("d1", "w1", "world-1"), Triple(null, null, null), Triple(" ", "", ""))
        val tools = (ScopeTargets.DECLARED + listOf("brain_propose", "nothing_like_it", "world_state", "fx_go")).toList()
        for (n in tools) for ((i, input) in calls.withIndex()) for ((v, view) in views.withIndex()) if (i < 3 || n == "memory" || v == 0 && (i < 6 || n == "world_write")) {
            val (deck, web, world) = view
            c.ask("touches", { put("tool", n); put("input", "$input"); put("deck", opt(deck)); put("web", opt(web)); put("world", opt(world)) }, buildJsonArray {
                add(ScopeTargets.of(n, input, deck, web)?.let { strs(it) } ?: JsonNull); add(ClaimScope.needed(n, input, deck, web, world)?.let { strs(it) } ?: JsonNull)
            })
        }
        c.ask("declared", {}, strs(ScopeTargets.DECLARED.sorted() + ScopeTargets.course("c") + ScopeTargets.notes("w") + ClaimScope.HEADLESS.sorted()))
        val claimSets = listOf(emptyList(), listOf("write playbook:d1"), listOf("read playbook:d1"), listOf("write ui"), listOf("read ui"), listOf("write playbook:d2", "write guide:d1"), listOf("write swarm:x"), listOf("write prefs"), listOf("write world:w"), listOf("read swarm:x"), listOf("write web:w1"))
        val profiles = listOf<RunProfile?>(null, RunProfile(), RunProfile(scope = listOf("*")), RunProfile(scope = listOf("deck:d1", "world")))
        for (cs in claimSets) for (p in profiles) c.ask("spawn-refusal", { put("claims", strs(cs)); put("profile", opt(p?.let(RunProfile::encode))) }, opt(ClaimScope.spawnRefusal(cs.map(::claim), p)))
        for (needed in listOf(null, emptyList(), listOf("playbook:d1"), listOf("world:w/a/b.js"), listOf("world:wide/a"), listOf("playbook:d1", "guide:d9"))) for (cs in claimSets) c.ask("write-refusal", { put("needed", needed?.let { strs(it) } ?: JsonNull); put("claims", strs(cs)) }, opt(ClaimScope.writeRefusal("a_tool", needed, cs.map(::claim))))
        for (r in listOf(Roles.SCOUT, Roles.CHECKER, Roles.ADVISOR, Roles.WORKER, Roles.SLEEPER, Roles.STUDENT, Roles.JUDGE, Roles.SEAT, Roles.CRITIC, Roles.KEEPER, Roles.PLANNER)) c.ask("role", { put("name", r.name) }, buildJsonObject {
            put("said", strs(listOf(r.summary, held(r.instructions), r.effort, "${r.steps} ${r.mostSteps} ${r.looksOnly}"))); put("tools", strs(r.tools)); put("spawns", strs(r.spawns)); put("packages", strs(r.packages))
        })
        for (n in listOf(null, "", " Scout ", "WORKER", "advisor", "checker", "lead")) c.ask("named", { put("name", opt(n)) }, buildJsonArray { add(opt(Roles.named(n)?.name)); add(opt(n?.let(Routes::roleOf)?.name)) })
        c.ask("roles", {}, strs(Roles.ALL.map { it.name } + Roles.TALK + Roles.WRITES))
        for (d in listOf("", " ", "d1")) c.ask("study", { put("deck", d) }, buildJsonObject {
            put("study", strs(StudyClaims.study(d).map { "$it" })); put("exam", strs(StudyClaims.exam(d).map { "$it" })); put("profiles", strs(listOf(StudyClaims.profile(d, "c1"), StudyClaims.tuneProfile(d)).map(RunProfile::encode) + StudyClaims.tuneHolder(d)))
        })
        return ParityLane("crew-claims", "com.kaiharimoto.mastertool.core.ai.crew.Claim, ClaimBoard, Claims, ClaimScope, ScopeTargets, StudyClaims, AgentRole, Roles", c.all)
    }

    // ---- crew-profile ----------------------------------------------------------------------------------------------------

    private val profileFiles = listOf(
        "", "{}", "[]", """{"name":"free-hand","writeEffects":"allow"}""", """{"name":"  Mine ","scope":["deck:","deck:a"],"tiers":{"write":"allow","outward":"allow"},"insideOnly":true}""", """{"name":" ","tiers":{"write":"allow","outward":"yes","destructive":"allow"},"scope":[" deck:a ","","deck:a","web:w","settings"],"asks":"parent","resume":true}""",
        """{"name":"${"n".repeat(70)}","version":7,"budget":{"kind":"clock","minutes":0},"parallel":9,"depth":9,"consults":11,"rootSteps":401,"parts":[" a ","a","","${"p".repeat(210)}"],"effectsBudget":-3}""",
        """{"budget":{"kind":"clock","minutes":99999},"parallel":0,"depth":0,"consults":-1,"rootSteps":-5,"insideOnly":true,"tiers":{"outward":"allow"}}""", """{"budget":{"kind":"plan","planPercent":0},"insideOnly":false,"consults":3,"asks":"never","writeEffects":"loud"}""",
        """{"budget":{"kind":"plan","planPercent":101},"scope":["*","deck:a"]}""", """{"budget":{"kind":"dollars","dollars":0.001}}""", """{"budget":{"kind":"dollars","dollars":2.0},"tiers":{"write":"ask","outward":"ask","destructive":"ask"},"parts":["The lines","Matchups"],"rootSteps":24,"consults":5,"scope":["deck:a","notes:web:w"],"extra":1}""",
        """{"budget":{"kind":"dollars","dollars":12.345}}""", """{"budget":{"kind":"dollars","dollars":1e9}}""", """{"budget":{"kind":"gold","dollars":5}}""", """{"tiers":null}""", """{"parallel":"3","depth":3.5}""", """{"scope":${(0..60).map { "\"deck:$it\"" }},"parts":${(0..45).map { "\"part $it\"" }}}""",
    )

    private val prefs = listOf(AiPrefs(), AiPrefs(tiers = TierPrefs(TierPrefs.ASK, TierPrefs.OFF, TierPrefs.ASK)), AiPrefs(alwaysAllow = true), AiPrefs(tiers = TierPrefs(TierPrefs.OFF, TierPrefs.ASK, TierPrefs.OFF)))
    private val conns = listOf(null, AiConnection("c1", "made-up"), AiConnection("c2", "made-up", ceiling = TierCeiling(TierPrefs.ASK, TierPrefs.OFF, TierPrefs.OFF)))
    private fun connText(x: AiConnection?): JsonElement = opt(x?.let { small.encodeToString(AiConnection.serializer(), it) })

    private fun crewProfile(): ParityLane {
        val c = ParityAiCourse.Cases()
        val bounds = CrewBounds(depth = 2, atOnceApi = 2)
        val specs = listOf("web_search", "get_deck", "import_ygopro_deck", "course_read", "replay_library", "mcp__neue__web_fetch", "delete_deck", "edit_deck").map { n -> AiTools.all.first { it.name == n.removePrefix("mcp__neue__") }.copy(name = n) }
        val targets = listOf(null, emptyList(), listOf("deck:a"), listOf("deck:"), listOf("deck:a", "web:w"), listOf("deck:b"), listOf("settings"))
        for (t in listOf<String?>(null) + profileFiles + ParityStir.documents("crew profiles", profileFiles)) c.ask("profile", { put("text", opt(t)); put("specs", strs(specs.map { it.name })) }, ParityJson.outcome {
            val raw = t?.let { runCatching { Json { ignoreUnknownKeys = true }.decodeFromString(RunProfile.serializer(), it) }.getOrNull() } ?: RunProfile()
            buildJsonObject {
                put("read", RunProfile.encode(RunProfile.decode(t))); put("raw", RunProfile.encode(raw)); put("bounded", RunProfile.encode(raw.sanitised(bounds))); put("words", raw.budget.words); put("rounds", raw.rootRounds); put("may", raw.mayChange { if (it == "a") "Lanterns" else null })
                put("scope", strs(targets.map { raw.scopeRefusal(it) ?: "-" }))
                put("policy", strs(prefs.flatMap { p -> conns.flatMap { k -> ToolTier.entries.map { raw.policy(it, p, k) } + "${raw.serverWeb(p, k)}" } }))
                put("offers", JsonArray(specs.map { s -> flags(raw.barsOutside(s.name), raw.offersOutward(s, prefs[0], null), raw.offersOutward(s, prefs[1], null)) }))
            }
        })
        c.ask("prefs", {}, buildJsonArray { prefs.forEach { add(JsonPrimitive(small.encodeToString(AiPrefs.serializer(), it))) }; conns.forEach { add(connText(it)) } })
        val some = profileFiles.map(RunProfile::decode) + RunProfile.PRESETS.map { RunProfile.preset(it, deck = "a") } + listOf(RunProfile(resume = true), RunProfile(effectsBudget = 5), RunProfile(depth = 1), RunProfile(parallel = 1), RunProfile(writeEffects = TierPrefs.OFF), RunProfile(insideOnly = true), RunProfile(rootSteps = 10), RunProfile(budget = RunBudget(RunBudget.CLOCK, minutes = 5)))
        for (a in some.distinct()) c.ask("narrows", { put("one", RunProfile.encode(a)); put("others", strs(some.distinct().map(RunProfile::encode))) }, JsonPrimitive(some.distinct().joinToString("") { if (a.narrows(it)) "1" else "0" }))
        for (id in RunProfile.PRESETS + "gone") for (d in listOf(null, "a")) for (w in listOf(null, "w")) for (e in listOf("allow", "odd")) c.ask("preset", { put("id", id); put("deck", opt(d)); put("web", opt(w)); put("effects", e) }, JsonPrimitive(RunProfile.encode(RunProfile.preset(id, e, d, w))))
        val budgets = listOf(RunBudget(), RunBudget(RunBudget.CLOCK, minutes = 30), RunBudget(RunBudget.CLOCK, minutes = -5), RunBudget(RunBudget.CLOCK, minutes = 20_000), RunBudget(RunBudget.PLAN, planPercent = 20), RunBudget(RunBudget.PLAN, planPercent = 500), RunBudget(RunBudget.DOLLARS, dollars = 2.5), RunBudget(RunBudget.DOLLARS, dollars = 0.29), RunBudget(RunBudget.DOLLARS, dollars = 1.0), RunBudget(RunBudget.DOLLARS, dollars = Double.NaN), RunBudget(RunBudget.DOLLARS, dollars = -4.0), RunBudget("gold", 5, 5, 5.0))
        fun of(b: RunBudget) = JsonArray(listOf(JsonPrimitive(b.kind), JsonPrimitive(b.minutes), JsonPrimitive(b.planPercent), double(b.dollars)))
        for (b in budgets) {
            c.ask("budget", { put("budget", of(b)); put("others", JsonArray(budgets.map { of(it) })) }, buildJsonObject { put("sane", of(b.sanitised())); put("words", b.words); put("within", budgets.joinToString("") { if (b.within(it)) "1" else "0" }) })
            for (start in listOf(null, 30.0, 40.5)) for (dollars in listOf(0.0, 0.232, 2.4, 9.0)) for (unpriced in listOf(false, true)) for (now in listOf(500L, 1_441_000L, 9_000_000L)) for (plan in listOf(null, 35.25, 60.0)) {
                // A budget reads only what is its own kind's.
                val k = b.sanitised().kind
                if ((k != RunBudget.PLAN && (start != null || plan != null)) || (k != RunBudget.DOLLARS && (dollars != 0.0 || unpriced)) || (k != RunBudget.CLOCK && now != 500L)) continue
                val budget = CrewBudget(b, 1_000, start); val m = budget.measure(dollars, unpriced, now, plan)
                c.ask("measure", { put("budget", of(b)); put("start", double(start)); put("dollars", double(dollars)); put("unpriced", unpriced); put("now", now); put("plan", double(plan)) }, buildJsonArray { add(double(m.used)); add(JsonPrimitive(m.why)); add(JsonPrimitive(budget.spentWords(m))); add(JsonPrimitive(budget.askWords(m))) })
            }
        }
        val at = CrewForm.Fields("Study it", RunProfile.STUDY, RunBudget.CLOCK, " 45 ", "", "d1", "w1")
        val forms = listOf(
            at, at.copy(brief = " "), at.copy(preset = "gone"), at.copy(deck = null), at.copy(deck = " "), at.copy(deckWeb = null, insideOnly = true), at.copy(preset = RunProfile.OVERNIGHT, kind = RunBudget.DOLLARS), at.copy(preset = RunProfile.OVERNIGHT, deck = null), at.copy(preset = RunProfile.FREE_HAND, writeEffects = "allow", effectsCards = " 60 "),
            at.copy(writeEffects = "allow"), at.copy(writeEffects = "allow", effectsCards = "0"), at.copy(writeEffects = "allow", effectsCards = "61"), at.copy(writeEffects = "allow", effectsCards = "1"), at.copy(writeEffects = "odd", effectsCards = "9"), at.copy(writeEffects = "off", effectsCards = "x"),
        ) + listOf("", "0", "-1", "1", "1440", "1441", "x", "1.5").map { at.copy(minutes = it) } + listOf("", "0", "0.001", "0.01", "500", "500.01", "x", " 2.5 ", "NaN", "Infinity", "-1", "2,50", "2,500", "12,3456").map { at.copy(preset = RunProfile.LOOK_ONLY, kind = RunBudget.DOLLARS, dollars = it) } + listOf(at.copy(kind = RunBudget.PLAN), at.copy(kind = ""), at.copy(kind = RunBudget.NONE))
        for (f in forms) for ((priced, plan) in listOf(true to false) + if (f.kind == RunBudget.DOLLARS) listOf(false to false, true to true, false to true) else emptyList()) {
            val got = CrewForm.read(f, priced, plan)
            c.ask("form", { put("fields", strs(listOf(f.brief, f.preset, f.kind, f.minutes, f.dollars, f.writeEffects, f.effectsCards))); put("deck", opt(f.deck)); put("web", opt(f.deckWeb)); put("inside", f.insideOnly); put("priced", priced); put("plan", plan) }, buildJsonArray { add(opt(got.profile?.let(RunProfile::encode))); add(opt(got.refusal)) })
        }
        return ParityLane("crew-profile", "com.kaiharimoto.mastertool.core.ai.crew.RunProfile, RunBudget, CrewBudget, CrewForm", c.all)
    }

    // ---- crew-routes -----------------------------------------------------------------------------------------------------

    private fun of(r: Route) = strs(listOf(r.connection, r.family, r.model, r.effort))

    private fun crewRoutes(): ParityLane {
        val c = ParityAiCourse.Cases()
        val files = listOf(
            "{}", """{"preset":"balanced"}""", """{"preset":"best","roles":{"scout":{"family":"opus"}}}""", """{"preset":"cheapest"}""", """{"preset":"odd"}""", """{"preset":"custom"}""",
            """{"preset":"custom","roles":{"scout":{"connection":" c2 ","family":" Haiku ","effort":"low"},"advisor":{"model":" made-up-1 ","effort":"loud"},"keeper":{"family":"opus"},"worker":{}}}""", """{"preset":"same","roles":{"worker":{"connection":"c1"}}}""",
        )
        val edits = listOf(Route(), Route("c9", "Sonnet", "", "max"), Route(model = "made-up-2", effort = "x"))
        val decode = Json { ignoreUnknownKeys = true }
        for (t in files + ParityStir.documents("crew routes", files)) {
            val p = runCatching { decode.decodeFromString(RoutePrefs.serializer(), t) }.getOrNull() ?: continue
            fun text(x: RoutePrefs) = decode.encodeToString(RoutePrefs.serializer(), x)
            c.ask("prefs", { put("text", t); put("edits", JsonArray(edits.map { of(it) })) }, buildJsonObject {
                put("sane", text(p.sanitised())); put("custom", text(p.custom())); put("edited", strs(listOf("scout", "advisor", "keeper").flatMap { r -> edits.map { text(p.withRole(r, it)) } }))
                put("for", JsonArray(listOf("scout", "worker", "advisor", "keeper").map { of(Routes.routeFor(p, it)) })); put("words", strs(listOf(Routes.words(p.preset)) + listOf("scout", "worker", "advisor", "keeper").map { Routes.routeWords(Routes.routeFor(p, it)) }))
            })
        }
        for (r in listOf("scout", "worker", "advisor", "keeper")) c.ask("role-words", { put("role", r) }, JsonPrimitive(Routes.roleWords(r)))
        val lists = listOf(
            emptyList(), listOf("made-opus-4-1", "made-opus-5-5", "made-opus-5-5-20310405", "made-opus-5", "made-Opus-5-2", "opusx-9"), listOf("opus-4-20310405", "opus-4", "opus-4-20310406"), listOf("made-haiku-20310405", "made-haiku-3"), listOf("3-5-haiku", "haiku", "x/haiku-4.5", "haiku_4_5_1", "haiku:4.5.0"), listOf("haiku-4-5-20310405", "haiku-4-5-20310406"),
            listOf("sonnet-10", "sonnet-9-9"), listOf("sonnet-1234-9", "sonnet-0-1"), listOf("sonnet-4-x-9", "sonnet-4-1"), listOf("fable-5", "fable-5-0", "fable-05"),
            listOf("sonnet-4-1", "SONNET-4-9"), listOf("sonnet-4-1", "sonnet.4.9"), listOf("sonnet-4-1", "sonnet:4:9"), listOf("sonnet-4-1", "sonnet/4/9"), listOf("sonnet-4-1", "sonnet-4-1234"), listOf("sonnet-4-1", "sonnet-4--9"), listOf("sonnet-4-1", "sonnet-4-9x"), listOf("sonnet-4-1-abcdefgh", "sonnet-4-1"),
        )
        for (l in lists) for (f in listOf("opus", "HAIKU", "sonnet", "fable", "")) c.ask("newest", { put("models", strs(l)); put("family", f) }, opt(Routes.newest(l, f)))
        val connections = listOf(AiConnection("c1", "anthropic", model = "claude-haiku-4-5"), AiConnection("c2", "made-up", label = "Paper"), AiConnection("c3", "claude-code", label = " "), AiConnection("c4", "compatible", model = "deepseek-chat", baseUrl = "https://api.deepseek.com/v1"), AiConnection("c5", "openai", label = "Heron", model = "gpt-5"), AiConnection("c6", "codex"))
        val routes = listOf(Route(), Route("c1"), Route("c2", "opus", effort = "high"), Route("c1", "opus"), Route("c1", "sonnet"), Route("gone", "haiku"), Route("gone"), Route(model = "claude-sonnet-4-6"), Route("c3", "fable"), Route("c4", "opus"), Route(" ", "opus", effort = "low"), Route("c5", model = "nobody-knows"), Route("c3"), Route("c2"), Route("  ", "  ", " ", " "), Route("c1", " ", " ", "\n"))
        val live = { k: AiConnection -> when (k.id) { "c1" -> listOf("made-opus-5", "made-haiku-4"); "c4", "c2" -> listOf("x"); else -> null } }
        for (r in routes) for (panel in listOf(null, connections[0], connections[1], connections[3], connections[4])) c.ask("resolve", { put("route", of(r)); put("connections", JsonArray(connections.map(::connText))); put("panel", connText(panel)) }, when (val x = Routes.resolve(r, connections, panel, live)) {
            is Routes.Resolved.Not -> JsonPrimitive(x.why)
            is Routes.Resolved.To -> strs(listOf(x.connection.id, x.model, x.effort, x.note, x.words))
        })
        for (panel in connections) for (k in listOf(emptyList(), listOf(1), listOf(3, 5), listOf(4), listOf(7), listOf(8, 6), listOf(12), listOf(13), listOf(1, 12), listOf(1, 13))) {
            val to = k.map { Routes.resolve(routes[it], connections, connections[0], { listOf("claude-opus-4-6") }) }
            c.ask("budgetable", { put("panel", connText(panel)); put("connections", JsonArray(connections.map(::connText))); put("routes", JsonArray(k.map { of(routes[it]) })) }, Routes.budgetable(panel, to).let { flags(it.first, it.second) })
        }
        for (r in routes.take(8)) for (pin in listOf("", " ", "pinned-1")) c.ask("campaign", { put("route", of(r)); put("step", connText(connections[1])); put("pinned", pin) }, JsonArray(listOf(of(Routes.inCampaign(r, connections[1], pin)), of(Routes.onDevice(r, "scout", mapOf("worker" to "c5"))), of(Routes.onDevice(r, "worker", mapOf("worker" to "c5"))))))
        val seen = listOf("{}", """{"study":{"scout":"m1","advisor":"m2"},"free-hand":{}}""", """{"study":null}""", "[]", "")
        for (t in listOf<String?>(null) + seen + ParityStir.documents("routes seen", seen)) for (p in listOf("study", "free-hand")) {
            val now = mapOf("scout" to "m1", "worker" to "m3", "advisor" to "m9")
            c.ask("seen", { put("text", opt(t)); put("profile", p); put("now", pairs(now.toList())) }, buildJsonObject { put("kept", Routes.writeSeen(Routes.readSeen(t))); put("changed", strs(Routes.changed(Routes.readSeen(t), p, now).map { (r, x) -> "$r ${x.first} ${x.second}" })) })
        }
        return ParityLane("crew-routes", "com.kaiharimoto.mastertool.core.ai.crew.Routes, RoutePrefs", c.all)
    }

    // ---- crew-schedules --------------------------------------------------------------------------------------------------

    private fun crewSchedules(): ParityLane {
        val c = ParityAiCourse.Cases()
        val old = """[{"version":1,"id":"a1b2c3d4","brief":"Check the field's new lists","profile":{"version":1,"name":"look-only","tiers":{"write":"off","outward":"off","destructive":"off"},"scope":[],"writeEffects":"ask","budget":{"kind":"clock","minutes":30,"planPercent":0,"dollars":0.0},"parallel":4,"depth":2,"asks":"wait","resume":false},"everyMinutes":1440,"desk":"5f0c-desk","deskName":"a made-up desk","createdAt":1764720000000,"paused":false,"lastRun":1764806400000,"lastConversation":"sched-a1b2c3d4-1764806400000"}]"""
        val files = listOf(
            old, "", "{}", "[]", """[{"id":"x"}]""", """[{"id":" ","brief":"b","profile":{},"everyMinutes":60,"desk":"d"},{"id":"y","brief":"b\nc","profile":{"scope":["*"],"budget":{"kind":"plan","planPercent":7},"resume":true,"writeEffects":"allow","effectsBudget":9},"everyMinutes":5,"desk":"d","new":1},{"id":"z","brief":"","profile":{"budget":{"kind":"dollars","dollars":2.5},"scope":["deck:a","web:b"],"consults":7,"parts":["p"]},"everyMinutes":99999,"desk":"other","createdAt":100}]""",
            """[{"id":"z","brief":"","profile":{},"everyMinutes":0,"desk":"d"}]""", """[{"id":"wild","brief":"","profile":{"parallel":99,"tiers":{"destructive":"allow"},"name":" "},"everyMinutes":60,"desk":""}]""", """[{"id":"p","brief":"b","profile":{"budget":{"kind":"none"}},"everyMinutes":10080,"desk":"d","paused":true},{"id":"q","brief":"b","profile":{},"everyMinutes":90,"desk":"d","createdAt":100000000},{"id":"r","brief":"b","profile":{},"everyMinutes":120,"desk":"d","lastRun":-5}]""",
        )
        for (t in listOf<String?>(null) + files + ParityStir.documents("crew schedules", files)) c.ask("file", { put("text", opt(t)) }, ParityJson.outcome {
            val all = Schedules.read(t)
            val yes = all.filterIndexed { i, _ -> i != 1 }.associate { it.id to Schedules.print(it) }
            buildJsonObject {
                put("changed", all.joinToString("") { if (Schedules.confirmedHere(it, it.desk, all.associate { s -> s.id to "0f1e" })) "1" else "0" }); put("kept", Schedules.write(all)); put("next", JsonArray(all.map { JsonPrimitive(it.nextAt) })); put("print", strs(all.map(Schedules::print))); put("card", strs(all.map(Schedules::card)))
                put("here", buildJsonArray { for (d in listOf("d", "other", "", "5f0c-desk")) add(JsonPrimitive(all.joinToString("") { if (Schedules.confirmedHere(it, d, yes)) "1" else "0" })) })
                put("due", buildJsonArray { for (d in listOf("d", "5f0c-desk")) for (now in listOf(0L, 7_199_995L, 105_400_000L, 1_764_892_800_000L)) Schedules.due(all, now, d, yes) { it.id == "r" }.let { x -> add(JsonPrimitive(x.run.joinToString(",") { it.id } + "|" + x.skipped.joinToString(",") { it.id })) } })
                put("forgotten", strs(listOf("d", " ", "").map { d -> Schedules.forget(all, d).joinToString(",") { it.id } })); put("righted", strs(listOf(0L, 9L, 1_764_720_000_000L).map { now -> Schedules.write(all.map { Schedules.righted(it, now) }) })); put("ahead", strs(listOf(-9L, 0L, 99L, 1_764_720_000_000L).flatMap { now -> listOf("d", "5f0c-desk").map { d -> Schedules.ahead(all, now, d, mapOf("p" to 4, "q" to 59)).entries.joinToString(",") { (k, v) -> "$k $v" } } })); put("ran", opt(all.firstOrNull()?.let { Schedules.write(listOf(Schedules.ran(it, 9, "conv"))) }))
            }
        })
        for (w in listOf(null, "", " Daily ", "every day", "WEEKLY", "every week", "hourly", "every hour", "every 1 hour", "every 6 hours", "every 672 hours", "every 673 hours", "every 0 hours", "every 1000 hours", "every  6 hours", "every 6 hour", "every six hours", "every hours", "every 06 hours", "every 0006 hours", "every 6x hours", "every x6 hours", "every  hours", "every \u0663 hours", "every 6 hoursx", "now", "every -6 hours")) c.ask("rhythm", { put("words", opt(w)) }, Schedules.rhythm(w)?.let { JsonPrimitive(it) } ?: JsonNull)
        c.ask("ahead-ticks", {}, JsonPrimitive(Schedules.AHEAD_TICKS))
        for (m in listOf(0, 1, 60, 61, 90, 120, 1_440, 2_880, 10_080, 40_320, -60)) c.ask("rhythm-words", { put("minutes", m) }, JsonPrimitive(Schedules.rhythmWords(m)))
        val confirmed = listOf("""{"a1b2c3d4":"0f1e2d3c4b5a6978","e5f6a7b8":"8796a5b4c3d2e1f0"}""", "", "[]", "{\"a\":1}", "{\"a\":null}")
        for (t in listOf<String?>(null) + confirmed + ParityStir.documents("crew yeses", confirmed)) c.ask("confirmed", { put("text", opt(t)) }, JsonPrimitive(Schedules.writeConfirmed(Schedules.readConfirmed(t))))
        val one = Schedules.read(old).single()
        fun changes(s: Schedule) = listOf(s.copy(brief = "x"), s.copy(profile = s.profile.copy(resume = true)), s.copy(everyMinutes = 60), s.copy(deskName = "  "), s.copy(desk = "e"), s.copy(paused = true, lastRun = 0, deskName = "", lastConversation = "", createdAt = 1), s.copy(profile = s.profile.copy(insideOnly = true)), s.copy(version = 2), s.copy(profile = s.profile.copy(effectsBudget = 2)))
        for (s in changes(one)) c.ask("file", { put("text", Schedules.write(listOf(s))) }, ParityJson.outcome {
            buildJsonObject {
                put("changed", if (Schedules.confirmedHere(s, s.desk, mapOf(s.id to "0f1e"))) "1" else "0"); put("kept", Schedules.write(listOf(s))); put("next", JsonArray(listOf(JsonPrimitive(s.nextAt)))); put("print", strs(listOf(Schedules.print(s)))); put("card", strs(listOf(Schedules.card(s))))
                val yes = mapOf(s.id to Schedules.print(s))
                put("here", buildJsonArray { for (d in listOf("d", "other", "", "5f0c-desk")) add(JsonPrimitive(if (Schedules.confirmedHere(s, d, yes)) "1" else "0")) })
                put("due", buildJsonArray { for (d in listOf("d", "5f0c-desk")) for (now in listOf(0L, 7_199_995L, 105_400_000L, 1_764_892_800_000L)) Schedules.due(listOf(s), now, d, yes) { it.id == "r" }.let { x -> add(JsonPrimitive(x.run.joinToString(",") { it.id } + "|" + x.skipped.joinToString(",") { it.id })) } })
                put("forgotten", strs(listOf("d", " ", "").map { d -> Schedules.forget(listOf(s), d).joinToString(",") { it.id } })); put("righted", strs(listOf(0L, 9L, 1_764_720_000_000L).map { now -> Schedules.write(listOf(Schedules.righted(s, now))) })); put("ahead", strs(listOf(-9L, 0L, 99L, 1_764_720_000_000L).flatMap { now -> listOf("d", "5f0c-desk").map { d -> Schedules.ahead(listOf(s), now, d, mapOf("p" to 4, "q" to 59)).entries.joinToString(",") { (k, v) -> "$k $v" } } })); put("ran", Schedules.write(listOf(Schedules.ran(s, 9, "conv"))))
            }
        })
        // What a run came to, read off its swarm's log, and where its report goes.
        fun e(n: Int, kind: String, state: String = "", text: String = "", task: String = "t1", parent: String = "") = CrewEntry(n, 1_000L + n, task, to = CrewEntry.ROOT, kind = kind, state = state, text = text, parent = parent)
        val began = listOf(e(1, CrewEntry.SPAWNED, text = "look", parent = CrewEntry.ROOT), e(2, CrewEntry.STARTED))
        val over = e(9, CrewEntry.BUDGET, CrewEntry.OVER, task = CrewEntry.SUPERVISOR)
        fun end(state: String, text: String) = e(3, CrewEntry.ENDED, state, text)
        val crews = listOf(emptyList(), began, began + over, began.take(1), began + end(CrewEntry.DONE, "Three."), began + end(CrewEntry.DONE, " "), began + end(CrewEntry.FAILED, "It broke."), began + end(CrewEntry.STOPPED, "The app closed."), began + end(CrewEntry.STOPPED, "") + over,
            began + e(4, CrewEntry.REPORT, text = "Two so far.") + end(CrewEntry.FAILED, "It broke."), began + e(4, CrewEntry.TRANSCRIPT_FULL) + end(CrewEntry.STOPPED, "The app closed."),
            began + e(3, CrewEntry.SPAWNED, text = "sub", task = "t2", parent = "t1") + e(4, CrewEntry.ENDED, CrewEntry.DONE, "Its helper's.", task = "t2"))
        for (log in crews) c.ask("report", { put("log", log.joinToString("\n") { CrewLog.line(it) }) }, buildJsonArray { for (live in listOf(true, false)) add(opt(Schedules.report(CrewFold.fold(CrewLog.read(log.joinToString("\n") { CrewLog.line(it) }), live)))) })
        val brief = ChatTurn.user("look").copy(by = Schedules.BY)
        for (turns in listOf(emptyList(), listOf(brief), listOf(brief, ChatTurn.user("Well?")), listOf(brief, ChatTurn.assistant("Three.")), listOf(ChatTurn.user("Hi")), listOf(brief, ChatTurn.user("a"), brief, ChatTurn.user("b")))) {
            val run = AiSession("s", turns = turns)
            c.ask("reported", { put("run", ParityAiSession.sessionJson.encodeToString(AiSession.serializer(), run)) }, buildJsonArray { add(JsonPrimitive(Schedules.owed(run))); add(JsonPrimitive(ParityAiSession.sessionJson.encodeToString(AiSession.serializer(), Schedules.reported(run, "Found.", 77)))) })
        }
        return ParityLane("crew-schedules", "com.kaiharimoto.mastertool.core.ai.crew.Schedules, Schedule", c.all)
    }

    // ---- crew-review -----------------------------------------------------------------------------------------------------

    private fun crewReview(): ParityLane {
        val c = ParityAiCourse.Cases()
        val files = listOf(
            """[{"n":1,"task":"t1","role":"worker","tool":"memory","resource":"guide:d1","words":"Added an entry","at":1765000000000,"path":"guides/d1.md","kind":"memory","added":["x"],"state":"kept"}]""",
            """[{"n":1,"task":"t2","role":"worker","tool":"memory","resource":"guide:d1","words":"One","at":5,"path":"guides/d1.md","kind":"memory"},{"n":2,"task":"t1","role":"scout","tool":"playbook_write","resource":"playbook:d1","words":"Two","at":6,"path":"playbooks/d1.json","kind":"playbook","entries":[{"id":"line-1","before":null,"after":"{}"}],"outside":["web_search x"]},{"n":3,"task":"t2","role":"worker","tool":"code_propose","resource":"brain:d1","words":"Three","at":7,"path":"brain/d1/x","kind":"file","before":"a","after":"b","state":"undone","why":"no","new":1},{"n":4,"task":"t2","role":"worker","tool":"memory","resource":"r","words":"w","at":8,"path":"p","kind":"memory","state":"kept","outside":["y"]},{"n":1,"task":"root","role":"root","tool":"memory","resource":"r","words":"w","at":8,"path":"p","kind":"memory","removed":["z"]}]""",
            "", " ", "[]", "{}", """[{"n":1}]""",
        )
        for (t in listOf<String?>(null) + files + ParityStir.documents("crew writes", files)) c.ask("file", { put("text", opt(t)) }, buildJsonObject {
            val all = CrewReview.read(t)
            put("kept", CrewReview.write(all)); put("settled", CrewReview.write(CrewReview.settle(all))); put("decided", strs(listOf(1, 2, 3).map { CrewReview.write(CrewReview.decide(all, it, CrewWrite.UNDONE, "said so")) }))
            put("rate", strs(CrewReview.keepRate(all).map { (k, v) -> "$k ${v.first}/${v.second}" })); put("tasks", strs(CrewReview.byTask(all).map { (k, v) -> "$k " + v.joinToString(",") { "${it.n}" } })); put("is", strs(all.map { "${it.pending} ${it.tainted}" }))
        })
        val base = CrewWrite(3, "t1", "worker", "memory", "guide:d1", "Words", 9, "guides/d1.md", "?")
        fun text(w: CrewWrite?): JsonElement = opt(w?.let { CrewReview.write(listOf(it)) })
        val notes = listOf(null, "", "# Guide\n- Fold once.\n- Fold twice.\n", "# Guide\n- Fold twice.\n- Crease it.\n- Fold thrice.\n", "# Guide\n- Fold twice.\n", "no list")
        for (a in notes) for (b in notes) {
            val w = CrewReview.memory(base, a, b)
            c.ask("memory", { put("base", CrewReview.write(listOf(base))); put("before", opt(a)); put("after", opt(b)); put("later", strs(notes.map { it.orEmpty() })) }, buildJsonObject { put("write", text(w)); put("undone", JsonArray((if (w == null) emptyList() else notes).map { opt(CrewReview.undoMemory(w!!, it.orEmpty())) })) })
            val f = CrewReview.file(base, a, b)
            c.ask("whole", { put("base", CrewReview.write(listOf(base))); put("before", opt(a)); put("after", opt(b)); put("now", JsonArray(notes.map(opt))) }, buildJsonObject { put("write", text(f)); put("undone", JsonArray((if (f == null) emptyList() else notes).map { n -> f!!.let { CrewReview::undoFile.invoke(it, n) }.fold({ JsonArray(listOf(opt(it))) }, { JsonPrimitive(it.message) }) })) })
        }
        val plays = listOf(
            null, """{"deckId":"d1"}""", """{"deckId":"d1","entries":[{"id":"line-1","kind":"LINE","title":"One","updatedAt":5},{"id":"card-2","kind":"CARD","title":"Two"}],"next":3}""", """{"deckId":"d1","entries":[{"id":"card-2","kind":"CARD","title":"Two, said better"},{"id":"line-3","kind":"LINE","title":"Three"},{"id":"line-1","kind":"LINE","title":"One","updatedAt":5}],"next":4}""",
            """{"deckId":"d1","entries":[{"id":"line-1","kind":"LINE","title":"One"},{"id":"line-1","kind":"LINE","title":"One again"}]}""",
        )
        val read = Json { ignoreUnknownKeys = true }
        val books = plays.map { t -> t?.let { read.decodeFromString(Playbook.serializer(), it) } }
        fun booked(b: Playbook) = read.encodeToString(Playbook.serializer(), b)
        for ((i, a) in books.withIndex()) for ((k, b) in books.withIndex()) {
            val w = CrewReview.playbook(base, a, b)
            c.ask("playbook", { put("base", CrewReview.write(listOf(base))); put("before", opt(plays[i])); put("after", opt(plays[k])); put("now", strs(plays.filterNotNull())) }, buildJsonObject {
                put("write", text(w)); put("undone", JsonArray((if (w == null) emptyList() else books.filterNotNull()).map { n -> CrewReview.undoPlaybook(w!!, n).fold({ JsonArray(listOf(JsonPrimitive(booked(it)))) }, { JsonPrimitive(it.message) }) }))
            })
        }
        bookReviews(c, base)
        return ParityLane("crew-review", "com.kaiharimoto.mastertool.core.ai.crew.CrewReview, CrewWrite, ReviewTargets", c.all)
    }

    /** A guide book's writes, chapter by chapter, over every pair of these books, each undone on every one of them; and what is reviewed at all. */
    private fun bookReviews(c: ParityAiCourse.Cases, base: CrewWrite) {
        fun ch(id: String, words: String, title: String = "Chapter $id") =
            """{"id":"$id","title":"$title","sections":[{"id":"$id/s","title":"One","blocks":[{"type":"text","id":"$id/s/1","text":"$words"}]}]}"""
        fun book(vararg chapters: String, more: String = "") = """{"title":"Paper Pond",$more"chapters":[${chapters.joinToString(",")}],"updatedAt":5}"""
        val (a, b, d) = listOf(ch("a", "Fold once."), ch("b", "Fold twice."), ch("d", "Crease it."))
        val books = listOf(
            null, "", "not a book", book(a, b, d), book(ch("a", "Fold again."), b, d), book(a, d), book(d, a, b), book(b), book(d, ch("a", "Fold again.")),
            book(a, b, d, more = "\"bigIdea\":\"Fold first.\",\"ofALaterBuild\":[1,2],"), book(a, b, d, more = "\"bigIdea\":\"Crease first.\",\"subtitle\":\"By hand\",\"cardAliases\":{\"Heron\":\"Paper Heron\"},"),
            book(ch("a", "Fold once.", "A \\\"new\\\" name\\nkept: yes"), b, d), book(ch("@a", "Fold once.")), """{"title":"Paper Pond"}""",
            """{"title":"Paper Pond","notesHash":"n","chapters":[{"title":"No id yet"},{"title":"No id yet","summary":"Two"}],"updatedAt":9223372036854775806}""",
        )
        val on = base.copy(tool = "reader_guide", resource = "deck:d1", path = "guides/d1.book.json")
        val made = ArrayList<CrewWrite>()
        for (was in books) for (now in books) {
            val w = CrewReview.book(on, was, now)
            if (w != null) made += w
            c.ask("book", { put("base", CrewReview.write(listOf(on))); put("before", opt(was)); put("after", opt(now)); put("now", JsonArray(books.map { opt(it) })) }, buildJsonObject {
                put("write", opt(w?.let { CrewReview.write(listOf(it)) }))
                put("undone", JsonArray((if (w?.kind != CrewWrite.BOOK) emptyList() else books).map { n -> CrewReview.undoBook(w!!, n, 9).fold({ JsonArray(listOf(opt(it))) }, { JsonPrimitive(it.message) }) }))
                put("chapters", w?.let { strs(CrewReview.chapters(it)) } ?: JsonNull)
            })
        }
        // Writes one after another, each asked whether the others hold it back; and rows no book of the app's writes.
        val odd = listOf(
            CrewWrite.EntryChange("a", "{", null), CrewWrite.EntryChange("@chapters", "{}", "[]"), CrewWrite.EntryChange("@chapters", "[1]", "[\"a\"]"), CrewWrite.EntryChange("@title", "{", "\"Paper Pond\""),
        ).map { on.copy(kind = CrewWrite.BOOK, entries = listOf(it)) }
        val rows = (made.filterIndexed { i, _ -> i % 9 == 0 } + odd + base).mapIndexed { i, w -> w.copy(n = i + 1, state = if (i % 5 == 4) CrewWrite.KEPT else CrewWrite.PENDING) }
        c.ask("before-it", { put("text", CrewReview.write(rows)) }, JsonArray(rows.map { w -> JsonArray(rows.map { JsonPrimitive(CrewReview.after(w, it)) }) }))
        val resources = listOf("guide:d1", "notes:d1", "web:w1", "user", "agent", "playbook:d1", "brain:d1", "deck:d1", "deck:", "deck: ", "deck", "skill:pond", "skill:", "")
        for (tool in ReviewTargets.REVIEWED + "set_web_entry") {
            c.ask("targets", { put("tool", tool); put("resources", strs(resources)) }, JsonArray(resources.map { r -> ReviewTargets.target(tool, r)?.let { strs(it.toList()) } ?: JsonNull }))
            for (i in listOf(input(), input("scope" to " deck "), input("scope" to "guide"), input("scope" to "web"), input("scope" to "agent"), input("scope" to "user"), input("name" to "Pond Folding!"))) {
                c.ask("on", { put("tool", tool); put("input", "$i") }, strs(ReviewTargets.resources(tool, i, listOf("claimed"))))
            }
        }
        c.ask("lists", {}, JsonArray(listOf(strs(ReviewTargets.REVIEWED), strs(ReviewTargets.UNREVIEWED.map { (tool, why) -> "$tool: $why" }.sorted()), strs(ReviewTargets.NOT_AFTER_OUTSIDE))))
        for (tool in ReviewTargets.NOT_AFTER_OUTSIDE + "set_event") for (o in listOf(emptyList(), listOf("web_fetch https://pond.example/a"), List(6) { "web_search fold $it" })) {
            c.ask("outside", { put("tool", tool); put("outside", strs(o)) }, opt(ReviewTargets.outsideRefusal(tool, o)))
        }
    }

    fun lanes(): List<ParityLane> = listOf(crewLog(), crewWords(), crewClaims(), crewProfile(), crewRoutes(), crewSchedules(), crewReview())
}

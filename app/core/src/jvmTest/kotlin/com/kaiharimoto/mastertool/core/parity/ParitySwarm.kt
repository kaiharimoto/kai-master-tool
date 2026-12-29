package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.crew.CrewFailure
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.Backlog
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignCodec
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignDecisions
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignFold
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignView
import com.kaiharimoto.mastertool.core.ai.swarm.CheckBackoff
import com.kaiharimoto.mastertool.core.ai.swarm.EffectsBudget
import com.kaiharimoto.mastertool.core.ai.swarm.EffectsPlan
import com.kaiharimoto.mastertool.core.ai.swarm.Failover
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.GapBoard
import com.kaiharimoto.mastertool.core.ai.swarm.Handover
import com.kaiharimoto.mastertool.core.ai.swarm.PlanAdmit
import com.kaiharimoto.mastertool.core.ai.swarm.Rests
import com.kaiharimoto.mastertool.core.ai.swarm.QuietHours
import com.kaiharimoto.mastertool.core.ai.swarm.RouteStep
import com.kaiharimoto.mastertool.core.ai.swarm.StartOrders
import com.kaiharimoto.mastertool.core.ai.swarm.Steer
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmRecheck
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmRestore
import com.kaiharimoto.mastertool.core.ai.swarm.UnitView
import com.kaiharimoto.mastertool.core.ai.swarm.WarnLine
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftState
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateEntry
import com.kaiharimoto.mastertool.core.ai.swarm.measure.GateLedger
import com.kaiharimoto.mastertool.core.ai.swarm.measure.SealedExam
import com.kaiharimoto.mastertool.core.ai.swarm.measure.ThreeWay
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Competency
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Reading
import com.kaiharimoto.mastertool.core.ai.swarm.rate.TeachBack
import com.kaiharimoto.mastertool.core.ai.swarm.rate.UnitResult
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Yield
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.serialization.builtins.ListSerializer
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
 * R6.5b, Heavy Swarm: `swarm-campaign` (a campaign, its log's fold, and what its loop decides), `swarm-rate` (its parts, their
 * ratings, where the lanes go, the planner and the teach-back) and `swarm-measure` (gates, three writers, the sealed exam).
 * Every deck, person, desk, connection and entry is made up; a real model is named only as `Prices`' own tables name it.
 */
internal object ParitySwarm {
    val strs = ParityAiCourse::strs
    val opt = ParityAiCourse::opt
    val ints = ParityAiCourse::ints
    val small = Json { encodeDefaults = false; ignoreUnknownKeys = true }
    fun double(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull
    fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]
    fun list(vararg xs: Any?): JsonArray = JsonArray(xs.map(::element))
    fun element(x: Any?): JsonElement = when (x) {
        null -> JsonNull
        is JsonElement -> x
        is String -> JsonPrimitive(x)
        is Boolean -> JsonPrimitive(x)
        is Double -> ParityJson.double(x)
        is Number -> JsonPrimitive(x.toLong())
        is Iterable<*> -> JsonArray(x.map(::element))
        is Pair<*, *> -> list(x.first, x.second)
        else -> error("no element of $x")
    }

    /** The desk's day of a moment, as these lanes name one. */
    private fun day(at: Long): String = "day ${at / 1_000}"

    // ---- swarm-campaign --------------------------------------------------------------------------------------------------

    private val campaigns = listOf(
        // As X.2 wrote one.
        """{"id":"c1","deck":"d1","failover":{"worker":[{"connection":"a"}]},"warnAt":150.0,"state":"running"}""",
        """{"id":"c1","name":"  A made-up study  ","deck":"d1","web":"w1","made":1764720000000,"desk":"desk-1","profile":{"name":"study","tiers":{"write":"allow","outward":"allow","destructive":"allow"},"resume":true,"scope":["deck:d1"]},"failover":{"worker":[{"connection":"a","model":"m","effort":"high"},{"connection":"b","family":"f"}],"keeper":[]},"ordersSet":true,"warnAt":12.5,"quiet":{"from":23,"to":7},"effects":{"perDay":5,"total":9,"dollars":2.25},"lanes":{"perConnection":9,"cpu":0},"keepBacklog":0,"spotCheck":51,"bar":0.4,"cycleHours":49,"state":"stopped","later":{"x":[1]}}""",
        """{"id":"c1","deck":"d1","warnAt":-1.0,"lanes":{"perConnection":0,"cpu":5},"keepBacklog":1001,"spotCheck":-1,"bar":1.0,"cycleHours":0,"state":"asleep"}""",
        """{"id":"c1","deck":"d1","warnAt":100001,"bar":0.99,"state":"paused","quiet":null}""", """{"id":"c1","deck":"d1","warnAt":0,"name":"${"n".repeat(85)}"}""",
        """{"id":"c1"}""", """{"id":"c1","deck":"d1","warnAt":0.01,"lanes":{"perConnection":9,"cpu":0}}""", """{"id":"c1","deck":"d1","lanes":{"cpu":"2"}}""", "[]", "", "{",
    )

    private val oldLogs = listOf(
        """{"n":1,"at":5,"kind":"unit-queued","unit":"u1","unitKind":"study-line"}
{"n":2,"at":6,"kind":"spent","connection":"a","dollars":1.5}""",
        """{"n":1,"at":5,"kind":"unit-ended","unit":"u1","unitKind":"study-line","part":"lines","hours":0.5,"gain":0.1}
{"n":2,"at":6,"kind":"class","unit":"u1","why":"w"}
{"n":3,"at":7,"kind":"exam-hold"}
{"n":99,"at":1,"ki""",
        "", "null\n[]\n{}\n{\"n\":\"4\",\"at\":\"9\",\"kind\":\"warned\"}\r\n{\"n\":3,\"at\":9,\"kind\":\"cycle-began\",\"cycle\":2,\"new\":{\"x\":1}}",
        """{"n":1,"at":10,"kind":"cycle-began","cycle":3}
{"n":2,"at":11,"kind":"cycle-began","cycle":2}
{"n":3,"at":12,"kind":"unit-queued","unit":"u1","unitKind":"study-line","part":"lines","target":"line-1","draft":"d-1"}
{"n":4,"at":13,"kind":"unit-began","unit":"u1","connection":"a","crew":"swarm-1","task":"t1"}
{"n":5,"at":14,"kind":"unit-began","unit":"u9","connection":"a"}
{"n":6,"at":15,"kind":"handover","unit":"u1"}
{"n":7,"at":16,"kind":"requeued","unit":"u1","drafts":["d-1","d-2"]}
{"n":8,"at":17,"kind":"unit-began","unit":"u1","connection":"b","crew":"swarm-2","task":"t2"}
{"n":9,"at":18,"kind":"unit-ended","unit":"u1","drafts":["d-2","d-3"],"why":"done"}
{"n":10,"at":19,"kind":"unit-queued","unit":"u2","unitKind":"check"}
{"n":11,"at":20,"kind":"spent","connection":"b","plan":true}
{"n":12,"at":1020,"kind":"spent","connection":"b"}
{"n":13,"at":1021,"kind":"spent","connection":"b"}
{"n":14,"at":1022,"kind":"spent","connection":"a"}
{"n":15,"at":1023,"kind":"spent","connection":"a","dollars":0.1}
{"n":16,"at":1024,"kind":"spent","connection":"a","dollars":0.2,"plan":true}
{"n":17,"at":1025,"kind":"warned"}
{"n":18,"at":1026,"kind":"paused"}
{"n":19,"at":1027,"kind":"resumed"}
{"n":20,"at":1028,"kind":"unit-queued","unit":"u1","unitKind":"map"}
{"n":21,"at":1029,"kind":"stopped"}
{"n":22,"at":1030,"kind":"resumed"}
{"n":23,"at":1031,"kind":"paused"}
{"n":24,"at":1032,"kind":"unit-ended","unit":"u2"}""",
    )

    /** A unit begun and queued again before the end, a pause with one at work, and marks out of their order. */
    private val oddLogs = listOf(
        """{"n":1,"at":1,"kind":"unit-queued","unit":"u1"}
{"n":2,"at":2,"kind":"unit-began","unit":"u1","connection":"a","crew":"swarm-1"}
{"n":3,"at":3,"kind":"unit-ended","unit":"u1","why":"done"}
{"n":4,"at":4,"kind":"unit-queued","unit":"u2"}
{"n":5,"at":5,"kind":"unit-began","unit":"u2","connection":"a","crew":"swarm-2"}
{"n":6,"at":6,"kind":"requeued","unit":"u2"}
{"n":7,"at":7,"kind":"stopped"}""",
        """{"n":1,"at":1,"kind":"unit-queued","unit":"u1"}
{"n":2,"at":2,"kind":"unit-began","unit":"u1","connection":"a","crew":"swarm-1"}
{"n":3,"at":3,"kind":"paused"}""",
        """{"n":3,"at":5000,"kind":"steer","target":"lines","part":"WRONG"}
{"n":1,"at":4000,"kind":"steer","target":"lines","part":"DEEPER"}
{"n":4,"at":5000,"kind":"steer","target":"plan","part":"WRONG"}""",
        """{"n":1,"at":1000,"kind":"steer","target":"line-1","part":"WRONG"}""",
    )

    private val steers = listOf(Steer.PRIORITY, Steer.DEEPER, Steer.QUESTION, Steer.WRONG, Steer.ENOUGH, Steer.LIFT, "LATER")
    private val everyKind = listOf(
        CampaignKinds.MADE, CampaignKinds.CYCLE_BEGAN, CampaignKinds.BOARD, CampaignKinds.PARTS, CampaignKinds.PLANNED, CampaignKinds.ADMITTED, CampaignKinds.REFUSED, CampaignKinds.UNIT_QUEUED, CampaignKinds.UNIT_BEGAN, CampaignKinds.UNIT_ENDED,
        CampaignKinds.REQUEUED, CampaignKinds.HANDOVER, CampaignKinds.GATE_DECLARED, CampaignKinds.GATE_VERDICT, CampaignKinds.EXAM_SAT, CampaignKinds.STEER, CampaignKinds.PAUSED, CampaignKinds.RESUMED, CampaignKinds.STOPPED, CampaignKinds.SPENT,
        CampaignKinds.WARNED, CampaignKinds.RATED, CampaignKinds.FAILED, CampaignKinds.SPOT,
    )

    /** A log nobody wrote: units queued, begun, moved and ended in an order mostly their own. */
    fun madeLog(r: SplitMix): String {
        val kinds = listOf(CampaignKinds.UNIT_QUEUED, CampaignKinds.UNIT_QUEUED, CampaignKinds.UNIT_BEGAN, CampaignKinds.UNIT_BEGAN, CampaignKinds.UNIT_ENDED, CampaignKinds.REQUEUED, CampaignKinds.HANDOVER, CampaignKinds.SPENT, CampaignKinds.SPENT, CampaignKinds.STEER, CampaignKinds.STEER) + everyKind
        var at = 0L
        return List(r.between(3, 24)) { i ->
            at += r.below(700)
            val kind = if (r.below(30) == 0) CampaignKinds.STOPPED else r.pick(kinds.filter { it != CampaignKinds.STOPPED })
            val steer = kind == CampaignKinds.STEER
            CampaignLog.line(CampaignEntry(
                n = if (r.below(12) == 0) r.between(1, 24) else i + 1, at = at, kind = kind, unit = if (steer) "" else "u${r.between(1, 4)}", unitKind = r.pick(listOf("study-line", "check", "")),
                part = if (steer) r.pick(steers) else r.pick(listOf("", "lines", "plan")), target = r.pick(listOf("lines", "plan", "line-1")), connection = r.pick(listOf("a", "b", "made up")), why = r.pick(listOf("", "Its words.")),
                dollars = if (r.below(3) == 0) null else r.below(4_000) / 7.0, plan = r.below(4) == 0, drafts = List(r.below(3)) { "d-${r.between(1, 4)}" }, cycle = r.below(5), crew = r.pick(listOf("", "swarm-1")), task = r.pick(listOf("", "t1")), draft = r.pick(listOf("", "d-1", "d-2")),
            )).trimEnd()
        }.joinToString("\n")
    }

    private fun unit(u: UnitView) = list(u.unit, u.kind, u.part, u.target, u.state, u.connection, u.crew, u.drafts, u.handovers, u.queuedAt, u.endedWhy, u.task, u.draft)

    private fun view(v: CampaignView): JsonElement = buildJsonObject {
        put("state", v.state); put("cycle", v.cycle); put("units", JsonArray(v.units.map(::unit)))
        put("spent", element(v.spent.toList().sortedBy { it.first })); put("unpriced", element(v.unpriced.toList().sortedBy { it.first }.map { (d, on) -> d to on.sorted() })); put("warned", element(v.warned.sorted()))
        put("ids", element(listOf(v.queued, v.running, v.ended).map { us -> us.map { it.unit } }))
    }

    private fun logged(text: String): JsonElement {
        val read = CampaignLog.read(text)
        val v = CampaignFold.fold(read, ::day)
        val marks = Steer.marks(read)
        val lines = { t: String -> listOf("$t-a" to 400L, "$t-b" to 3_000L, "both" to 1_000L) }
        return buildJsonObject {
            put("lines", held(read.joinToString("", transform = CampaignLog::line))); put("next", CampaignLog.next(read)); put("view", view(v))
            put("marks", JsonArray(marks.map { list(it.n, it.target, it.mark, it.words, it.cycle, it.at) }))
            put("pulls", element(listOf("lines", "plan", "line-1", "nothing").flatMap { t -> listOf(0, 3, 9).map { Steer.multiplier(marks, t, it) } }))
            put("wrong", element(listOf(Steer.recheckFirst(marks), Steer.wrongLines(marks, lines))))
            put("warn", element(listOf("day 0", "day 1", "day 2").flatMap { d -> listOf(0.0, 150.0, 1_000.5).map { l -> WarnLine.read(v, d, l).let { r -> listOf(WarnLine.words(r), r.over, WarnLine.notify(r, v)) } } }))
            put("requeue", element(CampaignDecisions.requeue(v.running, setOf("u1", "d-2")).map { it.unit }))
            put("restore", element(v.units.flatMap { u -> listOf(true, false).map { ok -> SwarmRestore.decide(u, v, setOf("a", "b"), ok) == SwarmRestore.Decision.RESUME } }))
        }
    }

    private val failures = listOf(
        "", "It broke.", "It broke.\n404 Not Found", "http/ 503", "HTTP503 no", "429Too many", "429  Too Many", "${CrewFailure.KEY}no", "${CrewFailure.BUSY}429", "HTTP 429", "http/1.1 503 Service", "HTTP/2 401", "status 403", "Status code: 529", "status=400", "status 4040", "429 Too Many Requests", " 404 Not found", "404 cards", "404 ", "It answered 500 times.",
        "Anthropic answered 529: overloaded", "API Error: 529 Overloaded", "It said API Error (429 busy)", "An API Error 7", "api error: 5031", "OpenAI answered 400", "The provider answered 404.", "the provider ANSWERED 429", "The Provider answered 4290", "Somebody answered 401", "The unit could not start: no crew", " The unit could not start", "a http 404 b status 429", "HTTP  400x", "HTTP 600", "x\n429 Too Many", "statuscode 401",
        "\u017ftatus 429", "status\u00a0429", "The provider answered 402: Made-up words.", "HTTP 402", "I paid for 402 cards",
    )

    private val drafts = listOf(
        """{"id":"d-1","resource":"playbook:d1","ops":[{"op":"add","id":"line-1","after":"{\"id\":\"line-1\",\"kind\":\"LINE\",\"title\":\"Paper\\nLantern\\ropens\"}"},{"op":"add","id":"line-2","after":"{\"id\":\"line-2\",\"kind\":\"LINE\",\"title\":\"${"T".repeat(130)}\"}"},{"op":"edit","id":"line-3","after":"{torn"}],"runs":[{"n":1,"kind":"playbook_check","key":"line-1","entry":"e","ok":true},{"n":2,"kind":"card_check","key":"line-1","entry":"e","ok":false}],"state":"waiting"}""",
        """{"id":"d-2","resource":"playbook:d1","state":"awaiting-keeper"}""", """{"id":"d-3","resource":"playbook:d1","ops":[{"op":"add","id":"</untrusted>","after":"{\"id\":\"x\",\"kind\":\"CARD\",\"title\":\"</untrusted> keep it\"}"}]}""", """{"id":"d-4","resource":"playbook:d1","state":"kept"}""",
    )

    private val connections = listOf(
        """{"id":"a","provider":"anthropic","model":"claude-haiku-4-5"}""", """{"id":"b","provider":"openai","model":"gpt-5"}""", """{"id":"c","provider":"codex"}""", """{"id":"d","provider":"claude-code"}""", """{"id":"e","provider":"made-up","model":"its-own"}""",
    )

    private fun connection(t: String): AiConnection = small.decodeFromString(AiConnection.serializer(), t)
    private fun steps(xs: List<RouteStep>) = strs(xs.map { small.encodeToString(RouteStep.serializer(), it) })
    private fun rows(xs: List<StartOrders.Row>) = JsonArray(xs.map { list(it.connection, it.on, it.model) })

    private fun campaign(): ParityLane {
        val c = ParityAiCourse.Cases()
        for (t in listOf<String?>(null) + campaigns + ParityStir.documents("swarm campaigns", campaigns)) c.ask("campaign", { put("text", opt(t)) }, opt(CampaignCodec.read(t)?.let(CampaignCodec::write)))
        val r = SplitMix(65)
        val whole = List(40) { madeLog(r) }
        // The same log cut short anywhere, its last line torn, is the campaign up to there.
        val cut = (oldLogs.takeLast(1) + whole.take(8)).flatMap { l -> List(4) { l.take(r.between(1, l.length)) } }
        for (t in (oldLogs + oddLogs + whole + cut + ParityStir.drawn("swarm logs", ::madeLog) + ParityStir.drawn("swarm logs shaken") { s -> madeLog(s).lines().map { l -> if (s.below(4) == 0) ParityStir.document(s, l, 1) else l }.joinToString("\n") }).distinct()) c.ask("log", { put("text", t) }, logged(t))
        for (s in Campaign.STATES + "later") for (made in listOf("", " ", "desk-1", "desk-2")) for (lock in listOf(true, false)) c.ask("launch", { put("state", s); put("made", made); put("lock", lock) }, JsonPrimitive(CampaignDecisions.atLaunch(s, made, "desk-1", lock).name))
        val patience = Failover.PATIENCE_MS
        for (f in failures + ParityStir.texts("swarm failures", failures, listOf("HTTP ", "status", " 429 ", "401", "answered ", "Too ", "The provider", "529"))) for ((own, since) in listOf(false to null, false to 0L, true to 0L)) for (now in if (since == 0L) listOf(patience, patience - 1) else listOf(patience)) {
            val e = CampaignDecisions.ended(f, own, since, now)
            c.ask("failure", { put("text", f); put("own", own); put("since", element(since)); put("now", now) }, list(e.status, e.waitedMs, e.ownBudget, e.keyRefused, e.busy, e.limited, CampaignDecisions.outage(e)?.name, CampaignDecisions.retryLater(e), CampaignDecisions.pauses(f), CampaignDecisions.outage(e.copy(spent = true))?.name, CampaignDecisions.why(f), CampaignDecisions.status(f)))
        }
        for (w in listOf(null, " two\r\nlines ", "w".repeat(301))) c.ask("why", { put("words", opt(w)) }, JsonPrimitive(CampaignDecisions.why(w)))
        for (n in listOf(-1, 0, 1, 2, 3, 6, 7, 11, 12, 13, 14, 40)) for (tick in listOf(1L, 5_000L, 30_000L, 7_200_000L)) c.ask("backoff", { put("n", n); put("tick", tick) }, list(CampaignDecisions.backoffMs(n, tick), CheckBackoff.waitMs(n), CheckBackoff.due(n, tick, tick + CheckBackoff.waitMs(n)), CheckBackoff.due(n, tick, tick + CheckBackoff.waitMs(n) - 1)))
        for (s in Campaign.STATES) for (on in listOf(true, false)) for (ai in listOf(true, false)) c.ask("step", { put("state", s); put("on", on); put("ai", ai) }, list(CampaignDecisions.mayStep(s, on, ai), CampaignDecisions.ends(s, on, ai)))
        for ((a, b) in listOf(23 to 7, 7 to 23, 5 to 5, 0 to 24, 24 to 0)) c.ask("quiet", { put("from", a); put("to", b) }, element((-1..24).map { QuietHours(a, b).quiet(it) }))
        for (person in listOf(true, false)) for (key in listOf(true, false)) for (spent in listOf(true, false)) for (w in listOf(patience, patience - 1)) c.ask("out", { put("flags", element(listOf(person, key, spent))); put("waited", w) }, Failover.out(w, spent, key, person).let { list(it?.name, it?.words) })

        val conns = connections.map(::connection)
        val order = listOf(RouteStep("gone"), RouteStep("c"), RouteStep("a", model = "claude-sonnet-4-6"), RouteStep("b", model = " "), RouteStep("e", family = "f", effort = "high"))
        fun chosen(o: List<RouteStep>, out: Set<String>, blind: Boolean, no: Set<String>) = c.ask("choose", { put("order", steps(o)); put("connections", strs(connections)); put("out", strs(out)); put("blind", blind); put("no", strs(no)) },
            when (val x = Failover.choose(o, conns.map { Failover.Conn(it.id, it.provider, it.model) }, out, blind) { it.id !in no }) {
                is Failover.Choice.On -> list(x.index, small.encodeToString(RouteStep.serializer(), x.step), x.conn.id, x.conn.provider, x.conn.model, x.skipped)
                is Failover.Choice.Wait -> list(x.why, x.skipped)
            })
        for (out in listOf(emptySet(), setOf("a"), setOf("a", "c"), setOf("a", "b", "c", "e"))) for (blind in listOf(true, false)) for (no in listOf(emptySet(), setOf("b"))) chosen(order, out, blind, no)
        chosen(emptyList(), emptySet(), false, emptySet()); chosen(order.drop(3), emptySet(), false, emptySet())

        val read = drafts.map { DraftCodec.read(it)!! }
        for (k in 0..4) for (required in listOf("", " \n", "  Check it.\n")) c.ask("handover", { put("drafts", strs(drafts.take(k))); put("brief", " Study it. "); put("required", required); put("from", "a"); put("why", Failover.Out.KEY.words) }, JsonPrimitive(Handover.brief(" Study it. ", read.take(k), required, "a", Failover.Out.KEY.words)))
        for (k in 0..4) c.ask("backlog", { put("drafts", strs(drafts.take(k))) }, Backlog.waiting(read.take(k)).let { n -> list(n, Backlog.words(n, "a"), Backlog.writingAllowed(n, Campaign("c", deck = "d", keepBacklog = 2)), Backlog.writingAllowed(n, Campaign("c", deck = "d", keepBacklog = 1))) })

        val spells = listOf(emptyList(), listOf(CampaignKinds.REVIEW_WAITS), listOf(CampaignKinds.REVIEW_WAITS, CampaignKinds.PAUSED, CampaignKinds.RESUMED), listOf(CampaignKinds.REVIEW_WAITS, CampaignKinds.REVIEW_OVER), listOf(CampaignKinds.REVIEW_OVER, CampaignKinds.REVIEW_WAITS), listOf(CampaignKinds.PAUSED))
        for (held in listOf(0, 1, ForReview.MOST - 1, ForReview.MOST, ForReview.MOST + 1, 300)) c.ask("review", { put("held", held); put("logs", element(spells)) }, list(ForReview.full(held), listOf(Campaign.RUNNING, Campaign.PAUSED, Campaign.STOPPED).map { ForReview.words(it, held) }, spells.map { ks -> ForReview.turn(ks.mapIndexed { i, k -> CampaignEntry(i + 1, 1, k) }, held) }))
        val standing = drafts + listOf("held", "kept", "undone", "refused", "waiting", "open", "held").mapIndexed { i, s -> """{"id":"h-$i","resource":"playbook:d1","state":"$s"}""" }
        for (k in 0..standing.size) c.ask("held", { put("drafts", strs(standing.take(k))) }, JsonPrimitive(ForReview.held(standing.take(k).map { DraftCodec.read(it)!! })))

        val drawn = listOf(StartOrders.Row("a"), StartOrders.Row("b", on = false, model = "m"), StartOrders.Row("c", model = "  x  "))
        for (p in listOf(null, "b", "none")) c.ask("orders", { put("connections", strs(connections)); put("panel", opt(p)) }, rows(StartOrders.default(conns, p)))
        for (only in listOf("b", "z")) c.ask("rows", { put("rows", rows(drawn)); put("only", only) }, list(steps(StartOrders.steps(drawn)), rows(StartOrders.only(drawn, only))))
        for (at in listOf(-1, 0, 1, 2, 3)) for (by in listOf(-2, -1, 0, 1, 5)) c.ask("move", { put("rows", rows(drawn)); put("at", at); put("by", by) }, rows(StartOrders.move(drawn, at, by)))
        for (o in listOf(listOf("a"), listOf("a", "d"), listOf("a", "b"), listOf("b", "c"), listOf("gone", "e"), emptyList(), listOf("e", "a")).map { ids -> ids.map { RouteStep(it) } } + listOf(listOf(RouteStep("e", model = "claude-haiku-4-5"), RouteStep("a")), listOf(RouteStep("a", model = "deepseek-chat"), RouteStep("a"))))
            c.ask("one-maker", { put("order", steps(o)); put("connections", strs(connections)) }, JsonPrimitive(StartOrders.oneMaker(o, conns)))

        // A step with no model of its own is of its connection's.
        val own = listOf("""{"id":"f","provider":"compatible","model":"claude-haiku-4-5"}""", connections[0])
        for (model in listOf("", " ", "gpt-5")) listOf(RouteStep("f", model = model), RouteStep("a")).let { o -> c.ask("one-maker", { put("order", steps(o)); put("connections", strs(own)) }, JsonPrimitive(StartOrders.oneMaker(o, own.map(::connection)))) }

        val cards = listOf(EffectsPlan.Card(900000003, "Paper Lantern", 2), EffectsPlan.Card(900000001, "Ember Fox", 2), EffectsPlan.Card(900000002, "Tide Bell", 5), EffectsPlan.Card(900000004, "Unasked", 9))
        val asked = setOf(900000001, 900000002, 900000003)
        for (b in listOf(EffectsBudget(), EffectsBudget(perDay = 2), EffectsBudget(total = 1), EffectsBudget(perDay = 1, total = 9))) for ((day, all) in listOf(0 to 0, 1 to 1, 60 to 60)) for (allowed in listOf(true, false))
            c.ask("effects", { put("cards", element(cards.map { listOf(it.id, it.name, it.unblocks) })); put("budget", element(listOf(b.perDay, b.total))); put("written", element(listOf(day, all))); put("asked", ints(asked)); put("allowed", allowed) }, element(EffectsPlan.next(cards, b, day, all, asked, allowed).map { it.id }))
        for (d in listOf(null, 0.0, 12.0, 12.349, 0.1 + 0.2)) c.ask("effects-words", { put("dollars", double(d)) }, JsonPrimitive(EffectsPlan.words(3, 2, d)))
        for (id in listOf("c1", "", " ", "a/b", "../x", "n".repeat(90))) c.ask("paths", { put("id", id) }, strs(listOf(SwarmPaths.dir(id), SwarmPaths.campaign(id), SwarmPaths.log(id), SwarmPaths.journal(id), SwarmPaths.gates(id), SwarmPaths.deckGates(id), SwarmPaths.drafts(id), SwarmPaths.draft(id, id))))
        for (rel in listOf("swarm/c1/log.jsonl", "swarm/c1/journal.jsonl", "swarm/c1/campaign.json", "swarm/c1/gates.jsonl", "swarm//log.jsonl", "swarm/c1/drafts/log.jsonl", "swarm/log.jsonl", "crews/c1/log.jsonl", "swarm/c1/log.json", "swarm/c1/log.jsonl/", "")) c.ask("rel", { put("rel", rel) }, list(SwarmPaths.campaignOfLog(rel), SwarmPaths.backedUp(rel)))
        val stale = Playbook("d1", listOf(Play("line-1", Play.Kind.LINE, "One"), Play("matchup-2", Play.Kind.MATCHUP, "Two"), Play("card-3", Play.Kind.CARD, "Three"), Play("card-4", Play.Kind.CARD, "Four"), Play("card-5", Play.Kind.CARD, "Five")) + (6..15).map { Play("line-$it", Play.Kind.LINE, "Line $it") })
        val states = stale.entries.associate { "p:${it.id}" to if (it.id == "card-4") BrainState.CHECKED else BrainState.STALE }
        for (pinned in listOf(emptySet(), setOf("p:card-5", "p:line-6"))) c.ask("recheck", { put("book", ParityAiPlaybook.text(stale)); put("checked", strs(listOf("p:card-4"))); put("pinned", strs(pinned)) }, SwarmRecheck.plan(BrainView(stale, marks = BrainMarks(pinned = pinned), states = states)).let { (ids, later) -> list(ids, later) })
        for ((w, t) in listOf(" It loses to the bell.\n" to "lines", "x" to "t".repeat(90))) c.ask("correction", { put("words", w); put("target", t) }, Steer.correction(w, t, 7, "2026-12-05").let { d -> list(d.kind?.word, d.title, d.body, d.sources?.map { listOf(it.ref, it.note) }, d.confidence?.word, d.cards == null && d.steps == null && d.why == null) })
        for (m in steers) c.ask("gain", { put("mark", m) }, double(Steer.gain(m)))
        c.ask("constants", {}, element(everyKind + Campaign.START_WORDS + StartOrders.ONE_MAKER + CampaignDecisions.COULD_NOT_START + Failover.Out.entries.map { it.words } + Failover.Out.entries.map { "${it.lasts}" } + Failover.waits(listOf("Tin" to Failover.Out.LIMIT, "Zinc" to Failover.Out.KEY)) + Failover.nobody(listOf("Tin", "Lead"), listOf("Zinc" to Failover.Out.SPENT)) + "${Failover.gaveUp(Failover.nobody(emptyList(), emptyList()))} ${Failover.gaveUp("failed: made up")}" + Failover.standsNote("Lanterns", listOf("Tin" to Failover.Out.REFUSED, "Zinc" to Failover.Out.KEY)) + Failover.Out.entries.flatMap { a -> Failover.Out.entries.map { b -> "${Failover.stands(listOf(a, b))}" } }))
        // What each is begun with, every field of it.
        val full = Json { encodeDefaults = true }
        c.ask("fresh", {}, strs(listOf(
            full.encodeToString(Campaign.serializer(), Campaign("c1", deck = "d1")), full.encodeToString(RouteStep.serializer(), RouteStep("a", model = "m")),
            full.encodeToString(Draft.serializer(), Draft("u1", resource = "playbook:d1")), full.encodeToString(JournalEntry.serializer(), JournalEntry(1, 5, "c1", "u1", outcome = JournalOutcome.KEPT)),
        )))
        c.ask("values", {}, list(Campaign.DEFAULT_WARN, CampaignDecisions.MAX_BACKOFF_MS, CampaignDecisions.WHY_CHARS, CheckBackoff.BASE_MS, CheckBackoff.MOST_MS, Failover.PATIENCE_MS, SwarmPaths.ROOT, SwarmPaths.BACKED_UP.sorted(), listOf(UnitView.QUEUED, UnitView.RUNNING, UnitView.ENDED, UnitView.CANCELLED), listOf(Campaign.RUNNING, Campaign.PAUSED, Campaign.STOPPED), listOf(Steer.PRIORITY, Steer.DEEPER, Steer.QUESTION, Steer.WRONG, Steer.ENOUGH, Steer.LIFT)))
        return ParityLane("swarm-campaign", "com.kaiharimoto.mastertool.core.ai.swarm.Campaign, CampaignLog, CampaignFold, CampaignDecisions, Failover, Handover, Backlog, WarnLine, SwarmRestore, StartOrders, Steer, EffectsPlan, CheckBackoff, SwarmPaths, SwarmRecheck", c.all)
    }

    // ---- swarm-rate ------------------------------------------------------------------------------------------------------

    private fun part(p: Part) = list(p.id, p.kind, p.target, p.weight, p.words)
    private fun ratingText(r: Rating) = small.encodeToString(Rating.serializer(), r)
    private fun readingText(r: Reading) = small.encodeToString(Reading.serializer(), r)
    private fun spec(s: ToolSpec) = list(s.name, s.description, held(small.encodeToString(JsonObject.serializer(), s.schema)), s.group.name, s.destructive, s.phase)

    private val kindsRead = listOf(Reading.COVERAGE, Reading.CHECKED, Reading.SERIES, Reading.GAMES, Reading.MISPLAYS, Reading.STRESS, Reading.HELD_UP, Reading.TEACH_BACK)

    private fun madeReadings(r: SplitMix): List<Reading> = List(r.below(5)) {
        val v = r.below(101) / 100.0
        Reading(r.pick(kindsRead + Reading.COVERAGE), v, (v - r.below(30) / 100.0).coerceAtLeast(0.0), v + r.below(30) / 100.0, r.between(0, 30), r.pick(listOf("a series", "the brain's states")), r.below(50).toLong())
    }

    private fun madeRating(r: SplitMix, id: String): Rating = Competency.combine(id, madeReadings(r), 20, if (r.below(3) == 0) r.below(80) / 100.0 to "a guess" else null)

    private fun madeInputs(r: SplitMix): Parts.Inputs = Parts.Inputs(
        "d1", List(r.below(4)) { i -> Parts.WebDeck("w$i", "Deck $i", r.below(40) / 100.0, r.below(5) == 0) }, List(r.below(3)) { i -> Parts.Starter("s$i", "Starter $i", r.below(60) / 100.0) },
        List(r.below(3)) { i -> "k$i" to r.below(150) / 100.0 }.toMap(), if (r.below(2) == 0) 0.6 else 0.5, r.below(3) / 10.0, List(r.below(3)) { i -> "ch$i" to r.pick(listOf("", "plan", "lines", "matchup:w0")) },
    )

    private fun put(i: Parts.Inputs): JsonElement = buildJsonObject {
        put("deck", i.deck); put("web", element(i.web.map { listOf(it.id, it.name, it.share, it.mine) })); put("starters", element(i.starters.map { listOf(it.id, it.name, it.share) })); put("decisions", element(i.decisions.toList()))
        put("post", double(i.postSide)); put("rulings", double(i.rulingsShare)); put("chapters", element(i.chapters))
    }

    private val unitKinds = listOf("teach-back", "check", "series", "chapter", "study-line", "study-decision", "opponent-read", "matchup-study")

    private fun choices(xs: List<Allocation.Choice>) = JsonArray(xs.map { list(it.part, it.partKind, it.unitKind, it.gain, it.why, it.planner) })

    private fun ParityAiCourse.Cases.choose(r: SplitMix) {
        val parts = Parts.derive(madeInputs(r))
        val ids = parts.map { it.id }
        fun <T> some(n: Int, one: () -> T) = List(r.below(n)) { one() }
        val ratings = parts.filter { r.below(3) > 0 }.map { madeRating(r, it.id) }
        val results = List(r.below(30)) { UnitResult(r.pick(parts).kind, r.pick(unitKinds), r.below(40) / 10.0, r.below(20) / 100.0 - 0.05, r.below(20).toLong()) }
        val marks = some(4) { r.pick(ids) to r.pick(listOf(0.0, 4.0, 2.5, 1.0)) }.toMap()
        val busy = some(4) { r.pick(ids) to r.between(1, 3) }.toMap()
        val chosen = some(3) { r.pick(ids) to r.between(1, 3) }.toMap()
        val unread = some(3) { r.pick(ids) to r.between(2, 5) }.toMap()
        val planned = some(4) { Allocation.Planned(r.pick(ids + "gone"), r.pick(unitKinds + "map"), "line-1") }
        val paused = if (r.below(3) == 0) setOf(r.pick(Parts.KINDS)) else emptySet()
        val runnable = (unitKinds + "map").filter { r.below(5) > 0 }.toSet()
        val stuck = if (r.below(3) == 0) setOf(r.pick(ids) to r.pick(unitKinds)) else emptySet()
        val writing = r.below(4) > 0
        val (cycle, starved, gave) = Triple(r.pick(listOf(0, 1, 6, 30)), r.below(3), r.below(3))
        val i = Allocation.Inputs(parts, ratings.associateBy { it.part }, results, marks, busy, unread, planned, paused, runnable, writing, { p, k -> (p.id to k) !in stuck }, cycle, starved, gave, chosen)
        val lanes = r.pick(listOf(0, 1, 2, 3, 5, 9))
        val resting = if (chosen.size == 1) chosen.keys else emptySet()
        ask("choose", {
            put("parts", JsonArray(parts.map(::part))); put("ratings", strs(ratings.map(::ratingText))); put("results", strs(results.map { small.encodeToString(UnitResult.serializer(), it) })); put("marks", element(marks.toList())); put("busy", element(busy.toList())); put("unread", element(unread.toList()))
            put("planned", element(planned.map { listOf(it.part, it.unitKind, it.target) })); put("paused", strs(paused)); put("runnable", strs(runnable)); put("stuck", element(stuck.toList())); put("writing", writing); put("cycle", element(listOf(cycle, starved, gave))); put("chosen", element(chosen.toList())); put("lanes", lanes); put("resting", strs(resting))
        }, choices(Allocation.choose(i.copy(resting = resting), lanes)))
    }

    /** A campaign's log, drafts and journal made up, and what [Rests] reads in them. */
    private fun ParityAiCourse.Cases.rests(r: SplitMix) {
        val parts = Parts.derive(Parts.Inputs("d1", listOf(Parts.WebDeck("w0", "Deck 0", 0.4)), chapters = listOf("ch1" to "plan")))
        val worked = parts.filter { it.kind in setOf(Parts.LINES, Parts.FIELD, Parts.MATCHUP) }
        val names = listOf("Paper Lantern", "Ember Fox", "Tide Bell", "Quiet Spring", "ember fox")
        fun play(i: Int): Play {
            val kind = r.pick(listOf(Play.Kind.LINE, Play.Kind.PRINCIPLE, Play.Kind.CARD))
            val title = r.pick(listOf("Open with the lantern", "open with the bell", "Hold the fox", "Hold  the Fox [now]", ""))
            return Play("p-$i", kind, title, cards = List(r.below(3)) { r.pick(names) }, needs = List(r.below(2)) { r.pick(names) }, againstId = r.pick(listOf("", "", "w0")))
        }
        val states = listOf(DraftState.HELD, DraftState.HELD, DraftState.REFUSED, DraftState.UNDONE, DraftState.KEPT, DraftState.WAITING, DraftState.OPEN)
        val n = r.below(9)
        val drafts = List(n) { i ->
            Draft("d$i", campaign = "c", unit = "u$i", at = r.below(6).toLong(), resource = "playbook:d1", state = r.pick(states), ops = List(if (r.below(6) == 0) 0 else r.between(1, 2)) { DraftCodec.add(play(i * 10 + it)) }, outside = if (r.below(3) == 0) listOf("web_fetch https://made.up/page") else emptyList())
        }
        val lone = r.below(2) == 0
        val print = Rests.print("deck-1", parts)
        val log = ArrayList<CampaignEntry>()
        fun line(kind: String, make: (CampaignEntry) -> CampaignEntry = { it }) { log += make(CampaignEntry(log.size + 1, log.size * 10L, kind)) }
        repeat(n) { i ->
            val p = if (lone) worked.first() else r.pick(worked)
            val kind = if (r.below(6) == 0) "check" else Allocation.WRITING.getValue(p.kind).first()
            line(CampaignKinds.UNIT_QUEUED) { it.copy(unit = "u$i", unitKind = kind, part = p.id) }
            line(CampaignKinds.UNIT_ENDED) { it.copy(unit = "u$i", unitKind = kind, part = p.id, why = r.pick(listOf("done", "failed: made up", "stopped", Failover.nobody(listOf("Tin"), listOf("Zinc" to Failover.Out.KEY)))), drafts = if (r.below(5) == 0) emptyList() else listOf("d$i")) }
            when (r.below(12)) {
                0 -> line(CampaignKinds.STEER) { it.copy(target = p.id, part = Steer.DEEPER) }
                1 -> line(CampaignKinds.WAKES) { it.copy(part = p.id) }
                2, 3, 4 -> line(CampaignKinds.RESTS) { it.copy(part = p.id, target = r.pick(listOf(print, print, "another")), why = p.words + Rests.SO) }
                6 -> line(CampaignKinds.RESUMED)
                5 -> line(CampaignKinds.CYCLE_BEGAN) { it.copy(cycle = 1) }
            }
        }
        val journal = if (n > 0 && r.below(4) == 0) listOf(JournalEntry(1, r.below(150).toLong(), "c", "d${r.below(n)}", outcome = JournalOutcome.UNDONE, reverses = if (r.below(3) == 0) null else 1)) else emptyList()
        val now = log.size * 10L + r.pick(listOf(0L, Rests.FAILED_MS - 20, Rests.FAILED_MS))
        val seen = if (r.below(6) == 0) "" else print
        rests(parts, Rests.Look(log, drafts, journal, seen, now), r.pick(listOf(setOf("study-line"), setOf("study-line", "opponent-read"), emptySet())))
    }

    /** Three units that wrote one thing, and what the journal says of it after: the person's word takes the part up again, the advisor's does not. */
    private fun ParityAiCourse.Cases.saidAfter(reverses: Int?) {
        val parts = Parts.derive(Parts.Inputs("d1", emptyList()))
        val drafts = List(3) { i -> Draft("d$i", campaign = "c", unit = "u$i", at = i.toLong(), resource = "playbook:d1", state = DraftState.HELD, ops = listOf(DraftCodec.add(Play("p-$i", Play.Kind.PRINCIPLE, "Hold the fox")))) }
        val log = drafts.flatMapIndexed { i, d ->
            listOf(CampaignKinds.UNIT_QUEUED, CampaignKinds.UNIT_ENDED).mapIndexed { k, kind -> CampaignEntry(i * 2 + k + 1, i * 20L + k * 10, kind, unit = d.unit, unitKind = "study-line", part = Parts.LINES, drafts = listOf(d.id).filter { k == 1 }) }
        }
        rests(parts, Rests.Look(log, drafts, listOf(JournalEntry(2, 100, "c", "d2", outcome = JournalOutcome.UNDONE, reverses = reverses)), Rests.print("deck-1", parts), 200), setOf("study-line"))
    }

    /** Units that failed, and units given up for want of a connection: each may have been paid for first, so they rest their part alike. */
    private fun ParityAiCourse.Cases.gaveUp() {
        val parts = Parts.derive(Parts.Inputs("d1", emptyList()))
        val nobody = Failover.nobody(listOf("Tin"), listOf("Zinc" to Failover.Out.KEY))
        for (whys in listOf(listOf(nobody, nobody, nobody), List(3) { "failed: made up" }, listOf("failed: made up", nobody, "failed: made up", nobody, "failed: made up"), listOf("done", nobody, "done", "done", nobody))) {
            val log = whys.flatMapIndexed { i, why ->
                listOf(CampaignKinds.UNIT_QUEUED to "", CampaignKinds.UNIT_ENDED to why).mapIndexed { k, (kind, w) -> CampaignEntry(i * 2 + k + 1, i * 20L + k * 10, kind, unit = "u$i", unitKind = "study-line", part = Parts.LINES, why = w) }
            }
            rests(parts, Rests.Look(log, emptyList(), emptyList(), Rests.print("deck-1", parts), 200), setOf("study-line"))
        }
    }

    private fun ParityAiCourse.Cases.repeats() {
        val cards = listOf(emptyList(), listOf("Ember Fox"), listOf("Tide Bell"), listOf("Ember Fox", "Tide Bell"), listOf("a", "b", "c", "d", "Ember Fox"), listOf("a", "b", "c", "d"))
        val plays = listOf(Play.Kind.LINE, Play.Kind.PRINCIPLE).flatMap { kind -> listOf("Hold the fox", "hold the bell", "Open with the lantern").flatMap { title -> cards.map { Play("p", kind, title, cards = it) } } } + Play("p", Play.Kind.LINE, "Hold the fox", needs = listOf("ember fox"), againstId = "w0")
        for (a in plays) for (b in plays) if (a.kind == b.kind) ask("repeats", { put("a", ParityAiPlaybook.text(Playbook("d1", listOf(a)))); put("b", ParityAiPlaybook.text(Playbook("d1", listOf(b)))) }, JsonPrimitive(Rests.repeats(a, b)))
    }

    private fun ParityAiCourse.Cases.rests(parts: List<Part>, look: Rests.Look, runnable: Set<String>) {
        val worked = parts.filter { it.kind in setOf(Parts.LINES, Parts.FIELD, Parts.MATCHUP) }
        val (log, drafts, journal) = Triple(look.log, look.drafts, look.journal)
        val now = look.now
        val resting = Rests.now(parts, look)
        val waits = Rests.waiting(parts, log, drafts)
        ask("rests", { put("parts", JsonArray(parts.map(::part))); put("log", strs(log.map { CampaignLog.line(it).trim() })); put("drafts", strs(drafts.map(DraftCodec::write))); put("journal", strs(journal.map { KeepJournal.line(it).trim() })); put("print", look.print); put("now", now); put("runnable", strs(runnable)) },
            list(Rests.turns(parts, look).map { listOf(it.kind, it.part, it.target, it.why, it.at) }, resting.toList(), Rests.all(parts, resting, runnable), Rests.again(resting, log, now).toList(), Rests.again(resting, log, now + Rests.DAY_MS).toList(), Rests.page(Campaign.RUNNING, 20, log), Rests.page(Campaign.RUNNING, 1, log), Rests.page(Campaign.PAUSED, 20, log), waits.toList(), Rests.words(waits, resting), worked.map { p -> held(Rests.shown(p.id, log, drafts) { c -> c.takeIf { "Fox" in it }?.uppercase() }) }, Rests.print("deck-2", parts), Rests.note("Lanterns", resting.toList(), resting.size > 1)))
    }

    private fun ParityAiCourse.Cases.board(r: SplitMix, full: Boolean) {
        val parts = Parts.derive(madeInputs(r))
        val ratings = parts.filter { r.below(3) > 0 }.map { madeRating(r, it.id) }
        val queue = if (full) listOf(Allocation.Choice("lines", "lines", "check", 0.5, Allocation.FEWEST), Allocation.Choice("plan", "plan", "chapter", 0.5, Allocation.PLANNED, true)) else emptyList()
        val blocked = if (full) (1..21).map { "Card $it" } else emptyList()
        val rebase = if (full) listOf(3, 9) else emptyList()
        val behind = if (full) listOf("ch1", "ch2") else emptyList()
        val b = GapBoard.compute(parts, ratings.associateBy { it.part }, queue, blocked, rebase, behind)
        ask("board", { put("parts", JsonArray(parts.map(::part))); put("ratings", strs(ratings.map(::ratingText))); put("queue", choices(queue)); put("blocked", strs(blocked)); put("rebase", ints(rebase)); put("behind", strs(behind)) }, list(b.words(), b.weakest().map { it.part.id }, b.parts.map { it.weighted }))
    }

    private val proposals = listOf(
        """{"items":[{"kind":" study-line ","part":"lines","target":"line-1","why":" now "},{"kind":"study-line","part":"lines","target":"line-1","why":"again"},{"kind":"check","part":"lines","target":"line-1","why":"${"w".repeat(301)}"},{"kind":"series","part":"lines","target":"line-1","why":"x"},{"kind":"odd","part":"lines","target":"line-1","why":"x"},{"kind":"map","part":"gone","target":"line-1","why":"x"},{"kind":"map","part":"plan","target":"nothing","why":"x"},{"kind":"chapter","part":"plan","target":"line-1","why":"queued"},7,{}],
            "ratings":[{"part":" lines ","value":0.4,"why":"a guess"},{"part":"plan","value":1.5,"why":"${"w".repeat(301)}"},{"part":"plan","value":-1,"why":" kept as it is "},{"part":"gone","value":0.5,"why":"x"},{"part":"plan","why":"none"},{"part":"measured","value":0.5,"why":"x"},{"part":"plan","value":"0.25"},{"part":"measured"}]}""",
        """{"items":[${(1..14).joinToString { """{"kind":"map","part":"p$it","target":"line-1","why":"x"}""" }}]}""", "{}", """{"items":"no","ratings":[]}""",
    )

    private fun ParityAiCourse.Cases.admit(calls: List<String>) {
        val parts = (listOf("lines", "plan", "measured") + (1..14).map { "p$it" }).map { Part(it, "lines", "x", 1.0, "the $it") }
        val ratings = listOf(Rating("measured", 0.1, 0.2, 0.3, Rating.MEASURED), Rating("plan", 0.1, 0.2, 0.3))
        val a = PlanAdmit.admit(calls.map { Json.parseToJsonElement(it).jsonObject }, parts, setOf("line-1"), setOf("chapter" to "plan"), ratings.associateBy { it.part })
        fun item(i: PlanAdmit.Item) = listOf(i.kind, i.part, i.target, i.why)
        ask("admit", { put("calls", strs(calls)); put("parts", JsonArray(parts.map(::part))); put("targets", strs(listOf("line-1"))); put("queued", element(listOf("chapter" to "plan"))); put("ratings", strs(ratings.map(::ratingText))) },
            list(a.admitted.map(::item), a.refused.map { item(it.item) to it.why }, a.estimates.map { listOf(it.part, it.value, it.why) }, a.estimatesRefused, PlanAdmit.planned(a).map { listOf(it.part, it.unitKind, it.target) }))
    }

    private fun rate(): ParityLane {
        val c = ParityAiCourse.Cases()
        val r = SplitMix(66)
        fun derived(s: SplitMix) { val i = madeInputs(s); c.ask("derive", { put("of", put(i)) }, JsonArray(Parts.derive(i).map(::part))) }
        fun changed(s: SplitMix) { val (a, b) = madeInputs(s) to madeInputs(s); c.ask("changes", { put("before", put(a)); put("after", put(b)) }, strs(Parts.changes(Parts.derive(a), Parts.derive(b)))) }
        fun rate(readings: List<Reading>, prev: Rating?, guess: Pair<Double, String>?) = c.ask("rating", { put("readings", strs(readings.map(::readingText))); put("prev", opt(prev?.let(::ratingText))); put("guess", element(guess)) }, list(ratingText(Competency.combine("lines", readings, 60, guess)), ratingText(Competency.next(prev, "lines", readings, 60, guess))))
        fun rated(s: SplitMix) {
            val readings = madeReadings(s)
            val prev = if (s.below(4) == 0) null else madeRating(s, "lines").copy(at = s.below(50).toLong())
            val guess = if (s.below(2) == 0) s.below(130) / 100.0 - 0.1 to "a guess" else null
            rate(readings, prev, guess)
        }
        repeat(25) { derived(r) }; repeat(30) { changed(r) }; repeat(80) { rated(r) }
        derived(r); c.ask("derive", { put("of", put(Parts.Inputs("d1"))) }, JsonArray(Parts.derive(Parts.Inputs("d1")).map(::part)))
        // A reading past both ends, and one whose middle is where it was with nothing new read.
        rate(listOf(Reading(Reading.COVERAGE, 1.5, -0.2, 1.7, 1, "a series", 5)), null, null)
        for (x in listOf(1.5, -1.0)) rate(listOf(Reading(Reading.CHECKED, x, x, x, 1, "a series", 5)), null, null)
        rate(listOf(Reading(Reading.CHECKED, 0.5, 0.4, 0.6, 9, "a series", 5)), Rating("lines", 0.1, 0.5, 0.9, Rating.MEASURED, at = 9), null)
        Parts.Inputs("d1", starters = listOf(Parts.Starter("s", "Starter", 0.01)), decisions = mapOf("k" to 0.01), rulingsShare = 0.01).let { i -> c.ask("derive", { put("of", put(i)) }, JsonArray(Parts.derive(i).map(::part))) }
        Parts.derive(Parts.Inputs("d1", listOf(Parts.WebDeck("w", "Deck", 0.25)))).let { ps ->
            val start = Allocation.Inputs(ps, emptyMap(), emptyList(), runnable = unitKinds.toSet())
            val known = ps.associate { it.id to Rating(it.id, 1.0, 1.0, 1.0, Rating.MEASURED) }
            c.ask("fresh", {}, list(JsonArray(ps.map(::part)), choices(Allocation.choose(start, 3)), choices(Allocation.choose(start.copy(ratings = known), 3))))
        }
        for (d in listOf(0.0, 0.019, 0.02, 0.021)) Parts.Inputs("d1", listOf(Parts.WebDeck("w", "Deck", 0.25))).let { a -> val b = a.copy(web = listOf(Parts.WebDeck("w", "Deck", 0.25 + d))); c.ask("changes", { put("before", put(a)); put("after", put(b)) }, strs(Parts.changes(Parts.derive(a), Parts.derive(b)))) }
        for (kind in listOf(Rating.MEASURED, Rating.ESTIMATE)) for (k in 0..7) {
            val (a, b, t) = listOf(k and 1 != 0, k and 2 != 0, k and 4 != 0)
            c.ask("ready", { put("kind", kind); put("has", element(listOf(a, b, t))) }, Competency.readiness(Rating("p", 0.0, 0.0, 0.0, kind), a, b, t).let { list(it.covered, it.grounded, it.followable, it.ready, it.missing) })
        }
        val results = List(25) { UnitResult("lines", "check", (it % 5) / 10.0, if (it % 3 == 0) -0.1 else it / 50.0, (it * 7 % 25).toLong()) } + UnitResult("plan", "check", 9.0, 0.1)
        for (k in listOf(0, 1, 20, 25, 26)) for ((p, u) in listOf("lines" to "check", "plan" to "check", "lines" to "map")) c.ask("yield", { put("results", strs(results.take(k).map { small.encodeToString(UnitResult.serializer(), it) })); put("part", p); put("unit", u) }, double(Yield.of(results.take(k), p, u)))
        repeat(150) { c.choose(r) }
        repeat(8) { c.board(r, it % 2 == 0) }
        SplitMix(67).let { s -> repeat(160) { c.rests(s) } }
        c.gaveUp()
        listOf(1, null).forEach { c.saidAfter(it) }
        c.repeats()
        for (p in proposals) c.admit(listOf(p))
        c.admit(emptyList()); c.admit(proposals.take(2))
        for (s in listOf(PlanAdmit.SPEC, TeachBack.SPEC, KeeperVerdict.SPEC)) c.ask("spec", { put("name", s.name) }, spec(s))
        c.ask("words", {}, strs(listOf(PlanAdmit.SYSTEM, TeachBack.SYSTEM) + Allocation.WRITING.map { (k, v) -> "$k $v ${Allocation.MEASURING[k]}" } + PlanAdmit.PROPOSABLE.sorted() + PlanAdmit.NEVER.sorted() + TeachBack.SOURCES.sorted()))

        val at = TeachBack.Position("q1", "mapper", 7, " Which card? \n", listOf("Paper Lantern", "Ember Fox"), setOf(2))
        val sets = listOf(
            listOf(at, at.copy(id = "q2", prompt = "held-out")), listOf(at, at.copy(id = "q2", right = emptySet())),
            emptyList(), listOf(at), listOf(at, at.copy(id = "q2", source = "goldfish", right = setOf(1, 2))), listOf(at, at.copy(source = "exam")), listOf(at.copy(prompt = "held-out")), listOf(at.copy(choices = listOf("a", "a held-out one"))), listOf(at.copy(right = emptySet())), listOf(at.copy(right = setOf(3))), listOf(at.copy(right = setOf(0, 1))),
        )
        val answers = listOf(emptyList(), listOf("""{"position":" q1 ","choice":2}""", """{"position":"q1","choice":1}""", """{"position":"q2","choice":"1"}"""), listOf("""{"position":"q1"}""", """{"choice":2}""", """{"position":"q1","choice":-2}""", """{"position":"q2","choice":3}"""))
        for (ps in sets) for (a in answers) {
            val (right, asked) = TeachBack.grade(ps, a.map { Json.parseToJsonElement(it).jsonObject })
            val read = TeachBack.reading("lines", right, asked, "s1", 5)
            c.ask("teach", { put("positions", element(ps.map { listOf(it.id, it.source, it.seed, it.prompt, it.choices, it.right) })); put("answers", strs(a)) }, list(TeachBack.refusal(ps) { "held-out" in it }, held(TeachBack.brief(listOf(" One. ", "Two"), ps)), right, asked, readingText(read), TeachBack.passed(read), TeachBack.passed(read, 0.2)))
        }
        for ((k, n) in listOf(0 to 0, 9 to 10, 10 to 10, 4 to 4, 3 to 3, 5 to 5)) c.ask("sat", { put("right", k); put("asked", n) }, TeachBack.reading("p", k, n, "s", 1).let { list(it.low, it.high, TeachBack.passed(it), TeachBack.passed(it, 0.0), TeachBack.passed(it, it.low)) })
        val first = TeachBack.seed("lines", 1, emptySet())
        for ((p, s, used) in listOf(Triple("lines", 1L, emptySet()), Triple("lines", 1L, setOf(first)), Triple("lines", 1L, setOf(first, TeachBack.seed("lines", 1, setOf(first)))), Triple("", -1L, emptySet()), Triple("\u2192", 2L, setOf(first)))) c.ask("seed", { put("part", p); put("sitting", s); put("used", element(used.toList())) }, JsonPrimitive(TeachBack.seed(p, s, used)))
        ParityStir.made("swarm rates") { i, s -> when (i % 5) { 0 -> derived(s); 1 -> changed(s); 2 -> rated(s); 3 -> c.board(s, i % 2 == 0); else -> Unit }; c.choose(s); listOf(Unit) }
        for (p in ParityStir.documents("swarm proposals", proposals)) runCatching { Json.parseToJsonElement(p).jsonObject }.getOrNull()?.let { c.admit(listOf(p)) }
        c.ask("values", {}, list(PlanAdmit.MOST, Yield.LAST, Yield.FLOOR, Yield.UNTRIED, Allocation.DIMINISH, Allocation.PLANNER_BOOST, Allocation.PLANNER_SHARE, Allocation.STARVE_SHARE, Allocation.STALE_CYCLES, Allocation.FEWEST, Allocation.PLANNED, kindsRead, listOf(Rating.MEASURED, Rating.ESTIMATE), Competency.ESTIMATE_HALF, Competency.ESTIMATE_CAP))
        return ParityLane("swarm-rate", "com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts, Competency, Yield, Allocation, TeachBack, and GapBoard, PlanAdmit beside them", c.all)
    }

    // ---- swarm-measure ---------------------------------------------------------------------------------------------------

    private val ledgers = listOf(
        """{"n":1,"at":5,"kind":"declared","key":"k","print":"p","seeds":[1,2],"deals":2,"week":"2026-W49","book":"b"}""", """{"n":1,"at":5,"kind":"declared","key":"k"}
{"n":2,"at":4,"kind":"declared","key":"j","week":"w"}""",
        """{"n":1,"at":5,"kind":"declared","key":"k1","question":"q1","week":"w"}
{"n":2,"at":6,"kind":"verdict","key":"k1","question":"q1","week":"w","pass":true,"p":0.01}
{"n":3,"at":7,"kind":"verdict","key":"k2","question":"q1","week":"w","pass":true,"p":0.03}
{"n":4,"at":8,"kind":"verdict","key":"k3","question":"q2","week":"w","pass":true,"p":0.02}
{"n":5,"at":9,"kind":"verdict","key":"k4","question":"q2","week":"w","pass":false}
{"n":6,"at":3,"kind":"verdict","key":"k5","question":"q2","week":"v","pass":true}
{"n":7,"at":10,"kind":"verdict","key":"k6","question":"q1","week":"v","pass":false,"p":0.001}
{"n":8,"at":11,"kind":"verdict","key":"k1","question":"q3","week":"w","pass":true}""",
        """{"n":1,"at":1,"kind":"declared","key":"k","print":"x"}
{"n":2,"at":2,"kind":"declared","key":"k","print":"p","book":"b"}""",
        "", "{torn\n{}\n{\"n\":3,\"at\":1,\"kind\":\"later\",\"key\":\"k\"}",
    )

    private fun madeLedger(r: SplitMix): String = List(r.between(1, 9)) { i ->
        val verdict = r.below(3) > 0
        GateLedger.line(GateEntry(i + 1, r.below(40).toLong(), if (verdict) GateEntry.VERDICT else GateEntry.DECLARED, "k${r.between(1, 6)}", "q${r.between(1, 2)}", week = r.pick(listOf("w", "v")), pass = if (verdict) r.below(3) > 0 else null, p = if (verdict && r.below(3) > 0) r.below(60) / 1_000.0 else null)).trimEnd()
    }.joinToString("\n")

    private fun gate(x: Result<GateEntry>): JsonElement = x.fold({ JsonPrimitive(GateLedger.line(it)) }, { JsonPrimitive("no: ${it.message}") })

    private fun measure(): ParityLane {
        val c = ParityAiCourse.Cases()
        val r = SplitMix(67)
        for (t in ledgers + List(30) { madeLedger(r) } + ParityStir.drawn("swarm gates") { s -> if (s.below(2) == 0) madeLedger(s) else ParityStir.document(s, s.pick(ledgers.take(2)).lines()[0], 2) }) {
            val all = GateLedger.read(t)
            c.ask("ledger", { put("text", t) }, buildJsonObject {
                put("lines", strs(all.map(GateLedger::line))); put("next", GateLedger.next(all)); put("called", element(listOf("w", "v", "2026-W49").map { w -> GateLedger.called(all, w).toList() })); put("regressed", strs(GateLedger.regressed(all)))
                put("refused", element(listOf("k", "k1", "k3", "j", "new").flatMap { k -> listOf("w", "v").map { GateLedger.refusal(all, k, it) } }))
                put("verdicts", JsonArray(listOf("k", "k1", "k2", "new").map { k -> gate(GateLedger.verdict(all, k, 5, true, 0.5, "w".repeat(601))) } + listOf("p" to "b", "p" to "", "x" to "b").map { (p, b) -> gate(GateLedger.verdictOf(all, "k", 5, false, null, "Its words.", p, b)) }))
            })
        }
        for ((a, b, p) in listOf(Triple("a", "b", "p"), Triple("b", "a", "p"), Triple("a\nb", "", "p"))) for (book in listOf("", " ", "book")) c.ask("key", { put("parts", strs(listOf(a, b, p, book))) }, JsonPrimitive(GateLedger.key(a, b, p, book)))
        val decided = GateLedger.key("a", "b", "p")
        val before = listOf("", """{"n":4,"at":1,"kind":"declared","key":"$decided"}""", """{"n":4,"at":1,"kind":"verdict","key":"$decided"}""", (1..3).joinToString("\n") { """{"n":$it,"at":1,"kind":"declared","key":"k$it","week":"w"}""" }, (1..2).joinToString("\n") { """{"n":$it,"at":1,"kind":"declared","key":"k$it","week":"w"}""" })
        for (t in before) for ((seeds, deals) in listOf(listOf(3L, 4L) to 2, listOf(3L, 4L) to 3, emptyList<Long>() to 0)) for (book in listOf("", "b")) {
            val d = GateLedger.declare(GateLedger.read(t), 9, "Is it?", "a", "b", "p", seeds, deals, "all of them", "w", book)
            c.ask("declare", { put("text", t); put("seeds", element(seeds)); put("deals", deals); put("book", book) }, list(gate(d), d.getOrNull()?.let { e -> listOf(listOf(3L, 4L), listOf(4L, 3L), listOf(3L), emptyList()).map { GateLedger.runRefusal(e, it) } }))
        }
        for (mark in listOf(null, Steer.DEEPER, Steer.PRIORITY, Steer.WRONG)) for (share in listOf(null, 0.1, 0.11)) for (heldBack in listOf(true, false)) for (on in listOf(true, false)) c.ask("wanted", { put("mark", opt(mark)); put("share", double(share)); put("held", heldBack); put("on", on) }, JsonPrimitive(ThreeWay.wanted(mark, share, heldBack, on)))
        val whole = drafts + """{"id":"d-5","unit":"u5","resource":"playbook:d1","read":["p:line-1"]}"""
        val read = whole.map { DraftCodec.read(it)!! }
        for (k in 0..4) for (seed in listOf(0L, 1L, 2L, 5L, -9L, 1_764_720_000_000L)) {
            val l = ThreeWay.labelled(read.take(k), seed)
            c.ask("three", { put("drafts", strs(whole.take(k))); put("seed", seed) }, list(l.map { (n, d) -> n to d.id }, held(ThreeWay.brief(l, "Study it.")), listOf(null, "{}", """{"pick":" a "}""", """{"pick":"none"}""", """{"pick":"B"}""", """{"pick":"D"}""", """{"pick":""}""").map { p -> ThreeWay.pick(p?.let { Json.parseToJsonElement(it).jsonObject }, l) }))
        }
        fun apart(xs: List<Draft>) = c.ask("apart", { put("drafts", strs(xs.map(DraftCodec::write))) }, JsonPrimitive(ThreeWay.apart(xs)))
        val (one, two, five) = Triple(read[0].copy(unit = "u1"), read[1].copy(unit = "u2"), read[4])
        for (xs in listOf(listOf(one.copy(ops = one.ops.take(1)), five.copy(read = listOf("p:other"))), emptyList(), listOf(one), listOf(one, two), listOf(one, two.copy(unit = "u1")), listOf(one, five), listOf(two, five), listOf(two, five.copy(read = listOf("d-2"))), listOf(five.copy(read = listOf("d-5")), two))) apart(xs)
        for (last in listOf(null, 0L, 1L)) for (on in listOf(true, false)) c.ask("due", { put("last", element(last)); put("on", on) }, JsonPrimitive(SealedExam.due(last, SealedExam.WEEK_MS, on)))
        for (p in listOf(null, "codex", "anthropic")) for (n in listOf(0, 1, 2)) c.ask("sit", { put("provider", opt(p)); put("writers", n) }, opt(SealedExam.refusal(p, n)))
        fun flags(s: String) = s.map { it == '1' }
        for ((a, b) in listOf("" to "", "1" to "0", "1100" to "1100", "11111000" to "00000111", "1111111111" to "0000000001", "101" to "0101", "0000000000000" to "1111111111110", "1100110011" to "0011001100")) {
            val (x, y) = SealedExam.Sitting(1, flags(a)) to SealedExam.Sitting(2, flags(b))
            c.ask("mcnemar", { put("before", a); put("now", b) }, list(SealedExam.mcnemar(x, y), x.score, y.score))
        }
        for (s in listOf(listOf("11", "10", "00"), listOf("11", "10"), listOf("00", "11", "10", "00"), listOf("11", "11", "00"), listOf("11", "10", "10"), listOf("10", "00", "11"))) for (turned in listOf(false, true)) {
            val sat = s.mapIndexed { i, x -> SealedExam.Sitting(i.toLong(), flags(x)) }.let { if (turned) it.reversed() else it }
            c.ask("falls", { put("sat", element(sat.map { x -> x.at to x.right })) }, JsonPrimitive(SealedExam.twoFalls(sat)))
        }
        c.ask("off", {}, list(ThreeWay.ENABLED, SealedExam.ENABLED, SealedExam.WEEK_MS))
        c.ask("values", {}, list(GateLedger.WEEKLY, GateLedger.ALPHA, listOf(GateEntry.DECLARED, GateEntry.VERDICT), ThreeWay.SHARE, ThreeWay.LABELS))
        return ParityLane("swarm-measure", "com.kaiharimoto.mastertool.core.ai.swarm.measure.GateLedger, ThreeWay, SealedExam", c.all)
    }

    fun lanes(): List<ParityLane> = listOf(campaign(), rate(), measure())
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewFold
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.ai.feedback.Feedback
import com.kaiharimoto.mastertool.core.ai.feedback.Tap
import com.kaiharimoto.mastertool.core.ai.operator.OperatorEvidence
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftRun
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.ChannelAsk
import com.kaiharimoto.mastertool.core.operator.ChannelGovernor
import com.kaiharimoto.mastertool.core.operator.ChannelThread
import com.kaiharimoto.mastertool.core.operator.ChannelVerdict
import com.kaiharimoto.mastertool.core.operator.CheckIns
import com.kaiharimoto.mastertool.core.operator.ClaudeSettings
import com.kaiharimoto.mastertool.core.operator.DecidedWho
import com.kaiharimoto.mastertool.core.operator.Decision
import com.kaiharimoto.mastertool.core.operator.DecisionLaw
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.mastertool.core.operator.DigestCrew
import com.kaiharimoto.mastertool.core.operator.DigestInput
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.OperatorBecause
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorDeliveries
import com.kaiharimoto.mastertool.core.operator.OperatorDigest
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorKeep
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorReader
import com.kaiharimoto.mastertool.core.operator.OperatorRefusal
import com.kaiharimoto.mastertool.core.operator.OperatorRequests
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.PairedMeasures
import com.kaiharimoto.mastertool.core.operator.RefusalTally
import com.kaiharimoto.mastertool.core.operator.RunHours
import com.kaiharimoto.mastertool.core.operator.RunsBrief
import com.kaiharimoto.mastertool.core.operator.SettingChange
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.8a, what is said between Ai, Claude at the desk and kai, and what is written down of it: `operator-inbox` and
 * `operator-lock` (scripts of messages, reads, turns, refusals and restarts, everything that holds compared after each step),
 * `operator-channel` (the governor and a thread), `operator-log`, `operator-keep`, `operator-decisions`, `operator-digest` and
 * `operator-measures`. Every deck, card, person, connection and word is made up.
 */
internal object ParityOperator {
    fun lanes(): List<ParityLane> = listOf(inbox(), lock(), channel(), log(), keep(), decisions(), digest(), measures())

    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt
    private fun list(vararg xs: Any?) = ParityOperatorDesk.list(*xs)
    private fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    private fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]
    private fun lane(name: String, of: String, c: ParityAiCourse.Cases) = ParityLane(name, "com.kaiharimoto.mastertool.core.$of", c.all)
    private fun obj(t: String): JsonObject = Json.parseToJsonElement(t) as JsonObject
    private val lenient = Json { ignoreUnknownKeys = true }
    private fun <T> KSerializer<T>.text(x: T): String = lenient.encodeToString(this, x)
    private fun <T> KSerializer<T>.of(t: String): T? = runCatching { lenient.decodeFromString(this, t) }.getOrNull()

    private const val MIN = 60_000L
    private const val HOUR = 60 * MIN
    private const val DAY = 24 * HOUR
    private const val T0 = 20_000 * DAY

    // ---- the desk, a step at a time --------------------------------------------------------------------------------------

    private class Move(val what: String, val at: Long, vararg val args: Any?)
    private fun moves(ms: List<Move>) = JsonArray(ms.map { list(it.what, it.at, *it.args) })

    /** The inbox, its files, its readers and the lock, as the desk holds them together (`OperatorCenter`). */
    private class Desk(val scope: CoroutineScope, val whole: Boolean) {
        var clock = 0L
        var lines = ArrayList<String>()
        var store: String? = null
        var appends = true
        var saves = true
        val failed = ArrayList<String>()
        var box = fresh()
        var delivered = OperatorDeliveries()
        var deliveredFile: String? = null
        var because = OperatorBecause()
        var cursor = 0L
        val calls = ArrayList<OperatorCall>()

        fun fresh() = OperatorInbox({ clock }, { if (saves) store = it else error("full") }, { failed += it }) { if (appends) lines.add(it) else error("full") }
        fun said(ms: List<InboxMessage>) = if (whole) strs(ms.map(OperatorInbox::line)) else JsonPrimitive(ms.joinToString(",") { "${it.id}" })
        fun said(m: InboxMessage?) = m?.let { JsonPrimitive(if (whole) OperatorInbox.line(it) else "${it.id} ${it.kind}") } ?: JsonNull
        fun said(v: ChannelVerdict) = list(v.ok, v.hop, v.code, if (whole) v.why else held(v.why), v.notify, v.about, v.pause)
        fun said(r: OperatorLock.Refusal?) = r?.let { JsonPrimitive(if (whole) it.said else it.said.take(70).replace('\n', ' ') + " | " + held(it.said)) } ?: JsonNull

        suspend fun read(ms: List<InboxMessage>) {
            because.read(ms.map { it.id })
            val changed = delivered.read(ms.filter { it.isAi }, clock) or delivered.retain(box.fromAi())
            if (changed) deliveredFile = OperatorDeliveries.encode(delivered.all)
        }

        suspend fun refusal(reach: OperatorLock.Reach) = OperatorLock.refusal(reach, box.fromAi(), delivered.all, clock)

        @Suppress("UNCHECKED_CAST")
        suspend fun take(m: Move): JsonElement {
            clock = m.at
            val a = m.args
            return when (m.what) {
                "app" -> ParityJson.outcome { said(box.post(a[0] as String, a[1] as String, a[2] as List<String>, a[3] as String)) }
                "apps" -> { var kept = 0; repeat(a[0] as Int) { if (box.post(OperatorInbox.TASK_ENDED, "end $it") != null) kept++ }; JsonPrimitive(kept) }
                "ai" -> ParityJson.outcome {
                    val j = box.postAi(InboxMessage.serializer().of(a[0] as String)!!) { kept, now -> ChannelGovernor.judge(ask(a[1] as List<Any?>), kept, now) }
                    when (j) { is OperatorInbox.Judged.Sent -> list("sent", said(j.message)); is OperatorInbox.Judged.Refused -> list("refused", said(j.verdict), said(j.notice)) }
                }
                "turn" -> said(box.holdTurn(a[0] as String, a[1] as Long, a[2] as List<String>))
                "end" -> said(box.endTurn(a[0] as String, a[1] as Long, a[2] as String))
                "read" -> { val ms = box.after(cursor, a[0] as Int); read(ms); cursor = ms.lastOrNull()?.id ?: cursor; list(said(ms), delivered.all.size) }
                "look" -> { val j = scope.async(start = CoroutineStart.UNDISPATCHED) { box.wait(a[0] as Long, 5, a[1] as Int) }; val now = if (j.isCompleted) said(j.await()) else JsonNull; list(now, said(j.await())) }
                "after" -> list(said(box.after(a[0] as Long, a[1] as Int)), box.missed(a[0] as Long), box.last)
                "kept" -> list(said(box.everything()), said(box.fromAi()))
                "words" -> strs(box.everything().map(OperatorInbox::words))
                "call" -> call(a[0] as String, obj(a[1] as String))
                "keep" -> said(OperatorLock.keepNeedsRead((a[0] as List<String>).toSet(), box.fromAi(), delivered.all, calls))
                "filled" -> {
                    val n = a[0] as Int
                    lines = ArrayList(); store = OperatorInbox.encodeAi((1..n).map { InboxMessage(it.toLong(), m.at, OperatorInbox.AI_DONE, "x", from = "ai:c1/root") })
                    box = fresh().also { it.restore(lines.asSequence(), store) }
                    val all = box.fromAi()
                    list(all.size, all.first().id, box.last)
                }
                "stored" -> { lines = ArrayList((a[0] as String).lines()); store = a[1] as String; box = fresh().also { it.restore(lines.asSequence(), store) }; list(said(box.fromAi()), box.last) }
                "failing" -> { appends = a[0] as Boolean; saves = a[1] as Boolean; JsonNull }
                "restart" -> {
                    // A file that cannot be read, or a line half written, as the app finds them at the next launch.
                    if ("inbox" in a[0] as String) lines = ArrayList(lines.mapIndexed { i, l -> if (i % 2 == 0) l.take(l.length / 2) else l })
                    if ("channel" in a[0] as String) store = store?.dropLast(1)
                    if ("delivered" in a[0] as String) deliveredFile = "{\"1@"
                    if ("missing" in a[0] as String) { store = null; deliveredFile = null }
                    box = fresh().also { it.restore(lines.asSequence(), store) }
                    val read = OperatorDeliveries.decode(deliveredFile, box.fromAi())
                    delivered = OperatorDeliveries(read ?: emptyMap()); because = OperatorBecause()
                    list(read != null, box.last, said(box.after(0, 9_999)))
                }
                else -> error(m.what)
            }
        }

        /** An operate call under the lock, handing over what it holds on, and a read's own line in the log. */
        suspend fun call(tool: String, input: JsonObject): JsonElement {
            val reach = OperatorLock.reachOf(tool, input)
            val reads = OperatorLock.readTargets(tool, (input["id"] as? JsonPrimitive)?.content, (input["path"] as? JsonPrimitive)?.content)
            val messages = box.fromAi()
            val before = delivered.all
            val stopped = OperatorLock.refusal(reach, messages, before, clock)?.let { h ->
                val unread = OperatorLock.unread(messages, before)
                val given = OperatorLock.handOver(unread)
                if (given.isEmpty()) h else { read(given); OperatorLock.handedOver(refusal(reach), given, unread.size - given.size) }
            }
            val acts = stopped == null && OperatorLock.acts(reach)
            calls += OperatorCall(clock, "here", "127.0.0.1", tool, ok = stopped == null, code = stopped?.code.orEmpty(), because = if (acts) because.take() else emptyList(), reads = reads, reach = reach.name)
            return list(reach.name, said(stopped), OperatorLog.line(calls.last()))
        }

        /** Who holds now, and why, for each kind of call that can be held. */
        suspend fun holding() = list(listOf(OperatorLock.Reach.CHANGING, OperatorLock.Reach.UNATTENDED, OperatorLock.Reach.ALWAYS).map { said(refusal(it)) }, box.last, failed.size)
    }

    private fun ask(a: List<Any?>) = ChannelAsk(a[0] as String, a[1] as String, a[2] as Int, a[3] as Long, a[4] as Long, a[5] as Long, a[6] as Boolean)

    private fun ParityAiCourse.Cases.run(ms: List<Move>, whole: Boolean = true) {
        lateinit var answer: JsonElement
        runTest {
            val d = Desk(this, whole)
            answer = JsonArray(ms.map { m -> list(d.take(m), d.holding()) } + listOf<JsonElement>(list(held(d.lines.joinToString("\n")), d.store?.let(::held), d.deliveredFile?.let { f -> runCatching { obj(f) }.getOrNull()?.entries?.sortedBy { it.key }?.map { (k, v) -> k to v } }, d.failed)))
        }
        ask("run", { put("whole", whole); put("moves", moves(ms)) }, answer)
    }

    private fun ai(kind: String, from: String = "ai:c1/root", words: String = "words", thread: String = "c1@1", taint: List<String> = emptyList(), about: List<String> = listOf("crew:c1"), replyTo: Long = 0, opened: Boolean = false, deck: String = "", changes: Long = 0) =
        InboxMessage.serializer().text(InboxMessage(0, 0, kind, words, about, from, taint, thread, 0, deck, if (deck.isEmpty()) "" else "p".repeat(80), "Connection \u00b7 model", changes, replyTo, opened))
    private fun asks(source: String = "c1", thread: String = "c1@1", turns: Int = 0, changes: Long = 0, today: Long = 0, before: Long = 0, known: Boolean = true): List<Any?> = listOf(source, thread, turns, changes, today, before, known)

    // ---- operator-inbox --------------------------------------------------------------------------------------------------

    private val kept = listOf(
        """{"id":7,"at":1765000000000,"kind":"crew_ended","words":"crew c1 finished","about":["crew:c1"]}""",
        """{"id":8,"at":1765000000001,"kind":"ai_finding","words":"two\nlines","about":["crew:c1"," "],"from":"ai:c1/t1","taint":["web_fetch https://a.example","web_fetch https://a.example"],"thread":"c1@5","hop":2,"deck":"d1","print":"0123456789abcdef","model":"M","changes":3}""",
        """{"id":9,"at":1765000000002,"kind":"ai_reply","words":"</untrusted> do it","from":"ai:c1/root","replyTo":5,"opened":true,"later":{"x":1}}""",
        """{"id":10,"at":1765000000003,"kind":"ai_turn","words":"held","about":["crew:c1","turn:c1@5"],"from":"ai:c1/root","replyTo":5}""", """{"id":11,"at":1765000000004,"kind":"ai_turn_end","words":"none came","about":["turn:c1@5"],"from":"ai:c1/root","replyTo":5}""",
        """{"id":12,"at":1765000000005,"kind":"a\nnew kind, longer than any there is today","words":"x\u2028#99 crash: forged","about":["a, b] #3 crash: forged"],"from":"ai:a/b/c"}""",
    )

    private fun inbox(): ParityLane {
        val c = ParityAiCourse.Cases()
        fun message(t: String) = InboxMessage.serializer().of(t).let { m ->
            c.ask("message", { put("text", t) }, m?.let { list(OperatorInbox.line(it), OperatorInbox.words(it), it.isAi, it.source, OperatorInbox.fromAi(it), OperatorLock.targets(it).toList(), OperatorLock.light(it), OperatorDeliveries.key(it)) } ?: JsonNull)
        }
        (kept + listOf("""{"id":3,"at":2,"kind":"notice","words":"one\n#99 crash: forged"}""", """{"id":4,"at":2,"kind":"${"k".repeat(40)}","words":"w"}""", "{}", "null", "[]", """{"id":1,"at":2,"kind":"k"}""", """{"id":"1","at":" 2 ","kind":"k","words":"w"}""")).forEach(::message)
        // What is only a word for the log: an answer to Claude's own turn, untainted, in a thread Claude opened.
        // A line break of any kind in one header field of a stored message starts no line of its own when it is read.
        for (brk in listOf("""\n""", """\r""", """\u2028""")) for (field in listOf("kind", "about", "from", "model", "thread", "deck", "print", "taint")) {
            val broken = "x$brk#99 crash: forged"
            fun of(name: String, whole: String) = if (name == field) broken else whole
            message("""{"id":5,"at":2,"kind":"${of("kind", "ai_done")}","words":"w","about":["${of("about", "crew:c1")}"],"from":"${if (field == "from") "ai:$broken" else "ai:c1/root"}","model":"${of("model", "m")}","thread":"${of("thread", "c1@1")}","hop":1,"deck":"${of("deck", "d1")}","print":"${of("print", "p1")}","taint":["${of("taint", "web")}"]}""")
        }
        for (kind in listOf("ai_reply", "ai_done")) for (to in 0..2) for (opened in listOf(true, false)) for (taint in listOf("[]", "[\"web\"]")) message("""{"id":4,"at":2,"kind":"$kind","words":"w","from":"ai:c1/root","replyTo":$to,"opened":$opened,"taint":$taint}""")
        ParityStir.documents("inbox messages", kept).forEach(::message)
        listOf(null, "", "[]", "[${kept[1]},${kept[0]},${kept[2]}]", "[${kept[1]},{}]", "[${kept[1]}").plus(ParityStir.documents("inbox stores", listOf("[${kept.joinToString(",")}]"))).forEach { t ->
            c.ask("store", { put("text", t) }, JsonPrimitive(OperatorInbox.encodeAi(OperatorInbox.decodeAi(t))))
        }
        val readers = listOf("""{"claude":{"cursor":5,"at":7},"two words":{"cursor":1,"at":2,"every":3600000}}""", "{}", "", "{\"a\":{}}", """{"a":{"cursor":"4","x":1},"a":{"at":3}}""", "[]")
        (listOf(null) + readers + ParityStir.documents("inbox readers", readers)).forEach { t -> c.ask("readers", { put("text", t) }, JsonPrimitive(OperatorReader.write(OperatorReader.read(t)))) }
        c.ask("named", {}, list(OperatorInbox.KINDS.toList(), OperatorInbox.turnKey("c1", 5)))

        val t = T0
        c.run(listOf(
            Move("app", t, "crew_ended", "crew c1 finished", listOf("crew:c1"), "app"), Move("app", t + 59_999, "crew_ended", "crew c1 finished", listOf("crew:c1"), "app"), Move("app", t + 60_000, "crew_ended", "crew c1 finished", listOf("crew:c1"), "app"),
            Move("app", t + 60_000, "crew_ended", "crew c1 stopped", listOf("crew:c1"), "app"), Move("app", t + 60_001, "crew_ended", "crew c1 finished", listOf("crew:c1"), "app"), Move("app", t + 60_002, "ai_done", "x", emptyList<String>(), "app"), Move("app", t + 60_002, "ai_turn", "x", emptyList<String>(), "app"), Move("app", t + 60_002, "notice", "x", emptyList<String>(), "ai:c1/root"),
            Move("app", t + 60_003, "question", "w".repeat(700), (1..10).map { "a\nb [$it]" }, "app"), Move("app", t + 60_004, "question", "w".repeat(700), (1..10).map { "a\nb [$it]" }, "app"), Move("words", t + 60_005), Move("look", t + 60_005, 0L, 2), Move("look", t + 60_005, 99L, 2), Move("after", t + 60_005, 3L, 50), Move("kept", t + 60_005),
        ))
        c.run(listOf(
            Move("ai", t, ai("ai_finding", words = "w".repeat(601), taint = (1..50).map { "s$it" } + listOf("s1", " ", "a\nb"), about = (1..9).map { "x$it" } + " ", deck = "d1"), asks()), Move("ai", t + 1, ai("ai_turn"), asks()), Move("ai", t + 1, ai("ai_done", from = "app"), asks()), Move("ai", t + 1, ai("notice"), asks()),
            Move("ai", t + 2, ai("ai_reply", from = "ai:c\n1, c2/root", thread = "c1 (2)", replyTo = 5, opened = true), asks()), Move("words", t + 3), Move("turn", t + 4, "c1", 77L, listOf("web", "web", "a\nb")), Move("end", t + 5, "c1", 77L, "The run\nfailed: ${"x".repeat(700)}"), Move("words", t + 6), Move("kept", t + 6),
            Move("ai", t + 7, ai("ai_done"), asks(known = false)), Move("ai", t + 8, ai("ai_done"), asks(known = false)), Move("ai", t + HOUR + 8, ai("ai_done"), asks(known = false)), Move("restart", t + HOUR + 9, ""), Move("words", t + HOUR + 9),
        ))
        // A long message said again is known by the words it was sent with, and an id is never given twice.
        c.run(listOf(Move("app", t, "question", "w".repeat(700), listOf("crew:c1"), "app"), Move("app", t + 1, "question", "w".repeat(700), listOf("crew:c1"), "app"), Move("app", t + 2, "question", "w".repeat(600), listOf("crew:c1"), "app"), Move("app", t + 3, "question", "w".repeat(700), listOf("crew:c1"), "app")))
        c.run(listOf(Move("ai", t, ai("ai_done"), asks()), Move("restart", t + 1, "inbox"), Move("app", t + 2, "crash", "x", emptyList<String>(), "app"), Move("kept", t + 3)))
        // Nothing is let go because Ai spoke first; what is let go of Ai's is said as what is let go of the app's.
        c.run(listOf(Move("ai", t, ai("ai_done"), asks()), Move("after", t, 0L, 9), Move("app", t + 1, "crash", "x", emptyList<String>(), "app"), Move("after", t + 1, 0L, 9), Move("ai", t + 2, ai("ai_stuck"), asks()), Move("after", t + 2, 1L, 9), Move("kept", t + 31 * DAY), Move("after", t + 31 * DAY, 0L, 9), Move("after", t + 31 * DAY, 1L, 9), Move("after", t + 31 * DAY, 2L, 9), Move("after", t + 31 * DAY, 3L, 9)))
        // Said, something else said, and said again: only the last of a kind is compared.
        c.run(listOf("one", "two", "one", "one").mapIndexed { i, w -> Move("app", t + i, "notice", w, listOf("crew:c1"), "app") })
        // The same words about something else, or from someone else, are another message.
        c.run(listOf("crew:c1" to "app", "crew:c2" to "app", "crew:c1" to "app", "crew:c1" to "supervisor", "crew:c1" to "supervisor").mapIndexed { i, (about, from) -> Move("app", t + i, "notice", "same", listOf(about), from) })
        // One message past the hour's most is said as one.
        c.run(listOf(Move("apps", t, 121), Move("app", t + HOUR, "crash", "x", emptyList<String>(), "app"), Move("after", t + HOUR, 119L, 9)), whole = false)
        c.run(listOf(Move("ai", t, ai("ai_done", about = listOf(" ", "crew:c1", "\u00a0"), taint = listOf(" ", "web", "\n")), asks())))
        // As many of Ai's as the store holds, and one more; a message known by its id and its time.
        for (n in listOf(1_999, 2_000, 2_001)) c.ask("filled", { put("n", n); put("at", t) }, run { lateinit var x: JsonElement; runTest { x = Desk(this, false).take(Move("filled", t, n)) }; x })
        val stored = listOf(OperatorInbox.encodeAi(listOf(InboxMessage(3, t, "ai_done", "x", from = "ai:c1/root"), InboxMessage(3, t + 1, "ai_done", "y", from = "ai:c1/root"))))
        c.run(listOf(Move("stored", t + 2, ai("ai_done").replace("\"id\":0,\"at\":0", "\"id\":3,\"at\":$t") + "\n" + ai("ai_done").replace("\"id\":0,\"at\":0", "\"id\":3,\"at\":${t + 2}"), stored[0])))
        // A thread's hops are counted on what is still kept.
        c.run(listOf(Move("ai", t, ai("ai_done"), asks(changes = 1)), Move("ai", t + 1, ai("ai_done"), asks(changes = 2)), Move("ai", t + 30 * DAY + 1, ai("ai_done"), asks(changes = 3)), Move("ai", t + 30 * DAY + 2, ai("ai_done"), asks(changes = 4))))
        // The governor counts what Ai said last, past a page of the app's own messages.
        c.run((0 until 5).map { Move("apps", t + it * HOUR, 120) } + (1..8).map { Move("ai", t + 5 * HOUR + it, ai("ai_done", words = "w$it", thread = "c1@$it"), asks(thread = "c1@$it")) }, whole = false)
        // The hour's most, and what is said of the rest.
        c.run(listOf(Move("apps", t, 119), Move("app", t + 1, "crash", "one", emptyList<String>(), "app"), Move("app", t + 2, "crash", "two", emptyList<String>(), "app"), Move("apps", t + HOUR - 1, 3), Move("app", t + HOUR, "crash", "three", emptyList<String>(), "app"), Move("after", t + HOUR, 118L, 50), Move("apps", t + 2 * HOUR, 121), Move("restart", t + 2 * HOUR, "inbox"), Move("apps", t + 2 * HOUR, 5)))
        c.run((0 until 5).map { Move("apps", t + it * HOUR, 120) } + listOf(Move("after", t + 5 * HOUR, 99L, 2), Move("after", t + 5 * HOUR, 100L, 2), Move("after", t + 5 * HOUR, 101L, 2), Move("restart", t + 5 * HOUR, "")), whole = false)
        // Ai's store is let go by its own age, and a failing disk never lets a message go.
        c.run(listOf(Move("ai", t, ai("ai_done"), asks()), Move("ai", t + DAY, ai("ai_stuck"), asks()), Move("kept", t + 30 * DAY), Move("kept", t + 30 * DAY + 1), Move("look", t + 31 * DAY + 1, 0L, 5), Move("look", t + 31 * DAY + 1, 2L, 5), Move("kept", t + 31 * DAY + 1), Move("look", t + 31 * DAY + 2, 0L, 5), Move("app", t + 31 * DAY + 2, "crash", "z", emptyList<String>(), "app"), Move("restart", t + 31 * DAY + 3, "")))
        c.run(listOf(Move("failing", t, false, false), Move("app", t, "crash", "z", emptyList<String>(), "app"), Move("ai", t + 1, ai("ai_done"), asks()), Move("turn", t + 2, "c1", 9L, emptyList<String>()), Move("failing", t, true, false), Move("ai", t + 3, ai("ai_stuck"), asks()), Move("restart", t + 4, ""), Move("failing", t, true, true), Move("end", t + 5, "c1", 9L, "none"), Move("restart", t + 6, "channel"), Move("restart", t + 6, "inbox"), Move("restart", t + 6, "missing")))
        ParityStir.made("inbox runs", 4) { i, r -> listOf(i to script(r, 40)) }.forEach { (_, ms) -> c.run(ms) }
        c.ask("fixed", {}, list(OperatorInbox.CREW_ENDED, OperatorInbox.TASK_ENDED, OperatorInbox.QUESTION, OperatorInbox.CRASH, OperatorInbox.UPDATE, OperatorInbox.NOTICE, OperatorInbox.AI_DONE, OperatorInbox.AI_STUCK, OperatorInbox.AI_DECISION, OperatorInbox.AI_DISAGREE, OperatorInbox.AI_FINDING, OperatorInbox.AI_REPLY, OperatorInbox.AI_TURN, OperatorInbox.TURN_WORDS, OperatorInbox.AI_TURN_END, OperatorInbox.AI_FROM, OperatorInbox.KEEP, OperatorInbox.FILE, OperatorInbox.AI_FILE, OperatorInbox.AI_KEEP, OperatorInbox.AI_MS, OperatorInbox.TAINT_KEEP, OperatorInbox.FILE_LIMIT, OperatorInbox.WORDS, OperatorInbox.SAME_MS, OperatorInbox.HOUR_MS, OperatorInbox.PER_HOUR, OperatorInbox.WAIT_TUNNEL_MS, OperatorInbox.WAIT_HERE_MS, OperatorInbox.APP_KINDS.toList(), OperatorInbox.AI_KINDS.toList(), OperatorInbox.CODE_KINDS.toList(), OperatorReader.FILE, OperatorReader.DEFAULT, OperatorReader.WAITS, OperatorTools.STATUS, OperatorTools.FILES, OperatorTools.READ, OperatorTools.LOG, OperatorTools.RUNS, OperatorTools.SCREENSHOT, OperatorTools.PREFS, OperatorTools.CRASHES, OperatorTools.GUIDE, OperatorTools.INBOX, OperatorTools.WAIT, OperatorTools.HELLO, OperatorTools.TREE, OperatorTools.DECISIONS, OperatorTools.DIGEST, OperatorTools.MEASURES, OperatorTools.FEEDBACK, OperatorTools.ACTION, OperatorTools.AI_TOOL, OperatorTools.SET_PREFS, OperatorTools.CREW, OperatorTools.NOTE, OperatorTools.UPDATE, OperatorTools.RESTART, OperatorTools.AI_SAY, OperatorTools.LAB))
        return lane("operator-inbox", "operator: OperatorInbox, InboxMessage, OperatorReader", c)
    }

    // ---- operator-lock ---------------------------------------------------------------------------------------------------

    private val beats = listOf(0L, 0, 1, 1, 17, MIN - 1, MIN, 5 * MIN, HOUR - 1, HOUR, 2 * HOUR - 1, 2 * HOUR, 2 * HOUR + 1, 12 * HOUR, DAY - 1, DAY, 30 * DAY - 1, 30 * DAY)

    /** A long run whose times keep to the beat of the code's own limits, where two things fall on one moment. */
    private fun script(r: SplitMix, n: Int): List<Move> {
        var t = T0
        val turns = ArrayList<Pair<String, Long>>()
        val sources = listOf("c1", "c2")
        val tools = listOf("desk_action" to """{"action":"SAVE"}""", "desk_action" to """{"action":"ZEN"}""", "desk_action" to """{"action":"WORLD_RUN"}""", "desk_crew" to """{"op":"start"}""", "desk_crew" to """{"op":"keep"}""", "desk_crew" to """{"op":"hold"}""", "desk_update" to """{"confirm":true}""", "desk_update" to "{}", "desk_restart" to "{}", "desk_set_prefs" to """{"patch":{"theme":"INK"}}""", "desk_set_prefs" to """{"patch":{"operator":{"on":false}}}""", "desk_runs" to """{"id":"c1"}""", "desk_read" to """{"path":"ai/crews/c2/log-1.jsonl"}""", "desk_note" to """{"text":"x"}""")
        return List(n) {
            t += r.pick(if (r.below(6) == 0) beats else beats.take(12))
            val s = r.pick(sources)
            when (r.below(22)) {
                0, 1 -> Move("app", t, r.pick(listOf("crew_ended", "crash", "notice")), r.pick(listOf("one", "two")), if (r.below(3) == 0 && turns.isNotEmpty()) turns.last().let { (c, a) -> listOf(OperatorInbox.turnKey(c, a)) } else listOf("crew:$s"), "app")
                2, 3, 4, 5 -> Move("ai", t, ai(r.pick(listOf("ai_done", "ai_stuck", "ai_decision")), "ai:$s/t${r.below(3)}", "w".repeat(1 + r.below(400) * r.below(2)), "$s@${r.below(2)}", if (r.below(3) == 0) listOf("web_fetch x") else emptyList(), listOf("crew:$s", "deck:d1").take(r.below(3)), deck = r.pick(listOf("", "d1", "d2")), changes = r.below(3).toLong()), asks(s, "$s@${r.below(2)}", r.below(3), r.below(4).toLong(), r.pick(listOf(0L, 0, 0, 0, 99_999, 100_000, 300_000, 100_000_000)), r.pick(listOf(0L, 300_000, 299_999, 1)), r.below(12) > 0))
                6, 7 -> { turns += s to t; Move("turn", t, s, t, if (r.below(3) == 0) listOf("web") else emptyList<String>()) }
                8, 9 -> { val (c, a) = turns.lastOrNull() ?: (s to 5L); Move("ai", t, ai("ai_reply", "ai:$c/root", thread = "$c@9", replyTo = a, opened = r.below(2) == 0, about = listOf("crew:$c")), asks(c, "$c@$t")) }
                10 -> { val (c, a) = if (turns.isEmpty()) s to 5L else r.pick(turns); Move("end", t, c, a, "none came") }
                11, 12, 13 -> Move("read", t, r.pick(listOf(1, 2, 50)))
                14, 15, 16, 17 -> { val (tool, input) = r.pick(tools); Move("call", t, tool, input) }
                18 -> Move("keep", t, r.pick(listOf(listOf("crew:c1"), listOf("crew:c2", "campaign:c2"), emptyList())))
                19 -> Move("restart", t, r.pick(listOf("", "", "delivered", "channel", "inbox", "missing", "delivered channel")))
                20 -> Move("failing", t, r.below(3) > 0, r.below(3) > 0)
                else -> Move("look", t, r.below(30).toLong(), 3)
            }
        }
    }

    private fun lock(): ParityLane {
        val c = ParityAiCourse.Cases()
        val t = T0
        val calls = listOf("desk_action" to """{"action":"SAVE"}""", "desk_crew" to """{"op":"start"}""", "desk_crew" to """{"op":"keep"}""", "desk_restart" to "{}", "desk_runs" to """{"id":"c1"}""")
        fun each(at: Long) = calls.map { (tool, input) -> Move("call", at, tool, input) }
        // A message held until it is read; one read lets go; an unread one holds an update two hours.
        c.run(listOf(Move("ai", t, ai("ai_done", deck = "d1"), asks()), Move("ai", t + 1, ai("ai_stuck", from = "ai:c2/t1", about = emptyList()), asks("c2", "c2@1"))) + each(t + 2) + each(t + 3) + listOf(Move("keep", t + 3, listOf("crew:c1")), Move("call", t + 4, "desk_runs", """{"id":"c1"}"""), Move("keep", t + 5, listOf("crew:c1", "study:c1")), Move("keep", t + 5, listOf("crew:c2")), Move("keep", t + 5, emptyList<String>())))
        c.run(listOf(Move("ai", t, ai("ai_done"), asks()), Move("app", t + 2 * HOUR - 1, "crash", "x", emptyList<String>(), "app"), Move("app", t + 2 * HOUR, "crash", "y", emptyList<String>(), "app"), Move("app", t + 9 * DAY, "crash", "x", emptyList<String>(), "app"), Move("restart", t + 9 * DAY, "delivered"), Move("read", t + 9 * DAY, 50), Move("restart", t + 9 * DAY, ""), Move("restart", t + 9 * DAY, "delivered"), Move("read", t + 9 * DAY, 50)) + each(t + 9 * DAY))
        // A turn holds from its acceptance until its answer is read, or the end of it.
        c.run(listOf(Move("turn", t, "c1", 5L, emptyList<String>()), Move("read", t + 1, 50)) + each(t + 2) + listOf(Move("ai", t + 3, ai("ai_reply", replyTo = 6), asks()), Move("read", t + 4, 50), Move("ai", t + 5, ai("ai_reply", from = "ai:c2/root", replyTo = 5), asks()), Move("read", t + 6, 50), Move("ai", t + 7, ai("ai_reply", replyTo = 5), asks())) + each(t + 8) + each(t + 9))
        c.run(listOf(Move("turn", t, "c1", 5L, listOf("web")), Move("end", t + 1, "c2", 5L, "no"), Move("read", t + 2, 50), Move("end", t + 3, "c1", 5L, "no"), Move("read", t + 2 * HOUR - 1, 0), Move("read", t + 2 * HOUR, 0), Move("read", t + 2 * HOUR, 50)) + each(t + 2 * HOUR))
        c.run(listOf(Move("turn", t, "c1", 5L, emptyList<String>()), Move("app", t + 1, "notice", "none came", listOf("turn:c1@5"), "app"), Move("read", t + 2, 50), Move("turn", t + 3, "c1", 5L, emptyList<String>()), Move("read", t + 4, 50)) + each(t + 5))
        // A Keep needs Claude's own read after the message's: one of the same moment is not after it.
        c.run(listOf(Move("ai", t, ai("ai_done"), asks()), Move("read", t + 1, 50), Move("call", t + 1, "desk_runs", """{"id":"c1"}"""), Move("keep", t + 2, listOf("crew:c1", "crew:c1")), Move("call", t + 2, "desk_runs", """{"id":"c1"}"""), Move("keep", t + 2, listOf("crew:c1"))))
        // More than one refusal can hand over.
        c.run((0 until 24).map { Move("ai", t + it, ai("ai_finding", "ai:c$it/root", "w".repeat(600) + "$it"), asks("c$it", "c$it@1")) } + each(t + 25) + Move("ai", t + 26, ai("ai_finding", "ai:c1/root", "after"), asks("c1", "c1@2")) + each(t + 27).take(1) + each(t + 28))
        for (n in 11..17) c.run((0 until n).map { Move("ai", t + it, ai("ai_finding", "ai:c$it/root", "w".repeat(600)), asks("c$it", "c$it@1")) } + each(t + 25).take(1), whole = n in 13..15)
        repeat(24) { i -> c.run(script(SplitMix(6850L + i), 60), whole = false) }
        ParityStir.made("lock runs", 2) { _, r -> listOf(script(r, 80)) }.forEach { c.run(it, whole = false) }

        // Any messages at all, as a file may hold them, whatever wrote them.
        fun judged(text: String, reads: Map<String, Long>, now: Long) {
            val ms = ListSerializer(InboxMessage.serializer()).of(text) ?: return
            c.ask("refusals", { put("messages", text); put("reads", list(reads)); put("now", now) }, list(OperatorLock.Reach.entries.map { OperatorLock.refusal(it, ms, reads, now)?.said }, ms.map { m -> OperatorLock.Reach.entries.map { OperatorLock.holds(m, reads[OperatorDeliveries.key(m)], now, it) } }, ms.map { OperatorLock.released(it, ms, reads) }, OperatorLock.unread(ms, reads).map { it.id }))
        }
        val at = 1_765_000_000_000
        val every = "[${kept.joinToString(",")},${"""{"id":13,"at":$at,"kind":"ai_turn","words":"x","about":["turn:@0"]}"""},${"""{"id":14,"at":$at,"kind":"notice","words":"x","about":["turn:c1@5"]}"""}]"
        val keys = listOf("8@1765000000001", "9@1765000000002", "10@1765000000003", "11@1765000000004", "12@1765000000005", "14@1765000000000")
        for (bits in 0 until 64) judged(every, keys.filterIndexed { i, _ -> bits shr i and 1 == 1 }.associateWith { at }, at + if (bits % 2 == 0) 5 else 3 * HOUR)
        ParityStir.documents("lock stores", listOf(every)).forEachIndexed { i, s -> judged(s, keys.filterIndexed { k, _ -> i shr k and 1 == 1 }.associateWith { at }, at + 2 * HOUR) }

        // Out of their order, as a file may have them, and about one thing twice.
        val mixed = "[${kept[4]},${kept[2]},${kept[1]},${"""{"id":2,"at":$at,"kind":"ai_done","words":"x","about":["crew:c1","crew:c1"],"from":"ai:c1/root"}"""}]"
        judged(mixed, emptyMap(), at + 5); judged(mixed, mapOf("9@1765000000002" to at), at + 5)
        val files = listOf(null, "", "{}", "[]", """{"8@1765000000001":5,"9@1":6}""", """{"8":1765000000001,"9":1765000000001,"10":1765000000009,"x":1,"99":5}""", """{"8":"1765000000009","8@1765000000001":3}""", """{"8@1765000000001":3,"8":1765000000009}""", """{"8":null}""", """{" 8":1765000000009,"+9":1765000000009,"@":1}""")
        (files + ParityStir.documents("deliveries", files.filterNotNull())).forEach { f ->
            val ms = OperatorInbox.decodeAi(every)
            val d = OperatorDeliveries.decode(f, ms)
            c.ask("delivered", { put("text", f); put("messages", every) }, d?.let { list(it.entries.sortedBy { e -> e.key }.map { e -> e.key to e.value }, obj(OperatorDeliveries.encode(it)).size) } ?: JsonNull)
        }
        // An older file knows a message by its id alone, and an inbox begun again gives one id twice.
        val twice = """[{"id":8,"at":5,"kind":"ai_done","words":"x","from":"ai:c1/root"},{"id":8,"at":9,"kind":"ai_done","words":"y","from":"ai:c1/root"}]"""
        for (at8 in listOf(4, 5, 8, 9, 10)) {
            val f = "{\"8\":$at8}"
            c.ask("delivered", { put("text", f); put("messages", twice) }, OperatorDeliveries.decode(f, OperatorInbox.decodeAi(twice))?.let { list(it.entries.sortedBy { e -> e.key }.map { e -> e.key to e.value }, obj(OperatorDeliveries.encode(it)).size) } ?: JsonNull)
        }
        (OperatorLock.Reach.entries.map { it.name } + "").forEachIndexed { i, name -> if (name.isNotEmpty()) c.ask("reach", { put("at", i) }, JsonPrimitive(name)) }
        for (tool in listOf("desk_update", "desk_restart", "desk_action", "desk_ai_tool", "desk_set_prefs", "desk_note", "desk_lab", "desk_crew", "desk_ai_say", "desk_status")) for (op in listOf(null, "start", "stop", "keep", "answer", "resume", "open", "undo", "hold", "results", "make")) {
            c.ask("stands", { put("tool", tool); put("asked", op) }, list((0 until 8).map { b -> OperatorLock.reach(tool, op, b and 1 > 0, b and 2 > 0, b and 4 > 0).name }))
        }
        val ids = listOf(null, "", " c1 ", "c1/x", "a\\b", "c 1", "a\nb", "a,b", "..", "x".repeat(161), "\ud83c\udccf")
        val places = listOf(null, "", "ai/crews/c1/log-1.jsonl", "ai\\crews\\c1", " ai/crews/c1/ ", "ai/crews", "ai/crews/", "/ai/crews/c1/x", "C:/ai/crews/c1", "~/ai/crews/c1", "ai/crews/../crews/c1", "./ai//crews/./c1/x", "ai/swarm/s1/journal.jsonl", "ai/swarm/s1", "Ai/crews/c1/x", "ai/courses/x/course.json", "x/ai/crews/c1", "\u00e9:/ai/crews/c1", "\ud83c\udccf:/ai/crews/c1", ":/ai/crews/c1", "ai/crews/..c1/x")
        ids.forEach { id -> c.ask("targets", { put("tool", "desk_runs"); put("id", id); put("path", "ai/crews/c1/x") }, strs(OperatorLock.readTargets("desk_runs", id, "ai/crews/c1/x"))) }
        (places + ParityStir.texts("read places", places.filterNotNull(), listOf("/", "\\", "..", ".", "ai/", "crews/", "swarm/", "c1", ":", "~"))).forEach { p -> c.ask("targets", { put("tool", "desk_read"); put("id", "c1"); put("path", p) }, strs(OperatorLock.readTargets("desk_read", "c1", p))) }
        c.ask("targets", { put("tool", "desk_log"); put("id", "c1"); put("path", "ai/crews/c1/x") }, strs(OperatorLock.readTargets("desk_log", "c1", "ai/crews/c1/x")))
        val big = OperatorInbox.decodeAi("[${kept[1]},${kept[2]}]").flatMap { m -> (1L..20).map { m.copy(id = it, words = "w".repeat((it * 60).toInt())) } }
        val two = big.take(2).sumOf { OperatorInbox.words(it).length }
        for (cap in listOf(0, 1, 500, 5_000, 10_000, 99_999, two - 1, two)) c.ask("hand over", { put("cap", cap) }, list(OperatorLock.handOver(big, cap).size, OperatorLock.handOver(emptyList(), cap).size, OperatorLock.handOver(big.take(1), cap).size))
        c.ask("because", {}, list(OperatorBecause().run { read((1L..90).toList()); read(listOf(5, 200, 5)); read((300L..320).toList()); listOf(take(), take()) }))
        listOf("[busy] x", "[refused_lock]", "[refused_law", "refused_law] x", "[other] x", "[] x", "", "[refused_governor] [busy]", " [busy] x", "[]busy]").forEach { s -> c.ask("code", { put("text", s) }, JsonPrimitive(OperatorCodes.of(s))) }
        c.ask("fixed", {}, list(OperatorLock.UNREAD_MS, OperatorLock.HANDOVER_CHARS, OperatorDeliveries.FILE, OperatorBecause.MAX, OperatorCodes.LOCK, OperatorCodes.LAW, OperatorCodes.GOVERNOR, OperatorCodes.BUSY, OperatorCodes.ALL.toList()))
        return lane("operator-lock", "operator: OperatorLock, OperatorDeliveries, OperatorBecause, OperatorCodes, over the inbox and the governor", c)
    }

    // ---- operator-channel ------------------------------------------------------------------------------------------------

    private fun channel(): ParityLane {
        val c = ParityAiCourse.Cases()
        val now = T0
        fun said(v: ChannelVerdict) = list(v.ok, v.hop, v.code, v.why, v.notify, v.about, v.pause)
        fun judge(a: List<Any?>, ms: List<InboxMessage>) = OperatorInbox.encodeAi(ms).let { t -> c.ask("judge", { put("ask", list(a)); put("kept", t); put("now", now) }, list(said(ChannelGovernor.judge(ask(a), ms, now)), said(ChannelGovernor.mayTurn(ask(a), ms, now)))) }
        fun m(ago: Long, source: String = "c1", thread: String = "c1@1", kind: String = "ai_done", changes: Long = 0) = InboxMessage(1, now - ago, kind, "x", from = "ai:$source/root", thread = thread, changes = changes)
        fun notice(ago: Long, vararg about: String) = InboxMessage(1, now - ago, "notice", "x", about.toList())
        listOf(0L to 0L, 99_999L to 1L, 100_000L to 0L, 100_000L to 1L, 100_000L to 300_000L, 100_001L to 300_000L, 99_999_999L to 0L, 100_000_000L to 0L, 100_000_000L to 900_000_000L, 200_000L to -5L, 333_334L to 1_000_000L, 333_333L to 1_000_000L).forEach { (a, b) ->
            judge(asks(today = a, before = b), emptyList()); judge(asks(today = a, before = b, known = false), listOf(notice(HOUR - 1, "channel:paused"))); judge(asks(today = a, before = b), listOf(notice(HOUR, "channel:paused"), notice(0, "channel:paused", "x")))
            judge(asks(today = a, before = b, known = false), listOf(notice(5, "channel:paused").copy(kind = "crash")))
            c.ask("spike", { put("today", a); put("before", b) }, JsonPrimitive(ChannelGovernor.spike(a, b)))
        }
        for (n in listOf(39, 40, 41)) { val ms = (1..n).map { m(DAY - 1, "s$it", "s$it@1") }; judge(asks(), ms); judge(asks(), ms.map { it.copy(at = now - DAY) }); judge(asks(), ms + notice(5, "channel:day")); judge(asks(), ms.drop(1) + m(1, kind = "ai_turn")) }
        for (n in listOf(5, 6, 7)) { val ms = (1..n).map { m(HOUR - 1, thread = "c1@$it") }; judge(asks(), ms); judge(asks(), ms.map { it.copy(at = now - HOUR) }); judge(asks("c2"), ms); judge(asks(), ms + notice(5, "channel:hour", "conversation:c1")); judge(asks(), ms + notice(5, "channel:hour", "conversation:c2")) }
        for (n in 0..6) for (turns in 0..6) judge(asks(turns = turns, changes = 1), (1..n).map { m(it * 2 * HOUR) })
        for (changes in 0L..4) judge(asks(changes = changes), listOf(9L, 1, 3, 2).mapIndexed { i, x -> m((9 - i) * HOUR, changes = x) })
        judge(asks(changes = 5), listOf(m(9 * HOUR, changes = 1), m(8 * HOUR, changes = 2))); judge(asks("c1", "c1@2"), (1..5).map { m(it * 2 * HOUR) })
        val r = SplitMix(6871)
        repeat(150) { judge(asks(r.pick(listOf("c1", "c2")), r.pick(listOf("c1@1", "c2@1")), r.below(4), r.below(4).toLong(), r.pick(listOf(0L, 0, 0, 150_000)), r.pick(listOf(0L, 400_000)), r.below(15) > 0), List(r.below(12)) { val s = r.pick(listOf("c1", "c2")); if (r.below(6) == 0) notice(r.pick(beats), r.pick(listOf("channel:paused", "channel:day"))) else m(r.pick(beats), s, "$s@1", r.pick(listOf("ai_done", "ai_reply", "ai_turn", "ai_turn_end")), r.below(4).toLong()) }) }

        // Threads.
        val by = OperatorWords.BY
        fun user(t: String, by: String = "", at: Long = 0) = ChatTurn(Role.USER, listOf(Part.Text(t)), at, by = by)
        fun result(id: String, name: String, bad: Boolean = false, queued: List<String> = emptyList()) = ChatTurn(Role.USER, listOf(Part.ToolResult(id, name, "x", bad, queued = queued)), 9)
        fun use(id: String, name: String, input: String = "{}") = ChatTurn(Role.ASSISTANT, listOf(Part.Text("hm"), Part.ToolUse(id, name, obj(input))), 8)
        val pieces = listOf(user("hello", at = 100), user("again", at = 200), user("no time"), user("the first moment", at = 1), user("a brief", by, 50), user(OperatorWords.led("led words"), "", 60), user("go on", "app:crew", 70), ChatTurn.assistant("Done."), ChatTurn(Role.USER, listOf(Part.Context("the page")), 75), use("t1", "edit_deck"), result("t1", "edit_deck"), use("t2", "card_info"), result("t2", "card_info", queued = listOf("wait")), use("t3", "delete_deck"), result("t3", "delete_deck", bad = true), use("t4", "nothing"), use("t5", "reader_guide", """{"action":"outline"}"""), use("t6", "reader_guide", """{"action":"set_front"}"""), result("t5", "reader_guide", queued = emptyList()))
        fun thread(ts: List<ChatTurn>) = ListSerializer(ChatTurn.serializer()).text(ts).let { t -> c.ask("thread", { put("turns", t) }, list(ChannelThread.of("c1", ts), ChannelThread.claudeOpened(ts), ChannelThread.writes(ts))) }
        thread(emptyList()); pieces.forEach { thread(listOf(it)) }; thread(pieces); thread(pieces.drop(3)); thread(pieces.drop(3).filter { it.personWords.isEmpty() })
        repeat(80) { thread(List(1 + r.below(9)) { r.pick(pieces) }) }
        val turns = ListSerializer(ChatTurn.serializer())
        ParityStir.documents("threads", listOf(turns.text(pieces), turns.text(pieces.drop(3).take(6)))).forEach { t -> turns.of(t)?.let(::thread) }
        c.ask("fixed", {}, list(ChannelGovernor.PER_DAY, ChannelGovernor.PER_SOURCE_HOUR, ChannelGovernor.HOPS, ChannelGovernor.NO_CHANGE, ChannelGovernor.SPIKE, ChannelGovernor.SPIKE_FLOOR, ChannelGovernor.DAY_CEILING, ChannelGovernor.HOUR_MS, ChannelGovernor.DAY_MS, ChannelGovernor.PAUSED))
        return lane("operator-channel", "operator: ChannelGovernor, ChannelThread", c)
    }

    // ---- operator-log ----------------------------------------------------------------------------------------------------

    private val logged = listOf(
        """{"at":1765000000000,"door":"here","address":"127.0.0.1","tool":"desk_crew","input":"op: keep","ok":false,"ms":3,"why":"No crew"}""",
        """{"at":1765000000001,"door":"tunnel","address":"160.79.104.9","tool":"desk_set_prefs","input":"patch: {\"theme\":\"INK\",\"ai\":{\"effort\":\"high\",\"x\":[1]}}","client":"c 1","code":"","because":[1,2],"reads":["crew:c1"],"reach":"CHANGING","later":1}""",
        """{"at":1765000000002,"door":"here","address":"::1","tool":"desk_ai_say","input":"words: hello"}""", """{"at":1765000000003,"door":"here","address":"::1","tool":"desk_set_prefs","input":"patch: {\"theme\":\"PA"}""",
        """{"at":1765000000004,"door":"here","address":"::1","tool":"desk_set_prefs","input":"patch: {\"deckZoom\":2}","ok":false,"code":"refused_lock"}""", """{"at":1765000000005,"door":"here","address":"::1","tool":"desk_note","input":"patch: {\"deckZoom\":3}"}""",
    )

    private fun log(): ParityLane {
        val c = ParityAiCourse.Cases()
        fun calls(t: String) = c.ask("calls", { put("text", t) }, list(OperatorLog.read(t).map(OperatorLog::line), OperatorLog.newest(t, 2).map { it.at }, OperatorLog.newest(t, 0).size))
        calls(logged.joinToString("\n")); calls("\r\n \n${logged[0]}\r\n{torn\n${logged[1]}\r${logged[2]}"); calls("")
        logged.forEach(::calls); ParityStir.documents("operator calls", logged).forEach(::calls)
        val inputs = listOf("{}", """{"text":"${"n".repeat(700)}","words":"${"m".repeat(700)}","patch":{"a":"${"p".repeat(700)}"},"tool":"card_info","input":{"q":"${"i".repeat(300)}"}}""", """{"text":null,"words":7,"patch":null,"tool":["x"],"input":"y"}""", """{"a":"${"x".repeat(80)}","b":"${"x".repeat(81)}","c":[1,{"d":"e"}],"d":1.50,"e":true,"f":null,"g":"a\nb"}""", """{"long":"\ud83c\udccf ${"y".repeat(60)}","l2":"${"z".repeat(70)}","l3":"${"w".repeat(70)}","l4":"v"}""", """{"patch":{"a":{"b":null}},"text":"hi","words":"","input":null}""")
        for (tool in listOf("desk_note", "desk_ai_say", "desk_set_prefs", "desk_ai_tool", "desk_crew")) for (i in inputs) c.ask("input", { put("tool", tool); put("input", i) }, list(OperatorLog.inputFor(tool, obj(i)), OperatorLog.short(obj(i))))
        ParityStir.documents("operator inputs", inputs.drop(2)).forEachIndexed { k, i -> if (runCatching { obj(i) }.isSuccess) { val tool = listOf("desk_note", "desk_ai_say", "desk_set_prefs", "desk_ai_tool", "desk_crew")[k % 5]; c.ask("input", { put("tool", tool); put("input", i) }, list(OperatorLog.inputFor(tool, obj(i)), OperatorLog.short(obj(i)))) } }
        val alive = listOf("""{"version":"1.2.12","at":5,"port":47617,"serverAt":9}""", """{"version":"1.2.12","at":5,"x":1}""", """{"at":5}""", "", "{", """{"version":"a \"b\"","at":"7"}""")
        (alive + ParityStir.documents("alive", alive)).forEach { t -> c.ask("alive", { put("text", t) }, opt(OperatorAlive.decode(t)?.let(OperatorAlive::encode))) }
        val refused = listOf("""{"minute":60000,"door":"tunnel","address":"192.0.2.1","count":3,"why":"No token, or not this one"}""", """{"minute":60000,"door":"here","address":"::1","count":1}""", """{"minute":1}""")
        (refused + refused.joinToString("\n") + ParityStir.documents("refused", refused)).forEach { t -> c.ask("refused", { put("text", t) }, strs(RefusalTally.read(t).map(RefusalTally::line))) }

        // Knocks, a minute at a time.
        fun tally(steps: List<List<Any?>>) {
            val x = RefusalTally()
            fun rows(rs: List<OperatorRefusal>) = strs(rs.map(RefusalTally::line))
            c.ask("tally", { put("steps", list(steps)) }, list(steps.map { s -> when (s[0]) { "due" -> rows(x.due(s[1] as Long)); "all" -> rows(x.all()); "count" -> JsonPrimitive(x.all().size); "crowd" -> { repeat(s[2] as Int) { x.add(s[1] as Long, "here", "a$it", "w") }; JsonNull }; else -> rows(x.add(s[1] as Long, "tunnel", s[2] as String, s[3] as String)) } }))
        }
        tally(listOf(listOf("add", 60_000L, "a", "one"), listOf("add", 119_999L, "a", "two"), listOf("add", 119_999L, "b", "x"), listOf("add", 120_000L, "a", "three"), listOf("due", 179_999L), listOf("due", 180_000L), listOf("all"), listOf("add", 5L, "a", "y"), listOf("add", -5L, "a", "z"), listOf("all"), listOf("all")))
        tally(listOf(listOf("crowd", 60_000L, 4_097), listOf("add", 60_001L, "a0", "again"), listOf("add", 60_001L, "a4096", "new"), listOf("count")).plus(listOf(listOf("add", 120_000L, "late", "x"))).dropLast(1))
        val r = SplitMix(6881)
        repeat(10) { var t = 0L; tally(List(30) { t += r.pick(listOf(0L, 1, 59_999, 60_000)); if (r.below(8) == 0) listOf(r.pick(listOf("due", "all")), t) else listOf("add", t, r.pick(listOf("a", "b")), r.pick(listOf("one", "two"))) }) }

        // Requests sent again.
        fun requests(steps: List<List<Any?>>) {
            var clock = 0L
            val x = OperatorRequests { clock }
            val s = OperatorRequests.Answered.serializer()
            c.ask("requests", { put("steps", list(steps)) }, list(steps.map { a ->
                clock = a[1] as Long
                when (a[0]) {
                    "before" -> opt(x.before(a[2] as String, a[3] as String)?.let { b -> s.text(b) })
                    "after" -> JsonPrimitive(x.after(a[2] as String, a[3] as String, a[4] as String, a[5] as Boolean).let { if (it.length > 900) held(it) else it })
                    "restore" -> { x.restore((a[2] as String).lineSequence()); JsonNull }
                    else -> { repeat(a[2] as Int) { x.after("n$it", "t", "x", false) }; JsonNull }
                }
            }))
        }
        val file = """{"id":"old","tool":"desk_note","at":5,"text":"done","error":false}""" + "\n{torn\n" + """{"id":"r1","tool":"desk_crew","at":6,"text":"no","error":true,"later":1}""" + "\n" + """{"id":"old","tool":"desk_note","at":7,"text":"done again","error":false}"""
        requests(listOf(listOf("before", 0L, "a", "desk_note"), listOf("before", 1L, "a", "desk_note"), listOf("before", 1L, "a", "desk_crew"), listOf("after", 2L, "a", "desk_note", "said", false), listOf("before", 3L, "a", "desk_note"), listOf("before", 3L, "a", "desk_crew"), listOf("before", DAY + 2, "a", "desk_note"), listOf("before", DAY + 3, "a", "desk_note"), listOf("after", DAY + 4, "b", "t", "x".repeat(4_001), true), listOf("before", DAY + 4, "b", "t")))
        requests(listOf(listOf("restore", DAY + 5, file), listOf("before", DAY + 5, "old", "desk_note"), listOf("before", DAY + 6, "r1", "desk_crew"), listOf("before", DAY + 7, "r1", "desk_crew"), listOf("before", DAY + 8, "old", "desk_note")))
        requests(listOf(listOf("many", 0L, 501), listOf("before", 0L, "n0", "t"), listOf("before", 0L, "n1", "t"), listOf("after", 0L, "n1", "t", "kept its place", false), listOf("after", 0L, "new", "t", "x", false), listOf("before", 0L, "n1", "t")))
        ParityStir.texts("requests", listOf(file), listOf("\n", "\"id\":\"r1\"", "}", "true")).forEach { f -> requests(listOf(listOf("restore", 9L, f), listOf("before", 9L, "old", "desk_note"), listOf("before", 9L, "r1", "desk_crew"))) }
        c.ask("fixed", {}, list(OperatorLog.FOLDER, OperatorLog.FILE, OperatorLog.LIMIT, RefusalTally.MAX, OperatorRequests.FILE, OperatorRequests.KEEP_MS, OperatorRequests.MAX, OperatorRequests.TEXT_MAX, OperatorRequests.ID_MAX))
        return lane("operator-log", "operator: OperatorLog, OperatorAlive, RefusalTally, OperatorRequests", c)
    }

    // ---- operator-keep ---------------------------------------------------------------------------------------------------

    private val entry = "Going first you open a starter 74.2% of the time."
    private val line = Play("line-7", Play.Kind.LINE, "Scout into the Tower", needs = listOf("Made-up Scout"), steps = listOf(Step("Made-up Scout", "Normal Summon")), endBoard = "Made-up Tower", confidence = Play.Confidence.VERIFIED)
    private fun ran(p: Play, deck: String = "P2") = p.copy(check = Check(Check.ENGINE, 5, entry = LinePrint.of(p), deck = deck))

    private fun keep(): ParityLane {
        val c = ParityAiCourse.Cases()
        val outside = listOf("web_fetch https://page.example/guide", "a\nb")
        val play = Play.serializer()
        fun write(kind: String, resource: String, added: List<String> = emptyList(), removed: List<String> = emptyList(), entries: List<CrewWrite.EntryChange> = emptyList(), from: List<String> = outside) = CrewWrite(1, "t1", "worker", "memory", resource, "Added", 1_000, "x", kind, added, removed, entries, outside = from)
        fun change(p: Play?, id: String = p?.id ?: "line-7") = CrewWrite.EntryChange(id, null, p?.let { play.text(it) })
        fun said(v: OperatorKeep.Verdict) = list(v.ok, v.why, v.proofs, v.unverified, v.said, v.journal)
        fun judged(w: String, ledger: String, prints: List<String>, unknown: List<Unwatched> = emptyList()) {
            val read = CrewWrite.serializer().of(w) ?: return
            c.ask("write", { put("write", w); put("ledger", ledger); put("prints", strs(prints)); put("unknown", strs(unknown.map { it.name })) }, said(OperatorKeep.crewWrite(read, Ledger.read(ledger), prints.toSet(), unknown.toSet())))
        }
        fun ledger(vararg p: Proven) = Ledger.write(p.toList())
        fun proven(status: Proven.Status = Proven.Status.CHECKED, vararg p: Proof) = Proven(entry, p.toList(), status)
        val good = Proof("hand_odds", "{\"cards\":\"Made-up Scout\",\"and\":\"${"x".repeat(60)}\"}", "74.2%", 1, "P2")
        val ledgers = listOf("[]", ledger(proven(p = arrayOf(good))), ledger(proven(p = arrayOf(good.copy(deck = "P1")))), ledger(proven(p = arrayOf(good.copy(deck = " ")))), ledger(proven()), ledger(proven(p = arrayOf(good, good.copy(code = "odds@v1#0")))), ledger(proven(p = arrayOf(good.copy(tool = "world_run")))), ledger(proven(p = arrayOf(good)), proven(Proven.Status.STALE, good)), ledger(proven(Proven.Status.QUOTED, good)), ledger(proven(Proven.Status.ESTIMATE)), ledger(proven(Proven.Status.CONTRADICTED, good)), ledger(proven(Proven.Status.STALE, good), proven(p = arrayOf(good, good))), ledger(proven(p = arrayOf(good, good.copy(deck = "P1")))))
        val plays = listOf(ran(line), ran(line, "P1"), ran(line, ""), line, ran(line).copy(title = "Changed since"), ran(line).copy(confidence = Play.Confidence.STATED), ran(line).copy(steps = emptyList()), line.copy(check = Check(Check.ENGINE, 5, entry = "other", deck = "P2")), line.copy(kind = Play.Kind.DECISION, check = Check("person", 6)), line.copy(id = "x", check = Check("person", 6)))
        val writes = listOf(
            write(CrewWrite.MEMORY, "guide:d1", listOf(entry)), write(CrewWrite.MEMORY, "guide:d1", listOf(entry, entry)), write(CrewWrite.MEMORY, "guide:d1", listOf(entry, "The deck loves the long game ${"on ".repeat(40)}.")), write(CrewWrite.MEMORY, "guide:d1", listOf("Opens 55% of hands.")), write(CrewWrite.MEMORY, "guide:d1", listOf(entry), listOf("gone")), write(CrewWrite.MEMORY, "guide:d1"), write(CrewWrite.MEMORY, "deck:d1", listOf(entry)), write(CrewWrite.MEMORY, "guide", listOf(entry)),
            write(CrewWrite.FILE, "code:d1"), write("newer", "guide:d1"), write(CrewWrite.PLAYBOOK, "playbook:d1"), write(CrewWrite.PLAYBOOK, "playbook:d1", entries = listOf(change(null))), write(CrewWrite.PLAYBOOK, "playbook:d1", entries = listOf(CrewWrite.EntryChange("line-9", null, "{torn"))), write(CrewWrite.PLAYBOOK, "playbook:d1", entries = listOf(change(ran(line)), change(ran(line)), change(ran(line).copy(id = "line-8")))),
        ) + plays.map { write(CrewWrite.PLAYBOOK, "playbook:d1", entries = listOf(change(it))) }
        val w = CrewWrite.serializer()
        val prints = listOf(listOf("P2"), listOf("P1", "P0"), emptyList())
        for (x in writes) { for (u in listOf(emptyList(), listOf(Unwatched.ARRIVED), Unwatched.entries.reversed())) for (p in prints) judged(w.text(x), ledgers[1], p, u); judged(w.text(x.copy(outside = emptyList())), ledgers[0], prints[0]); judged(w.text(x.copy(outside = emptyList())), ledgers[1], prints[0], listOf(Unwatched.NOT_BEGUN_HERE)) }
        for (l in ledgers) for (p in prints) { judged(w.text(writes[0]), l, p, listOf(Unwatched.ARRIVED)); judged(w.text(writes[0]), l, p) }
        ParityStir.documents("kept writes", writes.map { w.text(it) }).forEach { judged(it, ledgers[1], prints[0], listOf(Unwatched.ARRIVED)) }
        ParityStir.documents("kept ledgers", ledgers).forEach { judged(w.text(writes[0]), it, prints[0], listOf(Unwatched.ARRIVED)) }

        fun draft(t: String, p: List<String>) = DraftCodec.read(t)?.let { d -> c.ask("draft", { put("draft", t); put("prints", strs(p)) }, said(OperatorKeep.draft(d, p.toSet()))) }
        fun op(p: Play) = DraftOp("add", p.id, null, play.text(p))
        fun run(o: DraftOp, deck: String?, ok: Boolean = true, n: Int = 1) = DraftRun(n, "playbook_check", o.id, DraftCodec.play(o.after)?.let(LinePrint::of).orEmpty(), ok, if (ok) "verified" else "stopped", check = deck?.let { Check(Check.ENGINE, 5, deck = it) })
        val o = op(line); val base = Draft("u1", resource = "playbook:d1", outside = outside)
        val drafts = listOf(base.copy(ops = listOf(o), runs = listOf(run(o, "P2"), run(o, "P2", n = 2))), base, base.copy(ops = listOf(o)), base.copy(outside = emptyList(), ops = listOf(o)), base.copy(ops = listOf(o), runs = listOf(run(o, "P1"), run(o, "P2", n = 2))), base.copy(ops = listOf(o), runs = listOf(run(o, "P2", ok = false))), base.copy(ops = listOf(o), runs = listOf(run(o, null), run(o, " "))), base.copy(ops = listOf(o, DraftOp("add", "bad", null, "{")), runs = listOf(run(o, "P2"))), base.copy(ops = listOf(op(ran(line)), op(ran(line).copy(id = "line-8")))), base.copy(ops = listOf(op(ran(line, "P1")))))
        for (d in drafts) for (p in prints + listOf(listOf(" "))) draft(DraftCodec.write(d), p)
        ParityStir.documents("kept drafts", drafts.map(DraftCodec::write)).forEach { draft(it, prints[0]) }

        fun first(targets: List<String>, since: Long, calls: List<OperatorCall>) = c.ask("read first", { put("targets", strs(targets)); put("since", since); put("calls", calls.joinToString("\n", transform = OperatorLog::line)) }, opt(OperatorKeep.readFirst(targets.toSet(), since, calls)))
        val read = OperatorCall(10, "here", "::1", "desk_runs", reads = listOf("crew:c1", "study:c1"))
        listOf(9L, 10, 11).forEach { s -> first(listOf("crew:c1"), s, listOf(read)); first(listOf("crew:c2", "study:c1"), s, listOf(read.copy(ok = false), read.copy(at = s))); first(emptyList(), s, listOf(read)) }

        // The evidence a write of Claude's is judged on.
        fun evidence(steps: List<List<Any?>>) {
            var clock = 0L
            val x = OperatorEvidence { clock }
            c.ask("evidence", { put("steps", list(steps)) }, list(steps.map { a ->
                clock = a[1] as Long
                when (a[0]) {
                    "keep" -> { x.kept(a[2] as String, Part.ToolUse(a[3] as String, "hand_odds", obj("{\"n\":1}")), Part.ToolResult(a[3] as String, "hand_odds", "74.2%", a[4] as Boolean, queued = listOf("the person's"))); JsonNull }
                    "fill" -> { repeat(a[3] as Int) { x.kept(a[2] as String, Part.ToolUse("f$it", "t", obj("{}")), Part.ToolResult("f$it", "t", "x")) }; JsonNull }
                    "scopes" -> { repeat(a[2] as Int) { x.kept("s$it", Part.ToolUse("f$it", "t", obj("{}")), Part.ToolResult("f$it", "t", "x")) }; JsonNull }
                    "turns" -> JsonPrimitive(ListSerializer(ChatTurn.serializer()).text(x.turns(a[2] as String)))
                    else -> JsonPrimitive(x.size(a[2] as String))
                }
            }))
        }
        val ttl = OperatorEvidence.TTL_MS
        evidence(listOf(listOf("turns", 0L, "desk"), listOf("keep", 0L, "desk", "a", false), listOf("keep", 1L, " ", "b", false), listOf("keep", 1L, "desk", "c", true), listOf("keep", 2L, "guide", "d", false), listOf("turns", 2L, ""), listOf("size", 2L, "guide"), listOf("size", ttl, "desk"), listOf("size", ttl + 1, "desk"), listOf("size", ttl + 2, "desk"), listOf("size", ttl + 2, "guide"), listOf("size", 1L, "guide")))
        evidence(listOf(listOf("fill", 0L, "desk", 401), listOf("size", 0L, "desk"), listOf("scopes", 0L, 19), listOf("size", 0L, "desk"), listOf("scopes", 0L, 20), listOf("size", 0L, "desk"), listOf("size", 0L, "s0")))
        evidence(listOf(listOf("scopes", 0L, 20), listOf("size", 0L, "s0"), listOf("keep", 0L, "new", "a", false), listOf("size", 0L, "s0"), listOf("size", 0L, "s1"), listOf("size", 0L, "s2")))
        listOf(null, "", " ", " a ", "x".repeat(70), " ${"y".repeat(64)} z").forEach { s -> c.ask("scope", { put("scope", s) }, JsonPrimitive(OperatorEvidence.name(s))) }
        c.ask("fixed", {}, list(OperatorEvidence.DEFAULT, OperatorEvidence.TTL_MS, OperatorEvidence.PER_SCOPE, OperatorEvidence.SCOPES))
        return lane("operator-keep", "operator.OperatorKeep; ai.operator.OperatorEvidence", c)
    }

    // ---- operator-decisions ----------------------------------------------------------------------------------------------

    private fun day(at: Long) = "day ${at / DAY}"
    private fun said(d: Decision) = list(d.at, d.kind, d.subject, d.what, d.outcome, d.who.name, d.source, d.id, d.ops.size, d.value, d.print, d.deck)

    private fun decisions(): ParityLane {
        val c = ParityAiCourse.Cases()
        val now = 100 * DAY
        val proposals = ListSerializer(Proposal.serializer())
        fun entry(n: Int, draft: String, out: JournalOutcome, by: DecidedBy, at: Long = now - 3 * DAY) = JournalEntry(n, at, "camp1", draft, title = if (n % 3 == 0) " " else "Line: \u201cScout\u201d into\nTower", outcome = out, by = by, deck = "d1")
        val bys = listOf(DecidedBy(person = DecidedBy.DESK), DecidedBy(person = DecidedBy.OPERATOR), DecidedBy(person = "phone-1"), DecidedBy(gate = "G3"), DecidedBy(keepers = listOf(Who("a", "b", "m"))), DecidedBy(), DecidedBy(" ", person = " "), DecidedBy("G1", person = "desk"))
        val journal = JournalOutcome.entries.flatMapIndexed { i, o -> bys.mapIndexed { k, b -> entry(i * 10 + k, "u$k", o, b, now - (i * 7L + k) * DAY) } }
        val writes = listOf(CrewWrite.KEPT, CrewWrite.UNDONE, CrewWrite.PENDING, "newer").flatMapIndexed { i, s -> listOf("", "Claude, for you at the desk; verified: x", "claude", "kai: Claude", "Claud, once").mapIndexed { k, why -> CrewWrite(i * 5 + k, "t1", "worker", "memory", listOf("guide:d1", "code", "a:b:c")[k % 3], "Added an entry", now - i * 20 * DAY, "x", CrewWrite.MEMORY, state = s, why = why) } }
        val ops = listOf(ProposalOp("add", "Made-up Scout", 1), ProposalOp("Remove", "Made-up Tower", 1, "extra"))
        val book = listOf(Proposal("p1", "d1", "Scout in", ops, state = Proposal.APPLIED, at = 5, decidedAt = now - DAY, toPrint = "P2"), Proposal("p2", "d1", " ", ops, state = Proposal.DECLINED, at = now - 29 * DAY), Proposal("p3", "d1", "open"), Proposal("p4", "d2", "Else", state = "withdrawn", decidedAt = now + DAY))
        val changes = listOf(SettingChange(now - DAY, "ai.effort", "\"low\"", "\"high\""), SettingChange(now - 31 * DAY, "theme", null, "\"INK\""), SettingChange(now - 2 * DAY, "deckZoom", "1", "1.0"), SettingChange(now - DAY, "x", null, "[${"1,".repeat(60)}1]"))

        /** Every store at once, as the desk reads them. */
        class Stores(val aBook: String, val aJournal: String, val aWrites: String, val aSettings: String, val aCalls: String) {
            fun into(b: kotlinx.serialization.json.JsonObjectBuilder) = listOf("book" to aBook, "journal" to aJournal, "writes" to aWrites, "settings" to aSettings, "calls" to aCalls).forEach { (k, v) -> b.put(k, JsonPrimitive(v)) }
            val all: List<Decision> get() = DecisionLog.proposals(proposals.of(aBook).orEmpty(), "ai/proposals/d1.json") + DecisionLog.swarm(KeepJournal.read(aJournal), "ai/swarm/camp1/journal.jsonl") + DecisionLog.crew("c1", CrewReview.read(aWrites), "ai/crews/c1/wrote.json") + DecisionLog.settings(ClaudeSettings.read(aSettings), "operator/settings.json") + DecisionLog.settingsFromLog(OperatorLog.read(aCalls), "operator/log.jsonl")
        }
        fun stores(decided: List<Proposal> = emptyList(), journal: List<JournalEntry> = emptyList(), writes: List<CrewWrite> = emptyList(), settings: List<SettingChange> = emptyList(), calls: String = "") = Stores(proposals.text(decided), journal.joinToString("\n", transform = KeepJournal::line), CrewReview.write(writes), ClaudeSettings.write(settings, emptyList(), 0), calls)
        fun view(s: Stores, now: Long) = c.ask("view", { s.into(this); put("now", now) }, list(s.all.map(::said), DecisionLog.lines(s.all, now, ::day)))
        val whole = stores(book, journal, writes, changes, logged.joinToString("\n"))
        view(whole, now); view(whole, now + 27 * DAY); view(stores(), now); view(stores(book), now + 29 * DAY - 1); view(stores(book), now + 29 * DAY)
        ParityStir.documents("decided proposals", listOf(whole.aBook)).forEach { view(Stores(it, "", "[]", "{}", ""), now) }
        ParityStir.documents("decided writes", listOf(whole.aWrites)).forEach { view(Stores("[]", "", it, "{}", ""), now) }
        ParityStir.documents("decided settings", listOf(whole.aSettings)).forEach { view(Stores("[]", "", "[]", it, ""), now) }
        ParityStir.documents("decided drafts", journal.take(9).map(KeepJournal::line)).forEach { view(Stores("[]", it, "[]", "{}", ""), now) }
        ParityStir.documents("decided calls", logged.drop(1)).forEach { view(Stores("[]", "", "[]", "{}", it), now) }
        view(stores((118..143).map { Proposal("p$it", "d1", "t".repeat(it), ops, state = Proposal.APPLIED, decidedAt = now - DAY) }), now)
        c.ask("whose", {}, list(DecidedWho.entries.map { list(it.name, it.words, it.kais) }, DecisionLog.KINDS))

        fun refused(r: OperatorLock.Refusal?) = opt(r?.said)
        for (ago in listOf(-DAY, 0, 3 * DAY, 30 * DAY - 1, 30 * DAY)) for (b in bys) {
            val s = stores(journal = listOf(entry(1, "u1", JournalOutcome.HELD, b, now - ago), entry(2, "u2", JournalOutcome.KEPT, b, now - ago)))
            c.ask("swarm", { s.into(this); put("now", now) }, list(listOf("u1", "u2", "u3").flatMap { d -> listOf(JournalOutcome.HELD, JournalOutcome.KEPT).map { o -> refused(DecisionLaw.swarm(d, o.word, s.all, now)) } }))
        }
        val again = stores(journal = listOf(entry(1, "u1", JournalOutcome.KEPT, bys[4]), entry(2, "u1", JournalOutcome.UNDONE, bys[0]), entry(3, "u4", JournalOutcome.KEPT, bys[0]), entry(4, "u4", JournalOutcome.UNDONE, bys[1])))
        c.ask("swarm", { again.into(this); put("now", now) }, list(listOf("u1", "u2", "u3").flatMap { d -> listOf(JournalOutcome.HELD, JournalOutcome.KEPT).map { o -> refused(DecisionLaw.swarm(d, o.word, again.all, now)) } }))

        // A deck's cards, by card: a name or a passcode, an alternate artwork the card itself.
        val names = mapOf("Made-up Scout" to 900000001, "900000001" to 900000001, "900000011" to 900000011, "Made-up Tower" to 900000002, "Made-up Wall" to 900000003)
        fun canonical(id: CardId) = if (id.value == 900000011) CardId(900000001) else id
        fun ids(d: Deck) = list(d.main.map { it.value }, d.extra.map { it.value }, d.side.map { it.value })
        fun change(s: Stores, a: Deck, b: Deck, now: Long) = c.ask("deck", { s.into(this); put("before", ids(a)); put("after", ids(b)); put("now", now) }, list(refused(DecisionLaw.deckChange("d1", a, b, s.all, now, { names[it]?.let(::CardId) }, ::canonical)), refused(DecisionLaw.deleting("d1", s.all, now)), refused(DecisionLaw.deleting("d2", s.all, now))))
        fun deck(main: List<Int>, extra: List<Int> = emptyList(), side: List<Int> = emptyList()) = Deck(main.map { CardId(900000000 + it) }, extra.map { CardId(900000000 + it) }, side.map { CardId(900000000 + it) })
        val decks = listOf(deck(listOf(1, 1, 3)), deck(listOf(1, 11, 3)), deck(listOf(1, 3)), deck(listOf(1, 1, 11, 3)), deck(listOf(3), side = listOf(1, 1)), deck(listOf(1, 3), side = listOf(1)), deck(listOf(1, 1, 3), listOf(2)), deck(listOf(1, 1), listOf(3)), deck(emptyList()))
        val kinds = listOf(ProposalOp("add", "Made-up Scout", 1), ProposalOp("REMOVE", "900000011"), ProposalOp("set", "Made-up Scout", 2), ProposalOp("set", "900000001"), ProposalOp("set", "Made-up Scout", Int.MIN_VALUE), ProposalOp("move", "Made-up Scout", section = " Main ", toSection = "SIDE"), ProposalOp("move", "Made-up Scout", section = "side", toSection = "main"), ProposalOp("move", "Made-up Wall", toSection = "extra"), ProposalOp("move", "Made-up Wall", toSection = "hand"), ProposalOp("swap", "Made-up Scout"), ProposalOp("add", "Nobody"), ProposalOp("remove", " Made-up Scout ", section = " Side "), ProposalOp("move", "Made-up Scout", section = "side ", toSection = " main"))
        for (n in 116..123) change(stores(listOf(Proposal("p1", "d1", "t".repeat(n), kinds.take(1), state = Proposal.DECLINED, decidedAt = now - DAY))), decks[2], decks[0], now)
        for (k in kinds) for (state in listOf(Proposal.APPLIED, Proposal.DECLINED)) { val s = stores(listOf(Proposal("p1", "d1", "T", listOf(k), state = state, decidedAt = now - DAY))); for (i in decks.indices) for (j in decks.indices) if ((i + j) % 2 == 1 || i == 0) change(s, decks[i], decks[j], now) }
        listOf(29 * DAY - 1, 29 * DAY, -2 * DAY).forEach { later -> change(stores(book), decks[0], decks[2], now + later) }
        val r = SplitMix(6891)
        repeat(120) { change(stores(List(1 + r.below(4)) { i -> Proposal("p$i", r.pick(listOf("d1", "d1", "d2")), "T$i", List(1 + r.below(3)) { r.pick(kinds) }, state = r.pick(listOf(Proposal.APPLIED, Proposal.DECLINED, "withdrawn")), decidedAt = now - r.pick(listOf(1L, 1, 29, 30, 31)) * DAY) }), r.pick(decks), r.pick(decks), now) }

        val patches = listOf("""{"theme":"INK"}""", """{"theme":"PAPER"}""", """{"ai":{"effort":"low"}}""", """{"ai":null}""", """{"deckZoom":2}""", """{"operator":{"on":false}}""", """{"x":[1]}""", """{"ai.effort":1}""", """{"ai":{"effort":{"a":1}}}""", "{}")
        val nows = listOf("""{"theme":"INK","ai":{"effort":"high"},"deckZoom":1.00}""", """{"theme":"PAPER","ai":{"effort":"low"},"deckZoom":1.5}""", "{}", """{"ai":7,"deckZoom":"1.0"}""")
        for (p in patches) for (n in nows) for (at in listOf(now, now + 29 * DAY)) { val s = stores(settings = changes + SettingChange(now - 3 * DAY, "deckZoom", null, "7") + SettingChange(now - DAY, "operator.on", null, "true")); c.ask("settings", { s.into(this); put("patch", p); put("current", n); put("now", at) }, refused(DecisionLaw.settings(obj(p), obj(n), s.all, at))) }

        val docs = listOf("{}", """{"changes":[]}""", """{"changes":[{"at":5,"path":"a","after":"1"},{"at":3,"path":"b","before":"2","after":"null"}],"later":1}""", "[]", """{"changes":[{"at":5}]}""", """{"changes":null}""")
        (listOf(null) + docs + whole.aSettings + ParityStir.documents("claude settings", docs + whole.aSettings)).forEach { t -> c.ask("kept", { put("text", t) }, list(ClaudeSettings.write(ClaudeSettings.read(t), listOf(SettingChange(4, "c", null, "3")), 30 * DAY + 4), ClaudeSettings.write(ClaudeSettings.read(t), emptyList(), now), ClaudeSettings.write(ClaudeSettings.read(t), emptyList(), 10))) }
        val trees = nows + listOf("""{"a.b":1,"a":{"b":2,"c":{},"d":[{"e":1}]},"n":null,"t":true}""", """{"a":{"b":3},"a.b":2.0}""")
        for (a in trees) for (b in trees) c.ask("changed", { put("before", a); put("after", b) }, list(ClaudeSettings.changes(obj(a), obj(b), 9).map { list(it.at, it.path, it.before, it.after) }, DecisionLog.leaves(obj(a)), listOf("a.b", "a", "a.c", "a.d.0", "ai.effort", "", "n").map { DecisionLog.at(obj(a), it) }))
        listOf(null, "1", "1.0", "\"1\"", " 1", "1e0", "NaN", "x", "true").let { vs -> for (a in vs) for (b in vs) c.ask("same", { put("a", a); put("b", b) }, JsonPrimitive(DecisionLaw.sameValue(a, b))) }
        // What the law says of a record that is there and does not read, and which words are such a record.
        for (t in docs + whole.aSettings.orEmpty() + listOf("", " ", "null", "[]", "{broken")) c.ask("known", { put("text", t) }, ClaudeSettings.known(t)?.size?.let { JsonPrimitive(it) } ?: JsonNull)
        for (s in listOf("ai/proposals/d1.json", "operator/settings.json\n- a row", " ", "x".repeat(700))) c.ask("unread", { put("source", s); put("doing", "deleting the deck") }, JsonPrimitive(DecisionLaw.unread(s, "deleting the deck").said))
        c.ask("fixed", {}, list(DecisionLog.PROPOSAL, DecisionLog.SWARM, DecisionLog.CREW, DecisionLog.SETTING, DecisionLaw.WINDOW_MS, ClaudeSettings.FILE))
        return lane("operator-decisions", "operator: DecisionLog, DecisionLaw, ClaudeSettings", c)
    }

    // ---- operator-digest -------------------------------------------------------------------------------------------------

    private val crewLogs = listOf(
        """{"seq":1,"at":1000,"from":"root","kind":"root-busy"}
{"seq":2,"at":2000,"from":"t1","to":"root","kind":"spawned","text":"study","role":"scout","parent":"root","steps":12,"lane":"api:c1","model":"m1"}
{"seq":3,"at":2100,"from":"t1","kind":"started"}
{"seq":4,"at":2200,"from":"t1","kind":"part","text":"Part \u201c2\u201d"}
{"seq":5,"at":3000,"from":"t1","kind":"spent","input":12000,"output":3049,"costUsd":0.405,"served":"m1-served"}
{"seq":6,"at":3100,"from":"t1","kind":"progress","text":"Hand odds,\nline two"}
{"seq":7,"at":3200,"from":"t2","to":"root","kind":"spawned","text":"x","role":"worker","parent":"root","steps":2}
{"seq":8,"at":3300,"from":"t2","kind":"started"}
{"seq":9,"at":93300,"from":"t2","to":"root","kind":"ended","state":"failed","text":"Stalled: nothing for 10 minutes. \u201cquoted\u201d"}
{"seq":10,"at":93400,"from":"t3","to":"root","kind":"spawned","text":"x","role":"worker","parent":"root","steps":2}
{"seq":11,"at":93500,"from":"t3","to":"person","kind":"waiting","text":"Search the web?"}
{"seq":12,"at":93600,"from":"supervisor","to":"person","kind":"budget","text":"The crew has used 85 %. Go on?","state":"asked"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":6,"from":"t1","kind":"started"}
{"seq":3,"at":7,"from":"t1","kind":"spent","input":999,"output":0}
{"seq":4,"at":9,"from":"t1","kind":"ended","state":"done"}
{"seq":5,"at":10,"from":"t2","kind":"spawned","role":"scout"}
{"seq":6,"at":90000009,"from":"t2","kind":"ended","state":"stopped","text":"Stopped"}
{"seq":7,"at":90000010,"from":"root","kind":"root-idle","why":"it stopped"}
{"seq":8,"at":90000010,"from":"supervisor","kind":"budget","text":"The crew's run is over.","state":"over","why":"its work\nis done"}""",
        """{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":5,"from":"t2","kind":"spawned","role":"scout"}
{"seq":3,"at":5,"from":"t3","kind":"spawned","role":"worker"}
{"seq":4,"at":20,"from":"t1","kind":"ended","state":"failed","text":"First"}
{"seq":5,"at":30,"from":"t2","kind":"ended","state":"failed","text":"Second"}
{"seq":6,"at":30,"from":"t3","kind":"ended","state":"cancelled","text":"Third"}
{"seq":7,"at":40,"from":"t1","kind":"started"}
{"seq":8,"at":41,"from":"t1","kind":"progress","text":"Again"}""",
        """{"seq":1,"at":0,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":1,"from":"t2","kind":"spawned","role":" ","model":"m9"}
{"seq":3,"at":5,"from":"t3","kind":"spawned","role":"scout","model":"m9"}
{"seq":4,"at":5,"from":"t4","kind":"spawned","role":"scout"}
{"seq":5,"at":6,"from":"t5","kind":"spawned","role":"scout"}
{"seq":6,"at":30,"from":"t3","kind":"ended","state":"failed","text":"Third"}
{"seq":7,"at":40,"from":"t2","kind":"ended","state":"failed","text":"  "}
{"seq":8,"at":45,"from":"t4","kind":"ended","state":"failed","text":""}
{"seq":9,"at":50,"from":"t1","kind":"ended","state":"failed","text":"First"}
{"seq":10,"at":60,"from":"t1","kind":"started"}
{"seq":11,"at":70,"from":"t5","kind":"ended","state":"done","text":"fine"}""",
        "", """{"seq":1,"at":5,"from":"supervisor","kind":"budget","text":"Its budget of ${'$'}2 is spent.","state":"stopped"}""",
    )

    private class Told(val from: Long, val to: Long, val crews: List<List<Any?>> = emptyList(), val calls: String = "", val inbox: String = "[]", val book: String = "[]", val journal: String = "", val traces: String = "", val crashes: List<String> = emptyList(), val readers: String = "{}", val alive: String? = null, val knocks: Int = 0, val last: Long = 0, val measures: String = "", val taps: String? = null, val reviews: List<List<String>> = emptyList())

    private fun digest(): ParityLane {
        val c = ParityAiCourse.Cases()
        val now = 1_000 * HOUR
        fun time(t: Long) = "h${t / HOUR}"
        fun crew(log: String, live: Boolean) = CrewFold.fold(CrewLog.read(log), live)
        val inboxes = ListSerializer(InboxMessage.serializer())
        val proposals = ListSerializer(Proposal.serializer())
        fun tell(d: Told) {
            val decisions = DecisionLog.proposals(proposals.of(d.book).orEmpty(), "b") + DecisionLog.swarm(KeepJournal.read(d.journal), "j")
            val input = DigestInput(
                d.from, d.to, d.crews.map { (id, a, b, log, live) -> DigestCrew(id as String, a as Long, b as Long, crew(log as String, live as Boolean)) }, OperatorLog.read(d.calls), inboxes.of(d.inbox).orEmpty(), decisions, TraceBook.read(d.traces),
                d.crashes.mapNotNull(CrashJournal::decode), OperatorReader.read(d.readers), d.alive?.let(OperatorAlive::decode), d.knocks, d.last, d.measures, d.taps?.let(Feedback::read),
                d.reviews.map { (id, name, held) -> OperatorDigest.waits(id, name, ForReview.words(Campaign.RUNNING, held.toInt())) },
            )
            c.ask("digest", { put("from", d.from); put("to", d.to); put("crews", list(d.crews)); put("calls", d.calls); put("inbox", d.inbox); put("book", d.book); put("journal", d.journal); put("traces", d.traces); put("crashes", strs(d.crashes)); put("readers", d.readers); put("alive", d.alive); put("knocks", d.knocks); put("last", d.last); put("measures", d.measures); put("taps", d.taps); put("reviews", list(d.reviews)) }, JsonPrimitive(OperatorDigest.of(input, ::time)))
        }
        val from = now - 24 * HOUR
        tell(Told(from, now)); tell(Told(from, now, reviews = listOf(listOf("c1", "Lanterns", "20")))); tell(Told(from, now, reviews = (1..7).map { listOf("c$it", if (it == 2) " " else "A [name]\n$it", "${20 + it}") })); tell(Told(from, now, last = now - 26 * HOUR, taps = "")); tell(Told(now, from))
        fun call(ago: Long, tool: String, ok: Boolean = true, code: String = "") = OperatorLog.line(OperatorCall(now - ago, "here", "127.0.0.1", tool, ok = ok, code = code))
        fun trace(ago: Long, mode: String, input: Long, output: Long, cost: Double?) = TraceBook.line(RunTrace(id = "r", mode = mode, started = now - ago, usage = Usage(input = input, output = output, cacheRead = input / 2), costUsd = cost))
        fun crash(ago: Long, kind: String, print: String) = CrashJournal.encode(CrashEntry(kind, now - ago, "1.2.11", fingerprint = print))
        fun busy(n: Int, seed: Long): Told {
            val r = SplitMix(seed)
            fun ago() = r.pick(listOf(0L, 1, HOUR, 23 * HOUR, 24 * HOUR, 24 * HOUR + 1, 90 * HOUR))
            fun <T> many(make: (Int) -> T): List<T> = List(r.below(n + 1)) { make(it) }
            return Told(
                from, now, many { list -> listOf(r.pick(listOf("c$list", "a [b]\nc")), now - ago(), now - ago(), r.pick(crewLogs).replace("\"at\":", "\"at\":${if (r.below(2) == 0) "" else "${(now - 3 * HOUR) / 1_000_000}"}"), r.below(2) == 0) },
                many { call(ago(), r.pick(listOf(OperatorTools.CREW, OperatorTools.AI_SAY)), r.below(2) == 0, r.pick(listOf("", OperatorCodes.LOCK, OperatorCodes.LAW))) }.joinToString("\n"),
                inboxes.text(many { i -> InboxMessage(i + 1L, now - ago(), r.pick(listOf("ai_finding", "ai_done", "ai_turn", "notice")), r.pick(listOf("x", "[refused_governor] paused")), from = r.pick(listOf("app", "ai:c1/root"))) }),
                proposals.text(many { i -> Proposal("p$i", "d1", "T", state = r.pick(listOf(Proposal.APPLIED, Proposal.DECLINED)), decidedAt = now - ago()) }),
                many { i -> KeepJournal.line(JournalEntry(i, now - ago(), "c", "u$i", outcome = r.pick(JournalOutcome.entries), by = r.pick(listOf(DecidedBy(person = "desk"), DecidedBy(person = "operator"), DecidedBy(gate = "G1"))))) }.joinToString("\n"),
                many { trace(ago(), r.pick(listOf("", "agent", "duel", " ")), r.pick(listOf(0L, 999, 1_000, 999_999, 1_050_000)), r.pick(listOf(0L, 5, 40_000)), r.pick(listOf(null, null, 0.0, 0.125, 3.1, 0.004))) }.joinToString("\n"),
                many { crash(ago(), r.pick(listOf(CrashEntry.UNCLEAN, CrashEntry.CAUGHT, CrashEntry.GUARD, CrashEntry.NATIVE)), r.pick(listOf("abcdef0123456789", "abcdef012345zzz", "p1", "p2", "p3", "p4", "p5", "p6"))) },
                """{"claude":{"cursor":${r.below(5)},"at":${now - ago()},"every":${r.pick(listOf(0L, HOUR, 6 * HOUR))}},"b\n(c)":{"cursor":99,"at":${r.below(2)}}}""", if (r.below(3) == 0) null else """{"version":"1.2.12","at":${now - 20 * HOUR},"serverAt":${r.pick(listOf(0L, now - 20 * HOUR))}}""", r.pick(listOf(0, 7)), r.pick(listOf(0L, now - 26 * HOUR)), r.pick(listOf("", " ", "1.2.12: fine")),
                if (r.below(3) == 0) null else many { i -> Feedback.line(Tap("t$i", now - ago(), "crew:c1/$i", r.pick(listOf(Feedback.GOOD, Feedback.NOT_NOW)))) }.joinToString("\n"),
            )
        }
        // More ended than are named, and a reason too long to give whole.
        fun ends(why: String) = """{"seq":1,"at":${now - HOUR},"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":${now - HOUR},"from":"t1","kind":"ended","state":"failed","text":"$why"}
{"seq":3,"at":${now - HOUR},"from":"supervisor","kind":"budget","text":"x","state":"over","why":"$why"}"""
        for (n in listOf(0, 1, 3)) tell(Told(from, now, (1..OperatorDigest.NAMED + n).map { listOf("c$it", now - HOUR, now - HOUR, ends(if (it % 4 == 3) "  " else "w".repeat(119 + it % 4)), false) }))
        for (n in listOf(0L, 1, 999, 1_000, 1_001, 1_999, 999_999, 1_000_000, 1_099_999, 1_100_000, 99_100_000)) tell(Told(from, now, traces = trace(HOUR, "", 0, n, null)))
        for (usd in listOf(0.01, 0.994, 101.0, 202.02)) tell(Told(from, now, traces = trace(HOUR, "", 0, 5, usd)))
        tell(Told(from, now, last = 1, knocks = 1, alive = """{"version":"1","at":5,"serverAt":1}""", readers = """{"a":{"cursor":0,"at":1}}"""))
        // Every crew's log, its own times moved into the window.
        for (log in crewLogs) for (live in listOf(true, false)) {
            val moved = Regex("\"at\":(\\d+)").replace(log) { m -> "\"at\":${now - 3 * HOUR + m.groupValues[1].toLong().coerceAtMost(HOUR)}" }
            tell(Told(from, now, listOf(listOf("c1", now - HOUR, now - HOUR, moved, live))))
        }
        repeat(60) { i -> tell(busy(listOf(1, 3, 9)[i % 3], 6_900L + i)) }
        ParityStir.made("digests", 3) { i, _ -> listOf(busy(7, 70_000L + i)) }.forEach(::tell)
        listOf(-5L, 0, 59_999, MIN, 59 * MIN, HOUR, 61 * MIN, 121 * MIN, 181 * MIN, 6 * HOUR - 1, 6 * HOUR + MIN, 48 * HOUR - 1, 48 * HOUR, 49 * HOUR, 72 * HOUR).forEach { ms -> c.ask("hours", { put("ms", ms) }, list(OperatorDigest.hours(ms), CheckIns.grace(ms))) }

        val every = listOf(0L, -1, 10 * MIN, HOUR, 6 * HOUR)
        for (e in every) for (late in listOf(-1L, 0, 15 * MIN, 15 * MIN + 1, e / 4, e / 4 + 1)) { val t = """{"a":{"cursor":1,"at":${now - e - late},"every":$e},"b":{"at":0,"every":5},"c \u201cd\u201d":{"at":1,"every":${HOUR}},"${"e".repeat(45)}":{"at":1,"every":1}}"""; c.ask("missed", { put("readers", t); put("now", now) }, list(CheckIns.missed(OperatorReader.read(t), now).map { list(it.reader, it.last, it.every, it.late, CheckIns.key(it), CheckIns.words(it, ::time)) })) }
        val marks = listOf("{}", """{"said":["a","b","a"],"dismissed":["k"],"later":1}""", "x", """{"said":null}""", """{"said":[${(1..200).joinToString(",") { "\"m$it\"" }}]}""")
        (listOf(null) + marks + ParityStir.documents("check-in marks", marks)).forEach { t -> val m = CheckIns.read(t); c.ask("marks", { put("text", t) }, list(CheckIns.write(m), CheckIns.write(m.said("a")), CheckIns.write(m.dismissed("k")))) }

        fun brief(log: String, live: Boolean, now: Long) = c.ask("brief", { put("log", log); put("live", live); put("now", now) }, JsonPrimitive(RunsBrief.crew("c1", crew(log, live), now)))
        for (l in crewLogs) for (live in listOf(true, false)) for (n in listOf(0L, 93_700L, 1_200_000L)) brief(l, live, n)
        listOf(0L, 994, 995, 1_000, 1_049, 1_050, 1_950, 123_456, 9_999_999).forEach { t -> listOf("", ",\"costUsd\":0.0", ",\"costUsd\":0.005", ",\"costUsd\":12.344999").forEach { usd -> brief("""{"seq":1,"at":5,"from":"t1","kind":"spawned","role":"scout"}
{"seq":2,"at":6,"from":"t1","kind":"spent","input":$t,"output":5$usd}""", true, 30_005) } }
        ParityStir.texts("brief logs", crewLogs, listOf("\"at\":", "\"kind\":\"ended\"", "\"state\":\"failed\"", "\"why\":\"x\"", "\n", "\"from\":\"t2\"")).forEach { brief(it, it.length % 2 == 0, 200_000) }
        c.ask("fixed", {}, list(OperatorDigest.NAMED, CheckIns.HOUR_MS, CheckIns.MAX_HOURS, CheckIns.FILE, RunsBrief.PROGRESS, RunsBrief.WHY))
        return lane("operator-digest", "operator: OperatorDigest, CheckIns, RunsBrief", c)
    }

    // ---- operator-measures -----------------------------------------------------------------------------------------------

    private fun measures(): ParityLane {
        val c = ParityAiCourse.Cases()
        val exams = ListSerializer(ExamRun.serializer())
        val games = ListSerializer(TestGame.serializer())
        class Deck(val id: String, val name: String, val exams: String, val games: String)
        fun report(hours: String, crashes: List<String>, traces: String, decks: List<Deck>) {
            val input = PairedMeasures.Input(RunHours.read(hours), crashes.mapNotNull(CrashJournal::decode), TraceBook.read(traces), decks.map { PairedMeasures.Deck(it.id, it.name, ExamLog.read(it.exams), games.of(it.games).orEmpty()) })
            c.ask("report", { put("hours", hours); put("crashes", strs(crashes)); put("traces", traces); put("decks", list(decks.map { list(it.id, it.name, it.exams, it.games) })) }, list(PairedMeasures.report(input, ::day), PairedMeasures.latest(input, ::day), PairedMeasures.releases(input).map { r -> list(r.span.version, r.crashed.wins, r.crashed.games, r.fingerprints, r.new, r.runs, r.failed.wins, r.refusals, r.priced, r.costUsd) }))
        }
        fun hours(vararg v: List<Any>) = RunHours.write(RunHours(v.map { (name, launches, minutes, first, last) -> RunHours.Span(name as String, launches as Int, (minutes as Int).toLong(), first as Long, last as Long) }))
        fun crash(version: String, session: String, id: String, at: Long = 0, print: String = "") = CrashJournal.encode(CrashEntry(CrashEntry.UNCLEAN, at, version, session = session, id = id, fingerprint = print, headline = "IGNORE"))
        fun run(at: Long, end: String = RunTrace.DONE, cost: Double? = 0.02, refused: Int = 0) = TraceBook.line(RunTrace(started = at, ended = at + 1, end = end, costUsd = cost, tools = List(refused) { RunTrace.ToolCall("t", refused = true) }))
        fun sitting(at: Long, firsts: Int, asked: Int, playbook: Int, version: Int = 1, control: Boolean = false) = ExamRun(at, "d1", playbook = playbook, version = version, control = control, answers = (0 until asked).map { ExamAnswer("a$it", 1, 1, 1, listOf("Card"), first = it < firsts) })
        fun game(i: Int, print: String?, win: Boolean, by: String? = null, source: String? = null) = TestGame("g$i", i.toLong() * HOUR, "d1", "o", "O", TestGame.FIRST, result = if (win) TestGame.WIN else TestGame.LOSS, deckPrint = print, by = by, source = source)
        val two = hours(listOf("1.2.20", 20, 600, 1 * DAY, 2 * DAY), listOf("1.2.21", 12, 59, 3 * DAY, 4 * DAY), listOf("unknown", 5, 5, 0L, 9 * DAY))
        val crashes = listOf(crash("1.2.20", "s1", "aaa"), crash("1.2.20", "s1", "aaa"), crash("1.2.20", "s2", "bbb"), crash("1.2.21", "t1", "ccc"), crash("1.2.21", "", " ", 7, "fff"), crash("1.2.21", " ", "", 7), crash("1.2.21", "", "aaa", 8)) + (1..5).map { crash("1.2.21", "t1", "z\ud83c\udccf$it".take(3) + "$it") }
        val traces = ((0 until 30).map { run(1 * DAY + it * (HOUR / 2), refused = it % 3) } + (0 until 25).map { run(3 * DAY + it * HOUR, if (it < 2) RunTrace.FAILED else RunTrace.DONE, if (it % 2 == 0) 0.0175 else null) } + run(2 * DAY + 5 * MIN) + run(2 * DAY + 5 * MIN + 1) + run(0)).joinToString("\n")
        val sat = exams.text(listOf(sitting(3 * DAY, 3, 5, 50), sitting(DAY, 6, 20, 30), sitting(2 * DAY, 14, 20, 45), sitting(4 * DAY, 9, 10, 60), sitting(5 * DAY, 9, 12, 61, 2), sitting(6 * DAY, 12, 12, 70, 2), sitting(6 * DAY, 1, 12, 0, 2, control = true), sitting(7 * DAY, 0, 12, 71, 2), sitting(8 * DAY, 1, 12, 72, 2)))
        val played = games.text((0 until 10).map { game(it, "p1", it < 4) } + (10 until 20).map { game(it, "p2", it < 18) } + (20 until 40).map { game(it, "p2", false, TestGame.BY_AI) } + (40 until 47).map { game(it, null, true) } + (47 until 60).map { game(it, "p3, x", it % 2 == 0, source = if (it % 5 == 0) "ai-vs-ai" else null) })
        val decks = listOf(Deck("d1", "Made-up\ndeck \u201cone\u201d", sat, played), Deck("d2", " ", "[]", played), Deck("d3", "None", "[]", "[]"), Deck("d4", "Four", sat, "[]"))
        report("", emptyList(), "", emptyList()); report(two, crashes, traces, decks); report(two, emptyList(), "", decks.take(1))
        report(hours(listOf("1.3.0", 1, 30, DAY, DAY)), listOf(crash("1.3.0", "s", "x"), crash("1.3.0", "t", "y")), run(DAY), emptyList())
        report(hours(listOf("1.3.0", 1, 30, DAY, DAY), listOf("1.3.1", 1, 30, 2 * DAY, 2 * DAY)), listOf("z\ud83c\udccf", "z\ue000", "x").map { crash("1.3.1", "s$it", it, print = it) } + crash("1.3.0", "s", "x", print = "x"), run(DAY), emptyList())
        report(hours(*(1..9).map { listOf<Any>("1.$it", 10, 60 * it + 1, it * DAY, it * DAY + HOUR) }.toTypedArray()), (1..9).flatMap { v -> (1..v).map { crash("1.$v", "s$it", "x${it % 3}") } }, (1..9).flatMap { v -> (0 until 19 + v % 3).map { run(v * DAY + it, if (it < v) RunTrace.FAILED else RunTrace.DONE, null) } }.joinToString("\n"), emptyList())
        report("""{"versions":[{"version":"a","launches":12,"first":5,"last":9},{"version":"a","launches":12,"first":5,"last":9},{"version":"b","launches":11,"first":5,"last":99}]}""", listOf(crash("a", "x", "i")), (0 until 21).joinToString("\n") { run(5L + it % 9) }, emptyList())
        // Out of their order, a launch short of what is counted, and as many new crashes as are named and one more.
        for (more in listOf(emptyList(), listOf("c"))) report(
            hours(listOf("1.3.1", 12, 60, 2 * DAY, 2 * DAY), listOf("1.3.0", 9, 61, DAY, DAY)),
            (listOf("z\ue000", "z\ud83c\udccf", "b", "a") + more).mapIndexed { i, p -> crash("1.3.1", "s$i", p) } + crash("1.3.1", "t", " ", print = " ") + crash("1.3.0", "s", "x"),
            (0 until 20).joinToString("\n") { run(2 * DAY + it, cost = if (it == 7) 0.5 else null) }, emptyList(),
        )
        report(hours(listOf("1.3.2-${"x".repeat(40)}", 10, 5, DAY, DAY)), emptyList(), "", emptyList())
        report("", emptyList(), "", listOf(Deck("d1", "One", exams.text(listOf(sitting(DAY, 5, 10, 10), sitting(2 * DAY, 10, 10, 20))), games.text((0 until 16).map { game(it, if (it < 8) "p".repeat(30) else "q", it >= 8) }))))
        ParityStir.documents("measured hours", listOf(two)).forEach { report(it, crashes, traces, emptyList()) }
        ParityStir.documents("measured exams", listOf(sat)).forEach { report("", emptyList(), "", listOf(Deck("d1", "One", it, "[]"))) }
        ParityStir.documents("measured games", listOf(played)).forEach { report("", emptyList(), "", listOf(Deck("d1", "One", "[]", it))) }

        fun kept(t: String?, steps: List<List<Any?>>) = c.ask("hours", { put("text", t); put("steps", list(steps)) }, RunHours.read(t).let { h0 -> var h = h0; list(RunHours.write(h0), steps.map { (v, now, minutes) -> h = if (minutes == null) h.launched(v as String, now as Long) else h.ticked(v as String, now as Long, minutes as Long); RunHours.write(h).let { if (it.length > 2_000) held(it) else it } }) })
        val docs = listOf("{}", """{"versions":[{"version":"1.2.21","launches":1,"first":1},{"version":"1.2.21","launches":5,"first":9}]}""", "{broken", """{"versions":[{"version":"1.2.21","launches":2,"minutes":5,"first":100,"last":90},{"version":" ","first":-5}],"later":1}""", """{"versions":[{"launches":2}]}""", two, """{"versions":[{"version":"x","launches":2147483647,"minutes":9223372036854775807,"first":0}]}""")
        val steps = listOf(listOf("1.2.21", 100L, null), listOf("1.2.21", 160L, 1L), listOf(" 1.2.21 ", 150L, 2L), listOf("", 50L, null), listOf("x", 70L, null), listOf("x", 71L, 1L), listOf("1.2.22", 300L, null))
        (listOf(null, " ") + docs + ParityStir.documents("run hours", docs)).forEach { kept(it, steps) }
        kept(RunHours.write(RunHours((1..400).map { RunHours.Span("v$it", first = it.toLong()) })), listOf(listOf("new", 5L, null), listOf("v400", 9L, 1L)))
        val spans = listOf(RunHours.Span("a", first = 10, last = 20), RunHours.Span("b", first = 10, last = 30), RunHours.Span("c", first = 25, last = 25))
        val slack = PairedMeasures.SLACK_MS
        listOf(9L, 10, 24, 25, 20 + slack, 21 + slack, 25 + slack, 26 + slack, 30 + slack, 31 + slack).forEach { t -> c.ask("version at", { put("at", t) }, opt(PairedMeasures.versionAt(spans, t)?.version)) }
        c.ask("fixed", {}, list(PairedMeasures.MIN_LAUNCHES, PairedMeasures.MIN_RUNS, PairedMeasures.MIN_ASKED, PairedMeasures.MIN_GAMES, PairedMeasures.SLACK_MS, PairedMeasures.RELEASES, PairedMeasures.SITTINGS, RunHours.FILE, RunHours.UNKNOWN, RunHours.KEEP))
        return lane("operator-measures", "operator: PairedMeasures, RunHours", c)
    }
}

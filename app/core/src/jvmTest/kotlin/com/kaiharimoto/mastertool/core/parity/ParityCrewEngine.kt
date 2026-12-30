package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.crew.ClaimBoard
import com.kaiharimoto.mastertool.core.ai.crew.CrewBounds
import com.kaiharimoto.mastertool.core.ai.crew.CrewBudget
import com.kaiharimoto.mastertool.core.ai.crew.CrewEngine
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

/*
 * R6.5a, `crew-engine`: a crew's supervisor under a clock of the test's own. A script says what the root does and what each
 * task's work does, step by step and each at its time; what is held is every entry of the log in its order and at its time,
 * what each call was answered, and the crew as it stands at the end. Half the scripts are written, half are drawn from a
 * fixed source, and some take up the log another left, cut short anywhere. Every brief, card and connection is made up.
 */
@OptIn(ExperimentalCoroutinesApi::class)
internal object ParityCrewEngine {
    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt

    /** A role that starts others, as no shipped role does. */
    val LEAD: AgentRole = Roles.SCOUT.copy(name = "lead", spawns = linkedSetOf("scout", "worker", "lead"), steps = 9, mostSteps = 20)

    private fun role(name: String): AgentRole? = when (name) { "lead" -> LEAD; "scout" -> Roles.SCOUT; "worker" -> Roles.WORKER; "keeper" -> Roles.KEEPER; else -> null }

    private fun double(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull

    fun usage(u: Usage): JsonElement = buildJsonArray { listOf(u.input, u.output, u.cacheRead, u.cacheWrite).forEach { add(JsonPrimitive(it)) }; add(double(u.costUsd)) }

    fun view(t: TaskView): JsonElement = buildJsonArray {
        listOf(t.id, t.parent, t.role, t.brief, t.state.word, t.progress, t.report, t.why, t.lane, t.model, t.served, t.part).forEach { add(JsonPrimitive(it)) }
        add(JsonPrimitive(t.steps)); add(usage(t.spent)); add(JsonPrimitive(t.spawnedAt)); add(t.endedAt?.let { JsonPrimitive(it) } ?: JsonNull)
        add(JsonPrimitive(t.resumable)); add(opt(t.waitingOn)); add(strs(t.claims)); add(opt(t.waitingFor))
    }

    fun snapshot(s: CrewSnapshot): JsonElement = buildJsonObject {
        put("tasks", buildJsonArray { s.tasks.forEach { add(view(it)) } }); put("spent", usage(s.spent)); put("seq", s.lastSeq); put("profile", opt(s.profile?.let(RunProfile::encode)))
        put("limit", opt(s.limit)); put("asking", opt(s.asking)); put("overrun", usage(s.overrun)); put("begun", s.begunAt); put("unpriced", s.unpriced); put("paused", s.pausedMs)
        put("over", s.over); put("why", opt(s.overWhy))
    }

    private fun JsonArray.word(i: Int): String = this[i].jsonPrimitive.content
    private fun JsonArray.ms(i: Int): Long = this[i].jsonPrimitive.long
    private fun JsonArray.words(i: Int): List<String> = this[i].jsonArray.map { it.jsonPrimitive.content }
    private fun JsonArray.maybe(i: Int): String? = getOrNull(i)?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
    private fun JsonArray.spend(i: Int): Usage = this[i].jsonArray.let { u -> Usage(u.ms(0), u.ms(1), u.ms(2), u.ms(3), u[4].jsonPrimitive.doubleOrNull) }

    /** One script played: the crew's log and all that was said. */
    private class Play(private val script: JsonObject, private val scope: TestScope) {
        private val said = ArrayList<JsonElement>()
        private val works = script["works"]?.jsonObject ?: JsonObject(emptyMap())
        private val gone = script["gone"]?.jsonArray?.map { it.jsonPrimitive.content }.orEmpty()
        private val leaps = script["leaps"]?.jsonArray?.map { it.jsonArray }.orEmpty()

        /** The computer's clock, which a script may let leap. */
        private val now get() = scope.testScheduler.currentTime.let { at -> at + leaps.filter { it.ms(0) <= at }.sumOf { it.ms(1) } }
        private lateinit var e: CrewEngine
        private var board: ClaimBoard? = null
        private val kept = ArrayList<CrewEntry>()

        private fun say(who: String, what: JsonElement) { said.add(JsonArray(listOf(JsonPrimitive(now), JsonPrimitive(who), what))) }
        private fun say(who: String, what: String?) = say(who, opt(what))

        private suspend fun start(who: String, st: JsonArray) {
            val a = st[1].jsonObject
            fun word(k: String) = a[k]?.jsonPrimitive?.content
            val s = e.spawn(
                word("parent") ?: who, word("by")?.let(::role) ?: if (who == CrewEntry.ROOT) null else LEAD, role(word("role") ?: "scout"), word("brief") ?: "Look at ${word("work")}", a["steps"]?.jsonPrimitive?.int, word("lane") ?: "api", word("model").orEmpty(),
                a["claims"]?.jsonArray?.map { c -> c.jsonPrimitive.content.let { Claim(it.removePrefix("write ").removePrefix("read "), it.startsWith("write ")) } }.orEmpty(), a["wait"]?.jsonPrimitive?.boolean ?: true,
            ) { w -> work(word("work").orEmpty(), w) }
            say(who, JsonArray(listOf(opt(s.task), opt(s.refused))))
        }

        private suspend fun waited(who: String, st: JsonArray) =
            say(who, buildJsonArray { e.wait(st.words(1), st[2].jsonPrimitive.boolean, st.ms(3), who).forEach { add(view(it)) } })

        private fun entries(xs: List<CrewEntry>) = strs(xs.map(CrewLog::line))

        private suspend fun work(name: String, w: CrewEngine.Work): CrewEngine.Outcome {
            say(w.task, strs(listOf(w.task, w.role.name, w.brief, "${w.steps}", w.parent, w.lastPart)))
            for (x in works[name]?.jsonArray.orEmpty()) {
                val st = x.jsonArray
                when (val op = st.word(0)) {
                    "sleep" -> delay(st.ms(1))
                    "deaf" -> withContext(NonCancellable) { delay(st.ms(1)) }
                    "hang" -> awaitCancellation()
                    "part" -> w.part(st.word(1))
                    "full" -> w.transcriptFull()
                    "progress" -> w.progress(st.word(1))
                    "spent" -> w.spent(st.spend(1), st.maybe(2).orEmpty())
                    "draft" -> w.draft(st.word(1))
                    "called" -> say(w.task, JsonPrimitive(w.called(st.word(1))))
                    "tool" -> try {
                        w.tool { delay(st.ms(1)); st.maybe(2)?.let { throw IllegalStateException(it) } }
                        say(w.task, "used")
                    } catch (c: CancellationException) { throw c } catch (t: Exception) { say(w.task, t.message) }
                    "limited" -> say(w.task, w.limited)
                    "unread" -> say(w.task, JsonPrimitive(w.unread()))
                    "inbox" -> say(w.task, entries(w.inbox()))
                    "asks" -> e.waiting(w.task, st.word(1))
                    "spawn" -> start(w.task, st)
                    "wait" -> waited(w.task, st)
                    "send" -> say(w.task, e.send(w.task, st.word(1), st.word(2)))
                    "fail" -> throw IllegalStateException(st.maybe(1))
                    "return" -> return CrewEngine.Outcome(st.word(1), st.maybe(2), st.maybe(3).orEmpty())
                    else -> error("no such step: $op")
                }
            }
            return CrewEngine.Outcome("")
        }

        private suspend fun root(st: JsonArray) {
            val root = CrewEntry.ROOT
            when (val op = st.word(0)) {
                "sleep" -> delay(st.ms(1))
                "spawn" -> start(root, st)
                "wait" -> waited(root, st)
                "wait-stopped" -> { val j = scope.launch(start = CoroutineStart.UNDISPATCHED) { waited(root, st) }; delay(st.ms(4)); j.cancel(); j.join() }
                "tool" -> say(root, e.beforeRootTool())
                "tool-stopped" -> { val j = scope.launch(start = CoroutineStart.UNDISPATCHED) { say(root, e.beforeRootTool()) }; delay(st.ms(1)); j.cancel(); j.join() }
                "spent" -> e.rootSpent(st.spend(1))
                "busy" -> e.rootBusy()
                "done" -> e.rootDone(st.maybe(1))
                "taken" -> e.takenUp(st[1].jsonPrimitive.content == "true")
                "cancel" -> say(root, JsonPrimitive(e.cancel(st.words(1))))
                "cancel-all" -> say(root, JsonPrimitive(e.cancelAll()))
                "send" -> say(root, e.send(st.word(1), st.word(2), st.word(3)))
                "answered" -> e.answered(st.word(1), st[2].jsonPrimitive.boolean)
                "inbox" -> say(root, entries(e.inbox(st.word(1))))
                "unread" -> say(root, JsonPrimitive(e.unread(st.word(1))))
                "resume" -> say(root, e.resume(st.word(1), role(st.word(2))) { w -> work(st.word(3), w) })
                "unresumable" -> e.unresumable(st.word(1), st.word(2))
                "close" -> e.close()
                "used" -> say(root, double(e.shownUsed()))
                "hold" -> say(root, board!!.take(st.word(1), st.words(2).mapNotNull(Claim::parse), wait = false))
                "let" -> board!!.release(st.word(1))
                else -> error("no such step: $op")
            }
        }

        suspend fun run(): JsonElement {
            val b = script["bounds"]?.jsonObject ?: JsonObject(emptyMap())
            fun n(k: String, d: Long) = b[k]?.jsonPrimitive?.long ?: d
            val d = CrewBounds()
            val bounds = CrewBounds(n("depth", d.depth.toLong()).toInt(), n("tasks", d.tasks.toLong()).toInt(), n("lifetime", d.lifetime.toLong()).toInt(), stallMs = n("stall", d.stallMs), progressMs = n("progress", d.progressMs))
            val lanes = script["lanes"]?.jsonObject.orEmpty().mapValues { it.value.jsonPrimitive.int }
            val plan = script["plan"]?.jsonArray?.map { it.jsonArray }.orEmpty()
            val answers = script["answers"]?.jsonArray?.map { it.jsonArray }.orEmpty().toMutableList()
            if (script["board"] != null) board = ClaimBoard(alive = { it !in gone }, onLeak = { say("board", it) })
            delay(script["start"]?.jsonPrimitive?.long ?: 0)
            e = CrewEngine(
                "c1", scope.backgroundScope, bounds, now = { now }, persist = { kept += it }, atOnce = { lane -> lanes[lane] ?: 4 },
                budget = script["budget"]?.jsonArray?.let { x -> CrewBudget(RunBudget(x.word(0), x[1].jsonPrimitive.int, x[2].jsonPrimitive.int, x.word(3).toDouble()), x.ms(4), x[5].jsonPrimitive.doubleOrNull) },
                planNow = { plan.lastOrNull { it.ms(0) <= now }?.get(1)?.jsonPrimitive?.doubleOrNull },
                ask = { q ->
                    say("person", q)
                    val a = answers.removeFirstOrNull() ?: awaitCancellation()
                    if (a.ms(0) > 0) delay(a.ms(0))
                    when (a.word(1)) { "yes" -> true; "no" -> false; else -> throw IllegalStateException("the tray is gone") }
                },
                profile = script["profile"]?.jsonPrimitive?.content?.let(RunProfile::decode),
                history = script["history"]?.jsonPrimitive?.content?.let(CrewLog::read).orEmpty(), board = board,
            )
            for (st in script.getValue("root").jsonArray) root(st.jsonArray)
            delay(script.getValue("until").jsonPrimitive.long - scope.testScheduler.currentTime)
            return buildJsonObject {
                put("log", entries(e.entries.value)); put("said", JsonArray(said)); put("end", snapshot(e.snapshot())); put("used", double(e.shownUsed())); put("limited", opt(e.limited)); put("over", e.ended); put("kept", kept.joinToString(" ") { "${it.seq}" })
                put("held", buildJsonArray { board?.holders().orEmpty().forEach { (h, cs) -> add(strs(listOf(h) + cs.map { "$it" })) } })
            }
        }
    }

    /** A script as a fixture may hold it: a decimal is a text. */
    private fun plain(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.mapValues { plain(it.value) })
        is JsonArray -> JsonArray(e.map(::plain))
        is JsonPrimitive -> if (!e.isString && '.' in e.content) JsonPrimitive(e.content) else e
    }

    private fun scripted(text: String): JsonObject = plain(Json.parseToJsonElement(text)).jsonObject

    fun play(script: JsonObject): JsonElement {
        lateinit var out: JsonElement
        runTest { out = Play(script, this).run() }
        return out
    }

    /** The log a script leaves, a line an entry. */
    private fun logOf(played: JsonElement): List<String> = played.jsonObject.getValue("log").jsonArray.map { it.jsonPrimitive.content }

    // ---- the written scripts ---------------------------------------------------------------------------------------------

    private val written: List<Pair<String, String>> = listOf(
        "three at once" to """{"until":60001,"works":{"a":[["sleep",1000],["return","Found a"]],"b":[["sleep",3000],["return","Found b"]],"c":[["sleep",2000],["return","  "]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"b"}],["spawn",{"work":"c"}],["unread","root"],["wait",["t1","t2","t3"],true,60000],["inbox","root"],["unread","root"],["inbox","root"]]}""",
        "a lane of one" to """{"until":30001,"lanes":{"plan":1,"none":0},"works":{"a":[["sleep",1000],["return","ok"]]},"root":[["spawn",{"work":"a","lane":"plan"}],["spawn",{"work":"a","lane":"plan"}],["spawn",{"work":"a","lane":"plan"}],["spawn",{"work":"a","lane":"none"}],["spawn",{"work":"a","lane":"none"}],["wait",["t1","t2","t9"],false,60000],["wait",["t3","t5"],true,500],["wait",["t9"],true,500],["wait",["t1"],true,0]]}""",
        "ends of every kind" to """{"until":90001,"works":{"boom":[["fail","The provider fell over."]],"bare":[["fail"]],"failed":[["sleep",50],["return","Half of it.","Its rounds ran out.","made-up-model-2"]],"served":[["spent",[5,6,7,8,0.25],"made-up-model-1"],["spent",[1,0,0,0,null]],["spent",[0,0,0,0,null],"  "],["return","Said.",null,"made-up-model-3"]],"silent":[["sleep",10]],"hang":[["hang"]]},"root":[["spawn",{"work":"boom"}],["spawn",{"work":"failed"}],["spawn",{"work":"served","model":"made-up-model-0"}],["spawn",{"work":"silent"}],["spawn",{"work":"hang","model":" "}],["sleep",100],["spawn",{"work":"hang"}],["cancel",["t6","t5","t1"]],["sleep",3],["cancel",["t6"]],["cancel-all"],["wait",["t1","t2","t3","t4","t5","t6"],true,1000]]}""",
        "cancelled in its lane" to """{"until":30001,"lanes":{"plan":1},"works":{"a":[["sleep",1000],["return","ok"]]},"root":[["spawn",{"work":"a","lane":"plan"}],["spawn",{"work":"a","lane":"plan"}],["spawn",{"work":"a","lane":"plan"}],["sleep",10],["cancel",["t2"]],["sleep",990],["cancel",["t3"]],["sleep",50],["spawn",{"work":"a","lane":"plan"}],["sleep",1]]}""",
        "refused" to """{"until":9001,"bounds":{"tasks":3,"lifetime":5,"depth":2},"works":{"hang":[["hang"]],"quick":[["return","q"]],"lead":[["spawn",{"work":"quick","role":"scout"}],["spawn",{"work":"deep","role":"lead"}],["spawn",{"work":"quick","role":"keeper"}],["spawn",{"work":"quick","by":"scout"}],["spawn",{"work":"quick","by":"keeper","role":"scout"}],["hang"]],"deep":[["spawn",{"work":"quick"}],["hang"]]},"root":[["spawn",{"work":"quick","role":"nobody"}],["spawn",{"work":"quick","brief":"  "}],["spawn",{"work":"quick","parent":"t7"}],["spawn",{"work":"quick","claims":["write playbook:a"]}],["spawn",{"work":"lead","role":"lead","brief":"  Lead them.  ","steps":99}],["sleep",5],["spawn",{"work":"hang","steps":-4}],["sleep",5],["spawn",{"work":"hang"}],["cancel",["t3"]],["sleep",5],["spawn",{"work":"quick"}],["spawn",{"work":"quick"}],["cancel",["t1"]],["sleep",5],["spawn",{"work":"quick"}]]}""",
        "stalled" to """{"until":400001,"bounds":{"stall":60000},"works":{"hang":[["hang"]],"tool":[["tool",300000],["return","Watched."]],"talks":[["sleep",50000],["called","x"],["sleep",50000],["progress","Still here."],["sleep",50000],["part","two"],["sleep",50000],["draft","Words."],["sleep",70000],["return","late"]],"deaf":[["deaf",80000],["return","Heard nothing."]]},"root":[["spawn",{"work":"hang"}],["spawn",{"work":"tool"}],["spawn",{"work":"talks"}],["spawn",{"work":"deaf"}]]}""",
        "two clocks at one moment go by the one set first" to """{"until":90001,"bounds":{"stall":40000},"works":{"once":[["sleep",40000],["return","Just in time."]],"steps":[["sleep",10000],["sleep",10000],["sleep",10000],["sleep",10000],["return","Step by step."]],"late":[["sleep",35000],["sleep",5000],["return","Too late."]]},"root":[["spawn",{"work":"once"}],["spawn",{"work":"steps"}],["spawn",{"work":"late"}]]}""",
        "cancelled, and too slow to go to be called stalled" to """{"until":90001,"bounds":{"stall":40000},"works":{"deaf":[["deaf",70000],["sleep",1000],["return","Late."]]},"root":[["spawn",{"work":"deaf"}],["sleep",35000],["cancel",["t1"]]]}""",
        "starts a task as the budget is first read" to """{"until":90001,"budget":["plan",0,20,"0",0,30],"plan":[[0,30],[15000,51]],"works":{"a":[["return","x"]]},"root":[["busy"],["sleep",15000],["spawn",{"work":"a"}],["spawn",{"work":"a"}],["sleep",15000],["spawn",{"work":"a"}]]}""",
        "stalled a minute and a half" to """{"until":200001,"bounds":{"stall":90000},"works":{"hang":[["hang"]]},"root":[["spawn",{"work":"hang"}]]}""",
        "what a task tells" to """{"until":90001,"works":{"a":[["progress","One."],["progress","Too soon."],["sleep",20000],["progress","${"p".repeat(230)}"],["part","${"q".repeat(130)}"],["full"],["called","x"],["called","x"],["called","x"],["called","y"],["called","x"],["called","x"],["called","x"],["draft"," "],["limited"],["unread"],["inbox"],["send","root"," Look here. "],["send","t1","me"],["send","t9","who"],["send","root"," "],["asks","${"May I? ".repeat(80)}"],["sleep",5000],["tool",70,"It broke."],["tool",30],["return","Done."]]},"root":[["spawn",{"work":"a"}],["send","root","t1","Only the made-up lists."],["send","root","root","x"],["sleep",20005],["send","root","t1","And quickly."],["sleep",3000],["answered","t1",true],["unresumable","t1","It is torn."],["answered","t1",false],["sleep",9000],["inbox","root"]]}""",
        "a minutes budget asked and gone on with" to """{"until":130001,"budget":["clock",1,0,"0",0,null],"answers":[[7000,"yes"]],"profile":"{\"name\":\"study\",\"budget\":{\"kind\":\"clock\",\"minutes\":1}}","works":{"dig":[["tool",20000],["tool",20000],["tool",5000],["tool",5000],["tool",20000],["draft","So far."],["tool",9000],["return","Report."]]},"root":[["busy"],["busy"],["spawn",{"work":"dig"}],["used"],["wait",["t1"],true,600000],["used"],["tool"],["done","its work is done"],["used"],["busy"],["tool"],["done",null]]}""",
        "a night's budget used whole and nobody asked" to """{"until":130001,"budget":["clock",1,0,"0",0,null],"answers":[[7000,"no"]],"profile":"{\"name\":\"overnight\",\"budget\":{\"kind\":\"clock\",\"minutes\":1}}","works":{"dig":[["tool",20000],["tool",20000],["tool",9000],["tool",5000],["tool",20000],["draft","So far."],["tool",9000],["return","Report."]]},"root":[["busy"],["spawn",{"work":"dig"}],["sleep",50000],["used"],["tool"],["wait",["t1"],true,600000],["used"],["tool"],["done","its work is done"]]}""",
        "a minutes budget and a no" to """{"until":130001,"budget":["clock",1,0,"0",0,null],"answers":[[2500,"no"]],"works":{"dig":[["tool",12000],["tool",20000],["tool",19970],["tool",5],["return","Report."]],"slow":[["sleep",70000],["return","Slow."]]},"lanes":{"api":2},"root":[["spawn",{"work":"dig"}],["spawn",{"work":"slow"}],["spawn",{"work":"dig"}],["sleep",59990],["spawn",{"work":"dig"}],["resume","t1","scout","dig"],["done","x"]]}""",
        "the tray is gone" to """{"until":90001,"budget":["clock",1,0,"0",0,null],"answers":[[0,"throws"]],"works":{"dig":[["sleep",50000],["spent",[1,1,0,0,0.5]],["return","r"]]},"root":[["spawn",{"work":"dig"}],["done",null]]}""",
        "nobody asked with no time between" to """{"until":90001,"budget":["dollars",0,0,"1",0,null],"answers":[[0,"yes"]],"works":{"dig":[["spent",[1,1,0,0,0.79]],["limited"],["spent",[1,1,0,0,0.015]],["spent",[1,1,0,0,0.1]],["tool",10],["spent",[1,1,0,0,0.1]],["limited"],["tool",10],["spent",[1,1,0,0,0.1]],["draft","Its last words."],["spent",[1,1,0,0,0.1]],["spent",[1,1,0,0,0.1]],["sleep",10],["return","never"]]},"root":[["spawn",{"work":"dig"}],["sleep",5000],["spawn",{"work":"dig"}],["used"]]}""",
        "cut as it writes its last words" to """{"until":400001,"budget":["dollars",0,0,"0.5",0,null],"works":{"done":[["draft","A draft."],["deaf",290007],["return","Its own words."]],"broke":[["deaf",290013],["fail","It broke."]],"empty":[["draft","A draft."],["deaf",290019],["return"," "]]},"root":[["spawn",{"work":"done"}],["spawn",{"work":"broke"}],["spawn",{"work":"empty"}],["sleep",3],["spent",[1,1,0,0,0.6]]]}""",
        "stalled, and done all the same" to """{"until":200001,"bounds":{"stall":44000},"works":{"a":[["deaf",100007],["return","Late."]],"b":[["deaf",100013],["fail","Late."]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"b"}]]}""",
        "quiet while the person thinks" to """{"until":200001,"bounds":{"stall":44000},"budget":["dollars",0,0,"1",0,null],"answers":[[10007,"yes"]],"works":{"a":[["sleep",58003],["return","x"]],"b":[["sleep",150000]]},"root":[["busy"],["spawn",{"work":"a"}],["spawn",{"work":"b"}],["sleep",25000],["spent",[1,1,0,0,0.85]]]}""",
        "two tools done at once, and the question between them" to """{"until":90001,"budget":["dollars",0,0,"1",0,null],"answers":[[0,"no"]],"works":{"a":[["tool",21911],["spent",[1,2,3,0,0.85]],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["spawn",{"work":"a"}]]}""",
        "two claims nobody can make" to """{"until":9001,"board":true,"works":{},"root":[["spawn",{"work":"a","claims":["write ui","write nothing"]}],["spawn",{"work":"a","claims":["write guide:a","write nothing","write ui"]}]]}""",
        "closed while it works" to """{"until":190001,"budget":["clock",3,0,"0",0,null],"works":{"a":[["sleep",180001],["tool",5],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",1000],["close"]]}""",
        "a plan's share" to """{"until":90001,"budget":["plan",0,20,"0",0,30],"plan":[[0,30],[20000,44]],"works":{"a":[["tool",10007],["sleep",40000],["tool",5],["return","x"]]},"root":[["busy"],["used"],["spawn",{"work":"a"}],["sleep",30007],["used"],["tool"]]}""",
        "two tools done at once, and nobody answers" to """{"until":90001,"budget":["dollars",0,0,"1",0,null],"answers":[],"works":{"a":[["tool",21911],["spent",[1,2,3,0,0.85]],["tool",5],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["spawn",{"work":"a"}]]}""",
        "looks at the board again as its holder stalls" to """{"until":200001,"board":true,"lanes":{"plan":1},"bounds":{"stall":40000},"works":{"a":[["hang"]],"b":[["sleep",9],["return","b"]]},"root":[["spawn",{"work":"a","lane":"plan","claims":["write brain:a"]}],["spawn",{"work":"b","lane":"plan","claims":["write brain:a"]}],["spawn",{"work":"b","lane":"plan"}]]}""",
        "its agent reports as it stalls" to """{"until":200001,"bounds":{"stall":40000},"works":{"a":[["spawn",{"work":"b"}],["hang"]],"b":[["sleep",3],["sleep",39997],["return","b"]]},"root":[["spawn",{"work":"a","role":"lead"}]]}""",
        "cut with nothing written" to """{"until":300001,"budget":["dollars",0,0,"0.5",0,null],"works":{"dig":[["spent",[1,1,0,0,0.6]],["sleep",400000]],"over":[["sleep",10],["draft","A draft."],["sleep",400000]],"end":[["sleep",9000],["spent",[1,1,0,0,0]],["spent",[1,1,0,0,0]],["spent",[1,1,0,0,0]],["return","It had just ended."]]},"root":[["spawn",{"work":"dig"}],["spawn",{"work":"over"}],["spawn",{"work":"end"}],["done","x"]]}""",
        "no price" to """{"until":90001,"budget":["dollars",0,0,"5",0,null],"works":{"a":[["spent",[0,0,0,0,null]],["spent",[0,0,0,1,null]],["tool",5],["return","x"]]},"root":[["spent",[0,0,0,0,null]],["tool"],["spawn",{"work":"a"}],["sleep",10],["tool"],["used"],["spent",[9,9,9,9,null]]]}""",
        "a plan's week" to """{"until":200001,"budget":["plan",0,20,"0",0,30.0],"plan":[[0,31.0],[40000,46.5],[70000,2.0],[100000,21.0]],"answers":[[100,"yes"]],"works":{"a":[["sleep",150000],["return","x"]]},"root":[["spawn",{"work":"a"}],["used"]]}""",
        "a plan that cannot be read" to """{"until":60001,"budget":["plan",0,20,"0",0,30.0],"plan":[[0,31.0],[20000,null]],"works":{"a":[["sleep",150000],["return","x"]]},"root":[["spawn",{"work":"a"}]]}""",
        "no budget is no end" to """{"until":60001,"budget":["none",0,0,"0",0,null],"works":{"a":[["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["used"],["sleep",5],["done","all of it"],["done","again"],["busy"]]}""",
        "parked together" to """{"until":200001,"budget":["dollars",0,0,"1",0,null],"answers":[[9000,"yes"]],"works":{"first":[["sleep",10],["spent",[1,0,0,0,0.85]],["tool",50],["return","1"]],"second":[["sleep",20],["tool",50],["return","2"]],"third":[["sleep",15],["spent",[1,0,0,0,0.01]],["return","3"]],"fourth":[["sleep",18],["spent",[1,0,0,0,0.01]],["tool",3],["return","4"]]},"root":[["spawn",{"work":"first"}],["spawn",{"work":"second"}],["spawn",{"work":"third"}],["spawn",{"work":"fourth"}],["sleep",25],["tool"],["wait",["t1","t2","t3","t4"],true,60000]]}""",
        "parked together and stopped" to """{"until":200001,"budget":["dollars",0,0,"1",0,null],"answers":[[9000,"no"]],"works":{"first":[["sleep",10],["spent",[1,0,0,0,0.85]],["tool",50],["return","1"]],"second":[["sleep",20],["tool",50],["return","2"]],"third":[["sleep",15],["spent",[1,0,0,0,0.01]],["return","3"]]},"root":[["spawn",{"work":"first"}],["spawn",{"work":"second"}],["spawn",{"work":"third"}],["sleep",25],["tool"],["spent",[1,0,0,0,0.3]]]}""",
        "who asked is stopped" to """{"until":200001,"budget":["dollars",0,0,"1",0,null],"answers":[[90000,"yes"]],"works":{"first":[["sleep",10],["spent",[1,0,0,0,0.85]],["return","1"]],"second":[["sleep",20],["tool",50],["return","2"]],"third":[["sleep",15],["spent",[1,0,0,0,0.01]],["return","3"]],"hang":[["tool",99000]]},"root":[["spawn",{"work":"first"}],["spawn",{"work":"second"}],["spawn",{"work":"third"}],["sleep",5000],["cancel",["t1"]],["sleep",40000],["spawn",{"work":"hang"}],["spent",[1,0,0,0,0.3]]]}""",
        "the root is stopped as it asks" to """{"until":100001,"budget":["dollars",0,0,"1",0,null],"answers":[[90000,"yes"]],"works":{"a":[["sleep",3],["spent",[1,0,0,0,0.82]],["return","1"]],"b":[["sleep",7],["tool",9],["return","2"]]},"root":[["tool-stopped",50],["spawn",{"work":"a"}],["spawn",{"work":"b"}],["sleep",10],["tool-stopped",50],["cancel",["t1"]],["tool"]]}""",
        "the root waits on its agents" to """{"until":100001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",30000],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["wait-stopped",["t1"],true,60000,7000],["sleep",1000],["wait",["t1"],true,5000],["wait",["t1"],true,60000],["used"],["wait-stopped",["t1"],true,60000,7000],["done","x"],["wait",["t1"],true,60000],["used"]]}""",
        "asleep a night in the middle" to """{"until":300001,"budget":["clock",5,0,"0",0,null],"leaps":[[100000,28800000]],"works":{"a":[["sleep",200000],["return","1"]]},"root":[["spawn",{"work":"a"}],["used"],["sleep",120000],["used"],["tool"],["used"]]}""",
        "asleep, and read by a tool before the beat" to """{"until":200001,"budget":["clock",5,0,"0",0,null],"leaps":[[100000,28800000]],"works":{"a":[["sleep",100001],["tool",5],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",100002],["tool"],["used"],["done"]]}""",
        "the clock set back an hour, and on again" to """{"until":300001,"budget":["clock",4,0,"0",0,null],"answers":[[1000,"yes"]],"leaps":[[70000,-3600000],[130000,3600000]],"works":{"a":[["sleep",290000],["return","1"]]},"root":[["spawn",{"work":"a"}],["sleep",140000],["used"],["sleep",60000],["used"]]}""",
        "thirty seconds without a look are none, a little more is a leap" to """{"until":200001,"budget":["clock",60,0,"0",0,null],"leaps":[[15001,15000],[60001,15001]],"works":{"a":[["sleep",190000],["return","1"]]},"root":[["spawn",{"work":"a"}],["sleep",100000],["used"]]}""",
        "asleep as the person is asked" to """{"until":300001,"budget":["clock",1,0,"0",0,null],"answers":[[100000,"yes"]],"leaps":[[60000,28800000]],"works":{"a":[["sleep",140000],["return","1"]]},"root":[["spawn",{"work":"a"}],["sleep",155000],["used"]]}""",
        "an agent done while the person takes their time" to """{"until":300001,"budget":["clock",2,0,"0",0,null],"answers":[[100000,"yes"]],"works":{"a":[["sleep",150000],["return","1"]],"b":[["sleep",240000],["return","2"]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"b"}],["sleep",250000],["used"]]}""",
        "asleep after its budget was spent" to """{"until":400001,"budget":["clock",1,0,"0",0,null],"answers":[[0,"no"]],"leaps":[[100000,28800000]],"works":{"a":[["sleep",150000],["return","Its report."]],"b":[["hang"]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"b"}]]}""",
        "asleep, and not stalled" to """{"until":900001,"leaps":[[60000,28800000],[400000,-7200000]],"works":{"a":[["sleep",590000],["return","1"]],"b":[["hang"]],"c":[["sleep",300000],["progress","Here."],["hang"]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"b"}],["spawn",{"work":"c"}],["wait",["t1"],true,650000]]}""",
        "alive once a minute" to """{"until":250001,"budget":["clock",60,0,"0",0,null],"works":{"a":[["sleep",130000],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",200000],["spawn",{"work":"a"}],["close"]]}""",
        "over as the clock itself asks" to """{"until":160001,"budget":["clock",2,0,"0",0,null],"answers":[[20000,"yes"]],"works":{"a":[["sleep",107000],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",100000],["done","x"],["sleep",20500],["tool"],["used"]]}""",
        "over as the clock itself asks, and a second question" to """{"until":100001,"budget":["plan",0,10,"0",0,10.0],"plan":[[0,10.0],[14000,18.5]],"answers":[[20000,"yes"],[10,"no"]],"works":{"a":[["sleep",16000],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",15500],["done","x"],["sleep",3000],["tool"]]}""",
        "a grandchild, and all of a line cancelled" to """{"until":100001,"board":true,"works":{"top":[["spawn",{"work":"mid","role":"lead","claims":["read playbook:a"]}],["sleep",50000]],"mid":[["spawn",{"work":"w","claims":["write playbook:a"]}],["spawn",{"work":"w","claims":["write guide:a"]}],["sleep",50000]],"w":[["sleep",40000],["return","Wrote."]]},"root":[["spawn",{"work":"top","role":"lead","claims":["write playbook:a"]}],["sleep",3000],["cancel",["t1"]],["sleep",10],["wait",["t1","t2","t3"],true,5]]}""",
        "cancelled as it is woken" to """{"until":60001,"works":{"self":[["wait",["t1"],true,30000],["return","woke"]],"w":[["sleep",9],["return","w"]]},"root":[["spawn",{"work":"self"}],["sleep",3000],["spawn",{"work":"w"}],["cancel",["t1"]],["sleep",5]]}""",
        "stopped where it could not hear it, and what it waits for is over" to """{"until":60001,"works":{"a":[["deaf",9000],["wait",["t1"],true,5000],["return","a"]],"b":[["deaf",9000],["wait",["t9"],true,5000],["return","b"]],"c":[["deaf",9000],["wait",["t1"],true,0],["return","c"]],"w":[["sleep",9],["return","w"]]},"root":[["spawn",{"work":"w"}],["spawn",{"work":"a"}],["spawn",{"work":"b"}],["spawn",{"work":"c"}],["sleep",3000],["cancel",["t2","t3","t4"]],["sleep",9000]]}""",
        "cancelled as its turn comes" to """{"until":60001,"lanes":{"api":1},"works":{"w":[["sleep",3000],["return","w"]]},"root":[["spawn",{"work":"w"}],["spawn",{"work":"w"}],["sleep",3000],["cancel",["t2"]],["sleep",5],["spawn",{"work":"w"}],["wait",["t3"],true,9000]]}""",
        "who waits first hears first, again and again" to """{"until":100001,"board":true,"works":{"w":[["sleep",300],["return","Wrote."]]},"root":[["hold","x",["write brain:a"]],["spawn",{"work":"w","claims":["write brain:a"]}],["sleep",1000],["let","x"],["sleep",1000],["hold","x",["write brain:a"]],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write brain:a"]}],["sleep",1000],["let","x"]]}""",
        "claims" to """{"until":100001,"board":true,"works":{"w":[["sleep",10000],["return","Wrote."]],"lead":[["spawn",{"work":"w","claims":["write playbook:a"]}],["sleep",100],["spawn",{"work":"mid","role":"lead","claims":["read playbook:a"]}],["sleep",40000]],"mid":[["spawn",{"work":"w","claims":["write playbook:a"]}],["sleep",100]]},"root":[["spawn",{"work":"w","claims":["write playbook:a","read guide:a"]}],["spawn",{"work":"w","claims":["write guide:b","write playbook:a"]}],["spawn",{"work":"w","claims":["write playbook:a"],"wait":false}],["spawn",{"work":"w","claims":["write playbook a"]}],["spawn",{"work":"w","claims":["read playbook:a"]}],["sleep",1],["spawn",{"work":"w","claims":["write playbook:a"],"wait":false}],["sleep",2000],["cancel",["t2"]],["sleep",20000],["spawn",{"work":"lead","role":"lead","claims":["write playbook:a"]}]]}""",
        "a claim held outside" to """{"until":100001,"board":true,"gone":["left/t9"],"works":{"w":[["sleep",1000],["return","Wrote."]]},"root":[["hold","sleep/a#1",["write brain:a","write playbook:a"]],["hold","study/b",["write brain:a"]],["hold","left/t9",["write guide:z"]],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write playbook:a"]}],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write guide:z"]}],["sleep",12500],["let","sleep/a#1"],["sleep",4000],["let","nobody"],["hold","sleep/a#1",["write guide:z","read brain:a"]],["cancel-all"]]}""",
        "many wait for one" to """{"until":100001,"board":true,"lanes":{"api":2},"works":{"w":[["sleep",3000],["return","Wrote."]]},"root":[["hold","x",["write brain:a"]],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write brain:a"]}],["sleep",1000],["spawn",{"work":"w","claims":["write brain:a"]}],["sleep",1000],["spawn",{"work":"w","claims":["write brain:a"]}],["spawn",{"work":"w","claims":["write brain:a"]}],["sleep",7300],["cancel",["t2"]],["sleep",200],["let","x"]]}""",
        "over and taken back" to """{"until":100001,"budget":["clock",10,0,"0",0,null],"works":{"a":[["sleep",3000],["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["done","for now"],["sleep",10],["busy"],["sleep",5000],["done",null],["busy"],["tool"],["spawn",{"work":"a"}],["resume","t1","scout","a"]]}""",
        "over with an agent that never began" to """{"until":9001,"budget":["clock",10,0,"0",0,null],"works":{"a":[["return","1"]]},"root":[["busy"],["spawn",{"work":"a"}],["done","for now"],["cancel",["t1"]],["sleep",1000],["resume","t1","scout","a"]]}""",
    )

    // ---- the drawn ones --------------------------------------------------------------------------------------------------

    private fun arr(vararg xs: Any?): JsonArray = JsonArray(xs.map { json(it) })
    private fun json(x: Any?): JsonElement = when (x) { null -> JsonNull; is JsonElement -> x; is String -> JsonPrimitive(x); is Number -> JsonPrimitive(x); is Boolean -> JsonPrimitive(x); is List<*> -> JsonArray(x.map(::json)); else -> error("$x") }

    private fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]

    /** A time no beat of the engine's own falls on. */
    private fun SplitMix.time(most: Int): Int = between(1, most) * 10 + between(1, 4)

    private val claims = listOf("write playbook:a", "write guide:a", "read playbook:a", "write playbook:b", "write brain:a", "read guide:a")

    private fun SplitMix.spend(): JsonArray = arr(between(0, 900), between(0, 90), between(0, 9), 0, if (below(12) == 0) null else between(0, 30) / 100.0)

    private fun SplitMix.spawn(works: Int): JsonArray = arr("spawn", buildJsonObject {
        put("work", "w${below(works)}")
        when (below(6)) { 0 -> put("role", "worker"); 1, 2 -> put("role", "lead"); else -> Unit }
        if (below(3) == 0) put("lane", "plan")
        if (below(3) == 0) put("claims", JsonArray(List(between(1, 2)) { JsonPrimitive(pick(claims)) }.distinct()))
        if (below(6) == 0) put("wait", false)
        if (below(5) == 0) put("steps", between(-1, 40))
    })

    private fun SplitMix.ids(): JsonArray = JsonArray(List(between(1, 3)) { JsonPrimitive("t${between(1, 6)}") }.distinct())

    private fun SplitMix.workStep(works: Int): JsonArray = when (below(18)) {
        0, 1, 2 -> arr("sleep", time(3_000))
        3 -> arr("sleep", time(9_000))
        4, 5, 6 -> arr("tool", time(2_500), if (below(5) == 0) "It broke." else null)
        7, 8, 9 -> arr("spent", spend(), if (below(2) == 0) "made-up-model-${below(3)}" else null)
        10 -> arr("progress", "Line ${below(9)}")
        11 -> arr("part", "part ${below(4)}")
        12 -> arr("draft", if (below(4) == 0) " " else "Draft ${below(9)}")
        13 -> arr("called", "x${below(2)}")
        14 -> spawn(works)
        15 -> arr("send", pick(listOf("root", "t1", "t2")), "Note ${below(9)}")
        16 -> if (below(2) == 0) arr("inbox") else arr("limited")
        else -> if (below(3) == 0) arr("deaf", time(1_500)) else arr("wait", ids(), below(2) == 0, time(2_000))
    }

    private fun SplitMix.rootStep(works: Int, resumes: Boolean): JsonArray = when (below(if (resumes) 21 else 18)) {
        0, 1, 2, 3, 4 -> spawn(works)
        5, 6 -> arr("sleep", time(3_000))
        7 -> arr("sleep", time(9_000))
        8 -> arr("wait", ids(), below(2) == 0, time(6_000))
        9 -> arr("cancel", ids())
        10 -> arr("spent", spend())
        11 -> arr("tool")
        12 -> arr("busy")
        13 -> arr("done", if (below(2) == 0) "why ${below(9)}" else null)
        14 -> if (below(2) == 0) arr("tool-stopped", time(900)) else arr("wait-stopped", ids(), true, time(6_000), time(900))
        15 -> arr("send", "root", "t${between(1, 5)}", "Note ${below(9)}")
        16 -> if (below(2) == 0) arr("inbox", "root") else arr("used")
        17 -> when (below(3)) { 0 -> arr("hold", "out/1", JsonArray(listOf(JsonPrimitive(pick(claims))))); 1 -> arr("let", "out/1"); else -> arr("cancel-all") }
        else -> arr("resume", "t${between(1, 6)}", pick(listOf("scout", "scout", "lead", "worker", "nobody")), "w${below(works)}")
    }

    private fun drawn(r: SplitMix, history: List<String>?): JsonObject = buildJsonObject {
        val works = between(r, 3, 6)
        put("until", 420_005)
        put("board", true)
        put("lanes", buildJsonObject { put("api", r.between(1, 4)); put("plan", 1) })
        put("bounds", buildJsonObject { put("depth", r.between(1, 3)); put("tasks", r.between(2, 8)); put("lifetime", r.between(5, 14)); put("stall", r.pick(listOf(40_000, 100_000, 600_000))) })
        when (r.below(5)) {
            0 -> Unit
            1, 2 -> put("budget", arr("clock", r.between(1, 4), 0, "0", if (history == null) 0 else 1_000, null))
            3 -> put("budget", arr("dollars", 0, 0, "${r.between(20, 200) / 100.0}", 0, null))
            else -> { put("budget", arr("plan", 0, r.between(5, 40), "0", 0, 10.0)); put("plan", JsonArray(List(5) { i -> arr(i * 71_003, if (r.below(9) == 0) null else 10.0 + r.between(0, 9) * i) })) }
        }
        put("answers", JsonArray(List(2) { arr(if (r.below(4) == 0) 0 else r.time(4_000), r.pick(listOf("yes", "yes", "no", "throws"))) }))
        if (r.below(3) == 0) put("profile", RunProfile.encode(RunProfile.preset(r.pick(RunProfile.PRESETS), deck = "a")))
        if (history != null) { put("history", history.joinToString("\n")); put("start", 500_000 + r.time(5_000)); put("until", 1_000_005) }
        put("works", buildJsonObject { repeat(works) { k -> put("w$k", JsonArray(List(r.between(1, 7)) { r.workStep(works) } + listOf(when (r.below(8)) { 0 -> arr("fail", "It fell over."); 1 -> arr("return", "Half.", "Its rounds ran out."); 2 -> arr("hang"); else -> arr("return", "Report $k", null, if (r.below(3) == 0) "made-up-model-9" else null) }))) } })
        put("root", JsonArray(List(r.between(4, 12)) { r.rootStep(works, history != null) }))
    }

    private fun between(r: SplitMix, low: Int, high: Int) = r.between(low, high)

    /** Scripts drawn from [seed], every third of them taking up the log the one before it left, cut short. */
    fun drawn(seeds: IntRange): List<Pair<String, JsonObject>> {
        var last: List<String> = emptyList()
        return seeds.map { i ->
            val r = SplitMix(i * 7_919L + 5)
            val script = plain(drawn(r, if (i % 3 == 2 && last.size > 3) last.take(r.between(2, last.size)) else null)).jsonObject
            last = logOf(play(script))
            "drawn $i" to script
        }
    }

    /** [ms] on a beat: five seconds or a multiple of them, where the engine's own clocks fall due too. */
    private fun beat(ms: Long): Long = if (ms == 0L) 0 else ((ms + 2_500) / 5_000).coerceAtLeast(1) * 5_000

    /** Which of a step's words are times kept on the beat: not a wait's, since two that end at once end in no promised order. */
    private val times = mapOf("sleep" to setOf(1), "deaf" to setOf(1), "tool" to setOf(1))

    private fun onBeat(steps: JsonElement): JsonArray = JsonArray(steps.jsonArray.map { it.jsonArray }.map { st ->
        val at = times[st.word(0)].orEmpty()
        JsonArray(st.mapIndexed { i, x -> if (i in at) JsonPrimitive(beat(x.jsonPrimitive.long)) else x })
    })

    /**
     * Drawn scripts that keep to the engine's beat, so what falls due at one moment is told apart by what was set first. They
     * have no budget, and stop nobody in the middle of a wait: whether a question asked in that same millisecond comes before
     * or after what else is due in it is nobody's promise.
     */
    private fun beaten(seeds: IntRange): List<Pair<String, JsonObject>> = drawn(seeds).map { (n, s) ->
        "on the beat: $n" to JsonObject((s - "budget") + mapOf(
            "works" to JsonObject(s.getValue("works").jsonObject.mapValues { onBeat(it.value) }),
            "root" to onBeat(JsonArray(s.getValue("root").jsonArray.filterNot { it.jsonArray.word(0).endsWith("-stopped") })),
            "answers" to JsonArray(s.getValue("answers").jsonArray.map { a -> arr(beat(a.jsonArray.ms(0)), a.jsonArray[1]) }),
        ))
    }

    /** A crew whose app closed [at] so many entries in, and what is done with it once it is opened again. */
    private class Closed(val name: String, val first: String, val at: Int, val then: String)

    private val closed = listOf(
        Closed("asked, closed and asked again", """{"until":59001,"budget":["clock",1,0,"0",0,null],"answers":[],"works":{"a":[["tool",50000],["tool",9],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 6, """{"until":200001,"start":100000,"budget":["clock",1,0,"0",0,null],"answers":[[50,"no"]],"works":{"a":[["tool",500],["return","x"]]},"root":[["used"],["resume","t1","scout","a"],["tool"],["used"]]}"""),
        Closed("asked, answered and closed", """{"until":59001,"budget":["clock",1,0,"0",0,null],"answers":[[10,"yes"]],"works":{"a":[["tool",50000],["tool",9],["sleep",999],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 7, """{"until":200001,"start":100000,"budget":["clock",1,0,"0",0,null],"answers":[[50,"no"]],"works":{"a":[["tool",500],["return","x"]]},"root":[["used"],["resume","t1","scout","a"],["tool"],["used"]]}"""),
        Closed("in its second part", """{"until":9001,"works":{"a":[["part","one"],["sleep",10],["part","two"],["sleep",9000]]},"root":[["spawn",{"work":"a","claims":["write guide:a","read playbook:a"]}],["spawn",{"work":"a"}]],"board":true}""", 9, """{"until":200001,"start":100000,"board":true,"works":{"a":[["sleep",500],["return","x"]]},"root":[["hold","out",["write guide:a"]],["resume","t1","worker","a"],["resume","t1","scout","a"],["resume","t1","scout","a"],["sleep",100],["let","out"],["resume","t2","scout","a"],["resume","t9","scout","a"],["sleep",900],["resume","t2","scout","a"]]}"""),
        Closed("spent and closed", """{"until":9001,"budget":["dollars",0,0,"1",0,null],"works":{"a":[["spent",[1,0,0,0,2]],["sleep",9000]]},"root":[["spawn",{"work":"a"}]]}""", 4, """{"until":200001,"start":100000,"budget":["dollars",0,0,"1",0,null],"works":{"a":[["return","x"]]},"root":[["resume","t1","scout","a"],["spawn",{"work":"a"}],["tool"]]}"""),
        Closed("over, and opened again", """{"until":59001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["sleep",20],["done","answered"]]}""", 9, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",90000],["return","x"]]},"root":[["used"],["spawn",{"work":"a"}],["tool"],["busy"],["spawn",{"work":"a"}],["sleep",100],["done",null]]}"""),
        Closed("taken up with its root cut off", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 3, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["resume","t1","scout","a"],["taken",true],["sleep",500],["busy"],["sleep",10],["done","answered"]]}"""),
        Closed("taken up with its root done", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 3, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["taken",false],["sleep",500],["busy"]]}"""),
        Closed("taken up with its root done and an agent to go on", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 3, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["resume","t1","scout","a"],["taken",false],["sleep",500],["busy"]]}"""),
        Closed("two that wait for Go on, each given it", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["spawn",{"work":"a"}]]}""", 5, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["resume","t1","scout","a"],["sleep",500],["resume","t2","scout","a"],["sleep",500],["tool"]]}"""),
        Closed("two that wait, one let go of", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}],["spawn",{"work":"a"}]]}""", 5, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["resume","t1","scout","a"],["sleep",500],["taken",false],["tool"]]}"""),
        Closed("taken up after its root spoke", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 3, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",10],["return","x"]]},"root":[["busy"],["taken",true],["done","answered"],["taken",true]]}"""),
        Closed("taken up after its root spoke, an agent still at work", """{"until":9001,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",9000],["return","x"]]},"root":[["busy"],["spawn",{"work":"a"}]]}""", 3, """{"until":200001,"start":100000,"budget":["clock",9,0,"0",0,null],"works":{"a":[["sleep",5000],["return","x"]]},"root":[["resume","t1","scout","a"],["busy"],["done","answered"],["taken",true],["sleep",9000]]}"""),
        Closed("its transcript full", """{"until":9001,"works":{"a":[["full"],["sleep",9000]]},"root":[["spawn",{"work":"a"}],["spawn",{"work":"a"}]]}""", 5, """{"until":200001,"start":100000,"works":{"a":[["return","x"]]},"root":[["resume","t1","scout","a"],["resume","t2","keeper","a"],["cancel-all"],["done","x"]]}"""),
    )

    private fun reopened(): List<Pair<String, JsonObject>> = closed.flatMap { c ->
        val first = scripted(c.first)
        listOf(c.name + ", before" to first, c.name to JsonObject(scripted(c.then) + ("history" to JsonPrimitive(logOf(play(first)).take(c.at).joinToString("\n")))))
    }

    /** Logs the scripts leave, for the lane that folds them. */
    val logs: List<List<String>> by lazy { (written.take(24).map { scripted(it.second) } + drawn(0..20).map { it.second }).map { logOf(play(it)) }.filter { it.isNotEmpty() } }

    fun lanes(): List<ParityLane> = listOf(
        ParityLane(
            "crew-engine", "com.kaiharimoto.mastertool.core.ai.crew.CrewEngine, ClaimBoard, CrewBudget",
            (written.map { (n, s) -> n to scripted(s) } + reopened() + drawn(0..119) + ParityStir.many?.let(::drawn).orEmpty() + ParityStir.many?.let(::beaten).orEmpty()).distinctBy { it.first }.map { (n, s) -> ParityCase(n, s, play(s)) },
        ),
    )
}

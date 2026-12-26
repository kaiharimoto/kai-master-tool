package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress
import com.kaiharimoto.mastertool.core.files.DataTree
import com.kaiharimoto.mastertool.core.files.PathScrub
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.operator.OperatorAlive
import com.kaiharimoto.mastertool.core.operator.OperatorDoor
import com.kaiharimoto.mastertool.core.operator.OperatorFiles
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorPaging
import com.kaiharimoto.mastertool.core.operator.OperatorPatch
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorPrefsView
import com.kaiharimoto.mastertool.core.operator.OperatorProbe
import com.kaiharimoto.mastertool.core.operator.OperatorReach
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.ShotCompare
import com.kaiharimoto.mastertool.core.operator.ShotDiff
import com.kaiharimoto.mastertool.core.operator.SightNode
import com.kaiharimoto.mastertool.core.operator.SightTree
import com.kaiharimoto.mastertool.core.operator.TokenLockout
import com.kaiharimoto.mastertool.core.operator.TunnelHealth
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.mastertool.core.perf.ClassArchive
import com.kaiharimoto.mastertool.core.perf.MemoryGuard
import com.kaiharimoto.mastertool.core.perf.MemoryRise
import com.kaiharimoto.mastertool.core.perf.RestGiveBackPlan
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.MacInstall
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.core.update.UpdateStatus
import com.kaiharimoto.mastertool.core.update.answeringReleases
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.8a, what the operator lets be done and what it reads of the desk: `operator-tools` (its tools, word for word),
 * `operator-reach` (how every call stands under the lock, what is refused whoever asks, the settings patch), `operator-door`,
 * `operator-files`, `operator-scripts` (every update script byte for byte), `operator-sight` and `operator-updates` (the releases
 * asked of GitHub, the memory guard, the class archive, a job that failed). Every host, token, path and person is made up.
 */
internal object ParityOperatorDesk {
    fun lanes(): List<ParityLane> = listOf(tools(), reach(), door(), files(), scripts(), sight(), updates())

    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt
    private fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    private fun <T> SplitMix.pick(xs: List<T>): T = xs[below(xs.size)]

    /** A list of whatever is answered, each as JSON has it. */
    fun list(vararg xs: Any?): JsonArray = buildJsonArray { xs.forEach { add(one(it)) } }
    private fun one(x: Any?): JsonElement = when (x) {
        null -> JsonNull
        is JsonElement -> x
        is String -> JsonPrimitive(x)
        is Boolean -> JsonPrimitive(x)
        is Double -> ParityJson.double(x)
        is Number -> JsonPrimitive(x)
        is Map<*, *> -> buildJsonArray { x.forEach { (k, v) -> add(list(k, v)) } }
        is Pair<*, *> -> list(x.first, x.second)
        is Iterable<*> -> list(*x.toList().toTypedArray())
        else -> error("no JSON for $x")
    }

    private fun lane(name: String, of: String, c: ParityAiCourse.Cases) = ParityLane(name, "com.kaiharimoto.mastertool.core.$of", c.all)
    private fun obj(t: String): JsonObject = Json.parseToJsonElement(t) as JsonObject

    // ---- operator-tools --------------------------------------------------------------------------------------------------

    private fun said(t: ToolSpec) = list(t.name, held(t.description), held(t.schema.toString()), t.group.name, t.destructive, t.readOnly, t.phase)

    private fun tools(): ParityLane {
        val c = ParityAiCourse.Cases()
        OperatorTools.served.forEach { t -> c.ask("tool", { put("name", t.name) }, said(t)) }
        c.ask("named", {}, list(OperatorTools.all.map { it.name }, OperatorTools.operate.map { it.name }, OperatorTools.CONTRACT, OperatorTools.REQUEST_ID, held(OperatorTools.INSTRUCTIONS)))
        return lane("operator-tools", "operator.OperatorTools: served, all, operate, CONTRACT, INSTRUCTIONS", c)
    }

    // ---- operator-reach --------------------------------------------------------------------------------------------------

    private fun ParityAiCourse.Cases.call(tool: String, inputs: List<String>) = ask("call", { put("tool", tool); put("inputs", strs(inputs)) }, list(inputs.map { t -> val r = OperatorLock.reachOf(tool, obj(t)); list(r.name, OperatorLock.acts(r)) }))

    private val settings = listOf(
        """{"theme":"INK","ai":{"enabled":true,"name":"Ada","connections":[{"id":"a","provider":"x"}],"tiers":{"write":"ask"},"effort":""},"sync":{"auto":true,"service":"none"},"operator":{"on":true,"port":48000},"deckZoom":1.0,"cardLists":[{"name":"L","ids":[1,2]}]}""",
        "{}", """{"ai":null,"sync":7,"operator":[1]}""", """{"nums":[1,2],"deep":[[1],[2]]}""",
    )
    private val patches = listOf(
        """{"operator":{"on":false}}""", """{"operator":{"on":"false"}}""", """{"operator":{"on":FALSE}}""", """{"operator":{"on":true}}""", """{"operator":{"on":null}}""", """{"operator":{}}""", """{"operator":null}""", """{"operator":false}""", """{"operator":[]}""",
        """{"operator":{"keepRunning":true}}""", """{"operator":{"keepRunning":false,"on":false}}""", """{"operator":{"keepRunning":"true"}}""", """{"operator":{"keepRunning":null}}""", """{"operator":{"keepRunning":1}}""", """{"operator":{"on":false,"door":true}}""", """{"operator":{"port":1}}""", """{"operator":{"On":false}}""",
        """{"operator":{"on":false},"theme":"PAPER"}""", """{"theme":"PAPER"}""", """{"theme":null}""", """{"nothing":1}""", """{"deckZoom":1}""", """{"deckZoom":1.0e0}""", """{"deckZoom":"1.0"}""", """{"cardLists":[{"name":"L","ids":[1,2.0]}]}""", """{"cardLists":[{"name":"L"}]}""", """{"cardLists":{}}""", """{"cardLists":[{"name":"L","ids":[1,3]}]}""", """{"cardLists":[{"name":"L","ids":[2,2]}]}""", """{"cardLists":[{"name":"L","ids":[1,2,3]}]}""",
        """{"world":{}}""", """{"world":null}""", """{"mapperTrain":true}""", """{"lab":{"budget":9}}""", """{"lab":1,"world":1}""", """{"ai":{"connections":[]}}""", """{"ai":{"courseBrowser":"x"}}""", """{"ai":{"courseBrowser":"x","connections":[]}}""", """{"sync":{"webdavUser":"u","folder":"/x","webdavUrl":"u"}}""", """{"ai":{"effort":"high"}}""", """{"ai":{"effort":null,"name":"Bo"}}""", """{"ai":null}""", """{"ai":7}""", """{"ai":[]}""", """{"ai":{}}""",
        """{"lounge":{"address":"elsewhere.example"}}""", """{"lounge":{"port":47000}}""", """{"lounge":null}""", """{"sync":{"service":"webdav"}}""", """{"sync":{"folder":"/x"}}""", """{"sync":{"webdavUrl":"u"}}""", """{"sync":{"webdavUser":"u"}}""", """{"sync":{"account":"u"}}""", """{"sync":{"auto":false}}""", """{"sync":{"deviceName":"Desk"}}""", """{"sync":null}""", """{"ai":{"tiers":{"write":"allow","outward":null}},"new":{"a":{"b":null,"c":[null]}}}""", "{}",
        """{"nums":[1.0,2]}""", """{"nums":[1,3]}""", """{"nums":[3,2]}""", """{"nums":[1]}""", """{"deep":[[1.0],[2]]}""", """{"ai":{"nothing":1}}""", """{"ai":{"tiers":{"write":{"x":1}}}}""", """{"theme":{"a":1}}""", """{"cardLists":null,"theme":"INK"}""",
    )

    private val prefs = listOf(
        """{}""", """{"tiers":{"write":"ask","outward":"off","destructive":"off"}}""", """{"tiers":{"write":"off","outward":"ask","destructive":"ask"}}""", """{"tiers":{"write":"nonsense","destructive":"allow"}}""",
        """{"tiers":{"write":"ask","outward":"ask","destructive":"allow"}}""", """{"tiers":{"write":"ask","outward":"ask","destructive":"ask"}}""", """{"alwaysAllow":true}""", """{"factCheck":false}""", """{"codeProofs":false}""", """{"heavySwarm":true}""", """{"alwaysAllow":true,"factCheck":false,"heavySwarm":true}""",
    ) + run {
        val two = """"connections":[{"id":"free","provider":"openai","label":"Free"},{"id":"tight","provider":"deepseek","ceiling":{"write":"off","outward":"ask"}},{"id":"mid","provider":"gemini","label":" ","ceiling":{"outward":"off"}},{"id":"tight","provider":"xai","ceiling":{"destructive":"off"}}]"""
        listOf(
            """{"connections":[{"id":"tight","provider":"xai"}],"active":"tight"}""", """{"connections":[{"id":"tight","provider":"xai"}],"active":"tight","routes":{"roles":{"scout":{"connection":"tight"}}}}""", "{$two}", """{$two,"active":"free"}""", """{$two,"active":"tight"}""", """{$two,"active":"mid"}""", """{$two,"active":"gone"}""",
            """{$two,"active":"tight","routes":{"roles":{"scout":{"connection":"tight"},"worker":{"connection":"mid"}}}}""", """{$two,"active":"tight","routes":{"roles":{"scout":{"connection":"free"}}}}""", """{$two,"active":"free","routes":{"roles":{"scout":{"connection":"free"},"worker":{"connection":"tight"}}}}""",
            """{$two,"active":"tight","routes":{"roles":{"scout":{"connection":"tight"}}},"routeConnections":{"scout":"free"}}""", """{$two,"active":"mid","routeConnections":{"advisor":"gone","scout":"mid"}}""", """{$two,"active":"mid","routeConnections":{"advisor":"free"}}""", """{"active":"free","routeConnections":{"advisor":"free"}}""",
        )
    }
    private val lenient = Json { ignoreUnknownKeys = true }
    private fun ai(t: String) = lenient.decodeFromString(AiPrefs.serializer(), t)

    private val shown = listOf(
        """{"ai":{"connections":[{"id":"a","baseUrl":"https://ada:pw@host/v1","note":"https://ada:pw@host/v1"},{"baseUrl":null}]},"list":["ftp://me@host"," http://a:b@host/x ","https://host/@me","https://host?u=a@b","https://host#a@b","mailto:a@b","x https://a@b","1http://a@b","h+t.t-p://@","https://a b@c","http://a\n@b"],"n":1.50,"t":true,"z":null,"empty":{},"none":[]}""",
        "[]", "7", "\"https://a:b@host\"", "", "{", "{a:1}", "{\"a\":1}x", """{"a":{"baseUrl":{"b":1},"BaseUrl":"https://u@h"},"a2":[{"baseUrl":1}]}""", """{"a":"HTTPS://a:b@host","b":"Http://a@b"}""", "{\"a\":\"\\u00e9 \\\"q\\\" \\\\ \\u2028\"}",
    )

    private fun reach(): ParityLane {
        val c = ParityAiCourse.Cases()
        val ops = listOf("start", "stop", "open", "resume", "answer", "keep", "undo", "hold", " start ", "START", " ", "", "status", "variants", "write_variant", "trials", "make", "results", "judge_next", "judge", "decide", "other")
        val flags = listOf("true", "false", "null", "\"true\"", "\"yes\"", "1", "\"1\"", "TRUE", "\"no\"", "[]")
        OperatorTools.served.forEach { t ->
            c.call(t.name, listOf("{}") + ops.map { """{"op":"$it"}""" } + flags.map { """{"confirm":$it}""" } + listOf("""{"op":7}""", """{"op":null}""", """{"action":"SAVE","tool":"card_info","patch":{"operator":{"on":false}},"confirm":true,"op":"start"}"""))
        }
        c.call("tools/list", listOf("{}")); c.call("desk_crews", listOf("""{"op":"start"}"""))
        // Every action, as it stands under the lock and beside a World's Python.
        DeskAction.entries.chunked(20).forEach { some ->
            val names = some.map { it.name }
            c.call(OperatorTools.ACTION, names.map { """{"action":"$it"}""" })
            c.ask("actions", { put("names", strs(names)) }, list(some.map { a -> list(OperatorLock.actionChanges(a), OperatorReach.actionRefusal(a, true), OperatorReach.actionRefusal(a, false)) }))
        }
        c.call(OperatorTools.ACTION, listOf(" go_duel ", "Save", "PHONE_OPEN", "", "world_run", "duel_focus_up", "zen", "go duel").map { """{"action":"$it"}""" } + listOf("""{"action":null}""", """{"action":["ZEN"]}""", """{"action":"ZEN","op":"start"}"""))
        c.ask("unknown action", {}, list(OperatorLock.actionChanges(null)))
        // Every tool of Ai's: whether the lock holds it as a change, and whether it is refused whoever asks.
        val asked = listOf("{}", """{"action":"outline"}""", """{"action":"read_chapter"}""", """{"action":"facts"}""", """{"action":"set_front"}""", """{"action":"get"}""", """{"op":"list"}""", """{"action":"state"}""", """{"action":"delete"}""", """{"lang":"py","path":"a.js"}""", """{"lang":"Python"}""", """{"lang":" py"}""", """{"path":"A.PY"}""", """{"path":"a.pyc"}""", """{"lang":"js"}""", """{"name":"x","kind":"y"}""")
        (AiTools.all.map { it.name } + listOf("train_gate", "tell_claude", "agent_spawn", "nothing", "", "desk_action", " card_info")).distinct().forEach { name ->
            c.ask("ai tool", { put("tool", name); put("inputs", strs(asked)) }, list(asked.map { t -> list(OperatorLock.aiToolChanges(name, obj(t)), OperatorReach.toolRefusal(name, obj(t))) }))
        }
        c.call(OperatorTools.AI_TOOL, listOf("card_info", " card_info ", "edit_deck", "reader_guide", "world_run", "web_search", "todo_write", "predict", "nothing", "").flatMap { n -> listOf("""{"tool":"$n"}""", """{"tool":"$n","input":{"action":"outline"}}""", """{"tool":"$n","input":"x"}""", """{"tool":"$n","page_of":"p1"}""", """{"tool":"$n","page_of":" "}""", """{"tool":"$n","page_of":null}""") })
        c.ask("looks", {}, strs(DeskAction.entries.filter { it in OperatorLock.LOOKS }.map { it.name }))

        fun patch(now: String, p: String) {
            val r = OperatorPatch.apply(obj(now), obj(p))
            val decoded = r.merged ?: obj(now)
            c.ask("patch", { put("now", now); put("patch", p) }, list(r.merged?.toString(), r.refusal, OperatorPatch.refusal(obj(p)), OperatorPatch.merge(obj(now), obj(p)).toString(), OperatorPatch.unkept(obj(p), obj(now)), OperatorPatch.unkept(obj(p), decoded), OperatorLock.prefsChange(obj(p)), OperatorLock.reachOf(OperatorTools.SET_PREFS, buildJsonObject { put("patch", obj(p)) }).name))
        }
        for (now in settings) for (p in patches) patch(now, p)
        ParityStir.documents("operator patches", patches).forEach { p -> if (runCatching { obj(p) }.isSuccess) patch(settings[0], p) }
        ParityStir.documents("operator settings", settings).forEach { now -> if (runCatching { obj(now) }.isSuccess) patches.filterIndexed { i, _ -> i % 9 == now.length % 9 }.forEach { p -> patch(now, p) } }
        c.ask("patch of nothing", {}, list(OperatorLock.prefsChange(null), OperatorPatch.OWN.toList(), OperatorReach.REFUSED_PREFS.toList(), OperatorReach.REFUSED_UNDER))

        fun widening(a: String, b: String) = c.ask("widening", { put("before", a); put("after", b) }, opt(OperatorReach.widening(ai(a), ai(b))))
        for (a in prefs) for (b in prefs) if (a != b || a == "{}") widening(a, b)
        ParityStir.documents("operator prefs", prefs).filter { runCatching { ai(it) }.isSuccess }.forEach { t -> widening(prefs[t.length % prefs.size], t); widening(t, prefs[(t.length + 3) % prefs.size]) }

        (shown + ParityStir.documents("prefs shown", shown.take(1)) + ParityStir.texts("prefs shown too", shown.take(1), listOf("https://", "a:b@host", "baseUrl", "://", "@"))).forEach { t -> c.ask("redact", { put("text", t) }, JsonPrimitive(OperatorPrefsView.redact(t))) }
        listOf(emptyList(), listOf(null), listOf("codex"), listOf("claude-code", "anthropic"), listOf(null, "openai", "codex"), listOf("Codex"), listOf("nothing")).forEach { ps ->
            c.ask("shell", { put("providers", list(ps)) }, opt(OperatorReach.shellRefusal(ps, "This crew")))
        }
        c.ask("fixed", {}, list(OperatorReach.REFUSED_AI_PREFS.toList(), OperatorReach.REFUSED_SYNC_PREFS.toList(), OperatorReach.REFUSED_LOUNGE_PREFS.toList(), OperatorReach.PYTHON, OperatorPatch.OWN_WORDS, OperatorPrefsView.WITHHELD))
        return lane("operator-reach", "operator: OperatorLock.reachOf, aiToolChanges, actionChanges, prefsChange, acts, LOOKS; OperatorReach; OperatorPatch; OperatorPrefsView", c)
    }

    // ---- operator-door ---------------------------------------------------------------------------------------------------

    private val hosts = listOf(
        "desk.example", " https://Desk.Example/mcp ", "http://desk.example", "https://http://desk.example", "http://https://x", "", " ", "/", "desk.example:443", "desk_example", "a b", "desk.example?x", "d\u00e9sk.example", "\u5353.example", "-.-", "HTTPS://desk.example", "a".repeat(253), "a".repeat(254),
        "\ud83c\udccf.example", "\u0130.example", "\u0661.example", "desk.example/", "x", "https:///x", "desk\u00a0", "a@b",
    )

    private fun door(): ParityLane {
        val c = ParityAiCourse.Cases()
        val peers = listOf("127.0.0.1", "::1", "[::1]", "0:0:0:0:0:0:0:1%lo", "::ffff:127.0.0.1", "127.9.9.9", "192.0.2.7", "2001:db8::7", "nobody", "", "fe80::1%eth0", "::ffff:192.0.2.7")
        val visitors = listOf(null, "", " ", "160.79.104.0", "160.79.111.255", "160.79.112.0", "160.79.103.255", "161.79.104.1", "160.78.104.1", "32.79.104.1", " 160.79.105.1 ", "::ffff:160.79.106.9", "::160.79.106.9", "2001:db8:1:2:3:4:5:6", "192.0.2.9", "unknown", "160.79.104.1, 192.0.2.1", "127.0.0.1")
        val origins = listOf(null, "", "null", "http://127.0.0.1", "https://localhost:1", "HTTP://LOCALHOST:65535", "http://localhost:65536", "http://localhost:0", "http://[::1]:80", "http://localhost:", "http://localhost/", "http://127.0.0.1.evil.example", "http://localhost:123456", "https://claude.example", " http://localhost", "http://localhost:00080", "http://localhost:\u0661")
        val auths = listOf(null, "", "Bearer made-up", "bearer made-up", " BEARER  made-up ", "Bearer made-up2", "Bearer made-u", "Bearermade-up", "Basic made-up", "Bearer", "Bearer ", "made-up", "Bearer \u00e9")
        fun knock(p: String, f: String?, o: String?, a: String?, t: String?, door: Boolean, only: Boolean, wait: Long) {
            val asked = ArrayList<String>()
            val v = OperatorDoor.knock(p, f, o, a, t, OperatorPrefs(on = true, door = door, onlyClaude = only)) { asked += it; wait }
            c.ask("knock", { put("peer", p); put("forwarded", f); put("origin", o); put("auth", a); put("token", t); put("door", door); put("only", only); put("wait", wait) }, list(v.status, v.way.word, v.address, v.why, v.open, v.badToken, asked))
        }
        val right = "Bearer made-up"
        peers.forEach { p -> knock(p, null, null, right, "made-up", false, true, 0); knock(p, "160.79.104.1", null, right, "made-up", true, true, 0) }
        visitors.forEach { v -> listOf(true to true, true to false, false to true).forEach { (d, o) -> knock("127.0.0.1", v, "https://claude.example", right, "made-up", d, o, 5) } }
        origins.forEach { o -> knock("127.0.0.1", null, o, right, "made-up", false, true, 0); knock("::1", null, o, null, "made-up", true, true, 60_000) }
        auths.forEach { a -> listOf("made-up", "", null, "\u00e9").forEach { t -> knock("127.0.0.1", null, null, a, t, true, true, 0) }; listOf(1L, 59_999, 60_000, 60_001, 600_000, -5).forEach { w -> knock("127.0.0.1", "160.79.104.1", null, a, "made-up", true, true, w) } }
        val r = SplitMix(6801)
        repeat(300) { knock(r.pick(peers.take(6) + peers), r.pick(visitors), r.pick(origins), r.pick(auths), r.pick(listOf("made-up", "made-up", "", null)), r.below(4) > 0, r.below(2) == 0, r.pick(listOf(0L, 0L, 1, 60_000, 90_000))) }

        (visitors.filterNotNull() + peers).distinct().forEach { t -> LoungeAddress.parse(t)?.let { ip -> c.ask("claude", { put("ip", t) }, JsonPrimitive(OperatorDoor.claude(ip))) } }
        val bytes = listOf(listOf(160, 79, 104, 0), listOf(160, 79, 111, 255), listOf(0, 0, 0, 0), listOf(255, 255, 255, 255), listOf(160, 79), emptyList())
        for (a in bytes) for (b in bytes) c.ask("in range", { put("ip", ParityAiCourse.ints(a)); put("base", ParityAiCourse.ints(b)) }, list((-1..33).map { n -> OperatorDoor.inRange(ByteArray(a.size) { a[it].toByte() }, ByteArray(b.size) { b[it].toByte() }, n) }))
        listOf("" to "", "a" to "a", "a" to "b", "a" to "ab", "ab" to "a", "\u00e9" to "e", "\u0000" to "", "" to "\u0000", "ab\u0000" to "ab", "ab" to "ba").forEach { (a, b) -> c.ask("same", { put("a", a); put("b", b) }, JsonPrimitive(OperatorDoor.same(a, b))) }
        (hosts + ParityStir.texts("hosts", hosts.take(8), listOf("https://", "http://", "/", ".", "-", ":", "EXAMPLE"))).forEach { h ->
            c.ask("host", { put("typed", h) }, list(OperatorDoor.host(h), OperatorDoor.connectorUrl(h), OperatorProbe.url(h, "n0"), OperatorPrefs(hostname = h, port = h.length * 97).sanitised().let { list(it.hostname, it.port) }))
        }
        listOf(null, "", "Bearer x", "bearer  x ", "Bearer", "Bearer ", "Bearer\u00a0x", "Basic x", "Bearer X").forEach { a -> c.ask("bearer", { put("auth", a) }, list(OperatorDoor.bearer(a, "x"), OperatorDoor.bearer(a, ""))) }
        c.ask("told", {}, list(OperatorProbe.answer("n0"), OperatorDoor.localUrl(47617), OperatorDoor.addCommand(48000, "made-up"), OperatorDoor.CLAUDE_RANGE))
        for (status in listOf(null, 200, 204, 299, 300, 301, 302, 399, 400, 401, 403, 404, 429, 500, 502, 503, 530, 1033)) for (body in listOf(null, " neue-desk:n0\n", "neue-desk:n1", "door-closed", "x")) {
            val p = OperatorProbe.read(status, body, if (status == null && body != null) body else null, "n0", if (body == "x") "not a host" else "https://Desk.Example", 47617)
            c.ask("probe", { put("status", status); put("body", body); put("error", if (status == null && body != null) body else null); put("host", if (body == "x") "not a host" else "https://Desk.Example") }, list(p.verdict.name, p.words, OperatorProbe.unnamed(p.words, if (body == "x") "not a host" else "https://Desk.Example")))
        }

        // The lockout, step by step: a wrong token, then how long the address waits.
        fun lockout(limit: Int, window: Long, wait: Long, steps: List<Pair<String, Long>>, defaults: Boolean = false) {
            val l = if (defaults) TokenLockout() else TokenLockout(limit, window, wait)
            c.ask("lockout", { put("limit", if (defaults) null else limit); put("window", window); put("waits", wait); put("steps", list(steps)) }, list(steps.map { (a, t) -> if (a.startsWith("?")) l.waitMs(a.drop(1), t) else { l.failed(a, t); l.waitMs(a, t) } }))
        }
        val min = 60_000L
        lockout(0, 0, 0, (0 until 7).map { "a" to it * min } + listOf("?a" to 10 * min, "?a" to 14 * min - 1, "?a" to 14 * min, "?a" to 14 * min + 1, "?b" to 0L, "a" to 15 * min, "?a" to 15 * min), defaults = true)
        lockout(0, 0, 0, (0 until 9).map { "a" to it * 2 * min + it * 30_000 }, defaults = true)
        lockout(0, 0, 0, (0 until 4).map { "a" to it * min } + listOf("a" to 9 * min + 30_000, "?a" to 19 * min + 29_999, "?a" to 19 * min + 30_000), defaults = true)
        lockout(0, 0, 0, (0 until 4).map { "a" to it * min } + listOf("a" to 10 * min - 5, "?a" to 20 * min - 6, "?a" to 20 * min - 5), defaults = true)
        lockout(2, 100, 50, listOf("a" to 0L, "a" to 100L, "a" to 199L, "?a" to 248L, "?a" to 249L, "?a" to 200L, "a" to 249L, "b" to 249L, "b" to 250L, "?b" to 299L, "?b" to 300L))
        lockout(1, 0, 10, listOf("a" to 5L, "?a" to 5L, "a" to 6L)); lockout(0, 0, 10, listOf("a" to 5L)); lockout(3, 100, 50, listOf("a" to 50L, "a" to 10L, "a" to 200L, "a" to 100L))
        repeat(20) { i -> val q = SplitMix(6900L + i); var t = 0L; lockout(2 + q.below(2), 100, 70, List(40) { t += q.pick(listOf(0L, 1, 30, 69, 70, 71, 99, 100, 101)); (if (q.below(3) == 0) "?" else "") + q.pick(listOf("a", "b")) to t }) }
        val many = TokenLockout(1, 10, 100)
        val crowd = TokenLockout(2, 1_000_000, 100)
        c.ask("crowd", {}, list(
            run { repeat(TokenLockout.MAX + 1) { many.failed("n$it", it.toLong()) }; listOf(0, 1, 3_996, 3_997, 4_096).map { many.waitMs("n$it", 4_096) } },
            run { repeat(TokenLockout.MAX + 1) { crowd.failed("n$it", 5) }; crowd.failed("n0", 6); crowd.failed("n2", 6); listOf("n0", "n2").map { crowd.waitMs(it, 6) } },
        ))

        val lines = listOf(
            "2026-01-01T00:00:00Z INF Registered tunnel connection connIndex=0 connection=x", "INF Registered tunnel connection connIndex=1", "Registered tunnel connection CONNINDEX=2", "INF Registered tunnel connection connIndex=3 ip=1", "ERR Connection terminated error=\"x\" connIndex=1", "INF Unregistered tunnel connection connIndex=0", "Unregistered tunnel connection",
            "Registered tunnel connection", "INF Retrying connection in up to 2s connIndex=3", "Connection terminated connIndex=99999999999", "Registered tunnel connection connIndex=99999999999", "connIndex=x connIndex=2 Connection terminated", "registered tunnel connection connIndex=2", "Connection terminated connIndex=0 connIndex=3", "Registered tunnel connection connIndex=\u0661", "",
        )
        fun tunnel(xs: List<String>) { var up = emptySet<Int>(); c.ask("tunnel", { put("lines", strs(xs)) }, list(xs.map { l -> TunnelHealth.next(up, l)?.also { up = it }?.sorted() })) }
        tunnel(lines); repeat(12) { val q = SplitMix(6950L + it); tunnel(List(14) { q.pick(lines) }) }
        ParityStir.texts("tunnel lines", lines, listOf("connIndex=", "connIndex=7", "Registered tunnel connection", "Unregistered tunnel connection", "Connection terminated")).chunked(10).forEach(::tunnel)
        c.ask("fixed", {}, list(OperatorProbe.PATH, OperatorProbe.CLOSED, TunnelHealth.REGISTERED, TunnelHealth.LOST.toList()))
        return lane("operator-door", "operator: OperatorDoor, TokenLockout, OperatorProbe, TunnelHealth", c)
    }

    // ---- operator-files --------------------------------------------------------------------------------------------------

    private val typed = listOf(
        "", " ", "/", "logs/neue.log", " logs\\neue.log ", "logs//neue.log", "/etc/x", "\\x", "C:\\x", "c:/x", "logs/x:stream", "~", "~/x", "a/~b", "..", "a/..", "a/../b", "a/./b", ".", "a/...", "a/..b", ".hidden", "a\u0001b", "a\tb", "a\nb", "a\u007fb", "a".repeat(1024), "a".repeat(1025), " ${"a".repeat(1024)} ", "a/", "a\\\\b", "a. ", "a./b", "a /b", "\u00a0a", "a\u001f",
    )
    private val opened = listOf(
        "secrets", "secrets/x", "Secrets/x", "SECRETS", "secrets.", "secrets /x", "secret", "secretsx/y", "a/secrets/x", "cli-run/a", "browser/Default/Cookies", "browser", "browsers/x", "ai", "ai/credentials.json", "ai/credentials.old", "ai/credentials", "ai/.credentials.tmp", "ai/.credentials", "ai/.credential", "ai/remote/pins.json", "ai/remote", "ai/remotes/x",
        "ai/run/token", "ai/run", "ai/runs/x", "Ai/remote/x", "ai/crews/c1/log-1.jsonl", "ai/guides/d1.book.json", "ai/guides/d1.notes.json", "ai/guides/d1.notes.jsx", "ai/guides/d1.notes.jso-2", "AI/Guides/D1.NOTES.JSON", "ai/guide-recovery/d1/2.notes.json", "ai/guide-recovery/d1.notes.json.tmp", "ai/guides/x/d1.notes.json", "ai/guides", "ai/guides/", "ai/playbooks/d1.notes.json", "a/guides/d1.notes.json", "ai/guides/d1.note.json", "ai/guides/notes.json", "ai/guides/.notes.json",
        "operator/inbox.jsonl", "operator/channel.json", "operator/.inbox.jsonl.tmp", "operator/.channel.json.tmp", "OPERATOR/Inbox.JSONL", "operator/inbox.jsonl.bak", "operator/log.jsonl", "inbox.jsonl", "x/operator/inbox.jsonl", "lounge/members.json", "members.json", "Members.JSON", "members.json.bak", "credentials.json", "x/credentials.txt", "x/Credentials.JSON", "x/.credentials.tmp", "x/credentials", "x/mycredentials.json",
        "a/key.jks", "a/key.P12", "a/k.pfx", "a/k.pem", "a/k.key", "a/k.keystore", "a/k.key.txt", "a/key", ".key", "a.key/b", "a/k.pem.", "a/k.pem ", "a/k.\u212aey", "ai/credentials.json/x", "", "logs/neue.log",
        "backups", "backups/last-version.txt", "backups/before-1.3.2/files/ai/a.md", "BACKUPS/Before-1.making", "backups/before", "backups/replaced", "backups/replaced-2/operator/inbox.jsonl", "backups/x/before-1", "ai/backups/before-1", "bac\u212aups/before-1",
        "ai/GUIDES/x.Notes.Json.conflict", "ai/gu\u0130des/x.notes.json", "\u00e4i/guides/x.notes.json",
    )
    private fun ParityAiCourse.Cases.open(t: String) {
        val n = OperatorFiles.normalise(t)
        ask("open", { put("path", t) }, list(n.path, n.why, n.path?.let(OperatorFiles::refusal), OperatorFiles.refusal(t)))
    }

    private val folders = listOf(
        listOf("/srv/ada/neue" to "<data>", "/srv/ada" to "<home>", "/tmp" to "<temp>", "/srv/ada/neue/work" to "<work>"), listOf("C:\\People\\Ada\\Neue\\" to "<data>", "C:\\People\\Ada" to "<home>", "C:\\" to "<root>"),
        listOf("/Q/r" to "<q>", "/q/R" to "<Q>", " /x/y// " to "<a>", "/X/Y" to "<b>", "x\\y/z" to "<c>"), emptyList(), listOf("a/b" to "a/b/a/b", "/a/a" to "$1"), listOf("/\u0130/\u0131\u00df" to "<i>", "/\u212a/s" to "<k>"),
    )
    private val scrubbed = listOf(
        "data /srv/ada/neue/logs, home /SRV/ADA/x, \\srv\\ada\\neue, {\"p\":\"\\\\srv\\\\ada\\\\neue\\\\x\"}, /srv/ada/neue/work/a /tmp/x", "C:\\People\\Ada\\Neue\\logs c:/people/ada/neue C:\\\\People\\\\Ada\\\\x C:\\x", "/x/y/z x/y/z /x/yy \\x\\y a/b/a/b a/ba/b", "/a/a/a/a /A/a", "/Q/r/1 /q/R/2 /q/r/3",
        "see https://site.example/@ada/course?x=1 and http://a.example/ and https://b.example/x). <https://c.example/y> 'https://d.example/z' [https://e.example/q] HTTPS://f.example/x https:///x https://g.example/a/b\u00e9 https://h.example", "", "/i/i\u00df /\u0130/\u0131\u1e9e /k/S /\u212a/\u017f", "https://x.example/srv/ada/neue/x",
        "https://a.example\\x/y https://\"/x http://a>/x",
    )

    private fun files(): ParityLane {
        val c = ParityAiCourse.Cases()
        val words = listOf("..", "/", "\\", "//", "secrets", "SECRETS", "browser", "cli-run", "ai/", "remote/", "run/", "credentials.", ".credentials", "operator/", "inbox.jsonl", "channel.json", ".tmp", "guides/", ".notes.json", ".key", ".pem", "C:", ":", ".", " ", "~", "members.json")
        (typed + opened + ParityStir.texts("paths opened", typed.filter { it.length < 200 } + opened, words)).distinct().forEach { c.open(it) }
        val r = SplitMix(6811)
        repeat(300) { c.open(List(1 + r.below(4)) { r.pick(words + listOf("ai", "guides", "d1", "x.json")) }.joinToString(if (r.below(2) == 0) "/" else "")) }

        val long = "0123456789".repeat(2_940)
        val texts = listOf("", "short", long.take(14_700), long.take(14_701), long.take(29_400), long, "\u00e9\ud83c\udccf".repeat(6_000))
        texts.forEachIndexed { i, t -> listOf(0, -5, 1, 14_699, 14_700, 14_701, 15_000, 29_399, 29_400, 99_999).forEach { at -> val p = OperatorPaging.page(t, at, if (at == 1) "next_from" else "offset"); if (i < 6 || at == 0 || at == 15_000) c.ask("page", { put("which", i); put("offset", at); put("more", if (at == 1) "next_from" else "offset") }, list(held(p), p.takeLast(70).filter { it.code < 0x80 })) } }

        (opened + typed.filter { it.length < 100 } + ParityStir.texts("tree", opened, words)).distinct().forEach { t -> c.ask("tree", { put("rel", t) }, list(DataTree.visible(t), DataTree.idOf(t), DataTree.relOf(t), DataTree.relOf("data/$t"), DataTree.relOf("data$t"))) }

        val put = listOf("/srv/ada", "\\", "\\\\", "/", "ADA", "neue", "https://", "http://x.example/", " ", "\"", ")", "/x/y")
        for (f in folders) for (t in scrubbed) c.ask("scrub", { put("folders", ParityAiCourse.links(f)); put("text", t) }, JsonPrimitive(PathScrub(f).scrub(t)))
        ParityStir.texts("scrubbed", scrubbed, put).forEach { t -> val f = folders[t.length % folders.size]; c.ask("scrub", { put("folders", ParityAiCourse.links(f)); put("text", t) }, JsonPrimitive(PathScrub(f).scrub(t))) }
        (folders.flatten().map { it.first } + listOf("", "/", "/a", "a", "a/b", "a\\b/", "//a//", "//a//b//", " / a / ", "\\\\srv\\x\\")).forEach { p -> c.ask("forms", { put("path", p) }, strs(PathScrub.forms(p))) }
        scrubbed.forEach { t -> c.ask("addresses", { put("text", t) }, JsonPrimitive(PathScrub.addresses(t))) }
        c.ask("fixed", {}, list(OperatorFiles.THROUGH_THE_INBOX.toList(), OperatorFiles.REFUSED_FOLDERS.toList(), OperatorPaging.SIZE, DataTree.ROOT, DataTree.HIDDEN.toList(), PathScrub.SEGMENTS))
        return lane("operator-files", "operator.OperatorFiles, OperatorPaging; files.DataTree, PathScrub", c)
    }

    // ---- operator-scripts ------------------------------------------------------------------------------------------------

    /** Places with everything a shell, a batch file, a script of Windows' own or XML reads as its own. */
    private val places = listOf(
        "C:\\People\\Ada\\neue\\new.msi", "C:\\Program Files\\Neue Master Tool\\Neue Master Tool.exe", "/Applications/Neue Master Tool.app", "it's 100% \"here\" & <there>|$(x) `y` %TEMP%\\a'b.exe", "", " ", "''", "a\nb", "a\n  |b", "|x", "\u00e9\u5353.exe", "a\\", "a/b\\c.exe", "x%%y", "\\", "a\r\n|b", "\t|c", "$1 \\1 {d}",
    )

    private fun scripts(): ParityLane {
        val c = ParityAiCourse.Cases()
        val r = SplitMix(6821)
        fun texts(n: Int, make: (Int, () -> String) -> Unit) = (0 until n).forEach { i -> var k = 0; make(i) { if (i < places.size) places[(i + k++) % places.size] else r.pick(places) } }
        texts(60) { i, p ->
            val (new, exe, alive) = Triple(p(), p(), p()); val (version, from) = p() to p(); val (log, quit) = p() to p()
            val kept = if (i % 3 == 0) null else p(); val pid = listOf(1L, 4242, -7, 9_999_999_999)[i % 4]; val server = i % 2 == 0
            c.ask("windows", { put("args", list(new, kept, exe, alive, version, from, log, pid, quit, server)) }, list(Unattended.windows(new, kept, exe, alive, version, from, log, pid, quit, server)))
            val why = p() + "; 3 > 2 & 1 < 2 | 100%"
            c.ask("rollback", { put("args", list(new, alive, exe, version, from, log, pid, why, quit)) }, list(Unattended.windowsRollback(new, alive, exe, version, from, log, pid, why, quit)))
            c.ask("manual", { put("args", list(new, kept, pid, log, quit)) }, list(Unattended.windowsManual(new, kept, pid, log, quit)))
            c.ask("restart", { put("args", list(exe, pid, log, quit)) }, list(Unattended.windowsRestart(exe, pid, log, quit)))
            c.ask("sh restart", { put("args", list(listOf(new, exe).take(1 + i % 2), pid, quit)) }, list(Unattended.shRestart(listOf(new, exe).take(1 + i % 2), pid, quit)))
            c.ask("keeper", { put("args", list(exe, quit)) }, list(Unattended.windowsKeeper(exe, quit), Unattended.macAgent(exe, quit), MacInstall.holdSh(quit), MacInstall.quote(exe)))
            c.ask("task", { put("keeper", exe); put("start", version) }, JsonPrimitive(Unattended.windowsTask(exe, version)))
            val check = if (i % 4 == 0) null else MacInstall.Check(alive, version, from, log, listOf(120, 180, 5)[i % 3], server)
            val hold = if (i % 5 == 0) null else quit
            c.ask("mac", { put("args", list(new, exe, pid, log, check?.let { list(it.alive, it.version, it.from, it.report, it.seconds, it.server) }, hold)) }, list(MacInstall.script(new, exe, pid, log, check, hold)))
        }
        val apps = listOf("/Applications/Neue Master Tool.app/Contents/MacOS/Neue Master Tool", ".app/Contents/x", "/a.app/b.app/Contents/x", "/usr/bin/java", "", "/x.app/contents/", "a.app/Contents/", "/x/Neue.app/Contents", "\u00e9.app/Contents/", "/a.app/Contents/b.app/Contents/")
        apps.forEach { a -> c.ask("bundle", { put("command", a) }, opt(MacInstall.bundleOf(a))) }

        val logs = listOf(
            null, "", "  started 1.2.9 at 77", "started 1.2.9 at 78  ", "started 1.2.9 at  79", "installing 1.2.9 over 1.2.8\r\ninstalled 1.2.9, starting it\r\nalive 1.2.9\nstarted 1.2.9 at 1000", "x installing 1.2.9 over 1.2.8\nrolled back 1.2.9 to 1.2.8: late\n\n", " started 1.2.9 at 5 \nstarted 1.2.9 at x\nstarted 1.2.9 at ", "started 1.2.9 at 7 at 8", "failed 1.2.9: no\nwaited 60 s for the old process 7 to end: ended it by force",
            "reinstalling 1.2.9\nnot alive\nalive  1.2.9\nalive\t1.2.9\nalive \u00a01.2.9\n\u00a0alive 1.2.9", "installing 1.2.9 and alive 1.2.9 and rolled back 1.2.9", "alive 1.2.9\nfailed 1.2.8\ninstalling 1.2.9", "alive 1.2.9\nstarted 1.2.9 at 3\nalive 1.2.8", "alive alive alive", "ALIVE 1.2.9\nStarted 1.2.9 at 5", "started started 1.2.9 at 4", "alive ",
        )
        fun read(l: String?, v: String) = c.ask("log", { put("log", l); put("version", v) }, list(
            Unattended.outcomes(l).map { list(it.word, it.version, it.line) }, Unattended.last(l)?.let { list(it.word, it.version, it.line) }, Unattended.firstStart(l, v), Unattended.startedAt(l, v),
        ))
        logs.forEach { read(it, "1.2.9"); read(it, "1.2.8") }
        ParityStir.texts("update logs", logs.filterNotNull(), listOf("alive ", "failed ", "rolled back ", "installing ", "started ", "1.2.9", " at ", " at 12", "\n", "\r")).forEach { read(it, "1.2.9") }
        // In pieces: a fixture may not hold the app's own name as a folder's is written.
        val names = listOf("neue-master-tool-10.22.33.msi", "neue-master-tool-.2.9.msi", "neue-master-tool-1..9.msi", "neue-master-tool-1.2..msi", "neue-master-tool-1.2.9-.msi", "neue-master-tool-1.2.9.msi", "neue-master-tool-1.2.9-arm64.dmg", "neue-master-tool-1.2.9-X64.dmg", "neue-master-tool-1.2.msi", "neue-master-tool-1.2.9.exe", "xneue-master-tool-1.2.9.msi", "neue-master-tool-1.2.9.msi\n", "neue-master-tool-1.2.9.msi\nx", "neue-master-tool-01.002.0003-x-y.deb", "neue-master-tool-1.2.9-x.deb", "neue-master-tool-1.2.\u0669.msi", "neue-master-tool-1.2.9.1.msi")
        (names + ParityStir.texts("kept names", names, listOf("neue-master-tool-", "1.2.3", "-arm64", ".msi", ".dmg", "."))).forEach { n -> c.ask("kept", { put("name", strs(n.split("-"))) }, list(Unattended.keptVersion(n), Unattended.keptName(n, "msi").split("-"))) }

        val h = Unattended.CRASH_WINDOW_MS
        listOf(null, 100L).forEach { from ->
            listOf(listOf(100L, 100 + h, 100 + h), listOf(100L, 100 + h, 101 + h), listOf(99L, 100, 200), listOf(100L, 200), listOf(1L, 100, 150, 200, 9 * h)).forEach { ats ->
                val crashes = ats.mapIndexed { i, a -> a to (if (i == 9) "x" else "1.2.9") }
                c.ask("crashes", { put("from", from); put("crashes", list(crashes)); put("version", "1.2.9") }, JsonPrimitive(Unattended.crashRollback(from, "1.2.9", crashes)))
                c.ask("crashes", { put("from", from); put("crashes", list(crashes + (100L to "1.2.8"))); put("version", "1.2.8") }, JsonPrimitive(Unattended.crashRollback(from, "1.2.8", crashes + (100L to "1.2.8"))))
            }
        }
        for (on in listOf(true, false)) for (at in listOf(null, 0L, -1L, 1L, 5L)) c.ask("needs server", { put("on", on); put("at", at) }, list(Unattended.needsServer(on, at?.let { OperatorAlive("1", 1, serverAt = it) }), Unattended.aliveSeconds(on)))

        val notes = listOf(
            "The card database moves to schema 4.", "No SQLite schema change (still 4).", "x\n  Schema: 5  \ny", "Migrates the decks", "unmigrated", "The same schema", "The schema is still four.", "As it was: schema 4", "as they were, schema 4", "as it is, schema 4", "nothing in the schema moved", "notable schema move", "schemas", "schema_x", "The schema moves.\r\nno migration", "no migration\nMIGRATION of x", "",
            "sch\u00e9ma", "\u00e9schema", "schema\u0301", "no\u0301t schema", "immigrate", "is not: migrate", "A schema, unchanged", "\u212anot schema", "schema\u00e9",
        )
        (notes + ParityStir.texts("schema notes", notes, listOf("schema", "Migrat", "no ", "not", "still", "as it was", "as they were", "same", "_", "nothing", "\n"))).forEach { n -> c.ask("schema", { put("notes", n) }, opt(Unattended.schemaChange(n))) }
        val by = linkedMapOf("1.2.10" to notes[0], "1.2.9" to notes[0], "1.2.8" to notes[0], "1.3.0" to notes[1], "1.2.11" to "Migrates\nschema 6", "neue" to notes[0], "1.2.10-beta" to notes[0], "v1.2.9" to notes[2])
        listOf("1.2.8" to "1.2.11", "1.2.7" to "1.2.9", "1.2.11" to "1.2.8", "1.0.0" to "2.0.0", "neue" to "1.2.9", "1.2.9" to "1.2.9").forEach { (f, t) -> c.ask("schemas", { put("notes", list(by)); put("from", f); put("to", t) }, ParityJson.outcome { list(Unattended.schemaChanges(by, f, t)) }) }
        c.ask("schemas", { put("notes", list(mapOf("99999999999.1.1" to "schema 5"))); put("from", "1.0.0"); put("to", "2.0.0") }, ParityJson.outcome { list(Unattended.schemaChanges(mapOf("99999999999.1.1" to "schema 5"), "1.0.0", "2.0.0")) })
        // `trimMargin`, which cuts every script of Windows' own XML and of the Mac's.
        listOf("", "|", "\n|a\n", " \n  |a\n b\n\t|c|\n ", "|a\n\n|b", "\n\n|a\n\n", "a", "\n", " |a ", "\u00a0|a\n\u00a0", "a\r\n|b\r\n", "\n|a\n  ").forEach { t -> c.ask("margin", { put("text", t) }, JsonPrimitive(t.trimMargin())) }
        listOf(emptyList(), listOf("a crew"), listOf("a crew", "a study")).forEach { b -> c.ask("busy", { put("busy", strs(b)) }, JsonPrimitive(Unattended.busyWords(b))) }
        listOf("C:\\Lanterns\\n.cmd", "C:\\Lanterns\\Tom & Ann (1)\\Zo\u00eb\\n.cmd", "D:\\n.cmd", "\\\\server\\people\\Tom & Ann\\n.cmd", "\\\\?\\C:\\x\\n.cmd", "n.cmd", "\\n.cmd", "").forEach { p ->
            val (words, folder) = Unattended.windowsBegins(p)
            c.ask("begins", { put("path", p) }, list(strs(words), folder))
        }
        c.ask("started", {}, list(Unattended.startedLine("1.2.9", 77), Unattended.forcedLine(77), MacInstall.waitingLine("1.2.9", "1.2.8")))
        c.ask("fixed", {}, list(Unattended.ALIVE_SECONDS, Unattended.SERVER_SECONDS, Unattended.CRASHES_TO_ROLL_BACK, Unattended.CRASH_WINDOW_MS, Unattended.UPDATES, Unattended.LOG, Unattended.KEEP, Unattended.INSTALLING, Unattended.ALIVE, Unattended.INSTALLED, Unattended.ROLLED_BACK, Unattended.FAILED, Unattended.STARTED, Unattended.HOLD, Unattended.HOLD_MINUTES, Unattended.SHUTDOWN_MINUTES, Unattended.WAIT_CEILING, Unattended.TASK, Unattended.AGENT, Unattended.MINUTES, Unattended.QUIT, MacInstall.HOLD, MacInstall.REHOLD))
        return lane("operator-scripts", "operator.Unattended; update.MacInstall", c)
    }

    // ---- operator-sight --------------------------------------------------------------------------------------------------

    private fun box(b: ShotBox) = list(b.x, b.y, b.w, b.h)
    private fun node(n: SightNode): JsonElement = list(n.role, n.name, n.description, n.states, n.bounds?.let(::box), n.children.map(::node))

    private fun sight(): ParityLane {
        val c = ParityAiCourse.Cases()
        val at = listOf(-20, -1, 0, 1, 50, 99, 100, 101, Int.MAX_VALUE)
        for (x in at) for (w in listOf(-5, 0, 1, 40, 100, 200, Int.MAX_VALUE)) c.ask("inside", { put("box", list(x, 10, w, 30)) }, list(ShotBox.inside(x, 10, w, 30, 100, 60)?.let(::box), ShotBox.inside(10, x, 30, w, 100, 60)?.let(::box), ShotBox(x, 1, w, 2).right, ShotBox(1, x, 2, w).bottom))

        // Two pictures: blocks of a colour painted on a plain ground, so an input is a few numbers.
        fun picture(w: Int, h: Int, blocks: List<List<Int>>) = IntArray(w * h) { 0xff204060.toInt() }.also { px -> blocks.forEach { (x, y, bw, bh, by) -> for (j in y until minOf(h, y + bh)) for (i in x until minOf(w, x + bw)) px[j * w + i] += by } }
        fun compare(w: Int, h: Int, a: List<List<Int>>, b: List<List<Int>>, tolerance: Int = ShotCompare.TOLERANCE, short: Int = 0) {
            val d = ShotCompare.compare(picture(w, h, a), picture(w, h, b).let { it.copyOf(it.size - short) }, w, h, tolerance)
            c.ask("compare", { put("size", list(w, h)); put("a", list(a)); put("b", list(b)); put("tolerance", tolerance); put("short", short) }, d?.let { list(it.changed, it.total, it.regions.map(::box), it.fraction, it.words(), it.words(1.5, 7, -3)) } ?: JsonNull)
        }
        compare(40, 40, emptyList(), emptyList()); compare(0, 0, emptyList(), emptyList()); compare(40, 40, emptyList(), emptyList(), short = 1); compare(0, 9, emptyList(), emptyList())
        listOf(24, 25, 24 shl 8, 25 shl 8, 25 shl 16, 24 shl 16, -24, -25, 0x0a000000).forEach { by -> compare(40, 40, emptyList(), listOf(listOf(17, 3, 1, 1, by))); compare(40, 40, emptyList(), listOf(listOf(0, 0, 2, 2, by)), 0); compare(20, 20, emptyList(), listOf(listOf(0, 0, 2, 2, by)), -1) }
        // A cell two rows up is not touching, though its group came first.
        compare(80, 64, emptyList(), listOf(3 to 0, 3 to 1, 3 to 2, 2 to 3, 1 to 3, 1 to 1).map { (x, y) -> listOf(x * 16, y * 16, 1, 1, 60) })
        compare(100, 50, emptyList(), listOf(listOf(0, 0, 3, 3, 90), listOf(16, 16, 1, 1, 90), listOf(60, 0, 40, 50, 90), listOf(99, 49, 1, 1, -90)))
        compare(320, 32, emptyList(), (0 until 10).map { listOf(it * 32, 0, 2 + it % 3, if (it == 4) 20 else 2, 60) })
        compare(64, 64, emptyList(), listOf(listOf(48, 0, 1, 1, 60), listOf(32, 16, 1, 1, 60), listOf(16, 32, 1, 1, 60), listOf(0, 48, 1, 1, 60)))
        val r = SplitMix(6831)
        repeat(40) {
            val (w, h) = 1 + r.below(120) to 1 + r.below(90)
            fun blocks() = List(r.below(6)) { listOf(r.below(w), r.below(h), 1 + r.below(30), 1 + r.below(30), r.pick(listOf(20, 30, 30 shl 8, 24 shl 16, 60))) }
            val a = blocks()
            compare(w, h, a, if (r.below(3) == 0) a + blocks() else blocks())
        }
        c.ask("sizes", {}, list(ShotCompare.compare(IntArray(3), IntArray(3), 2, 2) == null, ShotCompare.compare(IntArray(4), IntArray(4), 2, 2) == null))
        c.ask("words", {}, list(ShotDiff(1, 0, emptyList()).words(), ShotDiff(1, 3, emptyList()).fraction, ShotDiff(2, 3, listOf(ShotBox(1, 2, 3, 4))).words(0.333, 5, 6), ShotDiff(1, 100_000, listOf(ShotBox(0, 0, 9, 9), ShotBox(5, 5, 1, 1))).words(1e12)))

        val tree = SightNode("frame", "Neue", children = listOf(
            SightNode("panel", children = listOf(SightNode("push button", "Groups", "Groups", listOf("enabled", "focused", "showing"), ShotBox(1, 2, 3, 4)), SightNode("filler", " ", "A note", bounds = ShotBox(0, 0, 0, 0)), SightNode("label", "", "", listOf("selected", "disabled")))),
            SightNode("group", "The groups panel", children = listOf(SightNode("list", children = listOf(SightNode("", "Row\none", "d".repeat(130)), SightNode("", "", "\n"), SightNode("text", "n", " "), SightNode(" ", "x".repeat(121)))), SightNode("unknown", children = listOf(SightNode("check box", "GROUPS", "other", listOf("checked", "pressed", "expanded", "collapsed", "editable", "Focused")))))),
        ))
        val unders = listOf(null, "", " ", "groups", "GROUPS", "row", "nobody", "Neue", " panel")
        fun lines(n: SightNode, u: String?) { val ls = SightTree.lines(n, u); c.ask("tree", { put("root", node(n)); put("under", u) }, strs(ls)) }
        unders.forEach { lines(tree, it) }
        val roles = listOf("panel", "filler", "layered pane", "root pane", "viewport", "scroll pane", "unknown", "group", "", "push button", "text", "menu")
        roles.forEach { lines(SightNode(it), null); lines(SightNode(it, "a", "b"), null) }
        fun made(d: Int): SightNode = SightNode(r.pick(roles), r.pick(listOf("", "", " ", "Groups", "Deck", "one\ntwo", "\u0130stanbul")), r.pick(listOf("", "", "Deck", "says more")), List(r.below(3)) { r.pick(listOf("focused", "enabled", "selected", "disabled")) }, if (r.below(2) == 0) null else ShotBox(r.below(9), 1, 2, 3), if (d == 0) emptyList() else List(r.below(4)) { made(d - 1) })
        repeat(40) { lines(made(4), r.pick(unders + listOf("deck", "\u0131stanbul", "two"))) }
        listOf(1_499, 1_500, 1_501, 1_700).forEach { n -> val ls = SightTree.lines(SightNode("panel", children = List(n) { SightNode("text", "n$it") })); c.ask("many", { put("n", n) }, list(ls.size, ls.last())) }
        c.ask("fixed", {}, list(ShotCompare.CELL, ShotCompare.TOLERANCE, ShotCompare.REGIONS, SightTree.LINES))
        return lane("operator-sight", "operator: ShotBox, ShotDiff, ShotCompare, SightTree", c)
    }

    // ---- operator-updates ------------------------------------------------------------------------------------------------

    private fun release(r: Release): JsonElement = list(r.versionName, r.tagName, r.notes, r.apkUrl, r.apkSizeBytes, r.htmlUrl, r.isPreRelease, r.hasApk, r.assets.map { list(it.name, it.url, it.sizeBytes) })

    private val answers = listOf(
        """{"tag_name":"v1.4.9","name":"n","body":"\n What is new. \u00a0\n","draft":false,"prerelease":false,"html_url":"https://github.example/r","extra":[1],"assets":[{"name":"a.msi","browser_download_url":"https://github.example/a.msi","size":12,"id":4},{"name":"b.APK","browser_download_url":"https://github.example/b.apk","size":2048},{"name":"c.apk","size":1}]}""",
        """{"tag_name":"v1.4.9","body":null,"assets":[]}""", """{"tag_name":"v1.4.9","prerelease":true,"assets":[{"name":"a.apk"}]}""", """{"tag_name":"vV1.5.0"}""", """{"tag_name":"Vv1.5.0"}""", """{"tag_name":"neue-v1.2.9","draft":true}""", """{"tag_name":"1.4.8"}""", """{"tag_name":"v1.4.9-beta.2","prerelease":true,"assets":[{"name":".apk","size":"9"}]}""",
        "{}", """{"tag_name":null,"draft":null,"assets":[{}]}""", """{tag_name:v2.0.0}""", """{"tag_name":"v99999999999.1"}""", """{"tag_name":"v2.0.0","assets":[{"name":"x.apks"},{"name":"apk"}]}""",
    )

    private fun asked(status: Int, body: String): JsonElement {
        // Its words are the reader's own library's when an answer does not read, and held only as a failure.
        fun <T> said(r: Result<T>, say: (T) -> JsonElement): JsonElement = r.fold(say) { e -> JsonPrimitive(e.message?.takeIf { it.startsWith("GitHub returned") } ?: "unreadable") }
        val api = answeringReleases(status, body)
        return runBlocking { list(said(api.latestRelease()) { it?.let(::release) ?: JsonNull }, said(api.releases()) { all -> list(all.map(::release)) }) }
    }

    private fun checked(body: String, status: Int, now: String): JsonElement = ParityJson.outcome {
        runBlocking {
            when (val s = UpdateChecker(answeringReleases(status, body), now).check()) {
                UpdateStatus.UpToDate -> list("up to date")
                is UpdateStatus.Available -> list("available", s.release.tagName)
                is UpdateStatus.AvailableWithoutApk -> list("no apk", s.release.tagName)
                is UpdateStatus.Failed -> list("failed", s.message.takeIf { it.startsWith("GitHub returned") } ?: "unreadable")
            }
        }
    }

    private fun updates(): ParityLane {
        val c = ParityAiCourse.Cases()
        val urls = ArrayList<JsonElement>()
        runBlocking { val api = answeringReleases(404, "") { u, h -> urls.add(list(u, h)) }; api.latestRelease(); api.releases(); api.releases(5) }
        c.ask("asked", {}, list(urls))
        fun one(body: String) {
            if (runCatching { runBlocking { answeringReleases(200, body).latestRelease() } }.isFailure) return
            c.ask("releases", { put("status", 200); put("body", body) }, asked(200, body)); c.ask("releases", { put("status", 200); put("body", "[$body,$body]") }, asked(200, "[$body,$body]"))
            listOf("1.4.8", "1.4.9-beta.1", "2.0.0", "neue").forEach { v -> c.ask("check", { put("status", 200); put("body", body); put("now", v) }, checked(body, 200, v)) }
        }
        answers.forEach(::one)
        ParityStir.documents("release answers", answers).forEach(::one)
        listOf(404, 403, 500, 301).forEach { s -> c.ask("releases", { put("status", s); put("body", answers[0]) }, asked(s, answers[0])); c.ask("check", { put("status", s); put("body", answers[0]); put("now", "1.0.0") }, checked(answers[0], s, "1.0.0")) }
        listOf("[]", "", "not json").forEach { b -> c.ask("releases", { put("status", 200); put("body", b) }, asked(200, b)); c.ask("check", { put("status", 200); put("body", b); put("now", "1.0.0") }, checked(b, 200, "1.0.0")) }

        fun limits(l: MemoryGuard.Limits) = list(l.warnMb, l.restartMb, l.ceilingMb)
        val sizes = listOf(0L, 8_192, 16_383, 16_384, 16_388, 32_768, 65_536, 131_072)
        for (p in sizes) for (m in listOf(null, 0L, 10_000, 21_846, 50_000, 200_000)) c.ask("limits", { put("mb", p); put("commit", m) }, limits(MemoryGuard.limits(p, m)))
        val l = MemoryGuard.limits(16_384, 20_000)
        val hour = 60 * 60_000L
        val memories = listOf(MemoryGuard.Memory(), MemoryGuard.Memory(true), MemoryGuard.Memory(false, 100 * hour), MemoryGuard.Memory(true, 99 * hour), MemoryGuard.Memory(true, 99 * hour + 1, listOf(94 * hour, 94 * hour + 1)), MemoryGuard.Memory(false, null, listOf(94 * hour + 1, 95 * hour)), MemoryGuard.Memory(true, null, listOf(1, 2, 3, 95 * hour)))
        fun memory(m: MemoryGuard.Memory) = list(m.warned, m.notedAt, m.restarts)
        for (mb in listOf(4_095L, 4_096, 8_191, 8_192, 16_383, 16_384)) for (m in memories) for (free in listOf(null, 3_071L, 3_072)) {
            val acts = listOf(false to false, true to false, true to true, false to true).map { (idle, busy) -> MemoryGuard.decide(mb, l, MemoryGuard.Scene(idle, busy), m, 100 * hour, free) }
            c.ask("guard", { put("mb", mb); put("memory", memory(m)); put("free", free) }, list(acts.map { list(it.name, memory(MemoryGuard.after(m, it, 100 * hour))) }, MemoryGuard.pastCeiling(mb, l, free)))
        }
        fun rise(xs: List<Pair<Long, Long>>) { val m = MemoryRise(); c.ask("rise", { put("readings", list(xs)) }, list(xs.map { (p, h) -> list(m.add(p, h), m.perMinute()) })) }
        rise((0L..12).map { 100 + it * 30 to 50L }); rise((0L..12).map { 100 + it * 30 - (if (it == 3L) 1 else 0) to 50L }); rise((0L..12).map { it * 40 to it * 26 }); rise((0L..12).map { it * 40 to if (it == 5L) 256L else 0L }); rise((0L..12).map { it * 40 to if (it == 5L) 257L else 0L }); rise((0L..24).map { (if (it < 4) 9_000 else 100 + it * 31) to 1L }); rise((0L..11).map { -it * 7 to 1L }); rise((0L..14).map { it * 40 to if (it < 2) 9_000L else 0L })
        val flags = listOf(RestGiveBackPlan.AT_REST, RestGiveBackPlan.JDK_DEFAULTS, RestGiveBackPlan.Flags(30, 30, 90_000), RestGiveBackPlan.Flags(31, 90, -1), RestGiveBackPlan.Flags(50, 40, 1))
        for (a in flags) for (b in flags) c.ask("rest", { put("from", list(a.minFree, a.maxFree, a.periodicMs)); put("to", list(b.minFree, b.maxFree, b.periodicMs)) }, list(ParityJson.outcome { list(RestGiveBackPlan.steps(a, b)) }, RestGiveBackPlan.words(b)))

        for (configured in listOf(null, "", "x")) for (bits in 0 until 16) for (auto in listOf(null, true, false)) {
            val s = ClassArchive.Seen(configured, bits and 1 > 0, auto, if (bits and 2 > 0) "x" else if (auto == null) "" else null, bits and 4 > 0, bits and 8 > 0)
            c.ask("archive", { put("configured", configured); put("sharing", s.sharing); put("auto", auto); put("writes", s.writesAtExit); put("file", s.file); put("folder", s.folder) }, JsonPrimitive(ClassArchive.state(s).name))
        }
        val names = listOf("neue-2.jsa", "neue-1.2.9.jsa", "neue-10.jsa", "neue-1.2.9.jsa.aside-7", "neue-x.jsa.probe-1", "neue.jsa", "other.jsa", "neue-1.jsa.bak", "neue-", "neue-\ud83c\udccf.jsa", "neue-\uffee.jsa", "Neue-1.jsa", "neue-.jsa")
        ClassArchive.State.entries.forEach { st -> listOf(true, false).forEach { off ->
            c.ask("archive steps", { put("names", strs(names)); put("state", st.name); put("off", off) }, list(ClassArchive.steps(names, "neue-1.2.9.jsa", st, off).map { s -> when (s) { is ClassArchive.Step.Delete -> list("delete", s.name); is ClassArchive.Step.TurnOff -> list("off", s.name); is ClassArchive.Step.TurnOn -> list("on", s.name); ClassArchive.Step.CheckWritable -> list("check") } }))
            for (bytes in listOf(null, 0L, 1L, 524_287L, 524_288L, 90_000_000L)) for (w in listOf(null, true, false)) if (bytes == null || w == null) c.ask("archive line", { put("state", st.name); put("off", off); put("bytes", bytes); put("writable", w) }, JsonPrimitive(ClassArchive.line(st, "neue-1.jsa", bytes, if (off) "the switch" else null, if (w == true) listOf("deleted a", "deleted b") else emptyList(), w)))
        } }
        names.forEach { n -> c.ask("archive name", { put("name", n) }, list(ClassArchive.ours(n), ClassArchive.asideName(n, 77), ClassArchive.fileName(n))) }
        fun tried(t: String) = c.ask("tried", { put("text", t) }, runCatching { lenient.decodeFromString(ClassArchive.Tried.serializer(), t) }.getOrNull()?.let { x -> list(x.has("a1"), lenient.encodeToString(ClassArchive.Tried.serializer(), x.with("a1")), lenient.encodeToString(ClassArchive.Tried.serializer(), x.with("new"))) } ?: JsonNull)
        val kept = listOf("{}", """{"unwritable":["a1","a2"],"later":1}""", """{"unwritable":["b1","b2","b3","b4","b5","b6","b7","b8"]}""", """{"unwritable":null}""", "[]")
        (kept + ParityStir.documents("archives tried", kept)).forEach(::tried)

        class Fault(message: String?, cause: Throwable? = null) : Exception(message, cause)
        val faults = listOf(Fault("one"), Fault(null), Fault("a\nb", Fault("c\nd")), Fault("x", Fault(null)), Fault("y".repeat(290), Fault("z".repeat(40))), object : Exception("unnamed", object : Exception("deeper") {}) {})
        faults.forEach { e ->
            fun thrown(t: Throwable): JsonElement = list(t::class.simpleName, t.message, t.cause?.let(::thrown))
            c.ask("failed", { put("thrown", thrown(e)) }, JsonPrimitive(Background.words(e)))
        }
        c.ask("owned", {}, list(GitHubReleaseApi.DEFAULT_OWNER, GitHubReleaseApi.DEFAULT_REPO, GitHubReleaseApi.DEFAULT_BASE_URL))
        c.ask("fixed", {}, list(flags.take(2).map { list(it.minFree, it.maxFree, it.periodicMs) }, MemoryGuard.COMMIT_FLOOR_MB, MemoryGuard.WARN_FLOOR_MB, MemoryGuard.RESTART_FLOOR_MB, MemoryGuard.IDLE_MS, MemoryGuard.NOTE_EVERY_MS, MemoryGuard.LOOP_MAX, MemoryGuard.LOOP_WINDOW_MS, MemoryRise.MINUTES, MemoryRise.RISE_MB_PER_MIN, MemoryRise.HEAP_FLAT_MB, RestGiveBackPlan.HOLD_MS, RestGiveBackPlan.MIN_FREE, RestGiveBackPlan.MAX_FREE, RestGiveBackPlan.PERIODIC, ClassArchive.PREFIX, ClassArchive.SUFFIX, ClassArchive.OFF_FILE, ClassArchive.OFF_PROPERTY, ClassArchive.KEEP))
        return lane("operator-updates", "update.GitHubReleaseApi, UpdateChecker; perf.MemoryGuard, MemoryRise, RestGiveBackPlan, ClassArchive; async.Background.words", c)
    }

}

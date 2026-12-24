package com.kaiharimoto.neue.world.desk

import com.kaiharimoto.mastertool.core.world.BoardKind
import com.kaiharimoto.mastertool.core.world.WorldApi
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.WorldPrefs
import com.kaiharimoto.mastertool.core.world.apps.AppPaths
import com.kaiharimoto.mastertool.core.world.desk.AiDoes
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskPoint
import com.kaiharimoto.mastertool.core.world.desk.DeskRect
import com.kaiharimoto.mastertool.core.world.desk.DeskWindow
import com.kaiharimoto.mastertool.core.world.desk.FocusDecision
import com.kaiharimoto.neue.world.Worlds
import kotlinx.serialization.json.jsonObject
import com.kaiharimoto.neue.world.system.runLineOn
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.world.WorldHost
import java.io.File
import java.nio.file.Files
import java.util.Locale
import kotlin.math.roundToLong
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What the World's desk and Ai's avatar on it answer to made-up steps, for the Rust rewrite (`docs/rust/R7.md`, R7.6b):
 * `fixtures/world/desk.json`, read by `rust/crates/neue-pages/tests/world_desk.rs`, which takes the same steps and says the
 * same lines. `NEUE_PARITY_WRITE=1` writes the file; otherwise it has to be what Kotlin answers now.
 */
class WorldDeskFixtureTest {
    /** The avatar's loop as a window calls it, a look every 16 ms: told of something, or its rest over. */
    private inner class Walk {
        val state = DeskAvatarState()
        var now = 1_000L
        var due: Long? = null
        var desk = Desk()
        val lines = mutableListOf<String>()

        fun say(what: String) {
            val s = state
            val stands = listOf("editor", "terminal", "browser", "app:odds").filter { s.standsAt(it) }
            // Whether its loop has something to be told of, looked at and put back.
            val told = s.signal.tryReceive().isSuccess
            if (told) s.signal.trySend(Unit)
            lines += "$what:${if (told && !s.held && !s.frozen) " told," else ""} ${s.status} at ${s.at ?: "-"}${if (s.home) " home" else ""}${if (s.asleep) " asleep" else ""}" +
                " doing ${s.doing?.text ?: "-"} stands ${stands.joinToString(",")} said ${s.outcome?.let { "${word(it.kind)} ${it.text}" } ?: "-"}"
        }

        fun go(ms: Long, every: Int) {
            val end = now + ms
            var frames = 0
            while (now < end) {
                if (state.signal.tryReceive().isSuccess) due = now
                val at = due
                if (at != null && at <= now && !state.held && !state.frozen) {
                    val rest = state.frame(now)
                    val then = when {
                        rest < 0 -> null
                        rest == 0L -> 16L
                        else -> minOf(rest, 120L)
                    }
                    due = then?.let { now + it }
                    if (then != 16L || frames % every == 0) {
                        val p = state.pose
                        lines += "  $now ${four(p[0])},${four(p[1])} lean ${four(p[2])} squash ${four(p[3])} shows ${four(p[4])} then ${then ?: "-"} ${state.status}"
                    }
                    frames++
                }
                now += 16
            }
            lines += "  $frames frames"
        }
    }

    private fun walk(steps: List<String>): List<String> {
        val w = Walk()
        for (step in steps) {
            val a = step.split('|')
            when (a[0]) {
                "rect" -> w.state.report(a[1].ifEmpty { null }, Anchor.valueOf(a[2]), rect(a[3]), a.getOrNull(4))
                "open" -> w.desk = Desk(windows = a[1].split(',').map { DeskWindow(it) }, front = a[1].substringAfterLast(','))
                "on" -> w.state.on(does(a[1], a.getOrElse(2) { "" }), w.desk, FocusDecision.valueOf(a.getOrElse(3) { "RAISE" }))
                "go" -> w.go(a[1].toLong(), a[2].toInt())
                "skip" -> w.state.skip()
                "bounds" -> w.state.bounds = rect(a[1])
                "less" -> w.state.reduced = a[1] == "true"
                "hold" -> a[1].split(',').map { it.toFloat() }.let { (x, y) -> w.state.hold(x, y) }
                "drop" -> w.state.letGo()
                "forget" -> w.state.forget(a[1])
                "ran" -> w.state.ran(a[1], a[2] == "true", a[3], 0L)
                "pose" -> {
                    w.state.pose(point(a[1]), point(a[2]), a[3].toDouble(), a[4], a[5], null)
                    val p = w.state.pose
                    w.lines += "  posed ${four(p[0])},${four(p[1])} lean ${four(p[2])} squash ${four(p[3])} shows ${four(p[4])}"
                }
                else -> error(step)
            }
            w.say(step)
        }
        return w.lines
    }

    private suspend fun desk(steps: List<String>): List<String> {
        var prefs = WorldPrefs(typing = 0, follow = true, pinned = listOf("files", "editor"))
        var forward = false
        val w = Worlds(Files.createTempDirectory("desk").toFile())
        w.prefs = { prefs }
        w.comeForward = { forward = true }
        w.create("Lamps", null, WorldEvent.YOU)
        val lines = mutableListOf<String>()
        val d = w.desk
        for (step in steps) {
            Thread.sleep(2)
            val a = step.split('|')
            forward = false
            when (a[0]) {
                "ai" -> d.arriveNow(AppRef.parse(a[1])!!, does(a[2], a[3]))
                "open" -> d.open(AppRef.parse(a[1])!!)
                "toggle" -> d.toggle(AppRef.parse(a[1])!!)
                "focus" -> d.focus(a[1])
                "close" -> d.close(a[1])
                "cycle" -> d.cycle(a[1] == "on", a[2] == "held")
                "let go" -> d.commitSwitch()
                "pin" -> {
                    prefs = prefs.copy(pinned = a[1].split(','))
                    d.open(AppRef.parse(a[2])!!)
                }
                "launcher" -> d.launcherOpen = true
                "idle" -> d.touched(WorldDeskState.now() - 60_000)
                "follow" -> prefs = prefs.copy(follow = a[1] == "true")
                "app" -> {
                    val at = File(w.dir, "${w.open!!.id}/${AppPaths.ROOT}/${a[1]}/${AppPaths.MANIFEST}")
                    at.parentFile.mkdirs()
                    at.writeText(a[2])
                    File(at.parentFile, AppPaths.CODE).writeText("app.view = function () { return []; };")
                    d.refreshApps()
                }
                "made" -> d.aiMadeApp(a[1], a[2], a[3] == "true")
                "ran" -> d.ran(a[1], a[2] == "true", a[3], a[4].toLong(), a[5].toInt(), WorldDeskState.now(), a[6])
                "show" -> w.pin(a[1].split(',').map { WorldApi.Shown(it, "Page $it", BoardKind.STAT, """{"value":"1","label":"x"}""", "") }, "a.js", a[2])
                "ask" -> d.waiting()
                "end" -> w.leave()
                "read" -> d.noticesNow { it.readAll() }
                "hush" -> d.noticesNow { it.dismiss() }
                else -> error(step)
            }
            lines += step
            lines += said(d, forward)
        }
        return lines
    }

    /** The world's files, its editor and its boards, by the calls the pages and Ai's tools make. */
    private suspend fun holder(steps: List<String>): List<String> {
        val dir = Files.createTempDirectory("holder").toFile()
        val nobody = object : WorldHost {
            override fun cardById(id: Int) = null
            override fun cardNamed(name: String) = null
            override fun search(query: String, limit: Int) = emptyList<Card>()
            override fun deck(id: String?) = null
            override fun decks() = emptyList<DeckEntry>()
            override fun groups(deckId: String) = emptyMap<String, List<Int>>()
        }
        val fresh = {
            Worlds(dir).also { w ->
                w.host = { nobody }
                w.prefs = { WorldPrefs(typing = 0, follow = false) }
            }
        }
        var w = fresh()
        val lines = mutableListOf<String>()
        for (step in steps) {
            val a = step.replace("\\n", "\n").split('|')
            val answer: Result<Any?> = when (a[0]) {
                "new" -> Result.success(w.create(a[1], a[2].ifEmpty { null }, a[3]).title)
                "write" -> w.write(a[1], a[3], a[2])
                "big" -> w.write(a[1], "x".repeat(a[2].toInt()), WorldEvent.YOU)
                "rename" -> w.rename(a[1], a[2])
                "delete" -> w.delete(a[1], a[2])
                "file" -> Result.success(w.showFile(a[1].ifEmpty { null })).map { "" }
                "edit" -> Result.success(w.personEdited(a[1])).map { "" }
                "save" -> Result.success(w.saveEditor()).map { "" }
                "look" -> Result.success(w.read(a[1]) ?: "nothing")
                "peek" -> Result.success(w.peek(a[1]) ?: "nothing")
                "size" -> Result.success(w.sizeOf(a[1]) ?: "nothing")
                "board" -> w.putBoard(a[1].ifEmpty { null }, a[2], a[3], a[6], a[4].ifEmpty { null }, a[5], tab = false).map { it.title }
                "down" -> w.removeBoard(a[1], a[2])
                "leave" -> Result.success(w.leave()).map { "" }
                "run" -> w.run(a[1].ifEmpty { null }, a[2].ifEmpty { null }, a[3].ifEmpty { null }, 20, a[4]).map { it.words(a[5].toInt()) }
                "tool" -> w.tool(a[1], Json.parseToJsonElement(a[2]).jsonObject, a[3]).map { it.words(200) }
                "go" -> Result.success(w.runEditor()).map { "" }
                "line" -> Result.success(runLineOn(w, a[1]) { at -> lines += "  opens ${at.format()}" }).map { "" }
                "turn to" -> Result.success(w.openWorld(w.list.first { it.title == a[1] }.id)?.title)
                "again" -> {
                    w = fresh()
                    w.load()
                    delay(300)
                    Result.success(w.openWorld(w.list.first { it.title == a[1] }.id)?.title)
                }
                else -> error(step)
            }
            do delay(30) while (w.running != null)
            lines += step
            lines += "  answer " + answer.fold({ "$it" }, { "no: ${it.message}" }).replace("\n", "\\n")
            val o = w.open
            lines += "  files ${w.files} open ${o?.open ?: "-"} editor ${w.editorPath ?: "-"} edited ${w.edited} runs ${w.runBlocked ?: "yes"}"
            lines += "  text ${w.editorText.take(200).replace("\n", "\\n")}"
            lines += "  worlds ${w.list.map { "${it.title} of ${it.scope ?: "-"}" }} picked ${(w.selectedBoard ?: "none").substringBefore('-')}"
            lines += "  boards " + o?.boards.orEmpty().joinToString(" ") { "[${it.id.substringBefore('-')} ${it.kind} ${it.title} ${it.x},${it.y} ${it.w}x${it.h} from ${it.source ?: "-"} ${it.note} ${it.payload.length}]" }
            lines += "  told ${w.activity.size}: " + w.activity.lastOrNull()?.let { "${word(it.kind)} by ${it.by} ${it.path ?: "-"} ${it.board?.substringBefore('-') ?: "-"} ${it.text}" }
            lines += "  terminal ${w.terminal.size}: " + w.terminal.takeLast(12).joinToString(" / ") { "${word(it.kind)} ${it.text.replace("\n", "\\n")}" }
            val d = w.desk
            lines += "  windows ${d.desk.windows.map { it.app }} toast ${d.notices.toast?.let { "${it.title} / ${it.text}" } ?: "-"} said ${d.avatar.outcome?.text ?: "-"} pages ${d.desk.tabs.tabs.map { it.address }}"
        }
        // How long a thing took, and what is named after when it ended.
        val timed = Regex("[0-9.]+ (ms|s)\\b")
        val named = Regex("out/[^ /]+\\.log")
        return lines.map { named.replace(timed.replace(it, "N $1"), "out/N.log") }
    }

    private fun said(d: WorldDeskState, forward: Boolean): List<String> {
        val k = d.desk
        val open = k.windows.joinToString(" ") { w ->
            val r = w.rect(d.area)
            "${w.app}[${four(r.x.toFloat())},${four(r.y.toFloat())} ${four(r.w.toFloat())}x${four(r.h.toFloat())} by ${w.by} turn ${w.turn}${if (w.minimised) " down" else ""}${if (w.touched) " touched" else ""}]"
        }
        val tabs = k.tabs.tabs.joinToString(" ") { "${it.id}=${it.address} by ${it.by} turn ${it.turn}${if (it.mark) " marked" else ""}${if (it.group != null) " grouped ${it.group == k.tabs.tabs.last().group}" else ""}" }
        val tray = d.notices.tray.joinToString(" ") { "[${word(it.kind)} ${it.title} / ${it.text} / ${it.address?.let { at -> if (at.startsWith("world://runs/")) "a run" else at } ?: "-"} x${it.count}${if (it.read) " read" else ""}]" }
        val s = d.switching
        return listOf(
            "  front ${k.front ?: "-"} ai ${k.ai ?: "-"} working ${k.working} turn ${k.turn} pages ${k.facts.pages} apps ${k.facts.apps.sorted()} last ${k.facts.last ?: "-"} closed ${k.closedThisTurn.sorted()}",
            "  windows $open",
            "  tabs ${k.tabs.selected ?: "-"} of $tabs",
            "  cells ${d.opening} apps ${d.apps.map { "${it.slug}${if (d.isNew(it)) "*" else ""}" }}",
            "  notices $tray toast ${d.notices.toast?.title ?: "-"} unread ${d.notices.unread}",
            "  forward $forward broken ${d.recedeBroken} turn ${d.turnSince > 0} launcher ${d.launcherOpen} walked ${s?.let { "${it.order} at ${it.at}" } ?: "-"}",
            "  avatar ${d.avatar.status} at ${d.avatar.at ?: "-"} doing ${d.avatar.doing?.text ?: "-"} said ${d.avatar.outcome?.text ?: "-"}",
        )
    }

    private fun does(what: String, of: String): AiDoes = when (what) {
        "start" -> AiDoes.TurnStart
        "write" -> AiDoes.Write(of)
        "run" -> AiDoes.Run(of)
        "tool" -> AiDoes.Tool(of, "few words")
        "show" -> AiDoes.Show(of, "A page")
        "made" -> AiDoes.MakeApp(of, "Odds")
        "app" -> AiDoes.OpenApp(of, "Odds")
        "press" -> AiDoes.Press(of, "Odds", "draw")
        "read" -> AiDoes.Read(AppRef.parse("editor")!!, of)
        "ask" -> AiDoes.Question
        "end" -> AiDoes.TurnEnd
        else -> error(what)
    }

    /** One of an enumeration, as both languages can write it. */
    private fun word(of: Enum<*>) = of.name.replace("_", "").lowercase()

    private fun rect(s: String) = s.split(',').map { it.toDouble() }.let { (x, y, w, h) -> DeskRect(x, y, w, h) }
    private fun point(s: String) = s.split(',').map { it.toDouble() }.let { (x, y) -> DeskPoint(x, y) }

    /** A length to a thousandth, as both languages write it. */
    private fun four(v: Float): String = String.format(Locale.ROOT, "%.3f", (v.toDouble() * 1000).roundToLong() / 1000.0).let { if (it == "-0.000") "0.000" else it }

    private val places = listOf(
        "rect||HOME|1300,700,28,28", "rect|editor|ICON|16,96,88,80", "rect|editor|CELL|130,690,60,44", "rect|editor|TITLE|200,60,700,32",
        "rect|editor|CARET|260,140,2,20", "rect|terminal|ICON|16,176,88,80", "rect|terminal|CELL|190,690,70,44", "rect|terminal|TITLE|600,400,500,32",
        "rect|terminal|LINE|610,520,180,20", "rect|browser|CELL|260,690,70,44",
    )

    private val walks = linkedMapOf(
        "nothing on show" to listOf("on|start", "go|200|1", "on|write|a.js", "go|600|8"),
        "written, run and home" to places + listOf(
            "on|start", "go|400|6", "on|write|lib/a.js", "go|300|4", "rect|editor|CARET|290,140,2,20", "go|160|3", "rect|editor|CARET|420,160,2,20", "go|700|5",
            "open|editor", "on|run|a.js", "go|1200|6", "ran|a.js|true|", "open|editor,terminal", "on|write|a.js", "go|1000|6", "on|write|a.js", "go|700|5",
            "on|end", "go|4200|9",
        ),
        "where a thing went" to places + listOf(
            "on|run|a.js", "go|200|4", "rect|terminal|ICON|16,256,88,80", "go|300|4", "rect|terminal|CELL|200,690,70,44", "go|300|4", "rect|terminal|LINE|610,540,190,20", "go|500|4",
            "rect|terminal|LINE|610,540.4,190,20", "go|100|1", "rect|terminal|TITLE|10,10,500,32", "go|100|1", "forget|terminal", "go|100|2", "rect|terminal|CELL|230,690,70,44", "go|800|4",
        ),
        "behind and marked" to places + listOf("open|editor", "on|write|a.js|BEHIND", "go|900|6", "on|run|b.js|MARK", "go|900|6", "ran|b.js|false|TypeError: no", "on|ask", "go|900|6", "ran|b.py|false|Python is off on this computer"),
        "many at once, then skipped" to places + listOf(
            "on|start", "on|write|a.js", "on|run|a.js", "go|300|4", "on|show|t1", "on|write|b.js", "go|500|5", "skip", "go|400|3", "on|run|c.js", "skip", "go|600|4",
        ),
        "an app of its own" to places + listOf(
            "rect|app:odds|ICON|112,96,88,80", "on|made|odds", "go|900|6", "open|app:odds", "rect|app:odds|TITLE|300,100,300,32", "rect|app:odds|BODY|300,132,300,200", "on|app|odds", "go|900|6",
            "rect|app:odds|WIDGET|320,200,80,24|draw", "on|press|odds", "go|900|5", "rect|app:odds|WIDGET|320,260,80,24|other", "go|64|1", "rect|app:odds|WIDGET|320,260,80,24|draw", "go|500|5",
        ),
        "past the edge" to places + listOf("bounds|0,0,360,640", "on|run|a.js", "go|900|6", "rect|editor|CARET|-90,140,2,20", "open|editor", "on|write|a.js", "go|2400|9"),
        "less motion" to places + listOf("less|true", "on|write|a.js", "go|700|2", "on|run|a.js", "go|700|2", "less|false", "on|end", "go|700|6"),
        "in the hand" to places + listOf("on|write|a.js", "go|300|5", "hold|500.5,300.25", "go|200|1", "rect|editor|CARET|300,140,2,20", "go|100|1", "drop", "go|900|5", "on|end", "go|3600|12", "hold|40,40", "drop", "go|1600|8"),
        "told of what it heads for" to places + listOf(
            "open|editor", "on|write|a.js", "go|2000|20", "rect|editor|CELL|131,690,60,44", "rect|editor|CARET|260,140,2,20", "rect|terminal|CARET|1,2,3,4", "rect|editor|CARET|1,2,3,4|other",
            "rect|editor|CARET|260.5,140,2,20", "go|600|6", "rect|editor|CARET|300,140,2,20", "go|600|6", "on|run|b.js", "go|600|6", "rect|editor|ICON|1,2,3,4", "rect|terminal|LINE|610,500,180,20", "rect|terminal|ICON|16,186,88,80", "go|1600|8",
        ),
        "by its cell, then its title" to listOf(
            "rect||HOME|1300,700,28,28", "rect|terminal|TITLE|600,400,500,32", "rect|terminal|CELL|190,690,70,44", "open|terminal", "on|run|a.js", "go|900|6", "rect|editor|TITLE|200,60,700,32", "open|terminal,editor", "on|write|a.js", "go|900|6",
        ),
        "a picture" to listOf("pose|100,100|700,400|0.3|Running a.js|terminal", "go|200|1", "pose|100,100|100,130|1|Running a.js|terminal"),
    )

    private val odds = """{"name":"Odds","kind":"js","by":"ai","version":2,"created":5,"size":{"w":420,"h":300}}"""
    private val desks = linkedMapOf(
        "ai opens, runs and goes" to listOf("idle", "ai|editor|write|a.js", "ai|terminal|run|a.js", "ran|a.js|true||4200|2|ai", "ran|b.js|false|TypeError: no|10|0|ai", "ran|mine.js|false|no|5|0|you", "show|b1,b2|ai", "ask", "end", "end", "ask", "show|b2,b3|you", "open|browser", "show|b4|you"),
        "the person is at work" to listOf("open|files", "ai|editor|write|a.js", "ai|terminal|run|a.js", "focus|terminal", "show|b1|ai", "show|b2,b3|ai", "open|browser", "show|b4|ai", "ran|a.js|true||9000|1|ai", "end", "ran|after.js|true||9000|0|ai", "ran|c.js|false|no|5|0|you"),
        "follow off" to listOf("follow|false", "idle", "ai|editor|write|a.js", "ai|terminal|run|a.js", "show|b1|ai", "end"),
        "closed and not brought back" to listOf("idle", "ai|editor|write|a.js", "close|editor", "idle", "ai|editor|write|b.js", "show|b1|ai", "read", "end", "idle", "ai|editor|write|c.js"),
        "walked" to listOf(
            "cycle|on|held", "open|files", "cycle|on|held", "let go", "open|editor", "open|terminal", "open|library", "cycle|on|held", "cycle|on|held", "let go", "cycle|back|held", "cycle|back|held", "cycle|back|held",
            "let go", "cycle|back|now", "cycle|on|now", "toggle|terminal", "toggle|terminal", "toggle|terminal", "toggle|browser", "focus|browser", "focus|files", "let go", "launcher", "open|files", "close|files",
        ),
        "pinned otherwise" to listOf("open|terminal", "open|library", "open|files", "pin|terminal,browser|editor", "pin|terminal,browser|library", "pin|files,editor|terminal"),
        "apps of its own" to listOf("app|odds|$odds", "idle", "made|odds|Odds|true", "ai|app:odds|app|odds", "open|app:odds", "app|odds|${odds.replace("\"version\":2", "\"version\":3")}", "made|odds|Odds|false", "hush", "end", "open|app:none"),
        "more than there is room for" to listOf("idle") + (1..10).map { "open|app:a$it" } + listOf("open|editor", "open|files", "open|terminal", "open|library"),
    )

    private val stat = """{"value":"1","label":"x"}"""
    private val holders = linkedMapOf(
        "files" to listOf(
            "new|  Lamps  |deck:d1|you", "write|a.js|ai|1\\n2", "write|lib/b.js|you|two", "write|../c.js|you|no", "write|apps/odds/main.js|ai|no", "write|z.txt|ai|", "big|big.txt|16777217", "big|big.txt|300000", "size|big.txt", "size|none", "size|../a.js",
            "file|a.js", "edit|mine", "write|a.js|ai|theirs", "save", "write|a.js|ai|theirs", "look|a.js", "write|a.js|ai|theirs", "write|a.js|you|mine again", "peek|a.js", "write|a.js|ai|theirs", "look|../a.js", "peek|none",
            "rename|a.js|lib/b.js", "rename|../a.js|b.js", "rename|a.js|../b.js", "rename|none.js|c.js", "rename|a.js|lib/c.js", "file|lib/b.js", "rename|lib/c.js|c.js", "edit|kept?", "save", "rename|lib/b.js|d.js", "delete|d.js|you", "delete|d.js|ai", "delete|../d.js|you", "delete|c.js|ai", "file|", "edit|nobody's", "save",
            "again|Lamps", "delete|README.md|you", "delete|z.txt|you", "delete|big.txt|you", "again|Lamps",
        ),
        "whose a file is" to listOf(
            "new|Turns||you", "write|n.js|ai|1", "write|n.js|you|2", "write|n.js|ai|3", "look|n.js", "write|n.js|ai|3", "write|n.js|ai|4", "write|m.js|you|1", "write|m.js|ai|2", "file|n.js", "edit|5", "file|m.js", "write|n.js|ai|6",
            "again|Turns", "file|n.js", "edit|7", "file|m.js", "write|n.js|ai|8", "write|m.js|ai|9", "file|m.js", "edit|10", "write|n.js|ai|11", "file|README.md", "write|m.js|ai|12",
        ),
        "boards" to listOf(
            "board|b1|stat|One|a note|ai|$stat", "new||web:w1|ai", "board|b1|stat|One|a note|ai|$stat", "board||stat|||you|$stat", "board|b?1|stat|One again||you|$stat", "board|a-b_c.d|stat|Named||you|$stat", "board|${"x".repeat(50)}|stat|Long||you|$stat", "board|b9|nothing|No||ai|$stat", "board|b9|chart|No||ai|{\"type\":\"none\"}",
            "down|b1|ai", "down|b1|you", "board|b7|markdown|||ai|Some words", "leave", "again|World", "down|b7|you",
        ),
        "worlds" to listOf("new|One||you", "write|main.py|you|print(1)", "write|a.txt|you|a", "new|${"Lamp ".repeat(20)}|deck:none|ai", "write|a.txt|you|b", "again|One", "write|a.js|you|1", "file|a.txt", "again|One", "new|Two||you", "write|a.js|you|1", "write|b.js|ai|1", "write|b.js|you|2", "board|q|stat|Q||you|$stat", "edit|unsaved", "turn to|One", "write|a.js|ai|2", "turn to|Two", "write|b.js|ai|3", "write|z.md|you|z", "turn to|One", "turn to|Two"),
    )

    private val runs = linkedMapOf(
        "scripts" to listOf(
            "run||print(1)|js|ai|99", "new|Runs||you", "write|a.js|you|print('one'); 41 + 1", "run|a.js|||ai|8000", "run|../a.js|||ai|99", "run|none.js|||ai|99", "write|a.txt|you|x", "run|a.txt|||you|99", "run||||ai|99", "run|| |js|you|99",
            "run||print('two')|js|you|8000", "run||throw new Error('no')|js|ai|8000", "run||print(1); throw new Error('no')|js|you|8000", "run||for (var i = 0; i < 300; i++) print('line ' + i)|js|you|101", "run||for (var i = 0; i < 9000; i++) print('line ' + i)|js|ai|100",
            "run||4|rb|you|99", "run||1|py|ai|99", "run||new Array(1500).join('ab')|js|you|99", "write|b.js|ai|ygo.show.stat({value: '1', label: 'x'}, {id: 'p1', title: 'One'}); ygo.show.stat({value: '2', label: 'x'}, {id: 'p2', title: 'Two'}); 'shown'", "run|b.js|||ai|99", "run|b.js|||you|99", "leave",
            "tool|nonsense|{}|ai", "tool|nonsense|{}|you",
        ),
        "the editor's run" to listOf(
            "go", "new|Runs||you", "go", "write|a.js|you|print('one')", "file|a.js", "go", "edit|print('two')", "go", "file|", "go",
        ),
        "typed at the terminal" to listOf(
            "new|Runs||you", "line| ", "line|  ls  ", "line|help", "clear", "line|nonsense it is", "write|lib/a.js|you|1\\n2", "write|b.js|you|3", "line|ls lib/", "line|ls none", "line|cat lib/a.js", "line|cat none", "line|js 1 + 2",
            "line|run b.js", "line|run none.js", "line|py print(1)", "line|open b.js", "line|clear", "line|tool nonsense {}", "delete|b.js|you", "delete|README.md|you", "delete|lib/a.js|you", "line|ls", "write|long.txt|you|${(1..450).joinToString("\\\\n")}", "line|cat long.txt",
            "write|even.txt|you|${(1..400).joinToString("\\\\n")}", "line|cat even.txt",
        ).filter { it != "clear" },
    )

    @Test
    fun theDeskAnswersWhatIsWritten() = runBlocking {
        val told = withContext(Dispatchers.Main) {
            walks.map { (name, steps) -> Triple("walk: $name", steps, walk(steps)) } + desks.map { (name, steps) -> Triple("desk: $name", steps, desk(steps)) } +
                (holders + runs).map { (name, steps) -> Triple("holder: $name", steps, holder(steps)) }
        }
        val texts = { all: List<String> -> JsonArray(all.map(::JsonPrimitive)) }
        val now = JsonArray(told.map { (name, steps, lines) -> JsonObject(mapOf("name" to JsonPrimitive(name), "steps" to texts(steps), "lines" to texts(lines))) })
        val file = generateSequence(File("").absoluteFile) { it.parentFile }.first { File(it, "fixtures").isDirectory }.resolve("fixtures/world/desk.json")
        if (System.getenv("NEUE_PARITY_WRITE") == "1") {
            file.writeText(Json { prettyPrint = true; prettyPrintIndent = " " }.encodeToString(JsonArray.serializer(), now) + "\n")
        }
        assertEquals(Json.parseToJsonElement(file.readText()), now, "write it again with NEUE_PARITY_WRITE=1")
    }
}

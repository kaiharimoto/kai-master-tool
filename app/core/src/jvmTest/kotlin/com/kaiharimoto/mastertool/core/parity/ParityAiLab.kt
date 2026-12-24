package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.lab.GuideMeasures
import com.kaiharimoto.mastertool.core.ai.lab.HarnessVariant
import com.kaiharimoto.mastertool.core.ai.lab.LabBriefs
import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabDesk
import com.kaiharimoto.mastertool.core.ai.lab.LabEvent
import com.kaiharimoto.mastertool.core.ai.lab.LabFacts
import com.kaiharimoto.mastertool.core.ai.lab.LabHistory
import com.kaiharimoto.mastertool.core.ai.lab.LabJudge
import com.kaiharimoto.mastertool.core.ai.lab.LabKept
import com.kaiharimoto.mastertool.core.ai.lab.LabPaths
import com.kaiharimoto.mastertool.core.ai.lab.LabPickPage
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.mastertool.core.ai.lab.LabPrompt
import com.kaiharimoto.mastertool.core.ai.lab.LabReading
import com.kaiharimoto.mastertool.core.ai.lab.LabSnapshot
import com.kaiharimoto.mastertool.core.ai.lab.LabStart
import com.kaiharimoto.mastertool.core.ai.lab.LabTools
import com.kaiharimoto.mastertool.core.ai.lab.LabWire
import com.kaiharimoto.mastertool.core.ai.lab.LoopOptions
import com.kaiharimoto.mastertool.core.ai.lab.PromptEdit
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.SkillEdit
import com.kaiharimoto.mastertool.core.ai.lab.ToolEdits
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.ai.lab.VariantDecision
import com.kaiharimoto.mastertool.core.ai.lab.problems
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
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
 * R6.4b, `harness-lab`: a trial's arm as data and why it may not be used, the prompt, tools, history and wire it changes, the
 * trial and what is kept of it, what a run may spend, what it is asked, who judges it, how it is read, and the operator's
 * door. The lab's documents are written and read as `Labs` does (`LabPaths.json`). Every deck, book, person and connection is
 * made up; `LabBriefs`' chapters and `desk_lab`'s words, which are Kotlin's own, are held by SHA-256 and length.
 */
internal object ParityAiLab {
    fun lanes(): List<ParityLane> = listOf(lab())

    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt
    private val small = Json { encodeDefaults = false }

    private fun held(t: String): String = "${ParityJson.sha256(t.encodeToByteArray())} ${t.length}"
    private fun long(t: String): String = if (t.length <= 700) t else held(t)
    private fun num(x: Double?): JsonElement = x?.let { ParityJson.double(it) } ?: JsonNull

    /** What a call answers, or what it throws, in its own words. */
    private fun tried(make: () -> JsonElement): JsonElement = try { make() } catch (e: Exception) { buildJsonObject { put("throws", e.message ?: "") } }

    /** A document read and written again as `Labs` keeps it; null when it does not read. */
    private fun <T> kept(json: Json, s: KSerializer<T>, text: String): JsonElement =
        runCatching { json.decodeFromString(s, text) }.getOrNull()?.let { JsonPrimitive(json.encodeToString(s, it)) } ?: JsonNull

    private const val SHIPPED = "You are Ai.\nBe plain.\n\n## Tools\nUse them.\n### Not a section\n##Nor this\n\n## The deck  \nRead it first.\n ## Nor this one\n\n## Twice\none\n\n## Twice\ntwo"

    private fun edit(op: String, section: String = "", heading: String = "", text: String = "", old: String = "") = PromptEdit(op, section, heading, text, old)
    private fun v(vararg edits: PromptEdit, id: String = "short", note: String = "Shorter words", loop: LoopOptions = LoopOptions(), tools: ToolEdits = ToolEdits(), skills: List<SkillEdit> = emptyList(), written: List<String> = emptyList(), brief: String? = null) =
        HarnessVariant(id = id, note = note, gap = "H1", prompt = edits.toList(), skillsInPrompt = written, skills = skills, tools = tools, loop = loop, brief = brief)

    private val skills = listOf(
        Skill("paper-lanterns", "When folding", "# Lanterns\nFold once. Fold twice.\n## Steps\n### One\n###### Six\n####### Seven\n#not a heading\n#", builtIn = true),
        Skill("copper-heron", "When wading", "Wade.\n\n"),
    )

    private const val OLD_HEADING = "This conversation writes the reader's guide: a book about the deck, for people"
    private const val NEW_HEADING = "This conversation writes the player's guide"

    private val variants: List<HarnessVariant> = listOf(
        HarnessVariant(), HarnessVariant(note = "said", gap = "H9"), HarnessVariant(brief = "And more"), HarnessVariant(id = "copy", note = " "),
        v(edit("replace_section", "Tools", text = "Fewer tools.\n\n\n")), v(edit("replace_section", "", text = "You are Ai, briefly. ")), v(edit("remove_section", "Tools"), edit("remove_section", "")), v(edit("remove_section", "Twice")), v(edit("remove_section", "Gone")),
        v(edit("add_section", heading = " New ", text = "Its words.")), v(edit("add_section", "The deck", "After the deck", "Here.")), v(edit("add_section", "Twice", "After two", "Here.")), v(edit("add_section", "", "  ", "Here.")), v(edit("add_section", "Tools", " ", "Here.")),
        v(edit("replace_text", old = "Read it first.", text = "Read it last.")), v(edit("replace_text", old = "Twice", text = "Thrice")), v(edit("replace_text", old = "", text = "x")), v(edit("replace_text", old = "Not there, whatever else is said about it: a run of words longer than sixty characters")), v(edit("replace_text", old = "Use them.", text = "## Cut in\nUse them.")),
        v(edit("append", text = "At the end.  \n")), v(edit("remove_section", "Twice"), edit("append", text = "x")), v(edit("shuffle")), v(edit("replace_section", OLD_HEADING, text = "Changed.")),
        v(written = listOf("copper-heron", "paper-lanterns")), v(written = listOf("gone")), v(edit("remove_section", "Tools"), written = listOf("paper-lanterns")),
        v(skills = listOf(SkillEdit("paper-lanterns", old = "Fold once.", new = "Fold it once."), SkillEdit("paper-lanterns", old = "it once", new = "it, once"))), v(skills = listOf(SkillEdit("paper-lanterns", old = "Fold", new = "Crease"))), v(skills = listOf(SkillEdit("copper-heron", text = "All new."), SkillEdit("gone"), SkillEdit("gone", text = ""))), v(skills = listOf(SkillEdit("copper-heron"))),
        v(id = "Upper"), v(id = "-dash"), v(id = "a".repeat(40)), v(id = "a".repeat(41)), v(id = "line\n"),
        v(tools = ToolEdits(only = listOf("calculate", "reader_guide", "web_search"), remove = listOf("reader_guide", "nothing"), add = listOf("hand_odds", "calculate"), describe = mapOf("calculate" to "Sums.", "nowhere" to "?"))),
        v(tools = ToolEdits(add = listOf("todo_write", "web_search", "web_search", "delete_deck"), describe = mapOf("get_deck" to ""))), v(tools = ToolEdits(only = emptyList())), v(tools = ToolEdits(remove = listOf("get_deck", "web_search"))),
        v(loop = LoopOptions(240, 1_000, 0.3, 2, 200, "none", "deep", 0.5, true, true, true, true, 10)), v(loop = LoopOptions(1, 64_000, 0.95, 40, 8_000, "xhigh", "quick", 0.001, stepsLeft = 1)),
        v(loop = LoopOptions(241, 999, 0.29, 1, 199, "loud", "Deep", 0.0, stepsLeft = 11)), v(loop = LoopOptions(0, 64_001, 0.96, 41, 8_001, "", "", 0.51, stepsLeft = -1)), v(loop = LoopOptions(effort = "max", stepsLeft = 3)),
    )

    private val headings = listOf("", "Tools", "The deck", "Twice", "Twice")

    private val variantFiles = listOf(
        "", "{}", "[]", "{\"id\":\"x\",\"new_field\":1}", "{\"id\":\"x\",\"loop\":{\"clear_written\":true,\"partial_chapters\":true,\"facts_up_front\":true,\"steps_left\":2,\"verify\":true,\"pruneAt\":0.5}}", "{\"id\":\"x\",\"loop\":{\"clearWritten\":true}}",
        "{\"id\":\"x\",\"brief\":null,\"tools\":{\"only\":null}}", "{\"id\":null}", "{\"id\":\"x\",\"prompt\":[{\"section\":\"no op\"}]}", "{\"id\":\"x\",\"skills\":[{\"name\":\"a\",\"text\":null,\"old\":\"b\"}],\"tools\":{\"describe\":{\"b\":\"B\",\"a\":\"A\"}}}",
        "{\"id\":\"y\",\"note\":\"" + "n".repeat(300) + "\"}",
    )

    private fun spec(name: String) = ToolSpec(name, "What $name does.", JsonObject(emptyMap()), ToolGroup.LOOK)

    private val prefs = LabPrefs(allowed = true)

    private val days = listOf(LabBudget.Day(), LabBudget.Day("2031-04-05", 52_000_000, 800.0, 60_000_000, 1_000.0), LabBudget.Day("2031-04-05", 52_000_001, 0.0, 52_000_001, 0.0), LabBudget.Day("2031-04-05", 0, 800.5, 0, 900.5), LabBudget.Day("2031-04-05", 999, 12.345, 1_234_567, 1_800.01), LabBudget.Day("2031-04-04", 60_000_000, 1_000.0, 100, 1_800.0))
    private val spends = listOf(Usage() to null, Usage(1_000, 200, 30, 4, 1.5, 7) to 12.5, Usage(input = 7_999_999) to 199.99, Usage(output = 7_999_999, cacheWrite = 1) to 0.0, Usage(cacheRead = 1) to 200.0, Usage(cacheRead = 9_100_200) to null, Usage(1) to 20_050.5)

    private fun call(id: String, action: String, name: String = "reader_guide", chapter: JsonElement? = buildJsonObject { put("title", "One"); put("sections", buildJsonArray {}) }) = Part.ToolUse(id, name, buildJsonObject { put("action", action); chapter?.let { put("chapter", it) } })
    private fun result(id: String, content: String, error: Boolean = false) = Part.ToolResult(id, "reader_guide", content, error)

    private val history: List<ChatTurn> = listOf(
        ChatTurn(Role.USER, listOf(Part.Text("Write.")), 1),
        ChatTurn(Role.ASSISTANT, listOf(Part.Text("One."), call("a", "write_chapter"), call("b", "read_chapter")), 2),
        ChatTurn(Role.USER, listOf(result("a", "Kept 1 section."), result("b", "Kept in mind.")), 3),
        ChatTurn(Role.ASSISTANT, listOf(call("c", "write_chapter", "mcp__neue__reader_guide", buildJsonObject { put("title", JsonNull) }), call("d", "write_chapter"), call("e", "write_chapter", chapter = JsonPrimitive("text")), call("f", "write_chapter", "todo_write"), call("g", "write_chapter", chapter = null), call("h", "write_chapter", chapter = buildJsonObject { put("title", buildJsonArray {}) })), 4),
        ChatTurn(Role.USER, listOf(result("c", "Kept 2 sections."), result("d", "Kept it out.", true), result("e", "Kept "), result("f", "Kept "), result("g", "Kept "), result("h", "Kept 3 sections.")), 5),
        ChatTurn(Role.ASSISTANT, listOf(Part.Opaque("maker", "{\"x\":1}"), call("i", "write_chapter")), 6),
        ChatTurn(Role.USER, listOf(result("i", "Kept 1 section."), Part.Text("and go on")), 7),
        ChatTurn(Role.USER, listOf(call("j", "write_chapter"), result("j", " Kept with a space")), 8),
        ChatTurn(Role.ASSISTANT, listOf(call("k", "write_chapter"), call("j", "write_chapter")), 9),
        ChatTurn(Role.USER, listOf(result("k", "Kept 1 section.")), 10),
    )

    private val lasts: List<List<ChatTurn>> = listOf(
        emptyList(), history, history.take(9), history.take(7), history.take(1),
        listOf(ChatTurn(Role.USER, listOf(result("a", "x"), Part.Opaque("maker", "{}")))), listOf(ChatTurn(Role.USER, listOf(result("a", "first"), result("b", "said ${LabHistory.LEFT_MARK} 3.")))), listOf(ChatTurn(Role.USER, listOf(result("a", "said ${LabHistory.LEFT_MARK} 3."), result("b", "last")))), listOf(ChatTurn(Role.ASSISTANT, listOf(result("a", "x")))),
    )

    private fun plan(id: String = "t-1", arms: List<String> = listOf("baseline", "short")) = TrialPlan(id = id, deckId = "deck-1", connection = "made-up", arms = arms)

    private val plans = listOf(
        plan(), plan().copy(repeats = 3, judge = "made-up", chapters = listOf("The math", "Start here"), created = 5, seed = -77, deckName = "Lanterns", model = "m", focusCard = "Ember 1", deckPrint = "p", why = "H1", intensity = "deep", brief = "textbook", startFrom = "empty"), plan().copy(judge = "other", repeats = 20, chapters = listOf("c".repeat(80))),
        plan("T 1", listOf("a", "a")).copy(task = "duel", deckId = " ", connection = "", repeats = 0, intensity = "Quick", brief = "", startFrom = "", chapters = listOf("c".repeat(81))), plan("a".repeat(60), listOf("a")).copy(repeats = 21, chapters = listOf("ok", " ")), plan("a".repeat(61), listOf("a", "b", "c")), plan("t\n"), plan("0"), plan("-t"),
    )

    private val planFiles = listOf(
        "{\"id\":\"t\",\"deckId\":\"d\",\"connection\":\"c\",\"arms\":[\"a\",\"b\"]}", "{\"id\":\"t\",\"deckId\":\"d\",\"connection\":\"c\"}", "{\"id\":\"t\",\"deckId\":\"d\",\"connection\":\"c\",\"arms\":[],\"later\":{\"x\":1},\"repeats\":\"7\"}", "{\"id\":\"t\",\"deckId\":\"d\",\"connection\":\"c\",\"arms\":[\"a\"],\"seed\":null}", "nothing",
    )

    private fun run(arm: String, pair: Int, seq: Int, end: String = RunRecord.DONE) = RunRecord("t-1", arm, pair, seq, started = 1_000, ended = 61_000, end = end)

    private val runFiles: List<String> = listOf(
        "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":0,\"seq\":1}", "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":0,\"seq\":1,\"later\":true,\"cents\":null,\"started\":9,\"ended\":4,\"end\":\"done\"}",
        "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":2,\"seq\":3,\"connection\":\"c\",\"model\":\"m\",\"served\":\"m-1\",\"started\":10,\"ended\":25,\"end\":\"out of steps\",\"why\":\"w\",\"usage\":{\"input\":1,\"output\":2,\"cacheRead\":3,\"cacheWrite\":4,\"costUsd\":0.5},\"rounds\":6,\"cents\":7.25,\"calls\":[{\"name\":\"reader_guide\",\"action\":\"write_chapter\",\"error\":true,\"notHere\":true,\"refused\":\"numbers\",\"ms\":8,\"chars\":9},{\"name\":\"x\"}],\"deckPrint\":\"p\",\"verified\":true,\"cacheShare\":0.125,\"firstChapterRound\":3}",
        "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":0}", "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":0,\"seq\":1,\"calls\":[{}]}",
    ) + listOf(RunRecord.BUDGET, RunRecord.FAILED, RunRecord.STOPPED, RunRecord.VOID, "").map { "{\"trial\":\"t\",\"arm\":\"a\",\"pair\":0,\"seq\":1,\"end\":\"$it\"}" }

    private val whole = GuideMeasures(
        1, 2, 3, 4, 5, 6, 7, 8, 9, 2, listOf("Heron 1", "Heron 2"), 12, 13, 14, 15, 40, 17, 18, 19, 40, 21, 30, 23, 24, 25, 26, 7, 28, 1_300, 1_500, 31, 32, 33, 34, 35, 36, 90_000, 38.5, 39, true, 5, 42, 43, 44, 45, 46, 47, 48, 49, 50, 1, 5.25, 7, 0.75, 0.5, 0.25, 0.125,
    )

    private val measured: List<GuideMeasures> = listOf(GuideMeasures(), whole, whole.copy(words = 0, numbersEstimate = 40, stepClaimsSupported = 0, stepClaimsNotInText = 0, terms = 0), GuideMeasures(numbers = 5, numbersEstimate = 9, deckCards = 3, deckCardsCovered = 1, rounds = 12, words = 7, claimsWhole = 1, worked = 2, lines = 1))

    /** Six pairs, one with a stopped run, one with an arm missing, its order as a night's runs end. */
    private val runs: List<Pair<RunRecord, GuideMeasures>> = buildList {
        for (k in listOf(2, 0, 1, 3, 4, 5, 6)) {
            val a = whole.copy(words = 1_000 + k * 37, tokens = 1_000_000L * (k + 1), cents = if (k == 1) null else 10.0 + k * 0.1, lines = k, styleSpread = 1.0 / (k + 3), rounds = 20 - k, firstChapterRound = if (k == 2) 0 else k + 1, completed = k % 2 == 0)
            val b = a.copy(words = a.words + 100 + k, tokens = a.tokens - 1, cents = 9.0, lines = 9 - k, writesRefused = 6, styleSpread = a.styleSpread * 1.1, completed = true, deckCardsCovered = 20 + k, ms = 90_000L + k * 1_234)
            add(run("short", k, 2 * k + 1, if (k == 4) RunRecord.STOPPED else RunRecord.BUDGET) to b)
            if (k != 5) add(run("baseline", k, 2 * k) to a)
        }
        add(run("baseline", 0, 99) to GuideMeasures())
        add(run("other", 0, 98) to GuideMeasures())
    }

    private class Asked(val name: String, val runs: List<Pair<RunRecord, GuideMeasures>>, val picks: Map<Int, String> = emptyMap(), val judged: Map<Int, Pair<String, String>> = emptyMap(), val reads: Map<Int, String> = emptyMap(), val judges: List<LabReading.JudgeInput> = emptyList(), val armB: String = "short")

    private val both = mapOf(0 to ("baseline" to "baseline"), 1 to ("short" to "short"), 2 to ("tie" to "tie"), 3 to ("tie" to "short"), 4 to ("baseline" to "tie"), 5 to ("baseline" to "short"), 6 to ("none" to "none"), 7 to ("none" to "tie"), 8 to ("none" to "short"))
    private val followed = mapOf(0 to ("baseline" to "short"), 1 to ("short" to "baseline"), 2 to ("short" to "short"))

    private val asked = listOf(
        Asked("nothing", emptyList()), Asked("one pair", runs.filter { it.first.pair == 3 }), Asked("two pairs", runs.filter { it.first.pair in 2..3 }, mapOf(2 to "short")), Asked("a missing arm", runs, armB = "gone"),
        Asked("every pair", runs, (0..7).associateWith { "short" }, both, mapOf(0 to "short", 1 to "baseline", 2 to "tie")), Asked("no preference", runs, mapOf(0 to "short", 1 to "baseline", 2 to "not now"), judges = listOf(LabReading.JudgeInput(LabJudge.OPERATOR, false, followed, both), LabReading.JudgeInput(LabJudge.API, true, both, followed), LabReading.JudgeInput(LabJudge.API, false, emptyMap(), both))),
        Asked("A preferred", runs, (0..9).associateWith { "baseline" }, mapOf(0 to ("baseline" to "short"))),
    )

    private fun arms(m: Map<Int, String>): JsonArray = buildJsonArray { m.forEach { (k, a) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(a)) }) } }
    private fun byPair(m: Map<Int, Pair<String, String>>): JsonArray = buildJsonArray { m.forEach { (k, p) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(p.first)); add(JsonPrimitive(p.second)) }) } }

    private val series: List<List<Pair<Double, Double>>> = listOf(
        emptyList(), listOf(1.0 to 2.0), listOf(Double.NaN to 2.0, 1.0 to Double.NaN), listOf(Double.NaN to 2.0, 3.0 to 1.0, 4.0 to 1.5), listOf(1.0 to 1.0, 2.0 to 2.0), listOf(0.1 to 0.4, 0.2 to 0.5, 0.3 to 0.6), listOf(0.4 to 0.1, 0.5 to 0.2, 0.6 to 0.35),
        List(7) { it * 0.1 to it * 0.3 - 0.2 }, List(31) { it / 7.0 to it / 6.0 }, List(32) { 5_000.4 + it to 4_000.0 + it * 3 }, List(42) { it * 1.0 to it * 1.01 + (it % 3) }, List(130) { it % 5 * 0.2 to it % 4 * 0.3 }, listOf(-1500.5 to 1500.5, 0.0004 to -0.0004, 0.0005 to 0.0015),
    )

    private fun decision(variant: String, what: String, at: Long = 100 * DAY, by: String = LabDesk.BY, picked: Boolean = true, evidence: String = "p 0.03") = VariantDecision(at, variant, what, "t-1", evidence, by, picked)
    private const val DAY = 24L * 3600 * 1000
    private fun reading(kaiA: Int, kaiB: Int) = LabReading.Reading("t-1", "baseline", "short", 5, 0, emptyList(), kaiA, kaiB)

    private class Judged(val d: VariantDecision, val log: List<VariantDecision>, val reading: LabReading.Reading?, val made: Long? = null)

    private val decisions = listOf(
        Judged(decision("short", "adopt"), emptyList(), reading(1, 4)), Judged(decision("short", "keep"), emptyList(), reading(1, 4)), Judged(decision("short", "adopt", evidence = " "), emptyList(), reading(1, 4)), Judged(decision("short", "adopt"), emptyList(), null), Judged(decision("other", "reject"), emptyList(), reading(1, 4)),
        Judged(decision("short", "adopt", picked = false), emptyList(), reading(1, 4)), Judged(decision("short", "adopt"), emptyList(), reading(2, 2)), Judged(decision("baseline", "adopt"), emptyList(), reading(1, 4)), Judged(decision("baseline", "adopt"), emptyList(), reading(4, 1)), Judged(decision("short", "reject", picked = false), emptyList(), reading(4, 1)),
        Judged(decision("short", "revert"), emptyList(), reading(4, 1), 5), Judged(decision("short", "revert"), listOf(decision("short", "adopt", 40 * DAY)), reading(4, 1), 40 * DAY), Judged(decision("short", "revert"), listOf(decision("short", "adopt", 40 * DAY)), reading(4, 1), 40 * DAY + 1), Judged(decision("short", "revert"), listOf(decision("short", "adopt", 40 * DAY)), reading(4, 1)),
        Judged(decision("short", "revert"), listOf(decision("short", "adopt", 10 * DAY), decision("other", "adopt", 95 * DAY), decision("short", "adopt", 60 * DAY)), reading(4, 1), 50 * DAY), Judged(decision("short", "reject"), listOf(decision("short", "reject", 70 * DAY)), reading(4, 1)), Judged(decision("short", "reject"), listOf(decision("short", "reject", 70 * DAY + 1)), reading(4, 1)), Judged(decision("short", "reject", by = "kai"), listOf(decision("short", "reject", 99 * DAY)), reading(4, 1)), Judged(decision("short", "reject"), listOf(decision("other", "reject", 99 * DAY), decision("short", "adopt", 99 * DAY)), reading(4, 1)),
        Judged(decision("short", "adopt"), listOf(decision("short", "adopt", 10 * DAY)), reading(1, 4)), Judged(decision("short", "adopt"), listOf(decision("short", "adopt", 10 * DAY), decision("short", "reject", 20 * DAY)), reading(1, 4)), Judged(decision("short", "adopt"), listOf(decision("short", "adopt", 10 * DAY), decision("short", "revert", 20 * DAY)), reading(1, 4)), Judged(decision("short", "adopt", by = "kai"), listOf(decision("short", "adopt", 99 * DAY)), reading(1, 4)),
    )

    private val logs = listOf<String?>(null, "", " \n", "{\"at\":1,\"kind\":\"made\"}\r\n\n{\"at\":2,\"kind\":\"ended\",\"trial\":\"t\",\"run\":\"r\",\"words\":\"w\",\"later\":1}\n{\"at\":3,\"ki")
    private val decisionLogs = listOf("{\"at\":1,\"variant\":\"v\",\"decision\":\"adopt\",\"trial\":\"t\",\"evidence\":\"e\",\"by\":\"kai\"}\n{\"at\":2,\"variant\":\"v\"}\n{\"at\":3,\"variant\":\"v\",\"decision\":\"revert\",\"trial\":\"t\",\"evidence\":\"e\",\"by\":\"kai\",\"kaiPicked\":true,\"later\":[]}")
    private val chapters = listOf(LabKept("t", "r", "One", "c1", null, "{\"title\":\"One\"}", 5), LabKept("t", "r", "Two", "c2", "{}", "{\"a\":1}", 6), LabKept("t", "r", "Two", "c2", "{}", "{\"a\":1}", 6, undone = 9), LabKept("t", "r", "Three", "c3", null, "{}", 7, 8), LabKept("t", "r", "Three", "c3", null, "{}", 9))

    private val inputs = listOf(
        "{}", "{\"op\":\" \"}", "{\"op\":\"status\"}", "{\"op\":\" variants \"}", "{\"op\":\"write_variant\"}", "{\"op\":\"write_variant\",\"text\":\" {} \"}", "{\"op\":\"trials\"}", "{\"op\":\"stop\"}", "{\"op\":\"Status\"}", "{\"op\":\"start\"}", "{\"op\":\"start\",\"trial\":\" t-1 \"}", "{\"op\":\"start\",\"trial\":\"T1\"}",
        "{\"op\":\"make\",\"trial\":\"t\",\"deck\":\"d\",\"connection\":\"c\",\"arms\":[\"a\",\"b\"],\"why\":\"H1\"}", "{\"op\":\"make\",\"trial\":\"t\",\"deck\":\"d\",\"connection\":\"c\",\"arms\":\"a, b\",\"why\":\"H1\",\"repeats\":\"3\",\"intensity\":\"deep\",\"judge\":\" c \",\"brief\":\"textbook\",\"focus_card\":\"Ember 1\",\"chapters\":[\" One \",\"\",\"Two\"],\"start_from\":\"empty\"}", "{\"op\":\"make\",\"trial\":\"t\",\"deck\":\"d\",\"connection\":\"c\",\"arms\":[\"a\"],\"why\":\"H1\",\"repeats\":99}", "{\"op\":\"make\",\"trial\":\"t\",\"deck\":\"d\",\"connection\":\"c\",\"arms\":[\"a\",\"b\"]}", "{\"op\":\"make\",\"trial\":\"t\",\"deck\":\"d\",\"arms\":[\"a\",\"b\"]}", "{\"op\":\"make\",\"trial\":\"t\"}", "{\"op\":\"make\"}",
        "{\"op\":\"results\",\"trial\":\"t\"}", "{\"op\":\"results\",\"trial\":\"t\",\"unblind\":true,\"offset\":40}", "{\"op\":\"results\",\"trial\":\"t\",\"unblind\":\"true\",\"offset\":-4}", "{\"op\":\"results\",\"trial\":\"t\",\"unblind\":false,\"offset\":4294967301}", "{\"op\":\"results\",\"trial\":\"t\",\"offset\":1.5}", "{\"op\":\"results\",\"trial\":\"t\",\"offset\":null}", "{\"op\":\"judge_next\",\"trial\":\"t\",\"offset\":\" 7 \"}", "{\"op\":\"judge_next\"}",
        "{\"op\":\"judge\"}", "{\"op\":\"judge\",\"pair\":1}", "{\"op\":\"judge\",\"pair\":-1,\"ask\":3}", "{\"op\":\"judge\",\"pair\":0,\"ask\":3}", "{\"op\":\"judge\",\"pair\":0,\"ask\":1}", "{\"op\":\"judge\",\"pair\":0,\"ask\":1,\"teaches\":\"first\"}", "{\"op\":\"judge\",\"pair\":0,\"ask\":1,\"teaches\":\"left\"}", "{\"op\":\"judge\",\"pair\":0,\"ask\":1,\"teaches\":\"left\",\"reads\":\"both\"}", "{\"op\":\"judge\",\"pair\":0,\"ask\":1,\"teaches\":\"left\",\"reads\":\"tie\"}", "{\"op\":\"judge\",\"trial\":\"t\",\"pair\":2,\"ask\":2,\"teaches\":\"right\",\"reads\":\"left\",\"why\":\"" + "w".repeat(605) + "\"}",
        "{\"op\":\"decide\"}", "{\"op\":\"decide\",\"decision\":\"keep\"}", "{\"op\":\"decide\",\"decision\":\"adopt\"}", "{\"op\":\"decide\",\"decision\":\"adopt\",\"trial\":\"t\"}", "{\"op\":\"decide\",\"decision\":\"revert\",\"trial\":\"t\",\"variant\":\"v\"}", "{\"op\":\"decide\",\"decision\":\"reject\",\"trial\":\"t\",\"variant\":\"v\",\"evidence\":\"e\"}",
    )

    private fun command(c: LabDesk.Command): JsonElement = when (c) {
        LabDesk.Command.Status -> strs(listOf("status"))
        LabDesk.Command.Variants -> strs(listOf("variants"))
        is LabDesk.Command.WriteVariant -> strs(listOf("write", c.text))
        LabDesk.Command.Trials -> strs(listOf("trials"))
        is LabDesk.Command.Make -> strs(listOf("make", LabPaths.json.encodeToString(TrialPlan.serializer(), c.plan)))
        is LabDesk.Command.Start -> strs(listOf("start", c.trial))
        LabDesk.Command.Stop -> strs(listOf("stop"))
        is LabDesk.Command.Results -> strs(listOf("results", c.trial, "${c.unblind}", "${c.offset}"))
        is LabDesk.Command.JudgeNext -> strs(listOf("next", c.trial, "${c.offset}"))
        is LabDesk.Command.Judge -> strs(listOf("judge", c.trial, "${c.pair}", "${c.ask}", c.teaches, c.reads, c.why))
        is LabDesk.Command.Decide -> strs(listOf("decide", c.trial, c.variant, c.decision, c.evidence))
    }

    private fun book(vararg chapters: Pair<String, Boolean>): GuideBook = GuideBook(title = "Lanterns", chapters = chapters.map { (t, w) -> GuideBook.Chapter(title = t, sections = if (w) listOf(GuideBook.Section(title = "s")) else emptyList()) })
    private val books: List<GuideBook?> = listOf(null, book(), book("Start here" to false), book("START HERE" to true, "Paper" to false, "the math" to true))
    private fun outline(b: GuideBook?): JsonArray = buildJsonArray { b?.chapters?.forEach { c -> add(buildJsonArray { add(JsonPrimitive(c.title)); add(JsonPrimitive(c.written)) }) } }

    private val snapshot = LabSnapshot("deck-1", "Lanterns", listOf("Ember 1", "Ember 1", "Ember 2"), day = "Sunday, 5 April 2031")
    private val fullShot = LabSnapshot(
        "deck-1", "Lanterns", listOf("Ember 1", "Ember 2"), listOf("Heron 1"), listOf("Heron 2"), "p", "# Guide\n- Ember 1 starts it.\n- Heron 1 ends it.\n", "- They side late.", "web \u201cSpring\u201d", "webs/w.md", "- Likes maths.", "- Be brief.", "Bea", "A soul.", "A voice.",
        listOf(LabSnapshot.SkillCopy("a", "when a", "do a", true), LabSnapshot.SkillCopy("b", "when b", "do b")), listOf("Herons"), listOf("get_deck"), 8_000, "OCG", "{\"title\":\"Lanterns\",\"writingStyle\":\"Short words.\"}", 12, "Monday, 6 April 2031",
    )
    private val shots = listOf(snapshot, fullShot, snapshot.copy(scopeNotes = "- A note.", scopeLabel = "deck \u201cLanterns\u201d", scopePath = "decks/deck-1.md", notes = "  "), snapshot.copy(notes = "- " + "An entry of the guide about Ember 1. ".repeat(20) + "\n" + List(900) { "- Entry $it of the guide, long enough to be left out." }.joinToString("\n"), window = 4_000), snapshot.copy(notes = "Words with no entry.", book = "{\"title\":\"x\"}"), snapshot.copy(book = "not a book"))

    /** A chance, held within the runner's tolerance: its last digit is each system's own. */
    private fun near(x: Double): JsonElement = buildJsonObject { put("near", "%016x".format(x.toRawBits())) }

    private fun lab(): ParityLane {
        val c = ParityAiCourse.Cases()
        val vText = { x: HarnessVariant -> HarnessVariant.write(x) }
        val names = skills.map { it.name }.toSet()
        val shippedTools = listOf("get_deck", "reader_guide", "web_search", "calculate")
        val copies = buildJsonArray { skills.forEach { add(strs(listOf(it.name, it.description, it.body))) } }
        fun shown(all: List<Skill>) = buildJsonArray { all.forEach { add(strs(listOf(it.name, it.description, it.body))) } }
        for (x in variants) {
            c.ask("variant", { put("variant", vText(x)); put("sections", strs(headings)); put("skills", strs(names)); put("shipped", strs(shippedTools)) }, buildJsonObject { put("written", vText(x)); put("baseline", x.isBaseline); put("problems", strs(x.problems(headings, names, shippedTools.toSet()))) })
            c.ask("apply", { put("variant", vText(x)); put("prompt", SHIPPED); put("skills", copies) }, tried { JsonPrimitive(LabPrompt.apply(x, SHIPPED, skills)) })
            if (x.skills.isNotEmpty() || x.isBaseline) c.ask("skills", { put("variant", vText(x)); put("skills", copies) }, tried { shown(LabPrompt.skills(x, skills)) })
            if (x.tools != ToolEdits() || x.isBaseline) c.ask("tools", { put("variant", vText(x)); put("shipped", strs(shippedTools)); put("known", strs(LabTools.ANSWERED + "delete_deck")) }, buildJsonArray { LabTools.offered(shippedTools.map(::spec), x) { n -> spec(n).takeIf { n in LabTools.ANSWERED || n == "delete_deck" } }.forEach { add(strs(listOf(it.name, it.description))) } })
        }
        for (hs in listOf(listOf(OLD_HEADING), listOf(NEW_HEADING), listOf(NEW_HEADING, OLD_HEADING), listOf("Tools"))) {
            val x = v(edit("replace_section", OLD_HEADING, text = "Changed.")); val p = hs.joinToString("") { "## $it\nWords.\n\n" }
            c.ask("variant", { put("variant", vText(x)); put("sections", strs(hs)); put("skills", strs(names)); put("shipped", strs(shippedTools)) }, buildJsonObject { put("written", vText(x)); put("baseline", x.isBaseline); put("problems", strs(x.problems(hs, names, shippedTools.toSet()))) })
            c.ask("apply", { put("variant", vText(x)); put("prompt", p); put("skills", copies) }, tried { JsonPrimitive(LabPrompt.apply(x, p, skills)) })
        }
        for (p in listOf("## Only\nwords\n")) for (x in listOf(v(edit("remove_section", "Only"), edit("append", text = "x")), v(edit("remove_section", "Only"), edit("add_section", heading = "New", text = "x")), v(edit("add_section", heading = "New", text = "x"), edit("replace_section", "Only", text = "changed")))) c.ask("apply", { put("variant", vText(x)); put("prompt", p); put("skills", copies) }, tried { JsonPrimitive(LabPrompt.apply(x, p, skills)) })
        for (p in listOf("", SHIPPED, "## A\n## B\n", "x\n## A", "\n## \nx", "## A\r\nb\r\n## C", "### no\n#### no", "a ## b\n## c ## d")) c.ask("pieces", { put("prompt", p) }, buildJsonObject { put("pieces", buildJsonArray { LabPrompt.pieces(p).forEach { add(strs(listOf(it.heading, it.text))) } }); put("sections", strs(LabPrompt.sections(p))) })
        for (b in skills.map { it.body } + listOf("", "# a\r\n## b", "#\u00a0a", " # a")) c.ask("demoted", { put("body", b) }, JsonPrimitive(LabPrompt.demoted(b)))
        for (t in variantFiles + ParityStir.documents("variants", variantFiles)) c.ask("variant-file", { put("text", t) }, HarnessVariant.read(t).getOrNull()?.let { JsonPrimitive(HarnessVariant.write(it)) } ?: JsonNull)
        for (n in listOf(200_000, 200_001)) c.ask("variant-long", { put("length", n) }, JsonPrimitive(HarnessVariant.read("{\"id\":\"x\"}".padEnd(n)).let { r -> r.exceptionOrNull()?.message ?: r.getOrThrow().id }))

        for (p in listOf(prefs, LabPrefs(), prefs.copy(runTokens = 1_234, runCents = 5, dayTokens = 999, dayCents = 7, totalCents = 100_000))) {
            val asked = { b: kotlinx.serialization.json.JsonObjectBuilder -> b.put("prefs", LabPaths.json.encodeToString(LabPrefs.serializer(), p)) }
            for (d in days + LabBudget.Day("2031-04-05", 0, 0.0, 0, (p.totalCents - p.runCents).toDouble())) c.ask("start", { asked(this); put("day", small.encodeToString(LabBudget.Day.serializer(), d)) }, opt(LabBudget.startRefusal(p, d)))
            for ((u, cents) in spends) c.ask("stop", { asked(this); put("usage", small.encodeToString(Usage.serializer(), u)); put("cents", num(cents)) }, opt(LabBudget.stopRefusal(p, u, cents)))
        }
        for (d in days) for ((u, cents) in spends.take(3)) c.ask("spend", { put("day", small.encodeToString(LabBudget.Day.serializer(), d)); put("today", "2031-04-05"); put("usage", small.encodeToString(Usage.serializer(), u)); put("cents", num(cents)) }, buildJsonObject { put("add", LabPaths.json.encodeToString(LabBudget.Day.serializer(), LabBudget.add(d, "2031-04-05", u, cents))); put("on", LabPaths.json.encodeToString(LabBudget.Day.serializer(), LabBudget.on(d, "2031-04-05"))); put("tokens", LabBudget.tokens(u)) })
        for (t in listOf("{}", "{\"date\":\"2031-04-05\",\"tokens\":5,\"cents\":1.5}", "{\"date\":\"d\",\"allTokens\":7,\"allCents\":2,\"later\":0}", "[]", "{\"cents\":\"NaN\"}")) c.ask("day-file", { put("text", t) }, kept(LabPaths.json, LabBudget.Day.serializer(), t))

        val turnsOf = ListSerializer(ChatTurn.serializer())
        for (after in listOf(0, 1, 4, 6, 10, 11)) c.ask("clear", { put("turns", small.encodeToString(turnsOf, history)); put("after", after) }, JsonPrimitive(small.encodeToString(turnsOf, LabHistory.clearWritten(history, after))))
        for (ts in lasts) for (left in listOf(0, 1, 2)) c.ask("left", { put("turns", small.encodeToString(turnsOf, ts)); put("left", left) }, JsonPrimitive(small.encodeToString(turnsOf, LabHistory.stepsLeft(ts, left))))

        for (p in plans) c.ask("plan", { put("plan", LabPaths.json.encodeToString(TrialPlan.serializer(), p)) }, buildJsonObject { put("written", LabPaths.json.encodeToString(TrialPlan.serializer(), p)); put("problems", strs(p.problems())); put("weak", p.judgeWeak); put("chapters", buildJsonArray { for (k in 0..4) add(opt(p.chapterOf(k))) }); if (p.arms.size >= 2) put("order", strs(p.order().map { "${it.first} ${it.second}" })) })
        for (t in planFiles + ParityStir.documents("plans", planFiles)) c.ask("plan-file", { put("text", t) }, kept(LabPaths.json, TrialPlan.serializer(), t))
        for (t in runFiles + ParityStir.documents("lab runs", runFiles)) c.ask("run-file", { put("text", t) }, buildJsonObject { put("kept", kept(LabPaths.json, RunRecord.serializer(), t)); runCatching { LabPaths.json.decodeFromString(RunRecord.serializer(), t) }.getOrNull()?.let { put("counts", it.counts); put("ms", it.ms) } })
        c.ask("paths", {}, strs(listOf(LabPaths.variant("v"), LabPaths.trial("t"), LabPaths.plan("t"), LabPaths.snapshot("t"), LabPaths.run("t", 3, "a"), LabPaths.run("t", 123, "a"), LabPaths.judged("t"), LabPaths.picks("t"), LabPaths.reading("t"))))

        for (m in measured) { val t = LabPaths.json.encodeToString(GuideMeasures.serializer(), m); c.ask("measures", { put("text", t) }, buildJsonObject { put("kept", kept(LabPaths.json, GuideMeasures.serializer(), t)); put("shares", buildJsonArray { listOf(m.deckCoverage, m.rolesCoverage, m.matchupCoverage, m.provenShare, m.stepSupport, m.claimsWholePerK, m.choicesCoverage, m.workedPerK, m.termsInOrder, m.coveragePerKiloword).forEach { add(num(it)) } }); put("metrics", buildJsonArray { LabReading.METRICS.forEach { (_, f) -> add(num(f(m))) } }) }) }
        for (t in listOf("{}", "{\"words\":5,\"later\":1,\"cents\":2}", "{\"words\":1.5}")) c.ask("measures-file", { put("text", t) }, kept(LabPaths.json, GuideMeasures.serializer(), t))
        for (i in listOf("quick", "standard", "deep", "Deep", "")) c.ask("target", { put("intensity", i) }, JsonPrimitive(GuideMeasures.target(i)))
        for (d in listOf(GuideMeasures.Deck(listOf("Ember 1", "EMBER 1", "Heron"), listOf("heron", "Moth"), listOf("Side")), GuideMeasures.Deck(emptyList(), emptyList(), emptyList()))) c.ask("deck", { put("main", strs(d.main)); put("extra", strs(d.extra)); put("side", strs(d.side)) }, strs(d.all))

        for (a in asked) {
            val r = LabReading.read("t-1", "baseline", a.armB, a.runs, a.picks, a.judged, a.reads, a.judges)
            c.ask("reading", {
                put("armB", a.armB); put("runs", buildJsonArray { a.runs.forEach { (run, m) -> add(strs(listOf(small.encodeToString(RunRecord.serializer(), run), small.encodeToString(GuideMeasures.serializer(), m)))) } })
                put("picks", arms(a.picks)); put("reads", arms(a.reads)); put("judged", byPair(a.judged)); put("judges", buildJsonArray { a.judges.forEach { j -> add(buildJsonObject { put("judge", j.judge); put("weak", j.weak); put("teaches", byPair(j.teaches)); put("reads", byPair(j.reads)) }) } })
            }, buildJsonObject {
                // A chance is a power's and a logarithm's, held near; what is kept is written with none of them.
                val bare = r.copy(kaiP = 0.0, judges = r.judges.map { it.copy(p = 0.0) }, measures = r.measures.map { it.copy(p = 0.0) })
                put("kept", LabPaths.json.encodeToString(LabReading.Reading.serializer(), bare)); put("chances", JsonArray((listOf(r.kaiP) + r.judges.map { it.p } + r.measures.map { it.p }).map(::near))); put("words", strs(r.words()))
            })
        }
        for (t in listOf("{\"trial\":\"t\",\"armA\":\"a\",\"armB\":\"b\",\"pairs\":1,\"leftOut\":0,\"measures\":[{\"name\":\"lines\",\"a\":1,\"b\":2,\"meanDiff\":1,\"bUp\":1,\"aUp\":0,\"p\":1,\"n\":1,\"call\":\"c\"}]}", "{\"trial\":\"t\",\"armA\":\"a\",\"armB\":\"b\",\"pairs\":1,\"leftOut\":0}", "{\"trial\":\"t\",\"armA\":\"a\",\"armB\":\"b\",\"pairs\":9,\"leftOut\":0,\"measures\":[],\"judges\":[{\"judge\":\"api\"}],\"later\":1}", "{\"trial\":\"t\",\"armA\":\"a\",\"armB\":\"b\",\"pairs\":6,\"leftOut\":0,\"measures\":[],\"judges\":[{\"judge\":\"api\",\"a\":1,\"flipped\":1},{\"judge\":\"operator\",\"tie\":1,\"flipped\":2}]}")) c.ask("reading-file", { put("text", t) }, buildJsonObject { put("kept", kept(LabPaths.json, LabReading.Reading.serializer(), t)); runCatching { LabPaths.json.decodeFromString(LabReading.Reading.serializer(), t) }.getOrNull()?.let { put("words", strs(it.words())) } })
        for (s in series) { val m = LabReading.measure("m", s); c.ask("measure", { put("pairs", buildJsonArray { s.forEach { add(buildJsonArray { add(num(it.first)); add(num(it.second)) }) } }) }, buildJsonObject { put("numbers", buildJsonArray { listOf(m.a, m.b, m.meanDiff, m.low, m.high).forEach { add(num(it)) }; add(near(m.p)) }); put("n", strs(listOf("${m.n}", "${m.aUp}", "${m.bUp}", m.call))) }) }
        for (df in listOf(-1, 0, 1, 2, 15, 30, 31, 40, 41, 60, 61, 120, 121, 5_000)) c.ask("t95", { put("df", df) }, num(LabReading.t95(df)))
        for (x in listOf(Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN, 999.9996, 1_000.5, 1_001.5, -1_000.0, 0.0005, 1e19)) { val r = reading(0, 0).copy(measures = listOf(LabReading.Measure("m", x, 0.0, 0.0, x, null, 0, 0, 0.0009999, 1, "c"))); c.ask("words", { put("x", num(x)) }, strs(r.words().takeLast(1))) }

        for (a in listOf("{\"teaches\": \"first\", \"reads\": \"second\", \"why\": \"w\"}", "It is \"BETTER\" : \"Tie\".", "\"reads\":\"tie\"", "\"teaches\": \"third\"", "", "\"teaches\" first", "\"teaches\":\"none\" then \"teaches\":\"SECOND\"")) for (k in listOf("teaches", "reads", "better")) c.ask("verdict", { put("answer", a); put("key", k) }, opt(LabJudge.verdict(a, k)))
        for (w in listOf(null, "first", "second", "tie", "First")) c.ask("winner", { put("verdict", opt(w)) }, opt(LabJudge.winner(w, "a", "b")))
        for (seed in listOf(0L, 1L, -9L, 7_712_039_645L, Long.MAX_VALUE)) for (k in listOf(0, 1, 2, 3, 19)) c.ask("sides", { put("seed", seed); put("pair", k) }, strs(listOf(LabJudge.firstOf(seed, k, listOf("a", "b")))) .let { f -> buildJsonArray { f.forEach { add(it) }; for (ask in 1..3) { val (l, r) = LabJudge.operatorSides(seed, k, ask, "a", "b"); add(JsonPrimitive("$l$r")) } } })
        val said = listOf(LabJudge.OperatorVerdict(3, 2, "01-short", "00-baseline", "right", "tie"), LabJudge.OperatorVerdict(3, 1, "00-baseline", "01-short", "left", "right", "w", 5), LabJudge.OperatorVerdict(3, 1, "x", "y", "right", "left"), LabJudge.OperatorVerdict(1, 1, "a-a", "b-b", "left", "left"), LabJudge.OperatorVerdict(0, 1, "a-a", "b-b", "none", "left"), LabJudge.OperatorVerdict(0, 2, "b-b", "a-a", "left", "left"), LabJudge.OperatorVerdict(2, 2, "b-b", "a-a", "left", "left"))
        val verdictsOf = ListSerializer(LabJudge.OperatorVerdict.serializer())
        for (q in listOf("teaches", "reads")) c.ask("operator", { put("verdicts", small.encodeToString(verdictsOf, said)); put("question", q) }, byPair(LabJudge.operatorRead(said, { it.substringAfter('-') }) { if (q == "teaches") it.teaches else it.reads }))
        for (t in listOf("[]", "[{\"pair\":0,\"left\":\"l\",\"right\":\"r\"}]", "[{\"pair\":0,\"left\":\"l\",\"right\":\"r\",\"chosen\":\"l\",\"why\":\"w\",\"at\":4,\"reads\":\"r\",\"later\":1}]", "[{\"pair\":0}]", "{}")) c.ask("picks-file", { put("text", t) }, kept(LabPaths.json, ListSerializer(LabJudge.Pick.serializer()), t))
        for (t in listOf("[{\"pair\":0,\"first\":\"a\",\"second\":\"tie\"}]", "[{\"pair\":0,\"first\":\"a\",\"second\":\"tie\",\"whyFirst\":\"1\",\"whySecond\":\"2\",\"model\":\"m\",\"readsFirst\":\"a\",\"readsSecond\":\"b\",\"judge\":\"operator\",\"weak\":true,\"later\":{}}]", "[{\"pair\":0,\"first\":\"a\"}]")) c.ask("judged-file", { put("text", t) }, kept(LabPaths.json, ListSerializer(LabJudge.Judged.serializer()), t))
        for (t in listOf(small.encodeToString(verdictsOf, said), "[{\"pair\":0,\"ask\":1,\"left\":\"l\",\"right\":\"r\",\"teaches\":\"tie\"}]")) c.ask("verdicts-file", { put("text", t) }, kept(LabPaths.json, verdictsOf, t))
        c.ask("instructions", {}, JsonPrimitive(held(LabJudge.INSTRUCTIONS)))
        for (k in listOf(0, 7)) c.ask("page", { put("pair", k) }, JsonPrimitive(held(LabPickPage.html(k))))

        for (j in decisions) c.ask("decision", { put("d", VariantDecision.line(j.d)); put("log", j.log.joinToString("\n") { VariantDecision.line(it) }); put("reading", opt(j.reading?.let { small.encodeToString(LabReading.Reading.serializer(), it) })); put("made", j.made?.let { JsonPrimitive(it) } ?: JsonNull) }, opt(VariantDecision.refusal(j.d, j.log, j.reading, j.made)))
        for (t in logs) c.ask("log", { put("text", opt(t)) }, strs(LabEvent.read(t).map { LabEvent.line(it) }))
        for (t in logs + decisionLogs) c.ask("decisions", { put("text", opt(t)) }, strs(VariantDecision.read(t).map { VariantDecision.line(it) }))
        val keptText = chapters.joinToString("\n") { LabKept.line(it) }
        for (t in logs + keptText + "{\"trial\":\"t\",\"run\":\"r\",\"title\":\"x\",\"chapterId\":\"c\",\"after\":\"{}\",\"at\":1,\"before\":null}") c.ask("kept", { put("text", opt(t)) }, strs(LabKept.read(t).map { LabKept.line(it) }))
        for (k in listOf("One", "Two", "Three", "Four")) for (r in listOf("r", "s")) c.ask("standing", { put("text", keptText); put("run", r); put("title", k); put("trial", "t") }, opt(LabKept.standing(LabKept.read(keptText), "t", r, k)?.let { LabKept.line(it) }))
        c.ask("standing", { put("text", keptText); put("run", "r"); put("title", "One"); put("trial", "u") }, opt(LabKept.standing(LabKept.read(keptText), "u", "r", "One")?.let { LabKept.line(it) }))

        for (t in inputs + ParityStir.documents("lab calls", inputs)) c.ask("desk", { put("input", t) }, LabDesk.read(Json.parseToJsonElement(t) as JsonObject).let { r -> r.getOrNull()?.let(::command) ?: buildJsonObject { put("refused", r.exceptionOrNull()?.message ?: "") } })
        for (op in LabDesk.OPS + listOf(null, "", "other")) c.ask("desk-reads", { put("for", opt(op)) }, JsonPrimitive(LabDesk.reads(op)))
        val seen = "{\"at\":1,\"kind\":\"${LabDesk.SEEN}\",\"trial\":\"t\"}\n{\"at\":1,\"kind\":\"judged\",\"trial\":\"u\"}"
        for (t in listOf("t", "u", "")) c.ask("blind", { put("log", seen); put("trial", t) }, opt(LabDesk.blindRefusal(LabEvent.read(seen), t)))
        c.ask("spec", {}, LabDesk.spec.let { t -> buildJsonObject { put("name", t.name); put("description", held(t.description)); put("schema", held(t.schema.toString())); put("group", t.group.name); put("destructive", t.destructive); put("readOnly", t.readOnly); put("phase", t.phase) } })

        for ((i, b) in books.withIndex()) {
            for (d in TuneIntensity.entries) for (brief in LabBriefs.ALL + "gone") for (f in if (i == 0) listOf("", " Ember 1 ") else listOf("Ember 1")) c.ask("brief", { put("brief", brief); put("deck", "Lanterns"); put("intensity", d.id); put("book", outline(b)); put("focus", f) }, JsonPrimitive(LabBriefs.of(brief, "Lanterns", d, b, f).let { if (brief == LabBriefs.TEXTBOOK) "${held(it)} ${it.takeLast(120)}" else it }))
            for (t in listOf("Start here", "start here", "The math", "Paper", "Mine")) c.ask("chapter", { put("title", t); put("book", outline(b)) }, JsonPrimitive(held(LabBriefs.chapter(t, "Lanterns", b))))
        }
        // The chapters by their place: one of Kotlin's own titles is a printed card's name.
        LabBriefs.CHAPTERS.entries.forEachIndexed { i, (t, what) -> c.ask("chapter-at", { put("at", i) }, strs(listOf(held(t), held(what), held(LabBriefs.chapter(t, "Lanterns", null))))) }
        c.ask("facts", { put("main", strs(emptyList())) }, JsonPrimitive(LabFacts.lines(emptyList())))
        for (m in listOf(listOf("Ember 2", "Ember 1", "Moth", "Ember 2", "ember 1"), List(40) { "Ember ${it / 3}" }, List(6) { "Heron ${it % 2}" }, List(60) { if (it < 20) "Paper 0" else "Paper $it" })) c.ask("facts", { put("main", strs(m)) }, JsonPrimitive(LabFacts.lines(m)))

        for (s in shots) {
            val t = small.encodeToString(LabSnapshot.serializer(), s); val style = GuideBook.read(s.book)?.let(BookStyle::preference)
            c.ask("snapshot", { put("text", t); put("style", opt(style)) }, buildJsonObject { put("kept", kept(LabPaths.json, LabSnapshot.serializer(), t).let { JsonPrimitive(long((it as JsonPrimitive).content)) }); put("context", long(s.context())); put("entries", s.notesEntries().size); put("prompt", held(s.shippedPrompt("- a: when a"))); put("deck", strs(s.deck.main + "|" + s.deck.extra + "|" + s.deck.side)) })
        }
        for (t in listOf("{\"deckId\":\"d\",\"deckName\":\"n\",\"main\":[]}", "{\"deckId\":\"d\",\"deckName\":\"n\"}", "{\"deckId\":\"d\",\"deckName\":\"n\",\"main\":[],\"skills\":[{\"name\":\"a\",\"description\":\"b\",\"body\":\"c\"}],\"later\":1,\"book\":null}")) c.ask("snapshot-file", { put("text", t) }, kept(LabPaths.json, LabSnapshot.serializer(), t))
        for (u in listOf(null, "https://api.deepseek.com/v1", "https://api.example/v1")) for (e in listOf(null, "none", "low", "medium", "high", "max", "xhigh")) c.ask("wire", { put("url", opt(u)); put("effort", opt(e)) }, JsonPrimitive(LabWire.sendsEffort(u, e)))
        c.ask("constants", {}, strs(listOf("${LabBudget.MAX_ROUNDS}", LabBudget.NOT_ALLOWED, "${HarnessVariant.MAX_CHARS}", "${LoopOptions.CLEAR_AFTER}", "${LoopOptions.STEPS_LEFT_MAX}", LabHistory.KEPT_LINE, LabHistory.LEFT_MARK, "${LabJudge.WHY_MAX}", LabJudge.API, LabJudge.OPERATOR, LabTools.NOT_HERE, LabTools.LAB_OWN.joinToString(), LabTools.PASS_THROUGH.joinToString(), LabTools.ANSWERED.joinToString(), LabTools.EFFORTS.joinToString(), LabWire.DEEPSEEK_EFFORTS.joinToString(), LabStart.ALL.joinToString(), LabBriefs.ALL.joinToString(), LabDesk.NAME, LabDesk.BY, LabDesk.SEEN, LabDesk.SIDES.joinToString(), LabDesk.OPS.joinToString(), "${LabReading.ALPHA}", TrialPlan.GUIDE, "${TrialPlan.MAX_REPEATS}", PromptEdit.OPS.joinToString(), LabPaths.FOLDER, LabPaths.LOG, LabPaths.DECISIONS, LabPaths.SPEND, LabPaths.KEPT, LabReading.METRICS.joinToString { it.first }, listOf(VariantDecision.ADOPT, VariantDecision.REJECT, VariantDecision.REVERT).joinToString(), listOf(RunRecord.DONE, RunRecord.OUT_OF_STEPS, RunRecord.BUDGET, RunRecord.FAILED, RunRecord.STOPPED, RunRecord.VOID).joinToString())))
        return ParityLane("harness-lab", "core/ai/lab: a trial of Ai's own harness: its arms, what a run may spend and is told, what is kept, who judges it and how it is read", c.all)
    }
}

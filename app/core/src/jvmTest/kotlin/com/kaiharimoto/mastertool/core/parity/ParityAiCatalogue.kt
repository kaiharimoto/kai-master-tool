package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiModes
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BrainTools
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.CourseTools
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.FxTools
import com.kaiharimoto.mastertool.core.ai.LearnTools
import com.kaiharimoto.mastertool.core.ai.MapperTools
import com.kaiharimoto.mastertool.core.ai.ScheduleTools
import com.kaiharimoto.mastertool.core.ai.SeminarTools
import com.kaiharimoto.mastertool.core.ai.ShootoutTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TrainTools
import com.kaiharimoto.mastertool.core.ai.UsageTools
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.duel.mapper.BoardFilter
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.input.DeskAction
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
 * R6.1b, `ai-catalogue`: every tool Ai is offered (`AiTools.all`, the other `*Tools` and `CodeTools` joined in Kotlin's
 * order) by its place, name, group, flags and input schema; the lists `ToolTiers` and the modes read from it; what each
 * mode closes and why; the phases' offers; a tool found by its name; what `AiToolsTest` holds the catalogue to; and two
 * readers of a tool's input (`MapperTools.query`, `ShootoutTools.sure`).
 *
 * The catalogue's words are the app's own, and some name a real card as an example of how a player writes one, so every
 * description, at any depth of a schema, is held by its SHA-256 (UTF-8) and its length in UTF-16 units, never as text.
 * Names, kinds, enums and the required lists are held as they are. Every input to a reader is made up.
 */
internal object ParityAiCatalogue {
    fun lanes(): List<ParityLane> = listOf(catalogue())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun digest(text: String): JsonObject = buildJsonObject {
        put("sha256", ParityJson.sha256(text.encodeToByteArray()))
        put("units", text.length)
    }

    /** A schema with every description held by its digest. */
    private fun hidden(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.mapValues { (k, v) -> if (k == "description" && v is JsonPrimitive && v.isString) digest(v.content) else hidden(v) })
        is JsonArray -> JsonArray(e.map { hidden(it) })
        else -> e
    }

    private fun tool(t: ToolSpec): JsonObject = buildJsonObject {
        put("name", t.name)
        put("description", digest(t.description))
        put("group", t.group.name)
        put("destructive", t.destructive)
        put("phase", t.phase)
        put("readOnly", t.readOnly)
        put("schema", hidden(t.schema))
    }

    private val modes: List<String> = AiModes.ALL.map { it.id } + listOf("made-up-mode", "")

    private val json = Json

    private fun obj(text: String): JsonObject = json.parseToJsonElement(text).jsonObject

    private fun catalogue(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val all = AiTools.all
        all.forEachIndexed { i, t ->
            cases += ParityCase("tool ${t.name}", buildJsonObject { put("op", "tool"); put("at", i) }, tool(t))
        }
        cases += ParityCase("the whole, in order", buildJsonObject { put("op", "names") }, buildJsonObject {
            put("count", all.size)
            put("names", strs(all.map { it.name }))
        })
        val lists: List<Pair<String, Collection<String>>> = listOf(
            "readOnly" to AiTools.readOnly,
            "DUEL" to AiTools.DUEL,
            "DUEL_WORDS" to AiTools.DUEL_WORDS,
            "FIRST_PRINCIPLES_BARRED" to AiTools.FIRST_PRINCIPLES_BARRED,
            "DECK_CHANGING" to AiTools.DECK_CHANGING,
            "SWITCHING_DECKS" to AiTools.SWITCHING_DECKS,
            "PAGES" to AiTools.PAGES,
            "SECTIONS" to AiTools.SECTIONS,
            "EXPORTS" to AiTools.EXPORTS,
            "CourseTools.names" to CourseTools.names,
            "CrewTools.names" to CrewTools.names,
            "ClaudeTools.names" to ClaudeTools.names,
            "ClaudeTools.KINDS" to ClaudeTools.KINDS,
            "SeminarTools.names" to SeminarTools.names,
            "LearnTools.names" to LearnTools.names,
            "LearnTools.reading" to LearnTools.reading,
            "BrainTools.names" to BrainTools.names,
            "BrainTools.reading" to BrainTools.reading,
            "TrainTools.reading" to TrainTools.reading,
            "UsageTools.names" to UsageTools.names,
            "ScheduleTools.names" to ScheduleTools.names,
            "CodeTools.reading" to CodeTools.reading,
            "ShootoutTools.JUDGING" to ShootoutTools.JUDGING,
            "ShootoutTools.READING" to ShootoutTools.READING,
            "FxTools.all" to FxTools.all.map { it.name },
            "MapperTools.all" to MapperTools.all.map { it.name },
            "ShootoutTools.all" to ShootoutTools.all.map { it.name },
            "TrainTools.all" to TrainTools.all.map { it.name },
            "CodeTools.all" to CodeTools.all.map { it.name },
        )
        for ((name, xs) in lists) cases += ParityCase("list $name", buildJsonObject { put("op", "list"); put("list", name) }, strs(xs))
        cases += ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("ClaudeTools.TELL", ClaudeTools.TELL)
            put("ClaudeTools.WORDS", ClaudeTools.WORDS)
            put("steps", strs(listOf(CourseTools.STEP_LIST, CourseTools.STEP_READ, CourseTools.STEP_NOTES, CourseTools.STEP_DISTIL, CourseTools.STEP_REPLAY_NOTES, CourseTools.STEP_CONSOLIDATE, CourseTools.STEP_REPLAY_DISTIL)))
        })
        for (step in listOf("list", "read", "notes", "distil", "replay-notes", "consolidate", "replay-distil", "Read", "", "made-up")) {
            cases += ParityCase("forStep \"$step\"", buildJsonObject { put("op", "forStep"); put("step", step) }, strs(CourseTools.forStep(step)))
        }
        // What each mode closes and why: every tool, and names no tool has.
        val asked = all.map { it.name } + listOf("made_up_tool", "", "consult", "mcp__neue__edit_deck")
        for (mode in modes) {
            cases += ParityCase("mode \"$mode\"", buildJsonObject { put("op", "mode"); put("mode", mode); put("asked", strs(asked)) }, buildJsonObject {
                put("barred", strs(AiTools.barredIn(mode)))
                put("why", buildJsonObject { asked.forEach { t -> AiTools.barredWhy(mode, t)?.let { put(t, it) } } })
            })
        }
        for (phase in listOf(-1, 0, 1, 2, 3, 4, Int.MAX_VALUE)) {
            cases += ParityCase("offered $phase", buildJsonObject { put("op", "offered"); put("phase", phase) }, strs(AiTools.offered(phase).map { it.name }))
        }
        val names = listOf(
            "edit_deck", "mcp__neue__edit_deck", "mcp__neue__", "mcp__neue__mcp__neue__edit_deck", "mcp__other__edit_deck", "Edit_Deck",
            "edit_deck ", "", "made_up_tool", "tell_claude", "code_run", "mcp__neue__schedule_run", "seminar_read",
        )
        for (n in names) {
            cases += ParityCase("named \"$n\"", buildJsonObject { put("op", "named"); put("name", n) }, AiTools.named(n)?.let { JsonPrimitive(it.name) } ?: JsonNull)
        }
        // AiToolsTest's promises, as the catalogue answers them.
        val offeredActions = ((AiTools.all.single { it.name == "run_action" }.schema["properties"] as JsonObject)["action"] as JsonObject)["enum"] as JsonArray
        val actionNames = offeredActions.map { (it as JsonPrimitive).content }.toSet()
        cases += ParityCase("promises", buildJsonObject { put("op", "promises") }, buildJsonObject {
            put("runActionMissing", strs(DeskAction.entries.filter { it !in DeskAction.AI && it !in DeskAction.HELD && it !in DeskAction.PERSON_ONLY && it.name !in actionNames }.map { it.name }))
            put("runActionPersonOnly", strs(DeskAction.PERSON_ONLY.filter { it.name in actionNames }.map { it.name }))
            put("destructive", strs(all.filter { it.destructive }.map { it.name }))
            put("badNames", strs(all.filter { !it.name.matches(Regex("[a-z_]{3,64}")) }.map { it.name }))
            put("badLengths", strs(all.filter { it.description.length !in 20..1200 }.map { it.name }))
            put("requiredMissing", strs(all.filter { t ->
                val props = t.schema["properties"] as JsonObject
                (t.schema["required"] as? JsonArray)?.any { (it as JsonPrimitive).content !in props } == true
            }.map { it.name }))
            put("deckChangingNotTools", strs(AiTools.DECK_CHANGING.filter { d -> all.none { it.name == d } }))
        })
        // ToolArgs.problem over the catalogue's own schemas.
        val inputs = listOf(
            "rename_deck" to "{\"name\":\"x\"}",
            "rename_deck" to "{}",
            "rename_deck" to "{\"name\":\"x\",\"nme\":1}",
            "fx_target" to "{\"name\":\"x\",\"all\":[]}",
            "edit_deck" to "{\"ops\":null}",
            "set_setting" to "{\"key\":\"scale\"}",
            "tell_claude" to "{\"kind\":\"done\",\"words\":\"w\",\"to\":\"x\"}",
            "app_state" to "{\"x\":1,\"y\":2}",
        )
        fun long(n: Int) = "\"" + "\u00fc".repeat(n) + "\""
        val named = listOf(
            "rename_deck" to "{\"name\":${long(1_000)}}",
            "rename_deck" to "{\"name\":${long(1_001)}}",
            "new_deck" to "{\"name\":\"x\",\"main\":[1,\"a\",${long(1_001)}]}",
            "get_deck" to "{\"deck_id\":${long(1_001)}}",
            "search_cards" to "{\"query\":${long(1_001)},\"archetypes\":[${long(1_001)}]}",
            "world_run" to "{\"code\":${long(1_001)}}",
            "rename_deck" to "{\"name\":${"1".repeat(1_001)}}",
        )
        for ((n, text) in inputs + named) {
            val spec = AiTools.named(n)!!
            cases += ParityCase("problem $n $text", buildJsonObject { put("op", "problem"); put("name", n); put("input", text) }, ToolArgs.problem(spec, obj(text))?.let { JsonPrimitive(it) } ?: JsonNull)
        }
        // ShootoutTools.sure: read leniently, held to 0..1.
        val sures = listOf(
            "{\"sure\":0.8}", "{\"sure\":80}", "{\"sure\":\"80%\"}", "{\"sure\":\" 80 % \"}", "{\"sure\":\"0.5\"}", "{\"sure\":1}",
            "{\"sure\":1.5}", "{\"sure\":-3}", "{\"sure\":150}", "{\"sure\":\"x\"}", "{\"sure\":null}", "{\"sure\":[1]}", "{}",
            "{\"sure\":\"5f\"}", "{\"sure\":\"\\u00a050%\"}", "{\"sure\":\"NaN\"}", "{\"sure\":\"-0.0\"}", "{\"sure\":true}", "{\"sure\":\"%\"}",
            "{\"sure\":\"50%%\"}", "{\"sure\":100}", "{\"sure\":\"1e2\"}", "{\"sure\":\"80\\u00a0%\"}", "{\"sure\":\"80 %\\u00a0\"}",
        )
        for (text in sures) {
            cases += ParityCase("sure $text", buildJsonObject { put("op", "sure"); put("input", text) }, ShootoutTools.sure(obj(text))?.let { ParityJson.double(it) } ?: JsonNull)
        }
        // MapperTools.query over a made-up preset and cards that read by made-up names and passcodes.
        val base = BoardPreset(
            id = "p", name = "base", filters = listOf(BoardFilter("negates", 1.0, null)), weights = mapOf("bodies" to 2.0),
            uses = listOf(11), avoids = listOf(12), stale = true, by = "ai", why = "w",
        )
        val cards = mapOf("Card A" to 101, "Card B" to 102, "301" to 301)
        val queries = listOf(
            "{}",
            "{\"filters\":[{\"head\":\"interruptions\",\"min\":2},{\"head\":\" gy \",\"max\":\"3\"},{\"head\":\"made-up\"},{\"head\":null},7,{\"min\":1}]}",
            "{\"filters\":[]}",
            "{\"filters\":{\"head\":\"hand\"}}",
            "{\"filters\":[{\"head\":\"through:x\",\"min\":\"5f\",\"max\":null}]}",
            "{\"filters\":[{\"head\":\"Through:x\"},{\"head\":\"HAND\"}]}",
            "{\"weights\":{\"negates\":1.5,\"bodies\":\"2\",\"set\":\"\\u00a03\",\"hand\":\"x\",\"gy\":\"Infinity\",\"made-up\":1,\"banished\":null,\"removal\":[1]}}",
            "{\"weights\":[1,2]}",
            "{\"weights\":{}}",
            "{\"uses\":[\"Card A\",\"Card C\",\"301\",7,null,[1]],\"avoids\":\"Card B\"}",
            "{\"uses\":null,\"avoids\":[]}",
            "{\"uses\":{\"x\":1}}",
            "{\"filters\":[{\"head\":\"made-up\"}],\"weights\":{\"other\":1},\"uses\":[\"none\"],\"avoids\":[\"also none\"]}",
            "{\"weights\":{\"handInterruptions\":\"NaN\",\"interruptions\":\"-1e400\",\"through:y\":0}}",
        )
        for (text in queries) {
            val (p, problems) = MapperTools.query(obj(text), base) { cards[it] }
            cases += ParityCase("query $text", buildJsonObject { put("op", "query"); put("input", text) }, buildJsonObject {
                put("filters", buildJsonArray {
                    p.filters.forEach { f -> add(buildJsonObject { put("head", f.head); put("min", f.min?.let { ParityJson.double(it) } ?: JsonNull); put("max", f.max?.let { ParityJson.double(it) } ?: JsonNull) }) }
                })
                put("weights", buildJsonArray { p.weights.forEach { (h, x) -> add(buildJsonArray { add(JsonPrimitive(h)); add(ParityJson.double(x)) }) } })
                put("uses", buildJsonArray { p.uses.forEach { add(JsonPrimitive(it)) } })
                put("avoids", buildJsonArray { p.avoids.forEach { add(JsonPrimitive(it)) } })
                put("rest", strs(listOf(p.id, p.name, p.stale.toString(), p.by, p.why)))
                put("problems", strs(problems))
            })
        }
        return ParityLane("ai-catalogue", "com.kaiharimoto.mastertool.core.ai.AiTools", cases)
    }
}

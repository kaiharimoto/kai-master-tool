package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryScope
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-prompt`: Ai's instructions (`PromptBuilder`): the system prompt of every mode, a helper's, the duel table's
 * lean one, and the block in front of each message.
 *
 * The prompts are the app's own words and name real cards as examples of how a player writes one, so every prompt is
 * held by its SHA-256 (UTF-8), its length in UTF-16 units and a short digest of each of its lines (so a difference names
 * its line), never as text. Every name, soul, memory, index, note and line handed in is made up.
 */
internal object ParityAiPrompt {
    fun lanes(): List<ParityLane> = listOf(prompt())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun digest(text: String): JsonObject = buildJsonObject {
        put("sha256", ParityJson.sha256(text.encodeToByteArray()))
        put("units", text.length)
        put("lines", buildJsonArray { text.split('\n').forEach { add(JsonPrimitive(ParityJson.sha256(it.encodeToByteArray()).take(12))) } })
    }

    private fun setupJson(s: PromptBuilder.Setup): JsonObject = buildJsonObject {
        put("name", s.name)
        put("soul", s.soul)
        put("userMemory", s.userMemory)
        put("agentMemory", s.agentMemory)
        put("skillsIndex", s.skillsIndex)
        put("device", s.device)
        put("viaMcp", s.viaMcp)
        put("missing", strs(s.missing))
        put("mode", s.mode)
        put("voice", s.voice)
    }

    private val modes = listOf(
        "chat", "duel", "tune", "study", "principles", "seminar", "refactor", "write", "present", "restyle", "world",
        "effects", "rubric", "profile", "match", "", "Duel", "tune ",
    )

    private fun setups(): List<Pair<String, PromptBuilder.Setup>> {
        val base = PromptBuilder.Setup(
            name = "Helper One",
            soul = "  You are a made-up soul.\n\nYou speak plainly.  \n",
            userMemory = "- likes tests",
            agentMemory = "- keep it short",
            skillsIndex = "- skill-a: does a thing\n- skill-b: does another",
            device = "desktop",
        )
        val out = mutableListOf<Pair<String, PromptBuilder.Setup>>()
        modes.forEach { m -> out += "mode $m" to base.copy(mode = m) }
        listOf("phone", "tablet", "desktop", "Phone", "").forEach { d ->
            out += "device $d" to base.copy(device = d)
            out += "duel device $d" to base.copy(device = d, mode = "duel")
        }
        out += "through mcp" to base.copy(viaMcp = true)
        out += "duel through mcp" to base.copy(viaMcp = true, mode = "duel")
        out += "missing" to base.copy(missing = listOf("voice on this device", "{braces} and \$dollars", ""))
        out += "duel missing" to base.copy(mode = "duel", missing = listOf("ignored at the table"))
        out += "voice" to base.copy(voice = "\n## Her voice\nPlayful and kind.\n")
        out += "blank voice" to base.copy(voice = " \t\n\u3000")
        out += "duel voice" to base.copy(mode = "duel", voice = "## Her voice\nAt the table too.")
        out += "empty memories" to base.copy(userMemory = "", agentMemory = "", skillsIndex = "")
        out += "blank memories" to base.copy(userMemory = "  \n ", agentMemory = "\u2003", skillsIndex = "\n\n")
        out += "duel empty memory" to base.copy(mode = "duel", userMemory = "")
        out += "padded memories" to base.copy(userMemory = "\n  - a\n  - b  \n", agentMemory = "\u3000x\u3000")
        out += "empty everything" to PromptBuilder.Setup("", "", "", "", "", "", mode = "")
        out += "name with braces" to base.copy(name = "{0} \$name {}")
        out += "name with a newline" to base.copy(name = "Two\nLines")
        out += "name with an indented line" to base.copy(name = "First\n  second")
        out += "name with a deep line" to base.copy(name = "First\n                    deep")
        out += "name with a blank line" to base.copy(name = "A\n\n  \nB")
        out += "name of carriage returns" to base.copy(name = "A\r\nB\rC")
        out += "duel name with a newline" to base.copy(mode = "duel", name = "Two\n  Lines")
        out += "duel padded memory" to base.copy(mode = "duel", userMemory = "\n  - a padded note \u3000\n")
        out += "name with a wide-space line" to base.copy(name = "First\n\u3000\u3000wide")
        out += "name with a tab line" to base.copy(name = "First\n\tTabbed")
        out += "soul only whitespace" to base.copy(soul = " \n\t ")
        out += "soul with unicode space" to base.copy(soul = "\u2000soul\u205f", mode = "write")
        out += "refactor through mcp on a phone" to base.copy(mode = "refactor", viaMcp = true, device = "phone", missing = listOf("x"))
        out += "everything on" to base.copy(mode = "tune", viaMcp = true, device = "phone", missing = listOf("a", "b"), voice = "v")
        out += "ending in a space" to base.copy(skillsIndex = "- last skill  ", mode = "chat")
        return out
    }

    private fun scopeJson(s: MemoryScope?): JsonElement = if (s == null) JsonNull else buildJsonObject {
        put("kind", s.kind.name)
        put("id", s.id)
        put("name", s.name)
    }

    private fun prompt(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        cases += ParityCase(
            "constants",
            JsonNull,
            buildJsonObject {
                put("untrustedRule", digest(PromptBuilder.UNTRUSTED_RULE))
                put("helperCutShort", PromptBuilder.HELPER_CUT_SHORT)
            },
        )
        setups().forEach { (name, s) ->
            cases += ParityCase("system \u00b7 $name", buildJsonObject { put("setup", setupJson(s)) }, digest(PromptBuilder.system(s)))
        }
        listOf(
            "Helper" to "A made-up soul.",
            "" to "",
            "{x} \$y" to "  \n padded soul \n  ",
            "Two\nLines" to "\u3000",
        ).forEachIndexed { i, (n, soul) ->
            cases += ParityCase(
                "helper $i",
                buildJsonObject {
                    put("name", n)
                    put("soul", soul)
                },
                digest(PromptBuilder.helper(n, soul)),
            )
        }
        val deck = MemoryScope(MemoryKind.DECK, "deck-1", "Made-up Deck")
        val web = MemoryScope(MemoryKind.WEB, "web/2", "A Web {x}")
        val guide = MemoryScope(MemoryKind.GUIDE, "deck-3", "")
        val user = MemoryScope(MemoryKind.USER, "", "Nobody")
        val lineSets = listOf(
            listOf("Page: BUILDER", "Open deck: Made-up Deck (40 / 15 / 15)"),
            emptyList(),
            listOf("  padded  ", "", "\u3000"),
            listOf("one line"),
        )
        val notesSet = listOf(null, "", "  \n ", "- a note\n- another", "\n  padded note \u3000")
        var n = 0
        lineSets.forEach { lines ->
            listOf(null, deck, web, guide, user).forEach { scope ->
                notesSet.forEach { notes ->
                    listOf(true, false).forEach { changed ->
                        // Every pairing of scope, notes and change once over the first line set; a sample over the rest.
                        if (lines === lineSets[0] || (n % 3 == 0)) {
                            cases += ParityCase(
                                "context $n",
                                buildJsonObject {
                                    put("lines", strs(lines))
                                    put("scope", scopeJson(scope))
                                    put("notes", notes?.let { JsonPrimitive(it) } ?: JsonNull)
                                    put("changed", changed)
                                },
                                JsonPrimitive(PromptBuilder.context(lines, scope, notes, changed)),
                            )
                        }
                        n++
                    }
                }
            }
        }
        return ParityLane(
            name = "ai-prompt",
            kotlin = "com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder; rules.RulesPrimer.TEXT, skills.DeckSkills.DUEL_TABLE, style.WritingStyle.section",
            cases = cases,
        )
    }
}

package com.kaiharimoto.mastertool.core.ai.evidence

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.operator.OperatorEvidence
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` S1: words Claude or an agent sent are never the person's, and never prove a number (X1, X2); an
 * operator write is judged on its own scope's tool results and nothing else (X3, IMPROVEMENTS #20, #23).
 */
class OperatorProvenanceTest {
    private val entry = "Ash is in the opening hand 33.8% of the time."

    @Test
    fun claudesBriefIsNeverThePersonsWordsNorAProof() {
        val brief = ChatTurn.user(OperatorWords.led("The share is 33.8%: write it.")).copy(by = OperatorWords.BY)
        assertTrue(brief.personWords.isEmpty())
        assertTrue(Evidence.sources(listOf(brief)).none { it.tool == Evidence.PERSON })
        assertTrue(Evidence.judge(entry, Evidence.sources(listOf(brief)), "", 0) is Evidence.Verdict.Refused)
        // The same words from the person prove it, as they always have.
        val person = ChatTurn.user("Ash is in my opening hand 33.8% of the time.")
        assertEquals(1, person.personWords.size)
        assertTrue(Evidence.judge(entry, Evidence.sources(listOf(person)), "", 0) is Evidence.Verdict.Proved)
    }

    @Test
    fun anAgentsBriefIsItsStartersWordsNotThePersons() {
        val brief = ChatTurn.user("Write that Ash is seen 33.8% of the time.").copy(by = "agent:root")
        assertTrue(brief.personWords.isEmpty())
        assertTrue(Evidence.judge(entry, Evidence.sources(listOf(brief)), "", 0) is Evidence.Verdict.Refused)
    }

    @Test
    fun ledWordsInATurnWithNoMarkAreStillClaudes() {
        // A turn an older build re-saved without the mark still leads with Claude's name: never the person's.
        val old = ChatTurn.user(OperatorWords.led("The share is 33.8%."))
        assertTrue(old.personWords.isEmpty())
    }

    @Test
    fun aScopeProvesOnlyWhatItsOwnToolsComputed() {
        var now = 1_000L
        val e = OperatorEvidence { now }
        val odds = Part.ToolUse("o1", "hand_odds", JsonObject(mapOf("card" to JsonPrimitive("Ash Blossom"))))
        e.kept("guide-odds", odds, Part.ToolResult("o1", "hand_odds", "At least one Ash Blossom: 33.8%"))
        assertTrue(Evidence.judge(entry, Evidence.sources(e.turns("guide-odds")), "", 0) is Evidence.Verdict.Proved)
        assertTrue(e.turns("other").isEmpty(), "another scope proves nothing")
        assertTrue(e.turns(OperatorEvidence.DEFAULT).isEmpty())
        // An error is never kept.
        e.kept("guide-odds", odds.copy(id = "o2"), Part.ToolResult("o2", "hand_odds", "12.5% failed", isError = true))
        assertEquals(1, e.size("guide-odds"))
        // Six hours on, it proves nothing.
        now += OperatorEvidence.TTL_MS + 1
        assertTrue(e.turns("guide-odds").isEmpty())
    }

    @Test
    fun scopesAreBounded() {
        val e = OperatorEvidence { 0L }
        repeat(OperatorEvidence.SCOPES + 5) { n ->
            e.kept("s$n", Part.ToolUse("c$n", "calculate", JsonObject(emptyMap())), Part.ToolResult("c$n", "calculate", "1"))
        }
        assertEquals(0, e.size("s0"), "the least recently used scope is let go")
        assertEquals(1, e.size("s${OperatorEvidence.SCOPES + 4}"))
        repeat(OperatorEvidence.PER_SCOPE + 3) { n ->
            e.kept("big", Part.ToolUse("b$n", "calculate", JsonObject(emptyMap())), Part.ToolResult("b$n", "calculate", "$n"))
        }
        assertEquals(OperatorEvidence.PER_SCOPE, e.size("big"))
        assertEquals(OperatorEvidence.DEFAULT, OperatorEvidence.name("  "))
    }

    @Test
    fun theMarkIsNeverWrittenEmptyAndReadsBackWhenSet() {
        val json = Json { ignoreUnknownKeys = true }
        val person = ChatTurn.user("hi")
        assertFalse("\"by\"" in json.encodeToString(ChatTurn.serializer(), person))
        val claude = ChatTurn.user(OperatorWords.led("hi")).copy(by = OperatorWords.BY)
        val back = json.decodeFromString(ChatTurn.serializer(), json.encodeToString(ChatTurn.serializer(), claude))
        assertEquals(OperatorWords.BY, back.by)
        // A session an older build reads ignores the key: it still decodes.
        val s = json.decodeFromString(
            AiSession.serializer(),
            """{"id":"s1","connection":"c1","system":"s","mode":"chat","turns":[{"role":"USER","parts":[{"type":"text","text":"x"}],"at":0,"by":"operator:claude"}]}""",
        )
        assertEquals(OperatorWords.BY, s.turns.single().by)
    }
}

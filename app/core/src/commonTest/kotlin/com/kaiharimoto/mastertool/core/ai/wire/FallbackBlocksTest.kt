package com.kaiharimoto.mastertool.core.ai.wire

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class FallbackBlocksTest {
    private fun blocks(json: String): List<JsonObject> = Json.parseToJsonElement(json).jsonArray.map { it.jsonObject }

    private val over = """{"type":"fallback","from":{"model":"made-up-1"},"to":{"model":"made-up-2"}}"""
    private val begun = listOf(
        """{"type":"thinking","thinking":"a"}""", """{"type":"text","text":"b"}""", """{"type":"redacted_thinking","data":"c"}""",
        """{"type":"server_tool_use","id":"s1"}""", """{"type":"web_search_tool_result","tool_use_id":"s1"}""", """{"type":"server_tool_use","id":"s2"}""",
        """{"type":"web_fetch_tool_result","tool_use_id":"s9"}""", """{"type":"connector_text","text":"d"}""", """{"type":"tool_use","id":"t1"}""", """{"type":"made_up"}""",
    )

    @Test
    fun whatStoodBeforeAnotherModelTookOverIsLeftOutButItsWordsAndItsWholeSearches() {
        val rest = """{"type":"thinking","thinking":"e"},{"type":"server_tool_use","id":"s3"},{"type":"tool_use","id":"t2"},{"type":"made_up"}"""
        val whole = blocks("[${begun.joinToString(",")},$over,$rest]")
        assertEquals(10, FallbackBlocks.last(whole))
        assertEquals(blocks("[${begun[1]},${begun[3]},${begun[4]},$over,$rest]"), FallbackBlocks.sentBack(whole))
        // Two take over: what the second model left unfinished goes too, and each block keeps its place.
        assertEquals(blocks("[$over,${begun[1]},$over]"), FallbackBlocks.sentBack(blocks("[$over,${begun[0]},${begun[1]},${begun[8]},$over]")))
    }

    @Test
    fun anAnswerOfOneModelsOwnIsSentBackWhole() {
        val whole = blocks("[${begun.joinToString(",")}]")
        assertEquals(-1, FallbackBlocks.last(whole))
        assertEquals(whole, FallbackBlocks.sentBack(whole))
        assertNull(FallbackBlocks.servedBy(whole))
    }

    @Test
    fun theLastOneToTakeOverAnswered() {
        assertEquals("made-up-3", FallbackBlocks.servedBy(blocks("[$over,${over.replace("made-up-2", "made-up-3")}]")))
        assertNull(FallbackBlocks.servedBy(blocks("""[{"type":"fallback","to":"made-up"}]""")))
        val said = blocks("""[{"type":"fallback","trigger":{"type":"refusal"},"from":{"model":"made-up-1","more":1},"to":{"model":"made-up-2"}}]""").single()
        assertEquals(blocks("[$over]").single(), FallbackBlocks.plain(said))
    }

    @Test
    fun aKeptTurnIsAskedWhetherItHoldsOne() {
        assertTrue(FallbackBlocks.holds("[${begun[1]}, $over]"))
        listOf("", "[]", "not \"fallback\" json", """[{"type":"text","text":"\"fallback\""}]""", """[{"type":"text","text":"fallback"}]""", """{"type":"fallback"}""", """[["fallback"]]""")
            .forEach { assertFalse(FallbackBlocks.holds(it), it) }
    }
}

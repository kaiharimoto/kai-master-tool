package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.neue.TestHolders
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** What the person changes while Ai's question waits stays as they left it (B427). */
class AskedMeanwhileTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aSettingChangedWhileAskedStays() = runBlocking {
        val h = TestHolders.make(scope)
        h.ai.session = AiSession("s-ask")
        val was = h.neue.prefs.poolVisible
        val call = Part.ToolUse("t", "set_setting", JsonObject(mapOf("key" to JsonPrimitive("ai.enabled"), "value" to JsonPrimitive(false))))
        val answer = async(Dispatchers.Default) { h.ai.host.run(call) }
        withTimeout(10_000) { while (h.ai.confirm == null) delay(10) }
        h.neue.update { it.copy(poolVisible = !was) }
        h.ai.confirm!!.reply(true)
        assertFalse(answer.await().isError)
        assertEquals(false, h.neue.prefs.ai.enabled)
        assertEquals(!was, h.neue.prefs.poolVisible, "the yes put another setting back")
    }
}

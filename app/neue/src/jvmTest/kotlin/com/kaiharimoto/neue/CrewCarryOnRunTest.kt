package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.ai.submit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * G1 on the app's real holders (IMPROVEMENTS #1): a crew whose root answers before its parts are done is cued by the app to
 * carry on, in the app's words, and its run ends once the root's plan marks every part done.
 */
class CrewCarryOnRunTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /**
     * A root that stops early: to its brief it answers at once; cued by the supervisor, it marks both parts done in its plan,
     * then answers.
     */
    private class Hasty(private val idle: Boolean = false) : ModelBackend {
        override val runsOwnLoop = false

        /** Its last answer is asked for. */
        @Volatile
        var last = false
        override fun turn(request: TurnRequest) = flow {
            if (request.system.startsWith("You check")) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("{\"claims\": []}"), Usage(input = 10, output = 1)))
                return@flow
            }
            val asked = request.history.last { it.role == Role.USER && !it.isToolResults }
            val answered = request.history.last().isToolResults
            val cued = CrewCarryOn.LEAD in asked.text
            when {
                SAILS in asked.text -> {
                    // Longer than the supervisor waits before it cues.
                    delay(2_500)
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(UP), Usage(input = 100, output = 10)))
                }
                // One that changes nothing, however often it is cued.
                idle -> {
                    last = request.history.count { it.by == CrewCarryOn.BY } == CrewCarryOn.NO_CHANGE
                    delay(400)
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Still looking."), Usage(input = 100, output = 10)))
                }
                cued && !answered -> {
                    val plan = Part.ToolUse("p1", "todo_write", JsonObject(mapOf("items" to JsonArray(listOf(JsonPrimitive("[x] Part one"), JsonPrimitive("[x] Part two"))))))
                    // What it marks done it has written: nothing else is done (B1399).
                    val wrote = Part.ToolUse("p2", "memory", JsonObject(mapOf("scope" to JsonPrimitive("agent"), "action" to JsonPrimitive("add"), "text" to JsonPrimitive("The two parts ${System.nanoTime()}"))))
                    emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(plan, wrote)), Usage(input = 100, output = 10)))
                }
                cued -> {
                    last = true
                    delay(400)
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Both parts are written."), Usage(input = 100, output = 10)))
                }
                else -> emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("I wrote part one."), Usage(input = 100, output = 10)))
            }
        }
    }

    @Test
    fun aRootThatStopsEarlyIsCuedUntilItsPartsAreDone() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-carry", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Hasty()
        val profile = RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), parts = listOf("Part one", "Part two"))
        val id = withContext(Dispatchers.Main) { h.ai.startCrew("Write the two parts.", profile) }!!
        // The run ends by itself: the crew's run is over once the plan marks both parts done.
        withTimeout(30_000) { while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50) }
        val turns = h.ai.session!!.turns
        val cues = turns.filter { it.by == CrewCarryOn.BY }
        assertEquals(1, cues.size, "one cue: " + turns.map { "${it.role}/${it.by}: ${it.text.take(60)}" })
        assertTrue(cues.single().text.startsWith(CrewCarryOn.LEAD) && cues.single().personWords.isEmpty(), "the app's words, never the person's")
        assertTrue(turns.any { it.role == Role.ASSISTANT && "Both parts are written" in it.text })
        assertTrue(h.ai.todos.all { it.startsWith("[x]") }, "${h.ai.todos}")
    }

    /**
     * Written to as it stops short of its parts, and as it has done the last of them, the root answers that first: the swarm's run
     * goes on through it, is cued once, and is over after it (B1301, B1302).
     */
    @Test
    fun aRootWrittenToAsItStopsGoesOnAfterItsAnswer() = runBlocking {
        for (done in listOf(false, true)) {
            val h = TestHolders.make(scope)
            val conn = AiConnection("c-sails", "anthropic", model = "scripted")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
            val model = Hasty()
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            val profile = RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), parts = listOf("Part one", "Part two"))
            val id = withContext(Dispatchers.Main) {
                h.ai.startCrew("Write the two parts.", profile).also { if (!done) h.ai.submit(SAILS) }
            }!!
            fun said(words: String) = h.ai.session?.turns.orEmpty().any { it.text == words }
            withTimeout(30_000) {
                if (done) {
                    while (!model.last) delay(10)
                    withContext(Dispatchers.Main) { h.ai.submit(SAILS) }
                }
                while (true) {
                    val over = h.ai.crews.budgeted(id) == null
                    if (said(UP)) break
                    assertTrue(!over, "its run is over while its root answers ($done)")
                    delay(20)
                }
                while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50)
            }
            assertTrue(said("Both parts are written."))
            assertEquals(1, h.ai.session!!.turns.count { it.by == CrewCarryOn.BY })
        }
    }

    /**
     * Written to as the supervisor gives its root up, the root answers that in the run, and the run is over after it for the same
     * reason: it is not cued on, and nothing of its cues is remembered (B1302).
     */
    @Test
    fun aRootGivenUpOnAnswersWhatWasWrittenBeforeItsRunIsOver() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-idle", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
        val model = Hasty(idle = true)
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
        val profile = RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), parts = listOf("Part one"))
        val id = withContext(Dispatchers.Main) { h.ai.startCrew("Write the part.", profile) }!!
        fun said(words: String) = h.ai.session?.turns.orEmpty().any { it.text == words }
        withTimeout(60_000) {
            while (!model.last) delay(10)
            withContext(Dispatchers.Main) { h.ai.submit(SAILS) }
            while (true) {
                val over = h.ai.crews.budgeted(id) == null
                if (said(UP)) break
                assertTrue(!over, "its run is over while its root answers")
                delay(20)
            }
            while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50)
        }
        assertEquals(CrewCarryOn.NO_CHANGE, h.ai.session!!.turns.count { it.by == CrewCarryOn.BY })
        assertTrue("changed nothing" in h.ai.crews.of(id).snapshot().overWhy.orEmpty())
        assertTrue(!h.ai.carryMemos.containsKey(id))
    }

    /** One started for a question, that may only look and sets no plan, is over with its answer; the same at night is asked to go on. */
    @Test
    fun aSwarmThatOnlyLooksIsOverWithItsAnswer() = runBlocking {
        for ((preset, cues) in listOf(RunProfile.LOOK_ONLY to 0, RunProfile.OVERNIGHT to CrewCarryOn.NO_CHANGE)) {
            val h = TestHolders.make(scope)
            val conn = AiConnection("c-looks", "anthropic", model = "scripted")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow { emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Three."), Usage(input = 1, output = 1))) }
            }
            val made = RunProfile.preset(preset)
            val profile = made.copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), tiers = made.tiers.copy(write = TierPrefs.OFF))
            val id = withContext(Dispatchers.Main) { h.ai.startCrew("How many lamps?", profile) }!!
            withTimeout(60_000) { while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50) }
            assertEquals(cues, h.ai.session!!.turns.count { it.by == CrewCarryOn.BY }, preset)
        }
    }

    /** The connection in use is another by the time the root is to be cued, or a new conversation is open: the run says why it is over, and nothing is sent. */
    @Test
    fun aRootThatCannotBeCuedEndsItsRunInWords() = runBlocking {
        for (switched in listOf(true, false)) {
            val h = TestHolders.make(scope)
            val conn = AiConnection("c-idle", "anthropic", model = "scripted")
            val other = AiConnection("c-other", "anthropic", model = "scripted")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn, other), active = conn.id)) } }
            val model = Hasty(idle = true)
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            val profile = RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), parts = listOf("Part one"))
            val id = withContext(Dispatchers.Main) { h.ai.startCrew("Write the part.", profile) }!!
            withTimeout(30_000) {
                while (h.ai.running || h.ai.session!!.turns.none { it.role == Role.ASSISTANT }) delay(10)
                assertTrue(h.ai.crews.looks.containsKey(id))
                withContext(Dispatchers.Main) {
                    if (switched) h.neue.update { it.copy(ai = it.ai.copy(active = other.id)) } else h.ai.newChat()
                }
                while (h.ai.crews.budgeted(id) != null) delay(20)
            }
            val why = h.ai.crews.of(id).snapshot().overWhy.orEmpty()
            assertTrue((if (switched) "could not be sent" else "another conversation open") in why, "$switched: $why")
            assertEquals(0, h.ai.session!!.turns.count { it.by == CrewCarryOn.BY })
            if (switched) assertEquals(id, h.ai.session!!.id)
        }
    }

    private companion object {
        const val SAILS = "How are the sails?"
        const val UP = "They are up."
    }
}

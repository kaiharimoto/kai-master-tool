package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

class AgentLoopTest {

    /** A model that answers from a script, one entry per round, and remembers what it was sent. */
    private class Scripted(private val rounds: List<List<BackendEvent>>, override val runsOwnLoop: Boolean = false) : ModelBackend {
        val sent = mutableListOf<TurnRequest>()
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            sent += request
            rounds[sent.size - 1].forEach { emit(it) }
        }
    }

    private fun call(id: String, name: String) = Part.ToolUse(id, name, JsonObject(mapOf("x" to JsonPrimitive(1))))

    private val request = TurnRequest("system", listOf(ChatTurn.user("Build me Branded")), AiTools.all)

    @Test
    fun toolsRunAndEveryResultGoesBackInOneTurn() = runTest {
        val backend = Scripted(
            listOf(
                listOf(
                    BackendEvent.TextDelta("On it."),
                    BackendEvent.Finished(
                        StopReason.TOOL_USE,
                        ChatTurn(Role.ASSISTANT, listOf(Part.Text("On it."), call("a", "search_cards"), call("b", "card_info"))),
                    ),
                ),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."))),
            ),
        )
        val ran = mutableListOf<String>()
        val events = AgentLoop(backend, { c -> ran += c.name; Part.ToolResult(c.id, c.name, "ok ${c.id}") }).run(request).toList()

        assertEquals(listOf("search_cards", "card_info"), ran, "in the order the model wrote them")
        val second = backend.sent[1].history
        assertEquals(3, second.size)
        val answer = second.last()
        assertTrue(answer.isToolResults)
        assertEquals(listOf("a", "b"), answer.toolResults.map { it.id }, "both results in one turn")
        val done = events.last()
        assertIs<AgentEvent.Done>(done)
        assertEquals(StopReason.END, done.stop)
        assertEquals(3, events.count { it is AgentEvent.Appended })
    }

    /** B1097: `1e400` is JSON, and no document holds it: the call is refused, and the conversation can still be saved. */
    @Test
    fun aNumberNoDocumentCanHoldIsRefusedAndTheConversationIsSaved() = runTest {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true }
        val odd = call("b", "edit_deck").copy(input = json.parseToJsonElement("""{"n":[1,1e400],"q":"x","m":NaN}""") as JsonObject)
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "app_state"), odd)))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."))),
            ),
        )
        val ran = mutableListOf<String>()
        val events = AgentLoop(backend, { c -> ran += c.id; Part.ToolResult(c.id, c.name, "ok") }).run(request).toList()
        assertEquals(listOf("a"), ran)
        val told = backend.sent[1].history.last().toolResults
        assertEquals(listOf("a", "b"), told.map { it.id })
        assertTrue(told[1].isError && "1e400" in told[1].content, told[1].content)
        val turns = events.filterIsInstance<AgentEvent.Appended>().map { it.turn }
        val saved = json.encodeToString(AiSession.serializer(), AiSession("s", createdAt = 1, updatedAt = 2, turns = turns))
        assertTrue(""""n":[1,"1e400"]""" in saved && """"m":"NaN"""" in saved, saved)
    }

    /** A provider's own fields go back to it, and into the saved conversation: such a number in them is kept as text too (B1097). */
    @Test
    fun aProvidersOwnFieldWithSuchANumberIsKeptAsText() = runTest {
        val json = kotlinx.serialization.json.Json { encodeDefaults = true }
        val extra = json.parseToJsonElement("""{"mark":-1e400}""") as JsonObject
        val turn = ChatTurn(Role.ASSISTANT, listOf(call("a", "app_state").copy(extra = extra, extraFrom = "made-up")), extra = extra)
        val (kept, refused) = KeptNumbers.kept(turn)
        assertTrue(refused.isEmpty(), "its call is run")
        assertEquals(2, Regex(""""mark":"-1e400"""").findAll(json.encodeToString(ChatTurn.serializer(), kept)).count())
    }

    @Test
    fun picturesAResultBringsFollowEveryResultInTheSameTurn() = runTest {
        // present_view's slide for a model that sees (1.1.x): an Image part after the results, never stored on one.
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "present_view"), call("b", "present_state"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Looks clean."))),
            ),
        )
        val slide = Part.Image("images/s/abc.png", "image/png", 960, 540, data = "iVBOR")
        AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok", pictures = if (c.name == "present_view") listOf(slide) else emptyList()) }).run(request).toList()
        val answer = backend.sent[1].history.last()
        assertEquals(listOf("a", "b"), answer.toolResults.map { it.id })
        assertEquals(listOf(slide), answer.images, "sent with its bytes this round")
        assertTrue(answer.parts.indexOfFirst { it is Part.Image } > answer.parts.indexOfLast { it is Part.ToolResult }, "after every result")
        val stored = kotlinx.serialization.json.Json { encodeDefaults = true }.encodeToString(ChatTurn.serializer(), answer)
        assertTrue("pictures" !in stored && "iVBOR" !in stored, "the bytes and the field are never stored")
    }

    @Test
    fun aToolThatThrowsIsAnErrorResultNotACrash() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "edit_deck"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Sorry."))),
            ),
        )
        AgentLoop(backend, { error("boom") }).run(request).toList()
        val result = backend.sent[1].history.last().toolResults.single()
        assertTrue(result.isError)
        assertTrue("boom" in result.content)
    }

    @Test
    fun aCliRunsItsOwnLoopSoItsTurnIsTheLastRound() = runTest {
        val backend = Scripted(
            listOf(listOf(BackendEvent.Session("s-1"), BackendEvent.Finished(StopReason.END, null, text = "Made the deck."))),
            runsOwnLoop = true,
        )
        val events = AgentLoop(backend, { error("never") }).run(request).toList()
        assertEquals(1, backend.sent.size)
        val appended = events.filterIsInstance<AgentEvent.Appended>().single().turn
        assertEquals("Made the deck.", appended.text)
        assertEquals("s-1", events.filterIsInstance<AgentEvent.Session>().single().id)
    }

    @Test
    fun theSessionIsCarriedToTheNextRound() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Session("s-9"), BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "app_state"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("ok"))),
            ),
        )
        AgentLoop(backend, { Part.ToolResult(it.id, it.name, "x") }).run(request).toList()
        assertEquals("s-9", backend.sent[1].resume)
    }

    @Test
    fun aFailureEndsTheRunAndSaysWhetherItIsTheLogin() = runTest {
        val backend = Scripted(listOf(listOf(BackendEvent.Failed("Please run /login", auth = true))))
        val last = AgentLoop(backend, { error("never") }).run(request).toList().last()
        assertIs<AgentEvent.Failed>(last)
        assertTrue(last.auth)
    }

    @Test
    fun itStopsAfterTheStepCap() = runTest {
        val round = listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "app_state")))))
        val backend = Scripted(List(3) { round })
        val events = AgentLoop(backend, { Part.ToolResult(it.id, it.name, "x") }, maxSteps = 3).run(request).toList()
        assertEquals(3, backend.sent.size)
        val done = events.last()
        assertIs<AgentEvent.Done>(done)
        assertTrue(done.outOfSteps, "the cap says so, for a helper's report to say it was cut short")
    }

    @Test
    fun aRunThatFinishesIsNotOutOfSteps() = runTest {
        val backend = Scripted(listOf(listOf(BackendEvent.Finished(StopReason.MAX_TOKENS, ChatTurn.assistant("Long answer…")))))
        val done = AgentLoop(backend, { error("never") }, maxSteps = 3).run(request).toList().last()
        assertIs<AgentEvent.Done>(done)
        assertTrue(!done.outOfSteps, "the model's own length limit is not the step cap")
    }

    @Test
    fun aStumbleIsTriedAgainButNeverAfterWordsWentOut() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Failed("overloaded", retryable = true)),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Here."))),
            ),
        )
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "") }, retryDelays = listOf(1, 1)).run(request).toList()
        assertEquals(2, backend.sent.size, "tried again once")
        assertIs<AgentEvent.Done>(events.last())

        val spoke = Scripted(listOf(listOf(BackendEvent.TextDelta("Half"), BackendEvent.Failed("dropped", retryable = true))))
        val out = AgentLoop(spoke, { c -> Part.ToolResult(c.id, c.name, "") }, retryDelays = listOf(1L)).run(request).toList()
        assertEquals(1, spoke.sent.size, "words already shown: not said twice")
        assertIs<AgentEvent.Failed>(out.last())
    }

    @Test
    fun aHugeResultIsCutAndAPausedTurnCarriesOn() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.PAUSED, ChatTurn.assistant("Searching…"))),
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "get_deck"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."))),
            ),
        )
        AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "x".repeat(50_000)) }).run(request).toList()
        assertEquals(3, backend.sent.size, "the paused turn was sent back to carry on")
        val result = backend.sent[2].history.last().toolResults.single().content
        assertTrue(result.length < 17_000 && "characters cut" in result)
    }

    /** O.3b's review, 2: a paused advisor call is carried on with the advisor still offered, the same model each request. */
    @Test
    fun aPausedTurnCarriesOnWithTheSameAdvisor() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.PAUSED, ChatTurn.assistant("Asking my advisor…"))),
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "get_deck"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."))),
            ),
        )
        AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request.copy(advisor = "claude-fable-5-2")).toList()
        assertEquals(3, backend.sent.size)
        assertEquals(listOf("claude-fable-5-2", "claude-fable-5-2", "claude-fable-5-2"), backend.sent.map { it.advisor })
    }

    @Test
    fun anOverflowShortensOldResultsAndTriesOnce() = runTest {
        val long = ChatTurn(Role.USER, listOf(Part.ToolResult("old", "get_deck", "y".repeat(5_000))))
        val history = listOf(ChatTurn.user("a"), ChatTurn(Role.ASSISTANT, listOf(call("old", "get_deck"))), long) +
            (1..4).flatMap { listOf(ChatTurn.user("q$it"), ChatTurn.assistant("a$it")) } + ChatTurn.user("now")
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Failed("prompt is too long: 250000 tokens > 200000 maximum")),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Fits now."))),
            ),
        )
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "") }).run(request.copy(history = history)).toList()
        assertEquals(2, backend.sent.size)
        assertTrue(backend.sent[1].history[2].toolResults.single().content.length < 1_000)
        assertTrue(events.any { it is AgentEvent.Notice })
        assertIs<AgentEvent.Done>(events.last())
    }

    @Test
    fun eachResultIsToldAsItLandsSoAStopKeepsWhatRan() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "save_deck"), call("b", "card_info"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."))),
            ),
        )
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok ${c.id}") }).run(request).toList()
        val done = events.filterIsInstance<AgentEvent.ToolDone>().map { it.result.id }
        assertEquals(listOf("a", "b"), done)
        // What finish() writes for each call: the real result, the one interrupted, the one never run.
        val a = call("a", "save_deck")
        val b = call("b", "card_info")
        val c = call("c", "add_card")
        assertEquals("ok a", AgentLoop.unanswered(a, Part.ToolResult("a", "save_deck", "ok a"), running = false, stopped = true).content)
        assertTrue("Interrupted" in AgentLoop.unanswered(b, null, running = true, stopped = true).content)
        assertTrue("before it ran" in AgentLoop.unanswered(c, null, running = false, stopped = true).content)
        assertTrue("ended before it ran" in AgentLoop.unanswered(c, null, running = false, stopped = false).content)
    }

    @Test
    fun anAnswerCutAtTheLengthLimitSaysSo() = runTest {
        val backend = Scripted(listOf(listOf(BackendEvent.Finished(StopReason.MAX_TOKENS, ChatTurn.assistant("The best line is")))))
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request).toList()
        assertTrue(events.filterIsInstance<AgentEvent.Notice>().any { it.text == AgentLoop.CUT_ANSWER })
    }

    @Test
    fun aRetryClearsWhatTheFailedTryThought() = runTest {
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.ReasoningDelta("thinking…"), BackendEvent.Failed("busy", retryable = true)),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Hello."))),
            ),
        )
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }, retryDelays = listOf(1L)).run(request).toList()
        assertTrue(AgentEvent.Retrying in events)
    }

    @Test
    fun aMessageQueuedDuringAToolCallArrivesWithTheNextResults() = runTest {
        // kai, 2026-12: a message sent while Ai works joins the next step, never interrupting and never dropped.
        val backend = Scripted(
            listOf(
                listOf(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call("a", "search_cards"), call("b", "card_info"))))),
                listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done, with the Ash too."), served = "claude-fable-5-2")),
            ),
        )
        val queue = ArrayDeque<Queued>()
        val events = AgentLoop(
            backend,
            { c ->
                // The person writes while the tools run.
                if (c.id == "a") queue += Queued("Add an Ash Blossom too")
                Part.ToolResult(c.id, c.name, "ok ${c.id}")
            },
            inbox = { queue.toList().also { queue.clear() } },
        ).run(request).toList()

        val answer = backend.sent[1].history.last()
        assertTrue(answer.isToolResults, "still all results: no build cuts or bubbles there, no wire sees a user message")
        assertEquals(listOf("a", "b"), answer.toolResults.map { it.id })
        assertEquals("ok a", answer.toolResults[0].content, "the tool's own answer untouched")
        assertEquals(listOf("Add an Ash Blossom too"), answer.toolResults.last().queued, "on the last result")
        assertEquals("ok b\n\nWhile you worked, the person wrote: Add an Ash Blossom too", answer.toolResults.last().sent)
        assertEquals(listOf("Add an Ash Blossom too"), answer.personWords)
        assertTrue(queue.isEmpty(), "taken once")
        assertEquals("claude-fable-5-2", (events.last() as AgentEvent.Done).served, "the model the provider says answered")
        // Never written when empty: a results turn without queued words is stored exactly as before.
        val stored = kotlinx.serialization.json.Json { encodeDefaults = true }.encodeToString(ChatTurn.serializer(), backend.sent[1].history[2].copy(parts = listOf(Part.ToolResult("x", "y", "z"))))
        assertTrue("queued" !in stored, stored)
    }

    @Test
    fun aMessageQueuedDuringTheLastRoundIsLeftForTheNextTurn() = runTest {
        val queue = ArrayDeque<Queued>()
        val backend = object : ModelBackend {
            override val runsOwnLoop = false
            val sent = mutableListOf<TurnRequest>()
            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                sent += request
                // The person writes while the final answer streams: no tool call follows.
                if (sent.size == 1) queue += Queued("And the Extra Deck?")
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(if (sent.size == 1) "Main Deck done." else "Extra Deck next.")))
            }
        }
        val loop = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }, inbox = { queue.toList().also { queue.clear() } })
        val first = loop.run(request).toList()
        assertIs<AgentEvent.Done>(first.last())
        assertEquals(1, backend.sent.size, "the answer is not held up")
        assertEquals(listOf("And the Extra Deck?"), queue.map { it.text }, "left in the queue: no results turn to carry it")

        // The caller sends it as the next message once the answer lands.
        val history = request.history + first.filterIsInstance<AgentEvent.Appended>().map { it.turn }
        val next = queue.removeFirst()
        loop.run(request.copy(history = history + ChatTurn.user(next.text))).toList()
        val turn = backend.sent[1].history.last()
        assertEquals(Role.USER, turn.role)
        assertTrue(!turn.isToolResults)
        assertEquals("And the Extra Deck?", turn.text, "the person's own words, as a message of its own")
    }

    @Test
    fun aCliThatReadsMidRunIsHandedTheQueueOnlyWhenTheCallerOffersOne() = runTest {
        val queue = ArrayDeque(listOf(Queued("Also check the Side Deck")))
        val backend = object : ModelBackend {
            override val runsOwnLoop = true
            override val takesQueueMidRun = true
            val handed = mutableListOf<Boolean>()
            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                handed += request.inbox != null
                val taken = request.inbox?.invoke().orEmpty()
                if (taken.isNotEmpty()) emit(BackendEvent.Delivered(QueuedWords.turn(taken)))
                emit(BackendEvent.Finished(StopReason.END, null, text = "Checked both.", served = "claude-opus-5-5"))
            }
        }
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }, inbox = { queue.toList().also { queue.clear() } }).run(request).toList()
        val appended = events.filterIsInstance<AgentEvent.Appended>().map { it.turn }
        assertEquals(2, appended.size)
        assertEquals(listOf("Also check the Side Deck"), appended[0].personWords, "the person's, where it was read")
        assertTrue(appended[0].hasQueued)
        assertEquals(Role.ASSISTANT, appended[1].role)
        assertEquals("claude-opus-5-5", (events.last() as AgentEvent.Done).served)

        // Every other loop (a crew's task, a study step, a helper) offers no inbox: the CLI is never handed one, so it is
        // launched exactly as before — plain text on stdin, closed at once.
        AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request).toList()
        assertEquals(listOf(true, false), backend.handed)
    }

    /** An app with a loop of its own that comes to the turns it was given ends as this loop does (B467): out of steps, its words kept. */
    @Test
    fun anAppWithItsOwnLoopRunsOutOfStepsAsThisOneDoes() = runTest {
        val used = Usage(input = 10, output = 5)
        val backend = Scripted(listOf(listOf(BackendEvent.Finished(StopReason.MAX_TOKENS, turn = null, usage = used, text = "So far three."))), runsOwnLoop = true)
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request.copy(maxTurns = 2)).toList()
        assertEquals("So far three.", events.filterIsInstance<AgentEvent.Appended>().single().turn.text)
        assertTrue("2 rounds" in events.filterIsInstance<AgentEvent.Notice>().single().text)
        val done = assertIs<AgentEvent.Done>(events.last())
        assertTrue(done.outOfSteps)
        assertEquals(used, done.usage)
    }

    /** What a run used before it failed is counted (B468), and an app with a loop of its own is never asked the same again. */
    @Test
    fun whatAFailedRunUsedIsCountedAndItsToolsNeverRunTwice() = runTest {
        val used = Usage(input = 10, output = 5)
        val backend = Scripted(listOf(listOf(BackendEvent.Spent(used), BackendEvent.Failed("busy", retryable = true))), runsOwnLoop = true)
        val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request).toList()
        assertEquals(listOf(used), events.filterIsInstance<AgentEvent.Round>().map { it.usage })
        assertTrue(assertIs<AgentEvent.Failed>(events.last()).retryable)
        assertEquals(1, backend.sent.size)
    }

    /** One that had thought or begun a call is paid for: counted, and never asked again by itself, however little was shown of it. */
    @Test
    fun anAnswerLostAfterItWasBegunOnIsCountedAndNotAskedAgain() = runTest {
        val used = Usage(input = 10, output = 5)
        for ((lost, words) in listOf(
            BackendEvent.Lost(used, whole = true) to "It broke.",
            BackendEvent.Lost(used, whole = false) to "It broke. Only part of what it cost is known.",
            BackendEvent.Lost(null, whole = false) to "It broke. What it cost is not known.",
        )) {
            val backend = Scripted(listOf(listOf(BackendEvent.ReasoningDelta("Hm."), lost, BackendEvent.Failed("It broke.", retryable = true)), listOf(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Three.")))))
            val events = AgentLoop(backend, { c -> Part.ToolResult(c.id, c.name, "ok") }).run(request).toList()
            assertEquals(1, backend.sent.size)
            assertEquals(listOfNotNull(lost.usage), events.filterIsInstance<AgentEvent.Round>().map { it.usage })
            assertEquals(AgentEvent.Failed(words, auth = false, retryable = true), events.last())
        }
    }
}

class CompactionTest {
    @Test
    fun aCutFallsOnSomethingThePersonSaidAndTheSummaryRidesInFront() {
        val turns = listOf(
            ChatTurn.user("Build Branded"),
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("t", "new_deck", JsonObject(emptyMap())))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("t", "new_deck", "z".repeat(4_000)))),
            ChatTurn.assistant("Built."),
            ChatTurn.user("Now side it"),
            ChatTurn.assistant("Sided."),
        )
        val cut = Compaction.cutAt(turns, keepTokens = 100)
        assertEquals(4, cut, "the first message whose tail fits; never a tool result")
        val s = AiSession("s", turns = turns, summary = "Built Branded.", summarized = cut!!)
        assertEquals(2, s.sent.size)
        assertTrue(s.sent.first().parts.first() is Part.Context)
        assertEquals("Now side it", s.sent.first().text)
        val pruned = Compaction.prune(turns, keep = 2)
        assertTrue(pruned[2].toolResults.single().content.length < 700)
        assertEquals(turns[1], pruned[1], "an assistant's own turn is never touched")
        assertTrue(Compaction.overflowed("This model's maximum context length is 128000 tokens"))
    }


}

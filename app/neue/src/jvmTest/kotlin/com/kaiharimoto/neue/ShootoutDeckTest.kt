package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.shootout.model.Answer
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutCodec
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.shootout.store.StoredTrial
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeAblation
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.neue.shootout.ShootoutTeach
import com.kaiharimoto.neue.shootout.Shootouts
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** Which deck Shootout is of, whether it is still that deck, and whose hands its file holds. */
class ShootoutDeckTest {
    private val pool = (1..60).map { Card(CardId(900_000_000 + it), "Made-up card $it", "Effect Monster", "effect") }

    /** Forty cards from [from]: ten three times, ten once. */
    private fun deck(from: Int) = Deck(main = (0 until 10).flatMap { i -> List(3) { pool[from + i].id } } + (10 until 20).map { pool[from + it].id })

    private suspend fun until(what: String, done: () -> Boolean) = try {
        withTimeout(30_000) { while (!done()) delay(10) }
    } catch (e: Exception) {
        throw AssertionError("$what never came", e)
    }

    private fun on(open: String, does: suspend (NeueHolders, Shootouts) -> Unit): Unit = runBlocking {
        val h = TestHolders.make(
            CoroutineScope(SupervisorJob() + Dispatchers.Default), cards = pool,
            fill = { decks, _ -> for ((i, id) in listOf("a", "b").withIndex()) decks.save(id, "Deck $id", deck(i * 20)) },
        )
        withContext(Dispatchers.Main) {
            until("the webs") { h.webs.loaded }
            h.webs.adopt(DeckWeb("w", "A field", entries = listOf(WebEntry("a", mine = true), WebEntry("b", share = 20))))
            h.builder.load(open)
            until("the deck") { h.builder.deckId == open }
            does(h, Shootouts(Files.createTempDirectory("shootout").toFile(), h))
        }
    }

    private suspend fun Shootouts.read(deck: String?, opponent: String? = null) {
        prepare(deck, opponent)
        until("the bench") { !loading }
        assertNull(problem)
    }

    /** B127: with no deck chosen by hand, what is read is the builder's, and everything that goes by the deck goes by it. */
    @Test
    fun theBuildersDeckIsADeckTooThoughNobodyChoseIt() = on("a") { h, s ->
        s.read(null, "b")
        assertNull(s.deckId)
        assertEquals("a", s.readDeck)
        assertTrue(s.canSide, "Side it out")
        s.sideOut(pool[0].id.value, first = true)
        assertEquals(pool[0].id, h.webs.sidingOut?.second)
        assertNull(h.neue.selection)
        s.tryInBuilder(pool[0].id.value)
        until("the card in the builder") { h.neue.selection != null }
        s.showResults()
        until("the rates") { s.rates.isNotEmpty() }
        assertEquals(setOf(s.ratesKey("a", "b")), s.rates.keys)
    }

    /** B128: a deck chosen by hand is read again when its cards have changed, or its plans, and not when nothing has. */
    @Test
    fun aChosenDeckIsReadAgainWhenItHasChanged() = on("b") { h, s ->
        s.read("a")
        val bench = s.bench
        s.follow()
        delay(400)
        assertSame(bench, s.bench, "nothing changed, and nothing is read or put away")
        s.showResults()
        until("the results") { !s.thinking && s.results != null }
        val before = s.results
        val next = deck(0).copy(main = deck(0).main.drop(1) + pool[45].id)
        h.deps.deckRepository.save("a", "Deck a", next)
        s.follow()
        until("the new cards") { !s.loading && s.input?.deck == next }
        assertTrue(s.bench!!.own.contains(pool[45].id.value))
        assertEquals("a", s.deckId)
        until("the results of them, on the page still") { s.results.let { it != null && it !== before } }
    }

    /** Opened before the pool was read, as on a first run: an artwork is its own card then, and one with the others after. */
    @Test
    fun aDeckIsReadAgainOnceThePoolIsThere() = on("a") { h, s ->
        s.read(null)
        val first = pool[0].id.value
        assertEquals(pool[1].id.value, s.bench!!.canonical(pool[1].id.value))
        val bench = s.bench
        // The second card is now an artwork of the first.
        h.builder.adoptIndex(CardIndex.build(listOf(pool[0].copy(alternateIds = listOf(pool[0].id, pool[1].id))) + pool.drop(2)))
        s.follow()
        until("the bench of it") { !s.loading && s.bench !== bench && s.bench != null }
        assertEquals(first, s.bench!!.canonical(pool[1].id.value))
    }

    /** B129: coming back to the results of the builder's own deck, they are there still when nothing has changed. */
    @Test
    fun theResultsStandWhenThePageIsComeBackTo() = on("a") { h, s ->
        s.read(null)
        s.showResults()
        until("the results") { !s.thinking && s.results != null }
        val before = s.results
        s.follow()
        repeat(40) { assertSame(before, s.results, "nothing changed, and they are never put away"); delay(10) }
        // Another deck in the builder is the page's, and its results come after it.
        h.builder.load("b")
        until("the other deck") { h.builder.deckId == "b" }
        s.follow()
        until("its results") { s.readDeck == "b" && s.results.let { it != null && it !== before } }
        assertEquals(Shootouts.View.RESULTS, s.view)
    }

    /** B1080: a deck opened in the builder while hands are dealt is the page's once it is on its setup again, and not before. */
    @Test
    fun aDeckOpenedWhileHandsAreDealtIsThePagesOnItsSetup() = on("a") { h, s ->
        s.read(null)
        s.start()
        until("a hand") { !s.thinking && s.proposal != null }
        h.builder.load("b")
        until("the other deck") { h.builder.deckId == "b" }
        s.follow()
        assertTrue(s.running, "nothing under its feet")
        assertEquals("a", s.deckNamed)
        s.stop()
        until("the results") { !s.thinking && s.results != null }
        assertEquals("a" to "a", s.readDeck to s.deckNamed)
        s.toggleResults()
        until("the other deck's bench") { !s.loading && s.readDeck == "b" }
        assertEquals("b", s.deckNamed)
        assertNull(s.results)
        assertEquals(Shootouts.View.SETUP, s.view)
    }

    /** Deck a's exam on as many [hands], each request of it in [asked], [before] done first; Ai answers once [then] lets it. */
    private fun anExam(before: suspend (NeueHolders) -> Unit = {}, hands: Int = 1, erased: Int = 0, stays: Boolean = true, asked: MutableList<TurnRequest> = mutableListOf(), then: suspend (NeueHolders, Shootouts, CompletableDeferred<Unit>) -> Unit) = on("a") { h, s ->
        val go = h.judge(asked)
        s.read(null)
        s.teach.begin(ShootoutTeach.Mode.CALIBRATION)
        for (n in 1..hands) {
            until("a hand") { !s.thinking && s.proposal != null }
            s.answer(Answer.LEAN_WIN)
            until("it kept") { !s.thinking && s.sessionAnswers == n }
        }
        s.stop()
        until("the results") { !s.thinking && s.results != null }
        before(h)
        s.teach.startExam()
        assertTrue(s.teach.examRunning)
        then(h, s, go)
        until("the exam's end") { !s.teach.examRunning }
        val file = File(s.dataDir, ShootoutPaths.file("a", null))
        assertEquals(stays, file.isFile)
        if (!stays) return@on
        val kept = ShootoutCodec.decode(file.readText())!!.trials
        assertEquals(List(hands - erased) { StoredTrial.PERSON } + List(hands - erased) { StoredTrial.AI }, kept.map { it.judge }, "Ai's answers are with the hands they are of")
    }

    /** A made-up model that judges every hand it is [asked] about, once what is given back lets it. */
    private fun NeueHolders.judge(asked: MutableList<TurnRequest>): CompletableDeferred<Unit> {
        val go = CompletableDeferred<Unit>()
        val conn = AiConnection("c-judge", "anthropic", model = "scripted")
        neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val verdict = buildJsonObject { put("answer", JsonPrimitive("3")); put("sure", JsonPrimitive(0.8)); put("why", JsonPrimitive("a made-up reason")) }
        ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                asked += request
                go.await()
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("j1", "shootout_judge", verdict))), usage = Usage(1, 1)))
            }
        }
        return go
    }

    /** The page stays deck a's until the exam is over, and is deck b's once it is on its setup. */
    private suspend fun Shootouts.isBsAfter(go: CompletableDeferred<Unit>) {
        repeat(20) { assertEquals("a" to "a", readDeck to deckNamed, "nothing is read while it is sat"); delay(10) }
        go.complete(Unit)
        until("the exam's end") { !teach.examRunning }
        if (!onSetup) {
            assertEquals("a", readDeck, "what it came to is on the page still")
            toSetup()
        }
        until("the other deck's bench") { !loading && readDeck == "b" }
        assertEquals("b", deckNamed)
    }

    private suspend fun NeueHolders.opensB() {
        builder.load("b")
        until("the other deck") { builder.deckId == "b" }
    }

    /** B1080: nothing is read while Ai sits its exam, so a setup come back to meanwhile is read as the exam ends. */
    @Test
    fun aDeckOpenedBeforeAnExamIsThePagesAsTheExamEnds() = anExam({ it.opensB() }) { _, s, go ->
        s.toSetup()
        s.isBsAfter(go)
    }

    /** The same of a deck opened while it is sat, and the page come back to: on the exam, and on the setup. */
    @Test
    fun aDeckOpenedDuringAnExamIsThePagesOnceItIsOver() {
        for (onSetup in listOf(false, true)) anExam { h, s, go ->
            if (onSetup) s.toSetup()
            h.opensB()
            s.follow()
            s.isBsAfter(go)
        }
    }

    /** B1180: a hand erased while Ai sits its exam stays erased, with the page never away or come back to. */
    @Test
    fun aHandErasedDuringAnExamStaysErased() {
        for (away in listOf(false, true)) anExam(hands = 3, erased = 1) { _, s, go ->
            s.toSetup()
            if (away) for (deck in listOf("b", "a")) {
                s.chooseDeck(deck)
                until("deck $deck") { !s.loading && s.readDeck == deck }
            }
            s.erase(s.log!!.trials.last())
            until("it erased") { s.log!!.trials.size == 2 }
            go.complete(Unit)
            until("the exam's end") { !s.teach.examRunning }
            assertEquals(4, s.log!!.trials.size)
        }
    }

    /** The deck deleted while it is sat, nothing of the exam writes its hands again. */
    @Test
    fun aDeckDeletedDuringItsExamStaysGone() = anExam(stays = false) { _, s, go ->
        s.forgetDeck("a")
        go.complete(Unit)
        delay(500)
    }

    private val asked = mutableListOf<TurnRequest>()

    /**
     * Another deck chosen by hand meanwhile is read at once, and Ai's answers never put the first one's hands beside its cards. The
     * exam goes on to its end, and Ai is told of the deck its hands are of (B1150).
     */
    @Test
    fun aDeckChosenDuringAnExamKeepsItsOwnHands() = anExam(hands = 2, asked = asked) { _, s, go ->
        s.toSetup()
        s.chooseDeck("b")
        until("it") { !s.loading && s.readDeck == "b" }
        go.complete(Unit)
        // At every moment of it: the page would be read again as the exam ends, and hide it.
        withTimeout(30_000) { while (s.teach.examRunning) { assertEquals("b", s.readDeck); yield() } }
        assertEquals("b", s.readDeck)
        assertTrue(s.log!!.trials.isEmpty())
        assertEquals(2, asked.size)
        for (request in asked) assertTrue("Deck a" in request.toString() && "Deck b" !in request.toString(), "$request")
    }

    /**
     * *Is it better?* goes on when another deck is chosen (B1150): Ai is told of the deck its hands are of, and its runs are kept in
     * that deck's file, never the other's beside them.
     */
    @Test
    fun anotherDeckChosenLeavesIsItBetterToGoOn() = on("a") { h, s ->
        s.read(null)
        s.start()
        until("a hand") { !s.thinking && s.proposal != null }
        s.answer(Answer.LEAN_WIN)
        until("it kept") { !s.thinking && s.sessionAnswers == 1 }
        s.stop()
        until("the results") { !s.thinking && s.results != null }
        val file = File(s.dataDir, ShootoutPaths.file("a", null))
        val one = ShootoutCodec.decode(file.readText())!!
        val hands = (0 until 20).flatMap { i -> (i + 1 until 20).map { j -> listOf(i, j) } }.map { two -> (two + (0 until 20).filter { it !in two }.take(3)).map { pool[it].id.value } }
        val trials = hands.distinctBy { it.toSet() }.take(60).mapIndexed { i, hand -> one.trials.single().copy(id = "t$i", at = 1_000L + i, hand = hand) }
        file.writeText(ShootoutCodec.encode(one.copy(trials = trials)))
        fun runs(deck: String) = File(s.dataDir, ShootoutPaths.ablation(deck, null))
        val others = JudgeAblation.encode(JudgeAblation.Log(deck = "b", runs = listOf(JudgeAblation.Run("theirs", 1))))
        runs("b").apply { parentFile.mkdirs() }.writeText(others)
        s.read(null)
        val asked = mutableListOf<TurnRequest>()
        val go = h.judge(asked)
        assertNull(s.ablation.problem())
        s.ablation.run()
        until("the first question") { asked.isNotEmpty() }
        s.chooseDeck("b")
        until("the other deck") { !s.loading && s.readDeck == "b" && s.ablation.log?.deck == "b" }
        assertTrue(s.ablation.running, "it goes on")
        go.complete(Unit)
        until("its end") { !s.ablation.running }
        assertEquals("b", s.ablation.log?.deck)
        assertEquals(others, runs("b").readText())
        val kept = JudgeAblation.decode(runs("a").readText())!!
        assertEquals("a" to listOf(JudgeAblation.HANDS * JudgeAblation.Variant.entries.size), kept.deck to kept.runs.map { it.said.size })
        for (request in asked) assertTrue("Deck a" in request.toString() && "Deck b" !in request.toString(), "$request")
    }

    private fun File.hands() = ShootoutCodec.decode(readText())!!.trials.map { it.id }

    /** B681: the hands another device judged, put in the file by a sync while a session goes on here, are kept and counted. */
    @Test
    fun aSyncDuringASessionLosesNobodysHands() = on("b") { _, s ->
        s.read("a")
        s.start()
        suspend fun answers(n: Int) {
            until("a hand") { !s.thinking && s.proposal != null }
            // A comparison now and then: either answer is one.
            if (s.proposal is com.kaiharimoto.mastertool.core.shootout.select.Proposal.Rate) s.answer(Answer.LEAN_WIN) else s.prefer(true)
            until("answer $n") { !s.thinking && s.sessionAnswers == n }
        }
        answers(1)
        val file = File(s.dataDir, ShootoutPaths.file("a", null))
        val log = ShootoutCodec.decode(file.readText())!!
        val mine = log.trials.single()
        // As the phone, which never had this device's hand, left it.
        fun came(vararg ids: String) = file.writeText(ShootoutCodec.encode(log.copy(trials = ids.map { mine.copy(id = it, at = mine.at + 1) })))
        came("phone-1", "phone-2")
        answers(2)
        assertEquals(4, file.hands().size, "${file.hands()}")
        assertTrue(file.hands().containsAll(listOf(mine.id, "phone-1", "phone-2")))
        until("them counted") { s.handsJudged == 4 }
        came("phone-1", "phone-2", "phone-3")
        s.reload()
        until("the third") { s.handsJudged == 5 }
        assertTrue(s.running, "and the session goes on")
        s.erase(s.log!!.trials.first { it.id == "phone-1" })
        until("it erased") { "phone-1" !in file.hands() }
        answers(3)
        assertEquals(5, file.hands().size, "erased here, it stays erased: ${file.hands()}")
    }

    /** The same of card against card, whose hands are in a file of their own. */
    @Test
    fun aSyncDuringAComparisonLosesNobodysHands() = on("b") { _, s ->
        s.read("a")
        val v = s.versus
        v.open()
        v.chooseCard(pool[0].id.value)
        v.chooseSubstitute(pool[45].id.value)
        v.begin()
        suspend fun answers(n: Int) {
            until("a hand") { !v.thinking && v.deal != null }
            v.answer(Answer.LEAN_WIN)
            until("answer $n") { !v.thinking && v.sessionAnswers == n }
        }
        answers(1)
        val file = File(s.dataDir, ShootoutPaths.versus("a", null, pool[0].id.value, pool[45].id.value))
        val log = ShootoutCodec.decode(file.readText())!!
        val mine = log.trials.single()
        file.writeText(ShootoutCodec.encode(log.copy(trials = listOf(mine.copy(id = "phone-1", at = mine.at + 1)))))
        answers(2)
        answers(3)
        assertEquals(4, file.hands().size, "${file.hands()}")
        assertTrue(file.hands().containsAll(listOf(mine.id, "phone-1")))
    }

    /** A file of hands that does not read is left as it is, whether it is met on opening or in the middle of a session. */
    @Test
    fun handsThatCannotBeReadAreNeverWrittenOver() = on("b") { h, s ->
        s.read("a")
        s.start()
        until("a hand") { !s.thinking && s.proposal != null }
        val file = File(s.dataDir, ShootoutPaths.file("a", null)).apply { parentFile.mkdirs() }
        val torn = "{\"deck\":\"a\",\"trials\":[{\"id\":\"phone-1\""
        file.writeText(torn)
        if (s.proposal is com.kaiharimoto.mastertool.core.shootout.select.Proposal.Rate) s.answer(Answer.LEAN_WIN) else s.prefer(true)
        until("it said") { h.neue.note?.message.orEmpty().startsWith("The answer could not be written: The hands kept for this deck") }
        assertEquals(torn, file.readText())
        s.prepare("a", null)
        until("the deck read") { !s.loading }
        assertTrue(s.problem.orEmpty().startsWith("The hands kept for this deck are in a file this version cannot read."), "${s.problem}")
        assertEquals(torn to null, file.readText() to s.bench)
    }
}

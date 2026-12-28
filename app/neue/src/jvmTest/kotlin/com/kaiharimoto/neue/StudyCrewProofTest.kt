package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.StudyClaims
import com.kaiharimoto.neue.ai.respond
import com.kaiharimoto.neue.ai.tuneCrew
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * h2c's proof re-run (`O.md` §14.31, checklist 7): a Fine Tuning self-study run as a crew (`AiPrefs.studyAsCrew`) ends with
 * the same guide, notes and playbook files as the old path, byte for byte — the same scripted model, the same fixed clock —
 * on a first-principles script and a matchup script; and first principles' bars hold inside the crew. This is the gate for
 * the switch's Settings row.
 */
class StudyCrewProofTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private companion object {
        val KNOWLEDGE = listOf("guides/", "decks/", "playbooks/", "evidence/", "brain/", "reports/")
    }

    /** One study, scripted: a guide entry and a playbook entry (keyed to the opponent when [against]), a web search, the end. */
    private class Study(private val deck: String, private val against: String?, private val refused: MutableList<String>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val answered = request.history.flatMap { it.toolResults }
            if (answered.isEmpty()) {
                val guide = Part.ToolUse("g", "memory", Json.parseToJsonElement(
                    """{"action":"add","scope":"guide","text":"Game plan: open on Ash Blossom & Joyous Spring and keep Infinite Impermanence for their turn."}""",
                ) as JsonObject)
                val entry = """{"kind":"principle","title":"Hold Impermanence for their turn","body":"Infinite Impermanence is worth most on their turn: hold it rather than set it blind on turn one.","cards":["Infinite Impermanence"],"sources":[{"ref":"Infinite Impermanence's card text"}]""" +
                    (against?.let { ""","against":"$it"""" } ?: "") + "}"
                val book = Part.ToolUse("p", "playbook_write", Json.parseToJsonElement("""{"op":"add","deck_id":"$deck","entries":[$entry]}""") as JsonObject)
                val web = Part.ToolUse("w", "web_search", Json.parseToJsonElement("""{"query":"how to play this deck"}""") as JsonObject)
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(guide, book, web)), Usage(input = 100, output = 10)))
            } else {
                answered.filter { it.isError }.forEach { refused += "${it.name}: ${it.content.take(120)}" }
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("I learned the deck's first lesson."), Usage(input = 200, output = 20)))
            }
        }
    }

    /** Runs [mode] on [deck] (against [against]) with the switch [asCrew]; every file of the app's data that names the deck. */
    private fun run(deck: String, mode: String, against: String?, asCrew: Boolean, refused: MutableList<String>): Map<String, ByteArray> = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-proof", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, studyAsCrew = asCrew)) }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Study(deck, against, refused)
        h.ai.now = { 1_764_547_200_000L }
        h.deps.deckRepository.save(deck, "Proof deck", Deck(List(40) { CardId(12580477) }, emptyList(), emptyList()))
        val start = AiSession(
            "s-proof-$deck", turns = listOf(ChatTurn.user("Learn it.")), mode = mode, deckId = deck, deckName = "Proof deck",
            againstId = against, againstName = against?.let { "Their deck" },
        )
        h.ai.session = start
        assertTrue(h.ai.respond(start, conn))
        // The crew path holds the study's claims while it runs; the old path never does.
        withTimeout(30_000) { while (h.ai.job?.isActive == true) delay(10) }
        assertEquals(asCrew, h.ai.crews.profileOf(start.id) != null, "the crew path begins its crew; the old path none")
        assertEquals(null, h.ai.crews.board.take("check/$deck", StudyClaims.study(deck), wait = false), "its claims let go as it ends")
        h.ai.crews.board.release("check/$deck")
        val root = h.ai.files.root
        val all = root.walkTopDown().filter { it.isFile && deck in it.path }.associate { it.relativeTo(root).invariantSeparatorsPath to it.readBytes() }
        all.keys.forEach { File(root, it).delete() }
        // What the study learned: its guide, its notes, its playbook, its evidence and the brain's files. The crew's own log
        // and the conversation's file (saved on its own clock) are no part of what it wrote about the deck.
        all.filterKeys { path -> KNOWLEDGE.any { path.startsWith(it) } }
    }

    private fun proves(mode: String, against: String?) {
        val deck = "proof-" + UUID.randomUUID().toString().take(8)
        val refusedOld = mutableListOf<String>()
        val refusedCrew = mutableListOf<String>()
        val old = run(deck, mode, against, asCrew = false, refusedOld)
        val crew = run(deck, mode, against, asCrew = true, refusedCrew)
        assertTrue(old.keys.any { "guides" in it } && old.keys.any { "playbooks" in it }, "the study wrote its guide and playbook: ${old.keys} $refusedOld")
        assertEquals(old.keys, crew.keys, "the same files")
        old.forEach { (path, bytes) -> assertTrue(bytes.contentEquals(crew.getValue(path)), "$path differs:\n${String(bytes)}\n---\n${String(crew.getValue(path))}") }
        assertEquals(refusedOld, refusedCrew, "the same refusals")
    }

    @Test
    fun aPrinciplesStudyAsACrewWritesWhatTheOldPathWrites() {
        proves(AiSession.MODE_PRINCIPLES, against = null)
    }

    @Test
    fun aMatchupStudyAsACrewWritesWhatTheOldPathWrites() {
        proves(AiSession.MODE_STUDY, against = "proof-opponent")
    }

    /** First principles' bars hold inside the crew: no web, whichever path. */
    @Test
    fun firstPrinciplesKeepsItsBarsAsACrew() {
        val deck = "proof-" + UUID.randomUUID().toString().take(8)
        val refused = mutableListOf<String>()
        run(deck, AiSession.MODE_PRINCIPLES, null, asCrew = true, refused)
        assertTrue(refused.any { it.startsWith("web_search") }, "the web is barred from first principles inside the crew: $refused")
    }

    /** The crew holds a self-study to its own deck: a write to another deck's playbook is refused. Teaching is never a crew. */
    @Test
    fun aSelfStudyAsACrewWritesOnlyItsOwnDeck() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-own", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, studyAsCrew = true)) }
        val own = "own-" + UUID.randomUUID().toString().take(8)
        val other = "other-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(own, "Proof deck", Deck(List(40) { CardId(12580477) }, emptyList(), emptyList()))
        val start = AiSession("s-$own", mode = AiSession.MODE_STUDY, deckId = own, deckName = "Own deck")
        h.ai.session = start
        assertEquals(null, h.ai.tuneCrew(start.copy(id = "s-teach-$own", mode = AiSession.MODE_TUNE)), "the person's own teaching is never a crew")
        assertEquals(StudyClaims.tuneHolder(start.id), h.ai.tuneCrew(start))
        val entry = """{"kind":"principle","title":"A note","body":"Keep Raigeki for a full board of theirs.","cards":["Raigeki"],"sources":[{"ref":"Raigeki's card text"}]}"""
        val elsewhere = h.ai.host.run(Part.ToolUse("p", "playbook_write", Json.parseToJsonElement("""{"op":"add","deck_id":"$other","entries":[$entry]}""") as JsonObject))
        assertTrue(elsewhere.isError, "another deck is outside the study's crew: ${elsewhere.content}")
        val mine = h.ai.host.run(Part.ToolUse("q", "playbook_write", Json.parseToJsonElement("""{"op":"add","deck_id":"$own","entries":[$entry]}""") as JsonObject))
        assertTrue(!mine.isError, mine.content)
        h.neue.update { it.copy(ai = it.ai.copy(studyAsCrew = false)) }
        assertEquals(null, h.ai.tuneCrew(start.copy(id = "s-off-$own")), "off, the old path")
    }

    /** The review of 46658159: Stop and a resend at once — the old run's cleanup never lets go of the new run's claims. */
    @Test
    fun whatAPlansAppHadBegunOnIsMarkedAtOnce() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-taken", "claude-code", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = true
            override fun turn(request: TurnRequest) = flow { emit(BackendEvent.Taken()); delay(60_000) }
        }
        val start = AiSession("s-taken-" + UUID.randomUUID(), turns = listOf(ChatTurn.user("Add three")))
        h.ai.session = start
        assertTrue(h.ai.respond(start, conn))
        withTimeout(10_000) { while (h.ai.files.loadSession(start.id)?.turns?.singleOrNull()?.taken != true) delay(20) }
        h.ai.stop()
        assertEquals(listOf(true), h.ai.session?.turns?.map { it.taken })
    }

    @Test
    fun aStoppedRunsCleanupNeverReleasesTheNextRunsClaims() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-again", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, studyAsCrew = true)) }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow<BackendEvent> { delay(60_000) }
        }
        val deck = "again-" + UUID.randomUUID().toString().take(8)
        val start = AiSession("s-$deck", turns = listOf(ChatTurn.user("Learn it.")), mode = AiSession.MODE_STUDY, deckId = deck, deckName = "Again")
        h.ai.session = start
        assertTrue(h.ai.respond(start, conn))
        delay(300)
        val first = h.ai.job
        h.ai.stop()
        assertTrue(h.ai.respond(start, conn))
        first?.join()
        delay(300)
        val blocked = h.ai.crews.board.take("check/$deck", StudyClaims.study(deck), wait = false)
        assertTrue(blocked != null && "#" in blocked, "the new run still holds its claims: $blocked")
        val second = h.ai.job
        h.ai.stop()
        second?.join()
        assertEquals(null, h.ai.crews.board.take("check/$deck", StudyClaims.study(deck), wait = false), "and lets them go as it ends")
    }
}

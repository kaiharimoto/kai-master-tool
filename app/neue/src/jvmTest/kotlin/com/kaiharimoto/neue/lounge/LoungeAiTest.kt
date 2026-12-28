package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.match.AgentPlayer
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.net.Wire
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.putJsonArray
import java.io.File
import java.nio.file.Files
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * Ai at a Lounge room's table (`docs/LOUNGE.md`, L5), through the real driver: a person seats Ai with one of their decks,
 * both throw the opening dice, and Ai — a scripted player here, answering its cues through the very table tools a model
 * gets — takes its turn and hands it back, while the person's moves are theirs alone. Ai's spend is counted.
 */
class LoungeAiTest {
    private val dir = Files.createTempDirectory("lounge-ai").toFile()

    /** Ai's cues, answered as a player who always passes, goes first, and ends its turn. */
    private class Scripted : MatchPlayer {
        val kinds = mutableListOf<String>()

        override suspend fun cue(text: String, tools: ToolRunner): CueResult {
            val kind = text.lineSequence().first().substringAfterLast("· ").removeSuffix("]")
            kinds += kind
            failing.get()?.let { why ->
                switched.getAndSet(null)?.invoke()
                return CueResult(tokens = 5, failed = why)
            }
            val ops = when (kind) {
                "choose" -> listOf("go first")
                "play" -> listOf("end")
                "resolve" -> listOf("resolve")
                else -> listOf("pass")
            }
            tools.run(Part.ToolUse("t${kinds.size}", "duel_act", buildJsonObject { putJsonArray("ops") { ops.forEach { add(it) } } }))
            return CueResult(tokens = 100)
        }
    }

    /** A room's conversation that answers with what it was handed: whose eyes, and the cue itself kept for the test. */
    private class Talker(val cues: MutableList<String>, private val gate: () -> CompletableDeferred<Unit>?) : LoungeTalker {
        override suspend fun ask(cue: String, tools: ToolRunner, saying: (String) -> Unit): Pair<String?, CueResult> {
            cues += cue
            failing.get()?.let { why ->
                switched.getAndSet(null)?.invoke()
                return null to CueResult(tokens = 5, failed = why)
            }
            // Held until the test lets it look: it answers with the table as it reads it then.
            gate()?.let { held ->
                held.await()
                return tools.run(Part.ToolUse("look", "duel_state", buildJsonObject {})).content to CueResult(tokens = 50)
            }
            val eyes = if ("as everyone sees it" in cue) "everyone's eyes" else "one seat's eyes"
            // Written a word at a time, as a model streams it.
            saying("Answered")
            delay(400)
            saying("Answered with")
            delay(400)
            return "Answered with $eyes." to CueResult(tokens = 50)
        }
    }

    /** A model whose first answer calls a tool and says what it spent, and whose next never comes. */
    private class Hanging(val asked: () -> Unit) : ModelBackend {
        override val runsOwnLoop = false
        private var turns = 0

        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            if (++turns > 1) { asked(); awaitCancellation() }
            val call = Part.ToolUse("look", "duel_state", buildJsonObject {})
            emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call), 0L), Usage(input = 700, output = 70)))
        }
    }

    private class Players(dir: File) : LoungeAiPlayers {
        val spending = LoungeSpending(dir)
        val spent: Long get() = spending.now()!!.tokens
        /** Second requests, which nobody answers. */
        var waiting = 0

        private fun hanging() = AgentPlayer(
            LoungeMeter(Hanging { waiting++ }, spending), "s".repeat(400), emptyList(), "", "", 4, 0, { 0L }, AiSession(id = "s", title = "", createdAt = 0, updatedAt = 0),
        )

        val cues = mutableListOf<String>()
        val talkers = mutableListOf<String?>()
        val made = mutableListOf<Scripted>()
        var released = 0
        override val name = "Ai"
        override var rules = MatchRules(paceMs = 0, turnCap = Int.MAX_VALUE)
        /** Ai answers one request of a cue or a question, and nothing after it. */
        var hangs = false
        /** No session can be begun. */
        var cannot = false
        var gate: CompletableDeferred<Unit>? = null
        override fun cardText(name: String): String? = null
        /** Ai is on on kai's computer, and why it cannot play all the same. */
        @Volatile var on = true
        @Volatile var why: String? = null
        override fun unavailable(): String? = why
        val libraries = mutableListOf<String?>()
        val strengths = mutableListOf<String>()
        override fun player(seat: Int, seatName: String, deckName: String, against: String?, library: String?, strength: String): MatchPlayer =
            if (cannot) error("no key for example.com") else if (hangs) hanging() else Scripted().also { made += it; libraries += library; strengths += strength }
        override fun release(player: MatchPlayer) { released++ }
        override fun talker(roomName: String, seatName: String?, strength: String): LoungeTalker = when {
            cannot -> error("no key for example.com")
            hangs -> object : LoungeTalker {
                private val agent = hanging()
                override suspend fun ask(cue: String, tools: ToolRunner, saying: (String) -> Unit): Pair<String?, CueResult> = null to agent.cue(cue, tools)
            }
            else -> Talker(cues) { gate }.also { talkers += seatName }
        }
        override fun release(talker: LoungeTalker) = Unit
    }

    /** Every line of a table's log that anybody was sent. */
    private val lines = java.util.concurrent.CopyOnWriteArrayList<String>()
    /** What a scripted player or conversation fails with, or null. */
    private companion object {
        val failing = java.util.concurrent.atomic.AtomicReference<String?>(null)
        /** What kai does in the settings while they think, by which they fail. */
        val switched = java.util.concurrent.atomic.AtomicReference<(() -> Unit)?>(null)
    }
    private val players = Players(dir)
    private val told = java.util.concurrent.CopyOnWriteArrayList<String>()
    private val host = LoungeHost(dir, catalog = { DuelCatalog.NONE }, tell = { told += it }, ai = { players.takeIf { it.on } })

    /** A member's side, in-process: what they hear, queued. */
    private inner class Member {
        val heard = LinkedBlockingQueue<LoungeWire>()
        /** Ai's answers as they were being written, as this member was sent them. */
        val streamed = java.util.concurrent.CopyOnWriteArrayList<String>()
        val session: LoungeHost.Session = main { host.open(out = { w -> ((w as? LoungeWire.Table)?.wire as? Wire.Update)?.lines?.forEach { lines += it.text }; (w as? LoungeWire.Talk)?.streaming?.let(streamed::add); heard.add(w) }) }
        fun say(w: LoungeWire) = main { session.hear(w) }
    }

    private fun <T> main(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    private fun deck(card: Int) = "#main\n" + List(40) { card }.joinToString("\n") + "\n#extra\n!side\n"

    /** The table as [m] was last sent it, once [where] holds; fails after ten seconds. */
    private fun Member.table(where: (DuelState) -> Boolean): DuelState {
        val until = System.currentTimeMillis() + 10_000
        while (System.currentTimeMillis() < until) {
            val w = heard.poll(200, TimeUnit.MILLISECONDS) ?: continue
            val u = ((w as? LoungeWire.Table)?.wire as? Wire.Update) ?: continue
            val s = DuelMirror.state(u.view)
            if (where(s)) return s
        }
        fail("the table never came to that")
    }

    private fun eventually(what: () -> Boolean) {
        val until = System.currentTimeMillis() + 10_000
        while (!main(what)) {
            if (System.currentTimeMillis() > until) fail("it never came to be")
            Thread.sleep(50)
        }
    }

    private inline fun <reified T : LoungeWire> Member.next(): T {
        val until = System.currentTimeMillis() + 10_000
        while (System.currentTimeMillis() < until) {
            val w = heard.poll(200, TimeUnit.MILLISECONDS) ?: continue
            if (w is T) return w
        }
        fail("no ${T::class.simpleName} came")
    }

    @Test
    fun aiTakesItsSeatPlaysItsTurnAndHandsItBack() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member()
        ash.say(LoungeWire.Hi(nick = "Ash"))
        ash.next<LoungeWire.Welcome>()
        ash.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        // Ai sits only where kai allows it.
        ash.say(LoungeWire.AiSeat(1, deck = "nothing"))
        assertTrue(ash.next<LoungeWire.Refused>().reason.contains("kai"))
        kai.say(LoungeWire.RoomSet(room, ai = true))
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
        val ashDeck = ash.next<LoungeWire.Deck>().id
        // A friend cannot claim one of kai's library decks: the id is kai's to give.
        ash.say(LoungeWire.DeckSave(null, "For Ai", deck(2002), library = "kais-deck"))
        val aiDeck = ash.next<LoungeWire.Deck>().id
        kai.say(LoungeWire.RoomSet(room, aiStrength = DuelPrefs.MAX))
        ash.say(LoungeWire.AiSeat(1, deck = aiDeck))
        assertEquals(true, main { host.lounge.room(room)!!.seats[1].ai })
        ash.say(LoungeWire.Sit(0))
        ash.say(LoungeWire.Ready(ashDeck))
        // The duel is dealt with Ai's deck at its seat, and Ai throws its own dice; Ash throws hers.
        ash.table { it.opening != null }
        var seq = 0
        var s = ash.table { it.opening?.dice?.get(1)?.isNotEmpty() == true }
        while (s.opening?.decided != true) {
            if (s.opening?.dice?.get(0).isNullOrEmpty() || s.opening?.tied == true) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(0)))))
            // Ash, winning, lets Ai go first; Ai, winning, goes first by its own choice.
            if (s.opening?.winner == 0) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.GoFirst(0, first = false)))))
            s = ash.table { it.opening?.decided == true || it.opening?.winner != null || it.opening?.tied == true }
        }
        // Ai plays turn 1 and ends it: Ash's turn 2 comes to her without her lifting a finger.
        val handedBack = ash.table { it.turn == 2 && it.active == 0 }
        // A friend's deck is played blind, at the room's strength.
        assertEquals(listOf<String?>(null), players.libraries)
        assertEquals(listOf(DuelPrefs.MAX), players.strengths)
        assertEquals(0, handedBack.active)
        assertTrue("play" in players.made.single().kinds, players.made.single().kinds.toString())
        eventually { "play" in players.made.single().kinds }
        // Ash's move is hers; Ai waits on it.
        val cues = players.made.single().kinds.size
        Thread.sleep(500)
        assertEquals(cues, players.made.single().kinds.size)
        // The duel ended, Ai's player is let go.
        ash.say(LoungeWire.End)
        eventually { players.released == 1 }
    }

    /** The room's conversation as [m] was last sent it, once it has [n] entries. */
    private fun Member.talk(n: Int): LoungeWire.Talk {
        val until = System.currentTimeMillis() + 10_000
        var last: LoungeWire.Talk? = null
        while (System.currentTimeMillis() < until) {
            val w = heard.poll(200, TimeUnit.MILLISECONDS) ?: continue
            if (w is LoungeWire.Talk) { last = w; if (w.entries.size >= n && !w.thinking) return w }
        }
        fail("the conversation never had $n entries: ${last?.entries}")
    }

    @Test
    fun theRoomAsksAiTogetherOrOnePlayerAsksAlone() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member().also { it.say(LoungeWire.Hi(nick = "Ash")); it.next<LoungeWire.Welcome>() }
        val mira = Member().also { it.say(LoungeWire.Hi(nick = "Mira")); it.next<LoungeWire.Welcome>() }
        val kim = Member().also { it.say(LoungeWire.Hi(nick = "Kim")); it.next<LoungeWire.Welcome>() }
        ash.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        mira.say(LoungeWire.Enter(room))
        kim.say(LoungeWire.Enter(room))
        // Not until kai allows it.
        ash.say(LoungeWire.AskAi("Is Ash Blossom a hand trap?"))
        assertTrue(ash.next<LoungeWire.Refused>().reason.contains("kai"))
        kai.say(LoungeWire.RoomSet(room, ai = true))
        ash.say(LoungeWire.Sit(0))
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
        ash.say(LoungeWire.Ready(ash.next<LoungeWire.Deck>().id))
        mira.say(LoungeWire.Sit(1))
        mira.say(LoungeWire.DeckSave(null, "Mira's", deck(2002)))
        mira.say(LoungeWire.Ready(mira.next<LoungeWire.Deck>().id))
        ash.table { it.seats.all { s -> s.hand.isNotEmpty() || s.deck.isNotEmpty() } }

        // Asked for the room: everyone reads the question and the answer, and Ai saw only what is face-up.
        ash.say(LoungeWire.AskAi("What is on the field?"))
        val public = mira.talk(2)
        assertEquals(listOf("Ash", "Ai"), public.entries.map { it.who })
        assertEquals("Answered with everyone's eyes.", public.entries[1].text)
        // The room read the answer as it was written, before it was whole.
        assertTrue(mira.streamed.any { it.startsWith("Answered") }, mira.streamed.toString())
        assertTrue(public.streaming == null)
        assertTrue(public.entries.all { it.to == null })
        assertTrue(kim.talk(2).entries.size == 2)
        val publicCue = players.cues.single()
        // A card is named "#1001" with no catalog; a face-down one is a random veil ("[?123100145]") whose digits may hold
        // any run, so the bare digits prove nothing either way.
        assertTrue("#1001" !in publicCue && "#2002" !in publicCue, publicCue)

        // Asked privately from a seat: answered with that seat's eyes, to Mira alone.
        val kimBefore = kim.streamed.size
        val miraBefore = mira.streamed.size
        mira.say(LoungeWire.AskAi("What should I keep?", private = true))
        val mine = mira.talk(4)
        assertEquals(mira.session.member, mine.entries.last().to)
        // A private answer is written live to its asker alone.
        assertTrue(mira.streamed.size > miraBefore)
        assertEquals(kimBefore, kim.streamed.size)
        assertEquals("Answered with one seat's eyes.", mine.entries.last().text)
        // Ash's latest view of the room's conversation still has only the room's two lines.
        Thread.sleep(300)
        assertTrue(players.talkers.contains("Mira"))
        ash.say(LoungeWire.AskAi("And now?"))
        assertTrue(ash.talk(4).entries.none { it.to != null })

        // Whoever has no seat has nothing to be told alone, and what they meant so is not made the room's to hear.
        kim.say(LoungeWire.AskAi("Between us?", private = true))
        assertTrue(kim.next<LoungeWire.Refused>().reason.contains("Only a player at the table"))
        kim.say(LoungeWire.AskAi("Who is winning?"))
        assertTrue(kim.talk(6).entries.none { it.to != null })
    }

    @Test
    fun aiPlaysKaisLibraryDeckWithWhatItKnowsOfIt() {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member().also { it.say(LoungeWire.Hi(nick = "Ash")); it.next<LoungeWire.Welcome>() }
        kai.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        kai.say(LoungeWire.RoomSet(room, ai = true))
        // kai's Bring a deck: the library's id rides with it, and stays when the deck is saved again here.
        kai.say(LoungeWire.DeckSave(null, "Labrynth", deck(3003), library = "lib-7"))
        val kaiDeck = kai.next<LoungeWire.Deck>().id
        kai.say(LoungeWire.DeckSave(kaiDeck, "Labrynth", deck(3003)))
        kai.next<LoungeWire.Deck>()
        kai.say(LoungeWire.AiSeat(1, deck = kaiDeck))
        assertEquals(true, main { host.lounge.room(room)!!.seats[1].ai }, kai.heard.filterIsInstance<LoungeWire.Refused>().toString())
        ash.say(LoungeWire.Enter(room))
        ash.say(LoungeWire.Sit(0))
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
        ash.say(LoungeWire.Ready(ash.next<LoungeWire.Deck>().id))
        // The opening: Ai throws by itself; Ash throws, and lets Ai go first when she wins.
        var seq = 0
        var st = ash.table { it.opening?.dice?.get(1)?.isNotEmpty() == true }
        while (st.opening?.decided != true) {
            if (st.opening?.dice?.get(0).isNullOrEmpty() || st.opening?.tied == true) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(0)))))
            if (st.opening?.winner == 0) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.GoFirst(0, first = false)))))
            st = ash.table { it.opening?.decided == true || it.opening?.winner != null || it.opening?.tied == true }
        }
        eventually { players.libraries.isNotEmpty() }
        assertEquals(listOf<String?>("lib-7"), players.libraries)
        assertEquals(listOf(DuelPrefs.STRONG), players.strengths)
    }

    /** A room with Ai at its second seat and Ash at the first, their duel dealt; Ai's first cue is under way. */
    private fun aiCued(): Member = aiSeated().also {
        eventually { players.made.singleOrNull()?.kinds?.isNotEmpty() == true || players.waiting > 0 }
    }

    private fun aiSeated(): Member {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val ash = Member().also { it.say(LoungeWire.Hi(nick = "Ash")); it.next<LoungeWire.Welcome>() }
        ash.say(LoungeWire.Create("Den"))
        kai.say(LoungeWire.RoomSet(main { host.lounge.rooms.single().id }, ai = true))
        ash.say(LoungeWire.DeckSave(null, "Ash's", deck(1001)))
        val mine = ash.next<LoungeWire.Deck>().id
        ash.say(LoungeWire.AiSeat(1, deck = mine))
        ash.say(LoungeWire.Sit(0))
        ash.say(LoungeWire.Ready(mine))
        var seq = 0
        var o = ash.table { it.opening?.dice?.get(1)?.isNotEmpty() == true }.opening
        while (o != null && !o.decided) {
            if (o.dice[0].isEmpty() || o.tied) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.OpeningRoll(0)))))
            if (o.winner == 0) ash.say(LoungeWire.Table(Wire.Intent(++seq, listOf(DuelAction.GoFirst(0, first = false)))))
            // Ai's own win asks it, and it is cued by that.
            if (o.winner == 1) break
            o = ash.table { it.opening?.decided == true || it.opening?.winner != null || it.opening?.tied == true }.opening
        }
        return ash
    }

    @Test
    fun aCueThatRunsOutOfTimeCountsWhatItSpent() {
        players.hangs = true
        players.rules = players.rules.copy(cueMillis = 500, failures = 1)
        aiCued()
        // The request answered, and the one that was not, by its size.
        eventually { written() > 770 }
    }

    @Test
    fun aCueLetGoOfWithItsDuelCountsWhatItSpent() {
        players.hangs = true
        val ash = aiCued()
        assertEquals(770, main { written() }, "the one answered")
        assertTrue(main { players.spent } > 770, "and what is under way counts too")
        ash.say(LoungeWire.End)
        eventually { written() > 770 }
    }

    @Test
    fun aQuestionThatRunsOutOfTimeCountsWhatItSpent() {
        players.hangs = true
        players.rules = players.rules.copy(cueMillis = 500)
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        kai.say(LoungeWire.Create("Den"))
        kai.say(LoungeWire.RoomSet(main { host.lounge.rooms.single().id }, ai = true))
        kai.say(LoungeWire.AskAi("Who goes first?"))
        assertTrue(kai.talk(2).entries.last().text.contains("no answer in time"))
        assertTrue(main { written() } > 770)
    }

    /** Both throw, whoever wins goes first, and the hands are dealt; [seq] numbers their moves. */
    private fun opened(first: Member, second: Member, seq: IntArray): DuelState {
        val at = listOf(first, second)
        var s = first.table { it.opening != null }
        while (s.opening?.decided != true) {
            val o = s.opening!!
            val winner = o.winner
            if (winner != null) at[winner].say(LoungeWire.Table(Wire.Intent(++seq[0], listOf(DuelAction.GoFirst(winner, first = true)))))
            else at.forEachIndexed { i, m -> if (o.tied || o.dice[i].isEmpty()) m.say(LoungeWire.Table(Wire.Intent(++seq[0], listOf(DuelAction.OpeningRoll(i))))) }
            s = first.table { it.opening?.decided == true || (it.opening?.winner != null && winner == null) || it.opening?.tied == true }
        }
        return s
    }

    /** Ash and Mira's duel, opened, and Mira's own question to Ai held before it looks at the table. */
    private fun miraAsks(gate: CompletableDeferred<Unit>): Triple<Member, Member, Member> {
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        val (ash, mira, kim) = listOf("Ash", "Mira", "Kim").map { nick ->
            Member().also { it.say(LoungeWire.Hi(nick = nick)); it.next<LoungeWire.Welcome>() }
        }
        ash.say(LoungeWire.Create("Den"))
        val room = main { host.lounge.rooms.single().id }
        mira.say(LoungeWire.Enter(room))
        kim.say(LoungeWire.Enter(room))
        kai.say(LoungeWire.RoomSet(room, ai = true))
        deals(ash, mira, 1001, 2002)
        opened(ash, mira, intArrayOf(0))
        players.gate = gate
        mira.say(LoungeWire.AskAi("What do I hold?", private = true))
        eventually { players.cues.size == 1 }
        assertTrue("#2002" in players.cues.single(), "asked with her own seat's eyes")
        return Triple(ash, mira, kim)
    }

    private fun deals(first: Member, second: Member, one: Int, two: Int) {
        listOf(first to one, second to two).forEachIndexed { i, (m, card) ->
            m.say(LoungeWire.Sit(i))
            m.say(LoungeWire.DeckSave(null, "Deck $card", deck(card)))
            m.say(LoungeWire.Ready(m.next<LoungeWire.Deck>().id))
        }
    }

    @Test
    fun aPrivateAnswerSeesByTheSeatWhileItsAskerHoldsIt() {
        val gate = CompletableDeferred<Unit>()
        val (_, mira, _) = miraAsks(gate)
        gate.complete(Unit)
        assertTrue("#2002" in mira.talk(2).entries.last().text, "her own hand")
    }

    @Test
    fun aPrivateAnswerSeesWhatEveryoneDoesOnceTheSeatIsLeft() {
        val gate = CompletableDeferred<Unit>()
        val (_, mira, _) = miraAsks(gate)
        mira.say(LoungeWire.Stand)
        gate.complete(Unit)
        val answer = mira.talk(2).entries.last().text
        assertTrue("#2002" !in answer && "#1001" !in answer, answer)
    }

    @Test
    fun aPrivateAnswerSeesWhatEveryoneDoesInAnotherDuelThanItsOwn() {
        // The next player at her seat.
        val gate = CompletableDeferred<Unit>()
        val (ash, mira, kim) = miraAsks(gate)
        mira.say(LoungeWire.End)
        mira.say(LoungeWire.Stand)
        ash.heard.clear()
        deals(ash, kim, 1001, 3003)
        opened(ash, kim, intArrayOf(100))
        gate.complete(Unit)
        val answer = mira.talk(2).entries.last().text
        assertTrue("#3003" !in answer && "#1001" !in answer, answer)
    }

    @Test
    fun aPrivateAnswerSeesWhatEveryoneDoesInTheNextDuelAtTheSameSeat() {
        val gate = CompletableDeferred<Unit>()
        val (ash, mira, _) = miraAsks(gate)
        mira.say(LoungeWire.End)
        ash.heard.clear()
        mira.heard.clear()
        deals(ash, mira, 1001, 3003)
        opened(ash, mira, intArrayOf(100))
        gate.complete(Unit)
        val answer = mira.talk(2).entries.last().text
        assertTrue("#3003" !in answer && "#1001" !in answer, answer)
    }

    /**
     * Turned off, or its connection taken away, while Ai thinks at a table (B1335): whoever sits across is told why it stopped,
     * nothing more is asked, and the duel stands: Ai's seat has not lost it.
     */
    private fun toldWhy(failed: String, said: String, does: () -> Unit) {
        players.rules = players.rules.copy(failures = 1)
        failing.set(failed)
        switched.set(does)
        try {
            aiCued()
            eventually { lines.any { "Ai stops here: $said" in it } }
            Thread.sleep(300)
            assertEquals(1, main { players.made.sumOf { it.kinds.size } }, "nothing more is asked")
            assertTrue(lines.none { "concedes" in it || "failed" in it }, lines.toString())
            assertEquals(1, lines.distinct().count { "Ai stops here" in it }, "said once")
        } finally {
            failing.set(null)
            switched.set(null)
        }
    }

    @Test
    fun aFriendIsToldThatAiWasTurnedOff() = toldWhy(HeldBackend.AI_OFF, "Ai is off on kai's computer") { players.on = false }

    @Test
    fun aFriendIsToldThatAisConnectionIsGone() =
        toldWhy(HeldBackend.REMOVED, "kai has no Ai connection set up") { players.why = "kai has no Ai connection set up" }

    /** Its connection taken away while kai has another: Ai's seat goes on with that one, from the table as it is. */
    @Test
    fun aiGoesOnWithTheConnectionKaiHasNow() {
        players.rules = players.rules.copy(failures = 1)
        failing.set(HeldBackend.REMOVED)
        switched.set { failing.set(null) }
        try {
            // Its second player may be there before anybody has looked for the first.
            val ash = aiSeated()
            eventually { players.made.size == 2 && players.made[1].kinds.isNotEmpty() }
            assertEquals(1, players.released)
            assertTrue(lines.none { "concedes" in it || "failed" in it || "Ai stops" in it }, lines.toString())
            // Cut off in the middle of its words.
            failing.set("${HeldBackend.REMOVED} What it cost is not known.")
            ash.say(LoungeWire.AskAi("One?"))
            assertEquals("(No answer: the connection it ran on was removed.)", ash.talk(2).entries.last().text)
            failing.set(null)
            ash.say(LoungeWire.AskAi("Two?"))
            assertTrue(ash.talk(4).entries.last().text.startsWith("Answered"))
            assertEquals(2, players.talkers.size, "asked anew, not of the one let go")
        } finally {
            failing.set(null)
            switched.set(null)
        }
    }

    /** What a provider says of a failure may hold all it was sent: a room is told in words of the app's own. */
    @Test
    fun aFailureIsToldInWordsOfOurOwn() {
        failing.set("bad request: a hand nobody else may see")
        players.rules = players.rules.copy(failures = 1)
        try {
            val ash = aiCued()
            val conceded = ash.table { it.conceded == 1 }
            assertEquals(1, conceded.conceded)
            ash.say(LoungeWire.AskAi("Why?"))
            assertEquals("(No answer: the provider could not answer.)", ash.talk(2).entries.last().text)
            assertTrue(lines.any { "failed 1 times in a row (the provider could not answer)" in it }, lines.toString())
            assertTrue(lines.none { "bad request" in it }, lines.toString())
        } finally {
            failing.set(null)
        }
    }

    /** What the day's file says is spent. */
    private fun written(): Long = Regex("\"tokens\":(\\d+)").find(File(dir, "ai-spend.json").takeIf { it.isFile }?.readText().orEmpty())?.groupValues?.get(1)?.toLong() ?: 0L

    @Test
    fun aSessionThatCannotBeBegunIsSaidSoAndOnlyKaiIsToldWhy() {
        players.cannot = true
        aiSeated()
        eventually { lines.any { it.contains("Ai stopped: its connection cannot be used now.") } }
        eventually { told.isNotEmpty() }
        assertEquals("Ai could not play in the Lounge: no key for example.com", told.first())
        val kai = Member()
        main { host.hostJoin(kai.session, "kai") }
        kai.say(LoungeWire.Enter(main { host.lounge.rooms.single().id }))
        kai.say(LoungeWire.AskAi("Why?"))
        assertEquals("(No answer: its connection cannot be used now.)", kai.talk(2).entries.last().text)
        assertEquals("Ai could not answer in the Lounge: no key for example.com", told.last())
        assertTrue(lines.none { "example.com" in it })
    }
}

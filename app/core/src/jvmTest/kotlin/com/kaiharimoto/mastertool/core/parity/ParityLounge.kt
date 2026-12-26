package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.lounge.AiSpend
import com.kaiharimoto.mastertool.core.duel.lounge.Lockouts
import com.kaiharimoto.mastertool.core.duel.lounge.Lounge
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAddress
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeAsk
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeCodec
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeDecks
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeMatch
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeResult
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeRules
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeSessions
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeTalk
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.duel.lounge.DeckInfo
import com.kaiharimoto.mastertool.core.duel.lounge.MatchScore
import com.kaiharimoto.mastertool.core.duel.lounge.PasscodeGate
import com.kaiharimoto.mastertool.core.duel.lounge.RoomAiMemo
import com.kaiharimoto.mastertool.core.duel.lounge.RoomAiTurn
import com.kaiharimoto.mastertool.core.duel.lounge.RoomTable
import com.kaiharimoto.mastertool.core.duel.lounge.TalkEntry
import com.kaiharimoto.mastertool.core.duel.lounge.TunnelToken
import com.kaiharimoto.mastertool.core.duel.lounge.Viewer
import com.kaiharimoto.mastertool.core.duel.match.CueKind
import com.kaiharimoto.mastertool.core.duel.net.Windows
import com.kaiharimoto.mastertool.core.duel.net.Wire
import com.kaiharimoto.mastertool.core.duel.net.WireCodec
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.ydk.YdkCodec
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.mastertool.core.ydk.YdkeCodec
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.3b, the Lounge (docs/rust/REMAINING.md): who is here and what the rules let them change, the messages between a
 * browser and the door, who may try a passcode, and one room's table with the Ai that may sit at it and the one that is
 * asked. Everyone in it is made up, and every address is one kept for examples.
 */
internal object ParityLounge {
    fun lanes(): List<ParityLane> = listOf(rules(), wire(), gate(), table())

    private val T = ParityTables
    private val W = ParityDuelText
    private val A = ParityDuelAi
    private val N = ParityDuelNet

    private fun number(n: Int?): JsonElement = n?.let { JsonPrimitive(it) } ?: JsonNull
    private fun truth(b: Boolean?): JsonElement = b?.let { JsonPrimitive(it) } ?: JsonNull
    private fun list(vararg e: JsonElement): JsonArray = JsonArray(e.toList())
    private fun word(t: String?): JsonElement = W.text(t)

    private data class Ids(val main: List<Int>, val extra: List<Int> = emptyList(), val side: List<Int> = emptyList()) {
        val deck: Deck get() = Deck(main.map(::CardId), extra.map(::CardId), side.map(::CardId))
    }

    private fun plus(a: JsonArray, vararg b: JsonElement): JsonArray = JsonArray(a.toList() + b)

    // ---- lounge-rules -----------------------------------------------------------------------------------------------

    private val scoreJson = Json { encodeDefaults = false }
    private fun score(m: MatchScore?): JsonElement = m?.let { JsonPrimitive(scoreJson.encodeToString(MatchScore.serializer(), it)) } ?: JsonNull
    private fun lounge(l: Lounge): String = scoreJson.encodeToString(Lounge.serializer(), l)

    private fun asked(a: LoungeAsk): JsonArray = when (a) {
        is LoungeAsk.Join -> list(word("join"), word(a.id), word(a.nick), truth(a.host))
        is LoungeAsk.Drop -> list(word("drop"), word(a.id), JsonPrimitive(a.now))
        is LoungeAsk.Leave -> list(word("leave"), word(a.id))
        is LoungeAsk.Create -> list(word("create"), word(a.by), word(a.roomId), word(a.name))
        is LoungeAsk.Enter -> list(word("enter"), word(a.by), word(a.room))
        is LoungeAsk.Sit -> list(word("sit"), word(a.by), JsonPrimitive(a.seat), JsonPrimitive(a.now), word(a.room))
        is LoungeAsk.Stand -> list(word("stand"), word(a.by))
        is LoungeAsk.Ready -> list(word("ready"), word(a.by), word(a.deck), word(a.deckName))
        is LoungeAsk.AskSwap -> list(word("ask-swap"), word(a.by))
        is LoungeAsk.AnswerSwap -> list(word("answer-swap"), word(a.by), truth(a.yes))
        is LoungeAsk.SeatAi -> list(word("seat-ai"), word(a.by), JsonPrimitive(a.seat), truth(a.on), word(a.deck), word(a.deckName))
        is LoungeAsk.SetRoom -> list(word("set-room"), word(a.by), word(a.room), truth(a.ai), truth(a.publicOnly), number(a.bestOf), truth(a.legalOnly), word(a.aiStrength))
        is LoungeAsk.Match -> list(word("match"), word(a.room), score(a.match))
        is LoungeAsk.Sided -> list(word("sided"), word(a.by), truth(a.first))
        is LoungeAsk.AiSided -> list(word("ai-sided"), word(a.room))
        is LoungeAsk.Close -> list(word("close"), word(a.by), word(a.room))
        is LoungeAsk.Kick -> list(word("kick"), word(a.by), word(a.who))
        is LoungeAsk.Playing -> list(word("playing"), word(a.room), truth(a.on))
        is LoungeAsk.Tick -> list(word("tick"), JsonPrimitive(a.now))
    }

    /** A Lounge changed by [asks] in turn, whole where [whole]: each answer the Lounge after it, or why not. */
    private fun changed(name: String, start: String, asks: List<LoungeAsk>, whole: Boolean): ParityCase {
        var l = scoreJson.decodeFromString(Lounge.serializer(), start)
        val answers = asks.map { a ->
            val said = when (val r = LoungeRules.apply(l, a)) {
                is LoungeResult.No -> buildJsonObject { put("no", r.why) }
                is LoungeResult.Ok -> { l = r.lounge; JsonPrimitive(lounge(l).let { if (whole) it else N.sha(it).take(16) }) }
            }
            val rooms = l.rooms.joinToString(" ") { "${it.id}:${it.canStart}:${it.siding}:${it.seated("m1")}:${it.barred("m1")}:${it.open("m1")}" }
            val seats = (listOf("host", "m1", "m2", "m3")).joinToString(" ") { m -> "${l.seatOf(m)?.let { (r, i) -> "${r.id}/$i" }}" }
            list(said, word("$rooms $seats ${l.member("m2")?.nick} ${l.room(null)?.id} ${l.room("r1")?.name} ${l.room("r1")?.leaving("m1")} ${l.room("r1")?.absent("m1")?.let { (i, why) -> "$i $why" }}"))
        }
        return ParityCase(name, buildJsonObject { put("op", "asks"); put("lounge", start); put("whole", whole); put("asks", JsonArray(asks.map(::asked))) }, JsonArray(answers))
    }

    private fun walk(r: SplitMix, n: Int): List<LoungeAsk> {
        fun <X> pick(vararg xs: X): X = xs[r.below(xs.size)]
        fun who() = pick("host", "m1", "m1", "m2", "m2", "m3", "m3", "nobody")
        fun room() = pick("r1", "r1", "r1", "r2", "r9")
        fun flag(): Boolean? = pick(null, null, true, false)
        var now = 1_000L
        val start = listOf(LoungeAsk.Join("host", "Host", true), LoungeAsk.Join("m1", "One"), LoungeAsk.Join("m2", "Two"), LoungeAsk.Join("m3", "Three"), LoungeAsk.Create("host", "r1", "First"), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Enter("m2", "r1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Sit("m2", 1, 1L), LoungeAsk.SetRoom("host", "r1", ai = true, bestOf = 3))
        return start + List(n) {
            now += pick(0L, 10L, 60_000L, 200_000L)
            when (r.below(26)) {
                0 -> LoungeAsk.Join(who(), pick("One", "one ", "Four", "", "a@b"), r.below(6) == 0)
                1 -> LoungeAsk.Drop(who(), now)
                2 -> if (r.below(3) == 0) LoungeAsk.Leave(who()) else LoungeAsk.Join(who(), pick("Two", "Three", "Host"))
                3 -> LoungeAsk.Create(who(), pick("r2", "r2", "r1"), pick("Second", " a   b ", ""))
                4, 5 -> LoungeAsk.Enter(who(), pick("r1", "r1", "r1", "r2", null, "r9"))
                6, 7, 8 -> LoungeAsk.Sit(who(), pick(0, 1, 0, 1, 2, -1), now, pick(null, null, "r1", "r2", "r9"))
                9 -> LoungeAsk.Stand(who())
                10, 11 -> LoungeAsk.Ready(who(), "d${r.below(3)}", "A deck")
                12, 13 -> LoungeAsk.AskSwap(who())
                14, 15 -> LoungeAsk.AnswerSwap(who(), r.below(3) > 0)
                16 -> LoungeAsk.SeatAi(who(), pick(0, 1, 0, 1, 5, -1), r.below(3) > 0, pick(null, "d1", "d1"), "Ai's")
                17, 18 -> LoungeAsk.SetRoom(who(), room(), flag(), flag(), pick(null, null, 1, 3, 2), flag(), pick(null, null, "max", "fast", "slow"))
                19 -> LoungeAsk.Match(room(), pick(null, MatchScore(3, listOf(1, 0), 1, siding = true, chooser = 1), MatchScore(3, listOf(2, 0), 2)))
                20 -> LoungeAsk.Sided(who(), flag())
                21 -> LoungeAsk.AiSided(room())
                22 -> if (r.below(3) == 0) LoungeAsk.Close(who(), room()) else LoungeAsk.Tick(now)
                23 -> if (r.below(3) == 0) LoungeAsk.Kick(who(), who()) else LoungeAsk.Playing(room(), false)
                24 -> LoungeAsk.Playing(room(), r.below(3) > 0)
                else -> LoungeAsk.Tick(now)
            }
        }
    }

    private val open = listOf(
        LoungeAsk.Join("host", "Host", true), LoungeAsk.Join("m1", "One"), LoungeAsk.Join("m2", "Two"), LoungeAsk.Join("m3", "Three"),
        LoungeAsk.Create("m1", "r1", "First"), LoungeAsk.Enter("m2", "r1"), LoungeAsk.Enter("m3", "r1"),
    )
    private val seated = open + listOf(LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Sit("m2", 1, 1L))
    private val dealt = seated + listOf(LoungeAsk.Ready("m1", "d1", "One's"), LoungeAsk.Ready("m2", "d2", "Two's"), LoungeAsk.Playing("r1", true))
    private val siding = MatchScore(3, listOf(1, 0), 1, siding = true, chooser = 1)

    private val stories: List<Pair<String, List<LoungeAsk>>> = listOf(
        "people come and go" to open + listOf(LoungeAsk.Join("m4", "one"), LoungeAsk.Join("m1", "ONE"), LoungeAsk.Join("m2", "One"), LoungeAsk.Drop("m1", 5L), LoungeAsk.Join("m1", "Won"), LoungeAsk.Drop("m9", 5L), LoungeAsk.Leave("m9"), LoungeAsk.Leave("m1"), LoungeAsk.Kick("m2", "m3"), LoungeAsk.Kick("host", "host"), LoungeAsk.Kick("host", "m3"), LoungeAsk.Kick("nobody", "m3"), LoungeAsk.Kick("host", "nobody")),
        "a full Lounge" to (0..17).map { LoungeAsk.Join("p$it", "Person $it") } + LoungeAsk.Join("p3", "Person Three") + (0..9).map { LoungeAsk.Create("p1", "r$it", "Room $it") } + LoungeAsk.Create("p1", "r0", "x"),
        "rooms made" to open + listOf(LoungeAsk.Create("m1", "r1", "Again"), LoungeAsk.Create("m1", "r2", ""), LoungeAsk.Create("m1", "r2", "x".repeat(31)), LoungeAsk.Create("m1", "r2", " x\t\t" + "y".repeat(28) + "  "), LoungeAsk.Create("nobody", "r3", "x"), LoungeAsk.Enter("m1", "r9"), LoungeAsk.Enter("nobody", "r1"), LoungeAsk.Enter("m1", "r2"), LoungeAsk.Enter("m1", null), LoungeAsk.Close("m2", "r1"), LoungeAsk.Close("m1", "r9"), LoungeAsk.Close("nobody", "r1"), LoungeAsk.Close("m1", "r1"), LoungeAsk.Close("host", "r2")),
        "a duel is not closed under its players" to dealt + listOf(LoungeAsk.Close("m1", "r1"), LoungeAsk.Close("host", "r1")),
        "sitting down" to seated + listOf(LoungeAsk.Sit("m3", 0, 1L), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Sit("m1", 2, 1L), LoungeAsk.Sit("m1", -1, 1L), LoungeAsk.Stand("m2"), LoungeAsk.Sit("m1", 1, 1L), LoungeAsk.Stand("m3"), LoungeAsk.Sit("nobody", 0, 1L), LoungeAsk.Enter("m1", null), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Ready("m1", "d", "n"), LoungeAsk.AskSwap("m1"), LoungeAsk.AnswerSwap("m1", true)),
        "a seat waits" to dealt + listOf(LoungeAsk.Drop("m1", 100L), LoungeAsk.Sit("m3", 0, 180_099L), LoungeAsk.Tick(180_099L), LoungeAsk.Sit("m3", 0, 180_100L), LoungeAsk.Drop("m2", 200L), LoungeAsk.Tick(180_199L), LoungeAsk.Join("m2", "Two"), LoungeAsk.Tick(180_200L), LoungeAsk.Drop("m2", 300L), LoungeAsk.Tick(180_300L), LoungeAsk.Join("m2", "Two"), LoungeAsk.Drop("m3", Long.MAX_VALUE), LoungeAsk.Leave("m1")),
        "a seat waits for someone gone" to dealt + listOf(LoungeAsk.Match("r1", siding), LoungeAsk.Playing("r1", false), LoungeAsk.Drop("m1", 100L), LoungeAsk.Sit("m3", 0, 200L)),
        "swapping" to seated + listOf(LoungeAsk.AskSwap("m1"), LoungeAsk.AnswerSwap("m1", true), LoungeAsk.AnswerSwap("m2", false), LoungeAsk.AnswerSwap("m2", true), LoungeAsk.AskSwap("m2"), LoungeAsk.AnswerSwap("m1", true), LoungeAsk.AskSwap("m2"), LoungeAsk.Drop("m2", 5L), LoungeAsk.AskSwap("m1"), LoungeAsk.AskSwap("m1"), LoungeAsk.AskSwap("m3"), LoungeAsk.Sit("m2", 0, 5L), LoungeAsk.AskSwap("m1"), LoungeAsk.Stand("m1")),
        "a swap asked by someone who goes" to seated + listOf(LoungeAsk.AskSwap("m1"), LoungeAsk.Enter("m1", null), LoungeAsk.AskSwap("m2"), LoungeAsk.Sit("m3", 0, 1L), LoungeAsk.AskSwap("m3"), LoungeAsk.Leave("m3")),
        "swapping in a duel" to dealt + listOf(LoungeAsk.Sit("m1", 1, 1L), LoungeAsk.Ready("m1", "d3", "x"), LoungeAsk.AskSwap("m1"), LoungeAsk.AnswerSwap("m2", true), LoungeAsk.Stand("m1"), LoungeAsk.AskSwap("m2"), LoungeAsk.Sit("m2", 1, 1L), LoungeAsk.Playing("r1", false)),
        "Ai sits" to open + listOf(LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.SeatAi("m1", 1, true, "d1", "Ai's"), LoungeAsk.SetRoom("m1", "r1", ai = true), LoungeAsk.SetRoom("host", "r1", ai = true), LoungeAsk.SeatAi("m1", 1, true, null), LoungeAsk.SeatAi("m1", 0, true, "d1"), LoungeAsk.SeatAi("m1", 7, true, "d1"), LoungeAsk.SeatAi("host", 1, true, "d1"), LoungeAsk.SeatAi("m1", 1, false), LoungeAsk.SeatAi("m1", 1, true, "d1", "Ai's"), LoungeAsk.Sit("m2", 1, 1L), LoungeAsk.AskSwap("m1"), LoungeAsk.SeatAi("m1", 1, false), LoungeAsk.Ready("m1", "d2", "One's"), LoungeAsk.Playing("r1", true), LoungeAsk.SeatAi("m1", 0, false), LoungeAsk.SeatAi("m1", 0, true, "d1"), LoungeAsk.Playing("r1", false), LoungeAsk.SeatAi("m1", 0, true, "d1"), LoungeAsk.SetRoom("host", "r1", publicOnly = true), LoungeAsk.SetRoom("host", "r1", ai = false)),
        "a room's settings" to seated + listOf(LoungeAsk.SetRoom("m1", "r1", bestOf = 3), LoungeAsk.SetRoom("m2", "r1", bestOf = 1), LoungeAsk.SetRoom("m1", "r1", publicOnly = true), LoungeAsk.SetRoom("m1", "r1", legalOnly = true), LoungeAsk.SetRoom("m1", "r1", aiStrength = "max"), LoungeAsk.SetRoom("host", "r1", publicOnly = true, legalOnly = true, aiStrength = "max", bestOf = 1), LoungeAsk.SetRoom("host", "r1", aiStrength = "most"), LoungeAsk.SetRoom("host", "r1", bestOf = 2), LoungeAsk.SetRoom("host", "r9", bestOf = 1), LoungeAsk.SetRoom("nobody", "r1", bestOf = 1), LoungeAsk.Playing("r1", true), LoungeAsk.SetRoom("m1", "r1", bestOf = 3), LoungeAsk.SetRoom("m1", "r1", bestOf = 1), LoungeAsk.SetRoom("host", "r1", publicOnly = false)),
        "a match" to dealt + listOf(LoungeAsk.Sided("m1"), LoungeAsk.Match("r1", siding), LoungeAsk.Playing("r1", false), LoungeAsk.Ready("m1", "d3", "x"), LoungeAsk.SetRoom("host", "r1", bestOf = 3), LoungeAsk.Sided("m1", true), LoungeAsk.Sided("m2", false), LoungeAsk.Sided("m3", true), LoungeAsk.Playing("r1", true), LoungeAsk.Match("r1", MatchScore(3, listOf(2, 0), 2)), LoungeAsk.Playing("r1", false), LoungeAsk.Playing("r1", true), LoungeAsk.Match("r1", siding), LoungeAsk.Stand("m1"), LoungeAsk.Match("r9", null), LoungeAsk.Playing("r9", true), LoungeAsk.AiSided("r9")),
        "ready while the match is sided for" to seated + listOf(LoungeAsk.Ready("m1", "d1", "x"), LoungeAsk.Ready("m2", "d2", "y"), LoungeAsk.Match("r1", siding), LoungeAsk.Match("r1", null)),
        "a match given up by a swap" to dealt + listOf(LoungeAsk.Match("r1", siding), LoungeAsk.Playing("r1", false), LoungeAsk.AskSwap("m1"), LoungeAsk.AnswerSwap("m2", true)),
        "a duel left and watched" to dealt + listOf(LoungeAsk.Stand("m1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Enter("m1", null), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Drop("m1", 5L), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Leave("m1"), LoungeAsk.Join("m1", "One"), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Sit("m3", 0, 1L), LoungeAsk.Playing("r1", false), LoungeAsk.Stand("m3"), LoungeAsk.Sit("m1", 0, 1L)),
        "a duel left for the lobby" to dealt + listOf(LoungeAsk.Enter("m1", null), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Playing("r1", true), LoungeAsk.Sit("m1", 0, 1L)),
        "a duel left and only what is face-up seen" to dealt + listOf(LoungeAsk.SetRoom("host", "r1", publicOnly = true), LoungeAsk.Stand("m1"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.SetRoom("host", "r1", publicOnly = false), LoungeAsk.Drop("m1", 5L), LoungeAsk.Tick(200_000L), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.SetRoom("host", "r1", publicOnly = true), LoungeAsk.Stand("m1"), LoungeAsk.Drop("m1", 5L), LoungeAsk.SetRoom("host", "r1", publicOnly = false), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 1L)),
        "a seat taken from the lobby" to dealt + listOf(LoungeAsk.Join("m4", "Four"), LoungeAsk.Sit("m4", 0, 1L, "r1"), LoungeAsk.Enter("m1", null), LoungeAsk.Sit("m4", 0, 1L, "r9"), LoungeAsk.Sit("m4", 5, 1L, "r1"), LoungeAsk.Sit("m3", 0, 1L), LoungeAsk.Sit("m4", 0, 1L, "r1"), LoungeAsk.Sit("m4", 0, 1L, "r1"), LoungeAsk.Sit("m1", 1, 1L, "r1"), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Create("m4", "r2", "Second"), LoungeAsk.Sit("m1", 0, 1L, "r1"), LoungeAsk.Sit("m1", 0, 1L, "r2")),
        "a player cut off past their time" to dealt + listOf(LoungeAsk.Drop("m1", 100L), LoungeAsk.Tick(180_099L), LoungeAsk.Join("m1", "One"), LoungeAsk.Drop("m1", 200_000L), LoungeAsk.Tick(380_000L), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 380_001L), LoungeAsk.Playing("r1", false), LoungeAsk.Sit("m1", 0, 380_002L)),
        "a player cut off, back in the lobby and in their seat again" to dealt + listOf(LoungeAsk.Drop("m1", 100L), LoungeAsk.Tick(180_100L), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 180_200L, "r1"), LoungeAsk.Drop("m1", 200_000L), LoungeAsk.Tick(380_000L), LoungeAsk.Join("m1", "One"), LoungeAsk.Enter("m1", "r1"), LoungeAsk.Sit("m1", 0, 380_001L)),
        "a player cut off where watchers see what is face-up" to dealt + listOf(LoungeAsk.SetRoom("host", "r1", publicOnly = true), LoungeAsk.Drop("m1", 100L), LoungeAsk.Tick(180_100L), LoungeAsk.Join("m1", "One"), LoungeAsk.Sit("m1", 0, 180_200L)),
        "Ai keeps its deck" to open + listOf(LoungeAsk.SetRoom("host", "r1", ai = true, bestOf = 3), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.SeatAi("m1", 1, true, "d1"), LoungeAsk.Ready("m1", "d2", "x"), LoungeAsk.AiSided("r1"), LoungeAsk.Playing("r1", true), LoungeAsk.Match("r1", siding), LoungeAsk.Playing("r1", false), LoungeAsk.AiSided("r1"), LoungeAsk.Sided("m1", null)),
    )

    private val names = listOf("", " ", "One", " One  Two ", "x".repeat(20), "x".repeat(21), " " + "x".repeat(20) + " ", "a\tb", "a@b", "a_b-c.d", "\u00c9t\u00e9", "\u96ea", "\ud83c\udccf", "a,b", "\u00a0a\u00a0b", "7", "a\n\n b", "a\u2003b", "\u0660")

    private fun rules(): ParityLane = ParityLane(
        "lounge-rules",
        "LoungeRules.apply, nick; Lounge.member, room, seatOf; Room.seated, canStart, siding; LoungeMatch.need, start, after, sided, ready, firstNext, words, check; MatchScore.over, winner, game",
        buildList {
            val old = """{"members":[{"id":"host","nick":"Host","room":"r1","host":true},{"id":"m1","nick":"One","room":"r1","online":false}],"rooms":[{"id":"r1","name":"First","seats":[{"member":"m1","heldUntil":50},{"ai":true,"deck":"d1"}],"ai":true,"playing":true}],"aiOff":"no connection"}"""
            for ((name, asks) in stories) add(changed(name, "{}", asks, whole = true))
            add(changed("a Lounge read as it was sent", old, listOf(LoungeAsk.AskSwap("host"), LoungeAsk.Sit("host", 0, 49L), LoungeAsk.Sit("host", 0, 50L), LoungeAsk.AskSwap("host")), whole = true))
            // Seats of people who are gone, one kept and one not; a seat ready with nobody in it; Ai that never said it is ready.
            val ghosts = """{"members":[{"id":"m1","nick":"One","room":"r1"},{"id":"m2","nick":"Two","room":"r2"}],"rooms":[{"id":"r1","name":"First","seats":[{"member":"gone"},{"member":"gone","heldUntil":50}]},{"id":"r2","name":"Second","seats":[{"ready":true},{"member":"m2","ready":true}]},{"id":"r3","name":"Third","seats":[{"ai":true},{"member":"m3","ready":true}]}]}"""
            add(changed("seats of nobody", ghosts, listOf(LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.Sit("m1", 1, 1L), LoungeAsk.Tick(1L), LoungeAsk.Playing("r3", true)), whole = true))
            // A room of one seat, or of none: what a table that never was asks.
            val short = """{"members":[{"id":"m1","nick":"One","room":"r1"}],"rooms":[{"id":"r1","name":"First","seats":[{"member":"m1"}]},{"id":"r2","name":"None","seats":[]}]}"""
            add(changed("a room of one seat", short, listOf(LoungeAsk.Ready("m1", "d", "d"), LoungeAsk.Playing("r1", true), LoungeAsk.Playing("r2", true), LoungeAsk.Enter("m1", "r2"), LoungeAsk.Sit("m1", 0, 1L)), whole = true))
            for (k in 1L..16L) add(changed("a Lounge changed at random $k", "{}", walk(SplitMix(900L + k), 90), whole = false))
            addAll(ParityStir.made("lounge-rules", 2) { i, r -> listOf(changed("a Lounge changed by a stir $i", "{}", walk(r, 60), whole = false)) })
            // Signs nobody sees, the table's own name, and Ai stood up in a duel and between a match's games.
            val unseen = listOf("\u3164", " \u200b ", "\u202eOne", "O\u00adne", "O\u200dne", "\u200d\ufe0f", "One\u0007 \u2800Two", "\ud83d\ude00\u200d\ud83d\ude00", "THE  table", "The table 2")
            add(ParityCase("signs nobody sees", buildJsonObject { put("op", "nicks"); put("texts", T.words(unseen)) }, JsonArray(unseen.map { word(LoungeRules.nick(it)) })))
            add(changed("rooms and names of signs nobody sees", "{}", listOf(LoungeAsk.Join("m1", "The Table"), LoungeAsk.Join("m1", "One")) + unseen.mapIndexed { i, n -> LoungeAsk.Create("m1", "q$i", n) }, whole = true))
            add(changed("Ai stood up while it plays", "{}", listOf(LoungeAsk.Join("host", "Host", true), LoungeAsk.Join("m1", "One"), LoungeAsk.Join("m2", "Two"), LoungeAsk.Join("m3", "Three"), LoungeAsk.Create("m1", "r1", "First"), LoungeAsk.Enter("m2", "r1"), LoungeAsk.Enter("m3", "r1"), LoungeAsk.Enter("host", "r1"), LoungeAsk.SetRoom("host", "r1", ai = true, bestOf = 3), LoungeAsk.Sit("m1", 0, 1L), LoungeAsk.SeatAi("m2", 1, true, "d1", "Ai's"), LoungeAsk.Playing("r1", true)) + listOf("m1", "m2", "m3", "host").map { LoungeAsk.SeatAi(it, 1, false) } + LoungeAsk.Playing("r1", false) + LoungeAsk.Match("r1", siding) + LoungeAsk.SeatAi("m3", 1, false) + listOf("m1", "m2", "host").flatMap { listOf(LoungeAsk.Match("r1", siding), LoungeAsk.SeatAi(it, 1, false), LoungeAsk.SeatAi("m2", 1, true, "d1", "Ai's")) }, whole = true))
            for (t in listOf(names + ParityStir.texts("lounge-nick", names, listOf(" ", "_", "-", ".", "@", "x")))) add(ParityCase("nicknames", buildJsonObject { put("op", "nicks"); put("texts", T.words(t)) }, JsonArray(t.map { word(LoungeRules.nick(it)) })))
            val scores = listOf(MatchScore(), MatchScore(3), siding, siding.copy(first = 0), siding.copy(sided = listOf(true, false)), siding.copy(sided = listOf(true, true), first = 1), siding.copy(chooser = null), MatchScore(3, listOf(2, 0), 2), MatchScore(3, listOf(1, 2), 3), MatchScore(1, listOf(0, 1), 1), MatchScore(1, listOf(0, 0), 1), MatchScore(3, listOf(1, 1), 2, chooser = 0), MatchScore(5, listOf(2, 1), 3), MatchScore(0), MatchScore(2, listOf(1, 0), 1), MatchScore(3, listOf(1, 0), 1, sided = listOf(true, true)), MatchScore(-1), MatchScore(3, listOf(1, 0), 1, true, listOf(true, true, false), 0), MatchScore(3, listOf(0, 0), 2, siding = true, chooser = 1))
            add(ParityCase("a match's score", buildJsonObject { put("op", "scores"); put("scores", JsonArray(scores.map(::score))) }, JsonArray(scores.map { m ->
                buildJsonObject {
                    put("is", word("${m.over} ${m.winner} ${m.game} ${LoungeMatch.ready(m)} ${LoungeMatch.firstNext(m)}"))
                    put("words", T.words(listOf(listOf("One", "Two"), listOf("One"), emptyList()).map { LoungeMatch.words(m, it) }))
                    put("after", W.packed(listOf(null, 0, 1, 2).flatMap { w -> (0..1).map { f -> score(LoungeMatch.after(m, w, f)) } }))
                    put("sided", W.packed((-1..2).flatMap { s -> listOf(null, true, false).map { f -> score(LoungeMatch.sided(m, s, f)) } }))
                }
            })))
            add(ParityCase("a match begun", buildJsonObject { put("op", "starts"); put("best", T.ints((-1..5).toList())) }, JsonArray((-1..5).map { list(score(LoungeMatch.start(it)), JsonPrimitive(LoungeMatch.need(it))) })))
            fun deck(m: IntRange, e: IntRange, s: IntRange) = Ids(m.map { 900_000_000 + it }, e.map { 900_000_000 + it }, s.map { 900_000_000 + it })
            val kept = deck(1..41, 101..115, 201..215)
            fun moved(d: Ids, m: List<Int> = d.main, e: List<Int> = d.extra, s: List<Int> = d.side) = Ids(m, e, s)
            val x = 900_000_000
            val small = deck(1..5, 101..102, 201..203)
            val pairs = listOf(
                kept to kept, kept to moved(kept, m = kept.main.reversed()), kept to moved(kept, m = kept.main.drop(1)), kept to moved(kept, m = kept.main.drop(1) + (x + 201), s = kept.side.drop(1) + (x + 1)), kept to moved(kept, m = kept.main + (x + 201), s = kept.side.drop(1)), kept to moved(kept, m = kept.main.drop(1), s = kept.side + (x + 1)),
                kept to moved(kept, m = kept.main.drop(2) + (x + 201), e = kept.extra + listOf(x + 1), s = kept.side.drop(1) + (x + 2)), kept to moved(kept, m = kept.main.drop(2) + (x + 201), e = kept.extra.drop(1) + listOf(x + 1), s = kept.side.drop(1) + (x + 101)), kept to moved(kept, m = kept.main.drop(1) + (x + 101), e = kept.extra.drop(1) + (x + 1)),
                kept to moved(kept, m = kept.main.drop(1) + (x + 101), e = kept.extra.drop(1), s = kept.side), kept to moved(kept, e = kept.extra.drop(1) + (x + 215), s = kept.side.dropLast(1) + (x + 101)), kept to moved(kept, m = kept.main + (x + 101), e = kept.extra.drop(1)), kept to moved(kept, m = kept.main.drop(2), e = kept.extra.drop(2) + listOf(x + 1, x + 2) + (x + 101) + (x + 102)),
                Ids(listOf(x + 1, x + 1, x + 2)) to Ids(listOf(x + 1, x + 2, x + 2)), small to small, small to moved(small, m = small.main.drop(1), e = small.extra + (x + 1)), small to moved(small, m = small.main.drop(1) + (x + 201), s = small.side.drop(1) + (x + 1)), deck(1..60, 101..101, 201..202) to deck(1..61, 0..-1, 201..202), deck(1..60, 101..101, 201..202) to deck(1..60, 101..101, 201..202), Ids((1..60).map { x + it }, listOf(x + 61)) to Ids((1..61).map { x + it }), Ids(List(40) { x + 1 }, side = listOf(x + 1)) to Ids(List(40) { x + 1 }, side = listOf(x + 1)), Ids(List(16) { x + it }, listOf(x + 99)) to Ids(emptyList(), List(16) { x + it } + (x + 99)),
                Ids(List(14) { x + it }, listOf(x + 98, x + 99)) to Ids(List(12) { x + it }, listOf(x + 98, x + 99, x + 12, x + 13)), Ids((1..46).map { x + it }) to Ids((1..40).map { x + it }, (41..46).map { x + it }), Ids((1..56).map { x + it }) to Ids((1..40).map { x + it }, (41..56).map { x + it }),
            )
            // Below 100 a Main Deck card, from 101 to 199 an Extra Deck one; what is past 210 nobody knows.
            fun extra(id: Int): Boolean? = when (id - x) { in 101..199 -> true; in 210..999 -> null; else -> false }
            fun ids(d: Ids) = JsonArray(listOf(d.main, d.extra, d.side).map { T.ints(it.map { id -> id - x }) })
            add(ParityCase("a deck sided for the next game", buildJsonObject { put("op", "sidings"); put("pairs", JsonArray(pairs.map { (a, b) -> list(ids(a), ids(b)) })) }, JsonArray(pairs.map { (a, b) -> word(LoungeMatch.check(a.deck, b.deck) { extra(it.value) }) })))
        },
    )

    // ---- lounge-wire ------------------------------------------------------------------------------------------------

    private val messages: List<LoungeWire> by lazy {
        var l = Lounge()
        for (a in dealt + LoungeAsk.Match("r1", siding) + LoungeAsk.Drop("m1", 9L)) l = (LoungeRules.apply(l, a) as LoungeResult.Ok).lounge
        val said = LoungeWire.Said("m1", "One", "words", "r1", 9L)
        listOf(
            LoungeWire.Hi(), LoungeWire.Hi(1, "One", "a-token"), LoungeWire.Create("First"), LoungeWire.Enter("r1"), LoungeWire.Enter(null), LoungeWire.Sit(1), LoungeWire.Sit(0, "r1"), LoungeWire.Stand, LoungeWire.Ready("d1"), LoungeWire.Swap(), LoungeWire.Swap(true), LoungeWire.Swap(false), LoungeWire.AiSeat(0), LoungeWire.AiSeat(1, false, "d1"),
            LoungeWire.RoomSet("r1"), LoungeWire.RoomSet("r1", true, false, 3, true, "max"), LoungeWire.Close("r1"), LoungeWire.Kick("m1"), LoungeWire.Say("words"), LoungeWire.Decks, LoungeWire.DeckGet("d1"), LoungeWire.DeckSave(name = "A deck", text = "#main\n1\n"), LoungeWire.DeckSave("d1", "A deck", "x", "lib"), LoungeWire.Check("x"), LoungeWire.DeckDelete("d1"),
            LoungeWire.Side(listOf(1), listOf(2), emptyList()), LoungeWire.Side(emptyList(), emptyList(), listOf(3), true), LoungeWire.End, LoungeWire.AskAi("why?"), LoungeWire.AskAi("why?", true), LoungeWire.Bye, LoungeWire.Beat, LoungeWire.Welcome("m1", "a-token"), LoungeWire.Welcome("m1", "a-token", 3), LoungeWire.State(Lounge()), LoungeWire.State(l.copy(aiOff = "no connection")),
            LoungeWire.Seated("r1", 1), LoungeWire.Seated(null, null, true), LoungeWire.Refused("no"), LoungeWire.Rejected("full"), said, said.copy(room = null, at = 0L), LoungeWire.Chat(null, listOf(said)), LoungeWire.Chat("r1", emptyList()), LoungeWire.Talk("r1", listOf(TalkEntry(1L, "One", false, "why?"), TalkEntry(2L, "Ai", true, "so", "m1"))), LoungeWire.Talk("r1", emptyList(), true, "so far"),
            LoungeWire.Siding("r1", 2, listOf(1), listOf(2), listOf(3)), LoungeWire.Siding("r1", 2, listOf(1), listOf(2), listOf(3), true), LoungeWire.DeckList(listOf(DeckInfo("d1", "A deck", 40, 15, 15), DeckInfo("d2", "B", 1, 0, 0, false, listOf("too few")))), LoungeWire.DeckList(emptyList(), "TCG"), LoungeWire.Checked(emptyList()), LoungeWire.Checked(listOf("too few"), "TCG"), LoungeWire.Deck("d1", "A deck", "x"),
        ) + N.messages.map { LoungeWire.Table(it) }
    }

    private val odd = listOf(
        "", "null", "{}", """{"t":"hi"}""", """{t:hi,nick:One}""", """{"t":"hi","proto":null,"nick":null}""", """{"t":"enter"}""", """{"t":"enter","room":null}""", """{"t":"later","x":1}""", """{"t":"stand","x":1}""", """{"t":"sit"}""", """{"t":"sit","seat":"1"}""", """{"t":"seated"}""", """{"t":"seated","room":"r1"}""", """{"t":"seated","seat":null,"room":null}""", """{"t":"table"}""", """{"t":"table","wire":null}""", """{"t":"table","wire":{}}""", """{"t":"table","wire":{"t":"sit","seat":1}}""", """{"t":"table","wire":{"t":"bye"}}""", """{"t":"table","wire":{"t":"intent","seq":1,"actions":[{"t":"later"}]}}""",
        """{"t":"state","lounge":{}}""", """{"t":"state","lounge":{"rooms":[{"id":"r","name":"n","bestOf":null,"match":{},"aiStrength":null}],"members":[{"id":"m","nick":"n","more":1}]}}""", """{"t":"state","lounge":{"rooms":[{"id":"r"}]}}""", """{"t":"deck-list","decks":[{"id":"d","name":"n","main":1,"extra":2,"side":3,"issues":null}]}""", """{"t":"talk","room":"r","entries":[{"at":1,"who":"w","ai":false,"text":"x","to":null}],"streaming":null}""", """{"t":"swap","yes":"true"}""", """{"t":"swap","yes":7}""", """{"t":"chat","lines":[]}""", """{"t":"said","from":"a","nick":"b","text":"c","at":9223372036854775808}""",
        """{"t":"side","main":[1],"extra":[]}""", """{"t":"deck-save","text":"x"}""", """{"t":"ai-seat","seat":1,"on":null}""",
    )

    private fun decoded(text: String): JsonElement = word(LoungeCodec.decode(text)?.let { w -> runCatching { LoungeCodec.encode(w) }.getOrElse { "throws" } }?.let(N::held))

    private val deckTexts = listOf(
        "", "  ", "#main\n900000001\n900000002\n#extra\n900000003\n!side\n900000004\n", " \n#main\r\n900000001\r\n!side\r\n", "900000001", "#main\n#extra\n!side\n", "a deck of nothing", "!side\n900000009\n", "#extra\n900000009", "#main\n900000001\n#ydkx-extended\n{\"groups\":{},\"later\":[1]}\n", "#main\n900000001\n#ydkx-extended\n{broken\n",
        YdkeCodec.encode(Ids(listOf(900_000_001, 900_000_002), listOf(900_000_003)).deck), " " + YdkeCodec.encode(Ids(emptyList(), side = listOf(900_000_003)).deck) + "\n", "ydke://", "ydke://!!!", "ydke://AAAA!AAAA!AAAA!", "ydke://not base64!!!", "YDKE://!!!",
    )

    private fun wire(): ParityLane = ParityLane(
        "lounge-wire",
        "LoungeCodec.encode, decode, MAX_IN; LoungeWire.PROTO; LoungeDecks.read, tooLarge, text, info, name, Kept",
        buildList {
            val written = messages.map(LoungeCodec::encode)
            for ((k, text) in written.withIndex()) add(ParityCase("a message $k: ${messages[k]::class.simpleName}", buildJsonObject { put("op", "message"); put("text", text) }, list(decoded(text), JsonPrimitive(LoungeCodec.decode(text) == messages[k]))))
            for (text in odd + ParityStir.documents("lounge-wire", written)) add(ParityCase("a message read: ${N.sha(text).take(10)}", buildJsonObject { put("op", "message"); put("text", text) }, list(decoded(text), JsonPrimitive(LoungeCodec.decode(text)?.let { runCatching { LoungeCodec.decode(LoungeCodec.encode(it)) == it }.getOrDefault(false) } ?: false))))
            // Too long to be read, by the page's own count: the padding is made here and there.
            val say = """{"t":"say","text":""}"""
            add(ParityCase("the longest message read", buildJsonObject { put("op", "longest"); put("text", say) }, T.words(listOf("${LoungeCodec.MAX_IN}", "${LoungeWire.PROTO}", "${LoungeCodec.decode(say.replace("\"\"", "\"${"x".repeat(LoungeCodec.MAX_IN - say.length)}\"")) != null}", "${LoungeCodec.decode(say.replace("\"\"", "\"${"x".repeat(LoungeCodec.MAX_IN - say.length + 1)}\"")) != null}"))))
            for (text in deckTexts + ParityStir.texts("lounge-decks", deckTexts, listOf("#main", "#extra", "!side", "\n", "900000001", "ydke://", "!"))) add(ParityCase("a deck brought: ${N.sha(text).take(10)}", buildJsonObject { put("op", "deck"); put("text", text) }, T.or {
                val d = LoungeDecks.read(text)
                if (d == null) JsonNull else buildJsonObject {
                    put("deck", JsonArray(listOf(d.main, d.extra, d.side).map { x -> T.ints(x.map { it.value }) })); put("large", word(LoungeDecks.tooLarge(d))); put("text", LoungeDecks.text(text, d))
                    val infos = listOf(LoungeDecks.info("d1", "A deck", d), LoungeDecks.info("d1", "A deck", d, listOf("too few")))
                    put("info", T.words(infos.map { scoreJson.encodeToString(DeckInfo.serializer(), it) }))
                }
            }))
            val counts = listOf(200, 201, 7_000)
            add(ParityCase("a deck too long", buildJsonObject { put("op", "long"); put("counts", T.ints(counts)); put("sides", T.ints(listOf(100, 101))) }, plus(JsonArray(counts.map { n -> val text = "#main\n" + "900000001\n".repeat(n); LoungeDecks.read(text).let { d -> list(number(d?.main?.size), word(d?.let(LoungeDecks::tooLarge))) } }), number(LoungeDecks.MAX_DECKS), number(LoungeDecks.MAX_TEXT), truth(LoungeDecks.read("900000001\n#" + "x".repeat(LoungeDecks.MAX_TEXT - 11)) != null), truth(LoungeDecks.read("900000001\n#" + "x".repeat(LoungeDecks.MAX_TEXT - 10)) != null), word(LoungeDecks.read("!side\n" + "900000001\n".repeat(100))?.let(LoungeDecks::tooLarge)), word(LoungeDecks.read("!side\n" + "900000001\n".repeat(101))?.let(LoungeDecks::tooLarge)))))
            val called = listOf("", " ", "A deck", "  A \t\n deck ", "x".repeat(61), "x ".repeat(40), "x".repeat(59) + " y", "\u00a0", "\u202eA\u0000deck", "\u200b", "\u200d")
            add(ParityCase("a deck's name", buildJsonObject { put("op", "names"); put("texts", T.words(called)) }, T.words(called.map(LoungeDecks::name))))
            // As 1.1.48 kept a deck, as 1.1.50 does, and as a later build may.
            val kept = listOf("""{"name":"Pasted deck","text":"#main\n1001\n#extra\n!side\n"}""", """{"name":"Made-up","text":"#main\n1\n","library":"lib-7","later":1}""", """{"name":"x"}""", """{"name":"x","text":"y","library":null}""", "")
            val json = Json { ignoreUnknownKeys = true }
            add(ParityCase("a deck as it is kept", buildJsonObject { put("op", "kept"); put("texts", T.words(kept)) }, JsonArray(kept.map { t -> word(runCatching { json.decodeFromString(LoungeDecks.Kept.serializer(), t) }.getOrNull()?.let { json.encodeToString(LoungeDecks.Kept.serializer(), it) }) })))
        }.distinctBy { it.name },
    )

    // ---- lounge-gate ------------------------------------------------------------------------------------------------

    private val addresses = listOf(
        "127.0.0.1", "127.9.9.9", "::1", "[::1]", "::ffff:127.0.0.1", "0:0:0:0:0:0:0:1", "192.0.2.7", " 192.0.2.7 ", "192.0.2.07", "192.0.2.256", "192.0.2", "192.0.2.7.1", "192.0..7", "192.0.2.0007", "192.0.2.x", "192.0.+2.7", "::+1", "2001:db8::7", "2001:db8:1:2:3:4:5:6", "2001:DB8:1:2:ffff::", "2001:db8::7%eth0", "%eth0", "[2001:db8::7]", "[]", "[", "]", "2001:db8::1::2", "2001:db8:1:2:3:4:5", "2001:db8:1:2:3:4:5:6:7", "1::2:3:4:5:6:7:8",
        "1:2:3:4:5:6:7::", "::", ":::", ":", "1:", ":1", "::ffff:192.0.2.7", "::ffff:0:192.0.2.7", "1:2:3:4:5:6:192.0.2.7", "1:2:3:4:5:192.0.2.7", "192.0.2.7::1", "::192.0.2.7:1", "::12345", "::00001", "0001:0002::00003", "::g", "", " ", "unknown", "evil, 192.0.2.7", "::ffff:192.0.2.999", "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255", "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.2555", "::ffff:7f00:1", "\u0661.1.1.1", "128.0.0.1", "0:0:0:0:0:ffff:192.0.2.7", "0:0:0:0:0:fffe:7f00:1", "0:0:0:0:1:ffff:7f00:1", "::7f00:1",
    )

    private fun probed(c: Triple<Int?, String?, String?>, nonce: String, door: String?): JsonElement =
        LoungeProbe.read(c.first, c.second, c.third, nonce, door, 47_380, "duel.example.com").let { JsonPrimitive("${it.verdict} ${N.sha(it.words)}") }

    private fun gate(): ParityLane = ParityLane(
        "lounge-gate",
        "LoungeAddress.of, parse, loopback, key; PasscodeGate.waitMs, everyoneWaitMs, failed, passed, addressesKept; LoungeSessions.add, has, clear, size; LoungeProbe.url, answer, read, installLine; TunnelToken.extract; AiSpend.on, add, spent",
        buildList {
            val all = addresses + ParityStir.texts("lounge-address", addresses, listOf(":", "::", ".", "0", "ffff", "127", "[", "]", "%", "1"))
            add(ParityCase("an address read", buildJsonObject { put("op", "addresses"); put("texts", T.words(all)) }, JsonArray(all.map { a -> word(LoungeAddress.parse(a)?.let { "${ParityJson.hex(it)} ${LoungeAddress.loopback(it)} ${LoungeAddress.key(it, true)} ${LoungeAddress.key(it, false)}" }) })))
            // The header is believed from this computer's own socket alone: a device on the network that writes it is counted as itself.
            val sockets = listOf("127.0.0.1", "::1", "::ffff:127.0.0.1", "192.0.2.50", "2001:db8::50", "::ffff:192.0.2.50", "", "somewhere")
            add(ParityCase("who is counted", buildJsonObject { put("op", "counted"); put("sockets", T.words(sockets)); put("forwarded", T.words(all)); put("header", LoungeAddress.HEADER) }, JsonArray(sockets.map { s -> W.packed((all.map { LoungeAddress.of(s, it) } + LoungeAddress.of(s, null)).map { JsonPrimitive(it) }) })))
            // Wrong passcodes from one address, from many, and the right one: each step waits, or is let try.
            val r = SplitMix(31L)
            class Try(val address: String, val now: Long, val right: Boolean = false)
            val runs = listOf<Pair<List<Int>, List<Try>>>(
                emptyList<Int>() to (0..12).map { Try("a", it * 1_000L) } + Try("a", 9_000_000L, true) + Try("a", 9_000_001L), emptyList<Int>() to (0..35).map { Try("a$it", it * 10L) } + listOf(Try("b", 60_000L), Try("b", 60_009L), Try("b", 60_010L), Try("b", 60_011L, true), Try("b", 200_000L)),
                listOf(3, 1_000) to (0..80).fold(emptyList<Try>() to 0L) { (xs, now), _ -> (now + listOf(0L, 1L, 300L, 1_000L, 40_000L)[r.below(5)]).let { (xs + Try("a${r.below(3)}", it, r.below(5) == 0)) to it } }.first,
                listOf(1, 1_000) to listOf(Try("a", 5L), Try("a", 6L), Try("b", 1_004L), Try("b", 1_005L), Try("b", 2_006L)), listOf(2, 0) to listOf(Try("a", 5L), Try("b", 5L), Try("c", 5L)),
            )
            class Limited(val set: List<Int>, val tries: List<Try>)
            runs.map { (set, tries) -> Limited(set, tries) }.plus(listOf(Limited(listOf(1, 1_000, 5, 30_000), listOf(Try("a", 5L), Try("b", 1_004L, true), Try("b", 1_005L))), Limited(listOf(30, 60_000, 1, 5_000), (0..4).map { Try("a", it * 3_000L) }))).map { it.set to it.tries }.forEachIndexed { k, (set, tries) ->
                val gate = if (set.isEmpty()) PasscodeGate() else PasscodeGate(Lockouts(set.getOrElse(2) { 5 }, set.getOrElse(3) { 30_000 }.toLong()), set[0], set[1].toLong())
                add(ParityCase("passcodes tried $k", buildJsonObject { put("op", "passcodes"); put("set", T.ints(set)); put("tries", JsonArray(tries.map { list(word(it.address), JsonPrimitive(it.now), JsonPrimitive(it.right)) })) }, plus(T.words(tries.map { t ->
                    val waits = "${gate.waitMs(t.address, t.now)} ${gate.everyoneWaitMs(t.now)}"
                    if (t.right) gate.passed(t.address) else gate.failed(t.address, t.now)
                    "$waits ${gate.waitMs(t.address, t.now)} ${runCatching { gate.everyoneWaitMs(t.now) }.getOrNull()} ${gate.addressesKept}"
                }), word("${PasscodeGate.FAILURES}"), word("${PasscodeGate.WINDOW_MS}"))))
            }
            val steps: List<Pair<String, Long>> = listOf("+a" to 0L, "+b" to 1L, "?a" to 99L, "?a" to 100L, "?a" to 5L, "+b" to 50L, "?b" to 149L, "+c" to 50L, "+d" to 51L, "+e" to 52L, "?b" to 60L, "?c" to 60L, "+c" to 70L, "+f" to 71L, "?d" to 72L, "?c" to 72L, "?f" to 1_000L, "-" to 0L, "?c" to 72L, "?z" to 1L)
            val sessions = LoungeSessions(3, 100L)
            add(ParityCase("sessions kept", buildJsonObject { put("op", "sessions"); put("steps", JsonArray(steps.map { (s, at) -> list(word(s), JsonPrimitive(at)) })) }, plus(T.words(steps.map { (s, at) ->
                val said = when (s[0]) { '+' -> sessions.add(s.drop(1), at); '?' -> sessions.has(s.drop(1), at); else -> sessions.clear() }
                "${if (said is Boolean) said else ""} ${sessions.size}"
            }), word("${LoungeSessions.MAX}"), word("${LoungeSessions.MAX_AGE_MS}"))))
            val typed = listOf("", " ", "duel.example.com", "https://duel.example.com", "http://duel.example.com:8080/x?y", "duel.example.com/", "duel.example.com?x/y", "https://", "/x", "://duel.example.com", " duel.example.com \n", "a://b://c", "?", "wss://duel.example.com/api")
            add(ParityCase("the address checked", buildJsonObject { put("op", "urls"); put("texts", T.words(typed)) }, plus(JsonArray(typed.map { word(LoungeProbe.url(it, "n1")) }), word(LoungeProbe.PATH))))
            val nonces = listOf("abc-1", "a\"b\\c", "", "x".repeat(70), "\u00e9\u96ea\ud83c\udccf!", " a b ")
            add(ParityCase("the door's answer", buildJsonObject { put("op", "answers"); put("texts", T.words(nonces)) }, T.words(nonces.map { LoungeProbe.answer(it, it) })))
            val errors = listOf("unknownhos", "unresolve", "name or service not know", "nodenam", "no such hos", "could not resolv", "certificat", "a ss", "tl", "handshak", "timed ou", "timeou", "refuse", "connec", "UnknownHostException: duel", "UnresolvedAddressException: null", "Name or service not known", "nodename nor servname", "No such host", "could not resolve", "SSLHandshakeException", "certificate_unknown", "TLS alert", "handshake", "ConnectTimeout: timed out", "RequestTimeoutException", "ConnectException: Connection refused", "connect failed", "reset by peer", "", "certificate timed out", "TIMEOUT unresolved")
            val good = LoungeProbe.answer("n1", "d1")
            val bodies = listOf(null, "", good, LoungeProbe.answer("n2", "d1"), LoungeProbe.answer("n1", "d2"), "{\"lounge\":\"1\",\"n\":\"n1\"}", "{\"lounge\":2,\"n\":\"n1\",\"door\":\"d1\"}", "{\"lounge\":null}", "{\"lounge\":{\"a\":1}}", "{\"lounge\":[1]}", "{\"lounge\":1,\"n\":{},\"door\":\"d1\"}", "{\"lounge\":1,\"n\":\"n1\",\"door\":[\"d1\"]}", "{\"n\":\"n1\"}", "[1]", "<html>", "{lounge:1}", "{\"lounge\":1,\"n\":null,\"door\":\"d1\"}", "$good x", "error code: 1033", "error code: 103", "Cloudflare Access", "CF-ACCESS", "Cloudflare acces", "cf-acces", "{\"lounge\":1.0,\"n\":\"n1\",\"door\":\"d1\"}", "{\"lounge\":1,\"n\":\"n1\",\"door\":null}", "null")
            val statuses = listOf(null, 200, 201, 204, 299, 300, 302, 399, 400, 403, 404, 429, 500, 502, 503, 504, 530)
            val came = errors.map { Triple<Int?, String?, String?>(null, null, it) } + Triple(200, good, "timeout") + statuses.flatMap { s -> bodies.map { b -> Triple(s, b, null) } }
            val doors = listOf(null, "d1")
            add(ParityCase("what the check came to", buildJsonObject { put("op", "probes"); put("came", JsonArray(came.map { (s, b, e) -> list(number(s), word(b), word(e)) })); put("doors", JsonArray(doors.map(::word))) }, W.packed(came.flatMap { c -> doors.flatMap { d -> listOf("n1", "null").map { probed(c, it, d) } } })))
            add(ParityCase("how cloudflared is installed", buildJsonObject { put("op", "installs"); put("systems", T.words(DesktopOs.entries.map { it.name })) }, JsonArray(DesktopOs.entries.map { word(LoungeProbe.installLine(it)?.let(N::sha)) })))
            val token = "eyJ" + "made-up_".repeat(4) + "=="
            val pastes = listOf("", "  ", token, " $token\n", "cloudflared.exe service install $token", "sudo cloudflared service install '$token'", ".\\cloudflared.exe tunnel run --token=\"$token\"", "\"--token=$token\"", "`$token`", "eyJshort", "x $token eyJother-$token", "$token more words", "eyJ" + "x".repeat(16), "eyJ" + "x".repeat(17), "run eyJ" + "x".repeat(17), "run eyJ" + "x".repeat(16), "eyJ" + "x".repeat(16) + ".y", "--token=--token=$token", "\"'$token'\"", "a  b ", "xeyJ" + "x".repeat(30), "run eyK" + "x".repeat(30), "run eyJ" + "x".repeat(20) + ".y", "eyJ" + "\u00e9".repeat(20), "a\u00a0$token", "--TOKEN=$token", "eyJ+/=-_" + "x".repeat(20))
            val more = pastes + ParityStir.texts("tunnel-token", pastes, listOf("--token=", "\"", "'", "`", " ", "eyJ", token))
            add(ParityCase("a tunnel's token pasted", buildJsonObject { put("op", "tokens"); put("texts", T.words(more)) }, T.words(more.map(TunnelToken::extract))))
            val spends = listOf(AiSpend(), AiSpend("day 1", 500L), AiSpend("day 2", -4L), AiSpend("day 1", Long.MAX_VALUE))
            add(ParityCase("what Ai spent today", buildJsonObject { put("op", "spends"); put("spends", T.words(spends.map { scoreJson.encodeToString(AiSpend.serializer(), it) })) }, T.words(spends.flatMap { s -> listOf("day 1", "day 2", "").map { d ->
                "${s.on(d)} ${listOf(-5L, 0L, 7L).map { s.add(d, it).tokens }} ${listOf(-1L, 0L, 499L, 500L, 501L).map { s.spent(d, it) }}"
            } })))
        },
    )

    // ---- lounge-table -----------------------------------------------------------------------------------------------

    private val viewers = listOf(Viewer.Seat(0), Viewer.Seat(1), Viewer.Watcher(false), Viewer.Watcher(true))

    /** One thing done at a room's table: a seat's intent, a setting, or a move asked back. */
    private sealed interface Done {
        class Intent(val seat: Int, val w: Wire.Intent) : Done
        class Set(val seat: Int, val setting: String) : Done
        class Ask(val seat: Int) : Done
        class Answer(val seat: Int, val yes: Boolean) : Done
    }

    /** [a] as [seat]'s page would send it: a card it sees by its uid, one it does not by the veil it was given. */
    private fun sent(g: DuelGame, seat: Int, a: DuelAction): DuelAction {
        val s = g.state
        fun ref(uid: Int): Int = if (uid !in s.cards || DuelSight.sees(s, uid, seat)) uid else DuelView.veil(g.header.seed, uid, s.epoch[uid] ?: 0)
        return when (a) {
            is DuelAction.Move -> a.copy(uid = ref(a.uid), to = (a.to as? Place.Under)?.let { it.copy(host = ref(it.host)) } ?: a.to)
            is DuelAction.Position -> a.copy(uid = ref(a.uid))
            is DuelAction.Target -> a.copy(from = a.from?.let(::ref), to = a.to.map(::ref))
            is DuelAction.Attack -> a.copy(attacker = ref(a.attacker), target = a.target?.let(::ref))
            is DuelAction.Reveal -> a.copy(uids = a.uids.map(::ref))
            is DuelAction.ChainAdd -> a.copy(uid = a.uid?.let(::ref), targets = a.targets.map(::ref))
            else -> a
        }
    }

    private fun session(name: String, start: DuelGame, steps: List<(RoomTable) -> Done>): ParityCase {
        var t = RoomTable(start)
        val done = ArrayList<Done>()
        val answers = steps.mapIndexed { k, make ->
            val step = make(t).also { done += it }
            val from = t.game.cursor
            val made = when (step) {
                is Done.Intent -> t.intent(step.seat, step.w, 50L + k, if (k % 3 == 0) A.ai(step.seat) else A.person())
                is Done.Set -> RoomTable.Made(t.setWindows(step.seat, step.setting))
                is Done.Ask -> RoomTable.Made(t.askTakeBack(step.seat))
                is Done.Answer -> t.answerTakeBack(step.seat, step.yes)
            }
            val same = made.table.game.sharedWith(t.game)
            t = made.table
            list(word(made.refused), word("$same ${t.game.lastMove?.i} ${t.windows[0]} ${t.windows[1]} ${t.takeBackFrom} ${t.game.cursor} ${t.game.state.window?.responder}"), T.words(viewers.map { v -> N.sha(WireCodec.encode(t.update(v, from, A.catalog))).take(16) }))
        }
        return ParityCase(name, buildJsonObject {
            put("op", "session"); put("game", ParityDuelMatch.stateOf(start)); put("catalog", T.catalogJson(A.rich))
            put("steps", JsonArray(done.map { d -> when (d) {
                is Done.Intent -> list(word("intent"), JsonPrimitive(d.seat), word(WireCodec.encode(d.w)))
                is Done.Set -> list(word("windows"), JsonPrimitive(d.seat), word(d.setting))
                is Done.Ask -> list(word("ask"), JsonPrimitive(d.seat))
                is Done.Answer -> list(word("answer"), JsonPrimitive(d.seat), JsonPrimitive(d.yes))
            } }))
        }, buildJsonObject {
            put("answers", JsonArray(answers)); put("record", N.sha(A.recordText(t.game)))
            put("lines", JsonArray(viewers.map { v -> JsonPrimitive(N.sha(t.lines(v, 0, A.catalog).joinToString("\n") { "${it.i} ${it.seat} ${it.turn} ${it.at} ${it.chat} ${it.text}" })) }))
        })
    }

    private fun intent(seat: Int, vararg a: DuelAction, force: Boolean = false): (RoomTable) -> Done = { t -> Done.Intent(seat, Wire.Intent(t.game.cursor, a.map { sent(t.game, seat, it) }, force)) }

    private val memos = listOf(RoomAiMemo(), RoomAiMemo(turn = 1, turnCues = 40), RoomAiMemo(turn = 1, turnCues = 39), RoomAiMemo(turn = 2, turnCues = 41), RoomAiMemo(turn = 1, playCues = 4, stalls = 1, failures = listOf(2, 2), tokens = 9L, read = listOf(4, null)))

    private fun memoText(m: RoomAiMemo) = "${m.turn} ${m.playCues} ${m.stalls} ${m.turnCues} ${m.failures.joinToString("/")} ${m.tokens} ${m.read.joinToString("/")}"
    private fun memoJson(m: RoomAiMemo): JsonObject = buildJsonObject {
        put("turn", m.turn); put("playCues", m.playCues); put("stalls", m.stalls); put("turnCues", m.turnCues); put("failures", T.ints(m.failures)); put("tokens", m.tokens); put("read", JsonArray(m.read.map(::number)))
    }
    private fun doesText(t: RoomAiTurn.Next.Table): String = "${t.seat} ${t.actions.joinToString { W.actionText(it) }} | ${t.note}"
    private fun nextText(n: RoomAiTurn.Next): String = when (n) {
        RoomAiTurn.Next.Wait -> "wait"
        is RoomAiTurn.Next.Over -> "over ${n.winner} ${n.how}"
        is RoomAiTurn.Next.Table -> "table ${doesText(n)}"
        is RoomAiTurn.Next.Cue -> "cue ${n.seat} ${n.kind.name}"
    }
    private fun cueds(seat: Int, kind: CueKind) = listOf(RoomAiTurn.Cued(seat, kind, 0, null, 5L), RoomAiTurn.Cued(seat, kind, 2, "the provider is down"), RoomAiTurn.Cued(seat, kind, 2, null, 7L))

    /** Tables where a chain has been answered, passed on, or has begun to resolve. */
    private val chained: List<Pair<String, DuelGame>> by lazy {
        val g = A.game(T.chain)
        fun on(name: String, vararg a: Pair<Int, DuelAction>) = name to a.fold(g) { d, (seat, x) -> d.act(listOf(x), seat, by = A.ai(seat)).also { check(it.ok) { "$name ${it.problem}" } }.game }
        listOf(
            on("passed on", 1 to DuelAction.Answer(1, false)), on("its maker passed", 0 to DuelAction.Answer(0, false)), on("held for an answer", 1 to DuelAction.Answer(1, true)), on("words since", 1 to DuelAction.Answer(1, false), 0 to DuelAction.Chat(0, "well")),
            on("a link since", 1 to DuelAction.Answer(1, false), 1 to DuelAction.ChainAdd(1, null, "late")), on("a link of the same player's since", 1 to DuelAction.Answer(1, false), 0 to DuelAction.ChainAdd(0, null, "and again")), on("the other player's link passed on", 1 to DuelAction.ChainAdd(1, null, "once more"), 0 to DuelAction.Answer(0, false)), on("one resolved", 0 to DuelAction.ChainResolve), on("one resolved, one passed on", 0 to DuelAction.ChainResolve, 0 to DuelAction.Answer(0, false)),
        )
    }

    private fun table(): ParityLane = ParityLane(
        "lounge-table",
        "RoomTable.start, intent, setWindows, askTakeBack, answerTakeBack, lines, update; Viewer.sight; RoomAiTurn.next, passedOnTop, after; LoungeTalk.system, cue, table, visible",
        buildList {
            val u = T::uid
            val atk = CardPosition.FACE_UP_ATK
            val set = CardPosition.FACE_DOWN_ATK
            fun windows(seat: Int, w: String): (RoomTable) -> Done = { Done.Set(seat, w) }
            fun ask(seat: Int): (RoomTable) -> Done = { Done.Ask(seat) }
            fun answer(seat: Int, yes: Boolean): (RoomTable) -> Done = { Done.Answer(seat, yes) }
            add(session("a room's table", A.game(T.hands), listOf(
                answer(1, true), intent(0, DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), atk, "normal")), ask(0), answer(0, true), answer(1, true), answer(1, true), intent(0, DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), atk, "normal")), ask(0), answer(1, false), ask(1), answer(0, true),
                ask(0), intent(0, DuelAction.Chat(0, "please"), DuelAction.Lp(0, -100)), ask(0), intent(0, DuelAction.Chat(0, "please")), intent(1, DuelAction.Chat(1, "wait")), intent(0, DuelAction.Move(u(0, 3), T.zone(0, ZoneKind.SPELL, 0), set, "set")), ask(0), intent(1, DuelAction.Lp(1, -100)), answer(1, true), windows(1, "full"), windows(1, "always"), windows(0, "off"), windows(0, "sometimes"),
                intent(0, DuelAction.Lp(0, -100)), intent(0, DuelAction.Lp(0, -100)), intent(0, DuelAction.Lp(0, -100), force = true), intent(1, DuelAction.Answer(0, false)), intent(1, DuelAction.EndTurn), intent(1, DuelAction.Position(u(0, 3), atk)), intent(1, DuelAction.Reveal(1, listOf(u(0, 3)))), intent(1, DuelAction.Lp(0, set = 0)), intent(1, DuelAction.Position(99, atk)), intent(0),
                intent(0, DuelAction.EndTurn, DuelAction.EndTurn), intent(0, DuelAction.EndTurn), ask(0), answer(1, true), windows(5, "off"), ask(1), intent(1, DuelAction.Draw(0)), answer(0, true),
            )))
            add(session("moves asked back after words", A.game(T.hands), listOf(
                intent(0, DuelAction.Lp(0, -500)), intent(0, DuelAction.Chat(0, "a slip")), ask(0), answer(1, true), intent(0, DuelAction.Lp(0, -700)), intent(1, DuelAction.Chat(1, "sure?")), intent(0, DuelAction.Chat(0, "no")), ask(0), answer(1, true),
                intent(1, DuelAction.Lp(1, -100)), intent(0, DuelAction.Chat(0, "mine?")), ask(0), answer(1, true), ask(1), answer(0, true), ask(0), answer(1, true),
            )))
            add(session("moves asked back once the other had answered them", A.game(T.hands), listOf(
                windows(1, "always"), windows(0, "always"), intent(0, DuelAction.Lp(0, -500)), intent(1, DuelAction.Answer(1, false)), ask(0), answer(1, true), intent(0, DuelAction.Lp(0, -700)), intent(1, DuelAction.Answer(1, true)), intent(1, DuelAction.Chat(1, "wait")), ask(0), answer(1, true),
                intent(0, DuelAction.Lp(0, -100)), intent(1, DuelAction.Answer(1, true)), intent(1, DuelAction.Lp(1, -100)), intent(0, DuelAction.Answer(0, false)), ask(0), answer(1, true), ask(1), answer(0, true), ask(1), answer(0, true),
            )))
            add(session("a table asked to take back the deal", DuelGame.start(T.header(hand = 5), 3L), listOf(ask(0), answer(1, true), intent(0, DuelAction.Draw(0)), ask(0), answer(1, true), ask(0), answer(1, true))))
            for ((k, log) in (A.logs.drop(5).take(9) + A.logs.drop(14)).withIndex()) {
                val g = A.read(log.second)
                val moves = g.entries.drop(DuelGame.start(g.header, 0L).cursor).take(36)
                add(session("played by refs: ${log.first}", DuelGame.start(g.header, 0L), moves.mapIndexed { i, e -> if (i % 11 == 10) ask(e.seat ?: 0) else if (i % 11 == 0 && i > 0) answer(i / 11 % 2, true) else intent((e.seat ?: 0).coerceIn(0, 1), e.action, force = (i + k) % 5 == 0) }))
            }
            val header = T.header(hand = 5)
            add(ParityCase("a table begun", buildJsonObject { put("op", "start"); put("header", DuelCodec.json.encodeToString(DuelHeader.serializer(), header)); put("at", 3) }, T.words(listOf(N.sha(A.recordText(RoomTable.start(header, 3L).game)), "${RoomTable.start(header, 3L).secret}") + viewers.map { "${it.sight}" } + "${Viewer.PUBLIC}")))

            val held = listOf(emptySet(), setOf(0), setOf(1), setOf(0, 1))
            val rules = ParityDuelMatch.someRules
            val tables = ParityDuelMatch.refereed + chained.map { (n, g) -> "a chain, $n" to g } + ("an ask in the other turn" to A.game(T.main, DuelAction.EndTurn, DuelAction.Propose(0, DuelPhase.BATTLE))) + ("a chain the log begins with" to DuelGame.of(com.kaiharimoto.mastertool.core.duel.DuelRecord(T.header().copy(start = A.game(T.chain).state)))) +
                ("a Deck empty on turn two" to A.game(ParityTables.Table("a Deck empty on turn two", T.header(theirs = listOf(T.MAGE)), listOf(DuelAction.Move(T.uid(1, 0), Place.Pile(1, PileKind.HAND), how = "place"), DuelAction.EndTurn)))) +
                ("a Deck empty past its draw" to A.game(ParityTables.Table("a Deck empty past its draw", T.header(theirs = listOf(T.MAGE)), listOf(DuelAction.Move(T.uid(1, 0), Place.Pile(1, PileKind.HAND), how = "place"), DuelAction.EndTurn, DuelAction.Phase(DuelPhase.MAIN1))))) + ("a Deck empty on turn one" to A.game(ParityTables.Table("a Deck empty on turn one", T.header(main = listOf(T.WYRM, T.PLUMS, T.FENS)), (0..2).map { DuelAction.Move(T.uid(0, it), Place.Pile(0, PileKind.HAND), how = "place") })))
            for ((name, g) in tables) add(ParityCase("whose move it is: $name", buildJsonObject {
                put("op", "next"); put("game", ParityDuelMatch.stateOf(g)); put("rules", JsonArray(rules.take(3).map(ParityDuelMatch::rulesJson))); put("memos", JsonArray(memos.map(::memoJson)))
            }, buildJsonObject {
                put("passed", RoomAiTurn.passedOnTop(g))
                put("next", W.packed(held.flatMap { ai -> rules.take(3).flatMap { r -> memos.map { m -> T.or { JsonPrimitive(nextText(RoomAiTurn.next(g, ai, m, r))) } } } }))
            }))
            for ((i, was) in tables.withIndex()) {
                val ends = listOf(was, tables[(i + 1) % tables.size], tables[(i + 7) % tables.size])
                add(ParityCase("a cue at a room ended: ${was.first}", buildJsonObject {
                    put("op", "after"); put("before", ParityDuelMatch.stateOf(was.second)); put("after", JsonArray(ends.map { ParityDuelMatch.stateOf(it.second) })); put("rules", JsonArray(rules.take(3).map(ParityDuelMatch::rulesJson))); put("memos", JsonArray(memos.map(::memoJson)))
                }, W.packed(ends.flatMap { (_, g) -> CueKind.entries.flatMap { kind -> (0..1).flatMap { seat -> cueds(seat, kind).flatMap { c -> rules.take(3).flatMap { r -> memos.filterIndexed { k, _ -> k != 2 }.map { m ->
                    T.or { RoomAiTurn.after(was.second, g, c, m, r).let { a -> JsonPrimitive(memoText(a.memo) + " > " + a.table?.let(::doesText)) } }
                } } } } } })))
            }

            add(ParityCase("what a room's Ai is told", buildJsonObject { put("op", "system") }, T.words(listOf(LoungeTalk.system("Ai", null), LoungeTalk.system("Ai", "South")).map { N.held(it) } + LoungeTalk.TOOLS + listOf("${LoungeTalk.KEEP}", "${LoungeTalk.MAX_ASK}", "${LoungeTalk.RECENT}"))))
            val questions = listOf(" why? ", "x".repeat(599) + "yz", "", "a\nb")
            for ((name, g) in listOf("none" to null, "laid to leak" to A.game(T.leak), "nothing said yet" to A.game(T.bare), "a chain" to A.game(T.chain), "a crowded table" to A.game(T.crowd)) + A.logs.drop(5).take(4).map { (n, t) -> n to A.read(t) }) add(ParityCase("a question at a table: $name", buildJsonObject {
                put("op", "question"); put("game", g?.let(ParityDuelMatch::stateOf) ?: JsonNull); put("catalog", T.catalogJson(A.rich)); put("texts", T.words(questions)); put("whole", name == "laid to leak")
            }, JsonArray(listOf(-1, 0, 1).flatMap { sight -> questions.map { q -> JsonPrimitive(LoungeTalk.cue("One", q, g, sight, A.catalog).let { if (name == "laid to leak" && q == "") it else N.held(it) }) } + (g?.let { JsonPrimitive(N.held(LoungeTalk.table(it, sight, A.catalog))) } ?: JsonNull) })))
            val entries = listOf(TalkEntry(1L, "One", false, "a"), TalkEntry(2L, "One", false, "b", "m1"), TalkEntry(3L, "Ai", true, "c", "m2"), TalkEntry(4L, "Ai", true, "d", ""))
            add(ParityCase("who may read it", buildJsonObject { put("op", "visible"); put("entries", T.words(entries.map { scoreJson.encodeToString(TalkEntry.serializer(), it) })); put("members", T.words(listOf("m1", "m2", "m3", ""))) }, T.words(listOf("m1", "m2", "m3", "").map { m -> LoungeTalk.visible(entries, m).joinToString { it.text } })))
        },
    )
}

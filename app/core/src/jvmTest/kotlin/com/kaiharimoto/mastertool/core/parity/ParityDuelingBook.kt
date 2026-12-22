package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Replay documents in the shape DuelingBook's page receives, made up from beginning to end: the players (Ada, Bo, Cy), the
 * cards, their numbers and every word are written here or drawn from [SplitMix]. None is anyone's duel.
 */
internal object ParityDuelingBook {
    /** One play of a document, by hand. */
    fun play(name: String, who: String? = null, more: JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject {
        put("play", name)
        who?.let { put("username", it) }
        more()
    }

    fun JsonObjectBuilder.log(public: String?, private: String? = null) = put("log", buildJsonObject { public?.let { put("public_log", it) }; private?.let { put("private_log", it) } })

    fun JsonObjectBuilder.card(name: String, serial: Int? = null) = put("card", buildJsonObject { put("name", name); serial?.let { put("serial_number", it) } })

    /** A document's player: their name and, when the record is numbered, their cards' numbers. */
    fun seat(name: String, start: Int? = null, main: Int = 0, extra: Int = 0): JsonObject = buildJsonObject {
        put("username", name)
        if (start != null) { put("start", start); put("main_total", main); put("extra_total", extra) }
    }

    fun doc(one: JsonObject, two: JsonObject, plays: List<JsonObject>, more: JsonObjectBuilder.() -> Unit = {}): String = buildJsonObject {
        put("action", "Duel"); put("format", "ar"); put("player1", one); put("player2", two); put("plays", JsonArray(plays)); more()
    }.toString()

    /** Card [id]'s made-up name: every eleventh holds a quoted letter of its own. */
    fun name(id: Int): String = when {
        id % 11 == 0 -> "Moth \"${'A' + id % 26}\""
        id % 5 == 0 -> "Copper Heron $id"
        else -> "Paper Lantern $id"
    }

    private val TABLE = listOf(
        "Normal Summon", "Set monster", "Set ST", "Activate ST", "Activate spell", "To ST", "Activate field spell", "Set field spell", "Activate field spell 2", "Activate pendulum left", "Activate pendulum right",
        "Set monster to ST from hand", "SS ATK from hand", "SS DEF from hand", "SS ATK from deck", "SS DEF from GY", "SS ATK from extra", "SS ATK", "To GY", "To GY from hand", "To grave from deck", "Mill", "Banish", "Banish FD", "Banish from grave",
        "To hand", "To hand 2", "To hand from grave", "To T deck", "To B deck", "To ED", "To ED FU", "To extra deck", "Draw card", "Flip", "Flip summon", "Flip monster", "To ATK", "To DEF", "Turn face-down", "Change control",
        "Reveal", "Reveal card from hand", "Move", "Target card", "Add counter", "Remove counter", "Overlay", "OL ATK", "OL DEF from extra", "Attach", "Detach", "Attack", "Attack directly", "Life points", "Coin", "Die", "Shuffle deck", "Shuffle hand",
        "Summon token", "Remove token", "Declare", "Resolve effect", "Attach top card from deck 2",
    )
    private val ORDINARY = listOf("Normal Summon", "Set ST", "Activate ST", "SS ATK from hand", "SS ATK from deck", "To GY", "To hand", "Banish", "SS DEF from GY", "Set monster", "Draw card", "Target card")
    private val TALK = listOf("Duel message", "Message", "Watcher message")
    private val NOISE = listOf("Add watcher", "Thinking", "Good", "RPS", "Pick first", "Show deck", "Permission granted", "")
    private val ZONES = listOf("M-1", "M-2", "M-3", "M-4", "M-5", "M2-3", "M2-1", "S-1", "S-2", "S-5", "S2-4", "F-1", "F-2", "Left EMZ", "Right EMZ", "left Extra Monster Zone", "m-3", "M-6", "", "somewhere")

    /**
     * A duel of [games] games drawn from [seed], [length] plays a game: ordinary turns with odd plays between them.
     * [numbered]: the document carries its cards' numbers. [among]: the only plays it draws from, when it draws from few.
     */
    fun made(seed: Long, games: Int = 2, length: Int = 40, numbered: Boolean = true, wild: Boolean = false, among: List<String>? = null): String {
        val r = SplitMix(seed)
        fun <T> pick(xs: List<T>): T = xs[r.below(xs.size)]
        val names = listOf("Ada", "Bo")
        val main = 12 + r.below(6)
        val extra = 3 + r.below(3)
        var base = 100
        fun one(k: Int) = seat(names[k], if (numbered) base + k * 100 else null, main, extra)
        val first = one(0) to one(1)
        val plays = ArrayList<JsonObject>()
        var turn = r.below(2)
        for (g in 0 until games) {
            if (g > 0) {
                base += 1000
                plays += play(pick(listOf("Begin next duel", "Back to RPS"))) {
                    // A later game's document may name its players the other way round, or not deal again.
                    when (r.below(3)) { 0 -> { put("player1", one(0)); put("player2", one(1)) }; 1 -> { put("player1", one(1)); put("player2", one(0)) }; else -> base -= 1000 }
                }
            }
            var seconds = 0
            var phase = 0
            plays += play("RPS", "Ada")
            if (r.below(2) == 0) plays += play("Pick first", names[turn]) { log("${names[turn]} chose to go first") }
            if (r.below(3) > 0) plays += play("Start turn", names[turn])
            repeat(length) { i ->
                seconds += r.below(9)
                val who = if (r.below(6) == 0) names[1 - turn] else names[turn]
                val seat = names.indexOf(who)
                val roll = r.below(20)
                fun id(): Int = base + (if (r.below(12) == 0) 1 - seat else seat) * 100 + r.below(main + extra + if (wild) 3 else 0)
                when {
                    roll == 0 -> plays += play(pick(TALK), pick(listOf("Ada", "Bo", "Cy"))) { put(pick(listOf("message", "text", "msg")), pick(listOf("I keep \"${name(id())}\" here", "thinking\nout loud", "  ", "ok"))); put("seconds", seconds) }
                    roll == 1 -> plays += play(pick(NOISE), who)
                    roll in 2..4 -> {
                        val at = listOf("DP", "SP", "M1", "BP", "M2", "EP")
                        phase = (phase + 1 + r.below(2)).coerceAtMost(5)
                        plays += play("Enter ${at[phase]}", names[turn]) { put("seconds", seconds); if (r.below(2) == 0) log("Entered ${at[phase]}") }
                    }
                    roll == 5 && i > 3 -> {
                        plays += play("End turn", names[turn]) { if (r.below(2) == 0) log("${names[turn]} ended their turn") }
                        turn = 1 - turn; phase = 0
                        when (r.below(3)) { 0 -> plays += play("Start turn", names[turn]); 1 -> plays += play("Enter DP", names[turn]) { log("Entered Draw Phase") } }
                        val u = id()
                        plays += play("Draw card", names[turn]) { put("id", u); log("Drew a card", "Drew \"${name(u)}\""); if (r.below(2) == 0) card(name(u), 900_000_000 + u) }
                    }
                    else -> {
                        val key = pick(among ?: if (wild || r.below(3) == 0) TABLE else ORDINARY)
                        val u = id()
                        plays += play(if (r.below(9) == 0) key.uppercase() else key, who) {
                            put("seconds", if (r.below(7) == 0) JsonPrimitive("$seconds.5") else JsonPrimitive(seconds))
                            when (key) {
                                "Overlay", "OL ATK", "OL DEF from extra", "Attach", "Attach top card from deck 2" -> { put("start_id", u); put("end_id", id()) }
                                "Attack", "Attack directly" -> { put("attacking_id", u); if (r.below(3) > 0) put("attacked_id", id()) }
                                "Life points" -> if (r.below(2) == 0) put("amount", -100 * r.below(30)) else put("life", 8000 - 700 * r.below(13))
                                "Coin" -> put("result", pick(listOf(JsonPrimitive(true), JsonPrimitive("heads"), JsonPrimitive("Tails"), JsonPrimitive(1), JsonPrimitive(0))))
                                "Die" -> put("result", r.below(8))
                                "Add counter", "Remove counter" -> { put("id", u); if (r.below(2) == 0) put("total", r.below(4)) }
                                "Summon token", "Remove token" -> put("id", base + 900 + r.below(2))
                                "Shuffle deck", "Shuffle hand" -> Unit
                                else -> if (r.below(15) > 0) put(if (r.below(10) == 0) "start_id" else "id", if (r.below(12) == 0) JsonPrimitive(" $u ") else JsonPrimitive(u))
                            }
                            if (r.below(4) > 0) put("zone", pick(ZONES))
                            if (key.startsWith("SS")) put("position", pick(listOf("atk", "Def", "FD def", "set", "")))
                            if (key == "To DEF") put("face_down", r.below(2) == 0)
                            if (r.below(3) > 0) card(if (r.below(9) == 0) " " else name(u), if (r.below(2) == 0) 900_000_000 + u else r.below(2))
                            when (r.below(6)) {
                                0 -> log("$key \"${name(u)}\" from hand")
                                1 -> log("$key a card from their hand", "$key \"${name(u)}\" from hand to ${pick(ZONES)}")
                                2 -> log("$key \"${name(u)}\", targeting \"${name(id())}\"")
                                3 -> put("log", "$who $key \"${name(u)}\" from deck")
                                4 -> put("public_log", "Top card of the deck:\n\"${name(u)}\"")
                                else -> if (r.below(2) == 0) log("", "")
                            }
                        }
                    }
                }
            }
            if (r.below(3) > 0) plays += play(pick(listOf("Admit defeat", "Game loss", "Quit duel", "Match loss")), pick(names)) else plays += play("Resolve effect", pick(names)) { log("${pick(names)} surrendered") }
        }
        return doc(first.first, first.second, plays)
    }

    private val A = "Paper Lantern 1"
    private val B = "Moth \"C\""

    /** Documents by hand: each shape the reader forgives, and what is not a replay. */
    val written: List<String> = listOf(
        "", " ", "not json", "[]", "{}", "null", "{\"action\":\"Error\",\"message\":\"Replay does not exist\"}", "{\"action\":\"error\"}", "{\"action\":\"ERROR\",\"message\":\" \"}", "{\"action\":\"Error\",\"message\":null}",
        "{action:Duel,player1:{username:Ada},player2:{username:Bo},plays:[{play:\"Normal Summon\",username:Ada,log:\"Summoned \\\"$A\\\"\"}]}",
        doc(seat("Ada"), seat("Bo"), emptyList()),
        doc(seat("Ada"), seat("Bo"), listOf(play("RPS", "Ada"), play("Countdown"))),
        doc(seat("Ada"), seat("Bo"), listOf(
            play("RPS", "Ada"), play("Pick first", "Ada") { log("Ada chose to go first") }, play("Duel message", "Ada") { put("message", "Going first, \"$A\" line") }, play("Enter M1", "Ada") { put("seconds", 4); log("Entered Main Phase 1") },
            play("Normal Summon", "Ada") { card(A); log("Normal Summoned \"$A\" to M-3"); put("seconds", 5.5) }, play("Activate", "Bo") { log("Activated \"$B\" from hand, then \"Heron\".") }, play("Add watcher", "Cy"), play("Enter EP", "Ada"), play("End turn", "Ada"),
            play("Enter DP", "Bo") { log("Entered Draw Phase") }, play("Draw card", "Bo") { log("Drew a card", "Drew \"$B\"") }, play("Admit defeat", "Bo"), play("Begin next duel"), play("Enter dp", "Bo"), play("Enter DP", "Bo"), play("Set ST", "Bo") { put("cards", buildJsonArray { add(buildJsonObject { put("name", A) }); add(buildJsonObject { put("name", A) }); add(JsonPrimitive(3)); add(buildJsonObject { put("name", " ") }) }) },
            play("Enter SP", "Ada"), play("Resolve", "Ada") { log("Ada surrendered") }, play("Resolve", "Cy") { log("Cy conceded") },
        )),
        // A turn ended by the log's own words; a draw phase by its words; a loser who is no player.
        doc(seat("Ada"), seat("Bo"), listOf(
            play("Note", "Bo") { log("He entered the draw phase") }, play("Set ST", "Bo") { log("Bo Set a card") }, play("Say", "Bo") { log("Bo ended his turn") }, play("Watcher message", "Cy") { put("text", "nice") }, play("Set ST", "Bo") { log("Bo Set another") },
            play("Enter DP", "Ada"), play("Enter DP", "Ada"), play("x", "Ada") { log("Enter draw   phase") }, play("Resolve", "Cy") { log("Cy admitted defeat") },
        )),
        // No player named on a play, words with no play, `type` and `player` for the names, a log that is a word, a null log.
        doc(seat("Ada"), seat("Bo"), listOf(
            play("Enter M1"), buildJsonObject { put("type", " Set ST "); put("player", "Ada"); put("private_log", "Set \"$A\""); put("public_log", "Set a card") }, buildJsonObject { put("user", "Bo"); put("log", "Bo did \"$A\" and \"${A.uppercase()}\"") },
            buildJsonObject { put("username", "Bo") }, buildJsonObject { put("play", "message"); put("username", "Bo") }, buildJsonObject { put("play", "message"); put("msg", "hey") }, play("Flip", "Ada") { put("log", kotlinx.serialization.json.JsonNull); card(A) }, play("Loss", "Ada") { put("seconds", "soon") },
        )),
        // Plays with no words: the logs read instead, however deep, the plays' chat kept or the logs' own.
        doc(seat("Ada"), seat("Bo"), listOf(play("Set ST", "Ada"), play("Duel message", "Bo") { put("message", "hm") })) { put("logs", buildJsonArray { add(buildJsonObject { put("one", buildJsonArray { add(buildJsonObject { put("username", "Ada"); put("public_log", "Set a card"); put("private_log", "Set \"$A\"") }) }) }); add(JsonPrimitive("x")) }) },
        doc(seat("Ada"), seat("Bo"), listOf(play("Set ST", "Ada"), play("Duel message", "Bo") { put("message", "hm") })) { put("logs", buildJsonObject { put("a", buildJsonObject { put("play", "Message"); put("user", "Bo"); put("message", "mine") }); put("b", buildJsonObject { put("type", "Enter M1"); put("username", "Ada"); put("log", "Entered") }) }) },
        doc(seat("Ada"), seat("Bo"), listOf(play("Set ST", "Ada"))) { put("logs", buildJsonArray {}) },
        // One player, no player, four players.
        "{\"player1\":{\"username\":\"Ada\"},\"plays\":[{\"play\":\"Enter M1\",\"username\":\"Ada\"}]}", "{\"plays\":[{\"play\":\"Enter M1\",\"username\":\"Ada\"}]}",
        "{\"player1\":{\"username\":\"Ada\"},\"player2\":{\"username\":\"  \"},\"player3\":{\"username\":\"Cy\"},\"player4\":{\"username\":\"Ada\"},\"format\":7,\"plays\":[{\"play\":\"Enter M1\",\"username\":\"Cy\",\"public_log\":\"\\n Cy went\\nfirst \"},3]}",
        // A format of spaces alone.
        "{\"player1\":{\"username\":\"Ada\"},\"player2\":{\"username\":\"Bo\"},\"format\":\"  \",\"plays\":[{\"play\":\"Enter M1\",\"username\":\"Ada\"}]}",
        // Words only their own player saw, a card named in the words in another case, a player named late, and a card played by no one.
        doc(seat("Ada"), seat("Bo"), listOf(
            play("Enter M1", "Ada"), play("Draw card", "Ada") { log(null, "Drew \"Copper Heron 77\"") }, play("Normal Summon", "Ada") { card(A); log("Summoned \"${A.uppercase()}\" and \"$B\"") }, play("Resolve", "Ada") { log("One card is shown to Ada") }, play("Resolve") { card("Nobody's Moth"); log("A card moved") },
            play("End turn", "Ada"), play("Enter DP", "Bo"), play("Set ST", "Bo") { card(B) }, play("End turn", "Bo"), play("Enter DP", "Ada"), play("Set ST", "Ada") { card("Late Lantern") }, play("Admit defeat", "Bo"),
        )),
        // Names in quotes: closed by a stop, a bracket, a dash, the end; too short, too long, over a line.
        doc(seat("Ada"), seat("Bo"), listOf(play("Resolve", "Ada") { log("\"A\" \"Ab\" (\"In brackets\") [\"Boxed\"] \"Dashed\"-x \"Stuck\"x \"$B\", \"Moth \"CDEF\"\" \"over\nline\" \"" + "y".repeat(80) + "\" \"" + "z".repeat(81) + "\" \"Owner\"'s \"Curly\"\u2019s \"End\"") })),
    )

    /** Short duels of a few kinds of play each, so that one play meets what another left, some of them shaken after. */
    fun stirred(): List<String> = ParityStir.drawn("duels") { r ->
        val among = List(3 + r.below(9)) { TABLE[r.below(TABLE.size)] }
        val t = made(r.next(), games = 1 + r.below(6) / 5, length = 8 + r.below(16), numbered = r.below(3) > 0, wild = r.below(2) == 0, among = among)
        if (r.below(2) == 0) t else ParityStir.document(r, t, 1 + r.below(5))
    }

    /** Made duels, numbered and not. */
    val drawn: List<String> = (1L..14L).map { made(it, games = 1 + (it % 3).toInt(), length = 24 + (it % 4).toInt() * 12, numbered = it % 4 != 0L, wild = it % 3 == 0L) }
}

package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** More of the duel's tools: a turn solved from a Main Phase, a move put into the past that undoes a later one, what may not be reached, and long logs. */
object DuelMoreScenes {
    private val decks = listOf(
        Kept("deck-plain", "Plain", Deck(codes(1, 1, 2, 2, 4, 4, 1, 2, 4, 1, 2, 4), codes(8, 9), emptyList()), null, BEGAN),
        Kept("deck-snares", "Snares", Deck(codes(7, 7, 7, 14, 14, 4, 4, 4, 1, 1, 7, 14), codes(9), emptyList()), null, BEGAN + DAY),
    )
    private fun table(change: (DuelPrefs) -> DuelPrefs = { it }) = NeuePreferences().let { it.copy(duel = change(it.duel)) }
    private fun seat(name: String, deck: Kept?) = if (deck == null) SeatSetup(name) else SeatSetup(name, deck.deck.main.map { it.value }, deck.deck.extra.map { it.value }, deck.id, deck.name)
    private fun dealt(first: Int = 1, seed: Long = 7L, theirs: Kept = decks[1], mine: Kept = decks[0]) = DuelGame.start(DuelHeader("duel-1", seed, listOf(seat("The person", theirs), seat("Ai", mine)), first = first, created = BEGAN), BEGAN)
    private fun current(game: DuelGame) = "duel/current.json" to DuelCodec.encode(game.record())
    private fun act(vararg ops: String, more: List<Pair<String, Any?>> = emptyList()) = call("duel_act", "ops" to ops.toList(), "pace_ms" to 0, *more.toTypedArray())
    private fun plain(n: Int, name: String) = "effects/${id(n).value}.json" to FxCodec.encode(CardScript(id(n).value, name = name))
    private val written = mapOf(plain(1, "Lantern Warden"), plain(2, "Lantern Keeper"), plain(4, "Tidecaller Nix"), plain(14, "Ash of Lanterns"))

    private val solving = Scene(
        "a turn solved from a Main Phase", decks, "deck-plain", session = chat(), settings = table(), files = mapOf(current(dealt())) + written,
        calls = listOf(act("m1"), call("duel_solve", "budget" to 1_000), call("duel_solve", "budget" to 1), call("duel_solve", "budget" to 3_000), call("duel_search", "strength" to "fast"), act("s h1"), call("duel_solve", "budget" to 2_000), act("m2"), call("duel_solve", "budget" to 2_000)),
    )
    private val known = Scene(
        "a second turn solved with everything known", decks, "deck-plain", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiBothSeats = true) }, files = mapOf(current(dealt(first = 0, seed = 11L))) + written,
        calls = listOf(act("m1", "s h1", "end", more = listOf("seat" to 0)), act("draw", "m1"), call("duel_solve", "budget" to 2_000), call("duel_moves"), call("duel_moves", "card" to "h1")),
    )
    /** What Ai asks across its own table: its hidden cards stay out of the question, its answers, the art and what it heard. */
    private fun asking(name: String, seat: Int) = Scene(
        name, decks, "deck-plain", page = Page.DUEL, session = chat(AiSession.MODE_DUEL), settings = table { it.copy(aiSeat = seat) }, files = mapOf(current(dealt())),
        calls = listOf(
            // Read first: until the page or a tool of the table has given it the pool, Kotlin knows no name to hide.
            call("duel_state"), call("ask_user", "question" to "I hold Lantern Keeper. Do you respond?", "options" to listOf("Yes, to Lantern Keeper", "Yes, to Tidecaller Nix", "No"), "cards" to listOf("Lantern Keeper", "Tidecaller Nix", "Snare of Echoes", "Gate Runner"), "heard" to listOf("You fear Lantern Keeper", " ", "You wait"), says = listOf("Yes, to a card")),
            call("ask_user", "question" to "Lantern Warden?", "options" to listOf("Lantern Warden", "Lantern Keeper", "One", "Two", "Three", "Four", "Five"), says = listOf("One")), act("m1", "s h1"), call("ask_user", "question" to "Lantern Keeper is summoned. Lantern Warden waits.", "options" to listOf("no RESPONSE", "Lantern Warden"), "multiple" to true, says = listOf("no RESPONSE")),
            call("ask_user", "question" to "Many heard", "options" to listOf("a"), "heard" to (1..9).map { "Heard $it" }, "cards" to listOf("Lantern Warden", "Lantern Keeper", "Quiet Harbour", "Gate Runner", "Star Pike", "Snare of Echoes", "Ash of Lanterns", "Tidecaller Nix"), says = listOf("a very long answer that goes on past what a line of the summary holds, and then a little further, to be sure of it")),
        ),
    )
    private val idle = Scene("a turn with nothing in it", decks, "deck-snares", session = chat(), settings = table(), files = mapOf(current(dealt(mine = Kept("deck-field", "Quiet", Deck(codes(7, 7, 7, 7, 7, 7), emptyList(), emptyList()), null, BEGAN)))), calls = listOf(act("m1"), call("duel_solve", "budget" to 1_000)))

    private val past = Scene(
        "moves put into the past", decks, "deck-plain", session = chat(), settings = table { it.copy(aiBothSeats = true) }, files = mapOf(current(dealt())),
        calls = listOf(
            act("m1", "s h1 m3", "e h2 m1", "ep"), act("g h1", more = listOf("at" to "t1 dp")), call("duel_log"), act("g m3", more = listOf("at" to "t1 m1")), act("end"), act("draw", "m1", "s h1 m2", "e h2 s1", more = listOf("seat" to 0)), act("g oh1", more = listOf("at" to "t1 m1")), act("b os1", more = listOf("at" to "t2 m1")), act("say Tidecaller Nix is here", more = listOf("at" to "t1 m1")), act("draw; draw", "lp -5", more = listOf("at" to "t1 dp")),
            call("duel_log"), call("duel_state"), act("lp -100", more = listOf("at" to "t1 m1", "seat" to 0)), call("duel_log", "count" to 3),
        ),
    )
    private val reached = Scene(
        "what may not be reached", decks, "deck-plain", session = chat(), settings = table(), files = mapOf(current(dealt())),
        calls = listOf(act("m1"), act("end")) + listOf("r oh1", "h oh1", "s oh1", "t oh1", "a oh1", "g oh1").flatMap { listOf(act(it), act(it, more = listOf("at" to "t1 m1"))) } + listOf(call("duel_log"), call("duel_state")),
    )
    private val saying = Scene(
        "what Ai says", decks, "deck-plain", session = chat(), settings = table(), files = mapOf(current(dealt())),
        calls = listOf(act("say Tidecaller Nix, Lantern Warden, Lantern Keeper"), act("CHAT Tidecaller Nix, Lantern Warden, Lantern Keeper"), act("  Note  Tidecaller Nix, Lantern Warden, Lantern Keeper  "), act("lock Tidecaller Nix, Lantern Warden, Lantern Keeper"), act("say"), act("", "\t", "lp -1"), call("duel_log"), call("duel_state")),
    )
    private val fields = Scene(
        "cards set and looked at", decks, "deck-plain", session = chat(), settings = table { it.copy(aiKnowledge = "auto", aiBothSeats = true) }, files = mapOf(current(dealt(first = 0))),
        calls = listOf(
            act("m1", "s h5", "e h1 s1", "e h2 s2", more = listOf("seat" to 0)), act("e h1 m1"), call("duel_peek", "what" to "their_set", "reason" to "To see."), call("duel_peek", "what" to "their_deck_top", "reason" to "One."), call("duel_peek", "what" to "their_deck_top", "count" to 0, "reason" to "None."), call("duel_peek", "what" to "their_deck_top", "count" to 2, "reason" to "Two."),
            call("duel_peek", "what" to "their_deck_top", "count" to 10, "reason" to "Ten."), call("duel_peek", "what" to "their_hand", "reason" to " "), call("duel_moves", "card" to "Lantern"), call("duel_moves", "card" to "Tidecaller"), call("duel_moves", "card" to "o"),
        ),
    )
    private val long = Scene(
        "a long log", decks, "deck-plain", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiBothSeats = true) }, files = mapOf(current(dealt())),
        calls = List(9) { act(*Array(50) { "lp -1" }) } + listOf(call("duel_log"), call("duel_log", "count" to 39), call("duel_log", "count" to 400), call("duel_log", "count" to 401), call("duel_log", "count" to 1), call("duel_log", "count" to -4)),
    )

    private val kept = """{"combos":[{"id":"c-1","name":"First light","needs":["Tidecaller Nix"," "],"steps":["s nix m1","ep"],"notes":" "},{"id":"c-1","name":"The same id","needs":[],"steps":["draw"]},{"id":"c-2","name":"Out of reach","needs":["Star Pike","Gate Runner"],"steps":["s star pike"]},{"id":"c-3","name":"Bare","needs":[" "],"steps":["draw"]}]}"""
    private val combos = Scene(
        "another seat's combos", decks, "deck-plain", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiPace = 0) }, files = mapOf(current(dealt()), "duel/combos/deck-plain.json" to kept, "duel/combos/deck-snares.json" to kept),
        calls = listOf(
            call("duel_combo", "action" to "run", "combo_id" to "c-1", "seat" to 0), call("duel_combo", "action" to "list", "seat" to 0), call("duel_combo", "action" to "get", "combo_id" to "c-1"), call("duel_combo", "action" to "run", "combo_id" to "c-2"), call("duel_combo", "action" to "save", "steps" to listOf("g #x", "draw")), call("duel_combo", "action" to "save", "steps" to listOf("draw", "#1x")), call("duel_combo", "action" to "save", "steps" to listOf("12# draw")),
            call("duel_combo", "action" to "save", "steps" to listOf("a # b #2")), act("m1", "s h1", "e h2"), call("duel_combo", "action" to "record", "name" to "Two"), call("duel_combo", "action" to "record", "to_entry" to 1), call("duel_combo", "action" to "record", "from_entry" to 4, "to_entry" to 5), call("duel_combo", "action" to "record", "from_entry" to 5, "to_entry" to 6), call("duel_combo", "action" to "record", "from_entry" to 6, "to_entry" to 2), call("duel_combo", "action" to "record", "seat" to 0), call("duel_combo", "action" to "record", "seat" to 0, "from_entry" to 4), call("duel_combo", "action" to "list"),
        ),
    )
    private val theirs = Scene("both seats' combos", decks, "deck-plain", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiBothSeats = true) }, files = mapOf(current(dealt()), "duel/combos/deck-snares.json" to kept.replace("\"Tidecaller Nix\",", "")), calls = listOf(call("duel_combo", "action" to "run", "combo_id" to "c-1", "seat" to 0, "pace_ms" to 0), call("duel_combo", "action" to "run", "combo_id" to "c-3", "seat" to 0, "pace_ms" to 0), call("duel_combo", "action" to "run", "combo_id" to "c-3", "pace_ms" to 0)))

    private fun result(n: Int) = "duel/records/rec-$n.json" to """{"id":"rec-$n","duel":"rec-$n","ended":${BEGAN + n * DAY / 2 - 1},"seats":[{"name":" ","deckName":" ","player":"person"},{"name":"Ai","deckName":"Embers","player":"ai"}],"winner":${n % 2},"how":"life","turns":$n,"ai":{"seat":1,"knows":"self"}}"""
    private val records = Scene(
        "two hundred records", decks, "deck-plain", session = chat(), settings = table(), files = ((1..202) + 610).associate(::result),
        calls = listOf(call("duel_records", "action" to "list"), call("duel_records", "action" to "list", "count" to 0), call("duel_records", "action" to "list", "count" to 2), call("duel_records", "action" to "list", "count" to 199), call("duel_records", "action" to "list", "count" to 300), call("duel_records", "action" to "summary"), call("duel_ruling", "action" to "list"), call("duel_ruling", "action" to "save", "text" to "It stays.", "card" to "Tidecaller"), call("duel_ruling", "action" to "save", "text" to "By its number.", "card" to "${id(1).value}")),
    )
    private val empty = Scene("nothing finished yet", decks, "deck-plain", session = chat(), settings = table(), calls = listOf(call("duel_records", "action" to "list"), call("duel_records", "action" to "summary"), call("duel_ruling", "action" to "list")))
    private val watched = Scene(
        "watches as they are made", decks, "deck-plain", session = chat(), settings = table(), files = mapOf(current(dealt())),
        calls = listOf(call("duel_watch", "action" to "set", "on" to listOf("summon"), "card" to "warden", "at_least" to 2), call("duel_watch", "action" to "set", "on" to listOf("attack")), call("duel_watch", "action" to "list"), call("duel_watch", "action" to "clear", "id" to 0), call("duel_watch", "action" to "list")),
    )

    private fun setting(name: String, vararg input: Pair<String, Any?>, ai: Boolean = true, change: (DuelPrefs) -> DuelPrefs = { it }) =
        Scene("a duel dealt: $name", decks, "deck-plain", session = chat(), settings = table(change).let { it.copy(ai = it.ai.copy(enabled = ai)) }, calls = listOf(call("duel_setup", *input)))
    private val setups = listOf(
        setting("with a roll", "opponent_deck_id" to "deck-snares", change = { it.copy(openingRoll = true) }), setting("without a roll", "deck_id" to "deck-snares", change = { it.copy(openingRoll = false) }), setting("alone with a roll", "solo" to true, change = { it.copy(openingRoll = true) }),
        setting("alone at the first seat", "solo" to true, change = { it.copy(aiSeat = 0, names = listOf("Rowan", "Wren")) }), setting("at the first seat", change = { it.copy(aiSeat = 0, names = listOf("Rowan", "Wren")) }), setting("at the second seat", change = { it.copy(names = listOf("Rowan", "Wren")) }), setting("with Ai put away", ai = false, change = { it.copy(names = listOf("Rowan", "Wren")) }),
    )

    val scenes = listOf(solving, known, idle, reached, asking("a question across the table", 1), asking("a question from the first seat", 0), past, saying, fields, long, combos, theirs, records, empty, watched) + setups
}

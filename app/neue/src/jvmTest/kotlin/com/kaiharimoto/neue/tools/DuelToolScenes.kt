package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the tools of the duel table are asked, on duels dealt from one seed. */
object DuelToolScenes {
    private val decks = listOf(
        Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2, 2, 3, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4)), null, BEGAN),
        Kept("deck-field", "Embers of the field", Deck(codes(4, 4, 4, 1, 2, 7, 7, 7, 13, 5), codes(9), emptyList()), null, BEGAN + DAY),
        Kept("deck-field-2", "Embers of the field, again", Deck(codes(4, 4, 4), emptyList(), emptyList()), null, BEGAN + 2 * DAY),
        Kept("deck-empty", "Empty", Deck(emptyList(), codes(8), emptyList()), null, BEGAN + 3 * DAY),
    )

    private fun table(change: (DuelPrefs) -> DuelPrefs = { it }) = NeuePreferences().let { it.copy(duel = change(it.duel)) }

    private fun seat(name: String, deck: Kept?) = if (deck == null) SeatSetup(name) else SeatSetup(name, deck.deck.main.map { it.value }, deck.deck.extra.map { it.value }, deck.id, deck.name)

    private fun dealt(solo: Boolean = false, first: Int = 1, seed: Long = 7L) =
        DuelGame.start(DuelHeader("duel-1", seed, listOf(seat("The person", decks[0]), seat("Ai", decks[1].takeIf { !solo })), first = first, solo = solo, created = BEGAN), BEGAN)

    private fun current(game: DuelGame) = "duel/current.json" to DuelCodec.encode(game.record())

    private fun act(vararg ops: String, more: List<Pair<String, Any?>> = emptyList()) = call("duel_act", "ops" to ops.toList(), "pace_ms" to 0, *more.toTypedArray())

    private val every = arrayOf(
        "duel_state", "duel_moves", "duel_solve", "duel_act", "duel_peek", "duel_log", "duel_setup", "duel_combo", "duel_ruling", "duel_watch",
        "duel_records", "duel_review", "duel_search", "duel_opponent",
    )

    private val none = Scene(
        "no duel at all", decks, "deck-lanterns", session = chat(),
        calls = every.filter { it != "duel_setup" }.flatMap { badly(it) } + listOf(
            act("draw"), call("duel_combo", "action" to "record"), call("duel_combo", "action" to "run"), call("duel_opponent", "clear" to true), call("duel_watch", "action" to "list"),
            call("duel_peek", "what" to "their_hand", "reason" to "x"), call("duel_combo", "action" to "list"),
        ),
    )
    private val unsaved = Scene("no deck to keep a combo with", decks, session = chat(), calls = listOf(call("duel_combo", "action" to "list"), call("duel_combo", "action" to "list", "deck_id" to "deck-field")))

    private val reading = Scene(
        "a table read", decks, "deck-lanterns", session = chat(), settings = table(), files = mapOf(current(dealt())),
        calls = listOf(
            call("duel_state"), call("duel_state", "perspective" to "full"), call("duel_state", "seat" to 0, "perspective" to "opponent"), call("duel_moves"), call("duel_moves", "limit" to 1), call("duel_moves", "limit" to "all"),
            call("duel_moves", "card" to "Tidecaller Nix"), call("duel_moves", "card" to "h1"), call("duel_moves", "card" to "Lantern Warden"), call("duel_moves", "card" to "zzzz"), call("duel_moves", "card" to " "),
            call("duel_log"), call("duel_log", "count" to 2), call("duel_log", "perspective" to "full", "count" to 0),
            call("duel_peek", "what" to "their_hand", "reason" to "To know."), call("duel_solve"), call("duel_solve", "budget" to 5), call("duel_search", "seat" to 0),
        ),
    )

    private val moving = Scene(
        "a table moved", decks, "deck-lanterns", session = chat(), settings = table(), files = mapOf(current(dealt())),
        calls = listOf(
            act(), act(" "), act("fly away"), act("s h1", "fly away"), act("s h9"), act(*Array(401) { "lp -1" }),
            act("s h1 m3"), act("say I hold Tidecaller Nix and Snare of Echoes", "note nothing", "lock no Specials"), act("lp -500", "lp opp /2"), act("draw; mill 1"),
            act("s h1", more = listOf("seat" to 0)), act("bp", "m2"), act("gy om1"), act("shuffle", "coin", "dice"),
            act("set h1", more = listOf("at" to "t1 m1")), act("draw", more = listOf("at" to "t1 dp")), act("draw", more = listOf("at" to "then")), act("draw", more = listOf("at" to "t9 ep")), act("fly", more = listOf("at" to "t1 dp")), act("lp -100", more = listOf("at" to "t1 sp")),
            call("duel_state"), act("end"), act("draw"), call("duel_log"), call("duel_state"), call("duel_act", "ops" to listOf("lp -1", "lp -2"), "pace_ms" to 30), call("duel_moves"),
        ),
    )

    private val both = Scene(
        "both seats, everything known", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiBothSeats = true, aiSeat = 0) }, files = mapOf(current(dealt(first = 0))),
        calls = listOf(
            call("duel_state"), call("duel_state", "perspective" to "self"), call("duel_state", "seat" to 1, "perspective" to "auto"), call("duel_state", "perspective" to "sideways"), call("duel_log", "seat" to 1, "perspective" to "self"),
            act("s h1"), act("s h1 m2", more = listOf("seat" to 1)), act("fly", more = listOf("seat" to 1)), act("end"), call("duel_state"),
            // Another seat's line, which the tool may be told of (B698).
            call("duel_combo", "action" to "record", "name" to "Mine"), call("duel_combo", "action" to "record", "name" to "Theirs", "seat" to 1), call("duel_combo", "action" to "list"), call("duel_combo", "action" to "list", "seat" to 1),
        ),
    )

    private val peeking = Scene(
        "looking when it matters", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiKnowledge = "auto") }, files = mapOf(current(dealt())),
        calls = listOf(
            call("duel_state"), call("duel_peek", "what" to "their_hand"), call("duel_peek", "what" to "their_shoes", "reason" to "x"),
            call("duel_peek", "what" to "their_hand", "reason" to "Before I play Tidecaller Nix."), call("duel_peek", "what" to "their_set", "reason" to "To be sure."),
            call("duel_peek", "what" to "their_deck_top", "count" to 3, "reason" to "To count."), call("duel_peek", "what" to "my_deck_top", "count" to 99, "reason" to "To plan."), call("duel_log"), call("duel_state"),
        ),
    )

    private val alone = Scene(
        "one player's table", decks, "deck-lanterns", session = chat(), settings = table(), files = mapOf(current(dealt(solo = true, first = 0))),
        calls = listOf(call("duel_state"), call("duel_moves"), call("duel_search"), call("duel_watch", "action" to "set", "on" to listOf("summon")), act("s h1", more = listOf("seat" to 1)), call("duel_combo", "action" to "record", "name" to "Opener"), call("duel_combo", "action" to "list")),
    )

    private val kept = """{"combos":[{"id":"c-1","name":"First light","deckId":"deck-field","needs":["Tidecaller Nix"],"steps":["s nix m1","ep"],"notes":"Slowly."},{"id":"c-2","name":"Out of reach","needs":["Star Pike"],"steps":["s star pike"]},{"id":"c-3","name":"Nothing needed","steps":["draw","say done"]}]}"""
    private val combos = Scene(
        "combos", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiPace = 0) }, files = mapOf(current(dealt()), "duel/combos/deck-field.json" to kept, "duel/combos/deck-lanterns.json" to "{"),
        calls = badly("duel_combo", "action" to 4) + listOf(
            call("duel_combo", "action" to "list"), call("duel_combo", "action" to "get", "combo_id" to "c-1"), call("duel_combo", "action" to "get"), call("duel_combo", "action" to "get", "combo_id" to "c-9"),
            call("duel_combo", "action" to "save"), call("duel_combo", "action" to "save", "steps" to listOf("s #12")), call("duel_combo", "action" to "save", "steps" to listOf("draw", " "), "name" to "New", "needs" to listOf("Lantern Warden"), "notes" to "Soon."),
            call("duel_combo", "action" to "save", "steps" to listOf("draw 2"), "combo_id" to "c-2"),
            call("duel_combo", "action" to "run"), call("duel_combo", "action" to "run", "combo_id" to "c-2"), call("duel_combo", "action" to "run", "combo_id" to "c-1"), call("duel_combo", "action" to "run", "combo_id" to "c-3"),
            call("duel_combo", "action" to "record"), call("duel_combo", "action" to "record", "from_entry" to 900), call("duel_combo", "action" to "record", "from_entry" to 0, "to_entry" to 400, "name" to "All of it", "notes" to "x"),
            call("duel_combo", "action" to "list"), call("duel_combo", "action" to "list", "deck_id" to "deck-lanterns"), call("duel_combo", "action" to "burn"),
        ),
    )

    /** In the duel's own conversation Ai sits across from the person: its own seat's deck's combos alone (B450). */
    private val across = Scene(
        "combos across the table", decks, "deck-lanterns", session = chat(AiSession.MODE_DUEL), settings = table { it.copy(aiPace = 0) }, files = mapOf(current(dealt()), "duel/combos/deck-field.json" to kept),
        calls = listOf(null, "deck-field", "deck-lanterns", "deck-gone").map { id -> if (id == null) call("duel_combo", "action" to "list") else call("duel_combo", "action" to "list", "deck_id" to id) } +
            listOf(call("duel_opponent", "deck_id" to "deck-lanterns"), call("duel_combo", "action" to "save", "steps" to listOf("draw"), "deck_id" to "deck-lanterns")),
    )

    private val around = Scene(
        "rulings, watches and the other deck", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiTriggers = false) }, files = mapOf(current(dealt()), "duel/rulings.json" to """{"rulings":[{"id":"r-1","text":"No free zone, no activation.","card":"Quiet Harbour"},{"id":"r-2","text":"Sleeves on."}]}"""),
        calls = badly("duel_ruling", "action" to 4) + badly("duel_watch", "action" to 4) + badly("duel_opponent", "name" to 4) + listOf(
            call("duel_ruling", "action" to "list"), call("duel_ruling", "action" to "save"), call("duel_ruling", "action" to "save", "text" to "It stays.", "card" to "Tidecaller"), call("duel_ruling", "action" to "save", "text" to "It goes.", "card" to "Nobody"), call("duel_ruling", "action" to "save", "text" to "Fine."),
            call("duel_ruling", "action" to "delete"), call("duel_ruling", "action" to "delete", "id" to "r-9"), call("duel_ruling", "action" to "delete", "id" to "r-1"), call("duel_ruling", "action" to "list"),
            call("duel_watch", "action" to "list"), call("duel_watch", "action" to "set"), call("duel_watch", "action" to "set", "on" to listOf("sneeze")), call("duel_watch", "action" to "set", "on" to listOf("summon", "activate"), "by" to "opponent", "at_least" to 3, "note" to "Nix."),
            call("duel_watch", "action" to "set", "on" to listOf("phase_leave"), "phase" to "main1", "once" to true, "until" to "turn"), call("duel_watch", "action" to "set", "on" to listOf("attack"), "phase" to "noon"), call("duel_watch", "action" to "set", "on" to listOf("attack"), "card" to "warden", "by" to "somebody"), call("duel_watch", "action" to "list"),
            act("end"), act("draw", more = listOf("seat" to 0)), call("duel_watch", "action" to "list"), call("duel_watch", "action" to "clear", "id" to 9), call("duel_watch", "action" to "clear", "id" to 1), call("duel_watch", "action" to "clear"),
        ) + (1..13).map { call("duel_watch", "action" to "set", "on" to listOf("draw"), "note" to "$it") } + listOf(
            call("duel_opponent", "name" to "embers of the FIELD"), call("duel_opponent", "name" to "embers"), call("duel_opponent", "name" to "again"), call("duel_opponent", "deck_id" to "deck-gone"), call("duel_opponent", "deck_id" to "deck-empty"), call("duel_opponent", "clear" to true), call("duel_opponent", "clear" to false),
        ),
    )

    /** A card whose own effect is said to be nothing more: enough to be summoned and to attack. */
    private fun plain(n: Int, name: String) = "effects/${id(n).value}.json" to FxCodec.encode(CardScript(id(n).value, name = name))
    private val written = mapOf(plain(1, "Lantern Warden"), plain(2, "Lantern Keeper"), plain(4, "Tidecaller Nix"), plain(14, "Ash of Lanterns"))

    private val solving = Scene(
        "a turn solved", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiSeat = 1) }, files = mapOf(current(dealt())) + written,
        calls = listOf(call("duel_solve"), call("duel_solve", "budget" to 1_000), call("duel_search", "strength" to "fast"), call("duel_opponent", "deck_id" to "deck-lanterns"), call("duel_search", "strength" to "fast", "seat" to 1), act("end"), call("duel_solve"), call("duel_search", "strength" to "fast")),
    )
    private val seen = Scene(
        "a turn solved with everything known", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiKnowledge = "full", aiStrength = "fast") }, files = mapOf(current(dealt(seed = 11L))) + written,
        calls = listOf(call("duel_solve"), call("duel_search"), call("duel_search", "seat" to 0)),
    )

    private val ways = listOf(Way("Battle Phase", 0.0), Way("End the turn", 38.6))
    private fun judged(at: Int, mark: Mark?, by: String = Provenance.PERSON) = Judged(at, 0, by, played = "End the turn", best = "Battle Phase", line = listOf("Battle Phase"), drop = if (mark == null) 0.0 else 38.6, mark = mark?.name, worlds = 8, turn = 3, phase = "Main 1", ways = ways)
    private val results = listOf(
        """{"id":"rec-1","duel":"rec-1","ended":${BEGAN},"seats":[{"name":"The person","deckName":"Lanterns","player":"person"},{"name":"Ai","deckName":"Embers of the field","player":"ai"}],"first":1,"firstBy":"roll","rolls":[[3,3],[5,9]],"chosenBy":"ai","winner":0,"how":"concede","turns":6,"ai":{"seat":1,"knows":"self","peeks":2},"eyes":"seat"}""",
        """{"id":"rec-2","duel":"rec-2","ended":${BEGAN + 40 * DAY},"seats":[{"name":"","player":"unknown"},{"name":"Somebody","player":"person"}],"winner":1,"turns":3,"net":true}""",
        """{"id":"rec-3","duel":"rec-1","ended":${BEGAN + 80 * DAY},"seats":[{"name":"The person","player":"person"},{"name":"Ai","player":"ai"}],"how":"draw","turns":9,"whatIf":true,"ai":{"seat":1,"knows":"full","forOther":1}}""",
        """{"id":"rec-4","duel":"rec-4","ended":${BEGAN + 120 * DAY},"seats":[{"name":"One","player":"ai","connection":"con-1","model":"example-large"},{"name":"Two","player":"ai"}],"how":"limit","turns":20,"kind":"ai-vs-ai","seed":5,"said":"The turn limit."}""",
        """{"id":"rec-5","duel":"rec-5","ended":${BEGAN + 160 * DAY},"seats":[{"name":"One","player":"person"}],"winner":3,"turns":2,"kind":"scripted"}""",
    )
    private val looking = Scene(
        "records and reviews", decks, "deck-lanterns", session = chat(), settings = table(),
        files = results.mapIndexed { n, r -> "duel/records/rec-${n + 1}.json" to r }.toMap() + mapOf(
            "duel/records/torn.json" to "{", "duel/replays/r1.json" to DuelCodec.encode(dealt().record().copy(name = "A long one", saved = BEGAN)),
            "duel/coach/r1.json" to ReviewCodec.encode(ReviewBook("r1", version = "v0", strength = "fast", at = BEGAN + DAY, played = BEGAN, decisions = listOf(judged(4, Mark.BLUNDER), judged(9, Mark.MISTAKE), judged(12, null), judged(13, Mark.INACCURACY, Provenance.AI)))),
            "duel/coach/gone.json" to ReviewCodec.encode(ReviewBook("gone", at = BEGAN + 60 * DAY, complete = false, decisions = listOf(judged(2, null)))),
        ),
        calls = badly("duel_records", "action" to 4) + badly("duel_review", "replay" to 4) + listOf(
            call("duel_records", "action" to "list"), call("duel_records", "action" to "list", "count" to 1), call("duel_records", "action" to "list", "what_ifs" to true, "person" to "the PERSON"), call("duel_records", "action" to "summary", "person" to "Somebody"), call("duel_records", "action" to "summary", "what_ifs" to true), call("duel_records", "action" to "burn"),
            call("duel_review", "replay" to "r1"), call("duel_review", "replay" to "r1", "all" to true), call("duel_review", "replay" to "gone"), call("duel_review", "replay" to "r9"),
        ),
    )

    /** The same duel's replay, kept and reviewed while it goes on: with Ai at its other seat, and without (B437). */
    private fun midway(name: String, game: DuelGame, first: List<Call> = emptyList(), change: (DuelPrefs) -> DuelPrefs = { it }) = Scene(
        name, decks, "deck-lanterns", session = chat(), settings = table(change),
        files = mapOf(
            current(game), "duel/replays/r1.json" to DuelCodec.encode(dealt().record().copy(name = "Kept in the middle", saved = BEGAN)),
            "duel/coach/r1.json" to ReviewCodec.encode(ReviewBook("r1", version = "v0", strength = "fast", at = BEGAN + DAY, played = BEGAN, decisions = listOf(judged(4, Mark.BLUNDER)))),
        ),
        calls = first + listOf(call("duel_review", "replay" to "r1"), call("drill", "kind" to "mistake", "action" to "next")),
    )
    private val still = listOf(
        midway("a review of the duel Ai plays", dealt()) { it.copy(aiPlays = true) }, midway("a review of a duel Ai has no seat in", dealt()),
        // Ai's seat turned off in the middle: the duel's own record says that Ai held one.
        midway("a review of a duel Ai played in till now", dealt(), listOf(act("s h1"))),
        midway("a review with one player's table in play", dealt(solo = true, first = 0)) { it.copy(aiPlays = true) },
    )

    /** The replay deleted while the duel goes on: its review stays, and names the duel itself (B437). */
    private val outlived = Scene(
        "a review whose replay is gone, of the duel Ai plays", decks, "deck-lanterns", session = chat(), settings = table { it.copy(aiPlays = true) },
        files = mapOf(
            current(dealt()),
            "duel/coach/r1.json" to ReviewCodec.encode(ReviewBook("r1", duel = "duel-1", at = BEGAN + DAY, decisions = listOf(judged(4, Mark.BLUNDER)))),
            "duel/coach/r2.json" to ReviewCodec.encode(ReviewBook("r2", duel = "duel-2", at = BEGAN + DAY, decisions = listOf(judged(4, Mark.BLUNDER)))),
        ),
        calls = listOf(call("duel_review", "replay" to "r1"), call("duel_review", "replay" to "r2"), call("drill", "kind" to "mistake", "action" to "next")),
    )

    private fun setting(name: String, vararg input: Pair<String, Any?>, change: (DuelPrefs) -> DuelPrefs = { it }) =
        Scene("a duel dealt: $name", decks, "deck-lanterns", session = chat(), settings = table(change), calls = listOf(call("duel_setup", *input)))
    private val setups = listOf(
        setting("as it stands"), setting("alone", "solo" to true), setting("against another", "opponent_deck_id" to "deck-field", change = { it.copy(names = listOf("Rowan", "opponent"), openingRoll = false) }),
        setting("no such deck", "deck_id" to "deck-gone"), setting("no such opponent", "opponent_deck_id" to "deck-gone"), setting("nothing to draw", "deck_id" to "deck-empty"),
    )

    private val odd = Scene("words that are none", decks, "deck-lanterns", session = chat(), files = mapOf(current(dealt())), calls = misshapen(*every.filter { it != "duel_setup" }.toTypedArray()))

    val scenes = listOf(odd, none, unsaved, reading, moving, both, peeking, alone, combos, across, around, solving, seen, looking, outlived) + still + setups
}

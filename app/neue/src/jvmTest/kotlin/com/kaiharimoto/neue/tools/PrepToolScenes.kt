package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.ReviewCodec
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.siding.Turn
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.banlists
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the tools of the Prep page and of Ai's stated chances are asked. */
object PrepToolScenes {
    private val siding = DeckSiding(
        listOf(
            Matchup("m-embers", "Embers of the field", "deck-field")
                .withPlan(Turn.FIRST, SidePlan(codes(14, 14), codes(7, 7), "They clear the field."))
                .withPlan(Turn.SECOND, SidePlan(codes(14, 12), codes(4))),
            Matchup("m-named", "Somebody's Golems"),
        ),
    )
    private val decks = listOf(
        Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4)), SidingCodec.write(DeckToolScenes.grouped, siding), BEGAN),
        Kept("deck-field", "Embers of the field", Deck(codes(3, 3, 3), emptyList(), codes(5)), null, BEGAN + DAY),
        Kept("deck-tide", "Tide", Deck(codes(4, 7, 7), codes(9), emptyList()), null, BEGAN + 2 * DAY),
        Kept("deck-spare", "Spare", Deck(codes(2, 2), emptyList(), emptyList()), null, BEGAN + 3 * DAY),
    )
    private val webs = WebLibrary(
        listOf(
            DeckWeb("web-1", "The regional", "Twenty tables.", listOf(WebEntry("deck-lanterns", mine = true, share = 10), WebEntry("deck-field", share = 20), WebEntry("deck-tide", share = 30), WebEntry("deck-gone", share = 5))),
            DeckWeb("web-2", "Empty", entries = listOf(WebEntry("deck-spare", mine = true))),
        ),
    )

    private fun game(n: Int, against: Int, round: Int? = null, event: String? = null, result: String = if (n % 3 == 0) "L" else "W", by: String? = null) = TestGame(
        "game-$n", BEGAN + n * DAY, "deck-lanterns",
        listOf("deck-field", "deck-tide", "Lanterns", "Somebody's Golems")[against], listOf("Embers of the field", "Tide", "Lanterns", "Somebody's Golems")[against],
        if (n % 2 == 0) TestGame.FIRST else TestGame.SECOND, game = n % 3 + 1, result = result,
        minutes = if (against == 1) 21 else if (n % 4 == 0) 12 else null, round = round, eventId = event, by = by,
    )

    private val games = (0 until 9).map { game(it, 0) } + (9 until 16).map { game(it, 1) } + (16 until 19).map { game(it, 2) } + game(19, 3, result = TestGame.DRAW) +
        listOf(game(30, 0, 1, "ev-past"), game(31, 0, 1, "ev-past", "W"), game(32, 1, 2, "ev-past"), game(33, 1, 2, "ev-past", "L"), game(34, 3, 3, "ev-past", "W"))

    private val events = listOf(
        PrepEvent("ev-past", "The locals", inDays(-20), tier = 1, webId = "web-1", deckId = "deck-lanterns"),
        PrepEvent("ev-near", "The big one", inDays(16), tier = 2, attendance = 230, webId = "web-1", deckId = "deck-lanterns", decklist = "NEURON", deadline = inDays(12), checkIn = "08:30", notes = "Bring water.", otherShare = 35, otherWin = 45, countTime = true),
        PrepEvent("ev-bare", "Nothing said", inDays(40)),
        PrepEvent("ev-word", "No day at all", "some day", deckId = "deck-field", webId = "web-2"),
    )
    private val drills = mapOf(
        "m-embers:FIRST" to DrillStat(box = 4, lastAt = BEGAN, correct = 5, seen = 6),
        "misplay:r1:4" to DrillStat(box = 1, lastAt = BEGAN, correct = 1, seen = 3),
    )
    private val doc = PrepDoc(events = events, active = "ev-near", games = games, drills = drills)

    private val nothing = Scene(
        "nothing prepared", decks, "deck-lanterns", session = chat(), banlists = banlists, near = true,
        calls = listOf("prep_state", "matchup_matrix", "expected_winrate", "drill").flatMap { badly(it) } +
            listOf(
                call("drill", "action" to "next"),
                call("matchup_matrix", "deck_id" to "deck-lanterns"),
                call("log_game", "against" to "  Somebody ", "result" to "win", "turn" to "first"),
                call("set_event"),
                call("prep_state"),
                call("drill", "action" to "next"),
                call("log_game", "against" to "Embers of the field", "result" to "lost", "turn" to "third"),
                call("log_game", "against" to "deck-field", "result" to "loss", "turn" to "second", "deck_id" to "deck-gone"),
            ),
    )

    private val reading = Scene(
        "prep read", decks, "deck-lanterns", webs, prep = doc, session = chat(), banlists = banlists, near = true,
        calls = listOf(
            call("prep_state"), call("prep_state", "event_id" to "ev-past"), call("prep_state", "event_id" to "ev-bare"), call("prep_state", "event_id" to "ev-word"), call("prep_state", "event_id" to "ev-gone"),
            call("matchup_matrix"), call("matchup_matrix", "deck_id" to "deck-tide"), call("matchup_matrix", "deck_id" to "deck-lanterns"),
            call("expected_winrate"), call("expected_winrate", "event_id" to "ev-past"), call("expected_winrate", "event_id" to "ev-bare"), call("expected_winrate", "event_id" to "ev-word"), call("expected_winrate", "event_id" to "ev-gone"),
            call("edit_deck", "ops" to listOf(input("op" to "remove", "card" to "Ash of Lanterns", "count" to 3))),
            call("prep_state"),
        ),
    )

    private val changing = Scene(
        "prep changed", decks, "deck-tide", webs, prep = doc, session = chat(), banlists = banlists, near = true,
        calls = badly("set_event", "tier" to "high") +
            listOf(
                call("set_event", "event_id" to "ev-gone", "name" to "x"),
                call("set_event", "date" to "next week"),
                call("set_event", "web_id" to "web-9"),
                call("set_event", "deck_id" to "deck-gone"),
                call("set_event", "event_id" to "ev-bare", "name" to "The other one", "date" to inDays(30), "tier" to 9, "players" to 64, "web_id" to "web-1", "decklist" to "Online", "deadline" to inDays(28), "check_in" to "09:00", "notes" to "Two hours away."),
                call("set_event", "event_id" to "ev-bare", "tier" to 0, "decklist" to "by pigeon", "deck_id" to "deck-tide"),
                call("prep_state"),
                call("log_game", "against" to "embers OF the field", "result" to "win", "turn" to "second", "game" to 7, "reason" to "brick", "minutes" to 14, "note" to "Close.", "key_cards" to listOf("Lantern Warden", " lantern warden", "2 Gate Runner", "Nobody", "", "Ember, the First Light")),
                call("log_game", "against" to "deck-spare", "result" to "draw", "turn" to "first", "game" to 0, "reason" to "they conceded"),
                call("log_game", "against" to "deck-field", "result" to "loss", "turn" to "first", "deck_id" to "deck-lanterns", "reason" to "Time"),
                call("log_game", "against" to "Embers of the field", "result" to "loss", "turn" to "first", "deck_id" to "deck-tide", "minutes" to "12"),
                call("matchup_matrix"),
                call("expected_winrate"),
            ),
    )

    private val drilling = Scene(
        "siding drilled", decks, "deck-tide", webs, prep = doc, session = chat(), banlists = banlists, near = true,
        calls = badly("drill", "action" to 4) +
            listOf(
                call("drill", "action" to "next"),
                call("drill", "action" to "answer"),
                call("drill", "action" to "answer", "key" to "m-embers:THIRD"),
                call("drill", "action" to "answer", "key" to "m-embers:SECOND", "out" to listOf("1 Ash of Lanterns", "Far Lantern"), "in" to listOf("Tidecaller Nix")),
                call("drill", "action" to "next"),
                call("drill", "action" to "answer", "key" to "m-embers:FIRST", "out" to listOf("9 Ash of Lanterns", "zzzz"), "in" to listOf("Snare of Echoes")),
                call("drill", "action" to "answer", "key" to "m-embers:FIRST"),
                call("prep_state"),
                call("drill", "kind" to "mistake", "action" to "next"),
                call("set_event", "event_id" to "ev-near", "deck_id" to "deck-field"),
                call("drill", "action" to "next"),
            ),
    )

    // ---- a mistake drilled, and a chance said ----------------------------------------------------------------------

    private val header = DuelHeader(
        "duel-1", 7L,
        listOf(
            SeatSetup("The person", List(12) { id(1 + it % 3).value }, emptyList(), "deck-lanterns", "Lanterns"),
            SeatSetup("Ai", List(12) { id(4 + it % 3).value }, emptyList(), "deck-field", "Embers of the field"),
        ),
        created = BEGAN,
    )
    private val duel = DuelGame.start(header, BEGAN)
    private val record = DuelCodec.encode(duel.record().copy(name = "A long one", saved = BEGAN + DAY))
    private val unnamed = DuelCodec.encode(duel.record().copy(saved = BEGAN + 2 * DAY))
    private val ways = listOf(Way("Battle Phase", 0.0), Way("End the turn", 38.6), Way("Set a card", 3.1), Way("Normal Summon Gate Runner", 12.0))

    private fun judged(at: Int, mark: Mark, turn: Int = 3) =
        Judged(at, 0, Provenance.PERSON, played = "End the turn", best = "Battle Phase", line = listOf("Battle Phase", "Lantern Warden attacks directly"), drop = 38.6, mark = mark.name, worlds = 8, turn = turn, phase = if (turn == 0) "" else "Main 1", ways = ways)

    private val reviewed = mapOf(
        "duel/replays/r1.json" to record,
        "duel/replays/r2.json" to unnamed,
        "duel/coach/r1.json" to ReviewCodec.encode(ReviewBook("r1", played = 5, decisions = listOf(judged(4, Mark.BLUNDER), judged(9, Mark.MISTAKE), judged(12, Mark.INACCURACY)))),
        "duel/coach/r2.json" to ReviewCodec.encode(ReviewBook("r2", played = 9, decisions = listOf(judged(2, Mark.MISTAKE, 0)))),
        "duel/coach/gone.json" to ReviewCodec.encode(ReviewBook("gone", played = 1, decisions = listOf(judged(2, Mark.MISTAKE)))),
        "duel/coach/torn.json" to "{",
    )

    private val mistakes = Scene(
        "mistakes drilled", decks, "deck-lanterns", webs, prep = doc, session = chat(), files = reviewed, banlists = banlists, near = true,
        calls = listOf(
            call("drill", "kind" to "mistake"),
            call("drill", "kind" to "mistake", "action" to "next"),
            call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:gone:2"),
            call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:r1:9"),
            call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:r1:9", "choice" to 0),
            call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:r1:9", "choice" to 5),
        ) + (1..4).map { call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:r1:9", "choice" to it) } +
            listOf(call("drill", "kind" to "mistake", "action" to "answer", "key" to "misplay:r2:2", "choice" to 1), call("drill", "kind" to "mistake", "action" to "next"), call("prep_state")),
    )

    private val book = """{"deckId":"deck-lanterns","entries":[
        {"id":"line-1","kind":"line","title":"Warden first","steps":["Normal Summon Lantern Warden","Add Lantern Keeper"],"cards":["Lantern Warden"]},
        {"id":"card-1","kind":"card","title":"Lantern Keeper","text":"Keep it for the second turn.","confidence":"shown"}]}"""

    private val connection = AiConnection("con-1", "example", "An example", model = "example-large")

    private val chances = Scene(
        "chances said", decks, "deck-lanterns", webs, prep = doc, session = chat(), runConnection = connection, banlists = banlists, near = true,
        files = mapOf(
            "duel/current.json" to DuelCodec.encode(duel.record()),
            "ai/playbooks/deck-lanterns.json" to book,
            "ai/predictions.json" to """{"version":1,"predictions":[
                {"id":"p-old","at":${BEGAN},"about":"duel","target":"duel-0","chance":0.8,"seat":0,"words":"Seat 0 wins","model":"example-large"},
                {"id":"p-other","at":${BEGAN},"about":"round","target":"ev-past#1","chance":0.4,"words":"the person wins round 1","model":"another"},
                {"id":"p-torn","at":${BEGAN},"about":"duel","target":"duel-9","chance":0.4}]}""",
            "duel/records/duel-0.json" to """{"id":"duel-0","duel":"duel-0","ended":${BEGAN + DAY},"winner":0,"seats":[{"name":"A"},{"name":"B"}]}""",
        ),
        calls = badly("predict", "chance" to "likely") +
            listOf(
                call("predict", "about" to "duel", "chance" to 170),
                call("predict", "about" to "duel", "chance" to -0.5),
                call("predict", "about" to "weather", "chance" to 0.5),
                call("predict", "about" to "duel", "chance" to 0.5),
                call("predict", "about" to "duel", "chance" to 0.5, "seat" to 2),
                call("predict", "about" to "duel", "chance" to 70, "seat" to 1),
                call("predict", "about" to "duel", "chance" to 1, "seat" to 0, "words" to "  The lanterns hold.  "),
                call("predict", "about" to "round", "chance" to 0.625),
                call("predict", "about" to "round", "chance" to 0.625, "round" to 0),
                call("predict", "about" to "round", "chance" to 0.625, "round" to 1),
                call("predict", "about" to "round", "chance" to 0.625, "round" to 1, "event_id" to "ev-past"),
                call("predict", "about" to "round", "chance" to 0.625, "round" to 3, "event_id" to "ev-gone", "words" to "x".repeat(240)),
            ),
    )

    private val decided = Scene(
        "a duel decided", decks, "deck-tide", session = chat(), settings = ai { it.copy(connections = listOf(connection.copy(model = ""))) },
        files = mapOf(
            "duel/current.json" to DuelCodec.encode(duel.record()),
            "duel/records/duel-1.json" to """{"id":"duel-1","duel":"duel-1","ended":${BEGAN + DAY},"winner":1,"seats":[{"name":"A"},{"name":"B"}]}""",
            "ai/predictions.json" to "{",
        ),
        calls = listOf(call("predict", "about" to "duel", "chance" to 0.5, "seat" to 1), call("predict", "about" to "round", "chance" to 0.5, "round" to 1)),
    )

    private val unplayed = Scene("no duel", decks, "deck-tide", session = chat(), calls = listOf(call("predict", "about" to "duel", "chance" to 0.5, "seat" to 1)))

    /** The deck with a plan that names a card it does not hold, which the check of the deck says by the matchup's name (B475). */
    private val room = decks.map {
        val plan = Matchup("m-room", "Moths, 62% of the room").withPlan(Turn.FIRST, SidePlan(codes(13), codes(7)))
        if (it.id == "deck-lanterns") Kept(it.id, it.name, it.deck, SidingCodec.write(it.extended, DeckSiding(siding.matchups + plan)), it.at) else it
    }

    /** Names anybody gave, with a rate in them: none is one the app worked out (B436, B475). */
    private val named = Scene(
        "names that state a rate", room, "deck-lanterns", webs, session = chat(), banlists = banlists, near = true,
        prep = doc.copy(
            events = listOf(events[1].copy(name = "The big one, about 62% ours")), drills = emptyMap(),
            games = games.map { if (it.opponentName == "Somebody's Golems") it.copy(opponent = "Golems, 3 in 4", opponentName = "Golems, 3 in 4") else it },
        ),
        calls = listOf(call("prep_state"), call("matchup_matrix"), call("expected_winrate")),
    )

    private val odd = Scene("words that are none", decks, "deck-lanterns", webs, prep = doc, session = chat(), banlists = banlists, near = true, calls = misshapen("log_game", "drill", "predict"))

    val scenes = listOf(odd, nothing, reading, changing, drilling, mistakes, chances, decided, unplayed, named)
}

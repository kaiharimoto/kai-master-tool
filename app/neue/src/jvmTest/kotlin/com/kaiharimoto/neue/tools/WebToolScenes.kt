package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepDoc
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
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the tools for webs of decks and siding are asked. */
object WebToolScenes {
    private val siding = DeckSiding(
        listOf(
            Matchup("m-embers", "Embers of the field", "deck-field")
                .withPlan(Turn.FIRST, SidePlan(codes(14, 14), codes(7, 7), "They clear the field."))
                .withPlan(Turn.SECOND, SidePlan(codes(14), codes(4))),
            Matchup("m-named", "Somebody's Golems"),
            // Sided going first alone, so that no two cards are moved against as much of the field: Kotlin tells those in an
            // order of its own at each launch.
            Matchup("m-tide", "Tide", "deck-tide").withPlan(Turn.FIRST, SidePlan(codes(14), codes(7))),
        ),
    )
    internal val mine = Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2, 2, 3, 4, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4)), SidingCodec.write(DeckToolScenes.grouped, siding), BEGAN)
    internal val theirs = Kept("deck-field", "Embers of the field", Deck(codes(3, 3, 3), emptyList(), codes(5)), null, BEGAN + DAY)
    internal val tide = Kept("deck-tide", "Tide", Deck(codes(4, 7, 7), codes(9), emptyList()), null, BEGAN + 2 * DAY)
    private val spare = Kept("deck-spare", "Spare", Deck(codes(2, 2), emptyList(), emptyList()), DeckToolScenes.grouped, BEGAN + 3 * DAY)
    private val decks = listOf(mine, theirs, tide, spare)

    internal val webs = WebLibrary(
        listOf(
            DeckWeb("web-1", "The regional", "Twenty tables.", listOf(WebEntry("deck-lanterns", mine = true), WebEntry("deck-field", share = 20), WebEntry("deck-tide", share = 30), WebEntry("deck-gone", share = 5))),
            DeckWeb("web-2", "Empty"),
        ),
    )

    internal val games = (0 until 24).map { n ->
        TestGame(
            "game-$n", BEGAN + n * DAY, "deck-lanterns", if (n % 3 == 0) "deck-tide" else "deck-field", if (n % 3 == 0) "Tide" else "Embers of the field",
            if (n % 2 == 0) "first" else "second", result = if (n % 4 == 0) "loss" else "win",
            opening = listOf(1, if (n % 4 == 0) 14 else 7, 2, if (n % 5 == 0) 4 else 6, 3).map { id(it).value },
        )
    }

    private val reading = Scene(
        "webs read", decks, "deck-lanterns", webs, prep = PrepDoc(games = games), session = chat(),
        calls = badly("list_webs") + badly("get_web", "web_id" to 4) + badly("get_siding", "deck_id" to 4) + badly("side_coverage", "deck_id" to 4) + badly("side_choose", "deck_id" to 4) +
            listOf(
                call("get_web", "web_id" to "web-1"),
                call("get_web", "web_id" to "web-2"),
                call("get_siding", "deck_id" to "deck-lanterns"),
                call("get_siding", "deck_id" to "deck-lanterns", "against" to "deck-field"),
                call("get_siding", "deck_id" to "deck-lanterns", "against" to "somebody's golems"),
                call("get_siding", "deck_id" to "deck-lanterns", "against" to "Nobody"),
                call("get_siding", "deck_id" to "deck-tide"),
                call("side_coverage", "deck_id" to "deck-field"),
                call("side_coverage", "deck_id" to "deck-spare"),
                call("side_choose", "deck_id" to "deck-field"),
                call("side_choose", "deck_id" to "deck-spare"),
            ),
    )

    private val nothing = Scene("no webs", session = chat(), calls = listOf(call("list_webs"), call("side_coverage"), call("side_choose")))

    private val building = Scene(
        "webs built", decks, "deck-lanterns", webs, settings = ai { it.copy(alwaysAllow = true) }, session = chat(),
        files = mapOf(
            "ai/decks/deck-spare.md" to "# Notes on Spare\n\n- It opens on two Keepers.\n- It has no Side Deck.",
            "ai/webs/web-1.md" to "# Notes on The regional\n\n- it has no side deck.\n- Many Embers.",
            "ai/guides/deck-spare.md" to "# How to play Spare\n\n- Go second.",
            "ai/playbooks/deck-spare.json" to """{"deckId":"deck-spare","entries":[]}""",
            "ai/reports/deck-spare.json" to "[]",
        ),
        calls = badly("create_web", "name" to 4) + badly("add_deck_to_web", "web_id" to 4) + badly("set_web_entry", "web_id" to 4) + badly("set_web_notes", "web_id" to 4) + badly("remove_from_web") + badly("delete_web") +
            listOf(
                call("create_web", "name" to "A new field", "notes" to "Written by Ai."),
                call("add_deck_to_web", "web_id" to "web-2"),
                call("add_deck_to_web", "web_id" to "web-9", "deck_id" to "deck-spare"),
                call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-gone"),
                call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-spare", "share" to 12, "share_source" to " Tops ", "mine" to true),
                call("edit_deck", "ops" to listOf(input("op" to "remove", "card" to "Ash of Lanterns"))),
                call("add_deck_to_web", "web_id" to "web-2", "deck_id" to "deck-lanterns", "name" to "Lanterns, as they stand"),
                call("add_deck_to_web", "web_id" to "web-2", "text" to "3 Lantern Warden\nzzzz\n1 Star Pike"),
                call("add_deck_to_web", "web_id" to "web-2", "text" to "#main\n900000003\n!side\n900000005", "name" to "By codes", "share" to 7, "share_source" to "a friend"),
                call("add_deck_to_web", "web_id" to "web-2", "text" to "zzzz"),
                call("add_deck_to_web", "web_id" to "web-2", "text" to "#main\n" + "1\n".repeat(1_001)),
                call("set_web_entry", "web_id" to "web-9", "deck_id" to "deck-field"),
                call("set_web_entry", "web_id" to "web-2", "deck_id" to "deck-field"),
                call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to 31, "share_source" to "estimate"),
                call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to -1),
                call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-tide", "mine" to true, "position" to 0),
                call("set_web_notes", "web_id" to "web-9", "notes" to "x"),
                call("set_web_notes", "web_id" to "web-1", "name" to "The big regional", "notes" to "Forty tables."),
                call("remove_from_web", "web_id" to "web-9", "deck_id" to "deck-tide"),
                call("remove_from_web", "web_id" to "web-2", "deck_id" to "deck-tide"),
                call("remove_from_web", "web_id" to "web-1", "deck_id" to "deck-tide"),
                call("delete_web", "web_id" to "web-9"),
                call("delete_web", "web_id" to "web-1"),
            ),
    )

    private val planning = Scene(
        "plans", decks, "deck-lanterns", webs, session = chat(),
        calls = badly("set_siding_plan", "deck_id" to 4) +
            listOf(
                call("set_siding_plan", "deck_id" to "deck-gone", "against" to "x", "turn" to "first"),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "first", "out" to listOf("3 Ash of Lanterns"), "in" to listOf("2 Snare of Echoes", "Tidecaller Nix")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "why" to "Slower.", "out" to listOf("3 Quiet Harbour", "zzzz"), "in" to listOf("3 Snare of Echoes", "yyyy")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-tide", "turn" to "first", "out" to listOf("Lantern Warden"), "in" to listOf("Tidecaller Nix")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "Somebody's Golems", "turn" to "first"),
                // One that cannot be played is refused whole, and the plan that was there stays (B1391).
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "why" to "Slower.", "out" to listOf("2 Ash of Lanterns"), "in" to listOf("2 Snare of Echoes")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "out" to listOf("Ash of Lanterns"), "in" to listOf("2 Snare of Echoes")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "out" to listOf("4 Ash of Lanterns"), "in" to listOf("3 Snare of Echoes", "Star Pike")),
                call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "out" to listOf("Star Pike"), "in" to listOf("Tidecaller Nix")),
                call("set_siding_plan", "deck_id" to "deck-spare", "against" to "Anything", "turn" to "third", "out" to listOf("Lantern Keeper")),
                call("get_siding", "deck_id" to "deck-lanterns"),
                call("get_siding", "deck_id" to "deck-spare"),
            ),
    )

    private val golems = Kept("deck-golems", "Golems", Deck(codes(5, 5), emptyList(), emptyList()), null, BEGAN + 4 * DAY)

    /** Two decks of one name, which none of the two is meant by. */
    private val others = listOf("deck-moth-1", "deck-moth-2").map { Kept(it, "Moths", Deck(codes(5, 5), emptyList(), emptyList()), null, BEGAN + 5 * DAY) }

    /** An opponent named, whose plan is kept by its deck: that plan is the one written, never a second beside it (B23). */
    private val byName = Scene(
        "plans by an opponent's name", decks + golems + others, "deck-lanterns",
        webs.copy(webs = listOf(webs.webs[0].let { it.copy(entries = it.entries + (listOf(golems) + others).map { d -> WebEntry(d.id) }) })), session = chat(),
        calls = listOf(
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to " embers of the FIELD", "turn" to "first", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "golems", "turn" to "first", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "moths", "turn" to "first", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "Lanterns", "turn" to "first", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("get_siding", "deck_id" to "deck-lanterns"),
        ),
    )

    /** The same where the decks are in no web together: the matchup's own link says which deck is meant. */
    private val inNoWeb = Scene(
        "plans against a linked deck in no web", decks, "deck-lanterns", session = chat(),
        calls = listOf(
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "first", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "tide", "turn" to "second", "out" to listOf("Ash of Lanterns"), "in" to listOf("Tidecaller Nix")),
            call("get_siding", "deck_id" to "deck-lanterns"),
        ),
    )

    private val odd = Scene("words that are none", decks, "deck-lanterns", webs, settings = ai { it.copy(alwaysAllow = true) }, session = chat(), calls = misshapen("get_web", "get_siding", "create_web", "add_deck_to_web", "set_web_entry", "set_web_notes", "remove_from_web", "delete_web", "set_siding_plan"))

    val scenes = listOf(odd, reading, nothing, building, planning, byName, inNoWeb)
}

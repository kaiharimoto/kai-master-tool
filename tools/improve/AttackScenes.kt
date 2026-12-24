package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import com.kaiharimoto.neue.tools.DeckToolScenes.webs

/** Odd things asked of the same tools: made by the reviewer. */
object AttackScenes {
    private fun ops(vararg o: Any?) = call("edit_deck", "ops" to o.toList())
    private fun op(vararg p: Pair<String, Any?>) = input(*p)
    private val W = "Lantern Warden"; private val K = "Lantern Keeper"

    private val looks = Scene("odd looks", decks, "deck-lanterns", webs, session = chat(), calls = listOf(
        call("list_decks", "query" to ""), call("list_decks", "query" to "LANTERNS"), call("list_decks", "query" to " tide "), call("list_decks", "query" to "\u0130"), call("list_decks", "query" to "snare OF"),
        call("get_deck", "deck_id" to ""), call("get_deck", "deck_id" to "../x"), call("validate_deck", "deck_id" to "", "format" to ""),
        call("validate_deck", "as_of" to ""), call("validate_deck", "as_of" to "  "), call("validate_deck", "as_of" to "2025-13-45"), call("validate_deck", "as_of" to "2025-04-01"), call("validate_deck", "as_of" to "2025-03-31", "format" to "TCG"),
        call("validate_deck", "as_of" to "2025-01-01", "format" to "junk"),
        call("search_cards", "limit" to 0), call("search_cards", "limit" to -5), call("search_cards", "limit" to 1000), call("search_cards", "limit" to "3"), call("search_cards", "limit" to 2.7),
        call("search_cards", "query" to "\"add 1\""), call("search_cards", "query" to "text:negate"), call("search_cards", "query" to "name:lantern keep"), call("search_cards", "query" to "effect:\"your GY\""),
        call("search_cards", "query" to "\ud83d\udc31"), call("search_cards", "query" to "LANTERN\u0301"), call("search_cards", "query" to "  "), call("search_cards", "query" to "ember, the"), call("search_cards", "query" to "900000003"), call("search_cards", "query" to "900000103"),
        call("search_cards", "atk_min" to 1600, "atk_max" to 1500), call("search_cards", "atk_min" to -1), call("search_cards", "def_min" to 0, "def_max" to 0), call("search_cards", "atk_min" to "1500"),
        call("search_cards", "levels" to emptyList<Int>()), call("search_cards", "levels" to listOf("4", 4.0, 2.5, -1)), call("search_cards", "levels" to 4), call("search_cards", "types" to listOf("SPELLCASTER", " normal ")), call("search_cards", "types" to "spellcaster"),
        call("search_cards", "types" to listOf("quick-play")), call("search_cards", "archetypes" to listOf(" LANTERN ", "nobody")), call("search_cards", "attributes" to listOf("DARK ", "light")),
        call("search_cards", "extra_deck" to false, "limit" to 3), call("search_cards", "extra_deck" to "true"), call("search_cards", "points_min" to 5), call("search_cards", "points_max" to 0), call("search_cards", "points_min" to 96, "points_max" to 1),
        call("search_cards", "released_after" to " 2021-02-03 "), call("search_cards", "released_after" to "2021-02-02"), call("search_cards", "not_yet_in_tcg" to true), call("search_cards", "ban_status" to listOf("semi_limited", "SEMI-LIMITED", "unlimited"), "limit" to 4),
        call("search_cards", "sort" to "newest"), call("search_cards", "sort" to "points"), call("search_cards", "sort" to "junk", "scope" to "junk", "query" to "draw"), call("search_cards", "sort" to "NAME"),
        call("similar_cards", "card" to W, "limit" to -1), call("similar_cards", "card" to "lantern warden"), call("similar_cards", "card" to "Gate Runner"), call("similar_cards", "card" to "Dawn Token"), call("similar_cards", "group" to "WALLS"), call("similar_cards", "card" to W, "group" to "Walls"), call("similar_cards", "card" to ""),
        call("card_info", "cards" to (1..14).map { "90000000$it" }), call("card_info", "cards" to listOf("0 $W", "x3 $W", "$W x2", "3x$W", "900000103", "", " ", "-2 $W", "99 $W", "Ember")), call("card_info", "cards" to listOf(5, true, null, W)), call("card_info", "cards" to listOf("lantern", "LANTERN COLOSSUS", "Ember, the First Lite")),
        call("compare_versions", "from" to "V1"), call("compare_versions", "from" to " v1 ", "to" to "NOW"), call("compare_versions", "from" to "v01"), call("compare_versions", "from" to "v+1"), call("compare_versions", "from" to "v0"), call("compare_versions", "from" to "v-1"), call("compare_versions", "from" to ""), call("compare_versions", "deck_id" to ""),
    ))

    private val edits = Scene("odd edits", decks, "deck-lanterns", webs, session = chat(), calls = listOf(
        ops(op("op" to "add", "card" to W, "count" to 0)), ops(op("op" to "add", "card" to K, "count" to -4)), ops(op("op" to "add", "card" to K, "count" to 99)), call("undo", "steps" to 0),
        ops(op("op" to "ADD", "card" to K)), ops(op("op" to "add", "card" to K, "section" to "SIDE")), ops(op("op" to "add", "card" to K, "section" to " side ")), ops(op("op" to "add", "card" to "Star Pike", "section" to "junk")),
        ops(op("op" to "add", "card" to "Lantern Colossus", "section" to "side", "count" to 3)), ops(op("op" to "add", "card" to K, "section" to "extra")),
        ops(op("op" to "remove", "card" to W, "count" to -1)), ops(op("op" to "remove", "card" to W, "count" to 0)), ops(op("op" to "remove", "card" to "2 $W")), ops(op("op" to "remove", "card" to "Ember, the First Light")), ops(op("op" to "remove", "card" to "900000103")),
        ops(op("op" to "set", "card" to K, "count" to 0)), ops(op("op" to "set", "card" to K, "count" to 9)), ops(op("op" to "set", "card" to K, "count" to -9)), ops(op("op" to "set", "card" to "3 $K")), ops(op("op" to "set", "card" to "Hollow Archive")), ops(op("op" to "set", "card" to "Star Pike", "count" to 2, "section" to "main")),
        ops(op("op" to "move", "card" to K, "to_section" to "main")), ops(op("op" to "move", "card" to K, "section" to "main", "to_section" to "main")), ops(op("op" to "move", "card" to K, "to_section" to "extra")), ops(op("op" to "move", "card" to K, "to_section" to "side", "count" to 9)), ops(op("op" to "move", "card" to K, "section" to "side", "to_section" to "junk", "count" to 2)),
        ops(op("op" to "move", "card" to "Dawn Token", "section" to "main", "to_section" to "side")), ops(op("op" to "add", "card" to "Ash of Lanterns"), op("op" to "move", "card" to "Dawn Token", "to_section" to "side")),
        ops("add", 5, null, op("op" to "remove", "card" to "Quiet Harbour", "count" to "1")), ops(op("op" to 1, "card" to W)), ops(op("op" to "add", "card" to 900000002)), ops(op("op" to "", "card" to "")),
        ops(*(1..16).map { op("op" to "add", "card" to "Ash of Lanterns", "section" to "side", "count" to 3) }.toTypedArray()),
        ops(op("op" to "set", "card" to "Ash of Lanterns", "count" to 0), op("op" to "remove", "card" to "Quiet Harbour"), op("op" to "remove", "card" to "Snare of Echoes"), op("op" to "remove", "card" to "Snare of Echoes", "section" to "side"), op("op" to "remove", "card" to "Gate Runner")),
        call("undo", "steps" to -3), call("undo", "steps" to 500), call("undo", "steps" to 2, "redo" to "true"), call("undo", "steps" to 500, "redo" to true), call("undo", "redo" to true),
        call("rename_deck", "name" to ""), call("save_deck"), call("rename_deck", "name" to "  \ud83d\udc31  "), call("save_deck"), call("rename_deck", "name" to "a\nb"),
        call("set_groups", "groups" to emptyList<Any>()), call("set_groups", "groups" to listOf(op("name" to ""), op("name" to "A"), op("name" to "a", "cards" to listOf(W)), op("cards" to listOf(W)), op("name" to "B", "cards" to listOf(W, W, "3 $K"), "color" to -7), op("name" to "C", "color" to 99))),
        call("set_groups", "groups" to listOf(op("name" to "Light", "cards" to listOf("900000103")), op("name" to "Light2", "cards" to listOf("900000003")))), call("set_groups", "groups" to listOf(op("name" to "Light2"))), call("set_groups", "groups" to emptyList<Any>(), "replace" to true), call("set_groups", "groups" to (1..9).map { op("name" to "G$it with a rather long name of its own") }),
        call("undo"), call("save_deck"),
        call("new_deck", "name" to ""), call("new_deck", "name" to "All", "main" to List(25) { "3 $W" } + "Star Pike" + "900000103" + "3 900000003", "side" to listOf("3 Lantern Colossus", "3 $K", "3 $K")), call("new_deck", "name" to "One string", "main" to "3 $W"), call("new_deck", "name" to "x", "main" to listOf("0 $W", "$W x2", "-1 $K")),
        call("import_deck", "text" to ""), call("import_deck", "text" to "#main\n"), call("import_deck", "text" to "ydke://AAAA!!!"), call("import_deck", "text" to "ydke://!!!"), call("import_deck", "text" to "#main\nabc\n900000001\n-5\n99999999999\n!side\n900000001", "name" to ""), call("import_deck", "text" to "Main Deck:\n3x $W\n2 $K\nSide Deck\n1 Snare of Echoes\nExtra Deck\nStar Pike", "name" to " "), call("import_deck", "text" to "#main\r\n900000001\r\n#ydkx-extended\r\n{\"groups\":5,\"mine\":[1]}"), call("import_deck", "text" to "3 $W\n".repeat(30)),
        call("export_deck", "format" to "YDKE"), call("export_deck", "format" to " ydk"),
        call("open_deck", "deck_id" to ""), call("open_deck", "deck_id" to "deck-tide"), call("open_deck", "deck_id" to "deck-tide"),
    ))

    private val webbed = Scene("odd webs", decks, "deck-lanterns", webs, settings = ai { it.copy(alwaysAllow = true) }, session = chat(), calls = listOf(
        call("create_web", "name" to ""), call("create_web", "name" to "  spaced  ", "notes" to ""), call("create_web", "name" to "The regional"),
        call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to 1000), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to 0), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to 33.4), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share" to "12"), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "position" to 99), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "position" to -4), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-field", "share_source" to "tops"), call("set_web_entry", "web_id" to "web-1", "deck_id" to "deck-lanterns", "mine" to false),
        call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-field"), call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-tide", "text" to "3 $W", "name" to ""), call("add_deck_to_web", "web_id" to "web-1", "text" to "", "share" to -3), call("add_deck_to_web", "web_id" to "web-1", "text" to "1 $W", "share" to -3, "mine" to true), call("add_deck_to_web", "web_id" to "web-1", "text" to "1 $W", "share" to 500, "name" to " a "),
        call("set_web_notes", "web_id" to "web-1", "name" to ""), call("set_web_notes", "web_id" to "web-1"),
        call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "", "turn" to "first"), call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "EMBERS OF THE FIELD", "turn" to "first", "out" to listOf("3 $W", "3 $W"), "in" to listOf("0 Snare of Echoes", "Tidecaller Nix x3")), call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "embers of the field", "turn" to "SECOND", "out" to listOf("Star Pike", "900000103", "3 Ember, the First Light"), "why" to ""), call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-field", "turn" to "second", "out" to "2 $K", "in" to listOf(W)), call("set_siding_plan", "deck_id" to "deck-lanterns", "against" to "deck-lanterns", "turn" to "first", "in" to listOf("Snare of Echoes"), "out" to listOf("Snare of Echoes")),
        call("get_siding", "deck_id" to "deck-lanterns"), call("side_coverage"), call("side_choose"), call("get_web", "web_id" to "web-1"), call("list_webs"),
        call("remove_from_web", "web_id" to "web-1", "deck_id" to "deck-lanterns"), call("delete_web", "web_id" to "web-1"), call("list_decks"),
    ))

    private val settings = Scene("odd settings", decks, "deck-lanterns", webs, session = chat(), calls = listOf<Any?>("5", 5.5, null, true, -1, 0, listOf(1), 99999999999L).map { call("set_setting", "key" to "poolColumns", "value" to it) } +
        listOf(call("set_setting", "key" to "poolColumns"), call("set_setting", "key" to "", "value" to 1), call("set_setting", "key" to "ai", "value" to 1), call("set_setting", "key" to "ai.", "value" to 1), call("set_setting", "key" to "AI.NAME", "value" to "x"), call("set_setting", "key" to "ai.name", "value" to ""), call("set_setting", "key" to "ai.name", "value" to 5), call("set_setting", "key" to "ai.name", "value" to "A name that is far too long for it \ud83d\udc31"), call("set_setting", "key" to "ai.name", "value" to "twenty-three letters abc\ud83d\udc31"),
            call("set_setting", "key" to "theme", "value" to "ink"), call("set_setting", "key" to "theme", "value" to "INK"), call("set_setting", "key" to "theme", "value" to "junk"), call("set_setting", "key" to "ai.enabled", "value" to true), call("set_setting", "key" to "ai.enabled", "value" to "false", says = listOf(false)), call("set_setting", "key" to "deckZoom", "value" to 0.5), call("set_setting", "key" to "deckZoom", "value" to 1e30), call("set_setting", "key" to "deckZoom", "value" to "NaN"),
            call("set_setting", "key" to "world.python", "value" to true), call("set_setting", "key" to "operator.on", "value" to true), call("set_setting", "key" to "ai.alwaysAllow", "value" to true), call("set_setting", "key" to "ai.tiers.outward", "value" to "allow"), call("set_setting", "key" to "ai.active", "value" to "nobody"), call("set_setting", "key" to "mapperTrain", "value" to true), call("set_setting", "key" to "ai.heavySwarm", "value" to true),
            call("set_setting", "key" to "format", "value" to " tcg "), call("set_setting", "key" to "format", "value" to null), call("set_setting", "key" to "searchEffects", "value" to "TRUE"), call("set_setting", "key" to "searchEffects", "value" to 1),
            call("navigate", "page" to " prep "), call("navigate", "page" to ""), call("navigate", "page" to "DUEL"), call("run_action", "action" to "redo"), call("navigate", "page" to "builder"), call("run_action", "action" to "Redo"), call("run_action", "action" to ""), call("run_action", "action" to "SHOOTOUT_DECIDER"), call("run_action", "action" to "\u0130"),
            call("ask_user", "question" to ""), call("ask_user", "question" to "Q\ud83d\udc31".repeat(40), "options" to "One", "cards" to List(9) { W }, "heard" to List(12) { " $it " }, says = listOf("x\n")),
        ))

    val scenes = listOf(looks, edits, webbed, settings)
}

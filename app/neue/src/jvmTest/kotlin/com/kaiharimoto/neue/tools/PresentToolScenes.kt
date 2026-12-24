package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.SlideLayouts
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id
import kotlin.random.Random
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

/** What Present's tools are asked: a talk read, edited an operation at a time and many at once, made of a deck and of its guide, and looked at. */
object PresentToolScenes {
    private val decks = with(WebToolScenes) { listOf(mine, theirs, tide) } + Kept("deck-bare", "Bare", Deck(codes(1, 2, 14), codes(8), codes(1, 6)), DeckToolScenes.grouped, BEGAN + 4 * DAY)

    private const val GUIDE = """{"title":"Lanterns","chapters":[{"id":"opens","title":"How it opens","summary":"The first turn.","sections":[{"id":"s1","title":"The Warden comes first","blocks":[{"type":"text","id":"b1","text":"Lantern Warden opens the hand."},{"type":"text","id":"b2","text":"Lantern Keeper follows it."}]}]},{"id":"goes","title":"Going second","summary":"Break the field.","sections":[{"id":"s2","title":"The snare","blocks":[{"type":"text","id":"b3","text":"Snare of Echoes clears one card."}]}]}]}"""

    private fun snapshot(kept: Kept): DeckSnapshot =
        PresentEdits.snapshot(kept.deck, DeckGroupsCodec.read(kept.extended).groups, kept.name, kept.id, "PIECES", emptyMap(), 0, BEGAN)

    private val talk = PresentEdits.newProfile("talk-1", "Lanterns at the regional", snapshot(WebToolScenes.mine), Presentation.STYLE_SPOTLIGHT, "neue", WebcamZone(enabled = true), "Rowan", BEGAN + 9, Random(5))
    private val short = PresentEdits.newProfile("talk-2", "Tide, shortly", snapshot(WebToolScenes.tide), Presentation.STYLE_SLIDES, "arena", WebcamZone(), "", BEGAN + 5, Random(6))
    private val bare = Presentation("talk-3", "No deck", BEGAN, BEGAN + 1, slides = listOf(SlideLayouts.slide(SlideLayouts.TITLE, Random(7))))
    private val pool = DeckToolScenes.cards.associateBy { it.id.value }
    private val inputs = ProfileInputs(snapshot(WebToolScenes.mine), GuideBook.read(GUIDE)) { pool[it] }
    private val planned = GuideProfile.outline(inputs, "The planned one", "Rowan", "neue", WebcamZone.BOTTOM_RIGHT, chapterIds = listOf("opens"))
    private val compiled = inputs.compile(planned, "talk-4", BEGAN + 3)
    /** Its ids are made by chance: named by where they stand instead, so that the fixture is the same on every run. */
    private val steady = PresentCodec.encode(compiled).let { text ->
        Regex("\"id\": *\"([a-z][0-9a-z]{8})\"").findAll(text).map { it.groupValues[1] }.distinct().foldIndexed(text) { i, said, id -> said.replace(id, "own-$i") }
    }
    private fun plan(of: ProfilePlan): JsonObject = Json.parseToJsonElement(ProfilePlan.write(of)).jsonObject

    private val kept = listOf(talk, short, bare).associate { "present/${it.id}.json" to PresentCodec.encode(it) }
    private val book = mapOf("ai/guides/deck-lanterns.book.json" to GUIDE)

    private fun on(
        name: String, open: String? = "deck-lanterns", files: Map<String, String> = kept, page: Page = Page.BUILDER, prep: PrepDoc = PrepDoc.EMPTY,
        settings: NeuePreferences = NeuePreferences(), calls: List<Call>,
    ) = Scene(name, decks, open, WebToolScenes.webs, prep, settings, page = page, session = chat(), files = files, calls = calls)

    private fun edit(vararg ops: Map<String, Any?>) = call("present_edit", "ops" to ops.map { op -> input(*op.toList().toTypedArray()) })
    private fun op(action: String, vararg with: Pair<String, Any?>): Map<String, Any?> = mapOf("action" to action, *with)
    private val open = call("present_state", "presentation_id" to "talk-1")
    private val look = call("present_state")

    private val reads = on(
        "what there is", files = kept + ("present/torn.json" to "{"),
        calls = badly("present_state", "mode" to "sideways") + badly("present_state", "presentation_id" to 4) + listOf(
            call("present_state", "mode" to "check"), call("present_view", "slide" to 1), call("present_state", "presentation_id" to "talk-9"), call("present_state", "presentation_id" to "talk-2", "mode" to "check"), look,
            open, look, call("present_state", "start" to 2, "count" to 2), call("present_state", "start" to 0), call("present_state", "start" to 99), call("present_state", "count" to -1), call("present_state", "count" to 0), call("present_state", "start" to 3), call("present_state", "mode" to "check"),
            call("present_state", "presentation_id" to "talk-3"), call("present_state", "mode" to "check"), call("memory", "action" to "add", "scope" to "deck", "text" to "The talk is of another deck."),
        ) + misshapen("present_edit", "present_view"),
    )
    private val scoped = on("where the talk's deck is", "deck-tide", calls = listOf(open, call("memory", "action" to "add", "scope" to "deck", "text" to "The Warden opens."), call("memory_read", "scope" to "deck"), call("navigate", "page" to "builder"), call("memory", "action" to "add", "scope" to "deck", "text" to "The Tide comes in.")))
    private val nothing = on("no talk kept", files = emptyMap(), calls = listOf(look, call("present_view", "slide" to 1), edit(op("set_props", "name" to "Nothing")), edit(op("add_module", "type" to "ODDS")), edit(op("refresh_module", "slide" to 1)), call("present_state", "mode" to "sources")))
    private val from = on(
        "what an outline is written from", files = book,
        calls = listOf(call("present_state", "mode" to "sources"), call("present_state", "mode" to "sources", "deck_id" to "deck-tide"), call("present_state", "mode" to "sources", "deck_id" to "deck-bare"), call("present_state", "mode" to "sources", "deck_id" to "deck-none")),
    )
    private val unsaved = on("no deck to write of", null, files = emptyMap(), calls = listOf(call("present_state", "mode" to "sources"), edit(op("create")), edit(op("create", "guide_profile" to true))))

    private fun n(i: Int) = talk.slides[i].id
    private val writes = on(
        "a talk edited",
        calls = badly("present_edit", "ops" to "none") + listOf(
            open, call("present_edit", "ops" to emptyList<Any>()), edit(op("set_props", "name" to "Lanterns, again", "style" to "slides")),
            edit(op("add_slide", "layout" to "TITLE_BODY", "after" to "1", "title" to "Why it wins"), op("set_notes", "slide" to 2, "notes" to "Say it slowly."), op("reorder", "slide" to 2, "to" to 3)),
            edit(op("set_notes", "slide" to 1, "notes" to "Hello."), op("set_notes", "slide" to 77, "notes" to "Nobody."), op("set_notes", "slide" to 2, "notes" to "Never said.")),
            edit(op("set_notes", "slide" to 77, "notes" to "Nobody.")), edit(op("juggle")), edit(op("set_notes", "slide" to 1, "notes" to "Kept."), op("juggle"), op("set_notes", "slide" to 1, "notes" to "Not.")),
            edit(mapOf("slide" to 1)), edit(op("set_notes", "slide" to 1, "notes" to "Kept without it."), mapOf("slide" to 1)), edit(op("set_notes", "slide" to 77, "notes" to "Nobody."), mapOf("slide" to 1)), edit(op(" ")),
            edit(op("edit_slide", "slide" to n(2), "title" to "By its id")), edit(op("duplicate_slide", "slide" to 2)), edit(op("remove", "slide" to 2)), edit(op("apply_theme", "theme" to "neon")), edit(op("steps_from_groups")),
            edit(op("set_steps", "steps" to listOf(input("title" to "Starters", "groups" to listOf("Starters"), "note" to "Any one opens."), input("cards" to listOf("Ash of Lanterns")))), op("set_props", "flat" to true)),
            edit(op("add_element", "slide" to 1, "element" to input("type" to "CARD", "cards" to listOf("Lantern Warden")))), edit(op("add_element", "slide" to 1, "element" to input("type" to "CARD", "cards" to listOf("Nobody's Golem")))),
            edit(op("set_animation", "slide" to 1, "element" to talk.slides[0].elements[0].id, "kind" to "entrance", "effect" to "rise")), look, call("present_state", "mode" to "check"),
        ),
    )

    private val games = PrepDoc(
        events = listOf(PrepEvent("event-old", "The local", "2030-01-02"), PrepEvent("event-1", "Regional", "2031-05-04", deckId = "deck-lanterns", webId = "web-1", attendance = 120)),
        games = WebToolScenes.games + WebToolScenes.games.take(3).mapIndexed { i, g -> g.copy(id = "round-$i", eventId = "event-1", round = i + 1, note = if (i == 1) "The Snare held." else "") }, active = "event-1",
    )
    private fun module(type: Any?, vararg with: Pair<String, Any?>) = edit(op("add_module", "type" to type, *with))
    private val modules = on(
        "modules", prep = games,
        calls = listOf(
            open, module("ODDS"), module("ratios", "after" to "1"), module("Get the deck", "after" to n(0)), module("decklist", "after" to "nowhere", "title" to "All of it"), module(null), module("juggling"), module(4),
            module("SIDING"), module("SIDING", "matchups" to listOf("Embers of the field", 4, null)), module("SIDING", "matchups" to listOf("Nobody")), module("SIDING", "matchups" to "Tide"), module("MATCHUPS"),
            module("TOURNAMENT", "placement" to "Top 8"), module("TOURNAMENT", "event_id" to "event-old"), module("TOURNAMENT", "event_id" to "event-none"),
            module("PERFORMERS", "strong" to listOf(input("card" to "Lantern Warden", "note" to "Every game."), "Tidecaller Nix"), "weak" to listOf(input("card" to "Snare of Echoes"))),
            module("PERFORMERS", "strong" to listOf("Nobody's Golem", input("card" to "Nor This")), "weak" to listOf("Nor That")), module("PERFORMERS", "strong" to "Lantern Warden"), module("PERFORMERS"),
            module("TECH", "picks" to listOf(input("card" to "Hollow Archive", "note" to 4), input("note" to "No card."), input("card" to null), listOf("Hollow Archive"), null, 900000001)), module("COMBO", "picks" to listOf("Lantern Warden", "Lantern Keeper"), "title" to "Two cards"),
            module("SHOUTOUTS", "shoutouts" to listOf(input("name" to "Rowan", "handle" to "@rowan", "line" to "For the games."), "Sam", input("name" to null))), module("SHOUTOUTS"), module("SHOUTOUTS", "shoutouts" to emptyList<Any>()),
            edit(op("set_props", "name" to "With modules"), op("add_module", "type" to "ODDS"), op("set_notes", "slide" to 1, "notes" to "First.")),
            edit(op("add_module", "type" to "ODDS"), op("add_module", "type" to "juggling"), op("set_notes", "slide" to 1, "notes" to "Never.")),
            edit(op("refresh_module", "slide" to 2)), edit(op("refresh_module", "slide" to 1)), edit(op("refresh_module", "slide" to "99")), edit(op("refresh_module", "slide" to 0)), edit(op("refresh_module")), edit(op("refresh_module", "slide" to 3), op("set_notes", "slide" to 3, "notes" to "Fresh.")), look,
        ),
    )
    private val without = on(
        "modules with nothing to make them of", "deck-bare",
        calls = listOf(call("present_state", "presentation_id" to "talk-3"), module("ODDS"), module("RATIOS"), module("SIDING"), module("MATCHUPS"), module("TOURNAMENT"), module("GET_THE_DECK"), module("DECKLIST"), call("present_state", "presentation_id" to "talk-2"), module("ODDS"), module("SIDING"), module("MATCHUPS")),
    )

    private val makes = on(
        "a talk made", settings = NeuePreferences(theme = NeueTheme.INK).let { it.copy(present = it.present.copy(webcam = true, creator = "Kept")) },
        calls = listOf(
            edit(op("create")), edit(op("create", "deck_id" to "deck-tide", "name" to "The Tide", "style" to "Build up", "theme" to "neon", "creator" to "Sam", "webcam" to input("enabled" to false))),
            edit(op("create", "deck_id" to "deck-none")), edit(op("create", "webcam" to input("preset" to "SIDEWAYS"))), edit(op("create", "webcam" to input("shape" to "blob"))), edit(op("create", "style" to "loud", "theme" to "nobody's", "webcam" to input("preset" to "top_left", "size" to "large"))),
            open, edit(op("set_notes", "slide" to 1, "notes" to "Of the first."), op("create", "deck_id" to "deck-tide"), op("set_notes", "slide" to 1, "notes" to "Of the second.")), open, edit(op("create", "deck_id" to "deck-none"), op("set_notes", "slide" to 1, "notes" to "Never.")),
        ),
    )
    private val profiles = on(
        "a talk made of the guide", files = kept + book,
        calls = listOf(
            edit(op("create", "guide_profile" to true)), call("present_state", "mode" to "check"), edit(op("create", "guide_profile" to true, "card_details" to false, "guide_chapters" to listOf("goes", "opens"), "deck_id" to "deck-lanterns", "webcam" to input("enabled" to true)), op("set_notes", "slide" to 1, "notes" to "Begin.")),
            edit(op("create", "guide_profile" to true, "guide_chapters" to listOf("nowhere"))), edit(op("create", "guide_profile" to true, "deck_id" to "deck-tide")), open, edit(op("set_notes", "slide" to 1, "notes" to "Before."), op("create", "guide_profile" to true, "guide_chapters" to listOf("nowhere")), op("set_notes", "slide" to 1, "notes" to "Never.")),
        ),
    )
    private val plans = on(
        "a talk made of an outline", files = book + ("present/talk-4.json" to steady),
        calls = listOf(
            call("present_state", "presentation_id" to "talk-4", "mode" to "check"), edit(op("create", "profile_plan" to plan(planned))), edit(op("create", "profile_plan" to plan(planned), "deck_id" to "deck-tide")),
            edit(op("create", "profile_plan" to plan(planned.copy(listStamp = " ")))), edit(op("create", "profile_plan" to plan(planned.copy(listStamp = "stale")))), edit(op("create", "profile_plan" to plan(planned.copy(chapters = emptyMap())))),
            edit(op("create", "profile_plan" to plan(planned.copy(chapters = planned.chapters.mapValues { "stale" })))), edit(op("create", "profile_plan" to plan(planned.copy(deckId = "deck-none")))), edit(op("create", "profile_plan" to plan(planned.copy(deckId = "../deck")))),
            edit(op("create", "profile_plan" to plan(planned.copy(format = "neue-profile/2")))), edit(op("create", "profile_plan" to plan(planned.copy(pages = emptyList())))), edit(op("create", "profile_plan" to plan(planned.copy(pages = planned.pages.take(3))))),
        ),
    )
    private val looks = on(
        "slides looked at",
        calls = listOf(open) + (listOf<Any?>(1, "2", n(2), 0, 99, "nowhere", -1, true, null) + (3..talk.slides.size).toList()).map { call("present_view", "slide" to it) } + listOf(
            edit(op("add_slide", "layout" to "TITLE_BODY", "title" to "", "slots" to input("body" to "word ".repeat(80)))), call("present_view", "slide" to talk.slides.size), call("present_view", "slide" to talk.slides.size + 1),
            call("present_state", "presentation_id" to "talk-3"), call("present_view", "slide" to 1),
        ),
    )

    val scenes = listOf(reads, scoped, nothing, from, unsaved, writes, modules, without, makes, profiles, plans, looks)
}

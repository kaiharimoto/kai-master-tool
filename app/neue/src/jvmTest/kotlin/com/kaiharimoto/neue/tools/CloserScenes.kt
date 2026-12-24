package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuidePages
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.decks
import com.kaiharimoto.neue.tools.DeckToolScenes.webs
import kotlinx.serialization.json.Json

/** What the other scenes let by: a deck deleted or copied with everything kept of it, long memories, a seat's own words, the book dressed. */
object CloserScenes {
    private val json = Json { encodeDefaults = true }

    // ---- everything kept of a deck -----------------------------------------------------------------------------------

    private fun everything(deck: String) = (
        DeckLearning.paths(deck, listOf("$deck.sitting.json", "$deck.course-1.control.sitting.json")).map { "ai/$it" } + DeckLearning.folders(deck).flatMap { listOf("ai/$it/one.json", "ai/$it/deeper/two.json") } + DeckLearning.outside(deck) +
            listOf("effects/goldfish/$deck.json", "effects/mapper/$deck/first.json", "effects/mapper/$deck/train/loop.json", "seminar-audio/$deck/s1.wav", "seminar-audio/$deck/s1/log.json")
        ).associateWith { "{}" }
    private val deleted = Scene(
        "a deck deleted with everything kept of it", decks, "deck-lanterns", webs, session = chat(),
        files = everything("deck-tide") + everything("deck-lanterns") + ("ai/exams/deck-tide-2.sitting.json" to "{}") + ("ai/courses/one/course.json" to CourseCodec.write(Course("one", "https://guides.example/one", "One", deckId = "deck-tide", createdAt = BEGAN, updatedAt = BEGAN))),
        calls = listOf(call("delete_deck", "deck_id" to "deck-tide", says = listOf(true))),
    )
    private fun report(deck: String, n: Int) = SessionReport(deck, "Tide", BEGAN + n * DAY, "tune", summary = "Run $n.", understanding = 40 + n)
    private val carried = mapOf(
        "ai/guides/deck-tide.md" to "# How Tide plays\n\n- Hold.", "ai/guides/deck-tide.book.json" to """{"title":"Tide"}""", "ai/reports/deck-tide.json" to ReportLog.write(listOf(report("deck-tide", 1), report("deck-tide", 2))), "ai/evidence/deck-tide.json" to "[]",
        "ai/playbooks/deck-tide.json" to PlaybookCodec.write(Playbook("deck-tide", listOf(Play("principle-1", Play.Kind.PRINCIPLE, "Count", "Count their hand first.", updatedAt = BEGAN)), 2)), "ai/playbooks/deck-tide.md" to "# Tide", "ai/exams/deck-tide.json" to "[]", "ai/decks/deck-tide.md" to "# Notes on Tide\n\n- Bricks.",
    )
    private val copied = Scene("a deck copied with what was learned of it", decks, "deck-lanterns", webs, session = chat(), files = carried, calls = listOf(call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-tide"), call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-lanterns")))
    private val torn = Scene("a deck copied whose files are torn", decks, "deck-lanterns", webs, session = chat(), files = carried + mapOf("ai/reports/deck-tide.json" to "{", "ai/playbooks/deck-tide.json" to "{"), calls = listOf(call("add_deck_to_web", "web_id" to "web-1", "deck_id" to "deck-tide")))

    // ---- memory ------------------------------------------------------------------------------------------------------

    private fun ran(tool: String, said: String, queued: String? = null) = listOf(ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("$tool-1", tool, input()))), ChatTurn(Role.USER, listOf(Part.ToolResult("$tool-1", tool, said, queued = listOfNotNull(queued)))))
    private fun talk(id: String, title: String, at: Long, mode: String, vararg turns: ChatTurn) = "ai/sessions/$id.json" to json.encodeToString(AiSession.serializer(), AiSession(id, title, at, at, mode = mode, turns = turns.toList()))
    private val talks = mapOf(
        talk("a-older", "Older", BEGAN, AiSession.MODE_CHAT, *Array(30) { ChatTurn.user("Nix number $it. " + "x".repeat(90) + " harbour", at = BEGAN + it) }), talk("b-newer", "Newer", BEGAN + 9 * DAY, AiSession.MODE_CHAT, *Array(25) { ChatTurn.user("Nix number ${100 + it}.", at = BEGAN + it) }),
        talk("c-between", "Between", BEGAN + 4 * DAY, AiSession.MODE_CHAT, *ran("card_info", "Nix, as a tool said it.").toTypedArray(), *ran("card_info", "Nothing of it.", "And the Nix I queued?").toTypedArray(), ChatTurn.user("z".repeat(79) + "Nix" + "y".repeat(200), at = BEGAN), ChatTurn.user("z".repeat(81) + "Nix" + "y".repeat(200), at = BEGAN)),
        talk("seat-2", "By its name a seat", BEGAN + DAY, AiSession.MODE_CHAT, ChatTurn.user("Nix is in the seat's hand.", at = BEGAN)),
    )
    private val finding = Scene(
        "many conversations", decks, "deck-lanterns", session = chat(turns = List(40) { ChatTurn.user("Nix here, $it.", at = BEGAN + it) }),
        files = talks + mapOf(
            "ai/USER.md" to "# You\n\n" + (1..40).joinToString("\n") { "- Nix note $it." }, "ai/guides/deck-lanterns.md" to "# Guide\n\n- Nix in the guide.", "ai/guides/readme.txt" to "- Nix in a text.", "ai/guides/deeper/x.md" to "- Nix deeper.", "ai/guides/deck-lanterns.book.json" to "{\"title\":\"Nix\"}", "ai/playbooks/deck-lanterns.md" to "# Playbook\n\n- Nix in the playbook.",
            "ai/decks/a.b.md" to "- Nix in a dotted name.", "ai/SOUL.md" to "- Nix in the soul.",
        ),
        calls = listOf(
            call("session_search", "query" to "Nix"), call("session_search", "query" to "Nix", "limit" to 12), call("session_search", "query" to "Nix", "limit" to 40), call("session_search", "query" to "Nix", "limit" to 41), call("session_search", "query" to "Nix", "limit" to 90), call("session_search", "query" to "  Nix  harbour "), call("session_search", "query" to " "), call("session_search", "query" to "seat's"),
            call("recall", "query" to "Nix"), call("recall", "query" to "Nix", "limit" to 9), call("recall", "query" to "Nix", "limit" to 30), call("recall", "query" to "Nix", "limit" to 31), call("recall", "query" to "Nix", "limit" to 0), call("recall", "query" to "Nix", "scope" to "all", "limit" to 30), call("recall", "query" to "seat's", "scope" to "all"), call("recall", "query" to "\t"),
            call("recall", "query" to "Nix", "scope" to "memory", "limit" to 30), call("recall", "query" to "dotted", "scope" to "memory"), call("recall", "query" to "guide", "scope" to "memory"), call("recall", "query" to "deeper", "scope" to "memory"), call("recall", "query" to "text", "scope" to "memory"), call("recall", "query" to "soul", "scope" to "memory"),
        ),
    )
    private val seated = Scene("a seat's own conversation", decks, "deck-lanterns", session = chat(turns = listOf(ChatTurn.user("Nix is in my hand.", at = BEGAN))).copy(id = "seat-9"), files = talks, calls = listOf(call("recall", "query" to "hand"), call("recall", "query" to "hand", "scope" to "all"), call("recall", "query" to "Older", "scope" to "all")))
    private val long = "# Notes\n\n" + (1..900).joinToString("\n") { "- Note $it: hold the Nix until the search is spent, and count their hand before the last snare." }
    private fun reaching(name: String, connection: AiConnection) = Scene(
        "how much is in reach: $name", decks, "deck-lanterns", session = chat(turns = listOf(ChatTurn.user("Hello.", at = BEGAN))), settings = ai { it.copy(connections = listOf(connection), active = "one") },
        files = mapOf("ai/USER.md" to "# You\n", "ai/MEMORY.md" to long, "ai/decks/deck-lanterns.md" to long, "ai/guides/deck-lanterns.md" to long.replace("- Note", "- Lines: Note")), calls = listOf(call("context_status")),
    )
    private val picture = Scene(
        "a long picture", decks, "deck-lanterns", session = chat(),
        calls = listOf(79, 80, 81).map { n -> call("resolve_cards", "cards" to List(n) { input("name" to if (it == n - 1) "Gate Runer" else "Lantern Warden", "count" to 1) }) } + call("resolve_cards", "cards" to listOf(input("name" to "Lantern Keeper"), input("count" to 3))),
    )
    private val empty = Scene("a report on a deck with nothing in it", listOf(Kept("deck-none", "Nothing", Deck(emptyList(), emptyList(), emptyList()), null, BEGAN)), "deck-none", session = chat(AiSession.MODE_REFACTOR), calls = listOf(call("session_report", "summary" to "x", "understanding" to 10, "playing" to 20, "mirror" to 30, "why" to "x"), call("session_report", "summary" to "x", "understanding" to 11, "playing" to 20, "mirror" to 30, "why" to "x")))

    // ---- the guide book ------------------------------------------------------------------------------------------------

    private const val BOOK = """{"title":"Lanterns","notesHash":"as-it-was","deckPrint":"as-it-was","chapters":[{"id":"opens","title":"How it opens","summary":"The first turn.","sections":[{"id":"s1","title":"The Warden comes first","blocks":[{"type":"text","id":"b1","text":"Lantern Warden opens the hand, and it calls the Keeper."},{"type":"text","id":"b2","text":"Lantern Keeper follows it to the field at once."},{"type":"lookup","id":"b3","of":"small-world","title":"What reaches what","cards":["Lantern Keeper"]}]}]}]}"""
    private val stamp = GuidePages.stamp(checkNotNull(GuideBook.read(BOOK)).chapters.first())
    private val book = mapOf("ai/guides/deck-lanterns.book.json" to BOOK, "ai/guides/deck-lanterns.md" to "# How Lanterns plays\n\n- Hold the field until dawn.")
    /** The same with no block an older build lacks, which the build under test would not add to. */
    private val older = BOOK.replace(Regex(""",\{"type":"lookup".*?\]\}"""), "")
    private val olderStamp = GuidePages.stamp(checkNotNull(GuideBook.read(older)).chapters.first())
    private val olderBook = book + ("ai/guides/deck-lanterns.book.json" to older)
    private fun guide(vararg more: Pair<String, Any?>) = call("reader_guide", *more)
    private fun dressed(name: String, vararg more: Pair<String, Any?>) = Scene("the book dressed: $name", decks, "deck-lanterns", session = chat(), files = book, calls = listOf(guide("action" to "set_front", *more)))
    private val text = input("type" to "text", "text" to "Lantern Keeper stays when the Warden goes, and the field holds.")
    private val section = input("title" to "When it goes wrong", "blocks" to listOf(text))
    private val books = listOf(
        dressed("names", "card_aliases" to input("Warden" to "Lantern Warden")), dressed("archetypes", "archetypes" to input("Lantern" to "Cards that light the field in this guide.")), dressed("voice", "writing_style" to "Plain and short."), dressed("home", "home" to input("enabled" to true, "artwork" to "none")), dressed("a title too", "title" to "Lanterns again", "writing_style" to "Plain."), dressed("a title", "title" to "Lanterns again"),
        Scene(
            "a chapter reworded and added to", decks, "deck-lanterns", session = chat(), files = book,
            calls = listOf(
                guide("action" to "read_chapter", "id" to "opens"), guide("action" to "facts"),
                guide("action" to "add_section", "id" to "opens", "section" to section), guide("action" to "add_section", "id" to "opens", "base" to "nothing", "section" to section),
                guide("action" to "revise_prose", "base" to stamp, "chapter" to input("id" to "opens", "title" to "How it opens", "summary" to "The first turn.", "sections" to listOf(input("id" to "s1", "title" to "The Warden comes first", "blocks" to listOf(input("type" to "text", "id" to "b1", "text" to "Lantern Warden opens the hand and calls the Keeper."), input("type" to "text", "id" to "b2", "text" to "Lantern Keeper follows it to the field at once."), input("type" to "lookup", "id" to "b3", "of" to "small-world", "title" to "What reaches what", "cards" to listOf("Lantern Keeper"))))))),
                guide("action" to "outline"),
            ),
        ),
        Scene("a section added", decks, "deck-lanterns", session = chat(), files = olderBook, calls = listOf(guide("action" to "add_section", "id" to "opens", "base" to olderStamp, "section" to section), guide("action" to "read_chapter", "id" to "opens"))),
        Scene("another deck's book", decks, "deck-tide", session = chat(AiSession.MODE_WRITE, deck = "deck-lanterns"), files = olderBook, calls = listOf(guide("action" to "facts"), guide("action" to "add_section", "id" to "opens", "base" to olderStamp, "section" to section))),
    )

    // ---- a course and a playbook at their limits -----------------------------------------------------------------------

    private fun replay(id: Int) = "https://www.duelingbook.com/replay?id=$id"
    private fun course(c: Course) = "ai/courses/${c.id}/course.json" to CourseCodec.write(c)
    private val shelves = mapOf(
        course(Course("a-long", "https://guides.example/a", "A long shelf", " ", deckId = "deck-field", deckName = " ", listed = true, createdAt = BEGAN, updatedAt = BEGAN + 1, chapters = listOf(Chapter(1, " ", "https://guides.example/a/1", state = Chapter.State.READ)), replays = (1..61).map { ReplayRef(it, replay(2_000_000 + it * 100), 1, Chapter.State.READ, players = "Rowan vs $it", games = 1) } + ReplayRef(62, replay(1_000_011), 1, Chapter.State.READ, players = "Would be held", games = 1))),
        course(Course("b-named", "https://guides.example/b", "Named", "Sam", deckId = "deck-field", deckName = "By its course", listed = true, createdAt = BEGAN, updatedAt = BEGAN + 5, chapters = listOf(Chapter(1, "One", "https://guides.example/b/1", state = Chapter.State.READ)))),
        "ai/courses/a-long/pages/1.md" to (1..30).joinToString("\n\n") { "The Warden, for the ${it}th time." }, "ai/courses/a-long/replay-notes/1.md" to " ",
    )
    private val plays = (1..25).map { Play("card-$it", Play.Kind.CARD, "Card note $it", "It is the ${it}th.", updatedAt = BEGAN + it) }
    private val limits = Scene(
        "long shelves", decks, "deck-lanterns", session = chat(), files = shelves + ("ai/playbooks/deck-field.json" to PlaybookCodec.write(Playbook("deck-field", plays, 26))),
        calls = listOf(
            call("playbook_search", "deck_id" to "deck-field"), call("playbook_read", "deck_id" to "deck-field", "ids" to (1..21).map { "card-$it" }), call("playbook_read", "deck_id" to "deck-field", "ids" to (1..20).map { "card-$it" }), call("course_search", "deck_id" to "deck-field", "query" to "Warden"), call("course_search", "deck_id" to "deck-field", "query" to "Warden", "limit" to 0), call("course_open", "deck_id" to "deck-field", "ref" to " "),
            call("course_open", "deck_id" to "deck-field", "ref" to "a-long: contents"), call("course_open", "deck_id" to "deck-field", "ref" to "ch. 1 and ch. 2"), call("replay_library"), call("replay_library", "query" to "Rowan"), call("replay_library", "query" to "Would"), call("replay_library", "open" to "${2_000_100}", "what" to "notes"),
        ),
    )
    private val alone = DuelGame.start(DuelHeader("duel-1", 7L, listOf(decks[1], decks[0]).map { SeatSetup(it.name, it.deck.main.map { c -> c.value }, it.deck.extra.map { c -> c.value }, it.id, it.name) }, solo = true, created = BEGAN), BEGAN)
    private val table = Scene("one player's table, the deck on it", decks, "deck-lanterns", session = chat(AiSession.MODE_DUEL), settings = NeuePreferences().let { it.copy(duel = it.duel.copy(aiSeat = 1)) }, files = mapOf("duel/current.json" to DuelCodec.encode(alone.record()), "ai/playbooks/${decks[1].id}.json" to PlaybookCodec.write(Playbook(decks[1].id, plays.take(2), 3))), calls = listOf(call("playbook_search")))

    // ---- Shootout's patterns in the brain --------------------------------------------------------------------------------

    private fun patterns(name: String, deck: String, opponent: String?) = Scene(
        "patterns of Shootout: $name", ShootoutToolScenes.decks, deck, session = chat(), shootout = "deck-lanterns" to opponent, results = true, settings = ai { it.copy(brainInsights = true) },
        files = mapOf(ShootoutPaths.file("deck-lanterns", opponent) to ShootoutToolScenes.judged(opponent, 200, wall = true)), calls = listOf(call("shootout_state"), call("shootout_results"), call("brain_candidates"), call("brain_candidates", "deck_id" to "deck-tide")),
    )

    val scenes = listOf(deleted, copied, torn, finding, seated, reaching("a small window", AiConnection("one", "local", "Mine", "a-model", window = 9_000)), reaching("none said", AiConnection("one", "lmstudio", "Mine", "a-model", window = 0)), reaching("a large one", AiConnection("one", "anthropic", "Mine", "a-model")), picture, empty) + books +
        listOf(limits, table, patterns("alone", "deck-lanterns", null), patterns("a matchup", "deck-lanterns", "deck-field"))
}

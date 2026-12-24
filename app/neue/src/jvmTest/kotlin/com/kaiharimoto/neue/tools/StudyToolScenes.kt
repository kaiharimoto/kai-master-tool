package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.ai
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes

/** What a course's study asks of its own record, and what is asked of the seminars kept and of what Ai's runs used. */
object StudyToolScenes {
    private val decks = listOf(Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2), emptyList(), emptyList()), null, BEGAN), Kept("deck-field", "Embers", Deck(codes(4), emptyList(), emptyList()), null, BEGAN + DAY))

    // ---- a course ------------------------------------------------------------------------------------------------------

    private fun url(n: Int) = "https://guides.example/harbour/$n"
    private fun replay(id: Int) = "https://www.duelingbook.com/replay?id=$id"
    private val course = Course(
        "course-1", "https://guides.example/harbour", "The Harbour Course", "Rowan", deckId = "deck-lanterns", deckName = "Lanterns", listed = true, createdAt = BEGAN, updatedAt = BEGAN,
        chapters = listOf(
            Chapter(1, "Opening hands", url(1), Chapter.Kind.TEXT, Chapter.State.READ, words = 210), Chapter(2, "Going second", url(2), Chapter.Kind.VIDEO, Chapter.State.READ, notesMark = 0),
            Chapter(3, "Not read", url(3)), Chapter(4, "A long one", url(4), state = Chapter.State.NOTED),
        ),
        replays = listOf(
            ReplayRef(1, replay(1_000_001), 1, Chapter.State.NOTED, players = "Rowan vs Sam", games = 1), ReplayRef(2, replay(1_000_002), 2, Chapter.State.READ, players = "Rowan vs Kit", games = 2, notesMark = 3),
            ReplayRef(3, replay(1_000_003), 2, Chapter.State.READ, players = "Rowan vs Held", games = 1, exam = true), ReplayRef(4, replay(1_000_004), 2), ReplayRef(5, replay(1_000_005), 2, Chapter.State.READ),
        ),
    )
    private fun words(of: Int, about: String) = (1..of).joinToString(" ") { if (it % 9 == 0) "$about." else "word$it" }
    private fun sent(first: String, second: String, card: String) = """{"action":"Duel","version":"2","format":"ar","player1":{"username":"$first"},"player2":{"username":"$second"},"plays":[
        {"play":"Pick first","username":"$first","seconds":2,"log":{"public_log":"$first chose to go first"}},{"play":"Normal Summon","username":"$first","seconds":5,"card":{"name":"$card"},"log":{"public_log":"Normal Summoned \"$card\" in Attack Position to M-3"}},
        {"play":"End turn","username":"$first","seconds":8},{"play":"Enter DP","username":"$second","seconds":9,"log":{"public_log":"Entered Draw Phase"}},{"play":"Admit defeat","username":"$second","seconds":20}]}"""
    private fun kept(c: Course) = "ai/courses/${c.id}/course.json" to CourseCodec.write(c)
    private const val HERE = "ai/courses/course-1"
    private val pages = mapOf(
        kept(course),
        "$HERE/pages/1.md" to "# Opening hands\n\n${words(60, "Keep the Lantern Warden")}\n\n## Two of them\n\n${words(70, "Tidecaller Nix waits")}\n\n## A quiet hand\n\nSet the snare and pass.\n\n## The rest\n\n${words(50, "Nothing more")}",
        "$HERE/pages/2.md" to "", "$HERE/pages/4.md" to "# A long one\n\n" + words(3_000, "Ash of Lanterns goes last"), "$HERE/notes/1.md" to "- Keep it (§1).\n", "$HERE/notes/4.md" to "<fill 299970>",
        "$HERE/replays/1.md" to "# Replay 1\n\n${words(60, "Lantern Keeper")}\n\n## Game 2\n\n${words(60, "Snare of Echoes")}", "$HERE/replays/1.json" to sent("Rowan", "Sam", "Lantern Warden"), "$HERE/replays/2.json" to sent("Rowan", "Kit", "Lantern Keeper"),
        "$HERE/replays/3.md" to "# Replay 3\n\nHeld Lantern Warden", "$HERE/replays/3.json" to sent("Held", "Rowan", "Lantern Warden"), "$HERE/replays/5.json" to "{", "$HERE/replay-notes/1.md" to "Warden first [replay 1 §1].",
    )
    private fun ask(tool: String, vararg pairs: Pair<String, Any?>, unit: String? = null) = call(tool, *pairs, by = By.Study("deck-lanterns", unit = unit))
    private val tools = arrayOf("course_state", "course_chapters", "course_read", "course_notes", "replay_read", "replay_notes", "course_cards", "notes_coverage", "course_replays")
    private fun ill(tool: String) = listOf(ask(tool), ask(tool, "nonsense" to 1), ask(tool, "chapter" to "one"), ask(tool, "replay" to listOf(1), "notes" to 4, "chapters" to "words"))

    private val unasked = Scene("no course is studied", decks, "deck-lanterns", session = chat(AiSession.MODE_COURSE), files = pages, calls = tools.map { call(it) } + call("course_read", "chapter" to 1) + call("course_notes", "chapter" to 1, "notes" to "x") + call("replay_read", "replay" to 1))
    private val gone = Scene("a course that is gone", decks, "deck-lanterns", calls = tools.flatMap(::ill))
    private val reading = Scene(
        "a course's record read", decks, "deck-lanterns", files = pages,
        calls = tools.flatMap(::ill) + listOf(
            ask("course_read", "chapter" to 1), ask("course_read", "chapter" to 1, "what" to "notes"), ask("course_read", "chapter" to 1, "section" to 2), ask("course_read", "chapter" to 1, "section" to 2, "through" to 3), ask("course_read", "chapter" to 1, "section" to 3, "through" to 1), ask("course_read", "chapter" to 1, "section" to 90),
            ask("course_read", "chapter" to 2), ask("course_read", "chapter" to 3), ask("course_read", "chapter" to 3, "what" to "notes"), ask("course_read", "chapter" to 4), ask("course_read", "chapter" to 4, "from" to 12_000), ask("course_read", "chapter" to 9),
            ask("replay_read", "replay" to 1), ask("replay_read", "replay" to 1, "what" to "notes"), ask("replay_read", "replay" to 1, "section" to 1), ask("replay_read", "replay" to 2), ask("replay_read", "replay" to 2, "what" to "notes"), ask("replay_read", "replay" to 3), ask("replay_read", "replay" to 9),
            ask("course_cards", "chapter" to 1), ask("course_cards", "chapter" to 1, "section" to 1), ask("course_cards", "chapter" to 1, "section" to 4), ask("course_cards", "chapter" to 2), ask("course_cards", "chapter" to 1, "replay" to 1), ask("course_cards", "replay" to 1, "section" to 1, "through" to 9), ask("course_cards", "replay" to 3), ask("course_cards", "chapter" to 4),
            ask("notes_coverage", "chapter" to 1), ask("notes_coverage", "chapter" to 1, "section" to 1), ask("notes_coverage", "chapter" to 1, "section" to 2, "through" to 4), ask("notes_coverage", "chapter" to 3), ask("notes_coverage", "replay" to 1), ask("notes_coverage", "replay" to 3),
            ask("course_replays"), ask("course_replays", "player" to "Sam"), ask("course_replays", "player" to " "), ask("course_replays", "player" to "Nobody"),
        ),
    )
    private val noting = Scene(
        "a course's notes taken", decks, "deck-lanterns", files = pages,
        calls = listOf(
            ask("course_notes", "chapter" to 1, "notes" to "  - Keep Warden (ch. 1 §1).\n- Nix waits [ch. 1 §2].  "), ask("course_notes", "chapter" to 1, "notes" to "- And the rest §4.", "append" to true), ask("course_notes", "chapter" to 2, "notes" to "- A part going."), ask("course_notes", "chapter" to 2, "notes" to "- Another part."),
            ask("course_notes", "chapter" to 3, "notes" to "- Nothing read.", "append" to true), ask("course_notes", "chapter" to 3, "notes" to " "), ask("course_notes", "chapter" to 9, "notes" to "x"), ask("course_notes", "chapter" to 4, "notes" to "One more line.", "append" to true), ask("course_notes", "chapter" to 4, "notes" to "One more line, and that is one too many.", "append" to true),
            ask("course_notes", "chapter" to 1, "notes" to "x", unit = "ch. 2"), ask("course_notes", "chapter" to 2, "notes" to "- Its own.", unit = "ch. 2"), ask("replay_notes", "replay" to 2, "notes" to "x", unit = "ch. 2"), ask("replay_notes", "replay" to 1, "notes" to "- Its own (replay 1 §2).", unit = "replay 1"),
            ask("replay_notes", "replay" to 2, "notes" to "- After the first part."), ask("replay_notes", "replay" to 3, "notes" to "x"), ask("replay_notes", "replay" to 9, "notes" to "x"), ask("replay_notes", "replay" to 1, "notes" to "\n"), ask("notes_coverage", "chapter" to 1), ask("notes_coverage", "replay" to 1),
            ask("course_chapters", "chapters" to listOf(input("title" to "x", "url" to url(1)))),
        ),
    )
    private fun chapters(vararg of: Pair<String, String>) = "chapters" to of.map { (title, at) -> input("title" to title, "url" to at) }
    private val listing = Scene(
        "a course's contents recorded", decks, "deck-lanterns", files = mapOf(kept(Course("course-1", "https://guides.example/harbour", deckId = "deck-lanterns", deckName = "Lanterns", createdAt = BEGAN))),
        calls = listOf(
            ask("course_state"), ask("course_replays"), ask("course_chapters", chapters()), ask("course_chapters", chapters("Off the course" to "https://elsewhere.example/1", " " to url(1), "Plain" to "http://guides.example/harbour/1", "A replay" to replay(1_000_001))),
            ask("course_chapters", chapters(" One " to url(1), "Again" to url(1), "Two, " + "so long ".repeat(40) to url(2), "Off" to "https://elsewhere.example/1"), "title" to "The Harbour Course", "author" to "Rowan ".repeat(20)), ask("course_chapters", chapters("One" to url(1))), ask("course_state"),
        ),
    )
    private val many = Scene(
        "every card named", decks, "deck-lanterns", files = mapOf(kept(course), "$HERE/pages/1.md" to DeckToolScenes.cards.joinToString("\n\n") { "We play ${it.name}, sometimes." }), calls = listOf(ask("course_cards", "chapter" to 1), ask("course_state")),
    )

    // ---- the seminars ----------------------------------------------------------------------------------------------------

    private fun seminar(id: String, deck: String, name: String, at: Long, minutes: Long, state: String, lines: Int, title: String = "") = Seminar(
        id = id, title = title, deck = deck, deckName = name, startedAt = at, durationMs = minutes * 60_000,
        speech = (0 until lines).map { SpeechSegment(it * 9_000L, it * 9_000L + 4_000, if (it % 5 == 2) "Keep the Lantern Warden, line $it." else "Then we talk of something else, line $it.") },
        events = (0 until lines / 2).map { SeminarEvent(it * 20_000L + 5_000, SeminarEvent.DECK_EDIT, "Added Lantern Warden, time $it") } + SeminarEvent(1_000, SeminarEvent.MARK, "A mark\nin two lines"),
        transcription = Transcription(state = state, upToMs = 95_000),
    )
    private fun put(s: Seminar) = "ai/seminars/${s.deck}/${s.id}.json" to SeminarCodec.write(s)
    private val seminars = mapOf(
        put(seminar("s-1", "deck-lanterns", "Lanterns", BEGAN, 12, Transcription.DONE, 9)), put(seminar("s-2", "deck-lanterns", "", BEGAN + 9 * DAY, 75, Transcription.PARTIAL, 420)), put(seminar("s-3", "deck-field", "Embers", BEGAN + 2 * DAY, 1, Transcription.NONE, 2)),
        put(Seminar(id = "s-4", deck = "deck-lanterns", deckName = "Lanterns")), "ai/seminars/deck-lanterns/torn.json" to "{", "ai/seminars/deck-lanterns/.hidden.json" to SeminarCodec.write(seminar("s-5", "deck-lanterns", "", BEGAN, 1, Transcription.NONE, 1)),
    )
    private val heard = Scene(
        "seminars kept", decks, "deck-lanterns", session = chat(), files = seminars,
        calls = badly("seminar_search", "query" to 4) + badly("seminar_read", "id" to 4) + listOf(
            call("seminar_search", "deck_id" to "all"), call("seminar_search", "deck_id" to "deck-field"), call("seminar_search", "deck_id" to "deck-gone"), call("seminar_search", "query" to "warden"), call("seminar_search", "query" to "warden", "limit" to 2), call("seminar_search", "query" to "warden", "limit" to 0), call("seminar_search", "query" to "warden", "deck_id" to "all", "limit" to 900),
            call("seminar_search", "query" to "zzzz"), call("seminar_search", "query" to " "), call("seminar_search", by = By.Study("deck-field")), call("seminar_read", "id" to "s-1"), call("seminar_read", "id" to "s-9"), call("seminar_read", "id" to "s-5"), call("seminar_read", "id" to "s-4"),
            call("seminar_read", "id" to "s-1", "from" to "0:20", "to" to "1:00"), call("seminar_read", "id" to "s-1", "from" to "0:20"), call("seminar_read", "id" to "s-1", "to" to " 0:10 "), call("seminar_read", "id" to "s-1", "from" to "soon"), call("seminar_read", "id" to "s-1", "from" to "0:10", "to" to "later"), call("seminar_read", "id" to "s-1", "from" to "9:00:00"),
            call("seminar_read", "id" to "s-2"), call("seminar_read", "id" to "s-2", "part" to 2), call("seminar_read", "id" to "s-2", "part" to 90), call("seminar_read", "id" to "s-2", "part" to -1), call("seminar_read", "id" to "s-2", "from" to "0:00"),
        ),
    )
    private val unheard = Scene("no seminar kept", decks, session = chat(), calls = listOf(call("seminar_search"), call("seminar_search", "query" to "warden"), call("seminar_read", "id" to "s-1")))
    private val anywhere = Scene("seminars with no deck in view", decks, session = chat(), files = seminars, calls = listOf(call("seminar_search")))

    // ---- what the runs used ------------------------------------------------------------------------------------------------

    private fun ran(id: String, provider: String, model: String, hoursAgo: Long, usage: Usage) =
        RunTrace(id = id, session = "chat conv-1", mode = "chat", provider = provider, model = model, started = -hoursAgo * 3_600_000, ended = -hoursAgo * 3_600_000 + 9_000, usage = usage)
    private val api = AiConnection("con-1", provider = "anthropic", model = "example-large", label = "")
    private val plan = AiConnection("con-2", provider = "claude-code", model = "", label = "My plan")
    private val other = AiConnection("con-3", provider = "openai", model = "", label = " ")
    private fun trace(day: String, vararg runs: RunTrace) = "ai/traces/$day.jsonl" to runs.joinToString("\n") { run -> TraceBook.line(run).replace(Regex("\":-(\\d+)")) { "\":<ago ${it.groupValues[1]}>" } }
    private val used = Scene(
        "what the runs used", decks, "deck-lanterns", session = chat(), settings = ai { it.copy(connections = listOf(api, plan, other)) },
        files = mapOf(
            trace("2001-01-01", ran("r-0", "anthropic", "example-large", 3, Usage(input = 9_000_000, output = 9_000_000))),
            trace("2001-01-02", ran("r-1", "anthropic", "example-large", 40, Usage(input = 120_000, output = 4_000)), ran("r-2", "claude-code", "", 3, Usage(input = 800_000, output = 70_000))),
            trace("2001-01-03", ran("r-3", "openai", "some-model", 3, Usage(input = 1_000, output = 10)), ran("r-4", "anthropic", "another", 3, Usage(input = 5, output = 5))), "ai/traces/2001-01-04.jsonl" to "{\n\nnot a run", "ai/traces/notes.txt" to "x",
        ) + (5..9).associate { trace("2001-01-0$it", ran("r-$it", "anthropic", "example-large", 3, Usage(input = 10_000, output = 500))) },
        calls = badly("usage_status"),
    )
    private val unused = Scene("no connection", decks, session = chat(), calls = badly("usage_status"))

    // ---- the roles of a crew, and the code Ai wrote ------------------------------------------------------------------------

    private fun coded(name: String, kind: String, summary: String) = CodeCodec.write(CodePackage(name, 1, kind, summary, "function main() {}", "", example = "{}", at = BEGAN, model = "example-large"))
    private val spread = coded("spread", "instrument", "How far apart.")
    private val sorter = coded("sorter", "classifier", "Which hands.")
    private fun admission(critic: String) = Admission(gates = listOf(Admission.Gate("decodes", true, "")), author = "example-large", critic = critic, at = BEGAN)
    private val library = mapOf(
        "ai/${CodePaths.manifest("deck-lanterns")}" to CodeCodec.write(CodeManifest(inUse = mapOf("spread" to 1, "Zoo" to 2, "sorter" to 1, "late" to 1, "bad" to 1))),
        "ai/${CodePaths.version("deck-lanterns", "spread", 1)}" to spread, "ai/${CodePaths.version("deck-lanterns", "sorter", 1)}" to sorter, "ai/${CodePaths.version("deck-lanterns", "late", 1)}" to coded("late", "prior", "Not looked at."), "ai/${CodePaths.version("deck-lanterns", "bad", 1)}" to "{",
        "ai/${CodeTools.admittedPath("deck-lanterns")}" to CodeTools.writeAdmitted(mapOf(CodeTools.hash(spread) to admission("another"), CodeTools.hash(sorter) to admission("example-large"))),
        "ai/${CodePaths.manifest("deck-field")}" to "{",
    )
    private val listed = Scene(
        "roles and code", decks, "deck-lanterns", session = chat(), files = library,
        calls = badly("agent_roles") + badly("code_list", "deck_id" to 4) + listOf(call("code_list", "deck_id" to "open"), call("code_list", "deck_id" to "deck-field"), call("code_list", "deck_id" to "deck-gone")),
    )
    private val bare = Scene("roles with no conversation, code with no deck", decks, calls = listOf(call("agent_roles"), call("code_list"), call("code_list", "deck_id" to "deck-lanterns")))

    val scenes = listOf(listed, bare, unasked, gone, reading, noting, listing, many, heard, unheard, anywhere, used, unused)
}

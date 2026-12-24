package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call

/** What a deck is learned with, but the engine's own check of a line: its playbook, the courses that teach it and the replays kept. All made up. */
object LearnToolScenes {
    private val person = listOf(Source("the person"))
    private val book = Playbook(
        "deck-lanterns",
        entries = listOf(
            Play("line-1", Play.Kind.LINE, "One Warden", "The whole line from one Lantern Warden in hand.", cards = listOf("Lantern Warden"), needs = listOf("Lantern Warden"),
                steps = listOf(Step("Lantern Warden", "Normal Summon", "a search")), endBoard = "Lantern Colossus", sources = person,
                confidence = Play.Confidence.VERIFIED, check = Check(tool = Check.ENGINE, at = 1, deck = "another version")),
            Play("decision-1", Play.Kind.DECISION, "Keep the Keeper", "Hold it for the next turn.", situation = "With both in hand", choice = "Lead with the Warden", why = "It is the search.",
                against = "Tide", sources = person, confidence = Play.Confidence.INFERRED),
            Play("card-1", Play.Kind.CARD, "Lantern Warden", "It starts every turn and is the card to protect.", cards = listOf("Lantern Warden", "The Old Lamp"), sources = person),
        ),
        next = 10,
    )

    private fun page(id: String, n: Int) = "https://guides.example/$id/$n"
    private fun replay(n: Int, id: Int, exam: Boolean = false) =
        ReplayRef(n, "https://www.duelingbook.com/replay?id=$id", 1, players = "Ann vs Bo $n", games = n, state = Chapter.State.NOTED, exam = exam)

    private fun course(id: String, deck: String, at: Long, vararg replays: ReplayRef) = Course(
        id, "https://guides.example/$id", title = "The $id guide", author = "A Writer", deckId = deck, deckName = "Lanterns", listed = true, updatedAt = at,
        chapters = listOf(Chapter(1, "Opening", page(id, 1), state = Chapter.State.NOTED), Chapter(2, "Later", page(id, 2))), replays = replays.toList(),
    )

    private val courses = listOf(
        course("first", "deck-lanterns", 9, replay(1, 111), replay(2, 222, exam = true)),
        course("second", "deck-lanterns", 5, replay(1, 222)),
        course("third", "deck-old", 3),
    )
    private val files = mapOf(
        "ai/${PlaybookPaths.of("deck-lanterns")}" to PlaybookCodec.write(book),
        "ai/${PlaybookPaths.of("deck-field")}" to "{ not one",
        "ai/${CoursePaths.page("first", 1)}" to "# Opening\n\nLead with the Lantern Warden.\n\nThen the Keeper follows.",
        "ai/${CoursePaths.notes("first", 1)}" to "§1 The Warden leads.",
        "ai/${CoursePaths.replayText("first", 1)}" to "Turn 1: the Warden of the first.",
        "ai/${CoursePaths.replayNotes("first", 1)}" to "The Warden was answered.",
        "ai/${CoursePaths.replayText("first", 2)}" to "Turn 1: the Warden, held out.",
        "ai/${CoursePaths.replayText("second", 1)}" to "Turn 1: the Warden, held out too.",
    ) + courses.associate { "ai/${CoursePaths.dir(it.id)}/course.json" to CourseCodec.write(it) }

    private val talk = DeckToolScenes.chat(said = "The Warden opens 40% of my hands.", deck = "deck-lanterns")
    private fun entry(vararg pairs: Pair<String, Any?>) = input(*pairs)
    private val keeper = entry("kind" to "card", "title" to "Lantern Keeper", "body" to "It opens 40% of hands beside the Warden.", "cards" to listOf("Lantern Keeper"), "source" to "the person")

    val scenes: List<Scene> = listOf(
        Scene(
            "a playbook read", DeckToolScenes.decks, "deck-lanterns", session = talk, files = files,
            calls = badly("playbook_search", "from" to "far") + badly("playbook_read", "ids" to 7) + badly("playbook_gaps", "deck_id" to 7) + listOf(
                call("playbook_search", "query" to "warden", "limit" to 1),
                call("playbook_search", "query" to "warden", "limit" to 1, "from" to 1),
                call("playbook_search", "from" to 50),
                call("playbook_search", "query" to "harbour"),
                call("playbook_search", "kind" to "decision"),
                call("playbook_search", "cards" to listOf("Lantern Warden"), "source" to "the person"),
                call("playbook_search", "deck_id" to "deck-tide"),
                call("playbook_search", "deck_id" to "deck-field"),
                call("playbook_read", "ids" to listOf("line-1", "line-9")),
                call("playbook_read", "ids" to listOf("card-1")),
                call("playbook_gaps", "deck_id" to "deck-tide"),
                call("playbook_gaps", "deck_id" to "deck-field"),
                call("playbook_search", by = By.Study("deck-tide")),
                call("playbook_search", by = By.Agent("student", crew = "swarm-1")),
            ),
        ),
        Scene(
            "a playbook written", DeckToolScenes.decks, "deck-lanterns", session = talk, files = files,
            calls = badly("playbook_write", "op" to 7) + listOf(
                call("playbook_write", "op" to "add"),
                call("playbook_write", "op" to "update"),
                call("playbook_write", "op" to "update", "id" to "card-1"),
                call("playbook_write", "op" to "merge"),
                call("playbook_write", "op" to "remove"),
                call("playbook_write", "op" to "burn"),
                call("playbook_write", "op" to "add", "entry" to keeper),
                call("playbook_write", "op" to "add", "entry" to keeper),
                call("playbook_write", "op" to "add", "entry" to entry("kind" to "card", "title" to "Gate Runner", "body" to "It opens 73% of hands, nobody said.", "source" to "the person")),
                call("playbook_write", "op" to "add", "entries" to listOf(
                    entry("kind" to "line", "title" to "Two Lanterns", "body" to "The line with both Lanterns in hand.", "cards" to listOf("Warden", "The Older Lamp"), "needs" to listOf("Lantern Warden"),
                        "steps" to listOf("Lantern Warden: Normal Summon → a search", null, "Pass", entry("card" to "Lantern Keeper", "action" to "Special Summon")),
                        "end_board" to "Lantern Colossus", "through" to listOf("a negate"), "weakTo" to listOf("a board wipe"), "confidence" to "verified", "sources" to listOf("the person", entry("ref" to "replay 1", "note" to "game 1"))),
                    entry("kind" to "matchup", "title" to "Against Tide", "body" to "Go first and keep the negate for the Snare.", "against" to "tide", "going" to "second", "source" to "the person"),
                    entry("kind" to "song", "title" to "None"),
                )),
                call("playbook_write", "op" to "update", "id" to "card-1", "entry" to entry("why" to "It is the only search.")),
                call("playbook_write", "op" to "update", "id" to "card-9", "entry" to entry("why" to "It is.")),
                call("playbook_write", "op" to "merge", "keep" to "card-1", "fold" to listOf("card-2")),
                call("playbook_write", "op" to "remove", "id" to "decision-1"),
                call("playbook_write", "op" to "remove", "id" to "decision-1"),
                call("playbook_write", "op" to "remove", "id" to "card-1", "deck_id" to "deck-field"),
                call("playbook_write", "op" to "add", "entry" to keeper, "deck_id" to "deck-lanterns", by = By.Study("deck-tide")),
                call("playbook_write", "op" to "add", "entry" to keeper, by = By.Agent("student", crew = "swarm-1")),
                call("playbook_gaps"),
            ),
        ),
        Scene(
            "a run about a matchup", DeckToolScenes.decks, "deck-lanterns", files = files,
            session = talk.copy(mode = AiSession.MODE_TUNE, againstId = "deck-tide", againstName = "The Tide deck"),
            calls = listOf(call("playbook_write", "op" to "add", "entry" to entry("kind" to "matchup", "title" to "Tide", "body" to "Keep the negate for the Snare, always.", "cards" to listOf("Snare"), "against" to "Tide", "source" to "the person"))),
        ),
        Scene(
            "courses and replays", DeckToolScenes.decks, "deck-lanterns", session = talk, files = files,
            calls = badly("course_search", "query" to 7) + badly("course_open", "ref" to 7) + badly("replay_library", "open" to 7) + listOf(
                call("course_search", "query" to "warden"),
                call("course_search", "query" to "warden", "limit" to 1),
                call("course_search", "query" to "harbour"),
                call("course_search", "query" to "warden", "deck_id" to "deck-old"),
                call("course_search", "query" to "warden", "deck_id" to "deck-tide"),
                call("course_open", "ref" to "contents"),
                call("course_open", "ref" to "second: contents"),
                call("course_open", "ref" to "contents", "course" to "second"),
                call("course_open", "ref" to "ch. 1"),
                call("course_open", "ref" to "First: CH. 1"),
                call("course_open", "ref" to "first: ch. 1 notes"),
                call("course_open", "ref" to "ch. 1", "from" to 900),
                call("course_open", "ref" to "ch. 2"),
                call("course_open", "ref" to "ch. 2 notes"),
                call("course_open", "ref" to "ch. 7"),
                call("course_open", "ref" to "ch. 99999999999"),
                call("course_open", "ref" to "the end"),
                call("course_open", "ref" to "replay 1"),
                call("course_open", "ref" to "replay 1 notes"),
                call("course_open", "ref" to "replay 2"),
                call("course_open", "ref" to "second: replay 1"),
                call("course_open", "ref" to "replay 7"),
                call("replay_library", "query" to "ann"),
                call("replay_library", "query" to "zed"),
                call("replay_library", "open" to " [111] "),
                call("replay_library", "open" to "111", "what" to "notes"),
                call("replay_library", "open" to "222"),
            ),
        ),
        Scene("no deck in view", session = DeckToolScenes.chat(), calls = listOf(call("playbook_search"), call("course_search", "query" to "warden"), call("replay_library"))),
    )
}

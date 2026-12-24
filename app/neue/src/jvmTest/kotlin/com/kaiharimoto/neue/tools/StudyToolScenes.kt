package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.neue.tools.DeckToolScenes.call

/** A course study's own tools that work from what is kept, asked by a step of it (`course-1`, as [By.Study] is) and by a conversation. All made up. */
object StudyToolScenes {
    private const val ID = "course-1"
    private val study = By.Study("deck-lanterns")
    private fun replay(n: Int, exam: Boolean = false) =
        ReplayRef(n, "https://www.duelingbook.com/replay?id=${n}11", 1, players = if (n == 3) "" else "Ann vs Bo $n", games = n - 1, state = if (n == 3) Chapter.State.PENDING else Chapter.State.NOTED, exam = exam)

    private val course = Course(
        ID, "https://guides.example/lanterns", title = "The Lantern guide", author = "A Writer", deckId = "deck-lanterns", deckName = "Lanterns", listed = true, updatedAt = 9,
        chapters = listOf(
            Chapter(1, "Opening", "https://guides.example/lanterns/1", kind = Chapter.Kind.TEXT, state = Chapter.State.NOTED, words = 130),
            Chapter(2, "Later", "https://guides.example/lanterns/2"),
            Chapter(3, "Under way", "https://guides.example/lanterns/3", state = Chapter.State.READ, notesMark = 5),
        ),
        replays = listOf(replay(1), replay(2, exam = true), replay(3)),
    )
    private val sixty = "word ".repeat(60)
    private val page = "# One\n\nLantern Warden leads, and Gate Runner ends it. $sixty\n\n# Two\n\n$sixty\n\n# Three\n\nShort."

    private fun files(c: Course) = mapOf(
        "ai/${CoursePaths.course(ID)}" to CourseCodec.write(c),
        "ai/${CoursePaths.page(ID, 1)}" to page,
        "ai/${CoursePaths.page(ID, 3)}" to page,
        "ai/${CoursePaths.notes(ID, 1)}" to "It leads (§1).\n",
        "ai/${CoursePaths.notes(ID, 3)}" to "Begun (§1).\n",
        "ai/${CoursePaths.replayText(ID, 1)}" to "Turn 1: the Lantern Warden.",
        "ai/${CoursePaths.replayText(ID, 2)}" to "Turn 1: held out.",
    )

    private fun asked(tool: String, vararg pairs: Pair<String, Any?>) = call(tool, *pairs, by = study)
    private val contents = listOf(
        input("title" to " One ", "url" to "https://guides.example/lanterns/a"),
        input("title" to "", "url" to "https://guides.example/lanterns/b"),
        input("title" to "Off", "url" to "https://elsewhere.example/c"),
        input("title" to "Again", "url" to "https://guides.example/lanterns/a"),
        input("title" to "Two", "url" to "https://guides.example/lanterns/d"),
        input("title" to "Duel", "url" to "https://www.duelingbook.com/replay?id=5"),
    )

    val scenes: List<Scene> = listOf(
        Scene(
            "a study reads", DeckToolScenes.decks, "deck-lanterns", session = DeckToolScenes.chat(), files = files(course),
            calls = listOf(
                call("course_state"),
                asked("course_state"),
                asked("course_state", "nonsense" to 1),
                asked("course_chapters", "chapters" to contents),
                asked("course_read"),
                asked("course_read", "chapter" to "one"),
                asked("course_read", "chapter" to 1),
                asked("course_read", "chapter" to 1, "section" to 2),
                asked("course_read", "chapter" to 1, "section" to 2, "through" to 1),
                asked("course_read", "chapter" to 1, "section" to 9),
                asked("course_read", "chapter" to 1, "what" to "notes"),
                asked("course_read", "chapter" to 2),
                asked("course_read", "chapter" to 2, "what" to "notes"),
                asked("course_read", "chapter" to 7),
                asked("replay_read", "replay" to 1),
                asked("replay_read", "replay" to 1, "what" to "notes"),
                asked("replay_read", "replay" to 2),
                asked("replay_read", "replay" to 3),
                asked("replay_read", "replay" to 7),
                asked("course_cards"),
                asked("course_cards", "chapter" to 1),
                asked("course_cards", "chapter" to 1, "section" to 2),
                asked("course_cards", "chapter" to 2),
                asked("course_cards", "replay" to 1),
                asked("course_cards", "replay" to 2),
                asked("notes_coverage"),
                asked("notes_coverage", "chapter" to 1),
                asked("notes_coverage", "chapter" to 1, "section" to 1),
                asked("notes_coverage", "replay" to 2),
                asked("course_replays"),
            ),
        ),
        Scene(
            "a study takes notes", DeckToolScenes.decks, "deck-lanterns", session = DeckToolScenes.chat(), files = files(course),
            calls = listOf(
                asked("course_notes"),
                asked("course_notes", "chapter" to 1, "notes" to "  "),
                asked("course_notes", "chapter" to 7, "notes" to "None"),
                asked("course_notes", "chapter" to 1, "notes" to " It leads (§1). "),
                asked("course_notes", "chapter" to 1, "notes" to "Then the rest (§2).", "append" to true),
                asked("notes_coverage", "chapter" to 1),
                asked("course_notes", "chapter" to 3, "notes" to "More of it (§2)."),
                asked("course_notes", "chapter" to 1, "notes" to "a".repeat(300_001)),
                asked("replay_notes", "replay" to 1, "notes" to "The Warden was answered."),
                asked("replay_notes", "replay" to 2, "notes" to "Seen."),
                asked("replay_notes", "replay" to 7, "notes" to "None."),
            ),
        ),
        Scene(
            "a study's contents", DeckToolScenes.decks, "deck-lanterns", session = DeckToolScenes.chat(), files = files(course.copy(listed = false, chapters = emptyList(), replays = emptyList())),
            calls = listOf(
                asked("course_state"),
                asked("course_chapters"),
                asked("course_chapters", "chapters" to listOf(contents[2])),
                asked("course_chapters", "title" to "Another", "chapters" to contents),
                asked("course_chapters", "chapters" to contents),
            ),
        ),
        Scene("no course", session = DeckToolScenes.chat(), calls = listOf(asked("course_state"))),
    )
}

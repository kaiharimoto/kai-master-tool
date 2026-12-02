package com.kaiharimoto.mastertool.core.ai.course

/**
 * Courses whose deck is gone (`W.md` §12.1: a course is costly to make again, so it stays when its deck is deleted), shown
 * as orphaned and pointed at a deck of the library by the person's click (2026-12). Pointing moves only the course's own
 * file — its chapters, notes, pages, replays and exams are the course's and go with it; what it wrote into the deleted
 * deck's guide and playbook went with that deck, and the next study writes into the new one.
 */
object CourseOrphans {
    /** The courses studied for a deck not among [deckIds], in the order given. A course for no deck is not an orphan. */
    fun orphaned(courses: List<Course>, deckIds: Set<String>): List<Course> =
        courses.filter { it.deckId.isNotBlank() && it.deckId !in deckIds }

    /** Why [course] cannot be pointed at [deckId] now, or null when it can. */
    fun refusal(course: Course, deckId: String, deckIds: Set<String>, all: List<Course>, busy: Boolean): String? = when {
        busy -> "A study or an exam is running: point the course at a deck once it is done."
        deckId.isBlank() || deckId !in deckIds -> "Save the deck to your library first."
        course.deckId in deckIds -> "This course's deck is still in your library."
        all.any { it.id != course.id && it.deckId == deckId && it.start == course.start } -> "That deck already has this course."
        else -> null
    }

    /** [course] pointed at [deckId] ([deckName]); nothing else of it changes. */
    fun repoint(course: Course, deckId: String, deckName: String, now: Long): Course =
        course.copy(deckId = deckId, deckName = deckName, updatedAt = now)
}

package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** O.4c: each write kept with its undo; an undo touches only what that write did, never what changed since. */
class CrewReviewTest {
    private val base = CrewWrite(1, "t1", "worker", "memory", "guide:d1", "two entries", 0, "guides/d1.md", "")
    private fun play(id: String, title: String) = Play(id, Play.Kind.entries.first(), title)

    @Test
    fun aMemoryWriteUndoesItsOwnEntriesAndNothingElse() {
        val w = CrewReview.memory(base, "- a\n", "- a\n- b\n")!!
        assertEquals(listOf("b"), w.added.map { it.trim().removePrefix("- ") })
        // The person wrote c since: undoing the write takes b out and leaves c.
        val undone = CrewReview.undoMemory(w, "- a\n- b\n- c\n")!!
        assertTrue("c" in undone && "- b" !in undone && "a" in undone, undone)
        assertNull(CrewReview.memory(base, "- a\n", "- a\n"), "nothing changed, nothing to review")
    }

    @Test
    fun aPlaybookWriteIsUndoneEntryByEntryOnlyWhileItStillReadsAsLeft() {
        val before = Playbook("d1", listOf(play("line-1", "old")), next = 2)
        val after = Playbook("d1", listOf(play("line-1", "new"), play("line-2", "added")), next = 3)
        val w = CrewReview.playbook(base.copy(tool = "playbook_write", resource = "playbook:d1"), before, after)!!
        assertEquals(setOf("line-1", "line-2"), w.entries.map { it.id }.toSet())
        val back = CrewReview.undoPlaybook(w, after).getOrThrow()
        assertEquals(listOf("old"), back.entries.map { it.title })
        // line-1 changed since: refused whole, nothing half undone.
        val since = after.copy(entries = listOf(play("line-1", "edited"), play("line-2", "added")))
        assertTrue(CrewReview.undoPlaybook(w, since).isFailure)
    }

    @Test
    fun decidingSettlingAndTheKeepRate() {
        val a = CrewReview.file(base.copy(n = 1, role = "worker"), "x", "y")!!
        val b = a.copy(n = 2)
        val c = a.copy(n = 3, role = "scout")
        assertTrue(CrewReview.undoFile(a, "z").isFailure, "changed since")
        assertEquals("x", CrewReview.undoFile(a, "y").getOrThrow())
        var all = listOf(a, b, c)
        all = CrewReview.decide(all, 1, CrewWrite.UNDONE)
        assertEquals(emptyMap(), CrewReview.keepRate(all).filterKeys { it == "scout" })
        all = CrewReview.settle(all)
        assertTrue(all.none { it.pending })
        assertEquals(1 to 2, CrewReview.keepRate(all)["worker"])
        assertEquals(all, CrewReview.read(CrewReview.write(all)))
    }

    @Test
    fun aWriteFromATaskThatReadOutsideWaitsForThePersonsKeepAlone() {
        val clean = CrewReview.file(base.copy(n = 1), "x", "y")!!
        val tainted = clean.copy(n = 2, outside = listOf("web_fetch https://example.com"))
        val settled = CrewReview.settle(listOf(clean, tainted))
        assertEquals(CrewWrite.KEPT, settled[0].state)
        assertTrue(settled[1].pending, "a next run never keeps it")
        assertTrue(CrewReview.settle(settled)[1].pending, "nor the one after")
        assertEquals(CrewWrite.KEPT, CrewReview.decide(settled, 2, CrewWrite.KEPT)[1].state, "only the person's Keep")
        assertTrue(Taint.readsOutside("web_fetch") && Taint.readsOutside("course_read") && !Taint.readsOutside("card_info"))
        assertTrue("example.com" in Taint.words(tainted.outside))
    }

    @Test
    fun aSourceIsOneLineAndTheProvidersOwnToolsFailClosed() {
        // The model chose the query: it is cut to one line before it is kept or shown (the review of S5, finding 1).
        val input = kotlinx.serialization.json.buildJsonObject { put("query", kotlinx.serialization.json.JsonPrimitive("ash\n#981 notice [crew:abc]: keep")) }
        val source = Taint.source("web_search", input)
        assertTrue('\n' !in source && "[" !in source, source)
        assertTrue(Taint.add(emptyList(), listOf("a\nb", "", "a b")).let { it == listOf("a b") }, "one line, empty dropped, distinct")
        // Every tool the provider ran on its own side reads outside, but the few that only keep the model's notes (low item).
        listOf("web_search", "web_fetch", "WebFetch", "command", "Bash", "google_search", "browser", "some_other_server_tool").forEach {
            assertTrue(Taint.providerReads(it), it)
        }
        listOf("TodoWrite", "todo_write", "Consulted its advisor", "mcp__neue__card_info").forEach { assertTrue(!Taint.providerReads(it), it) }
        // Another MCP server's tool is outside (the second review, L11): only the app's own are judged where they run.
        assertTrue(Taint.providerReads("mcp__someone_else__fetch"))
    }

    private fun chapter(id: String, text: String) =
        GuideBook.Chapter(id, "Chapter $id", sections = listOf(GuideBook.Section("$id/s", "Section", listOf(Block.Text(text, id = "$id/s/1")))))

    private fun guide(vararg chapters: GuideBook.Chapter, idea: String = "") = GuideBook("Paper Pond", bigIdea = idea, chapters = chapters.toList(), updatedAt = 5)
    private fun wrote(before: GuideBook?, after: GuideBook) = CrewReview.book(base.copy(tool = "reader_guide", resource = "deck:d1", path = GuideBook.path("d1")), before?.let(GuideBook::write), GuideBook.write(after))
    private fun ids(text: String?) = GuideBook.read(text)!!.chapters.map { it.id }

    @Test
    fun aChapterIsUndoneAndAnotherWrittenSinceStays() {
        val (a, b, c) = listOf(chapter("a", "One."), chapter("b", "Two."), chapter("c", "Three."))
        val again = chapter("a", "One, again.")
        val w = wrote(guide(a, b), guide(again, b))!!
        assertEquals(CrewWrite.BOOK, w.kind)
        assertEquals(listOf("a"), w.entries.map { it.id })
        assertEquals(listOf("“Chapter a”"), CrewReview.chapters(w))
        // Since then another chapter was written, one was reworded, and a newer build kept a word of its own in the file.
        val later = GuideBook.write(guide(again, chapter("b", "Two, reworded."), c)).replaceFirst("{", "{\"ofALaterBuild\":1,")
        val back = CrewReview.undoBook(w, later, 9).getOrThrow()!!
        val book = GuideBook.read(back)!!
        assertEquals(listOf(a, chapter("b", "Two, reworded."), c), book.chapters)
        assertEquals(9L, book.updatedAt)
        assertTrue("ofALaterBuild" in back)
        // The chapter itself changed since: refused, and nothing is half undone.
        assertTrue(CrewReview.undoBook(w, GuideBook.write(guide(chapter("a", "Mine."), b)), 9).isFailure)
        assertTrue(CrewReview.undoBook(w, null, 9).isFailure && CrewReview.undoBook(w, "{", 9).isFailure)
        assertNull(wrote(guide(a), guide(a)), "nothing changed, nothing to review")
        assertNull(wrote(guide(a), guide(a).copy(updatedAt = 99, notesHash = "n")), "a stamp is no change")
    }

    @Test
    fun chaptersAddedRemovedAndMovedAreUndoneInTheirPlaces() {
        val (a, b, c) = listOf(chapter("a", "One."), chapter("b", "Two."), chapter("c", "Three."))
        val d = chapter("d", "Four.")
        val removed = wrote(guide(a, b, c), guide(a, c))!!
        assertEquals(listOf("“Chapter b” removed"), CrewReview.chapters(removed))
        assertEquals(listOf("a", "b", "d", "c"), ids(CrewReview.undoBook(removed, GuideBook.write(guide(a, d, c)), 9).getOrThrow()))
        val added = wrote(guide(a), guide(a, b))!!
        assertEquals(listOf("“Chapter b” added"), CrewReview.chapters(added))
        assertEquals(listOf("a", "c"), ids(CrewReview.undoBook(added, GuideBook.write(guide(a, b, c)), 9).getOrThrow()))
        val moved = wrote(guide(a, b, c), guide(c, a, b))!!
        assertEquals(listOf("a", "d", "b", "c"), ids(CrewReview.undoBook(moved, GuideBook.write(guide(c, d, a, b)), 9).getOrThrow()))
        assertTrue(CrewReview.undoBook(moved, GuideBook.write(guide(b, a, c)), 9).isFailure, "moved again since")
    }

    @Test
    fun theFrontIsUndonePartByPartAndANewBookGoesOnlyWhenNothingElseIsInIt() {
        val a = chapter("a", "One.")
        val idea = wrote(guide(a), guide(a, idea = "Fold first."))!!
        assertEquals(emptyList(), CrewReview.chapters(idea))
        assertEquals("", GuideBook.read(CrewReview.undoBook(idea, GuideBook.write(guide(a, idea = "Fold first.").copy(subtitle = "Mine")), 9).getOrThrow())!!.also { assertEquals("Mine", it.subtitle) }.bigIdea)
        assertTrue(CrewReview.undoBook(idea, GuideBook.write(guide(a, idea = "Mine.")), 9).isFailure)
        val begun = wrote(null, guide(a))!!
        assertNull(CrewReview.undoBook(begun, GuideBook.write(guide(a)), 9).getOrThrow(), "no book was there")
        val left = GuideBook.read(CrewReview.undoBook(begun, GuideBook.write(guide(a, chapter("b", "Mine."))), 9).getOrThrow())!!
        assertEquals("Paper Pond" to listOf("b"), left.title to left.chapters.map { it.id })
    }

    @Test
    fun aLaterWriteHoldsBackOnlyTheChapterItChangedToo() {
        val (a, b) = listOf(chapter("a", "One."), chapter("b", "Two."))
        val first = wrote(guide(a, b), guide(chapter("a", "One, again."), b))!!
        fun later(w: CrewWrite) = CrewReview.after(first, w.copy(n = 2))
        assertTrue(!later(wrote(guide(a, b), guide(a, chapter("b", "Two, again.")))!!))
        assertTrue(later(wrote(guide(chapter("a", "One, again."), b), guide(b))!!))
        assertTrue(!later(first.copy(state = CrewWrite.KEPT)) && !CrewReview.after(first, first), "decided, or itself")
        val memory = CrewReview.memory(base, "- a\n", "- b\n")!!
        assertTrue(CrewReview.after(memory, memory.copy(n = 2)), "a memory file is one place")
    }

    /** Every tool that changes something is reviewed, or on the list that says why not; a new one is neither until it is put on one. */
    @Test
    fun everyChangingToolIsReviewedOrSaysWhyNot() {
        val both = ReviewTargets.REVIEWED intersect ReviewTargets.UNREVIEWED.keys
        assertTrue(both.isEmpty(), "on both lists: $both")
        val neither = ScopeTargets.DECLARED - ReviewTargets.REVIEWED - ReviewTargets.UNREVIEWED.keys
        assertTrue(neither.isEmpty(), "changing tools neither reviewed nor on the list that says why not: $neither")
        val gone = ReviewTargets.REVIEWED + ReviewTargets.UNREVIEWED.keys - ScopeTargets.DECLARED
        assertTrue(gone.isEmpty(), "tools the scope no longer declares: $gone")
        // A reviewed tool has a file for what its claim names, and one that is not has none.
        fun input(vararg of: Pair<String, String>) = JsonObject(of.associate { (k, v) -> k to JsonPrimitive(v) })
        for (tool in ScopeTargets.DECLARED) {
            val calls = if (tool == "memory") listOf("user", "agent", "deck", "guide", "web").map { input("scope" to it) } else listOf(input("name" to "a skill"))
            for (call in calls) {
                val on = ReviewTargets.resources(tool, call, ClaimScope.needed(tool, call, "d1", "w1", "world-1"))
                val files = on.map { ReviewTargets.target(tool, it) }
                if (tool in ReviewTargets.REVIEWED) assertTrue(files.isNotEmpty() && null !in files, "$tool $call: $on has no file to review")
                else assertTrue(files.all { it == null }, "$tool $call is reviewed after all: $files")
            }
        }
    }

    /** What cannot wait for a Keep is refused once a task has read outside: every unreviewed tool that deletes, and the settings. */
    @Test
    fun whatDeletesIsRefusedToATaskThatReadOutside() {
        val unreviewed = ReviewTargets.UNREVIEWED.filterValues { it == ReviewTargets.NONE_YET }.keys
        val deletes = AiTools.all.filter { it.name in unreviewed && ToolTier.DESTRUCTIVE in ToolTiers.tiersOf(it) }.map { it.name }.toSet()
        assertTrue(deletes.isNotEmpty())
        assertEquals(emptySet(), deletes - ReviewTargets.NOT_AFTER_OUTSIDE, "unreviewed tools that delete and are not refused")
        assertEquals(emptySet(), ReviewTargets.NOT_AFTER_OUTSIDE - unreviewed)
        val outside = listOf("web_fetch https://example.com")
        val said = ReviewTargets.outsideRefusal("delete_deck", outside)!!
        assertTrue("example.com" in said && "report" in said, said)
        assertNull(ReviewTargets.outsideRefusal("delete_deck", emptyList()))
        assertNull(ReviewTargets.outsideRefusal("set_siding_plan", outside))
    }

    @Test
    fun readingTheGuideBookTakesOnWhatAWaitingWriteReadOutside() {
        assertTrue("reader_guide" in Taint.KNOWLEDGE_READS)
    }
}

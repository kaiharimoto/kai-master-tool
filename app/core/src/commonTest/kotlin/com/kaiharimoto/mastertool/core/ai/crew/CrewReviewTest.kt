package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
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
}

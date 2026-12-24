package com.kaiharimoto.neue.world

import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.WorldPrefs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What the person types in the World's editor is saved before another file takes its place, and never lost without a word (B324). */
class EditorKeptTest {
    private fun <T> main(block: suspend () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    private fun until(what: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!main { what() }) delay(10) } }

    private class Scene(val w: Worlds, val dir: File, val one: String, val two: String, val said: MutableList<String>) {
        /** The file [name] of the first world. */
        fun file(name: String) = File(dir, "$one/files/$name")
    }

    /** Two worlds, the first open with two files, and `a.js` in the editor with an edit not saved. */
    private fun scene(pace: Int = 0): Scene {
        val dir = Files.createTempDirectory("kept").toFile()
        val said = mutableListOf<String>()
        val w = Worlds(dir).also {
            it.prefs = { WorldPrefs(typing = pace, follow = false) }
            it.say = { words, _, _ -> said += words }
        }
        val (one, two) = main {
            val two = w.create("Two", null, WorldEvent.YOU)
            delay(5)
            val one = w.create("One", null, WorldEvent.YOU)
            for (name in listOf("a.js", "b.js")) w.write(name, "var $name", WorldEvent.YOU).getOrThrow()
            w.showFile("a.js")
            w.personEdited(MINE)
            one.id to two.id
        }
        return Scene(w, dir, one, two, said)
    }

    /** Every way another file comes, but Ai's own. */
    private val ways: Map<String, (Scene) -> Unit> = mapOf(
        "New world" to { s -> s.w.make("Three", null) },
        "another world" to { s -> s.w.turnTo(s.two) },
        "another file" to { s -> s.w.openHere("b.js") },
        "a world Ai makes" to { s -> main { runCatching { s.w.create("Ai's", null) } } },
        "a world Ai opens" to { s -> main { s.w.openWorld(s.two) } },
    )

    @Test
    fun whatIsTypedIsSavedBeforeAnotherFileTakesItsPlace() {
        for ((way, takes) in ways) {
            val s = scene()
            // A folder where the file was: it cannot be written.
            s.file("a.js").delete()
            assertTrue(File(s.file("a.js"), "in").mkdirs())
            takes(s)
            until { s.said.isNotEmpty() }
            assertTrue(s.said.single().startsWith("a.js was not saved: "), "$way: ${s.said}")
            main { assertEquals(listOf(s.one, "a.js", MINE, true), listOf(s.w.open?.id, s.w.editorPath, s.w.editorText, s.w.edited), way) }
            s.file("a.js").deleteRecursively()
            takes(s)
            until { s.w.open?.id != s.one || s.w.editorPath != "a.js" }
            assertEquals(MINE, s.file("a.js").readText(), way)
            main { assertFalse(s.w.edited, way) }
        }
    }

    /** The keys leave the field, which saves, as New world is pressed: one save, and the new world stays the open one. */
    @Test
    fun aSaveUnderWayNeverBringsTheOldWorldBack() {
        repeat(20) {
            val s = scene()
            main {
                s.w.saveEditor()
                s.w.turnTo(s.two)
            }
            until { s.w.open?.id == s.two }
            runBlocking { delay(30) }
            main { assertEquals(s.two, s.w.open?.id) }
            assertEquals(MINE, s.file("a.js").readText())
        }
    }

    @Test
    fun whatIsTypedWhileItIsSavedIsSavedToo() {
        val s = scene()
        main {
            s.w.saveEditor()
            repeat(30) {
                s.w.personEdited("${s.w.editorText}.")
                delay(1)
            }
        }
        main { assertTrue(s.w.keepEditor()) }
        val whole = MINE + ".".repeat(30)
        main { assertEquals(whole, s.w.editorText) }
        assertEquals(whole, s.file("a.js").readText())
    }

    @Test
    fun aisFileLeavesThePersonsWordsWhereTheyAre() {
        for (pace in listOf(0, 240)) {
            val s = scene(pace)
            main {
                val said = s.w.write("ai.js", "var c = 2", WorldEvent.AI).getOrThrow()
                assertTrue("The Editor stays on a.js" in said, said)
                assertEquals("var c = 2", s.w.peek("ai.js"))
                assertEquals(listOf<Any?>("a.js", MINE, true), listOf(s.w.editorPath, s.w.editorText, s.w.edited))
                assertTrue(s.w.write("a.js", "Ai's", WorldEvent.AI).isFailure)
                assertTrue(s.w.delete("a.js", WorldEvent.AI).isFailure)
                assertTrue(s.w.keepEditor())
                s.w.write("ai.js", "var c = 3", WorldEvent.AI).getOrThrow()
                assertEquals("ai.js", s.w.editorPath)
            }
        }
    }

    /** A folder of the app's that a world only reads. */
    private class Own(override val dir: File) : WorldMount {
        override val prefix = "lib/own/"
        override fun readable(rel: String) = true
        override fun writable(rel: String) = false
        override fun listed() = listOf("own.js")
    }

    @Test
    fun aFileThatIsOnlyReadIsNeverTypedIn() {
        val s = scene()
        val own = Files.createTempDirectory("own").toFile()
        File(own, "own.js").writeText("theirs")
        main {
            assertTrue(s.w.keepEditor())
            assertEquals(null, s.w.readOnly)
            s.w.mounts += Own(own)
            s.w.showFile("lib/own/own.js")
            assertTrue(s.w.readOnly != null)
            s.w.personEdited("mine")
            assertEquals("theirs" to false, s.w.editorText to s.w.edited)
            assertEquals("Two", s.w.openWorld(s.two)?.title)
        }
    }

    @Test
    fun anEditThatCannotBeSavedMayBeLetGo() {
        val s = scene()
        s.file("a.js").delete()
        assertTrue(File(s.file("a.js"), "in").mkdirs())
        main {
            s.w.letGo()
            assertEquals(MINE, s.w.editorText, "nothing was refused yet")
            assertFalse(s.w.keepEditor())
            assertTrue(s.w.refused)
            assertEquals(null, s.w.openWorld(s.two))
            s.w.letGo()
            assertEquals(listOf<Any?>("a.js", "", false, false), listOf(s.w.editorPath, s.w.editorText, s.w.edited, s.w.refused))
            assertEquals("Two", s.w.openWorld(s.two)?.title)
        }
    }

    /** Ai's file is written, and the person types in it as it is. */
    @Test
    fun whatIsTypedInAisFileAsItIsWrittenStays() {
        val s = scene()
        repeat(20) { n ->
            main {
                assertTrue(s.w.keepEditor())
                val text = "$n".repeat(400_000)
                val writing = kotlinx.coroutines.coroutineScope {
                    val job = launch { s.w.write("ai.js", text, WorldEvent.AI).getOrThrow() }
                    while (s.w.editorText != text) kotlinx.coroutines.yield()
                    s.w.personEdited("$text$MINE")
                    job
                }
                writing.join()
                assertEquals("$text$MINE", s.w.editorText)
                assertTrue(s.w.keepEditor())
                assertEquals("$text$MINE", s.w.peek("ai.js"))
                s.w.read("ai.js")
            }
        }
    }

    @Test
    fun aRenameTakesWhatIsTypedWithIt() {
        val s = scene()
        main {
            s.w.rename("a.js", "c.js").getOrThrow()
            assertEquals(listOf<Any?>("c.js", MINE, true), listOf(s.w.editorPath, s.w.editorText, s.w.edited))
        }
    }

    /** B326: New file given the name of one that is there emptied it. */
    @Test
    fun aNewFileOfANameThatIsThereOpensTheOneThatIs() {
        val s = scene()
        main {
            assertEquals("b.js", s.w.newFile(" b.js ").getOrThrow())
            assertEquals("var b.js", s.w.peek("b.js"))
            assertEquals(listOf("b.js is there already, so it is opened as it is."), s.said)
            // The one being written in keeps what is typed in it, too.
            assertEquals("a.js", s.w.newFile("a.js").getOrThrow())
            assertEquals(listOf<Any?>("a.js", MINE, true), listOf(s.w.editorPath, s.w.editorText, s.w.edited))
            assertEquals("lib/new.js", s.w.newFile("lib/new.js").getOrThrow())
            assertEquals("", s.w.peek("lib/new.js"))
            assertTrue(s.w.newFile("../out.js").isFailure)
            assertEquals(2, s.said.size)
        }
    }

    @Test
    fun theAppClosingWritesWhatIsTyped() {
        val s = scene()
        main { s.w.flush() }
        assertEquals(MINE, s.file("a.js").readText())
        main {
            assertFalse(s.w.edited)
            s.w.showFile(null)
            s.w.flush()
        }
    }

    private companion object {
        const val MINE = "// mine"
    }
}

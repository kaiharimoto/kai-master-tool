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
            it.say = { words -> said += words }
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

    @Test
    fun aRenameTakesWhatIsTypedWithIt() {
        val s = scene()
        main {
            s.w.rename("a.js", "c.js").getOrThrow()
            assertEquals(listOf<Any?>("c.js", MINE, true), listOf(s.w.editorPath, s.w.editorText, s.w.edited))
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

    @Test
    fun zzAttackTrapped() {
        val s = scene()
        val lib = Files.createTempDirectory("lib").toFile().also { File(it, "own.js").writeText("var own") }
        main {
            s.w.keepEditor()
            s.w.mounts.add(object : WorldMount {
                override val prefix = "lib/deck/"
                override val dir = lib
                override fun readable(rel: String) = true
                override fun writable(rel: String) = false
                override fun refuse(rel: String, by: String): String? = "lib/deck/ is read-only"
                override fun listed() = listOf("lib/deck/own.js")
            })
            s.w.refresh()
            println("ATTACK listed: ${s.w.files}")
            s.w.showFile("lib/deck/own.js")
            s.w.personEdited("var own ")
            s.w.personEdited("var own")
        }
        s.w.openHere("b.js"); runBlocking { delay(200) }
        s.w.turnTo(s.two); runBlocking { delay(200) }
        s.w.make("New", null); runBlocking { delay(200) }
        main { println("ATTACK trapped: in ${s.w.editorPath}, world is the first=${s.w.open?.id == s.one}, the text is as it was, edited=${s.w.edited}; delete=${s.w.delete("lib/deck/own.js", WorldEvent.YOU).exceptionOrNull()?.message} said=${s.said}") }
    }

    @Test
    fun zzAttackTypedAsAisFileIsWritten() {
        var lost = 0
        repeat(200) {
            val s = scene()
            main {
                s.w.keepEditor()
                val job = kotlinx.coroutines.CoroutineScope(Dispatchers.Main).launch { s.w.write("ai.js", "x".repeat(400_000), WorldEvent.AI) }
                kotlinx.coroutines.yield()
                s.w.personEdited(s.w.editorText + "MINE")
                job.join()
                if ("MINE" !in s.w.editorText) lost++
            }
        }
        println("ATTACK typed while Ai's file is written: lost in $lost of 200")
    }

    private companion object {
        const val MINE = "// mine"
    }
}

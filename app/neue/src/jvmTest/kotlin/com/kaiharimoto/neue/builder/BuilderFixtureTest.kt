package com.kaiharimoto.neue.builder

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * `fixtures/builder/` holds what the builder does with the deck in Kotlin, a file a part of it, and the Rust rewrite is held to it
 * (`docs/rust/R3.md`; `rust/crates/neue-pages/src/builder_asked.rs`). Each is some scripts played through the app's own holders,
 * with everything a step left. As the other fixtures: with no variable set the files must be what Kotlin answers now, and with
 * `NEUE_BUILDER_WRITE=1` they are written.
 *
 * `NEUE_BUILDER_STIR=<first>-<last>` beside `NEUE_BUILDER_OUT=<folder>` writes as many scripts of its own of each part, from a
 * source the number begins, and holds nothing: the port is asked them with the same folder in `NEUE_BUILDER_ASKED`.
 */
class BuilderFixtureTest {
    private val folder = File("../../fixtures/builder")

    /** The scripts of a part that are committed, beside those that are there for one thing they ask. */
    private val few = (0..23).toList()

    private fun held(name: String, vararg more: Int, scripts: (List<Int>) -> String) {
        System.getenv("NEUE_BUILDER_STIR")?.let { asked ->
            val (first, last) = asked.split('-').map(String::toInt)
            File(System.getenv("NEUE_BUILDER_OUT")).also { it.mkdirs() }.resolve("$name.json").writeText(scripts((first..last).toList()))
            return
        }
        val file = File(folder, "$name.json")
        val now = scripts(few + more.toList())
        if (System.getenv("NEUE_BUILDER_WRITE") == "1") {
            folder.mkdirs()
            file.writeText(now)
            return
        }
        if (!file.isFile) fail("there is no ${file.path}. $HOW")
        file.readText().lines().zip(now.lines()).forEachIndexed { n, (was, is_) -> assertEquals(was, is_, "${file.name}, line ${n + 1}, is not what Kotlin answers. $HOW") }
        assertEquals(file.readText().length, now.length, "${file.name} is not what Kotlin answers. $HOW")
    }

    @Test
    fun theDecksEdits() = held("edits") { BuilderScripts.file(it, ::BuilderEdits) }

    @Test
    fun aCardCarriedAndLetGo() = held("drops") { BuilderScripts.file(it, ::BuilderDrops) }

    @Test
    fun whatAPressAMenuAndAKeyDo() = held("hands") { BuilderScripts.file(it, ::BuilderHands) }

    @Test
    fun whatIsKeptBeforeAnotherComes() = held("kept") { BuilderScripts.file(it, ::BuilderKept) }

    @Test
    fun whatItSaysOfTheDeckAndHowItsGroupsStand() = held("words") { BuilderScripts.file(it, ::BuilderWords) }
}

private const val HOW = "If the builder was meant to change, write the fixtures again with NEUE_BUILDER_WRITE=1, and change the Rust port to match."

package com.kaiharimoto.neue.builder

import java.io.File
import kotlin.test.assertEquals
import kotlin.test.fail

/**
 * A folder of `fixtures/` whose files are scripts of steps played through the app. As the other fixtures: with no variable set the
 * files must be what Kotlin answers now, and with `NEUE_BUILDER_WRITE=1` they are written.
 *
 * `NEUE_BUILDER_STIR=<first>-<last>` beside `NEUE_BUILDER_OUT=<folder>` writes as many scripts of its own of each part, from a
 * source the number begins, and holds nothing: the port is asked them with the same folder in `NEUE_BUILDER_ASKED`.
 */
internal class Asked(private val of: String) {
    /** The scripts of a part that are committed, beside [held]'s `more` that are there for one thing they ask. */
    private val few = (0..23).toList()

    fun held(name: String, vararg more: Int, scripts: (List<Int>) -> String) {
        System.getenv("NEUE_BUILDER_STIR")?.let { asked ->
            val (first, last) = asked.split('-').map(String::toInt)
            File(System.getenv("NEUE_BUILDER_OUT")).also { it.mkdirs() }.resolve("$name.json").writeText(scripts((first..last).toList()))
            return
        }
        val folder = File("../../fixtures/$of")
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
}

private const val HOW = "If the app was meant to change, write the fixtures again with NEUE_BUILDER_WRITE=1, and change the Rust port to match."

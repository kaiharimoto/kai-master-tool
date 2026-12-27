package com.kaiharimoto.neue.stores

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.nio.file.Files
import java.sql.DriverManager
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The first and the last step of the round trip of every store (`docs/release/DATA.md`): this app writes a made-up folder with
 * one of each, the Rust app opens it, changes one thing in each its pages reach and closes (`rust/crates/neue-app/tests/
 * every_store.rs`), and this app reads the folder again. `tools/rewrite/stores.sh` runs the three.
 *
 * `NEUE_STORES_HOME` names the folder written; without it, it is a scratch one. Each document in it holds a key no build knows, as
 * a later version would leave one; `<folder>-plain` beside it is the same without them, which is what this version writes.
 * `NEUE_STORES_BACK` names the one the Rust app left, and `<it>-plain`; without it, there is nothing to read again.
 */
class EveryStoreTest {
    /** The rows of the list, each by its paths as patterns. */
    private fun rows(): List<Pair<String, List<Regex>>> {
        val list = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "rust/crates/xtask/src/stores.txt") }.first { it.isFile }
        return list.readLines().filter { it.isNotBlank() && it[0] !in " #-" && " | " in it }.map { row ->
            var folder = ""
            val places = row.substringBefore(" | ").split(", ").mapIndexedNotNull { i, given ->
                val place = given.substringBefore(" (").trim()
                if (place == "..." || ' ' in place || place.startsWith("LaunchAgents")) return@mapIndexedNotNull null
                val path = if (i == 0 || '/' in place.trimEnd('/')) place else folder + place
                if (i == 0) folder = if (place.endsWith("/")) "" else place.substringBeforeLast('/', "").let { if (it.isEmpty()) "" else "$it/" }
                Regex(path.split('*').joinToString("[^/]*") { Regex.escape(it) } + if (path.endsWith("/")) ".+" else "")
            }
            row.substringBefore(" | ") to places
        }
    }

    @Test
    fun aFolderHoldsOneOfEveryStoreOnTheList() {
        val asked = System.getenv("NEUE_STORES_HOME")?.takeIf { it.isNotBlank() }
        val home = asked?.let(::File) ?: Files.createTempDirectory("stores").toFile()
        assertTrue(home.listFiles().isNullOrEmpty(), "$home holds something already: this writes only into an empty folder")
        try {
            val written = EveryStore.write(home)
            val there = home.walkTopDown().filter { it.isFile }.map { it.relativeTo(home).invariantSeparatorsPath }.toSet()
            assertEquals(written.by.keys, there)
            val missing = rows().filter { (_, places) -> places.isNotEmpty() && places.none { p -> there.any(p::matches) } }.map { it.first }
            assertEquals(NOT_MADE, missing, "a store on the list is written here, or named with why it is not")
            asked?.let { EveryStore.write(File("$it-plain"), later = false) }
            File(home.path + ".words.tsv").takeIf { asked != null }?.writeText(written.words.entries.joinToString("") { (path, at) -> at.joinToString("") { "$path\t$it\n" } })
            File(home.path + ".by.tsv").takeIf { asked != null }?.writeText(written.by.entries.joinToString("") { "${it.key}\t${it.value}\n" })
        } finally {
            if (asked == null) home.deleteRecursively()
        }
    }

    /** One value of a document by the way down to it. */
    private fun leaves(e: JsonElement): Map<String, String> = sortedMapOf<String, String>().also { leaves(e, "", it) }

    private fun leaves(e: JsonElement, at: String, into: MutableMap<String, String>) {
        when (e) {
            is JsonObject -> if (e.isEmpty()) into[at] = "{}" else e.forEach { (k, v) -> leaves(v, "$at/$k", into) }
            is JsonArray -> if (e.isEmpty()) into[at] = "[]" else e.forEachIndexed { i, v -> leaves(v, "$at/$i", into) }
            // Nothing, and not there, are one thing to every reader.
            is JsonNull -> Unit
            is JsonPrimitive -> into[at] = if (e.isString) "\"${e.content}\"" else e.content.toDoubleOrNull()?.toString() ?: e.content
        }
    }

    private fun documents(path: String, text: String): JsonElement? = runCatching {
        if (path.endsWith(".jsonl")) JsonArray(text.lines().filter { it.isNotBlank() }.map(Json::parseToJsonElement)) else Json.parseToJsonElement(text)
    }.getOrNull()

    /** What the database holds, as documents beside the files. */
    private fun rowsOf(home: File): Map<String, String> = DriverManager.getConnection("jdbc:sqlite:${File(home, "kai_master_tool.db").path}").use { c ->
        val out = sortedMapOf<String, String>()
        c.createStatement().use { s ->
            s.executeQuery("SELECT * FROM preferenceEntity").use { r -> while (r.next()) out["kai_master_tool.db#${r.getString(1)}.json"] = r.getString(2) }
            s.executeQuery("SELECT * FROM deckEntity ORDER BY 1").use { r ->
                val names = (1..r.metaData.columnCount).map(r.metaData::getColumnName)
                while (r.next()) out["kai_master_tool.db#deck-${r.getString(1)}.json"] =
                    JsonObject(names.associateWith { n -> r.getString(n)?.let { runCatching { Json.parseToJsonElement(it) }.getOrNull() ?: JsonPrimitive(it) } ?: JsonNull }).toString()
            }
        }
        out
    }

    private fun everything(home: File): Map<String, ByteArray> =
        home.walkTopDown().filter { it.isFile && !it.name.startsWith("kai_master_tool.db") }
            .associate { it.relativeTo(home).invariantSeparatorsPath to it.readBytes() } + rowsOf(home).mapValues { it.value.toByteArray() }

    /**
     * The folder as the Rust app left it, held against what this app wrote: `<store>\t<what became of it>`, a line each. A
     * change the Rust app says it made is `path\tway down`, in `<folder>.changed.tsv`.
     */
    @Test
    fun whatTheRustAppLeftIsAllThereAndReads() {
        val back = System.getenv("NEUE_STORES_BACK")?.takeIf { it.isNotBlank() } ?: return
        val home = requireNotNull(System.getenv("NEUE_STORES_HOME")) { "NEUE_STORES_HOME is the folder as it was" }
        // Written once more, for the readers alone.
        Files.createTempDirectory("stores").toFile().let { EveryStore.write(it); it.deleteRecursively() }
        val wrong = listOf("", "-plain").associateWith { lost(File(home + it), File(back + it)) }.filterValues { it.isNotEmpty() }
        assertEquals(emptyMap(), wrong, "what the Rust app lost of a folder this app wrote")
    }

    /** What of [home] is not as it was in [back], but for what was changed; all of it is said in `<back>.said.tsv`. */
    private fun lost(home: File, back: File): Map<String, String> {
        val changed = File(back.path + ".changed.tsv").readLines().filter { it.isNotBlank() }.map { it.split('\t') }
            .groupBy({ it[0] }, { it[1] })
        val before = everything(home)
        val after = everything(back)
        val said = sortedMapOf<String, String>()
        for ((path, was) in before) {
            val now = after[path]
            val expected = changed[path].orEmpty()
            said[path] = when {
                now == null -> if ("gone" in expected) "gone, as asked" else "GONE"
                "rewritten" in expected && !now.contentEquals(was) -> "changed as asked"
                now.contentEquals(was) -> if (expected.isEmpty()) "as it was, byte for byte" else "NOT CHANGED"
                else -> {
                    val (a, b) = documents(path, was.decodeToString()) to documents(path, now.decodeToString())
                    if (a == null || b == null) {
                        val lost = was.decodeToString().lines().filter { it.isNotBlank() } - now.decodeToString().lines().toSet()
                        if (expected.isNotEmpty() && lost.isEmpty()) "changed as asked" else "WRITTEN OVER"
                    } else {
                        // What a reader is told, a default left out being the default; and the keys no build knows, as they lie.
                        val read = EveryStore.READS[path]
                        val x = leaves(read?.invoke(was.decodeToString()) ?: a)
                        val y = leaves(read?.invoke(now.decodeToString()) ?: b)
                        val rest = x.keys.filter { k -> EveryStore.UNKNOWN !in k && y[k] != x[k] && expected.none { k == it || k.startsWith("$it/") } }
                        val kept = leaves(b)
                        val unknown = leaves(a).keys.filter { EveryStore.UNKNOWN in it && it !in kept }
                        val how = if (expected.isEmpty()) "written again" else "changed as asked"
                        when {
                            rest.isNotEmpty() -> "LOST ${rest.joinToString(" ") { "$it (${x[it]?.take(40)} -> ${y[it]?.take(40)})" }}"
                            unknown.isNotEmpty() -> "$how, a later build's key lost"
                            leaves(a).keys.any { EveryStore.UNKNOWN in it } -> "$how, a later build's key kept"
                            else -> how
                        }
                    }
                }
            }
            if (now != null && EveryStore.READS[path]?.let { it(now.decodeToString()) == null } == true) said[path] = "DOES NOT READ, " + said[path]
        }
        val new = (after.keys - before.keys).sorted()
        File(back.path + ".said.tsv").writeText(said.entries.joinToString("") { "${it.key}\t${it.value}\n" } + new.joinToString("") { "$it\tnew\n" })
        return said.filterValues { v -> v.substringBefore(' ').let { it == it.uppercase() } }
    }

    private companion object {
        /** Stores nothing is written for, and why. */
        val NOT_MADE = listOf(
            // Written as the window's program starts, by `InstanceLockTest` in a folder of its own.
            "neue.open",
            // Made by the whole app alone; `neue-store/tests/kotlin_backups.rs` reads one it made.
            "backups/*.nmtbackup",
        )
    }
}

package com.kaiharimoto.neue.stores

import app.cash.sqldelight.db.QueryResult
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import java.io.File
import java.nio.file.Files
import java.util.Properties
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Every disk a power cut can leave in the Rust app's first start on this app's folder, and in its way back, opened by this app
 * instead: `tools/rewrite/power-cut.sh` makes them (`docs/rust/R8.md`). `NEUE_CUT_KOTLIN` names the folders they are in, with `:`
 * between them; without it there is nothing to do.
 */
class PowerCutTest {
    private fun files(home: File): Map<String, ByteArray> = home.walkTopDown().filter { it.isFile && it != File(home, "neue.lock") }
        .associate { it.relativeTo(home).invariantSeparatorsPath to it.readBytes() }

    /** The decks and the settings as this app's own library gives them, on a copy that is thrown away. */
    private fun library(all: Map<String, ByteArray>): String {
        val at = Files.createTempDirectory("cut").toFile()
        try {
            all.filterKeys { it.startsWith(DATABASE) }.forEach { (name, bytes) -> File(at, name).writeBytes(bytes) }
            val driver = JdbcSqliteDriver("jdbc:sqlite:${File(at, DATABASE).path}", Properties(), MasterToolDatabase.Schema)
            return driver.use {
                val database = DatabaseFactory.create { driver }
                val decks = DeckRepository(database = database, clock = { 1L }, ioDispatcher = Dispatchers.IO)
                val rows = driver.executeQuery(null, "SELECT group_concat(prefKey || '=' || prefValue) FROM (SELECT * FROM preferenceEntity ORDER BY 1)", { c ->
                    c.next()
                    QueryResult.Value(c.getString(0))
                }, 0).value
                runBlocking { decks.all() }.map { it.toString() }.sorted().joinToString("\n") + "\n" + rows
            }
        } finally {
            at.deleteRecursively()
        }
    }

    @Test
    fun everyDiskACutLeavesIsReadHere() {
        val asked = System.getenv("NEUE_CUT_KOTLIN")?.takeIf { it.isNotBlank() } ?: return
        // Written once, for the readers alone.
        Files.createTempDirectory("stores").toFile().let { EveryStore.write(it); it.deleteRecursively() }
        val wrong = sortedMapOf<String, String>()
        var count = 0
        for (of in asked.split(':').map(::File)) {
            val (was, now) = files(File(of, "was")) to files(File(of, "is"))
            val (wasDecks, isDecks) = library(was) to library(now)
            val seen = hashMapOf<String, String>()
            for (state in File(of, "states").listFiles().orEmpty()) {
                count++
                val sums = state.readLines().associate { it.substringAfter('\t') to it.substringBefore('\t') }
                fun held(path: String) = sums[path]?.let { File(of, "blobs/$it").readBytes() }
                val decks = seen.getOrPut(sums.filterKeys { it.startsWith(DATABASE) }.toString()) {
                    runCatching { library(sums.keys.filter { it.startsWith(DATABASE) }.associateWith { held(it)!! }) }.getOrElse { "does not open: $it" }
                }
                // Between the two is the first of what was saved after the start, and not the last.
                if (decks != wasDecks && decks != isDecks && !(decks.lines().containsAll(wasDecks.lines().dropLast(1)))) {
                    wrong["${of.name}/${state.name}"] = "the library: ${decks.take(200)}"
                }
                for (path in (was.keys + now.keys).filter { !it.startsWith("backups/") && !it.startsWith(DATABASE) }) {
                    val here = held(path)
                    val whole = here.contentEquals(was[path]) || here.contentEquals(now[path])
                    val log = path.endsWith(".jsonl") && here != null && was[path]?.let { here.size >= it.size && here.copyOf(it.size).contentEquals(it) } == true
                    // What a place was last agreed is out of the way while the older library goes in: the place is met afresh, which deletes nothing.
                    val met = here == null && path.startsWith("sync/")
                    fun read(bytes: ByteArray?) = bytes == null || EveryStore.READS[path]?.let { it(bytes.decodeToString()) != null } ?: true
                    val reads = read(here) || !read(was[path]) || !read(now[path])
                    if (!(whole || log || met) || !reads) wrong["${of.name}/${state.name}"] = path
                }
            }
        }
        println("power cut: $count disks read by this app, ${wrong.size} with something wrong")
        assertEquals(emptyMap(), wrong.toMap())
    }

    private companion object {
        const val DATABASE = "kai_master_tool.db"
    }
}

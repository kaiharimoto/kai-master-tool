package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Nothing shared between threads is copied with Kotlin's `toList`, `toSet`, `toMap` or `sorted…`: they ask for its size, and where
 * it is one they take the first without asking again, so one that ends in between throws (B536: closing the remote's door as its
 * last phone left). Gone over as it stands it never throws, nor does a copy made by Java (`TreeMap(it)`, `ArrayList(it)`), nor one made while its
 * own lock is held. One that is made inside a map and never named here is not seen (`RemoteServer.live`).
 *
 * Read from the sources, as the other law tests read them.
 */
class ConcurrentCopyLawTest {
    private val declared = Regex("""(?:(private)\s+)?val (\w+)(?:\s*:[^=\n]*)?\s*=\s*(?:java\.util\.(?:concurrent\.)?)?(?:Concurrent(?:Hash|SkipList|Linked)|CopyOnWrite|Collections\.synchronized)\w+""")

    private fun copies(name: String) = Regex("""\b$name(?:\.(?:keys|values|entries))?\.(?:to(?:List|Set|Map)\(\)|sorted\w*|reversed\(\)|shuffled\()""")

    /** A copy made while the lock of what is copied is held. */
    private val held = Regex("""synchronized\((\w+)\)\s*\{\s*\1\.""")

    /** The copies in [texts], by file: of a file's own shared maps and sets, and of another's by its owner's name. */
    private fun found(texts: Map<String, String>): List<String> {
        val own = texts.mapValues { (_, text) -> declared.findAll(text).map { it.groupValues[2] to it.groupValues[1].isEmpty() }.toList() }
        val open = own.values.flatten().filter { it.second }.map { it.first }.distinct()
        return texts.flatMap { (file, text) ->
            val mine = own.getValue(file).map { copies(it.first) }
            val others = open.map { Regex("""\w\.""" + copies(it).pattern.removePrefix("\\b")) }
            text.lines().mapIndexedNotNull { i, line -> "$file:${i + 1} ${line.trim()}".takeIf { !held.containsMatchIn(line) && (mine + others).any { it.containsMatchIn(line) } } }
        }
    }

    @Test
    fun whatThreadsShareIsNeverCopiedByItsSize() {
        val roots = listOf("core", "table", "builder", "neue").flatMap { File("../$it/src").listFiles().orEmpty().filter { s -> s.name.endsWith("Main") } }
        val texts = roots.flatMap { root -> root.walk().filter { it.extension == "kt" } }.associate { it.path to it.readText() }
        assertTrue(texts.values.sumOf { declared.findAll(it).count() } > 20, "the shared maps were not found")
        assertEquals(emptyList(), found(texts))
    }

    @Test
    fun aCopyIsNoticedAndGoingOverIsNot() {
        val owner = "internal val units = ConcurrentHashMap<String, Int>()\nprivate val lines = ConcurrentHashMap<String, Int>()"
        fun with(line: String) = found(mapOf("A.kt" to "$owner\n$line", "B.kt" to "")).size
        for (bad in listOf("lines.keys.toList()", "lines.toMap()", "lines.entries.sortedBy { it.key }", "units.values.toSet()")) assertEquals(1, with(bad), bad)
        for (good in listOf("lines.keys.forEach { }", "TreeMap(lines).map { }", "lines.values.map { it }", "words.lines.toList()".replace("lines", "said"))) assertEquals(0, with(good), good)
        val list = "val heard = Collections.synchronizedList(ArrayList<String>())\n"
        assertEquals(1, found(mapOf("A.kt" to list + "heard.toList()")).size, "a synchronized one")
        assertEquals(0, found(mapOf("A.kt" to list + "synchronized(heard) { heard.toList() }")).size, "one held")
        assertEquals(1, found(mapOf("A.kt" to owner, "B.kt" to "a.units.keys.toList()")).size, "another file's")
        assertEquals(0, found(mapOf("A.kt" to owner, "B.kt" to "a.lines.keys.toList()")).size, "a private one's name elsewhere")
    }
}

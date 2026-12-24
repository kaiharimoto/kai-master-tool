package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * The Rust rewrite's parity fixtures (`fixtures/parity/`, `docs/rust/R0.md`): what this build's Kotlin answers on the
 * synthetic inputs of [ParityLanes], which the Rust workspace's tests are held to.
 *
 * Three ways to run, by the environment:
 *
 * - **Neither variable** (every push, in `build-app.yml`'s core tests): the lanes are answered again and compared,
 *   byte for byte, with the committed files. A difference is a failure that says how to write them again: a Kotlin
 *   change that moves an answer has to be seen, committed with its fixtures and ported in the same commit.
 * - **`NEUE_PARITY_WRITE=1`**: the committed folder is written again.
 * - **`NEUE_PARITY_OUT=<an absolute folder>`** (`rust.yml`'s Kotlin reference job): a fresh copy is written there,
 *   and `cargo xtask parity --fresh` compares it with the committed folder and answers from it, so the comparison
 *   never rests on this test alone.
 *
 * With the folder, `NEUE_PARITY_STIR=<first>-<last>` writes the lanes that read other people's words, on those shaken
 * inputs of each kind (`ParityStir`): for a port held to far more than is committed. 1,000 at a time fit the test's memory.
 *
 * The two variables and the folder are declared as inputs of `jvmTest` in `core/build.gradle.kts`: the build cache
 * would otherwise restore a pass that never looked. With either variable set the task is never up to date and never
 * cached, because it was asked to write and a skipped task writes nothing.
 */
class ParityFixturesTest {
    private val json = Json

    init {
        ParityStir.many = System.getenv("NEUE_PARITY_STIR")?.takeIf { it.isNotEmpty() }?.let { it.substringBefore('-').toInt()..it.substringAfter('-').toInt() }
    }

    private val root: File by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "app/settings.gradle.kts").isFile) dir = dir.parentFile
        dir ?: error("the repository's root was not found above ${File("").absolutePath}")
    }

    private val committed: File get() = File(root, "fixtures/parity")

    /** The lanes as the manifest names them, and their files' bytes: never their cases ([answered]). */
    private class Export(val lanes: List<ParityJson.Listed>, val files: Map<String, ByteArray>) {
        fun manifest(commit: String): ByteArray = ParityJson.manifest(GENERATOR, commit, lanes)
    }

    /**
     * Every lane answered, held to the rules of a lane and handed to [each] with its file's bytes, one at a time: all their
     * cases together do not fit the test's memory. What comes back is what the manifest says of them.
     */
    private fun answered(each: (ParityLane, ByteArray) -> Unit): List<ParityJson.Listed> {
        // The app's own fonts, which a layout is measured with: committed files, handed in here because no lane reads one.
        fonts()
        val lanes = ParityLanes.all().map { lane ->
            assertTrue(lane.cases.isNotEmpty(), "the lane ${lane.name} has no cases")
            assertTrue(lane.name.isNotEmpty() && lane.name.all { it in 'a'..'z' || it in '0'..'9' || it == '-' }, "the lane name ${lane.name} is not plain")
            val names = lane.cases.map { it.name }
            assertEquals(names.size, names.toSet().size, "two cases of ${lane.name} share a name: ${names.groupBy { it }.filter { it.value.size > 1 }.keys}")
            val bytes = ParityJson.lane(lane)
            each(lane, bytes)
            ParityJson.listed(lane, bytes)
        }.toList()
        assertEquals(lanes.size, lanes.map { it.name }.toSet().size, "two lanes share a name")
        return lanes
    }

    private fun export(): Export {
        val files = LinkedHashMap<String, ByteArray>()
        return Export(answered { lane, bytes -> files[ParityJson.file(lane)] = bytes }, files)
    }

    @Test
    fun theFixturesAreWhatKotlinAnswers() {
        val out = System.getenv("NEUE_PARITY_OUT").orEmpty()
        val write = System.getenv("NEUE_PARITY_WRITE").orEmpty()
        if (write.isNotEmpty() && write != "1") fail("NEUE_PARITY_WRITE is \"$write\": it is 1, or it is not set")
        if (ParityStir.many != null && out.isEmpty()) fail("NEUE_PARITY_STIR writes a fresh copy and nothing else: set NEUE_PARITY_OUT to an empty folder")
        if (out.isNotEmpty() && write.isNotEmpty()) fail("NEUE_PARITY_OUT and NEUE_PARITY_WRITE are both set: one writes a fresh copy and the other the committed folder")
        when {
            out.isNotEmpty() -> {
                val target = File(out)
                assertTrue(target.isAbsolute, "NEUE_PARITY_OUT must be an absolute folder, and is $out")
                assertTrue(target.canonicalFile != committed.canonicalFile, "NEUE_PARITY_OUT is the committed folder: set NEUE_PARITY_WRITE=1 to write that")
                assertTrue(!target.exists() || target.list().isNullOrEmpty(), "NEUE_PARITY_OUT must be a new or an empty folder, and $out holds files")
                if (ParityStir.many != null) return stir(target)
                val export = export()
                write(target, export, head())
                println("parity fixtures: ${export.lanes.size} lanes, ${export.lanes.sumOf { it.cases }} cases, written fresh to $target")
            }
            write == "1" -> {
                val export = export()
                val before = existing()
                // The commit is for people reading the manifest. It moves only when an answer does, so writing the
                // fixtures again with nothing changed leaves the folder byte for byte as it was.
                val commit = if (before != null && sameLanes(before, export)) before.commit else head()
                committed.listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".json") }.forEach { it.delete() }
                write(committed, export, commit)
                println("parity fixtures: ${export.lanes.size} lanes, ${export.lanes.sumOf { it.cases }} cases, written to $committed")
            }
            else -> compare()
        }
    }

    private fun fonts() {
        ParityFonts.bytes = ParityFonts.FILES.associateWith { File(root, "app/table/src/commonMain/composeResources/font/$it.ttf").readBytes() }
    }

    /** The shaken inputs' answers, a lane at a time: all of them together do not fit the test's memory. */
    private fun stir(target: File) {
        target.mkdirs()
        fonts()
        val listed = ParityStir.lanes().map { lane ->
            val bytes = ParityJson.lane(lane)
            File(target, ParityJson.file(lane)).writeBytes(bytes)
            ParityJson.listed(lane, bytes)
        }.toList()
        File(target, MANIFEST).writeBytes(ParityJson.manifest(GENERATOR, head(), listed))
        println("parity fixtures: ${listed.size} lanes, ${listed.sumOf { it.cases }} cases, stirred and written to $target")
    }

    private class Existing(val commit: String, val files: Map<String, ByteArray>)

    /** The commit the committed manifest names; none where there is no manifest that reads. */
    private fun commit(): String? {
        val manifest = File(committed, MANIFEST).takeIf { it.isFile } ?: return null
        return runCatching { json.parseToJsonElement(manifest.readText()).jsonObject.getValue("commit").jsonPrimitive.content }.getOrNull()
    }

    /** The committed files, but for the manifest. */
    private fun fixtures(): List<File> = committed.listFiles().orEmpty().filter { it.isFile && it.name != MANIFEST }

    private fun existing(): Existing? = commit()?.let { commit -> Existing(commit, fixtures().associate { it.name to it.readBytes() }) }

    private fun sameLanes(before: Existing, export: Export): Boolean =
        before.files.keys == export.files.keys && export.files.all { (name, bytes) -> before.files.getValue(name).contentEquals(bytes) }

    private fun write(target: File, export: Export, commit: String) {
        target.mkdirs()
        export.files.forEach { (name, bytes) -> File(target, name).writeBytes(bytes) }
        File(target, MANIFEST).writeBytes(export.manifest(commit))
    }

    /** Each lane's answers beside its committed file, a lane at a time. */
    private fun compare() {
        val commit = commit() ?: fail("there are no parity fixtures in $committed.\n$HOW")
        val differing = sortedMapOf<String, String>()
        val lanes = answered { lane, bytes ->
            val name = ParityJson.file(lane)
            val old = File(committed, name).takeIf { it.isFile }?.readBytes()
            when {
                old == null -> differing[name] = "is not committed: Kotlin has a lane the folder does not"
                !old.contentEquals(bytes) -> differing[name] = "differs, first at line ${firstDifferentLine(old, bytes)}"
            }
        }
        val written = lanes.map { it.file }.toSet()
        fixtures().map { it.name }.filter { it !in written }.forEach { differing[it] = "is committed, and no lane writes it" }
        val manifest = File(committed, MANIFEST).readBytes()
        if (differing.isEmpty() && !manifest.contentEquals(ParityJson.manifest(GENERATOR, commit, lanes))) differing[MANIFEST] = "does not describe the lanes beside it"
        if (differing.isNotEmpty()) {
            fail("The parity fixtures are not what this build's Kotlin answers:\n  ${differing.map { (name, why) -> "fixtures/parity/$name $why" }.joinToString("\n  ")}\n$HOW")
        }
    }

    private fun firstDifferentLine(a: ByteArray, b: ByteArray): Int {
        val x = a.decodeToString().split('\n')
        val y = b.decodeToString().split('\n')
        for (i in 0 until minOf(x.size, y.size)) if (x[i] != y[i]) return i + 1
        return minOf(x.size, y.size) + 1
    }

    /** The commit the tree stands at, for the manifest's reader. `unknown` where git cannot say: nothing checks it. */
    private fun head(): String {
        System.getenv("GITHUB_SHA")?.takeIf { sha -> sha.length == 40 && sha.all { it in '0'..'9' || it in 'a'..'f' } }?.let { return it }
        return runCatching {
            val process = ProcessBuilder("git", "rev-parse", "HEAD").directory(root).redirectErrorStream(true).start()
            val text = process.inputStream.bufferedReader().readText().trim()
            if (process.waitFor(20, TimeUnit.SECONDS) && process.exitValue() == 0 && text.length == 40 && text.all { it in '0'..'9' || it in 'a'..'f' }) text else null
        }.getOrNull() ?: "unknown"
    }

    /** The writer is this package's own, so it is held to a real JSON reader: every file reads back as what was meant. */
    @Test
    fun everyFileReadsBackAsWhatWasMeant() {
        val listed = answered { lane, bytes ->
            val text = bytes.decodeToString()
            assertTrue(bytes.all { it in 0x20..0x7e || it == '\n'.code.toByte() }, "${lane.name}: a byte outside printable ASCII and the line end")
            assertTrue(text.endsWith("\n") && !text.contains("\r"), "${lane.name}: line ends")
            val read = json.parseToJsonElement(text).jsonObject
            assertEquals(lane.name, read.getValue("lane").jsonPrimitive.content)
            assertEquals(lane.kotlin, read.getValue("kotlin").jsonPrimitive.content)
            val cases = read.getValue("cases").jsonArray
            assertEquals(lane.cases.size, cases.size, lane.name)
            // A case a line: the header, the cases, the closing line.
            assertEquals(lane.cases.size + 2, text.trimEnd('\n').split('\n').size, "${lane.name}: a case a line")
            lane.cases.forEachIndexed { i, case ->
                val c = cases[i].jsonObject
                assertEquals(setOfNotNull("name", "input", "expect", "note".takeIf { case.note != null }), c.keys, "${lane.name}/${case.name}")
                assertEquals(case.note, c["note"]?.jsonPrimitive?.content, "${lane.name}/${case.name}: note")
                assertEquals(case.name, c.getValue("name").jsonPrimitive.content)
                assertEquals<JsonElement>(case.input, c.getValue("input"), "${lane.name}/${case.name}: input")
                assertEquals<JsonElement>(case.expect, c.getValue("expect"), "${lane.name}/${case.name}: expect")
            }
        }
        val manifest = json.parseToJsonElement(ParityJson.manifest(GENERATOR, "0".repeat(40), listed).decodeToString()).jsonObject
        assertEquals(setOf("format", "generator", "commit", "lanes"), manifest.keys)
        assertEquals(ParityJson.FORMAT, manifest.getValue("format").jsonPrimitive.content.toInt())
        val lanes = manifest.getValue("lanes").jsonObject
        assertEquals(listed.map { it.name }.sorted(), lanes.keys.toList(), "the manifest's lanes, in name order")
        for (lane in listed) {
            val entry: JsonObject = lanes.getValue(lane.name).jsonObject
            assertEquals(setOf("file", "kotlin", "cases", "sha256"), entry.keys)
            assertEquals("${lane.name}.json", entry.getValue("file").jsonPrimitive.content)
            assertEquals(lane.cases, entry.getValue("cases").jsonPrimitive.content.toInt())
            assertEquals(lane.sha256, entry.getValue("sha256").jsonPrimitive.content)
        }
    }

    /** Answered twice, the lanes are the same bytes: nothing in them may lean on the clock, a hash's seed or a map's order. */
    @Test
    fun theLanesAreTheSameEveryTime() {
        fun written() = answered { _, _ -> }.associate { it.file to it.sha256 }
        val first = written()
        val second = written()
        assertEquals(first.keys, second.keys, "the lanes were others the second time")
        for ((name, hash) in first) assertEquals(hash, second.getValue(name), "$name was different the second time it was written")
    }

    /**
     * The fixtures are committed to a public repository, so the lanes are made of what is written in them and of
     * nothing else: a lane's source may not reach a file, a folder, the environment or the network, and it is plain
     * ASCII, so an input is exactly what the file says. This test is the package's one reader and writer of files.
     */
    @Test
    fun theLanesReadNothing() {
        val folder = File(root, "app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/parity")
        val sources = folder.listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".kt") && it.name != "ParityFixturesTest.kt" }
        assertTrue(sources.any { it.name == "ParityLanes.kt" }, "the lanes' source was not found in $folder")
        val refused = listOf(
            "java.io", "java.nio", "java.net", "kotlin.io", "okio", "File(", "readText", "readBytes", "readLines", "useLines", "getenv", "getProperty",
            "Platform", "dataDir", "ProcessBuilder", "Runtime", "HttpClient", "URL(", "URI(", "Socket", "Clock", "currentTimeMillis", "nanoTime", "Random(",
        )
        val found = buildList {
            for (file in sources) {
                file.readLines().forEachIndexed { i, line ->
                    // `CrewClock` reads no clock: it folds a crew's log, and is told when it is. `ZenClock` is told too.
                    refused.filter { it in line.replace("CrewClock", "").replace("ZenClock", "") }.forEach { add("${file.name}:${i + 1} names $it") }
                    // `Path` and `Paths` as words: the file system's types. The app's own path rules (`InboundPath`,
                    // `FxPaths`) are strings in and strings out, and a lane may ask them.
                    Regex("\\bPaths?\\b").findAll(line).forEach { add("${file.name}:${i + 1} names ${it.value}") }
                    if (line.any { it.code !in 0x20..0x7e }) add("${file.name}:${i + 1} holds a character outside printable ASCII: write it as an escape")
                }
            }
        }
        assertEquals(emptyList(), found, "the parity lanes are written from values in their own source")
    }

    private companion object {
        const val MANIFEST = "manifest.json"
        const val GENERATOR = "com.kaiharimoto.mastertool.core.parity.ParityFixturesTest"
        const val HOW = "If the change in what Kotlin answers is meant, write the fixtures again, port the change to rust/ and commit all three together:\n" +
            "  cd app && NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun\n" +
            "If it is not meant, the Kotlin change is the bug. See docs/rust/R0.md."
    }
}

package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.neue.platform.DiagnosticBundle
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipInputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The diagnostics file (Phase H, H.8): the app's log, a crash and Ai's run traces — and nothing else of the data folder. */
class DiagnosticBundleTest {
    @Test
    fun itHoldsTheLogsTheCrashAndTheTracesAndNothingElse() {
        val data = Files.createTempDirectory("neue-diag").toFile()
        try {
            fun put(rel: String, text: String) = File(data, rel).apply { parentFile.mkdirs(); writeText(text) }
            put("logs/neue.log", "started · memory 200 MB\n")
            put("crash.txt", "java.lang.IllegalStateException: boom")
            // The crash journal (Phase K): its entries and the runtime's native reports go in; nothing else of the folder.
            put("crashes/20261204-010203.json", """{"kind":"caught","at":1,"version":"1.2.16","headline":"journal-boom"}""")
            put("crashes/hs_err_pid42.log", "# Problematic frame: native-boom")
            put("crashes/other.txt", "never")
            put("ai/${TraceBook.FOLDER}/2026-10-11.jsonl", TraceBook.line(RunTracer("r1", "s1", "chat", "anthropic", "claude-opus-5-5", 0).finish(10, false)) + "\n")
            // What must never go: a conversation, Ai's memory, a key, a deck, a puzzle, a replay, a half-written trace.
            put("ai/sessions/s1.json", """{"turns":[{"text":"my secret plan"}]}""")
            put("ai/MEMORY.md", "The person sides 3 Droll")
            put("ai/credentials.json", "sk-ant-secret")
            put("secrets/key", "secret")
            put("duel/puzzles/p1.json", "{}")
            put("duel/replays/r1.json", "{}")
            put("ai/${TraceBook.FOLDER}/.2026-10-11.jsonl.tmp", "half")
            val zip = DiagnosticBundle.zip(data, "Neue Master Tool test")
            val names = ArrayList<String>()
            val all = StringBuilder()
            ZipInputStream(zip.inputStream()).use { z ->
                while (true) {
                    val e = z.nextEntry ?: break
                    names += e.name
                    all.append(z.readBytes().decodeToString())
                }
            }
            assertEquals(listOf("about.txt", "logs/neue.log", "crash.txt", "crashes/20261204-010203.json", "crashes/hs_err_pid42.log", "traces/2026-10-11.jsonl"), names)
            assertTrue("journal-boom" in all && "native-boom" in all && "never" !in all)
            assertTrue("boom" in all)
            assertFalse("secret" in all || "Droll" in all, all.toString())
        } finally {
            data.deleteRecursively()
        }
    }

    /** A trace holds a provider's own words, which may repeat the key it was sent. */
    @Test
    fun noKeyTheAppHoldsGoesInTheFile() {
        val data = Files.createTempDirectory("neue-diag").toFile()
        val key = "made-up-key-0123456789"
        try {
            File(data, "ai/${TraceBook.FOLDER}").mkdirs()
            val trace = RunTracer("r1", "s1", "chat", "custom", "m", 0).also { it.failed("HTTP 401: Received=$key") }.finish(10, false)
            File(data, "ai/${TraceBook.FOLDER}/2026-10-11.jsonl").writeText(TraceBook.line(trace) + "\n")
            val zip = DiagnosticBundle.zip(data, "Neue Master Tool test", secrets = listOf(key))
            val all = StringBuilder()
            ZipInputStream(zip.inputStream()).use { z -> while (z.nextEntry != null) all.append(z.readBytes().decodeToString()) }
            assertTrue("HTTP 401: Received=" in all, all.toString())
            assertFalse(key in all, all.toString())
        } finally {
            data.deleteRecursively()
        }
    }

    @Test
    fun theFoldersOfThisComputerNeverGoInTheFile() {
        // The red team, 2026-10: every start wrote the working and temporary folders to the log, a crash names files, and
        // those paths hold the person's name; a study's line held its course's address.
        val data = Files.createTempDirectory("neue-diag").toFile()
        val home = "/home/kai.harimoto"
        try {
            fun put(rel: String, text: String) = File(data, rel).apply { parentFile.mkdirs(); writeText(text) }
            val tmp = System.getProperty("java.io.tmpdir")
            put(
                "logs/neue.log",
                "started · memory 200 MB\n" +
                    "a native crash's report (hs_err_pid<number>.log) goes to $home/apps/neue, else $tmp\n" +
                    "failed in the background · the art library · java.io.IOException: ${data.absolutePath}/art/1.jpg: no space\n" +
                    "study stumbled: could not open https://metafy.gg/@kai/labrynth-masterclass\n",
            )
            put("crash.txt", "java.lang.IllegalStateException: boom\n\tat ${File(home, "Desktop/deck.ydk").path}")
            val zip = DiagnosticBundle.zip(data, "Neue Master Tool test", DiagnosticBundle.scrubFor(data, home = home))
            val all = StringBuilder()
            ZipInputStream(zip.inputStream()).use { z ->
                while (z.nextEntry != null) all.append(z.readBytes().decodeToString())
            }
            val text = all.toString()
            assertFalse(data.absolutePath in text, text)
            assertFalse(home in text || "kai.harimoto" in text, text)
            assertFalse("labrynth" in text, text)
            assertTrue("<data>/art/1.jpg: no space" in text, text)
            assertTrue("goes to <home>/apps/neue" in text, text)
            assertTrue("<home>/Desktop/deck.ydk" in text.replace('\\', '/'), text)
            assertTrue("https://metafy.gg/…" in text && "boom" in text, text)
        } finally {
            data.deleteRecursively()
        }
    }

    @Test
    fun noKeyIsInTheFileWhereverItWasWritten() {
        // Every key here is made up; one has no shape of its own and is known only because this device keeps it.
        val made = "madeup0123456789abcdef"
        val kept = "plainkept987654"
        val data = Files.createTempDirectory("neue-diag").toFile()
        try {
            fun put(rel: String, text: String) = File(data, rel).apply { parentFile.mkdirs(); writeText(text) }
            val said = "Unexpected JSON token at offset 9: a string cut short\nJSON input: {\"connection:c1\":\"$made"
            put("logs/neue.log", "failed in the background \u00b7 Saving a key \u00b7 IOException: ${said.replace('\n', ' ')}\nBearer $made and $kept\nclosed \u00b7 memory 9 MB\n")
            put("logs/neue.1.log", "https://some:$made@page.example/dav?key=$made\n")
            put("crash.txt", "Linux\n\nkotlinx.X: $said\n\tat a.b.C.d(C.kt:1)\n")
            put("last-crash.txt", "x: sk-$made\n\tat a.b.C.d(C.kt:1)\n")
            put("crashes/20261204-010203.json", kotlinx.serialization.json.JsonPrimitive("$said\n\tat a.b.C.d(C.kt:1) $kept").toString())
            put("crashes/hs_err_pid42.log", "TOKEN=$made")
            put("ai/${TraceBook.FOLDER}/2026-10-11.jsonl", """{"failure":"401 for $kept, x-api-key: $made"}""")
            val all = StringBuilder()
            ZipInputStream(DiagnosticBundle.zip(data, "about $kept sk-$made", secrets = listOf(kept)).inputStream()).use { z ->
                while (z.nextEntry != null) all.append(z.readBytes().decodeToString())
            }
            assertFalse(made in all || kept in all, all.toString())
            assertTrue("closed \u00b7 memory 9 MB" in all && "a.b.C.d(C.kt:1)" in all && "Saving a key" in all, all.toString())
        } finally {
            data.deleteRecursively()
        }
    }
}

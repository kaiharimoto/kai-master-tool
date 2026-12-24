package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.neue.ai.CliBackend
import com.kaiharimoto.neue.ai.McpHandle
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/**
 * Claude Code reading the queue mid-run (2026-12), against a stand-in program: a queued message is the person's the moment
 * it is written, while the app is still silent, and a program that ends with no `result` ends the run, its stdin open or not.
 */
class CliQueueTest {
    private val mcp = object : McpHandle {
        override val url = "http://127.0.0.1:1/mcp"
        override val token = "t"
        override fun stop() = Unit
    }

    /** A real child process on both Windows and Unix, using the running JVM and only the test class and stdlib. */
    private fun program(mode: String): File {
        val dir = Files.createTempDirectory("fake-claude").toFile()
        val windows = File.separatorChar == '\\'
        val java = File(System.getProperty("java.home"), if (windows) "bin/java.exe" else "bin/java")
        val fixture = CliQueueFixture::class.java
        val cp = listOf(fixture, Unit::class.java).joinToString(File.pathSeparator) {
            File(it.protectionDomain.codeSource.location.toURI()).absolutePath
        }
        val run = "\"$java\" -cp \"$cp\" ${fixture.name} $mode"
        return File(dir, if (windows) "claude.cmd" else "claude").apply {
            writeText(if (windows) "@echo off\r\n$run %*\r\nexit /b %errorlevel%\r\n" else "#!/bin/sh\nexec $run \"$@\"\n")
            setExecutable(true)
        }
    }

    private fun backend(program: File) = CliBackend(Wire.CLAUDE_CLI, program.absolutePath, File(program.parentFile, "run"), File(program.parentFile, "ai"), mcp)

    private val request = TurnRequest("system", listOf(ChatTurn.user("Read the field")), emptyList())

    @Test
    fun aQueuedMessageIsThePersonsAsSoonAsItIsWrittenWhileTheAppIsSilent() = runBlocking {
        // Reads the first message, says it began, then prints nothing until a second line comes in on stdin — as a long
        // MCP tool would hold it — and only then answers. The queued message must be shown before any of that answer.
        val fake = program("queue")
        var given = false
        val inbox = { if (given) emptyList() else listOf(Queued("Keep three Ash Blossom")).also { given = true } }
        val events = withTimeout(20_000) { backend(fake).turn(request.copy(inbox = inbox)).toList() }
        val delivered = events.indexOfFirst { it is BackendEvent.Delivered }
        val firstWords = events.indexOfFirst { it is BackendEvent.TextDelta }
        assertTrue(delivered >= 0, "$events")
        assertTrue(delivered < firstWords, "shown before the app said anything more: $events")
        assertEquals(listOf("Keep three Ash Blossom"), (events[delivered] as BackendEvent.Delivered).turn.personWords)
        val done = assertIs<BackendEvent.Finished>(events.last())
        assertEquals("claude-fable-5-2", done.served)
    }

    @Test
    fun aProgramThatEndsWithNoResultEndsTheRunThoughStdinWasOpen() = runBlocking {
        // Reads its message, says something, and exits with no `result` — an older app, a refused login.
        val fake = program("auth")
        val events = withTimeout(20_000) { backend(fake).turn(request.copy(inbox = { emptyList() })).toList() }
        val failed = assertIs<BackendEvent.Failed>(events.last())
        assertTrue(failed.auth, failed.message)
    }

    /** An app that never says a word never read the queue, so nothing is taken from it. */
    @Test
    fun whatIsQueuedStaysQueuedWhenTheAppNeverBegins() = runBlocking {
        // It ends at once, at its first line, or after the lines with which it says that nobody is signed in or a limit is reached.
        for (mode in listOf("silent", "refused", "signed-out", "limit")) {
            var asked = 0
            val events = withTimeout(20_000) { backend(program(mode)).turn(request.copy(inbox = { asked++; listOf(Queued("Keep three")) })).toList() }
            assertIs<BackendEvent.Failed>(events.last(), mode)
            assertTrue(events.none { it is BackendEvent.Delivered }, "$mode $events")
            assertEquals(0, asked, mode)
        }
    }

    /** A conversation it no longer knows is begun again, with what was queued and shown as delivered before that was plain. */
    @Test
    fun aQueuedMessageGoesWithAConversationBegunAgain() = runBlocking {
        val fake = program("lost")
        var given = false
        val inbox = { if (given) emptyList() else listOf(Queued("Keep three Ash Blossom")).also { given = true } }
        val events = withTimeout(20_000) { backend(fake).turn(request.copy(inbox = inbox, resume = "old")).toList() }
        assertIs<BackendEvent.Finished>(events.last())
        assertEquals(1, events.count { it is BackendEvent.Delivered })
        val heard = File(fake.parentFile, "run/again.txt").readText()
        assertTrue("Read the field" in heard && "Keep three Ash Blossom" in heard, heard)
    }

    /** Codex reads a picture's file by itself, so only one of Ai's own pictures is named to it. */
    @Test
    fun aPictureIsNamedToCodexOnlyWhereAiKeepsThem() = runBlocking {
        val fake = program("plain")
        val home = fake.parentFile
        listOf("ai/images/s/a.png", "ai/sessions/s.json", "kept.txt").forEach { File(home, it).apply { parentFile.mkdirs(); writeText("made up") } }
        val names = listOf("images/s/a.png", "sessions/s.json", "../kept.txt", "images/../../kept.txt", File(home, "kept.txt").absolutePath)
        val asked = TurnRequest("system", listOf(ChatTurn.user("Read").let { t -> t.copy(parts = t.parts + names.map { Part.Image(it, "image/png") }) }), emptyList())
        withTimeout(20_000) { CliBackend(Wire.CODEX_CLI, fake.absolutePath, File(home, "run"), File(home, "ai"), mcp).turn(asked).toList() }
        val args = File(home, "run/args.txt").readText()
        assertTrue(File(home, "ai/images/s/a.png").absolutePath in args, args)
        assertTrue("kept.txt" !in args && "s.json" !in args, args)
    }

    @Test
    fun withNoInboxTheProgramGetsPlainWordsOnAClosedStdinAsBefore() = runBlocking {
        // A crew's task, a study step, a helper: no inbox. Its stdin is the message's words alone, then end of file.
        val fake = program("plain")
        val out = File(fake.parentFile, "run")
        val events = withTimeout(20_000) { backend(fake).turn(request).toList() }
        assertIs<BackendEvent.Finished>(events.last())
        assertEquals("Read the field", File(out, "stdin.txt").readText(), "plain words, stdin closed")
        val args = File(out, "args.txt").readLines()
        assertTrue("-p" in args && "--input-format" !in args)
    }
}

/** Uses the same streams and exit codes on every host. No CLI installation or credentials required. */
private object CliQueueFixture {
    @JvmStatic
    fun main(args: Array<String>) {
        val input = System.`in`.bufferedReader()
        if (args.first() == "plain") {
            File("stdin.txt").writeText(input.readText())
            File("args.txt").writeText(args.drop(1).joinToString("\n"))
            println("""{"type":"result","subtype":"success","result":"ok"}""")
            return
        }
        val first = checkNotNull(input.readLine())
        if (args.first() == "silent") {
            Thread.sleep(700)
            System.err.println("Invalid API key")
            kotlin.system.exitProcess(1)
        }
        val refusal = """{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key"}"""
        if (args.first() == "refused") {
            println(refusal)
            System.out.flush()
            Thread.sleep(700)
            return
        }
        if (args.first() == "lost" && "--resume" !in args) {
            File("again.txt").writeText(first)
            println("""{"type":"result","subtype":"success","result":"ok"}""")
            return
        }
        println("""{"type":"system","subtype":"init","session_id":"s1","model":"claude-fable-5-2","mcp_servers":[]}""")
        System.out.flush()
        if (args.first() == "signed-out" || args.first() == "limit") {
            Thread.sleep(400)
            val why = if (args.first() == "limit") "You've hit your limit" else "Invalid API key · Please run /login"
            println("""{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"$why"}]}}""")
            System.out.flush()
            Thread.sleep(400)
            println(refusal)
            return
        }
        if (args.first() == "auth") {
            System.err.println("Invalid API key · Please run /login")
            kotlin.system.exitProcess(1)
        }
        println("""{"type":"stream_event","event":{"type":"message_start","message":{}}}""")
        System.out.flush()
        check(checkNotNull(input.readLine()).contains("Keep three Ash Blossom"))
        if (args.first() == "lost") {
            System.err.println("No conversation found with session ID: old")
            kotlin.system.exitProcess(1)
        }
        println("""{"type":"assistant","message":{"model":"claude-fable-5-2","content":[{"type":"text","text":"Noted."}]}}""")
        println("""{"type":"result","subtype":"success","result":"Noted.","usage":{"input_tokens":1,"output_tokens":1}}""")
    }
}

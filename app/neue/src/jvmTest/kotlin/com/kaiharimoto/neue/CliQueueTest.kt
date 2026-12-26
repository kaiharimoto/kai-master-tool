package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.cli.CliCarry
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

    /** An end in an error says what it used all the same (B468), and the plan's own word for its limit is one to wait out (B469). */
    @Test
    fun aLimitMetSaysWhatWasUsedAndThatItPasses() = runBlocking {
        val events = withTimeout(20_000) { backend(program("spent")).turn(request).toList() }
        val failed = assertIs<BackendEvent.Failed>(events.last(), "$events")
        assertTrue(failed.retryable && !failed.auth, "$failed")
        val used = assertIs<BackendEvent.Spent>(events[events.size - 2]).usage
        assertEquals(listOf(7L, 3L), listOf(used.input, used.output))
    }

    /** Out of the turns it was given, it has no words of its own to end on (B467): what it had said stands. */
    @Test
    fun outOfItsTurnsWhatItSaidStands() = runBlocking {
        val events = withTimeout(20_000) { backend(program("turns")).turn(request.copy(maxTurns = 2)).toList() }
        val done = assertIs<BackendEvent.Finished>(events.last(), "$events")
        assertEquals(StopReason.MAX_TOKENS to "So far three.", done.stop to done.text)
        assertEquals(7L, done.usage?.input)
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

    /** What the program has begun on is never told it again, though Ai had said no word yet: it may have carried it out (B470). */
    @Test
    fun whatTheProgramHadBegunOnIsNotToldAgain() = runBlocking {
        for ((wire, mode) in listOf(Wire.CLAUDE_CLI to "tool", Wire.CODEX_CLI to "codex-tool")) {
            val fake = program(mode)
            val app = CliBackend(wire, fake.absolutePath, File(fake.parentFile, "run"), File(fake.parentFile, "ai"), mcp)
            val asked = listOf(ChatTurn.user("Add three lanterns"))
            val events = withTimeout(20_000) { app.turn(request.copy(history = asked)).toList() }
            assertIs<BackendEvent.Failed>(events.last(), mode)
            assertEquals(1, events.count { it is BackendEvent.Taken }, "$mode $events")
            val plain = program("plain")
            val next = CliCarry.taken(asked) + ChatTurn.user("What is a comet?")
            withTimeout(20_000) { backend(plain).turn(request.copy(history = next, resume = "s1")).toList() }
            assertEquals("What is a comet?", File(plain.parentFile, "run/stdin.txt").readText())
        }
        // One that ended before the model began on it had not taken it.
        val events = withTimeout(20_000) { backend(program("limit")).turn(request).toList() }
        assertTrue(events.none { it is BackendEvent.Taken }, "$events")
    }

    /**
     * Words queued while a message is under way are not read by it, nor by its end (B470, reviewer B): only the first message begun
     * after a tool's answer has read them. A run that ends before leaves them unheard. Where that answer came in the moment they
     * were written, the message after it may have been begun without them (B480); once that message calls a tool, the app's own
     * among them, it may be doing what they asked for, and they are read (B1216).
     */
    @Test
    fun wordsWrittenMidMessageAreTakenOnlyByTheNextOne() = runBlocking {
        for ((mode, want) in listOf("mid" to listOf("taken 0", "delivered"), "read" to listOf("taken 0", "delivered", "taken 0"), "crossed" to listOf("taken 0", "delivered"), "acted" to listOf("taken 0", "delivered", "taken 0"))) {
            var given = false
            val inbox = { if (given) emptyList() else listOf(Queued("Keep three Ash Blossom")).also { given = true } }
            val events = withTimeout(20_000) { backend(program(mode)).turn(request.copy(inbox = inbox)).toList() }
            assertEquals(want, events.mapNotNull { if (it is BackendEvent.Taken) "taken ${it.left}" else if (it is BackendEvent.Delivered) "delivered" else null }, "$mode $events")
        }
    }

    /** One Codex does not know (another computer's, or stopped before it was written down) ends before it names a thread (B471). */
    @Test
    fun aConversationCodexDoesNotKnowIsBegunAgain() = runBlocking {
        val fake = program("codex")
        val home = fake.parentFile
        val talk = listOf(ChatTurn.user("Read the field"), ChatTurn.assistant("Read."), ChatTurn.user("Side it"))
        val codex = CliBackend(Wire.CODEX_CLI, fake.absolutePath, File(home, "run"), File(home, "ai"), mcp)
        val events = withTimeout(20_000) { codex.turn(request.copy(history = talk, resume = "old")).toList() }
        assertIs<BackendEvent.Finished>(events.last(), "$events")
        assertTrue(BackendEvent.Session("t2") in events, "$events")
        val told = File(home, "run/again.txt").readText()
        assertTrue("<instructions>" in told && "Read the field" in told && told.endsWith("Side it"), told)
    }

    /** A run stopped before the program took its message left it unheard (B470): it goes with the next, whether or not the program has the conversation. */
    @Test
    fun whatTheProgramNeverTookGoesWithTheNextMessage() = runBlocking {
        val talk = listOf(ChatTurn.user("Read the field"), ChatTurn.assistant("Read."), ChatTurn.user("Side it"), ChatTurn.user("Go on"))
        for (resume in listOf("s1", null)) {
            val fake = program("plain")
            withTimeout(20_000) { backend(fake).turn(request.copy(history = talk, resume = resume)).toList() }
            val told = File(fake.parentFile, "run/stdin.txt").readText()
            assertTrue("Side it" in told && told.endsWith("Go on"), told)
            assertEquals(resume == null, "Read the field" in told, "what its own conversation holds is not said again: $told")
        }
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
        if (args.first() == "tool" || args.first() == "codex-tool") {
            input.readText()
            if (args.first() == "tool") {
                println("""{"type":"assistant","message":{"model":"m-two","content":[{"type":"tool_use","id":"t","name":"mcp__neue__edit_deck","input":{}}]}}""")
                println("""{"type":"assistant","message":{"model":"m-two","content":[{"type":"tool_use","id":"u","name":"mcp__neue__get_deck","input":{}}]}}""")
            } else {
                println("""{"type":"thread.started","thread_id":"t1"}""")
                println("""{"type":"item.started","item":{"type":"mcp_tool_call","server":"neue","tool":"edit_deck"}}""")
                println("""{"type":"item.completed","item":{"type":"mcp_tool_call","server":"neue","tool":"edit_deck"}}""")
            }
            System.out.flush()
            kotlin.system.exitProcess(1)
        }
        if (args.first() == "codex") {
            val told = input.readText()
            if ("resume" in args) {
                System.err.println("Error: no such thread")
                kotlin.system.exitProcess(1)
            }
            File("again.txt").writeText(told)
            println("""{"type":"thread.started","thread_id":"t2"}""")
            println("""{"type":"item.completed","item":{"type":"agent_message","text":"Sided."}}""")
            println("""{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}""")
            return
        }
        if (args.first() == "spent" || args.first() == "turns") {
            input.readText()
            val used = """"usage":{"input_tokens":7,"output_tokens":3}"""
            println("""{"type":"assistant","message":{"model":"m-two","content":[{"type":"text","text":"So far three."}]}}""")
            if (args.first() == "spent") {
                println("""{"type":"rate_limit_event","rate_limit_info":{"status":"rejected"}}""")
                println("""{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit",$used}""")
            } else {
                println("""{"type":"result","subtype":"error_max_turns","is_error":true,"errors":["Reached maximum number of turns (2)"],$used}""")
            }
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
        val crosses = args.first() == "crossed" || args.first() == "acted"
        if (args.first() == "mid" || args.first() == "read" || crosses) {
            // Long enough for what it was sent to be said to be delivered, and for the two not to cross.
            if (!crosses) Thread.sleep(400)
            val call = """{"type":"assistant","message":{"model":"claude-fable-5-2","content":[{"type":"tool_use","id":"t","name":"mcp__neue__get_deck","input":{}}]}}"""
            println(call)
            if (args.first() == "mid") {
                System.out.flush()
                kotlin.system.exitProcess(1)
            }
            println("""{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","content":"x"}]}}""")
            println("""{"type":"stream_event","event":{"type":"message_start","message":{}}}""")
            if (crosses) {
                if (args.first() == "acted") println(call)
                System.out.flush()
                kotlin.system.exitProcess(1)
            }
        }
        println("""{"type":"assistant","message":{"model":"claude-fable-5-2","content":[{"type":"text","text":"Noted."}]}}""")
        println("""{"type":"result","subtype":"success","result":"Noted.","usage":{"input_tokens":1,"output_tokens":1}}""")
    }
}

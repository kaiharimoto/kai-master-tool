package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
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

    /** A stand-in for `claude`: [body] in bash, its arguments ignored. */
    private fun program(body: String): File {
        val dir = Files.createTempDirectory("fake-claude").toFile()
        return File(dir, "claude").apply {
            writeText("#!/usr/bin/env bash\n$body\n")
            setExecutable(true)
        }
    }

    private fun backend(program: File) = CliBackend(Wire.CLAUDE_CLI, program.absolutePath, File(program.parentFile, "run"), File(program.parentFile, "ai"), mcp)

    private val request = TurnRequest("system", listOf(ChatTurn.user("Read the field")), emptyList())

    @Test
    fun aQueuedMessageIsThePersonsAsSoonAsItIsWrittenWhileTheAppIsSilent() = runBlocking {
        // Reads the first message, says it began, then prints nothing until a second line comes in on stdin — as a long
        // MCP tool would hold it — and only then answers. The queued message must be shown before any of that answer.
        val fake = program(
            """
            read -r first
            echo '{"type":"system","subtype":"init","session_id":"s1","model":"claude-fable-5-2","mcp_servers":[]}'
            read -r second
            echo '{"type":"assistant","message":{"model":"claude-fable-5-2","content":[{"type":"text","text":"Noted."}]}}'
            echo '{"type":"result","subtype":"success","result":"Noted.","usage":{"input_tokens":1,"output_tokens":1}}'
            """.trimIndent(),
        )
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
        val fake = program(
            """
            read -r first
            echo '{"type":"system","subtype":"init","session_id":"s1","mcp_servers":[]}'
            echo 'Invalid API key · Please run /login' >&2
            exit 1
            """.trimIndent(),
        )
        val events = withTimeout(20_000) { backend(fake).turn(request.copy(inbox = { emptyList() })).toList() }
        val failed = assertIs<BackendEvent.Failed>(events.last())
        assertTrue(failed.auth, failed.message)
    }

    @Test
    fun withNoInboxTheProgramGetsPlainWordsOnAClosedStdinAsBefore() = runBlocking {
        // A crew's task, a study step, a helper: no inbox. Its stdin is the message's words alone, then end of file.
        val out = Files.createTempDirectory("fake-claude-out").toFile()
        val fake = program(
            """
            input=$(cat)
            printf '%s' "${'$'}input" > '${out.absolutePath}/stdin.txt'
            printf '%s\n' "${'$'}@" > '${out.absolutePath}/args.txt'
            echo '{"type":"result","subtype":"success","result":"ok"}'
            """.trimIndent(),
        )
        val events = withTimeout(20_000) { backend(fake).turn(request).toList() }
        assertIs<BackendEvent.Finished>(events.last())
        assertEquals("Read the field", File(out, "stdin.txt").readText(), "plain words, stdin closed")
        assertTrue("--input-format" !in File(out, "args.txt").readLines())
    }
}

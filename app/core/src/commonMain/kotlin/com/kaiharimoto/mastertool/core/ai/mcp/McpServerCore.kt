package com.kaiharimoto.mastertool.core.ai.mcp

import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.KeptNumbers
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlin.random.Random

/**
 * What the HTTP side sends back: a status, and a JSON body or none — or, with [events], a body of server-sent events (a
 * notification before the answer, IMPROVEMENTS 68) — and the [headers] to send with it (the session's id at `initialize`).
 */
data class McpReply(val status: Int, val body: String?, val headers: Map<String, String> = emptyMap(), val events: Boolean = false)

/**
 * An icon for the server (MCP 2025-11-25, SEP-973: `Implementation.icons`): [src] a URL or a `data:` URI, its [mimeType],
 * [sizes] ("48x48", "any" for SVG) and [theme] ("light" or "dark", or none). A client that does not read icons passes it by.
 */
data class McpIcon(val src: String, val mimeType: String, val sizes: List<String> = emptyList(), val theme: String? = null)

/**
 * The app's own MCP server, apart from its socket: the Model Context Protocol's
 * JSON-RPC over "streamable HTTP", in the plain form where every POST is answered
 * with one JSON body (no event stream, which the spec lets a server decline). It
 * is how a CLI — Claude Code, Codex — reaches the app's tools: `initialize`,
 * `tools/list`, `tools/call`, `ping`, and the notifications, which are
 * acknowledged and otherwise ignored.
 *
 * The tools and their schemas are [ToolSpec]s, the same an API is sent, and a call
 * is run by the same `ToolRunner` the app's own loop uses — so a destructive tool
 * asks the person first here too, and the CLI waits (its tool timeout is long).
 */
class McpServerCore(
    private val tools: () -> List<ToolSpec>,
    private val call: suspend (Part.ToolUse) -> Part.ToolResult,
    private val serverName: String = "neue",
    private val serverVersion: String = "1",
    private val instructions: String? = null,
    /**
     * Phase K (the operator): a result's [Part.ToolResult.pictures] sent as MCP `image` content blocks after its text. Off for
     * the command-line apps' own servers, whose answers stay exactly as they were.
     */
    private val pictures: Boolean = false,
    /** The server's icons, said in `serverInfo` (the operator's alone; empty for the CLIs' servers). */
    private val icons: List<McpIcon> = emptyList(),
    /**
     * IMPROVEMENTS 68 (the operator's alone; off for the CLIs' servers): a session id given at `initialize`, stamped with the
     * print of the tool list it began on ([listPrint]). A request of a session whose list may be stale — begun, or last
     * listed, on a list with another print, as after an update — is answered as events: `notifications/tools/list_changed`
     * first, then the answer, until the session lists the tools again; and its first tool result says so in words, for a
     * client that does not act on the notice. A session id is never refused (no 404): it is not what lets a client in, and
     * Anthropic's documentation does not say a client starts again after one.
     */
    private val sessions: Boolean = false,
) {
    private val json = Json { ignoreUnknownKeys = true }
    private var nextCall = 1L

    /** Each session's print of the list it last listed (when it has), oldest first, at most [SESSIONS] of them. */
    private val listed = LinkedHashMap<String, String>()

    /** The sessions already told in words that their list may be stale. */
    private val told = LinkedHashSet<String>()
    private val memory = Mutex()

    /**
     * One POST's [body], from the session [session] (its `Mcp-Session-Id` header, null when it sent none). A request of a
     * session whose list may be stale is answered as events, the notice first ([sessions]).
     */
    suspend fun handle(body: String, session: String? = null): McpReply {
        val parsed = runCatching { json.parseToJsonElement(body) }.getOrNull()
            ?: return McpReply(400, error(JsonNull, PARSE_ERROR, "Not JSON").toString())
        return when (parsed) {
            is JsonArray -> {
                val answers = parsed.mapNotNull { (it as? JsonObject)?.let { m -> one(m, session) } }
                if (answers.isEmpty()) McpReply(202, null) else McpReply(200, JsonArray(answers).toString())
            }
            is JsonObject -> {
                val method = (parsed["method"] as? JsonPrimitive)?.contentOrNull
                if (sessions && parsed["id"] != null && method == "initialize") {
                    val id = listPrint(toolList()) + "-" + Random.nextLong().toULong().toString(16)
                    return one(parsed, id)?.let { McpReply(200, it.toString(), mapOf(SESSION_HEADER to id)) } ?: McpReply(202, null)
                }
                val stale = parsed["id"] != null && method != null && method != "tools/list" && stale(session)
                val answer = one(parsed, session, nudge = stale && method == "tools/call" && firstTold(session!!)) ?: return McpReply(202, null)
                if (!stale) McpReply(200, answer.toString())
                else McpReply(200, event(LIST_CHANGED) + event(answer), events = true)
            }
            else -> McpReply(400, error(JsonNull, INVALID_REQUEST, "Not a JSON-RPC message").toString())
        }
    }

    /** The session [session] is let go (its `DELETE`): what was kept of it goes. */
    suspend fun forget(session: String?) {
        if (session == null) return
        memory.withLock { listed.remove(session); told.remove(session) }
    }

    /** Whether [session]'s list may be stale: the list it last listed, else the one it began on, has another print than now. */
    private suspend fun stale(session: String?): Boolean {
        if (!sessions || session == null) return false
        val seen = memory.withLock { listed[session] } ?: session.substringBefore('-')
        return seen != listPrint(toolList())
    }

    /** Whether [session] is told in words now: once a session. */
    private suspend fun firstTold(session: String): Boolean = memory.withLock {
        if (session in told) false else {
            told += session
            while (told.size > SESSIONS) told.remove(told.first())
            true
        }
    }

    /** One message as a server-sent event. */
    private fun event(message: JsonObject): String = "event: message\ndata: $message\n\n"

    /** The answer to `tools/list`: every tool with its schema and annotations. */
    private fun toolList(): JsonObject = buildJsonObject {
        putJsonArray("tools") {
            tools().forEach { t ->
                add(buildJsonObject {
                    put("name", t.name)
                    put("description", t.description)
                    put("inputSchema", t.schema)
                    if (t.destructive || t.readOnly) {
                        putJsonObject("annotations") {
                            if (t.readOnly) put("readOnlyHint", true)
                            if (t.destructive) put("destructiveHint", true)
                        }
                    }
                })
            }
        }
    }

    /** One message's answer, or null for a notification (no id) or a response. */
    private suspend fun one(message: JsonObject, session: String? = null, nudge: Boolean = false): JsonObject? {
        val id = message["id"] ?: return null
        val method = (message["method"] as? JsonPrimitive)?.contentOrNull ?: return null
        val params = message["params"] as? JsonObject ?: JsonObject(emptyMap())
        return when (method) {
            "initialize" -> result(id, buildJsonObject {
                val asked = (params["protocolVersion"] as? JsonPrimitive)?.contentOrNull
                put("protocolVersion", if (asked != null && asked in VERSIONS) asked else VERSIONS.first())
                putJsonObject("capabilities") { putJsonObject("tools") { put("listChanged", sessions) } }
                putJsonObject("serverInfo") {
                    put("name", serverName)
                    put("version", serverVersion)
                    if (icons.isNotEmpty()) putJsonArray("icons") {
                        icons.forEach { i ->
                            add(buildJsonObject {
                                put("src", i.src)
                                put("mimeType", i.mimeType)
                                if (i.sizes.isNotEmpty()) putJsonArray("sizes") { i.sizes.forEach { add(JsonPrimitive(it)) } }
                                i.theme?.let { put("theme", it) }
                            })
                        }
                    }
                }
                instructions?.let { put("instructions", it) }
            })
            "ping" -> result(id, JsonObject(emptyMap()))
            "tools/list" -> {
                val list = toolList()
                // The list this session now holds: its requests are fresh until the list changes again.
                if (sessions && session != null) memory.withLock {
                    listed.remove(session)
                    listed[session] = listPrint(list)
                    while (listed.size > SESSIONS) listed.remove(listed.keys.first())
                }
                result(id, list)
            }
            "tools/call" -> {
                val name = (params["name"] as? JsonPrimitive)?.contentOrNull
                    ?: return error(id, INVALID_PARAMS, "tools/call needs a name")
                if (tools().none { it.name == name }) return error(id, INVALID_PARAMS, "No tool named $name")
                val args = params["arguments"] as? JsonObject ?: JsonObject(emptyMap())
                KeptNumbers.refusal(args)?.let { return error(id, INVALID_PARAMS, it) }
                val answer = call(Part.ToolUse("mcp-${nextCall++}", name, args))
                result(id, buildJsonObject {
                    putJsonArray("content") {
                        add(buildJsonObject {
                            put("type", "text")
                            // Capped as on every other wire (1.0.98, the red team): one result never floods a CLI's context.
                            put("text", Compaction.cut(answer.content, Compaction.RESULT_CAP) + if (nudge) "\n\n$STALE_WORDS" else "")
                        })
                        if (pictures) {
                            answer.pictures.forEach { p ->
                                val data = p.data ?: return@forEach
                                add(buildJsonObject {
                                    put("type", "image")
                                    put("data", data)
                                    put("mimeType", p.mime)
                                })
                            }
                        }
                    }
                    put("isError", answer.isError)
                })
            }
            // Lists the server does not have are empty, not errors: some clients ask for all three.
            "resources/list" -> result(id, buildJsonObject { putJsonArray("resources") {} })
            "prompts/list" -> result(id, buildJsonObject { putJsonArray("prompts") {} })
            else -> error(id, METHOD_NOT_FOUND, "No method $method")
        }
    }

    private fun result(id: JsonElement, result: JsonObject) = buildJsonObject {
        put("jsonrpc", "2.0")
        put("id", id)
        put("result", result)
    }

    private fun error(id: JsonElement, code: Int, message: String) = buildJsonObject {
        put("jsonrpc", "2.0")
        put("id", id)
        putJsonObject("error") {
            put("code", code)
            put("message", message)
        }
    }

    companion object {
        /** The header a session's id travels in (the spec's `MCP-Session-Id`; header names are read without case). */
        const val SESSION_HEADER = "Mcp-Session-Id"

        /** The most sessions remembered at once; the oldest goes first. */
        const val SESSIONS = 256

        /** The notice that the tool list changed (the spec's `notifications/tools/list_changed`). */
        val LIST_CHANGED: JsonObject = buildJsonObject {
            put("jsonrpc", "2.0")
            put("method", "notifications/tools/list_changed")
        }

        /** Said once to a session whose list may be stale, after its first tool result: for a client that does not act on the notice. */
        const val STALE_WORDS = "[This server's tools changed after your list of them was made: it may offer tools your list does not " +
            "show. Reconnect to this server to see them.]"

        /**
         * The print of a tool list ([list], `tools/list`'s answer): 64-bit FNV-1a of its text, in hex. The same list makes the
         * same print in every process, so a session begun on one build is known on the next.
         */
        fun listPrint(list: JsonObject): String {
            var h = 0xcbf29ce484222325uL
            list.toString().encodeToByteArray().forEach { b ->
                h = h xor (b.toUByte().toULong())
                h *= 0x100000001b3uL
            }
            return h.toString(16).padStart(16, '0')
        }

        /** Protocol versions answered, newest first; an unknown one is answered with the newest. */
        val VERSIONS = listOf("2025-06-18", "2025-03-26", "2024-11-05")
        const val PARSE_ERROR = -32700
        const val INVALID_REQUEST = -32600
        const val METHOD_NOT_FOUND = -32601
        const val INVALID_PARAMS = -32602

        /** Whether [header] (an `Authorization` value) carries [token]. */
        fun authorised(header: String?, token: String): Boolean =
            header != null && header.removePrefix("Bearer ").trim() == token && token.isNotEmpty()

        /**
         * Whether a request carrying [origin] (its `Origin` header, null when it has none) may reach the server: the
         * spec's guard against DNS rebinding. The CLIs send no Origin; a web page always does. Allowed: none, or exactly a
         * loopback origin (`http` or `https`; `127.0.0.1`, `localhost` or `[::1]`; an optional port), parsed whole and
         * never searched (1.0.99, the red team: `http://127.0.0.1.evil.com` contained "127.0.0.1"). The opaque `null` a
         * sandboxed page or a file sends is a page's, and refused.
         */
        fun originAllowed(origin: String?): Boolean {
            if (origin == null) return true
            val match = LOOPBACK_ORIGIN.matchEntire(origin) ?: return false
            val port = match.groupValues[1]
            return port.isEmpty() || port.toIntOrNull()?.let { it in 1..65535 } == true
        }

        private val LOOPBACK_ORIGIN = Regex("""(?i)https?://(?:127\.0\.0\.1|localhost|\[::1])(?::(\d{1,5}))?""")
    }
}

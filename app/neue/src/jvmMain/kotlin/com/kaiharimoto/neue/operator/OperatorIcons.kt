package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.mcp.McpIcon
import java.util.Base64

/**
 * The operator's own icons for an MCP client (MCP 2025-11-25 `serverInfo.icons`), carried inside the answer as `data:` URIs so
 * no client fetches anything from kai's desk. They are Ai's still mark as it stands outside the app (the Neue UI branch's
 * `docs/neue-ui/mark/`, `mark-<n>.png`), kept as the operator's alone in `resources/operator/icon-<n>.png`. The app's own
 * icon (`icons/neue.png`) stands in only if they cannot be read. claude.ai's connector picture is Google's favicon of the
 * connector's domain, not this: this is for the clients that read the protocol's own field.
 */
object OperatorIcons {
    private const val FOLDER = "operator"
    val SIZES = listOf(48, 96, 192, 512)

    val all: List<McpIcon> by lazy { load() }

    private fun bytes(path: String): ByteArray? = OperatorIcons::class.java.classLoader?.getResourceAsStream(path)?.use { it.readBytes() }

    private fun uri(mime: String, b: ByteArray) = "data:$mime;base64," + Base64.getEncoder().encodeToString(b)

    private fun load(): List<McpIcon> {
        val out = SIZES.mapNotNull { n -> bytes("$FOLDER/icon-$n.png")?.let { McpIcon(uri("image/png", it), "image/png", listOf("${n}x$n")) } }
        if (out.isNotEmpty()) return out
        return listOfNotNull(bytes("icons/neue.png")?.let { McpIcon(uri("image/png", it), "image/png", listOf("256x256")) })
    }
}

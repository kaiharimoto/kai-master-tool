package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.mcp.McpIcon
import java.util.Base64

/**
 * The operator's own icons for an MCP client (MCP 2025-11-25 `serverInfo.icons`), carried inside the answer as `data:` URIs so
 * no client fetches anything from kai's desk. The seam: the art goes in `resources/operator/` as `icon.svg`, `icon-48.png`,
 * `icon-96.png`, `icon-192.png`, `icon-512.png` and, for a dark theme, `icon-dark.svg` and `icon-dark-<n>.png`; each one
 * there is said. Until the art comes, the app's own icon (`icons/neue.png`, 256 px) stands in. claude.ai's connector picture
 * is Google's favicon of the connector's domain, not this: this is for the clients that read the protocol's own field.
 */
object OperatorIcons {
    private const val FOLDER = "operator"
    private val SIZES = listOf(48, 96, 192, 512)

    val all: List<McpIcon> by lazy { load() }

    private fun bytes(path: String): ByteArray? = OperatorIcons::class.java.classLoader?.getResourceAsStream(path)?.use { it.readBytes() }

    private fun uri(mime: String, b: ByteArray) = "data:$mime;base64," + Base64.getEncoder().encodeToString(b)

    private fun load(): List<McpIcon> {
        val out = ArrayList<McpIcon>()
        listOf(null, "dark").forEach { theme ->
            val stem = if (theme == null) "icon" else "icon-dark"
            bytes("$FOLDER/$stem.svg")?.let { out += McpIcon(uri("image/svg+xml", it), "image/svg+xml", listOf("any"), theme) }
            SIZES.forEach { n -> bytes("$FOLDER/$stem-$n.png")?.let { out += McpIcon(uri("image/png", it), "image/png", listOf("${n}x$n"), theme) } }
        }
        if (out.isEmpty()) bytes("icons/neue.png")?.let { out += McpIcon(uri("image/png", it), "image/png", listOf("256x256")) }
        return out
    }
}

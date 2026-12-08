package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.mcp.McpIcon
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.neue.res.Res
import kotlinx.coroutines.runBlocking
import java.util.Base64

/**
 * The operator's own icons for an MCP client (MCP 2025-11-25 `serverInfo.icons`), carried inside the answer as `data:` URIs so
 * no client fetches anything from kai's desk. They are the site's icons (kai's option B, 2026-12): Ai's still mark as it
 * stands outside the app, the PNGs the publisher puts beside a guide ([SitePublish.ICONS]). The app's own icon
 * (`icons/neue.png`) stands in only if they cannot be read. claude.ai's connector picture is Google's favicon of the
 * connector's domain, not this: this is for the clients that read the protocol's own field.
 */
object OperatorIcons {
    private val SIZES = listOf(48, 96, 192, 512)

    val all: List<McpIcon> by lazy { load() }

    private fun uri(mime: String, b: ByteArray) = "data:$mime;base64," + Base64.getEncoder().encodeToString(b)

    private fun mark(name: String): ByteArray? = runCatching { runBlocking { Res.readBytes(SitePublish.resource(name)) } }.getOrNull()

    private fun load(): List<McpIcon> {
        val out = SIZES.mapNotNull { n -> mark("icon-$n.png")?.let { McpIcon(uri("image/png", it), "image/png", listOf("${n}x$n")) } }
        if (out.isNotEmpty()) return out
        val fallback = OperatorIcons::class.java.classLoader?.getResourceAsStream("icons/neue.png")?.use { it.readBytes() }
        return listOfNotNull(fallback?.let { McpIcon(uri("image/png", it), "image/png", listOf("256x256")) })
    }
}

package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/** A design supplies a small, unprivileged web component. Its code is data until the sandbox opens.
 * An HTML export embeds the chosen package. It cannot read other files on the author's device. */
internal class GuideComponent(
    private val home: GuideHome, private val files: Map<String, ByteArray>, private val tuner: Boolean,
) {
    private fun type(path: String) = when (val ext = path.substringAfterLast('.').lowercase()) {
        "png","gif","webp","avif" -> "image/$ext"
        "jpg","jpeg" -> "image/jpeg"
        "svg" -> "image/svg+xml"
        "js","mjs" -> "text/javascript"
        "json" -> "application/json"
        "txt","glsl","vert","frag" -> "text/plain"
        "css" -> "text/css"
        "html" -> "text/html"
        "woff","woff2","ttf","otf" -> "font/$ext"
        "mp4","webm" -> "video/$ext"
        "mp3" -> "audio/mpeg"
        "wav","ogg" -> "audio/$ext"
        "wasm" -> "application/wasm"
        else -> "application/octet-stream"
    }

    private fun markup(): String {
        if (tuner) return files.getValue("tuner.html").decodeToString()
        if (home.component.isNotBlank()) return home.component
        files["index.html"]?.let { return it.decodeToString() }
        val image = listOf("poster.webp", "poster.png", "poster.jpg", "poster.jpeg").firstOrNull { it in files }
            ?: files.keys.firstOrNull { type(it).startsWith("image/") && it != "depth.png" }
            ?: error("Choose a picture, add component code, or include index.html in the ZIP.")
        val name = image.replace("&", "&amp;").replace("\"", "&quot;").replace("<", "&lt;")
        return """<img src="$name" style="width:100%;height:100%;object-fit:contain" alt="">"""
    }

    @OptIn(ExperimentalEncodingApi::class)
    fun script(runtime: String): String {
        val payload = buildJsonObject {
            put("html", markup())
            put("tuner", tuner)
            put("finish", home.finish ?: JsonObject(emptyMap()))
            put("files", buildJsonObject {
                for ((path, bytes) in files) {
                    if (path == "index.html" || path == "tuner.html") continue
                    put(path, JsonPrimitive("data:${type(path)};base64," + Base64.encode(bytes)))
                }
            })
        }
        // No package text is interpolated into trusted JS. A quoted closing tag remains inside the JSON.
        val quoted = JsonPrimitive(payload.toString()).toString().replace("<", "\\u003c")
        return "($runtime)(JSON.parse($quoted));"
    }

    fun frame(): String = """<iframe class="guide-art" id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer" title="${if (tuner) "Artwork settings" else "Guide artwork"}"></iframe>"""

    fun fullPage(script: String) = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; media-src data: blob:; worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'">
<title>Guide artwork</title><style>*{margin:0;border:0}iframe{display:block;width:100%;height:100dvh}</style></head>
<body>${frame()}<script>$script</script></body></html>"""
}

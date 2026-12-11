package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject

/**
 * A guide's home, portable independently of its chapters. A design can carry its own component code
 * and refer to a local asset pack by content hash. Only [css] and [elements] belong on the parent page.
 * Check [problem] before rendering too, since an imported book did not necessarily come through the editor.
 */
@Serializable
data class GuideHome(
    val enabled: Boolean = false,
    val artwork: String = "cover",
    val desktopSize: String = "large",
    val mobileSize: String = "medium",
    val css: String = "",
    val elements: String = "",
    /** Component-specific settings, passed as JSON. */
    val finish: JsonObject? = null,
    /** Lowercase SHA-256 of a separately imported asset pack. Never a filesystem path or network location. */
    val assetId: String = "",
    /** Full HTML/CSS/JS for the sandboxed artwork frame. Never insert this into the host document. */
    val component: String = "",
) {
    fun problem(): String? = when {
        artwork !in artworkChoices -> "Choose cover, custom or none for the guide artwork."
        assetId.isNotEmpty() && !digest.matches(assetId) -> "Choose an imported asset pack or enter its lowercase SHA-256."
        artwork == "custom" && assetId.isEmpty() && component.isBlank() -> "Add component code or choose an asset pack."
        component.encodeToByteArray().size > COMPONENT_LIMIT -> "Keep the inline component to 32 KiB. Import a pack for larger files."
        desktopSize !in sizes || mobileSize !in sizes -> "Choose small, medium or large for each artwork size."
        css.length > CSS_LIMIT -> "Keep the home CSS to $CSS_LIMIT characters."
        elements.length > ELEMENTS_LIMIT -> "Keep the home elements to $ELEMENTS_LIMIT characters."
        !safeCss(css) -> "Use balanced CSS rules with local styles only. The allowed groups are @media, @supports and @container."
        !safeElements(elements) -> "Use balanced text elements with only a quoted class attribute. Allowed tags are $TAGS."
        else -> finishProblem()
    }

    private fun finishProblem(): String? {
        val settings = finish ?: return null
        if (settings.toString().encodeToByteArray().size > FINISH_LIMIT) return "Keep the component settings to 8 KiB."
        // These values are also used by the desktop renderer. The component owns all other fields.
        for ((key, range) in ranges) {
            val value = settings[key] ?: continue
            if (value !is JsonPrimitive || value.isString || value.intOrNull?.let { it in range } != true)
                return "Use a whole number in $range for $key."
        }
        return null
    }

    companion object {
        val artworkChoices = listOf("cover", "custom", "none")
        val sizes = listOf("small", "medium", "large")
        const val COMPONENT_LIMIT = 32 * 1024
        const val FINISH_LIMIT = 8 * 1024
        const val CSS_LIMIT = 6000
        const val ELEMENTS_LIMIT = 3000
        const val TAGS = "div section aside p span strong em small h2 h3 h4 b i ul ol li dl dt dd br"
        private val format = Json { encodeDefaults = true }

        /** Decode strictly so an unsupported edit is never silently discarded. Call [problem] on the result. */
        fun parse(raw: String): GuideHome? = runCatching { format.decodeFromString(serializer(), raw) }.getOrNull()

        fun write(home: GuideHome): String = format.encodeToString(serializer(), home)

        /** A connector edits individual fields. An explicit finish object replaces the previous set of overrides. */
        internal fun patch(home: GuideHome, fields: JsonObject): GuideHome? {
            val current = format.encodeToJsonElement(serializer(), home).jsonObject
            return parse(JsonObject(current + fields).toString())
        }

        private val digest = Regex("[0-9a-f]{64}")
        private val ranges = mapOf(
            "reflectionStrength" to 0..200, "roughness" to 5..95,
            "lightingAngle" to -180..180, "lightElevation" to 10..85,
            "depth" to 0..160, "response" to 20..240,
        )

        // Only complete tags with ordinary text in between. Nothing in the fragment can load a resource,
        // assign a document id, install an event or close the enclosing .home-extras element.
        private val allowed = TAGS.split(' ').toSet()
        private val tag = Regex("""<([a-z][a-z0-9]*)(?:\s+class\s*=\s*(?:"[a-zA-Z0-9_ -]+"|'[a-zA-Z0-9_ -]+'))?\s*(/?)>""")
        private val end = Regex("""</([a-z][a-z0-9]*)\s*>""")

        private fun safeElements(html: String): Boolean {
            val open = mutableListOf<String>()
            var i = html.indexOf('<')
            while (i >= 0) {
                val j = html.indexOf('>', i + 1)
                if (j < 0) return false
                val token = html.substring(i, j + 1)
                if (token.startsWith("</")) {
                    val name = end.matchEntire(token)?.groupValues?.get(1) ?: return false
                    if (open.removeLastOrNull() != name) return false
                } else {
                    val (name, slash) = tag.matchEntire(token)?.destructured ?: return false
                    if (name !in allowed) return false
                    if (name != "br") {
                        if (slash.isNotEmpty() || open.size >= 32) return false
                        open.add(name)
                    }
                }
                i = html.indexOf('<', j + 1)
            }
            return open.isEmpty() && '\u0000' !in html
        }

        // The renderer wraps the stylesheet in @scope (#landing). Check nesting outside strings and
        // comments, including the order of closing delimiters. Do not accept CSS escapes or URL sources.
        private val resources = Regex("""(?:url|src|image|image-set|paint|expression)\s*\(""", RegexOption.IGNORE_CASE)
        private val groups = Regex("""@(?:media|supports|container)\b""", RegexOption.IGNORE_CASE)

        private fun safeCss(css: String): Boolean {
            if ("</" in css || '\\' in css || '\u0000' in css || resources.containsMatchIn(css)) return false
            val expected = mutableListOf<Char>()
            var i = 0
            while (i < css.length) {
                when (val c = css[i]) {
                    '/' -> if (css.getOrNull(i + 1) == '*') {
                        val j = css.indexOf("*/", i + 2)
                        if (j < 0) return false
                        i = j + 1
                    }
                    '"', '\'' -> {
                        val j = css.indexOf(c, i + 1)
                        if (j < 0 || css.substring(i + 1, j).any { it == '\n' || it == '\r' || it == '\u000c' }) return false
                        i = j
                    }
                    '@' -> if (groups.matchAt(css, i) == null) return false
                    '{' -> expected.add('}')
                    '(' -> expected.add(')')
                    '[' -> expected.add(']')
                    '}', ')', ']' -> if (expected.removeLastOrNull() != c) return false
                }
                i++
            }
            return expected.isEmpty()
        }
    }
}

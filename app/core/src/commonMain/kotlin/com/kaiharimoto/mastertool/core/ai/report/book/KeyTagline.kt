package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.Serializable

/** The editable line on this guide's cover. Template IDs are stable across app versions and tools. */
@Serializable
data class KeyTagline(
    val template: String = STARTER_FIRST,
    /** Caption for a custom figure, a line on its own, or a replacement caption for a computed figure. */
    val text: String = "",
    /** An authored figure with its unit, such as "48.2%". Computed templates always read their value from the deck. */
    val value: String = "",
) {
    data class Display(val value: String, val text: String, val computed: Boolean)

    fun problem(): String? = when {
        template !in templates -> "Unknown key tagline template: $template."
        template == CUSTOM && text.isBlank() -> "Enter a caption for the custom tagline."
        text.trim().length > 220 -> "Keep the cover tagline to 220 characters."
        value.trim().length > 16 -> "Keep the cover figure to 16 characters, including its unit."
        else -> null
    }

    fun resolve(facts: GuideFacts): Display? {
        if (problem() != null || template == NONE) return null
        val caption = text.trim().replace(whitespace, " ")
        if (template == CUSTOM) return Display(value.trim().replace(whitespace, " "), caption, computed = false)
        if (facts.deckSize <= 0) return null
        if (template == DECK_SIZE) {
            return Display(facts.deckSize.toString(), caption.ifEmpty { "Cards in the Main Deck." }, computed = true)
        }
        // The original cover used the first role named "starter", regardless of its position in the list.
        val starters = facts.roles.firstOrNull { it.name.contains("starter", ignoreCase = true) }?.count ?: return null
        if (starters <= 0) return null
        val first = template == STARTER_FIRST
        val odds = GuideFacts.odds(starters, facts.deckSize, if (first) 5 else 6)
        val words = caption.ifEmpty {
            if (first) "Chance to open a starter when going first."
            else "Chance to see a starter by your first draw when going second."
        }
        return Display(GuideFacts.percent(odds), words, computed = true)
    }

    companion object {
        const val STARTER_FIRST = "starter_first"
        const val STARTER_SECOND = "starter_second"
        const val DECK_SIZE = "deck_size"
        const val CUSTOM = "custom"
        const val NONE = "none"

        val templates = mapOf(
            STARTER_FIRST to "Open a starter going first",
            STARTER_SECOND to "See a starter by your first draw going second",
            DECK_SIZE to "Main Deck size",
            CUSTOM to "Custom figure or text",
            NONE to "None",
        )
        private val whitespace = Regex("\\s+")
    }
}

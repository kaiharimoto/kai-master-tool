package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts

/**
 * The deck's numbers worked out by the app before a word is written (gap H7): for each card of the Main Deck, the chance to
 * hold at least one copy in five cards and in six. Put in the first message by the `facts_up_front` behaviour, and counted as
 * proof by the run's number checks ([LabBook.run]'s `appFacts`), since the app computed them.
 */
object LabFacts {
    fun lines(main: List<String>): String {
        if (main.isEmpty()) return ""
        val size = main.size
        val counts = main.groupingBy { it }.eachCount().entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        return buildString {
            appendLine("The deck's numbers, worked out by the app (a ${size}-card Main Deck; quote these, they are computed):")
            counts.forEach { (card, k) ->
                appendLine("- $card ×$k: at least one in five cards ${GuideFacts.percent(GuideFacts.odds(k, size, 5))}, in six ${GuideFacts.percent(GuideFacts.odds(k, size, 6))}.")
            }
        }.trim()
    }
}

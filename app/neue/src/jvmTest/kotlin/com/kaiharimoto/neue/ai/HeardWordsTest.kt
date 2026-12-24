package com.kaiharimoto.neue.ai

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import kotlin.test.Test
import kotlin.test.assertEquals

/** What is typed while Ai listens is kept, and the caret stays where the person left it (B347). Rust's `hearing.rs` has the same cases. */
class HeardWordsTest {
    /** The box with its caret at the bar, before and after. */
    private fun HeardWords.put(now: String, heard: String): String {
        val box = heard(TextFieldValue(now.replace("|", ""), TextRange(now.indexOf('|'))), heard)
        return box.text.substring(0, box.selection.end) + "|" + box.text.substring(box.selection.end)
    }

    private fun held(stood: String, vararg steps: Triple<String, String, String>) {
        val words = HeardWords(stood)
        steps.forEach { (now, heard, then) -> assertEquals(then, words.put(now, heard), "$stood, $now, $heard") }
    }

    @Test
    fun theWordsGoAfterWhatStandsThere() {
        held("", Triple("|", " said aloud ", "said aloud|"))
        held("Look at this  ", Triple("Look at this  |", "and that", "Look at this and that|"))
        held("one two", Triple("one| two", "three", "one| two three"))
        held("a", Triple("a|", "dr", "a dr|"), Triple("a dr|", "draw a", "a draw a|"), Triple("a draw a|", "Draw a card.", "a Draw a card.|"))
        held("kept  ", Triple("kept  |", "", "kept  |"))
    }

    @Test
    fun whatIsTypedMeanwhileIsKept() {
        held("", Triple("typed by ha|", "said aloud", "typed by ha| said aloud"))
        held("", Triple("by |", "said", "by |said"), Triple("by hand |said", "said it", "by hand |said it"))
        held("kept", Triple("|", "said", "said|"))
        held("", Triple("|", "draw", "draw|"), Triple("so draw|", "draw a card", "so draw a card|"))
        held("", Triple("|", "draw", "draw|"), Triple("draw it|", "draw a card", "draw a card it|"))
        held("", Triple("|", "draw", "draw|"), Triple("other|", "draw a card", "other| draw a card"))
    }

    /** Critic A's: a phone's first word is often one letter, which stands in what is typed too. */
    @Test
    fun aShortWordIsNotTakenForOneTyped() {
        held("", Triple("|", "a", "a|"), Triple("a banana|", "a card", "a card banana|"))
        held("I play ", Triple("I play |", "I", "I play I|"), Triple("I play I, In short|", "I draw", "I play I draw, In short|"))
        held("", Triple("|", "a", "a|"), Triple("what a|", "a card", "what a card|"))
    }
}

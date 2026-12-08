package com.kaiharimoto.mastertool.core.ai.style

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.lab.HarnessVariant
import com.kaiharimoto.mastertool.core.ai.lab.LabPrompt
import com.kaiharimoto.mastertool.core.ai.lab.PromptEdit
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The writing style: one source, in the prompts that write at length and no other, a section the lab can edit, measured. */
class WritingStyleTest {
    private fun prompt(mode: String) = PromptBuilder.system(PromptBuilder.Setup("Ai", Persona.default(), "", "", "", "desktop", mode = mode))

    @Test
    fun theStyleIsInEveryFullPromptOnceAndNotAtTheDuelTable() {
        for (mode in listOf(AiSession.MODE_CHAT, AiSession.MODE_WRITE, AiSession.MODE_REFACTOR, AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_PRESENT)) {
            val p = prompt(mode)
            assertTrue(WritingStyle.section(mode) in p, mode)
            assertEquals(1, LabPrompt.sections(p).count { it == WritingStyle.SECTION }, mode)
            // What only a book needs is in the book's prompts alone.
            assertEquals(mode in WritingStyle.BOOK_MODES, WritingStyle.BOOK in p, mode)
        }
        assertEquals(setOf(AiSession.MODE_WRITE, AiSession.MODE_REFACTOR), WritingStyle.BOOK_MODES)
        // In every full prompt, chat included, so it stays small; the prose pass reads the whole.
        assertTrue(WritingStyle.TEXT.length < WritingStyle.TEXT_MAX, "${WritingStyle.TEXT.length} characters")
        assertTrue(WritingStyle.TEXT in WritingStyle.full() && WritingStyle.BOOK in WritingStyle.full())
        // The table's lean prompt: a sentence or two in the log, never long writing.
        assertFalse(WritingStyle.SECTION in prompt(AiSession.MODE_DUEL))
        // Short replies stay short, and Chessy's voice keeps its own rules: the section says both.
        assertTrue("A short reply stays short; style is not length." in WritingStyle.TEXT)
        assertTrue("Your voice above says who is speaking" in WritingStyle.TEXT)
        // Her voice stands above it in the prompt.
        val chessy = PromptBuilder.system(PromptBuilder.Setup("chessy", Persona.default("chessy"), "", "", "", "desktop", mode = AiSession.MODE_CHAT, voice = "## Her voice\nNya."))
        assertTrue(chessy.indexOf("## Her voice") < chessy.indexOf("## ${WritingStyle.SECTION}"))
    }

    @Test
    fun theLabWordsItOtherwiseOrLeavesItOut() {
        val p = prompt(AiSession.MODE_WRITE)
        val plain = LabPrompt.apply(HarnessVariant("no-style", "the style left out", prompt = listOf(PromptEdit(PromptEdit.REMOVE_SECTION, section = WritingStyle.SECTION))), p)
        assertFalse(WritingStyle.SECTION in plain)
        val other = LabPrompt.apply(HarnessVariant("style-b", "another wording", prompt = listOf(PromptEdit(PromptEdit.REPLACE_SECTION, section = WritingStyle.SECTION, text = "Write like a coach."))), p)
        assertTrue("## ${WritingStyle.SECTION}\nWrite like a coach." in other)
    }

    @Test
    fun itNeverAsksToChangeNamesNumbersOrThePersonsWords() {
        assertTrue("Never change a card's name, a number, a tool's input or the person's own words" in WritingStyle.TEXT)
    }

    @Test
    fun monotonyAndStockPhrasesAreCountedNotJudged() {
        val flat = listOf(
            "The deck plays four starters well. The deck runs three hand traps too. The deck ends on two negates often. The deck sides into the field well.",
            "Furthermore, it is crucial to delve into the landscape of the format. Moreover, the deck is robust.",
            "The deck wins long games.",
        )
        val m = WritingStyle.measure(flat)
        assertEquals(4, m.flatRun)
        assertTrue(m.spread < 0.4, "${m.spread}")
        assertTrue(m.stock.containsAll(listOf("crucial", "delve", "landscape", "robust")), m.stock.toString())
        assertTrue(m.fillerPerK > 0)
        assertEquals(2.0 / 3, m.openerRepeat, 1e-9)

        val varied = listOf(
            "Open [[Arianna the Labrynth Servant]]. Her search finds the trap that turns every later card into a second play, and it is the reason the deck keeps going through one hand trap.",
            "Ash stops it. Then you set what you have and pass, because the Welcome you kept is still a turn of its own.",
            "A third paragraph starts with something else entirely.",
        )
        val v = WritingStyle.measure(varied)
        assertTrue(v.spread > m.spread)
        assertTrue(v.flatRun < m.flatRun)
        assertEquals(emptyList(), v.stock)
        assertEquals(0.0, v.fillerPerK)
        assertTrue(v.words > 50)
        assertEquals(1, WritingStyle.measure(listOf("It is not the opening, but the follow-up, that wins.")).notButs)
        assertEquals(0, WritingStyle.measure(emptyList()).sentences)
        assertEquals(1, WritingStyle.measure(listOf("Ash stops the search. You set two and pass. In short, the deck folds to Ash.", "One line.")).summaryEndings)
    }
}

package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.skills.BuiltInSkills
import com.kaiharimoto.mastertool.core.ai.skills.DeckSkills
import com.kaiharimoto.mastertool.core.ai.skills.Skills
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The baseline arm reads exactly what a shipped run reads; each edit does what it says and nothing else. */
class LabPromptTest {
    private fun shipped(mode: String = AiSession.MODE_WRITE, soul: String = Persona.default()) = PromptBuilder.system(
        PromptBuilder.Setup("Ai", soul, "Plays Labrynth.", "- Likes tables.", Skills.index(BuiltInSkills.upTo(3)), "desktop", mode = mode),
    )

    private val writeSection = "This conversation writes the player's guide"

    @Test
    fun savedEditsStillTargetTheRenamedGuideSection() {
        val p = shipped()
        val old = "This conversation writes the reader's guide: a book about the deck, for people"
        val edit = PromptEdit(PromptEdit.REPLACE_SECTION, section = old, text = "New guidance.")
        val v = HarnessVariant("classic", "Replace the original section", prompt = listOf(edit))
        assertTrue(v.problems(LabPrompt.sections(p), emptySet(), emptySet()).isEmpty())
        assertTrue("## $writeSection\nNew guidance.\n" in LabPrompt.apply(v, p))
        assertTrue("## $old\nNew guidance.\n" in LabPrompt.apply(v, p.replace(writeSection, old)))
    }

    @Test
    fun theBaselineIsTheShippedPromptByteForByte() {
        for (mode in listOf(AiSession.MODE_WRITE, AiSession.MODE_CHAT, AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_DUEL, "")) {
            val p = shipped(mode)
            assertEquals(p, LabPrompt.pieces(p).joinToString("") { it.text }, mode)
            assertEquals(p, LabPrompt.apply(HarnessVariant(), p), mode)
        }
        // A soul of the person's own, with headings of its own and none at all.
        for (soul in listOf("## Who I am\nA friend.", "Plain words, no heading.", "")) {
            val p = shipped(soul = soul)
            assertEquals(p, LabPrompt.apply(HarnessVariant(), p))
        }
    }

    @Test
    fun theWritePromptHasTheSectionsAVariantNames() {
        val s = LabPrompt.sections(shipped())
        for (h in listOf("The app", "Memory", "Skills", "The rules of the game", writeSection)) assertTrue(h in s, "$h in $s")
        // A ### inside a section is that section's.
        assertFalse(s.any { it.startsWith("#") })
        assertFalse("About the person (user)" in s)
    }

    @Test
    fun aSectionIsReplacedRemovedOrAddedAndNothingElseMoves() {
        val p = shipped()
        val replaced = LabPrompt.apply(HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REPLACE_SECTION, section = writeSection, text = "Write the book."))), p)
        assertTrue("## $writeSection\nWrite the book.\n" in replaced)
        assertFalse("Read the skill write-guide with skill_view first" in replaced)
        assertEquals(LabPrompt.sections(p), LabPrompt.sections(replaced))
        assertTrue(replaced.startsWith(p.substringBefore("## $writeSection")))

        val removed = LabPrompt.apply(HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REMOVE_SECTION, section = "Skills"))), p)
        assertFalse("## Skills" in removed)
        assertEquals(LabPrompt.sections(p) - "Skills", LabPrompt.sections(removed))

        val added = LabPrompt.apply(HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.ADD_SECTION, section = "Memory", heading = "Writing for a reader", text = "Long is fine."))), p)
        val s = LabPrompt.sections(added)
        assertEquals(s.indexOf("Memory") + 1, s.indexOf("Writing for a reader"))
        assertTrue("\n\n## Writing for a reader\nLong is fine.\n\n## " in added)

        val atEnd = LabPrompt.apply(HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.ADD_SECTION, heading = "Last", text = "Words."))), p)
        assertTrue(atEnd.endsWith("\n\n## Last\nWords.\n\n"))
    }

    @Test
    fun wordsAreReplacedOnlyWhenWrittenOnce() {
        val p = shipped()
        // "keep replies short" is the phone's line: absent on the desktop, so the edit refuses rather than doing nothing.
        assertFalse("keep replies short" in p)
        val absent = HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REPLACE_TEXT, old = "keep replies short", text = "write at length")))
        assertFailsWith<IllegalArgumentException> { LabPrompt.apply(absent, p) }
        val once = HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REPLACE_TEXT, old = "short paragraphs and lists.", text = "whole chapters.")))
        assertTrue("about 360 points wide: whole chapters." in LabPrompt.apply(once, p))
        val twice = HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REPLACE_TEXT, old = "the", text = "a")))
        assertFailsWith<IllegalArgumentException> { LabPrompt.apply(twice, p) }
    }

    @Test
    fun aSkillWrittenInIsTheSkillAsTheVariantWordsIt() {
        val skills = BuiltInSkills.upTo(3)
        val v = HarnessVariant(
            "inline", "the skill in the prompt",
            skillsInPrompt = listOf(DeckSkills.WRITE_GUIDE_NAME),
            skills = listOf(SkillEdit(DeckSkills.WRITE_GUIDE_NAME, old = "Write it as a textbook, not notes.", new = "Write it as a textbook, never as notes.")),
        )
        val out = LabPrompt.apply(v, shipped(), LabPrompt.skills(v, skills))
        assertTrue("## The skill write-guide, written in" in out)
        assertTrue("Write it as a textbook, never as notes." in out)
        assertFalse("Write it as a textbook, not notes." in out.substringAfter("## The skill write-guide"))
        // The other skills untouched.
        assertEquals(skills.filter { it.name != DeckSkills.WRITE_GUIDE_NAME }, LabPrompt.skills(v, skills).filter { it.name != DeckSkills.WRITE_GUIDE_NAME })
    }

    @Test
    fun aVariantThatDoesNotFitIsRefusedBeforeARun() {
        val sections = LabPrompt.sections(shipped())
        val skills = BuiltInSkills.upTo(3).map { it.name }.toSet()
        val tools = setOf("reader_guide", "web_search", "card_info")
        fun problems(v: HarnessVariant) = v.problems(sections, skills, tools)
        assertEquals(emptyList(), problems(HarnessVariant()))
        // Two arms alike under two names: an A/A run, allowed.
        assertEquals(emptyList(), problems(HarnessVariant("same", "the baseline again, to see the noise")))
        assertTrue(problems(HarnessVariant("Bad Id", "x")).isNotEmpty())
        assertTrue(problems(HarnessVariant("v")).any { "note" in it })
        assertTrue(problems(HarnessVariant(prompt = listOf(PromptEdit(PromptEdit.APPEND, text = "x")))).any { "baseline" in it })
        assertTrue(problems(HarnessVariant("v", "x", prompt = listOf(PromptEdit(PromptEdit.REMOVE_SECTION, section = "Nope")))).any { "no section" in it })
        assertTrue(problems(HarnessVariant("v", "x", prompt = listOf(PromptEdit("rewrite")))).isNotEmpty())
        assertTrue(problems(HarnessVariant("v", "x", skillsInPrompt = listOf("nope"))).any { "No skill" in it })
        // Never wider than the lab answers (A5): web_search is shipped, but a variant cannot add it or keep it in `only`.
        assertTrue(problems(HarnessVariant("v", "x", tools = ToolEdits(add = listOf("web_search")))).any { "not answered" in it })
        assertTrue(problems(HarnessVariant("v", "x", tools = ToolEdits(only = listOf("reader_guide", "web_search")))).any { "not answered" in it })
        assertTrue(problems(HarnessVariant("v", "x", tools = ToolEdits(add = listOf("delete_deck")))).isNotEmpty())
        // Removing or rewording a shipped tool it does not answer is fine: that narrows.
        assertEquals(emptyList(), problems(HarnessVariant("v", "x", tools = ToolEdits(remove = listOf("web_search"), describe = mapOf("card_info" to "Cards.")))))
        assertTrue(problems(HarnessVariant("v", "x", loop = LoopOptions(maxSteps = LabBudget.MAX_ROUNDS + 1))).isNotEmpty())
        assertTrue(problems(HarnessVariant("v", "x", loop = LoopOptions(pruneAt = 0.99))).isNotEmpty())
        assertTrue(problems(HarnessVariant("v", "x", loop = LoopOptions(intensity = "huge"))).isNotEmpty())
        assertTrue(problems(HarnessVariant("v", "x", loop = LoopOptions(effort = "infinite"))).isNotEmpty())
    }

    @Test
    fun aVariantIsReadAsWrittenAndAFieldThisBuildDoesNotKnowIsRefused() {
        val v = HarnessVariant(
            "tools-scoped", "Only the tools a book needs", "H1",
            tools = ToolEdits(only = listOf("reader_guide", "card_info")),
            loop = LoopOptions(clearWritten = true, maxSteps = 60),
        )
        assertEquals(v, HarnessVariant.read(HarnessVariant.write(v)).getOrThrow())
        assertTrue("clear_written" in HarnessVariant.write(v))
        assertTrue(HarnessVariant.read("""{"id": "x", "note": "y", "budget": 99}""").isFailure)
        assertTrue(HarnessVariant.read("x".repeat(HarnessVariant.MAX_CHARS + 1)).isFailure)
        assertEquals(HarnessVariant(), HarnessVariant.read("{}").getOrThrow())
    }
}

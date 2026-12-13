package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import kotlinx.serialization.Serializable

/**
 * What every run of a trial starts from, taken once when the trial is made (`trials/<t>/snapshot.json`): the deck, Ai's notes
 * on it, the memory and skills the prompt reads, the field, the offered tools. Every arm and every repeat reads this copy, so
 * an edit kai makes meanwhile never reaches one arm and not the other — and the real stores are only ever read, here, once.
 */
@Serializable
data class LabSnapshot(
    val deckId: String,
    val deckName: String,
    val main: List<String>,
    val extra: List<String> = emptyList(),
    val side: List<String> = emptyList(),
    /** `Ledger.fingerprint` of the deck when taken: a run on another deck is void. */
    val deckPrint: String = "",
    /** The deck's guide notes (`guides/<deck>.md`), whole: each run writes only its own copy. */
    val notes: String = "",
    /** The deck's or its web's notes as the first message shows them, with their label; empty for none. */
    val scopeNotes: String = "",
    val scopeLabel: String = "",
    val scopePath: String = "",
    /** The prompt's memory as it stood: the person's profile and Ai's notes, each as its room on this window picked them. */
    val user: String = "",
    val agent: String = "",
    val name: String = "Ai",
    val soul: String = "",
    /** Chessy's section while she is the assistant (`ChessyVoice.section`), else empty. */
    val voice: String = "",
    val skills: List<SkillCopy> = emptyList(),
    /** The web's other decks, by name: the field the matchups are counted against. */
    val field: List<String> = emptyList(),
    /** The tools the shipped write mode offers on this connection under the person's tiers, by name, in order. */
    val tools: List<String> = emptyList(),
    /** The window in tokens of the trial's connection. */
    val window: Int = 128_000,
    val format: String = "TCG",
    /** The book the runs start from: null for an empty one. */
    val book: String? = null,
    val takenAt: Long = 0,
    val day: String = "",
) {
    @Serializable
    data class SkillCopy(val name: String, val description: String, val body: String, val builtIn: Boolean = false) {
        fun skill() = Skill(name, description, body, builtIn)
    }

    val deck: GuideMeasures.Deck get() = GuideMeasures.Deck(main, extra, side)

    /** The shipped write prompt for this snapshot: `PromptBuilder` as `AiState.systemPrompt` calls it on the desk. */
    fun shippedPrompt(skillsIndex: String): String = PromptBuilder.system(
        PromptBuilder.Setup(name = name, soul = soul, userMemory = user, agentMemory = agent, skillsIndex = skillsIndex, device = "desktop", mode = "write", voice = voice),
    )

    /**
     * The first message's `<app_context>` as the panel writes it for a write run (`AiState.send`): the date, the device, the
     * page, the open deck, then the guide's notes within their room on this window, then the deck's notes in scope. Written
     * from the snapshot, so every run reads the same block.
     */
    fun context(): String {
        val lines = buildList {
            add("Date: $day")
            add("Device: desktop; format $format")
            add("Page: Builder")
            add("Open deck: “$deckName” (id $deckId) — main ${main.size}, extra ${extra.size}, side ${side.size}")
            val entries = notesEntries()
            if (entries.isNotEmpty()) {
                val shown = MemoryBudget.pick(entries, MemoryBudget.chars(MemoryKind.GUIDE, window), MemoryBudget.Focus("", listOf(deckName)), MemoryKind.GUIDE, "guide")
                add("")
                add(
                    "Your guide to how “$deckName” plays (memory scope guide; a mark in brackets says whether its number still holds):\n" +
                        MemoryBudget.tagged("guides/$deckId.md", shown.lines()),
                )
            }
            GuideBook.read(book)?.let(BookStyle::preference)?.let { add(it) }
        }
        return PromptBuilder.context(lines, null, null, false) + if (scopeNotes.isBlank()) "" else
            "\n\nYour notes on the $scopeLabel (memory scope ${if (scopeLabel.startsWith("web")) "web" else "deck"}):\n" + MemoryBudget.tagged(scopePath, scopeNotes)
    }

    /** The guide's notes as entries (`- ` lines). */
    fun notesEntries(): List<String> = if (notes.isBlank()) emptyList() else AiMemory.parse(notes).entries
}

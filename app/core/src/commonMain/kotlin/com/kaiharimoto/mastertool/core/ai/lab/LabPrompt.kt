package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.skills.Skill

/**
 * A variant's prompt (the lab): the shipped system prompt, as `PromptBuilder` wrote it, cut at its `## ` headings and edited.
 * Cutting and joining again with no edits gives the same text byte for byte (`LabPromptTest`), so the baseline arm reads
 * exactly what a shipped run reads.
 */
object LabPrompt {
    /** A piece of the prompt: its heading ("" before the first) and its whole text, the heading's line included. */
    data class Piece(val heading: String, val text: String)

    /** [prompt] in pieces, each starting at a line that begins with `## ` (exactly two marks). Joined, they are [prompt]. */
    fun pieces(prompt: String): List<Piece> {
        val out = mutableListOf<Piece>()
        var start = 0
        var heading = ""
        var i = 0
        while (i < prompt.length) {
            val lineStart = i == 0 || prompt[i - 1] == '\n'
            if (lineStart && prompt.startsWith("## ", i)) {
                if (i > start || out.isNotEmpty() || heading.isNotEmpty()) out += Piece(heading, prompt.substring(start, i))
                start = i
                val end = prompt.indexOf('\n', i).let { if (it < 0) prompt.length else it }
                heading = prompt.substring(i + 3, end).trim()
            }
            i++
        }
        out += Piece(heading, prompt.substring(start))
        return out
    }

    /** The headings of [prompt], in order; "" first when text stands before the first heading. */
    fun sections(prompt: String): List<String> = pieces(prompt).map { it.heading }

    /** Saved variants identify sections by the exact heading used when the variant was created. */
    internal fun resolve(edit: PromptEdit, headings: List<String>): PromptEdit {
        val old = "This conversation writes the reader's guide: a book about the deck, for people"
        val current = "This conversation writes the player's guide"
        return if (edit.section == old && old !in headings && current in headings) edit.copy(section = current) else edit
    }

    /**
     * [shipped] with [variant]'s edits, then the skills it writes in ([HarnessVariant.skillsInPrompt], as [skills] reads them
     * after the variant's skill edits). An edit that no longer fits the prompt (a section gone, words not found once) throws:
     * a trial refuses a variant before it runs ([HarnessVariant.problems]), so this is a prompt that changed under it.
     */
    fun apply(variant: HarnessVariant, shipped: String, skills: List<Skill> = emptyList()): String {
        var pieces = pieces(shipped)
        for (stored in variant.prompt) {
            val e = resolve(stored, pieces.map { it.heading })
            pieces = when (e.op) {
                PromptEdit.REPLACE_SECTION -> one(pieces, e.section).let { at ->
                    pieces.toMutableList().also { it[at] = Piece(e.section, headingLine(pieces[at]) + body(e.text)) }
                }
                PromptEdit.REMOVE_SECTION -> one(pieces, e.section).let { at -> pieces.filterIndexed { i, _ -> i != at } }
                PromptEdit.ADD_SECTION -> {
                    val added = Piece(e.heading.trim(), "## ${e.heading.trim()}\n" + body(e.text))
                    if (e.section.isEmpty()) ended(pieces) + added
                    else one(pieces, e.section).let { at -> pieces.take(at + 1).let(::ended) + added + pieces.drop(at + 1) }
                }
                PromptEdit.REPLACE_TEXT -> {
                    val whole = pieces.joinToString("") { it.text }
                    val n = count(whole, e.old)
                    require(n == 1) { "replace_text: the words are written $n times in the prompt, not once: \"${e.old.take(60)}\"" }
                    pieces(whole.replace(e.old, e.text))
                }
                PromptEdit.APPEND -> {
                    val last = pieces.last()
                    pieces.dropLast(1) + last.copy(text = last.text.trimEnd() + "\n\n" + e.text.trimEnd() + "\n")
                }
                else -> error("No prompt edit ${e.op}")
            }
        }
        val prompt = pieces.joinToString("") { it.text }
        if (variant.skillsInPrompt.isEmpty()) return prompt
        val written = variant.skillsInPrompt.map { name ->
            val s = skills.firstOrNull { it.name == name } ?: error("No skill $name")
            "## The skill $name, written in (no need to read it with skill_view)\n" + body(demoted(s.body))
        }
        return prompt.trimEnd() + "\n\n" + written.joinToString("").trimEnd() + "\n"
    }

    /** [skills] with [variant]'s skill edits made: what skill_view answers in its run. */
    fun skills(variant: HarnessVariant, skills: List<Skill>): List<Skill> = skills.map { s ->
        variant.skills.filter { it.name == s.name }.fold(s) { acc, e ->
            when {
                e.text != null -> acc.copy(body = e.text)
                else -> {
                    val n = count(acc.body, e.old)
                    require(n == 1) { "skills: the words are written $n times in ${s.name}, not once: \"${e.old.take(60)}\"" }
                    acc.copy(body = acc.body.replace(e.old, e.new))
                }
            }
        }
    }

    /** A skill's own headings one level under the section it is written into, so the prompt's `## ` sections stay the prompt's. */
    fun demoted(body: String): String = body.lines().joinToString("\n") { l ->
        val marks = l.takeWhile { it == '#' }.length
        if (marks in 1..5 && l.length > marks && l[marks] == ' ') "#".repeat(maxOf(marks + 1, 3)) + l.substring(marks) else l
    }

    private fun one(pieces: List<Piece>, heading: String): Int {
        val at = pieces.indices.filter { pieces[it].heading == heading }
        require(at.size == 1) { "The section \"$heading\" is written ${at.size} times in the prompt, not once." }
        return at.single()
    }

    private fun headingLine(p: Piece): String = if (p.heading.isEmpty()) "" else p.text.substringBefore('\n') + "\n"

    /** A body ends with a blank line before the next heading, as `PromptBuilder` writes them. */
    private fun body(text: String): String = text.trimEnd() + "\n\n"

    /** Pieces whose last ends in a blank line, so an added piece starts its own paragraph. */
    private fun ended(pieces: List<Piece>): List<Piece> {
        val last = pieces.lastOrNull() ?: return pieces
        if (last.text.endsWith("\n\n")) return pieces
        return pieces.dropLast(1) + last.copy(text = last.text.trimEnd() + "\n\n")
    }

    private fun count(text: String, words: String): Int {
        if (words.isEmpty()) return 0
        var n = 0
        var i = text.indexOf(words)
        while (i >= 0) {
            n++
            i = text.indexOf(words, i + words.length)
        }
        return n
    }
}

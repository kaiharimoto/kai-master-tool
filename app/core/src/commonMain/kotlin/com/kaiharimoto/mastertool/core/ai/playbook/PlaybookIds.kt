package com.kaiharimoto.mastertool.core.ai.playbook

/**
 * What a playbook's entries are called (B400: two devices each learned something of one deck before they synced, both numbered
 * it `line-7`, and the merge took them for one entry and dropped the older). A new entry's id carries a short print of its own
 * words before its number, `line-k3f9x-7`: another device's next entry has other words, so another id, and the same words
 * learned on both are one entry. Entries stored before keep the ids they have (`line-7`).
 *
 * An older build reads an id as any text, and orders entries by the number after the last dash, so the number stays last.
 */
object PlaybookIds {
    /** The id of [play], new, as the book's entry number [n]. */
    fun of(play: Play, n: Int): String = "${play.kind.word}-${print(play)}-$n"

    /** Whether two devices may each have given [id] to an entry of their own: it is of before, a number and no print. */
    fun shared(id: String): Boolean = id.indexOf('-') == id.lastIndexOf('-')

    /** [id] without its print, `line-7`: what puts equals in order, so that a print never does. */
    fun plain(id: String): String = "${id.substringBefore('-')}-${id.substringAfterLast('-')}"

    /** What [play] is called once told apart from another entry with its id: the same on every device that tells them apart. */
    fun apart(play: Play): String = "${play.id.substringBeforeLast('-')}-x-${print(play)}-${play.id.substringAfterLast('-')}"

    /** [a] and [b] with the same words, whatever a check, a source or a time set on them since. */
    fun same(a: Play, b: Play): Boolean = words(a) == words(b)

    private fun words(p: Play) = p.copy(id = "", sources = emptyList(), check = null, confidence = Play.Confidence.STATED, updatedAt = 0)

    /** Five letters and digits of what it says. FNV-1a, 64 bits: the same on every device, nothing to import. */
    private fun print(p: Play): String {
        val said = listOf(p.title, p.body, p.situation, p.choice, p.why, p.endBoard, p.against) + p.needs + p.steps.flatMap { listOf(it.card, it.action, it.result) }
        var h = -0x340d631b7bdddcdbL
        said.joinToString("\n").forEach { c -> h = (h xor c.code.toLong()) * 0x100000001b3L }
        return (h.toULong() % SPAN).toString(36).padStart(LENGTH, '0')
    }

    private const val LENGTH = 5
    /** 36 to the power of [LENGTH]. */
    private const val SPAN = 60_466_176uL
}

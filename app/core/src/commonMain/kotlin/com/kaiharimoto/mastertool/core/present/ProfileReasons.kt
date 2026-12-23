package com.kaiharimoto.mastertool.core.present

/**
 * A card choice belongs to a print in one pile. Questions are editor guidance, never text in the
 * document. In particular, silence for the Side Deck is not permission to reuse a Main Deck reason.
 */
object ProfileReasons {
    data class Choice(
        val index: Int,
        val slide: Slide,
        val id: Int,
        val zone: String,
        val copies: Int,
    ) {
        val title get() = slide.title.ifBlank { slide.elements.firstOrNull { id in it.cards }?.name.orEmpty().ifBlank { id.toString() } }
        val field get() = slide.elements.singleOrNull { it.name == "Explanation" && it.type == Element.TEXT }
        val answer get() = field?.plainText.orEmpty()
        val empty get() = answer.isBlank() && slide.notes.isBlank()
        val question get() = when (zone) {
            DeckSnapshot.SECTION_SIDE -> "Which matchup earns this slot? What comes out for it?"
            DeckSnapshot.SECTION_EXTRA -> "When does this slot matter? What do I lose if I spend it early?"
            else -> when (copies) {
                1 -> "How do I get to this one copy? What would a second cost?"
                2 -> "When do I want the second copy? What would I cut for a third?"
                3 -> "Why do I want it in my opener? What happens if I draw two?"
                else -> "What does this count let me do?"
            }
        }
        val label get() = "${ProfileInputs.zoneName(zone)}    /    $copies × $title"
    }

    fun choices(p: Presentation): List<Choice> = p.slides.mapIndexedNotNull { i, s ->
        val ref = s.source ?: return@mapIndexedNotNull null
        val id = ref.focus ?: return@mapIndexedNotNull null
        if (s.hidden || s.elements.none { id in it.cards }) return@mapIndexedNotNull null
        val copies = p.deck?.section(ref.zone)?.count { it == id } ?: ref.copies ?: 0
        Choice(i, s, id, ref.zone, copies)
    }

    /** Preserve object identity, click order, links, geometry and text metrics. A custom rich-text
     * layout stays editable on the canvas, not flattened by a plain-text interview or connector. */
    fun canEdit(e: Element?): Boolean = e != null && !e.locked && e.type == Element.TEXT &&
        e.paras.map { it.copy(runs = emptyList()) }.distinct().size <= 1 &&
        e.paras.flatMap { it.runs }.map { it.style }.distinct().size <= 1

    fun answer(s: Slide, words: String, notes: String): Slide {
        val withNotes = if (s.notes == notes) s else s.copy(notes = notes)
        val e = s.elements.singleOrNull { it.name == "Explanation" && it.type == Element.TEXT }
        if (words == e?.plainText.orEmpty()) return withNotes
        require(e != null && canEdit(e)) { "Edit the custom explanation on the slide." }
        val base = e.paras.firstOrNull() ?: Para()
        val run = base.runs.firstOrNull() ?: Run("")
        val updated = e.copy(paras = words.lines().map { base.copy(runs = listOf(run.copy(text = it))) })
        return withNotes.copy(elements = s.elements.map { if (it.id == e.id) updated else it })
    }
}

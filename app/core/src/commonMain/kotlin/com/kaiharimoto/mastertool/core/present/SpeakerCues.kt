package com.kaiharimoto.mastertool.core.present

/**
 * The arrival is a cue too. A line consisting of three dashes separates it from the first
 * click, and so on. An old talk or a talk with a newly edited build never loses a word.
 */
class SpeakerCues private constructor(private val source: String, val count: Int) {
    private val blocks = buildList {
        val lines = mutableListOf<String>()
        for (line in source.lineSequence()) {
            if (line.trim() == "---") {
                add(lines.joinToString("\n").trim())
                lines.clear()
            } else lines += line
        }
        add(lines.joinToString("\n").trim())
    }

    val split: Boolean get() = blocks.size > 1 && blocks.size == count
    val warning: String? get() = if (blocks.size == 1 || split) null else
        "Notes have ${blocks.size} cues for $count frames including arrival. All notes will show together."

    fun at(step: Int): String = if (split) blocks.getOrNull(step) ?: source else source

    companion object {
        fun forSlide(slide: Slide, count: Int): SpeakerCues =
            SpeakerCues(slide.notes.ifBlank { slide.deck?.note.orEmpty() }, count)
    }
}
